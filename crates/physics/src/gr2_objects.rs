//! Original RR scenery with measured GR2 placement envelopes. No source art.
use crate::scenery_native::{Object, Primitive};
use anyhow::{Result, ensure};
mod buildings;
pub mod crossings;
pub mod crowds;
mod dimensions;
mod roadside;
pub mod round;
mod shapes;
mod structures;
mod vegetation;
mod vehicles;
pub use dimensions::SPECS;
type V3 = [f32; 3];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bounds {
    pub min: V3,
    pub max: V3,
}
impl Bounds {
    pub fn size(self) -> V3 {
        std::array::from_fn(|i| self.max[i] - self.min[i])
    }
    pub fn center(self) -> V3 {
        std::array::from_fn(|i| (self.max[i] + self.min[i]) * 0.5)
    }
}
#[derive(Clone, Copy, Debug)]
pub struct Spec {
    pub source: u8,
    pub name: &'static str,
    pub styles: &'static [Style],
}
#[derive(Clone, Copy, Debug)]
pub struct Style {
    pub name: &'static str,
    pub paint: Paint,
    pub visual: Bounds,
    /// Union of enabled solid collider bounds; used for broad-phase admission.
    pub collision: Bounds,
    /// Individual solid envelopes preserve open space. Empty uses the union box.
    pub parts: &'static [Bounds],
}
impl Style {
    pub fn colliders(&self) -> &[Bounds] {
        if self.parts.is_empty() {
            std::slice::from_ref(&self.collision)
        } else {
            self.parts
        }
    }
}
const fn paint_styles<const N: usize>(
    paints: &[Paint; N],
    visual: Bounds,
    collision: Bounds,
) -> [Style; N] {
    let mut styles = [Style {
        name: "",
        paint: Paint::Grey,
        visual,
        collision,
        parts: &[],
    }; N];
    let mut i = 0;
    while i < N {
        styles[i].name = paints[i].name();
        styles[i].paint = paints[i];
        i += 1;
    }
    styles
}
impl Spec {
    pub fn visual_bounds(self, style: u8) -> Bounds {
        self.styles[style as usize].visual
    }
    pub const fn kind(self) -> u8 {
        128 + self.source
    }
    pub fn radius(self) -> f32 {
        if self.source == 44 {
            return 0.7;
        }
        self.styles
            .iter()
            .map(|s| {
                let b = if matches!(self.source, 21 | 22 | 47..=49 | 79 | 81) {
                    s.visual
                } else {
                    s.collision
                };
                let horizontal = b.min[0]
                    .abs()
                    .max(b.max[0].abs())
                    .hypot(b.min[2].abs().max(b.max[2].abs()));
                if matches!(self.source, 90 | 91 | 100) {
                    horizontal.hypot(b.min[1].abs().max(b.max[1].abs()))
                } else {
                    horizontal
                }
            })
            .fold(0., f32::max)
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Paint {
    Grey,
    Red,
    Green,
    Blue,
    Yellow,
    White,
    Black,
    Orange,
    Purple,
    Stone,
    Straw,
    Wood,
    Pink,
}
impl Paint {
    pub const fn name(self) -> &'static str {
        match self {
            Self::Grey => "Grey",
            Self::Red => "Red",
            Self::Green => "Green",
            Self::Blue => "Blue",
            Self::Yellow => "Yellow",
            Self::White => "White",
            Self::Black => "Black",
            Self::Orange => "Orange",
            Self::Purple => "Purple",
            Self::Stone => "Stone",
            Self::Straw => "Straw",
            Self::Wood => "Wood",
            Self::Pink => "Pink",
        }
    }
    // RR's own paint palette, shared by all procedural material roles.
    pub fn rgb(self) -> u32 {
        0x01000000
            | match self {
                Self::Grey => 0xbac0b9,
                Self::Red => 0xbd3937,
                Self::Green => 0x507b3e,
                Self::Blue => 0x3c70aa,
                Self::Yellow => 0xe2c34b,
                Self::White => 0xe5e4d8,
                Self::Black => 0x303438,
                Self::Orange => 0xd9873e,
                Self::Purple => 0x8e589d,
                Self::Stone => 0x8b8a7c,
                Self::Straw => 0xc5a65b,
                Self::Wood => 0x796044,
                Self::Pink => 0xdba6b7,
            }
    }
}
use Paint::*;
const BARRIER: &[Paint; 9] = &[Grey, Red, Green, Blue, Yellow, White, Black, Orange, Purple];
const SOFT: &[Paint; 8] = &[Red, Yellow, Blue, White, Black, Green, Orange, Purple];
const TYRE: &[Paint; 8] = &[White, Black, Yellow, Red, Orange, Green, Blue, Purple];
const CONTAINER: &[Paint; 8] = &[Blue, Green, Red, Yellow, Orange, Purple, Black, White];
const VEHICLE: &[Paint; 8] = &[Blue, Red, Green, Yellow, Black, White, Orange, Purple];
const GREEN: &[Paint; 1] = &[Green];
const STONE: &[Paint; 1] = &[Stone];
const METAL: &[Paint; 1] = &[Grey];
const BOLLARD: &[Paint; 1] = &[Orange];
// Object identifiers are bytes. Native contacts and AI clearance use this
// immutable catalogue frequently, so resolve them without scanning all kinds.
const SOURCE_INDICES: [usize; 256] = {
    let mut indices = [usize::MAX; 256];
    let mut i = 0;
    while i < SPECS.len() {
        let source = SPECS[i].source as usize;
        if indices[source] == usize::MAX {
            indices[source] = i;
        }
        i += 1;
    }
    indices
};
pub fn source(kind: u8) -> Option<&'static Spec> {
    SPECS.get(SOURCE_INDICES[kind as usize])
}
pub fn get(kind: u8) -> Option<&'static Spec> {
    kind.checked_sub(128).and_then(source)
}
pub fn is_tree(kind: u8) -> bool {
    matches!(kind.checked_sub(128), Some(30..=33 | 36 | 37))
}

