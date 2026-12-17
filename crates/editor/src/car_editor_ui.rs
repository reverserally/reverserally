//! Car mode of the native editor: GR1 `.car` packs with SD and HD bodies.
//! Edits go through `reverserally_editor_core::car_editor`; nothing here touches
//! vehicle physics except the handling lab's disposable simulations.
use crate::editor::file_dialog::{FileDialog, Kind as DialogKind};
use anyhow::Context;
use bevy::prelude::*;
use bevy_egui::{
    EguiContexts,
    egui::{self, Color32, Vec2},
};
use reverserally_editor_core::car_editor::{
    self as model, Car, Document, Hd, History, Layer, Mesh, pack, problems,
};
use reverserally_engine::assets::{car::MAX_PACK_BYTES, records::read_bounded, visual::Palette};
use std::{
    collections::BTreeSet,
    path::{Path, PathBuf},
    sync::Arc,
    thread::JoinHandle,
    time::Instant,
};

#[path = "car_editor_garage.rs"]
mod garage;
#[path = "car_editor_inspector.rs"]
mod inspector;
#[path = "car_editor_lab.rs"]
mod lab;
#[path = "car_editor_preview.rs"]
pub mod preview;
#[cfg(test)]
#[path = "car_editor_ui_tests.rs"]
mod tests;
#[path = "car_editor_tools.rs"]
mod tools;
#[path = "car_editor_views.rs"]
mod views;

/// Which document the editor window shows. Both stay loaded.
#[derive(Resource, Default, Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode {
    #[default]
    Track,
    Car,
}

pub fn track_mode(mode: Res<Mode>) -> bool {
    *mode == Mode::Track
}
pub fn car_mode(mode: Res<Mode>) -> bool {
    *mode == Mode::Car
}

/// Toolbar control shared by both modes.
pub fn mode_switch(ui: &mut egui::Ui, mode: &mut Mode) {
    ui.selectable_value(mode, Mode::Track, "Track");
    ui.selectable_value(mode, Mode::Car, "Car");
}

/// Toolbar button that returns to the game menu after unsaved-change checks.
pub fn leave_button(ui: &mut egui::Ui) -> bool {
    ui.button("◀ Menu")
        .on_hover_text("Close the editor and return to the main menu")
        .clicked()
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum View {
    Edit,
    Garage,
}

/// Right panel tabs. Selection exists only in Edit view.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Tab {
    Selection,
    Car,
    Handling,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
enum Extra {
    Wheel(usize),
    Head,
}

#[derive(Clone, Default, PartialEq, Debug)]
struct Selection {
    vertices: BTreeSet<u32>,
    triangles: BTreeSet<usize>,
    active: Option<usize>,
    extras: BTreeSet<Extra>,
}
impl Selection {
    fn clear(&mut self) {
        *self = Self::default();
    }
    /// Selected triangles including the active one.
    fn triangle_list(&self) -> Vec<usize> {
        let mut ids = self.triangles.clone();
        ids.extend(self.active);
        ids.into_iter().collect()
    }
    fn select_triangle(&mut self, index: usize, mesh: &Mesh, add: bool) {
        if add {
            if !self.triangles.insert(index) {
                self.triangles.remove(&index);
            }
        } else {
            self.triangles = BTreeSet::from([index]);
        }
        self.active = Some(index);
        self.vertices = mesh
            .triangles
            .get(index)
            .map(|t| t.v.into_iter().collect())
            .unwrap_or_default();
        self.extras.clear();
    }
    fn prune(&mut self, mesh: Option<&Mesh>) {
        let (nv, nt) = mesh.map_or((0, 0), |m| (m.vertices.len(), m.triangles.len()));
        self.vertices.retain(|&v| (v as usize) < nv);
        self.triangles.retain(|&t| t < nt);
        if self.active.is_some_and(|a| a >= nt) {
            self.active = None;
        }
    }
    /// Remap vertex indices after compaction.
    fn remap(&mut self, map: &[Option<u32>]) {
        self.vertices = self
            .vertices
            .iter()
            .filter_map(|&v| map.get(v as usize).copied().flatten())
            .collect();
    }
}

/// What a click in the 2D views does. The last two are one-shot picks started
/// from the Selection tab, a shortcut or a context menu; they return to Select.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Tool {
    /// Select and move vertices, faces, wheels and the head.
    Select,
    /// Click three corners; empty space makes new vertices.
    Draw,
    /// Click an edge to add a vertex at its middle.
    Split,
    /// Click or drag over faces to give them the current colour.
    Paint,
    /// Point one corner of a triangle at the next clicked vertex.
    Retarget { triangle: usize, corner: usize },
    /// Move a vertex onto the X-mirror of the next clicked vertex.
    Mirror { from: u32 },
}
impl Tool {
    /// The tool list entry shown as active.
    fn base(self) -> Self {
        match self {
            Self::Retarget { .. } | Self::Mirror { .. } => Self::Select,
            tool => tool,
        }
    }
}

/// The Selection tab's typed triangle: each corner an existing vertex or a
/// typed point. A vertex corner keeps its point at the vertex's position, so
/// it stays put if the vertex goes away.
#[derive(Clone, Debug, PartialEq)]
struct Typed {
    open: bool,
    vertex: [Option<u32>; 3],
    point: [[f32; 3]; 3],
}
impl Default for Typed {
    fn default() -> Self {
        Self {
            open: false,
            vertex: [None; 3],
            point: [[0., 0.5, 0.], [0.5, 0.5, 0.], [0., 1., 0.]],
        }
    }
}
impl Typed {
    fn corners(&self) -> [model::Corner; 3] {
        std::array::from_fn(|i| {
            self.vertex[i].map_or(model::Corner::Point(self.point[i]), model::Corner::Vertex)
        })
    }
    /// Turn vertex corners that `mesh` lacks into points, and keep the
    /// others' points at their vertices.
    fn sync(&mut self, mesh: Option<&Mesh>) {
        for i in 0..3 {
            match self.vertex[i].map(|v| mesh.and_then(|m| m.vertices.get(v as usize))) {
                Some(Some(p)) => self.point[i] = *p,
                Some(None) => self.vertex[i] = None,
                None => {}
            }
        }
    }
    /// Another mesh: vertex numbers would mean other vertices.
    fn detach(&mut self) {
        self.vertex = [None; 3];
    }
}

enum Pending {
    New,
    Open,
    Leave(crate::editor::Leave),
}

#[derive(Clone, Copy)]
enum CarFile {
    Open,
    Save,
    ImportCars,
    ExportCars,
    ImportGlb,
    ExportGlb { sd: bool },
    LabTrack,
}
enum Completed {
    Open(PathBuf, Vec<u8>, Document),
    Save(PathBuf, Vec<u8>),
    Import(String, Vec<Car>),
    Exported(PathBuf),
    AttachGlb {
        car: u64,
        name: String,
        imported: Box<model::Imported>,
    },
}

struct Problems {
    document: Document,
    list: Vec<problems::Problem>,
    size: usize,
}

