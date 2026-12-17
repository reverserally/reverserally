//! Shared polygon authoring in the 2D map and projected 3D view.
use super::Editor;
use bevy_egui::egui::{self, Color32, Pos2, Rect, Stroke};

type Point = [f32; 2];
type Polygons = Vec<Vec<Point>>;
const COLOR: Color32 = Color32::from_rgb(255, 155, 85);

#[derive(Default)]
pub(super) struct State {
    pub active: bool,
    selected: Option<(usize, usize)>,
    draft: Option<Vec<Point>>,
    drag: Option<Drag>,
    notice: Option<String>,
}
struct Drag {
    polygons: Polygons,
    polygon: usize,
    vertex: usize,
    offset: Point,
    start: Pos2,
    moved: bool,
}
impl State {
    pub fn cancel(&mut self) {
        self.draft = None;
        self.drag = None;
    }
    pub fn dragging(&self) -> bool {
        self.drag.is_some()
    }
}

pub(super) fn set_active(e: &mut Editor, active: bool) {
    if e.limiter.active != active {
        e.finish_gesture();
        e.limiter.active = active;
        if active {
            e.selected = None;
            e.group.clear();
            e.limiters = true;
            e.simulation.pending_reset = None;
        }
    }
}

fn apply(e: &mut Editor, polygons: Polygons) -> bool {
    // Reject invalid geometry inline, without changing the document/history or opening a modal.
    let mut candidate = e.history.as_ref().unwrap().document.clone();
    if let Err(error) = candidate.set_polygons(&polygons) {
        e.limiter.notice = Some(error.to_string());
        return false;
    }
    e.edit(|d| {
        *d = candidate;
        Ok(())
    });
    e.limiter.notice = None;
    true
}

fn finish(e: &mut Editor) {
    let Some(vertices) = e.limiter.draft.clone() else {
        return;
    };
    let mut polygons = e
        .history
        .as_ref()
        .unwrap()
        .document
        .polygons()
        .expect("validated limiter polygons");
    let index = polygons.len();
    polygons.push(vertices);
    if apply(e, polygons) {
        e.limiter.draft = None;
        e.limiter.selected = Some((index, 0));
    }
}

pub(super) fn tools(ui: &mut egui::Ui, e: &mut Editor) {
    if e.history.is_none() {
        return;
    }
    ui.separator();
    ui.strong("Pit limiter polygons");
    if let Some(draft) = &e.limiter.draft {
        ui.label(format!("Drawing · {} vertices", draft.len()));
        let can_finish = draft.len() >= 3;
        if ui
            .add_enabled(can_finish, egui::Button::new("Finish polygon · Enter"))
            .clicked()
        {
            finish(e);
        }
        if ui.button("Cancel · Escape").clicked() {
            e.limiter.cancel();
        }
        if ui
            .button("Remove last vertex")
            .on_hover_text("Backspace removes the last draft vertex")
            .clicked()
            && let Some(draft) = &mut e.limiter.draft
        {
            draft.pop();
        }
    } else {
        let count = e
            .history
            .as_ref()
            .unwrap()
            .document
            .polygons()
            .expect("validated limiter polygons")
            .len();
        if ui
            .add_enabled(count < 255, egui::Button::new("Draw polygon"))
            .clicked()
        {
            e.finish_gesture();
            e.limiters = true;
            e.limiter.draft = Some(Vec::new());
            e.limiter.selected = None;
            e.limiter.notice = None;
        }
    }
    ui.weak("Click vertices, then click the first vertex or press Enter to close. Escape cancels.");
    ui.weak("Select a numbered vertex and drag it. Use the inspector for exact coordinates, insertion and deletion.");
    if let Some(notice) = &e.limiter.notice {
        ui.colored_label(Color32::LIGHT_RED, notice);
    }
}

pub(super) fn delete_vertex(e: &mut Editor) {
    let Some((polygon, vertex)) = e.limiter.selected else {
        return;
    };
    let mut polygons = e
        .history
        .as_ref()
        .unwrap()
        .document
        .polygons()
        .expect("validated limiter polygons");
    let Some(vertices) = polygons.get_mut(polygon) else {
        e.limiter.selected = None;
        return;
    };
    if vertices.len() <= 3 {
        e.limiter.notice = Some(
            "A polygon needs at least three vertices. Use Delete polygon to remove it.".into(),
        );
        return;
    }
    if vertex >= vertices.len() {
        return;
    }
    vertices.remove(vertex);
    let next = vertex.min(vertices.len() - 1);
    if apply(e, polygons) {
        e.limiter.selected = Some((polygon, next));
    }
}

