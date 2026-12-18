use crate::editor::file_dialog::{FileDialog, Kind as DialogKind};
use bevy::ecs::system::SystemParam;
use bevy::input::keyboard::{KeyboardFocusLost, KeyboardInput};
use bevy::prelude::*;
use bevy_egui::{
    EguiContexts,
    egui::{self, Color32, Pos2, Rect, Sense, Stroke, Vec2},
};
use model::maps::{self, MapFormat};
use reverserally_editor_core::track_editor::{
    self as model, Brush, Document, History, Layer, Record,
};
use reverserally_engine::{
    assets::{records::read_bounded, track::MAX_SIZE},
    gr2_objects,
};
use std::{path::PathBuf, thread::JoinHandle};
#[path = "editor_catalog.rs"]
mod catalog;
#[path = "editor_limiters.rs"]
mod limiter_tools;
#[path = "editor_optimize.rs"]
mod optimizer;
#[path = "editor_outline.rs"]
mod outline;
#[path = "editor_script_view.rs"]
pub mod script_view;
#[path = "editor_simulation.rs"]
pub mod simulation;

const LAYERS: [(Layer, &str, Color32); 5] = [
    (
        Layer::Objects,
        "Objects / pit crews",
        Color32::from_rgb(244, 179, 93),
    ),
    (
        Layer::Starts,
        "Starting grid",
        Color32::from_rgb(240, 242, 249),
    ),
    (
        Layer::Checkpoints,
        "Checkpoints",
        Color32::from_rgb(239, 138, 177),
    ),
    (Layer::Racing, "AI line", Color32::YELLOW),
    (
        Layer::PitRoute,
        "AI pit line",
        Color32::from_rgb(179, 151, 247),
    ),
];
/// The record layers a document edits; GR1 adds its limiter gates.
fn layers(gr1: bool) -> impl Iterator<Item = (Layer, &'static str, Color32)> {
    let limiters = (
        Layer::Limiters,
        "Pit limiters",
        Color32::from_rgb(255, 155, 85),
    );
    LAYERS.into_iter().chain(gr1.then_some(limiters))
}
#[derive(Clone, Copy, PartialEq)]
enum Tool {
    Select,
    Surface,
    Height,
    Raise,
    Lower,
    Smooth,
    Place,
    Limiters,
}
struct Rotation2d {
    index: usize,
    center: Pos2,
    drag: model::HeadingDrag,
}
#[derive(Clone)]
enum Pending {
    New(model::NewTrack),
    Open,
    ImportGr1,
    Leave(crate::editor::Leave),
}
#[derive(Clone, Copy)]
enum TrackFile {
    Open,
    ImportGr1,
    Save,
    ImportMap(MapFormat),
    ExportMap(MapFormat),
    SimulationCar,
}
enum Completed {
    New(Document),
    Gr1Source(PathBuf, Vec<u8>),
    ImportGr1(PathBuf, model::gr1::Imported),
    Load(PathBuf, Vec<u8>, Document),
    Save(PathBuf, Vec<u8>),
    ImportMap(PathBuf, maps::ImportedMap),
    ExportMap(PathBuf),
    Optimized(model::optimize::Outcome),
}

/// How the GR1 load dialog opens a .trk file.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Gr1Mode {
    /// Convert to GR2, enlarging surface pixels.
    Nearest,
    /// Convert to GR2 with the anime terrain reconstruction.
    Anime,
    /// Edit the .trk itself, with GR1 objects only.
    Keep,
}

struct Gr1Import {
    source: PathBuf,
    bytes: Vec<u8>,
    mode: Gr1Mode,
    /// Fit the converted AI routes: the racing corridor by simulated AI laps,
    /// the pit corridor to the pit lane.
    fit: bool,
}

/// The game's cars a GR1 import can calibrate its racing corridor with.
#[derive(Default)]
struct Calibration {
    cars: Option<Vec<model::gr1::CalibrationCar>>,
    listing: Option<JoinHandle<Vec<model::gr1::CalibrationCar>>>,
    /// Kept for later imports in this session.
    chosen: Vec<model::gr1::CalibrationCar>,
}
impl Calibration {
    fn list(&mut self, dirs: &[PathBuf], data: &std::path::Path) {
        if self.cars.is_some() || self.listing.is_some() {
            return;
        }
        if dirs.is_empty() {
            self.cars = Some(Vec::new());
            return;
        }
        let dirs = dirs.to_vec();
        let cache = data.join(reverserally_engine::assets::catalog::CACHE_FILE);
        self.listing = Some(std::thread::spawn(move || {
            let dirs: Vec<_> = dirs.iter().map(PathBuf::as_path).collect();
            model::gr1::calibration_cars(&dirs, Some(&cache))
        }));
    }
    fn poll(&mut self) {
        if !self.listing.as_ref().is_some_and(JoinHandle::is_finished) {
            return;
        }
        let cars = self.listing.take().unwrap().join().unwrap_or_default();
        if self.chosen.is_empty() {
            self.chosen = model::gr1::default_calibration(&cars)
                .into_iter()
                .map(|i| cars[i].clone())
                .collect();
        }
        self.cars = Some(cars);
    }
}