/// GR2 local +Z follows the placement axis; +X is its right side.
pub fn vector(p: V3, axis: V3) -> V3 {
    if axis[1] != 0. {
        let h = axis[0].hypot(axis[2]);
        let right = [axis[2] / h, 0., -axis[0] / h];
        let up = [-axis[0] * axis[1] / h, h, -axis[2] * axis[1] / h];
        return std::array::from_fn(|i| p[0] * right[i] + p[1] * up[i] + p[2] * axis[i]);
    }
    [
        p[0] * axis[2] + p[2] * axis[0],
        p[1],
        -p[0] * axis[0] + p[2] * axis[2],
    ]
}
pub fn point(p: V3, position: V3, axis: V3) -> V3 {
    let p = vector(p, axis);
    std::array::from_fn(|i| p[i] + position[i])
}
pub fn local(p: V3, position: V3, axis: V3) -> V3 {
    let p: V3 = std::array::from_fn(|i| p[i] - position[i]);
    if axis[1] != 0. {
        return std::array::from_fn(|i| {
            let mut e = [0.; 3];
            e[i] = 1.;
            let e = vector(e, axis);
            p[0] * e[0] + p[1] * e[1] + p[2] * e[2]
        });
    }
    [
        p[0] * axis[2] - p[2] * axis[0],
        p[1],
        p[0] * axis[0] + p[2] * axis[2],
    ]
}

