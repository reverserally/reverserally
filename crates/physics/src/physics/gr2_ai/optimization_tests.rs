//! Deterministic work counts and equivalence against the unoptimized queries.
//! The reference switch and counters do not exist in playable builds.
use super::*;
use crate::{
    assets::car,
    physics::{
        ai_module, persistence, step,
        world::{IDS, Participant},
    },
};
use std::cell::Cell;

#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Work {
    pub fields: u64,
    pub overlap_queries: u64,
    pub height_samples: u64,
    pub projections: u64,
    pub return_footprints: u64,
    pub return_searches: u64,
    pub return_reuses: u64,
    pub forecast_steps: u64,
    pub merge_positions: u64,
    pub scenery_reach_skips: u64,
    pub merge_scenery_candidates: u64,
}

#[derive(Clone, Copy, Default)]
struct Capture {
    active: bool,
    reference: bool,
    merge: bool,
    work: Work,
}
thread_local! { static CAPTURE: Cell<Capture> = Cell::default(); }

pub(super) fn reference() -> bool {
    CAPTURE.get().reference
}
pub(super) fn serial() -> bool {
    CAPTURE.get().active
}
pub(super) fn in_merge() -> bool {
    CAPTURE.get().merge
}
pub(super) fn set_merge(merge: bool) {
    let mut capture = CAPTURE.get();
    capture.merge = merge;
    CAPTURE.set(capture);
}
pub(super) fn count(f: impl FnOnce(&mut Work)) {
    let mut capture = CAPTURE.get();
    if capture.active {
        f(&mut capture.work);
        CAPTURE.set(capture);
    }
}
pub(super) fn capture<T>(reference: bool, f: impl FnOnce() -> T) -> (T, Work) {
    struct Restore(Capture);
    impl Drop for Restore {
        fn drop(&mut self) {
            CAPTURE.set(self.0);
        }
    }
    let _restore = Restore(CAPTURE.replace(Capture {
        active: true,
        reference,
        ..Default::default()
    }));
    let result = f();
    (result, CAPTURE.get().work)
}

pub(super) fn cadwell() -> World {
    let track = Track::decode(include_bytes!(
        "../../../../../assets/tracks/RR/Cadwell_Park.track"
    ))
    .unwrap();
    let car = car::decode_pack(include_bytes!(
        "../../../../../assets/cars/RR/ReverseRally.car"
    ))
    .unwrap()
    .remove(1);
    let roster: Vec<_> = IDS
        .iter()
        .take(24)
        .map(|id| Participant {
            id: (*id).into(),
            car: car.clone(),
            skill: Some(100),
        })
        .collect();
    let mut world =
        World::construct(&track, &roster, 0, Default::default(), 0, None, true).unwrap();
    ai_module::select(&mut world, &track, ai_module::AiModule::Gr2).unwrap();
    world.start_grid = None;
    world.tick = 3000;
    world
}

#[test]
fn cadwell_overlap_matches_complete_fields_across_banking_and_route_wraps() {
    let mut world = cadwell();
    for case in 0..48 {
        for slot in 0..world.cars.len() {
            let route = world.gr2_ai.as_ref().unwrap().route_for(slot);
            let index = (case * 17 + slot * (1 + case % 7)) % route.samples.len();
            let sample = &route.samples[index];
            let lateral = (slot % 5) as f32 - 2.;
            let x = sample.position[0] + sample.tangent[1] * lateral;
            let z = sample.position[1] - sample.tangent[0] * lateral;
            let y = world.heightmap.height([x, 0., z], true)
                + world.cars[slot].param(0x14)
                + if (case + slot) % 5 == 0 { 6. } else { 0. };
            let progress = sample.distance;
            world.cars[slot].state.set_vec(0x58, [x, y, z]);
            let driver = &mut world.gr2_ai.as_mut().unwrap().drivers[slot];
            driver.initialized = case % 3 != 0;
            driver.progress = progress;
            driver.lateral_error = lateral;
            driver.traffic_target = (case % 2 == 0).then_some((slot + 12) % 24);
        }
        world.hotlap = case % 13 == 0;
        for slot in 0..24 {
            let d = &world.gr2_ai.as_ref().unwrap().drivers[slot];
            let (before, _) = capture(true, || traffic::overlap(&world, slot, d));
            let (after, _) = capture(false, || traffic::overlap(&world, slot, d));
            assert_eq!(
                before.to_bits(),
                after.to_bits(),
                "case {case}, slot {slot}"
            );
        }
    }
}

