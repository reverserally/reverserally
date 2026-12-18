use super::*;
use crate::{
    assets::{
        car,
        track::{Object, Track},
    },
    physics::{
        objects, persistence, step,
        world::{IDS, Participant, Settings, World},
    },
};
use std::path::Path;

thread_local! { pub(super) static CLEARANCE_CHECKS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) }; }
fn source() -> (Track, car::Car) {
    let root = Path::new(env!("GAME_ROOT"));
    let track =
        Track::decode(&std::fs::read(root.join("assets/tracks/RR/kaward.trk")).unwrap()).unwrap();
    let car =
        car::decode_pack(&std::fs::read(root.join("assets/cars/RR/ReverseRally.car")).unwrap())
            .unwrap()
            .remove(0);
    (track, car)
}
fn construct(track: &Track, car: &car::Car, count: usize) -> World {
    let participants: Vec<_> = (0..count)
        .map(|i| Participant {
            id: IDS[i].into(),
            car: car.clone(),
            skill: None,
        })
        .collect();
    World::construct(
        track,
        &participants,
        0,
        Settings::default(),
        0,
        None,
        count > 6,
    )
    .unwrap()
}
fn object(kind: u8, p: V3) -> ObjectRecord {
    let mut object = ObjectRecord::default();
    object.raw[0] = kind;
    object.set_vec(4, p);
    object.set_vec(16, [0.8, 0.3, 0.6]);
    object.set(32, 0.001);
    object.set(48, 0.8);
    if kind == 36 {
        object.raw[28] = 1;
        object.raw[29] = 1;
    }
    object
}
fn records(values: impl IntoIterator<Item = ObjectRecord>) -> Objects {
    let mut all = vec![ObjectRecord::default(); 6];
    all.extend(values);
    all.into()
}
fn same(a: &World, b: &World) {
    let differing = a.differing_fields(b);
    assert!(differing.is_empty(), "World fields differ: {differing:?}");
}

#[test]
fn differing_fields_matches_the_complete_field_comparison() {
    let (track, car) = source();
    let world = construct(&track, &car, 2);
    let mut driven = world.clone();
    assert!(world.differing_fields(&driven).is_empty());
    for _ in 0..20 {
        step::advance(&mut driven, &[[true, false, false, false]; 2]).unwrap();
    }
    let (before, after) = (world.fields(), driven.fields());
    let expected: Vec<_> = before
        .keys()
        .chain(after.keys())
        .filter(|path| before.get(*path) != after.get(*path))
        .cloned()
        .collect::<std::collections::BTreeSet<_>>()
        .into_iter()
        .collect();
    assert!(!expected.is_empty());
    assert_eq!(world.differing_fields(&driven), expected);
    assert_eq!(driven.differing_fields(&world), expected);
    // Restoration owns fresh pages, so equality cannot come from shared pointers.
    let restored = persistence::restore_binary(&driven, after).unwrap();
    assert!(restored.differing_fields(&driven).is_empty());
}

#[test]
fn gr1_object_variants_match_exhaustive_contacts_and_checkpoint_worlds() {
    let (track, car) = source();
    let base = construct(&track, &car, 1);
    for (kind, style) in [
        (4, 1),
        (5, 2),
        (6, 4),
        (14, 1),
        (17, 1),
        (18, 2),
        (19, 5),
        (20, 3),
        (22, 2),
    ] {
        for axis in [[0., 0., 1.], [0.8, 0.3, 0.6]] {
            let mut obstacle = object(kind, [100., 0., 100.]);
            obstacle.raw[1] = style;
            obstacle.raw[2] = 1;
            obstacle.set_vec(16, axis);
            let mut parts = crate::gr1_objects::colliders(kind, style).to_vec();
            if matches!(kind, 17 | 18) {
                parts = crate::gr1_objects::bridge_solids(kind, style)
                    .into_iter()
                    .map(|s| s.bounds)
                    .collect();
            }
            for bounds in parts {
                for distance in [0.2, 0.8, 5.] {
                    let p = crate::gr2_objects::point(
                        [
                            bounds.max[0] + distance,
                            bounds.center()[1].max(0.3),
                            bounds.center()[2],
                        ],
                        [100., 0., 100.],
                        axis,
                    );
                    let mut a = base.clone();
                    a.objects = records([obstacle.clone()]);
                    let mut b = a.clone();
                    b.objects.exhaustive = true;
                    let mut va = a.cars[0].clone();
                    va.state.set_vec(0x58, p);
                    va.state.set_vec(0x64, [-10., 0., 0.]);
                    let mut vb = va.clone();
                    objects::car_dispatch(&mut va, &mut a);
                    objects::car_dispatch(&mut vb, &mut b);
                    assert_eq!(va, vb, "Contact differs for {kind}/{style}");
                    same(&a, &b);
                    let mover = object(36, p);
                    a.objects.push(mover.clone());
                    b.objects.push(mover);
                    objects::world_contacts(&mut a);
                    objects::world_contacts(&mut b);
                    same(&a, &b);
                }
            }
            let mut a = base.clone();
            a.objects = records([obstacle]);
            let template = a.clone();
            let mut b = persistence::restore_binary(&template, a.fields()).unwrap();
            for _ in 0..5 {
                step::advance(&mut a, &[[true, false, false, false]]).unwrap();
                step::advance(&mut b, &[[true, false, false, false]]).unwrap();
                same(&a, &b);
            }
        }
    }
}