#[derive(Resource)]
pub struct CarEditor {
    history: Option<History>,
    path: Option<PathBuf>,
    disk: Vec<u8>,
    job: Option<JoinHandle<anyhow::Result<Completed>>>,
    file_dialog: FileDialog<CarFile>,
    pending: Option<Pending>,
    status: String,
    notice: Option<(String, Instant)>,
    error: Option<(String, Instant)>,
    palette: Option<Palette>,
    colors: [[u8; 3]; 2],
    car: u64,
    picked: BTreeSet<u64>,
    view: View,
    layer: Layer,
    sel: Selection,
    color: u8,
    mirror: bool,
    show_hitbox: bool,
    show_reference: bool,
    fill_opacity: f32,
    /// `None` fits the view to the car when it is next drawn.
    ortho: [Option<views::Ortho>; 3],
    last_plane: views::Plane,
    gesture: Option<Document>,
    drag: Option<views::Drag>,
    tool: Tool,
    /// Corners placed so far with the Draw tool.
    draft: Vec<model::Corner>,
    tab: Tab,
    hover: Option<u32>,
    /// The view and pointer position of the last face pick; clicking there
    /// again picks the face behind.
    cycle: Option<(u8, egui::Pos2)>,
    typed: Typed,
    problems: Option<Problems>,
    problems_open: bool,
    help: bool,
    wheel_base: f32,
    garage: garage::Garage,
    lab: lab::Lab,
    /// Car changes the user chose to discard on leaving; the track editor then
    /// performs its own unsaved-changes check.
    leave_confirmed: Option<Document>,
    handoff: Option<crate::editor::Leave>,
    /// A save or export wrote a file the menu may list.
    pub wrote: bool,
    /// Where file dialogs start without an open pack.
    cars: Option<PathBuf>,
    /// Car index to select when the pack being opened has loaded.
    select_on_open: Option<u32>,
}

impl CarEditor {
    pub fn new(palette: Option<String>, cars: Option<PathBuf>) -> Self {
        let (palette, status) = match Palette::load(palette.as_deref(), &[]) {
            Ok(p) => (
                Some(p),
                "Create a new car pack or open a .car file".to_owned(),
            ),
            Err(e) => (None, format!("Palette unavailable: {e:#}")),
        };
        Self {
            history: None,
            path: None,
            disk: vec![],
            job: None,
            file_dialog: FileDialog::default(),
            pending: None,
            status,
            notice: None,
            error: None,
            palette,
            colors: [
                reverserally_engine::profiles::default_primary(),
                reverserally_engine::profiles::default_secondary(),
            ],
            car: 0,
            picked: BTreeSet::new(),
            view: View::Edit,
            layer: Layer::Body,
            sel: Selection::default(),
            color: 1,
            mirror: true,
            show_hitbox: false,
            show_reference: true,
            fill_opacity: 0.45,
            ortho: [None; 3],
            last_plane: views::Plane::Front,
            gesture: None,
            drag: None,
            tool: Tool::Select,
            draft: vec![],
            tab: Tab::Selection,
            hover: None,
            cycle: None,
            typed: Typed::default(),
            problems: None,
            problems_open: false,
            help: false,
            wheel_base: 0.3,
            garage: garage::Garage::default(),
            lab: lab::Lab::default(),
            leave_confirmed: None,
            handoff: None,
            wrote: false,
            cars,
            select_on_open: None,
        }
    }

    pub fn dirty(&self) -> bool {
        self.history.as_ref().is_some_and(History::dirty)
    }
    pub fn busy(&self) -> bool {
        self.job.is_some() || self.file_dialog.busy()
    }
    /// The open car pack and the status bar text, for UI scripts.
    pub fn script_view(&self) -> (Option<&std::path::Path>, &str) {
        (self.path.as_deref(), &self.status)
    }
    /// Leaving or quitting: confirm car changes first, then hand over to the
    /// track editor. True when the car pack needs no confirmation.
    pub fn request_leave(&mut self, leave: crate::editor::Leave) -> bool {
        self.finish_gesture();
        if self.dirty() && self.leave_confirmed.as_ref() != self.document() {
            self.pending = Some(Pending::Leave(leave));
            false
        } else {
            true
        }
    }
    /// An unsaved new car pack, created synchronously.
    pub fn new_document_for_test(&mut self) {
        self.perform(Pending::New);
    }
    pub fn pending_leave(&self) -> Option<crate::editor::Leave> {
        match &self.pending {
            Some(Pending::Leave(leave)) => Some(*leave),
            _ => None,
        }
    }
    /// Answer the unsaved-changes dialog with Discard, then hand over as the
    /// car UI does on its next frame.
    pub fn discard_for_test(&mut self) -> Option<crate::editor::Leave> {
        let pending = self.pending.take().unwrap();
        self.perform(pending);
        self.handoff.take()
    }
    pub fn document_for_test(&self) -> Option<&Document> {
        self.document()
    }
    pub fn error_for_test(&self) -> Option<&str> {
        self.error.as_ref().map(|(message, _)| message.as_str())
    }
    /// A prepared test drive for the game to start.
    pub fn take_test_drive(&mut self) -> Option<lab::TestDrive> {
        self.lab.take_test_drive()
    }
    /// The test drive could not start or failed while driving.
    pub fn test_drive_failed(&mut self, message: String) {
        self.fail(anyhow::anyhow!(message));
    }
    /// File dialogs start beside the open pack, else in the game's cars folder.
    fn dialog_directory(&self) -> Option<&Path> {
        self.path
            .as_ref()
            .and_then(|p| p.parent())
            .or(self.cars.as_deref())
            .filter(|directory| directory.is_dir())
    }
    fn dialog(&self) -> rfd::AsyncFileDialog {
        let dialog = rfd::AsyncFileDialog::new();
        match self.dialog_directory() {
            Some(directory) => dialog.set_directory(directory),
            _ => dialog,
        }
    }
    pub fn poll_file_dialog(&mut self, owner: Entity) {
        let Some((action, mut path)) = self.file_dialog.poll(owner) else {
            return;
        };
        let extension = match action {
            CarFile::Save | CarFile::ExportCars => Some("car"),
            CarFile::ExportGlb { .. } => Some("glb"),
            _ => None,
        };
        if let Some(extension) = extension {
            if path.extension().is_none() {
                path.set_extension(extension);
            }
            path = match normalize(&path) {
                Ok(path) => path,
                Err(error) => return self.fail(error),
            };
        }
        match action {
            CarFile::Open => self.open(path, None),
            CarFile::Save => self.save_to(path),
            CarFile::ImportCars => self.read_cars(path),
            CarFile::ExportCars => self.write_cars(path),
            CarFile::ImportGlb => self.read_glb(path),
            CarFile::ExportGlb { sd } => self.write_glb(sd, path),
            CarFile::LabTrack => self.lab.load_track(path),
        }
    }

    fn palette_colors(&self) -> Vec<[u8; 3]> {
        self.palette
            .as_ref()
            .map_or_else(|| vec![[136; 3]; 256], |p| p.colors.clone())
    }
    /// Base palette with the player's paint slots as Simple and Smooth show them.
    fn display_palette(&self) -> Vec<[u8; 3]> {
        reverserally_engine::assets::visual::lit_palette(
            &self.palette_colors(),
            self.colors[0],
            self.colors[1],
        )
    }
    fn document(&self) -> Option<&Document> {
        self.history.as_ref().map(|h| &h.document)
    }
    fn current(&self) -> Option<&Car> {
        self.document().and_then(|d| d.car(self.car))
    }
    fn mesh(&self) -> Option<Mesh> {
        self.current().and_then(|c| c.mesh(self.layer))
    }
    fn notice(&mut self, text: impl Into<String>) {
        self.notice = Some((text.into(), Instant::now()));
    }
    fn fail(&mut self, error: anyhow::Error) {
        self.error = Some((format!("{error:#}"), Instant::now()));
    }

