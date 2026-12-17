//! Independently designed RR crossings. Dimensions are measured; topology is ours.
use super::{Bounds, Builder, Paint, V3, source};
use std::sync::OnceLock;

/// A convex extrusion with horizontal X/Z limits and two linear height planes.
/// Height coefficients are [constant, X slope, Z slope]. Shared by art and contacts.
#[derive(Clone, Copy, Debug)]
pub struct Solid {
    pub bounds: Bounds,
    pub bottom: V3,
    pub top: V3,
    pub drive: bool,
    pub role: u8,
}
impl Solid {
    pub fn height(plane: V3, x: f32, z: f32) -> f32 {
        plane[0] + plane[1] * x + plane[2] * z
    }
    pub fn vertices(self) -> [V3; 8] {
        std::array::from_fn(|i| {
            let x = if i & 1 == 0 {
                self.bounds.min[0]
            } else {
                self.bounds.max[0]
            };
            let z = if i & 2 == 0 {
                self.bounds.min[2]
            } else {
                self.bounds.max[2]
            };
            [
                x,
                Self::height(if i & 4 == 0 { self.bottom } else { self.top }, x, z),
                z,
            ]
        })
    }
    pub fn faces(self) -> [[V3; 4]; 6] {
        let v = self.vertices();
        // Top, bottom, -X, +X, -Z, +Z: outward winding.
        [
            [4, 6, 7, 5],
            [0, 1, 3, 2],
            [0, 2, 6, 4],
            [1, 5, 7, 3],
            [0, 4, 5, 1],
            [2, 3, 7, 6],
        ]
        .map(|ids| ids.map(|i| v[i]))
    }
    pub fn contains(self, p: V3) -> bool {
        p[0] >= self.bounds.min[0]
            && p[0] <= self.bounds.max[0]
            && p[2] >= self.bounds.min[2]
            && p[2] <= self.bounds.max[2]
            && p[1] >= Self::height(self.bottom, p[0], p[2])
            && p[1] <= Self::height(self.top, p[0], p[2])
    }
}
fn solid(min: V3, max: V3, drive: bool, role: u8) -> Solid {
    Solid {
        bounds: Bounds { min, max },
        bottom: [min[1], 0., 0.],
        top: [max[1], 0., 0.],
        drive,
        role,
    }
}
fn slab(x: [f32; 2], z: [f32; 2], y: [f32; 2], thickness: f32, role: u8) -> Solid {
    let slope = (y[1] - y[0]) / (z[1] - z[0]);
    let c = y[0] - slope * z[0];
    Solid {
        bounds: Bounds {
            min: [x[0], y[0].min(y[1]) - thickness, z[0]],
            max: [x[1], y[0].max(y[1]), z[1]],
        },
        bottom: [c - thickness, 0., slope],
        top: [c, 0., slope],
        drive: role == 0,
        role,
    }
}
fn make(kind: u8, style: u8) -> Vec<Solid> {
    let b = source(kind).unwrap().visual_bounds(style);
    let mut out = Vec::new();
    match kind {
        90 | 91 => {
            let w = b.max[0];
            let deck = w - 0.8;
            let zs = [-17., -16., -8., -5., 5., 8., 16., 17.];
            let ys = if kind == 90 {
                [-0.8, 0., 3.47, 4., 4., 3.47, 0., -0.8]
            } else {
                [-0.8, 0.02, 0.02, 0.02, 0.02, 0.02, 0.02, -0.8]
            };
            for i in 0..zs.len() - 1 {
                out.push(slab(
                    [-deck, deck],
                    [zs[i], zs[i + 1]],
                    [ys[i], ys[i + 1]],
                    0.22,
                    0,
                ));
            }
            let rz = [-18., -16., -8., -5., 5., 8., 16., 18.];
            for side in [-1., 1.] {
                let x = if side < 0. { [-w, -deck] } else { [deck, w] };
                for i in 0..rz.len() - 1 {
                    let offset = if kind == 90 { 1.27755 } else { 1.15755 };
                    out.push(slab(
                        x,
                        [rz[i], rz[i + 1]],
                        [ys[i].max(0.) + offset, ys[i + 1].max(0.) + offset],
                        0.35,
                        2,
                    ));
                }
                for z in [-15_f32, -10., -5., 0., 5., 10., 15.] {
                    let y = if kind == 90 {
                        (4. - (z.abs() - 5.).max(0.) * 4. / 11.).max(0.)
                    } else {
                        0.02
                    };
                    out.push(solid(
                        [x[0], y - 0.4, z - 0.12],
                        [x[1], y + 1.0, z + 0.12],
                        false,
                        1,
                    ));
                }
            }
            for z in [-7.8, 7.8] {
                let top = if kind == 90 { 3.1 } else { -0.3 };
                for x in [-w + 0.65, w - 0.65] {
                    out.push(solid(
                        [x - 0.45, -18.5, z - 0.9],
                        [x + 0.45, top, z + 0.9],
                        false,
                        1,
                    ));
                }
                out.push(solid(
                    [-w + 0.2, top - 3.4, z - 0.9],
                    [w - 0.2, top, z + 0.9],
                    false,
                    1,
                ));
            }
            // Rail footings at the mouths reach the measured lower side envelope.
            if kind == 91 {
                for x in [-w, w - 0.25] {
                    out.push(solid([x, -1.2, -18.], [x + 0.25, -0.8, 18.], false, 1));
                }
            }
        }
        92 => {
            out.push(solid([-1.3, 4.74692, -9.925], [1.3, 5.2, 9.925], true, 0));
            for z in [-9.7, 9.7] {
                for x in [-1.4, 1.4] {
                    out.push(solid(
                        [x - 0.12, -18.5, z - 0.25],
                        [x + 0.12, 7.4, z + 0.25],
                        false,
                        1,
                    ));
                }
            }
            // Stairs use a smooth supporting slope; visible treads are added below.
            for (z, y) in [([-20., -9.925], [0., 5.2]), ([9.925, 20.], [5.2, 0.])] {
                out.push(slab([-1.3, 1.3], z, y, 0.4, 0));
            }
            for x in [-1.52, 1.32] {
                out.push(solid([x, 6.9, -9.925], [x + 0.2, 7.4, 9.925], false, 2));
                for (z, y) in [([-20., -9.925], [2.2, 7.4]), ([9.925, 20.], [7.4, 2.2])] {
                    out.push(slab([x, x + 0.2], z, y, 0.2, 2));
                }
            }
        }
        94 => {
            out.push(Solid {
                bounds: Bounds {
                    min: [-10., -0.8, -5.],
                    max: [10., 6., 5.],
                },
                bottom: [-0.8, 0., 0.],
                top: [2.975, 0.3025, 0.],
                drive: true,
                role: 0,
            });
            out.push(solid([-9.8, -22., -4.8], [9.8, -0.8, 4.8], false, 1));
        }
        101 => {
            out.push(solid([-1.5, 1.6, -4.], [1.5, 2.1, 4.], true, 3));
            for x in [-1.22, 1.22] {
                for z in [-3.6, 0., 3.6] {
                    out.push(solid(
                        [x - 0.16, -10., z - 0.16],
                        [x + 0.16, 1.6, z + 0.16],
                        false,
                        3,
                    ));
                }
            }
        }
        100 => {
            out.push(solid(
                [b.min[0], -1.4, b.min[2]],
                [b.max[0], 0.6, b.max[2]],
                false,
                3,
            ));
            out.push(solid([-1.25, 0.6, -3.5], [1.25, 2.4, 0.5], false, 1));
            out.push(solid([-0.06, 2.4, -1.], [0.06, b.max[1], -0.88], false, 1));
        }
        _ => unreachable!(),
    }
    out
}
/// Immutable geometry is built once, never allocated per car/contact tick.
pub fn solids(kind: u8, style: u8) -> &'static [Solid] {
    type Catalogue = Vec<((u8, u8), Vec<Solid>)>;
    static CACHE: OnceLock<Catalogue> = OnceLock::new();
    CACHE
        .get_or_init(|| {
            [90, 91, 92, 94, 100, 101]
                .into_iter()
                .flat_map(|k| {
                    (0..source(k).unwrap().styles.len() as u8).map(move |s| ((k, s), make(k, s)))
                })
                .collect()
        })
        .iter()
        .find(|((k, s), _)| *k == kind && *s == style)
        .map(|(_, v)| v.as_slice())
        .unwrap()
}
pub fn is_crossing(kind: u8) -> bool {
    matches!(kind, 90..=92 | 94 | 100 | 101)
}

