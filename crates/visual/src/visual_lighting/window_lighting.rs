//! Short, render-only terrain spill from exposed building window faces.
use super::{Scene, Shape, triangles};
use bevy::prelude::*;

const REACH: f32 = 7.;

/// The same material roles drive visible window glow and cached ground spill.
pub fn channel(primitive: &super::Primitive) -> Option<usize> {
    match (primitive.kind, primitive.color) {
        (11 | 12, 184) | (201 | 209, 0x01425f70) | (202 | 210, 0x0137464d) => Some(1),
        (13 | 27 | 28, 184) | (198..=200 | 207, 0x0137464d | 0x017895a5) => Some(2),
        _ => None,
    }
}

pub struct Window {
    pub center: Vec3,
    pub forward: Vec2,
    half_width: f32,
    /// Packed terrain-light channel: warm houses/booths or cool office bands.
    pub channel: usize,
}

pub fn windows(asset: Scene<'_>) -> Vec<Window> {
    let mut windows = Vec::new();
    let mut id = 0;
    while id < asset.primitives.len() {
        let primitive = &asset.primitives[id];
        let current = id;
        id += 1;
        let Some(channel) = channel(primitive) else {
            continue;
        };
        let mut faces = triangles(primitive);
        let mut mask = asset.face_masks.get(current).copied().unwrap_or(u16::MAX);
        if matches!(primitive.shape, Shape::Triangle) {
            // Round booths use paired triangles rather than thin boxes. Keep
            // each complete pane together so its spill has one centre/width.
            if let Some(next) = asset.primitives.get(id)
                && matches!(next.shape, Shape::Triangle)
                && next.kind == primitive.kind
                && next.color == primitive.color
                && primitive.points[0] == next.points[0]
                && primitive.points[2] == next.points[1]
            {
                faces.extend(triangles(next));
                mask =
                    (mask & 1) | ((asset.face_masks.get(id).copied().unwrap_or(u16::MAX) & 1) << 1);
                id += 1;
            }
        }
        for (face, pair) in faces.chunks(2).enumerate() {
            if mask & (3 << (face * 2)) == 0 {
                continue;
            }
            let normal = (pair[0][1] - pair[0][0])
                .cross(pair[0][2] - pair[0][0])
                .normalize_or_zero();
            if normal.y.abs() > 0.3 || normal.xz().length_squared() < 0.5 {
                continue;
            }
            // Both triangles have equal area, so this is the quad centre even
            // when triangles() reverses their winding for a reflected basis.
            let center = pair.iter().flatten().copied().sum::<Vec3>() / (pair.len() * 3) as f32;
            let forward = normal.xz().normalize();
            let half_width = pair
                .iter()
                .flatten()
                .map(|p| (p.xz() - center.xz()).dot(forward.perp()).abs())
                .fold(0_f32, f32::max);
            // Thin pane edges are not additional illuminated facades.
            if primitive.kind >= 128 && half_width < 0.03 {
                continue;
            }
            windows.push(Window {
                center,
                forward,
                half_width,
                channel,
            });
        }
    }
    windows
}

impl Window {
    pub fn bounds(&self) -> (Vec2, Vec2) {
        let extent = self.forward.abs() * REACH
            + self.forward.perp().abs() * (self.half_width + 1. + REACH * 0.4);
        (self.center.xz() - extent, self.center.xz() + extent)
    }

    pub fn weight(&self, point: Vec2, height: f32) -> f32 {
        let delta = point - self.center.xz();
        let distance = delta.dot(self.forward);
        let rise = self.center.y - height;
        if distance < -0.25 || rise <= 0. {
            return 0.;
        }
        let lateral = delta.dot(self.forward.perp()).abs();
        let width = self.half_width + 1. + distance.max(0.) * 0.4;
        let smooth = super::ground_lighting::smooth;
        smooth(-0.25, 0.75, distance)
            * (1. - smooth(0., REACH, distance))
            * (1. - smooth(self.half_width * 0.5, width, lateral))
            / (1. + rise * rise / 16.)
    }
}
