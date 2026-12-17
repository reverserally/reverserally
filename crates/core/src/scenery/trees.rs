//! Foliage variants derived from decoded visual recipes, never physical objects.
use super::{Primitive, Shape};
use bevy::prelude::*;
use std::collections::HashSet;

// Position/kind identity, independent of traversal order, camera, time and world RNG.
struct Random(u32);
impl Random {
    fn tree(trunk: &Primitive) -> Self {
        let mut seed = 0x811c9dc5_u32 ^ u32::from(trunk.kind);
        for value in trunk.points[0] {
            seed = (seed ^ value.to_bits()).wrapping_mul(0x01000193);
        }
        Self(seed)
    }
    fn unit(&mut self) -> f32 {
        self.0 = self.0.wrapping_add(0x9e3779b9);
        let mut value = self.0;
        value = (value ^ (value >> 16)).wrapping_mul(0x21f0aaad);
        value = (value ^ (value >> 15)).wrapping_mul(0x735a2d97);
        ((value ^ (value >> 15)) >> 8) as f32 / 16777216.
    }
    fn range(&mut self, low: f32, high: f32) -> f32 {
        low + (high - low) * self.unit()
    }
}

fn trunk(p: &Primitive) -> bool {
    matches!(p.kind, 4 | 5 | 19 | 20) && matches!(p.shape, Shape::Box)
}

pub(super) fn apply(primitives: &mut Vec<Primitive>) {
    let source = std::mem::take(primitives);
    let mut iter = source.into_iter().peekable();
    while let Some(p) = iter.next() {
        if !trunk(&p) {
            primitives.push(p);
            continue;
        }
        // Tree recipes start with one trunk box followed by their leaf triangles.
        let mut leaves = Vec::new();
        while iter
            .peek()
            .is_some_and(|leaf| leaf.kind == p.kind && matches!(leaf.shape, Shape::Triangle))
        {
            leaves.push(iter.next().unwrap());
        }
        let mut rng = Random::tree(&p);
        let pivot = Vec3::from(p.points[0]);
        let kind = p.kind;
        primitives.push(p);
        if leaves.is_empty() {
            continue;
        }
        let yaw = Quat::from_rotation_y(rng.range(0., std::f32::consts::TAU));
        let scale = Vec3::new(
            rng.range(0.88, 1.14),
            rng.range(0.92, 1.06),
            rng.range(0.88, 1.14),
        );
        let mut palm_faces = HashSet::new();
        for (index, mut leaf) in leaves.into_iter().enumerate() {
            // Broadleaves have exact reverse-winding pairs. The material is
            // already double sided; keep a single card.
            if kind == 5 && index % 2 == 1 {
                continue;
            }
            // Palms emit four front faces followed by their reverse windings.
            // Identify pairs before per-face jitter separates their coordinates.
            let keep = kind != 4 || {
                let mut points: [[u32; 3]; 3] =
                    std::array::from_fn(|i| leaf.points[i].map(f32::to_bits));
                points.sort_unstable();
                palm_faces.insert((leaf.color, points))
            };
            let center = leaf.points.iter().copied().map(Vec3::from).sum::<Vec3>() / 3.;
            let offset = Vec3::new(
                rng.range(-0.35, 0.35),
                rng.range(-0.2, 0.2),
                rng.range(-0.35, 0.35),
            );
            let spread = rng.range(1.05, 1.3);
            // Consume the same draws even for a discarded back face, preserving
            // the existing variation of every retained palm face.
            if !keep {
                continue;
            }
            for point in &mut leaf.points {
                let local = center - pivot + (Vec3::from(*point) - center) * spread + offset;
                *point = (pivot + yaw * (local * scale)).to_array();
            }
            primitives.push(leaf);
        }
    }
}
