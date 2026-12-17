//! Car loading, editor-only controls and read-only native pose overlays.
use bevy_egui::egui::{self, Color32, Pos2};
use reverserally_editor_core::track_editor::{
    Document,
    simulation::{self, Driver, Pose, Request, Reset, Update, Worker},
};
use reverserally_engine::assets::{
    car::{self, Car},
    records::read_bounded,
};
use std::{
    path::PathBuf,
    sync::Arc,
    thread::JoinHandle,
    time::{Duration, Instant},
};

struct Loaded {
    car: Arc<Car>,
    source: PathBuf,
    index: usize,
}
impl Loaded {
    fn label(&self) -> String {
        format!(
            "{} · {} #{}",
            self.car.name,
            self.source
                .file_name()
                .unwrap_or_default()
                .to_string_lossy(),
            self.index + 1
        )
    }
}
struct Choices {
    source: PathBuf,
    cars: Vec<(Arc<Car>, bool)>,
}
struct Active {
    driver: Driver,
    loaded: usize,
    estimate: Option<std::result::Result<f64, String>>,
    laps: LapHistory,
    error: Option<String>,
}

#[derive(Default)]
struct LapHistory {
    last: Option<f64>,
    best: Option<f64>,
    delta_last: Option<f64>,
    delta_best: Option<f64>,
}
impl LapHistory {
    fn record(&mut self, seconds: f64) {
        self.delta_last = self.last.map(|last| seconds - last);
        self.delta_best = self.best.map(|best| seconds - best);
        self.last = Some(seconds);
        self.best = Some(self.best.map_or(seconds, |best| best.min(seconds)));
    }
}