struct Builder<'a> {
    object: &'a Object,
    bounds: Bounds,
    out: &'a mut Vec<Primitive>,
}
impl Builder<'_> {
    // Recipes use a unit box so all details stay within the measured envelope.
    fn p(&self, p: V3) -> V3 {
        let p = std::array::from_fn(|i| self.bounds.min[i] + p[i] * self.bounds.size()[i]);
        point(p, self.object.position, self.object.axis)
    }
    fn tri(&mut self, a: V3, b: V3, c: V3, color: u32) {
        self.out.push(Primitive {
            kind: self.object.kind,
            shape: "triangle".into(),
            color,
            points: vec![self.p(a), self.p(b), self.p(c)],
        });
    }
    fn quad(&mut self, a: V3, b: V3, c: V3, d: V3, color: u32) {
        self.tri(a, b, c, color);
        self.tri(a, c, d, color);
    }
    fn cuboid(&mut self, low: V3, high: V3, color: u32) {
        let center = self.p(std::array::from_fn(|i| (low[i] + high[i]) * 0.5));
        let half: V3 = std::array::from_fn(|i| (high[i] - low[i]) * self.bounds.size()[i] * 0.5);
        self.out.push(Primitive {
            kind: self.object.kind,
            shape: "box".into(),
            color,
            points: vec![
                center,
                vector([half[0], 0., 0.], self.object.axis),
                vector([0., half[1], 0.], self.object.axis),
                vector([0., 0., half[2]], self.object.axis),
            ],
        });
    }
    /// An eight-sided tyre, local X axle. Hole stays open for sunk tyres.
    fn tyre(&mut self, x: [f32; 2], center: [f32; 2], radius: [f32; 2], hole: bool, color: u32) {
        let ring = |x, i: usize, scale| {
            let a = i as f32 * std::f32::consts::FRAC_PI_4;
            [
                x,
                center[0] + a.sin() * radius[0] * scale,
                center[1] + a.cos() * radius[1] * scale,
            ]
        };
        for i in 0..8 {
            self.quad(
                ring(x[0], i, 1.),
                ring(x[1], i, 1.),
                ring(x[1], i + 1, 1.),
                ring(x[0], i + 1, 1.),
                color,
            );
            for (end, other) in [(x[0], x[1]), (x[1], x[0])] {
                let a = ring(end, i, 1.);
                let b = ring(end, i + 1, 1.);
                if hole {
                    if end < other {
                        self.quad(a, b, ring(end, i + 1, 0.55), ring(end, i, 0.55), color);
                    } else {
                        self.quad(b, a, ring(end, i, 0.55), ring(end, i + 1, 0.55), color);
                    }
                    if end < other {
                        self.quad(
                            ring(end, i, 0.55),
                            ring(end, i + 1, 0.55),
                            ring(other, i + 1, 0.55),
                            ring(other, i, 0.55),
                            color,
                        );
                    }
                } else {
                    if end < other {
                        self.tri(a, b, [end, center[0], center[1]], color);
                    } else {
                        self.tri(b, a, [end, center[0], center[1]], color);
                    }
                }
            }
        }
    }
}

/// Session-only crowd children. Cached base meshes and GR1 recipes stay intact.
pub fn populate_stands(objects: &[Object], out: &mut Vec<Primitive>) -> Result<()> {
    let mut seats = crowds::Seats::default();
    for (owner, object) in objects
        .iter()
        .enumerate()
        .filter(|(_, o)| matches!(o.kind, 205 | 211))
    {
        let spec = get(object.kind).unwrap();
        ensure!(
            usize::from(object.style) < spec.styles.len(),
            "Unsupported GR2 style"
        );
        let first = out.len();
        buildings::crowd(&mut Builder {
            object,
            bounds: spec.visual_bounds(object.style),
            out,
        });
        ensure!(
            out.len() - first <= crate::scenery_native::MAX_OBJECT_PRIMITIVES
                && out.len() <= crate::scenery_native::MAX_PRIMITIVES,
            "Scenery primitive budget exceeded"
        );
        // Earlier authored placements own conflicting seats. Keep whole people,
        // rather than leaving camera-dependent coplanar faces or partial bodies.
        let people = out.split_off(first);
        for person in people.as_chunks::<3>().0 {
            if seats.insert(owner, person) {
                out.extend_from_slice(person);
            }
        }
    }
    Ok(())
}

