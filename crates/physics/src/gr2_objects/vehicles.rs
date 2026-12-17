//! Original low-poly parked vehicles. Normalized +Z is the model's front.
use super::{Builder, V3};

const RUBBER: u32 = 0x01252a2c;
const FRAME: u32 = 0x012f3538;
const GLASS: u32 = 0x01344650;
const METAL: u32 = 0x01828a8c;
const HEADLIGHT: u32 = 0x01d8dbcf;
const TAILLIGHT: u32 = 0x019a3932;

// z, bottom y, top y, bottom half-width, roof half-width.
type Section = [f32; 5];
fn ring([z, bottom, top, width, roof]: Section) -> [V3; 4] {
    [
        [0.5 - width, bottom, z],
        [0.5 + width, bottom, z],
        [0.5 + roof, top, z],
        [0.5 - roof, top, z],
    ]
}

/// Closed body with tapered sides and an independently shaped longitudinal profile.
fn body(b: &mut Builder<'_>, sections: &[Section], paint: u32) {
    for pair in sections.windows(2) {
        let a = ring(pair[0]);
        let c = ring(pair[1]);
        for i in 0..4 {
            let j = (i + 1) % 4;
            b.quad(a[i], a[j], c[j], c[i], paint);
        }
    }
    let a = ring(sections[0]);
    b.quad(a[3], a[2], a[1], a[0], paint);
    let a = ring(*sections.last().unwrap());
    b.quad(a[0], a[1], a[2], a[3], paint);
}

fn inset(points: [V3; 4], amount: f32, offset: V3) -> [V3; 4] {
    let center: V3 = std::array::from_fn(|i| points.iter().map(|p| p[i]).sum::<f32>() * 0.25);
    points.map(|p| {
        std::array::from_fn(|i| center[i] + (p[i] - center[i]) * (1. - amount) + offset[i])
    })
}

fn window(b: &mut Builder<'_>, points: [V3; 4], outward: V3) {
    let frame = inset(points, 0., outward.map(|v| v * 0.0015));
    b.quad(frame[0], frame[1], frame[2], frame[3], FRAME);
    let glass = inset(frame, 0.10, outward.map(|v| v * 0.001));
    b.quad(glass[0], glass[1], glass[2], glass[3], GLASS);
}

/// Mirror a left-side panel while keeping outward winding.
fn side_windows(b: &mut Builder<'_>, points: [V3; 4]) {
    window(b, points, [-1., 0., 0.]);
    let right = points.map(|p| [1. - p[0], p[1], p[2]]);
    window(b, [right[3], right[2], right[1], right[0]], [1., 0., 0.]);
}

fn wheels(b: &mut Builder<'_>, axles: &[f32], radius: f32, edges: [f32; 2]) {
    let [width, height, length] = b.bounds.size();
    let ry = radius / height;
    let rz = radius / length;
    for &z in axles {
        for (outer, inner, sign) in [
            (edges[0], edges[1], -1.),
            (1. - edges[0], 1. - edges[1], 1.),
        ] {
            let p = |x, i: usize, scale: f32| {
                let a = i as f32 * std::f32::consts::TAU / 12.;
                [x, ry + a.sin() * ry * scale, z + a.cos() * rz * scale]
            };
            for i in 0..12 {
                let j = (i + 1) % 12;
                let (a, c) = if sign < 0. { (i, j) } else { (j, i) };
                b.quad(
                    p(outer, a, 1.),
                    p(inner, a, 1.),
                    p(inner, c, 1.),
                    p(outer, c, 1.),
                    RUBBER,
                );
                b.tri(p(outer, a, 1.), p(outer, c, 1.), [outer, ry, z], RUBBER);
                // A subdued inset hub; wheel width belongs to tyres, not the body.
                let hub = outer + sign * 0.003 / width;
                b.tri(p(hub, a, 0.48), p(hub, c, 0.48), [hub, ry, z], METAL);
            }
        }
    }
}