#[test]
fn gr2_sunk_tyres_match_gr1_contacts_for_every_style_and_approach() {
    let (track, car) = source();
    let base = construct(&track, &car, 1);
    let spec = crate::gr2_objects::source(44).unwrap();
    for style in 0..spec.styles.len() as u8 {
        for angle in [0f32, 0.7, std::f32::consts::FRAC_PI_2, std::f32::consts::PI] {
            for (distance, height) in [(0.5, 0.4), (1., 0.6), (2., 0.5), (3., 0.5), (1., 4.)] {
                let mut tyre = object(spec.kind(), [100., 0., 100.]);
                tyre.raw[1] = style;
                tyre.set_vec(16, [angle.cos(), 0., angle.sin()]);
                let mut a = base.clone();
                a.objects = records([tyre]);
                let mut b = a.clone();
                b.objects[6].raw[0] = 10;
                b.objects[6].raw[1] = 0;
                let mut v = a.cars[0].clone();
                v.state.set_vec(
                    0x58,
                    [
                        100. + angle.cos() * distance,
                        height,
                        100. + angle.sin() * distance,
                    ],
                );
                v.state
                    .set_vec(0x64, [-angle.cos() * 20., 0., -angle.sin() * 20.]);
                v.state.set_vec(0x7c, [1., 0., 0.]);
                v.state.set_vec(0x88, [0., 1., 0.]);
                v.state.set_vec(0x94, [0., 0., 1.]);
                v.state.set_vec(0x70, [0.; 3]);
                let mut other = v.clone();
                objects::car_dispatch(&mut v, &mut a);
                objects::car_dispatch(&mut other, &mut b);
                assert_eq!(
                    v, other,
                    "style {style}, angle {angle}, distance {distance}, height {height}"
                );
                let mut mover = object(
                    36,
                    [
                        100. + angle.cos() * distance,
                        height,
                        100. + angle.sin() * distance,
                    ],
                );
                mover.set_vec(36, [-angle.cos() * 10., 0., -angle.sin() * 10.]);
                a.objects.push(mover.clone());
                b.objects.push(mover);
                objects::world_contacts(&mut a);
                objects::world_contacts(&mut b);
                // Only the source identity/paint differs; all physical state agrees.
                a.objects[6].raw[0] = 10;
                a.objects[6].raw[1] = 0;
                same(&a, &b);
            }
        }
    }
}

#[test]
fn gr2_sunk_tyre_impact_launches_the_car_like_gr1() {
    let (mut track, car) = source();
    track.heights.fill(0);
    let mut a = construct(&track, &car, 1);
    a.objects = records([object(172, [100., 0., 100.])]);
    let v = &mut a.cars[0];
    let rest_height = v.param(0x14);
    v.state.set_vec(0x58, [100., rest_height, 94.]);
    v.state.set_vec(0x7c, [1., 0., 0.]);
    v.state.set_vec(0x88, [0., 1., 0.]);
    v.state.set_vec(0x94, [0., 0., 1.]);
    v.state.set_vec(0x64, [0., 0., 30.]);
    v.state.set_vec(0x70, [0.; 3]);
    v.state.set(0xa0, 30.);
    let mut b = a.clone();
    b.objects[6].raw[0] = 10;
    let mut peak = rest_height;
    let mut upward = 0f32;
    for _ in 0..100 {
        step::advance(&mut a, &[[true, false, false, false]]).unwrap();
        step::advance(&mut b, &[[true, false, false, false]]).unwrap();
        assert_eq!(a.cars, b.cars);
        peak = peak.max(a.cars[0].state.vec(0x58)[1]);
        upward = upward.max(a.cars[0].state.vec(0x64)[1]);
    }
    assert!(
        peak > rest_height + 0.5,
        "Car did not launch: peak {peak}, resting {rest_height}"
    );
    assert!(upward > 1., "No upward impulse: {upward}");
    a.objects[6].raw[0] = 10;
    same(&a, &b);
}

#[test]
fn gr2_measured_objects_contacts_and_full_world_match_exhaustive() {
    let (track, car) = source();
    let base = construct(&track, &car, 1);
    for spec in crate::gr2_objects::SPECS {
        for (style_id, style) in spec.styles.iter().enumerate() {
            let bounds = if crate::gr2_objects::crossings::is_crossing(spec.source) {
                crate::gr2_objects::crossings::solids(spec.source, style_id as u8)
                    .iter()
                    .filter(|s| !s.drive)
                    .max_by(|a, b| a.bounds.max[0].total_cmp(&b.bounds.max[0]))
                    .unwrap()
                    .bounds
            } else {
                style.colliders()[0]
            };
            for (angle, pitch) in [(0f32, 0f32), (0.7, 0.), (1.57, 0.), (0.7, 0.35)] {
                let axis = [
                    angle.sin() * pitch.cos(),
                    pitch.sin(),
                    angle.cos() * pitch.cos(),
                ];
                let center = [100., 0., 100.];
                let mut obstacle = object(spec.kind(), center);
                obstacle.raw[1] = style_id as u8;
                obstacle.set_vec(16, axis);
                for distance in [0.2, 0.8, 5.] {
                    let p = crate::gr2_objects::point(
                        [
                            bounds.max[0] + distance,
                            0.3f32.clamp(bounds.min[1], bounds.max[1]),
                            bounds.center()[2],
                        ],
                        center,
                        axis,
                    );
                    let mut a = base.clone();
                    a.objects = records([obstacle.clone()]);
                    let mut b = a.clone();
                    b.objects.exhaustive = true;
                    let mut v = a.cars[0].clone();
                    v.state.set_vec(0x58, p);
                    v.state
                        .set_vec(0x64, crate::gr2_objects::vector([-20., 0., 0.], axis));
                    let before = v.clone();
                    let mut other = v.clone();
                    objects::car_dispatch(&mut v, &mut a);
                    objects::car_dispatch(&mut other, &mut b);
                    assert_eq!(v, other);
                    same(&a, &b);
                    // Flexible markers have no rigid envelope contact; their
                    // small ground-level response has dedicated drive-over tests.
                    if distance == 0.2 && spec.source != 50 {
                        assert_ne!(v, before, "No contact with {}", spec.name);
                    }
                    if distance == 5. {
                        assert_eq!(v, before, "Unbounded contact with {}", spec.name);
                    }
                    let mut mover = object(36, p);
                    mover.set_vec(36, crate::gr2_objects::vector([-10., 0., 0.], axis));
                    a.objects.push(mover.clone());
                    b.objects.push(mover);
                    objects::world_contacts(&mut a);
                    objects::world_contacts(&mut b);
                    same(&a, &b);
                }
            }
        }
    }
}