    /// Apply one undoable edit to the selected car's document.
    fn edit<T>(
        &mut self,
        f: impl FnOnce(&mut Document, &mut Selection, u64, Layer) -> anyhow::Result<T>,
    ) -> Option<T> {
        self.finish_gesture();
        let (id, layer) = (self.car, self.layer);
        let mut sel = self.sel.clone();
        let history = self.history.as_mut()?;
        match history.edit(|d| f(d, &mut sel, id, layer)) {
            Ok(value) => {
                self.sel = sel;
                self.after_change();
                Some(value)
            }
            Err(error) => {
                self.notice(format!("{error:#}"));
                None
            }
        }
    }
    fn edit_car(&mut self, f: impl FnOnce(&mut Car) -> anyhow::Result<()>) {
        self.edit(|d, _, id, _| f(d.car_mut(id).context("No car selected")?));
    }
    /// Edit the current layer's mesh as one undo step. False when refused.
    fn edit_mesh(
        &mut self,
        f: impl FnOnce(&mut Mesh, &mut Selection) -> anyhow::Result<()>,
    ) -> bool {
        if self.read_only_hd_layer() {
            return false;
        }
        self.edit(|d, sel, id, layer| {
            let car = d.car_mut(id).context("No car selected")?;
            let mut mesh = car.mesh(layer).context("This layer has no editable mesh")?;
            f(&mut mesh, sel)?;
            car.set_mesh(layer, &mesh)
        })
        .is_some()
    }
    /// Give faces the current colour as one undo step.
    fn paint_triangles(&mut self, ids: &[usize]) {
        let color = self.color;
        let changes = self.mesh().is_some_and(|m| {
            ids.iter()
                .any(|&i| m.triangles.get(i).is_some_and(|t| t.color != color.into()))
        });
        if changes {
            self.edit_mesh(|m, _| {
                for &i in ids {
                    if let Some(t) = m.triangles.get_mut(i) {
                        t.color = color.into();
                    }
                }
                Ok(())
            });
        }
    }
    /// Copy the SD body into a new HD body and start editing it.
    fn create_hd(&mut self) {
        self.edit_car(Car::create_hd);
        let Some(Hd::Authored(a)) = self.current().and_then(|c| c.hd.as_ref()) else {
            return;
        };
        let used = a.mesh.triangles.len();
        self.view = View::Edit;
        self.set_layer(Layer::Hd);
        self.notice(format!(
            "HD body created from the SD body: {used} of {} triangles. Add detail with \
             Add vertex on edge (E), Draw triangle (T) or Make triangle (P).",
            Layer::Hd.limits().1
        ));
    }
    /// Why a tool cannot be used on the current layer, if it cannot.
    fn tool_unavailable(&self, tool: Tool) -> Option<&'static str> {
        let missing = match self.current() {
            None => true,
            Some(car) => self.layer == Layer::Hd && car.hd.is_none(),
        };
        match tool.base() {
            Tool::Select => None,
            _ if missing => Some("This car has no editable HD body"),
            _ if self.layer == Layer::Hd => self.current().and_then(Car::hd_read_only_reason),
            Tool::Paint if self.layer == Layer::Shadow => Some("Shadows have no colour"),
            _ => None,
        }
    }
    fn set_tool(&mut self, tool: Tool) {
        if let Some(reason) = self.tool_unavailable(tool) {
            return self.notice(reason);
        }
        self.finish_gesture();
        self.draft.clear();
        self.tool = tool;
    }
    fn read_only_hd_layer(&self) -> bool {
        self.layer == Layer::Hd && self.current().and_then(Car::hd_read_only_reason).is_some()
    }
    /// Start a continuous gesture (drag or numeric scrub); one undo step.
    fn begin_gesture(&mut self) {
        if self.gesture.is_none()
            && let Some(h) = &self.history
        {
            self.gesture = Some(h.document.clone());
        }
    }
    fn finish_gesture(&mut self) {
        self.drag = None;
        if let (Some(before), Some(h)) = (self.gesture.take(), self.history.as_mut()) {
            h.commit(before);
        }
    }
    fn cancel_gesture(&mut self) {
        self.drag = None;
        if let (Some(before), Some(h)) = (self.gesture.take(), self.history.as_mut()) {
            h.document = before;
        }
        self.after_change();
    }
    /// Mutate without recording; only valid inside a gesture.
    fn live(&mut self, f: impl FnOnce(&mut Car) -> anyhow::Result<()>) {
        if self.gesture.is_none() {
            self.begin_gesture();
        }
        let id = self.car;
        if let Some(car) = self.history.as_mut().and_then(|h| h.document.car_mut(id))
            && let Err(e) = f(car)
        {
            self.notice(format!("{e:#}"));
        }
    }
    fn after_change(&mut self) {
        let Some(doc) = self.document() else {
            return;
        };
        let fallback = (doc.car(self.car).is_none()).then(|| doc.cars.first().map_or(0, |c| c.id));
        let ids: BTreeSet<u64> = doc.cars.iter().map(|c| c.id).collect();
        if let Some(id) = fallback {
            self.car = id;
        }
        self.picked.retain(|id| ids.contains(id));
        if self.layer == Layer::Hd && self.current().is_none_or(|c| c.hd.is_none()) {
            self.layer = Layer::Body;
        }
        let mesh = self.mesh();
        self.sel.prune(mesh.as_ref());
        // Picks and drafts hold indices; drop any that no longer exist.
        let (nv, nt) = mesh
            .as_ref()
            .map_or((0, 0), |m| (m.vertices.len(), m.triangles.len()));
        let stale = match self.tool {
            Tool::Retarget { triangle, .. } => triangle >= nt,
            Tool::Mirror { from } => from as usize >= nv,
            tool => self.tool_unavailable(tool).is_some(),
        };
        if stale {
            self.tool = Tool::Select;
        }
        if self.tool != Tool::Draw
            || self
                .draft
                .iter()
                .any(|c| matches!(c, model::Corner::Vertex(v) if *v as usize >= nv))
        {
            self.draft.clear();
        }
        if self.hover.is_some_and(|v| v as usize >= nv) {
            self.hover = None;
        }
        self.typed.sync(mesh.as_ref());
    }
    /// Switching cars or layers keeps the chosen tool where it still applies.
    fn select_car(&mut self, id: u64) {
        if self.car != id {
            self.finish_gesture();
            self.car = id;
            self.sel.clear();
            self.tool = self.tool.base();
            self.draft.clear();
            self.typed.detach();
            self.after_change();
        }
    }
    fn set_layer(&mut self, layer: Layer) {
        if self.layer != layer {
            self.finish_gesture();
            self.layer = layer;
            self.sel.clear();
            self.tool = self.tool.base();
            self.draft.clear();
            self.typed.detach();
            self.after_change();
        }
    }
    fn undo(&mut self, redo: bool) {
        self.finish_gesture();
        if let Some(h) = &mut self.history {
            if redo {
                h.redo();
            } else {
                h.undo();
            }
        }
        self.after_change();
    }

    fn install(&mut self, history: History, path: Option<PathBuf>, disk: Vec<u8>) {
        self.car = history.document.cars.first().map_or(0, |c| c.id);
        self.history = Some(history);
        self.path = path;
        self.disk = disk;
        self.sel.clear();
        self.picked.clear();
        self.tool = Tool::Select;
        self.draft.clear();
        self.layer = Layer::Body;
        self.ortho = [None; 3];
        self.gesture = None;
        self.drag = None;
        self.problems = None;
        self.garage.clear();
        self.lab.clear();
        self.after_change();
    }

    fn request(&mut self, action: Pending) {
        self.finish_gesture();
        if self.dirty() {
            self.pending = Some(action);
        } else {
            self.perform(action);
        }
    }
    fn perform(&mut self, action: Pending) {
        match action {
            Pending::New => match Document::new() {
                Ok(doc) => {
                    self.install(History::unsaved(doc), None, vec![]);
                    self.status = "New car pack · Save As to keep it".into();
                }
                Err(e) => self.fail(e),
            },
            Pending::Open => self.file_dialog.request(
                CarFile::Open,
                DialogKind::Open,
                self.dialog().add_filter("GeneRally car pack", &["car"]),
            ),
            Pending::Leave(leave) => {
                self.leave_confirmed = self.document().cloned();
                self.handoff = Some(leave);
            }
        }
    }
    /// Open a pack, selecting car `select` by index once it has loaded.
    pub fn open(&mut self, path: PathBuf, select: Option<u32>) {
        self.select_on_open = select;
        self.status = "Opening and validating car pack…".into();
        self.job = Some(std::thread::spawn(move || {
            let path = std::fs::canonicalize(&path)
                .with_context(|| format!("Cannot open {}", path.display()))?;
            let bytes = read_bounded(&path, MAX_PACK_BYTES)?;
            let doc =
                pack::read(&bytes).with_context(|| format!("Cannot open {}", path.display()))?;
            Ok(Completed::Open(path, bytes, doc))
        }));
    }
    fn blocking_problems(&mut self) -> bool {
        self.refresh_problems();
        let errors: Vec<String> = self
            .problems
            .iter()
            .flat_map(|p| &p.list)
            .filter(|p| p.severity == problems::Severity::Error)
            .map(|p| p.message.clone())
            .take(6)
            .collect();
        if errors.is_empty() {
            return false;
        }
        self.problems_open = true;
        self.fail(anyhow::anyhow!(
            "Fix these problems before saving:\n• {}",
            errors.join("\n• ")
        ));
        true
    }
    fn save(&mut self, choose: bool) {
        self.finish_gesture();
        if self.history.is_none() || self.busy() || self.blocking_problems() {
            return;
        }
        if let Some(path) = self.path.clone().filter(|_| !choose) {
            self.save_to(path);
            return;
        }
        let name = self
            .path
            .as_ref()
            .and_then(|p| p.file_name())
            .map_or("Cars.car".into(), |n| n.to_string_lossy().into_owned());
        let dialog = self
            .dialog()
            .set_title("Save car pack as")
            .add_filter("GeneRally car pack", &["car"])
            .set_file_name(name);
        self.file_dialog
            .request(CarFile::Save, DialogKind::Save, dialog);
    }
    fn save_to(&mut self, path: PathBuf) {
        let expected = if self.path.as_ref() == Some(&path) {
            Some(self.disk.clone())
        } else {
            match existing(&path) {
                Ok(bytes) => bytes,
                Err(e) => return self.fail(e),
            }
        };
        let doc = self.history.as_ref().unwrap().document.clone();
        let palette = self.palette_colors();
        self.status = "Validating and saving…".into();
        self.job = Some(std::thread::spawn(move || {
            let bytes = pack::save(&doc, &path, expected.as_deref(), &palette)?;
            Ok(Completed::Save(path, bytes))
        }));
    }
    fn import_cars(&mut self) {
        let dialog = self
            .dialog()
            .set_title("Import cars from another pack")
            .add_filter("GeneRally car pack", &["car"]);
        self.file_dialog
            .request(CarFile::ImportCars, DialogKind::Open, dialog);
    }
    fn read_cars(&mut self, path: PathBuf) {
        self.status = "Reading cars…".into();
        self.job = Some(std::thread::spawn(move || {
            let bytes = read_bounded(&path, MAX_PACK_BYTES)?;
            let name = path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned();
            Ok(Completed::Import(name, pack::import_cars(&bytes)?))
        }));
    }
    fn selected_for_export(&self, car: &Car) -> bool {
        if self.picked.is_empty() {
            car.id == self.car
        } else {
            self.picked.contains(&car.id)
        }
    }
    /// Write selected cars (or the current one) to a new pack.
    fn export_cars(&mut self) {
        self.finish_gesture();
        let Some(doc) = self.document() else { return };
        let mut selected = doc.cars.iter().filter(|car| self.selected_for_export(car));
        let name = match (selected.next(), selected.next()) {
            (Some(car), None) => format!("{}.car", car.name().trim()),
            _ => "Selected cars.car".into(),
        };
        let dialog = rfd::AsyncFileDialog::new()
            .set_title("Export cars")
            .add_filter("GeneRally car pack", &["car"])
            .set_file_name(name);
        self.file_dialog
            .request(CarFile::ExportCars, DialogKind::Save, dialog);
    }
    fn write_cars(&mut self, path: PathBuf) {
        let Some(doc) = self.document() else { return };
        let cars: Vec<Car> = doc
            .cars
            .iter()
            .filter(|car| self.selected_for_export(car))
            .cloned()
            .collect();
        let trailer = doc
            .trailer
            .clone()
            .filter(|t| cars.iter().any(|c| c.id == t.owner));
        let expected = match existing(&path) {
            Ok(b) => b,
            Err(e) => return self.fail(e),
        };
        let palette = self.palette_colors();
        let export = Document { cars, trailer };
        self.status = "Exporting cars…".into();
        self.job = Some(std::thread::spawn(move || {
            pack::save(&export, &path, expected.as_deref(), &palette)?;
            Ok(Completed::Exported(path))
        }));
    }
    fn export_glb(&mut self, sd: bool) {
        self.finish_gesture();
        let Some(car) = self.current() else { return };
        let suffix = if sd { "SD-reference" } else { "HD" };
        let name = format!("{}-{suffix}.glb", car.name().trim());
        let dialog = rfd::AsyncFileDialog::new()
            .set_title("Export GLB")
            .add_filter("glTF binary", &["glb"])
            .set_file_name(name);
        self.file_dialog
            .request(CarFile::ExportGlb { sd }, DialogKind::Save, dialog);
    }
    fn write_glb(&mut self, sd: bool, path: PathBuf) {
        let Some(car) = self.current().cloned() else {
            return;
        };
        let index = self
            .document()
            .and_then(|d| d.index_of(car.id))
            .unwrap_or(0);
        let palette = self.display_palette();
        let bytes = if sd {
            model::glb::reference(&car.record, index, &palette)
        } else {
            match &car.hd {
                Some(Hd::Authored(a)) => model::glb::export_body(a, &palette),
                Some(Hd::Imported(m)) => Ok(m.bytes.to_vec()),
                None => Err(anyhow::anyhow!("This car has no HD model")),
            }
        };
        let bytes = match bytes {
            Ok(b) => b,
            Err(e) => return self.fail(e),
        };
        let expected = match existing(&path) {
            Ok(b) => b,
            Err(e) => return self.fail(e),
        };
        self.status = "Exporting GLB…".into();
        self.job = Some(std::thread::spawn(move || {
            pack::export(&path, &bytes, expected.as_deref())?;
            Ok(Completed::Exported(path))
        }));
    }
    fn import_glb(&mut self) {
        self.finish_gesture();
        let dialog = rfd::AsyncFileDialog::new()
            .set_title("Attach HD GLB")
            .add_filter("glTF binary", &["glb"]);
        self.file_dialog
            .request(CarFile::ImportGlb, DialogKind::Open, dialog);
    }
    fn read_glb(&mut self, path: PathBuf) {
        let Some(target) = self.current() else { return };
        let car = target.id;
        let binding = target.appearance();
        self.status = "Validating GLB…".into();
        self.job = Some(std::thread::spawn(move || {
            let bytes = Arc::from(read_bounded(&path, MAX_PACK_BYTES)?);
            let name = path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned();
            let imported = model::Imported::new(
                bytes,
                model::Overrides::default(),
                binding,
                Some(name.clone()),
            )
            .with_context(|| format!("Cannot attach {}", path.display()))?;
            Ok(Completed::AttachGlb {
                car,
                name,
                imported: Box::new(imported),
            })
        }));
    }

    fn poll(&mut self) {
        if !self.job.as_ref().is_some_and(|j| j.is_finished()) {
            return;
        }
        let result = self
            .job
            .take()
            .unwrap()
            .join()
            .unwrap_or_else(|_| Err(anyhow::anyhow!("File worker stopped unexpectedly")));
        match result {
            Ok(Completed::Open(path, bytes, doc)) => {
                let count = doc.cars.len();
                let selected = self
                    .select_on_open
                    .take()
                    .and_then(|index| doc.cars.get(index as usize))
                    .map(|car| car.id);
                self.install(History::new(doc), Some(path.clone()), bytes);
                if let Some(id) = selected {
                    self.select_car(id);
                }
                if self
                    .current()
                    .is_some_and(|c| c.hd.is_some() && c.hd_read_only_reason().is_none())
                {
                    self.set_layer(Layer::Hd);
                }
                self.status = format!("Opened {} · {count} cars", path.display());
            }
            Ok(Completed::Save(path, bytes)) => {
                self.wrote = true;
                if let Some(h) = &mut self.history {
                    h.mark_saved();
                }
                self.status = format!(
                    "Saved {} ({:.1} KiB)",
                    path.display(),
                    bytes.len() as f64 / 1024.
                );
                self.path = Some(path);
                self.disk = bytes;
                self.lab.saved_changed();
            }
            Ok(Completed::Import(name, cars)) => {
                let count = cars.len();
                let at = self
                    .document()
                    .and_then(|d| d.index_of(self.car))
                    .map_or(0, |i| i + 1);
                let first = cars.first().map(|c| c.id);
                if self.edit(|d, _, _, _| d.insert_cars(at, cars)).is_some() {
                    if let Some(id) = first {
                        self.select_car(id);
                    }
                    self.status = format!("Imported {count} cars from {name}");
                }
            }
            Ok(Completed::Exported(path)) => {
                self.wrote = true;
                self.status = format!("Exported {}", path.display());
            }
            Ok(Completed::AttachGlb {
                car,
                name,
                imported,
            }) => {
                let result = self.edit(|d, _, _, _| {
                    let target = d.car_mut(car).context("The car was removed")?;
                    anyhow::ensure!(
                        target.appearance() == imported.binding,
                        "The SD appearance changed during import"
                    );
                    target.hd = Some(Hd::Imported(*imported));
                    // The whole pack must still fit.
                    let size = problems::estimated_size(d);
                    anyhow::ensure!(
                        size <= MAX_PACK_BYTES,
                        "Attaching would make the pack about {:.1} MiB; the limit is 16 MiB",
                        size as f64 / 1048576.
                    );
                    Ok(())
                });
                if result.is_some() {
                    self.select_car(car);
                    self.sel.clear();
                    self.tool = Tool::Select;
                    self.draft.clear();
                    self.view = View::Edit;
                    self.set_layer(Layer::Hd);
                    self.tab = Tab::Selection;
                    self.status = format!("Attached {name} · Save to include it in the pack");
                }
            }
            Err(e) => {
                self.status = "Operation failed; current pack retained".into();
                self.fail(e);
            }
        }
    }

    fn refresh_problems(&mut self) {
        let Some(doc) = self.document() else {
            self.problems = None;
            return;
        };
        if self.problems.as_ref().is_some_and(|p| &p.document == doc) {
            return;
        }
        let size = problems::estimated_size(doc);
        self.problems = Some(Problems {
            list: problems::check(doc, size),
            size,
            document: doc.clone(),
        });
    }
    /// Select whatever a problem points at.
    fn focus(&mut self, problem: &problems::Problem) {
        if let Some(car) = problem.car {
            self.select_car(car);
            self.view = View::Edit;
        }
        use problems::Target;
        self.tab = match problem.target {
            Target::Physics => Tab::Handling,
            Target::Name | Target::Hitbox | Target::Hd | Target::Pack => Tab::Car,
            _ => Tab::Selection,
        };
        match problem.target {
            Target::Layer(layer) => self.set_layer(layer),
            Target::Triangle(layer, i) => {
                self.set_layer(layer);
                if let Some(mesh) = self.mesh() {
                    self.sel.select_triangle(i, &mesh, false);
                }
            }
            Target::Vertex(layer, i) => {
                self.set_layer(layer);
                self.sel.clear();
                self.sel.vertices.insert(i as u32);
            }
            Target::Wheel(i) => {
                self.sel.clear();
                self.sel.extras.insert(Extra::Wheel(i));
            }
            _ => {}
        }
    }
}

