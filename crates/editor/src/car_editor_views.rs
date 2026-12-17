//! Orthographic front/side/top views: drawing, picking and direct editing.
use super::{CarEditor, Extra, Tool, color32};
use anyhow::Context;
use bevy::prelude::KeyCode;
use bevy_egui::egui::{self, Color32, Pos2, Rect, Sense, Shape, Stroke, Vec2};
use reverserally_editor_core::car_editor::{Car, Corner, Layer, Mesh, record, snap};

pub const HIT_PX: f32 = 8.;
/// A second click this close to the last face pick picks the face behind.
const CYCLE_PX: f32 = 4.;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Plane {
    Front,
    Side,
    Top,
}
impl Plane {
    pub fn index(self) -> usize {
        self as usize
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Front => "Front",
            Self::Side => "Side",
            Self::Top => "Top",
        }
    }
    /// Screen-right axis and sign, screen-up axis and sign, and the depth
    /// axis. Car records are left-handed (+X is the car's right), so every
    /// view mirrors X: front and top show the car's right on screen left, and
    /// the side view looks at the car's left, from -X (see [Plane::toward]).
    pub fn axes(self) -> (usize, f32, usize, f32, usize) {
        match self {
            Self::Front => (0, -1., 1, 1., 2),
            Self::Side => (2, -1., 1, 1., 0),
            Self::Top => (0, -1., 2, -1., 1),
        }
    }
    /// The record direction pointing toward the viewer: depth axis and sign.
    pub fn toward(self) -> (usize, f32) {
        match self {
            Self::Front => (2, 1.),
            Self::Side => (0, -1.),
            Self::Top => (1, 1.),
        }
    }
    /// [Plane::toward] as a record direction.
    pub fn toward_vector(self) -> [f32; 3] {
        let (axis, sign) = self.toward();
        let mut d = [0.; 3];
        d[axis] = sign;
        d
    }
}

/// The view a face pick happened in: the 2D planes, then the 3D preview.
pub const PREVIEW_VIEW: u8 = 3;

/// The face a click picks from `hits`, ordered front-most first. Clicking
/// again where the last face pick was, with the active face under the
/// pointer, steps to the face behind it, wrapping after the last. Shift
/// (adding to the selection) always takes the front-most.
pub fn face_candidate(
    e: &CarEditor,
    view: u8,
    hits: &[usize],
    pos: Pos2,
    shift: bool,
) -> Option<usize> {
    let repeat = !shift
        && e.cycle
            .is_some_and(|(v, at)| v == view && at.distance(pos) <= CYCLE_PX);
    if repeat && let Some(i) = e.sel.active.and_then(|a| hits.iter().position(|&h| h == a)) {
        return Some(hits[(i + 1) % hits.len()]);
    }
    hits.first().copied()
}

/// Outline the face a click would pick and say when others lie behind it.
pub fn hover_face(
    painter: &egui::Painter,
    rect: Rect,
    corners: Option<Vec<Pos2>>,
    hits: &[usize],
    candidate: usize,
) {
    if let Some(p) = corners {
        // Dark under white reads on light and dark faces alike.
        painter.add(Shape::closed_line(
            p.clone(),
            Stroke::new(4., Color32::from_black_alpha(140)),
        ));
        painter.add(Shape::closed_line(p, Stroke::new(1.5, Color32::WHITE)));
    }
    if hits.len() > 1 {
        let n = hits.iter().position(|&h| h == candidate).unwrap_or(0) + 1;
        caption(
            painter,
            rect.right_bottom() + Vec2::new(-8., -6.),
            egui::Align2::RIGHT_BOTTOM,
            &format!("Face {n} of {} here · click again for the next", hits.len()),
        );
    }
}

/// Small text on a dark backing, legible over the 3D view's sky too.
pub fn caption(painter: &egui::Painter, at: Pos2, align: egui::Align2, text: &str) {
    let galley = painter.layout_no_wrap(
        text.to_owned(),
        egui::FontId::proportional(11.),
        Color32::from_gray(225),
    );
    let r = align.anchor_size(at, galley.size());
    painter.rect_filled(r.expand(3.), 3., Color32::from_black_alpha(150));
    painter.galley(r.min, galley, Color32::from_gray(225));
}

#[derive(Clone, Copy, Debug)]
pub struct Ortho {
    /// Pixels per metre.
    pub zoom: f32,
    pub pan: Vec2,
}
impl Ortho {
    /// Centre the car in `rect` at a scale every view shares: its longest
    /// side, wheels included, spans about 70% of the shorter screen side.
    pub fn fit(car: &Car, layer: Layer, plane: Plane, rect: Rect) -> Self {
        let mut points: Vec<[f32; 3]> = record::body(&car.record).vertices;
        points.extend(record::shadow(&car.record).vertices);
        if layer == Layer::Hd
            && let Some(m) = car.mesh(Layer::Hd)
        {
            points.extend(m.vertices);
            for (i, r) in car.hd_wheel_radii().into_iter().enumerate() {
                let w = record::wheel(&car.record, i);
                let [x, y, z] = w.position;
                // Drawn with its hub raised, so its bottom stays at the SD one's.
                if let Some(r) = r.filter(|_| w.radius > 0.) {
                    points.push([x - r, y - w.radius, z - r]);
                    points.push([x + r, y - w.radius + 2. * r, z + r]);
                }
            }
        }
        for (_, p, r) in extras(&car.record) {
            points.push([p[0] - r, p[1] - r, p[2] - r]);
            points.push([p[0] + r, p[1] + r, p[2] + r]);
        }
        points.retain(|p| p.iter().all(|v| v.is_finite() && v.abs() < 1e4));
        let (mut lo, mut hi) = ([-1f32; 3], [1f32; 3]);
        if !points.is_empty() {
            lo = [f32::INFINITY; 3];
            hi = [f32::NEG_INFINITY; 3];
            for p in &points {
                for k in 0..3 {
                    lo[k] = lo[k].min(p[k]);
                    hi[k] = hi[k].max(p[k]);
                }
            }
        }
        let extent = (0..3).map(|k| hi[k] - lo[k]).fold(0.5f32, f32::max);
        let zoom = (rect.width().min(rect.height()) * 0.7 / extent).clamp(10., 4000.);
        let (u, us, v, vs, _) = plane.axes();
        let centre = Vec2::new((lo[u] + hi[u]) / 2. * us, -(lo[v] + hi[v]) / 2. * vs);
        Self {
            zoom,
            pan: -centre * zoom,
        }
    }
}

/// Projection for one view this frame.
#[derive(Clone, Copy)]
pub struct Frame {
    pub rect: Rect,
    pub plane: Plane,
    pub ortho: Ortho,
}
impl Frame {
    pub fn screen(&self, p: [f32; 3]) -> Pos2 {
        let (u, us, v, vs, _) = self.plane.axes();
        self.uv_screen(p[u] * us, p[v] * vs)
    }
    /// Screen position of signed view coordinates (already multiplied by sign).
    pub fn uv_screen(&self, u: f32, v: f32) -> Pos2 {
        self.rect.center() + self.ortho.pan + Vec2::new(u, -v) * self.ortho.zoom
    }
    /// World values of the view's u and v axes under a screen position.
    pub fn world(&self, pos: Pos2) -> (f32, f32) {
        let (_, us, _, vs, _) = self.plane.axes();
        let d = (pos - self.rect.center() - self.ortho.pan) / self.ortho.zoom;
        (d.x * us, -d.y * vs)
    }
    /// Distance toward the viewer.
    pub fn depth(&self, p: [f32; 3]) -> f32 {
        let (axis, sign) = self.plane.toward();
        p[axis] * sign
    }
}