#[derive(Resource)]
pub struct Editor {
    history: Option<History>,
    path: Option<PathBuf>,
    disk: Vec<u8>,
    job: Option<JoinHandle<anyhow::Result<Completed>>>,
    file_dialog: FileDialog<TrackFile>,
    pending: Option<Pending>,
    status: String,
    error: Option<String>,
    tool: Tool,
    layer: Layer,
    selected: Option<(Layer, usize)>,
    group: Vec<usize>,
    snap: model::Snap,
    catalog: catalog::Catalog,
    simulation: simulation::Simulator,
    outlines: outline::Outlines,
    axis: Option<usize>,
    offset_field: Option<usize>,
    placement: Option<([f32; 2], f32)>,
    surface: u8,
    radius: f32,
    height: f32,
    strength: f32,
    kind: u8,
    style: u8,
    heading: f32,
    gate_width: f32,
    boundary: f32,
    visible: [bool; 5],
    limiters: bool,
    limiter: limiter_tools::State,
    height_view: bool,
    height_opacity: f32,
    texture: Option<egui::TextureHandle>,
    height_texture: Option<egui::TextureHandle>,
    refresh: bool,
    zoom: f32,
    pan: Vec2,
    gesture: Option<Document>,
    inspector_gesture: Option<Document>,
    rotation: Option<Rotation2d>,
    last: Option<[f32; 2]>,
    flatten_confirm: bool,
    nearest_map_colors: bool,
    new_track: Option<model::NewTrack>,
    gr1_import: Option<Gr1Import>,
    calibration: Calibration,
    import_control: Option<reverserally_engine::terrain_materials::Control>,
    import_cancelled: bool,
    optimizing: Option<optimizer::Running>,
    /// Iterations without a gain before the AI line optimizer stops.
    optimize_patience: usize,
    reset_preview: bool,
    import_notes: Vec<String>,
    suggested_name: String,
    /// Set once unsaved changes were confirmed; the editor mode acts on it.
    pub left: Option<crate::editor::Leave>,
    /// A save or export wrote a file the menu may list.
    pub wrote: bool,
    /// The game's data directory, for prepared GR1 terrain.
    data: PathBuf,
    /// Where file dialogs start without an open document.
    tracks: Option<PathBuf>,
    /// The game's car folders, listed for calibrating GR1 imports.
    pub car_dirs: Vec<PathBuf>,
}
impl Editor {
    /// Car mode hands over after its own unsaved-changes check.
    pub fn request_leave(&mut self, leave: crate::editor::Leave) {
        self.request(Pending::Leave(leave));
    }
    pub fn busy(&self) -> bool {
        self.job.is_some() || self.file_dialog.busy()
    }
    /// An unsaved new track, created synchronously.
    pub fn new_document_for_test(&mut self) {
        let document = Document::create(&model::NewTrack::default()).unwrap();
        self.install_document(History::unsaved(document), None, Vec::new());
    }
    pub fn pending_leave(&self) -> Option<crate::editor::Leave> {
        match &self.pending {
            Some(Pending::Leave(leave)) => Some(*leave),
            _ => None,
        }
    }
    /// Answer the unsaved-changes dialog with Discard.
    pub fn discard_for_test(&mut self) {
        let pending = self.pending.take().unwrap();
        self.perform(pending);
    }
    pub fn document_for_test(&self) -> Option<&Document> {
        self.history.as_ref().map(|h| &h.document)
    }
    /// The open track for the car editor's handling lab, with its file when
    /// the document has no unsaved changes.
    pub fn track_source(&self) -> Option<(&Document, Option<&std::path::Path>)> {
        let history = self.history.as_ref()?;
        let path = self.path.as_deref().filter(|_| !history.dirty());
        Some((&history.document, path))
    }
    pub fn new(path: Option<PathBuf>, data: PathBuf, tracks: Option<PathBuf>) -> Self {
        let mut editor = Self {
            history: None,
            path: None,
            disk: vec![],
            job: None,
            file_dialog: FileDialog::default(),
            pending: None,
            status: "Create a new track or open a GR2 .track or GR1 .trk file".into(),
            error: None,
            tool: Tool::Select,
            layer: Layer::Objects,
            selected: None,
            group: Vec::new(),
            snap: model::Snap::default(),
            catalog: catalog::Catalog::default(),
            simulation: simulation::Simulator::default(),
            outlines: outline::Outlines::default(),
            axis: None,
            offset_field: None,
            placement: None,
            surface: 0,
            radius: 2.,
            height: 0.35,
            strength: 0.003,
            kind: 10,
            style: 0,
            heading: 90.,
            gate_width: 15.,
            boundary: 5.,
            visible: [true; 5],
            limiters: true,
            limiter: default(),
            height_view: false,
            height_opacity: 0.5,
            texture: None,
            height_texture: None,
            refresh: true,
            zoom: 1.,
            pan: Vec2::ZERO,
            gesture: None,
            inspector_gesture: None,
            rotation: None,
            last: None,
            flatten_confirm: false,
            nearest_map_colors: false,
            new_track: None,
            gr1_import: None,
            calibration: Calibration::default(),
            import_control: None,
            import_cancelled: false,
            optimizing: None,
            optimize_patience: optimizer::PATIENCE,
            reset_preview: false,
            import_notes: Vec::new(),
            suggested_name: "Untitled".into(),
            left: None,
            wrote: false,
            data,
            tracks,
            car_dirs: Vec::new(),
        };
        if let Some(path) = path {
            editor.load(path);
        }
        editor
    }
    fn dirty(&self) -> bool {
        self.history.as_ref().is_some_and(History::dirty)
    }
    fn load(&mut self, path: PathBuf) {
        self.load_file(path, false);
    }
    fn load_file(&mut self, path: PathBuf, force_gr1: bool) {
        self.status = "Opening and validating track…".into();
        self.job = Some(std::thread::spawn(move || {
            let path = std::fs::canonicalize(path)?;
            let bytes = read_bounded(&path, MAX_SIZE)?;
            if !force_gr1 && bytes.starts_with(b"GR2TRK") {
                let doc = Document::decode(&bytes)?;
                Ok(Completed::Load(path, bytes, doc))
            } else {
                anyhow::ensure!(
                    !bytes.starts_with(b"GR2TRK"),
                    "Choose a GR1 .trk file to import"
                );
                reverserally_engine::assets::track::Track::decode(&bytes)?;
                Ok(Completed::Gr1Source(path, bytes))
            }
        }));
    }
    fn start_gr1_import(&mut self, options: Gr1Import) {
        if options.mode == Gr1Mode::Keep {
            self.status = "Opening GR1 track…".into();
            self.job = Some(std::thread::spawn(move || {
                let document = Document::decode_trk(&options.bytes)?;
                Ok(Completed::Load(options.source, options.bytes, document))
            }));
            return;
        }
        self.status = "Importing GR1 track…".into();
        self.import_cancelled = false;
        let control = reverserally_engine::terrain_materials::Control::default();
        self.import_control =
            (options.mode == Gr1Mode::Anime || options.fit).then(|| control.clone());
        let data = self.data.clone();
        let chosen = if options.fit {
            self.calibration.chosen.clone()
        } else {
            Vec::new()
        };
        self.job = Some(std::thread::spawn(move || {
            let name = options
                .source
                .file_stem()
                .unwrap_or_default()
                .to_string_lossy();
            let cars = model::gr1::load_calibration(&chosen)?;
            let imported = if options.mode == Gr1Mode::Anime {
                model::gr1::import_with_anime(
                    &options.bytes,
                    &name,
                    &options.source,
                    &data,
                    &control,
                    &cars,
                )?
            } else {
                model::gr1::import(&options.bytes, &name, &cars, &control)?
            };
            Ok(Completed::ImportGr1(options.source, imported))
        }));
    }
    /// Optimize the AI line on the file worker with the chosen cars.
    fn start_optimize(&mut self) {
        let Some(history) = &self.history else {
            return;
        };
        let document = history.document.clone();
        let chosen = self.calibration.chosen.clone();
        let patience = self.optimize_patience;
        let running = optimizer::Running::new(
            document.clone(),
            chosen.iter().map(|c| c.name.clone()).collect(),
            patience,
        );
        let (control, progress) = (running.control.clone(), running.progress.clone());
        self.optimizing = Some(running);
        self.status = "Optimizing the AI line…".into();
        self.job = Some(std::thread::spawn(move || {
            let cars = model::gr1::load_calibration(&chosen)?;
            let outcome =
                model::optimize::optimize(&document, &cars, patience, &control, &progress)?;
            Ok(Completed::Optimized(outcome))
        }));
    }
    fn cancel_gr1_import(&mut self) {
        if let Some(control) = &self.import_control {
            control.cancel();
            self.import_cancelled = true;
            self.status = "Cancelling import…".into();
        }
    }
    /// File dialogs start beside the open track, else in the game's tracks folder.
    fn dialog_directory(&self) -> Option<&std::path::Path> {
        self.path
            .as_ref()
            .and_then(|p| p.parent())
            .or(self.tracks.as_deref())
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
        let Some((action, path)) = self.file_dialog.poll(owner) else {
            return;
        };
        match action {
            TrackFile::Open => self.load(path),
            TrackFile::ImportGr1 => self.load_file(path, true),
            TrackFile::Save => self.save_to(path),
            TrackFile::ImportMap(format) => self.read_map(format, path),
            TrackFile::ExportMap(format) => self.write_map(format, path),
            TrackFile::SimulationCar => self.simulation.load_car(path),
        }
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
            Pending::New(options) => {
                self.status = "Creating track…".into();
                self.job = Some(std::thread::spawn(move || {
                    Ok(Completed::New(Document::create(&options)?))
                }));
            }
            Pending::Open => self.file_dialog.request(
                TrackFile::Open,
                DialogKind::Open,
                self.dialog()
                    .add_filter("GeneRally tracks (GR2 / GR1)", &["track", "trk"]),
            ),
            Pending::ImportGr1 => self.file_dialog.request(
                TrackFile::ImportGr1,
                DialogKind::Open,
                self.dialog()
                    .set_title("Open GR1 track")
                    .add_filter("GeneRally 1 track", &["trk"]),
            ),
            Pending::Leave(leave) => self.left = Some(leave),
        }
    }
    fn save(&mut self) {
        self.finish_gesture();
        if self.history.is_none() || self.busy() {
            return;
        }
        let name = self
            .path
            .as_ref()
            .and_then(|p| p.file_stem())
            .unwrap_or_else(|| std::ffi::OsStr::new("Untitled"))
            .to_string_lossy();
        let extension = self
            .history
            .as_ref()
            .map_or("track", |h| h.document.extension());
        let gr1 = extension == "trk";
        let dialog = self
            .dialog()
            .set_title(if gr1 {
                "Save GR1 track as"
            } else {
                "Save GR2 track as"
            })
            .add_filter(
                if gr1 {
                    "GeneRally 1 track"
                } else {
                    "GeneRally 2 track"
                },
                &[extension],
            )
            .set_file_name(if self.path.is_some() {
                format!("{name}-edited.{extension}")
            } else {
                format!("{}.{extension}", self.suggested_name)
            });
        self.file_dialog
            .request(TrackFile::Save, DialogKind::Save, dialog);
    }
    fn save_to(&mut self, mut path: PathBuf) {
        let Some(history) = &self.history else { return };
        if path.extension().is_none() {
            path.set_extension(history.document.extension());
        }
        // Normalize both the opened file and destination, including Windows'
        // verbatim prefix, before checking for edits made outside this session.
        let normalized = (|| -> std::io::Result<PathBuf> {
            if path.try_exists()? {
                std::fs::canonicalize(&path)
            } else {
                std::path::absolute(&path)
            }
        })();
        path = match normalized {
            Ok(path) => path,
            Err(error) => {
                self.error = Some(error.to_string());
                return;
            }
        };
        let expected = if self.path.as_ref() == Some(&path) {
            Some(self.disk.clone())
        } else {
            match path.try_exists() {
                Ok(false) => None,
                Ok(true) => match read_bounded(&path, MAX_SIZE) {
                    Ok(b) => Some(b),
                    Err(e) => {
                        self.error = Some(format!("Cannot verify destination: {e:#}"));
                        return;
                    }
                },
                Err(e) => {
                    self.error = Some(e.to_string());
                    return;
                }
            }
        };
        let doc = history.document.clone();
        self.status = "Validating, compressing and saving…".into();
        self.job = Some(std::thread::spawn(move || {
            let bytes = model::save_as(&doc, &path, expected.as_deref())?;
            Ok(Completed::Save(path, bytes))
        }));
    }
    fn import_map(&mut self, format: MapFormat) {
        self.finish_gesture();
        if self.history.is_none() || self.busy() {
            return;
        }
        let dialog = rfd::AsyncFileDialog::new().set_title(format!("Import {}", format.name()));
        let dialog = if format == MapFormat::HeightFloat {
            dialog.add_filter("Raw little-endian float32 (256 × 256)", &["f32"])
        } else {
            dialog.add_filter("PNG or BMP map", &["png", "bmp"])
        };
        self.file_dialog
            .request(TrackFile::ImportMap(format), DialogKind::Open, dialog);
    }
    fn read_map(&mut self, format: MapFormat, path: PathBuf) {
        let nearest = self.nearest_map_colors;
        let gr1 = self.history.as_ref().is_some_and(|h| h.document.is_gr1());
        self.status = format!("Reading and validating {}…", format.name());
        self.job = Some(std::thread::spawn(move || {
            let bytes = read_bounded(&path, maps::FILE_LIMIT)?;
            let map = maps::decode_for(&bytes, format, gr1, nearest)?;
            Ok(Completed::ImportMap(path, map))
        }));
    }
    fn export_map(&mut self, format: MapFormat) {
        self.finish_gesture();
        if self.history.is_none() || self.busy() {
            return;
        }
        let name = self
            .path
            .as_ref()
            .and_then(|p| p.file_stem())
            .unwrap_or_else(|| std::ffi::OsStr::new("Untitled"))
            .to_string_lossy();
        let suffix = if format == MapFormat::Surface {
            "surface"
        } else {
            "height"
        };
        let dialog = rfd::AsyncFileDialog::new()
            .set_title(format!("Export {}", format.name()))
            .add_filter(format.name(), &[format.extension()])
            .set_file_name(format!("{name}-{suffix}.{}", format.extension()));
        self.file_dialog
            .request(TrackFile::ExportMap(format), DialogKind::Save, dialog);
    }
    fn write_map(&mut self, format: MapFormat, mut path: PathBuf) {
        let Some(history) = &self.history else { return };
        if path.extension().is_none() {
            path.set_extension(format.extension());
        }
        let expected = match path.try_exists() {
            Ok(false) => None,
            Ok(true) => match read_bounded(&path, maps::FILE_LIMIT) {
                Ok(bytes) => Some(bytes),
                Err(error) => {
                    self.error = Some(format!("Cannot verify export destination: {error}"));
                    return;
                }
            },
            Err(error) => {
                self.error = Some(error.to_string());
                return;
            }
        };
        let document = history.document.clone();
        self.status = format!("Exporting {}…", format.name());
        self.job = Some(std::thread::spawn(move || {
            maps::export(&document, format, &path, expected.as_deref())?;
            Ok(Completed::ExportMap(path))
        }));
    }
    fn poll(&mut self) {
        self.calibration.poll();
        if let Some(control) = &self.import_control
            && !self.import_cancelled
        {
            let progress = control.progress();
            if !progress.is_empty() {
                self.status = progress;
            }
        }
        if !self.job.as_ref().is_some_and(|j| j.is_finished()) {
            return;
        }
        let result = self
            .job
            .take()
            .unwrap()
            .join()
            .unwrap_or_else(|_| Err(anyhow::anyhow!("File worker stopped unexpectedly")));
        self.import_control = None;
        let optimized = self.optimizing.take().map(|running| running.before);
        if std::mem::take(&mut self.import_cancelled) {
            self.status = "Import cancelled; current document retained".into();
            return;
        }
        match result {
            Ok(Completed::Gr1Source(source, bytes)) => {
                self.gr1_import = Some(Gr1Import {
                    source,
                    bytes,
                    mode: Gr1Mode::Nearest,
                    fit: true,
                });
                self.calibration.list(&self.car_dirs, &self.data);
                self.status = "Choose how to open the GR1 track".into();
            }
            Ok(Completed::ImportGr1(source, imported)) => {
                self.install_document(History::unsaved(imported.document.into()), None, Vec::new());
                self.suggested_name = source
                    .file_stem()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .into_owned();
                self.import_notes = imported.notes;
                self.status = format!(
                    "Imported {} as GR2 • Save As to keep the conversion",
                    source.display()
                );
            }
            Ok(Completed::New(doc)) => {
                self.install_document(History::unsaved(doc), None, Vec::new());
                self.status =
                    "New track • add terrain, checkpoints and AI lines, then Save As".into();
            }
            Ok(Completed::ImportMap(path, map)) => {
                let mapped = map.mapped_pixels;
                let before = self.history.as_ref().map(|h| h.document.clone());
                self.edit(|d| map.apply(d));
                let conversion = if mapped > 0 {
                    format!(" • {mapped} pixels matched to nearest surface colours")
                } else {
                    String::new()
                };
                let changed = before
                    .as_ref()
                    .zip(self.history.as_ref())
                    .is_some_and(|(before, h)| !h.document.same_content(before));
                self.status = format!(
                    "Imported {}{conversion} • {}",
                    path.display(),
                    if changed {
                        "Undo restores the previous map"
                    } else {
                        "Map unchanged"
                    }
                );
            }
            Ok(Completed::Optimized(outcome)) => {
                self.status = optimizer::summary(&outcome);
                let unchanged = optimized
                    .zip(self.history.as_ref())
                    .is_some_and(|(before, h)| h.document.same_content(&before));
                if let Some(document) = outcome.document {
                    if unchanged {
                        self.edit(|d| {
                            *d = document;
                            Ok(())
                        });
                    } else {
                        self.status =
                            "The track changed while optimizing; its AI line is kept".into();
                    }
                }
            }
            Ok(Completed::ExportMap(path)) => {
                self.wrote = true;
                self.status = format!("Exported {} • track save state unchanged", path.display());
            }
            Ok(Completed::Load(path, bytes, doc)) => {
                self.status = if doc.is_gr1() {
                    "GR1 track opened • saving an edit writes version 1.20; course edits clear stored laps"
                } else {
                    "Track opened • native precision retained"
                }
                .into();
                self.install_document(History::new(doc), Some(path), bytes);
            }
            Ok(Completed::Save(path, bytes)) => {
                self.wrote = true;
                self.history.as_mut().unwrap().mark_saved();
                self.status = format!("Saved {}", path.display());
                self.path = Some(path);
                self.disk = bytes;
            }
            Err(e) => {
                self.error = Some(format!("{e:#}"));
                self.status = "File operation failed; current document retained".into();
            }
        }
    }
    fn install_document(&mut self, history: History, path: Option<PathBuf>, disk: Vec<u8>) {
        self.import_notes.clear();
        self.suggested_name = "Untitled".into();
        self.history = Some(history);
        self.path = path;
        self.disk = disk;
        self.selected = None;
        self.group.clear();
        self.gesture = None;
        self.limiter = default();
        self.inspector_gesture = None;
        self.rotation = None;
        self.last = None;
        self.zoom = 1.;
        self.pan = Vec2::ZERO;
        self.texture = None;
        self.refresh = true;
        self.reset_preview = true;
    }
    fn edit(&mut self, action: impl FnOnce(&mut Document) -> anyhow::Result<()>) {
        if let Some(h) = self.history.as_mut() {
            let before = h.document.clone();
            match action(&mut h.document) {
                Ok(()) => {
                    if !h.document.same_content(&before) {
                        self.refresh = true;
                    }
                    if self.inspector_gesture.is_none() {
                        h.commit(before);
                    }
                }
                Err(e) => {
                    h.document = before;
                    self.error = Some(e.to_string());
                }
            }
        }
    }
    fn numeric_response(&mut self, response: &egui::Response) {
        if (response.drag_started() || response.dragged() || response.drag_stopped())
            && self.inspector_gesture.is_none()
        {
            self.finish_gesture();
            self.inspector_gesture = self.history.as_ref().map(|h| h.document.clone());
        }
    }
    fn finish_inspector_gesture(&mut self) {
        if let Some(before) = self.inspector_gesture.take()
            && let Some(h) = &mut self.history
        {
            h.commit(before);
        }
    }
    fn finish_inspector_frame(&mut self, ctx: &egui::Context) {
        if self.inspector_gesture.is_some() {
            if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
                if let Some(before) = self.inspector_gesture.take()
                    && let Some(h) = &mut self.history
                {
                    h.document = before;
                    self.refresh = true;
                }
            } else if ctx.input(|i| !i.pointer.primary_down()) {
                self.finish_inspector_gesture();
            }
        }
    }
    fn preview_action(&mut self, action: crate::editor_preview::Action) {
        match action {
            crate::editor_preview::Action::Stroke {
                points,
                radius,
                brush,
            } => {
                self.edit(|d| {
                    let mut previous = None;
                    for point in points {
                        if let Some(point) = point {
                            d.brush(
                                previous.unwrap_or(point),
                                point,
                                radius.min(d.size()),
                                brush,
                            )?;
                        }
                        previous = point;
                    }
                    Ok(())
                });
            }
            crate::editor_preview::Action::ResetNode(index) => self.simulation.reset_node(index),
            crate::editor_preview::Action::SelectRecord(layer, index) => {
                self.group.clear();
                self.selected = index.map(|i| (layer, i));
                self.layer = layer;
            }
            crate::editor_preview::Action::OffsetRecord(layer, index, record) => {
                self.edit(|d| {
                    anyhow::ensure!(index < d.count(layer), "AI line node no longer exists");
                    d.put_record(layer, index, &record)
                });
            }
            crate::editor_preview::Action::MoveRecord(layer, index, position) => {
                self.edit(|d| {
                    anyhow::ensure!(index < d.count(layer), "Record no longer exists");
                    let mut r = d.record(layer, index);
                    r.values[..2].copy_from_slice(&position);
                    d.put_record(layer, index, &r)
                });
            }
            crate::editor_preview::Action::PlaceRecord(layer, position) => {
                self.place(layer, position)
            }

            crate::editor_preview::Action::ToggleSelect(index) => self.select_object(index, true),
            crate::editor_preview::Action::Place(position, heading) => {
                self.heading = heading;
                self.place(Layer::Objects, position);
            }
            crate::editor_preview::Action::Rotate { index, heading } => {
                let indices = self.object_selection(index);
                self.edit(|document| {
                    anyhow::ensure!(
                        index < document.count(Layer::Objects),
                        "Object no longer exists"
                    );
                    let mut record = document.record(Layer::Objects, index);
                    if indices.len() > 1 {
                        return document.transform_objects(
                            &indices,
                            [record.values[0], record.values[1]],
                            [0., 0.],
                            heading - record.values[2],
                        );
                    }
                    record.values[2] = heading;
                    document.put_record(Layer::Objects, index, &record)
                });
            }

            crate::editor_preview::Action::Select(index) => {
                self.select_object(index, false);
                self.layer = Layer::Objects;
            }
            crate::editor_preview::Action::Move { index, position } => {
                let indices = self.object_selection(index);
                self.edit(|document| {
                    anyhow::ensure!(
                        index < document.count(Layer::Objects),
                        "Object no longer exists"
                    );
                    let mut record = document.record(Layer::Objects, index);
                    if indices.len() > 1 {
                        return document.transform_objects(
                            &indices,
                            [0., 0.],
                            [
                                position[0] - record.values[0],
                                position[1] - record.values[1],
                            ],
                            0.,
                        );
                    }
                    record.values[..2].copy_from_slice(&position);
                    document.put_record(Layer::Objects, index, &record)
                });
            }
        }
    }
    fn pan_view(&mut self, keys: &ButtonInput<KeyCode>, dt: f32) {
        if self.history.is_none()
            || self.gesture.is_some()
            || self.rotation.is_some()
            || self.placement.is_some()
            || self.limiter.dragging()
            || keys.any_pressed([
                KeyCode::ControlLeft,
                KeyCode::ControlRight,
                KeyCode::SuperLeft,
                KeyCode::SuperRight,
                KeyCode::AltLeft,
                KeyCode::AltRight,
            ])
        {
            return;
        }
        let axis = |positive, negative| {
            f32::from(keys.pressed(positive)) - f32::from(keys.pressed(negative))
        };
        // Move the camera in screen directions by translating the map oppositely.
        // Screen-space speed keeps fine navigation manageable at every zoom level.
        let movement = Vec2::new(
            axis(KeyCode::KeyA, KeyCode::KeyD),
            axis(KeyCode::KeyW, KeyCode::KeyS),
        );
        let speed = if keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]) {
            1600.
        } else {
            400.
        };
        self.pan += movement.normalized() * speed * dt.clamp(0., 0.1);
    }
    /// Whether a record layer is shown; GR1 limiter gates follow the limiter toggle.
    fn layer_visible(&self, layer: Layer) -> bool {
        if layer == Layer::Limiters {
            return self.limiters;
        }
        LAYERS
            .iter()
            .position(|(l, _, _)| *l == layer)
            .is_some_and(|i| self.visible[i])
    }
    fn object_selection(&self, index: usize) -> Vec<usize> {
        if self.group.contains(&index) {
            self.group.clone()
        } else {
            vec![index]
        }
    }
    fn select_object(&mut self, index: Option<usize>, toggle: bool) {
        if let Some(index) = index {
            if toggle {
                if self.group.contains(&index) {
                    self.group.retain(|&i| i != index);
                } else {
                    self.group.push(index);
                }
                self.selected = self.group.last().map(|&i| (Layer::Objects, i));
            } else {
                if !self.group.contains(&index) {
                    self.group = vec![index];
                }
                self.selected = Some((Layer::Objects, index));
            }
        } else if !toggle {
            self.group.clear();
            self.selected = None;
        }
    }
    fn finish_gesture(&mut self) {
        self.limiter.cancel();
        self.finish_inspector_gesture();
        self.rotation = None;
        self.axis = None;
        self.offset_field = None;
        self.placement = None;
        if let Some(before) = self.gesture.take()
            && let Some(h) = &mut self.history
        {
            h.commit(before);
        }
        self.last = None;
    }
    fn cancel_gesture(&mut self) {
        self.limiter.cancel();
        if let Some(before) = self.gesture.take()
            && let Some(history) = &mut self.history
        {
            history.document = before;
            self.refresh = true;
        }
        self.rotation = None;
        self.axis = None;
        self.offset_field = None;
        self.placement = None;
        self.last = None;
    }
    fn place(&mut self, layer: Layer, position: [f32; 2]) {
        let Some(history) = &self.history else { return };
        let index = history.document.count(layer);
        let position = self.snap.position(position, history.document.size());
        let mut values = vec![position[0], position[1], self.snap.heading(self.heading)];
        match layer {
            Layer::Checkpoints | Layer::Limiters => values.push(self.gate_width),
            Layer::Racing | Layer::PitRoute => values.extend([-self.boundary, self.boundary]),
            Layer::Starts | Layer::Objects => {}
        }
        // GR1 line nodes are points without a heading or corridor.
        values.truncate(history.document.fields(layer));
        let record = Record {
            kind: self.kind,
            style: self.style,
            values,
        };
        self.edit(|d| d.put_record(layer, index, &record));
        if self.error.is_none() {
            self.selected = Some((layer, index));
        }
    }
    fn make_first_ai_node(&mut self) {
        self.finish_gesture();
        if let Some((Layer::Racing, index)) = self.selected {
            self.edit(|d| d.set_first_ai_node(index));
            if self.error.is_none() {
                self.selected = Some((Layer::Racing, 0));
            }
        }
    }
    fn delete(&mut self) {
        self.finish_gesture();
        if self.limiter.active {
            limiter_tools::delete_vertex(self);
            return;
        }
        if let Some((layer, i)) = self.selected {
            let mut indices = if layer == Layer::Objects {
                self.object_selection(i)
            } else {
                vec![i]
            };
            indices.sort_unstable();
            self.edit(|d| {
                for &index in indices.iter().rev() {
                    d.delete_record(layer, index)?;
                }
                Ok(())
            });
            if self.error.is_none() {
                self.selected = None;
                self.group.clear();
            }
        }
    }
    fn duplicate(&mut self) {
        self.finish_gesture();
        if self.limiter.active {
            return;
        }
        let Some((Layer::Objects, index)) = self.selected else {
            return;
        };
        let Some(history) = &self.history else { return };
        let indices = self.object_selection(index);
        let mut records: Vec<_> = indices
            .iter()
            .map(|&i| history.document.record(Layer::Objects, i))
            .collect();
        let next = history.document.count(Layer::Objects);
        let dx = records
            .iter()
            .map(|r| history.document.size() - r.values[0])
            .fold(2., f32::min);
        let dz = records
            .iter()
            .map(|r| history.document.size() - r.values[1])
            .fold(2., f32::min);
        for record in &mut records {
            record.values[0] += dx;
            record.values[1] += dz;
        }
        self.edit(|d| {
            for (offset, record) in records.iter().enumerate() {
                d.put_record(Layer::Objects, next + offset, record)?;
            }
            Ok(())
        });
        if self.error.is_none() {
            self.selected = Some((Layer::Objects, next));
            self.group = (next..next + records.len()).collect();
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
            self.selected = None;
            self.group.clear();
            self.refresh = true;
        }
    }
}

