use super::*;
use crate::physics::{
    ai_module::{self, AiModule},
    math::{add, scale},
    step,
    world::{Participant, Settings},
};

fn roster(count: usize) -> Vec<Participant> {
    let car = crate::assets::car::decode_pack(include_bytes!(
        "../../../../../assets/cars/RR/ReverseRally.car"
    ))
    .unwrap()
    .remove(0);
    crate::physics::world::IDS[..count]
        .iter()
        .map(|id| Participant {
            id: (*id).into(),
            car: car.clone(),
            skill: Some(90),
        })
        .collect()
}

fn check_stock(bytes: &[u8]) {
    let track = Track::decode(bytes).unwrap();
    let roster = roster(2);
    // World construction applies each consumable's own admission rules.
    for (name, settings) in [
        ("off", Settings::default()),
        (
            "fuel use",
            Settings {
                fuel_use: 30,
                ..Default::default()
            },
        ),
        (
            "damage",
            Settings {
                damage: 30,
                ..Default::default()
            },
        ),
        (
            "car collision damage",
            Settings {
                car_collision_damage: 30,
                ..Default::default()
            },
        ),
        (
            "scenery collision damage",
            Settings {
                scenery_collision_damage: 30,
                ..Default::default()
            },
        ),
        (
            "tyre wear",
            Settings {
                tyre_wear: 30,
                ..Default::default()
            },
        ),
    ] {
        World::construct(&track, &roster, 0, settings, 0, Some(20), false)
            .unwrap_or_else(|error| panic!("{name}: {error:#}"));
    }
    // GR2 route and pit preparation read no settings: a consumable only
    // decides whether pit routes are prepared (pit_admission_* checks the
    // world without one). Selection costs seconds per track, so it runs once.
    let settings = Settings {
        tyre_wear: 30,
        fuel_use: 30,
        damage: 30,
        ..Default::default()
    };
    let mut world =
        World::construct(&track, &roster[..1], 0, settings, 0, Some(20), false).unwrap();
    ai_module::select(&mut world, &track, AiModule::Gr2).unwrap();
    let serviced = !world.pits.is_empty() && track.gr2.as_ref().unwrap().pit_line.len() >= 2;
    assert_eq!(
        world.gr2_ai.as_ref().unwrap().pits.len(),
        usize::from(serviced)
    );
    if track.gr2.as_ref().unwrap().pit_line.is_empty() {
        return;
    }
    assert!(serviced);
    for crew in 0..world.pits.len() {
        check_service(&world, crew, false);
    }
}

/// The world with its only car in the pit lane at `progress`, heading for
/// `crew` and in need of every service.
fn in_lane(world: &World, crew: usize, progress: f32) -> World {
    let route = world.gr2_ai.as_ref().unwrap().pits[0].clone();
    let mut w = world.clone();
    let p = route.lane.position(progress);
    let tangent = route.lane.sample(progress).tangent;
    let car = &mut w.cars[0];
    let position = [
        p[0],
        w.heightmap.height([p[0], 0., p[1]], true) + car.param(0x14),
        p[1],
    ];
    let forward = [tangent[0], 0., tangent[1]];
    let right = [tangent[1], 0., -tangent[0]];
    car.state.set_vec(0x58, position);
    car.state.set_vec(0x64, [0.; 3]);
    car.state.set_vec(0x70, [0.; 3]);
    car.state.set_vec(0x7c, right);
    car.state.set_vec(0x88, [0., 1., 0.]);
    car.state.set_vec(0x94, forward);
    for i in 0..4 {
        let wheel = car.wheel(i);
        let mut point = add(
            position,
            add(scale(right, wheel[0]), scale(forward, wheel[2])),
        );
        point[1] = w.heightmap.height(point, false);
        car.set_point(i, point);
    }
    car.state.set_u16(0xde, 10000);
    car.state.set_u16(0xe0, 10000);
    car.state.set_u16(0xe2, 10000);
    car.state.raw[1] = 1;
    let driver = &mut w.gr2_ai.as_mut().unwrap().drivers[0];
    driver.initialized = true;
    driver.progress = route.entry;
    driver.pit = pit::State {
        phase: pit::Phase::Lane,
        crew: Some(crew),
        segment: route
            .lane
            .samples
            .partition_point(|s| s.distance <= progress)
            .saturating_sub(1)
            .min(route.lane.samples.len() - 2),
        progress,
        ..Default::default()
    };
    w
}

