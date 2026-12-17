//! Garage view: every car in the pack as a thumbnail, with reordering,
//! multi-selection and a side-by-side handling comparison.
use super::{CarEditor, View};
use bevy_egui::egui::{self, Color32, RichText, Sense, Vec2};
use reverserally_editor_core::car_editor::{Car, Hd, problems, record};
use reverserally_engine::assets::visual::Palette;
use std::{
    collections::HashMap,
    hash::{Hash, Hasher},
    sync::Arc,
    thread::JoinHandle,
};

const TILE: f32 = 150.;
const MAX_JOBS: usize = 4;
const MAX_COMPARED: usize = 8;

type Thumbnail = anyhow::Result<egui::ColorImage>;

#[derive(Default)]
pub struct Garage {
    thumbs: HashMap<u64, (u64, egui::TextureHandle)>,
    failed: HashMap<u64, (u64, String)>,
    jobs: Vec<(u64, u64, JoinHandle<Thumbnail>)>,
}
impl Garage {
    pub fn clear(&mut self) {
        self.thumbs.clear();
        self.failed.clear();
    }
    pub fn poll(&mut self, ctx: &egui::Context) {
        let mut i = 0;
        while i < self.jobs.len() {
            if !self.jobs[i].2.is_finished() {
                i += 1;
                continue;
            }
            let (id, key, job) = self.jobs.swap_remove(i);
            match job
                .join()
                .unwrap_or_else(|_| Err(anyhow::anyhow!("Thumbnail worker stopped")))
            {
                Ok(image) => {
                    let texture = ctx.load_texture(
                        format!("car-thumb-{id}"),
                        image,
                        egui::TextureOptions::LINEAR,
                    );
                    self.thumbs.insert(id, (key, texture));
                    self.failed.remove(&id);
                }
                Err(e) => {
                    self.failed.insert(id, (key, format!("{e:#}")));
                }
            }
            ctx.request_repaint();
        }
    }
    fn request(&mut self, car: &Car, key: u64, colors: [[u8; 3]; 2], palette: &Palette) {
        let current = self.thumbs.get(&car.id).map(|t| t.0) == Some(key)
            || self.failed.get(&car.id).map(|f| f.0) == Some(key)
            || self.jobs.iter().any(|j| j.0 == car.id && j.1 == key);
        if current || self.jobs.len() >= MAX_JOBS {
            return;
        }
        let record = car.record.clone();
        let hd = car.hd_model();
        let palette = palette.clone();
        self.jobs.push((
            car.id,
            key,
            std::thread::spawn(move || {
                let player = reverserally_engine::session::Driver {
                    definition: record.raw.to_vec(),
                    car_index: 0,
                    primary_color: Some(colors[0]),
                    secondary_color: Some(colors[1]),
                    hd_model: hd.as_deref().cloned(),
                    ..Default::default()
                };
                let value = reverserally_engine::assets::visual::car(
                    &player,
                    &palette,
                    "editor-thumbnail",
                )?;
                let asset = reverserally_visual::car_visual::Asset::from(value);
                let image = asset.preview_image();
                let size = image.texture_descriptor.size;
                let data = image
                    .data
                    .ok_or_else(|| anyhow::anyhow!("Empty thumbnail"))?;
                Ok(egui::ColorImage::from_rgba_unmultiplied(
                    [size.width as usize, size.height as usize],
                    &data,
                ))
            }),
        ));
    }
}

fn key(car: &Car, colors: [[u8; 3]; 2]) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    car.record.raw.hash(&mut h);
    colors.hash(&mut h);
    match &car.hd {
        None => 0u8.hash(&mut h),
        Some(Hd::Authored(a)) => {
            1u8.hash(&mut h);
            a.ordered_faces.hash(&mut h);
            a.smooth.hash(&mut h);
            for n in &a.normals {
                n.map(f32::to_bits).hash(&mut h);
            }
            a.mesh.triangles.hash(&mut h);
            for v in &a.mesh.vertices {
                v.map(f32::to_bits).hash(&mut h);
            }
            (a.wheel_style as u8).hash(&mut h);
            for r in car
                .hd_wheel_radii()
                .into_iter()
                .chain(car.hd_wheel_widths())
            {
                r.map(f32::to_bits).hash(&mut h);
            }
            car.hd_wheel_rim()
                .map(|r| {
                    (
                        r.style as u8,
                        r.size.to_bits(),
                        r.color,
                        r.hole.map(f32::to_bits),
                    )
                })
                .hash(&mut h);
        }
        Some(Hd::Imported(m)) => {
            2u8.hash(&mut h);
            (Arc::as_ptr(&m.model) as usize).hash(&mut h);
        }
    }
    h.finish()
}