impl Drop for Editor {
    fn drop(&mut self) {
        if let Some(control) = self
            .import_control
            .as_ref()
            .or(self.optimizing.as_ref().map(|running| &running.control))
        {
            control.cancel();
            if let Some(worker) = self.job.take() {
                let _ = worker.join();
            }
        }
    }
}

/// Up to three calibration cars, each from every car in the game's folders.
fn calibration_cars(ui: &mut egui::Ui, calibration: &mut Calibration, id: &str, width: f32) {
    let Some(cars) = &calibration.cars else {
        ui.horizontal(|ui| {
            ui.spinner();
            ui.label("Listing cars…");
        });
        return;
    };
    if cars.is_empty() {
        ui.colored_label(
            ui.visuals().warn_fg_color,
            "No drivable cars in the game's car folders; add some to fit the corridor.",
        );
        return;
    }
    let label = |c: &model::gr1::CalibrationCar| format!("{} · {}", c.name, c.pack);
    let same = |a: &model::gr1::CalibrationCar, b: &model::gr1::CalibrationCar| {
        a.path == b.path && a.index == b.index
    };
    ui.label("Calibration cars");
    let mut chosen: Vec<Option<model::gr1::CalibrationCar>> = (0..model::gr1::MAX_CARS)
        .map(|i| calibration.chosen.get(i).cloned())
        .collect();
    for (slot, choice) in chosen.iter_mut().enumerate() {
        egui::ComboBox::from_id_salt((id, slot))
            .selected_text(choice.as_ref().map_or_else(|| "None".into(), label))
            .width(width)
            .truncate()
            .show_ui(ui, |ui| {
                if slot > 0 && ui.selectable_label(choice.is_none(), "None").clicked() {
                    *choice = None;
                }
                for car in cars {
                    let selected = choice.as_ref().is_some_and(|c| same(c, car));
                    if ui
                        .selectable_label(selected, label(car))
                        .on_hover_text(format!(
                            "{} · estimated top speed {:.0}",
                            car.path.display(),
                            car.top_speed
                        ))
                        .clicked()
                    {
                        *choice = Some(car.clone());
                    }
                }
            });
    }
    let mut kept: Vec<model::gr1::CalibrationCar> = Vec::new();
    for car in chosen.into_iter().flatten() {
        if !kept.iter().any(|k| same(k, &car)) {
            kept.push(car);
        }
    }
    calibration.chosen = kept;
    ui.weak(
        "A slow, a middling and a fast car keep the corridor from suiting only one kind of car.",
    );
}

/// The AI line optimizer's settings, below the simulation controls.
fn optimize_panel(ui: &mut egui::Ui, e: &mut Editor) {
    ui.separator();
    ui.heading("Optimize");
    e.calibration.list(&e.car_dirs, &e.data);
    calibration_cars(ui, &mut e.calibration, "optimize_calibration", 215.);
    ui.horizontal(|ui| {
        ui.label("Stop after");
        ui.add(egui::DragValue::new(&mut e.optimize_patience).range(4..=10_000));
        ui.label("iterations without a gain");
    });
    if ui
        .add_enabled(
            !e.calibration.chosen.is_empty(),
            egui::Button::new("Optimize AI line"),
        )
        .on_hover_text("The chosen cars drive GR2 AI laps on corridors around this AI line until they stop gaining or you stop them. The fastest replaces the line as one undoable edit.")
        .clicked()
    {
        e.start_optimize();
    }
}

fn reset_view(editor: &mut Editor, preview: &mut crate::editor_preview::Preview) {
    editor.cancel_gesture();
    preview.cancel_move();
    if preview.enabled {
        preview.reset_camera();
    } else {
        editor.zoom = 1.;
        editor.pan = Vec2::ZERO;
    }
}

/// An editor mode's keyboard: native key events read in order, and the keys
/// they leave held. bevy_egui 0.42 applies the final modifier state to the
/// entire frame, losing fast press/release chords.
#[derive(SystemParam)]
pub struct EditorKeys<'w, 's> {
    keyboard: MessageReader<'w, 's, KeyboardInput>,
    focus_lost: MessageReader<'w, 's, KeyboardFocusLost>,
    pub held: Local<'s, ButtonInput<KeyCode>>,
}

/// One native key event with the modifiers held once it applies.
pub struct KeyEvent {
    pub code: KeyCode,
    pub pressed: bool,
    pub repeat: bool,
    /// Cmd on macOS, Ctrl elsewhere.
    pub command: bool,
    pub shift: bool,
    pub alt: bool,
}

impl EditorKeys<'_, '_> {
    /// Whether keyboard focus was lost; every held key is then released.
    pub fn take_focus_lost(&mut self) -> bool {
        let lost = self.focus_lost.read().next().is_some();
        if lost {
            *self.held = ButtonInput::default();
        }
        lost
    }

    /// This frame's key events in order, updating the held keys as they apply.
    pub fn read(&mut self) -> impl Iterator<Item = KeyEvent> {
        let held = &mut self.held;
        self.keyboard.read().map(move |event| {
            if event.state.is_pressed() {
                held.press(event.key_code);
            } else {
                held.release(event.key_code);
            }
            let command = if cfg!(target_os = "macos") {
                held.any_pressed([KeyCode::SuperLeft, KeyCode::SuperRight])
            } else {
                held.any_pressed([KeyCode::ControlLeft, KeyCode::ControlRight])
            };
            KeyEvent {
                code: event.key_code,
                pressed: event.state.is_pressed(),
                repeat: event.repeat,
                command,
                shift: held.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]),
                alt: held.any_pressed([KeyCode::AltLeft, KeyCode::AltRight]),
            }
        })
    }
}

