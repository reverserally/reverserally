use super::*;
use crate::{
    assets::{car, track::Track},
    physics::{ai_module, persistence, step, world::Participant},
};

fn world(reverse: bool) -> World {
    let mut track = Track::decode(include_bytes!(
        "../../../../../assets/tracks/RR/Aragon.track"
    ))
    .unwrap();
    if reverse {
        track.reverse().unwrap();
    }
    let car = car::decode_pack(include_bytes!(
        "../../../../../assets/cars/RR/ReverseRally.car"
    ))
    .unwrap()
    .remove(1);
    let mut world = World::construct(
        &track,
        &[Participant {
            id: "Player".into(),
            car,
            skill: Some(100),
        }],
        0,
        Default::default(),
        0,
        Some(3),
        false,
    )
    .unwrap();
    ai_module::select(&mut world, &track, ai_module::AiModule::Gr2).unwrap();
    world
}

#[test]
fn cooldown_coasts_accelerates_and_clears_racing_intent_in_both_directions() {
    for reverse in [false, true] {
        let base = world(reverse);
        let route = base.gr2_ai.as_ref().unwrap().route.clone();
        let mut racing_faster = false;
        for sample in route.samples.iter().step_by(20) {
            for speed in [0., 25.] {
                let mut world = base.clone();
                let mut v = world.cars[0].clone();
                let [x, z] = sample.position;
                let [tx, tz] = sample.tangent;
                let y = world.heightmap.height([x, 0., z], false) + v.param(0x14);
                v.state.set_vec(0x58, [x, y, z]);
                v.state.set_vec(0x64, [tx * speed, 0., tz * speed]);
                v.state.set_vec(0x7c, [tz, 0., -tx]);
                v.state.set_vec(0x88, [0., 1., 0.]);
                v.state.set_vec(0x94, [tx, 0., tz]);
                world.cars[0] = v.clone();
                let mut racing = world.clone();
                decide_racing(&mut v.clone(), 0, &mut racing, 1., true).unwrap();
                racing_faster |=
                    racing.gr2_ai.as_ref().unwrap().drivers[0].target_speed > COOLDOWN_SPEED;

                v.state.raw[2] = 2;
                world.cars[0] = v.clone();
                let d = &mut world.gr2_ai.as_mut().unwrap().drivers[0];
                d.traffic_lane = 3.;
                d.traffic_target = Some(1);
                d.passing_side = 1.;
                d.traffic_attack = true;
                d.defending = true;
                let mut mistake =
                    serde_json::to_value(consistency::State::new(0, 7, 0).unwrap()).unwrap();
                mistake["mistake"] = serde_json::json!("LateBraking");
                mistake["until"] = serde_json::json!(1000);
                mistake["severity"] = serde_json::json!(1.);
                let rng = mistake["rng"].clone();
                d.consistency = serde_json::from_value(mistake).unwrap();
                let mut controls = None;
                let forecasts = planner::count_steps(|| {
                    controls = Some(decide(&mut v, 0, &mut world).unwrap());
                });
                assert_eq!(forecasts, 0, "Cooldown must skip racing forecasts");
                assert_eq!(controls.unwrap().0, if speed == 0. { 100 } else { 1 });
                let d = &world.gr2_ai.as_ref().unwrap().drivers[0];
                assert!(d.target_speed > 0. && d.target_speed <= COOLDOWN_SPEED);
                assert_eq!(d.consistency.active(world.tick), consistency::Mistake::None);
                assert_eq!(serde_json::to_value(&d.consistency).unwrap()["rng"], rng);
                assert!(!d.traffic_attack && !d.defending && d.traffic_target.is_none());
                assert_eq!(d.traffic_lane, 0.);
                assert_eq!(d.passing_side, 0.);
                assert_eq!(d.rejoin, rejoin::State::default());
                assert_eq!(d.pit.phase, pit::Phase::Racing);
            }
        }
        assert!(racing_faster, "Unfinished cars retain racing pace");
    }
}

#[test]
fn cooldown_keeps_circulating_and_restores_the_complete_world() {
    for reverse in [false, true] {
        let mut world = world(reverse);
        world.cars[0].state.raw[2] = 2;
        let mut progress = 0.;
        let mut previous: Option<f32> = None;
        let mut resumed = None;
        let mut top_speed: f32 = 0.;
        for tick in 0..16_000 {
            let before = (tick == 600).then(|| world.clone());
            let event = step::advance_observed(&mut world, &[[false; 4]], None).unwrap();
            if let Some(mut replay) = before {
                step::advance_observed(&mut replay, &[[false; 4]], Some(&event.decisions)).unwrap();
                crate::assert_same_fields!(world, replay);
                resumed = Some(persistence::restore_binary(&world, world.fields()).unwrap());
            } else if tick < 700
                && let Some(other) = &mut resumed
            {
                step::advance(other, &[[false; 4]]).unwrap();
                crate::assert_same_fields!(world, other);
            }
            let ai = world.gr2_ai.as_ref().unwrap();
            let d = &ai.drivers[0];
            assert!(d.target_speed > 0. && d.target_speed <= COOLDOWN_SPEED);
            let velocity = world.cars[0].state.vec(0x64);
            top_speed = top_speed.max(velocity[0].hypot(velocity[2]));
            if let Some(p) = previous {
                let delta = (d.progress - p + ai.route.length * 0.5).rem_euclid(ai.route.length)
                    - ai.route.length * 0.5;
                progress += delta;
            }
            previous = Some(d.progress);
            assert_eq!(world.cars[0].state.raw[2], 2);
            assert_eq!(
                world.cars[0].state.u16(0xd4),
                0,
                "Cooldown adds no race laps"
            );
            // One full lap after the restored stretch is enough.
            if tick >= 700 && progress > ai.route.length {
                break;
            }
        }
        let ai = world.gr2_ai.as_ref().unwrap();
        assert!(
            progress > ai.route.length,
            "Finished AI must drive a full cooldown lap: {progress}/{} (reverse={reverse})",
            ai.route.length
        );
        assert!((16. ..19.).contains(&top_speed), "{top_speed} m/s");
    }
}
