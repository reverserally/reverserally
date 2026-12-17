//! Original RR roadside recipes. Only the placement envelopes come from GR2.
use super::{Builder, Paint};

pub(super) fn generate(b: &mut Builder<'_>, source: u8, style: u8, paint: u32) {
    match source {
        13 => armco(b, paint),
        19 | 20 => {
            let envelope = b.bounds;
            // Both assemblies have a 1.2 m barrier below the 4 m fence.
            b.bounds.max[1] = 1.2;
            if source == 19 {
                armco(b, paint);
            } else {
                b.cuboid([0., 0., 0.], [1., 0.35, 1.], paint);
                b.cuboid([0.23, 0.35, 0.], [0.77, 1., 1.], paint);
            }
            b.bounds = envelope;
            fence(b, (1.2 - envelope.min[1]) / envelope.size()[1], true);
        }
        23 => fence(b, 0.12, false),
        21 | 22 => bale(b, source == 22, style, paint),
        50 => {
            // A faceted orange marker with two reflective bands and black foot.
            cylinder(b, 1, [0., 0.18], 0.5, Paint::Black.rgb(), false, [true; 2]);
            cylinder(b, 1, [0.18, 1.], 0.32, paint, false, [false, true]);
            for y in [0.56, 0.81] {
                cylinder(
                    b,
                    1,
                    [y, y + 0.09],
                    0.325,
                    Paint::White.rgb(),
                    false,
                    [true; 2],
                );
            }
        }
        _ => unreachable!(),
    }
}

fn armco(b: &mut Builder<'_>, paint: u32) {
    for z in [0.04, 0.48, 0.92] {
        b.cuboid([0.38, 0., z], [0.62, 0.94, z + 0.04], Paint::Grey.rgb());
    }
    for (y, x) in [(0.5, 0.), (0.65, 0.15), (0.8, 0.)] {
        b.cuboid([x, y, 0.], [1. - x, y + 0.2, 1.], paint);
    }
}

fn fence(b: &mut Builder<'_>, bottom: f32, barrier: bool) {
    let metal = Paint::Grey.rgb();
    // Slender posts and an open diamond lattice; no opaque fence sheet.
    // Clamp wire endpoints inside the envelope instead of extending diagonal bars.
    let size = b.bounds.size();
    let post_half = if size[0] < 0.2 { 0.5 } else { 0.055 / size[0] };
    // Only barrier assemblies have painted end faces competing with the posts.
    let inset = if barrier { 0.003 } else { 0. };
    for z in [0_f32, 0.49, 0.98] {
        b.cuboid(
            [0.5 - post_half, 0., z.max(inset)],
            [0.5 + post_half, 1., (z + 0.02).min(1. - inset)],
            metal,
        );
    }
    for y in [bottom, 0.985] {
        b.cuboid([0.4, y, 0.], [0.6, y + 0.015, 1.], metal);
    }
    let rows = 8;
    let columns = 16;
    let wire = 0.012 / size[1];
    let height = 0.985 - bottom - 2. * wire;
    for row in 0..rows {
        for col in 0..columns {
            let z0 = col as f32 / columns as f32;
            let z1 = (col + 1) as f32 / columns as f32;
            let y0 = bottom + wire + height * row as f32 / rows as f32;
            let y1 = bottom + wire + height * (row + 1) as f32 / rows as f32;
            // Alternate slopes form diamonds without duplicated wires.
            let (a, c) = if (row + col) % 2 == 0 {
                (y0, y1)
            } else {
                (y1, y0)
            };
            b.quad(
                [0.5, a - wire, z0],
                [0.5, a + wire, z0],
                [0.5, c + wire, z1],
                [0.5, c - wire, z1],
                metal,
            );
        }
    }
}

