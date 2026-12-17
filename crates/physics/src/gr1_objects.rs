//! GR1 counterparts and RR-authored GR2 style variants. Authored records stay GR2.
use crate::{
    gr2_objects::{self, Bounds},
    scenery_native::{Object, Primitive},
};

pub fn counterpart(source: u8, style: u8) -> Option<(u8, f32)> {
    Some(match source {
        2 => (31, 90.),
        10 => (1, 90.),
        11 => (2, 90.),
        12 => (29, 270.),
        14 => (23, 270.),
        16 => (3, 90.),
        17 => (34, 90.),
        18 => (35, 90.),
        30 => (4, 90.),
        31 => (19, 90.),
        32 => (5, 90.),
        33 => (20, 90.),
        34 => (6, 90.),
        35 => (21, 90.),
        40 => (7, 180.),
        41 => (8, 90.),
        42 => (26, 180.),
        43 => (9, 90.),
        44 => (10, 90.),
        45 => (24, 90.),
        46 => (if style == 3 { 36 } else { 25 }, 90.),
        70 => (13, 90.),
        71 => (28, 90.),
        72 => (27, 90.),
        73 => (11, 90.),
        74 => (12, 180.),
        77 => (14, 180.),
        90 => (17, 90.),
        91 => (18, 90.),
        92 => (30, 90.),
        93 => (22, 90.),
        100 => (15, 90.),
        101 => (16, 90.),
        102 => (32, 90.),
        _ => return None,
    })
}

pub fn source(kind: u8) -> Option<u8> {
    Some(match kind {
        1 => 10,
        2 => 11,
        3 => 16,
        4 => 30,
        5 => 32,
        6 => 34,
        7 => 40,
        8 => 41,
        9 => 43,
        10 => 44,
        11 => 73,
        12 => 74,
        13 => 70,
        14 => 77,
        15 => 100,
        16 => 101,
        17 => 90,
        18 => 91,
        19 => 31,
        20 => 33,
        21 => 35,
        22 => 93,
        23 => 14,
        24 => 45,
        25 | 36 => 46,
        26 => 42,
        27 => 72,
        28 => 71,
        29 => 12,
        30 => 92,
        31 => 2,
        32 => 102,
        34 => 17,
        35 => 18,
        _ => return None,
    })
}

/// Scale shape-changing styles relative to the GR1 model, never to GR2 size.
/// Colour/facade styles have unit scale. Stand roofs are additions to the base.
pub fn scale(kind: u8, style: u8) -> [f32; 3] {
    if matches!(kind, 7 | 14) {
        return [1.; 3];
    }
    let Some(spec) = source(kind).and_then(gr2_objects::source) else {
        return [1.; 3];
    };
    let a = spec.visual_bounds(0);
    let b = spec.visual_bounds(style);
    [
        b.size()[0] / a.size()[0],
        b.max[1] / a.max[1],
        b.size()[2] / a.size()[2],
    ]
}

pub fn is_stump(kind: u8, style: u8) -> bool {
    matches!(kind, 4 | 5 | 19 | 20) && style == 1
}
pub fn changes_shape(kind: u8, style: u8) -> bool {
    style != 0 && (kind == 14 || is_stump(kind, style) || scale(kind, style) != [1.; 3])
}

fn bounds(min: [f32; 3], max: [f32; 3]) -> Bounds {
    Bounds { min, max }
}

/// Conservative, separate solid parts for route clearance and new style shapes.
/// Default physical responses still call the original GR1 contact routines.
pub fn colliders(kind: u8, style: u8) -> &'static [Bounds] {
    use std::sync::OnceLock;
    // Object/style bytes fully determine these immutable shapes. Share them
    // across live contacts and forecast workers without per-query allocations.
    static PARTS: [[OnceLock<Vec<Bounds>>; 256]; 37] =
        [const { [const { OnceLock::new() }; 256] }; 37];
    let Some(styles) = PARTS.get(usize::from(kind)) else {
        return &[];
    };
    styles[usize::from(style)]
        .get_or_init(|| collider_parts(kind, style))
        .as_slice()
}

