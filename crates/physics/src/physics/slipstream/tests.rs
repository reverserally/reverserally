use super::*;
use crate::{
    assets::{car, track::Track},
    physics::{ai_module, step, vehicle, world::Participant},
};

fn world() -> World {
    race_world(&[90, 100])
}

/// The same two cars without GR2 route preparation, for checks that never
/// consult the AI.
fn plain_world() -> World {
    constructed(&[90, 100]).0
}

fn race_world(skills: &[u8]) -> World {
    let (mut w, track) = constructed(skills);
    ai_module::select(&mut w, &track, ai_module::AiModule::Gr2).unwrap();
    w
}

fn constructed(skills: &[u8]) -> (World, Track) {
    let track = Track::decode(include_bytes!(
        "../../../../../assets/tracks/RR/Aragon.track"
    ))
    .unwrap();
    let car = car::decode_pack(include_bytes!(
        "../../../../../assets/cars/RR/ReverseRally.car"
    ))
    .unwrap()
    .remove(1);
    let roster: Vec<_> = skills
        .iter()
        .copied()
        .enumerate()
        .map(|(i, skill)| Participant {
            id: crate::physics::world::IDS[i].into(),
            car: car.clone(),
            skill: Some(skill),
        })
        .collect();
    let mut w = World::construct(&track, &roster, 0, Default::default(), 0, None, false).unwrap();
    w.slipstream = Slipstream::High;
    w.contact_car = skills.len() - 1;
    (w, track)
}

fn line_up(w: &mut World, gap: f32, lateral: f32, speed: f32) {
    for (i, v) in w.cars.iter_mut().enumerate() {
        v.state.set_vec(
            0x58,
            [
                100. + if i == 1 { lateral } else { 0. },
                5.,
                100. + if i == 0 { gap } else { 0. },
            ],
        );
        v.state.set_vec(0x7c, [1., 0., 0.]);
        v.state.set_vec(0x88, [0., 1., 0.]);
        v.state.set_vec(0x94, [0., 0., 1.]);
        v.state.set_vec(0x64, [0., 0., speed]);
    }
}

fn effect(w: &World) -> f32 {
    reduction(&w.cars[1], w)
}

#[test]
fn slipstream_levels_increase_strength_length_and_width_with_smooth_falloff() {
    let mut w = plain_world();
    let speed = w.cars[0].param(0xa8);
    line_up(&mut w, 10., 0., speed);
    let mut previous = 0.;
    for level in [
        Slipstream::Off,
        Slipstream::Low,
        Slipstream::Moderate,
        Slipstream::High,
    ] {
        w.slipstream = level;
        let value = effect(&w);
        if level == Slipstream::Off {
            assert_eq!(value, 0.);
        } else {
            assert!(value > previous);
        }
        previous = value;
    }
    for (gap, lateral, inactive, active) in [
        (26., 0., Slipstream::Low, Slipstream::Moderate),
        (36., 0., Slipstream::Moderate, Slipstream::High),
        (
            10.,
            w.cars[0].param(0x10) * 2.,
            Slipstream::Low,
            Slipstream::Moderate,
        ),
        (
            10.,
            w.cars[0].param(0x10) * 3.,
            Slipstream::Moderate,
            Slipstream::High,
        ),
    ] {
        line_up(&mut w, gap, lateral, speed);
        w.slipstream = inactive;
        assert_eq!(effect(&w), 0.);
        w.slipstream = active;
        assert!(effect(&w) > 0.);
    }
    line_up(&mut w, 10., 0., speed);
    let close = effect(&w);
    line_up(&mut w, 25., 0., speed);
    assert!(effect(&w) > 0. && effect(&w) < close);
    line_up(&mut w, 10., 0., speed * 0.6);
    assert!(effect(&w) > 0. && effect(&w) < close * 0.5);
    line_up(&mut w, 10., 0., speed * 0.4);
    assert_eq!(effect(&w), 0.);
}

#[test]
fn slipstream_excludes_side_by_side_reverse_overhead_pit_ghost_and_hotlap_cars() {
    let mut w = plain_world();
    let speed = w.cars[0].param(0xa8);
    for (gap, lateral, speed) in [
        (0., 0., speed),
        (-10., 0., speed),
        (60., 0., speed),
        (10., 10., speed),
        (10., 0., -speed),
    ] {
        line_up(&mut w, gap, lateral, speed);
        assert_eq!(effect(&w), 0.);
    }
    line_up(&mut w, 10., 0., speed);
    let baseline = w.clone();
    for i in 0..2 {
        for kind in 0..5 {
            w = baseline.clone();
            match kind {
                0 => w.cars[i].state.set(0x5c, 8.),
                1 => w.cars[i].state.set_vec(0x94, [0., 0., -1.]),
                2 => w.cars[i].state.raw[0xd8] = 1,
                3 => w.takeover.0[i].ghost = true,
                _ => w.cars[i].state.raw[2] = 2,
            }
            assert_eq!(effect(&w), 0., "slot {i}, kind {kind}");
        }
    }
    w = baseline;
    w.hotlap = true;
    assert_eq!(effect(&w), 0.);
}

