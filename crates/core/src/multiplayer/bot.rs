//! Native AI decisions translated to human keys in an isolated scratch world.
//! Only key states leave this adapter; no AI state or physics writes are published.
use anyhow::{Result, ensure};
use reverserally_engine::{
    physics::{ai, math::*, records::Vehicle, rng::RandomState, vehicle, world::World},
    session::{observation::Controls, transport::RaceContext},
};

pub struct Driver {
    skill: u8,
    slot: usize,
    counter: u32,
    cursor: u32,
    lateral: u32,
    grip: f32,
    rng: RandomState,
    last_tick: Option<u64>,
    keys: Controls,
    steering: Steering,
}

#[derive(Default)]
struct Steering {
    direction: f32,
}

impl Steering {
    fn update(&mut self, requested: f32, error: Option<f32>, width: f32) -> f32 {
        // Native AI requests full left/right even for tiny line corrections.
        // Its error already predicts velocity/yaw and includes traffic offsets.
        // Release near the target; require a larger error to press again.
        // Large corner/recovery requests act immediately, without a time lag.
        self.direction = match error {
            Some(error) => {
                let threshold = if self.direction == requested {
                    0.15
                } else {
                    0.5
                } * width;
                if error.abs() > threshold {
                    requested
                } else {
                    0.
                }
            }
            None => requested,
        };
        self.direction
    }
}

impl Driver {
    pub fn new(world: &World, slot: usize, skill: u8, laps: u32) -> Result<Self> {
        ensure!((1..=100).contains(&skill), "Bot skill must be 1..100");
        ensure!(
            slot < world.cars.len() && world.skills[slot].is_none(),
            "Bot requires a human driver"
        );
        ensure!(world.ai_racing.len() >= 3, "Bot requires a racing line");
        ensure!(
            world.settings.fuel_use == 0 || laps > 0,
            "Fuelled test bots require a lap race"
        );
        ensure!(
            !world.settings.damage_enabled(),
            "Test bot requires damage disabled"
        );
        // This input adapter has no pit-route state. Admit only races estimated
        // to fit one tank with 20% distance reserve, then verify on the course.
        let fuel_budget =
            u64::from(world.settings.fuel_use) * u64::from(world.track_length) * u64::from(laps);
        ensure!(
            fuel_budget * 6 <= 65535 * 5,
            "Test bot race needs pit support; reduce fuel use or race distance"
        );
        Ok(Self {
            skill,
            slot,
            counter: 0,
            cursor: 0,
            lateral: 100,
            grip: 0.,
            rng: RandomState::from_seed(0x424f5400 + slot as u32).0,
            last_tick: None,
            keys: [0; 4],
            steering: Steering::default(),
        })
    }

    pub fn controls(&mut self, world: &World, race: &RaceContext) -> Result<Controls> {
        // Render calls, admission waits and stalled prediction must not advance
        // AI counters/RNG. A correction may briefly rewind the local tick.
        if self.last_tick.is_some_and(|tick| world.tick <= tick) {
            return Ok(self.keys);
        }
        let source = &world.cars[self.slot];
        let mut car = source.clone();
        let mut scratch = world.clone();
        scratch.contact_car = self.slot;
        scratch.rng = self.rng.clone();
        // Human-only physics does not update native AI lap counters each tick.
        // Supply race-manager progress to the private fuel decision instead.
        scratch.laps = race.laps;
        scratch.leader_lap = race.completed.iter().copied().max().unwrap_or(0);
        car.state.set_u16(0xd4, race.completed[self.slot]);
        car.state.raw[1] = 0; // Racing route; human countdown bytes are unrelated.
        car.state.set_u32(0x48, 0); // AI only on the disposable decision car.
        car.state.set_u32(0x4c, u32::from(self.skill));
        car.state.set_u32(0xc, self.counter);
        car.state.set_u32(0x50, self.cursor);
        car.state.set_u32(0x54, self.lateral);
        car.state.set(0xcc, self.grip);
        let traffic = ai::nearby(&world.cars);
        // Reuse native tyre/surface load preparation and grip estimation too.
        // Its force/righting writes affect only `car` and are discarded below.
        let mut steering_error = None;
        let output = vehicle::before_world(&mut car, &mut scratch, [false; 4], |v, w| {
            let (decision, error) =
                ai::decide_with_steering_error(v, &traffic[..world.cars.len()], self.slot, w)?;
            steering_error = error;
            Ok(decision)
        })?;
        ensure!(
            car.state.raw[1] == 0,
            "Test bot requested unsupported pit routing"
        );
        self.counter = car.state.u32(0xc);
        self.cursor = car.state.u32(0x50);
        self.lateral = car.state.u32(0x54);
        self.grip = car.state.get(0xcc);
        self.rng = scratch.rng;
        self.last_tick = Some(world.tick);
        let (action, steer) = output.ai.expect("Scratch car has AI controller");
        self.keys = human_keys(
            source,
            action,
            self.steering
                .update(steer, steering_error, source.param(0x10)),
        );
        Ok(self.keys)
    }
}

