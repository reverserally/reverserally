//! Shared scenery illumination for racing, galleries and authoring previews.
use bevy::prelude::*;
use serde::Deserialize;
pub mod fixtures;
pub mod ground_lighting;
pub mod stand_lighting;
pub mod static_lighting;
pub mod window_lighting;

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Shape {
    Triangle,
    Box,
}

#[derive(Clone, Deserialize)]
pub struct Primitive {
    pub kind: u8,
    pub shape: Shape,
    // Native surface code: 0..47 select shade ramps, 48..255 are palette colors.
    pub color: u32,
    pub points: Vec<[f32; 3]>,
}

#[derive(Clone, Copy)]
pub struct Scene<'a> {
    pub primitives: &'a [Primitive],
    pub face_masks: &'a [u16],
}
impl From<crate::scenery_native::Primitive> for Primitive {
    fn from(p: crate::scenery_native::Primitive) -> Self {
        Self {
            kind: p.kind,
            shape: if p.shape == "box" {
                Shape::Box
            } else {
                Shape::Triangle
            },
            color: p.color,
            points: p.points,
        }
    }
}
fn triangles(p: &Primitive) -> Vec<[Vec3; 3]> {
    crate::visual_mesh::scenery_triangles(p)
}
pub fn closed_solid(p: &Primitive) -> bool {
    if !matches!(p.shape, Shape::Box) {
        return false;
    }
    let [_, a, b, c] = p.points[..] else {
        return false;
    };
    let axes = Mat3::from_cols(a.into(), b.into(), c.into());
    let scale = Vec3::from(a).length() * Vec3::from(b).length() * Vec3::from(c).length();
    scale.is_finite() && scale > 0. && axes.determinant().abs() > scale * 1e-6
}
pub fn luminous(primitive: &Primitive) -> bool {
    (primitive.kind == 8 && primitive.color == 176) || window_lighting::channel(primitive).is_some()
}

pub fn emission(kind: u8) -> LinearRgba {
    match kind {
        8 => LinearRgba::rgb(4500., 3800., 2500.),
        11 | 12 | 201 | 202 | 209 | 210 => LinearRgba::rgb(3500., 2400., 1100.),
        _ => LinearRgba::rgb(1800., 2300., 3000.),
    }
}