#[test]
fn slipstream_aero_stage_changes_only_drag_and_is_independent_of_controller() {
    let mut w = plain_world();
    let speed = w.cars[0].param(0xa8);
    line_up(&mut w, 10., 0., speed);
    let ai_effect = effect(&w);
    w.skills.fill(None);
    assert_eq!(effect(&w), ai_effect);
    let before = w.fields();
    let mut on = w.cars[1].clone();
    let mut off = on.clone();
    vehicle::aero_points(&mut on, &mut w, speed).unwrap();
    w.slipstream = Slipstream::Off;
    vehicle::aero_points(&mut off, &mut w, speed).unwrap();
    assert!(on.state.get(0x6c) > off.state.get(0x6c));
    assert_eq!(on.state.get(0x68).to_bits(), off.state.get(0x68).to_bits());
    w.slipstream = Slipstream::High;
    // Wake sampling and the force stage do not advance RNG or world state.
    assert_eq!(w.fields(), before);
}

#[test]
fn slipstream_solo_pace_preserves_complete_world_state() {
    let mut on = race_world(&[100]);
    let mut off = on.clone();
    off.slipstream = Slipstream::Off;
    for _ in 0..1000 {
        step::advance(&mut on, &[[false; 4]]).unwrap();
        step::advance(&mut off, &[[false; 4]]).unwrap();
    }
    on.slipstream = Slipstream::Off;
    crate::assert_same_fields!(on, off);
}

#[test]
fn slipstream_lifts_native_straight_line_terminal_speed() {
    let mut base = plain_world();
    base.skills.fill(None);
    base.material.fill(2);
    base.objects = Vec::new().into();
    base.pits.clear();
    base.limiters = Vec::new().into();
    base.limiter_polygons = Vec::new().into();
    base.water = -10.;
    base.heightmap = crate::physics::terrain::Heightmap::new(&vec![0; 4096], base.drawing.size)
        .unwrap()
        .into();
    let drive_limit = base.cars[0].param(0xa8);
    line_up(&mut base, 10., 0., drive_limit);
    for car in &mut base.cars {
        car.state.set_u32(0x48, 1);
        car.state.raw[1] = 0;
    }
    let mut speeds = Vec::new();
    for level in [
        Slipstream::Off,
        Slipstream::Low,
        Slipstream::Moderate,
        Slipstream::High,
    ] {
        let mut w = base.clone();
        w.slipstream = level;
        for _ in 0..2000 {
            // A rolling road holds the gap while the follower reaches its
            // native force balance. The leader is a constant-speed wake source.
            for (i, car) in w.cars.iter_mut().enumerate() {
                let p = car.state.vec(0x58);
                let delta = [100. - p[0], 0., 100. + if i == 0 { 10. } else { 0. } - p[2]];
                car.state.set_vec(0x58, add(p, delta));
                for wheel in 0..4 {
                    car.set_point(wheel, add(car.point(wheel), delta));
                }
            }
            w.cars[0].state.set(0x6c, drive_limit);
            step::advance(&mut w, &[[true, false, false, false]; 2]).unwrap();
        }
        speeds.push(w.cars[1].state.get(0x6c));
    }
    eprintln!("Slipstream terminal speeds Off/Low/Moderate/High: {speeds:?} m/s");
    assert!(speeds.windows(2).all(|s| s[1] > s[0]));
    // Drag alone moves terminal speed well under 1%: solo cars already run
    // within a few percent of their drive limit. The lift must be noticeable.
    assert!(speeds[1] > speeds[0] * 1.015, "{speeds:?}");
    assert!(speeds[2] > speeds[0] * 1.035, "{speeds:?}");
    assert!(
        speeds[3] > speeds[0] * 1.06 && speeds[3] < speeds[0] * 1.10,
        "{speeds:?}"
    );
}

/// The engine's restore test runs the same 150 ticks; the planner check
/// needs this crate's test build.
#[test]
fn slipstream_world_keeps_the_planner_isolated() {
    let mut w = world();
    for _ in 0..150 {
        step::advance(&mut w, &[[false; 4]; 2]).unwrap();
    }
    crate::physics::gr2_ai::assert_planner_isolated(&w, 1);
}