/// Shared initial grounding. GR1 retains its original arithmetic and recipes.
pub fn place(
    kind: u8,
    mut p: V3,
    mut axis: V3,
    water: f32,
    height: impl Fn(V3) -> f32,
) -> (V3, V3) {
    if kind == 101 {
        p[1] = water;
    } else if matches!(kind, 90 | 91 | 100) {
        let span = if kind == 100 { 4. } else { 16. };
        let at = |s: f32| {
            let q = [p[0] + axis[0] * s, p[1], p[2] + axis[2] * s];
            let h = height(q);
            if kind == 100 { h.max(water) } else { h }
        };
        let lo = at(-span);
        let hi = at(span);
        p[1] = (lo + hi) * 0.5;
        axis[1] = (hi - lo) / (span * 2.);
        let norm = (axis[0] * axis[0] + axis[1] * axis[1] + axis[2] * axis[2]).sqrt();
        axis = axis.map(|v| v / norm);
    } else if kind == 94 {
        let entry = super::point([-10., 0., 0.], p, axis);
        p[1] = height(entry);
    } else {
        p[1] = height(p);
    }
    (p, axis)
}
fn unit(b: &Builder<'_>, p: V3) -> V3 {
    std::array::from_fn(|i| (p[i] - b.bounds.min[i]) / b.bounds.size()[i])
}
pub(super) fn generate(b: &mut Builder<'_>, kind: u8, style: u8, paint: u32) {
    if kind == 92 {
        pedestrian_bridge(b, paint);
        return;
    }
    if kind == 100 {
        boat(b);
        return;
    }
    for s in solids(kind, style) {
        let color = match s.role {
            0 => {
                if kind == 94 {
                    paint
                } else {
                    0x01686e70
                }
            }
            1 => Paint::Grey.rgb(),
            2 => paint,
            _ => Paint::Wood.rgb(),
        };
        let mut visual = *s;
        if kind == 91 && s.drive {
            // The outer rail supports occupy the deck's side planes. Keep a
            // 2 mm visual inset; the shared authoritative solids stay intact.
            visual.bounds.min[0] += 0.002;
            visual.bounds.max[0] -= 0.002;
        }
        for (index, face) in visual.faces().into_iter().enumerate() {
            if kind == 101 && s.drive && index == 0 {
                // Adjacent coplanar strips, never overlaid faces that flicker.
                for i in 0..20 {
                    let z = -4. + i as f32 * 0.4;
                    for (lo, hi, c) in [(z, z + 0.37, color), (z + 0.37, z + 0.4, 0x01544332)] {
                        let q = [
                            [-1.5, 2.1, lo],
                            [-1.5, 2.1, hi],
                            [1.5, 2.1, hi],
                            [1.5, 2.1, lo],
                        ]
                        .map(|p| unit(b, p));
                        b.quad(q[0], q[1], q[2], q[3], c);
                    }
                }
                continue;
            }
            let q = face.map(|p| unit(b, p));
            b.quad(q[0], q[1], q[2], q[3], color);
        }
    }
    if kind == 94 {
        // Original RR runway markings on the measured rising surface.
        for x in [-8., -4., 0., 4., 8.] {
            let y = 2.975 + 0.3025 * x;
            let q = [
                [x - 0.8, y - 0.242 + 0.002, -0.18],
                [x - 0.8, y - 0.242 + 0.002, 0.18],
                [x + 0.8, y + 0.242 + 0.002, 0.18],
                [x + 0.8, y + 0.242 + 0.002, -0.18],
            ]
            .map(|p| unit(b, p));
            b.quad(q[0], q[1], q[2], q[3], Paint::White.rgb());
        }
    }
}