pub fn ui(
    mut contexts: EguiContexts,
    mut editor: ResMut<Editor>,
    mut session: ResMut<crate::editor::Session>,
    mut keys: EditorKeys,
    mut preview: ResMut<crate::editor_preview::Preview>,
    mut mode: ResMut<crate::car_editor_ui::Mode>,
) -> Result {
    let ctx = contexts.ctx_mut()?;
    let mut viewport_ui = egui::Ui::new(
        ctx.clone(),
        "viewport".into(),
        egui::UiBuilder::new()
            .layer_id(egui::LayerId::background())
            .max_rect(ctx.viewport_rect()),
    );
    let e = &mut *editor;
    e.poll();
    if std::mem::take(&mut e.reset_preview) {
        e.simulation.clear_track();
        preview.reset_document();
    }
    if !matches!(e.selected, Some((Layer::Objects, _))) {
        e.group.clear();
    }
    if let Some(history) = &e.history {
        let kinds = placeable_kinds(history.document.objects());
        if !kinds.contains(&e.kind) {
            // A document with another object set opened: return to the default kind.
            e.kind = if kinds.contains(&10) { 10 } else { kinds[0] };
            e.style = 0;
        }
    }
    e.simulation.sync(e.history.as_ref().map(|h| &h.document));
    let modal = e.simulation.modal()
        || e.pending.is_some()
        || !e.import_notes.is_empty()
        || e.error.is_some()
        || e.flatten_confirm
        || e.new_track.is_some()
        || e.gr1_import.is_some();
    if keys.take_focus_lost() {
        e.finish_inspector_gesture();
        preview.cancel_move();
        e.cancel_gesture();
    }
    let mut switched_view = false;
    for key in keys.read() {
        if !key.pressed
            || key.repeat
            || e.busy()
            || modal
            || e.catalog.open
            || ctx.text_edit_focused()
            || e.new_track.is_some()
            || e.gr1_import.is_some()
            || key.alt
        {
            continue;
        }
        let (command, shift) = (key.command, key.shift);
        match key.code {
            KeyCode::KeyN if command => {
                e.finish_gesture();
                e.new_track = Some(model::NewTrack::default());
            }
            KeyCode::KeyO if command => e.request(Pending::Open),
            KeyCode::KeyD if command => e.duplicate(),
            KeyCode::KeyS if command => e.save(),
            KeyCode::KeyZ if command => e.undo(shift),
            KeyCode::KeyY if command => e.undo(true),
            KeyCode::Delete if !command => e.delete(),
            KeyCode::Tab if !command && !shift => {
                e.finish_gesture();
                preview.cancel_move();
                preview.enabled = !preview.enabled;
                switched_view = true;
                ctx.input_mut(|i| {
                    i.consume_key(egui::Modifiers::NONE, egui::Key::Tab);
                });
            }
            KeyCode::KeyR if !command => reset_view(e, &mut preview),
            KeyCode::Period if !command => e.simulation.repeat_reset(),
            KeyCode::Escape => e.simulation.pending_reset = None,
            _ => {}
        }
    }
    let busy = e.busy();
    egui::Panel::top("toolbar").show(&mut viewport_ui, |ui| {
        ui.add_space(8.);
        ui.horizontal(|ui| {
            ui.add_enabled_ui(!busy && !modal, |ui| {
                if crate::car_editor_ui::leave_button(ui) {
                    session.leave = Some(crate::editor::Leave::Menu);
                }
            });
            ui.strong("RR Editor");
            ui.separator();
            ui.add_enabled_ui(!busy && !modal, |ui| {
                crate::car_editor_ui::mode_switch(ui, &mut mode);
                ui.separator();
                ui.menu_button("File", |ui| {
                    if ui.button("New…").clicked() {
                        ui.close();
                        e.finish_gesture();
                        e.new_track = Some(model::NewTrack::default());
                    }
                    if ui.button("Open…").clicked() {
                        ui.close();
                        e.request(Pending::Open);
                    }
                    if ui.button("Import GR1…").clicked() {
                        ui.close();
                        e.request(Pending::ImportGr1);
                    }
                    if ui
                        .add_enabled(e.history.is_some(), egui::Button::new("Save As…"))
                        .clicked()
                    {
                        ui.close();
                        e.save();
                    }
                });
                ui.separator();
                if ui
                    .add_enabled(
                        e.history.as_ref().is_some_and(History::can_undo),
                        egui::Button::new("Undo"),
                    )
                    .clicked()
                {
                    e.undo(false);
                }
                if ui
                    .add_enabled(
                        e.history.as_ref().is_some_and(History::can_redo),
                        egui::Button::new("Redo"),
                    )
                    .clicked()
                {
                    e.undo(true);
                }
            });
            ui.separator();
            ui.add_enabled_ui(!busy && !modal, |ui| {
                let was_3d = preview.enabled;
                ui.selectable_value(&mut preview.enabled, false, "2D");
                ui.selectable_value(&mut preview.enabled, true, "3D");
                if was_3d != preview.enabled {
                    e.finish_gesture();
                    preview.cancel_move();
                }
            });
            if busy {
                ui.spinner();
            }
            ui.separator();
            ui.label("Show:");
            for (i, (_, name, _)) in LAYERS.iter().enumerate() {
                layer_button(ui, &mut e.visible[i], ["♟", "⚑", "▥", "↝", "⇢"][i], name);
            }
            if preview.enabled {
                preview.layer_buttons(ui);
            }
            height_controls(ui, &mut e.height_view, &mut e.height_opacity);
            preview.height_opacity = if e.height_view { e.height_opacity } else { 0. };
            let gr1 = e.history.as_ref().is_some_and(|h| h.document.is_gr1());
            layer_button(
                ui,
                &mut e.limiters,
                "⬡",
                if gr1 {
                    "Pit limiters"
                } else {
                    "Pit limiter polygons"
                },
            );
        });
        ui.add_space(8.);
    });
    egui::Panel::bottom("status").show(&mut viewport_ui, |ui| {
        ui.horizontal(|ui| {
            ui.add_enabled_ui(!busy && !modal, |ui| snapping_tools(ui, &mut e.snap));
            ui.separator();
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let dirty = e.dirty();
                let (rect, response) = ui.allocate_exact_size(Vec2::splat(14.), Sense::hover());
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
                if ui
                    .button(if preview.enabled {
                        "Reset camera"
                    } else {
                        "Fit track"
                    })
                    .clicked()
                {
                    reset_view(e, &mut preview);
                }
                ui.label(format!(
                    "{:.0}%",
                    if preview.enabled {
                        preview.zoom_percent()
                    } else {
                        e.zoom * 100.
                    }
                ));
                if preview.enabled
                    && let Some(note) = preview.scenery_status()
                {
                    ui.label(note.lines().next().unwrap_or_default())
                        .on_hover_text(note);
                }
                ui.add(egui::Label::new(&e.status).truncate());
            });
        });
    });
    egui::Panel::left("tools")
        .default_size(TOOLS_WIDTH)
        .size_range(TOOLS_WIDTH * 0.8..=TOOLS_WIDTH * 2.5)
        .show(&mut viewport_ui, |ui| {
            ui.add_enabled_ui(!busy && !modal, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| {
                    if preview.enabled {
                        preview.tools(ui);
                        limiter_tools::set_active(e, preview.limiter_tool);
                        if e.limiter.active {
                            limiter_tools::tools(ui, e);
                        }
                        preview.guidance_options(ui);
                        if preview.brush_tool {
                            if !matches!(
                                e.tool,
                                Tool::Surface
                                    | Tool::Height
                                    | Tool::Raise
                                    | Tool::Lower
                                    | Tool::Smooth
                            ) {
                                e.tool = Tool::Surface;
                            }
                            for (tool, label) in [
                                (Tool::Surface, "Paint surface"),
                                (Tool::Height, "Set height"),
                                (Tool::Raise, "Raise"),
                                (Tool::Lower, "Lower"),
                                (Tool::Smooth, "Smooth"),
                            ] {
                                if ui.selectable_value(&mut e.tool, tool, label).changed() {
                                    preview.cancel_move();
                                }
                            }
                            brush_tools(ui, e);
                        }
                        let objects = e
                            .history
                            .as_ref()
                            .map_or(model::Objects::Gr2, |h| h.document.objects());
                        if let Some(layer) = preview.guidance
                            && preview.append_guidance
                        {
                            let points = objects == model::Objects::Gr1
                                && matches!(layer, Layer::Racing | Layer::PitRoute);
                            if !points {
                                ui.label("Heading °");
                                ui.add(egui::DragValue::new(&mut e.heading).speed(1.));
                            }
                            if matches!(layer, Layer::Checkpoints | Layer::Limiters) {
                                ui.label("Gate width");
                                ui.add(egui::DragValue::new(&mut e.gate_width).range(0.1..=510.));
                            }
                            if matches!(layer, Layer::Racing | Layer::PitRoute) && !points {
                                ui.label("Boundary offset");
                                ui.add(egui::DragValue::new(&mut e.boundary).range(0.1..=255.));
                            }
                        }
                        if preview.place_tool {
                            ui.separator();
                            if ui.button("Browse objects…").clicked() {
                                e.catalog.open = true;
                            }
                            object_picker(ui, objects, &mut e.kind, &mut e.style);
                            ui.label("Heading °");
                            ui.add(egui::DragValue::new(&mut e.heading).speed(1.));
                        }
                    } else {
                        tools(ui, e);
                    }
                    let ai_layer = if preview.enabled {
                        preview.guidance == Some(Layer::Racing)
                    } else {
                        e.layer == Layer::Racing && matches!(e.tool, Tool::Select | Tool::Place)
                    };
                    e.simulation.panel(ui, ai_layer, || {
                        e.file_dialog.request(
                            TrackFile::SimulationCar,
                            DialogKind::Open,
                            rfd::AsyncFileDialog::new().add_filter("GeneRally car pack", &["car"]),
                        );
                    });
                    if ai_layer && e.history.as_ref().is_some_and(|h| !h.document.is_gr1()) {
                        optimize_panel(ui, e);
                    }
                });
            });
        });
    egui::Panel::right("inspector")
        .default_size(INSPECTOR_WIDTH)
        .size_range(INSPECTOR_WIDTH * 0.8..=INSPECTOR_WIDTH * 2.5)
        .show(&mut viewport_ui, |ui| {
            ui.add_enabled_ui(!busy && !modal, |ui| {
                if e.history.is_some() {
                    let max_height = ui.available_height() * 0.6;
                    let height_id = ui.make_persistent_id("track_sections_height");
                    let height = ui.data(|d| d.get_temp::<f32>(height_id)).unwrap_or(100.);
                    let margins = egui::Frame::side_top_panel(ui.style())
                        .total_margin()
                        .sum()
                        .y
                        + 1.;
                    let sections = egui::Panel::bottom("track_sections")
                        .exact_size(height.min(max_height))
                        .show(ui, |ui| {
                            egui::ScrollArea::vertical()
                                .id_salt("track_sections_scroll")
                                .max_height(max_height)
                                .show(ui, |ui| {
                                    preview.conditions_ui(ui);
                                    track_sections(ui, e);
                                })
                                .content_size
                                .y
                        });
                    ui.data_mut(|d| d.insert_temp(height_id, sections.inner + margins));
                }
                egui::ScrollArea::vertical()
                    .id_salt("selection_scroll")
                    .show(ui, |ui| inspector(ui, e));
            });
        });
    egui::CentralPanel::default()
        .frame(
            egui::Frame::new()
                .fill(Color32::from_rgb(22, 27, 33))
                .inner_margin(12.),
        )
        .show(&mut viewport_ui, |ui| {
            ui.add_enabled_ui(
                !busy
                    && !modal
                    && !e.catalog.open
                    && e.job.is_none()
                    && e.pending.is_none()
                    && e.new_track.is_none()
                    && e.gr1_import.is_none()
                    && e.error.is_none(),
                |ui| {
                    if preview.enabled {
                        // Inspector/undo/Open may have changed the document this frame.
                        // Invalidate old picking geometry before accepting any drag.
                        preview.sync(e.history.as_ref().map(|h| (&h.document, e.path.as_deref())));
                        preview.set_selection(
                            e.selected
                                .filter(|(layer, _)| *layer == Layer::Objects)
                                .map(|(_, i)| i),
                        );
                        preview.group = e.group.clone();
                        preview.selected_record = e.selected;
                        preview.snap = e.snap;
                        preview.set_placement(e.kind, e.style, e.heading);
                        preview.set_layers(e.visible);
                        preview.show_limiters = e.limiters;
                        preview.brush_radius = e.radius;
                        preview.brush = match e.tool {
                            Tool::Surface => Brush::Surface(e.surface),
                            Tool::Height => Brush::Height(e.height),
                            Tool::Raise => Brush::Raise(e.strength),
                            Tool::Lower => Brush::Raise(-e.strength),
                            _ => Brush::Smooth,
                        };
                        preview.reset_node_pick = e.simulation.pending_reset.is_some();
                        preview.limiter_dragging = e.limiter.dragging();
                        for action in preview.canvas(ui, &e.simulation) {
                            e.preview_action(action);
                        }
                        let rect = preview.viewport;
                        if preview.limiter_ready() {
                            limiter_tools::canvas(
                                ui,
                                e,
                                rect,
                                |point| preview.limiter_project(rect, point),
                                |pos| preview.limiter_ground(rect, pos),
                            );
                        } else {
                            e.limiter.cancel();
                        }
                    } else {
                        canvas(ui, e);
                    }
                },
            );
        });
    e.finish_inspector_frame(ctx);
    preview.sync(e.history.as_ref().map(|h| (&h.document, e.path.as_deref())));
    if !busy
        && !modal
        && !e.catalog.open
        && e.job.is_none()
        && e.pending.is_none()
        && e.new_track.is_none()
        && e.gr1_import.is_none()
        && e.error.is_none()
        && !e.flatten_confirm
        && !e.simulation.modal()
        && !ctx.text_edit_focused()
        && e.inspector_gesture.is_none()
        && !e.limiter.dragging()
        && ctx.input(|i| i.focused)
    {
        let dt = ctx.input(|i| i.stable_dt);
        if preview.enabled {
            preview.fly(&keys.held, dt);
        } else {
            e.pan_view(&keys.held, dt);
        }
    }
    import_notes_popup(ctx, e);
    if let Some(mut options) = e.gr1_import.take() {
        let mut cancel = false;
        let mut import = false;
        egui::Modal::new("gr1_import".into()).show(ctx, |ui| {
            ui.set_max_width(440.);
            ui.heading("Open GR1 track");
            ui.label(options.source.file_name().unwrap_or_default().to_string_lossy());
            ui.label("Convert to GR2 · terrain scaled from 512 × 512 to 2048 × 2048");
            ui.radio_value(&mut options.mode, Gr1Mode::Nearest, "Nearest neighbour · preserve pixel edges");
            ui.radio_value(&mut options.mode, Gr1Mode::Anime, "Anime upscale · reconstruct smoother edges");
            ui.separator();
            ui.radio_value(&mut options.mode, Gr1Mode::Keep, "Keep as GR1 .trk");
            match options.mode {
                Gr1Mode::Anime => {
                    ui.label("Uses the existing anime upscaler and reuses prepared terrain. First-time preparation needs Windows and Vulkan and may take several minutes.");
                    ui.label("The strongest material at each pixel becomes editable GR2 terrain. This changes saved surface boundaries and may affect driving. Review narrow markings and road edges.");
                }
                Gr1Mode::Keep => {
                    ui.label("Edit the track in GR1's own format: GR1 objects and pit crews, checkpoints, pit limiters and point AI lines.");
                    ui.label("Saving an edit writes version 1.20. Stored lap records survive text and camera edits; any other edit changes the course and clears them.");
                }
                Gr1Mode::Nearest => {}
            }
            if options.mode != Gr1Mode::Keep {
                ui.checkbox(&mut options.fit, "Fit the AI routes by simulated GR2 AI laps");
                if options.fit {
                    ui.label("The chosen cars drive GR2 AI laps on candidate racing corridors for up to three minutes; the fastest one that stays on the road and off scenery replaces the road-edge boundaries. The pit corridor is refitted to the pit lane and checked with every chosen car.");
                    calibration_cars(ui, &mut e.calibration, "import_calibration", 300.);
                }
                ui.weak("Heightmap scaling stays the same. Save As writes a new .track; the original .trk stays unchanged.");
            }
            ui.horizontal(|ui| {
                cancel = ui.button("Cancel").clicked();
                let ready = options.mode == Gr1Mode::Keep
                    || !options.fit
                    || !e.calibration.chosen.is_empty();
                import = ui
                    .add_enabled(
                        ready,
                        egui::Button::new(if options.mode == Gr1Mode::Keep { "Open" } else { "Import" }),
                    )
                    .clicked();
            });
        });
        if import {
            e.start_gr1_import(options);
        } else if !cancel {
            e.gr1_import = Some(options);
        } else {
            e.status = "Import cancelled; current document retained".into();
        }
    }
    if let Some(running) = &mut e.optimizing {
        running.window(ctx);
    }
    if e.import_control.is_some() {
        egui::Modal::new("gr1_upscale_progress".into()).show(ctx, |ui| {
            ui.set_max_width(440.);
            ui.heading("Importing GR1 track");
            ui.spinner();
            ui.label(&e.status);
            if ui
                .add_enabled(!e.import_cancelled, egui::Button::new("Cancel import"))
                .clicked()
            {
                e.cancel_gr1_import();
            }
        });
    }
    if let Some(mut options) = e.new_track.take() {
        let mut cancel = false;
        let mut create = false;
        egui::Modal::new("new_track".into()).show(ctx, |ui| {
            ui.heading("New GR2 track");
            ui.label("Name");
            ui.text_edit_singleline(&mut options.name);
            ui.label("Author");
            ui.text_edit_singleline(&mut options.author);
            ui.horizontal(|ui| {
                ui.label("World size");
                ui.add(egui::DragValue::new(&mut options.size).range(1..=255));
            });
            egui::ComboBox::from_id_salt("new_surface")
                .selected_text(model::SURFACE_NAMES[options.surface as usize])
                .show_ui(ui, |ui| {
                    for (id, name) in model::SURFACE_NAMES.iter().enumerate() {
                        ui.selectable_value(&mut options.surface, id as u8, *name);
                    }
                });
            ui.horizontal(|ui| {
                ui.label("Flat height (0–1)");
                ui.add(
                    egui::DragValue::new(&mut options.height)
                        .range(0.0..=1.0)
                        .speed(0.001),
                );
            });
            ui.label(
                "Starts with eight grid positions and empty scenery, checkpoints and AI lines.",
            );
            ui.weak(
                "Paint or import maps, then add your course. World size is fixed after creation.",
            );
            ui.horizontal(|ui| {
                cancel = ui.button("Cancel").clicked();
                create = ui
                    .add_enabled(!options.name.trim().is_empty(), egui::Button::new("Create"))
                    .clicked();
            });
        });
        if create {
            e.request(Pending::New(options));
        } else if !cancel {
            e.new_track = Some(options);
        }
    }
    if let Some(pending) = e.pending.clone() {
        egui::Modal::new("discard".into()).show(ctx, |ui| {
            ui.heading("Unsaved track changes");
            ui.label("Save As keeps a copy of your edits. Discard continues without saving.");
            ui.horizontal(|ui| {
                if ui.button("Cancel").clicked() {
                    e.pending = None;
                }
                if ui.button("Save As…").clicked() {
                    e.pending = None;
                    e.save();
                }
                if ui.button("Discard changes").clicked() {
                    e.pending = None;
                    e.perform(pending);
                }
            });
        });
    }
    if e.flatten_confirm {
        egui::Modal::new("flatten".into()).show(ctx, |ui| {
            ui.heading("Flatten the entire heightmap?");
            let side = e
                .history
                .as_ref()
                .map_or(model::HEIGHT_SIDE, |h| h.document.height_side());
            ui.label(format!(
                "Set all {side} × {side} samples to {:.6}. This can be undone.",
                e.height
            ));
            ui.horizontal(|ui| {
                if ui.button("Cancel").clicked() {
                    e.flatten_confirm = false;
                }
                if ui.button("Flatten").clicked() {
                    let v = e.height;
                    e.edit(|d| d.flatten(v));
                    e.flatten_confirm = false;
                }
            });
        });
    }
    if let Some(error) = e.error.clone() {
        egui::Modal::new("error".into()).show(ctx, |ui| {
            ui.heading("Could not complete the operation");
            ui.label(error);
            if ui.button("Close").clicked() {
                e.error = None;
            }
        });
    }
    e.simulation.dialogs(ctx);
    if !busy && !modal {
        let objects = e
            .history
            .as_ref()
            .map_or(model::Objects::Gr2, |h| h.document.objects());
        e.catalog.show(ctx, &mut e.kind, &mut e.style, objects);
    }
    if switched_view {
        // Egui may have queued Tab focus navigation before native shortcuts ran.
        // Switching modes must not also focus an inspector field or toolbar button.
        ctx.memory_mut(|m| {
            if let Some(id) = m.focused() {
                m.surrender_focus(id);
            }
        });
    }
    Ok(())
}

/// Default side panel widths; dragging an edge resizes a panel.
const TOOLS_WIDTH: f32 = 250.;
const INSPECTOR_WIDTH: f32 = 270.;

fn snapping_tools(ui: &mut egui::Ui, snap: &mut model::Snap) {
    ui.strong("Snap:");
    let mut grid = snap.grid > 0.;
    if ui.checkbox(&mut grid, "Position grid").changed() {
        snap.grid = if grid { 1. } else { 0. };
    }
    if grid {
        ui.add(
            egui::DragValue::new(&mut snap.grid)
                .range(0.1..=50.)
                .speed(0.1)
                .suffix(" units"),
        );
    }
    let mut angle = snap.angle > 0.;
    if ui.checkbox(&mut angle, "Angle increments").changed() {
        snap.angle = if angle { 15. } else { 0. };
    }
    if angle {
        ui.add(
            egui::DragValue::new(&mut snap.angle)
                .range(1.0..=180.)
                .suffix("°"),
        );
    }
}

fn brush_tools(ui: &mut egui::Ui, e: &mut Editor) {
    let Some(document) = e.history.as_ref().map(|h| &h.document) else {
        return;
    };
    let gr1 = document.is_gr1();
    let (names, colors, paintable) = (
        document.surface_names(),
        document.surface_colors(),
        usize::from(document.paintable_surfaces()),
    );
    if usize::from(e.surface) >= paintable {
        e.surface = 0;
    }
    if e.tool == Tool::Surface {
        ui.strong("Surface");
        egui::Grid::new("surfaces")
            .num_columns(2)
            .spacing([7., 4.])
            .show(ui, |ui| {
                for (i, name) in names[..paintable].iter().enumerate() {
                    let [r, g, b] = colors[i];
                    ui.colored_label(Color32::from_rgb(r, g, b), "■");
                    if ui.selectable_label(e.surface == i as u8, *name).clicked() {
                        e.surface = i as u8;
                    }
                    ui.end_row();
                }
            });
    }
    if matches!(
        e.tool,
        Tool::Surface | Tool::Height | Tool::Raise | Tool::Lower | Tool::Smooth
    ) {
        ui.add_space(8.);
        ui.label("Brush radius (world units)");
        ui.add(egui::Slider::new(&mut e.radius, 0.03..=20.).logarithmic(true));
        if e.tool == Tool::Height {
            ui.label("Native height (0–1)");
            ui.add(
                egui::DragValue::new(&mut e.height)
                    .speed(0.001)
                    .range(0.0..=1.0)
                    .max_decimals(7),
            );
        }
        if matches!(e.tool, Tool::Raise | Tool::Lower) {
            ui.label("Strength per brush sample");
            ui.add(egui::Slider::new(&mut e.strength, 0.0001..=0.02).logarithmic(true));
        }
        if gr1 && e.tool != Tool::Surface {
            ui.weak("GR1 heights are whole steps of 1/255; each sample rounds its change.");
        }
        ui.weak("Drag to paint. Each stroke is one undo step.");
    }
}