fn normalize(path: &Path) -> anyhow::Result<PathBuf> {
    Ok(if path.try_exists()? {
        std::fs::canonicalize(path)?
    } else {
        std::path::absolute(path)?
    })
}
/// Bytes of an existing destination, captured when it was chosen.
fn existing(path: &Path) -> anyhow::Result<Option<Vec<u8>>> {
    Ok(if path.try_exists()? {
        Some(read_bounded(path, MAX_PACK_BYTES).context("Cannot verify the destination")?)
    } else {
        None
    })
}
pub fn color32(rgb: [u8; 3]) -> Color32 {
    Color32::from_rgb(rgb[0], rgb[1], rgb[2])
}

pub fn ui(
    mut contexts: EguiContexts,
    mut editor: ResMut<CarEditor>,
    mut mode: ResMut<Mode>,
    mut track: ResMut<crate::editor_ui::Editor>,
    mut session: ResMut<crate::editor::Session>,
    mut keys: crate::editor_ui::EditorKeys,
    mut preview: ResMut<preview::CarPreview>,
) -> Result {
    let ctx = contexts.ctx_mut()?.clone();
    let e = &mut *editor;
    e.poll();
    e.garage.poll(&ctx);
    e.lab.poll();
    e.refresh_problems();
    if let Some(leave) = e.handoff.take() {
        // Car changes were discarded; let the track editor confirm its own.
        *mode = Mode::Track;
        track.request_leave(leave);
        return Ok(());
    }
    let modal = e.pending.is_some() || e.error.is_some() || e.help;
    if keys.take_focus_lost() {
        e.cancel_gesture();
    }
    let mut tabbed = false;
    for key in keys.read() {
        if !key.pressed || key.repeat && !is_arrow(key.code) {
            continue;
        }
        if e.busy()
            || modal
            || ctx.text_edit_focused()
            || e.history.is_none() && !is_file_key(key.code)
            || key.alt
        {
            continue;
        }
        shortcut(e, key.code, key.command, key.shift);
        if key.code == KeyCode::Tab {
            tabbed = true;
            ctx.input_mut(|i| {
                i.consume_key(egui::Modifiers::NONE, egui::Key::Tab);
            });
        }
    }

    let busy = e.busy();
    let mut root = egui::Ui::new(
        ctx.clone(),
        "car_viewport".into(),
        egui::UiBuilder::new()
            .layer_id(egui::LayerId::background())
            .max_rect(ctx.viewport_rect()),
    );
    egui::Panel::top("car_toolbar").show(&mut root, |ui| {
        ui.add_space(8.);
        ui.horizontal(|ui| {
            ui.add_enabled_ui(!busy && !modal, |ui| {
                if leave_button(ui) {
                    session.leave = Some(crate::editor::Leave::Menu);
                }
            });
            ui.strong("RR Editor");
            ui.separator();
            ui.add_enabled_ui(!busy && !modal, |ui| {
                mode_switch(ui, &mut mode);
                ui.separator();
                toolbar(ui, e);
            });
            if busy {
                ui.spinner();
            }
        });
        ui.add_space(8.);
    });
    egui::Panel::bottom("car_status").show(&mut root, |ui| {
        ui.add_enabled_ui(!modal, |ui| status_bar(ui, e));
    });
    if e.history.is_some() && e.problems_open {
        egui::Panel::bottom("car_problems")
            .resizable(true)
            .default_size(130.)
            .show(&mut root, |ui| {
                ui.add_enabled_ui(!busy && !modal, |ui| problems_panel(ui, e));
            });
    }
    if e.history.is_some() {
        if e.view == View::Edit {
            egui::Panel::left("car_tools")
                .default_size(TOOLS_WIDTH)
                .size_range(TOOLS_WIDTH * 0.8..=TOOLS_WIDTH * 2.5)
                .show(&mut root, |ui| {
                    ui.add_enabled_ui(!busy && !modal, |ui| {
                        egui::ScrollArea::vertical()
                            .id_salt("car_tools_scroll")
                            .show(ui, |ui| tools::show(ui, e));
                    });
                });
        }
        egui::Panel::right("car_properties")
            .default_size(PROPERTIES_WIDTH)
            .size_range(PROPERTIES_WIDTH * 0.8..=PROPERTIES_WIDTH * 2.5)
            .show(&mut root, |ui| {
                ui.add_enabled_ui(!busy && !modal, |ui| {
                    inspector::show(ui, e, track.track_source());
                });
            });
    }
    egui::CentralPanel::default()
        .frame(
            egui::Frame::new()
                .fill(Color32::from_rgb(22, 27, 33))
                .inner_margin(6.),
        )
        .show(&mut root, |ui| {
            ui.add_enabled_ui(!busy && !modal, |ui| {
                if e.history.is_none() {
                    preview.active = false;
                    start_page(ui, e);
                    return;
                }
                match e.view {
                    View::Garage => {
                        preview.active = false;
                        garage::show(ui, e);
                    }
                    View::Edit => edit_view(ui, e, &mut preview),
                }
            });
        });
    dialogs(&ctx, e);
    if tabbed {
        // Egui may have queued Tab focus navigation before native shortcuts ran.
        ctx.memory_mut(|m| {
            if let Some(id) = m.focused() {
                m.surrender_focus(id);
            }
        });
    }
    Ok(())
}

