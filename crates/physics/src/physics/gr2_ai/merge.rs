//! A wide, gradual return from a displaced line. This is a geometric driving
//! proposal shared by live control and forecasts, not a scripted maneuver.
use super::{Driver, Route, corridor, track_position};
use crate::physics::{records::Vehicle, world::World};

/// Ticks of continuous return covered by one full scenery and corridor
/// validation. Path geometry and crests are still checked on every tick, and
/// the far end of the path advances only a few metres before the next check.
pub(super) const RECHECK_TICKS: u64 = 4;

pub(super) struct Merge {
    pub progress: f32,
    pub offset: f32,
    pub length: f32,
    pub preview: f32,
    bounded: bool,
    /// Tick of the full scenery and corridor validation this return relies on.
    pub checked: u64,
}

/// Index of the last sample at or before `distance`, as found by a binary
/// search of the lap. Route distances never decrease, so walking from a nearby
/// index reaches the same boundary. A distant hint falls back to the search.
fn locate(samples: &[super::Sample], distance: f32, hint: usize) -> usize {
    let mut i = hint.min(samples.len() - 1);
    if samples[i].distance <= distance {
        for _ in 0..8 {
            if i + 1 == samples.len() || samples[i + 1].distance > distance {
                return i;
            }
            i += 1;
        }
        #[cfg(test)]
        super::optimization_tests::count(|work| work.return_searches += 1);
        i + samples[i + 1..].partition_point(|s| s.distance <= distance)
    } else {
        for _ in 0..8 {
            if i == 0 {
                return 0;
            }
            i -= 1;
            if samples[i].distance <= distance {
                return i;
            }
        }
        #[cfg(test)]
        super::optimization_tests::count(|work| work.return_searches += 1);
        samples[..i]
            .partition_point(|s| s.distance <= distance)
            .saturating_sub(1)
    }
}

impl Merge {
    pub fn position(&self, route: &Route, ahead: f32) -> [f32; 2] {
        #[cfg(test)]
        super::optimization_tests::count(|work| work.return_searches += 1);
        let distance = self.distance(route, ahead);
        let i = route
            .samples
            .partition_point(|s| s.distance <= distance)
            .saturating_sub(1);
        self.interpolate(route, ahead, distance, i)
    }

    /// The same point as `position`, located from the sample index of a
    /// nearby preview point. The cursor receives this point's sample index.
    pub fn position_near(&self, route: &Route, ahead: f32, cursor: &mut usize) -> [f32; 2] {
        #[cfg(test)]
        if super::optimization_tests::reference() {
            super::optimization_tests::count(|work| work.return_searches += 1);
            let distance = (self.progress + ahead).rem_euclid(route.length);
            *cursor = route
                .samples
                .partition_point(|s| s.distance <= distance)
                .saturating_sub(1);
            return self.interpolate(route, ahead, distance, *cursor);
        }
        let distance = self.distance(route, ahead);
        *cursor = locate(&route.samples, distance, *cursor);
        self.interpolate(route, ahead, distance, *cursor)
    }

    /// Equal to `rem_euclid` for every value: inside one lap on either side,
    /// the remainder is a single exact subtraction or the same addition.
    fn distance(&self, route: &Route, ahead: f32) -> f32 {
        let distance = self.progress + ahead;
        super::wrapped_distance(distance, route.length)
    }

    fn interpolate(&self, route: &Route, ahead: f32, distance: f32, i: usize) -> [f32; 2] {
        #[cfg(test)]
        super::optimization_tests::count(|work| work.merge_positions += 1);
        let a = &route.samples[i];
        let b = &route.samples[(i + 1) % route.samples.len()];
        let end = if i + 1 == route.samples.len() {
            route.length
        } else {
            b.distance
        };
        let t = (distance - a.distance) / (end - a.distance).max(0.001);
        let point = |sample: &super::Sample, along: f32| {
            let t = (along / self.length).clamp(0., 1.);
            // Keep the return continuous from the actual displacement. Local
            // width clipping can hide an obstructed approach with a sideways
            // jump; the proposal's clearance checks must reject that path.
            let offset = self.offset * (1. - t * t * (3. - 2. * t));
            let offset = if self.bounded {
                offset.clamp(
                    -(sample.cut_room[0] - 0.75).max(0.),
                    (sample.cut_room[1] - 0.75).max(0.),
                )
            } else {
                offset
            };
            [
                sample.position[0] + sample.tangent[1] * offset,
                sample.position[1] - sample.tangent[0] * offset,
            ]
        };
        let span = end - a.distance;
        let a = point(a, ahead - t * span);
        let b = point(b, ahead + (1. - t) * span);
        std::array::from_fn(|i| a[i] + t * (b[i] - a[i]))
    }