// Isolate each crew from traffic and start on its real approach. Motion, crew
// capture, service and rejoin still consume ordinary 100 Hz physics ticks.
fn check_service(world: &World, crew: usize, restore: bool) {
    let route = world.gr2_ai.as_ref().unwrap().pits[0].clone();
    let mut w = in_lane(world, crew, (route.crews[crew] - 24.).max(0.));
    let mut phases = std::collections::BTreeSet::new();
    for _ in 0..6000 {
        let phase = w.gr2_ai.as_ref().unwrap().drivers[0].pit.phase;
        if restore && phases.insert(phase as u8) {
            let mut restored =
                crate::physics::persistence::restore_binary(world, w.fields()).unwrap();
            let mut expected = w.clone();
            for _ in 0..2 {
                let events = step::advance_observed(&mut expected, &[[false; 4]], None).unwrap();
                step::advance_observed(&mut restored, &[[false; 4]], Some(&events.decisions))
                    .unwrap();
                crate::assert_same_fields!(expected, restored, "crew {crew}, phase {phase:?}");
            }
        }
        step::advance(&mut w, &[[false; 4]]).unwrap();
        let d = &w.gr2_ai.as_ref().unwrap().drivers[0];
        if d.pit.stops > 0 && d.pit.phase == pit::Phase::Racing {
            break;
        }
    }
    let driver = &w.gr2_ai.as_ref().unwrap().drivers[0];
    assert_eq!(
        driver.pit.stops,
        1,
        "crew {crew}, position {:?}, pit {:?}",
        w.cars[0].state.vec(0x58),
        driver.pit
    );
    assert_eq!(
        driver.pit.phase,
        pit::Phase::Racing,
        "crew {crew}, position {:?}, pit {:?}",
        w.cars[0].state.vec(0x58),
        driver.pit
    );
    assert!(
        w.cars[0].state.u16(0xde) > 50000,
        "crew {crew} must replace tyres"
    );
    assert!(w.cars[0].state.u16(0xe0) > 50000, "crew {crew} must refuel");
    assert!(
        w.cars[0].state.u16(0xe2) < 10000,
        "crew {crew} must repair damage"
    );
    if restore {
        for phase in [pit::Phase::Approach, pit::Phase::Service, pit::Phase::Exit] {
            assert!(phases.contains(&(phase as u8)), "Missing {phase:?}");
        }
    }
}

#[test]
fn endpoint_service_restores_complete_worlds_in_both_directions() {
    for (bytes, crew) in [
        (
            include_bytes!("../../../../../assets/tracks/RR/Aragon.track").as_slice(),
            4,
        ),
        (
            include_bytes!("../../../../../assets/tracks/RR/Sokol.track").as_slice(),
            0,
        ),
    ] {
        for reverse in [false, true] {
            let mut track = Track::decode(bytes).unwrap();
            if reverse {
                track.reverse().unwrap();
            }
            let mut world = World::construct(
                &track,
                &roster(1),
                0,
                Settings {
                    fuel_use: 30,
                    damage: 30,
                    tyre_wear: 30,
                    ..Default::default()
                },
                0,
                Some(20),
                false,
            )
            .unwrap();
            ai_module::select(&mut world, &track, AiModule::Gr2).unwrap();
            check_service(&world, crew, true);
        }
    }
}

#[test]
fn stalled_pitting_car_recovers_into_its_lane_and_completes_the_stop() {
    let track = Track::decode(include_bytes!(
        "../../../../../assets/tracks/RR/Sokol.track"
    ))
    .unwrap();
    let mut world = World::construct(
        &track,
        &roster(1),
        0,
        Settings {
            fuel_use: 30,
            damage: 30,
            tyre_wear: 30,
            ..Default::default()
        },
        0,
        Some(20),
        false,
    )
    .unwrap();
    ai_module::select(&mut world, &track, AiModule::Gr2).unwrap();
    let route = world.gr2_ai.as_ref().unwrap().pits[0].clone();
    // The furthest crew leaves lane to recover in before it.
    let crew = (0..route.crews.len())
        .max_by(|&a, &b| route.crews[a].total_cmp(&route.crews[b]))
        .unwrap();
    let midway = route.crews[crew] * 0.5;
    assert!(midway > 10.);
    for (phase, progress, expected) in [
        (pit::Phase::Lane, midway, midway),
        // A car that had only begun its entry starts at the lane start.
        (pit::Phase::Entry, 0., 0.),
    ] {
        let mut w = in_lane(&world, crew, progress);
        w.gr2_ai.as_mut().unwrap().drivers[0].pit.phase = phase;
        // Pushed off the lane, where the stall monitor gave up on it.
        let mut p = w.cars[0].state.vec(0x58);
        p[0] += 5.;
        p[2] += 5.;
        w.cars[0].state.set_vec(0x58, p);
        crate::physics::recovery::recover(&mut w, &[0]).unwrap();
        let p = w.cars[0].state.vec(0x58);
        let lane = route.lane.position(expected);
        assert!(
            (p[0] - lane[0]).hypot(p[2] - lane[1]) < 1.,
            "{phase:?}: recovered at {p:?}, lane point {lane:?}"
        );
        let state = &w.gr2_ai.as_ref().unwrap().drivers[0].pit;
        assert_eq!(
            (state.phase, state.crew, state.progress),
            (pit::Phase::Lane, Some(crew), expected),
            "{phase:?}"
        );
        assert_eq!(w.cars[0].state.raw[1], 1, "{phase:?}");
        for _ in 0..6000 {
            step::advance(&mut w, &[[false; 4]]).unwrap();
            let d = &w.gr2_ai.as_ref().unwrap().drivers[0];
            if d.pit.stops > 0 && d.pit.phase == pit::Phase::Racing {
                break;
            }
        }
        let state = &w.gr2_ai.as_ref().unwrap().drivers[0].pit;
        assert_eq!(
            (state.stops, state.phase),
            (1, pit::Phase::Racing),
            "{phase:?}: position {:?}, pit {state:?}",
            w.cars[0].state.vec(0x58)
        );
        assert!(w.cars[0].state.u16(0xe0) > 50000, "{phase:?} must refuel");
    }
}