pub(super) fn inspector(ui: &mut egui::Ui, e: &mut Editor) {
    ui.add_space(8.);
    ui.heading("Pit limiter inspector");
    if e.limiter.draft.is_some() {
        ui.label("Finish or cancel the polygon being drawn first.");
        return;
    }
    let Some(history) = &e.history else { return };
    let polygons = history
        .document
        .polygons()
        .expect("validated limiter polygons");
    if polygons.is_empty() {
        ui.label("Use Draw polygon to create a pit-limit area.");
        return;
    }
    let mut polygon = e
        .limiter
        .selected
        .map_or(0, |s| s.0)
        .min(polygons.len() - 1);
    let old = polygon;
    egui::ComboBox::from_id_salt("limiter_polygon")
        .selected_text(format!(
            "Polygon {} · {} vertices",
            polygon + 1,
            polygons[polygon].len()
        ))
        .show_ui(ui, |ui| {
            for (i, vertices) in polygons.iter().enumerate() {
                ui.selectable_value(
                    &mut polygon,
                    i,
                    format!("Polygon {} · {} vertices", i + 1, vertices.len()),
                );
            }
        });
    if old != polygon || e.limiter.selected.is_none() {
        e.limiter.selected = Some((polygon, 0));
    }
    let selected = e
        .limiter
        .selected
        .unwrap()
        .1
        .min(polygons[polygon].len() - 1);
    e.limiter.selected = Some((polygon, selected));
    ui.horizontal(|ui| {
        if ui
            .add_enabled(
                polygons[polygon].len() < 255,
                egui::Button::new("Insert vertex"),
            )
            .clicked()
        {
            insert_vertex(e);
        }
        if ui
            .add_enabled(
                polygons[polygon].len() > 3,
                egui::Button::new("Delete vertex"),
            )
            .clicked()
        {
            delete_vertex(e);
        }
    });
    if ui.button("Delete polygon").clicked() {
        delete_polygon(e);
        return;
    }
    ui.weak("X/Z in world units. Delete removes the selected vertex.");
    for (vertex, point) in polygons[polygon].iter().enumerate() {
        let mut value = *point;
        let mut changed = false;
        ui.push_id(("limiter_vertex", polygon, vertex), |ui| {
            ui.horizontal(|ui| {
                if ui
                    .selectable_label(selected == vertex, (vertex + 1).to_string())
                    .clicked()
                {
                    e.limiter.selected = Some((polygon, vertex));
                }
                for (i, label) in ["X", "Z"].into_iter().enumerate() {
                    ui.label(label);
                    let response = ui.add(
                        egui::DragValue::new(&mut value[i])
                            .speed(0.1)
                            .max_decimals(7),
                    );
                    e.numeric_response(&response);
                    if response.changed() {
                        e.limiter.selected = Some((polygon, vertex));
                        changed = true;
                    }
                }
            });
        });
        if changed {
            let mut next = polygons.clone();
            next[polygon][vertex] = value;
            apply(e, next);
        }
    }
    if let Some(notice) = &e.limiter.notice {
        ui.colored_label(Color32::LIGHT_RED, notice);
    }
}