const TOOLS_WIDTH: f32 = 260.;
const PROPERTIES_WIDTH: f32 = 330.;

/// Shown before a pack is open.
fn start_page(ui: &mut egui::Ui, e: &mut CarEditor) {
    ui.vertical_centered(|ui| {
        ui.add_space(ui.available_height() * 0.35);
        ui.heading("Car editor");
        ui.label("Edit GeneRally .car packs: bodies, shadows, wheels, handling and HD models.");
        ui.add_space(12.);
        ui.horizontal(|ui| {
            // Centre the two buttons.
            ui.add_space((ui.available_width() - 210.).max(0.) / 2.);
            if ui
                .add(egui::Button::new("New pack").min_size(Vec2::new(100., 28.)))
                .clicked()
            {
                e.request(Pending::New);
            }
            if ui
                .add(egui::Button::new("Open…").min_size(Vec2::new(100., 28.)))
                .clicked()
            {
                e.request(Pending::Open);
            }
        });
    });
}

fn is_arrow(key: KeyCode) -> bool {
    matches!(
        key,
        KeyCode::ArrowUp | KeyCode::ArrowDown | KeyCode::ArrowLeft | KeyCode::ArrowRight
    )
}
fn is_file_key(key: KeyCode) -> bool {
    matches!(key, KeyCode::KeyN | KeyCode::KeyO)
}