#[test]
fn gr2_checkpoint_rejects_changed_style_before_contact_dispatch() {
    let (track, car) = source();
    let mut world = construct(&track, &car, 1);
    for (kind, mode) in [(158, 0), (4, 1)] {
        let mut tree = object(kind, [100., 0., 100.]);
        tree.raw[1] = 2;
        tree.raw[2] = mode;
        world.objects = records([tree]);
        assert!(persistence::restore_binary(&world, world.fields()).is_ok());
        for (offset, value) in [(1, 0), (1, 255), (2, 1 - mode)] {
            let mut saved = world.fields();
            saved.get_mut("/objects").unwrap().data[6 * 52 + offset] = value;
            assert!(persistence::restore_binary(&world, saved).is_err());
        }
    }
}

#[test]
fn gr2_large_house_cars_clear_recesses_then_hit_porch_with_rotated_placements() {
    let (track, car) = source();
    let base = construct(&track, &car, 1);
    let radius = base.cars[0].param(0x18);
    let half_width = base.cars[0].param(0x10);
    for style in 0..4 {
        for angle in [0f32, 0.7, std::f32::consts::FRAC_PI_2, std::f32::consts::PI] {
            let axis = [angle.sin(), 0., angle.cos()];
            let origin = [100., 0., 100.];
            let mut house = object(210, origin);
            house.raw[1] = style;
            house.set_vec(16, axis);
            for side in [-1., 1.] {
                for (offset, hits) in [(0.2, false), (-0.4, true)] {
                    let mut a = base.clone();
                    a.objects = records([house.clone()]);
                    let mut b = a.clone();
                    b.objects.exhaustive = true;
                    let mut v = a.cars[0].clone();
                    v.state.set_vec(
                        0x58,
                        crate::gr2_objects::point(
                            [
                                -2.55 - half_width - 0.05,
                                0.8,
                                side * (2.2 + radius + offset),
                            ],
                            origin,
                            axis,
                        ),
                    );
                    v.state.set_vec(
                        0x64,
                        crate::gr2_objects::vector([0., 0., -side * 10.], axis),
                    );
                    for (offset, basis) in [
                        (0x7c, [1., 0., 0.]),
                        (0x88, [0., 1., 0.]),
                        (0x94, [0., 0., 1.]),
                    ] {
                        v.state
                            .set_vec(offset, crate::gr2_objects::vector(basis, axis));
                    }
                    v.state.set_vec(0x70, [0.; 3]);
                    let before = v.clone();
                    let mut other = v.clone();
                    objects::car_dispatch(&mut v, &mut a);
                    objects::car_dispatch(&mut other, &mut b);
                    assert_eq!(v, other);
                    same(&a, &b);
                    assert_eq!(
                        v != before,
                        hits,
                        "style={style}, angle={angle}, side={side}"
                    );
                    a.cars[0] = v;
                    let restored = persistence::restore_binary(&a, a.fields()).unwrap();
                    same(&a, &restored);
                }
            }
        }
    }
}

#[test]
fn boundaries_full_envelopes_and_current_moving_positions_are_conservative() {
    let mut objects = records([
        object(17, [-15., 0., 8.]),
        object(30, [30., 0., 30.]),
        object(36, [100., 0., 8.]),
        object(32, [8., 0., 8.]),
    ]);
    assert!(objects.candidates([8., 200., 8.], 3., 6).contains(&6)); // long bridge, outside terrain
    assert!(objects.candidates([9.5, 0., 30.], 0.1, 6).contains(&7));
    assert!(!objects.candidates([8., 0., 8.], 1., 6).contains(&8));
    objects.contact_records()[8].set_vec(4, [8., 0., 8.]);
    assert!(objects.candidates([8., 0., 8.], 1., 6).contains(&8));
    let list = objects.candidates([8., 0., 8.], 3., 6);
    assert!(list.windows(2).all(|p| p[0] < p[1]));
    // Edits to static records invalidate the cache, including checkpoint restores.
    objects[6].set_vec(4, [1000., 0., 1000.]);
    assert!(!objects.candidates([8., 0., 8.], 3., 6).contains(&6));
    let clone = objects.clone();
    assert!(Arc::ptr_eq(
        objects.index.as_ref().unwrap(),
        clone.index.as_ref().unwrap()
    ));
    assert!(objects.candidates([f32::NAN, 0., 0.], 1., 6).len() == 4);
    assert_eq!(objects.candidates([0.; 3], 1e7, 6).len(), 4);
}