#[derive(Clone, Debug)]
pub enum Drag {
    Vertices {
        plane: Plane,
        origin: (f32, f32),
        origins: Vec<(u32, [f32; 3])>,
        seed_sign: f32,
        mirror: bool,
    },
    Extras {
        plane: Plane,
        origin: (f32, f32),
        moved: Vec<(Extra, [f32; 3])>,
        partners: Vec<(Extra, [f32; 3], Extra)>,
    },
    Box {
        plane: Plane,
        start: Pos2,
        add: bool,
    },
    /// The Paint tool colouring faces under the pointer; one undo step.
    Paint { plane: Plane },
}
impl Drag {
    fn plane(&self) -> Plane {
        match self {
            Self::Vertices { plane, .. }
            | Self::Extras { plane, .. }
            | Self::Box { plane, .. }
            | Self::Paint { plane } => *plane,
        }
    }
}

fn extra_position(r: &reverserally_engine::physics::records::Definition, extra: Extra) -> [f32; 3] {
    match extra {
        Extra::Wheel(i) => record::wheel(r, i).position,
        Extra::Head => record::head_position(r),
    }
}
fn set_extra_position(
    r: &mut reverserally_engine::physics::records::Definition,
    extra: Extra,
    p: [f32; 3],
) {
    match extra {
        Extra::Wheel(i) => {
            let mut w = record::wheel(r, i);
            w.position = p;
            record::set_wheel(r, i, w);
        }
        Extra::Head => record::set_head_position(r, p),
    }
}
fn extras(r: &reverserally_engine::physics::records::Definition) -> Vec<(Extra, [f32; 3], f32)> {
    let mut items: Vec<_> = (0..4)
        .map(|i| {
            let w = record::wheel(r, i);
            (Extra::Wheel(i), w.position, w.radius)
        })
        .collect();
    if record::head_visible(r) {
        items.push((Extra::Head, record::head_position(r), 0.3));
    }
    items
}

fn hit_vertex(frame: &Frame, mesh: &Mesh, pos: Pos2) -> Option<u32> {
    let mut best: Option<(f32, f32, u32)> = None;
    for (i, p) in mesh.vertices.iter().enumerate() {
        let d = frame.screen(*p).distance(pos);
        if d <= HIT_PX {
            let key = (d.round(), -frame.depth(*p));
            if best.is_none_or(|b| (key.0, key.1) < (b.0, b.1)) {
                best = Some((key.0, key.1, i as u32));
            }
        }
    }
    best.map(|b| b.2)
}
fn hit_extra(
    frame: &Frame,
    r: &reverserally_engine::physics::records::Definition,
    pos: Pos2,
) -> Option<Extra> {
    extras(r)
        .into_iter()
        .filter_map(|(id, p, radius)| {
            let d = frame.screen(p).distance(pos);
            (d <= (radius * frame.ortho.zoom).max(HIT_PX)).then_some((d, id))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, id)| id)
}
fn hit_triangle(frame: &Frame, mesh: &Mesh, pos: Pos2) -> Option<usize> {
    faces_under(frame, mesh, pos).first().copied()
}
/// Every face under `pos`, front-most first (by average depth).
fn faces_under(frame: &Frame, mesh: &Mesh, pos: Pos2) -> Vec<usize> {
    let mut hits: Vec<(f32, usize)> = mesh
        .triangles
        .iter()
        .enumerate()
        .filter(|(_, t)| inside(t.v.map(|v| frame.screen(mesh.vertices[v as usize])), pos))
        .map(|(i, t)| {
            let depth =
                t.v.iter()
                    .map(|&v| frame.depth(mesh.vertices[v as usize]))
                    .sum::<f32>();
            (depth, i)
        })
        .collect();
    // Stable: equal depths keep index order, as the single pick did.
    hits.sort_by(|a, b| b.0.total_cmp(&a.0));
    hits.into_iter().map(|h| h.1).collect()
}
fn inside([a, b, c]: [Pos2; 3], p: Pos2) -> bool {
    let s = |p1: Pos2, p2: Pos2, p3: Pos2| {
        (p1.x - p3.x) * (p2.y - p3.y) - (p2.x - p3.x) * (p1.y - p3.y)
    };
    let (d1, d2, d3) = (s(p, a, b), s(p, b, c), s(p, c, a));
    let neg = d1 < 0. || d2 < 0. || d3 < 0.;
    let pos = d1 > 0. || d2 > 0. || d3 > 0.;
    !(neg && pos)
}
/// The nearest edge within reach, front-most on ties, as (low, high) indices.
fn hit_edge(frame: &Frame, mesh: &Mesh, pos: Pos2) -> Option<(u32, u32)> {
    let mut best: Option<(f32, f32, (u32, u32))> = None;
    for t in &mesh.triangles {
        for k in 0..3 {
            let (a, b) = (t.v[k], t.v[(k + 1) % 3]);
            let (Some(&pa), Some(&pb)) =
                (mesh.vertices.get(a as usize), mesh.vertices.get(b as usize))
            else {
                continue;
            };
            let d = segment_distance(pos, frame.screen(pa), frame.screen(pb));
            if d <= HIT_PX {
                let key = (d.round(), -(frame.depth(pa) + frame.depth(pb)));
                if best.is_none_or(|b| key < (b.0, b.1)) {
                    best = Some((key.0, key.1, (a.min(b), a.max(b))));
                }
            }
        }
    }
    best.map(|b| b.2)
}
fn segment_distance(p: Pos2, a: Pos2, b: Pos2) -> f32 {
    let ab = b - a;
    let t = if ab.length_sq() < 1e-6 {
        0.
    } else {
        ((p - a).dot(ab) / ab.length_sq()).clamp(0., 1.)
    };
    p.distance(a + ab * t)
}
/// The X-mirrored edge, when it is a different edge that faces use.
fn mirror_edge(mesh: &Mesh, a: u32, b: u32) -> Option<(u32, u32)> {
    let side = |v: u32| {
        let p = mesh.vertices.get(v as usize)?;
        if p[0].abs() < 1e-4 {
            Some(v)
        } else {
            mesh.mirror_of(v)
        }
    };
    let (c, d) = (side(a)?, side(b)?);
    let same = (c == a && d == b) || (c == b && d == a);
    let used = mesh
        .triangles
        .iter()
        .any(|t| t.v.contains(&c) && t.v.contains(&d));
    (!same && used && c != d).then_some((c, d))
}

/// Vertices moved together: the selection plus mirror partners when enabled.
fn moving_set(e: &CarEditor, mesh: &Mesh) -> Vec<u32> {
    let mut set: std::collections::BTreeSet<u32> = e.sel.vertices.clone();
    if e.mirror {
        for &v in &e.sel.vertices {
            set.extend(mesh.mirror_of(v));
        }
    }
    set.into_iter().collect()
}