/// Keyboard commands. Listed for users in the Help dialog.
fn shortcut(e: &mut CarEditor, key: KeyCode, command: bool, shift: bool) {
    match key {
        KeyCode::KeyN if command => e.request(Pending::New),
        KeyCode::KeyO if command => e.request(Pending::Open),
        KeyCode::KeyS if command => e.save(shift),
        KeyCode::KeyZ if command => e.undo(shift),
        KeyCode::KeyY if command => e.undo(true),
        KeyCode::Tab if !command && !shift => {
            e.finish_gesture();
            e.view = if e.view == View::Edit {
                View::Garage
            } else {
                View::Edit
            };
        }
        _ if command || e.view != View::Edit => {}
        KeyCode::Escape => {
            if e.gesture.is_some() {
                e.cancel_gesture();
            } else if !e.draft.is_empty() {
                e.draft.clear();
            } else {
                e.tool = Tool::Select;
            }
        }
        KeyCode::KeyV => e.set_tool(Tool::Select),
        KeyCode::KeyT => e.set_tool(Tool::Draw),
        KeyCode::KeyE => e.set_tool(Tool::Split),
        KeyCode::KeyB => e.set_tool(Tool::Paint),
        KeyCode::Backspace if !e.draft.is_empty() => {
            e.draft.pop();
        }
        KeyCode::Delete | KeyCode::Backspace => views::delete_selected(e),
        KeyCode::KeyF => views::flip_selected(e),
        KeyCode::KeyP => views::add_triangle(e),
        KeyCode::KeyN => views::new_vertex_at_hover(e),
        KeyCode::KeyC => views::start_retarget(e),
        KeyCode::KeyL => views::start_mirror(e),
        KeyCode::KeyD => views::duplicate_selected(e),
        KeyCode::KeyA if shift => views::select_all(e),
        KeyCode::Digit1 => e.set_layer(Layer::Body),
        KeyCode::Digit2 => e.set_layer(Layer::Shadow),
        KeyCode::Digit3 => {
            if e.current().is_some_and(|c| c.hd.is_some()) {
                e.set_layer(Layer::Hd)
            }
        }
        KeyCode::KeyM => e.mirror = !e.mirror,
        k if is_arrow(k) => views::nudge(e, k, shift),
        _ => {}
    }
}