/// Lower body strips follow the wheel openings instead of burying wheels in a box.
fn skirt(b: &mut Builder<'_>, half_width: f32, top: f32, axles: &[f32], radius: f32, paint: u32) {
    let height = b.bounds.size()[1];
    let length = b.bounds.size()[2];
    let r = radius + 0.055;
    let mut sections = vec![[0.025, 0.17, top, half_width, half_width]];
    for &z in axles {
        for i in 0..=8 {
            let a = std::f32::consts::PI * i as f32 / 8.;
            sections.push([
                z - a.cos() * r / length,
                (radius + a.sin() * r) / height,
                top,
                half_width,
                half_width,
            ]);
        }
    }
    sections.push([0.975, 0.17, top, half_width, half_width]);
    body(b, &sections, paint);
}

fn mirrors(b: &mut Builder<'_>, y: f32, z: f32, body_edge: f32) {
    for right in [false, true] {
        let (low, high) = if right {
            (1. - body_edge, 0.98)
        } else {
            (0.02, body_edge)
        };
        b.cuboid([low, y, z], [high, y + 0.018, z + 0.015], FRAME);
        let x = if right { 0.945 } else { 0. };
        b.cuboid(
            [x, y - 0.022, z - 0.015],
            [x + 0.055, y + 0.05, z + 0.035],
            FRAME,
        );
    }
}

fn ends(b: &mut Builder<'_>, width: f32, bumper_y: f32, lamps_y: f32, lamps_h: f32) {
    for (z, light) in [(0., TAILLIGHT), (0.985, HEADLIGHT)] {
        b.cuboid(
            [0.5 - width, bumper_y, z],
            [
                0.5 + width,
                bumper_y + 0.055,
                z + if z > 0.9 { 0.013 } else { 0.015 },
            ],
            FRAME,
        );
        for x in [0.5 - width + 0.025, 0.5 + width - 0.16] {
            b.cuboid(
                [x, lamps_y + 0.001, z],
                [x + 0.135, lamps_y + lamps_h - 0.001, z + 0.015],
                light,
            );
        }
    }
    b.cuboid(
        [0.34, lamps_y, 0.986],
        [0.66, lamps_y + lamps_h, 0.998],
        FRAME,
    );
    b.cuboid(
        [0.44, bumper_y + 0.01, 0.999],
        [0.56, bumper_y + 0.043, 1.],
        METAL,
    );
}