fn move_vertices(
    mesh: &mut Mesh,
    plane: Plane,
    origins: &[(u32, [f32; 3])],
    du: f32,
    dv: f32,
    seed_sign: f32,
    mirror: bool,
) {
    let (u, _, v, _, _) = plane.axes();
    for &(i, o) in origins {
        let Some(p) = mesh.vertices.get_mut(i as usize) else {
            continue;
        };
        p[v] = snap(o[v] + dv);
        p[u] = if mirror && u == 0 {
            let side = if o[0].abs() < 1e-4 { 0. } else { o[0].signum() };
            snap(o[0] + du * side * seed_sign)
        } else {
            snap(o[u] + du)
        };
    }
}

pub fn canvas(ui: &mut egui::Ui, e: &mut CarEditor, plane: Plane, size: Vec2) -> Rect {
    let (rect, response) = ui.allocate_exact_size(size, Sense::click_and_drag());
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 4., Color32::from_rgb(30, 35, 43));
    let Some(car) = e.current().cloned() else {
        return rect;
    };
    let index = plane.index();
    let layer = e.layer;
    let ortho = *e.ortho[index].get_or_insert_with(|| Ortho::fit(&car, layer, plane, rect));
    let frame = Frame { rect, plane, ortho };
    let mesh = car.mesh(e.layer);
    let modifiers = ui.input(|i| i.modifiers);
    let shift = modifiers.shift || modifiers.command;
    let hover = response.hover_pos();
    if let Some(pos) = hover {
        e.last_plane = plane;
        e.hover = mesh.as_ref().and_then(|m| hit_vertex(&frame, m, pos));
        let scroll = ui.input(|i| i.smooth_scroll_delta.y);
        if scroll != 0. {
            let o = e.ortho[index].get_or_insert(ortho);
            let before = frame.world(pos);
            o.zoom = (o.zoom * (scroll * 0.003).exp()).clamp(10., 4000.);
            let f2 = Frame { ortho: *o, ..frame };
            let after = f2.screen_uv(before);
            o.pan += pos - after;
        }
    }
    if response.dragged_by(egui::PointerButton::Secondary)
        || response.dragged_by(egui::PointerButton::Middle)
    {
        e.ortho[index].get_or_insert(ortho).pan += response.drag_delta();
    }
    if response.double_clicked()
        && e.tool == Tool::Select
        && hover.is_some_and(|pos| {
            mesh.as_ref().is_none_or(|m| {
                hit_vertex(&frame, m, pos).is_none() && hit_triangle(&frame, m, pos).is_none()
            }) && hit_extra(&frame, &car.record, pos).is_none()
        })
    {
        e.ortho = [None; 3];
        e.ortho[index] = Some(Ortho::fit(&car, layer, plane, rect));
    }
    let frame = Frame {
        ortho: e.ortho[index].unwrap_or(ortho),
        ..frame
    };

    // Primary interactions.
    if response.drag_started_by(egui::PointerButton::Primary) {
        let start = ui
            .input(|i| i.pointer.press_origin())
            .or(hover)
            .unwrap_or(rect.center());
        start_drag(e, &frame, &car, mesh.as_ref(), start, modifiers);
    }
    if let Some(drag) = e.drag.clone()
        && drag.plane() == plane
    {
        if let Some(pos) = response.interact_pointer_pos().or(hover) {
            update_drag(e, &frame, &drag, pos, modifiers.command);
        }
        if response.drag_stopped() || !ui.input(|i| i.pointer.primary_down()) {
            finish_drag(e, &frame, &drag, response.interact_pointer_pos().or(hover));
        }
    }
    if response.clicked_by(egui::PointerButton::Primary)
        && let Some(pos) = hover
    {
        click(e, &frame, &car, mesh.as_ref(), pos, shift);
    }
    if response.secondary_clicked()
        && let Some(pos) = hover
    {
        let target = match mesh.as_ref() {
            Some(m) => match hit_vertex(&frame, m, pos) {
                Some(v) => Some(Target::Vertex(v)),
                None => hit_triangle(&frame, m, pos).map(Target::Triangle),
            },
            None => None,
        };
        if let (Some(Target::Triangle(i)), Some(m)) = (target, mesh.as_ref())
            && !e.sel.triangles.contains(&i)
        {
            e.sel.select_triangle(i, m, false);
        }
        ui.data_mut(|d| d.insert_temp(response.id, target));
    }
    let target: Option<Target> = ui.data(|d| d.get_temp(response.id)).flatten();
    response.context_menu(|ui| context_menu(ui, e, target));

    // Draw from the possibly updated document.
    let Some(car) = e.current().cloned() else {
        return rect;
    };
    draw_grid(&painter, &frame);
    let palette = e.display_palette();
    if e.show_reference {
        let reference = match e.layer {
            Layer::Body => Some(record::shadow(&car.record)),
            Layer::Shadow | Layer::Hd => Some(record::body(&car.record)),
        };
        if let Some(r) = reference {
            draw_edges(
                &painter,
                &frame,
                &r,
                Stroke::new(1., Color32::from_rgba_unmultiplied(160, 170, 190, 60)),
            );
        }
    }
    if let Some(mesh) = car.mesh(e.layer) {
        draw_mesh(&painter, &frame, &mesh, e, &palette);
    } else if e.layer == Layer::Hd {
        painter.text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            "No editable HD body",
            egui::FontId::proportional(13.),
            Color32::GRAY,
        );
    }
    draw_extras(&painter, &frame, &car.record, e, &palette);
    if e.layer == Layer::Hd {
        draw_hd_wheels(&painter, &frame, &car);
    }
    if let Some(mesh) = car.mesh(e.layer) {
        let pointer = hover.filter(|_| response.hovered());
        tool_overlay(&painter, &frame, &mesh, e, pointer, &palette);
        if e.tool == Tool::Select
            && e.drag.is_none()
            && let Some(pos) = pointer
            && hit_vertex(&frame, &mesh, pos).is_none()
            && (e.layer != Layer::Body || hit_extra(&frame, &car.record, pos).is_none())
        {
            let hits = faces_under(&frame, &mesh, pos);
            if let Some(t) = face_candidate(e, plane.index() as u8, &hits, pos, modifiers.shift) {
                let corners = mesh.triangles[t]
                    .v
                    .iter()
                    .map(|&v| frame.screen(mesh.vertices[v as usize]))
                    .collect();
                hover_face(&painter, rect, Some(corners), &hits, t);
            }
        }
        typed_overlay(&painter, &mesh, e, |p| Some(frame.screen(p)));
    }
    if e.show_hitbox {
        let hb = record::hitbox(&car.record);
        let (u, _, v, _, _) = plane.axes();
        let r = Rect::from_two_pos(
            frame.uv_screen(-hb[u], -hb[v]),
            frame.uv_screen(hb[u], hb[v]),
        );
        painter.rect_stroke(
            r,
            0.,
            Stroke::new(1., Color32::from_rgb(120, 200, 255)),
            egui::StrokeKind::Middle,
        );
    }
    if let Some(Drag::Box {
        plane: p, start, ..
    }) = &e.drag
        && *p == plane
        && let Some(pos) = response.interact_pointer_pos().or(hover)
    {
        let r = Rect::from_two_pos(*start, pos);
        painter.rect_filled(r, 0., Color32::from_rgba_unmultiplied(120, 170, 255, 30));
        painter.rect_stroke(
            r,
            0.,
            Stroke::new(1., Color32::from_rgb(120, 170, 255)),
            egui::StrokeKind::Middle,
        );
    }
    painter.text(
        rect.left_top() + Vec2::new(8., 6.),
        egui::Align2::LEFT_TOP,
        format!("{} · {}", plane.label(), e.layer.label()),
        egui::FontId::proportional(12.),
        Color32::from_gray(190),
    );
    let facing = match plane {
        Plane::Front => "nose toward you",
        Plane::Side => "⏴ nose",
        Plane::Top => "⏷ nose",
    };
    painter.text(
        rect.right_top() + Vec2::new(-8., 6.),
        egui::Align2::RIGHT_TOP,
        facing,
        egui::FontId::proportional(11.),
        Color32::from_gray(120),
    );
    if car.mesh(e.layer).is_some_and(|m| m.triangles.is_empty()) {
        painter.text(
            rect.center_bottom() + Vec2::new(0., -28.),
            egui::Align2::CENTER_BOTTOM,
            if e.tool == Tool::Draw {
                "Click three points to draw a triangle"
            } else {
                "This layer is empty · press T and click three points to draw a triangle"
            },
            egui::FontId::proportional(13.),
            Color32::from_rgb(250, 215, 110),
        );
    }
    if response.hovered()
        && let Some(pos) = hover
    {
        let (a, b) = frame.world(pos);
        let (u, _, v, _, _) = plane.axes();
        painter.text(
            rect.left_bottom() + Vec2::new(8., -6.),
            egui::Align2::LEFT_BOTTOM,
            format!(
                "{} {:.3}  {} {:.3}",
                ["X", "Y", "Z"][u],
                a,
                ["X", "Y", "Z"][v],
                b
            ),
            egui::FontId::monospace(11.),
            Color32::from_gray(150),
        );
    }
    rect
}