#[test]
fn readonly_clearance_candidates_prune_distant_objects_and_follow_edits() {
    let mut objects = records((0..100).map(|i| object(10, [1000. + i as f32 * 10., 0., 0.])));
    objects[6].set_vec(4, [8., 0., 8.]);
    let p = [8., 0., 8.];
    assert_eq!(
        objects.clearance_candidates(p, 6.).len(),
        100,
        "Cold cache is exhaustive"
    );
    objects.moving();
    let cached = objects.clearance_candidates(p, 6.);
    assert_eq!(
        cached,
        vec![6],
        "Only the nearby object needs a narrow-phase check"
    );
    let clone = objects.clone();
    assert_eq!(clone.clearance_candidates(p, 6.), cached);
    assert!(Arc::ptr_eq(
        objects.index.as_ref().unwrap(),
        clone.index.as_ref().unwrap()
    ));
    objects[7].set_vec(4, p);
    assert_eq!(
        objects.clearance_candidates(p, 6.).len(),
        100,
        "Edits cannot reuse stale bounds"
    );
    objects.moving();
    assert_eq!(objects.clearance_candidates(p, 6.), vec![6, 7]);
    let mut tilted = object(158, [1000., 0., 0.]);
    tilted.raw[1] = 2;
    objects[8] = tilted;
    objects.moving();
    assert!(
        !objects.clearance_candidates(p, 6.).contains(&8),
        "Distant tilted boxes can be rejected before the exact test"
    );
    let mut person = object(32, [1000., 0., 0.]);
    person.set_vec(16, [0.6, 0., 0.8]);
    objects[9] = person;
    let mut tyre = object(172, [1000., 0., 0.]);
    tyre.set_vec(16, [0.5, 0.2, 2.]);
    objects[10] = tyre;
    objects.moving();
    let nearby = objects.clearance_candidates(p, 6.);
    assert!(!nearby.contains(&9), "Upright people can be pruned");
    assert!(
        !nearby.contains(&10),
        "Point tyres can be pruned at any tilt"
    );
    objects[9].set_vec(16, [0.6, 0.3, 0.7416198]);
    objects.moving();
    assert!(objects.clearance_candidates(p, 6.).contains(&9));
}

#[test]
fn gr1_clearance_rejects_dense_distant_tilted_scenery_and_retains_degenerate_frames() {
    let mut objects = records((0..600).map(|i| {
        let mut o = object(if i % 2 == 0 { 1 } else { 10 }, [1000. + i as f32, 0., 0.]);
        o.raw[2] = 1;
        o
    }));
    objects[6].set_vec(4, [8., 0., 8.]);
    objects[8].set_vec(16, [0.; 3]);
    objects.moving();
    let fields = objects.records.clone();
    let checks = CLEARANCE_CHECKS.get();
    let nearby = objects.clearance_candidates([8., 0., 8.], 6.);
    assert_eq!(nearby, vec![6, 8]);
    assert!(CLEARANCE_CHECKS.get() - checks >= 600);
    let checks = CLEARANCE_CHECKS.get();
    assert_eq!(objects.clearance_candidates([8.5, 1., 8.5], 7.), nearby);
    assert!(
        CLEARANCE_CHECKS.get() - checks < 16,
        "A nearby forecast must check its shortlist instead of scanning all 600 placements"
    );
    assert_eq!(objects.records, fields, "Queries must not change records");
    let clone = objects.clone();
    let checks = CLEARANCE_CHECKS.get();
    assert_eq!(clone.clearance_candidates([8., 0., 8.], 6.), nearby);
    assert!(
        CLEARANCE_CHECKS.get() - checks < 16,
        "World clones share the same derived shortlist"
    );
    objects[10].set_vec(4, [8., 0., 8.]);
    assert_eq!(objects.clearance_candidates([8., 0., 8.], 6.).len(), 600);
    objects.moving();
    assert_eq!(
        objects.clearance_candidates([8., 0., 8.], 6.),
        vec![6, 8, 10]
    );
}

#[test]
fn clearance_cell_shortlists_cover_boundaries_large_queries_and_moving_objects() {
    let mut objects = records(
        (0..40)
            .map(|i| {
                let mut o = object(1, [(i as f32 - 20.) * 3., i as f32 * 0.5, 4.]);
                o.raw[2] = 1;
                o.set_vec(16, [0.02, 0.8, 0.01]);
                o
            })
            .chain([object(36, [1000., 0., 1000.])]),
    );
    objects.moving();
    let index = objects.index.as_ref().unwrap();
    for x in [
        -16.000002, -16., -8.000001, -8., -0.000001, 0., 7.9999995, 8., 15.999999, 16.,
    ] {
        for y in [-8., 0., 7.9999995, 8., 16.] {
            for radius in [0., 0.1, 4., 7.9999995, 8., 8.000001, 30.] {
                let p = [x, y, 4.];
                let direct: Vec<_> = index
                    .clearance_entries(p, radius, 0.)
                    .into_iter()
                    .map(|entry| index.clearance_unbounded[entry].0)
                    .collect();
                let mut cached = Vec::new();
                index.extend_clearance(p, radius, &mut cached);
                assert_eq!(direct, cached, "p={p:?}, radius={radius}");
            }
        }
    }
    // Contact movement deliberately does not invalidate the immutable index.
    objects.contact_records()[46].set_vec(4, [8., 0., 8.]);
    assert!(objects.clearance_candidates([8., 0., 8.], 6.).contains(&46));
    for i in 0..CLEARANCE_CACHE_CELLS + 2 {
        objects.clearance_candidates([i as f32 * 8., 0., 0.], 6.);
    }
    CLEARANCE_CACHE.with_borrow(|cache| {
        assert!(cache.cells.len() <= CLEARANCE_CACHE_CELLS);
        assert!(cache.cells.values().map(Vec::len).sum::<usize>() <= CLEARANCE_CACHE_ENTRIES);
    });
    let mut distant = object(1, [1e8, 1e8, 1e8]);
    distant.raw[2] = 1;
    objects[6] = distant;
    objects.moving();
    let index = objects.index.as_ref().unwrap();
    for offset in [-24., -16., -8., 0., 8., 16., 24.] {
        let p = [1e8 + offset; 3];
        let expected: Vec<_> = index
            .clearance_entries(p, 6., 0.)
            .into_iter()
            .map(|entry| index.clearance_unbounded[entry].0)
            .collect();
        let mut cached = Vec::new();
        index.extend_clearance(p, 6., &mut cached);
        assert_eq!(cached, expected, "Distant cell rounding at {p:?}");
    }
}