pub fn generate(object: &Object, out: &mut Vec<Primitive>) -> Result<bool> {
    let Some(spec) = get(object.kind) else {
        return Ok(false);
    };
    ensure!(
        (object.style as usize) < spec.styles.len(),
        "Unsupported GR2 style"
    );
    let paint = spec.styles[object.style as usize].paint.rgb();
    let black = Black.rgb();
    let trim = Grey.rgb();
    let mut b = Builder {
        object,
        bounds: spec.visual_bounds(object.style),
        out,
    };
    match spec.source {
        40 | 46 => crossings::small(&mut b, spec.source, object.style, paint),
        90..=92 | 94 | 100 | 101 => crossings::generate(&mut b, spec.source, object.style, paint),
        30..=34 | 36 | 37 | 104 => vegetation::generate(&mut b, spec.source, object.style, paint),
        15 | 51 | 93 => structures::generate(&mut b, spec.source, object.style, paint),
        70..=74 | 77 | 79 | 81..=83 => {
            buildings::generate(&mut b, spec.source, object.style, paint)
        }
        13 | 19..=23 | 50 => roadside::generate(&mut b, spec.source, object.style, paint),
        10 => {
            // Broad foot, narrow top: original RR concrete barrier silhouette.
            b.cuboid([0., 0., 0.], [1., 0.35, 1.], paint);
            b.cuboid([0.28, 0.35, 0.], [0.72, 1., 1.], paint);
            for (x, top) in [(0., 0.28), (1., 0.72)] {
                let (near, far) = if x == 0. { (0., 1.) } else { (1., 0.) };
                b.quad(
                    [x, 0.35, near],
                    [x, 0.35, far],
                    [top, 0.7, far],
                    [top, 0.7, near],
                    paint,
                );
            }
        }
        11 => {
            for z in 0..6 {
                let low = z as f32 / 6.;
                let high = (z + 1) as f32 / 6. - 0.018;
                if z == 0 {
                    // Recess only the portion hidden behind the wrapping band.
                    // The exposed upper/lower end keeps its original outline.
                    for (bottom, top, end) in
                        [(0., 0.3, low), (0.3, 0.65, 0.006), (0.65, 0.95, low)]
                    {
                        b.cuboid([0.04, bottom, end], [0.96, top, high], black);
                    }
                } else {
                    b.cuboid([0.04, 0., low], [0.96, 0.95, high], black);
                }
            }
            b.cuboid([0., 0.3, 0.], [1., 0.65, 1.], paint);
            b.cuboid([0.1, 0.94, 0.], [0.9, 1., 1.], black);
        }
        12 => {
            for z in [0.06, 0.48, 0.9] {
                b.cuboid([0.35, 0., z], [0.65, 0.92, z + 0.04], trim);
            }
            for (y, h, x) in [(0.4, 0.16, 0.), (0.56, 0.16, 0.2), (0.72, 0.28, 0.)] {
                b.cuboid([x, y, 0.], [1. - x, y + h, 1.], paint);
            }
        }
        18 => {
            b.cuboid([0.08, 0., 0.05], [0.92, 0.75, 0.95], paint);
            b.cuboid([0., 0.3, 0.], [1., 0.85, 1.], paint);
            b.cuboid([0.12, 0.7, 0.1], [0.88, 1., 0.9], 0x01648a48);
        }
        35 => {
            b.cuboid([0.38, 0., 0.4], [0.62, 1., 0.6], paint);
            b.cuboid([0., 0.42, 0.43], [0.48, 0.54, 0.57], paint);
            b.cuboid([0., 0.45, 0.43], [0.16, 0.8, 0.57], paint);
            b.cuboid([0.52, 0.3, 0.43], [1., 0.43, 0.57], paint);
            b.cuboid([0.84, 0.36, 0.43], [1., 0.65, 0.57], paint);
            b.cuboid([0.43, 0.2, 0.], [0.57, 0.32, 1.], paint);
            b.cuboid([0.43, 0.26, 0.], [0.57, 0.55, 0.14], paint);
            b.cuboid([0.43, 0.26, 0.86], [0.57, 0.48, 1.], paint);
        }
        44 => b.tyre([0., 1.], [0.5, 0.5], [0.5, 0.5], true, paint),
        47..=49 => {
            for i in 0..8 {
                let color = if i % 3 == 0 { 0x01777568 } else { paint };
                for [a, c, d] in round::rock_faces(i) {
                    b.tri(a, c, d, color);
                }
            }
        }
        80 => {
            // End trim owns the outer end planes; the cargo panels sit behind it.
            b.cuboid([0.02, 0.02, 0.003], [0.98, 0.98, 0.997], paint);
            for z in 0..18 {
                let z = (z as f32 / 18.).max(0.002);
                for x in [0., 0.98] {
                    b.cuboid([x, 0.04, z], [x + 0.02, 0.96, z + 0.022], paint);
                }
            }
            for y in [0., 0.96] {
                for x in [0., 0.96] {
                    b.cuboid([x, y, 0.], [x + 0.04, y + 0.04, 1.], trim);
                }
                for z in [0., 0.96] {
                    b.cuboid([0., y, z], [1., y + 0.04, z + 0.04], trim);
                }
            }
            for x in [0.03, 0.49, 0.93] {
                b.cuboid([x, 0.08, 0.001], [x + 0.025, 0.91, 0.012], trim);
            }
        }
        105 | 107 | 108 => vehicles::generate(&mut b, spec.source, paint),
        106 => {
            // Leave the end fittings in front of the body, including its underside.
            b.cuboid([0.09, 0.18, 0.003], [0.91, 1., 0.997], paint);
            let length = b.bounds.size()[2];
            let height = b.bounds.size()[1];
            // Like the tractor, the trailer front is local -Z. Put its axle
            // group at the far end of an authored same-heading combination.
            for z in [0.66, 0.75, 0.84] {
                for x in [[0., 0.16], [0.84, 1.]] {
                    b.tyre(
                        x,
                        [0.48 / height, z],
                        [0.48 / height, 0.48 / length],
                        false,
                        black,
                    );
                }
            }
            for z in [0., 0.98] {
                b.cuboid(
                    [0.1, 0.18 - 0.002 / height, z],
                    [0.9, 0.23, z + 0.02],
                    black,
                );
                for x in [0.17, 0.7] {
                    b.cuboid(
                        [x, 0.28, z],
                        [x + 0.13, 0.34, z + 0.02],
                        if z == 0. { White.rgb() } else { Red.rgb() },
                    );
                }
            }
        }
        _ => unreachable!(),
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn tyre_band_clearance_preserves_the_exposed_end_and_trailer_body_height() {
        let build = |source: u8| {
            let mut result = Vec::new();
            generate(
                &Object {
                    kind: 128 + source,
                    style: 0,
                    position: [0.; 3],
                    axis: [0., 0., 1.],
                },
                &mut result,
            )
            .unwrap();
            result
        };
        let spec = source(11).unwrap().visual_bounds(0);
        let tyre = build(11);
        let blocks: Vec<_> = tyre
            .iter()
            .filter(|p| {
                p.shape == "box" && (p.points[1][0].abs() - spec.size()[0] * 0.46).abs() < 1e-5
            })
            .collect();
        let covers = |p: &&Primitive, point: V3| {
            (0..3).all(|i| (point[i] - p.points[0][i]).abs() <= p.points[i + 1][i].abs() + 1e-6)
        };
        for fraction in [0.1, 0.8] {
            let point = [
                spec.center()[0],
                spec.min[1] + fraction * spec.size()[1],
                spec.min[2],
            ];
            assert!(
                blocks.iter().any(|p| covers(p, point)),
                "Exposed tyre end was shortened"
            );
        }
        let covered = [
            spec.center()[0],
            spec.min[1] + 0.5 * spec.size()[1],
            spec.min[2],
        ];
        assert!(
            !blocks.iter().any(|p| covers(p, covered)),
            "Tyre cap competes with wrapping band"
        );
        let trailer = build(106);
        let bounds = source(106).unwrap().visual_bounds(0);
        let body = trailer
            .iter()
            .find(|p| p.color == source(106).unwrap().styles[0].paint.rgb())
            .unwrap();
        assert!(
            (body.points[0][1] - body.points[2][1] - (bounds.min[1] + 0.18 * bounds.size()[1]))
                .abs()
                < 1e-5
        );
    }

    #[test]
    fn indexed_source_lookup_preserves_every_byte_identifier() {
        for kind in 0..=u8::MAX {
            let expected = SPECS.iter().find(|s| s.source == kind);
            assert_eq!(
                source(kind).map(|s| (s.source, s.name)),
                expected.map(|s| (s.source, s.name))
            );
            let expected = kind
                .checked_sub(128)
                .and_then(|source| SPECS.iter().find(|s| s.source == source));
            assert_eq!(
                get(kind).map(|s| (s.source, s.name)),
                expected.map(|s| (s.source, s.name))
            );
        }
    }
    #[test]
    fn all_styles_keep_measured_envelopes_and_round_trip_losslessly() {
        for spec in SPECS {
            let mut previous: Option<Vec<Primitive>> = None;
            for style in 0..spec.styles.len() as u8 {
                let bounds = spec.visual_bounds(style);
                let mut result = Vec::new();
                generate(
                    &Object {
                        kind: spec.kind(),
                        style,
                        position: [0.; 3],
                        axis: [0., 0., 1.],
                    },
                    &mut result,
                )
                .unwrap();
                assert!(result.len() <= crate::scenery_native::MAX_OBJECT_PRIMITIVES);
                let mut low = [f32::INFINITY; 3];
                let mut high = [f32::NEG_INFINITY; 3];
                for p in &result {
                    let points = if p.shape == "box" {
                        let mut corners = Vec::new();
                        for a in [-1., 1.] {
                            for b in [-1., 1.] {
                                for c in [-1., 1.] {
                                    corners.push(std::array::from_fn(|i| {
                                        p.points[0][i]
                                            + a * p.points[1][i]
                                            + b * p.points[2][i]
                                            + c * p.points[3][i]
                                    }));
                                }
                            }
                        }
                        corners
                    } else {
                        p.points.clone()
                    };
                    for q in points {
                        for i in 0..3 {
                            low[i] = low[i].min(q[i]);
                            high[i] = high[i].max(q[i]);
                        }
                    }
                }
                for i in 0..3 {
                    if matches!(spec.source, 74 | 82) {
                        // Flush house roofs intentionally occupy less than the
                        // original overhanging envelope, without moving the pivot.
                        assert!(low[i] >= bounds.min[i] - 1e-4);
                        assert!(high[i] <= bounds.max[i] + 1e-4);
                        continue;
                    }
                    assert!(
                        (low[i] - bounds.min[i]).abs() < 1e-4,
                        "{} min {i}: {}",
                        spec.name,
                        low[i]
                    );
                    assert!(
                        (high[i] - bounds.max[i]).abs() < 1e-4,
                        "{} max {i}: {}",
                        spec.name,
                        high[i]
                    );
                }
                let bytes = crate::scenery_native::codec::encode(&result).unwrap();
                assert_eq!(
                    result,
                    crate::scenery_native::codec::decode(&bytes).unwrap()
                );
                if let Some(previous) = &previous {
                    if matches!(spec.source,10..=13|18..=20|23|35|44|47..=50|80|105..=108)
                        || matches!(spec.source, 21 | 22) && style > 1
                    {
                        assert_eq!(
                            result.iter().map(|p| &p.points).collect::<Vec<_>>(),
                            previous.iter().map(|p| &p.points).collect::<Vec<_>>()
                        );
                    }
                    assert_ne!(result, *previous, "Style must change paint");
                }
                previous = Some(result);
            }
        }
    }
    #[test]
    fn family_colour_orders_and_rotation_are_explicit() {
        assert_eq!(source(10).unwrap().styles[1].paint, Red);
        assert_eq!(source(80).unwrap().styles[1].paint, Green);
        assert_eq!(source(44).unwrap().styles[1].paint, Black);
        assert_eq!(source(105).unwrap().styles[1].paint, Red);
        let p = [0.8, 2., -3.];
        let origin = [100., 5., 90.];
        for angle in [0f32, 0.7, 1.57, std::f32::consts::PI] {
            let axis = [angle.sin(), 0., angle.cos()];
            let restored = local(point(p, origin, axis), origin, axis);
            for i in 0..3 {
                assert!((restored[i] - p[i]).abs() < 1e-5);
            }
        }
    }

    #[test]
    fn rock_facets_face_outward_for_correct_lighting() {
        use crate::physics::math::{cross, sub, xyz};
        for kind in [175, 176, 177] {
            let spec = get(kind).unwrap();
            let center = spec.styles[0].visual.center();
            let mut primitives = Vec::new();
            generate(
                &Object {
                    kind,
                    style: 0,
                    position: [0.; 3],
                    axis: [0., 0., 1.],
                },
                &mut primitives,
            )
            .unwrap();
            for face in primitives {
                let [a, b, c] = face.points.as_slice() else {
                    panic!("Rock triangle");
                };
                let normal = cross(sub(*b, *a), sub(*c, *a));
                let middle = std::array::from_fn(|i| (a[i] + b[i] + c[i]) / 3.);
                assert!(xyz(normal, sub(middle, center)) > 0.);
            }
        }
    }
}