fn tools(ui: &mut egui::Ui, e: &mut Editor) {
    ui.add_space(8.);
    ui.heading("Tools");
    ui.add_space(8.);
    let objects = e
        .history
        .as_ref()
        .map_or(model::Objects::Gr2, |h| h.document.objects());
    let gr1 = objects == model::Objects::Gr1;
    // GR1 limiters are gates in the layer list rather than polygons.
    if gr1 && e.tool == Tool::Limiters {
        e.tool = Tool::Select;
    }
    for (tool, label) in [
        (Tool::Select, "Select & move"),
        (Tool::Surface, "Paint surface"),
        (Tool::Height, "Set height"),
        (Tool::Raise, "Raise terrain"),
        (Tool::Lower, "Lower terrain"),
        (Tool::Smooth, "Smooth height"),
        (Tool::Place, "Place / append"),
        (Tool::Limiters, "Pit limiter polygons"),
    ] {
        if gr1 && tool == Tool::Limiters {
            continue;
        }
        if ui.selectable_value(&mut e.tool, tool, label).changed() {
            e.finish_gesture();
        }
    }
    limiter_tools::set_active(e, e.tool == Tool::Limiters);
    ui.separator();
    if e.limiter.active {
        limiter_tools::tools(ui, e);
    }
    brush_tools(ui, e);
    if !gr1 && e.layer == Layer::Limiters {
        e.layer = Layer::Objects;
    }
    if matches!(e.tool, Tool::Select | Tool::Place) {
        ui.strong("Active layer");
        for (layer, name, _) in layers(gr1) {
            ui.selectable_value(&mut e.layer, layer, name);
        }
        if e.tool == Tool::Place {
            ui.add_space(8.);
            if e.layer == Layer::Objects {
                if ui.button("Browse objects…").clicked() {
                    e.catalog.open = true;
                }
                object_picker(ui, objects, &mut e.kind, &mut e.style);
            }
            let points = gr1 && matches!(e.layer, Layer::Racing | Layer::PitRoute);
            if !points {
                ui.label("Native heading (degrees)");
                ui.add(
                    egui::DragValue::new(&mut e.heading)
                        .speed(1.)
                        .range(-3600.0..=3600.0),
                );
            }
            if matches!(e.layer, Layer::Checkpoints | Layer::Limiters) {
                ui.label("Gate width");
                ui.add(
                    egui::DragValue::new(&mut e.gate_width)
                        .speed(0.2)
                        .range(0.1..=510.),
                );
                ui.weak(if e.layer == Layer::Limiters {
                    "Cars entering a limiter gate's side of the pits are speed limited."
                } else {
                    "The last checkpoint is the finish line."
                });
            }
            if points {
                ui.weak(
                    "Click to append a node. GR1 AI lines are points; the AI steers between them.",
                );
            } else if matches!(e.layer, Layer::Racing | Layer::PitRoute) {
                ui.label("Left / right boundary offset");
                ui.add(
                    egui::DragValue::new(&mut e.boundary)
                        .speed(0.1)
                        .range(0.0..=255.),
                );
                ui.weak(
                    "Click to append a node. Set its native heading and offsets in the inspector.",
                );
            }
        }
    }
    ui.separator();
    ui.weak(if gr1 {
        "GR1 .trk • Terrain: 512 × 512\nHeights: 64 × 64 bytes\nPositions in 1/1024 world steps"
    } else {
        "Terrain: 2048 × 2048\nHeights: 256 × 256 float32\nNative headings and styles retained"
    });
    ui.separator();
    ui.label("WASD: move view · Shift: faster\nRight/middle drag: pan · Wheel: zoom\nTab: 2D/3D · R: fit track");
}
pub(super) fn layer_button(ui: &mut egui::Ui, visible: &mut bool, icon: &str, name: &str) {
    if layer_icon(ui, *visible, icon, name).clicked() {
        *visible = !*visible;
    }
}
fn height_controls(ui: &mut egui::Ui, visible: &mut bool, opacity: &mut f32) {
    let response = layer_icon(ui, *visible, "▧", "View height");
    egui::Popup::menu(&response)
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .show(|ui| {
            ui.checkbox(visible, "Show height");
            ui.add_enabled_ui(*visible, |ui| {
                let mut percent = *opacity * 100.;
                if ui
                    .add(
                        egui::Slider::new(&mut percent, 0.0..=100.0)
                            .text("Opacity")
                            .suffix("%"),
                    )
                    .changed()
                {
                    *opacity = percent / 100.;
                }
            });
            ui.horizontal(|ui| {
                for (height, label) in [(0., "Low (p2)"), (0.5, "Mid"), (1., "High (p98)")] {
                    let [r, g, b] = model::height_color(height);
                    ui.colored_label(Color32::from_rgb(r, g, b), label);
                }
            });
        });
}
fn layer_icon(ui: &mut egui::Ui, visible: bool, icon: &str, name: &str) -> egui::Response {
    let fill = if visible {
        Color32::from_rgb(45, 75, 88)
    } else {
        Color32::from_rgb(150, 44, 44)
    };
    let response = ui
        .add(egui::Button::new("").fill(fill).min_size(Vec2::splat(25.)))
        .on_hover_text(name);
    let painter = ui.painter();
    let center = response.rect.center();
    let stroke = Stroke::new(1.5, Color32::WHITE);
    let p = |x: f32, y: f32| center + Vec2::new(x, y);
    let line = |a, b| {
        painter.line_segment([a, b], stroke);
    };
    match icon {
        "♟" => {
            let points = vec![
                p(0., -8.),
                p(7., -4.),
                p(7., 4.),
                p(0., 8.),
                p(-7., 4.),
                p(-7., -4.),
            ];
            painter.add(egui::Shape::closed_line(points, stroke));
            line(p(-7., -4.), p(0., 0.));
            line(p(7., -4.), p(0., 0.));
            line(p(0., 0.), p(0., 8.));
        }
        "⚑" => {
            line(p(-6., 8.), p(-6., -8.));
            for y in 0..2 {
                for x in 0..3 {
                    if (x + y) % 2 == 0 {
                        painter.rect_filled(
                            Rect::from_min_size(
                                p(-5. + x as f32 * 4., -8. + y as f32 * 4.),
                                Vec2::splat(4.),
                            ),
                            0.,
                            Color32::WHITE,
                        );
                    }
                }
            }
        }
        "▥" => {
            line(p(-7., 8.), p(-7., -8.));
            line(p(7., 8.), p(7., -8.));
            line(p(-7., -4.), p(7., -4.));
            line(p(-7., 4.), p(7., 4.));
        }
        "↝" | "⇢" => {
            let points = if icon == "↝" {
                vec![p(-7., 6.), p(-4., -5.), p(3., -6.), p(7., 5.)]
            } else {
                vec![p(-7., 5.), p(-1., 5.), p(-1., -5.), p(7., -5.)]
            };
            painter.add(egui::Shape::line(points.clone(), stroke));
            painter.circle_filled(points[0], 2., Color32::WHITE);
            painter.arrow(points[2], points[3] - points[2], stroke);
        }
        "⬡" => {
            painter.add(egui::Shape::closed_line(
                (0..6)
                    .map(|i| {
                        let a = i as f32 * std::f32::consts::TAU / 6.;
                        p(a.cos() * 8., a.sin() * 8.)
                    })
                    .collect(),
                stroke,
            ));
        }
        "▧" => {
            painter.add(egui::Shape::closed_line(
                vec![p(-8., 7.), p(-2., -7.), p(2., 1.), p(5., -3.), p(8., 7.)],
                stroke,
            ));
        }
        _ => {
            for y in [-5., 0., 5.] {
                painter.add(egui::Shape::line(
                    vec![
                        p(-8., y + 1.),
                        p(-4., y - 1.),
                        p(0., y + 1.),
                        p(4., y - 1.),
                        p(8., y + 1.),
                    ],
                    stroke,
                ));
            }
        }
    }
    response
}
fn object_name(objects: model::Objects, kind: u8) -> String {
    if objects == model::Objects::Gr1 {
        return model::trk::object_name(kind);
    }
    gr2_objects::source(kind)
        .map(|s| s.name.to_owned())
        .unwrap_or_else(|| match kind {
            1 => "Pit crew".into(),
            2 => "Invisible wall".into(),
            14 => "Fence".into(),
            16 => "Hay bale".into(),
            17 => "Hedge".into(),
            41 => "Light".into(),
            42 => "Telephone pole".into(),
            43 => "Stone".into(),
            45 => "Concrete post".into(),
            102 => "Person".into(),
            _ => format!("Preserved type {kind}"),
        })
}
fn cycle_closed_combo(
    ui: &mut egui::Ui,
    response: &egui::Response,
    open: bool,
    index: &mut usize,
    count: usize,
) {
    if open || count == 0 || !ui.is_enabled() {
        return;
    }
    let mut step = 0_isize;
    if response.hovered() {
        step = ui.input_mut(|i| {
            let delta: f32 = i
                .events
                .iter()
                .filter_map(|event| match event {
                    egui::Event::MouseWheel { delta, .. } => Some(delta.y),
                    _ => None,
                })
                .sum();
            i.events
                .retain(|event| !matches!(event, egui::Event::MouseWheel { .. }));
            i.smooth_scroll_delta = Vec2::ZERO;
            if delta > 0. {
                -1
            } else if delta < 0. {
                1
            } else {
                0
            }
        });
    }
    if (response.hovered() || response.has_focus()) && !ui.ctx().text_edit_focused() {
        ui.input_mut(|i| {
            if i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowUp)
                || i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowLeft)
            {
                step = -1;
            }
            if i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowDown)
                || i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowRight)
            {
                step = 1;
            }
        });
    }
    if step != 0 {
        *index = index.saturating_add_signed(step).min(count - 1);
    }
}

/// Kinds the Place tool offers for a document's object set.
fn placeable_kinds(objects: model::Objects) -> Vec<u8> {
    if objects == model::Objects::Gr1 {
        return model::trk::object_kinds().collect();
    }
    [1, 2, 14, 16, 17, 41, 42, 43, 45, 102]
        .into_iter()
        .chain(gr2_objects::SPECS.iter().map(|s| s.source))
        .collect()
}

fn object_picker(ui: &mut egui::Ui, objects: model::Objects, kind: &mut u8, style: &mut u8) {
    let kinds = placeable_kinds(objects);
    let before = *kind;
    let combo = egui::ComboBox::from_id_salt("object_kind")
        .selected_text(object_name(objects, *kind))
        .width(215.)
        .show_ui(ui, |ui| {
            for &id in &kinds {
                ui.selectable_value(kind, id, object_name(objects, id));
            }
        });
    let mut index = kinds.iter().position(|id| id == kind).unwrap_or(0);
    let previous = index;
    cycle_closed_combo(
        ui,
        &combo.response,
        combo.inner.is_some(),
        &mut index,
        kinds.len(),
    );
    if index != previous {
        *kind = kinds[index];
    }
    if *kind != before {
        *style = 0;
    }
    if objects == model::Objects::Gr1 {
        *style = 0;
    } else if let Some(spec) = gr2_objects::source(*kind) {
        let combo = egui::ComboBox::from_id_salt("object_style")
            .selected_text(
                spec.styles
                    .get(*style as usize)
                    .map_or("Preserved unknown style", |s| s.name),
            )
            .width(215.)
            .show_ui(ui, |ui| {
                for (i, s) in spec.styles.iter().enumerate() {
                    ui.selectable_value(style, i as u8, s.name);
                }
            });
        let mut index = *style as usize;
        let previous = index;
        cycle_closed_combo(
            ui,
            &combo.response,
            combo.inner.is_some(),
            &mut index,
            spec.styles.len(),
        );
        if index != previous {
            *style = index as u8;
        }
    } else {
        ui.label(format!("Style {}", *style));
    }
}

fn import_notes_popup(ctx: &egui::Context, e: &mut Editor) {
    if e.import_notes.is_empty() {
        return;
    }
    let mut close = false;
    egui::Modal::new("import_notes".into()).show(ctx, |ui| {
        ui.set_width(480.);
        ui.heading("Import complete");
        ui.label(&e.suggested_name);
        ui.separator();
        egui::ScrollArea::vertical()
            .max_height((ctx.viewport_rect().height() - 180.).clamp(100., 500.))
            .show(ui, |ui| {
                for note in &e.import_notes {
                    ui.label(note);
                    ui.add_space(6.);
                }
            });
        ui.separator();
        close = ui.button("Continue").clicked() || ui.input(|i| i.key_pressed(egui::Key::Escape));
    });
    if close {
        e.import_notes.clear();
    }
}

fn inspector(ui: &mut egui::Ui, e: &mut Editor) {
    if e.limiter.active {
        limiter_tools::inspector(ui, e);
        return;
    }
    ui.add_space(8.);
    ui.heading("Inspector");
    let Some(h) = &e.history else {
        ui.add_space(20.);
        ui.label("Create a new track or open an existing .track or .trk file.");
        ui.weak("GR1 .trk files open as GR1 tracks or convert into editable GR2 tracks.");
        return;
    };
    let objects = h.document.objects();
    let gr1 = objects == model::Objects::Gr1;
    if let Some((layer, index)) = e.selected.filter(|(l, i)| *i < h.document.count(*l)) {
        let mut record = h.document.record(layer, index);
        ui.strong(format!(
            "{} #{}",
            layers(gr1)
                .find(|(l, _, _)| *l == layer)
                .map_or("Record", |l| l.1),
            index + 1
        ));
        let old = record.clone();
        if layer == Layer::Objects {
            ui.label(format!(
                "{} selected · Shift-click to toggle",
                e.object_selection(index).len()
            ));
            if e.group.len() > 1 {
                ui.weak("Drag or ±15° transforms the group around the active object. Numeric fields edit only the active object.");
            }
            let (mut duplicate, mut delete) = (false, false);
            ui.horizontal(|ui| {
                duplicate = ui.button("Duplicate · Ctrl+D").clicked();
                delete = ui.button("Delete").clicked();
            });
            if duplicate {
                e.duplicate();
                return;
            }
            if delete {
                e.delete();
                return;
            }
            ui.push_id("selected_object", |ui| {
                object_picker(ui, objects, &mut record.kind, &mut record.style)
            });
        }
        ui.horizontal(|ui| {
            for (i, name) in [(0, "X"), (1, "Z")] {
                ui.label(name);
                let response = ui.add(
                    egui::DragValue::new(&mut record.values[i])
                        .speed(0.1)
                        .max_decimals(7),
                );
                e.numeric_response(&response);
            }
        });
        let mut rotation = 0.;
        // GR1 line nodes are bare points.
        if record.values.len() > 2 {
            ui.horizontal(|ui| {
                ui.label("Heading °");
                let response = ui.add(
                    egui::DragValue::new(&mut record.values[2])
                        .speed(1.)
                        .max_decimals(7),
                );
                e.numeric_response(&response);
                if ui.button("−15°").clicked() {
                    rotation = -15.;
                }
                if ui.button("+15°").clicked() {
                    rotation = 15.;
                }
            });
        }
        let extra: &[&str] = match layer {
            Layer::Checkpoints | Layer::Limiters => &["Width"],
            Layer::Racing | Layer::PitRoute if !gr1 => &["Left offset", "Right offset"],
            _ => &[],
        };
        for (i, name) in extra.iter().enumerate() {
            ui.horizontal(|ui| {
                ui.label(*name);
                let response = ui.add(
                    egui::DragValue::new(&mut record.values[i + 3])
                        .speed(0.1)
                        .max_decimals(7),
                );
                e.numeric_response(&response);
            });
        }
        if record.kind != old.kind || record.style != old.style || record.values != old.values {
            e.edit(|d| d.put_record(layer, index, &record));
        }
        if gr1 {
            ui.weak("GR1 stores positions in 1/1024 steps of the world size and headings in 1/10000 radians.");
        } else if matches!(layer, Layer::Racing | Layer::PitRoute) {
            ui.weak("Move a center to keep its heading and offsets. Drag a red boundary node freely to change its width and the shared heading, or edit these fields.");
        }
        if rotation != 0. {
            record.values[2] = (record.values[2] + rotation).rem_euclid(360.);
            if layer == Layer::Objects {
                e.preview_action(crate::editor_preview::Action::Rotate {
                    index,
                    heading: record.values[2],
                });
            } else {
                e.edit(|d| d.put_record(layer, index, &record));
            }
        }
        if layer != Layer::Objects && ui.button("Delete").clicked() {
            e.delete();
        }
        ui.horizontal(|ui| {
            if ui.button("Previous").clicked() {
                e.selected = Some((layer, index.saturating_sub(1)));
            }
            if ui.button("Next").clicked() {
                let n = e.history.as_ref().unwrap().document.count(layer);
                e.selected = Some((layer, (index + 1).min(n - 1)));
            }
        });
        if layer == Layer::Racing
            && ui
                .add_enabled(index != 0, egui::Button::new("Make first"))
                .on_hover_text("Make this node #1, preserving the AI line's shape and direction.")
                .clicked()
        {
            e.make_first_ai_node();
        }
    }
}

fn byte_property(ui: &mut egui::Ui, e: &mut Editor, i: usize, label: &str) -> egui::Response {
    let mut value = e.history.as_ref().unwrap().document.property(i);
    ui.horizontal(|ui| {
        ui.label(label);
        let response = ui.add(egui::DragValue::new(&mut value).range(0..=255));
        e.numeric_response(&response);
        if response.changed() {
            e.edit(|d| d.set_property(i, value));
        }
        response
    })
    .inner
}