#[test]
fn every_generated_guard_is_covered_and_rejects_without_side_effects() {
    // Keep the envelope table tied to both frozen native guards. Probe just
    // inside/outside every guard and compare complete worlds and shared scratch
    // behavior through the unchanged exhaustive reference.
    let (track, car) = source();
    let template = construct(&track, &car, 1);
    for kind in (1..=32).chain([34, 35, 36]) {
        for center in [[8., 0., 8.], [-200., 20., 700.]] {
            let reach = template.cars[0].param(0x18) + radius(kind).unwrap() as f32;
            for distance in [
                0.02,
                0.8,
                2.9,
                8.,
                20.9,
                25.,
                100.,
                reach.next_down(),
                reach,
                reach.next_up(),
            ] {
                let mut a = template.clone();
                a.objects = records([
                    object(1, [center[0] - 1., center[1], center[2]]),
                    object(kind, center),
                ]);
                let mut v = a.cars[0].clone();
                v.state.set_vec(
                    0x58,
                    [center[0] + distance, center[1] + 0.7, center[2] + 0.03],
                );
                v.state.set_vec(0x64, [-20., -2., 0.]);
                let mut b = a.clone();
                b.objects.exhaustive = true;
                let mut reference = v.clone();
                objects::car_dispatch(&mut v, &mut a);
                objects::car_dispatch(&mut reference, &mut b);
                assert_eq!(
                    v.state.raw, reference.state.raw,
                    "kind {kind}, distance {distance}"
                );
                same(&a, &b);
                let mut mover = object(
                    36,
                    [center[0] + distance, center[1] + 0.7, center[2] + 0.03],
                );
                mover.set_vec(36, [-20., -2., 0.]);
                a.objects.push(mover.clone());
                b.objects.push(mover);
                objects::world_contacts(&mut a);
                objects::world_contacts(&mut b);
                same(&a, &b);
            }
        }
    }
}

#[test]
fn car_corrections_refresh_later_candidates_without_revisiting_earlier_records() {
    let (track, car) = source();
    let mut a = construct(&track, &car, 1);
    let mut wall = object(31, [8.1, 0., 8.]);
    wall.set_vec(16, [0., 0., 1.]);
    a.objects = records([wall, object(26, [6.5, 0., 8.])]);
    let mut v = a.cars[0].clone();
    v.definition.set(0x18, 1.);
    v.state.set_vec(0x58, [8., 0.5, 8.]);
    v.state.set_vec(0x64, [20., 0., 0.]);
    assert!(
        !a.objects
            .candidates(v.state.vec(0x58), v.param(0x18), 6)
            .contains(&7)
    );
    let mut pushed = v.clone();
    let mut probe = a.clone();
    let o = probe.objects[6].clone();
    crate::physics::geometry_generated::dispatch(
        &mut pushed,
        &mut probe,
        o.raw[0],
        o.vec(4),
        o.vec(16),
        &mut [0.; 3],
    );
    assert!(
        probe
            .objects
            .candidates(pushed.state.vec(0x58), pushed.param(0x18), 7)
            .contains(&7)
    );
    let mut b = a.clone();
    b.objects.exhaustive = true;
    let mut reference = v.clone();
    objects::car_dispatch(&mut v, &mut a);
    objects::car_dispatch(&mut reference, &mut b);
    assert_eq!(v.state.raw, reference.state.raw);
    assert_ne!(
        v.state.raw, pushed.state.raw,
        "The newly exposed later contact must affect the car"
    );
    same(&a, &b);
}

#[test]
fn cones_cross_cells_and_contact_order_matches_exhaustive_dispatch() {
    let (track, car) = source();
    let mut a = construct(&track, &car, 1);
    a.objects = records([
        object(36, [7.99, 0., 8.]),
        object(32, [8.9, 0., 8.]),
        object(36, [9.2, 0., 8.]),
        object(1, [11., 0., 8.]),
        object(21, [10., 0., 8.]),
    ]);
    a.objects[6].set_vec(36, [30., 0., 1.]);
    a.objects[8].set_vec(36, [-10., 0., 0.]);
    let mut b = a.clone();
    b.objects.exhaustive = true;
    let initial = a.objects[6].vec(4);
    for _ in 0..80 {
        objects::move_objects(&mut a);
        objects::move_objects(&mut b);
        objects::world_contacts(&mut a);
        objects::world_contacts(&mut b);
        same(&a, &b);
    }
    assert_ne!(a.objects[6].vec(4), initial);
}