#[test]
fn forecast_optimizations_preserve_decisions_worlds_and_work_budgets() {
    let base = cadwell();
    for planning in [Planning::Full, Planning::Economy] {
        let mut pack = base.clone();
        pack.gr2_ai.as_mut().unwrap().planning = planning;
        let mut returning = super::passing_tests::straight(planning, 3.);
        super::passing_tests::pose(&mut returning, 1, 5., 123., 0.);
        for (name, mut after, ticks) in [("cadwell", pack, 120), ("return", returning, 24)] {
            let mut before = after.clone();
            let keys = vec![[false; 4]; after.cars.len()];
            let (reference_decisions, reference_work) = capture(true, || {
                (0..ticks)
                    .map(|_| {
                        step::advance_observed(&mut before, &keys, None)
                            .unwrap_or_else(|error| {
                                panic!(
                                    "reference {name}, {planning:?}, tick {}: {error}",
                                    before.tick
                                )
                            })
                            .decisions
                    })
                    .collect::<Vec<_>>()
            });
            let (optimized_decisions, optimized_work) = capture(false, || {
                (0..ticks)
                    .map(|_| {
                        step::advance_observed(&mut after, &keys, None)
                            .unwrap_or_else(|error| {
                                panic!(
                                    "optimized {name}, {planning:?}, tick {}: {error}",
                                    after.tick
                                )
                            })
                            .decisions
                    })
                    .collect::<Vec<_>>()
            });
            assert_eq!(
                reference_decisions, optimized_decisions,
                "{name}, {planning:?}"
            );
            crate::assert_same_fields!(before, after, "{name}, {planning:?}");
            assert_eq!(reference_work.forecast_steps, optimized_work.forecast_steps);
            assert_eq!(
                reference_work.return_footprints,
                optimized_work.return_footprints
            );
            assert_eq!(
                reference_work.overlap_queries,
                optimized_work.overlap_queries
            );
            assert!(optimized_work.fields <= reference_work.fields);
            assert!(optimized_work.height_samples <= reference_work.height_samples);
            assert!(optimized_work.projections <= reference_work.projections);
            assert!(optimized_work.return_searches <= reference_work.return_searches);
            assert_eq!(
                reference_work.merge_scenery_candidates,
                optimized_work.merge_scenery_candidates
            );
            assert_eq!(reference_work.scenery_reach_skips, 0);
            assert!(optimized_work.merge_positions <= reference_work.merge_positions);
            if name == "cadwell" {
                assert!(optimized_work.fields < reference_work.fields);
                assert!(optimized_work.scenery_reach_skips > 0);
                assert!(optimized_work.return_searches < reference_work.return_searches / 10);
            } else {
                assert!(optimized_work.projections < reference_work.projections);
                assert!(optimized_work.return_searches < reference_work.return_searches);
            }
        }
    }
    let mut banked = base;
    for car in banked.cars.iter_mut().skip(1) {
        let mut p = car.state.vec(0x58);
        p[1] += 8.;
        car.state.set_vec(0x58, p);
    }
    let original = banked.cars[0].state.vec(0x58);
    let mut query = || {
        [0., 3., 8.].map(|raised| {
            let mut p = original;
            p[1] += raised;
            banked.cars[0].state.set_vec(0x58, p);
            let field = traffic::Field::new(&banked, 0);
            (
                field.opponents(),
                field
                    .overlap(&banked.gr2_ai.as_ref().unwrap().drivers[0])
                    .to_bits(),
            )
        })
    };
    let (reference_values, reference_work) = capture(true, &mut query);
    let (optimized_values, optimized_work) = capture(false, query);
    assert_eq!(reference_values, optimized_values);
    assert!(optimized_work.height_samples < reference_work.height_samples);
}