fn collider_parts(kind: u8, style: u8) -> Vec<Bounds> {
    let mut parts = match kind {
        1 | 29 | 31 => vec![bounds([-0.4, -0.4, -3.], [0.4, 1.2, 3.])],
        2 => vec![bounds([-0.8, -0.4, -3.], [0.8, 1.2, 3.])],
        3 | 34 => vec![bounds([-0.8, -0.4, -1.6], [0.8, 1.6, 1.6])],
        35 => vec![bounds([-0.5, 0., -1.], [0.5, 1.8, 1.])],
        4 | 5 | 19 | 20 => vec![bounds(
            [-0.5, -1., -0.5],
            [
                0.5,
                match kind {
                    4 => 12.,
                    5 => 12.,
                    19 => 18.,
                    _ => 16.,
                },
                0.5,
            ],
        )],
        6 => vec![bounds([-2., 0., -2.], [2., 3., 2.])],
        11 => vec![bounds([-1.5, 0., -1.5], [1.5, 3.5, 1.5])],
        // GR1 house body, porch posts and floor. Keep the open sides of the porch.
        12 => vec![
            bounds([-5., 0., -4.], [5., 5.5, 2.]),
            bounds([-1.5, 0., 2.], [1.5, 0.5, 4.]),
            bounds([-1.5, 0., 3.6], [-1.1, 3.5, 4.]),
            bounds([1.1, 0., 3.6], [1.5, 3.5, 4.]),
        ],
        13 | 27 | 28 => {
            let (w, h) = match kind {
                13 => (6., 22.),
                27 => (6., 11.6),
                _ => (3., 16.8),
            };
            vec![bounds([-w, 0., -w], [w, h, w])]
        }
        14 => vec![bounds([-8., 0., -5.], [8., 7., 5.])],
        21 => vec![bounds([-0.3, -1., -1.7], [0.3, 7., 1.7])],
        22 => vec![
            bounds([-0.4, -2., -9.4], [0.4, 12., -8.6]),
            bounds([-0.4, -2., 8.6], [0.4, 12., 9.4]),
            bounds([-0.4, 10., -8.6], [0.4, 12., 8.6]),
        ],
        23 => vec![bounds([-0.2, 0., -2.8], [0.2, 1.7, 2.8])],
        25 | 36 => vec![bounds([-0.5, 0., -0.5], [0.5, 1.5, 0.5])],
        _ => Vec::new(),
    };
    if is_stump(kind, style) {
        return vec![bounds([-0.5, -1., -0.5], [0.5, 1.5, 0.5])];
    }
    let s = scale(kind, style);
    for b in &mut parts {
        for (i, &s) in s.iter().enumerate() {
            b.min[i] *= s;
            b.max[i] *= s;
        }
    }
    if kind == 14 && style == 1 {
        parts.extend(roof())
    }
    parts
}

pub fn roof() -> Vec<Bounds> {
    let mut p = vec![bounds([-8.2, 8.4, -5.2], [8.2, 8.7, 5.2])];
    for x in [-7.8, 7.5] {
        for z in [-4.8, 4.5] {
            p.push(bounds([x, 0., z], [x + 0.3, 8.4, z + 0.3]));
        }
    }
    p
}

pub fn crossing(kind: u8) -> bool {
    matches!(kind, 15..=18 | 30)
}

/// Wide road bridges keep GR1 deck heights/length and extend only the width.
pub fn bridge_solids(kind: u8, style: u8) -> Vec<gr2_objects::crossings::Solid> {
    use gr2_objects::crossings::Solid;
    let width = scale(kind, style)[0];
    let mut out = Vec::new();
    let mut slab =
        |x: [f32; 2], z: [f32; 2], y: [f32; 2], thickness: f32, drive: bool, role: u8| {
            let slope = (y[1] - y[0]) / (z[1] - z[0]);
            let c = y[0] - slope * z[0];
            out.push(Solid {
                bounds: bounds(
                    [x[0] * width, y[0].min(y[1]) - thickness, z[0]],
                    [x[1] * width, y[0].max(y[1]), z[1]],
                ),
                bottom: [c - thickness, 0., slope],
                top: [c, 0., slope],
                drive,
                role,
            });
        };
    if kind == 17 {
        for (z, y) in [
            ([-20., -8.], [-1.25, 2.5]),
            ([-8., 8.], [2.5, 2.5]),
            ([8., 20.], [2.5, -1.25]),
        ] {
            slab([-6., 6.], z, y, 0.25, true, 0);
            for x in [[-6.4, -6.], [6., 6.4]] {
                slab(x, z, y.map(|v| v + 1.2), 1.2, false, 2)
            }
        }
    } else {
        slab([-6., 6.], [-16., 16.], [0.25; 2], 0.25, true, 0);
        for x in [[-6.4, -6.], [6., 6.4]] {
            slab(x, [-20., 20.], [1.45; 2], 2.45, false, 2)
        }
    }
    out
}