impl Frame {
    fn screen_uv(&self, (a, b): (f32, f32)) -> Pos2 {
        let (_, us, _, vs, _) = self.plane.axes();
        self.uv_screen(a * us, b * vs)
    }
}

#[derive(Clone, Copy, Debug)]
pub enum Target {
    Vertex(u32),
    Triangle(usize),
}

fn start_drag(
    e: &mut CarEditor,
    frame: &Frame,
    car: &reverserally_editor_core::car_editor::Car,
    mesh: Option<&Mesh>,
    start: Pos2,
    modifiers: egui::Modifiers,
) {
    // Ctrl locks a move to one axis, so only Shift adds the grabbed item.
    let shift = modifiers.shift;
    let origin = frame.world(start);
    if e.tool == Tool::Paint {
        e.begin_gesture();
        e.drag = Some(Drag::Paint { plane: frame.plane });
        paint_at(e, frame, start);
        return;
    }
    if e.tool != Tool::Select {
        return;
    }
    if e.read_only_hd_layer() {
        return;
    }
    if let Some(mesh) = mesh
        && let Some(v) = hit_vertex(frame, mesh, start)
    {
        if shift {
            if !e.sel.vertices.insert(v) {
                e.sel.vertices.remove(&v);
            }
        } else if !e.sel.vertices.contains(&v) {
            e.sel.vertices = [v].into();
        }
        e.sel.extras.clear();
        if e.sel.vertices.is_empty() {
            return;
        }
        let ids = moving_set(e, mesh);
        let origins = ids
            .iter()
            .map(|&i| (i, mesh.vertices[i as usize]))
            .collect::<Vec<_>>();
        let pos = origins.iter().any(|(_, p)| p[0] > 1e-4);
        let neg = origins.iter().any(|(_, p)| p[0] < -1e-4);
        e.begin_gesture();
        e.drag = Some(Drag::Vertices {
            plane: frame.plane,
            origin,
            seed_sign: if mesh.vertices[v as usize][0] >= 0. {
                1.
            } else {
                -1.
            },
            mirror: e.mirror && pos && neg && frame.plane != Plane::Side,
            origins,
        });
        return;
    }
    if e.layer == Layer::Body
        && let Some(x) = hit_extra(frame, &car.record, start)
    {
        if shift {
            if !e.sel.extras.insert(x) {
                e.sel.extras.remove(&x);
            }
        } else if !e.sel.extras.contains(&x) {
            e.sel.extras = [x].into();
        }
        e.sel.vertices.clear();
        let moved: Vec<_> = e
            .sel
            .extras
            .iter()
            .map(|&x| (x, extra_position(&car.record, x)))
            .collect();
        let mut partners = vec![];
        if e.mirror {
            for &(x, _) in &moved {
                if let Extra::Wheel(i) = x {
                    let pair = Extra::Wheel(record::wheel_pair(i));
                    if !e.sel.extras.contains(&pair) {
                        partners.push((pair, extra_position(&car.record, pair), x));
                    }
                }
            }
        }
        e.begin_gesture();
        e.drag = Some(Drag::Extras {
            plane: frame.plane,
            origin,
            moved,
            partners,
        });
        return;
    }
    e.drag = Some(Drag::Box {
        plane: frame.plane,
        start,
        add: shift || modifiers.command,
    });
}

/// Keep only the larger of a move's two view components.
fn lock_axis((du, dv): (f32, f32)) -> (f32, f32) {
    if du.abs() >= dv.abs() {
        (du, 0.)
    } else {
        (0., dv)
    }
}

/// `lock` (Ctrl held) restricts a move to the view's horizontal or vertical
/// axis, whichever the pointer has moved further along.
fn update_drag(e: &mut CarEditor, frame: &Frame, drag: &Drag, pos: Pos2, lock: bool) {
    let (a, b) = frame.world(pos);
    let delta = |origin: &(f32, f32)| {
        let d = (a - origin.0, b - origin.1);
        if lock { lock_axis(d) } else { d }
    };
    match drag {
        Drag::Vertices {
            plane,
            origin,
            origins,
            seed_sign,
            mirror,
        } => {
            let (du, dv) = delta(origin);
            let layer = e.layer;
            let (plane, seed_sign, mirror) = (*plane, *seed_sign, *mirror);
            e.live(|car| {
                let mut mesh = car.mesh(layer).context("No editable mesh")?;
                move_vertices(&mut mesh, plane, origins, du, dv, seed_sign, mirror);
                car.set_mesh(layer, &mesh)
            });
        }
        Drag::Extras {
            plane,
            origin,
            moved,
            partners,
        } => {
            let (du, dv) = delta(origin);
            let (u, _, v, _, _) = plane.axes();
            e.live(|car| {
                let mut moved_now = vec![];
                for &(x, o) in moved {
                    let mut p = o;
                    p[u] = snap(o[u] + du);
                    p[v] = snap(o[v] + dv);
                    set_extra_position(&mut car.record, x, p);
                    moved_now.push((x, o, p));
                }
                for &(pair, o, source) in partners {
                    let Some(&(_, so, sp)) = moved_now.iter().find(|m| m.0 == source) else {
                        continue;
                    };
                    let mut p = o;
                    for axis in [u, v] {
                        let delta = sp[axis] - so[axis];
                        p[axis] = snap(if axis == 0 {
                            o[0] - delta
                        } else {
                            o[axis] + delta
                        });
                    }
                    set_extra_position(&mut car.record, pair, p);
                }
                Ok(())
            });
        }
        Drag::Paint { .. } => paint_at(e, frame, pos),
        Drag::Box { .. } => {}
    }
}

