//! Cached local top-down footprints of the same procedural parts used in 3D.
use bevy_egui::egui::{self, Color32, Pos2, Stroke, Vec2};
use reverserally_editor_core::track_editor::{Objects, Record};
use std::collections::HashMap;

#[derive(Default)]
pub struct Outlines(HashMap<(u8, u8), Vec<Vec<[f32; 2]>>>, Objects);

fn hull(mut points: Vec<[f32; 2]>) -> Vec<[f32; 2]> {
    points.sort_by(|a, b| a[0].total_cmp(&b[0]).then(a[1].total_cmp(&b[1])));
    points.dedup();
    if points.len() < 3 {
        return points;
    }
    let cross = |a: [f32; 2], b: [f32; 2], c: [f32; 2]| {
        (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
    };
    let mut result = Vec::new();
    for p in &points {
        while result.len() >= 2
            && cross(result[result.len() - 2], result[result.len() - 1], *p) <= 0.
        {
            result.pop();
        }
        result.push(*p);
    }
    let lower = result.len();
    for p in points.iter().rev().skip(1) {
        while result.len() > lower
            && cross(result[result.len() - 2], result[result.len() - 1], *p) <= 0.
        {
            result.pop();
        }
        result.push(*p);
    }
    result.pop();
    result
}

impl Outlines {
    pub fn set_mode(&mut self, objects: Objects) {
        if self.1 != objects {
            self.0.clear();
            self.1 = objects;
        }
    }
    /// Use the same local footprint as drawing, including the object's heading.
    pub fn contains(&mut self, record: &Record, point: [f32; 2], tolerance: f32) -> bool {
        let parts = self
            .0
            .entry((record.kind, record.style))
            .or_insert_with(|| footprint_with_mode(record.kind, record.style, self.1));
        let (sin, cos) = record.values[2].to_radians().sin_cos();
        let x = point[0] - record.values[0];
        let z = point[1] - record.values[1];
        let point = Vec2::new(x * cos - z * sin, x * sin + z * cos);
        parts.iter().any(|part| {
            let mut inside = part.len() >= 3;
            let mut near = false;
            for i in 0..part.len() {
                let a = Vec2::from(part[i]);
                let b = Vec2::from(part[(i + 1) % part.len()]);
                let edge = b - a;
                inside &= edge.x * (point.y - a.y) - edge.y * (point.x - a.x) >= -1e-5;
                let t = ((point - a).dot(edge) / edge.length_sq().max(1e-8)).clamp(0., 1.);
                near |= (point - (a + edge * t)).length() <= tolerance;
            }
            inside || near
        })
    }

    pub fn draw(
        &mut self,
        painter: &egui::Painter,
        record: &Record,
        center: Pos2,
        scale: f32,
        selected: bool,
    ) {
        let parts = self
            .0
            .entry((record.kind, record.style))
            .or_insert_with(|| footprint_with_mode(record.kind, record.style, self.1));
        let (sin, cos) = record.values[2].to_radians().sin_cos();
        let color = if selected {
            Color32::YELLOW
        } else if self.1 == Objects::Gr1 {
            Color32::from_rgb(225, 230, 239)
        } else if matches!(record.kind, 17 | 18 | 30..=37) {
            Color32::from_rgb(200, 236, 156)
        } else if record.kind == 77 {
            Color32::from_rgb(90, 170, 255)
        } else if record.kind == 11 {
            Color32::from_rgb(245, 70, 65)
        } else {
            Color32::from_rgb(225, 230, 239)
        };
        for part in parts {
            let points: Vec<_> = part
                .iter()
                .map(|p| {
                    center
                        + super::screen_vector(Vec2::new(
                            p[0] * cos + p[1] * sin,
                            -p[0] * sin + p[1] * cos,
                        )) * scale
                })
                .collect();
            // Dark underlay keeps the footprint legible over both pale and dark surfaces.
            painter.add(egui::Shape::closed_line(
                points.clone(),
                Stroke::new(3., Color32::from_black_alpha(130)),
            ));
            painter.add(egui::Shape::closed_line(points, Stroke::new(1.5, color)));
        }
    }
}
#[cfg(test)]
fn footprint(kind: u8, style: u8) -> Vec<Vec<[f32; 2]>> {
    footprint_with_mode(kind, style, Objects::Gr2)
}
fn footprint_with_mode(kind: u8, style: u8, objects: Objects) -> Vec<Vec<[f32; 2]>> {
    let mut all = Vec::new();
    let mut parts = Vec::new();
    for primitive in
        reverserally_editor_core::track_editor::preview::catalogue(objects, kind, style)
            .unwrap_or_default()
    {
        let points: Vec<_> = reverserally_visual::visual_mesh::triangles(
            &primitive.points,
            primitive.shape == "box",
        )
        .into_iter()
        .flatten()
        .map(|p| [p.x - 100., p.z - 100.])
        .collect();
        all.extend_from_slice(&points);
        if primitive.shape == "box" {
            parts.push(hull(points));
        }
    }
    parts.push(hull(all));
    parts.retain(|p| p.len() >= 2);
    parts
}

#[cfg(test)]
mod tests {
    #[test]
    fn picking_uses_the_rotated_footprint_not_just_the_origin() {
        let mut outlines = super::Outlines::default();
        let parts = super::footprint(77, 0);
        let edge = parts
            .last()
            .unwrap()
            .iter()
            .max_by(|a, b| (a[0] * a[0] + a[1] * a[1]).total_cmp(&(b[0] * b[0] + b[1] * b[1])))
            .unwrap();
        for heading in [0_f32, 27.9, 90., 180.] {
            let record = reverserally_editor_core::track_editor::Record {
                kind: 77,
                style: 0,
                values: vec![70., 70., heading],
            };
            let (sin, cos) = heading.to_radians().sin_cos();
            let point = [
                70. + edge[0] * cos + edge[1] * sin,
                70. - edge[0] * sin + edge[1] * cos,
            ];
            assert!((point[0] - 70.).hypot(point[1] - 70.) > 5.);
            assert!(outlines.contains(&record, point, 0.01));
            assert!(!outlines.contains(&record, [130., 130.], 0.01));
        }
    }
}
