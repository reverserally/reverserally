use super::*;
use crate::{
    assets::car,
    physics::{ai_module, math::*, persistence, step, world::Participant},
};

pub(super) fn pose(world: &mut World, slot: usize, x: f32, offset: f32, speed: f32) {
    let car = &mut world.cars[slot];
    let p = [x, car.param(0x14), 128. - offset];
    let right = [0., 0., -1.];
    let up = [0., 1., 0.];
    let forward = [1., 0., 0.];
    car.state.set_vec(0x58, p);
    car.state.set_vec(0x64, [speed, 0., 0.]);
    car.state.set_vec(0x70, [0.; 3]);
    car.state.set_vec(0x7c, right);
    car.state.set_vec(0x88, up);
    car.state.set_vec(0x94, forward);
    car.state.raw[0xe4..0xe8].fill(0);
    car.state.set(0xb4, 0.);
    for wheel in 0..4 {
        let local = car.wheel(wheel);
        let mut contact = add(
            add(add(p, scale(right, local[0])), scale(up, local[1])),
            scale(forward, local[2]),
        );
        contact[1] = 0.;
        car.set_point(wheel, contact);
        car.state.set(0xa4 + wheel * 4, 0.25);
    }
    let ai = world.gr2_ai.as_mut().unwrap();
    let route = if slot == 0 {
        &ai.route
    } else {
        &ai.other_routes[slot - 1]
    };
    track_position(car, route, &mut ai.drivers[slot]);
}

fn aragon_pair() -> World {
    let track = Track::decode(include_bytes!(
        "../../../../../assets/tracks/RR/Aragon.track"
    ))
    .unwrap();
    let car = car::decode_pack(include_bytes!(
        "../../../../../assets/cars/RR/ReverseRally.car"
    ))
    .unwrap()
    .remove(5);
    let roster = [
        Participant {
            id: "Player".into(),
            car: car.clone(),
            skill: Some(100),
        },
        Participant {
            id: "Jukka da Kre".into(),
            car,
            skill: None,
        },
    ];
    let mut world =
        World::construct(&track, &roster, 0, Default::default(), 0, None, false).unwrap();
    ai_module::select(&mut world, &track, ai_module::AiModule::Gr2).unwrap();
    world
}

pub(super) fn straight(planning: Planning, offset: f32) -> World {
    thread_local! {
        // GR2 route preparation is slow and its route is replaced below:
        // every call starts from one selected world.
        static SELECTED: World = aragon_pair();
    }
    let mut world = SELECTED.with(World::clone);
    world.tick = 5001;
    world.heightmap.samples.fill(0);
    world.material.fill(2);
    world.objects = Vec::new().into();
    world.observe_scenery = true;
    let mut route = Route::open(&[[20., 128.], [235., 128.]], &[[90., -10., 10.]; 2]).unwrap();
    route.limits = [60., 22., 18.];
    for s in &mut route.samples {
        s.cut_room = [4.; 2];
        s.passing_room = [4.; 2];
        s.clearance = 8.;
    }
    let ai = world.gr2_ai.as_mut().unwrap();
    ai.planning = planning;
    ai.route = route.into();
    ai.other_routes[0] = ai.route.clone();
    ai.drivers[0].pace = 1.;
    ai.drivers[0].traffic_settled = 50;
    pose(&mut world, 0, 90., offset, 50.);
    pose(&mut world, 1, 94., 0., 40.);
    world
}