/// Apply styles after the GR1 recipe, preserving its random stream.
pub(crate) fn apply_style(object: &Object, first: usize, out: &mut Vec<Primitive>) {
    let kind = object.kind;
    let style = object.style;
    if style == 0 {
        // Movable cones share the normal cone recipe, with blue paint instead
        // of red. Keep the white band and base in their original palette roles.
        if kind == 36 {
            for p in &mut out[first..] {
                if p.color == 115 {
                    p.color = gr2_objects::Paint::Blue.rgb();
                }
            }
        }
        return;
    }
    let Some(spec) = source(kind).and_then(gr2_objects::source) else {
        return;
    };
    let paint = spec.styles[style as usize].paint.rgb();
    let s = scale(kind, style);
    let transform = |p: [f32; 3], position: bool| {
        let local = gr2_objects::local(
            p,
            if position { object.position } else { [0.; 3] },
            object.axis,
        );
        gr2_objects::point(
            std::array::from_fn(|i| local[i] * s[i]),
            if position { object.position } else { [0.; 3] },
            object.axis,
        )
    };
    if kind == 7 {
        out.truncate(first + 1); // Original GR1 post; replace its sign board only.
        let white = gr2_objects::Paint::White.rgb();
        let red = gr2_objects::Paint::Red.rgb();
        if style == 1 {
            append_box(object, bounds([-1., 3., -0.11], [1., 5., 0.11]), paint, out);
            append_box(
                object,
                bounds([-0.7, 3.85, 0.11], [0.3, 4.15, 0.16]),
                white,
                out,
            );
            append_triangle(
                object,
                [[0.1, 3.4, 0.17], [0.8, 4., 0.17], [0.1, 4.6, 0.17]],
                white,
                out,
            );
        } else {
            for i in 0..16 {
                let a = i as f32 * std::f32::consts::TAU / 16.;
                let b = (i + 1) as f32 * std::f32::consts::TAU / 16.;
                let edge = |a: f32, r: f32, z: f32| [a.cos() * r, 4. + a.sin() * r, z];
                append_triangle(
                    object,
                    [[0., 4., 0.13], edge(a, 1., 0.13), edge(b, 1., 0.13)],
                    red,
                    out,
                );
                if style == 2 {
                    append_triangle(
                        object,
                        [[0., 4., 0.15], edge(a, 0.73, 0.15), edge(b, 0.73, 0.15)],
                        white,
                        out,
                    );
                }
            }
            append_box(
                object,
                bounds([-0.65, 3.85, 0.16], [0.65, 4.15, 0.18]),
                if style == 3 {
                    white
                } else {
                    gr2_objects::Paint::Black.rgb()
                },
                out,
            );
        }
        return;
    }
    if is_stump(kind, style) {
        out.truncate(first);
        append_box(object, bounds([-0.5, -1., -0.5], [0.5, 1.5, 0.5]), 164, out);
        append_box(
            object,
            bounds([-0.5, 1.5, -0.5], [0.5, 1.55, 0.5]),
            gr2_objects::Paint::Straw.rgb(),
            out,
        );
        return;
    }
    for p in &mut out[first..] {
        if s != [1.; 3] {
            for (i, v) in p.points.iter_mut().enumerate() {
                *v = transform(*v, p.shape != "box" || i == 0)
            }
        }
        let recolour = match kind {
            1 | 2 | 10 | 29 => true,
            4 | 5 | 6 | 19 | 20 => p.color == 156 || p.color == 160,
            12 => p.color == 188,
            25 | 36 => p.color == 115,
            30 => p.color == 184,
            _ => false,
        };
        // Ordinary green crowns retain their GR1 palette shades.
        if recolour
            && !(matches!(kind, 4 | 5 | 6 | 19 | 20)
                && spec.styles[style as usize].paint == gr2_objects::Paint::Green)
        {
            p.color = paint;
        }
    }
    if kind == 14 && style == 1 {
        for b in roof() {
            append_box(object, b, if b.min[1] > 8. { 180 } else { 144 }, out)
        }
    }
    if matches!(kind, 13 | 27 | 28) && style == 1 {
        let original = out.split_off(first);
        let roof = original.last().unwrap();
        // Keep the original foundation, roof and envelope. Replace the stacked
        // storeys with continuous vertical glass stripes on all four faces.
        out.push(original[0].clone());
        let mut body = original[1].clone();
        let bottom = body.points[0][1] - body.points[2][1];
        let top = roof.points[0][1] - roof.points[2][1];
        let height = (top - bottom) * 0.5;
        let stretch = height / body.points[2][1];
        body.points[0][1] = (bottom + top) * 0.5;
        body.points[2] = body.points[2].map(|v| v * stretch);
        let mut core = body.clone();
        for axis in [1, 3] {
            core.points[axis] = core.points[axis].map(|v| v * 0.998);
        }
        out.push(core);
        let count = if kind == 28 { 3 } else { 6 };
        for (tangent, normal) in [(1, 3), (3, 1)] {
            for sign in [-1., 1.] {
                for i in 0..count {
                    let mut pane = body.clone();
                    pane.color = 184;
                    let offset = 2. * (i as f32 + 0.5) / count as f32 - 1.;
                    for d in 0..3 {
                        pane.points[0][d] += body.points[tangent][d] * offset
                            + body.points[normal][d] * sign * 0.999;
                        pane.points[tangent][d] *= 0.7 / (1.3 * count as f32);
                        pane.points[normal][d] *= 0.001;
                    }
                    out.push(pane);
                }
            }
        }
        out.push(roof.clone());
    }
}