#[test]
fn dense_twenty_four_car_world_and_restored_indices_match_every_tick() {
    let (mut track, car) = source();
    track.objects.truncate(6);
    // Dense far scenery plus native kinds near the start and off-terrain.
    for i in 0..16_000 {
        track.objects.push(Object {
            kind: if i % 2 == 0 { 35 } else { 6 },
            auxiliary: 0,
            x: (i % 1024) as u16,
            z: (i / 1024) as u16,
            angle: (i % 62832) as u16,
        });
    }
    for kind in (1..=32).chain([34, 35, 36]) {
        track.objects.push(Object {
            kind,
            auxiliary: 0,
            x: track.objects[0].x + 5,
            z: track.objects[0].z + 5,
            angle: 12000,
        });
    }
    let mut a = construct(&track, &car, 24);
    a.start_grid = None;
    let mut b = a.clone();
    b.objects.exhaustive = true;
    let template = a.clone();
    for tick in 0..100 {
        let keys = vec![[tick < 70, false, tick % 20 < 4, false]; 24];
        let left = step::advance_observed(&mut a, &keys, None).unwrap();
        let right = step::advance_observed(&mut b, &keys, None).unwrap();
        assert_eq!(left.decisions, right.decisions);
        assert_eq!(left.contacts, right.contacts);
        same(&a, &b);
        if tick == 49 {
            a = persistence::restore_binary(&template, a.fields()).unwrap();
            b = persistence::restore_binary(&template, b.fields()).unwrap();
            b.objects.exhaustive = true;
        }
    }
}

#[test]
fn gr2_crossings_driving_and_checkpoint_worlds_match() {
    let (mut track, car) = source();
    track.objects.truncate(6);
    track.pits.clear();
    track.heights.fill(0);
    track.land.fill(1);
    track.water = 0;
    track.size = 255;
    let base = construct(&track, &car, 1);
    for (kind, style) in [(90, 0), (90, 2), (91, 1), (94, 2)] {
        let mut a = base.clone();
        let mut obstacle = object(128 + kind, [100., 0., 100.]);
        obstacle.raw[1] = style;
        obstacle.set_vec(16, [0., 0., 1.]);
        a.objects = records([obstacle]);
        let ramp = kind == 94;
        let v = &mut a.cars[0];
        v.state.set_vec(
            0x58,
            if ramp {
                [86., v.param(0x14), 100.]
            } else {
                [100., v.param(0x14), 80.]
            },
        );
        v.state
            .set_vec(0x7c, if ramp { [0., 0., -1.] } else { [1., 0., 0.] });
        v.state.set_vec(0x88, [0., 1., 0.]);
        v.state
            .set_vec(0x94, if ramp { [1., 0., 0.] } else { [0., 0., 1.] });
        v.state
            .set_vec(0x64, if ramp { [12., 0., 0.] } else { [0., 0., 12.] });
        v.state.set_vec(0x70, [0.; 3]);
        v.state.set(0xa0, 12.);
        let mut b = a.clone();
        b.objects.exhaustive = true;
        let mut peak = 0_f32;
        let mut touched = false;
        for tick in 0..400 {
            step::advance(&mut a, &[[true, false, false, false]]).unwrap();
            step::advance(&mut b, &[[true, false, false, false]]).unwrap();
            same(&a, &b);
            peak = peak.max(a.cars[0].state.vec(0x58)[1]);
            touched |= a.cars[0].state.raw[0xe4..0xe8].contains(&2);
            if tick == 150 {
                a = persistence::restore_binary(&a, a.fields()).unwrap();
            }
        }
        let p = a.cars[0].state.vec(0x58);
        assert!(
            touched,
            "No deck tyre support for {kind}: {p:?}, peak {peak}, flags {:?}",
            &a.cars[0].state.raw[0xe4..0xe8]
        );
        assert!(
            if ramp { p[0] > 111. } else { p[2] > 118. },
            "Did not traverse {kind}: {p:?}, peak {peak}"
        );
        assert!(
            peak > if ramp {
                6.
            } else if kind == 90 {
                4.
            } else {
                0.1
            },
            "Failed elevation for {kind}: {peak}"
        );
    }
}

#[test]
fn gr2_flat_bridge_crossing_stays_smooth() {
    let (mut track, car) = source();
    track.objects.truncate(6);
    track.pits.clear();
    track.heights.fill(0);
    track.land.fill(1);
    track.water = 0;
    track.size = 255;
    let base = construct(&track, &car, 1);
    for (style, speed, direction) in (0..3).flat_map(|style| {
        [12., 20., 35.].into_iter().flat_map(move |speed| {
            [-1., 1.]
                .into_iter()
                .map(move |direction| (style, speed, direction))
        })
    }) {
        let mut world = base.clone();
        let mut bridge = object(219, [100., 0., 100.]);
        bridge.raw[1] = style;
        bridge.set_vec(16, [0., 0., 1.]);
        world.objects = records([bridge]);
        let v = &mut world.cars[0];
        v.state
            .set_vec(0x58, [100., v.param(0x14), 100. - direction * 24.]);
        v.state.set_vec(0x7c, [direction, 0., 0.]);
        v.state.set_vec(0x88, [0., 1., 0.]);
        v.state.set_vec(0x94, [0., 0., direction]);
        v.state.set_vec(0x64, [0., 0., direction * speed]);
        v.state.set_vec(0x70, [0.; 3]);
        v.state.set(0xa0, speed);
        let mut peak = 0_f32;
        let mut lift = 0_f32;
        for _ in 0..300 {
            step::advance(&mut world, &[[true, false, false, false]]).unwrap();
            let v = &world.cars[0];
            peak = peak.max(v.state.vec(0x58)[1] - v.param(0x14));
            lift = lift.max(v.state.vec(0x64)[1]);
            if direction * (v.state.vec(0x58)[2] - 100.) > 24. {
                break;
            }
        }
        assert!(
            peak < 0.1 && lift < 0.5,
            "style {style}, speed {speed}, direction {direction}: peak {peak}, lift {lift}"
        );
        assert!(direction * (world.cars[0].state.vec(0x58)[2] - 100.) > 20.);
    }
}