#[test]
fn overlap_at_a_legal_offset_keeps_passing_speed_and_complete_world() {
    for planning in [Planning::Full, Planning::Economy] {
        for offset in [-3., 3.] {
            let mut world = straight(planning, offset);
            let mut restored = None;
            let mut passed = false;
            for tick in 0..100 {
                let keys = [[false; 4]; 2];
                let before = (tick == 5).then(|| world.clone());
                let mut events = None;
                assert_tick_prediction_budget(|| {
                    events = Some(step::advance_observed(&mut world, &keys, None).unwrap());
                });
                if tick < 10 {
                    let d = &world.gr2_ai.as_ref().unwrap().drivers[0];
                    assert_eq!(
                        world.ai_applied[0].unwrap().0,
                        100,
                        "{planning:?}, offset {offset}, tick {tick}, {d:?}"
                    );
                    assert!(d.target_speed > 55.);
                }
                let ai = world.gr2_ai.as_ref().unwrap();
                assert!(ai.clearance(0, &corridor::footprint(&world.cars[0])) > 0.);
                assert!(world.scenery_contacts.is_empty());
                assert!(
                    events.as_ref().unwrap().contacts.is_empty(),
                    "{planning:?}, offset {offset}, tick {tick}, AI {:?}, human {:?}, driver {:?}",
                    world.cars[0].state.vec(0x58),
                    world.cars[1].state.vec(0x58),
                    world.gr2_ai.as_ref().unwrap().drivers[0]
                );
                passed |= world.cars[0].state.vec(0x58)[0] > world.cars[1].state.vec(0x58)[0] + 5.;
                if let Some(mut copy) = before {
                    step::advance_observed(
                        &mut copy,
                        &keys,
                        Some(&events.as_ref().unwrap().decisions),
                    )
                    .unwrap();
                    crate::assert_same_fields!(copy, world);
                    restored = Some(persistence::restore_binary(&world, world.fields()).unwrap());
                } else if let Some(copy) = &mut restored {
                    step::advance(copy, &keys).unwrap();
                    crate::assert_same_fields!(copy, world);
                }
            }
            assert!(
                passed,
                "{planning:?}, offset {offset}: pass did not complete"
            );
        }
    }
}

#[test]
fn traffic_still_brakes_for_a_narrow_corridor_and_a_car_in_its_path() {
    for planning in [Planning::Full, Planning::Economy] {
        let mut narrow = straight(planning, 3.);
        for s in &mut narrow.gr2_ai.as_mut().unwrap().route.samples {
            s.cut_room = [1.; 2];
            s.passing_room = [1.; 2];
        }
        step::advance(&mut narrow, &[[false; 4]; 2]).unwrap();
        assert_eq!(narrow.ai_applied[0].unwrap().0, 0);
        let mut blocked = straight(planning, 3.);
        pose(&mut blocked, 0, 90., 3., 59.);
        pose(&mut blocked, 1, 95., 3., 0.);
        step::advance(&mut blocked, &[[false; 4]; 2]).unwrap();
        assert_eq!(blocked.ai_applied[0].unwrap().0, 0);
    }
}

#[test]
fn banked_traffic_is_visible_while_cars_on_separate_decks_stay_separate() {
    for planning in [Planning::Full, Planning::Economy] {
        let mut banked = straight(planning, 3.);
        pose(&mut banked, 1, 90., 0., 40.);
        let size = banked.heightmap.size;
        for (i, sample) in banked
            .heightmap
            .samples
            .as_chunks_mut::<4>()
            .0
            .iter_mut()
            .enumerate()
        {
            let z = (i / 256) as f32 * size / 255.;
            let height = (9. + (128. - z) * 0.8).clamp(0., 18.) / 18.;
            sample.copy_from_slice(&height.to_le_bytes());
        }
        for car in &mut banked.cars {
            let mut p = car.state.vec(0x58);
            p[1] = banked.heightmap.height(p, true) + car.param(0x14);
            car.state.set_vec(0x58, p);
        }
        let a = &banked.cars[0];
        let b = &banked.cars[1];
        assert!(
            (a.state.vec(0x58)[1] - b.state.vec(0x58)[1]).abs()
                > a.param(0x14) + b.param(0x14) + 0.8
        );
        for propose in [false, true] {
            let g = traffic::guide(a, 0, &banked, propose, true);
            assert!(g.active && g.overlap, "{g:?}");
        }
        // A car above this same patch of flat road is on another level.
        let mut decks = straight(planning, 3.);
        pose(&mut decks, 1, 90., 0., 40.);
        let car = &mut decks.cars[0];
        let mut p = car.state.vec(0x58);
        p[1] += 5.;
        car.state.set_vec(0x58, p);
        for propose in [false, true] {
            let g = traffic::guide(&decks.cars[0], 0, &decks, propose, true);
            assert!(!g.active && !g.overlap, "{g:?}");
        }
    }
}