/// GR2's first house/soft-wall style is red. Keep that authored colour while
/// leaving direct GR1 tracks and the reusable original recipes unchanged.
/// Other styles already replaced these material roles with explicit RGB.
pub fn default_paints(primitives: &mut [Primitive]) {
    for p in primitives {
        if matches!((p.kind, p.color), (2, 148) | (12, 188)) {
            p.color = gr2_objects::Paint::Red.rgb();
        }
    }
}
fn append_triangle(o: &Object, points: [[f32; 3]; 3], color: u32, out: &mut Vec<Primitive>) {
    out.push(Primitive {
        kind: o.kind,
        shape: "triangle".into(),
        color,
        points: points
            .map(|p| gr2_objects::point(p, o.position, o.axis))
            .to_vec(),
    });
}
fn append_box(o: &Object, b: Bounds, color: u32, out: &mut Vec<Primitive>) {
    let center = gr2_objects::point(b.center(), o.position, o.axis);
    let axes: [[f32; 3]; 3] = std::array::from_fn(|i| {
        let mut a = [0.; 3];
        a[i] = b.size()[i] * 0.5;
        gr2_objects::vector(a, o.axis)
    });
    out.push(Primitive {
        kind: o.kind,
        shape: "box".into(),
        color,
        points: vec![center, axes[0], axes[1], axes[2]],
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scenery_native::{self, Terrain};

    #[test]
    fn movable_cones_share_normal_geometry_band_and_base_with_blue_paint() {
        let terrain = Terrain {
            world_size: 200.,
            heights: vec![0; 4096],
            water_level: 0.,
        };
        for axis in [[0., 0., 1.], [0.6, 0., 0.8]] {
            let object = |kind, style| Object {
                kind,
                style,
                position: [100., 0., 100.],
                axis,
            };
            let normal = scenery_native::generate(&terrain, &[object(25, 0)]).unwrap();
            for style in [0, 3] {
                let moving = scenery_native::generate(&terrain, &[object(36, style)]).unwrap();
                assert_eq!(normal.len(), moving.len());
                assert!(normal.iter().any(|p| p.color == 115));
                assert!(normal.iter().any(|p| p.color == 105));
                assert!(normal.iter().any(|p| p.color == 168));
                for (a, b) in normal.iter().zip(&moving) {
                    assert_eq!(a.points, b.points);
                    assert_eq!(a.shape, b.shape);
                    assert_eq!(
                        b.color,
                        if a.color == 115 {
                            gr2_objects::Paint::Blue.rgb()
                        } else {
                            a.color
                        }
                    );
                }
            }
        }
    }

    #[test]
    fn cached_colliders_reuse_unchanged_parts_for_every_counterpart_style() {
        for spec in gr2_objects::SPECS {
            for style in 0..spec.styles.len() as u8 {
                let Some((kind, _)) = counterpart(spec.source, style) else {
                    continue;
                };
                let expected = collider_parts(kind, style);
                let parts = colliders(kind, style);
                assert_eq!(parts, expected, "kind {kind}, style {style}");
                assert!(
                    std::ptr::eq(parts, colliders(kind, style)),
                    "Repeated queries must borrow the same immutable parts"
                );
            }
        }
    }

    #[test]
    fn every_counterpart_style_is_bounded_and_keeps_original_models_at_style_zero() {
        let terrain = Terrain {
            world_size: 200.,
            heights: vec![0; 4096],
            water_level: 0.,
        };
        for spec in gr2_objects::SPECS {
            for style in 0..spec.styles.len() as u8 {
                let Some((kind, _)) = counterpart(spec.source, style) else {
                    continue;
                };
                let primitives = scenery_native::generate(
                    &terrain,
                    &[Object {
                        kind,
                        style,
                        position: [100., 0., 100.],
                        axis: [0., 0., 1.],
                    }],
                )
                .unwrap();
                assert!(!primitives.is_empty(), "{} {style}", spec.name);
                assert!(primitives.len() <= scenery_native::MAX_OBJECT_PRIMITIVES);
                assert!(
                    primitives
                        .iter()
                        .flat_map(|p| p.points.iter().flatten())
                        .all(|v| v.is_finite() && v.abs() < 300.)
                );
                assert!(primitives.iter().all(|p| p.kind == kind));
            }
        }
        for (source, kind) in [(10, 1), (73, 11), (74, 12), (77, 14), (44, 10)] {
            assert_eq!(counterpart(source, 0).unwrap().0, kind);
            assert_eq!(scale(kind, 0), [1.; 3]);
            assert!(!changes_shape(kind, 0));
        }
    }

    #[test]
    fn tyre_paints_change_only_colour_and_stand_roof_keeps_the_crowd() {
        let terrain = Terrain {
            world_size: 200.,
            heights: vec![0; 4096],
            water_level: 0.,
        };
        let object = |kind, style| Object {
            kind,
            style,
            position: [100., 0., 100.],
            axis: [0., 0., 1.],
        };
        let white = scenery_native::generate(&terrain, &[object(10, 0)]).unwrap();
        for style in 1..8 {
            let painted = scenery_native::generate(&terrain, &[object(10, style)]).unwrap();
            assert_eq!(white.len(), painted.len());
            for (a, b) in white.iter().zip(&painted) {
                assert_eq!(a.points, b.points);
                assert_eq!(a.shape, b.shape);
                assert_ne!(a.color, b.color);
            }
        }
        let open = scenery_native::generate(&terrain, &[object(14, 0)]).unwrap();
        let covered = scenery_native::generate(&terrain, &[object(14, 1)]).unwrap();
        assert_eq!(&covered[..open.len()], open.as_slice());
        assert_eq!(covered.len(), open.len() + roof().len());
        assert!(
            open.len() > 300,
            "Stand must retain its generated spectators"
        );
        assert!(roof().iter().any(|b| b.min[1] > 8.));
        assert!(
            colliders(12, 0).len() > 1,
            "House porch must not become one rectangle"
        );
        let original = scenery_native::generate(&terrain, &[object(12, 0)]).unwrap();
        let mut red = original.clone();
        default_paints(&mut red);
        assert!(red.iter().any(|p| p.color == gr2_objects::Paint::Red.rgb()));
        assert!(
            original.iter().any(|p| p.color == 188),
            "Direct GR1 house keeps its original paint"
        );
        for (a, b) in original.iter().zip(&red) {
            assert_eq!(a.points, b.points);
            if a.color != 188 {
                assert_eq!(a.color, b.color);
            }
        }
        let mut blue = scenery_native::generate(&terrain, &[object(12, 1)]).unwrap();
        let before = blue.clone();
        default_paints(&mut blue);
        assert_eq!(blue, before);

        let bridge = scenery_native::generate(&terrain, &[object(30, 0)]).unwrap();
        for style in 1..gr2_objects::source(92).unwrap().styles.len() as u8 {
            let painted = scenery_native::generate(&terrain, &[object(30, style)]).unwrap();
            assert_eq!(bridge.len(), painted.len());
            for (a, b) in bridge.iter().zip(&painted) {
                assert_eq!(a.points, b.points);
                if a.color != 184 {
                    assert_eq!(a, b, "Bridge sign and supports must retain their colours");
                }
            }
        }
    }
}