pub fn show(ui: &mut egui::Ui, e: &mut CarEditor) {
    let Some(doc) = e.document().cloned() else {
        return;
    };
    let problems: HashMap<u64, (usize, usize)> = e
        .problems
        .as_ref()
        .map(|p| {
            let mut m: HashMap<u64, (usize, usize)> = HashMap::new();
            for problem in &p.list {
                if let Some(id) = problem.car {
                    let entry = m.entry(id).or_default();
                    if problem.severity == problems::Severity::Error {
                        entry.0 += 1;
                    } else {
                        entry.1 += 1;
                    }
                }
            }
            m
        })
        .unwrap_or_default();
    ui.horizontal(|ui| {
        ui.strong(format!("{} cars", doc.cars.len()));
        ui.label(format!("· {} selected", e.picked.len()));
        if ui.button("Select all").clicked() {
            e.picked = doc.cars.iter().map(|c| c.id).collect();
        }
        if ui.button("Clear").clicked() {
            e.picked.clear();
        }
        let ids: Vec<u64> = e.picked.iter().copied().collect();
        if ui
            .add_enabled(!ids.is_empty(), egui::Button::new("Delete selected"))
            .clicked()
        {
            e.edit(|d, _, _, _| d.delete_cars(&ids));
        }
        if ui
            .add_enabled(!ids.is_empty(), egui::Button::new("Duplicate selected"))
            .clicked()
        {
            e.edit(|d, _, _, _| {
                let copies: Vec<Car> = d
                    .cars
                    .iter()
                    .filter(|c| ids.contains(&c.id))
                    .map(Car::duplicate)
                    .collect();
                let at = d.cars.len();
                d.insert_cars(at, copies)
            });
        }
        ui.weak("Drag tiles to reorder · double-click to edit");
    });
    ui.separator();
    let palette = e.palette.clone();
    let compare = e.picked.len() >= 2;
    let grid_height = if compare {
        ui.available_height() * 0.55
    } else {
        ui.available_height()
    };
    let mut clicked: Option<(u64, bool, bool)> = None;
    let mut moved: Option<(u64, u64)> = None;
    egui::ScrollArea::vertical()
        .id_salt("garage_grid")
        .max_height(grid_height)
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::splat(8.);
                for (i, car) in doc.cars.iter().enumerate() {
                    let k = key(car, e.colors);
                    if let Some(p) = &palette {
                        e.garage.request(car, k, e.colors, p);
                    }
                    let (rect, response) = ui
                        .allocate_exact_size(Vec2::new(TILE, TILE + 34.), Sense::click_and_drag());
                    let picked = e.picked.contains(&car.id);
                    let current = car.id == e.car;
                    let fill = if picked {
                        Color32::from_rgb(52, 70, 98)
                    } else {
                        Color32::from_rgb(36, 41, 50)
                    };
                    let painter = ui.painter_at(rect);
                    painter.rect_filled(rect, 6., fill);
                    if current {
                        painter.rect_stroke(
                            rect,
                            6.,
                            egui::Stroke::new(2., Color32::from_rgb(255, 170, 60)),
                            egui::StrokeKind::Inside,
                        );
                    }
                    if response
                        .dnd_hover_payload::<u64>()
                        .is_some_and(|p| *p != car.id)
                    {
                        painter.rect_stroke(
                            rect,
                            6.,
                            egui::Stroke::new(2., Color32::from_rgb(120, 200, 255)),
                            egui::StrokeKind::Inside,
                        );
                        painter.line_segment(
                            [rect.left_top(), rect.left_bottom()],
                            egui::Stroke::new(4., Color32::from_rgb(120, 200, 255)),
                        );
                    }
                    let image_rect = egui::Rect::from_min_size(
                        rect.min + Vec2::splat(4.),
                        Vec2::splat(TILE - 8.),
                    );
                    match (e.garage.thumbs.get(&car.id), e.garage.failed.get(&car.id)) {
                        (Some((_, texture)), _) => {
                            painter.image(
                                texture.id(),
                                image_rect,
                                egui::Rect::from_min_max(egui::pos2(0., 0.), egui::pos2(1., 1.)),
                                Color32::WHITE,
                            );
                        }
                        (None, Some((_, error))) => {
                            painter.text(
                                image_rect.center(),
                                egui::Align2::CENTER_CENTER,
                                "No preview",
                                egui::FontId::proportional(12.),
                                Color32::GRAY,
                            );
                            response.clone().on_hover_text(error);
                        }
                        _ => {
                            painter.text(
                                image_rect.center(),
                                egui::Align2::CENTER_CENTER,
                                "…",
                                egui::FontId::proportional(18.),
                                Color32::GRAY,
                            );
                        }
                    }
                    painter.text(
                        egui::pos2(rect.left() + 8., rect.bottom() - 26.),
                        egui::Align2::LEFT_TOP,
                        format!("{}. {}", i + 1, car.name().trim()),
                        egui::FontId::proportional(13.),
                        Color32::from_gray(235),
                    );
                    let mut badges = vec![];
                    match &car.hd {
                        Some(Hd::Authored(_)) => {
                            badges.push(("HD", Color32::from_rgb(120, 200, 255)))
                        }
                        Some(Hd::Imported(_)) => {
                            badges.push(("HD GLB", Color32::from_rgb(120, 200, 255)))
                        }
                        None => {}
                    }
                    if let Some(&(errors, warnings)) = problems.get(&car.id) {
                        if errors > 0 {
                            badges.push(("⛔", Color32::from_rgb(235, 95, 85)));
                        } else if warnings > 0 {
                            badges.push(("⚠", Color32::from_rgb(235, 185, 80)));
                        }
                    }
                    let mut x = rect.right() - 8.;
                    for (text, color) in badges.iter().rev() {
                        let galley = painter.layout_no_wrap(
                            text.to_string(),
                            egui::FontId::proportional(11.),
                            *color,
                        );
                        x -= galley.size().x;
                        painter.galley(egui::pos2(x, rect.bottom() - 25.), galley, *color);
                        x -= 6.;
                    }
                    if response.drag_started() {
                        response.dnd_set_drag_payload(car.id);
                    }
                    if let Some(source) = response.dnd_release_payload::<u64>()
                        && *source != car.id
                    {
                        moved = Some((*source, car.id));
                    }
                    if response.double_clicked() {
                        e.select_car(car.id);
                        e.view = View::Edit;
                    } else if response.clicked() {
                        let m = ui.input(|i| i.modifiers);
                        clicked = Some((car.id, m.command, m.shift));
                    }
                }
            });
        });
    if let Some((id, toggle, range)) = clicked {
        if toggle {
            if !e.picked.insert(id) {
                e.picked.remove(&id);
            }
        } else if range && e.document().is_some() {
            let order: Vec<u64> = doc.cars.iter().map(|c| c.id).collect();
            let a = order.iter().position(|&c| c == e.car).unwrap_or(0);
            let b = order.iter().position(|&c| c == id).unwrap_or(0);
            e.picked.extend(&order[a.min(b)..=a.max(b)]);
        } else {
            e.picked = [id].into();
        }
        e.select_car(id);
    }
    if let Some((source, before)) = moved {
        let ids: Vec<u64> = if e.picked.contains(&source) {
            e.picked.iter().copied().collect()
        } else {
            vec![source]
        };
        if !ids.contains(&before) {
            e.edit(|d, _, _, _| {
                d.move_cars(&ids, Some(before));
                Ok(())
            });
        }
    }
    if compare {
        ui.separator();
        comparison(ui, e, &doc.cars);
    }
}