fn track_properties(ui: &mut egui::Ui, e: &mut Editor) {
    let gr1 = e.history.as_ref().unwrap().document.is_gr1();
    for (i, label) in ["Name", "Author", "Description"].iter().enumerate() {
        if gr1 && i == 0 {
            // GR1 tracks take their name from the file.
            continue;
        }
        let mut text = e.history.as_ref().unwrap().document.text(i);
        ui.label(*label);
        let changed = if i == 2 {
            ui.text_edit_multiline(&mut text).changed()
        } else {
            ui.text_edit_singleline(&mut text).changed()
        };
        if changed {
            e.edit(|d| d.set_text(i, &text));
        }
    }
    let mut size = e.history.as_ref().unwrap().document.world_size();
    ui.horizontal(|ui| {
            ui.label("World size");
            let response = ui.add(egui::DragValue::new(&mut size).range(1..=255))
                .on_hover_text(if gr1 {
                    "Scales terrain extent; GR1 positions and gates are fractions of it, so they keep their map positions. Scenery meshes retain their size."
                } else {
                    "Scales terrain extent, positions, checkpoint widths, AI offsets and limiter polygons. Scenery meshes retain their size."
                });
            e.numeric_response(&response);
            if response.changed() {
                // Derive every drag preview from its original document to avoid rounding drift.
                let original = e.inspector_gesture.clone();
                e.edit(|d| {
                    if let Some(original) = original { *d = original; }
                    d.set_world_size(size)
                });
            }
        });
    if gr1 {
        gr1_properties(ui, e);
        return;
    }
    for (i, label) in [(0, "Water level"), (1, "View angle")] {
        byte_property(ui, e, i, label);
    }
    let mut rotation = e.history.as_ref().unwrap().document.rotation();
    ui.horizontal(|ui| {
        ui.label("Track rotation °");
        let response = ui.add(egui::DragValue::new(&mut rotation).range(0..=360));
        e.numeric_response(&response);
        if response.changed() {
            e.edit(|d| d.set_rotation(rotation));
        }
    });
    byte_property(ui, e, 4, "Zoom");
    byte_property(ui, e, 5, "Camera height").on_hover_text(
        "Moves the preview along camera up: 100 is neutral; each step is half a world unit.",
    );
    let doc = &e.history.as_ref().unwrap().document;
    let mut track_type = doc.track_type();
    let old_type = track_type;
    ui.horizontal(|ui| {
        ui.label("Track type");
        egui::ComboBox::from_id_salt("track_type")
            .selected_text(
                model::TRACK_TYPES
                    .iter()
                    .find(|(value, _)| *value == track_type)
                    .map(|(_, label)| *label)
                    .unwrap_or("Unknown (preserved)"),
            )
            .show_ui(ui, |ui| {
                for (value, label) in model::TRACK_TYPES {
                    ui.selectable_value(&mut track_type, value, label);
                }
            });
    });
    if track_type != old_type {
        e.edit(|d| d.set_track_type(track_type));
    }
    let mut real_world = e.history.as_ref().unwrap().document.real_world();
    if ui.checkbox(&mut real_world, "Real world track").changed() {
        e.edit(|d| d.set_real_world(real_world));
    }
    let mut defaults = e.history.as_ref().unwrap().document.defaults();
    let before = defaults;
    ui.checkbox(&mut defaults.use_gr1_objects, "Use GR1 objects")
        .on_hover_text("Use GR1 models and collisions for matching objects, including GR1 versions of GR2 styles. Objects without a GR1 counterpart keep their GR2 representation.");
    ui.separator();
    ui.strong("Race defaults");
    ui.label("Time of day");
    egui::ComboBox::from_id_salt("track_default_time")
        .selected_text(
            defaults
                .default_time_of_day
                .map_or("Unspecified".into(), |v| v.label()),
        )
        .show_ui(ui, |ui| {
            ui.selectable_value(&mut defaults.default_time_of_day, None, "Unspecified");
            use reverserally_engine::lighting::StartTime;
            for (time, label) in [
                (StartTime::MORNING, "Morning · 08:00"),
                (StartTime::NOON, "Noon · 12:00"),
                (StartTime::AFTERNOON, "Afternoon · 16:00"),
                (StartTime::EVENING, "Evening · 18:00"),
                (StartTime::NIGHT, "Night · 00:00"),
            ] {
                ui.selectable_value(&mut defaults.default_time_of_day, Some(time), label);
            }
        });
    if let Some(time) = defaults.default_time_of_day {
        let mut minute = time.minutes();
        if ui
            .add(
                egui::Slider::new(&mut minute, 0..=1439)
                    .custom_formatter(|v, _| {
                        reverserally_engine::lighting::StartTime::from_minutes(v.round() as u16)
                            .unwrap()
                            .label()
                    })
                    .custom_parser(|text| {
                        reverserally_engine::lighting::StartTime::parse(text)
                            .ok()
                            .map(|v| f64::from(v.minutes()))
                    }),
            )
            .changed()
        {
            defaults.default_time_of_day =
                Some(reverserally_engine::lighting::StartTime::from_minutes(minute).unwrap());
        }
    }
    ui.label("Weather");
    egui::ComboBox::from_id_salt("track_default_weather")
        .selected_text(
            defaults
                .default_weather
                .map_or("Unspecified".into(), |v| match v {
                    reverserally_engine::weather::Atmosphere::PartlyCloudy => {
                        "Partly cloudy".into()
                    }
                    other => format!("{other:?}"),
                }),
        )
        .show_ui(ui, |ui| {
            ui.selectable_value(&mut defaults.default_weather, None, "Unspecified");
            use reverserally_engine::weather::Atmosphere;
            for (weather, label) in [
                (Atmosphere::Clear, "Clear"),
                (Atmosphere::PartlyCloudy, "Partly cloudy"),
                (Atmosphere::Overcast, "Overcast"),
                (Atmosphere::Foggy, "Foggy"),
            ] {
                ui.selectable_value(&mut defaults.default_weather, Some(weather), label);
            }
        });
    ui.label("Rain probability (random weather)");
    egui::ComboBox::from_id_salt("track_rain_probability")
        .selected_text(defaults.rain_probability.map_or("Unspecified".into(), |v| {
            format!("{v:?} · {}%", v.percent())
        }))
        .show_ui(ui, |ui| {
            ui.selectable_value(&mut defaults.rain_probability, None, "Unspecified");
            for probability in [
                model::RainProbability::None,
                model::RainProbability::Low,
                model::RainProbability::Medium,
                model::RainProbability::High,
            ] {
                ui.selectable_value(
                    &mut defaults.rain_probability,
                    Some(probability),
                    format!("{probability:?} · {}%", probability.percent()),
                );
            }
        });
    if defaults != before {
        e.edit(|d| d.set_defaults(defaults));
    }
    ui.weak("Saved with the track. Rain probability applies at the start and each new random-weather stage. Race and season overrides take precedence.");
    ui.weak("GR2 can load these defaults but removes them when its editor saves the track.");
}

/// GR1 header fields: signed camera angles and a finish-line display flag.
fn gr1_properties(ui: &mut egui::Ui, e: &mut Editor) {
    let Some(mut properties) = e.history.as_ref().unwrap().document.trk_properties() else {
        return;
    };
    let before = properties;
    ui.horizontal(|ui| {
        ui.label("Water level");
        let response = ui
            .add(egui::DragValue::new(&mut properties.water).range(0..=255))
            .on_hover_text("In steps of 0.05 world units.");
        e.numeric_response(&response);
    });
    for (value, label) in [
        (&mut properties.view_angle, "View angle °"),
        (&mut properties.rotation, "Track rotation °"),
    ] {
        ui.horizontal(|ui| {
            ui.label(label);
            let response = ui.add(egui::DragValue::new(value));
            e.numeric_response(&response);
        });
    }
    ui.horizontal(|ui| {
        ui.label("Zoom");
        let response = ui
            .add(egui::DragValue::new(&mut properties.zoom).range(0..=255))
            .on_hover_text("Camera zoom in hundredths.");
        e.numeric_response(&response);
    });
    let mut finish = properties.finish_line != 0;
    if ui.checkbox(&mut finish, "Finish-line flag").changed() {
        properties.finish_line = u8::from(finish);
    }
    if properties != before {
        e.edit(|d| d.set_trk_properties(properties));
    }
    ui.weak("GR1 tracks have no stored name, camera height, track type or race defaults.");
}

fn track_sections(ui: &mut egui::Ui, e: &mut Editor) {
    let document = &e.history.as_ref().unwrap().document;
    let gr1 = document.is_gr1();
    let (surface, height) = (document.surface_side(), document.height_side());
    let (names, colors) = (document.surface_names(), document.surface_colors());
    ui.collapsing("Track properties", |ui| track_properties(ui, e));
    ui.collapsing("Map import / export", |ui| {
        ui.strong(format!("Surface map · {surface} × {surface}"));
        ui.horizontal(|ui| {
            if ui.button("Import PNG/BMP…").clicked() { e.import_map(MapFormat::Surface); }
            if ui.button("Export PNG…").clicked() { e.export_map(MapFormat::Surface); }
        });
        ui.checkbox(&mut e.nearest_map_colors, "Match nearest surface colours")
            .on_hover_text("Off: require exact palette colours. On: map each opaque RGB pixel to the closest palette colour; review the result before saving.");
        ui.collapsing("Surface colour palette", |ui| {
            for (name, &[r, g, b]) in names.iter().zip(colors) {
                ui.horizontal(|ui| { ui.colored_label(Color32::from_rgb(r, g, b), "■"); ui.label(format!("{name}  #{r:02X}{g:02X}{b:02X}")); });
            }
        });
        ui.separator();
        ui.strong(format!("Heightmap · {height} × {height}"));
        ui.horizontal(|ui| {
            if ui.button("Import image…").clicked() { e.import_map(MapFormat::Height); }
            if ui.button(if gr1 { "Export 8-bit PNG…" } else { "Export 16-bit PNG…" }).clicked() { e.export_map(MapFormat::Height); }
        });
        if gr1 {
            ui.weak("Grayscale: black = 0, white = 255, GR1's own byte heights. Images use the 2D view orientation. Imports require exact dimensions, replace only one map, and can be undone.");
            return;
        }
        ui.weak("Grayscale: black = 0, white = 1. PNG uses 16-bit precision; 8-bit images also import.");
        ui.horizontal(|ui| {
            if ui.button("Import float32…").clicked() { e.import_map(MapFormat::HeightFloat); }
            if ui.button("Export float32…").clicked() { e.export_map(MapFormat::HeightFloat); }
        });
        ui.weak("Lossless .f32: 256 × 256 little-endian floats, no header. Images use the 2D view orientation. Imports require exact dimensions, replace only one map, and can be undone.");
    });
    ui.collapsing("Terrain actions", |ui| {
        ui.label("Flatten height (native 0–1)");
        ui.add(
            egui::DragValue::new(&mut e.height)
                .range(0.0..=1.0)
                .speed(0.001)
                .max_decimals(7),
        );
        if ui.button("Flatten heightmap…").clicked() {
            e.flatten_confirm = true;
        }
    });
    ui.collapsing("Track inventory", |ui| {
        let d = &e.history.as_ref().unwrap().document;
        for (layer, name, _) in layers(gr1) {
            ui.label(format!("{}: {}", name, d.count(layer)));
        }
        if gr1 {
            ui.weak("Saving an edit writes .trk version 1.20. Stored lap records survive text and camera edits; any other edit changes the course and clears them.");
            return;
        }
        ui.label(format!(
            "Limiter polygons: {}",
            d.polygons().map_or(0, |p| p.len())
        ));
        ui.weak("Saved visual edits get a new top-down thumbnail. GR2 in-game compatibility still needs validation.");
    });
}

// Match the unrotated game camera: native +X points right and +Z points up.
fn screen_vector(v: Vec2) -> Vec2 {
    Vec2::new(v.x, -v.y)
}

fn screen_position(rect: Rect, size: f32, position: [f32; 2]) -> Pos2 {
    rect.left_bottom() + screen_vector(Vec2::from(position)) / size * rect.width()
}

fn world_position(rect: Rect, size: f32, position: Pos2) -> [f32; 2] {
    let v = screen_vector(position - rect.left_bottom()) / rect.width() * size;
    [v.x, v.y]
}