fn truck(b: &mut Builder<'_>, paint: u32) {
    // Twin chassis rails and cross members leave the tractor rear visibly open.
    for x in [0.30, 0.64] {
        b.cuboid([x, 0.15, 0.035], [x + 0.06, 0.235, 0.94], FRAME);
    }
    for z in [0.08, 0.28, 0.46] {
        b.cuboid([0.24, 0.19, z], [0.76, 0.235, z + 0.035], FRAME);
    }
    b.cuboid([0.14, 0.20, 0.005], [0.86, 0.355, 0.045], FRAME);
    b.cuboid([0.33, 0.235, 0.20], [0.67, 0.26, 0.39], METAL);
    b.cuboid([0.41, 0.26, 0.245], [0.59, 0.275, 0.345], FRAME);
    for x in [0.14, 0.73] {
        b.cuboid([x, 0.13, 0.39], [x + 0.13, 0.26, 0.53], METAL);
    }
    // Cab-over profile: chamfered roof, broad windscreen and a short lower nose.
    body(
        b,
        &[
            [0.52, 0.29, 0.94, 0.37, 0.33],
            [0.57, 0.29, 1., 0.38, 0.32],
            [0.90, 0.29, 1., 0.38, 0.32],
            [0.975, 0.29, 0.60, 0.36, 0.36],
        ],
        paint,
    );
    window(
        b,
        [
            [0.175, 0.65, 0.966],
            [0.825, 0.65, 0.966],
            [0.79, 0.91, 0.917],
            [0.21, 0.91, 0.917],
        ],
        [0., 0.18, 1.],
    );
    side_windows(
        b,
        [
            [0.145, 0.62, 0.64],
            [0.145, 0.62, 0.932],
            [0.1715, 0.89, 0.887],
            [0.1715, 0.89, 0.64],
        ],
    );
    // Lower door panels and a pair of steps flank the front wheel openings.
    for x in [0.12, 0.78] {
        b.cuboid([x, 0.22, 0.53], [x + 0.10, 0.29, 0.70], paint);
        b.cuboid([x, 0.16, 0.54], [x + 0.10, 0.185, 0.67], FRAME);
        b.cuboid([x, 0.205, 0.54], [x + 0.10, 0.218, 0.67], FRAME);
    }
    for x in [0.134, 0.852] {
        b.cuboid([x, 0.53, 0.63], [x + 0.014, 0.545, 0.69], FRAME);
    }
    for z in [0.18, 0.80] {
        for x in [0.115, 0.75] {
            b.cuboid([x, 0.268, z - 0.10], [x + 0.135, 0.288, z + 0.10], FRAME);
        }
    }
    b.cuboid([0.28, 0.38, 0.976], [0.72, 0.54, 0.985], FRAME);
    for y in [0.405, 0.46, 0.515] {
        b.cuboid([0.30, y, 0.984], [0.70, y + 0.009, 0.988], METAL);
    }
    mirrors(b, 0.68, 0.94, 0.15);
    ends(b, 0.36, 0.20, 0.29, 0.065);
    wheels(b, &[0.18, 0.80], 0.48, [0.12, 0.235]);
}

fn van(b: &mut Builder<'_>, paint: u32) {
    let axles = [0.21, 0.79];
    skirt(b, 0.39, 0.37, &axles, 0.34, paint);
    body(
        b,
        &[
            [0.025, 0.37, 0.91, 0.39, 0.34],
            [0.08, 0.37, 1., 0.39, 0.34],
            [0.66, 0.37, 1., 0.39, 0.34],
            // Keep the cab side on the cargo side's plane through the rake.
            [0.84, 0.37, 0.59, 0.39, 0.37254],
            [0.975, 0.37, 0.51, 0.36, 0.34],
        ],
        paint,
    );
    window(
        b,
        [
            [0.18, 0.635, 0.8205],
            [0.82, 0.635, 0.8205],
            [0.80, 0.935, 0.6885],
            [0.20, 0.935, 0.6885],
        ],
        [0., 0.44, 1.],
    );
    side_windows(
        b,
        [
            [0.127, 0.61, 0.49],
            [0.127, 0.61, 0.785],
            [0.1545, 0.93, 0.645],
            [0.1545, 0.93, 0.49],
        ],
    );
    for x in [0.106, 0.888] {
        b.cuboid([x, 0.34, 0.07], [x + 0.006, 0.375, 0.92], FRAME);
        for z in [0.40, 0.50] {
            b.cuboid([x, 0.55, z], [x + 0.008, 0.57, z + 0.055], FRAME);
        }
    }
    // Shallow rear door seam, handles and tall rear lamps.
    b.cuboid([0.495, 0.39, 0.022], [0.505, 0.87, 0.025], FRAME);
    b.cuboid([0.44, 0.53, 0.019], [0.56, 0.55, 0.025], FRAME);
    for x in [0.13, 0.83] {
        b.cuboid([x, 0.43, 0.02], [x + 0.04, 0.68, 0.025], TAILLIGHT);
    }
    mirrors(b, 0.60, 0.785, 0.14);
    ends(b, 0.36, 0.20, 0.40, 0.07);
    wheels(b, &axles, 0.34, [0.105, 0.21]);
}