/// Projection/picking come from the active view; gesture semantics and history are shared.
pub(super) fn canvas(
    ui: &egui::Ui,
    e: &mut Editor,
    bounds: Rect,
    project: impl Fn(Point) -> Option<Pos2>,
    ground: impl Fn(Pos2) -> Option<Point>,
) {
    let Some(history) = &e.history else { return };
    let polygons = history
        .document
        .polygons()
        .expect("validated limiter polygons");
    if e.limiter.active && ui.is_enabled() && e.limiters {
        for event in ui.input(|i| i.events.clone()) {
            match event {
                egui::Event::Key {
                    key: egui::Key::Escape,
                    pressed: true,
                    ..
                }
                | egui::Event::WindowFocused(false)
                | egui::Event::PointerGone => e.limiter.cancel(),
                egui::Event::Key {
                    key: egui::Key::Enter,
                    pressed: true,
                    ..
                } if !ui.ctx().text_edit_focused() => finish(e),
                egui::Event::Key {
                    key: egui::Key::Backspace,
                    pressed: true,
                    ..
                } if !ui.ctx().text_edit_focused() => {
                    if let Some(draft) = &mut e.limiter.draft {
                        draft.pop();
                    }
                }
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    ..
                } if bounds.contains(pos) => {
                    if let Some(draft) = &e.limiter.draft {
                        let close = draft.len() >= 3
                            && project(draft[0]).is_some_and(|p| p.distance(pos) < 10.);
                        if close {
                            finish(e);
                            continue;
                        }
                        if let Some(point) = ground(pos) {
                            let size = e.history.as_ref().unwrap().document.size();
                            let point = e.snap.position(point, size);
                            let draft = e.limiter.draft.as_mut().unwrap();
                            if draft.len() < 255 && draft.last() != Some(&point) {
                                draft.push(point);
                            }
                        }
                    } else {
                        let hit = polygons
                            .iter()
                            .enumerate()
                            .flat_map(|(p, vertices)| {
                                vertices
                                    .iter()
                                    .enumerate()
                                    .filter_map(|(v, point)| {
                                        project(*point).map(|s| (p, v, s.distance(pos)))
                                    })
                                    .collect::<Vec<_>>()
                            })
                            .filter(|(_, _, distance)| *distance < 13.)
                            .min_by(|a, b| a.2.total_cmp(&b.2));
                        e.limiter.selected = hit.map(|(p, v, _)| (p, v));
                        if let Some((polygon, vertex, _)) = hit
                            && let Some(hit) = ground(pos)
                        {
                            let origin = polygons[polygon][vertex];
                            e.limiter.drag = Some(Drag {
                                polygons: polygons.clone(),
                                polygon,
                                vertex,
                                offset: [origin[0] - hit[0], origin[1] - hit[1]],
                                start: pos,
                                moved: false,
                            });
                        }
                    }
                }
                egui::Event::PointerMoved(pos) => move_vertex(e, pos, &ground),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    ..
                } => {
                    move_vertex(e, pos, &ground);
                    if let Some(drag) = e.limiter.drag.take()
                        && drag.moved
                    {
                        apply(e, drag.polygons);
                    }
                }
                _ => {}
            }
        }
    } else {
        e.limiter.cancel();
    }
    if !e.limiters {
        return;
    }
    let painter = ui.painter().with_clip_rect(bounds);
    let polygons = e
        .limiter
        .drag
        .as_ref()
        .map_or(&polygons, |drag| &drag.polygons);
    let draw = |vertices: &[Point], closed: bool, selected: bool| {
        let color = if selected { Color32::YELLOW } else { COLOR };
        for i in 0..vertices.len().saturating_sub(usize::from(!closed)) {
            if let (Some(a), Some(b)) = (
                project(vertices[i]),
                project(vertices[(i + 1) % vertices.len()]),
            ) {
                painter.line_segment([a, b], Stroke::new(if selected { 2.5 } else { 1.5 }, color));
            }
        }
        if e.limiter.active {
            for (i, point) in vertices.iter().enumerate() {
                if let Some(p) = project(*point) {
                    painter.circle_filled(p, if selected { 5. } else { 3.5 }, color);
                    painter.text(
                        p + egui::vec2(6., -7.),
                        egui::Align2::LEFT_BOTTOM,
                        (i + 1).to_string(),
                        egui::FontId::monospace(11.),
                        color,
                    );
                }
            }
        }
    };
    for (i, vertices) in polygons.iter().enumerate() {
        draw(vertices, true, e.limiter.selected.is_some_and(|s| s.0 == i));
    }
    if let Some(draft) = &e.limiter.draft {
        draw(draft, false, true);
    }
    if let Some((polygon, vertex)) = e.limiter.selected
        && let Some(point) = polygons.get(polygon).and_then(|p| p.get(vertex))
        && let Some(p) = project(*point)
    {
        painter.circle_stroke(p, 8., Stroke::new(2., Color32::WHITE));
    }
}