/// Paint the face under `pos` inside the current paint gesture.
fn paint_at(e: &mut CarEditor, frame: &Frame, pos: Pos2) {
    let (layer, color) = (e.layer, e.color);
    let Some(t) = e.mesh().and_then(|m| {
        hit_triangle(frame, &m, pos).filter(|&t| m.triangles[t].color != color.into())
    }) else {
        return;
    };
    e.live(|car| {
        let mut mesh = car.mesh(layer).context("No editable mesh")?;
        mesh.triangles[t].color = color.into();
        car.set_mesh(layer, &mesh)
    });
}

fn finish_drag(e: &mut CarEditor, frame: &Frame, drag: &Drag, pos: Option<Pos2>) {
    if let (Drag::Box { start, add, .. }, Some(pos)) = (drag, pos) {
        let r = Rect::from_two_pos(*start, pos);
        if r.width() > 3. || r.height() > 3. {
            if !add {
                e.sel.vertices.clear();
                e.sel.extras.clear();
            }
            if let Some(car) = e.current().cloned() {
                if let Some(mesh) = car.mesh(e.layer) {
                    for (i, p) in mesh.vertices.iter().enumerate() {
                        if r.contains(frame.screen(*p)) {
                            e.sel.vertices.insert(i as u32);
                        }
                    }
                }
                if e.layer == Layer::Body {
                    for (x, p, _) in extras(&car.record) {
                        if r.contains(frame.screen(p)) {
                            e.sel.extras.insert(x);
                        }
                    }
                }
            }
        }
    }
    e.drag = None;
    e.finish_gesture();
    e.after_change();
}

fn click(
    e: &mut CarEditor,
    frame: &Frame,
    car: &reverserally_editor_core::car_editor::Car,
    mesh: Option<&Mesh>,
    pos: Pos2,
    shift: bool,
) {
    let Some(mesh) = mesh else {
        return;
    };
    let cycle = e.cycle.take();
    let vertex = hit_vertex(frame, mesh, pos);
    match (e.tool, vertex) {
        (Tool::Retarget { .. } | Tool::Mirror { .. }, Some(v)) => {
            finish_vertex_pick(e, v);
            return;
        }
        (Tool::Draw, _) => return draw_click(e, frame, mesh, pos),
        (Tool::Split, _) => return split_click(e, frame, mesh, pos),
        (Tool::Paint, _) => {
            if let Some(t) = hit_triangle(frame, mesh, pos) {
                e.paint_triangles(&[t]);
            }
            return;
        }
        (Tool::Select, _) => {}
        _ => return,
    }
    if let Some(v) = vertex {
        return click_vertex(e, v, shift);
    }
    if e.layer == Layer::Body
        && let Some(x) = hit_extra(frame, &car.record, pos)
    {
        if !shift {
            e.sel.clear();
        }
        e.sel.extras.insert(x);
        return;
    }
    let hits = faces_under(frame, mesh, pos);
    let view = frame.plane.index() as u8;
    e.cycle = cycle;
    if let Some(t) = face_candidate(e, view, &hits, pos, shift) {
        e.sel.select_triangle(t, mesh, shift);
        e.cycle = Some((view, pos));
    } else if !shift {
        e.sel.clear();
    }
}

/// Complete a one-shot Re-target or Mirror pick on vertex `v`.
pub fn finish_vertex_pick(e: &mut CarEditor, v: u32) {
    match e.tool {
        Tool::Retarget { triangle, corner } => {
            e.tool = Tool::Select;
            e.edit_mesh(|m, _| m.set_corner(triangle, corner, v));
        }
        Tool::Mirror { from } => {
            e.tool = Tool::Select;
            e.edit_mesh(|m, sel| {
                m.mirror_onto(from, v)?;
                sel.vertices = [from].into();
                Ok(())
            });
        }
        _ => {}
    }
}

/// A Select-tool click on vertex `v`: select it, or toggle it with Shift.
pub fn click_vertex(e: &mut CarEditor, v: u32, shift: bool) {
    if shift {
        if !e.sel.vertices.insert(v) {
            e.sel.vertices.remove(&v);
        }
    } else {
        e.sel.vertices = [v].into();
        e.sel.extras.clear();
    }
}

fn context_menu(ui: &mut egui::Ui, e: &mut CarEditor, target: Option<Target>) {
    if e.read_only_hd_layer() {
        ui.weak("Imported geometry is read-only. Select faces to assign polygon lights.");
        return;
    }
    // The menu stays open across edits; ignore targets that no longer exist.
    let mesh = e.mesh().unwrap_or_default();
    let target = target.filter(|t| match *t {
        Target::Vertex(v) => (v as usize) < mesh.vertices.len(),
        Target::Triangle(t) => t < mesh.triangles.len(),
    });
    match target {
        Some(Target::Vertex(v)) => {
            ui.label(format!("Vertex {}", v + 1));
            let active = e
                .sel
                .active
                .and_then(|t| mesh.triangles.get(t).map(|tri| (t, tri.v)));
            if let Some((t, corners)) = active
                && let Some(corner) = corners.iter().position(|&c| c == v)
            {
                if ui.button("Unfold a new vertex from this corner").clicked() {
                    ui.close();
                    unfold(e, t, corner);
                }
                if ui.button("Point this corner at another vertex…").clicked() {
                    ui.close();
                    e.set_tool(Tool::Retarget {
                        triangle: t,
                        corner,
                    });
                }
            }
            if ui.button("Mirror onto another vertex…").clicked() {
                ui.close();
                e.sel.vertices = [v].into();
                e.set_tool(Tool::Mirror { from: v });
            }
            if ui.button("Delete vertex and its faces").clicked() {
                ui.close();
                e.sel.clear();
                e.sel.vertices = [v].into();
                delete_vertices(e);
            }
        }
        Some(Target::Triangle(t)) => {
            ui.label(format!("Triangle {}", t + 1));
            if e.layer != Layer::Shadow && ui.button("Paint with current colour").clicked() {
                ui.close();
                let ids = e.sel.triangle_list();
                e.paint_triangles(&ids);
            }
            if ui.button("Duplicate").clicked() {
                ui.close();
                duplicate_selected(e);
            }
            if ui.button("Flip").clicked() {
                ui.close();
                flip_selected(e);
            }
            if ui.button("Delete").clicked() {
                ui.close();
                delete_selected(e);
            }
        }
        None => {
            if ui.button("Draw triangle (T)").clicked() {
                ui.close();
                e.set_tool(Tool::Draw);
            }
            if ui.button("Fit views to car").clicked() {
                ui.close();
                e.ortho = [None; 3];
            }
        }
    }
}