#[test]
fn return_validation_is_reused_only_briefly_during_an_uninterrupted_return() {
    let mut world = super::passing_tests::straight(Planning::Full, 3.);
    super::passing_tests::pose(&mut world, 1, 5., 123., 0.);
    let tick = world.tick;
    let propose = |world: &mut World, state: Option<[u64; 2]>| {
        world.gr2_ai.as_mut().unwrap().drivers[0].return_checked = state;
        let (checked, work) = capture(false, || {
            super::merge::proposal(&world.cars[0], 0, world).map(|m| m.checked)
        });
        (checked, work.return_footprints, work.return_reuses)
    };
    let recheck = super::merge::RECHECK_TICKS;
    assert_eq!(propose(&mut world, None), (Some(tick), 12, 0));
    for checked in tick - recheck + 1..tick {
        assert_eq!(
            propose(&mut world, Some([checked, tick - 1])),
            (Some(checked), 0, 1)
        );
    }
    // An expired or interrupted return repeats the full validation.
    for state in [[tick - recheck, tick - 1], [tick - 2, tick - 2]] {
        assert_eq!(propose(&mut world, Some(state)), (Some(tick), 12, 0));
    }
    // Reuse never skips eligibility, displacement or crest checks.
    let mut crest = world.clone();
    let ai = crest.gr2_ai.as_mut().unwrap();
    let mut route = (*ai.route).clone();
    for s in &mut route.samples {
        s.crest = 1.;
    }
    ai.route = route.into();
    ai.other_routes[0] = ai.route.clone();
    assert_eq!(
        propose(&mut crest, Some([tick - 1, tick - 1])),
        (None, 0, 0)
    );
    let mut aligned = world.clone();
    super::passing_tests::pose(&mut aligned, 0, 90., 1., 50.);
    assert_eq!(
        propose(&mut aligned, Some([tick - 1, tick - 1])),
        (None, 0, 0)
    );
    let mut traffic = world.clone();
    traffic.gr2_ai.as_mut().unwrap().drivers[0].traffic_tracking = true;
    assert_eq!(
        propose(&mut traffic, Some([tick - 1, tick - 1])),
        (None, 0, 0)
    );

    // Live control follows the same window, and saved worlds keep it.
    world.gr2_ai.as_mut().unwrap().drivers[0].return_checked = None;
    let keys = [[false; 4]; 2];
    let (mut reused, mut validated) = (0, 0);
    for _ in 0..24 {
        let previous = world.gr2_ai.as_ref().unwrap().drivers[0].return_checked;
        step::advance(&mut world, &keys).unwrap();
        let Some([checked, used]) = world.gr2_ai.as_ref().unwrap().drivers[0].return_checked else {
            continue;
        };
        assert_eq!(used, world.tick - 1);
        assert!(used - checked < recheck);
        if checked == used {
            validated += 1;
        } else {
            assert_eq!(previous.map(|[c, _]| c), Some(checked));
            reused += 1;
        }
        let restored = persistence::restore_binary(&world, world.fields()).unwrap();
        assert_eq!(
            restored.gr2_ai.as_ref().unwrap().drivers,
            world.gr2_ai.as_ref().unwrap().drivers
        );
    }
    assert!(validated > 0 && reused >= validated, "{validated} {reused}");
    let route = world.gr2_ai.as_ref().unwrap().route_for(0).clone();
    let mut d = Driver::default();
    for (state, valid) in [
        ([tick - recheck + 1, tick], true),
        ([tick - recheck, tick], false),
        ([tick, tick - 1], false),
    ] {
        d.return_checked = Some(state);
        assert_eq!(d.validate(&route).is_ok(), valid, "{state:?}");
    }
}

#[test]
fn cached_contact_cells_read_ground_that_changed_after_they_were_cached() {
    let mut world = cadwell();
    let keys = vec![[false; 4]; 24];
    // Fill this thread's contact cells from the unchanged ground.
    capture(false, || {
        for _ in 0..24 {
            step::advance(&mut world, &keys).unwrap();
        }
    });
    let ice = (0..48)
        .find(|&m| {
            world.cars[0].param(0x2c + 4 * crate::physics::surfaces::index(m))
                < world.cars[0].param(0x34) * 0.8
        })
        .unwrap();
    let route = world.gr2_ai.as_ref().unwrap().route_for(0).clone();
    let side = world.surface_side();
    let mut changed = 0;
    for sample in route.samples.iter().step_by(3) {
        let x = (sample.position[0] / world.drawing.cell) as usize;
        let z = (sample.position[1] / world.drawing.cell) as usize;
        for (x, z) in [(x, z), (x + 1, z), (x, z + 1), (x + 1, z + 1)] {
            if x < side && z < side && world.material[z * side + x] != ice {
                world.material[z * side + x] = ice;
                changed += 1;
            }
        }
    }
    assert!(changed > 100);
    let mut reference = world.clone();
    let run = |world: &mut World, reference| {
        capture(reference, || {
            (0..48)
                .map(|_| {
                    step::advance_observed(world, &keys, None)
                        .unwrap()
                        .decisions
                })
                .collect::<Vec<_>>()
        })
        .0
    };
    let expected = run(&mut reference, true);
    let actual = run(&mut world, false);
    assert_eq!(expected, actual);
    crate::assert_same_fields!(reference, world);
}
