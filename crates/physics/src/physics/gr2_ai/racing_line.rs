//! Smooth the reference's changes in direction within fixed lateral bounds.
use super::Sample;

/// Projected relaxation of squared heading change per metre. Keeping the
/// original cross-sections fixes route order; the caller validates the final
/// body against scenery and the authored corridor. This is not a minimum-lap-time solver.
pub(super) fn smooth(original: &[Sample], room: &[[f32; 2]]) -> Vec<[f32; 2]> {
    // Same floating-point operations in the same order as the direct
    // formulation (see the reference test): each edge's length and direction
    // are computed once per iteration instead of once for each endpoint, and
    // neighbours are found without integer division. Results are bit-identical.
    let n = original.len();
    let anchors: Vec<_> = original.iter().map(|s| s.position).collect();
    let normals: Vec<_> = original
        .iter()
        .map(|s| [s.tangent[1], -s.tangent[0]])
        .collect();
    let mut previous = anchors.clone();
    let mut next = previous.clone();
    let mut gradients = vec![[0.; 2]; n];
    // Edge i runs from point i to point i + 1 (the last closes the loop).
    let mut lengths = vec![0.; n];
    let mut directions = vec![[0.; 2]; n];
    // Bounded iteration count and reused buffers: no per-iteration allocations.
    for _ in 0..16384 {
        for i in 0..n {
            let a = previous[i];
            let b = previous[if i + 1 == n { 0 } else { i + 1 }];
            let edge = [b[0] - a[0], b[1] - a[1]];
            let length = edge[0].hypot(edge[1]).max(0.1);
            lengths[i] = length;
            directions[i] = [edge[0] / length, edge[1] / length];
        }
        gradients.fill([0.; 2]);
        for i in 0..n {
            let before = if i == 0 { n - 1 } else { i - 1 };
            let after = if i + 1 == n { 0 } else { i + 1 };
            let (la, lb) = (lengths[before], lengths[i]);
            let (u, v) = (directions[before], directions[i]);
            let dot = (u[0] * v[0] + u[1] * v[1]).clamp(-1., 1.);
            let span = la + lb;
            // E = 4 * (1 - dot(unit(ab), unit(bc))) / (|ab| + |bc|).
            // Normalizing by actual spacing prevents a shorter, tighter apex
            // from appearing smoother simply because its samples bunch up.
            let (incoming, outgoing) = (la * span, lb * span);
            let bend = 4. * (1. - dot);
            // powi(2) is this single correctly rounded product.
            let square = span * span;
            let ga = [
                4. * (v[0] - dot * u[0]) / incoming + bend * u[0] / square,
                4. * (v[1] - dot * u[1]) / incoming + bend * u[1] / square,
            ];
            let gc = [
                -4. * (u[0] - dot * v[0]) / outgoing - bend * v[0] / square,
                -4. * (u[1] - dot * v[1]) / outgoing - bend * v[1] / square,
            ];
            for k in 0..2 {
                gradients[before][k] += ga[k];
                gradients[i][k] -= ga[k] + gc[k];
                gradients[after][k] += gc[k];
            }
        }
        for i in 0..n {
            let (c, anchor, normal, gradient) = (previous[i], anchors[i], normals[i], gradients[i]);
            let offset = (c[0] - anchor[0]) * normal[0] + (c[1] - anchor[1]) * normal[1];
            let offset = (offset - 0.04 * (gradient[0] * normal[0] + gradient[1] * normal[1]))
                .clamp(-room[i][0], room[i][1]);
            next[i] = [
                anchor[0] + offset * normal[0],
                anchor[1] + offset * normal[1],
            ];
        }
        std::mem::swap(&mut previous, &mut next);
    }
    previous
}

