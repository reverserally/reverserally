//! Persistent Options editor state shared across core, race-ui, render, editor and menu.
//! Field tables live in `fields`; layout, tooltips and input live in `reverserally-menu`.
use crate::Args;
use anyhow::{Context, Result};
use bevy::prelude::*;
use reverserally_engine::paths::{self, DataLocation};
use reverserally_engine::save_task::{SAVE_DELAY, SaveTask};
use reverserally_engine::settings::{self, GameSettings};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::{HashMap, HashSet},
    path::PathBuf,
    time::{Duration, Instant},
};

mod fields;
pub use fields::*;

#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct Input;

#[derive(Clone, Copy)]
pub enum Kind {
    Boolean,
    Integer(i64, i64, i64),
    OptionalInteger(i64, i64, i64), // Minimum, maximum and initial value when enabling.
    Decimal(f64, f64, f64),
    /// `"auto"` or a decimal: minimum, maximum, step and the value leaving Auto.
    AutoDecimal(f64, f64, f64, f64),
    Choice(&'static [&'static str]),
    NumericChoice(&'static [u64]),
    Resolution,
    Palette,
    SoundPack,
    Path,
    Keybind,
}

#[derive(Clone, Copy)]
pub struct Field {
    pub name: &'static str,
    pub pointer: &'static str,
    pub kind: Kind,
    pub help: &'static str,
}