fn human_keys(car: &Vehicle, action: i32, mut steer: f32) -> Controls {
    let velocity = car.state.vec(0x64);
    let speed_squared = xyz(velocity, velocity);
    let forward_speed = xyz(velocity, car.basis(2));
    // Native AI steering means nose direction; human steering reverses when
    // backing up. Match vehicle::steering_turn, including lateral velocity.
    if (speed_squared - forward_speed * forward_speed) * 0.2 + forward_speed < 0. {
        steer = -steer;
    }
    [
        u8::from(action == 100),
        // AI 1 coasts, 0 brakes to rest, -100 explicitly reverses. Human brake
        // also reverses, so release it near rest for the AI's stop decision.
        u8::from(action == -100 || (action == 0 && forward_speed > 2. / 9.25)),
        u8::from(steer > 0.),
        u8::from(steer < 0.),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use reverserally_engine::session::{
        Session,
        observation::{Frame, MAX_PLAYERS},
        transport::StepRequest,
    };
    use serde_json::json;

    #[derive(Default)]
    struct HeadingMotion {
        travel: [f64; 4],
        reversals: [u32; 4],
        last_turn: [i8; 4],
    }

    impl HeadingMotion {
        fn observe(&mut self, before: &Frame, after: &Frame, race: &crate::race::Session) {
            for (i, racer) in race.racers.iter().enumerate() {
                if racer.complete() || after.source_tick < 300 {
                    continue;
                }
                let a = before.cars[i].values;
                let b = after.cars[i].values;
                let angle = b[17].atan2(b[15]) - a[17].atan2(a[15]);
                let degrees = angle.sin().atan2(angle.cos()).to_degrees();
                self.travel[i] += degrees.abs();
                if degrees.abs() > 0.01 {
                    let sign = if degrees > 0. { 1 } else { -1 };
                    if self.last_turn[i] != 0 && sign != self.last_turn[i] {
                        self.reversals[i] += 1;
                    }
                    self.last_turn[i] = sign;
                }
            }
        }
    }

    fn fixture() -> (
        Session,
        reverserally_engine::session::Launch,
        std::path::PathBuf,
    ) {
        fixture_with_consumables(3, 0, 0)
    }

    fn fixture_with_consumables(
        laps: u32,
        fuel_use: u8,
        tyre_wear: u8,
    ) -> (
        Session,
        reverserally_engine::session::Launch,
        std::path::PathBuf,
    ) {
        let root = std::path::PathBuf::from(env!("GAME_ROOT"));
        let dir = std::env::temp_dir().join(format!(
            "rr-ai-input-bots-{}",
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
        std::fs::write(dir.join("roster.json"), serde_json::to_vec(&(0..4).map(|i| json!({"car":"car.car","car_index":0,"controller":"human","input_slot":i})).collect::<Vec<_>>()).unwrap()).unwrap();
        let mut settings: serde_json::Value =
            reverserally_engine::settings::default_value().unwrap();
        settings["consumables"]["fuel_use"] = json!(fuel_use);
        settings["consumables"]["tyre_wear"] = json!(tyre_wear);
        std::fs::write(
            dir.join("settings.json"),
            serde_json::to_vec(&settings).unwrap(),
        )
        .unwrap();
        let options = json!({"roster":dir.join("roster.json"),"track":dir.join("track.trk"),"palette":dir.join("palette.pal"),"laps":laps,"extended_starting_grid":true,"settings_file":dir.join("settings.json")});
        let session = Session::new(&options, &dir).unwrap();
        let (launch, _) = session.launch(&options).unwrap();
        (session, launch, dir)
    }

    #[test]
    fn ai_decisions_leave_the_source_world_untouched_and_do_not_repeat_per_render() {
        let (session, ready, dir) = fixture();
        let race = crate::race::Session::new(
            &ready.track,
            3,
            &Frame::from_world(&session.world).unwrap(),
            session.world.ids.clone(),
        )
        .unwrap();
        let context = race.ai_context_typed(0);
        let before = session.checkpoint().unwrap();
        let mut bot = Driver::new(&session.world, 0, 100, 3).unwrap();
        let keys = bot.controls(&session.world, &context).unwrap();
        let counter = bot.counter;
        let rng = bot.rng.cursor;
        let steering_direction = bot.steering.direction;
        for _ in 0..20 {
            assert_eq!(keys, bot.controls(&session.world, &context).unwrap());
        }
        assert_eq!(counter, bot.counter);
        assert_eq!(rng, bot.rng.cursor);
        assert_eq!(steering_direction, bot.steering.direction);
        assert_eq!(before, session.checkpoint().unwrap());
        let mut car = session.world.cars[0].clone();
        car.state.set_vec(0x64, scale(car.basis(2), -5.));
        assert_eq!(human_keys(&car, -100, 1.), [0, 1, 0, 1]);
        car.state.set_vec(0x64, [0.; 3]);
        assert_eq!(human_keys(&car, 0, 0.), [0; 4]);
        assert_eq!(human_keys(&car, 1, 1.), [0, 0, 1, 0]);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn ai_input_bots_race_kaward_at_competitive_pace() {
        drive_race(false);
    }

    #[test]
    fn ai_input_bots_finish_after_a_side_impact() {
        drive_race(true);
    }

    #[test]
    fn six_laps_with_fuel_and_tyres_consume_resources_without_pits() {
        let (mut session, ready, dir) = fixture_with_consumables(6, 20, 20);
        let mut before = Frame::from_world(&session.world).unwrap();
        let mut race =
            crate::race::Session::new(&ready.track, 6, &before, session.world.ids.clone()).unwrap();
        let mut bots: Vec<_> = (0..4)
            .map(|i| Driver::new(&session.world, i, 100, 6).unwrap())
            .collect();
        let mut motion = HeadingMotion::default();
        for _ in 0..18000 {
            let mut inputs = [[0; 4]; MAX_PLAYERS];
            for (i, bot) in bots.iter_mut().enumerate() {
                inputs[i] = bot
                    .controls(&session.world, &race.ai_context_typed(session.tick))
                    .unwrap();
            }
            let batch = session
                .step_native(StepRequest {
                    id: session.tick + 1,
                    tick: session.tick,
                    generation: 0,
                    controls: &[inputs],
                    race_context: None,
                    recover: &[],
                })
                .unwrap();
            let after = batch.states[0];
            motion.observe(&before, &after, &race);
            race.observe(session.tick, &before, &after);
            before = after;
            if race.complete() {
                break;
            }
        }
        assert!(
            race.racers
                .iter()
                .all(|r| r.complete() && r.lap_ticks.len() == 6)
        );
        eprintln!(
            "Six lap motion: travel={:?}, reversals={:?}, laps={:?}",
            motion.travel,
            motion.reversals,
            race.racers.iter().map(|r| &r.lap_ticks).collect::<Vec<_>>()
        );
        assert!(motion.reversals.iter().all(|&n| n < 450));
        assert!(motion.travel.iter().all(|&degrees| degrees < 7200.));
        assert!(
            race.racers
                .iter()
                .all(|r| r.elapsed_ticks < 10000 && r.lap_ticks.iter().all(|&t| t < 1800)),
            "Worn tyres must retain competitive pace through every corner"
        );
        for car in &session.world.cars {
            assert!(
                (1..65535).contains(&car.state.u16(0xe0)),
                "Fuel must be consumed without running dry"
            );
            assert!(car.state.u16(0xde) < 65535, "Tyres must wear");
        }
        let mut unsupported = session.world.clone();
        unsupported.settings.fuel_use = 100;
        assert!(Driver::new(&unsupported, 0, 100, 6).is_err());
        std::fs::remove_dir_all(dir).unwrap();
    }

    fn drive_race(impact: bool) {
        let (mut session, ready, dir) = fixture();
        let mut before = Frame::from_world(&session.world).unwrap();
        let mut race =
            crate::race::Session::new(&ready.track, 3, &before, session.world.ids.clone()).unwrap();
        let mut bots: Vec<_> = (0..4)
            .map(|i| Driver::new(&session.world, i, 100, 3).unwrap())
            .collect();
        let mut contacts_after_impact = 0;
        let mut motion = HeadingMotion::default();
        for tick in 0..9000 {
            if impact && tick == 800 {
                // Arrange a reproducible side impact after launch. Only this
                // fixture places cars; the adapter never writes the live world.
                let car = session.world.cars[0].clone();
                let right = car.basis(0);
                let other = &mut session.world.cars[1];
                let offset = scale(right, car.param(0x10) * 1.5);
                other.state.set_vec(0x58, add(car.state.vec(0x58), offset));
                other
                    .state
                    .set_vec(0x64, sub(car.state.vec(0x64), scale(right, 10.)));
                for i in 0..3 {
                    other.state.set_vec(0x7c + 12 * i, car.basis(i));
                }
                for i in 0..4 {
                    other.set_point(i, add(car.point(i), offset));
                }
                before = Frame::from_world(&session.world).unwrap();
            }
            let mut inputs = [[0; 4]; MAX_PLAYERS];
            for (i, bot) in bots.iter_mut().enumerate() {
                inputs[i] = bot
                    .controls(&session.world, &race.ai_context_typed(session.tick))
                    .unwrap();
            }
            let batch = session
                .step_native(StepRequest {
                    id: session.tick + 1,
                    tick: session.tick,
                    generation: 0,
                    controls: &[inputs],
                    race_context: None,
                    recover: &[],
                })
                .unwrap();
            assert!(
                batch
                    .events
                    .iter()
                    .all(|e| e.decisions.iter().all(Option::is_none)
                        && e.auto_recover.is_empty()
                        && e.recover.is_empty())
            );
            if impact && tick >= 800 {
                contacts_after_impact +=
                    batch.events.iter().map(|e| e.contacts.len()).sum::<usize>();
            }
            let after = batch.states[0];
            motion.observe(&before, &after, &race);
            race.observe(session.tick, &before, &after);
            before = after;
            if race.complete() {
                break;
            }
        }
        eprintln!(
            "AI input bot laps: {:?}",
            race.racers.iter().map(|r| &r.lap_ticks).collect::<Vec<_>>()
        );
        eprintln!(
            "Heading motion: impact={impact}, travel={:?}, reversals={:?}",
            motion.travel, motion.reversals
        );
        // Before steering stabilization these races produced 247–422 yaw
        // reversals per car. Bound actual motion, not just input changes;
        // also bound travel so slower, larger weaving cannot pass unnoticed.
        assert!(motion.reversals.iter().all(|&n| n < 220));
        assert!(motion.travel.iter().all(|&degrees| degrees < 3500.));
        assert!(session.world.skills.iter().all(Option::is_none));
        assert!(
            !impact || contacts_after_impact > 0,
            "Fixture must exercise car contact"
        );
        assert!(
            race.racers
                .iter()
                .all(|r| r.complete() && r.lap_ticks.len() == 3),
            "All bots must finish three laps"
        );
        assert!(
            impact
                || race
                    .racers
                    .iter()
                    .all(|r| r.lap_ticks.iter().skip(1).all(|&t| t < 1800)),
            "Flying laps must be below 18 seconds"
        );
        std::fs::remove_dir_all(dir).unwrap();
    }
}