/// The original formulation; `smooth` must reproduce it bit for bit.
#[cfg(test)]
fn smooth_reference(original: &[Sample], room: &[[f32; 2]]) -> Vec<[f32; 2]> {
    let n = original.len();
    let mut previous: Vec<_> = original.iter().map(|s| s.position).collect();
    let mut next = previous.clone();
    let mut gradients = vec![[0.; 2]; n];
    // Bounded iteration count and reused buffers: no per-iteration allocations.
    for _ in 0..16384 {
        gradients.fill([0.; 2]);
        for i in 0..n {
            let before = (i + n - 1) % n;
            let after = (i + 1) % n;
            let a = previous[before];
            let b = previous[i];
            let c = previous[after];
            let ab = [b[0] - a[0], b[1] - a[1]];
            let bc = [c[0] - b[0], c[1] - b[1]];
            let la = ab[0].hypot(ab[1]).max(0.1);
            let lb = bc[0].hypot(bc[1]).max(0.1);
            let u = ab.map(|x| x / la);
            let v = bc.map(|x| x / lb);
            let dot = (u[0] * v[0] + u[1] * v[1]).clamp(-1., 1.);
            let span = la + lb;
            // E = 4 * (1 - dot(unit(ab), unit(bc))) / (|ab| + |bc|).
            // Normalizing by actual spacing prevents a shorter, tighter apex
            // from appearing smoother simply because its samples bunch up.
            for k in 0..2 {
                let ga =
                    4. * (v[k] - dot * u[k]) / (la * span) + 4. * (1. - dot) * u[k] / span.powi(2);
                let gc =
                    -4. * (u[k] - dot * v[k]) / (lb * span) - 4. * (1. - dot) * v[k] / span.powi(2);
                gradients[before][k] += ga;
                gradients[i][k] -= ga + gc;
                gradients[after][k] += gc;
            }
        }
        for i in 0..n {
            let c = previous[i];
            let s = &original[i];
            let normal = [s.tangent[1], -s.tangent[0]];
            let offset = (c[0] - s.position[0]) * normal[0] + (c[1] - s.position[1]) * normal[1];
            let gradient = gradients[i];
            let offset = (offset - 0.04 * (gradient[0] * normal[0] + gradient[1] * normal[1]))
                .clamp(-room[i][0], room[i][1]);
            next[i] = [
                s.position[0] + offset * normal[0],
                s.position[1] + offset * normal[1],
            ];
        }
        std::mem::swap(&mut previous, &mut next);
    }
    previous
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_bit_identical(samples: &[Sample], room: &[[f32; 2]]) {
        let fast = smooth(samples, room);
        let reference = smooth_reference(samples, room);
        assert_eq!(fast.len(), reference.len());
        for (i, (a, b)) in fast.iter().zip(&reference).enumerate() {
            assert_eq!(a.map(f32::to_bits), b.map(f32::to_bits), "point {i}");
        }
    }

    #[test]
    fn edge_reuse_reproduces_the_direct_formulation_bit_for_bit() {
        use crate::{
            assets::{car, track::Track},
            physics::{
                ai_module::{self, AiModule},
                world::{IDS, Participant, Settings, World},
            },
        };
        // Degenerate and small loops exercise the wrap-around neighbours.
        for n in [1, 2, 3, 41] {
            let samples: Vec<_> = (0..n)
                .map(|i| {
                    let angle = i as f32 * std::f32::consts::TAU / n as f32;
                    let (sin, cos) = angle.sin_cos();
                    let radius = 15. + (angle * 5.).sin() * 0.7;
                    Sample {
                        position: [radius * cos, radius * sin],
                        tangent: [-sin, cos],
                        distance: i as f32,
                        curvature: 0.,
                        left: -3.,
                        right: 3.,
                        clearance: 2.,
                        crest: 0.,
                        cut_room: [2.; 2],
                        passing_room: [2.; 2],
                    }
                })
                .collect();
            let room: Vec<_> = (0..n)
                .map(|i| [(i % 3) as f32 * 0.4, (i % 5) as f32 * 0.3])
                .collect();
            assert_bit_identical(&samples, &room);
        }
        // Authored routes and measured room, including a pinned neighbourhood.
        let car = car::decode_pack(include_bytes!(
            "../../../../../assets/cars/RR/ReverseRally.car"
        ))
        .unwrap()
        .remove(0);
        let track = Track::decode(include_bytes!(
            "../../../../../assets/tracks/RR/Aragon.track"
        ))
        .unwrap();
        let participant = Participant {
            id: IDS[0].into(),
            car,
            skill: Some(90),
        };
        let mut world = World::construct(
            &track,
            &[participant],
            0,
            Settings::default(),
            0,
            None,
            false,
        )
        .unwrap();
        ai_module::select(&mut world, &track, AiModule::Gr2).unwrap();
        let samples = &world.gr2_ai.as_ref().unwrap().route.samples;
        let mut room: Vec<_> = samples.iter().map(|s| s.cut_room).collect();
        room[..9].fill([0.; 2]);
        assert_bit_identical(samples, &room);
    }

    #[test]
    fn a_circle_uses_available_radius_instead_of_shrinking_sample_spacing() {
        let samples: Vec<_> = (0..96)
            .map(|i| {
                let angle = i as f32 * std::f32::consts::TAU / 96.;
                let (sin, cos) = angle.sin_cos();
                Sample {
                    position: [20. * cos, 20. * sin],
                    tangent: [-sin, cos],
                    distance: angle * 20.,
                    curvature: 0.05,
                    left: -3.,
                    right: 3.,
                    clearance: 2.,
                    crest: 0.,
                    cut_room: [2.; 2],
                    passing_room: [2.; 2],
                }
            })
            .collect();
        let points = smooth(&samples, &vec![[1.; 2]; samples.len()]);
        let radius = points.iter().map(|p| p[0].hypot(p[1])).sum::<f32>() / points.len() as f32;
        assert!(radius > 20.05 && radius <= 21.001, "radius: {radius}");
    }

    #[test]
    fn smooths_a_wavy_loop_without_moving_fixed_sections_or_exceeding_room() {
        let samples: Vec<_> = (0..96)
            .map(|i| {
                let angle = i as f32 * std::f32::consts::TAU / 96.;
                let (sin, cos) = angle.sin_cos();
                let radius = 20. + (angle * 6.).sin();
                Sample {
                    position: [radius * cos, radius * sin],
                    tangent: [-sin, cos],
                    distance: i as f32,
                    curvature: 0.,
                    left: -3.,
                    right: 3.,
                    clearance: 2.,
                    crest: 0.,
                    cut_room: [2.; 2],
                    passing_room: [2.; 2],
                }
            })
            .collect();
        let mut room = vec![[0.5, 1.5]; samples.len()];
        room[0] = [0.; 2];
        let positions: Vec<_> = samples.iter().map(|s| s.position).collect();
        let smoothed = smooth(&samples, &room);
        let energy = |points: &[[f32; 2]]| -> f32 {
            (0..points.len())
                .map(|i| {
                    (0..2)
                        .map(|k| {
                            (points[(i + points.len() - 1) % points.len()][k] - 2. * points[i][k]
                                + points[(i + 1) % points.len()][k])
                                .powi(2)
                        })
                        .sum::<f32>()
                })
                .sum()
        };
        assert!(energy(&smoothed) < energy(&positions) * 0.7);
        assert_eq!(smoothed[0], positions[0]);
        for (i, p) in smoothed.iter().enumerate() {
            let s = &samples[i];
            let delta = [p[0] - s.position[0], p[1] - s.position[1]];
            let offset = delta[0] * s.tangent[1] - delta[1] * s.tangent[0];
            assert!(offset >= -room[i][0] - 1e-5 && offset <= room[i][1] + 1e-5);
            assert!((delta[0] * s.tangent[0] + delta[1] * s.tangent[1]).abs() < 1e-5);
        }
        assert_eq!(smooth(&samples, &vec![[0.; 2]; samples.len()]), positions);
    }
}