pub struct Simulator {
    loaded: Vec<Loaded>,
    selected: usize,
    skill: u8,
    active: Vec<Active>,
    next_id: u64,
    loading: Option<JoinHandle<anyhow::Result<Choices>>>,
    choices: Option<Choices>,
    error: Option<String>,
    live: Option<Worker>,
    estimates: Option<Worker>,
    document: Option<Document>,
    changed: Instant,
    live_dirty: bool,
    estimates_dirty: bool,
    urgent: bool,
    pub pending_reset: Option<u64>,
    last_reset: Option<(u64, Reset)>,
    poses: Vec<Pose>,
}
impl Default for Simulator {
    fn default() -> Self {
        Self {
            loaded: vec![],
            selected: 0,
            skill: 100,
            active: vec![],
            next_id: 1,
            loading: None,
            choices: None,
            error: None,
            live: None,
            estimates: None,
            document: None,
            changed: Instant::now(),
            live_dirty: false,
            estimates_dirty: false,
            urgent: false,
            pending_reset: None,
            last_reset: None,
            poses: vec![],
        }
    }
}
impl Simulator {
    pub fn modal(&self) -> bool {
        self.choices.is_some() || self.error.is_some()
    }
    /// Cars are driving the track on the live worker.
    pub fn running(&self) -> bool {
        !self.active.is_empty()
    }
    pub fn clear_track(&mut self) {
        self.active.clear();
        self.poses.clear();
        self.pending_reset = None;
        self.last_reset = None;
        self.document = None;
        self.live = None;
        self.estimates = None;
    }
    fn invalidate_estimates(&mut self) {
        for active in &mut self.active {
            active.estimate = None;
        }
        if let Some(worker) = &mut self.estimates {
            worker.cancel();
        }
        self.estimates_dirty = true;
    }
    pub fn sync(&mut self, document: Option<&Document>) {
        if self.loading.as_ref().is_some_and(|j| j.is_finished()) {
            match self.loading.take().unwrap().join() {
                Ok(Ok(choices)) => self.choices = Some(choices),
                Ok(Err(e)) => self.error = Some(e.to_string()),
                Err(_) => self.error = Some("Car loader stopped unexpectedly".into()),
            }
        }
        let Some(document) = document else {
            return;
        };
        if self
            .document
            .as_ref()
            .is_none_or(|d| !d.same_content(document))
        {
            self.document = Some(document.clone());
            self.changed = Instant::now();
            self.live_dirty = true;
            self.invalidate_estimates();
        }
        if self.active.is_empty() {
            return;
        }
        if self.urgent || self.changed.elapsed() >= Duration::from_millis(180) {
            let request = Request {
                document: document.clone(),
                drivers: self.active.iter().map(|a| a.driver.clone()).collect(),
            };
            if self.live_dirty {
                self.live
                    .get_or_insert_with(|| Worker::new(false))
                    .submit(request.clone());
                self.live_dirty = false;
            }
            if self.estimates_dirty {
                self.estimates
                    .get_or_insert_with(|| Worker::new(true))
                    .submit(request);
                self.estimates_dirty = false;
            }
            self.urgent = false;
        }
        if let Some(worker) = &self.live {
            for update in worker.drain() {
                if let Update::Live {
                    generation,
                    poses,
                    errors,
                } = update
                    && generation == worker.generation
                {
                    self.poses = poses;
                    for active in &mut self.active {
                        active.error = errors
                            .iter()
                            .find(|(id, _)| *id == active.driver.id)
                            .map(|(_, e)| e.clone());
                    }
                }
            }
        }
        if let Some(worker) = &self.estimates {
            for update in worker.drain() {
                if let Update::Estimate {
                    generation,
                    id,
                    result,
                } = update
                    && generation == worker.generation
                    && let Some(active) = self.active.iter_mut().find(|a| a.driver.id == id)
                {
                    if let Ok(seconds) = &result {
                        active.laps.record(*seconds);
                    }
                    active.estimate = Some(result);
                }
            }
        }
    }
    fn launch(&mut self) {
        if self.active.len() >= simulation::MAX_CARS {
            return;
        }
        let Some(loaded) = self.loaded.get(self.selected) else {
            return;
        };
        self.active.push(Active {
            driver: Driver {
                id: self.next_id,
                car: loaded.car.clone(),
                skill: self.skill,
                reset: Reset::Start,
                reset_serial: 0,
            },
            loaded: self.selected,
            estimate: None,
            laps: LapHistory::default(),
            error: None,
        });
        self.next_id += 1;
        self.live_dirty = true;
        self.invalidate_estimates();
        self.urgent = true;
    }
    fn reset(&mut self, id: u64, target: Reset) {
        if let Some(active) = self.active.iter_mut().find(|a| a.driver.id == id) {
            active.driver.reset = target;
            active.driver.reset_serial += 1;
            active.error = None;
            self.poses.retain(|p| p.id != id);
            self.last_reset = Some((id, target));
            self.live_dirty = true;
            self.urgent = true;
        }
        self.pending_reset = None;
    }
    pub fn reset_node(&mut self, index: usize) {
        if let Some(id) = self.pending_reset {
            self.reset(id, Reset::Node(index));
        }
    }
    pub fn repeat_reset(&mut self) {
        if let Some((id, target)) = self.last_reset {
            self.reset(id, target);
        }
    }
    fn remove(&mut self, id: u64) {
        self.active.retain(|a| a.driver.id != id);
        self.poses.retain(|p| p.id != id);
        if self.pending_reset == Some(id) {
            self.pending_reset = None;
        }
        if self.last_reset.is_some_and(|(last, _)| last == id) {
            self.last_reset = None;
        }
        self.live_dirty = true;
        self.invalidate_estimates();
        self.urgent = true;
        if self.active.is_empty() {
            self.live = None;
            self.estimates = None;
        }
    }
    pub(super) fn load_car(&mut self, path: PathBuf) {
        self.loading = Some(std::thread::spawn(move || {
            let source = std::fs::canonicalize(path)?;
            let cars = car::decode_pack(&read_bounded(&source, car::MAX_PACK_BYTES)?)?;
            for car in &cars {
                car.validate_handling()?;
                car.validate_visual()?;
            }
            Ok(Choices {
                source,
                cars: cars
                    .into_iter()
                    .enumerate()
                    .map(|(i, c)| (Arc::new(c), i == 0))
                    .collect(),
            })
        }));
    }
    pub fn panel(&mut self, ui: &mut egui::Ui, ai_layer: bool, choose_file: impl FnOnce()) {
        if !ai_layer {
            self.pending_reset = None;
            return;
        }
        ui.separator();
        ui.heading("Simulate");
        if ui
            .add_enabled(self.loading.is_none(), egui::Button::new("Load car…"))
            .clicked()
        {
            choose_file();
        }
        if self.loading.is_some() {
            ui.spinner();
        }
        ui.label("Selected car");
        egui::ComboBox::from_id_salt("simulation_car")
            .selected_text(
                self.loaded
                    .get(self.selected)
                    .map_or_else(|| "Selected car".into(), Loaded::label),
            )
            .width(215.)
            .truncate()
            .show_ui(ui, |ui| {
                for (i, loaded) in self.loaded.iter().enumerate() {
                    ui.selectable_value(&mut self.selected, i, loaded.label())
                        .on_hover_text(loaded.source.display().to_string());
                }
            });
        ui.horizontal(|ui| {
            ui.label("AI skill");
            ui.add(egui::DragValue::new(&mut self.skill).range(0..=200));
            if ui
                .add_enabled(
                    !self.loaded.is_empty() && self.active.len() < simulation::MAX_CARS,
                    egui::Button::new("▶ Add"),
                )
                .clicked()
            {
                self.launch();
            }
        });
        ui.label(format!("Active cars ({}/8)", self.active.len()));
        ui.weak("Lap time: average of 3 flying laps.");
        let mut reset = None;
        let mut remove = None;
        for active in &self.active {
            ui.push_id(active.driver.id, |ui| {
                ui.separator();
                ui.colored_label(color(active.driver.id), format!("{} · skill {}", active.driver.car.name, active.driver.skill)).on_hover_text(self.loaded[active.loaded].label());
                match &active.estimate {
                    Some(Ok(seconds)) => {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 5.;
                            ui.label(format!("{seconds:.3}s"));
                            for (delta, label, help) in [
                                (active.laps.delta_best, "B", "Delta to the best earlier simulated lap (seconds)"),
                                (active.laps.delta_last, "L", "Delta to the last calculated lap (seconds)"),
                            ] {
                                if let Some(delta) = delta {
                                    let color = if delta > 0. { Color32::LIGHT_RED }
                                        else if delta < 0. { Color32::LIGHT_GREEN }
                                        else { ui.visuals().text_color() };
                                    ui.colored_label(color, egui::RichText::new(format!("{label} {delta:+.3}")).small())
                                        .on_hover_text(help);
                                }
                            }
                        });
                    }
                    Some(Err(error)) => { ui.colored_label(Color32::LIGHT_RED, "Lap unavailable").on_hover_text(error); }
                    None => { ui.horizontal(|ui| { ui.spinner(); ui.label("Calculating lap…"); }); }
                }
                if let Some(error) = &active.error { ui.colored_label(Color32::LIGHT_RED, error); }
                ui.horizontal(|ui| {
                    let button = ui.selectable_label(self.pending_reset == Some(active.driver.id), "Reset").on_hover_text("Click, then click an AI line center node. Double-click for starting position 1.");
                    if button.double_clicked() { reset = Some(active.driver.id); }
                    else if button.clicked() { self.pending_reset = Some(active.driver.id); }
                    if ui.button("Delete").clicked() { remove = Some(active.driver.id); }
                });
            });
        }
        if let Some(id) = reset {
            self.reset(id, Reset::Start);
        }
        if let Some(id) = remove {
            self.remove(id);
        }
        if self.pending_reset.is_some() {
            ui.label("Click an AI line center node to place the car. Escape cancels.");
        }
    }
    pub fn dialogs(&mut self, ctx: &egui::Context) {
        if let Some(mut choices) = self.choices.take() {
            let mut cancel = false;
            let mut load = false;
            egui::Modal::new("simulation_car_choices".into()).show(ctx, |ui| {
                ui.heading("Choose cars to load");
                ui.label(
                    choices
                        .source
                        .file_name()
                        .unwrap_or_default()
                        .to_string_lossy(),
                );
                egui::ScrollArea::vertical()
                    .max_height(360.)
                    .show(ui, |ui| {
                        for (i, (car, selected)) in choices.cars.iter_mut().enumerate() {
                            ui.checkbox(selected, format!("{} · #{}", car.name, i + 1));
                        }
                    });
                ui.horizontal(|ui| {
                    if ui.button("Select all").clicked() {
                        for (_, selected) in &mut choices.cars {
                            *selected = true;
                        }
                    }
                    cancel = ui.button("Cancel").clicked();
                    load = ui
                        .add_enabled(
                            choices.cars.iter().any(|(_, selected)| *selected),
                            egui::Button::new("Load"),
                        )
                        .clicked();
                });
                cancel |= ui.input(|i| i.key_pressed(egui::Key::Escape));
            });
            if load {
                let mut first = None;
                for (index, (car, selected)) in choices.cars.into_iter().enumerate() {
                    if !selected {
                        continue;
                    }
                    let loaded_index = self
                        .loaded
                        .iter()
                        .position(|l| l.source == choices.source && l.index == index)
                        .unwrap_or_else(|| {
                            self.loaded.push(Loaded {
                                car,
                                source: choices.source.clone(),
                                index,
                            });
                            self.loaded.len() - 1
                        });
                    first.get_or_insert(loaded_index);
                }
                if let Some(first) = first {
                    self.selected = first;
                }
            } else if !cancel {
                self.choices = Some(choices);
            }
        }
        if let Some(error) = self.error.clone() {
            egui::Modal::new("simulation_load_error".into()).show(ctx, |ui| {
                ui.heading("Could not load cars");
                ui.label(error);
                if ui.button("Close").clicked() {
                    self.error = None;
                }
            });
        }
    }
    pub fn draw(&self, painter: &egui::Painter, project: impl Fn([f32; 3]) -> Option<(Pos2, f32)>) {
        let mut triangles = Vec::new();
        for pose in &self.poses {
            let Some(active) = self.active.iter().find(|a| a.driver.id == pose.id) else {
                continue;
            };
            let definition = &active.driver.car.definition;
            let transform = |point: [f32; 3]| -> [f32; 3] {
                std::array::from_fn(|i| {
                    pose.position[i]
                        + (0..3)
                            .map(|axis| pose.axes[axis][i] * point[axis])
                            .sum::<f32>()
                })
            };
            let mut add = |face: [[f32; 3]; 3], shade: Color32| {
                let projected = face.map(|p| project(transform(p)));
                if let [Some(a), Some(b), Some(c)] = projected {
                    triangles.push(([a.0, b.0, c.0], shade, (a.1 + b.1 + c.1) / 3.));
                }
            };
            for (i, indices) in definition.raw[0xc1..0xc1 + usize::from(definition.raw[0xbe])]
                .as_chunks::<3>()
                .0
                .iter()
                .enumerate()
            {
                let points =
                    std::array::from_fn(|j| definition.vec(0x180 + usize::from(indices[j]) * 12));
                let palette_index = definition.raw[0x139 + i];
                let shade = if palette_index < 4 {
                    color(pose.id).gamma_multiply(1. - f32::from(palette_index) * 0.15)
                } else if palette_index < 8 {
                    Color32::LIGHT_GRAY
                } else {
                    Color32::from_gray(65 + palette_index % 100)
                };
                add(points, shade);
            }
            // Wheels use authored positions and radii; all geometry follows native axes.
            for wheel in 0..4 {
                let center = definition.vec(0x504 + wheel * 12);
                let radius = definition.get(0x1c + wheel * 4);
                let points = [
                    [-0.22, -radius],
                    [0.22, -radius],
                    [0.22, radius],
                    [-0.22, radius],
                ]
                .map(|[x, z]| [center[0] + x, center[1] + radius * 0.7, center[2] + z]);
                add([points[0], points[1], points[2]], Color32::from_gray(25));
                add([points[0], points[2], points[3]], Color32::from_gray(25));
            }
            if let Some((point, _)) = project(pose.position) {
                painter.text(
                    point + egui::vec2(7., -9.),
                    egui::Align2::LEFT_BOTTOM,
                    &active.driver.car.name,
                    egui::FontId::proportional(11.),
                    color(pose.id),
                );
            }
        }
        triangles.sort_by(|a, b| b.2.total_cmp(&a.2));
        // Car packs contain thin/degenerate padding faces. Polygon antialiasing
        // can create very long miters for these; submit their original triangles.
        let mut mesh = egui::Mesh::default();
        for (points, shade, _) in triangles {
            if !points.iter().all(|p| p.is_finite()) {
                continue;
            }
            let start = mesh.vertices.len() as u32;
            for point in points {
                mesh.colored_vertex(point, shade);
            }
            mesh.add_triangle(start, start + 1, start + 2);
        }
        painter.add(egui::Shape::mesh(mesh));
    }
}
fn color(id: u64) -> Color32 {
    [
        Color32::LIGHT_BLUE,
        Color32::LIGHT_GREEN,
        Color32::LIGHT_RED,
        Color32::GOLD,
        Color32::LIGHT_YELLOW,
        Color32::from_rgb(200, 130, 255),
        Color32::WHITE,
        Color32::from_rgb(255, 150, 80),
    ][(id as usize - 1) % 8]
}

#[cfg(test)]
mod tests {
    use super::*;
    fn simulator() -> Simulator {
        let source =
            std::path::PathBuf::from(env!("GAME_ROOT")).join("assets/cars/RR/ReverseRally.car");
        let cars = car::decode_pack(&std::fs::read(&source).unwrap()).unwrap();
        Simulator {
            loaded: cars
                .into_iter()
                .enumerate()
                .map(|(index, car)| Loaded {
                    car: Arc::new(car),
                    source: source.clone(),
                    index,
                })
                .collect(),
            ..Default::default()
        }
    }
    #[test]
    fn replacing_track_clears_active_cars_but_keeps_loaded_library() {
        let mut sim = simulator();
        sim.launch();
        sim.reset(1, Reset::Node(0));
        let count = sim.loaded.len();
        sim.clear_track();
        assert!(sim.active.is_empty());
        assert!(sim.last_reset.is_none());
        assert_eq!(sim.loaded.len(), count);
    }
}