/// Twelve-sided closed cylinder in the unit envelope, with outward-facing caps.
fn cylinder(
    b: &mut Builder<'_>,
    axis: usize,
    ends: [f32; 2],
    radius: f32,
    paint: u32,
    grain: bool,
    caps: [bool; 2],
) {
    let ring = |end, i: usize, r: f32| {
        let angle = i as f32 * std::f32::consts::TAU / 12.;
        let mut p = [0.5; 3];
        p[axis] = end;
        p[(axis + 1) % 3] += r * angle.cos();
        p[(axis + 2) % 3] += r * angle.sin();
        p
    };
    let mut low_center = [0.5; 3];
    low_center[axis] = ends[0];
    let mut high_center = [0.5; 3];
    high_center[axis] = ends[1];
    for i in 0..12 {
        let a = ring(ends[0], i, radius);
        let c = ring(ends[1], i, radius);
        let d = ring(ends[1], i + 1, radius);
        let e = ring(ends[0], i + 1, radius);
        b.quad(a, e, d, c, paint);
        if grain {
            // Alternating annuli form the end grain without coplanar overlays.
            for (end, reverse) in [(ends[0], true), (ends[1], false)] {
                let mut inner = 0.10;
                let mut center = [0.5; 3];
                center[axis] = end;
                let first = ring(end, i, inner);
                let next = ring(end, i + 1, inner);
                if reverse {
                    b.tri(center, next, first, paint);
                } else {
                    b.tri(center, first, next, paint);
                }
                for (outer, color) in [
                    (0.13, 0x01917a42),
                    (0.25, paint),
                    (0.28, 0x01917a42),
                    (0.40, paint),
                    (0.43, 0x01917a42),
                    (radius, paint),
                ] {
                    let a = ring(end, i, inner);
                    let c = ring(end, i, outer);
                    let d = ring(end, i + 1, outer);
                    let e = ring(end, i + 1, inner);
                    if reverse {
                        b.quad(e, d, c, a, color);
                    } else {
                        b.quad(a, c, d, e, color);
                    }
                    inner = outer;
                }
            }
        } else {
            if caps[0] {
                b.tri(low_center, e, a, paint);
            }
            if caps[1] {
                b.tri(high_center, c, d, paint);
            }
        }
    }
}

fn bale(b: &mut Builder<'_>, sideways: bool, style: u8, paint: u32) {
    let axis = if sideways { 2 } else { 1 };
    cylinder(b, axis, [0., 1.], 0.5, paint, style == 0, [true; 2]);
}

#[cfg(test)]
mod tests {
    use crate::{gr2_objects::*, scenery_native::Object};

    fn specimen(kind: u8, style: u8) -> Vec<crate::scenery_native::Primitive> {
        let mut result = Vec::new();
        generate(
            &Object {
                kind: 128 + kind,
                style,
                position: [0.; 3],
                axis: [0., 0., 1.],
            },
            &mut result,
        )
        .unwrap();
        result
    }

    #[test]
    fn standalone_fence_posts_retain_their_original_end_planes() {
        let bounds = source(23).unwrap().visual_bounds(0);
        let model = specimen(23, 0);
        let posts: Vec<_> = model
            .iter()
            .filter(|p| p.shape == "box" && (p.points[2][1] - bounds.size()[1] * 0.5).abs() < 1e-5)
            .collect();
        assert_eq!(posts.len(), 3);
        let low = posts
            .iter()
            .map(|p| p.points[0][2] - p.points[3][2])
            .fold(f32::INFINITY, f32::min);
        let high = posts
            .iter()
            .map(|p| p.points[0][2] + p.points[3][2])
            .fold(f32::NEG_INFINITY, f32::max);
        assert!((low - bounds.min[2]).abs() < 1e-5);
        assert!((high - bounds.max[2]).abs() < 1e-5);
    }

    #[test]
    fn fence_mesh_stays_metallic_and_open_when_barrier_paint_changes() {
        for kind in [19, 20] {
            let red = specimen(kind, 1);
            let blue = specimen(kind, 3);
            assert_eq!(red.len(), blue.len());
            let mut painted = 0;
            let mut wires = 0;
            for (a, b) in red.iter().zip(&blue) {
                assert_eq!(a.points, b.points);
                if a.color != b.color {
                    assert_eq!(a.color, Paint::Red.rgb());
                    assert_eq!(b.color, Paint::Blue.rgb());
                    painted += 1;
                }
                if a.shape == "triangle" {
                    assert_eq!(a.color, Paint::Grey.rgb());
                    assert_eq!(b.color, Paint::Grey.rgb());
                    wires += 1;
                }
            }
            assert!(painted > 0 && wires > 0);
        }
    }

    #[test]
    fn bale_variants_have_correct_envelopes_and_outward_faces() {
        use crate::physics::math::{cross, sub, xyz};
        for kind in [21, 22] {
            let spec = source(kind).unwrap();
            assert_ne!(spec.visual_bounds(0), spec.visual_bounds(1));
            assert_eq!(spec.visual_bounds(1), spec.visual_bounds(2));
            for style in 0..3 {
                let center = spec.visual_bounds(style).center();
                for face in specimen(kind, style) {
                    let [a, b, c] = face.points.as_slice() else {
                        panic!("Bale triangle")
                    };
                    let normal = cross(sub(*b, *a), sub(*c, *a));
                    let middle = std::array::from_fn(|i| (a[i] + b[i] + c[i]) / 3.);
                    assert!(xyz(normal, sub(middle, center)) > 0.);
                }
            }
        }
    }
}