#[test]
fn pit_admission_retains_crew_distance_and_width_checks() {
    let mut track = Track::decode(include_bytes!(
        "../../../../../assets/tracks/RR/Aragon.track"
    ))
    .unwrap();
    let settings = Settings {
        fuel_use: 30,
        ..Default::default()
    };
    let mut world = World::construct(&track, &roster(1), 0, settings, 0, Some(20), false).unwrap();
    world.pits[0].set_vec(0x16c, [1000., 0., 1000.]);
    let error = ai_module::select(&mut world, &track, AiModule::Gr2)
        .unwrap_err()
        .to_string();
    assert!(error.contains("crew 0 is too far"), "{error}");

    // Without a consumable no pit route is prepared.
    let mut world = World::construct(
        &track,
        &roster(1),
        0,
        Default::default(),
        0,
        Some(20),
        false,
    )
    .unwrap();
    ai_module::select(&mut world, &track, AiModule::Gr2).unwrap();
    assert!(world.gr2_ai.as_ref().unwrap().pits.is_empty());

    let mut world = World::construct(&track, &roster(1), 0, settings, 0, Some(20), false).unwrap();
    for g in &mut track.gr2.as_mut().unwrap().pit_guidance {
        g[1] = -0.2;
        g[2] = 0.2;
    }
    let error = ai_module::select(&mut world, &track, AiModule::Gr2)
        .unwrap_err()
        .to_string();
    assert!(error.contains("pit corridor"), "{error}");
}

#[test]
fn missing_pit_line_or_crews_keeps_gr2_ai_racing_with_consumables() {
    let settings = Settings {
        tyre_wear: 30,
        fuel_use: 30,
        damage: 30,
        ..Default::default()
    };
    for (line, crews) in [(false, false), (false, true), (true, false)] {
        for extended in [false, true] {
            let mut track = Track::decode(include_bytes!(
                "../../../../../assets/tracks/RR/Aragon.track"
            ))
            .unwrap();
            if !line {
                track.pit_line.clear();
                let g = track.gr2.as_mut().unwrap();
                g.pit_line.clear();
                g.pit_guidance.clear();
            }
            if !crews {
                track.pits.clear();
                track.gr2.as_mut().unwrap().pits.clear();
            }
            let mut w =
                World::construct(&track, &roster(1), 0, settings, 0, Some(20), extended).unwrap();
            ai_module::select(&mut w, &track, AiModule::Gr2).unwrap();
            assert!(w.gr2_ai.as_ref().unwrap().pits.is_empty());
            // Service would be needed if the track offered it.
            w.cars[0].state.set_u16(0xe0, 100);
            w.cars[0].state.set_u16(0xe2, 10000);
            for _ in 0..100 {
                step::advance(&mut w, &[[false; 4]]).unwrap();
            }
            assert_eq!(
                serde_json::to_value(w.settings).unwrap(),
                serde_json::to_value(settings).unwrap()
            );
            assert_eq!(
                w.gr2_ai.as_ref().unwrap().drivers[0].pit,
                pit::State::default()
            );
        }
    }
}

macro_rules! stock {
    ($name:ident, $folder:literal, $track:literal) => {
        #[test]
        fn $name() {
            check_stock(include_bytes!(concat!(
                "../../../../../assets/tracks/",
                $folder,
                "/",
                $track,
                ".track"
            )));
        }
    };
}
stock!(pit_al_mahayda_rr, "RR", "Al-Mahayda-RR");
stock!(pit_aragon, "RR", "Aragon");
stock!(pit_cadwell_park, "RR", "Cadwell_Park");
stock!(pit_mandalika, "RR", "Mandalika");
stock!(pit_sokol, "RR", "Sokol");
