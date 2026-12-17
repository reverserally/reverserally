//! Conservative load-time removal of closed-solid surfaces only.
//! Source placements stay available for lights, ground shadows and physics.
use super::{Primitive, closed_solid, luminous, triangles};
use bevy::{
    math::{DMat3, DVec3},
    prelude::*,
};
use std::collections::{HashMap, HashSet};

#[derive(Default, serde::Serialize)]
pub(super) struct Stats {
    solid_triangles_before: usize,
    duplicate_triangles: usize,
    buried_triangles: usize,
    solid_triangles_after: usize,
}

pub(super) struct Plan {
    pub masks: Vec<u16>,
    pub stats: Stats,
}

struct Volume {
    id: usize,
    center: DVec3,
    inverse: DMat3,
    low: DVec3,
    high: DVec3,
}

fn vector(p: Vec3) -> DVec3 {
    DVec3::new(p.x as f64, p.y as f64, p.z as f64)
}
fn cell(p: DVec3) -> (i32, i32, i32) {
    let p = (p / 4.).floor();
    (p.x as i32, p.y as i32, p.z as i32)
}

impl Volume {
    fn new(id: usize, p: &Primitive) -> Self {
        let center = vector(p.points[0].into());
        let axes: [DVec3; 3] = std::array::from_fn(|i| vector(p.points[i + 1].into()));
        let extent = axes.iter().map(|a| a.abs()).sum::<DVec3>();
        Self {
            id,
            center,
            inverse: DMat3::from_cols(axes[0], axes[1], axes[2]).inverse(),
            low: center - extent,
            high: center + extent,
        }
    }
    fn contains(&self, p: DVec3) -> bool {
        (self.inverse * (p - self.center))
            .abs()
            .cmple(DVec3::ONE)
            .all()
    }
    fn covers(&self, face: [Vec3; 3]) -> bool {
        let face = face.map(vector);
        let normal = (face[1] - face[0])
            .cross(face[2] - face[0])
            .normalize_or_zero();
        if normal == DVec3::ZERO {
            return false;
        }
        let distance = face
            .iter()
            .map(|p| p.abs().max_element())
            .fold(1_f64, f64::max)
            * 1e-7;
        // Convex containment of every vertex proves containment of the triangle.
        // Check an outward offset as well: coincident exterior faces are not
        // interior, and nearly touching objects must not lose visible surfaces.
        face.iter()
            .all(|&p| self.contains(p) && self.contains(p + normal * distance))
    }
}

pub(super) fn reduce(source: &[Primitive]) -> Plan {
    let volumes: Vec<_> = source
        .iter()
        .enumerate()
        .filter(|(_, p)| closed_solid(p))
        .map(|(i, p)| Volume::new(i, p))
        .collect();
    let mut cells: HashMap<(i32, i32, i32), Vec<usize>> = HashMap::new();
    let mut large = Vec::new();
    for (i, v) in volumes.iter().enumerate() {
        let (lx, ly, lz) = cell(v.low);
        let (hx, hy, hz) = cell(v.high);
        let count = (i64::from(hx) - i64::from(lx) + 1) as u64
            * (i64::from(hy) - i64::from(ly) + 1) as u64
            * (i64::from(hz) - i64::from(lz) + 1) as u64;
        if count > 512 {
            large.push(i);
            continue;
        }
        for x in lx..=hx {
            for y in ly..=hy {
                for z in lz..=hz {
                    cells.entry((x, y, z)).or_default().push(i);
                }
            }
        }
    }
    let mut plan = Plan {
        masks: vec![u16::MAX; source.len()],
        stats: Stats::default(),
    };
    let mut seen = HashSet::new();
    for v in &volumes {
        let p = &source[v.id];
        for (face_id, face) in triangles(p).into_iter().enumerate() {
            plan.stats.solid_triangles_before += 1;
            let center = face.iter().copied().map(vector).sum::<DVec3>() / 3.;
            let buried = cells
                .get(&cell(center))
                .into_iter()
                .flatten()
                .chain(large.iter())
                .any(|&id| volumes[id].id != v.id && volumes[id].covers(face));
            if buried {
                plan.masks[v.id] &= !(1 << face_id);
                plan.stats.buried_triangles += 1;
                continue;
            }
            let mut points = face.map(|p| p.to_array().map(f32::to_bits));
            let winding =
                (points[0] > points[1]) ^ (points[0] > points[2]) ^ (points[1] > points[2]);
            points.sort_unstable();
            let emission = if !luminous(p) {
                0
            } else {
                match p.kind {
                    8 => 1,
                    11 | 12 => 2,
                    _ => 3,
                }
            };
            if !seen.insert((p.color, emission, points, winding)) {
                plan.masks[v.id] &= !(1 << face_id);
                plan.stats.duplicate_triangles += 1;
            } else {
                plan.stats.solid_triangles_after += 1;
            }
        }
    }
    plan
}

#[cfg(test)]
mod tests {
    use super::*;
    fn cube(center: [f32; 3], size: f32) -> Primitive {
        Primitive {
            kind: 1,
            color: 144,
            shape: super::super::Shape::Box,
            points: vec![center, [size, 0., 0.], [0., size, 0.], [0., 0., size]],
        }
    }
    fn count(mask: u16) -> u32 {
        (mask & 0xfff).count_ones()
    }

    #[test]
    fn enclosed_and_shared_faces_are_removed_but_gaps_remain() {
        let plan = reduce(&[cube([0.; 3], 2.), cube([0.; 3], 1.)]);
        assert_eq!((count(plan.masks[0]), count(plan.masks[1])), (12, 0));
        let plan = reduce(&[cube([0.; 3], 1.), cube([2., 0., 0.], 1.)]);
        assert_eq!(plan.stats.buried_triangles, 4);
        assert_eq!(plan.stats.solid_triangles_after, 20);
        let plan = reduce(&[cube([0.; 3], 1.), cube([2.001, 0., 0.], 1.)]);
        assert_eq!(plan.stats.solid_triangles_after, 24);
    }
}