/// Draw tool: add a corner; the third one makes the triangle.
fn draw_click(e: &mut CarEditor, frame: &Frame, mesh: &Mesh, pos: Pos2) {
    let corner = match hit_vertex(frame, mesh, pos) {
        Some(v) => Corner::Vertex(v),
        None => {
            let (u, _, v, _, depth) = frame.plane.axes();
            let (a, b) = frame.world(pos);
            let mut p = [0.; 3];
            p[u] = snap(a);
            p[v] = snap(b);
            p[depth] = snap(draft_depth(e, mesh, depth));
            Corner::Point(p)
        }
    };
    add_draft_corner(e, mesh, corner, frame.plane.toward_vector());
}
/// Place a Draw corner; the third makes the triangle, facing `toward`. The
/// corners stay placed when the triangle is refused, except the last.
pub fn add_draft_corner(e: &mut CarEditor, mesh: &Mesh, corner: Corner, toward: [f32; 3]) {
    let at = corner_position(mesh, &corner);
    if e.draft.iter().any(|c| corner_position(mesh, c) == at) {
        return e.notice("That point is already a corner of this triangle");
    }
    e.draft.push(corner);
    if e.draft.len() < 3 {
        return;
    }
    let corners = [e.draft[0], e.draft[1], e.draft[2]];
    let (layer, mirror, color) = (e.layer, e.mirror, e.color);
    let done = e.edit_mesh(|m, sel| {
        let added = m.draw_triangle(layer, corners, Some(toward), mirror, color)?;
        sel.clear();
        sel.vertices = added.iter().flat_map(|&t| m.triangles[t].v).collect();
        sel.triangles = added.iter().copied().collect();
        sel.active = added.first().copied();
        Ok(())
    });
    if done {
        e.draft.clear();
    } else {
        e.draft.pop();
    }
}
fn corner_position(mesh: &Mesh, corner: &Corner) -> Option<[f32; 3]> {
    mesh.corner_position(corner)
}
/// Depth for a new point: the previous corner's, else the active triangle's
/// or selection's average, else the centre plane.
fn draft_depth(e: &CarEditor, mesh: &Mesh, axis: usize) -> f32 {
    if let Some(p) = e.draft.last().and_then(|c| corner_position(mesh, c)) {
        return p[axis];
    }
    let ids: Vec<u32> = match e.sel.active.and_then(|t| mesh.triangles.get(t)) {
        Some(t) => t.v.to_vec(),
        None => e.sel.vertices.iter().copied().collect(),
    };
    let depths: Vec<f32> = ids
        .iter()
        .filter_map(|&v| mesh.vertices.get(v as usize))
        .map(|p| p[axis])
        .collect();
    if depths.is_empty() {
        0.
    } else {
        depths.iter().sum::<f32>() / depths.len() as f32
    }
}

/// Add-vertex tool: split the clicked edge (and its mirror) at the middle.
fn split_click(e: &mut CarEditor, frame: &Frame, mesh: &Mesh, pos: Pos2) {
    let Some((a, b)) = hit_edge(frame, mesh, pos) else {
        return e.notice("Click on an edge between two vertices");
    };
    let mirrored = if e.mirror {
        mirror_edge(mesh, a, b)
    } else {
        None
    };
    let layer = e.layer;
    e.edit_mesh(|m, sel| {
        let mut new = vec![m.split_edge(layer, a, b)?];
        if let Some((c, d)) = mirrored {
            new.push(m.split_edge(layer, c, d)?);
        }
        sel.clear();
        sel.vertices = new.into_iter().collect();
        Ok(())
    });
}

/// While the typed-triangle form is open, outline the triangle it would add.
pub fn typed_overlay(
    painter: &egui::Painter,
    mesh: &Mesh,
    e: &CarEditor,
    project: impl Fn([f32; 3]) -> Option<Pos2>,
) {
    if !e.typed.open {
        return;
    }
    let points: Option<Vec<Pos2>> = e
        .typed
        .corners()
        .iter()
        .map(|c| mesh.corner_position(c).and_then(&project))
        .collect();
    let Some(points) = points else { return };
    let accent = Color32::from_rgb(110, 220, 255);
    painter.add(Shape::convex_polygon(
        ordered(points.clone()),
        Color32::from_rgba_unmultiplied(110, 220, 255, 40),
        Stroke::NONE,
    ));
    painter.add(Shape::closed_line(points.clone(), Stroke::new(1.5, accent)));
    for (i, p) in points.into_iter().enumerate() {
        painter.circle(
            p,
            7.,
            Color32::from_rgb(20, 60, 80),
            Stroke::new(1.5, accent),
        );
        painter.text(
            p,
            egui::Align2::CENTER_CENTER,
            ["A", "B", "C"][i],
            egui::FontId::proportional(10.),
            Color32::WHITE,
        );
    }
}

/// Highlights for the active tool under the pointer.
fn tool_overlay(
    painter: &egui::Painter,
    frame: &Frame,
    mesh: &Mesh,
    e: &CarEditor,
    pointer: Option<Pos2>,
    palette: &[[u8; 3]],
) {
    let accent = Color32::from_rgb(110, 220, 255);
    match e.tool {
        Tool::Draw => {
            let mut points: Vec<Pos2> = e
                .draft
                .iter()
                .filter_map(|c| corner_position(mesh, c))
                .map(|p| frame.screen(p))
                .collect();
            let placed = points.len();
            if let Some(pos) = pointer {
                let snapped = hit_vertex(frame, mesh, pos)
                    .map_or(pos, |v| frame.screen(mesh.vertices[v as usize]));
                points.push(snapped);
            }
            if points.len() == 3 {
                painter.add(Shape::convex_polygon(
                    ordered(points.clone()),
                    Color32::from_rgba_unmultiplied(110, 220, 255, 40),
                    Stroke::NONE,
                ));
            }
            if points.len() >= 2 {
                let stroke = Stroke::new(1.5, accent);
                if points.len() == 3 {
                    painter.add(Shape::closed_line(points.clone(), stroke));
                } else {
                    painter.add(Shape::line(points.clone(), stroke));
                }
            }
            for (i, p) in points.iter().enumerate() {
                if i < placed {
                    painter.circle(
                        *p,
                        5.,
                        Color32::from_rgb(20, 60, 80),
                        Stroke::new(2., accent),
                    );
                } else {
                    painter.circle_stroke(*p, 5., Stroke::new(1., accent));
                }
            }
        }
        Tool::Split => {
            if let Some((a, b)) = pointer.and_then(|pos| hit_edge(frame, mesh, pos)) {
                let mut edges = vec![((a, b), accent)];
                if e.mirror
                    && let Some(m) = mirror_edge(mesh, a, b)
                {
                    edges.push((m, accent.gamma_multiply(0.5)));
                }
                for ((a, b), color) in edges {
                    let (pa, pb) = (mesh.vertices[a as usize], mesh.vertices[b as usize]);
                    let (sa, sb) = (frame.screen(pa), frame.screen(pb));
                    painter.line_segment([sa, sb], Stroke::new(3., color));
                    let mid: [f32; 3] = std::array::from_fn(|k| (pa[k] + pb[k]) / 2.);
                    painter.circle(
                        frame.screen(mid),
                        5.,
                        Color32::from_rgb(20, 60, 80),
                        Stroke::new(2., color),
                    );
                }
            }
        }
        Tool::Paint => {
            if let Some(t) = pointer.and_then(|pos| hit_triangle(frame, mesh, pos)) {
                let p: Vec<Pos2> = mesh.triangles[t]
                    .v
                    .iter()
                    .map(|&v| frame.screen(mesh.vertices[v as usize]))
                    .collect();
                let fill = color32(palette[usize::from(e.color)]);
                painter.add(Shape::convex_polygon(
                    ordered(p.clone()),
                    fill,
                    Stroke::NONE,
                ));
                painter.add(Shape::closed_line(p, Stroke::new(2., Color32::WHITE)));
            }
        }
        _ => {}
    }
}
/// The screen winding filled faces use (see `draw_mesh`).
fn ordered(mut p: Vec<Pos2>) -> Vec<Pos2> {
    let area = (p[1].x - p[0].x) * (p[2].y - p[0].y) - (p[2].x - p[0].x) * (p[1].y - p[0].y);
    if area < 0. {
        p.reverse();
    }
    p
}