fn toolbar(ui: &mut egui::Ui, e: &mut CarEditor) {
    let open = e.history.is_some();
    ui.menu_button("File", |ui| {
        if ui.button("New pack").clicked() {
            ui.close();
            e.request(Pending::New);
        }
        if ui.button("Open…").clicked() {
            ui.close();
            e.request(Pending::Open);
        }
        if ui
            .add_enabled(open && e.path.is_some(), egui::Button::new("Save"))
            .clicked()
        {
            ui.close();
            e.save(false);
        }
        if ui
            .add_enabled(open, egui::Button::new("Save As…"))
            .clicked()
        {
            ui.close();
            e.save(true);
        }
        ui.separator();
        if ui
            .add_enabled(open, egui::Button::new("Import cars from pack…"))
            .clicked()
        {
            ui.close();
            e.import_cars();
        }
        let label = if e.picked.len() > 1 {
            format!("Export {} selected cars…", e.picked.len())
        } else {
            "Export car to new pack…".into()
        };
        if ui.add_enabled(open, egui::Button::new(label)).clicked() {
            ui.close();
            e.export_cars();
        }
        ui.separator();
        if ui
            .add_enabled(open, egui::Button::new("Export SD reference GLB…"))
            .clicked()
        {
            ui.close();
            e.export_glb(true);
        }
        let hd = e.current().is_some_and(|c| c.hd.is_some());
        if ui
            .add_enabled(open && hd, egui::Button::new("Export HD GLB…"))
            .clicked()
        {
            ui.close();
            e.export_glb(false);
        }
        if ui
            .add_enabled(open, egui::Button::new("Attach HD GLB…"))
            .clicked()
        {
            ui.close();
            e.import_glb();
        }
    });
    ui.separator();
    let (can_undo, can_redo) = e
        .history
        .as_ref()
        .map_or((false, false), |h| (h.can_undo(), h.can_redo()));
    if ui
        .add_enabled(can_undo, egui::Button::new("Undo"))
        .clicked()
    {
        e.undo(false);
    }
    if ui
        .add_enabled(can_redo, egui::Button::new("Redo"))
        .clicked()
    {
        e.undo(true);
    }
    if open {
        ui.separator();
        let edit = ui
            .selectable_value(&mut e.view, View::Edit, "Edit")
            .on_hover_text("Shape the selected car in the 2D views (Tab)");
        let garage = ui
            .selectable_value(&mut e.view, View::Garage, "Garage")
            .on_hover_text("All cars in the pack as thumbnails (Tab)");
        if edit.changed() || garage.changed() {
            e.finish_gesture();
        }
    }
    ui.separator();
    if ui.button("Help").clicked() {
        e.help = true;
    }
}

fn status_bar(ui: &mut egui::Ui, e: &mut CarEditor) {
    if e.notice
        .as_ref()
        .is_some_and(|(_, at)| at.elapsed().as_secs() >= 8)
    {
        e.notice = None;
    }
    ui.horizontal(|ui| {
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let dirty = e.dirty();
            let (rect, response) = ui.allocate_exact_size(Vec2::splat(14.), egui::Sense::hover());
            ui.painter().circle_filled(
                rect.center(),
                4.,
                if dirty {
                    Color32::from_rgb(244, 160, 55)
                } else {
                    Color32::from_rgb(95, 200, 120)
                },
            );
            response.on_hover_text(if dirty {
                "Unsaved changes"
            } else {
                "No unsaved changes"
            });
            if let Some(p) = &e.problems {
                meter(ui, "Pack KiB", p.size / 1024, MAX_PACK_BYTES / 1024, 118.);
                let errors = p
                    .list
                    .iter()
                    .filter(|p| p.severity == problems::Severity::Error)
                    .count();
                let warnings = p.list.len() - errors;
                let (text, color) = match (errors, warnings) {
                    (0, 0) => ("✔ No problems".to_owned(), Color32::from_rgb(95, 200, 120)),
                    (0, w) => (format!("⚠ {w}"), Color32::from_rgb(235, 185, 80)),
                    (n, 0) => (format!("⛔ {n}"), Color32::from_rgb(235, 95, 85)),
                    (n, w) => (format!("⛔ {n}  ⚠ {w}"), Color32::from_rgb(235, 95, 85)),
                };
                ui.toggle_value(&mut e.problems_open, egui::RichText::new(text).color(color))
                    .on_hover_text("Problems: errors block saving. Click to show the list.");
            }
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                let prompt = Color32::from_rgb(250, 215, 110);
                let (text, color) = match (&e.tool, &e.notice) {
                    (Tool::Retarget { .. }, _) => (
                        "Click the vertex this corner should use · Esc cancels".to_owned(),
                        prompt,
                    ),
                    (Tool::Mirror { .. }, _) => (
                        "Click the vertex to mirror onto · Esc cancels".to_owned(),
                        prompt,
                    ),
                    (_, Some((notice, _))) => (notice.clone(), Color32::from_rgb(255, 170, 90)),
                    (Tool::Draw, None) => (
                        format!(
                            "Draw triangle · click corner {} of 3 · vertices snap · Esc cancels",
                            e.draft.len() + 1
                        ),
                        prompt,
                    ),
                    (Tool::Split, None) => (
                        "Add vertex · click an edge to split it at its middle".to_owned(),
                        prompt,
                    ),
                    (Tool::Paint, None) => (
                        format!(
                            "Paint · click or drag over faces to paint them colour {}",
                            e.color
                        ),
                        prompt,
                    ),
                    (Tool::Select, None) => (e.status.clone(), ui.visuals().text_color()),
                };
                ui.add(egui::Label::new(egui::RichText::new(&text).color(color)).truncate())
                    .on_hover_text(text);
            });
        });
    });
}

fn meter(ui: &mut egui::Ui, label: &str, used: usize, limit: usize, width: f32) {
    let fraction = used as f32 / limit.max(1) as f32;
    let color = if used > limit {
        Color32::from_rgb(200, 70, 60)
    } else if fraction > 0.9 {
        Color32::from_rgb(190, 140, 40)
    } else {
        Color32::from_rgb(60, 120, 85)
    };
    ui.add(
        egui::ProgressBar::new(fraction.min(1.))
            .desired_width(width)
            .fill(color)
            .text(egui::RichText::new(format!("{label} {used}/{limit}")).small()),
    )
    .on_hover_text(format!("{label}: {used} of {limit}"));
}