impl Field {
    pub fn value(self, document: &Value) -> Value {
        document.pointer(self.pointer).unwrap().clone()
    }
    pub fn visible(self, settings: &GameSettings) -> bool {
        // Auto chooses the baseline from lap history, so only Manual can edit it.
        if self.pointer == "/game/ai_dynamic_baseline" {
            return settings.game.ai_dynamic_baseline_mode
                == reverserally_engine::ai_skills::BaselineMode::Manual;
        }
        // Challenge and in-race adjustment only steer the Auto baseline.
        if matches!(
            self.pointer,
            "/game/ai_challenge" | "/game/ai_race_adjustment"
        ) {
            return settings.game.ai_dynamic_baseline_mode
                == reverserally_engine::ai_skills::BaselineMode::Auto;
        }
        if self.pointer == "/game/use_track_weather" {
            return settings.game.weather.mode == reverserally_engine::weather::Mode::Random;
        }
        self.pointer
            .strip_prefix("/game/weather/")
            .is_none_or(|field| settings.game.weather.shows(field))
    }
    pub fn slider_range(self) -> Option<(f64, f64, f64)> {
        match self.kind {
            Kind::Integer(min, max, step) => Some((min as f64, max as f64, step as f64)),
            Kind::Decimal(min, max, step) => Some((min, max, step)),
            _ => None,
        }
    }
    pub fn slider_value(self, fraction: f32) -> Value {
        let (min, max, step) = self.slider_range().unwrap();
        let value = (min
            + ((f64::from(fraction.clamp(0., 1.)) * (max - min)) / step).round() * step)
            .clamp(min, max);
        match self.kind {
            Kind::Integer(..) if self.pointer == "/graphics/render_fps" && value > 0. => {
                json!((value as i64).max(10))
            }
            Kind::Integer(..) => json!(value as i64),
            _ => json!((value * 100.).round() / 100.),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CaptureState {
    Menu,
    WaitingNeutral,
    Listening,
}

#[derive(Clone)]
pub struct Edit {
    pub field: Field,
    pub text: String,
    pub select_all: bool,
    pub capture: Vec<String>,
    pub capture_base: Option<String>,
    pub capture_state: CaptureState,
}

impl Edit {
    pub fn display_text(&self) -> String {
        if matches!(self.field.kind, Kind::Keybind) {
            self.text
                .split(", ")
                .map(crate::input::Keybinds::binding_label)
                .collect::<Vec<_>>()
                .join(" / ")
        } else {
            self.text.clone()
        }
    }
}

#[derive(Default, Clone)]
pub struct TooltipState {
    pub hover: Option<(usize, Duration)>,
    pub visible: Option<usize>,
    pub keyboard: bool,
    pub suppressed: bool,
    pub pointer: Option<Vec2>,
}

/// Location preferences have their own bootstrap file, outside the selected root.
#[derive(Clone, Default, Serialize, Deserialize)]
pub struct OptionsDocument {
    #[serde(flatten)]
    pub settings: GameSettings,
    pub data: DataLocation,
}

impl std::ops::Deref for OptionsDocument {
    type Target = GameSettings;
    fn deref(&self) -> &Self::Target {
        &self.settings
    }
}

impl std::ops::DerefMut for OptionsDocument {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.settings
    }
}

#[derive(Clone)]
pub struct AssetChoice {
    pub path: PathBuf,
    pub name: String,
}

pub struct SavedOptions {
    pub settings: GameSettings,
    pub location_error: Option<anyhow::Error>,
}

pub struct OptionsSave {
    pub task: SaveTask<SavedOptions>,
    pub draft: Option<OptionsDocument>,
    pub remembered_updates: HashMap<&'static str, Value>,
}

#[derive(Default, Clone, Copy, PartialEq, Eq, Debug)]
pub enum KeybindFocus {
    Device,
    /// Driving has no shortcut rows. Keep the last shortcut page and row for the return.
    Driving,
    #[default]
    Shortcut,
    Defaults,
}

#[derive(Default)]
pub struct DrivingEdit {
    pub driver: usize,
    pub row: usize,
    pub capturing: bool,
    pub error: String,
    pub saving: Option<SaveTask<reverserally_engine::profiles::Driver>>,
    pub close_after_save: bool,
}

#[derive(Resource, Default)]
pub struct Editor {
    pub open: bool,
    pub effective: Option<Args>,
    pub saved: OptionsDocument,
    pub draft: OptionsDocument,
    pub pending: HashSet<&'static str>,
    pub path: Option<PathBuf>,
    pub location_path: Option<PathBuf>,
    pub changed: HashSet<&'static str>,
    pub live_changes: HashSet<&'static str>,
    pub tab: usize,
    pub row: usize,
    pub keybind_page: usize,
    pub keybind_profile: usize,
    pub keybind_focus: KeybindFocus,
    pub driving: DrivingEdit,
    pub confirm_keybind_defaults: Option<bool>,
    pub controller_navigation: bool,
    pub controller_actions: crate::input::ControllerActions,
    pub edit: Option<Edit>,
    pub status: String,
    pub revision: u64,
    pub close_requested: bool,
    pub benchmark_request: Option<u8>,
    pub saving: Option<OptionsSave>,
    pub updated_at: Option<Instant>,
    pub close_after_save: bool,
    pub remembered_updates: HashMap<&'static str, Value>,
    pub remembered_at: Option<Instant>,
    pub queued_save: bool,
    pub save_failed: bool,
    pub window_resolution_request: Option<[u32; 2]>,
    pub window_mode_request: Option<settings::WindowMode>,
    pub asset_choices: Vec<AssetChoice>,
    pub asset_picker_open: bool,
    pub asset_cursor: usize,
    pub tooltip: TooltipState,
}

/// Keep the resolved launch overrides aligned with the saved preference field.
pub fn apply_launch_option(
    args: &mut Args,
    config: &GameSettings,
    pointer: &str,
    base: &std::path::Path,
) {
    match pointer {
        key if key.starts_with("/graphics/looks/") => args.atmosphere = None,
        "/graphics/palette" => {
            args.palette = reverserally_engine::assets::palettes::resolve(
                config.graphics.palette.as_deref(),
                &args.palette_directories().unwrap_or_else(|error| {
                    eprintln!("Palette folders unavailable: {error:#}");
                    Vec::new()
                }),
                base,
            );
        }
        "/window/resolution" => args.window_size = config.window.resolution.to_vec(),
        "/graphics/antialiasing" => args.antialiasing = config.graphics.antialiasing,
        "/graphics/shadow_map_size" => args.shadow_map_size = config.graphics.shadow_map_size,
        "/graphics/anisotropy" => args.anisotropy = config.graphics.anisotropy,
        "/graphics/terrain_filter" => args.terrain_filter = config.graphics.terrain_filter,
        "/graphics/terrain_reconstruction" => {
            args.terrain_reconstruction = config.graphics.terrain_reconstruction;
        }
        "/graphics/car_shading" => args.car_shading = config.graphics.car_shading,
        "/graphics/hd_cars" => args.hd_cars = config.graphics.hd_cars,
        "/graphics/default_wheel_style" => {
            args.default_wheel_style = config.graphics.default_wheel_style
        }
        "/graphics/default_sd_head" => args.default_sd_head = config.graphics.default_sd_head,
        "/graphics/hd_car_textures" => args.hd_car_textures = config.graphics.hd_car_textures,
        "/graphics/real_spheres" => args.real_spheres = config.graphics.real_spheres,
        "/graphics/foliage" => args.foliage = config.graphics.foliage,
        "/graphics/shadow_mode" => args.shadow_mode = config.graphics.shadow_mode,
        "/graphics/car_shadow_mode" => args.car_shadow_mode = config.graphics.car_shadow_mode,
        "/graphics/render_fps" => args.render_fps = config.graphics.render_fps,
        "/graphics/vsync" => args.vsync = config.graphics.vsync,
        "/graphics/outside_world" => args.outside_world = config.graphics.outside_world,
        "/sound/volume" => args.sound_volume = config.sound.volume,
        "/sound/pack" => {
            args.select_sound_pack(config.sound.pack.as_deref(), base);
        }
        "/camera/mode" => {
            args.camera = Some(config.camera.mode);
        }
        "/camera/view_height" => args.view_height = config.camera.view_height,
        "/camera/match_track_camera" => args.match_track_camera = config.camera.match_track_camera,
        "/camera/tilt" => args.camera_tilt = config.camera.tilt,
        "/camera/rotation" => args.camera_rotation = config.camera.rotation,
        "/camera/dynamic_zoom" => args.dynamic_zoom = config.camera.dynamic_zoom,
        "/camera/dynamic_pan" => args.dynamic_pan = config.camera.dynamic_pan,
        _ => {}
    }
}

/// The palette a save would select, Default included; Android reads only imports.
pub fn load_draft_palette(
    args: Option<&Args>,
    draft: &OptionsDocument,
    base: &std::path::Path,
) -> Result<reverserally_engine::assets::visual::Palette> {
    let args = args.context("No palette asset folders selected")?;
    #[cfg(feature = "android-spike")]
    if args.android_app {
        let mut args = args.clone();
        args.preferences.graphics.palette = draft.graphics.palette.clone();
        let path = crate::android::assets::palette(&args)?
            .context("Import a .pal palette through Add assets first")?;
        return reverserally_engine::assets::palettes::load(&path);
    }
    let path = reverserally_engine::assets::palettes::resolve(
        draft.graphics.palette.as_deref(),
        &args.palette_directories()?,
        base,
    )
    .context("Cannot find palettes/RR/ReverseRally.pal")?;
    reverserally_engine::assets::palettes::load(&path)
}

pub fn write_options(
    path: &std::path::Path,
    edits: Vec<(&'static str, Value)>,
    location: Option<(PathBuf, DataLocation)>,
    draft: &OptionsDocument,
    args: Option<&Args>,
) -> Result<SavedOptions> {
    let base = path.parent().unwrap_or(std::path::Path::new("."));
    if edits
        .iter()
        .any(|(pointer, _)| *pointer == "/graphics/palette")
    {
        load_draft_palette(args, draft, base)?;
    }
    if edits.iter().any(|(pointer, _)| *pointer == "/sound/pack")
        && let Some(pack) = draft.sound.pack.as_deref()
    {
        crate::sound_pack::validate_pack(&settings::relative(pack, base))?;
    }
    if let Some((_, location)) = &location {
        location.directory(&paths::executable_directory()?, &paths::global_directory()?)?;
    }
    let settings = if edits.is_empty() {
        settings::read(path)?
    } else {
        settings::save_fields(path, &edits)?
    };
    let location_error =
        location.and_then(|(path, location)| paths::save_location(&path, &location).err());
    Ok(SavedOptions {
        settings,
        location_error,
    })
}

impl Editor {
    pub fn android_app(&self) -> bool {
        self.effective.as_ref().is_some_and(|args| args.android_app)
    }
    pub fn capturing_binding(&self) -> bool {
        self.open
            && self
                .edit
                .as_ref()
                .is_some_and(|edit| matches!(edit.field.kind, Kind::Keybind))
    }
    pub fn capturing_controller(&self) -> Option<usize> {
        (self.capturing_binding()
            && self.keybind_profile > 0
            && self.edit.as_ref().unwrap().capture_state != CaptureState::Menu)
            .then(|| self.keybind_profile - 1)
    }
    pub fn typing(&self) -> bool {
        self.open && self.edit.is_some() && !self.capturing_binding()
    }
    pub fn benchmark_error(&mut self, message: String) {
        self.status = message;
        self.revision += 1;
    }
    #[cfg(test)]
    pub fn set_value(&mut self, pointer: &'static str, value: Value) -> Result<()> {
        let mut document = serde_json::to_value(&self.draft)?;
        *document
            .pointer_mut(pointer)
            .with_context(|| format!("Unknown option {pointer}"))? = value;
        let updated: OptionsDocument = serde_json::from_value(document)?;
        updated.validate()?;
        self.draft = updated;
        let saved = serde_json::to_value(&self.saved)?;
        let current = serde_json::to_value(&self.draft)?;
        if saved.pointer(pointer) == current.pointer(pointer) {
            self.pending.remove(pointer);
        } else {
            self.pending.insert(pointer);
        }
        self.updated_at = Some(Instant::now());
        self.status.clear();
        self.revision += 1;
        Ok(())
    }
    pub fn new(args: &Args) -> Result<Self> {
        let settings = match &args.settings_file {
            Some(path) => settings::read(path)?,
            None => args.preferences.clone(),
        };
        let data = match &args.data_location_file {
            Some(path) => paths::selected_location(path, &paths::executable_directory()?)?,
            None => paths::default_location(&paths::executable_directory()?),
        };
        let saved = OptionsDocument { settings, data };
        let mut effective = args.clone();
        if effective.palette.is_none()
            && let Some(selected) = args.preferences.graphics.palette.as_deref()
        {
            let base = args
                .settings_file
                .as_ref()
                .and_then(|p| p.parent())
                .unwrap_or(std::path::Path::new("."));
            effective.palette = Some(settings::relative(selected, base));
        }
        Ok(Self {
            path: args.settings_file.clone(),
            location_path: args.data_location_file.clone(),
            draft: saved.clone(),
            saved,
            effective: Some(effective),
            ..default()
        })
    }
    pub fn show(&mut self) {
        self.tab = 0;
        self.row = 0;
        self.keybind_page = 0;
        self.keybind_focus = KeybindFocus::Shortcut;
        self.driving = default();
        self.open = true;
        self.edit = None;
        self.confirm_keybind_defaults = None;
        self.asset_picker_open = false;
        self.tooltip = default();
        self.status.clear();
        let previous = serde_json::to_value(&self.saved).unwrap();
        let result = (|| -> Result<()> {
            if let Some(path) = &self.path {
                self.saved.settings = settings::read(path)?;
            }
            if let Some(path) = &self.location_path {
                self.saved.data = paths::selected_location(path, &paths::executable_directory()?)?;
            }
            Ok(())
        })();
        if let Err(error) = result {
            self.status = format!("Could not load options: {error:#}");
        }
        // Remembered window and camera values not yet written win over the file.
        let mut reloaded = serde_json::to_value(&self.saved).unwrap();
        for pointer in self.remembered_updates.keys().chain(
            self.saving
                .iter()
                .flat_map(|save| save.remembered_updates.keys()),
        ) {
            *reloaded.pointer_mut(pointer).unwrap() = previous.pointer(pointer).unwrap().clone();
        }
        self.saved = serde_json::from_value(reloaded).unwrap();
        self.draft = self.saved.clone();
        self.pending.clear();
        self.row = self.first_visible_row();
        if !self.android_app()
            && let Err(error) = self.refresh_assets()
        {
            self.status = format!("Could not scan assets: {error:#}");
        }
        self.close_requested = false;
        self.revision += 1;
    }
    pub fn sync_race_setup(&mut self, args: &Args) {
        self.saved.settings.game = args.preferences.game.clone();
        self.saved.settings.consumables = args.preferences.consumables;
        if let Some(effective) = &mut self.effective {
            effective.preferences.game = args.preferences.game.clone();
            effective.preferences.consumables = args.preferences.consumables;
        }
    }
    pub fn apply_session_options(&self, args: &mut Args) {
        let Some(effective) = &self.effective else {
            return;
        };
        let source = serde_json::to_value(&effective.preferences).unwrap();
        let mut target = serde_json::to_value(&args.preferences).unwrap();
        let base = effective
            .settings_file
            .as_ref()
            .and_then(|p| p.parent())
            .unwrap_or(std::path::Path::new("."));
        for &pointer in &self.changed {
            // Keep captured race/AI/physics rules and restart-only choices.
            // Only actual saves replace the corresponding launch overrides.
            let session_option = (pointer.starts_with("/graphics/")
                && pointer != "/graphics/windows_backend")
                || [
                    "/sound/",
                    "/camera/",
                    "/effects/",
                    "/ghosts/",
                    "/replay/",
                    "/keybinds/",
                ]
                .iter()
                .any(|prefix| pointer.starts_with(prefix))
                || matches!(
                    pointer,
                    "/game/debug_controls"
                        | "/stick_deadzone"
                        | "/game/start_finish_line"
                        | "/game/draw_starting_grid"
                        | "/window/mode"
                        | "/window/resolution"
                        | "/window/pause_on_focus_loss"
                );
            if session_option {
                *target.pointer_mut(pointer).unwrap() = source.pointer(pointer).unwrap().clone();
                apply_launch_option(args, &effective.preferences, pointer, base);
            }
        }
        args.preferences = serde_json::from_value(target).unwrap();
    }
    pub fn save_edits(&self) -> Result<Vec<(&'static str, Value)>> {
        let draft = serde_json::to_value(&self.draft)?;
        Ok(all_fields()
            .filter(|field| self.pending.contains(field.pointer))
            .filter(|field| !field.pointer.starts_with("/data/"))
            .map(|field| (field.pointer, draft.pointer(field.pointer).unwrap().clone()))
            .collect())
    }
    pub fn location_edit(&self) -> Result<Option<(PathBuf, DataLocation)>> {
        if !self.pending.iter().any(|p| p.starts_with("/data/")) {
            return Ok(None);
        }
        let path = self
            .location_path
            .clone()
            .context("No per-user folder is available for saving the data location")?;
        Ok(Some((path, self.draft.data.clone())))
    }
    pub fn saved_update(&mut self, updated: SavedOptions, snapshot: OptionsDocument) -> Result<()> {
        let before = serde_json::to_value(&self.saved).unwrap();
        let snapshot_value = serde_json::to_value(&snapshot).unwrap();
        let fields: Vec<&'static str> = all_pointers()
            .into_iter()
            .filter(|pointer| updated.location_error.is_none() || !pointer.starts_with("/data/"))
            .filter(|pointer| before.pointer(pointer) != snapshot_value.pointer(pointer))
            .collect();
        if fields.contains(&"/window/resolution") {
            self.window_resolution_request = Some(updated.settings.window.resolution);
        }
        self.saved.settings = updated.settings;
        if updated.location_error.is_none() {
            self.saved.data = snapshot.data;
        }
        self.rebase_draft(&snapshot_value);
        for &pointer in &fields {
            self.changed.insert(pointer);
            self.live_changes.insert(pointer);
            self.apply_effective_pointer(pointer);
        }
        // Live changes received during the save are newer than its snapshot.
        for (pointer, value) in self.remembered_updates.clone() {
            self.remember_value(pointer, value);
        }
        if fields.contains(&"/window/mode") {
            self.window_mode_request = Some(self.saved.window.mode);
        }
        updated.location_error.map_or(Ok(()), Err)
    }
    pub fn rebase_draft(&mut self, snapshot: &Value) {
        let current = serde_json::to_value(&self.draft).unwrap();
        let saved = serde_json::to_value(&self.saved).unwrap();
        let mut draft = saved.clone();
        self.pending.clear();
        for field in all_fields() {
            let pointer = field.pointer;
            if current.pointer(pointer) != snapshot.pointer(pointer) {
                *draft.pointer_mut(pointer).unwrap() = current.pointer(pointer).unwrap().clone();
                if draft.pointer(pointer) != saved.pointer(pointer) {
                    self.pending.insert(pointer);
                }
            }
        }
        self.draft = serde_json::from_value(draft).unwrap();
    }
    pub fn save_pending(&mut self) -> Result<()> {
        if self.pending.is_empty() {
            return Ok(());
        }
        let path = self
            .path
            .as_ref()
            .context("No writable game settings file selected")?;
        let location = self.location_edit()?;
        let edits = self.save_edits()?;
        let updated = write_options(path, edits, location, &self.draft, self.effective.as_ref())?;
        self.saved_update(updated, self.draft.clone())
    }
    pub fn save(&mut self) {
        if self.saving.is_some() {
            self.queued_save = true;
            return;
        }
        self.save_failed = false;
        // Automatic geometry writes must not prevent a location-only save from
        // escaping a read-only installation. They retain their own pending state.
        let location_only = self.pending.iter().all(|p| p.starts_with("/data/"));
        self.status = if self.pending.is_empty() {
            String::new()
        } else {
            let result = (|| -> Result<_> {
                let path = self
                    .path
                    .clone()
                    .context("No writable game settings file selected")?;
                let mut edits = if location_only {
                    HashMap::new()
                } else {
                    self.remembered_updates.clone()
                };
                edits.extend(self.save_edits()?);
                let location = self.location_edit()?;
                let draft = self.draft.clone();
                let args = self.effective.clone();
                SaveTask::start(move || {
                    write_options(
                        &path,
                        edits.into_iter().collect(),
                        location,
                        &draft,
                        args.as_ref(),
                    )
                })
            })();
            match result {
                Ok(task) => {
                    self.updated_at = None;
                    self.saving = Some(OptionsSave {
                        task,
                        draft: Some(self.draft.clone()),
                        remembered_updates: if location_only {
                            HashMap::new()
                        } else {
                            std::mem::take(&mut self.remembered_updates)
                        },
                    });
                    String::new()
                }
                Err(error) => {
                    let attempted = serde_json::to_value(&self.draft).unwrap();
                    self.rebase_draft(&attempted);
                    self.options_save_failed(error)
                }
            }
        };
        self.revision += 1;
    }
    pub fn poll_save(&mut self) {
        self.poll_write(false);
        self.save_if_due(Instant::now());
        self.save_remembered_if_due(Instant::now());
    }
    pub fn poll_write(&mut self, quitting: bool) {
        if let Some(result) = self.saving.as_mut().and_then(|save| save.task.poll()) {
            let save = self.saving.take().unwrap();
            let discard_geometry = quitting && save.draft.is_none() && result.is_err();
            self.complete_save(save, result);
            if discard_geometry {
                self.remembered_updates.clear();
            }
        }
    }
    pub fn save_if_due(&mut self, now: Instant) {
        if self.saving.is_none()
            && !self.pending.is_empty()
            && self
                .updated_at
                .is_some_and(|last| now.saturating_duration_since(last) >= SAVE_DELAY)
        {
            self.updated_at = None;
            self.save();
        }
    }
    pub fn options_save_failed(&mut self, error: anyhow::Error) -> String {
        self.save_failed = true;
        self.close_after_save = false;
        self.queued_save = false;
        format!(
            "Could not save options: {error:#}. The previous saved values are still in use for the failed edits."
        )
    }
    pub fn complete_save(&mut self, save: OptionsSave, result: Result<SavedOptions>) {
        self.save_failed = result.is_err();
        if result.is_err() {
            for (pointer, value) in save.remembered_updates {
                self.remembered_updates.entry(pointer).or_insert(value);
            }
            self.remembered_at = Some(Instant::now() + Duration::from_secs(3));
        }
        let Some(snapshot) = save.draft else {
            if let Err(error) = result {
                self.status = format!("Could not save preferences: {error:#}");
                eprintln!("{}", self.status);
                self.revision += 1;
                self.close_after_save = false;
                return;
            }
            if self.close_after_save {
                self.request_close();
            } else if std::mem::take(&mut self.queued_save) {
                self.save();
            }
            return;
        };
        let result = match result {
            Ok(updated) => self.saved_update(updated, snapshot),
            Err(error) => {
                self.rebase_draft(&serde_json::to_value(&snapshot).unwrap());
                Err(error)
            }
        };
        self.status =
            result.map_or_else(|error| self.options_save_failed(error), |()| String::new());
        self.revision += 1;
        if self.status.is_empty() {
            if self.close_after_save && self.pending.is_empty() {
                self.request_close();
            } else if std::mem::take(&mut self.queued_save) || self.close_after_save {
                self.save();
            }
        }
    }
    pub fn remembers_window(&self) -> bool {
        self.path.is_some()
            && self.effective.as_ref().is_some_and(|args| {
                !args.android_app
                    && args.mode == crate::Mode::Interactive
                    && args.benchmark.is_none()
            })
    }
    pub fn window_state_saved(&self) -> bool {
        self.remembered_updates.is_empty() && self.saving.is_none()
    }
    pub fn remember_window_value(&mut self, pointer: &'static str, value: Value) {
        if self.android_app() {
            return;
        }
        self.remember_value(pointer, value);
    }
    fn remembers_camera(&self) -> bool {
        self.path.is_some()
            && self.effective.as_ref().is_some_and(|args| {
                args.mode == crate::Mode::Interactive
                    && args.screenshot.is_none()
                    && args.benchmark.is_none()
                    && args.benchmark_from.is_none()
            })
    }
    pub fn remember_camera_mode(&mut self, mode: settings::CameraMode) -> bool {
        if !self.remembers_camera() {
            return false;
        }
        self.remember_value("/camera/mode", json!(mode));
        true
    }
    /// Saves chase framing changed during a race for the next one.
    pub fn remember_chase_camera(&mut self, chase: crate::camera::Chase) {
        if !self.saved.camera.remember_adjustments || !self.remembers_camera() {
            return;
        }
        self.remember_value("/camera/view_height", json!(chase.view_height));
        self.remember_value("/camera/tilt", json!(chase.tilt));
        self.remember_value("/camera/rotation", json!(chase.rotation));
        self.remember_value("/camera/dynamic_zoom", json!(chase.dynamic_zoom));
        self.remember_value("/camera/dynamic_pan", json!(chase.dynamic_pan));
    }
    pub fn remember_value(&mut self, pointer: &'static str, value: Value) {
        let saved = serde_json::to_value(&self.saved).unwrap();
        // An explicit camera cycle also replaces a CLI override if the new
        // mode happens to equal the one already on disk.
        if saved.pointer(pointer) == Some(&value) && pointer != "/camera/mode" {
            return;
        }
        let mut saved = saved;
        *saved.pointer_mut(pointer).unwrap() = value.clone();
        self.saved = serde_json::from_value(saved).unwrap();
        if !self.pending.contains(pointer) {
            let mut draft = serde_json::to_value(&self.draft).unwrap();
            *draft.pointer_mut(pointer).unwrap() = value.clone();
            self.draft = serde_json::from_value(draft).unwrap();
        }
        self.remembered_updates.insert(pointer, value);
        self.remembered_at = Some(Instant::now());
        self.changed.insert(pointer);
        self.apply_effective_pointer(pointer);
        self.revision += 1;
    }
    pub fn save_remembered_if_due(&mut self, now: Instant) {
        if self.saving.is_some()
            || self.remembered_updates.is_empty()
            || !self
                .remembered_at
                .is_some_and(|last| now.saturating_duration_since(last) >= SAVE_DELAY)
        {
            return;
        }
        self.save_remembered();
    }
    pub fn save_remembered(&mut self) {
        let Some(path) = self.path.clone() else {
            return;
        };
        let updates = self.remembered_updates.clone();
        match SaveTask::start(move || {
            let settings = settings::save_fields(&path, &updates.into_iter().collect::<Vec<_>>())?;
            Ok(SavedOptions {
                settings,
                location_error: None,
            })
        }) {
            Ok(task) => {
                self.save_failed = false;
                self.saving = Some(OptionsSave {
                    task,
                    draft: None,
                    remembered_updates: std::mem::take(&mut self.remembered_updates),
                });
            }
            Err(error) => {
                self.save_failed = true;
                self.status = format!("Could not save preferences: {error:#}");
                eprintln!("{}", self.status);
                self.remembered_at = Some(Instant::now() + Duration::from_secs(3));
                self.revision += 1;
            }
        }
    }
    pub fn poll_quit_save(&mut self, begin: bool) -> Option<Result<(), &str>> {
        if begin {
            self.save_failed = false;
            self.close_after_save = false;
            self.queued_save = false;
        }
        self.poll_write(true);
        if self.save_failed {
            return Some(Err(&self.status));
        }
        if self.saving.is_none() {
            if !self.pending.is_empty() {
                self.save();
            } else if !self.remembered_updates.is_empty() && self.path.is_some() {
                self.save_remembered();
                if self.save_failed {
                    self.remembered_updates.clear();
                }
            }
        }
        self.saving.is_none().then_some(if self.save_failed {
            Err(&self.status)
        } else {
            Ok(())
        })
    }
    pub fn flush_window_state(&mut self) {
        // Drain older writes before publishing the latest window and camera choices.
        while let Some(mut save) = self.saving.take() {
            let result = save.task.finish();
            self.complete_save(save, result);
        }
        if !self.pending.is_empty() {
            self.save();
            while let Some(mut save) = self.saving.take() {
                let result = save.task.finish();
                self.complete_save(save, result);
            }
            if !self.pending.is_empty() {
                eprintln!("{}", self.status);
            }
        }
        if self.remembered_updates.is_empty() {
            return;
        }
        self.save_remembered();
        if let Some(mut save) = self.saving.take() {
            let result = save.task.finish();
            self.complete_save(save, result);
        }
    }
    #[cfg(any(test, feature = "test-support"))]
    pub fn wait_for_save(&mut self) {
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(60);
        while self.saving.is_some() {
            assert!(
                std::time::Instant::now() < deadline,
                "Settings save did not finish"
            );
            self.poll_save();
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
    }
    pub fn close(&mut self) {
        self.draft = self.saved.clone();
        self.pending.clear();
        self.edit = None;
        self.close_after_save = false;
        self.queued_save = false;
        self.updated_at = None;
        self.asset_picker_open = false;
        self.open = false;
        self.close_requested = true;
    }
    pub fn request_close(&mut self) {
        if self.driving.saving.is_some() {
            self.driving.close_after_save = true;
            return;
        }
        self.edit = None;
        self.asset_picker_open = false;
        if self.pending.is_empty()
            && self.saving.is_none()
            && (self.remembered_updates.is_empty() || self.path.is_none())
        {
            self.close();
        } else {
            self.close_after_save = true;
            if self.saving.is_none() && self.pending.is_empty() {
                self.save_remembered();
            } else {
                self.save();
            }
            if self.saving.is_none() {
                self.close_after_save = false;
            }
        }
        self.revision += 1;
    }
    pub fn apply_effective_pointer(&mut self, pointer: &'static str) {
        let Some(args) = self.effective.as_mut() else {
            return;
        };
        let config = &self.saved;
        args.preferences = config.settings.clone();
        let base = args
            .settings_file
            .as_ref()
            .and_then(|p| p.parent())
            .unwrap_or(std::path::Path::new("."))
            .to_path_buf();
        apply_launch_option(args, config, pointer, &base);
        #[cfg(feature = "android-spike")]
        if args.android_app
            && matches!(pointer, "/graphics/palette" | "/sound/pack")
            && let Err(error) = crate::android::assets::refresh(args)
        {
            self.status = format!("Cannot select imported assets: {error:#}");
        }
    }
}