    pub fn target(&self, route: &Route) -> [f32; 2] {
        self.position(route, self.preview)
    }
    /// Path curvature over 16 m and its middle point. Each cursor follows one
    /// of the three preview points as the caller walks forward along the route.
    pub fn curvature_near(
        &self,
        route: &Route,
        ahead: f32,
        cursors: &mut [usize; 3],
    ) -> (f32, [f32; 2]) {
        let [behind, middle, beyond] = cursors;
        let a = self.position_near(route, ahead - 8., behind);
        let b = self.position_near(route, ahead, middle);
        let c = self.position_near(route, ahead + 8., beyond);
        let ab = [b[0] - a[0], b[1] - a[1]];
        let bc = [c[0] - b[0], c[1] - b[1]];
        let ac = [c[0] - a[0], c[1] - a[1]];
        let curvature = 2. * (ab[0] * bc[1] - ab[1] * bc[0]).abs()
            / (corridor::norm(ab) * corridor::norm(bc) * corridor::norm(ac)).max(0.01);
        (curvature, b)
    }
}

pub(super) fn proposal(car: &Vehicle, slot: usize, world: &World) -> Option<Merge> {
    #[cfg(feature = "ai-profile")]
    let _profile = crate::ai_profile::Scope::new(crate::ai_profile::Stage::Merge);
    let ai = world.gr2_ai.as_ref()?;
    let route = ai.route_for(slot);
    let mut d: Driver = ai.drivers[slot].clone();
    if !eligible(&d, world.tick) {
        return None;
    }
    track_position(car, route, &mut d);
    checked_proposal(car, slot, world, &d)
}

pub(super) fn proposal_tracked(car: &Vehicle, slot: usize, world: &World) -> Option<Merge> {
    #[cfg(feature = "ai-profile")]
    let _profile = crate::ai_profile::Scope::new(crate::ai_profile::Stage::Merge);
    let d = &world.gr2_ai.as_ref()?.drivers[slot];
    if !eligible(d, world.tick) {
        return None;
    }
    checked_proposal(car, slot, world, d)
}

fn eligible(d: &Driver, tick: u64) -> bool {
    d.consistency.active(tick) == super::consistency::Mistake::None
        && d.pit.phase == super::pit::Phase::Racing
        && !d.traffic_active
        && !d.traffic_tracking
}