fn pedestrian_bridge(b: &mut Builder<'_>, paint: u32) {
    let template = crate::scenery_native::pedestrian_bridge_template();
    // The original span and sloping enclosed approaches already total 40 m.
    // Fit width/height to the GR2 envelope; extend only buried pillar bottoms.
    let span = &template[0];
    let top = span.points[0][1] + span.points[2][1];
    let width = template
        .iter()
        .filter(|p| p.shape == "box")
        .map(|p| p.points[0][0].abs() + p.points[1][0].abs())
        .fold(0_f32, f32::max);
    let scale = [b.bounds.max[0] / width, b.bounds.max[1] / top, 1.];
    for original in template {
        let mut p = original.clone();
        p.kind = b.object.kind;
        if p.color == 184 {
            p.color = paint;
        }
        for v in &mut p.points {
            for i in 0..3 {
                v[i] *= scale[i];
            }
        }
        if p.shape == "box" {
            if p.points[0][1] - p.points[2][1] < 0. {
                let top = p.points[0][1] + p.points[2][1];
                p.points[0][1] = (top + b.bounds.min[1]) * 0.5;
                p.points[2][1] = (top - b.bounds.min[1]) * 0.5;
            }
            p.points[0] = super::point(p.points[0], b.object.position, b.object.axis);
            for axis in &mut p.points[1..] {
                *axis = super::vector(*axis, b.object.axis);
            }
        } else {
            for point in &mut p.points {
                *point = super::point(*point, b.object.position, b.object.axis);
            }
        }
        b.out.push(p);
    }
}
fn boat(b: &mut Builder<'_>) {
    // Six-sided broad stern, pointed bow, contrasting hull, cabin and windows.
    let ring = [
        [0.12, 0.],
        [0.88, 0.],
        [1., 0.67],
        [0.5, 1.],
        [0., 0.67],
        [0.12, 0.],
    ];
    for i in 0..5 {
        let [x, z] = ring[i];
        let [u, v] = ring[i + 1];
        b.quad(
            [x, 0.40, z],
            [u, 0.40, v],
            [0.5 + (u - 0.5) * 0.45, 0., v * 0.85 + 0.075],
            [0.5 + (x - 0.5) * 0.45, 0., z * 0.85 + 0.075],
            Paint::Blue.rgb(),
        );
        b.tri(
            [x, 0.4, z],
            [0.5, 0.4, 0.5],
            [u, 0.4, v],
            Paint::White.rgb(),
        );
    }
    b.cuboid([0.2, 0.4, 0.17], [0.8, 0.84, 0.53], Paint::White.rgb());
    b.cuboid([0.17, 0.82, 0.15], [0.83, 0.87, 0.55], Paint::Grey.rgb());
    for x in [0.198, 0.798] {
        b.cuboid([x, 0.63, 0.22], [x + 0.004, 0.77, 0.48], 0x013d525b);
    }
    b.cuboid([0.25, 0.63, 0.529], [0.75, 0.77, 0.532], 0x013d525b);
    b.cuboid([0.48, 0.87, 0.33], [0.52, 1., 0.35], Paint::Grey.rgb());
    for z in [0.1, 0.58] {
        b.cuboid([0.27, 0.42, z], [0.73, 0.47, z + 0.06], Paint::Wood.rgb());
    }
}
pub(super) fn small(b: &mut Builder<'_>, kind: u8, style: u8, paint: u32) {
    if kind == 46 {
        b.cuboid([0., 0., 0.], [1., 0.09, 1.], Paint::Black.rgb());
        for (low, high) in [(0.09, 0.4), (0.4, 0.58), (0.58, 0.76), (0.76, 1.)] {
            let radius = |y: f32| 0.44 * (1. - y) + 0.055;
            super::shapes::tube_with_caps(
                b,
                [0.5, low, 0.5],
                [0.5, high, 0.5],
                [radius(low), radius(high)],
                if low == 0.4 || low == 0.76 {
                    if style == 1 {
                        Paint::Black.rgb()
                    } else {
                        Paint::White.rgb()
                    }
                } else {
                    paint
                },
                paint,
                [false, high == 1.],
            );
        }
        return;
    }
    b.cuboid([0.28, 0., 0.46], [0.72, 0.9, 0.54], Paint::Grey.rgb());
    // Distinct original road symbols, drawn geometrically without textures/fonts.
    if style == 0 {
        for x in [0.04, 0.96] {
            b.tri([x, 0.66, 0.], [x, 0.66, 1.], [x, 1., 0.5], paint);
            let x = if x < 0.5 { 0.02 } else { 0.98 };
            b.tri(
                [x, 0.7, 0.16],
                [x, 0.7, 0.84],
                [x, 0.94, 0.5],
                Paint::White.rgb(),
            );
        }
        b.cuboid([0., 0.73, 0.47], [1., 0.84, 0.53], Paint::Black.rgb());
    } else {
        b.cuboid([0.04, 0.64, 0.], [0.96, 1., 1.], paint);
        let white = Paint::White.rgb();
        if style == 1 {
            b.cuboid([0., 0.79, 0.2], [1., 0.85, 0.65], white);
            for x in [0., 1.] {
                b.tri([x, 0.7, 0.6], [x, 0.94, 0.6], [x, 0.82, 0.88], white);
            }
        } else if style == 2 {
            b.cuboid([0.02, 0.7, 0.16], [0.98, 0.94, 0.84], white);
            for x in [0., 1.] {
                b.quad(
                    [x, 0.72, 0.2],
                    [x, 0.76, 0.16],
                    [x, 0.92, 0.8],
                    [x, 0.88, 0.84],
                    paint,
                );
            }
        } else {
            b.cuboid([0., 0.79, 0.15], [1., 0.85, 0.85], white);
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::gr2_objects::{local, point, vector};
    #[test]
    fn pedestrian_variants_reuse_gr1_topology_and_preserve_rotated_placement() {
        let template = crate::scenery_native::pedestrian_bridge_template();
        for style in 0..source(92).unwrap().styles.len() as u8 {
            for axis in [[0., 0., 1.], [0.6, 0., 0.8]] {
                let object = crate::scenery_native::Object {
                    kind: 220,
                    style,
                    position: [40., 3., 60.],
                    axis,
                };
                let mut out = Vec::new();
                crate::gr2_objects::generate(&object, &mut out).unwrap();
                assert_eq!(out.len(), template.len());
                for (p, original) in out.iter().zip(template) {
                    assert_eq!(p.shape, original.shape);
                    assert_eq!(
                        p.color,
                        if original.color == 184 {
                            source(92).unwrap().styles[style as usize].paint.rgb()
                        } else {
                            original.color
                        }
                    );
                    assert_eq!(p.kind, 220);
                    let center = local(p.points[0], object.position, object.axis);
                    assert!((center[2] - original.points[0][2]).abs() < 1e-4);
                }
                let span = &out[0];
                let center = local(span.points[0], object.position, object.axis);
                assert!((center[1] + span.points[2][1] - 7.4).abs() < 1e-4);
                assert!((center[1] - span.points[2][1] - 4.74692).abs() < 0.05);
            }
        }
    }
    #[test]
    fn placement_uses_water_anchors_and_a_rigid_pitched_basis() {
        let origin = [50., 0., 50.];
        let axis = [0., 0., 1.];
        let (p, a) = place(91, origin, axis, 4., |q| q[2] * 0.2);
        assert_eq!(p[1], 10.);
        let h = vector([0., 1., 0.], a);
        assert!((h[0] * a[0] + h[1] * a[1] + h[2] * a[2]).abs() < 1e-6);
        for q in [[2., -18.5, 8.], [-6., 4., -16.]] {
            let r = local(point(q, p, a), p, a);
            for i in 0..3 {
                assert!((r[i] - q[i]).abs() < 1e-5);
            }
        }
        assert_eq!(place(101, origin, axis, 7., |_| 18.).0[1], 7.);
        assert_eq!(place(100, origin, axis, 7., |_| 2.).0[1], 7.);
        assert_eq!(place(100, origin, axis, 7., |_| 9.).0[1], 9.);
        assert_eq!(place(94, origin, axis, 7., |q| q[0] * 0.1).0[1], 4.);
    }
    #[test]
    fn finite_surfaces_preserve_underpasses_decks_and_ramp_direction() {
        for kind in [90, 91, 92, 94, 100, 101] {
            for style in 0..source(kind).unwrap().styles.len() as u8 {
                for s in solids(kind, style) {
                    for face in s.faces() {
                        use crate::physics::math::{cross, sub, xyz};
                        let n = cross(sub(face[1], face[0]), sub(face[2], face[0]));
                        assert!(xyz(n, n) > 1e-8);
                        let c = s
                            .vertices()
                            .into_iter()
                            .fold([0.; 3], |a, b| std::array::from_fn(|i| a[i] + b[i] / 8.));
                        assert!(xyz(n, sub(face[0], c)) > 0.);
                    }
                }
            }
        }
        assert!(solids(90, 0).iter().all(|s| !s.contains([0., 1., 0.])));
        assert!(solids(92, 0).iter().all(|s| !s.contains([0., 1., 0.])));
        assert!(solids(91, 0).iter().all(|s| !s.contains([0., -2., 0.])));
        let ramp = solids(94, 2)[0];
        assert!((Solid::height(ramp.top, -9., 0.) - 0.2525).abs() < 1e-5);
        assert!((Solid::height(ramp.top, 9., 0.) - 5.6975).abs() < 1e-5);
        let pier = solids(101, 0)[0];
        assert_eq!(pier.top[0], 2.1);
    }
}
