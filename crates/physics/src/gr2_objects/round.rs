//! Local solid surfaces for the round scenery. Keep the faceted outlines,
//! including the smaller wall beneath the roof and the irregular rock slopes.
use super::{Bounds, V3, source};
use std::sync::OnceLock;

pub(super) const SIDES: usize = 24;
pub(super) const WALL: f32 = 0.46;
pub(super) const EAVES: f32 = 0.94;

pub(super) fn rock_faces(i: usize) -> [[V3; 3]; 6] {
    let ring = |i: usize, y: f32, scale: f32| {
        let a = i as f32 * std::f32::consts::FRAC_PI_4;
        [0.5 + a.cos() * 0.5 * scale, y, 0.5 + a.sin() * 0.5 * scale]
    };
    let section = |i| {
        [
            ring(i, 0., 0.7),
            ring(i, 0.36 + (i % 3) as f32 * 0.045, 1.),
            ring(i, 0.78 + (i % 3) as f32 * 0.05, 0.48),
        ]
    };
    let [a, b, c] = section(i);
    let [d, e, f] = section((i + 1) % 8);
    [
        [a, b, e],
        [a, e, d],
        [b, c, f],
        [b, f, e],
        [c, [0.44, 1., 0.56], f],
        [a, d, [0.5, 0., 0.5]],
    ]
}

pub struct Solid {
    pub bounds: Bounds,
    pub faces: Vec<[V3; 3]>,
    /// Counterclockwise in (x, z) for outward AI clearance normals.
    pub footprint: Vec<V3>,
}

fn make(kind: u8, style: u8) -> Solid {
    let bounds = source(kind).unwrap().visual_bounds(style);
    let size = bounds.size();
    let fit = |p: V3| std::array::from_fn(|i| bounds.min[i] + p[i] * size[i]);
    if matches!(kind, 47..=49) {
        return Solid {
            bounds,
            faces: (0..8).flat_map(rock_faces).map(|f| f.map(fit)).collect(),
            footprint: (0..8).map(|i| fit(rock_faces(i)[0][1])).collect(),
        };
    }
    let (axis, sides) = match kind {
        79 | 81 => (1, SIDES),
        21 => (1, 12),
        22 => (2, 12),
        104 => (2, 8),
        _ => unreachable!(),
    };
    let mut profile = vec![(bounds.min[axis], 0.5), (bounds.max[axis], 0.5)];
    if matches!(kind, 79 | 81) {
        let eaves = bounds.max[1] * EAVES;
        profile[0].1 = WALL;
        profile.splice(1..1, [(eaves, WALL), (eaves, 0.5)]);
    }
    let ring = |i: usize, (h, r): (f32, f32)| {
        let a = (i % sides) as f32 * std::f32::consts::TAU / sides as f32;
        let mut p = [0.5; 3];
        p[(axis + 1) % 3] += r * a.cos();
        p[(axis + 2) % 3] += r * a.sin();
        let mut p = fit(p);
        p[axis] = h;
        p
    };
    let mut faces = Vec::new();
    for i in 0..sides {
        for pair in profile.windows(2) {
            let [a, b] = [i, i + 1].map(|j| ring(j, pair[0]));
            let [c, d] = [i, i + 1].map(|j| ring(j, pair[1]));
            faces.extend([[a, b, d], [a, d, c]]);
        }
        let bottom = profile[0];
        let top = *profile.last().unwrap();
        faces.push([
            ring(i + 1, bottom),
            ring(i, bottom),
            ring(i, (bottom.0, 0.)),
        ]);
        faces.push([ring(i, top), ring(i + 1, top), ring(i, (top.0, 0.))]);
    }
    let footprint = if axis == 1 {
        (0..sides).rev().map(|i| ring(i, profile[0])).collect()
    } else {
        [[0., 0., 0.], [1., 0., 0.], [1., 0., 1.], [0., 0., 1.]]
            .map(fit)
            .to_vec()
    };
    Solid {
        bounds,
        faces,
        footprint,
    }
}

pub fn solid(kind: u8, style: u8) -> Option<&'static Solid> {
    if !matches!(kind, 21 | 22 | 47..=49 | 79 | 81) && (kind, style) != (104, 0) {
        return None;
    }
    static SOLIDS: OnceLock<Vec<((u8, u8), Solid)>> = OnceLock::new();
    SOLIDS
        .get_or_init(|| {
            [21, 22, 47, 48, 49, 79, 81, 104]
                .into_iter()
                .flat_map(|k| {
                    (0..source(k).unwrap().styles.len() as u8)
                        .filter(move |&s| k != 104 || s == 0)
                        .map(move |s| ((k, s), make(k, s)))
                })
                .collect()
        })
        .iter()
        .find(|(key, _)| *key == (kind, style))
        .map(|(_, s)| s)
}