fn canvas(ui: &mut egui::Ui, e: &mut Editor) {
    e.outlines.set_mode(
        e.history
            .as_ref()
            .map_or(model::Objects::Gr2, |h| h.document.objects()),
    );
    if ui.input(|i| {
        i.events.iter().any(|event| {
            matches!(
                event,
                egui::Event::Key {
                    key: egui::Key::Escape,
                    pressed: true,
                    ..
                } | egui::Event::WindowFocused(false)
                    | egui::Event::PointerGone
            )
        })
    }) {
        e.cancel_gesture();
        return;
    }
    let (response, painter) = ui.allocate_painter(ui.available_size(), Sense::click_and_drag());
    let bounds = response.rect;
    let Some(history) = &e.history else {
        painter.text(
            bounds.center(),
            egui::Align2::CENTER_CENTER,
            "New track: Ctrl+N\nOpen track: Ctrl+O",
            egui::FontId::proportional(24.),
            Color32::from_gray(160),
        );
        return;
    };
    let gr1 = history.document.is_gr1();
    let pit_crew = if gr1 { model::trk::PIT_CREW } else { 1 };
    if e.refresh || e.texture.is_none() || e.height_texture.is_none() {
        let side = history.document.surface_side();
        let image = egui::ColorImage::from_rgb([side, side], &history.document.rgb(side, false));
        if let Some(texture) = &mut e.texture {
            texture.set(image, egui::TextureOptions::NEAREST);
        } else {
            e.texture = Some(ui.ctx().load_texture(
                "track terrain",
                image,
                egui::TextureOptions::NEAREST,
            ));
        }
        let side = history.document.height_side();
        let image = egui::ColorImage::from_rgb([side, side], &history.document.rgb(side, true));
        if let Some(texture) = &mut e.height_texture {
            texture.set(image, egui::TextureOptions::LINEAR);
        } else {
            e.height_texture = Some(ui.ctx().load_texture(
                "track heights",
                image,
                egui::TextureOptions::LINEAR,
            ));
        }
        e.refresh = false;
    }
    let pointer = response.hover_pos();
    let fit = (bounds.width().min(bounds.height()) - 36.).max(1.);
    if response.hovered() && e.rotation.is_none() {
        let scroll = ui.input(|i| i.smooth_scroll_delta.y);
        if scroll != 0. {
            let old = e.zoom;
            e.zoom = (e.zoom * (scroll * 0.002).exp()).clamp(0.25, 32.);
            if let Some(p) = pointer {
                e.pan = (e.pan - (p - bounds.center())) * (e.zoom / old) + (p - bounds.center());
            }
        }
    }
    if e.rotation.is_none()
        && (response.dragged_by(egui::PointerButton::Secondary)
            || response.dragged_by(egui::PointerButton::Middle))
    {
        e.pan += ui.input(|i| i.pointer.delta());
    }
    let rect = Rect::from_center_size(bounds.center() + e.pan, Vec2::splat(fit * e.zoom));
    painter.image(
        e.texture.as_ref().unwrap().id(),
        rect,
        Rect::from_min_max(Pos2::new(0., 1.), Pos2::new(1., 0.)),
        Color32::WHITE,
    );
    if e.height_view && e.height_opacity > 0. {
        painter.image(
            e.height_texture.as_ref().unwrap().id(),
            rect,
            Rect::from_min_max(Pos2::new(0., 1.), Pos2::new(1., 0.)),
            Color32::from_white_alpha((e.height_opacity * 255.).round() as u8),
        );
    }
    painter.rect_stroke(
        rect,
        0.,
        Stroke::new(1., Color32::from_gray(110)),
        egui::StrokeKind::Outside,
    );
    let size = history.document.size();
    let screen = |v| screen_position(rect, size, v);
    let world = |p| world_position(rect, size, p).map(|v| v.clamp(0., size));
    if e.snap.grid > 0. {
        let step = e.snap.grid * (size / e.snap.grid / 150.).ceil().max(1.);
        for i in 0..=(size / step) as usize {
            let v = i as f32 * step;
            let stroke = Stroke::new(0.5, Color32::from_white_alpha(35));
            painter.line_segment([screen([v, 0.]), screen([v, size])], stroke);
            painter.line_segment([screen([0., v]), screen([size, v])], stroke);
        }
    }
    for (layer, _, color) in &layers(gr1).collect::<Vec<_>>() {
        if !e.layer_visible(*layer) {
            continue;
        }
        let n = history.document.count(*layer);
        if gr1 && matches!(layer, Layer::Racing | Layer::PitRoute) && n > 1 {
            // GR1 drivers steer between bare points.
            let segments = if *layer == Layer::Racing { n } else { n - 1 };
            for segment in 0..segments {
                let a = history.document.record(*layer, segment).values;
                let b = history.document.record(*layer, (segment + 1) % n).values;
                painter.line_segment(
                    [screen([a[0], a[1]]), screen([b[0], b[1]])],
                    Stroke::new(1.5, *color),
                );
            }
        } else if matches!(layer, Layer::Racing | Layer::PitRoute) && n > 1 {
            let segments = if *layer == Layer::Racing { n } else { n - 1 };
            for segment in 0..segments {
                let a = history.document.record(*layer, segment);
                let b = history.document.record(*layer, (segment + 1) % n);
                let chord = (b.values[0] - a.values[0]).hypot(b.values[1] - a.values[1]);
                let tangent = |v: &[f32]| {
                    let h = v[2].to_radians();
                    [h.sin() * chord, h.cos() * chord]
                };
                let ta = tangent(&a.values);
                let tb = tangent(&b.values);
                let mut prev = None;
                for step in 0..=24 {
                    let t = step as f32 / 24.;
                    let t2 = t * t;
                    let t3 = t2 * t;
                    let p: [f32; 2] = std::array::from_fn(|i| {
                        (2. * t3 - 3. * t2 + 1.) * a.values[i]
                            + (t3 - 2. * t2 + t) * ta[i]
                            + (-2. * t3 + 3. * t2) * b.values[i]
                            + (t3 - t2) * tb[i]
                    });
                    let derivative: [f32; 2] = std::array::from_fn(|i| {
                        (6. * t2 - 6. * t) * a.values[i]
                            + (3. * t2 - 4. * t + 1.) * ta[i]
                            + (-6. * t2 + 6. * t) * b.values[i]
                            + (3. * t2 - 2. * t) * tb[i]
                    });
                    let length = derivative[0].hypot(derivative[1]).max(0.0001);
                    let normal = [derivative[1] / length, -derivative[0] / length];
                    let across = |field| {
                        let offset = a.values[field] * (1. - t) + b.values[field] * t;
                        screen([p[0] + normal[0] * offset, p[1] + normal[1] * offset])
                    };
                    let points = [screen(p), across(3), across(4)];
                    if let Some(previous) = prev {
                        for (i, (a, b)) in points.iter().zip(previous).enumerate() {
                            painter.line_segment(
                                [*a, b],
                                Stroke::new(
                                    if i == 0 { 1.5 } else { 1.2 },
                                    if i == 0 {
                                        *color
                                    } else {
                                        Color32::from_rgb(245, 70, 65)
                                    },
                                ),
                            );
                        }
                    }
                    prev = Some(points);
                }
            }
        }
        for i in 0..n {
            let mut record = history.document.record(*layer, i);
            if *layer == Layer::Objects
                && let Some(rotation) = &e.rotation
                && (rotation.index == i
                    || (e.group.contains(&rotation.index) && e.group.contains(&i)))
            {
                let pivot = history.document.record(Layer::Objects, rotation.index);
                let angle = rotation.drag.heading - pivot.values[2];
                let (sin, cos) = angle.to_radians().sin_cos();
                let x = record.values[0] - pivot.values[0];
                let z = record.values[1] - pivot.values[1];
                record.values[0] = pivot.values[0] + x * cos + z * sin;
                record.values[1] = pivot.values[1] - x * sin + z * cos;
                record.values[2] = (record.values[2] + angle).rem_euclid(360.);
            }
            let v = &record.values;
            let pos = screen([v[0], v[1]]);
            let selected = e.selected == Some((*layer, i))
                || (*layer == Layer::Objects && e.group.contains(&i));
            let color = if selected { Color32::YELLOW } else { *color };
            if matches!(layer, Layer::Racing | Layer::PitRoute) && !gr1 {
                // The authored heading defines (sin, cos) along the route and
                // (cos, -sin) across it; offsets retain their native signs.
                let a = v[2].to_radians();
                let normal = [a.cos(), -a.sin()];
                let left = screen([v[0] + normal[0] * v[3], v[1] + normal[1] * v[3]]);
                let right = screen([v[0] + normal[0] * v[4], v[1] + normal[1] * v[4]]);
                painter.line_segment([left, right], Stroke::new(0.7, color.gamma_multiply(0.35)));
                for handle in [left, right] {
                    painter.circle_filled(handle, 4.5, Color32::from_rgb(245, 70, 65));
                }
                painter.arrow(
                    pos,
                    screen_vector(Vec2::new(a.sin(), a.cos())) * 22.,
                    Stroke::new(1.5, color),
                );
            }
            if !bounds.expand(30.).contains(pos) {
                continue;
            }
            if matches!(layer, Layer::Checkpoints | Layer::Limiters) {
                let a = v[2].to_radians();
                let delta =
                    screen_vector(Vec2::new(a.sin(), a.cos())) * v[3] * 0.5 / size * rect.width();
                let finish = *layer == Layer::Checkpoints && i + 1 == n;
                painter.line_segment(
                    [pos - delta, pos + delta],
                    Stroke::new(if finish { 3. } else { 1.5 }, color),
                );
            }
            let radius = if selected {
                6.
            } else if *layer == Layer::Objects {
                3.
            } else {
                4.
            };
            if *layer == Layer::Objects {
                e.outlines
                    .draw(&painter, &record, pos, rect.width() / size, selected);
            }
            painter.circle_filled(
                pos,
                if *layer == Layer::Objects && !selected {
                    1.5
                } else {
                    radius
                },
                color,
            );
            if matches!(layer, Layer::Objects | Layer::Starts) {
                let a = v[2].to_radians();
                painter.line_segment(
                    [pos, pos + screen_vector(Vec2::new(a.sin(), a.cos())) * 12.],
                    Stroke::new(1.5, color),
                );
            }
            if *layer != Layer::Objects || selected || record.kind == pit_crew {
                let text = if *layer == Layer::Objects && record.kind == pit_crew {
                    "P".into()
                } else {
                    (i + 1).to_string()
                };
                painter.text(
                    pos + Vec2::new(6., -8.),
                    egui::Align2::LEFT_BOTTOM,
                    text,
                    egui::FontId::monospace(11.),
                    color,
                );
            }
        }
    }
    e.simulation.draw(&painter.with_clip_rect(bounds), |p| {
        Some((screen([p[0], p[2]]), -p[1]))
    });
    if let Some(p) = pointer.filter(|p| rect.contains(*p)) {
        let w = world(p);
        if matches!(
            e.tool,
            Tool::Surface | Tool::Height | Tool::Raise | Tool::Lower | Tool::Smooth
        ) {
            painter.circle_stroke(
                p,
                e.radius / size * rect.width(),
                Stroke::new(1.5, Color32::WHITE),
            );
        }
        let last = (history.document.surface_side() - 1) as f32;
        let x = (w[0] / size * last).round() as usize;
        let z = (w[1] / size * last).round() as usize;
        painter.text(
            bounds.left_bottom() + Vec2::new(10., -10.),
            egui::Align2::LEFT_BOTTOM,
            format!(
                "X {:7.3}   Z {:7.3}    {}",
                w[0],
                w[1],
                history.document.surface_names()[usize::from(history.document.surface(x, z))]
            ),
            egui::FontId::monospace(12.),
            Color32::WHITE,
        );
    }
    limiter_tools::canvas(
        ui,
        e,
        bounds,
        |point| Some(screen(point)),
        |pos| Some(world(pos)),
    );
    if e.limiter.active {
        return;
    }
    if matches!(e.tool, Tool::Select | Tool::Place) && !e.layer_visible(e.layer) {
        e.cancel_gesture();
        return;
    }
    if e.tool == Tool::Select
        && e.layer == Layer::Objects
        && rotation_canvas(ui, e, rect, bounds, &painter)
    {
        return;
    }
    if e.tool == Tool::Place && e.layer == Layer::Objects {
        placement_canvas(ui, e, rect, bounds, &painter);
        return;
    }
    if !ui.is_enabled() {
        return;
    }
    // Begin on press, not after egui's drag threshold, so a click paints a dab.
    let pressed_at = ui.input(|i| {
        i.events.iter().find_map(|event| match event {
            egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed: true,
                ..
            } => Some(*pos),
            _ => None,
        })
    });
    let down = ui.input(|i| i.pointer.primary_down());
    let released = ui.input(|i| i.pointer.primary_released());
    if e.simulation.pending_reset.is_some() {
        if let Some(p) = pressed_at.filter(|p| bounds.contains(*p)) {
            let document = &e.history.as_ref().unwrap().document;
            let picked = (0..document.count(Layer::Racing))
                .filter_map(|i| {
                    let r = document.record(Layer::Racing, i);
                    let distance = screen([r.values[0], r.values[1]]).distance(p);
                    (distance < 14.).then_some((i, distance))
                })
                .min_by(|a, b| a.1.total_cmp(&b.1));
            if let Some((index, _)) = picked {
                e.simulation.reset_node(index);
            }
        }
        return;
    }
    if let Some(p) =
        pressed_at.filter(|p| bounds.contains(*p) && (e.tool == Tool::Select || rect.contains(*p)))
    {
        let w = world(p);
        if e.tool == Tool::Select && e.axis.is_some() {
            // The gizmo already captured this press and its original selection.
        } else if e.tool == Tool::Select {
            let h = e.history.as_ref().unwrap();
            let center_distance = (0..h.document.count(e.layer))
                .map(|i| {
                    let r = h.document.record(e.layer, i);
                    screen([r.values[0], r.values[1]]).distance(p)
                })
                .reduce(f32::min)
                .unwrap_or(f32::INFINITY);
            let offset = (matches!(e.layer, Layer::Racing | Layer::PitRoute) && !gr1)
                .then(|| {
                    (0..h.document.count(e.layer))
                        .flat_map(|i| {
                            [3, 4].map(|field| {
                                let r = h.document.record(e.layer, i);
                                (i, field, screen(r.offset_position(field)).distance(p))
                            })
                        })
                        .filter(|(_, _, distance)| *distance < 9. && *distance < center_distance)
                        .min_by(|a, b| a.2.total_cmp(&b.2))
                })
                .flatten();
            e.offset_field = offset.map(|(_, field, _)| field);
            let selected = offset.map(|(i, _, _)| (e.layer, i)).or_else(|| {
                (0..h.document.count(e.layer))
                    .filter_map(|i| {
                        let r = h.document.record(e.layer, i);
                        let distance = screen([r.values[0], r.values[1]]).distance(p);
                        let raw = world_position(rect, size, p);
                        let footprint = e.layer == Layer::Objects
                            && e.outlines.contains(&r, raw, 4. * size / rect.width());
                        (distance < 14. || footprint).then_some((i, distance))
                    })
                    .min_by(|a, b| a.1.total_cmp(&b.1))
                    .map(|(i, _)| (e.layer, i))
            });
            let before = h.document.clone();
            if e.layer == Layer::Objects {
                let toggle = ui.input(|i| i.modifiers.shift);
                e.select_object(selected.map(|(_, i)| i), toggle);
                if toggle {
                    return;
                }
            } else {
                e.selected = selected;
            }
            if e.selected.is_some() {
                e.gesture = Some(before);
                e.last = Some(w);
            }
        } else if e.tool == Tool::Place {
            e.place(e.layer, w);
        } else {
            e.gesture = Some(e.history.as_ref().unwrap().document.clone());
            e.last = Some(w);
        }
    }
    if (down || released)
        && e.gesture.is_some()
        && let Some(p) = ui
            .input(|i| i.pointer.interact_pos())
            .filter(|p| rect.contains(*p) && bounds.contains(*p))
    {
        let w = world(p);
        let previous = e.last.unwrap_or(w);
        let group = e
            .selected
            .map(|(_, i)| e.object_selection(i))
            .unwrap_or_default();
        let d = &mut e.history.as_mut().unwrap().document;
        let result = if e.tool == Tool::Select {
            if let Some((layer, i)) = e.selected {
                let mut candidate = e.gesture.as_ref().unwrap().clone();
                let mut r = candidate.record(layer, i);
                let mut position = if w == previous {
                    [r.values[0], r.values[1]]
                } else {
                    e.snap.position(
                        [
                            r.values[0] + w[0] - previous[0],
                            r.values[1] + w[1] - previous[1],
                        ],
                        size,
                    )
                };
                if let Some(axis) = e.axis {
                    position[1 - axis] = r.values[1 - axis];
                }
                let result = if let Some(field) = e.offset_field {
                    r.drag_offset(field, [w[0] - previous[0], w[1] - previous[1]]);
                    candidate.put_record(layer, i, &r)
                } else if layer == Layer::Objects {
                    candidate.transform_objects(
                        &group,
                        [0., 0.],
                        [position[0] - r.values[0], position[1] - r.values[1]],
                        0.,
                    )
                } else {
                    r.values[..2].copy_from_slice(&position);
                    candidate.put_record(layer, i, &r)
                };
                if result.is_ok() {
                    *d = candidate;
                }
                result
            } else {
                Ok(())
            }
        } else {
            let brush = match e.tool {
                Tool::Surface => Brush::Surface(e.surface),
                Tool::Height => Brush::Height(e.height),
                Tool::Raise => Brush::Raise(e.strength),
                Tool::Lower => Brush::Raise(-e.strength),
                _ => Brush::Smooth,
            };
            d.brush(previous, w, e.radius.min(size), brush)
        };
        if let Err(err) = result {
            e.error = Some(err.to_string());
        }
        e.refresh = true;
        if e.tool != Tool::Select {
            e.last = Some(w);
        }
    } else if down && e.tool != Tool::Select {
        e.last = None;
    }
    if !down {
        e.finish_gesture();
    }
}

fn rotation_canvas(
    ui: &egui::Ui,
    e: &mut Editor,
    rect: Rect,
    bounds: Rect,
    painter: &egui::Painter,
) -> bool {
    let Some(history) = &e.history else {
        return false;
    };
    let size = history.document.size();
    let screen = |v| screen_position(rect, size, v);
    let selected = e.selected.filter(|(layer, index)| {
        *layer == Layer::Objects && *index < history.document.count(Layer::Objects)
    });
    let handle = selected.map(|(_, index)| {
        let record = history.document.record(Layer::Objects, index);
        let center = screen([record.values[0], record.values[1]]);
        let heading = e
            .rotation
            .as_ref()
            .map_or(record.values[2], |r| r.drag.heading);
        let a = heading.to_radians();
        (
            index,
            center,
            heading,
            center + screen_vector(Vec2::new(a.sin(), a.cos())) * 48.,
        )
    });
    if e.visible[0]
        && let Some((_, center, heading, point)) = handle
    {
        painter.circle_stroke(
            center,
            48.,
            Stroke::new(1., Color32::from_rgb(170, 155, 55)),
        );
        painter.line_segment([center, point], Stroke::new(2., Color32::YELLOW));
        painter.circle_filled(point, 7., Color32::YELLOW);
        for (delta, color, label) in [
            (Vec2::new(75., 0.), Color32::LIGHT_RED, "X"),
            (Vec2::new(0., -75.), Color32::LIGHT_GREEN, "Z"),
        ] {
            painter.arrow(center, delta, Stroke::new(2.5, color));
            painter.text(
                center + delta + Vec2::splat(8.),
                egui::Align2::LEFT_TOP,
                label,
                egui::FontId::proportional(12.),
                color,
            );
        }
        painter.text(
            point + Vec2::new(10., -10.),
            egui::Align2::LEFT_BOTTOM,
            format!("{heading:.1}°"),
            egui::FontId::proportional(14.),
            Color32::YELLOW,
        );
    }
    if !ui.is_enabled() || !e.visible[0] {
        e.rotation = None;
        return false;
    }
    let events = ui.input(|i| i.events.clone());
    let mut consumed = e.rotation.is_some();
    for event in &events {
        if let egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed: true,
            modifiers,
        } = event
            && bounds.contains(*pos)
            && !modifiers.shift
            && let Some((_, center, _, point)) = handle
        {
            if point.distance(*pos) < 13. {
                consumed = true;
            } else {
                for (axis, delta) in [Vec2::new(75., 0.), Vec2::new(0., -75.)]
                    .into_iter()
                    .enumerate()
                {
                    if (center + delta).distance(*pos) < 14. {
                        e.axis = Some(axis);
                        e.gesture = Some(e.history.as_ref().unwrap().document.clone());
                        e.last = Some(world_position(rect, size, *pos));
                        return false;
                    }
                }
            }
        }
    }
    if consumed {
        rotation_events(e, rect, bounds, handle, events);
    }
    consumed
}