fn car(b: &mut Builder<'_>, paint: u32) {
    let axles = [0.20, 0.80];
    skirt(b, 0.415, 0.48, &axles, 0.31, paint);
    body(
        b,
        &[
            [0.025, 0.48, 0.52, 0.415, 0.38],
            [0.20, 0.48, 0.59, 0.415, 0.38],
            [0.80, 0.48, 0.59, 0.415, 0.38],
            [0.975, 0.48, 0.49, 0.38, 0.36],
        ],
        paint,
    );
    body(
        b,
        &[
            [0.20, 0.57, 0.60, 0.37, 0.36],
            [0.36, 0.57, 1., 0.37, 0.29],
            [0.64, 0.57, 1., 0.37, 0.29],
            [0.82, 0.57, 0.60, 0.37, 0.36],
        ],
        paint,
    );
    window(
        b,
        [
            [0.17, 0.64, 0.802],
            [0.83, 0.64, 0.802],
            [0.766, 0.94, 0.667],
            [0.234, 0.94, 0.667],
        ],
        [0., 0.45, 1.],
    );
    window(
        b,
        [
            [0.83, 0.65, 0.22],
            [0.17, 0.65, 0.22],
            [0.234, 0.93, 0.332],
            [0.766, 0.93, 0.332],
        ],
        [0., 0.40, -1.],
    );
    for (z0, z1, top0, top1) in [(0.255, 0.48, 0.37, 0.48), (0.505, 0.765, 0.505, 0.64)] {
        side_windows(
            b,
            [
                [0.143, 0.65, z0],
                [0.143, 0.65, z1],
                [0.197, 0.93, top1],
                [0.197, 0.93, top0],
            ],
        );
    }
    for x in [0.082, 0.912] {
        b.cuboid([x, 0.38, 0.05], [x + 0.006, 0.40, 0.95], FRAME);
        for z in [0.37, 0.57] {
            b.cuboid([x, 0.55, z], [x + 0.008, 0.566, z + 0.05], METAL);
        }
    }
    mirrors(b, 0.64, 0.73, 0.145);
    ends(b, 0.38, 0.22, 0.43, 0.06);
    wheels(b, &axles, 0.31, [0.07, 0.19]);
}