fn draw_grid(painter: &egui::Painter, frame: &Frame) {
    let r = frame.rect;
    let (a0, b0) = frame.world(r.left_bottom());
    let (a1, b1) = frame.world(r.right_top());
    let (_, us, _, vs, _) = frame.plane.axes();
    let (umin, umax) = ((a0 * us).min(a1 * us), (a0 * us).max(a1 * us));
    let (vmin, vmax) = ((b0 * vs).min(b1 * vs), (b0 * vs).max(b1 * vs));
    let step = if frame.ortho.zoom > 250. { 0.1 } else { 0.5 };
    let line = |value: f32| {
        let major = (value - value.round()).abs() < 1e-4;
        if value.abs() < 1e-4 {
            Stroke::new(1., Color32::from_gray(95))
        } else if major {
            Stroke::new(1., Color32::from_gray(58))
        } else {
            Stroke::new(1., Color32::from_gray(42))
        }
    };
    let mut u = (umin / step).floor() * step;
    while u <= umax {
        painter.line_segment(
            [frame.uv_screen(u, vmin), frame.uv_screen(u, vmax)],
            line(u),
        );
        u += step;
    }
    let mut v = (vmin / step).floor() * step;
    while v <= vmax {
        painter.line_segment(
            [frame.uv_screen(umin, v), frame.uv_screen(umax, v)],
            line(v),
        );
        v += step;
    }
}

fn draw_edges(painter: &egui::Painter, frame: &Frame, mesh: &Mesh, stroke: Stroke) {
    for t in &mesh.triangles {
        let p = t.v.map(|v| frame.screen(mesh.vertices[v as usize]));
        painter.add(Shape::closed_line(p.to_vec(), stroke));
    }
}

fn draw_mesh(
    painter: &egui::Painter,
    frame: &Frame,
    mesh: &Mesh,
    e: &CarEditor,
    palette: &[[u8; 3]],
) {
    let mut order: Vec<usize> = (0..mesh.triangles.len()).collect();
    let depth = |i: usize| {
        mesh.triangles[i]
            .v
            .iter()
            .map(|&v| frame.depth(mesh.vertices[v as usize]))
            .sum::<f32>()
    };
    order.sort_by(|&a, &b| depth(a).total_cmp(&depth(b)));
    let alpha = (e.fill_opacity * 255.) as u8;
    let selected = e.sel.triangle_list();
    for i in order {
        let t = mesh.triangles[i];
        let mut p =
            t.v.map(|v| frame.screen(mesh.vertices[v as usize]))
                .to_vec();
        let area = (p[1].x - p[0].x) * (p[2].y - p[0].y) - (p[2].x - p[0].x) * (p[1].y - p[0].y);
        if area < 0. {
            p.reverse();
        }
        let base = if e.layer == Layer::Shadow {
            [20, 20, 24]
        } else {
            t.color.rgb(palette)
        };
        let fill = Color32::from_rgba_unmultiplied(base[0], base[1], base[2], alpha);
        if area.abs() > 0.5 {
            painter.add(Shape::convex_polygon(p.clone(), fill, Stroke::NONE));
        }
        let stroke = if e.sel.active == Some(i) {
            Stroke::new(2.5, Color32::from_rgb(255, 150, 40))
        } else if selected.contains(&i) {
            Stroke::new(2., Color32::from_rgb(250, 220, 80))
        } else if mesh.degenerate(i) {
            Stroke::new(1.5, Color32::from_rgb(235, 90, 80))
        } else {
            Stroke::new(1., Color32::from_rgba_unmultiplied(220, 228, 240, 150))
        };
        painter.add(Shape::closed_line(p, stroke));
    }
    let used = mesh.used_vertices();
    let dense = mesh.vertices.len() > 600;
    for (i, v) in mesh.vertices.iter().enumerate() {
        let pos = frame.screen(*v);
        if !frame.rect.contains(pos) {
            continue;
        }
        let selected = e.sel.vertices.contains(&(i as u32));
        let color = if selected {
            Color32::from_rgb(255, 225, 70)
        } else if !used[i] {
            Color32::from_rgb(235, 90, 80)
        } else {
            Color32::from_rgb(130, 200, 255)
        };
        let radius = if dense && !selected { 2. } else { 3.5 };
        painter.circle_filled(pos, radius, color);
        if e.hover == Some(i as u32) {
            painter.circle_stroke(pos, 6., Stroke::new(1.5, Color32::WHITE));
        }
    }
}

fn draw_extras(
    painter: &egui::Painter,
    frame: &Frame,
    r: &reverserally_engine::physics::records::Definition,
    e: &CarEditor,
    palette: &[[u8; 3]],
) {
    for (x, p, radius) in extras(r) {
        let selected = e.sel.extras.contains(&x);
        let center = frame.screen(p);
        let (fill, stroke) = match x {
            Extra::Wheel(_) => (
                Color32::from_rgba_unmultiplied(10, 12, 14, 90),
                Color32::from_gray(150),
            ),
            Extra::Head => {
                let c = palette[reverserally_visual::car_visual::HEAD_SLOT];
                (
                    Color32::from_rgba_unmultiplied(c[0], c[1], c[2], 90),
                    color32(c),
                )
            }
        };
        painter.circle(
            center,
            (radius * frame.ortho.zoom).max(2.),
            fill,
            Stroke::new(
                if selected { 2.5 } else { 1. },
                if selected {
                    Color32::from_rgb(255, 225, 70)
                } else {
                    stroke
                },
            ),
        );
        painter.circle_filled(
            center,
            2.5,
            if selected {
                Color32::from_rgb(255, 225, 70)
            } else {
                stroke
            },
        );
    }
}

/// In the HD layer, each wheel with its own HD radius as HD draws it: the
/// hub raised so the tyre keeps the SD wheel's ground contact.
fn draw_hd_wheels(painter: &egui::Painter, frame: &Frame, car: &Car) {
    let stroke = Stroke::new(1.5, Color32::from_rgb(120, 200, 255));
    for (i, radius) in car.hd_wheel_radii().into_iter().enumerate() {
        let w = record::wheel(&car.record, i);
        let Some(radius) = radius.filter(|_| w.radius > 0.) else {
            continue;
        };
        let [x, y, z] = w.position;
        let center = frame.screen([x, y + radius - w.radius, z]);
        painter.circle_stroke(center, (radius * frame.ortho.zoom).max(2.), stroke);
    }
}

// Commands shared by shortcuts, context menus and the inspector.