fn placement_canvas(
    ui: &egui::Ui,
    e: &mut Editor,
    rect: Rect,
    bounds: Rect,
    painter: &egui::Painter,
) {
    if !ui.is_enabled() {
        e.placement = None;
        return;
    }
    let size = e.history.as_ref().unwrap().document.size();
    for event in ui.input(|i| i.events.clone()) {
        match event {
            egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed: true,
                ..
            } if rect.contains(pos) && bounds.contains(pos) => {
                let w = world_position(rect, size, pos);
                e.placement = Some((e.snap.position(w, size), e.snap.heading(e.heading)));
            }
            egui::Event::PointerMoved(pos) => update_placement(e, rect, size, pos),
            egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed: false,
                ..
            } => {
                update_placement(e, rect, size, pos);
                if let Some((position, heading)) = e.placement.take() {
                    e.heading = heading;
                    e.place(Layer::Objects, position);
                }
            }
            egui::Event::Key {
                key: egui::Key::Escape,
                pressed: true,
                ..
            }
            | egui::Event::WindowFocused(false)
            | egui::Event::PointerGone => e.placement = None,
            _ => {}
        }
    }
    if let Some((p, heading)) = e.placement {
        let center = screen_position(rect, size, p);
        let r = Record {
            kind: e.kind,
            style: e.style,
            values: vec![p[0], p[1], heading],
        };
        e.outlines
            .draw(painter, &r, center, rect.width() / size, true);
        painter.circle_stroke(center, 48., Stroke::new(1., Color32::YELLOW));
        let a = heading.to_radians();
        painter.arrow(
            center,
            screen_vector(Vec2::new(a.sin(), a.cos())) * 48.,
            Stroke::new(2., Color32::YELLOW),
        );
    }
}
fn update_placement(e: &mut Editor, rect: Rect, size: f32, pos: Pos2) {
    if let Some((p, heading)) = &mut e.placement {
        let direction = screen_vector(pos - screen_position(rect, size, *p));
        if direction.length() > 8. {
            *heading = e
                .snap
                .heading(direction.x.atan2(direction.y).to_degrees().rem_euclid(360.));
        }
    }
}

fn rotation_events(
    e: &mut Editor,
    rect: Rect,
    bounds: Rect,
    handle: Option<(usize, Pos2, f32, Pos2)>,
    events: impl IntoIterator<Item = egui::Event>,
) {
    let size = e.history.as_ref().unwrap().document.size();
    let screen = |v| screen_position(rect, size, v);
    for event in events {
        match event {
            egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers,
            } if bounds.contains(pos) => {
                e.rotation = None;
                if let Some((index, center, heading, point)) = handle
                    && point.distance(pos) < 13.
                    && !modifiers.shift
                {
                    let direction = screen_vector(pos - center);
                    e.rotation =
                        model::HeadingDrag::new(heading, [direction.x, direction.y]).map(|drag| {
                            Rotation2d {
                                index,
                                center,
                                drag,
                            }
                        });
                } else {
                    let document = &e.history.as_ref().unwrap().document;
                    let selected = (0..document.count(Layer::Objects))
                        .map(|index| {
                            let record = document.record(Layer::Objects, index);
                            (
                                index,
                                screen([record.values[0], record.values[1]]).distance(pos),
                            )
                        })
                        .filter(|(_, d)| *d < 14.)
                        .min_by(|a, b| a.1.total_cmp(&b.1))
                        .map(|(i, _)| i);
                    e.select_object(selected, modifiers.shift);
                }
            }
            egui::Event::PointerMoved(pos) => {
                if let Some(rotation) = &mut e.rotation {
                    let direction = screen_vector(pos - rotation.center);
                    if direction.length() > 8. {
                        rotation.drag.update([direction.x, direction.y]);
                        rotation.drag.heading = e.snap.heading(rotation.drag.heading);
                    }
                }
            }
            egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed: false,
                ..
            } => {
                if let Some(mut rotation) = e.rotation.take() {
                    let direction = screen_vector(pos - rotation.center);
                    if direction.length() > 8. {
                        rotation.drag.update([direction.x, direction.y]);
                        rotation.drag.heading = e.snap.heading(rotation.drag.heading);
                    }
                    e.preview_action(crate::editor_preview::Action::Rotate {
                        index: rotation.index,
                        heading: rotation.drag.heading,
                    });
                }
            }
            egui::Event::Key {
                key: egui::Key::Escape,
                pressed: true,
                ..
            }
            | egui::Event::WindowFocused(false)
            | egui::Event::PointerGone => e.rotation = None,
            _ => {}
        }
    }
}

#[cfg(test)]
mod preview_move_tests {
    use super::*;

    #[test]
    fn optimizing_applies_the_best_line_as_one_undo_step_unless_the_track_changed() {
        let root = std::path::PathBuf::from(env!("GAME_ROOT"));
        let data = std::env::temp_dir().join(reverserally_engine::profiles::new_id());
        let mut e = Editor::new(None, data.clone(), None);
        e.car_dirs = vec![root.join("assets/cars/RR")];
        let bytes = std::fs::read(root.join("assets/tracks/RR/kaward.trk")).unwrap();
        let imported = model::gr1::import(&bytes, "kaward", &[], &Default::default()).unwrap();
        e.install_document(History::unsaved(imported.document.into()), None, Vec::new());
        e.calibration.list(&e.car_dirs, &e.data);
        while e.calibration.cars.is_none() {
            std::thread::sleep(std::time::Duration::from_millis(1));
            e.calibration.poll();
        }
        let _ = std::fs::remove_dir_all(&data);
        e.calibration.chosen.truncate(1);
        e.optimize_patience = 1;
        let before = e.history.as_ref().unwrap().document.clone();
        e.start_optimize();
        assert!(e.busy() && e.optimizing.is_some());
        finish_file_job(&mut e);
        assert!(e.error.is_none(), "{:?}", e.error);
        assert!(e.optimizing.is_none() && !e.busy());
        let h = e.history.as_ref().unwrap();
        if h.can_undo() {
            assert!(e.status.starts_with("AI line optimized"), "{}", e.status);
            assert_ne!(
                h.document.record(Layer::Racing, 0).values,
                before.record(Layer::Racing, 0).values
            );
            e.undo(false);
            let h = e.history.as_ref().unwrap();
            assert!(h.document.same_content(&before) && !h.can_undo());
        } else {
            assert!(e.status.starts_with("AI line kept"), "{}", e.status);
        }
        // A result for a track edited meanwhile is not applied.
        let mut other = before.clone();
        other.set_text(1, "Edited").unwrap();
        e.optimizing = Some(optimizer::Running::new(other, vec!["Dune".into()], 4));
        let result = before.clone();
        e.job = Some(std::thread::spawn(move || {
            Ok(Completed::Optimized(model::optimize::Outcome {
                document: Some(result),
                progress: model::optimize::Progress {
                    iterations: 8,
                    since_best: 4,
                    original: vec![Some(60.)],
                    best: Some(vec![59.]),
                },
                stopped: true,
            }))
        }));
        let current = e.history.as_ref().unwrap().document.clone();
        finish_file_job(&mut e);
        assert!(e.history.as_ref().unwrap().document.same_content(&current));
        assert!(
            e.status.contains("changed while optimizing"),
            "{}",
            e.status
        );
    }
    #[test]
    fn gr1_kept_as_trk_edits_the_file_in_its_own_format() {
        let directory = std::env::temp_dir().join(reverserally_engine::profiles::new_id());
        std::fs::create_dir(&directory).unwrap();
        let source = directory.join("kaward.trk");
        let bytes = std::fs::read(
            std::path::PathBuf::from(env!("GAME_ROOT")).join("assets/tracks/RR/kaward.trk"),
        )
        .unwrap();
        std::fs::write(&source, &bytes).unwrap();
        let mut e = Editor::new(None, PathBuf::new(), None);
        e.load(source.clone());
        finish_file_job(&mut e);
        let mut options = e.gr1_import.take().unwrap();
        options.mode = Gr1Mode::Keep;
        e.start_gr1_import(options);
        finish_file_job(&mut e);
        assert!(e.error.is_none(), "{:?}", e.error);
        assert!(e.import_notes.is_empty());
        let document = &e.history.as_ref().unwrap().document;
        assert!(document.is_gr1() && !e.dirty());
        assert_eq!(e.path, Some(std::fs::canonicalize(&source).unwrap()));
        assert_eq!(e.disk, bytes);
        let limiters = document.count(Layer::Limiters);
        let kinds = placeable_kinds(document.objects());
        assert!(!kinds.contains(&33) && kinds.contains(&model::trk::PIT_CREW));
        assert!(
            kinds
                .iter()
                .all(|&k| k == model::trk::PIT_CREW || model::trk::placeable(k))
        );
        (e.kind, e.style, e.heading) = (5, 0, 30.);
        e.place(Layer::Objects, [20., 20.]);
        e.place(Layer::Racing, [30., 30.]);
        e.place(Layer::Limiters, [40., 40.]);
        assert!(e.error.is_none(), "{:?}", e.error);
        let document = &e.history.as_ref().unwrap().document;
        let node = document.record(Layer::Racing, document.count(Layer::Racing) - 1);
        assert_eq!(node.values.len(), 2);
        assert_eq!(document.count(Layer::Limiters), limiters + 1);
        assert!(e.dirty());
        e.save_to(source.with_extension(""));
        finish_file_job(&mut e);
        assert!(e.error.is_none(), "{:?}", e.error);
        assert!(!e.dirty());
        let saved = std::fs::read(source.with_extension("trk")).unwrap();
        assert_eq!(e.disk, saved);
        let track = reverserally_engine::assets::track::Track::decode(&saved).unwrap();
        assert_eq!(track.version, 0x120);
        assert_eq!(track.limiters.len(), limiters + 1);
        assert!(track.records().slots.iter().all(Option::is_none));
        std::fs::remove_dir_all(directory).unwrap();
    }
    fn finish_file_job(e: &mut Editor) {
        while !e.job.as_ref().unwrap().is_finished() {
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        e.poll();
    }
    #[test]
    fn cancelled_anime_import_discards_even_a_completed_result() {
        let mut e = Editor::new(None, PathBuf::new(), None);
        let before = Document::create(&model::NewTrack::default()).unwrap();
        e.install_document(History::unsaved(before.clone()), None, Vec::new());
        let source =
            std::path::PathBuf::from(env!("GAME_ROOT")).join("assets/tracks/RR/kaward.trk");
        e.load(source.clone());
        finish_file_job(&mut e);
        assert!(e.gr1_import.is_some());
        assert!(e.history.as_ref().unwrap().document.same_content(&before));
        e.gr1_import = None; // Cancel the options modal.
        assert!(e.history.as_ref().unwrap().document.same_content(&before));
        e.import_control = Some(Default::default());
        // A finished result that differs from the open document. The real
        // conversion is covered by
        // gr1_import_is_unsaved_and_notes_are_dismissed_once_without_editing.
        e.job = Some(std::thread::spawn(move || {
            let document = model::Gr2::create(&model::NewTrack {
                name: "Imported".into(),
                ..Default::default()
            })?;
            let imported = model::gr1::Imported {
                document,
                notes: vec!["Imported".into()],
            };
            Ok(Completed::ImportGr1(source, imported))
        }));
        e.cancel_gr1_import();
        finish_file_job(&mut e);
        assert!(e.history.as_ref().unwrap().document.same_content(&before));
        assert!(e.error.is_none() && e.import_control.is_none());
        assert!(e.status.contains("cancelled"));
    }
    #[test]
    fn new_track_guards_unsaved_work_and_resets_document_identity_only_on_success() {
        let mut e = Editor::new(None, PathBuf::new(), None);
        e.request(Pending::New(model::NewTrack::default()));
        finish_file_job(&mut e);
        assert!(e.dirty());
        assert!(e.path.is_none());
        assert!(e.disk.is_empty());
        let original = e.history.as_ref().unwrap().document.clone();
        e.request(Pending::New(model::NewTrack {
            name: "Second".into(),
            ..Default::default()
        }));
        assert!(matches!(e.pending, Some(Pending::New(_))));
        assert!(e.job.is_none());
        assert!(e.history.as_ref().unwrap().document.same_content(&original));
        e.pending = None; // Cancel keeps the current document and history.
        e.request(Pending::Leave(crate::editor::Leave::Menu));
        assert!(matches!(
            e.pending,
            Some(Pending::Leave(crate::editor::Leave::Menu))
        ));
        assert!(e.left.is_none());
        e.pending = None;
        e.path = Some("old.track".into());
        e.disk = vec![1, 2, 3];
        e.perform(Pending::New(model::NewTrack {
            size: 0,
            ..Default::default()
        }));
        finish_file_job(&mut e);
        assert!(e.error.take().is_some());
        assert_eq!(e.path, Some("old.track".into()));
        assert_eq!(e.disk, vec![1, 2, 3]);
        assert!(e.history.as_ref().unwrap().document.same_content(&original));
        e.selected = Some((Layer::Starts, 0));
        e.group = vec![0];
        e.zoom = 4.;
        e.request(Pending::New(model::NewTrack {
            name: "Second".into(),
            ..Default::default()
        }));
        let pending = e.pending.take().unwrap();
        e.perform(pending); // Discard proceeds only after the explicit choice.
        finish_file_job(&mut e);
        assert_eq!(e.history.as_ref().unwrap().document.text(0), "Second");
        assert!(!e.history.as_ref().unwrap().can_undo());
        assert!(e.dirty());
        assert!(e.path.is_none() && e.disk.is_empty());
        assert!(e.selected.is_none() && e.group.is_empty());
        assert_eq!(e.zoom, 1.);
        assert!(e.reset_preview);
        e.job = Some(std::thread::spawn(|| {
            Ok(Completed::Save("new.track".into(), vec![4]))
        }));
        finish_file_job(&mut e);
        assert!(!e.dirty());
        assert_eq!(e.path, Some("new.track".into()));
    }
    use crate::editor_preview::Action;
    #[test]
    fn group_operations_are_rigid_atomic_and_undoable() {
        let path =
            std::path::PathBuf::from(env!("GAME_ROOT")).join("assets/tracks/RR/Aragon.track");
        let mut before = Document::open(&path).unwrap();
        for (i, position) in [(20, [40., 40.]), (21, [45., 40.])] {
            let mut r = before.record(Layer::Objects, i);
            r.values[..2].copy_from_slice(&position);
            before.put_record(Layer::Objects, i, &r).unwrap();
        }
        let mut e = Editor::new(None, PathBuf::new(), None);
        e.history = Some(History::new(before.clone()));
        e.select_object(Some(20), false);
        e.select_object(Some(21), true);
        let heading = before.record(Layer::Objects, 20).values[2];
        e.preview_action(Action::Rotate {
            index: 20,
            heading: heading + 90.,
        });
        let r = e
            .history
            .as_ref()
            .unwrap()
            .document
            .record(Layer::Objects, 21);
        assert!((r.values[0] - 40.).abs() < 0.001 && (r.values[1] - 35.).abs() < 0.001);
        e.undo(false);
        assert!(e.history.as_ref().unwrap().document.same_content(&before));
        e.select_object(Some(20), false);
        e.select_object(Some(21), true);
        e.preview_action(Action::Move {
            index: 20,
            position: [-10., -10.],
        });
        assert!(e.error.take().is_some());
        assert!(e.history.as_ref().unwrap().document.same_content(&before));
        e.duplicate();
        assert_eq!(e.group.len(), 2);
        assert_eq!(
            e.history.as_ref().unwrap().document.count(Layer::Objects),
            before.count(Layer::Objects) + 2
        );
        e.delete();
        assert!(e.history.as_ref().unwrap().document.same_content(&before));
        e.undo(false);
        assert_eq!(
            e.history.as_ref().unwrap().document.count(Layer::Objects),
            before.count(Layer::Objects) + 2
        );
    }
    #[test]
    fn three_d_move_is_one_undo_step_and_preserves_all_other_record_fields() {
        let path =
            std::path::PathBuf::from(env!("GAME_ROOT")).join("assets/tracks/RR/Aragon.track");
        let document = Document::open(&path).unwrap();
        let before = document.clone();
        let mut expected = before.record(Layer::Objects, 0);
        expected.values[..2].copy_from_slice(&[30., 30.]);
        let mut editor = Editor::new(None, PathBuf::new(), None);
        editor.history = Some(History::new(document));
        editor.preview_action(Action::Select(Some(0)));
        assert!(!editor.dirty());
        editor.preview_action(Action::Move {
            index: 0,
            position: [30., 30.],
        });
        let h = editor.history.as_ref().unwrap();
        let actual = h.document.record(Layer::Objects, 0);
        assert_eq!(actual.kind, expected.kind);
        assert_eq!(actual.style, expected.style);
        assert_eq!(actual.values, expected.values);
        assert!(h.dirty());
        editor.undo(false);
        let h = editor.history.as_ref().unwrap();
        assert!(h.document.same_content(&before));
        assert!(!h.can_undo());
        assert!(!h.dirty());
        editor.undo(true);
        assert_eq!(
            editor
                .history
                .as_ref()
                .unwrap()
                .document
                .record(Layer::Objects, 0)
                .values,
            expected.values
        );
    }
}
