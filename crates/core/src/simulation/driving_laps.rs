//! Lap observations for unrestricted driving, independent of database availability.
use super::*;

impl Simulation {
    pub(super) fn begin_driving_laps(&mut self) {
        self.driving_laps.clear();
        self.driving_replay_tick = 0;
        if self.race.is_some() {
            return;
        }
        let physics = &self.log.launch.metadata;
        let flying = physics.launch_options.calibration;
        for (i, car) in self.current.cars[..self.current.count].iter().enumerate() {
            let slot = if physics.launch_options.hotlap {
                0
            } else if self.current.count == 1 {
                physics.source.start_index
            } else {
                physics
                    .roster
                    .get(i)
                    .map_or(i, |driver| driver.grid_slot_or(i))
            };
            let start = self
                .log
                .launch
                .track
                .starts
                .get(slot)
                .map(|start| start.position)
                .filter(|_| !flying)
                .unwrap_or([car.values[0], car.values[2]]);
            let Ok(mut observer) = crate::race::Race::new(
                &self.log.launch.track,
                1,
                start,
                self.current.consumables[i].fuel_raw,
            ) else {
                // Tracks without enough checkpoints still support unrestricted driving.
                self.driving_laps.clear();
                return;
            };
            observer.target_laps = 0;
            if physics.launch_options.missed_checkpoints.penalties() {
                observer.penalise();
            }
            if flying {
                observer.fly();
            }
            observer.start_observations_at(self.current.source_tick);
            self.driving_laps.push(observer);
        }
    }

    pub fn observe_driving_laps(&mut self, before: &Frame, after: &Frame) {
        for (i, observer) in self.driving_laps.iter_mut().enumerate() {
            if after.ai_skills[i].is_some_and(|skill| skill > 100) {
                observer.boost(after.source_tick);
            }
            observer.observe(
                after.source_tick,
                [before.cars[i].values[0], before.cars[i].values[2]],
                [after.cars[i].values[0], after.cars[i].values[2]],
            );
        }
    }

    pub fn lap_observers(&self) -> &[crate::race::Race] {
        self.race.as_ref().map_or(&self.driving_laps, |r| &r.racers)
    }

    /// Reconstruct only observations from recorded positions; playback never runs physics.
    pub(super) fn observe_driving_replay(&mut self, tick: u64) -> Result<()> {
        if self.driving_laps.is_empty() || tick <= self.driving_replay_tick {
            return Ok(());
        }
        if tick == self.driving_replay_tick + 1 && self.bridge.tick == self.driving_replay_tick {
            let reader = &mut self.playback.as_mut().unwrap().reader;
            let after = reader.observation(0)?.frame;
            let event = reader.transition(tick - 1)?;
            let before = self
                .current
                .recovery_before(&after, &self.bridge.ids, &event["applied"]);
            self.observe_driving_laps(&before, &after);
            self.driving_replay_tick = tick;
            return Ok(());
        }
        let mut reader = self.playback.as_ref().unwrap().reader.fork()?;
        reader.seek(self.driving_replay_tick)?;
        let mut before = reader.observation(0)?.frame;
        while self.driving_replay_tick < tick {
            let next = self.driving_replay_tick + 1;
            let event = reader.transition(next - 1)?;
            reader.seek(next)?;
            let after = reader.observation(0)?.frame;
            before = before.recovery_before(&after, &self.bridge.ids, &event["applied"]);
            self.observe_driving_laps(&before, &after);
            before = after;
            self.driving_replay_tick = next;
        }
        Ok(())
    }
}

#[cfg(all(test, feature = "graphics"))]
mod tests {
    use super::*;
    use bevy::prelude::*;

