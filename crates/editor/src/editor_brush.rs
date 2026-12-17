use super::{Preview, picking};
use bevy::prelude::Vec3;
use bevy_egui::egui::{self, Color32, Pos2, Rect, Stroke};

impl Preview {
    pub(super) fn brush_sample(&mut self, rect: Rect, pos: Pos2) {
        self.brush_hover = rect
            .contains(pos)
            .then(|| self.picking.ground(self.ray(rect, pos)))
            .flatten()
            .map(|p| [p.x, -p.z]);
        if let Some(points) = &mut self.stroke
            && points.len() < 100_000
            && points.last() != Some(&self.brush_hover)
        {
            points.push(self.brush_hover);
        }
    }
    pub(super) fn brush_overlay(&self, ui: &egui::Ui, rect: Rect) {
        if !self.brush_tool || !self.ready {
            return;
        }
        let Some(document) = &self.overlay_document else {
            return;
        };
        let painter = ui.painter().with_clip_rect(rect);
        let project = |p: [f32; 2]| {
            picking::project(
                self.transform(),
                rect,
                self.size.x as f32 / self.size.y as f32,
                self.fov,
                Vec3::new(p[0], picking::terrain_height(document, p) + 0.25, -p[1]),
            )
        };
        if let Some(center) = self.brush_hover {
            for i in 0..64 {
                let point = |step| {
                    let angle = step as f32 / 64. * std::f32::consts::TAU;
                    [
                        center[0] + angle.cos() * self.brush_radius,
                        center[1] + angle.sin() * self.brush_radius,
                    ]
                };
                if let (Some(a), Some(b)) = (project(point(i)), project(point(i + 1))) {
                    painter.line_segment([a, b], Stroke::new(2., Color32::YELLOW));
                }
            }
        }
        if let Some(points) = &self.stroke {
            let mut previous = None;
            for point in points {
                let next = point.and_then(project);
                if let (Some(a), Some(b)) = (previous, next) {
                    painter.line_segment([a, b], Stroke::new(3., Color32::from_rgb(255, 190, 70)));
                }
                previous = next;
            }
        }
    }
}