fn checked_proposal(car: &Vehicle, slot: usize, world: &World, d: &Driver) -> Option<Merge> {
    let ai = world.gr2_ai.as_ref()?;
    let route = ai.route_for(slot);
    if d.lateral_error.abs() < 1.5 {
        return None;
    }
    let v = car.state.vec(0x64);
    let speed = corridor::norm([v[0], v[2]]);
    // The previous tick followed a return validated within the recheck window.
    let reused = d.return_checked.filter(|&[checked, used]| {
        used.checked_add(1) == Some(world.tick)
            && world
                .tick
                .checked_sub(checked)
                .is_some_and(|age| age < RECHECK_TICKS)
    });
    let result = Merge {
        progress: d.progress,
        offset: d.lateral_error,
        length: (speed * 1.6).max(18. + d.lateral_error.abs() * 2.),
        preview: (5. + speed * 0.45).clamp(6., 22.),
        // Traffic keeps its established lane guidance. A displaced body already
        // outside the road also needs a guide into legal space. Native forecasts
        // still validate actual motion in both cases.
        bounded: (!world.hotlap && world.cars.len() > 1)
            || route
                .corridor
                .clearance_capped(&corridor::footprint(car), d.segment, 0.1)
                < -0.1,
        checked: reused.map_or(world.tick, |[checked, _]| checked),
    };
    // Only propose a forward corridor route with clearance from scenery.
    // Crests and obstructed returns retain the ordinary safety controller.
    // Every footprint must pass, so the checks run in stages: path geometry
    // and crests first, then scenery and the corridor boundary. A return in
    // progress repeats the second stage every `RECHECK_TICKS` ticks.
    // Footprints advance 1-3.7 m along the path, so each lookup starts from
    // the previous point's sample instead of searching the whole lap.
    #[cfg(feature = "ai-profile")]
    let geometry_profile = crate::ai_profile::Scope::new(crate::ai_profile::Stage::MergeGeometry);
    let mut cursor = d.segment;
    let mut footprints = [([0f32; 2], [0f32; 2], 0usize); 12];
    for (i, footprint) in (1..=12).zip(&mut footprints) {
        let ahead = i as f32 * result.preview / 6.;
        let p = result.position_near(route, ahead, &mut cursor);
        let hint = cursor;
        // A closed route wraps this distance exactly as the merge path does.
        let sample = if route.closed {
            &route.samples[hint]
        } else {
            route.sample(d.progress + ahead)
        };
        #[cfg(test)]
        let (sample, hint) = if super::optimization_tests::reference() {
            super::optimization_tests::count(|work| work.return_searches += 2);
            (
                route.sample(d.progress + ahead),
                route
                    .samples
                    .partition_point(|s| {
                        s.distance <= (d.progress + ahead).rem_euclid(route.length)
                    })
                    .saturating_sub(1),
            )
        } else {
            (sample, hint)
        };
        if sample.crest > 0.1 {
            return None;
        }
        let next = result.position_near(route, ahead + 1., &mut cursor);
        let delta = [next[0] - p[0], next[1] - p[1]];
        let norm = corridor::norm(delta).max(0.001);
        *footprint = (p, delta.map(|v| v / norm), hint);
    }
    if reused.is_some() {
        #[cfg(test)]
        super::optimization_tests::count(|work| work.return_reuses += 1);
        return Some(result);
    }
    let queries = footprints.map(|(p, tangent, _)| Route::scenery_query(world, car, p, tangent));
    #[cfg(feature = "ai-profile")]
    drop(geometry_profile);
    // One broad phase covers the whole return. Each footprint still receives
    // exactly its own candidates and the complete ordered narrow phase.
    #[cfg(test)]
    let reference = super::optimization_tests::reference();
    #[cfg(not(test))]
    let reference = false;
    let mut region = {
        #[cfg(feature = "ai-profile")]
        let _profile = crate::ai_profile::Scope::new(crate::ai_profile::Stage::MergeScenery);
        (!reference).then(|| world.objects.clearance_region(queries.iter().copied()))
    };
    let mut candidates = Vec::new();
    #[cfg(test)]
    super::optimization_tests::set_merge(true);
    #[cfg(test)]
    struct Clear;
    #[cfg(test)]
    impl Drop for Clear {
        fn drop(&mut self) {
            super::optimization_tests::set_merge(false);
        }
    }
    #[cfg(test)]
    let _clear = Clear;
    for (&(p, tangent, hint), &(center, radius)) in footprints.iter().zip(&queries) {
        #[cfg(test)]
        super::optimization_tests::count(|work| work.return_footprints += 1);
        let scenery_clear = {
            #[cfg(feature = "ai-profile")]
            let _profile = crate::ai_profile::Scope::new(crate::ai_profile::Stage::MergeScenery);
            if let Some(region) = &mut region {
                world
                    .objects
                    .clearance_candidates_in(region, center, radius, &mut candidates);
                // Uncounted test-build merges prove the shared broad phase exact.
                #[cfg(test)]
                if !super::optimization_tests::serial() {
                    assert_eq!(
                        candidates,
                        world.objects.clearance_candidates(center, radius),
                        "Shared region changed clearance candidates"
                    );
                }
            } else {
                candidates = world.objects.clearance_candidates(center, radius);
            }
            Route::scenery_clear_among(world, car, p, tangent, false, center[1], &candidates)
        };
        if !scenery_clear {
            return None;
        }
        let clearance = {
            #[cfg(feature = "ai-profile")]
            let _profile = crate::ai_profile::Scope::new(crate::ai_profile::Stage::MergeBoundary);
            route.corridor.clearance_capped(
                &corridor::rectangle(p, tangent, car.param(0x10), car.param(0x18)),
                hint,
                0.1,
            )
        };
        if clearance < -0.1 {
            return None;
        }
    }
    Some(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        assets::{car, track::Track},
        physics::world::Participant,
    };

    #[test]
    fn nearby_path_lookups_match_lap_searches_bitwise() {
        let points = [[0., 0.], [30., 25.], [60., 0.], [30., -25.]];
        let guidance = [
            [0., -4., 5.],
            [90., -4., 5.],
            [180., -4., 5.],
            [270., -4., 5.],
        ];
        let mut tied = Route::new(&points, &guidance).unwrap();
        // Repeated distances exercise the first index after a run of ties.
        for i in (10..tied.samples.len() - 1).step_by(7) {
            tied.samples[i + 1].distance = tied.samples[i].distance;
        }
        let routes = [
            Route::new(&points, &guidance).unwrap(),
            Route::open(&points, &guidance).unwrap(),
            tied,
        ];
        for mut route in routes {
            for (i, sample) in route.samples.iter_mut().enumerate() {
                sample.cut_room = [(i % 5) as f32, (i % 3) as f32 + 0.5];
            }
            let length = route.length;
            let n = route.samples.len();
            let distances: Vec<_> = route.samples.iter().map(|s| s.distance).collect();
            for progress in [0., 0.3, length * 0.5, length - 0.01, length] {
                let mut aheads = vec![
                    -0.,
                    -progress,
                    length - progress,
                    2. * length - progress,
                    -length - progress,
                    3. * length,
                    -3. * length,
                    f32::NAN,
                    f32::INFINITY,
                    f32::NEG_INFINITY,
                ];
                aheads.extend(distances.iter().map(|d| d - progress));
                aheads.extend((-90..=90).map(|k| k as f32 * 0.37 + length * (k % 3) as f32));
                for bounded in [false, true] {
                    let merge = Merge {
                        progress,
                        offset: 2.5,
                        length: 30.,
                        preview: 10.,
                        bounded,
                        checked: 0,
                    };
                    let mut walking = 0;
                    for &ahead in &aheads {
                        let wrapped = (progress + ahead).rem_euclid(length);
                        assert_eq!(
                            merge.distance(&route, ahead).to_bits(),
                            wrapped.to_bits(),
                            "{progress} {ahead}"
                        );
                        let i = route
                            .samples
                            .partition_point(|s| s.distance <= wrapped)
                            .saturating_sub(1);
                        let expected = merge.interpolate(&route, ahead, wrapped, i);
                        let expected = expected.map(f32::to_bits);
                        assert_eq!(merge.position(&route, ahead).map(f32::to_bits), expected);
                        for hint in [0, n / 2, n - 1, n + 4, i.saturating_sub(3), i + 2, walking] {
                            let mut cursor = hint;
                            let point = merge.position_near(&route, ahead, &mut cursor);
                            assert_eq!(point.map(f32::to_bits), expected, "{progress} {ahead}");
                            assert_eq!(cursor, i, "{progress} {ahead} {hint}");
                        }
                        merge.position_near(&route, ahead, &mut walking);
                    }
                }
            }
        }
    }

    #[test]
    fn scenery_reach_skips_only_boxes_that_cannot_reject_the_body() {
        let track = Track::decode(include_bytes!(
            "../../../../../assets/tracks/RR/Mandalika.track"
        ))
        .unwrap();
        let car = car::decode_pack(include_bytes!(
            "../../../../../assets/cars/RR/ReverseRally.car"
        ))
        .unwrap()
        .remove(1);
        let mut w = World::construct(
            &track,
            &[Participant {
                id: "Player".into(),
                car,
                skill: Some(100),
            }],
            0,
            Default::default(),
            0,
            None,
            false,
        )
        .unwrap();
        let mut seed = 0x9e37_79b9_u32;
        let mut random = move || {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (seed >> 8) as f32 / (1 << 24) as f32
        };
        let (mut reached, mut clear, mut blocked) = (0, 0, 0);
        for gr1 in [false, true] {
            for spec in crate::gr2_objects::SPECS {
                for style in 0..spec.styles.len() as u8 {
                    let kind = if gr1 {
                        let Some((kind, _)) = crate::gr1_objects::counterpart(spec.source, style)
                        else {
                            continue;
                        };
                        kind
                    } else {
                        spec.kind()
                    };
                    for _ in 0..3 {
                        let yaw = random() * std::f32::consts::TAU;
                        // Unit frames within the index tolerance use the reach.
                        let scale = 1. + (random() - 0.5) * 0.00019;
                        let axis = [yaw.sin() * scale, 0., yaw.cos() * scale];
                        let y = w.heightmap.height([70., 0., 70.], true);
                        let mut object = crate::physics::records::ObjectRecord::default();
                        object.raw[0] = kind;
                        object.raw[1] = style;
                        object.raw[2] = u8::from(gr1);
                        object.set_vec(4, [70., y + (random() - 0.5) * 2., 70.]);
                        object.set_vec(16, axis);
                        let mut records = vec![crate::physics::records::ObjectRecord::default(); 6];
                        records.push(object);
                        w.objects = records.into();
                        w.objects.clearance_exhaustive = false;
                        w.objects.moving();
                        let Some([cx, cz, parts]) = w.objects.clearance_reach(6) else {
                            continue;
                        };
                        reached += 1;
                        for _ in 0..80 {
                            // Concentrate poses around the skip threshold.
                            let distance = random() * (parts + 6.);
                            let bearing = random() * std::f32::consts::TAU;
                            let p = [cx + bearing.sin() * distance, cz + bearing.cos() * distance];
                            let heading = random() * std::f32::consts::TAU;
                            for length in [1., 0.4, 1.6] {
                                let tangent = [heading.sin() * length, heading.cos() * length];
                                for envelope in [false, true] {
                                    w.objects.clearance_exhaustive = false;
                                    let indexed = Route::scenery_clear_shape(
                                        &w, &w.cars[0], p, tangent, envelope,
                                    );
                                    w.objects.clearance_exhaustive = true;
                                    let exhaustive = Route::scenery_clear_shape(
                                        &w, &w.cars[0], p, tangent, envelope,
                                    );
                                    assert_eq!(
                                        indexed, exhaustive,
                                        "kind {kind} gr1 {gr1} style {style} p {p:?} tangent {tangent:?} envelope {envelope}"
                                    );
                                    clear += usize::from(exhaustive);
                                    blocked += usize::from(!exhaustive);
                                }
                            }
                        }
                    }
                }
            }
        }
        assert!(
            reached > 200 && clear > 10_000 && blocked > 10_000,
            "{reached} {clear} {blocked}"
        );
    }

    #[test]
    fn indexed_scenery_clearance_matches_all_object_styles_and_rotated_envelopes() {
        let track = Track::decode(include_bytes!(
            "../../../../../assets/tracks/RR/Mandalika.track"
        ))
        .unwrap();
        let car = car::decode_pack(include_bytes!(
            "../../../../../assets/cars/RR/ReverseRally.car"
        ))
        .unwrap()
        .remove(1);
        let mut w = World::construct(
            &track,
            &[Participant {
                id: "Player".into(),
                car,
                skill: Some(100),
            }],
            0,
            Default::default(),
            0,
            None,
            false,
        )
        .unwrap();
        for gr1 in [false, true] {
            for spec in crate::gr2_objects::SPECS {
                for (style, shape) in spec.styles.iter().enumerate() {
                    let kind = if gr1 {
                        let Some((kind, _)) =
                            crate::gr1_objects::counterpart(spec.source, style as u8)
                        else {
                            continue;
                        };
                        kind
                    } else {
                        spec.kind()
                    };
                    let parts = if gr1 {
                        crate::gr1_objects::colliders(kind, style as u8)
                    } else {
                        shape.colliders()
                    };
                    for (yaw, pitch, scale) in [
                        (0f32, 0f32, 1.),
                        (0.7, 0., 1.),
                        (0.7, 0.35, 1.),
                        (0.7, 0.35, 0.25),
                        (0.7, 0.35, 2.),
                        (0.7, 0., 0.25),
                    ] {
                        let axis = [
                            yaw.sin() * pitch.cos(),
                            pitch.sin(),
                            yaw.cos() * pitch.cos(),
                        ]
                        .map(|v| v * scale);
                        for offset in [-1., 0., 0.6, 2., 10.] {
                            for b in parts {
                                let local = [b.max[0] + offset, b.max[1], b.max[2] + offset];
                                let delta = crate::gr2_objects::vector(local, axis);
                                let p = [70. + delta[0], 70. + delta[2]];
                                let y = w.heightmap.height([p[0], 0., p[1]], true)
                                    + w.cars[0].param(0x14);
                                let mut object = crate::physics::records::ObjectRecord::default();
                                object.raw[0] = kind;
                                object.raw[1] = style as u8;
                                object.raw[2] = u8::from(gr1);
                                object.set_vec(4, [70., y - delta[1], 70.]);
                                object.set_vec(16, axis);
                                let mut records =
                                    vec![crate::physics::records::ObjectRecord::default(); 6];
                                records.push(object);
                                w.objects = records.into();
                                w.objects.moving();
                                for heading in [0f32, 0.7, 1.5] {
                                    let tangent = [heading.sin(), heading.cos()];
                                    for envelope in [false, true] {
                                        w.objects.clearance_exhaustive = false;
                                        let indexed = Route::scenery_clear_shape(
                                            &w, &w.cars[0], p, tangent, envelope,
                                        );
                                        w.objects.clearance_exhaustive = true;
                                        let exhaustive = Route::scenery_clear_shape(
                                            &w, &w.cars[0], p, tangent, envelope,
                                        );
                                        assert_eq!(
                                            indexed, exhaustive,
                                            "kind {kind} gr1 {gr1} style {style} yaw {yaw} pitch {pitch} scale {scale} offset {offset} heading {heading} envelope {envelope}"
                                        );
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
