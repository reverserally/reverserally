use super::*;
use crate::{
    assets::{car, track::Track},
    physics::{
        ai_module, persistence, step,
        world::{IDS, Participant},
    },
    settings::ForceObjectStyle,
};

fn aragon(planning: Planning) -> World {
    thread_local! {
        // GR2 route preparation is slow: every case clones one posed world.
        static POSED: World = aragon_pose();
    }
    let mut world = POSED.with(World::clone);
    world.gr2_ai.as_mut().unwrap().planning = planning;
    world
}

fn aragon_pose() -> World {
    let track = Track::decode_with_object_style(
        include_bytes!("../../../../../assets/tracks/RR/Aragon.track"),
        ForceObjectStyle::Gr1,
    )
    .unwrap();
    let car = car::decode_pack(include_bytes!(
        "../../../../../assets/cars/RR/ReverseRally.car"
    ))
    .unwrap()
    .remove(1);
    let participants: Vec<_> = IDS[..8]
        .iter()
        .map(|id| Participant {
            id: (*id).into(),
            car: car.clone(),
            skill: (*id != IDS[0]).then_some(100),
        })
        .collect();
    let mut world =
        World::construct(&track, &participants, 0, Default::default(), 0, None, false).unwrap();
    ai_module::select(&mut world, &track, ai_module::AiModule::Gr2).unwrap();
    world.tick = 3000;
    step::advance(&mut world, &[[false; 4]; 8]).unwrap();
    world.observe_scenery = true;
    world
}

fn traffic_release_world(planning: Planning, along: Option<f32>) -> World {
    let mut world = aragon(planning);
    for (i, car) in world.cars.iter_mut().enumerate() {
        if i != 4 {
            car.state.set_vec(0x58, [5. + i as f32 * 3., 100., 5.]);
        }
    }
    if let Some(along) = along {
        let ai = world.gr2_ai.as_ref().unwrap();
        let driver = &ai.drivers[4];
        let route = ai.route_for(4);
        let sample = route.sample(driver.progress + along);
        let p = route.position(driver.progress + along);
        let tangent = sample.tangent;
        let offset = driver.lateral_error
            + if along == 0. {
                world.cars[4].param(0x10) * 2. + 0.2
            } else {
                0.
            };
        let mut follower = world.cars[4].clone();
        follower.state.set_u32(0x48, 1);
        follower.state.set_u32(0x4c, 0);
        follower.state.set_vec(
            0x58,
            [
                p[0] + tangent[1] * offset,
                follower.state.vec(0x58)[1],
                p[1] - tangent[0] * offset,
            ],
        );
        let velocity = follower.state.vec(0x64);
        let speed = velocity[0].hypot(velocity[2]) * if along > 0. { 0.5 } else { 1. };
        follower
            .state
            .set_vec(0x64, [tangent[0] * speed, 0., tangent[1] * speed]);
        world.cars[0] = follower;
    }
    world
}

#[test]
fn completed_traffic_exchange_restores_clear_road_controls_and_complete_world() {
    for planning in [Planning::Full, Planning::Economy] {
        for along in [None, Some(-4.), Some(-8.), Some(-25.), Some(90.)] {
            let mut clear = traffic_release_world(planning, along);
            let mut stale = clear.clone();
            let d = &mut stale.gr2_ai.as_mut().unwrap().drivers[4];
            d.traffic_lane = -3.5;
            d.traffic_offset = -3.5;
            d.traffic_active = true;
            d.traffic_tracking = true;
            d.traffic_attack = true;
            d.traffic_target = Some(0);
            d.passing_side = -1.;
            d.defending = true;
            for propose in [false, true] {
                let g = traffic::guide(&stale.cars[4], 4, &stale, propose, true);
                assert!(!g.active && g.offset == 0. && g.lane == 0., "{g:?}");
                assert!(g.target.is_none() && !g.defending);
            }
            let keys = [[false; 4]; 8];
            let before = stale.clone();
            let events = step::advance_observed(&mut stale, &keys, None).unwrap();
            step::advance(&mut clear, &keys).unwrap();
            crate::assert_same_fields!(clear, stale, "{planning:?}, {along:?}");
            let d = &stale.gr2_ai.as_ref().unwrap().drivers[4];
            assert!(!d.traffic_tracking && !d.traffic_active && !d.traffic_attack);
            let mut recorded = before;
            step::advance_observed(&mut recorded, &keys, Some(&events.decisions)).unwrap();
            crate::assert_same_fields!(stale, recorded);
            let mut restored = persistence::restore_binary(&stale, stale.fields()).unwrap();
            for _ in 0..24 {
                assert_tick_prediction_budget(|| {
                    step::advance(&mut stale, &keys).unwrap();
                });
                step::advance(&mut clear, &keys).unwrap();
                step::advance(&mut restored, &keys).unwrap();
                crate::assert_same_fields!(clear, stale);
                crate::assert_same_fields!(restored, stale);
            }
        }
    }
}

#[test]
fn current_traffic_keeps_avoidance_after_a_previous_exchange() {
    for planning in [Planning::Full, Planning::Economy] {
        for along in [0., 8.] {
            let mut world = traffic_release_world(planning, Some(along));
            let d = &mut world.gr2_ai.as_mut().unwrap().drivers[4];
            d.traffic_lane = -3.5;
            d.traffic_offset = -3.5;
            d.traffic_tracking = true;
            for propose in [false, true] {
                let g = traffic::guide(&world.cars[4], 4, &world, propose, true);
                assert!(g.active, "{planning:?}, {along}, {g:?}");
                assert_ne!(g.offset, 0.);
                if along == 0. {
                    assert!(g.overlap, "{g:?}");
                }
            }
            assert_planner_isolated(&world, 4);
        }
    }
}
