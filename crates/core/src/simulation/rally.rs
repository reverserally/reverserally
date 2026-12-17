//! Race fast-forward advances the ordinary session and observes every fixed tick.
use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RaceSkip {
    Countdown { driver: usize, tick: u64 },
    Results,
}

impl Simulation {
    /// The driver's grid slot, its roster position unless assigned.
    fn grid_rank(&self, driver: usize) -> u64 {
        self.log
            .launch
            .metadata
            .roster
            .get(driver)
            .map_or(driver, |entry| entry.grid_slot_or(driver)) as u64
    }

    pub fn rally_interval_ticks(&self) -> u64 {
        let seconds = self.log.launch.metadata.launch_options.rally.start_interval;
        seconds as u64 * 100
    }

    /// Test the recorded body footprints, including rotated cars, at the start.
    /// This controls presentation only and works during replay without physics.
    pub fn rally_start_clear(&self, slot: usize) -> bool {
        use bevy::math::DVec2;
        let footprint = |i: usize| {
            let values = &self.current.cars[i].values;
            let size = self
                .log
                .launch
                .visual(&self.bridge.ids[i])
                .expect("launch car")
                .source_parameters
                .geometry
                .body_size;
            (
                DVec2::new(values[0], values[2]),
                [
                    DVec2::new(values[9], values[11]),
                    DVec2::new(values[15], values[17]),
                ],
                [f64::from(size.x), f64::from(size.z)],
            )
        };
        let (position, axes, half) = footprint(slot);
        (0..self.current.count)
            .filter(|&i| self.current.released_at[i].is_some() && !self.left_track(i))
            .all(|i| {
                let (other, other_axes, other_half) = footprint(i);
                axes.into_iter().chain(other_axes).any(|axis| {
                    let extent = |basis: [DVec2; 2], size: [f64; 2]| {
                        basis[0].dot(axis).abs() * size[0] + basis[1].dot(axis).abs() * size[1]
                    };
                    (other - position).dot(axis).abs()
                        > extent(axes, half) + extent(other_axes, other_half) + 0.25 * axis.length()
                })
            })
    }

    /// A rally finisher or a car terminal damage retired has left the track
    /// three seconds after its race ended. Playback reads the same from the
    /// recorded race.
    pub fn left_track(&self, slot: usize) -> bool {
        self.race.as_ref().is_some_and(|r| {
            let racer = &r.racers[slot];
            (racer.retired || (r.individual_starts() && racer.ended()))
                && self.current.source_tick.saturating_sub(racer.elapsed_ticks)
                    >= reverserally_engine::physics::world::RETIRED_REMOVAL_TICKS
        })
    }
    pub fn rally_camera_driver(&self, current: usize) -> usize {
        let Some(race) = self.race.as_ref().filter(|r| r.individual_starts()) else {
            return current;
        };
        let interval = self.rally_interval_ticks();
        if let Some(driver) = (0..self.current.count).find(|&i| {
            !self.bridge.ai[i]
                && !race.racers[i].ended()
                && self.current.released_at[i].is_none()
                && self.grid_rank(i) * interval <= self.current.source_tick + interval.min(210)
        }) {
            return driver;
        }
        if self.current.released_at[current].is_none() || race.racers[current].ended() {
            return (0..self.current.count)
                .filter(|&i| self.current.released_at[i].is_some() && !race.racers[i].ended())
                .max_by_key(|&i| self.current.released_at[i])
                .or_else(|| {
                    (0..self.current.count)
                        .filter(|&i| self.current.released_at[i].is_none())
                        .min_by_key(|&i| self.grid_rank(i))
                })
                .unwrap_or(current);
        }
        current
    }

    pub fn skip_target(&self) -> Option<RaceSkip> {
        let race = self.race.as_ref().filter(|r| !r.complete())?;
        if self.playback.is_some()
            || self.network.is_some()
            || self.script.is_some()
            || self.rewinding()
            || self.resume_waiting
            || self.debug_control_active()
            || self.remaining() == 0
        {
            return None;
        }
        if !race.individual_starts() {
            if race.qualifying {
                return None;
            }
            let world = self.bridge.world().ok()?;
            let mut finished_player = false;
            let mut racing_ai = false;
            for (slot, racer) in race.racers.iter().enumerate() {
                if self.bridge.ai[slot] {
                    racing_ai |= !racer.ended();
                } else if racer.retired {
                    // Terminal damage holds the car still until the race ends.
                    finished_player = true;
                } else {
                    if !racer.complete()
                        || !reverserally_engine::physics::takeover::cooling_down(world, slot)
                    {
                        return None;
                    }
                    finished_player = true;
                }
            }
            return (finished_player && racing_ai).then_some(RaceSkip::Results);
        }
        let humans: Vec<_> = (0..self.current.count)
            .filter(|&i| !self.bridge.ai[i])
            .collect();
        if humans.is_empty() {
            return Some(RaceSkip::Results);
        }
        let interval = self.rally_interval_ticks();
        let mut next = None;
        for driver in humans {
            if race.racers[driver].ended() {
                continue;
            }
            if self.current.released_at[driver].is_some() {
                return None;
            }
            let rank = self.grid_rank(driver);
            let tick = (rank * interval).saturating_sub(interval.min(210));
            if race.elapsed_ticks >= tick {
                return None;
            }
            if next.is_none_or(|(_, previous)| tick < previous) {
                next = Some((driver, tick));
            }
        }
        Some(
            next.map_or(RaceSkip::Results, |(driver, tick)| RaceSkip::Countdown {
                driver,
                tick,
            }),
        )
    }

    /// A bounded chunk keeps cancellation and window events available. Never
    /// changes the fixed timestep, AI allocation, or the recorder's tick stream.
    pub fn advance_skip(&mut self, target: RaceSkip, count: usize) -> Result<bool> {
        for _ in 0..count {
            if self.skip_target() != Some(target) {
                return Ok(true);
            }
            self.advance(1, [[0; 4]; crate::bridge::MAX_PLAYERS])?;
        }
        Ok(self.skip_target() != Some(target))
    }
}