fn problems_panel(ui: &mut egui::Ui, e: &mut CarEditor) {
    let Some(p) = &e.problems else { return };
    let errors = p
        .list
        .iter()
        .filter(|p| p.severity == problems::Severity::Error)
        .count();
    let warnings = p.list.len() - errors;
    ui.horizontal(|ui| {
        ui.strong("Problems");
        ui.label(format!("{errors} errors · {warnings} warnings"));
        ui.weak("Errors block saving. Click a row to select it.");
    });
    let names: std::collections::BTreeMap<u64, String> = e
        .document()
        .map(|d| d.cars.iter().map(|c| (c.id, c.name())).collect())
        .unwrap_or_default();
    let list = p.list.clone();
    let mut focus = None;
    egui::ScrollArea::vertical()
        .id_salt("car_problems_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            if list.is_empty() {
                ui.weak("No problems found.");
            }
            for problem in &list {
                let (icon, color) = match problem.severity {
                    problems::Severity::Error => ("⛔", Color32::from_rgb(235, 95, 85)),
                    problems::Severity::Warning => ("⚠", Color32::from_rgb(235, 185, 80)),
                };
                let car = problem
                    .car
                    .and_then(|id| names.get(&id))
                    .map_or("Pack".into(), |n| n.trim().to_owned());
                let text =
                    egui::RichText::new(format!("{icon} {car}: {}", problem.message)).color(color);
                if ui
                    .selectable_label(problem.car == Some(e.car), text)
                    .clicked()
                {
                    focus = Some(problem.clone());
                }
            }
        });
    if let Some(problem) = focus {
        e.focus(&problem);
    }
}

fn edit_view(ui: &mut egui::Ui, e: &mut CarEditor, preview: &mut preview::CarPreview) {
    let size = ui.available_size();
    let half = Vec2::new((size.x - 6.) / 2., (size.y - 6.) / 2.);
    ui.spacing_mut().item_spacing = Vec2::splat(6.);
    ui.horizontal(|ui| {
        views::canvas(ui, e, views::Plane::Front, half);
        views::canvas(ui, e, views::Plane::Side, half);
    });
    ui.horizontal(|ui| {
        views::canvas(ui, e, views::Plane::Top, half);
        preview::canvas(ui, e, preview, half);
    });
}

fn dialogs(ctx: &egui::Context, e: &mut CarEditor) {
    if let Some(action) = &e.pending {
        let question = match action {
            Pending::Leave(crate::editor::Leave::Quit) => "Quit and discard the car pack changes?",
            Pending::Leave(crate::editor::Leave::Menu) => {
                "Close the editor and discard the car pack changes?"
            }
            Pending::Open => "Discard the car pack changes and open another pack?",
            Pending::New => "Discard the car pack changes and start a new pack?",
        };
        let mut choice = None;
        egui::Modal::new("car_unsaved".into()).show(ctx, |ui| {
            ui.heading("Unsaved car pack changes");
            ui.label(question);
            ui.horizontal(|ui| {
                if ui.button("Cancel").clicked() {
                    choice = Some(false);
                }
                if ui.button("Discard changes").clicked() {
                    choice = Some(true);
                }
            });
        });
        match choice {
            Some(true) => {
                let action = e.pending.take().unwrap();
                e.perform(action);
            }
            Some(false) => e.pending = None,
            None => {}
        }
    }
    if let Some((message, at)) = &e.error {
        let mut close = at.elapsed().as_secs() >= 10;
        egui::Modal::new("car_error".into()).show(ctx, |ui| {
            ui.set_max_width(480.);
            ui.heading("Car editor");
            ui.label(message);
            ui.weak("Closes automatically after ten seconds.");
            close |= ui.button("OK").clicked();
        });
        if close {
            e.error = None;
        }
        ctx.request_repaint_after(std::time::Duration::from_millis(500));
    }
    if e.help {
        egui::Modal::new("car_help".into()).show(ctx, |ui| {
            ui.set_max_width(560.);
            ui.heading("Car editor help");
            egui::ScrollArea::vertical()
                .max_height(ctx.content_rect().height() * 0.75)
                .show(ui, |ui| {
                    ui.strong("Getting started");
                    for (n, step) in GETTING_STARTED.iter().enumerate() {
                        ui.horizontal_wrapped(|ui| {
                            ui.label(format!("{}.", n + 1));
                            ui.label(*step);
                        });
                    }
                    ui.add_space(8.);
                    ui.strong("Mouse and keys");
                    egui::Grid::new("car_help_grid")
                        .striped(true)
                        .show(ui, |ui| {
                            for (keys, action) in HELP {
                                ui.monospace(*keys);
                                ui.label(*action);
                                ui.end_row();
                            }
                        });
                });
            if ui.button("Close").clicked() {
                e.help = false;
            }
        });
    }
}

const GETTING_STARTED: &[&str] = &[
    "Pick a car on the left. The front, side and top views and the 3D view all show it; \
     +X is the car's right, Y is up and +Z points to the nose.",
    "For more detail than the SD body's 40 triangles, click HD body under Editing and \
     create it from the SD body. It holds up to 128 triangles.",
    "With Select & move (V), click vertices or faces in any view. Drag vertices in a 2D view \
     or type their positions in the Selection tab; dragging the 3D view orbits it.",
    "Add faces by splitting an edge (E), clicking three corners (T), selecting three \
     vertices and pressing P, or typing corners under Add a triangle by coordinates in the \
     Selection tab.",
    "With Mirror X on (M), each edit is repeated on the car's other side.",
    "Faces behind each other: click the same spot again to pick the next one back.",
];

const HELP: &[(&str, &str)] = &[
    (
        "V",
        "Select tool: click vertices, faces, wheels or the head",
    ),
    (
        "T",
        "Draw triangle: click three corners; empty space adds vertices",
    ),
    ("E", "Add vertex: click an edge to split it at its middle"),
    ("B", "Paint: click or drag over faces to paint them"),
    ("Shift + click", "Add to or remove from the selection"),
    (
        "Click again",
        "On the same spot: pick the face behind the highlighted one",
    ),
    (
        "3D view click",
        "Select vertices and faces; with Draw triangle, click existing vertices",
    ),
    (
        "Left drag",
        "Move the selection, or drag a box on empty space",
    ),
    (
        "Ctrl + drag",
        "Move the selection only horizontally or vertically",
    ),
    (
        "Right/middle drag",
        "Pan a 2D view · orbit the 3D view with left drag",
    ),
    ("Wheel", "Zoom"),
    (
        "Double-click",
        "Fit an empty spot's 2D view, or reset the 3D view",
    ),
    ("Right click", "Triangle and vertex commands"),
    (
        "Arrows",
        "Nudge the selection 5 mm in the last used view (Shift: 5 cm)",
    ),
    ("P", "Make a triangle from three selected vertices"),
    (
        "N",
        "Unfold a new vertex from the hovered corner of the active triangle",
    ),
    ("C", "Re-target the hovered corner of the active triangle"),
    (
        "L",
        "Mirror the selected vertex onto the next clicked vertex",
    ),
    ("D", "Duplicate selected triangles"),
    ("F", "Flip selected triangles"),
    (
        "Delete",
        "Delete selected triangles, else selected vertices and their faces",
    ),
    ("Backspace", "While drawing, remove the last corner"),
    ("Shift + A", "Select all vertices"),
    ("1 / 2 / 3", "SD body / shadow / HD body"),
    ("Tab", "Switch between Edit and Garage"),
    ("M", "Toggle X mirroring"),
    ("Esc", "Cancel the drag, the drawn corners, then the tool"),
    ("Ctrl + Z / Ctrl + Y", "Undo / redo"),
    ("Ctrl + S / Ctrl + Shift + S", "Save / save as"),
    ("Ctrl + N / Ctrl + O", "New pack / open"),
];