/// Delete selected triangles, or else selected vertices and their faces.
pub fn delete_selected(e: &mut CarEditor) {
    let ids = e.sel.triangle_list();
    if ids.is_empty() {
        if !e.sel.vertices.is_empty() {
            return delete_vertices(e);
        }
        return e.notice("Select faces or vertices to delete");
    }
    e.edit_mesh(|m, sel| {
        let map = m.delete_triangles(&ids);
        sel.remap(&map);
        sel.triangles.clear();
        sel.active = None;
        Ok(())
    });
}
pub fn delete_vertices(e: &mut CarEditor) {
    let ids: Vec<u32> = e.sel.vertices.iter().copied().collect();
    if ids.is_empty() {
        return e.notice("Select vertices to delete");
    }
    e.edit_mesh(|m, sel| {
        m.delete_vertices(&ids);
        sel.clear();
        Ok(())
    });
}
/// Replace a corner with a vertex unfolded across the opposite edge.
pub fn unfold(e: &mut CarEditor, triangle: usize, corner: usize) {
    let layer = e.layer;
    e.edit_mesh(|m, sel| {
        let new = m.new_vertex_at_corner(layer, triangle, corner)?;
        sel.vertices = [new].into();
        Ok(())
    });
}
pub fn flip_selected(e: &mut CarEditor) {
    let ids = e.sel.triangle_list();
    if ids.is_empty() {
        return e.notice("Select triangles to flip");
    }
    e.edit_mesh(|m, _| {
        m.flip(&ids);
        Ok(())
    });
}
pub fn duplicate_selected(e: &mut CarEditor) {
    let ids = e.sel.triangle_list();
    if ids.is_empty() {
        return e.notice("Select triangles to duplicate");
    }
    let layer = e.layer;
    e.edit_mesh(|m, sel| {
        let mut new = vec![];
        for &i in &ids {
            new.push(m.duplicate_triangle(layer, i)?);
        }
        sel.triangles = new.iter().copied().collect();
        sel.active = new.last().copied();
        Ok(())
    });
}
pub fn add_triangle(e: &mut CarEditor) {
    let layer = e.layer;
    let color = e.color;
    let selected: Vec<u32> = e.sel.vertices.iter().copied().collect();
    let active = e.sel.active;
    e.edit_mesh(|m, sel| {
        let i = m.add_triangle(layer, &selected, active, color)?;
        sel.select_triangle(i, m, false);
        Ok(())
    });
}
/// Add the Selection tab's typed triangle, facing away from the body's middle.
pub fn add_typed_triangle(e: &mut CarEditor) {
    let Some(mesh) = e.mesh() else { return };
    let corners = e.typed.corners();
    let points: Option<Vec<[f32; 3]>> = corners.iter().map(|c| mesh.corner_position(c)).collect();
    let toward = points
        .and_then(|p| <[[f32; 3]; 3]>::try_from(p).ok())
        .and_then(|p| mesh.away_from_middle(&p));
    let (layer, mirror, color) = (e.layer, e.mirror, e.color);
    e.edit_mesh(|m, sel| {
        let added = m.draw_triangle(layer, corners, toward, mirror, color)?;
        sel.clear();
        sel.vertices = added.iter().flat_map(|&t| m.triangles[t].v).collect();
        sel.triangles = added.iter().copied().collect();
        sel.active = added.first().copied();
        Ok(())
    });
}
pub fn new_vertex_at_hover(e: &mut CarEditor) {
    let (Some(t), Some(v)) = (e.sel.active, e.hover.or_else(|| single(&e.sel.vertices))) else {
        return e.notice("Hover a corner of the active triangle");
    };
    let Some(corner) = e.mesh().and_then(|m| {
        m.triangles
            .get(t)
            .and_then(|tri| tri.v.iter().position(|&c| c == v))
    }) else {
        return e.notice("Hover a corner of the active triangle");
    };
    unfold(e, t, corner);
}
pub fn start_retarget(e: &mut CarEditor) {
    let Some(t) = e.sel.active else {
        return e.notice("Select a triangle first");
    };
    let Some(tri) = e.mesh().and_then(|m| m.triangles.get(t).copied()) else {
        return;
    };
    let corner = e
        .hover
        .and_then(|v| tri.v.iter().position(|&c| c == v))
        .unwrap_or(0);
    e.tool = Tool::Retarget {
        triangle: t,
        corner,
    };
}
pub fn start_mirror(e: &mut CarEditor) {
    match single(&e.sel.vertices) {
        Some(from) => e.tool = Tool::Mirror { from },
        None => e.notice("Select exactly one vertex to mirror"),
    }
}
pub fn select_all(e: &mut CarEditor) {
    if let Some(m) = e.mesh() {
        e.sel.vertices = (0..m.vertices.len() as u32).collect();
    }
}
fn single(set: &std::collections::BTreeSet<u32>) -> Option<u32> {
    (set.len() == 1).then(|| *set.iter().next().unwrap())
}

pub fn nudge(e: &mut CarEditor, key: KeyCode, coarse: bool) {
    let step = if coarse { 0.05 } else { 0.005 };
    let plane = e.last_plane;
    let (_, us, _, vs, _) = plane.axes();
    let (du, dv) = match key {
        KeyCode::ArrowRight => (step * us, 0.),
        KeyCode::ArrowLeft => (-step * us, 0.),
        KeyCode::ArrowUp => (0., step * vs),
        KeyCode::ArrowDown => (0., -step * vs),
        _ => return,
    };
    if !e.sel.vertices.is_empty() {
        let Some(mesh) = e.mesh() else { return };
        let ids = moving_set(e, &mesh);
        let origins: Vec<_> = ids
            .iter()
            .map(|&i| (i, mesh.vertices[i as usize]))
            .collect();
        let pos = origins.iter().any(|(_, p)| p[0] > 1e-4);
        let neg = origins.iter().any(|(_, p)| p[0] < -1e-4);
        let mirror = e.mirror && pos && neg && plane != Plane::Side;
        let seed = single(&e.sel.vertices)
            .or(e.sel.vertices.iter().next().copied())
            .map_or(1., |v| {
                if mesh.vertices[v as usize][0] >= 0. {
                    1.
                } else {
                    -1.
                }
            });
        e.edit_mesh(|m, _| {
            move_vertices(m, plane, &origins, du, dv, seed, mirror);
            Ok(())
        });
    } else if !e.sel.extras.is_empty() && e.layer == Layer::Body {
        let (u, _, v, _, _) = plane.axes();
        let selected: Vec<Extra> = e.sel.extras.iter().copied().collect();
        let mirror = e.mirror;
        e.edit_car(|car| {
            for &x in &selected {
                let mut p = extra_position(&car.record, x);
                p[u] = snap(p[u] + du);
                p[v] = snap(p[v] + dv);
                set_extra_position(&mut car.record, x, p);
                if mirror && let Extra::Wheel(i) = x {
                    let pair = Extra::Wheel(record::wheel_pair(i));
                    if !selected.contains(&pair) {
                        let mut q = extra_position(&car.record, pair);
                        q[u] = snap(if u == 0 { q[0] - du } else { q[u] + du });
                        q[v] = snap(q[v] + dv);
                        set_extra_position(&mut car.record, pair, q);
                    }
                }
            }
            Ok(())
        });
    }
}