#[test]
fn gr2_flat_bridge_keeps_rails_underpasses_and_finite_wheel_support() {
    use crate::gr2_objects::{local, point, vector};
    let (track, car) = source();
    let base = construct(&track, &car, 1);
    for style in 0..3 {
        for (yaw, pitch) in [(0_f32, 0_f32), (0.7, 0.15)] {
            let axis = [
                yaw.sin() * pitch.cos(),
                pitch.sin(),
                yaw.cos() * pitch.cos(),
            ];
            let origin = [100., 10., 100.];
            let mut bridge = object(219, origin);
            bridge.raw[1] = style;
            bridge.set_vec(16, axis);
            let mut world = base.clone();
            world.objects = records([bridge]);
            let width = crate::gr2_objects::source(91)
                .unwrap()
                .visual_bounds(style)
                .max[0];
            for (label, position, velocity) in [
                ("underpass", [0., -2., 0.], [10., 0., 0.]),
                ("underside", [0., -0.3, 0.], [0., 4., 0.]),
                ("rail", [width - 0.9, 0.9, 0.], [10., 0., 0.]),
                ("deck end", [0., 0.6, 15.8], [0.; 3]),
            ] {
                let mut v = base.cars[0].clone();
                v.state.set_vec(0x58, point(position, origin, axis));
                v.state.set_vec(0x64, vector(velocity, axis));
                v.state.set_vec(0x70, [0.; 3]);
                for (offset, basis) in [
                    (0x7c, [1., 0., 0.]),
                    (0x88, [0., 1., 0.]),
                    (0x94, [0., 0., 1.]),
                ] {
                    v.state.set_vec(offset, vector(basis, axis));
                }
                for i in 0..4 {
                    v.set_point(
                        i,
                        point([0., -1., if i % 2 == 0 { 15. } else { 19. }], origin, axis),
                    );
                    v.state.raw[0xe4 + i] = 0;
                }
                let before = v.clone();
                objects::car_dispatch(&mut v, &mut world);
                let after = local(v.state.vec(0x64), [0.; 3], axis);
                match label {
                    "underpass" => assert_eq!(v, before),
                    "underside" => assert!(after[1] < 4.),
                    "rail" => assert!(after[0] < 10.),
                    "deck end" => {
                        for i in 0..4 {
                            if i % 2 == 0 {
                                assert_eq!(v.state.raw[0xe4 + i], 2);
                                assert!(v.point(i)[1] > before.point(i)[1]);
                            } else {
                                assert_eq!(v.state.raw[0xe4 + i], 0);
                                assert_eq!(v.point(i), before.point(i));
                            }
                        }
                    }
                    _ => unreachable!(),
                }
            }
        }
    }
}
#[test]
fn gr2_underpasses_and_partial_deck_wheel_support_are_finite() {
    let (track, car) = source();
    let base = construct(&track, &car, 1);
    for kind in [90, 92] {
        let mut w = base.clone();
        let mut o = object(128 + kind, [100., 0., 100.]);
        o.set_vec(16, [0., 0., 1.]);
        w.objects = records([o]);
        let mut v = w.cars[0].clone();
        v.state.set_vec(0x58, [100., 1., 100.]);
        v.state.set_vec(0x64, [15., 0., 0.]);
        for i in 0..4 {
            v.set_point(i, [100. + i as f32 * 0.1, 0., 100.]);
            v.state.raw[0xe4 + i] = 0;
        }
        let before = v.clone();
        objects::car_dispatch(&mut v, &mut w);
        assert!(v == before, "Underpass changed car for {kind}");
    }
    let mut w = base;
    let mut o = object(229, [100., 0., 100.]);
    o.set_vec(16, [0., 0., 1.]);
    w.objects = records([o]);
    let mut v = w.cars[0].clone();
    v.state.set_vec(0x58, [101.4, 2.6, 100.]);
    for i in 0..4 {
        v.set_point(
            i,
            [
                if i % 2 == 0 { 100.5 } else { 102.5 },
                0.,
                99. + i as f32 * 0.5,
            ],
        );
        v.state.raw[0xe4 + i] = 0;
    }
    objects::car_dispatch(&mut v, &mut w);
    for i in 0..4 {
        if i % 2 == 0 {
            assert_eq!(v.point(i)[1], 2.1);
            assert_eq!(v.state.raw[0xe4 + i], 2);
        } else {
            assert_eq!(v.point(i)[1], 0.);
            assert_eq!(v.state.raw[0xe4 + i], 0);
        }
    }
}
#[test]
fn local_water_native_bridge_contacts_stay_global_and_do_not_dry_ground() {
    let (track, car) = source();
    let base = construct(&track, &car, 1);
    for (kind, height, paved) in [(218, 4., true), (229, 2.1, false)] {
        for above in [false, true] {
            let mut w = base.clone();
            let mut o = object(kind, [100., 0., 100.]);
            o.set_vec(16, [0., 0., 1.]);
            w.objects = records([o]);
            let mut v = w.cars[0].clone();
            v.state
                .set_vec(0x58, [100., if above { height + 0.1 } else { 0.5 }, 100.]);
            for i in 0..4 {
                v.set_point(i, [100. + i as f32 * 0.1, 0., 100.]);
                v.state.raw[0xe4 + i] = 0;
            }
            objects::car_dispatch(&mut v, &mut w);
            for i in 0..4 {
                let flag = v.state.raw[0xe4 + i];
                assert_eq!(flag >= 2, above);
                let surface = w.local_water.surface(0, i, 2, flag);
                if above {
                    assert_eq!(surface == 1, paved);
                    for _ in 0..100 {
                        w.local_water.dry(surface, v.point(i), 1., 20., 1., 1);
                    }
                    assert!(w.local_water.cells.iter().all(|&b| b == 0));
                    for _ in 0..100 {
                        w.local_water.dry(0, v.point(i), 1., 20., 1., 1);
                    }
                    assert_eq!(w.local_water.sample(surface, v.point(i), 1.), 1.);
                    // Clear for the next wheel's independent test.
                    w.local_water.cells.fill(0);
                } else {
                    assert_eq!(surface, 0);
                }
            }
        }
    }
}