pub(super) fn generate(b: &mut Builder<'_>, source: u8, paint: u32) {
    match source {
        105 => car(b, paint),
        108 => van(b, paint),
        107 => {
            // GR2 tractor placements face local -Z. Reverse only this visual recipe,
            // around the measured pivot, leaving importer headings and solids intact.
            let object = super::Object {
                axis: b.object.axis.map(|v| -v),
                ..b.object.clone()
            };
            truck(
                &mut Builder {
                    object: &object,
                    bounds: b.bounds,
                    out: b.out,
                },
                paint,
            );
        }
        _ => unreachable!(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::physics::math::{cross, sub, xyz};

    #[test]
    fn bodywork_does_not_cover_the_window_panes() {
        for source in [105, 107, 108] {
            let mut out = Vec::new();
            super::super::generate(
                &super::super::Object {
                    kind: source + 128,
                    style: 0,
                    position: [0.; 3],
                    axis: [0., 0., 1.],
                },
                &mut out,
            )
            .unwrap();
            let paint = super::super::source(source).unwrap().styles[0].paint.rgb();
            for pane in out.iter().filter(|p| p.color == GLASS) {
                let [a, b, c] = pane.points.as_slice() else {
                    panic!("Pane triangle")
                };
                let normal = cross(sub(*b, *a), sub(*c, *a));
                let length = xyz(normal, normal).sqrt();
                assert!(length > 0.);
                let direction = normal.map(|v| v / length);
                for weights in [
                    [1. / 3.; 3],
                    [0.8, 0.1, 0.1],
                    [0.1, 0.8, 0.1],
                    [0.1, 0.1, 0.8],
                ] {
                    let start = std::array::from_fn(|i| {
                        a[i] * weights[0] + b[i] * weights[1] + c[i] * weights[2]
                    });
                    for face in out
                        .iter()
                        .filter(|p| p.color == paint && p.shape == "triangle")
                    {
                        let edge1 = sub(face.points[1], face.points[0]);
                        let edge2 = sub(face.points[2], face.points[0]);
                        let h = cross(direction, edge2);
                        let det = xyz(edge1, h);
                        if det.abs() < 1e-7 {
                            continue;
                        }
                        let s = sub(start, face.points[0]);
                        let u = xyz(s, h) / det;
                        let q = cross(s, edge1);
                        let v = xyz(direction, q) / det;
                        let t = xyz(edge2, q) / det;
                        assert!(
                            !(u >= 0. && v >= 0. && u + v <= 1. && t > 1e-5),
                            "Vehicle {source}: painted body occludes glass at {start:?}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn authored_pairs_put_the_cab_in_front_and_trailer_axles_at_the_rear() {
        // Actual same-heading pairs catch both the model reversal and import-axis
        // convention. A blanket importer rotation would still break these pairs.
        for bytes in [
            include_bytes!("../../../../assets/tracks/RR/Aragon.track").as_slice(),
            include_bytes!("../../../../assets/tracks/RR/Aragon.track").as_slice(),
            include_bytes!("../../../../assets/tracks/RR/Aragon.track").as_slice(),
        ] {
            let track = crate::assets::gr2::decode(bytes).unwrap();
            let native = track.gr2.as_ref().unwrap();
            let mut pairs = 0;
            for (i, truck) in track
                .objects
                .iter()
                .enumerate()
                .filter(|(_, o)| o.kind == 235)
            {
                let p = native.objects[i];
                for (j, _) in track
                    .objects
                    .iter()
                    .enumerate()
                    .filter(|(_, o)| o.kind == 234)
                {
                    let trailer = native.objects[j];
                    let delta = [trailer[0] - p[0], trailer[1] - p[1]];
                    let distance = delta[0].hypot(delta[1]);
                    if distance > 8. || (trailer[2] - p[2]).abs() > 0.02 {
                        continue;
                    }
                    pairs += 1;
                    for style in 0..8 {
                        let mut out = Vec::new();
                        super::super::generate(
                            &super::super::Object {
                                kind: truck.kind,
                                style,
                                position: [p[0], 0., p[1]],
                                axis: [(-p[2]).cos(), 0., (-p[2]).sin()],
                            },
                            &mut out,
                        )
                        .unwrap();
                        for lamp in out.iter().filter(|p| p.color == HEADLIGHT) {
                            let front = [lamp.points[0][0] - p[0], lamp.points[0][2] - p[1]];
                            assert!(
                                front[0] * delta[0] + front[1] * delta[1] < -distance,
                                "Cab/headlights must face away from the trailer"
                            );
                        }
                        assert_eq!(out.iter().filter(|p| p.color == HEADLIGHT).count(), 2);
                        out.clear();
                        super::super::generate(
                            &super::super::Object {
                                kind: 234,
                                style,
                                position: [trailer[0], 0., trailer[1]],
                                axis: [(-trailer[2]).cos(), 0., (-trailer[2]).sin()],
                            },
                            &mut out,
                        )
                        .unwrap();
                        let wheels: Vec<_> = out
                            .iter()
                            .filter(|p| p.shape == "triangle")
                            .flat_map(|p| &p.points)
                            .collect();
                        assert!(!wheels.is_empty());
                        let axle: V3 = std::array::from_fn(|i| {
                            wheels.iter().map(|p| p[i]).sum::<f32>() / wheels.len() as f32
                        });
                        assert!(
                            (axle[0] - trailer[0]) * delta[0] + (axle[2] - trailer[1]) * delta[1]
                                > distance,
                            "Trailer axles must be at the end away from the tractor"
                        );
                    }
                }
            }
            assert!(pairs > 0);
        }
    }
}
