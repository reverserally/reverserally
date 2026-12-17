use super::*;
use crate::{
    assets::{car, track::Track},
    physics::{
        ai_module, persistence, step,
        world::{IDS, Participant},
    },
};

fn aragon() -> World {
    let track = Track::decode(include_bytes!(
        "../../../../../assets/tracks/RR/Aragon.track"
    ))
    .unwrap();
    let car = car::decode_pack(include_bytes!(
        "../../../../../assets/cars/RR/ReverseRally.car"
    ))
    .unwrap()
    .remove(1);
    let roster: Vec<_> = IDS[..8]
        .iter()
        .map(|id| Participant {
            id: (*id).into(),
            car: car.clone(),
            skill: Some(100),
        })
        .collect();
    let mut world =
        World::construct(&track, &roster, 0, Default::default(), 0, Some(6), false).unwrap();
    ai_module::select(&mut world, &track, ai_module::AiModule::Gr2).unwrap();
    world
}

#[test]
fn forward_acquisition_ignores_crossings_behind_or_against_race_direction() {
    let route = Route::open(&[[0., 0.], [10., 10.]], &[[45., -2., 2.]; 2]).unwrap();
    let mut car = Vehicle {
        state: Default::default(),
        definition: Default::default(),
    };
    car.state.set_vec(0x58, [-10., 0., 5.]);
    car.state.set_vec(0x94, [1., 0., 0.]);
    let join = forward_join(&car, &route).unwrap();
    let p = route.position(join);
    assert!((p[0] - 5.).abs() < 1e-5 && (p[1] - 5.).abs() < 1e-5);
    car.state.set_vec(0x58, [20., 0., 5.]);
    assert!(forward_join(&car, &route).is_none());
    car.state.set_vec(0x94, [-1., 0., 0.]);
    assert!(forward_join(&car, &route).is_none());
    car.state.set_vec(0x94, [1., 0., 1.]);
    assert!(forward_join(&car, &route).is_none());
}

#[test]
fn aragon_eight_car_launch_joins_without_reversing_and_restores_complete_state() {
    let grid = aragon();
    for planning in [Planning::Full, Planning::Economy] {
        let mut world = grid.clone();
        world.gr2_ai.as_mut().unwrap().planning = planning;
        let keys = [[false; 4]; 8];
        let mut resumed = None;
        let mut joined = [false; 8];
        for tick in 0..700 {
            let before = [0, 75, 450].contains(&tick).then(|| world.clone());
            let mut events = None;
            assert_tick_prediction_budget(|| {
                events = Some(step::advance_observed(&mut world, &keys, None).unwrap());
            });
            for (slot, car) in world.cars.iter().enumerate() {
                assert!(
                    world.ai_applied[slot].unwrap().0 >= 0,
                    "{planning:?} slot {slot} reversed"
                );
                let ai = world.gr2_ai.as_ref().unwrap();
                joined[slot] |= !ai.drivers[slot].rejoin.active()
                    && ai.clearance(slot, &corridor::footprint(car)) >= -0.5;
            }
            if let Some(mut recorded) = before {
                step::advance_observed(&mut recorded, &keys, Some(&events.unwrap().decisions))
                    .unwrap();
                crate::assert_same_fields!(world, recorded);
            }
            if let Some(resumed) = &mut resumed {
                step::advance(resumed, &keys).unwrap();
            }
            if tick == 75 {
                let restored = persistence::restore_binary(&world, world.fields()).unwrap();
                crate::assert_same_fields!(world, restored);
                resumed = Some(restored);
            }
        }
        crate::assert_same_fields!(world, resumed.unwrap());
        assert!(
            joined.into_iter().all(|joined| joined),
            "{planning:?}: {joined:?}"
        );
        let ai = world.gr2_ai.as_ref().unwrap();
        for (slot, car) in world.cars.iter().enumerate() {
            assert!(
                !ai.drivers[slot].rejoin.active(),
                "{planning:?} slot {slot} never joined"
            );
            let velocity = car.state.vec(0x64);
            assert!(
                velocity[0].hypot(velocity[2]) > 5.,
                "{planning:?} slot {slot} stuck"
            );
            assert!(!world.recovery.cars[slot].ghost && !world.recovery.limited(slot, world.tick));
        }
    }
}