#[test]
fn shared_clearance_regions_reproduce_every_query_and_fall_back_outside_their_cover() {
    let mut seed = 0x2545_f491_u32;
    let mut random = move || {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (seed >> 8) as f32 / (1 << 24) as f32
    };
    let mut placed = Vec::new();
    for i in 0..90 {
        let kind = [138, 147, 1, 10, 172, 158, 32, 33][i % 8];
        let mut o = object(
            kind,
            [random() * 80. - 40., random() * 4., random() * 80. - 40.],
        );
        o.raw[2] = u8::from(kind < 128 && kind != 32 && kind != 33);
        let yaw = random() * std::f32::consts::TAU;
        // Every third placement is tilted or scaled, so it uses an envelope.
        let tilt = if i % 3 == 0 { 0.3 } else { 0. };
        o.set_vec(16, [yaw.sin(), tilt, yaw.cos()]);
        placed.push(o);
    }
    placed.push(object(36, [5., 0., 5.]));
    let mut objects = records(placed);
    let groups: Vec<Vec<(V3, f32)>> = (0..200)
        .map(|_| {
            let start = [random() * 90. - 45., random() * 3., random() * 90. - 45.];
            let heading = random() * std::f32::consts::TAU;
            (1..=12)
                .map(|i| {
                    let along = i as f32 * (1. + random() * 2.7);
                    let p = [
                        start[0] + heading.sin() * along,
                        start[1],
                        start[2] + heading.cos() * along,
                    ];
                    (p, 5. + random() * 1.5)
                })
                .collect()
        })
        .collect();
    fn check(objects: &Objects, region: &mut ClearanceRegion<'_>, queries: &[(V3, f32)]) {
        let mut result = vec![usize::MAX];
        for &(p, radius) in queries {
            objects.clearance_candidates_in(region, p, radius, &mut result);
            assert_eq!(
                result,
                objects.clearance_candidates(p, radius),
                "{p:?} {radius}"
            );
        }
    }
    // A cold index has no region and keeps the exhaustive fallback.
    let mut region = objects.clearance_region(groups[0].iter().copied());
    assert!(region.0.is_none());
    check(&objects, &mut region, &groups[0]);
    objects.moving();
    let index = objects.index.as_ref().unwrap();
    assert!(
        !index.global.is_empty()
            && !index.moving.is_empty()
            && !index.clearance_unbounded.is_empty(),
        "Cover global, moving and envelope entries"
    );
    for group in &groups {
        let mut region = objects.clearance_region(group.iter().copied());
        assert!(region.0.is_some());
        // Repeat the group so later queries reuse every visited cell list.
        check(&objects, &mut region, group);
        check(&objects, &mut region, group);
        // Queries outside the covered cells use their own broad phase.
        let outside: Vec<_> = group
            .iter()
            .map(|&(p, r)| ([p[0] + 30., p[1], p[2]], r))
            .collect();
        check(&objects, &mut region, &outside);
    }
    // A group containing an unindexable query keeps every query on its own path.
    let mut invalid = groups[1].clone();
    invalid.push(([f32::NAN, 0., 0.], 6.));
    let mut region = objects.clearance_region(invalid.iter().copied());
    assert!(region.0.is_none());
    check(&objects, &mut region, &invalid);
    // Contact movement keeps the index; moving objects use current positions.
    let moving = objects.len() - 1;
    objects.contact_records()[moving].set_vec(4, groups[2][4].0);
    let mut region = objects.clearance_region(groups[2].iter().copied());
    check(&objects, &mut region, &groups[2]);
    // Another index never supplies cell lists to this region.
    let mut other = objects.clone();
    other[6].set_vec(4, groups[2][0].0);
    other.moving();
    check(&other, &mut region, &groups[2]);
    assert!(
        other
            .clearance_candidates(groups[2][0].0, groups[2][0].1)
            .contains(&6)
    );
}