fn comparison(ui: &mut egui::Ui, e: &CarEditor, cars: &[Car]) {
    let chosen: Vec<&Car> = cars
        .iter()
        .filter(|c| e.picked.contains(&c.id))
        .take(MAX_COMPARED)
        .collect();
    ui.horizontal(|ui| {
        ui.strong("Comparison");
        ui.weak("Values that differ from the first selected car are highlighted.");
    });
    let mut rows: Vec<(String, Vec<String>, Vec<f32>)> = vec![];
    let mut add = |label: String, values: Vec<f32>| {
        rows.push((
            label,
            values.iter().map(|v| format!("{v:.3}")).collect(),
            values,
        ));
    };
    for field in record::Field::all() {
        let label = match field {
            record::Field::Performance(_) => field.label().to_owned(),
            record::Field::Grip(_) => format!("Grip · {}", field.label()),
            record::Field::Slowdown(_) => format!("Slowdown · {}", field.label()),
        };
        add(
            label,
            chosen
                .iter()
                .map(|c| record::field(&c.record, field))
                .collect(),
        );
    }
    for (axis, name) in ["X", "Y", "Z"].iter().enumerate() {
        add(
            format!("Collision box {name}"),
            chosen
                .iter()
                .map(|c| record::hitbox(&c.record)[axis])
                .collect(),
        );
    }
    for (i, name) in record::WHEELS.iter().enumerate() {
        add(
            format!("{name} wheel radius"),
            chosen
                .iter()
                .map(|c| record::wheel(&c.record, i).radius)
                .collect(),
        );
    }
    add(
        "SD triangles".into(),
        chosen
            .iter()
            .map(|c| record::body(&c.record).triangles.len() as f32)
            .collect(),
    );
    add(
        "Shadow vertices".into(),
        chosen
            .iter()
            .map(|c| record::shadow(&c.record).vertices.len() as f32)
            .collect(),
    );
    egui::ScrollArea::both()
        .id_salt("garage_compare")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            egui::Grid::new("garage_compare_grid")
                .striped(true)
                .min_col_width(70.)
                .show(ui, |ui| {
                    ui.label("");
                    for car in &chosen {
                        ui.strong(car.name().trim().to_owned());
                    }
                    ui.end_row();
                    for (label, text, values) in &rows {
                        ui.label(label);
                        for (i, t) in text.iter().enumerate() {
                            let differs = i > 0 && values[i].to_bits() != values[0].to_bits();
                            if differs {
                                ui.label(
                                    RichText::new(t)
                                        .color(Color32::from_rgb(255, 200, 90))
                                        .strong(),
                                );
                            } else {
                                ui.label(t);
                            }
                        }
                        ui.end_row();
                    }
                });
        });
}
