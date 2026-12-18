//! Reuse the ordinary race manager privately during speculative native AI steps.
use anyhow::Result;
use reverserally_engine::session::{observation::Frame, transport::RaceContext};
use reverserally_net::lan::prediction::PredictedRace;

struct Race(crate::race::Session);

pub(super) fn restore(bytes: &[u8], ids: &[String]) -> Result<Box<dyn PredictedRace>> {
    let race: super::NetworkSnapshot = reverserally_engine::recording::decode_typed(bytes)?;
    Ok(Box::new(Race(race.restore(ids)?)))
}

impl PredictedRace for Race {
    fn context(&self, tick: u64) -> RaceContext {
        self.0.ai_context_typed(tick)
    }
    fn observe(&mut self, tick: u64, before: &Frame, after: &Frame) {
        self.0.observe(tick, before, after);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::race::recording::NetworkSnapshot;
    use reverserally_engine::{
        recording::Schema,
        session::{Session, observation::MAX_PLAYERS, transport::StepRequest},
    };
    use reverserally_net::lan::{
        prediction::{Authority, Prediction},
        state::State,
    };
    use serde_json::{Value, json};

    #[test]
    fn native_ai_prediction_restores_exactly_and_holds_host_ai_controls() {
        prediction_case(2);
    }

    #[test]
    fn a_full_grid_of_host_ai_restores_exactly_and_holds_controls() {
        prediction_case(reverserally_net::lan::CAR_LIMIT);
    }

    /// The guest drives car 1; native AI drives every other car. One
    /// prediction restores every host tick and must equal the host world;
    /// another restores 100 ms old images, replaying with host AI controls
    /// held, and must stay close to the host.
    fn prediction_case(cars: usize) {
        let root = std::path::PathBuf::from(env!("GAME_ROOT"));
        let dir = std::env::temp_dir().join(format!(
            "rr-ai-prediction-{}",
            reverserally_engine::profiles::new_id()
        ));
        std::fs::create_dir(&dir).unwrap();
        for (source, target) in [
            ("assets/cars/RR/ReverseRally.car", "car.car"),
            ("assets/tracks/RR/kaward.trk", "track.trk"),
            ("assets/palettes/RR/ReverseRally.pal", "palette.pal"),
        ] {
            std::fs::copy(root.join(source), dir.join(target)).unwrap();
        }
        let roster: Vec<_> = (0..cars)
            .map(|slot| {
                if slot == 1 {
                    json!({"car":"car.car","car_index":0,"controller":"human"})
                } else {
                    json!({"car":"car.car","car_index":0,"controller":"ai","skill":80})
                }
            })
            .collect();
        std::fs::write(
            dir.join("roster.json"),
            serde_json::to_vec(&roster).unwrap(),
        )
        .unwrap();
        let options = json!({"roster":dir.join("roster.json"),"track":dir.join("track.trk"),"palette":dir.join("palette.pal"),"laps":1,"no_scenery":true,"extended_starting_grid":cars > 6});
        let mut host = Session::new(&options, &dir).unwrap();
        assert_eq!(host.world.cars.len(), cars);
        if cars == 2 {
            let mut position = host.world.cars[0].state.vec(0x58);
            position[0] += 0.4;
            host.world.cars[1].state.set_vec(0x58, position);
            host.world.cars[1].state.set_vec(0x64, [-5., 0., 0.]);
        }
        host.world.tick = 1;
        let initial = Frame::from_world(&host.world).unwrap();
        let (launch, _) = host.launch(&options).unwrap();
        let mut race =
            crate::race::Session::new(&launch.track, 1, &initial, host.world.ids.clone()).unwrap();
        let schema = Schema::new(&host.world);
        let roster =
            reverserally_engine::recording::Roster::from_drivers(&launch.metadata.roster).unwrap();
        let projection = State::new(&host.world).unwrap();
        let predictor = || {
            Prediction::with_race(
                Session::from_checkpoint(host.checkpoint().unwrap(), &json!({})).unwrap(),
                1,
                &reverserally_engine::recording::encode_typed(
                    &NetworkSnapshot::capture(&race).unwrap(),
                )
                .unwrap(),
                restore,
            )
            .unwrap()
        };
        let (mut exact, mut held) = (predictor(), predictor());
        let authority = |tick, acknowledged| Authority {
            tick,
            acknowledged,
            controls: vec![[0; 4]; cars],
            racing: true,
            start_lead: 0,
        };
        let first = projection
            .capture(&host.world, &NetworkSnapshot::capture(&race).unwrap(), None)
            .unwrap();
        let expanded = projection.expand(&first).unwrap();
        for prediction in [&mut exact, &mut held] {
            prediction
                .reconcile(&schema, &expanded, Some(first.rasters()), authority(1, 0))
                .unwrap();
        }
        let mut previous = Some(first);
        let mut contacts = 0;
        let mut saved = None;
        let mut error = [0f64; 2];
        for sequence in 1..=120 {
            let keys = [1, 0, u8::from(sequence > 60), 0];
            exact.predict(sequence, keys).unwrap();
            held.predict(sequence, keys).unwrap();
            let before = Frame::from_world(&host.world).unwrap();
            let mut controls = [[0; 4]; MAX_PLAYERS];
            controls[1] = keys;
            let context = race.ai_context_typed(host.tick);
            let batch = host
                .step_native(StepRequest {
                    id: host.tick + 1,
                    tick: host.tick,
                    generation: 0,
                    controls: &[controls],
                    race_context: Some(&context),
                    recover: &[],
                })
                .unwrap();
            contacts += batch.events[0].contacts.len();
            race.observe(
                host.world.tick,
                &before.recovery_before_native(&batch.states[0], &batch.events[0]),
                &batch.states[0],
            );
            let image = projection
                .capture(
                    &host.world,
                    &NetworkSnapshot::capture(&race).unwrap(),
                    previous.as_ref(),
                )
                .unwrap();
            let expanded = projection.expand(&image).unwrap();
            let observation = schema
                .observe_paged::<Option<NetworkSnapshot>>(
                    &expanded,
                    image.rasters(),
                    &roster,
                    host.world.tick,
                    host.generation,
                )
                .unwrap();
            let displayed = observation.race.unwrap().restore(&host.world.ids).unwrap();
            assert_eq!(
                reverserally_engine::recording::encode_typed(&displayed).unwrap(),
                reverserally_engine::recording::encode_typed(&race).unwrap(),
                "Typed display lost race state at sequence {sequence}"
            );
            // The predicted world at the host's tick, before any restore.
            for (car, worst) in [1, 0].into_iter().zip(&mut error) {
                let (a, b) = (
                    held.world().cars[car].state.vec(0x58),
                    host.world.cars[car].state.vec(0x58),
                );
                let distance = (0..3)
                    .map(|i| f64::from(a[i] - b[i]).powi(2))
                    .sum::<f64>()
                    .sqrt();
                *worst = worst.max(distance);
            }
            // Restoring the newest image with nothing pending is the host world.
            assert_eq!(
                exact
                    .reconcile(
                        &schema,
                        &expanded,
                        Some(image.rasters()),
                        authority(host.world.tick, sequence)
                    )
                    .unwrap(),
                0
            );
            assert_eq!(
                schema.capture(exact.world(), &Value::Null).unwrap(),
                schema.capture(&host.world, &Value::Null).unwrap(),
                "sequence {sequence}"
            );
            if sequence % 20 == 10 {
                saved = Some((expanded, image.clone(), host.world.ai_applied.clone()));
            }
            if sequence % 20 == 0 {
                let (expanded, image, applied) = saved.take().unwrap();
                assert_eq!(
                    held.reconcile(
                        &schema,
                        &expanded,
                        Some(image.rasters()),
                        authority(sequence - 9, sequence - 10)
                    )
                    .unwrap(),
                    10
                );
                assert_eq!(held.world().tick, host.world.tick);
                // Replayed host AI cars applied their held controls; only the
                // guest's own car ran from fresh input.
                for (slot, applied) in applied.iter().enumerate() {
                    if slot != 1 && !held.world().retired(slot) {
                        assert_eq!(held.world().ai_applied[slot], *applied, "car {slot}");
                    }
                }
            }
            previous = Some(image);
        }
        // Up to 300 ms of held controls; measured 0.53 m and 1.07 m.
        assert!(
            error.iter().all(|&e| e < 2.),
            "{cars} cars: held-AI prediction drifted {error:?} m"
        );
        assert!(
            cars > 2 || contacts > 0,
            "AI/contact fixture never contacted"
        );
        assert!(host.world.ai_applied[0].is_some());
        std::fs::remove_dir_all(dir).unwrap();
    }
}