    #[test]
    fn race_replay_seeks_use_recorded_laps_without_free_driving_observers() {
        let fixture = crate::test_fixture::Fixture::new();
        let (bridge, ready) = Bridge::start(
            &fixture.0,
            json!({
                "roster":fixture.0.join("roster.json"), "track":fixture.0.join("test.trk"),
                "palette":fixture.0.join("test.pal"), "no_scenery":true, "laps":3
            }),
        )
        .unwrap();
        let source = fixture.0.join("source.rrr");
        let mut sim = Simulation::new(bridge, ready, &source,
            json!({"mode":"headless", "recording":"rrr", "points":reverserally_engine::settings::Points::default()}),
            None, Some(3)).unwrap();
        let mut races = Vec::new();
        for _ in 0..10 {
            sim.advance(8, [[1, 0, 0, 0]; crate::bridge::MAX_PLAYERS])
                .unwrap();
            races.push(crate::race::recording::capture(&sim.race).unwrap());
        }
        sim.finish("completed", None).unwrap();
        let mut viewer = Simulation::open_replay(&source, &fixture.0.join("viewer")).unwrap();
        assert!(viewer.race.is_some());
        assert!(viewer.driving_laps.is_empty());
        for tick in [80, 24, 64] {
            viewer.request_replay_seek(tick).unwrap();
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
            while viewer.replay_seeking() {
                viewer.poll_replay_seek().unwrap();
                assert!(std::time::Instant::now() < deadline);
                std::thread::yield_now();
            }
            assert!(viewer.driving_laps.is_empty());
            assert_eq!(viewer.driving_replay_tick, 0);
            assert_eq!(
                crate::race::recording::capture(&viewer.race).unwrap(),
                races[tick as usize / 8 - 1]
            );
        }
    }

    #[test]
    fn unrestricted_replay_reconstructs_laps_across_forward_backward_and_async_seeks() {
        for hotlap in [false, true] {
            let fixture = crate::test_fixture::Fixture::new();
            let (bridge, ready) = Bridge::start(
                &fixture.0,
                json!({
                    "roster":fixture.0.join("roster.json"), "track":fixture.0.join("test.trk"),
                    "palette":fixture.0.join("test.pal"), "no_scenery":true, "hotlap":hotlap
                }),
            )
            .unwrap();
            let source = fixture.0.join("source.rrr");
            let mut sim = Simulation::new(bridge, ready, &source,
                json!({"mode":"headless", "recording":"rrr", "points":reverserally_engine::settings::Points::default()}),
                None, None).unwrap();
            let mut writer = sim.recorder.take().unwrap();
            let schema = sim.recording_schema.as_ref().unwrap();
            let mut native = sim.bridge.world().unwrap().clone();
            for (i, z) in [140., 160., 120., 90., 140., 160., 120., 90.]
                .into_iter()
                .enumerate()
            {
                native.tick = i as u64 + 1;
                native.cars[0].state.set(0x58, 127.5);
                native.cars[0].state.set(0x60, z);
                writer
                    .push_blocking(
                        native.tick,
                        schema.capture(&native, &Value::Null).unwrap(),
                        json!({"applied":{}}),
                    )
                    .unwrap();
            }
            writer.finish("completed").unwrap();
            let mut viewer = Simulation::open_replay(&source, &fixture.0.join("viewer")).unwrap();
            for (tick, laps) in [(8, 2), (4, 1), (0, 0), (8, 2)] {
                viewer.seek_replay(tick).unwrap();
                let mut observer = viewer.lap_observers()[0].clone();
                observer.truncate_observations(viewer.current.source_tick);
                assert_eq!(observer.lap_ticks.len(), laps);
                if laps == 2 {
                    assert_eq!(observer.lap_ticks[1], 4);
                }
            }
            viewer.request_replay_seek(4).unwrap();
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
            while viewer.replay_seeking() {
                viewer.poll_replay_seek().unwrap();
                assert!(std::time::Instant::now() < deadline);
                std::thread::yield_now();
            }
            let mut observer = viewer.lap_observers()[0].clone();
            observer.truncate_observations(viewer.current.source_tick);
            assert_eq!(observer.lap_ticks.len(), 1);
        }
    }
}