fn insert_vertex(e: &mut Editor) {
    let Some((polygon, vertex)) = e.limiter.selected else {
        return;
    };
    let mut polygons = e
        .history
        .as_ref()
        .unwrap()
        .document
        .polygons()
        .expect("validated limiter polygons");
    let Some(vertices) = polygons.get_mut(polygon) else {
        return;
    };
    if vertex >= vertices.len() || vertices.len() >= 255 {
        return;
    }
    let a = vertices[vertex];
    let b = vertices[(vertex + 1) % vertices.len()];
    vertices.insert(vertex + 1, [(a[0] + b[0]) * 0.5, (a[1] + b[1]) * 0.5]);
    if apply(e, polygons) {
        e.limiter.selected = Some((polygon, vertex + 1));
    }
}

fn delete_polygon(e: &mut Editor) {
    let Some((polygon, _)) = e.limiter.selected else {
        return;
    };
    let mut polygons = e
        .history
        .as_ref()
        .unwrap()
        .document
        .polygons()
        .expect("validated limiter polygons");
    if polygon >= polygons.len() {
        return;
    }
    polygons.remove(polygon);
    if apply(e, polygons) {
        e.limiter.selected = None;
    }
}

fn move_vertex(e: &mut Editor, pos: Pos2, ground: &impl Fn(Pos2) -> Option<Point>) {
    if let Some(drag) = &mut e.limiter.drag
        && let Some(point) = ground(pos)
    {
        if !drag.moved && pos.distance(drag.start) < 3. {
            return;
        }
        drag.moved = true;
        let size = e.history.as_ref().unwrap().document.size();
        drag.polygons[drag.polygon][drag.vertex] = e
            .snap
            .position([point[0] + drag.offset[0], point[1] + drag.offset[1]], size);
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Document, History, model};
    use super::*;
    use std::path::PathBuf;

    fn editor(polygons: Polygons) -> Editor {
        let mut document = Document::create(&model::NewTrack::default()).unwrap();
        document.set_polygons(&polygons).unwrap();
        let mut e = Editor::new(None, PathBuf::new(), None);
        e.history = Some(History::new(document));
        e.limiter.active = true;
        e
    }
    fn square() -> Polygons {
        vec![vec![[20., 20.], [80., 20.], [80., 80.], [20., 80.]]]
    }
    fn pointer(point: Point, pressed: bool) -> egui::Event {
        egui::Event::PointerButton {
            pos: egui::pos2(point[0] * 2., point[1] * 2.),
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        }
    }
    fn frame(e: &mut Editor, ctx: &egui::Context, events: Vec<egui::Event>) {
        let bounds = Rect::from_min_size(Pos2::ZERO, egui::vec2(400., 400.));
        let mut output = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(bounds),
                events,
                ..Default::default()
            },
            |ui| {
                canvas(
                    ui,
                    e,
                    bounds,
                    |p| Some(egui::pos2(p[0] * 2., p[1] * 2.)),
                    |p| Some([p.x * 0.5, p.y * 0.5]),
                );
            },
        );
        output.textures_delta.clear();
    }
    #[test]
    fn limiter_draw_close_and_undo_redo_are_one_document_edit() {
        let mut e = editor(vec![]);
        let before = e.history.as_ref().unwrap().document.clone();
        let ctx = egui::Context::default();
        e.limiter.draft = Some(vec![]);
        for point in &square()[0] {
            frame(
                &mut e,
                &ctx,
                vec![pointer(*point, true), pointer(*point, false)],
            );
            assert!(!e.dirty());
            assert!(!e.history.as_ref().unwrap().can_undo());
        }
        frame(
            &mut e,
            &ctx,
            vec![pointer([20., 20.], true), pointer([20., 20.], false)],
        );
        assert_eq!(
            e.history.as_ref().unwrap().document.polygons().unwrap(),
            square()
        );
        assert!(e.limiter.draft.is_none());
        e.undo(false);
        assert!(e.history.as_ref().unwrap().document.same_content(&before));
        assert!(!e.history.as_ref().unwrap().can_undo());
        e.undo(true);
        assert_eq!(
            e.history.as_ref().unwrap().document.polygons().unwrap(),
            square()
        );
    }
}
