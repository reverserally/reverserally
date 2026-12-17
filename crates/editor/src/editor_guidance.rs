//! Authoring overlays stay separate from cached terrain/scenery geometry.
use super::{Action, Layer, Preview, picking};
use bevy::prelude::Vec3;
use bevy_egui::egui::{self, Color32, Pos2, Rect, Stroke};

const LAYERS: [(Layer, &str, Color32); 4] = [
    (Layer::Racing, "AI line", Color32::YELLOW),
    (
        Layer::PitRoute,
        "AI pit line",
        Color32::from_rgb(179, 151, 247),
    ),
    (
        Layer::Checkpoints,
        "Checkpoints",
        Color32::from_rgb(239, 138, 177),
    ),
    (Layer::Starts, "Starting grid", Color32::WHITE),
];
impl Preview {
    fn gr1(&self) -> bool {
        self.overlay_document
            .as_ref()
            .is_some_and(|document| document.is_gr1())
    }
    /// Guidance layers of the open document; GR1 adds its limiter gates.
    fn guidance_layers(&self) -> impl Iterator<Item = (Layer, &'static str, Color32)> {
        let limiters = (
            Layer::Limiters,
            "Pit limiters",
            Color32::from_rgb(255, 155, 85),
        );
        LAYERS.into_iter().chain(self.gr1().then_some(limiters))
    }
    fn layer_visible(&self, layer: Layer) -> bool {
        match layer {
            Layer::Objects => self.visible_layers[0],
            Layer::Starts => self.visible_layers[1],
            Layer::Checkpoints => self.visible_layers[2],
            Layer::Racing => self.visible_layers[3],
            Layer::PitRoute => self.visible_layers[4],
            Layer::Limiters => self.show_limiters,
        }
    }
    pub(super) fn guidance_tools(&mut self, ui: &mut egui::Ui) {
        if ui
            .selectable_label(self.guidance.is_some(), "AI lines / checkpoints")
            .clicked()
        {
            self.cancel_move();
            self.guidance = Some(Layer::Racing);
            self.limiter_tool = false;
            self.brush_tool = false;
            self.move_tool = false;
            self.place_tool = false;
            self.show_guidance = true;
        }
    }
    pub fn guidance_options(&mut self, ui: &mut egui::Ui) {
        if let Some(mut layer) = self.guidance {
            if layer == Layer::Limiters && !self.gr1() {
                layer = Layer::Racing;
            }
            for (value, label, _) in self.guidance_layers().collect::<Vec<_>>() {
                ui.radio_value(&mut layer, value, label);
            }
            if self.guidance != Some(layer) {
                self.cancel_move();
                self.guidance = Some(layer);
            }
            if ui
                .checkbox(&mut self.append_guidance, "Append on terrain click")
                .changed()
            {
                self.cancel_move();
            }
        }
    }
    fn guide_project(&self, rect: Rect, position: [f32; 2]) -> Option<Pos2> {
        let document = self.overlay_document.as_ref()?;
        picking::project(
            self.transform(),
            rect,
            self.size.x as f32 / self.size.y as f32,
            self.fov,
            Vec3::new(
                position[0],
                picking::terrain_height(document, position) + 0.2,
                -position[1],
            ),
        )
    }
    pub(super) fn guidance_press(&mut self, rect: Rect, pos: Pos2, actions: &mut Vec<Action>) {
        let Some(layer) = self.guidance else { return };
        self.selected = None;
        if !self.show_guidance || !self.layer_visible(layer) {
            return;
        }
        if self.append_guidance && !self.reset_node_pick {
            self.placing = self
                .picking
                .ground(self.ray(rect, pos))
                .map(|p| [p.x, -p.z]);
            return;
        }
        let Some(document) = &self.overlay_document else {
            return;
        };
        if self.reset_node_pick && layer == Layer::Racing {
            let picked = (0..document.count(layer))
                .filter_map(|i| {
                    let r = document.record(layer, i);
                    self.guide_project(rect, [r.values[0], r.values[1]])
                        .map(|p| (i, p.distance(pos)))
                })
                .filter(|(_, distance)| *distance < 14.)
                .min_by(|a, b| a.1.total_cmp(&b.1));
            if let Some((index, _)) = picked {
                actions.push(Action::ResetNode(index));
            }
            return;
        }
        let center_distance = (0..document.count(layer))
            .filter_map(|i| {
                let r = document.record(layer, i);
                self.guide_project(rect, [r.values[0], r.values[1]])
                    .map(|p| p.distance(pos))
            })
            .reduce(f32::min)
            .unwrap_or(f32::INFINITY);
        // GR1 line nodes have no corridor handles.
        let offset = (matches!(layer, Layer::Racing | Layer::PitRoute) && !document.is_gr1())
            .then(|| {
                (0..document.count(layer))
                    .flat_map(|i| [3, 4].map(move |field| (i, field)))
                    .filter_map(|(i, field)| {
                        self.guide_project(rect, document.record(layer, i).offset_position(field))
                            .map(|p| (i, field, p.distance(pos)))
                    })
                    .filter(|(_, _, distance)| *distance < 9. && *distance < center_distance)
                    .min_by(|a, b| a.2.total_cmp(&b.2))
            })
            .flatten();
        self.guide_offset = offset.map(|(_, field, _)| field);
        let index = offset.map(|(i, _, _)| i).or_else(|| {
            (0..document.count(layer))
                .filter_map(|i| {
                    let r = document.record(layer, i);
                    self.guide_project(rect, [r.values[0], r.values[1]])
                        .map(|p| (i, p.distance(pos)))
                })
                .filter(|(_, distance)| *distance < 13.)
                .min_by(|a, b| a.1.total_cmp(&b.1))
                .map(|(i, _)| i)
        });
        self.selected_record = index.map(|i| (layer, i));
        actions.push(Action::SelectRecord(layer, index));
        if let Some(index) = index {
            let r = document.record(layer, index);
            let position = self
                .guide_offset
                .map_or([r.values[0], r.values[1]], |field| r.offset_position(field));
            let height = picking::terrain_height(document, position) + 0.2;
            if let Some(hit) = self.ray(rect, pos).plane(height) {
                self.guide_drag = Some((layer, picking::Move::new(index, position, hit, pos)));
            }
        }
    }
    pub(super) fn guidance_move(&mut self, rect: Rect, pos: Pos2) {
        let ray = self.ray(rect, pos);
        if let Some((_, moving)) = &mut self.guide_drag
            && let Some(document) = &self.overlay_document
        {
            moving.update(ray, pos, document);
            if moving.moved {
                moving.position = self.snap.position(moving.position, document.size());
            }
        }
    }
    pub(super) fn guidance_overlay(&self, ui: &egui::Ui, rect: Rect) {
        if !self.show_guidance || self.built.is_none() {
            return;
        }
        let Some(document) = &self.overlay_document else {
            return;
        };
        let painter = ui.painter().with_clip_rect(rect);
        let line = |a, b, color, width| {
            if let (Some(a), Some(b)) = (self.guide_project(rect, a), self.guide_project(rect, b)) {
                painter.line_segment([a, b], Stroke::new(width, color));
            }
        };
        let points = document.is_gr1();
        for (layer, _, color) in self.guidance_layers() {
            if !self.layer_visible(layer) {
                continue;
            }
            let gates = matches!(layer, Layer::Checkpoints | Layer::Limiters);
            let records: Vec<_> = (0..document.count(layer))
                .map(|i| {
                    let mut r = document.record(layer, i);
                    if let Some((drag_layer, drag)) = &self.guide_drag
                        && *drag_layer == layer
                        && drag.index == i
                    {
                        if let Some(field) = self.guide_offset {
                            let origin = r.offset_position(field);
                            r.drag_offset(
                                field,
                                [drag.position[0] - origin[0], drag.position[1] - origin[1]],
                            );
                        } else {
                            r.values[..2].copy_from_slice(&drag.position);
                        }
                    }
                    r
                })
                .collect();
            for (index, r) in records.iter().enumerate() {
                let p = [r.values[0], r.values[1]];
                if let Some(screen) = self.guide_project(rect, p) {
                    let selected = self.selected_record == Some((layer, index));
                    painter.circle_filled(
                        screen,
                        if selected { 6. } else { 4. },
                        if selected { Color32::YELLOW } else { color },
                    );
                    painter.text(
                        screen + egui::vec2(6., -7.),
                        egui::Align2::LEFT_BOTTOM,
                        if layer == Layer::Checkpoints && index + 1 == records.len() {
                            "Finish".into()
                        } else {
                            (index + 1).to_string()
                        },
                        egui::FontId::proportional(11.),
                        color,
                    );
                }
                if gates {
                    let [start, end] = checkpoint_endpoints(r);
                    let finish = layer == Layer::Checkpoints && index + 1 == records.len();
                    line(start, end, color, if finish { 3. } else { 2. });
                } else if let Some(&heading) = r.values.get(2) {
                    let a = heading.to_radians();
                    if let (Some(start), Some(end)) = (
                        self.guide_project(rect, p),
                        self.guide_project(rect, [p[0] + a.sin() * 3., p[1] + a.cos() * 3.]),
                    ) {
                        painter.arrow(start, end - start, Stroke::new(1.5, color));
                    }
                    if matches!(layer, Layer::Racing | Layer::PitRoute) {
                        for field in [3, 4] {
                            let offset = r.offset_position(field);
                            line(p, offset, color.gamma_multiply(0.35), 0.7);
                            if let Some(handle) = self.guide_project(rect, offset) {
                                painter.circle_filled(handle, 4.5, Color32::from_rgb(245, 70, 65));
                            }
                        }
                    }
                }
                if matches!(layer, Layer::Racing | Layer::PitRoute)
                    && records.len() > 1
                    && (index + 1 < records.len() || layer == Layer::Racing)
                {
                    let next = &records[(index + 1) % records.len()];
                    if points {
                        // GR1 drivers steer between bare points; draw the chord
                        // in short pieces so it follows the terrain.
                        let (a, b) = ([r.values[0], r.values[1]], [next.values[0], next.values[1]]);
                        let at = |t: f32| [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
                        for step in 0..12 {
                            line(
                                at(step as f32 / 12.),
                                at((step + 1) as f32 / 12.),
                                color,
                                1.5,
                            );
                        }
                        continue;
                    }
                    let mut previous = None;
                    for step in 0..=24 {
                        let points = curve(r, next, step as f32 / 24.);
                        if let Some(prev) = previous {
                            for (i, (a, b)) in std::iter::zip(prev, points).enumerate() {
                                line(
                                    a,
                                    b,
                                    if i == 0 {
                                        color
                                    } else {
                                        Color32::from_rgb(245, 70, 65)
                                    },
                                    if i == 0 { 1.5 } else { 1.2 },
                                );
                            }
                        }
                        previous = Some(points);
                    }
                }
            }
        }
    }
}
fn checkpoint_endpoints(record: &reverserally_editor_core::track_editor::Record) -> [[f32; 2]; 2] {
    let v = &record.values;
    // GR2 checkpoint heading runs along the scoring gate, unlike route normals.
    let (sin, cos) = v[2].to_radians().sin_cos();
    let half = v[3] * 0.5;
    [
        [v[0] - sin * half, v[1] - cos * half],
        [v[0] + sin * half, v[1] + cos * half],
    ]
}

fn curve(
    a: &reverserally_editor_core::track_editor::Record,
    b: &reverserally_editor_core::track_editor::Record,
    t: f32,
) -> [[f32; 2]; 3] {
    let length = (b.values[0] - a.values[0]).hypot(b.values[1] - a.values[1]);
    let direction = |heading: f32| [heading.to_radians().sin(), heading.to_radians().cos()];
    let da = direction(a.values[2]);
    let db = direction(b.values[2]);
    let t2 = t * t;
    let t3 = t2 * t;
    let p: [f32; 2] = std::array::from_fn(|i| {
        (2. * t3 - 3. * t2 + 1.) * a.values[i]
            + (t3 - 2. * t2 + t) * da[i] * length
            + (-2. * t3 + 3. * t2) * b.values[i]
            + (t3 - t2) * db[i] * length
    });
    let tangent: [f32; 2] = std::array::from_fn(|i| {
        (6. * t2 - 6. * t) * a.values[i]
            + (3. * t2 - 4. * t + 1.) * da[i] * length
            + (-6. * t2 + 6. * t) * b.values[i]
            + (3. * t2 - 2. * t) * db[i] * length
    });
    let norm = tangent[0].hypot(tangent[1]).max(0.0001);
    let offset = |field| {
        let d = a.values[field] * (1. - t) + b.values[field] * t;
        [p[0] + tangent[1] / norm * d, p[1] - tangent[0] / norm * d]
    };
    [p, offset(3), offset(4)]
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn checkpoint_overlay_matches_native_scoring_segments() {
        let path =
            std::path::PathBuf::from(env!("GAME_ROOT")).join("assets/tracks/RR/Aragon.track");
        let mut document = reverserally_editor_core::track_editor::Document::open(&path).unwrap();
        for heading in [0., 27.9, 90., 180., 270.] {
            let mut record = document.record(Layer::Checkpoints, 0);
            record.values = vec![2., 3., heading, 30.];
            document.put_record(Layer::Checkpoints, 0, &record).unwrap();
            let track =
                reverserally_engine::assets::gr2::decode(&document.encode().unwrap()).unwrap();
            let expected = track.gr2.unwrap().gates[0];
            let endpoints = checkpoint_endpoints(&record);
            for (actual, expected) in endpoints.into_iter().flatten().zip(expected) {
                assert!((f64::from(actual) - expected).abs() < 0.00001);
            }
        }
    }
}
