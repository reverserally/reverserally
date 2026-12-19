//! Shared persistent Options editor for race setup and paused races.
use anyhow::{Context, Result, ensure};
use bevy::{
    input::{
        ButtonState,
        keyboard::{Key, KeyboardInput},
    },
    prelude::*,
    ui::RelativeCursorPosition,
};
use reverserally_core::Args;
use reverserally_engine::paths;
#[cfg(test)]
use reverserally_engine::paths::DataLocation;
use reverserally_engine::settings;
use serde_json::{Value, json};
use std::{
    path::PathBuf,
    time::{Duration, Instant},
};

#[cfg(feature = "android-spike")]
mod android;
#[cfg(not(target_os = "android"))]
mod folders;
mod tooltips;

const MAX_EDIT_BYTES: usize = 4096;

const PAPER: Color = Color::srgb_u8(220, 230, 238);
const INK: Color = Color::srgb_u8(0, 55, 76);
const BLUE: Color = Color::srgb_u8(0, 108, 150);
const RED: Color = Color::srgb_u8(197, 28, 30);
const BAR: Color = Color::srgb_u8(160, 181, 200);

pub use reverserally_core::options_state::*;

mod driving;
mod effects;
mod keybinds;
pub(crate) use keybinds::{BINDING_HOVER, profile_controls};

pub trait EditorUi {
    fn set_value(&mut self, pointer: &str, value: Value) -> Result<()>;
    fn preserve_race_setup(&mut self, args: &Args);
    fn help(&self) -> String;
    fn help_for(&self, field: Field) -> String;
    fn binding_device_label(&self) -> String;
    fn finish_keybind_defaults(&mut self, restore: bool);
    fn binding_info(&self, menu: Option<&crate::menu::Menu>) -> Option<(String, String)>;
    fn value(&self, field: Field) -> Value;
    fn commit(&mut self, field: Field, value: Value) -> Result<()>;
    fn adjust(&mut self, delta: i32);
    fn adjust_field(&mut self, field: Field, delta: i32);
    fn begin_edit(&mut self);
    fn begin_text_edit(&mut self, field: Field);
    fn save_edit(&mut self);
    fn choose_asset(&mut self, index: usize);
}

impl EditorUi for Editor {
    fn set_value(&mut self, pointer: &str, value: Value) -> Result<()> {
        let field = TABS
            .iter()
            .flat_map(|(_, fields)| fields.iter())
            .find(|field| field.pointer == pointer)
            .context("Unknown option")?;
        self.commit(*field, value)?;
        self.revision += 1;
        Ok(())
    }
    fn preserve_race_setup(&mut self, args: &Args) {
        let source = serde_json::to_value(&args.preferences).unwrap();
        if let Some(effective) = &mut self.effective {
            let mut target = serde_json::to_value(&effective.preferences).unwrap();
            for pointer in RACE.iter().map(|f| f.pointer).chain([
                "/game/qualifying/distance",
                "/game/qualifying/laps",
                "/game/qualifying/minutes",
                "/game/reverse_track",
            ]) {
                if !self.changed.contains(pointer) {
                    *target.pointer_mut(pointer).unwrap() =
                        source.pointer(pointer).unwrap().clone();
                }
            }
            effective.preferences = serde_json::from_value(target).unwrap();
            effective.reverse_track = effective.preferences.game.reverse_track;
        }
    }
    fn help(&self) -> String {
        self.help_for(self.field())
    }
    fn help_for(&self, field: Field) -> String {
        if matches!(field.kind, Kind::Palette) {
            let current = self
                .effective
                .as_ref()
                .and_then(|a| a.palette.as_ref())
                .map_or_else(
                    || {
                        if self.android_app() {
                            "Import a .pal palette through Add assets".into()
                        } else {
                            "Default (automatic)".into()
                        }
                    },
                    |p| {
                        if self.android_app() {
                            p.file_name()
                                .unwrap_or_default()
                                .to_string_lossy()
                                .into_owned()
                        } else {
                            p.display().to_string()
                        }
                    },
                );
            return format!("{}\nIn use: {current}", field.help);
        }
        if field.pointer != "/data/mode" {
            return field.help.into();
        }
        let selected = (|| -> Result<PathBuf> {
            self.draft
                .data
                .directory(&paths::executable_directory()?, &paths::global_directory()?)
        })()
        .map_or_else(|e| e.to_string(), |p| p.display().to_string());
        let current = self
            .effective
            .as_ref()
            .and_then(|a| a.data_dir.as_ref())
            .map_or_else(|| "Global (default)".into(), |p| p.display().to_string());
        format!(
            "{}\nSelected folder: {selected}\nIn use: {current}",
            field.help
        )
    }
    fn binding_device_label(&self) -> String {
        if self.keybind_profile == 0 {
            "Keyboard".into()
        } else {
            format!("Controller {}", self.keybind_profile)
        }
    }
    fn finish_keybind_defaults(&mut self, restore: bool) {
        if self.confirm_keybind_defaults.take().is_none() || !restore {
            return;
        }
        let defaults = reverserally_engine::keybinds::Keybinds::default();
        let bindings = keybinds::device_bindings(&defaults, self.keybind_profile);
        for field in KEYBINDS {
            let action = field.pointer.rsplit('/').next().unwrap();
            if let Err(error) = self.commit(*field, json!(bindings[action])) {
                self.status = format!("Could not restore bindings: {error:#}");
                break;
            }
        }
    }
    /// The edited or selected action's contexts and binding conflicts.
    fn binding_info(&self, menu: Option<&crate::menu::Menu>) -> Option<(String, String)> {
        let field = self.edit.as_ref().map_or_else(|| self.field(), |e| e.field);
        let action = reverserally_engine::keybinds::SHORTCUTS
            .iter()
            .find(|action| action.pointer == field.pointer)?;
        let draft;
        let bindings = if let Some(edit) = &self.edit {
            draft = edit
                .text
                .split(", ")
                .filter(|s| !s.is_empty())
                .map(str::to_owned)
                .collect::<Vec<_>>();
            &draft
        } else {
            &keybinds::device_bindings(&self.draft.keybinds, self.keybind_profile)[action.id]
        };
        let conflicts = self.draft.keybinds.binding_conflicts(
            action.id,
            bindings,
            menu.into_iter().flat_map(|menu| menu.binding_profiles()),
        );
        let contexts = action
            .contexts
            .iter()
            .map(|context| match context {
                reverserally_engine::keybinds::Context::Race => "races",
                _ => context.label(),
            })
            .collect::<Vec<_>>()
            .join(", ");
        let warning = reverserally_engine::keybinds::warning_text(&conflicts);
        Some((contexts, warning))
    }
    fn value(&self, field: Field) -> Value {
        if matches!(field.kind, Kind::Keybind) && field.pointer != CONTROLLERS.pointer {
            let action = field.pointer.rsplit('/').next().unwrap();
            return json!(
                keybinds::device_bindings(&self.draft.keybinds, self.keybind_profile)[action]
            );
        }
        field.value(&serde_json::to_value(&self.draft).unwrap())
    }
    fn commit(&mut self, field: Field, value: Value) -> Result<()> {
        #[cfg(feature = "android-spike")]
        ensure!(
            !self.android_app() || android_allows(field),
            "Option unavailable on Android"
        );
        #[cfg(feature = "android-spike")]
        if self.android_app() && matches!(field.kind, Kind::Palette | Kind::SoundPack) {
            let mut args = self.effective.clone().context("Missing Android settings")?;
            if matches!(field.kind, Kind::Palette) {
                args.preferences.graphics.palette = serde_json::from_value(value.clone())?;
                reverserally_core::android::assets::palette(&args)?;
            } else {
                args.preferences.sound.pack = serde_json::from_value(value.clone())?;
                reverserally_core::android::assets::sound_pack(&args)?;
            }
        }
        let field = if matches!(field.kind, Kind::Keybind)
            && field.pointer != CONTROLLERS.pointer
            && self.keybind_profile > 0
        {
            let action = field.pointer.rsplit('/').next().unwrap();
            let mut controllers = (*self.draft.keybinds.1).clone();
            controllers
                .entry(self.keybind_profile)
                .or_insert_with(|| {
                    reverserally_engine::keybinds::controller_defaults(self.keybind_profile - 1)
                })
                .insert(action.into(), serde_json::from_value(value.clone())?);
            return self.commit(CONTROLLERS, json!(controllers));
        } else {
            field
        };
        let pointer = field.pointer;
        let mut document = serde_json::to_value(&self.draft)?;
        *document.pointer_mut(pointer).unwrap() = value;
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
        Ok(())
    }
    fn adjust(&mut self, delta: i32) {
        self.adjust_field(self.field(), delta);
    }
    fn adjust_field(&mut self, field: Field, delta: i32) {
        let old = self.value(field);
        let next = match field.kind {
            Kind::Boolean => json!(!old.as_bool().unwrap()),
            Kind::Integer(..) if field.pointer == "/graphics/render_fps" => {
                let fps = old.as_i64().unwrap();
                let index = if fps == 0 { 0 } else { fps - 9 };
                let index = (index + i64::from(delta)).clamp(0, 351);
                json!(if index == 0 { 0 } else { index + 9 })
            }
            Kind::Integer(min, max, step) => {
                json!((old.as_i64().unwrap() + i64::from(delta) * step).clamp(min, max))
            }
            Kind::OptionalInteger(min, max, initial) => match old.as_i64() {
                None => json!(initial),
                Some(value) if value + i64::from(delta) < min => Value::Null,
                Some(value) => json!((value + i64::from(delta)).min(max)),
            },
            Kind::Decimal(min, max, step) => json!(
                ((old.as_f64().unwrap() + f64::from(delta) * step).clamp(min, max) * 100.).round()
                    / 100.
            ),
            Kind::AutoDecimal(min, max, step, initial) => {
                auto_decimal_step((min, max, step, initial), &old, delta)
            }
            Kind::Choice(choices) => {
                let current = choices
                    .iter()
                    .position(|v| old.as_str() == Some(*v))
                    .unwrap_or(0);
                let value =
                    choices[(current as i32 + delta).rem_euclid(choices.len() as i32) as usize];
                json!(value)
            }
            Kind::NumericChoice(choices) => {
                json!(numeric_choice_step(choices, old.as_u64().unwrap(), delta))
            }
            Kind::Resolution => {
                let current = RESOLUTIONS.iter().position(|v| json!(v) == old);
                let index = current.map_or_else(
                    || if delta < 0 { RESOLUTIONS.len() - 1 } else { 0 },
                    |i| (i as i32 + delta).rem_euclid(RESOLUTIONS.len() as i32) as usize,
                );
                json!(RESOLUTIONS[index])
            }
            Kind::Palette | Kind::SoundPack => {
                #[cfg(feature = "android-spike")]
                if self.android_app() {
                    if let Err(error) = android::step_asset(self, delta) {
                        self.status = format!("Cannot select asset: {error:#}");
                    }
                    self.revision += 1;
                    return;
                }
                self.begin_edit();
                return;
            }
            Kind::Path | Kind::Keybind => {
                self.begin_edit();
                return;
            }
        };
        if field.pointer == DATA_MODE.pointer && next == "custom" {
            self.begin_text_edit(CUSTOM_DATA_FOLDER);
            return;
        }
        if let Err(error) = self.commit(field, next) {
            self.status = format!("Could not apply edit: {error:#}");
        }
        self.revision += 1;
    }
    fn begin_edit(&mut self) {
        let field = self.field();
        if matches!(field.kind, Kind::Palette | Kind::SoundPack) {
            match self.refresh_assets() {
                Ok(()) => {
                    let selected = self.value(field).as_str().map(PathBuf::from);
                    let base = self
                        .path
                        .as_ref()
                        .and_then(|p| p.parent())
                        .unwrap_or(std::path::Path::new("."));
                    let selected = selected.map(|p| settings::relative(&p, base));
                    self.asset_cursor = selected
                        .as_ref()
                        .and_then(|p| self.asset_choices.iter().position(|e| &e.path == p))
                        .map_or(0, |i| i + 1);
                    self.asset_picker_open = !self.asset_picker_open;
                }
                Err(error) => self.status = format!("Could not scan {}: {error:#}", field.name),
            }
            self.revision += 1;
            return;
        }
        if field.slider_range().is_some() {
            return;
        }
        if matches!(
            field.kind,
            Kind::Boolean | Kind::Choice(_) | Kind::NumericChoice(_)
        ) {
            self.adjust(1);
            return;
        }
        self.begin_text_edit(field);
    }

    fn begin_text_edit(&mut self, field: Field) {
        let value = self.value(field);
        let text = match field.kind {
            Kind::Path => value.as_str().unwrap_or("").into(),
            Kind::Keybind => value
                .as_array()
                .unwrap()
                .iter()
                .filter_map(Value::as_str)
                .collect::<Vec<_>>()
                .join(", "),
            Kind::Resolution => format!("{}x{}", value[0], value[1]),
            _ => value.to_string(),
        };
        self.edit = Some(Edit {
            field,
            text,
            select_all: true,
            capture: Vec::new(),
            capture_base: None,
            capture_state: if self.keybind_profile > 0 {
                CaptureState::Menu
            } else {
                CaptureState::Listening
            },
        });
        self.revision += 1;
    }
    fn save_edit(&mut self) {
        let edit = self.edit.as_ref().unwrap().clone();
        let result = (|| -> Result<()> {
            let text = edit.text.trim();
            let value = match edit.field.kind {
                Kind::Keybind => json!(
                    text.split(", ")
                        .filter(|s| !s.is_empty())
                        .collect::<Vec<_>>()
                ),
                Kind::Path => {
                    if text.is_empty() {
                        Value::Null
                    } else {
                        json!(text)
                    }
                }
                Kind::Resolution => {
                    let parts: Vec<_> = text
                        .split(['x', 'X', ' ', '×'])
                        .filter(|s| !s.is_empty())
                        .collect();
                    ensure!(
                        parts.len() == 2,
                        "Enter WIDTHxHEIGHT, for example 1920x1080"
                    );
                    json!([parts[0].parse::<u32>()?, parts[1].parse::<u32>()?])
                }
                _ => serde_json::from_str(text)
                    .context("Enter a number within the supported range")?,
            };
            if edit.field.pointer == "/data/custom_path" {
                ensure!(!text.is_empty(), "Enter a custom data folder");
                self.commit(edit.field, value)?;
                return self.commit(DATA_MODE, json!("custom"));
            }
            self.commit(edit.field, value)
        })();
        match result {
            Ok(()) => self.edit = None,
            Err(error) => self.status = format!("Could not apply edit: {error:#}"),
        }
        self.revision += 1;
    }
    fn choose_asset(&mut self, index: usize) {
        let field = self.field();
        let sound = matches!(field.kind, Kind::SoundPack);
        let value = if index == 0 {
            Value::Null
        } else {
            let Some(entry) = self.asset_choices.get(index - 1) else {
                return;
            };
            let validated = if sound {
                reverserally_core::sound_pack::validate_pack(&entry.path)
            } else {
                reverserally_engine::assets::palettes::load(&entry.path).map(|_| ())
            };
            if let Err(error) = validated {
                self.status = format!(
                    "Cannot use {}: {error:#}",
                    if sound { "sound pack" } else { "palette" }
                );
                self.revision += 1;
                return;
            }
            json!(entry.path)
        };
        match self.commit(field, value) {
            Ok(()) => self.asset_picker_open = false,
            Err(error) => self.status = format!("Cannot select {}: {error:#}", field.name),
        }
        self.revision += 1;
    }
}

#[derive(Component, Clone, Copy)]
pub enum Action {
    KeybindPage(i32),
    KeybindGroup(&'static str),
    DrivingDriver(i32),
    DrivingBinding(usize),
    StickDeadzone(i32),
    CreateProfile,
    KeybindProfile(i32),
    KeybindDefaults,
    ConfirmKeybindDefaults(bool),
    Alternate,
    Capture,
    AssetSelect(usize),
    AssetPage(i32),
    Tab(usize),
    Row(usize),
    Adjust(usize, i32),
    Edit(usize),
    Browse,
    OpenFolder(usize),
    Paste,
    Apply,
    Cancel,
    Clear,
    Close,
    Preset(Preset),
    Benchmark(u8),
}

#[derive(Component)]
struct Page;
#[derive(Component)]
struct Modal;
#[derive(Clone, Copy, PartialEq, Eq)]
enum ModalState {
    Edit(&'static str, CaptureState),
    KeybindDefaults(usize, bool),
}
#[derive(Component)]
struct AssetAnchor;
#[derive(Component)]
struct AssetDropdown;
#[derive(Component)]
pub struct Slider(pub usize);
#[derive(Component)]
struct SliderFill(usize);
#[derive(Clone, Copy)]
struct SliderDrag {
    entity: Entity,
    tab: usize,
    row: usize,
    touch: Option<u64>,
}
#[derive(Component)]
enum Binding {
    Value(usize),
    Status,
    EditText,
    Contexts,
    Warning,
}
/// The edited value inside the dialog's input box.
#[derive(Component)]
struct EditValue;
const MUTED: Color = Color::srgb_u8(105, 130, 146);
const FIELD: Color = Color::srgb_u8(245, 249, 251);
/// The input box shows the tail of long values, a placeholder when empty and
/// a highlight while typing would replace the whole value.
fn edit_value(edit: &Edit) -> (String, Color, Color) {
    let text = edit.display_text();
    let text: String = text
        .chars()
        .skip(text.chars().count().saturating_sub(180))
        .collect();
    if text.is_empty() {
        let placeholder = match edit.field.kind {
            Kind::Keybind => "Unbound",
            Kind::Path if edit.field.pointer != "/data/custom_path" => "Automatic",
            _ => "",
        };
        (placeholder.into(), MUTED, Color::NONE)
    } else if edit.select_all {
        (text, INK, BAR)
    } else {
        (text, INK, Color::NONE)
    }
}
fn edit_hint(edit: &Edit, controller: bool) -> String {
    match edit.field.kind {
        Kind::Keybind if controller => match edit.capture_state {
            CaptureState::Menu => "Capture replaces this binding; Add alternate keeps it.",
            CaptureState::WaitingNeutral => "Release all controller inputs.",
            CaptureState::Listening => "Listening: hold the new chord, then release to apply.",
        }
        .into(),
        Kind::Keybind => {
            "Hold a key or chord, then release it. Enter, Esc and Tab are captured too, so finish with Apply.".into()
        }
        Kind::Path if edit.field.pointer == "/data/custom_path" => {
            "Relative paths start beside the executable. Custom mode needs a folder.".into()
        }
        Kind::Path => {
            "Leave blank to find assets automatically. Relative paths start beside settings.json.".into()
        }
        Kind::Resolution => "Width x height in pixels, such as 1920x1080.".into(),
        Kind::Integer(min, max, _) | Kind::OptionalInteger(min, max, _) => {
            format!("From {min} to {max}.")
        }
        _ => "Type a value within the supported range.".into(),
    }
}
pub fn configure(app: &mut App) {
    let input = (keyboard, buttons, sliders, tooltips::tick).chain();
    #[cfg(not(target_os = "android"))]
    let input = input.run_if(not(resource_exists::<folders::Picker>));
    app.init_resource::<Editor>()
        .init_resource::<ButtonInput<MouseButton>>()
        .add_systems(
            Update,
            (
                poll_save,
                driving::poll,
                input.run_if(crate::menu::notices_inactive),
            )
                .chain()
                .in_set(Input)
                .run_if(reverserally_core::quit::inactive)
                .run_if(reverserally_core::loading::idle),
        )
        .add_systems(
            PostUpdate,
            (
                sync,
                paint,
                paint_modal,
                paint_asset_dropdown,
                refresh,
                keybinds::highlight,
                tooltips::paint,
            )
                .chain()
                // Rebuilt pages must be laid out and stacked in the frame that
                // spawns them, or they flash blank. Bevy leaves Stack unordered
                // against layout, so both need an explicit edge.
                .before(bevy::ui::UiSystems::Prepare)
                .before(bevy::ui::UiSystems::Stack),
        );
    #[cfg(feature = "android-spike")]
    app.add_message::<bevy::window::AppLifecycle>()
        .add_systems(PostUpdate, android::paint.after(paint).before(paint_modal));
    #[cfg(not(target_os = "android"))]
    app.add_systems(
        Update,
        folders::poll
            .after(Input)
            .run_if(resource_exists::<folders::Picker>),
    );
    reverserally_core::window_state::configure(app);
}
fn poll_save(mut editor: ResMut<Editor>) {
    editor.poll_save();
}
fn keyboard(
    mut editor: ResMut<Editor>,
    mut keys: ResMut<ButtonInput<Key>>,
    mut physical: Option<ResMut<ButtonInput<KeyCode>>>,
    mut events: MessageReader<KeyboardInput>,
    window: Single<(Entity, &Window)>,
    pads: Option<Res<reverserally_visual::gamepad::Gamepads>>,
    mut profiles: driving::ProfileAccess,
) {
    let (window_entity, window) = *window;
    if !editor.open || !window.focused {
        events.clear();
        if editor.open {
            keys.reset_all();
        }
        return;
    }
    if editor.android_app() {
        if keys.just_pressed(Key::Escape) {
            editor.request_close();
        }
        keys.reset_all();
        if let Some(keys) = &mut physical {
            keys.clear();
        }
        events.clear();
        return;
    }
    if keys.get_just_pressed().next().is_none()
        && pads.as_ref().is_none_or(|pads| pads.capture().is_none())
        && editor
            .edit
            .as_ref()
            .is_none_or(|e| e.capture.is_empty() && e.capture_state != CaptureState::WaitingNeutral)
        && events.is_empty()
        && physical
            .as_ref()
            .is_none_or(|keys| keys.get_just_pressed().next().is_none())
    {
        return;
    }
    if editor.driving.capturing || editor.driving.saving.is_some() {
        if editor.driving.capturing {
            profiles.capture(&mut editor, &keys, physical.as_deref(), pads.as_deref());
        } else if keys.just_pressed(Key::Escape) {
            editor.request_close();
        }
        keys.reset_all();
        if let Some(keys) = &mut physical {
            keys.clear();
        }
        events.clear();
        editor.revision += 1;
        return;
    }
    let info = reverserally_core::input::key_just_pressed(&keys, "KeyI");
    let dismissed = !info && tooltips::dismiss(&mut editor);
    if let Some(yes) = editor.confirm_keybind_defaults {
        if keys.just_pressed(Key::Escape) {
            editor.finish_keybind_defaults(false);
        } else if keys.any_just_pressed([
            Key::ArrowLeft,
            Key::ArrowRight,
            Key::ArrowUp,
            Key::ArrowDown,
        ]) {
            editor.confirm_keybind_defaults = Some(!yes);
        } else if keys.just_pressed(Key::Enter) || reverserally_core::input::menu_select(&keys) {
            editor.finish_keybind_defaults(yes);
        }
        keys.reset_all();
        events.clear();
        editor.revision += 1;
        return;
    }
    #[cfg(not(target_os = "android"))]
    if !editor.asset_picker_open
        && physical
            .as_deref()
            .is_some_and(|keys| folders::paste_shortcut(&mut editor, keys))
    {
        keys.reset_all();
        events.clear();
        editor.revision += 1;
        return;
    }
    if editor.asset_picker_open {
        if keys.just_pressed(Key::Escape) {
            editor.asset_picker_open = false;
        } else if reverserally_core::input::menu_select(&keys) {
            let i = editor.asset_cursor;
            editor.choose_asset(i);
        } else {
            let delta = if keys.just_pressed(Key::ArrowUp) {
                -1
            } else if keys.just_pressed(Key::ArrowDown) {
                1
            } else if let Some(delta) = reverserally_core::input::menu_page_delta(&keys) {
                delta * 10
            } else {
                0
            };
            editor.asset_cursor = (editor.asset_cursor as i32 + delta)
                .clamp(0, editor.asset_choices.len() as i32)
                as usize;
        }
    } else if editor
        .edit
        .as_ref()
        .is_some_and(|edit| matches!(edit.field.kind, Kind::Keybind))
    {
        if editor.keybind_profile > 0
            && editor.edit.as_ref().unwrap().capture_state == CaptureState::Menu
        {
            if keys.just_pressed(Key::Escape) {
                editor.edit = None;
            } else if keys.just_pressed(Key::Enter) {
                editor.save_edit();
            }
            keys.reset_all();
            events.clear();
            return;
        }
        let (held, mut captured): (Vec<String>, Vec<String>) = if editor.keybind_profile > 0 {
            let slot = editor.keybind_profile - 1;
            pads.as_ref().map_or_else(
                || (Vec::new(), Vec::new()),
                |pads| {
                    (
                        pads.capture_inputs(slot, false),
                        pads.capture_inputs(slot, true),
                    )
                },
            )
        } else {
            let held = physical
                .as_ref()
                .map(|keys| {
                    keys.get_pressed()
                        .filter_map(|key| reverserally_core::input::shortcut_name(*key))
                        .collect()
                })
                .unwrap_or_default();
            let mut pressed: Vec<_> = events
                .read()
                .filter(|event| {
                    event.state == ButtonState::Pressed
                        && !event.repeat
                        && event.window == window_entity
                })
                .filter_map(|event| reverserally_core::input::shortcut_name(event.key_code))
                .collect();
            if pressed.is_empty() {
                pressed = physical
                    .as_ref()
                    .map(|keys| {
                        keys.get_just_pressed()
                            .filter_map(|key| reverserally_core::input::shortcut_name(*key))
                            .collect()
                    })
                    .unwrap_or_default();
            }
            (held, pressed)
        };
        let controller = editor.keybind_profile > 0;
        let capturing = !captured.is_empty();
        let edit = editor.edit.as_mut().unwrap();
        if edit.capture_state == CaptureState::WaitingNeutral {
            if held.is_empty() {
                edit.capture_state = CaptureState::Listening;
                editor.revision += 1;
            }
            keys.reset_all();
            events.clear();
            return;
        }
        if !captured.is_empty() {
            if edit.capture_base.is_none() {
                edit.capture_base = Some(if edit.select_all {
                    String::new()
                } else {
                    edit.text.clone()
                });
            }
            if !controller {
                for part in &held {
                    if reverserally_engine::keybinds::modifier(part).is_some() {
                        captured.insert(0, part.clone());
                    }
                }
            } else {
                for part in &held {
                    if !captured.contains(part) && !edit.capture.contains(part) {
                        edit.capture.push(part.clone());
                    }
                }
            }
            for part in captured {
                let part = if controller {
                    part
                } else {
                    reverserally_engine::keybinds::modifier(&part)
                        .unwrap_or(&part)
                        .to_string()
                };
                if !edit.capture.contains(&part) {
                    edit.capture.push(part);
                }
            }
            if !controller {
                edit.capture.sort_by_key(|part| {
                    match reverserally_engine::keybinds::modifier(part) {
                        Some("Ctrl") => 0,
                        Some("Shift") => 1,
                        Some("Alt") => 2,
                        Some("Super") => 3,
                        _ => 4,
                    }
                });
            }
            let chord = edit.capture.join("+");
            let base = edit.capture_base.as_ref().unwrap();
            edit.text = if base.is_empty() || base.split(", ").any(|b| b == chord) {
                if base.is_empty() { chord } else { base.clone() }
            } else {
                format!("{base}, {chord}")
            };
        }
        if !capturing && keys.just_pressed(Key::Escape) {
            editor.edit = None;
        } else if !edit.capture.is_empty()
            && !held.iter().any(|part| {
                edit.capture.iter().any(|p| {
                    p == part || reverserally_engine::keybinds::modifier(part) == Some(p.as_str())
                })
            })
        {
            edit.capture.clear();
            edit.capture_base = None;
            edit.select_all = true;
            if controller {
                editor.save_edit();
            }
        } else if !capturing && keys.just_pressed(Key::Enter) {
            editor.save_edit();
        }
    } else if editor.edit.is_some() {
        if keys.just_pressed(Key::Escape) {
            editor.edit = None;
        } else if keys.just_pressed(Key::Enter) {
            editor.save_edit();
        } else {
            for event in events
                .read()
                .filter(|e| e.state == ButtonState::Pressed && e.window == window_entity)
            {
                let edit = editor.edit.as_mut().unwrap();
                if event.logical_key == Key::Backspace {
                    if edit.select_all {
                        edit.text.clear();
                    } else {
                        edit.text.pop();
                    }
                    edit.select_all = false;
                } else if let Some(text) = &event.text {
                    if text.chars().any(char::is_control) {
                        continue;
                    }
                    if edit.select_all {
                        edit.text.clear();
                        edit.select_all = false;
                    }
                    if edit.text.len() + text.len() <= MAX_EDIT_BYTES {
                        edit.text.push_str(text);
                    }
                }
            }
        }
    } else if dismissed && keys.just_pressed(Key::Escape) {
    } else if info
        && (TABS[editor.tab].0 != "Keybinds" || editor.keybind_focus == KeybindFocus::Shortcut)
    {
        tooltips::toggle(&mut editor);
    } else if keys.just_pressed(Key::Escape) {
        editor.request_close();
    } else if keys.just_pressed(Key::Tab) {
        let backwards = keys.pressed(Key::Shift);
        let delta = if backwards { -1 } else { 1 };
        editor.tab = (editor.tab as i32 + delta).rem_euclid(TABS.len() as i32) as usize;
        editor.row = 0;
        editor.keybind_focus = KeybindFocus::Shortcut;
    } else if TABS[editor.tab].0 == "Keybinds" {
        keybinds::navigate(&mut editor, &keys, &mut profiles);
    } else if keys.just_pressed(Key::ArrowUp) || keys.just_pressed(Key::ArrowDown) {
        let delta = if keys.just_pressed(Key::ArrowUp) {
            -1
        } else {
            1
        };
        editor.row = if delta < 0 {
            editor
                .visible_rows()
                .into_iter()
                .rfind(|&row| row < editor.row)
                .or_else(|| editor.visible_rows().into_iter().next_back())
        } else {
            editor
                .visible_rows()
                .into_iter()
                .find(|&row| row > editor.row)
                .or_else(|| editor.visible_rows().into_iter().next())
        }
        .unwrap();
    } else if keys.just_pressed(Key::ArrowLeft) {
        editor.adjust(-1);
    } else if keys.just_pressed(Key::ArrowRight) {
        editor.adjust(1);
    } else if reverserally_core::input::menu_select(&keys) {
        editor.begin_edit();
    }
    if editor
        .edit
        .as_ref()
        .is_some_and(|e| matches!(e.field.kind, Kind::Keybind))
        && let Some(physical) = &mut physical
    {
        physical.clear();
    }
    events.clear();
    keys.reset_all();
    editor.revision += 1;
}
fn buttons(
    #[cfg(not(target_os = "android"))] mut commands: Commands,
    mut editor: ResMut<Editor>,
    mut interactions: Query<
        (
            &Interaction,
            &Action,
            &mut BackgroundColor,
            Has<keybinds::Widget>,
        ),
        Changed<Interaction>,
    >,
    mut profiles: driving::ProfileAccess,
    window: Single<&Window>,
) {
    if !editor.open || !window.focused {
        return;
    }
    for (interaction, action, mut background, widget) in &mut interactions {
        if !widget && !matches!(action, Action::KeybindGroup(_)) {
            background.0 = if let Action::Tab(tab) = action {
                if *tab == editor.tab { INK } else { PAPER }
            } else if matches!(action, Action::Row(_)) {
                PAPER
            } else if matches!(action, Action::Adjust(_, -1) | Action::OpenFolder(_)) {
                if *interaction == Interaction::Hovered {
                    BAR
                } else {
                    PAPER
                }
            } else if *interaction == Interaction::Hovered {
                BLUE
            } else {
                INK
            };
        }
        if *interaction != Interaction::Pressed {
            continue;
        }
        #[cfg(feature = "android-spike")]
        if editor.android_app() && !android::allows_action(&editor, *action) {
            continue;
        }
        if editor.driving.capturing || editor.driving.saving.is_some() {
            if matches!(action, Action::Close) {
                if editor.driving.capturing {
                    driving::cancel(&mut editor);
                } else {
                    editor.request_close();
                }
                editor.revision += 1;
            }
            continue;
        }
        if editor.confirm_keybind_defaults.is_some() {
            if let Action::ConfirmKeybindDefaults(yes) = *action {
                editor.finish_keybind_defaults(yes);
                editor.revision += 1;
                break;
            }
            continue;
        }
        if editor.edit.is_some()
            && !matches!(
                action,
                Action::Apply
                    | Action::Paste
                    | Action::Browse
                    | Action::Cancel
                    | Action::Clear
                    | Action::Alternate
                    | Action::Capture
            )
        {
            continue;
        }
        if editor.asset_picker_open
            && !matches!(
                action,
                Action::AssetSelect(_) | Action::AssetPage(_) | Action::Close
            )
            && !matches!(*action, Action::Edit(row) if matches!(editor.fields()[row].kind, Kind::Palette | Kind::SoundPack))
        {
            editor.asset_picker_open = false;
            editor.revision += 1;
            continue;
        }
        if matches!(*action, Action::Row(row) | Action::Edit(row) | Action::Adjust(row, _) if !editor.row_visible(row))
        {
            continue;
        }
        match *action {
            Action::KeybindProfile(delta) => keybinds::device(&mut editor, delta),
            Action::KeybindPage(delta) => keybinds::page(&mut editor, delta),
            Action::KeybindGroup(group) => keybinds::select_group(&mut editor, group),
            Action::DrivingDriver(delta) => profiles.switch_driver(&mut editor, delta),
            Action::DrivingBinding(row) => profiles.begin(&mut editor, row),
            Action::StickDeadzone(delta) => editor.adjust_field(STICK_DEADZONE, delta),
            Action::CreateProfile => profiles.create_profile(&mut editor),
            Action::KeybindDefaults => editor.confirm_keybind_defaults = Some(false),
            Action::ConfirmKeybindDefaults(_) => {}
            Action::Alternate => {
                let controller = editor.keybind_profile > 0;
                if let Some(edit) = &mut editor.edit {
                    edit.select_all = false;
                    edit.capture.clear();
                    edit.capture_base = None;
                    if controller {
                        edit.capture_state = CaptureState::WaitingNeutral;
                    }
                }
            }
            Action::Capture => {
                if let Some(edit) = &mut editor.edit {
                    edit.select_all = true;
                    edit.capture.clear();
                    edit.capture_base = None;
                    edit.capture_state = CaptureState::WaitingNeutral;
                }
            }
            Action::AssetSelect(i) => editor.choose_asset(i),
            Action::AssetPage(delta) => {
                editor.asset_cursor = (editor.asset_cursor as i32 + delta * 10)
                    .clamp(0, editor.asset_choices.len() as i32)
                    as usize;
            }
            Action::Preset(preset) => editor.apply_preset(preset),
            Action::Tab(tab) => {
                editor.keybind_focus = KeybindFocus::Shortcut;
                editor.tab = tab;
                editor.row = editor.first_visible_row();
            }
            Action::Row(row) => editor.row = row,
            Action::Adjust(row, delta) => {
                editor.row = row;
                editor.adjust(delta);
            }
            Action::Edit(row) => {
                editor.keybind_focus = KeybindFocus::Shortcut;
                editor.row = row;
                editor.begin_edit();
            }
            #[cfg(not(target_os = "android"))]
            Action::Browse => folders::browse(&mut commands, &editor),
            #[cfg(not(target_os = "android"))]
            Action::OpenFolder(row) => folders::open(&mut editor, row),
            #[cfg(not(target_os = "android"))]
            Action::Paste => {
                folders::paste(&mut editor);
            }
            #[cfg(target_os = "android")]
            Action::Browse | Action::OpenFolder(_) | Action::Paste => continue,
            Action::Apply => editor.save_edit(),
            Action::Cancel => editor.edit = None,
            Action::Clear => {
                if let Some(edit) = &mut editor.edit {
                    edit.text.clear();
                    edit.select_all = false;
                    edit.capture.clear();
                    edit.capture_base = None;
                    edit.capture_state = CaptureState::Menu;
                }
            }
            Action::Close => {
                editor.request_close();
            }
            Action::Benchmark(cars) => {
                if editor.pending.is_empty() && editor.saving.is_none() {
                    editor.benchmark_request = Some(cars);
                } else {
                    editor.status = "Settings are still saving. Try the benchmark again after saving completes.".into();
                }
            }
        }
        editor.revision += 1;
        if !editor.open || editor.android_app() || editor.confirm_keybind_defaults.is_some() {
            break;
        }
    }
}
fn sliders(
    mut editor: ResMut<Editor>,
    mouse: Res<ButtonInput<MouseButton>>,
    #[cfg(feature = "android-spike")] touches: Option<Res<Touches>>,
    window: Single<&Window>,
    sliders: Query<(Entity, &Slider, &RelativeCursorPosition, &Interaction)>,
    mut dragging: Local<Option<SliderDrag>>,
    #[cfg(feature = "android-spike")] mut lifecycle: MessageReader<bevy::window::AppLifecycle>,
) {
    #[cfg(feature = "android-spike")]
    let lifecycle_changed = lifecycle.read().count() > 0;
    #[cfg(not(feature = "android-spike"))]
    let lifecycle_changed = false;
    #[cfg(feature = "android-spike")]
    let touch = touches.as_ref().and_then(|touches| {
        (editor.android_app() && touches.iter().count() == 1)
            .then(|| touches.iter().next().unwrap())
    });
    #[cfg(not(feature = "android-spike"))]
    let touch: Option<&bevy::input::touch::Touch> = None;
    #[cfg(feature = "android-spike")]
    let touch_started =
        touch.is_some_and(|touch| touches.as_ref().unwrap().just_pressed(touch.id()));
    #[cfg(not(feature = "android-spike"))]
    let touch_started = false;
    if !editor.open
        || editor.edit.is_some()
        || editor.confirm_keybind_defaults.is_some()
        || editor.asset_picker_open
        || !window.focused
        || (editor.android_app() && lifecycle_changed)
        || !(mouse.pressed(MouseButton::Left) || touch.is_some())
    {
        *dragging = None;
        return;
    }
    if mouse.just_pressed(MouseButton::Left) || touch_started {
        *dragging = sliders
            .iter()
            .find_map(|(entity, slider, cursor, interaction)| {
                (cursor.cursor_over && *interaction == Interaction::Pressed).then_some(SliderDrag {
                    entity,
                    tab: editor.tab,
                    row: slider.0,
                    touch: touch.map(|touch| touch.id()),
                })
            });
    }
    let Some(SliderDrag {
        entity,
        tab,
        row,
        touch: touch_id,
    }) = *dragging
    else {
        return;
    };
    if editor.tab != tab
        || !editor.row_visible(row)
        || touch_id.is_some_and(|id| touch.is_none_or(|touch| touch.id() != id))
    {
        *dragging = None;
        return;
    }
    let Ok((_, _, cursor, _)) = sliders.get(entity) else {
        *dragging = None;
        return;
    };
    let Some(position) = cursor.normalized else {
        return;
    };
    if editor.row != row {
        editor.row = row;
        editor.revision += 1;
    }
    let field = editor.field();
    // Bevy's normalized node coordinates are centered: -0.5..0.5 across the bar.
    let next = field.slider_value(position.x + 0.5);
    if editor.value(field) == next {
        return;
    }
    if let Err(error) = editor.commit(field, next) {
        editor.status = format!("Could not apply edit: {error:#}");
        *dragging = None;
    }
    editor.revision += 1;
}
fn sync(world: &mut World) {
    let updates = world.resource_scope(|_, mut editor: Mut<Editor>| {
        let fields = std::mem::take(&mut editor.live_changes);
        if fields.is_empty() {
            None
        } else {
            editor.effective.clone().map(|args| (args, fields))
        }
    });
    if let Some((args, fields)) = updates {
        (reverserally_core::hooks::RenderHooks::get(world).apply_options)(world, &args, &fields);
    }
    crate::menu::sync_options(world);
}
pub fn check_sync(world: &mut World) {
    sync(world);
}
pub fn qa_select(editor: &mut Editor, pointer: &str) {
    let (tab, row) = TABS
        .iter()
        .enumerate()
        .find_map(|(tab, (_, fields))| {
            fields
                .iter()
                .position(|f| f.pointer == pointer)
                .map(|row| (tab, row))
        })
        .unwrap();
    editor.tab = tab;
    editor.keybind_focus = KeybindFocus::Shortcut;
    if TABS[tab].0 == "Keybinds" {
        (editor.keybind_page, editor.row) = KEYBIND_PAGES
            .iter()
            .enumerate()
            .find_map(|(page, p)| {
                p.fields
                    .iter()
                    .position(|f| f.pointer == pointer)
                    .map(|row| (page, row))
            })
            .unwrap();
    } else {
        editor.row = row;
    }
}
fn label(
    commands: &mut Commands,
    parent: Entity,
    value: impl Into<String>,
    size: f32,
    color: Color,
) -> Entity {
    commands
        .spawn((
            Text::new(value),
            TextFont {
                font_size: FontSize::Px(size),
                ..default()
            },
            TextColor(color),
            ChildOf(parent),
        ))
        .id()
}
fn button(
    commands: &mut Commands,
    parent: Entity,
    value: impl Into<String>,
    width: f32,
    action: Action,
    selected: bool,
) -> Entity {
    let value = value.into();
    let tab = matches!(action, Action::Tab(_) | Action::KeybindGroup(_));
    let row_control = matches!(
        action,
        Action::Row(_) | Action::Adjust(..) | Action::Edit(_) | Action::OpenFolder(_)
    );
    let entity = commands
        .spawn((
            Button,
            action,
            Node {
                width: px(width),
                height: px(if row_control { 28. } else { 36. }),
                flex_shrink: 0.,
                padding: UiRect::axes(
                    px(if width <= 24. {
                        2.
                    } else if row_control && width < 200. {
                        4.
                    } else {
                        8.
                    }),
                    px(if row_control { 2. } else { 4. }),
                ),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                overflow: Overflow::clip(),
                border: UiRect::all(px(2.)),
                ..default()
            },
            BorderColor::all(if tab || matches!(action, Action::Adjust(_, -1)) {
                INK
            } else if selected {
                BLUE
            } else {
                Color::NONE
            }),
            BackgroundColor(
                if matches!(
                    action,
                    Action::Row(_) | Action::Adjust(_, -1) | Action::OpenFolder(_)
                ) || tab && !selected
                {
                    PAPER
                } else {
                    INK
                },
            ),
            ChildOf(parent),
        ))
        .id();
    let text = label(
        commands,
        entity,
        value,
        if matches!(action, Action::Row(_)) && width < 260.
            || matches!(action, Action::Edit(_)) && width < 150.
        {
            14.
        } else if row_control {
            16.
        } else {
            18.
        },
        if matches!(action, Action::Adjust(_, -1) | Action::KeybindDefaults) || tab && !selected {
            INK
        } else if matches!(action, Action::Row(_) | Action::OpenFolder(_)) {
            BLUE
        } else {
            PAPER
        },
    );
    if let Action::Edit(row) = action {
        commands.entity(text).insert(Binding::Value(row));
    }
    entity
}
fn column(commands: &mut Commands, parent: Entity, width: f32, gap: f32) -> Entity {
    commands
        .spawn((
            Node {
                width: px(width),
                flex_direction: FlexDirection::Column,
                row_gap: px(gap),
                ..default()
            },
            ChildOf(parent),
        ))
        .id()
}
fn field_columns(commands: &mut Commands, parent: Entity, gap: f32) -> (Entity, Entity) {
    let columns = commands
        .spawn((
            Node {
                column_gap: px(20),
                ..default()
            },
            ChildOf(parent),
        ))
        .id();
    (
        column(commands, columns, 385., gap),
        column(commands, columns, 385., gap),
    )
}

/// Step through ordered presets, including values entered directly in settings.
pub fn numeric_choice_step(choices: &[u64], current: u64, delta: i32) -> u64 {
    if delta == 0 {
        return current;
    }
    let insertion = choices.partition_point(|&v| v < current);
    let index = insertion as i64 - i64::from(choices.get(insertion) != Some(&current) && delta > 0);
    choices[(index + i64::from(delta)).rem_euclid(choices.len() as i64) as usize]
}

/// One step of an Auto-or-decimal setting: Auto leaves for `initial`, and
/// stepping below the minimum returns to Auto.
pub fn auto_decimal_step(
    (min, max, step, initial): (f64, f64, f64, f64),
    current: &Value,
    delta: i32,
) -> Value {
    match current.as_f64() {
        None => json!(initial),
        Some(value) => {
            let next = value + f64::from(delta) * step;
            if next < min - step / 2. {
                json!("auto")
            } else {
                json!((next.min(max) * 100.).round() / 100.)
            }
        }
    }
}

/// The step that toggles an Auto-or-decimal setting between Auto and its
/// `initial` value, as clicking it does; arrows still move by one step.
pub fn auto_decimal_toggle(step: f64, current: &Value) -> i32 {
    current
        .as_f64()
        .map_or(1, |value| -((value / step).round() as i32) - 1)
}

pub fn value_label(field: Field, value: &Value) -> String {
    if matches!(
        field.pointer,
        "/game/lighting/cycle_minutes" | "/game/weather/cycle_minutes"
    ) {
        return match value.as_u64().unwrap() {
            0 if field.pointer == "/game/weather/cycle_minutes" => "Auto".into(),
            0 => "Off".into(),
            1 => "1 minute".into(),
            minutes => format!("{minutes} minutes"),
        };
    }
    if field.pointer == "/game/rally/start_interval" {
        let seconds = value.as_f64().unwrap();
        return format!(
            "{seconds:.0} s{}",
            if seconds == 3. { " (default)" } else { "" }
        );
    }
    if field.pointer == "/game/extended_grid_wave_time" {
        return match value.as_f64() {
            Some(seconds) => format!("{seconds:.1} s"),
            None => "Auto".into(),
        };
    }
    if field.pointer == "/data/custom_path" && value.is_null() {
        return "Not set".into();
    }
    match field.kind {
        Kind::Integer(..) if field.pointer == "/graphics/render_fps" && value == 0 => {
            "Unlimited".into()
        }
        Kind::Integer(..) if field.pointer == "/game/lighting/start_time" => {
            serde_json::from_value::<reverserally_engine::lighting::StartTimeChoice>(value.clone())
                .unwrap()
                .label()
        }
        Kind::OptionalInteger(..) if value.is_null() => "Use profiles".into(),
        Kind::Palette | Kind::SoundPack => format!(
            "{} v",
            value
                .as_str()
                .and_then(|p| if matches!(field.kind, Kind::SoundPack) {
                    std::path::Path::new(p).file_name()
                } else {
                    std::path::Path::new(p).file_stem()
                })
                .map_or_else(|| "Default".into(), |s| s.to_string_lossy().into_owned())
        ),
        Kind::NumericChoice(_) if field.pointer == "/game/ai_skill_randomisation" => {
            match value.as_u64().unwrap() {
                // Pace levels in Dynamic mode, skill points in Fixed: see help.
                0 => "None".into(),
                5 => "Low".into(),
                10 => "Medium".into(),
                20 => "High".into(),
                value => format!("Custom {value}"),
            }
        }
        Kind::NumericChoice(_)
            if matches!(
                field.pointer,
                "/effects/hud_scale" | "/effects/car_hud_scale"
            ) =>
        {
            format!("{value}%")
        }
        Kind::NumericChoice(_) if field.pointer == "/effects/hud_car_limit" => {
            if value == 0 {
                "All".into()
            } else {
                value.to_string()
            }
        }
        Kind::NumericChoice(_) if field.pointer == "/graphics/scene_resolution" => {
            match value.as_u64().unwrap() {
                0 => "Native".into(),
                lines => format!("{lines}p"),
            }
        }
        Kind::NumericChoice(_) if field.pointer == "/graphics/shadow_map_size" => {
            format!("{value} x {value}")
        }
        Kind::NumericChoice(_) => {
            if value == 1 {
                "Off".into()
            } else {
                format!("{value}x")
            }
        }
        Kind::Boolean if field.pointer.starts_with("/ghosts/") => {
            let color = match field.pointer {
                "/ghosts/qualifying_best" => "purple",
                "/ghosts/track_record" => "red",
                "/ghosts/personal_session_best" => "green",
                "/ghosts/personal_best" => "cyan",
                "/ghosts/car_best" => "orange",
                "/ghosts/personal_car_best" => "white",
                _ => unreachable!(),
            };
            format!("{} ({color})", if value == true { "On" } else { "Off" })
        }
        Kind::Choice(_) if field.pointer == "/game/qualifying/start" => {
            serde_json::from_value::<reverserally_engine::settings::QualifyingStart>(value.clone())
                .expect("validated qualifying start")
                .label()
                .into()
        }
        Kind::Boolean => if value == true { "On" } else { "Off" }.into(),
        Kind::Keybind => {
            let keys = value
                .as_array()
                .unwrap()
                .iter()
                .filter_map(Value::as_str)
                .collect::<Vec<_>>();
            if keys.is_empty() {
                "Unbound".into()
            } else {
                keys.iter()
                    .map(|k| reverserally_core::input::Keybinds::binding_label(k))
                    .collect::<Vec<_>>()
                    .join("\n")
            }
        }
        Kind::Resolution => format!("{} x {}", value[0], value[1]),
        Kind::Path => value.as_str().filter(|s| !s.is_empty()).map_or_else(
            || "Automatic".into(),
            |s| {
                let tail: String = s
                    .chars()
                    .rev()
                    .take(24)
                    .collect::<String>()
                    .chars()
                    .rev()
                    .collect();
                if tail.len() < s.len() {
                    format!("...{tail}")
                } else {
                    tail
                }
            },
        ),
        Kind::Integer(..) if field.pointer.starts_with("/game/weather/") => {
            format!("{value}%")
        }
        Kind::Decimal(..) => format!("{:.2}", value.as_f64().unwrap()),
        Kind::Choice(_) if field.pointer == "/graphics/windows_backend" => match value.as_str() {
            Some("auto") => "Auto",
            Some("vulkan") => "Vulkan",
            _ => "DirectX 12",
        }
        .into(),
        Kind::Choice(_) if field.pointer == "/window/mode" => match value.as_str() {
            Some("windowed_fullscreen") => "Borderless",
            Some("fullscreen") => "Fullscreen",
            _ => "Windowed",
        }
        .into(),
        Kind::Choice(_) if field.pointer == "/game/driver_form" => {
            serde_json::from_value::<reverserally_engine::settings::DriverForm>(value.clone())
                .expect("validated driver form")
                .label()
                .into()
        }
        Kind::Choice(_) if field.pointer == "/game/starting_order" => match value.as_str() {
            Some("points_reversed") => "Points, reversed",
            Some("random") => "Random",
            _ => "Points",
        }
        .into(),
        Kind::Choice(_) if field.pointer == "/game/missed_checkpoints" => serde_json::from_value::<
            reverserally_engine::settings::MissedCheckpoints,
        >(value.clone())
        .expect("validated missed checkpoints")
        .label()
        .into(),
        Kind::Choice(_) if field.pointer == "/game/qualifying/contact_penalty" => {
            serde_json::from_value::<reverserally_engine::physics::scenery_penalty::SceneryPenalty>(
                value.clone(),
            )
            .expect("validated collision penalty")
            .label()
            .into()
        }
        Kind::Choice(_) if field.pointer == "/graphics/show_fps" => match value.as_str() {
            Some("number") => "Number",
            Some("graph") => "Graph",
            _ => "Off",
        }
        .into(),
        Kind::Choice(_)
            if matches!(
                field.pointer,
                "/graphics/shadow_mode" | "/graphics/car_shadow_mode"
            ) =>
        {
            match value.as_str() {
                Some("off") => "Off",
                Some("simple") => "Simple",
                _ => "Full",
            }
            .into()
        }
        Kind::Choice(_) if field.pointer == "/game/force_object_style" => match value.as_str() {
            Some("gr1") => "GR1",
            Some("gr2") => "GR2",
            _ => "Default",
        }
        .into(),
        Kind::Choice(_) if field.pointer == "/graphics/default_wheel_style" => match value.as_str()
        {
            Some("sphere") => "Sphere",
            Some("cylinder") => "Cylinder",
            _ => "Off",
        }
        .into(),
        Kind::Choice(_) if field.pointer == "/graphics/terrain_filter" => match value.as_str() {
            Some("classic") => "Classic",
            Some("textured") => "Textured",
            Some("nearest") => "Nearest",
            _ => "Smooth",
        }
        .into(),
        Kind::Choice(_) if field.pointer == "/graphics/car_shading" => match value.as_str() {
            Some("simple") => "Simple",
            Some("smooth") => "Smooth",
            _ => "Classic",
        }
        .into(),
        Kind::Choice(_) if field.pointer == "/graphics/foliage" => match value.as_str() {
            Some("simple") => "Simple",
            _ => "Classic",
        }
        .into(),
        Kind::Choice(_) if field.pointer == "/game/gr2_ai_planning" => match value.as_str() {
            Some("economy") => "Economy",
            _ => "Full",
        }
        .into(),
        Kind::Choice(_) if field.pointer == "/effects/smoke_dust_style" => match value.as_str() {
            Some("classic") => "Classic",
            _ => "Modern",
        }
        .into(),
        Kind::Choice(_) if field.pointer == "/effects/skill_estimate" => match value.as_str() {
            Some("off") => "Off",
            Some("always") => "Always",
            _ => "Pre/post race",
        }
        .into(),
        Kind::Choice(_) if field.pointer == "/effects/hud_player_rows" => match value.as_str() {
            Some("bottom") => "Bottom",
            Some("bottom_left") => "Bottom left",
            Some("bottom_right") => "Bottom right",
            Some("off") => "Off",
            _ => "Leaderboard",
        }
        .into(),
        Kind::Choice(_) if field.pointer == "/effects/hud_style" => match value.as_str() {
            Some("classic") => "Classic",
            Some("modern") => "Modern",
            _ => "Automatic",
        }
        .into(),
        Kind::Choice(_) if field.pointer == "/graphics/antialiasing" => match value.as_str() {
            Some("fxaa") => "FXAA",
            Some("msaa2") => "2x MSAA",
            Some("msaa4") => "4x MSAA",
            Some("msaa8") => "8x MSAA",
            _ => "Off",
        }
        .into(),
        Kind::Choice(_) if field.pointer == "/data/mode" => match value.as_str() {
            Some("global") => "Global",
            Some("custom") => "Custom",
            _ => "Local",
        }
        .into(),
        Kind::Choice(_) if field.pointer == "/game/weather/preset" => {
            serde_json::from_value::<reverserally_engine::weather::StartingWeather>(value.clone())
                .unwrap()
                .label()
                .into()
        }
        Kind::Choice(_) if field.pointer.starts_with("/game/weather/") => match value.as_str() {
            Some("fixed") => "Fixed",
            Some("scenario") => "Scenario",
            Some("random") => "Random",
            Some("passing_rain") => "Passing rain",
            Some("clearing") => "Clearing",
            Some("rain") => "Rain",
            Some("showers") => "Showers",
            Some("cloudy") => "Cloudy",
            Some("clear") => "Clear",
            Some("partly_cloudy") => "Partly cloudy",
            Some("overcast") => "Overcast",
            Some("foggy") => "Foggy",
            Some("none") => "None",
            Some("light") => "Light",
            Some("moderate") => "Moderate",
            Some("heavy") => "Heavy",
            Some("low") => "Low",
            Some("medium") => "Medium",
            Some("high") => "High",
            _ => unreachable!("validated weather choice"),
        }
        .into(),
        Kind::Choice(_) => choice_label(value.as_str().expect("validated choice setting")),
        _ if field.pointer.starts_with("/consumables/") => {
            if value.as_i64().is_some_and(|v| v < 0) {
                "Disabled".into()
            } else if value == 0 {
                "Off".into()
            } else if field.pointer == "/consumables/fuel_mass" {
                format!("{value} kg")
            } else {
                format!("{value}%")
            }
        }
        _ => value.to_string(),
    }
}
/// A stored choice as menus show it: `bottom_left` reads "Bottom left".
pub fn choice_label(value: &str) -> String {
    let mut chars = value.chars();
    chars.next().map_or_else(String::new, |first| {
        first
            .to_uppercase()
            .chain(chars)
            .collect::<String>()
            .replace('_', " ")
    })
}
#[derive(PartialEq, Eq)]
struct PaintState {
    open: bool,
    tab: usize,
    keybind_page: usize,
    keybind_profile: usize,
    in_session: bool,
    driving_revision: Option<u64>,
    rows: Vec<usize>,
    keybinds: Option<reverserally_engine::keybinds::Keybinds>,
}

fn paint(
    mut commands: Commands,
    mut editor: ResMut<Editor>,
    menu: Option<Res<crate::menu::Menu>>,
    old: Query<Entity, With<Page>>,
    sim: Option<NonSend<reverserally_core::simulation::Simulation>>,
    mut previous: Local<Option<PaintState>>,
) {
    let visible: Vec<_> = if editor.open && !editor.android_app() {
        editor.visible_rows().into_iter().collect()
    } else {
        Vec::new()
    };
    let keybinds = editor.open && TABS[editor.tab].0 == "Keybinds";
    let driving = editor.keybind_focus == KeybindFocus::Driving;
    let state = PaintState {
        open: editor.open,
        tab: editor.tab,
        keybind_page: editor.keybind_page,
        keybind_profile: editor.keybind_profile,
        in_session: sim.is_some(),
        driving_revision: (keybinds && driving).then_some(editor.revision),
        rows: visible,
        keybinds: (keybinds && !driving).then(|| editor.draft.keybinds.clone()),
    };
    if previous.as_ref() == Some(&state) {
        return;
    }
    let visible = &previous.insert(state).rows;
    if let Some(&first) = visible.first()
        && !visible.contains(&editor.row)
    {
        editor.row = first;
    }
    for entity in &old {
        commands.entity(entity).despawn();
    }
    if !editor.open || editor.android_app() {
        return;
    }
    let outer = commands
        .spawn((
            Page,
            GlobalZIndex(100),
            Node {
                position_type: PositionType::Absolute,
                width: percent(100),
                height: percent(100),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            BackgroundColor(PAPER),
        ))
        .id();
    let panel = commands
        .spawn((
            Node {
                width: px(1040),
                // The menu fits 1100 x 800; Display needs all of it.
                height: px(800),
                padding: UiRect::all(px(24)),
                flex_direction: FlexDirection::Column,
                row_gap: px(10),
                ..default()
            },
            ChildOf(outer),
        ))
        .id();
    label(&mut commands, panel, "Settings", 28., RED);
    let body = commands
        .spawn((
            Node {
                column_gap: px(22),
                flex_grow: 1.,
                flex_basis: px(0),
                min_height: px(0),
                flex_shrink: 1.,
                ..default()
            },
            ChildOf(panel),
        ))
        .id();
    let categories = column(&mut commands, body, 180., 8.);
    for (i, (name, _)) in TABS.iter().enumerate() {
        button(
            &mut commands,
            categories,
            *name,
            180.,
            Action::Tab(i),
            editor.tab == i,
        );
    }
    if TABS[editor.tab].0 == "Keybinds" {
        keybinds::paint(
            &mut commands,
            panel,
            body,
            &editor,
            menu.as_deref(),
            sim.as_deref(),
        );
        return;
    }
    let files_page = TABS[editor.tab].0 == "Files";
    // Page rows leave room for help, errors and the footer.
    let content = column(
        &mut commands,
        body,
        790.,
        match TABS[editor.tab].0 {
            "Visual" | "Display" | "Effects" => 2.,
            "Files" => 12.,
            _ => 4.,
        },
    );
    label(&mut commands, content, TABS[editor.tab].0, 20., RED);
    let points_page = TABS[editor.tab].0 == "Points";
    let compact = matches!(TABS[editor.tab].0, "Visual" | "Display" | "Effects");
    let two_columns = points_page || compact;
    let position_count = editor.draft.points.positions.len();
    let split = if points_page {
        position_count.div_ceil(2)
    } else {
        // Visual starts its second column at the car looks, Display at the
        // leaderboard heading.
        visible
            .iter()
            .position(|&i| {
                matches!(
                    editor.fields()[i].pointer,
                    "/graphics/car_shading" | "/effects/hud_corner"
                )
            })
            .unwrap_or_else(|| visible.len().div_ceil(2))
    };
    if points_page {
        label(&mut commands, content, "Position points", 18., BLUE);
    }
    let (first, second) = if two_columns {
        field_columns(&mut commands, content, 6.)
    } else {
        (content, content)
    };
    let bonus_columns = if points_page {
        let heading = label(&mut commands, content, "Bonus points", 18., BLUE);
        commands.entity(heading).insert(Node {
            margin: UiRect::top(px(8)),
            flex_shrink: 0.,
            ..default()
        });
        Some(field_columns(&mut commands, content, 6.))
    } else {
        None
    };
    for (position, &i) in visible.iter().enumerate() {
        let field = &editor.fields()[i];
        let row_parent = if let Some((left, right)) = bonus_columns.filter(|_| i >= position_count)
        {
            if (i - position_count).is_multiple_of(2) {
                left
            } else {
                right
            }
        } else if two_columns && position >= split {
            second
        } else {
            first
        };
        if field.pointer == "/effects/hud_corner" {
            label(&mut commands, row_parent, "Modern leaderboard", 18., BLUE);
        }
        let row = commands
            .spawn((
                Node {
                    column_gap: px(if compact { 4 } else { 10 }),
                    margin: UiRect::top(px(if field.pointer == "/replay/auto_save" {
                        16
                    } else {
                        0
                    })),
                    height: px(28),
                    flex_shrink: 0.,
                    align_items: AlignItems::Center,
                    ..default()
                },
                ChildOf(row_parent),
            ))
            .id();
        button(
            &mut commands,
            row,
            field.name,
            if matches!(TABS[editor.tab].0, "Camera" | "Ghosts") {
                350.
            } else if compact {
                192.
            } else if points_page {
                150.
            } else {
                265.
            },
            Action::Row(i),
            editor.row == i,
        );
        tooltips::region(&mut commands, row, i);
        if matches!(field.kind, Kind::Palette | Kind::SoundPack) {
            commands.entity(row).insert(AssetAnchor);
        }
        let stepper = match field.kind {
            Kind::Path | Kind::Palette | Kind::SoundPack | Kind::Keybind => false,
            Kind::Boolean => !files_page,
            _ => true,
        };
        if stepper {
            button(
                &mut commands,
                row,
                "-",
                if compact { 24. } else { 36. },
                Action::Adjust(i, -1),
                false,
            );
        }
        if field.slider_range().is_some() {
            let slider = commands
                .spawn((
                    Button,
                    Slider(i),
                    RelativeCursorPosition::default(),
                    Node {
                        width: px(if compact {
                            132
                        } else if points_page {
                            130
                        } else {
                            210
                        }),
                        height: px(28),
                        border: UiRect::all(px(2)),
                        align_items: AlignItems::Center,
                        overflow: Overflow::clip(),
                        ..default()
                    },
                    BorderColor::all(Color::NONE),
                    BackgroundColor(PAPER),
                    ChildOf(row),
                ))
                .id();
            commands.spawn((
                SliderFill(i),
                Node {
                    position_type: PositionType::Absolute,
                    left: px(0),
                    top: px(0),
                    height: percent(100),
                    ..default()
                },
                BackgroundColor(BAR),
                ChildOf(slider),
            ));
            let value = label(
                &mut commands,
                slider,
                value_label(*field, &editor.value(*field)),
                18.,
                INK,
            );
            commands.entity(value).insert((
                Binding::Value(i),
                Node {
                    position_type: PositionType::Absolute,
                    right: px(8),
                    ..default()
                },
            ));
        } else {
            button(
                &mut commands,
                row,
                value_label(*field, &editor.value(*field)),
                if files_page && !stepper {
                    // Align paths and toggles with the Data path selector.
                    302.
                } else if compact {
                    132.
                } else {
                    210.
                },
                Action::Edit(i),
                false,
            );
        }
        if stepper {
            button(
                &mut commands,
                row,
                "+",
                if compact { 24. } else { 36. },
                Action::Adjust(i, 1),
                false,
            );
        }
        if field.pointer == DATA_MODE.pointer || matches!(field.kind, Kind::Path) {
            let active = field.pointer == DATA_MODE.pointer
                && editor.draft.data.mode == paths::DataMode::Custom;
            button(
                &mut commands,
                row,
                if active {
                    "Open active folder"
                } else {
                    "Open folder"
                },
                if active { 192. } else { 126. },
                Action::OpenFolder(i),
                false,
            );
        }
    }

    let status = label(&mut commands, panel, &editor.status, 14., INK);
    commands.entity(status).insert(Binding::Status);
    let footer = commands
        .spawn((
            Node {
                justify_content: JustifyContent::Start,
                align_items: AlignItems::Center,
                column_gap: px(14),
                ..default()
            },
            ChildOf(panel),
        ))
        .id();
    button(&mut commands, footer, "Back", 155., Action::Close, false);
    if TABS[editor.tab].0 == "Effects" {
        effects::buttons(&mut commands, footer, &editor);
    }
    if TABS[editor.tab].0 == "Graphics" {
        let tab = TABS
            .iter()
            .position(|(name, _)| *name == "Effects")
            .unwrap();
        button(
            &mut commands,
            footer,
            "Effects",
            145.,
            Action::Tab(tab),
            false,
        );
    }
    if TABS[editor.tab].0 == "Graphics" && sim.is_none() {
        button(
            &mut commands,
            footer,
            "Benchmark 6 AI",
            210.,
            Action::Benchmark(6),
            false,
        );
        button(
            &mut commands,
            footer,
            "Benchmark 24 AI",
            220.,
            Action::Benchmark(24),
            false,
        );
    }
}
fn paint_asset_dropdown(
    mut commands: Commands,
    editor: Res<Editor>,
    anchors: Query<Entity, With<AssetAnchor>>,
    old: Query<Entity, With<AssetDropdown>>,
    mut previous: Local<Option<(bool, usize, u64)>>,
) {
    let state = (
        editor.open && editor.asset_picker_open,
        editor.tab,
        editor.revision,
    );
    if *previous == Some(state) {
        return;
    }
    *previous = Some(state);
    for entity in &old {
        commands.entity(entity).despawn();
    }
    if !state.0 {
        return;
    }
    let Some(anchor) = anchors.iter().next() else {
        return;
    };
    let dropdown = commands
        .spawn((
            AssetDropdown,
            GlobalZIndex(102),
            Node {
                position_type: PositionType::Absolute,
                left: px(0),
                top: px(28),
                width: px(620),
                padding: UiRect::all(px(8)),
                row_gap: px(3),
                flex_direction: FlexDirection::Column,
                border: UiRect::all(px(2)),
                ..default()
            },
            BorderColor::all(BLUE),
            BackgroundColor(PAPER),
            ChildOf(anchor),
        ))
        .id();
    let start = editor.asset_cursor / 10 * 10;
    let total = editor.asset_choices.len() + 1;
    for i in start..(start + 10).min(total) {
        let name = if i == 0 {
            "Default (automatic)"
        } else {
            &editor.asset_choices[i - 1].name
        };
        button(
            &mut commands,
            dropdown,
            name,
            600.,
            Action::AssetSelect(i),
            i == editor.asset_cursor,
        );
    }
    if total > 10 {
        let footer = commands
            .spawn((
                Node {
                    column_gap: px(8),
                    ..default()
                },
                ChildOf(dropdown),
            ))
            .id();
        button(
            &mut commands,
            footer,
            "Previous",
            130.,
            Action::AssetPage(-1),
            false,
        );
        label(
            &mut commands,
            footer,
            format!("{}-{} of {total}", start + 1, (start + 10).min(total)),
            16.,
            INK,
        );
        button(
            &mut commands,
            footer,
            "Next",
            130.,
            Action::AssetPage(1),
            false,
        );
    }
}
fn paint_modal(
    mut commands: Commands,
    editor: Res<Editor>,
    old: Query<Entity, With<Modal>>,
    mut previous: Local<Option<Option<ModalState>>>,
) {
    let state = if !editor.open {
        None
    } else if let Some(yes) = editor.confirm_keybind_defaults {
        Some(ModalState::KeybindDefaults(editor.keybind_profile, yes))
    } else {
        editor
            .edit
            .as_ref()
            .map(|edit| ModalState::Edit(edit.field.pointer, edit.capture_state))
    };
    if *previous == Some(state) {
        return;
    }
    *previous = Some(state);
    for entity in &old {
        commands.entity(entity).despawn();
    }
    if !editor.open || editor.android_app() {
        return;
    }
    if state.is_some() {
        let overlay = commands
            .spawn((
                Modal,
                GlobalZIndex(101),
                Node {
                    position_type: PositionType::Absolute,
                    width: percent(100),
                    height: percent(100),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    ..default()
                },
                BackgroundColor(Color::srgba(0., 0.03, 0.05, 0.8)),
            ))
            .id();
        let modal = commands
            .spawn((
                Node {
                    width: px(820),
                    padding: UiRect::all(px(28)),
                    flex_direction: FlexDirection::Column,
                    row_gap: px(12),
                    ..default()
                },
                BackgroundColor(PAPER),
                ChildOf(overlay),
            ))
            .id();
        if let Some(yes) = editor.confirm_keybind_defaults {
            label(&mut commands, modal, "Restore default bindings?", 26., BLUE);
            label(
                &mut commands,
                modal,
                format!(
                    "Reset all {} actions to their defaults?",
                    editor.binding_device_label()
                ),
                17.,
                INK,
            );
            label(
                &mut commands,
                modal,
                "Other devices and driver profiles stay unchanged.",
                17.,
                INK,
            );
            let choices = commands
                .spawn((
                    Node {
                        column_gap: px(14),
                        justify_content: JustifyContent::End,
                        ..default()
                    },
                    ChildOf(modal),
                ))
                .id();
            button(
                &mut commands,
                choices,
                "No",
                120.,
                Action::ConfirmKeybindDefaults(false),
                !yes,
            );
            button(
                &mut commands,
                choices,
                "Yes",
                120.,
                Action::ConfirmKeybindDefaults(true),
                yes,
            );
            return;
        }
        let Some(edit) = &editor.edit else {
            return;
        };
        let keybind = matches!(edit.field.kind, Kind::Keybind);
        let controller = keybind && editor.keybind_profile > 0;
        label(&mut commands, modal, edit.field.name, 26., BLUE);
        if keybind {
            let contexts = label(&mut commands, modal, "", 15., MUTED);
            commands.entity(contexts).insert(Binding::Contexts);
        } else {
            label(&mut commands, modal, edit.field.help, 17., INK);
        }
        let field = commands
            .spawn((
                Node {
                    min_height: px(48),
                    padding: UiRect::axes(px(12), px(8)),
                    margin: UiRect::top(px(6)),
                    border: UiRect::all(px(2)),
                    align_items: AlignItems::Center,
                    flex_wrap: FlexWrap::Wrap,
                    ..default()
                },
                BackgroundColor(FIELD),
                BorderColor::all(BLUE),
                ChildOf(modal),
            ))
            .id();
        let (text, color, selection) = edit_value(edit);
        let value = label(&mut commands, field, text, 20., color);
        commands.entity(value).insert((
            Binding::EditText,
            EditValue,
            BackgroundColor(selection),
            TextLayout::linebreak(LineBreak::AnyCharacter),
            Node {
                max_width: percent(100),
                ..default()
            },
        ));
        if !(controller && edit.capture_state == CaptureState::Menu) {
            label(&mut commands, field, "_", 20., BLUE);
        }
        label(
            &mut commands,
            modal,
            edit_hint(edit, controller),
            16.,
            if controller { BLUE } else { INK },
        );
        for (binding, size) in [(Binding::Warning, 15.), (Binding::Status, 14.)] {
            let message = label(&mut commands, modal, "", size, RED);
            commands.entity(message).insert(binding);
        }
        let actions = commands
            .spawn((
                Node {
                    column_gap: px(14),
                    margin: UiRect::top(px(8)),
                    ..default()
                },
                ChildOf(modal),
            ))
            .id();
        if controller {
            button(
                &mut commands,
                actions,
                "Capture",
                120.,
                Action::Capture,
                false,
            );
        }
        if keybind {
            button(
                &mut commands,
                actions,
                "Add alternate",
                200.,
                Action::Alternate,
                false,
            );
        }
        if matches!(edit.field.kind, Kind::Path) {
            button(
                &mut commands,
                actions,
                "Browse",
                110.,
                Action::Browse,
                false,
            );
            button(&mut commands, actions, "Paste", 110., Action::Paste, false);
        }
        button(&mut commands, actions, "Clear", 110., Action::Clear, false);
        commands.spawn((
            Node {
                flex_grow: 1.,
                ..default()
            },
            ChildOf(actions),
        ));
        button(
            &mut commands,
            actions,
            "Cancel",
            110.,
            Action::Cancel,
            false,
        );
        button(&mut commands, actions, "Apply", 110., Action::Apply, false);
    }
}

fn refresh(
    editor: Res<Editor>,
    menu: Option<Res<crate::menu::Menu>>,
    mut labels: Query<(&Binding, &mut Text, &mut Node), Without<SliderFill>>,
    mut edit_values: Query<(&mut TextColor, &mut BackgroundColor), With<EditValue>>,
    mut fills: Query<(&SliderFill, &mut Node)>,
    mut selections: Query<(Option<&Action>, Option<&Slider>, &mut BorderColor)>,
    mut previous: Local<Option<(bool, usize, u64)>>,
) {
    let state = (editor.open, editor.tab, editor.revision);
    if *previous == Some(state) {
        return;
    }
    *previous = Some(state);
    if !editor.open {
        return;
    }
    let info = (TABS[editor.tab].0 == "Keybinds" && editor.keybind_focus == KeybindFocus::Shortcut)
        .then(|| editor.binding_info(menu.as_deref()))
        .flatten();
    for (binding, mut text, mut node) in &mut labels {
        let value = match *binding {
            Binding::Value(row) => {
                let field = editor.fields()[row];
                value_label(field, &editor.value(field))
            }
            Binding::Status => editor.status.clone(),
            Binding::Contexts => info
                .as_ref()
                .map_or_else(String::new, |(contexts, _)| format!("Used in {contexts}")),
            Binding::Warning => info
                .as_ref()
                .map_or_else(String::new, |(_, warning)| warning.clone()),
            Binding::EditText => {
                let Some(edit) = &editor.edit else { continue };
                edit_value(edit).0
            }
        };
        // Empty messages take no room, so dialogs keep their buttons close.
        if matches!(binding, Binding::Status | Binding::Warning) {
            let display = if value.is_empty() {
                Display::None
            } else {
                Display::Flex
            };
            if node.display != display {
                node.display = display;
            }
        }
        if text.0 != value {
            text.0 = value;
        }
    }
    if let Some(edit) = &editor.edit {
        let (_, color, selection) = edit_value(edit);
        for (mut text, mut background) in &mut edit_values {
            text.set_if_neq(TextColor(color));
            background.set_if_neq(BackgroundColor(selection));
        }
    }
    for (fill, mut node) in &mut fills {
        let field = editor.fields()[fill.0];
        let (min, max, _) = field.slider_range().unwrap();
        let fraction = ((editor.value(field).as_f64().unwrap() - min) / (max - min)).clamp(0., 1.);
        let width = percent((fraction * 100.) as f32);
        if node.width != width {
            node.width = width;
        }
    }
    if editor.android_app() {
        return;
    }
    for (action, slider, mut border) in &mut selections {
        let selected = match action {
            Some(Action::Preset(preset)) => editor.draft.graphics.looks == preset.looks(),
            Some(Action::Row(row)) => *row == editor.row,
            Some(Action::ConfirmKeybindDefaults(yes)) => {
                editor.confirm_keybind_defaults == Some(*yes)
            }
            _ => {
                let Some(slider) = slider else { continue };
                slider.0 == editor.row
            }
        };
        border.set_if_neq(BorderColor::all(if selected { BLUE } else { Color::NONE }));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::Parser;
    use std::fs;
    struct Fixture(PathBuf);
    impl Fixture {
        fn new() -> Self {
            // Unique across processes: Windows reuses process ids, and an
            // aborted run can leave its folder behind.
            let dir = std::env::temp_dir().join(format!(
                "options-editor-{}",
                reverserally_engine::profiles::new_id()
            ));
            fs::create_dir(&dir).unwrap();
            settings::load(&dir.join("settings.json"), true).unwrap();
            Self(dir)
        }
        fn editor(&self) -> Editor {
            let mut args =
                Args::try_parse_from(["game", "--render-fps", "165", "--sound-volume", "32"])
                    .unwrap();
            args.settings_file = Some(self.0.join("settings.json"));
            args.data_location_file = Some(self.0.join("data-location.json"));
            Editor::new(&args).unwrap()
        }
    }
    impl Drop for Fixture {
        fn drop(&mut self) {
            fs::remove_dir_all(&self.0).unwrap();
        }
    }
    use super::qa_select as select;

    #[test]
    fn restore_bindings_requires_confirmation_blocks_background_and_resets_only_selected_device() {
        let fixture = Fixture::new();
        let mut editor = fixture.editor();
        editor.show();
        select(&mut editor, "/keybinds/hud");
        for (profile, binding) in [(0, "KeyT"), (1, "Pad1:North"), (2, "Pad2:North")] {
            editor.keybind_profile = profile;
            editor.commit(editor.field(), json!([binding])).unwrap();
        }
        editor.save_pending().unwrap();
        editor.keybind_profile = 0;
        let original = editor.draft.keybinds.clone();
        let page = editor.keybind_page;
        let bytes = fs::read(fixture.0.join("settings.json")).unwrap();
        let mut app = App::new();
        app.insert_resource(editor)
            .init_resource::<ButtonInput<Key>>()
            .add_message::<KeyboardInput>()
            .add_systems(Update, (keyboard, buttons, paint_modal).chain());
        app.world_mut().spawn(Window {
            focused: true,
            ..default()
        });
        let click = |app: &mut App, action| {
            let entity = app
                .world_mut()
                .spawn((action, Interaction::Pressed, BackgroundColor(PAPER)))
                .id();
            app.update();
            app.world_mut().despawn(entity);
        };
        click(&mut app, Action::KeybindDefaults);
        assert_eq!(
            app.world().resource::<Editor>().confirm_keybind_defaults,
            Some(false)
        );
        for action in [
            Action::KeybindProfile(1),
            Action::KeybindPage(1),
            Action::Close,
            Action::Edit(0),
        ] {
            click(&mut app, action);
        }
        let editor = app.world().resource::<Editor>();
        assert_eq!(editor.keybind_profile, 0);
        assert_eq!(editor.keybind_page, page);
        assert!(editor.open && editor.edit.is_none());
        assert_eq!(editor.draft.keybinds, original);
        click(&mut app, Action::ConfirmKeybindDefaults(false));
        assert!(
            app.world()
                .resource::<Editor>()
                .confirm_keybind_defaults
                .is_none()
        );
        assert_eq!(app.world().resource::<Editor>().draft.keybinds, original);
        click(&mut app, Action::KeybindDefaults);
        app.world_mut()
            .resource_mut::<ButtonInput<Key>>()
            .press(Key::Escape);
        app.update();
        assert!(
            app.world()
                .resource::<Editor>()
                .confirm_keybind_defaults
                .is_none()
        );
        assert_eq!(app.world().resource::<Editor>().draft.keybinds, original);
        // Enter chooses No by default; choosing Yes explicitly restores the keyboard.
        click(&mut app, Action::KeybindDefaults);
        app.world_mut()
            .resource_mut::<ButtonInput<Key>>()
            .press(Key::Enter);
        app.update();
        assert_eq!(app.world().resource::<Editor>().draft.keybinds, original);
        click(&mut app, Action::KeybindDefaults);
        app.world_mut()
            .resource_mut::<ButtonInput<Key>>()
            .press(Key::ArrowRight);
        app.update();
        assert_eq!(
            app.world().resource::<Editor>().confirm_keybind_defaults,
            Some(true)
        );
        app.world_mut()
            .resource_mut::<ButtonInput<Key>>()
            .press(Key::Enter);
        app.update();
        let editor = app.world().resource::<Editor>();
        assert_eq!(
            editor.draft.keybinds.0,
            reverserally_engine::keybinds::Keybinds::default().0
        );
        assert_eq!(editor.draft.keybinds.1, original.1);
        assert_eq!(editor.saved.keybinds, original);
        assert_eq!(fs::read(fixture.0.join("settings.json")).unwrap(), bytes);
        app.world_mut().resource_mut::<Editor>().keybind_profile = 1;
        click(&mut app, Action::KeybindDefaults);
        click(&mut app, Action::ConfirmKeybindDefaults(true));
        let mut editor = app.world_mut().resource_mut::<Editor>();
        assert_eq!(
            editor.draft.keybinds.controller(0),
            &reverserally_engine::keybinds::controller_defaults(0)
        );
        assert_eq!(editor.draft.keybinds.controller(1), original.controller(1));
        editor.save_pending().unwrap();
        assert_eq!(fixture.editor().saved.keybinds, editor.draft.keybinds);
    }

    #[test]
    fn keyboard_chord_capture_and_alternates_round_trip_as_complete_bindings() {
        use bevy::input::InputPlugin;
        let fixture = Fixture::new();
        let mut editor = fixture.editor();
        editor.show();
        select(&mut editor, "/keybinds/save_replay");
        editor.begin_edit();
        let mut app = App::new();
        app.add_plugins(InputPlugin)
            .insert_resource(editor)
            .add_systems(Update, keyboard);
        let window = app.world_mut().spawn(Window::default()).id();
        let send = |app: &mut App, code, key, state| {
            app.world_mut().write_message(KeyboardInput {
                key_code: code,
                logical_key: key,
                state,
                text: None,
                repeat: false,
                window,
            })
        };
        send(
            &mut app,
            KeyCode::ControlRight,
            Key::Control,
            ButtonState::Pressed,
        );
        app.update();
        send(
            &mut app,
            KeyCode::KeyS,
            Key::Character("s".into()),
            ButtonState::Pressed,
        );
        app.update();
        assert_eq!(
            app.world().resource::<Editor>().edit.as_ref().unwrap().text,
            "Ctrl+KeyS"
        );
        send(
            &mut app,
            KeyCode::KeyS,
            Key::Character("s".into()),
            ButtonState::Released,
        );
        send(
            &mut app,
            KeyCode::ControlRight,
            Key::Control,
            ButtonState::Released,
        );
        app.update();
        app.world_mut()
            .resource_mut::<Editor>()
            .edit
            .as_mut()
            .unwrap()
            .select_all = false;
        send(
            &mut app,
            KeyCode::ShiftLeft,
            Key::Shift,
            ButtonState::Pressed,
        );
        send(
            &mut app,
            KeyCode::KeyP,
            Key::Character("p".into()),
            ButtonState::Pressed,
        );
        app.update();
        send(
            &mut app,
            KeyCode::ShiftLeft,
            Key::Shift,
            ButtonState::Released,
        );
        send(
            &mut app,
            KeyCode::KeyP,
            Key::Character("p".into()),
            ButtonState::Released,
        );
        app.update();
        let mut editor = app.world_mut().resource_mut::<Editor>();
        editor.save_edit();
        assert_eq!(
            editor.draft.keybinds.0["save_replay"],
            ["Ctrl+KeyS", "Shift+KeyP"]
        );
        editor.save_pending().unwrap();
        select(&mut editor, "/keybinds/back");
        editor.begin_edit();
        send(&mut app, KeyCode::Enter, Key::Enter, ButtonState::Pressed);
        app.update();
        assert!(app.world().resource::<Editor>().edit.is_some());
        send(&mut app, KeyCode::Enter, Key::Enter, ButtonState::Released);
        app.update();
        let mut editor = app.world_mut().resource_mut::<Editor>();
        assert_eq!(editor.edit.as_ref().unwrap().text, "Enter");
        editor.save_edit();
        assert_eq!(editor.draft.keybinds.0["back"], ["Enter"]);
        editor.save_pending().unwrap();

        assert_eq!(
            fixture.editor().saved.keybinds.label("save_replay"),
            "Ctrl + S / Shift + P"
        );
    }
    #[test]
    fn controller_chord_capture_waits_for_release_and_preserves_press_order() {
        use bevy::input::gamepad::GamepadButton;
        use reverserally_core::input::{controller_app, controller_button};
        let fixture = Fixture::new();
        let mut editor = fixture.editor();
        editor.show();
        select(&mut editor, "/keybinds/back");
        editor.keybind_profile = 1;
        editor.begin_edit();
        let (mut app, pad) = controller_app();
        app.insert_resource(editor)
            .add_systems(Update, (keyboard, buttons).chain());
        app.world_mut().spawn(Window::default());
        let capture_button = app
            .world_mut()
            .spawn((Action::Capture, Interaction::None, BackgroundColor(INK)))
            .id();
        controller_button(&mut app, pad, GamepadButton::South, 1.);
        app.update();
        assert_eq!(
            app.world()
                .resource::<Editor>()
                .edit
                .as_ref()
                .unwrap()
                .capture_state,
            CaptureState::Menu
        );
        *app.world_mut()
            .get_mut::<Interaction>(capture_button)
            .unwrap() = Interaction::Pressed;
        app.update();
        *app.world_mut()
            .get_mut::<Interaction>(capture_button)
            .unwrap() = Interaction::None;
        app.update();
        assert_eq!(
            app.world()
                .resource::<Editor>()
                .edit
                .as_ref()
                .unwrap()
                .capture_state,
            CaptureState::WaitingNeutral
        );
        controller_button(&mut app, pad, GamepadButton::South, 0.);
        app.update();
        controller_button(&mut app, pad, GamepadButton::LeftTrigger, 1.);
        app.update();
        assert!(app.world().resource::<Editor>().edit.is_some());
        controller_button(&mut app, pad, GamepadButton::South, 1.);
        app.update();
        assert_eq!(
            app.world().resource::<Editor>().edit.as_ref().unwrap().text,
            "Pad1:LeftTrigger+Pad1:South"
        );
        controller_button(&mut app, pad, GamepadButton::South, 0.);
        controller_button(&mut app, pad, GamepadButton::LeftTrigger, 0.);
        app.update();
        let mut editor = app.world_mut().resource_mut::<Editor>();
        assert!(editor.edit.is_none());
        assert_eq!(
            editor.draft.keybinds.controller(0)["back"],
            ["Pad1:LeftTrigger+Pad1:South"]
        );
        editor.save_pending().unwrap();
        assert_eq!(
            fixture.editor().saved.keybinds.controller(0)["back"],
            ["Pad1:LeftTrigger+Pad1:South"]
        );
        editor.begin_edit();
        let alternate_button = app
            .world_mut()
            .spawn((
                Action::Alternate,
                Interaction::Pressed,
                BackgroundColor(INK),
            ))
            .id();
        app.update();
        *app.world_mut()
            .get_mut::<Interaction>(alternate_button)
            .unwrap() = Interaction::None;
        app.update();
        controller_button(&mut app, pad, GamepadButton::North, 1.);
        app.update();
        controller_button(&mut app, pad, GamepadButton::North, 0.);
        app.update();
        let mut editor = app.world_mut().resource_mut::<Editor>();
        assert!(editor.edit.is_none());
        editor.save_pending().unwrap();
        assert_eq!(
            fixture.editor().saved.keybinds.controller(0)["back"],
            ["Pad1:LeftTrigger+Pad1:South", "Pad1:North"]
        );
    }

    fn keybind_app(fixture: &Fixture, pointer: &str) -> App {
        let mut editor = fixture.editor();
        editor.show();
        select(&mut editor, pointer);
        let mut app = App::new();
        app.insert_resource(editor)
            .init_resource::<ButtonInput<Key>>()
            .init_resource::<ButtonInput<KeyCode>>()
            .add_message::<KeyboardInput>()
            .add_systems(
                Update,
                (
                    driving::poll,
                    keyboard,
                    buttons,
                    crate::menu::sync_options,
                    paint,
                    refresh,
                    keybinds::highlight,
                )
                    .chain(),
            );
        app.world_mut().spawn(Window {
            focused: true,
            ..default()
        });
        app
    }

    fn tap(app: &mut App, key: Key) {
        app.world_mut()
            .resource_mut::<ButtonInput<Key>>()
            .press(key);
        app.update();
    }

    fn add_driver_menu(
        app: &mut App,
        fixture: &Fixture,
        drivers: Vec<reverserally_engine::profiles::Driver>,
    ) {
        let mut menu = crate::menu::Menu::for_binding_test(drivers);
        menu.driver_settings = fixture.0.join("profiles");
        for driver in &mut menu.drivers {
            driver.car = fixture.0.join("test.car");
        }
        menu.save_drivers().unwrap();
        menu.modals.options_open = true;
        menu.roster.push(0);
        app.insert_resource(menu);
    }

    #[test]
    fn driving_saves_the_selected_profile_and_wraps_between_bindings() {
        use reverserally_engine::profiles;
        let fixture = Fixture::new();
        let mut app = keybind_app(&fixture, "/keybinds/select");
        let mut drivers = profiles::defaults().unwrap();
        let mut second = drivers[0].clone();
        second.id = "second".into();
        second.name = "Riley".into();
        second.short_name = "RLY".into();
        let index = drivers.len();
        drivers.push(second);
        add_driver_menu(&mut app, &fixture, drivers);
        tap(&mut app, Key::ArrowRight);
        tap(&mut app, Key::PageDown);
        tap(&mut app, Key::Space);
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::KeyW);
        app.update();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        while app.world().resource::<Editor>().driving.saving.is_some() {
            assert!(std::time::Instant::now() < deadline);
            std::thread::yield_now();
            app.update();
        }
        let menu = app.world().resource::<crate::menu::Menu>();
        let saved = profiles::read_one(&menu.driver_settings.join("second.json")).unwrap();
        assert_eq!(saved.bindings[0], "KeyW");
        assert_eq!(menu.drivers[index].bindings, saved.bindings);
        assert_eq!(menu.drivers[0].bindings[0], "ArrowUp");
        assert!(menu.modals.profile_editor.is_none());
        assert_eq!(menu.roster, [0]);
        tap(&mut app, Key::ArrowUp);
        assert_eq!(app.world().resource::<Editor>().driving.row, 5);
        tap(&mut app, Key::ArrowRight);
        let editor = app.world().resource::<Editor>();
        assert_eq!(editor.draft.stick_deadzone, 1);
        assert!(editor.pending.contains("/stick_deadzone"));
        assert_eq!(editor.keybind_focus, KeybindFocus::Driving);
        tap(&mut app, Key::ArrowUp);
        assert_eq!(app.world().resource::<Editor>().driving.row, 4);
        tap(&mut app, Key::Space);
        assert!(app.world().resource::<Editor>().driving.capturing);
        tap(&mut app, Key::Escape);
        tap(&mut app, Key::ArrowDown);
        tap(&mut app, Key::ArrowDown);
        assert_eq!(app.world().resource::<Editor>().driving.row, 0);
        assert_eq!(app.world().resource::<Editor>().driving.driver, 1);
    }

    #[test]
    fn controller_profiles_save_independently_and_keep_newer_device_edits() {
        let fixture = Fixture::new();
        let mut editor = fixture.editor();
        editor.show();
        select(&mut editor, "/keybinds/select");
        editor.keybind_profile = 2;
        editor.commit(editor.field(), json!(["Pad2:West"])).unwrap();
        assert_eq!(editor.draft.keybinds.0["select"], ["Space"]);
        assert_eq!(
            editor.draft.keybinds.controller(0)["select"],
            ["Pad1:South"]
        );
        assert_eq!(
            editor.saved.keybinds.controller(1)["select"],
            ["Pad2:South"]
        );
        assert!(editor.pending.contains(CONTROLLERS.pointer));
        editor.save_pending().unwrap();
        let mut reopened = fixture.editor();
        assert_eq!(
            reopened.saved.keybinds.controller(1)["select"],
            ["Pad2:West"]
        );
        reopened.keybind_profile = 1;
        select(&mut reopened, "/keybinds/back");
        assert!(
            reopened
                .commit(reopened.field(), json!(["Pad2:Start"]))
                .is_err()
        );
        reopened
            .commit(reopened.field(), json!(["Pad1:Start"]))
            .unwrap();
        // A save completion must retain newer edits for another controller.
        let snapshot = reopened.draft.clone();
        let saved = snapshot.settings.clone();
        reopened.keybind_profile = 2;
        reopened
            .commit(reopened.field(), json!(["Pad2:North"]))
            .unwrap();
        reopened
            .saved_update(
                SavedOptions {
                    settings: saved,
                    location_error: None,
                },
                snapshot,
            )
            .unwrap();
        assert_eq!(
            reopened.draft.keybinds.controller(1)["back"],
            ["Pad2:North"]
        );
        assert!(reopened.pending.contains(CONTROLLERS.pointer));
        reopened.save_pending().unwrap();
        assert_eq!(
            fixture.editor().saved.keybinds.controller(0)["back"],
            ["Pad1:Start"]
        );
        assert_eq!(
            fixture.editor().saved.keybinds.controller(1)["back"],
            ["Pad2:North"]
        );
    }
    #[test]
    fn palette_dropdown_discovers_nested_files_saves_and_rejects_bad_assets() {
        let fixture = Fixture::new();
        let assets = reverserally_core::test_fixture::Fixture::new();
        let local = fixture.0.join("assets/palettes");
        let external = fixture.0.join("external/palettes");
        fs::create_dir_all(local.join("RR")).unwrap();
        fs::create_dir_all(local.join("Nested")).unwrap();
        fs::create_dir_all(external.join("Nested")).unwrap();
        for path in [
            local.join("RR/ReverseRally.pal"),
            local.join("Nested/Blue.PAL"),
            external.join("Nested/Blue.PAL"),
            external.join("Night.pal"),
        ] {
            fs::copy(assets.0.join("test.pal"), path).unwrap();
        }
        // The nested selection uses Fake GR2's paired four-byte overstatement.
        let blue_path = local.join("Nested/Blue.PAL");
        let mut blue_bytes = fs::read(&blue_path).unwrap();
        blue_bytes[4..8].copy_from_slice(&1044u32.to_le_bytes());
        blue_bytes[16..20].copy_from_slice(&1032u32.to_le_bytes());
        fs::write(&blue_path, &blue_bytes).unwrap();
        fs::write(local.join("broken.pal"), b"broken").unwrap();
        fs::write(local.join("ignored.txt"), b"ignored").unwrap();
        let mut editor = fixture.editor();
        editor.effective.as_mut().unwrap().data_dir = Some(fixture.0.clone());
        editor.effective.as_mut().unwrap().asset_root = Some(fixture.0.join("external"));
        editor.effective.as_mut().unwrap().palette = Some(assets.0.join("test.pal"));
        editor.show();
        select(&mut editor, "/graphics/palette");
        editor.begin_edit();
        assert!(editor.asset_picker_open);
        assert_eq!(editor.asset_choices.len(), 5); // Local duplicate wins; explicit CLI file included.
        let blue = editor
            .asset_choices
            .iter()
            .position(|e| e.name == "Nested/Blue.PAL" || e.name == "Nested\\Blue.PAL")
            .unwrap();
        assert_eq!(
            editor.asset_choices[blue].path,
            local.join("Nested/Blue.PAL").canonicalize().unwrap()
        );
        editor.choose_asset(blue + 1);
        assert!(!editor.asset_picker_open);
        assert!(editor.saved.graphics.palette.is_none());
        editor.close();
        assert!(editor.draft.graphics.palette.is_none());
        editor.show();
        select(&mut editor, "/graphics/palette");
        editor.choose_asset(blue + 1);
        editor.save_pending().unwrap();
        assert_eq!(
            settings::read(&fixture.0.join("settings.json"))
                .unwrap()
                .graphics
                .palette,
            Some(local.join("Nested/Blue.PAL").canonicalize().unwrap())
        );
        assert_eq!(
            editor.effective.as_ref().unwrap().palette,
            editor.saved.graphics.palette
        );
        let bad = editor
            .asset_choices
            .iter()
            .position(|e| e.name == "broken.pal")
            .unwrap();
        editor.choose_asset(bad + 1);
        assert!(editor.status.contains("Cannot use palette"));
        assert!(editor.pending.is_empty());
        assert_eq!(fs::read(&blue_path).unwrap(), blue_bytes);
        fs::remove_file(local.join("Nested/Blue.PAL")).unwrap();
        // A distinct path is an edit even when canonical and lexical paths match.
        editor
            .set_value("/graphics/palette", json!(local.join("Nested/Missing.PAL")))
            .unwrap();
        editor.set_value("/sound/volume", json!(17)).unwrap();
        assert!(editor.save_pending().is_err());
        assert_eq!(
            settings::read(&fixture.0.join("settings.json"))
                .unwrap()
                .sound
                .volume,
            70
        );
        editor.choose_asset(0);
        editor.save_pending().unwrap();
        assert!(editor.saved.graphics.palette.is_none());
        assert_eq!(
            editor.effective.as_ref().unwrap().palette,
            Some(local.join("RR/ReverseRally.pal"))
        );
    }

    fn write_sound_pack(path: &std::path::Path, sample: i16) {
        fs::create_dir_all(path).unwrap();
        for name in reverserally_engine::assets::sounds::REQUIRED_NAMES {
            let mut writer = hound::WavWriter::create(
                path.join(format!("{name}.wav")),
                hound::WavSpec {
                    channels: 1,
                    sample_rate: 22050,
                    bits_per_sample: 16,
                    sample_format: hound::SampleFormat::Int,
                },
            )
            .unwrap();
            for _ in 0..32 {
                writer.write_sample(sample).unwrap();
            }
            writer.finalize().unwrap();
        }
    }

    #[test]
    fn graphics_and_terrain_choices_persist_and_reach_fresh_sessions() {
        let fixture = Fixture::new();
        let path = fixture.0.join("settings.json");
        let mut preferences = settings::read(&path).unwrap();
        preferences.graphics.antialiasing = settings::Antialiasing::Msaa4;
        settings::save(&path, &preferences).unwrap();
        let mut editor = fixture.editor();
        editor.show();
        let original = fs::read(fixture.0.join("settings.json")).unwrap();
        select(&mut editor, "/graphics/antialiasing");
        editor.adjust(-3); // 4x -> 2x -> FXAA -> Off.
        assert_eq!(
            value_label(editor.field(), &editor.value(editor.field())),
            "Off"
        );
        select(&mut editor, "/graphics/shadow_map_size");
        editor.adjust(-1);
        select(&mut editor, "/graphics/anisotropy");
        editor.adjust(2);
        select(&mut editor, "/graphics/skybox");
        assert_eq!(TABS[editor.tab].0, "Graphics");
        assert_eq!(
            value_label(editor.field(), &editor.value(editor.field())),
            "Classic"
        );
        editor.adjust(1);
        assert_eq!(
            value_label(editor.field(), &editor.value(editor.field())),
            "Enhanced"
        );
        assert_eq!(fs::read(fixture.0.join("settings.json")).unwrap(), original);
        editor.save_pending().unwrap();
        let saved = settings::read(&fixture.0.join("settings.json")).unwrap();
        assert_eq!(saved.graphics.skybox, settings::Skybox::Enhanced);
        assert_eq!(
            (
                saved.graphics.antialiasing,
                saved.graphics.shadow_map_size,
                saved.graphics.anisotropy,
                saved.graphics.shadow_mode
            ),
            (
                settings::Antialiasing::Off,
                1024,
                16,
                settings::ShadowMode::Full
            )
        );
        let effective = editor.effective.as_ref().unwrap();
        let graphics = effective.graphics_settings();
        assert_eq!(
            (
                graphics.antialiasing,
                graphics.shadow_map_size,
                graphics.anisotropy,
                graphics.shadow_mode
            ),
            (
                settings::Antialiasing::Off,
                1024,
                16,
                settings::ShadowMode::Full
            )
        );
        let mut fresh =
            Args::try_parse_from(["game", "--antialiasing", "msaa8", "--shadow-mode", "off"])
                .unwrap();
        fresh.inherit_preferences(effective);
        assert_eq!(fresh.graphics_settings().skybox, settings::Skybox::Enhanced);
        assert_eq!(
            fresh.graphics_settings().shadow_mode,
            settings::ShadowMode::Full
        );
        assert_eq!(
            fresh.graphics_settings().antialiasing,
            reverserally_engine::settings::Antialiasing::Off
        );
        select(&mut editor, "/graphics/antialiasing");
        editor.adjust(-1); // Off wraps to 8x.
        assert_eq!(
            editor.draft.graphics.antialiasing,
            reverserally_engine::settings::Antialiasing::Msaa8
        );
        editor.close();
        assert_eq!(
            editor.draft.graphics.antialiasing,
            reverserally_engine::settings::Antialiasing::Off
        );
        let before = saved.graphics.anisotropy;
        select(&mut editor, "/graphics/terrain_filter");
        assert_eq!(editor.field().name, "GR1 terrain");
        assert_eq!(
            value_label(editor.field(), &editor.value(editor.field())),
            "Classic"
        );
        assert_eq!(
            editor.draft.graphics.terrain_filter,
            settings::TerrainFilter::Classic
        );
        editor.save_pending().unwrap();
        assert_eq!(
            editor.saved.graphics.terrain_filter,
            settings::TerrainFilter::Classic
        );
        editor.adjust(1); // Classic -> Textured.
        assert_eq!(
            value_label(editor.field(), &editor.value(editor.field())),
            "Textured"
        );
        assert_eq!(
            editor.draft.graphics.terrain_filter,
            settings::TerrainFilter::Textured
        );
        assert!(!editor.draft.graphics.terrain_reconstruction);
        editor.adjust(1); // Textured -> Smooth.
        assert_eq!(
            editor.draft.graphics.terrain_filter,
            settings::TerrainFilter::Smooth
        );
        editor.adjust(1); // Smooth -> Nearest.
        assert_eq!(
            value_label(editor.field(), &editor.value(editor.field())),
            "Nearest"
        );
        assert_eq!(
            editor.draft.graphics.terrain_filter,
            settings::TerrainFilter::Nearest
        );
        select(&mut editor, "/graphics/terrain_reconstruction");
        assert_eq!(editor.field().name, "GR1 reconstruction");
        editor.adjust(1);
        assert!(editor.draft.graphics.terrain_reconstruction);
        assert_eq!(
            editor.draft.graphics.terrain_filter,
            settings::TerrainFilter::Nearest
        );
        editor.save_pending().unwrap();
        assert!(editor.effective.as_ref().unwrap().terrain_reconstruction);
        let mut fresh = Args::try_parse_from(["game"]).unwrap();
        fresh.inherit_preferences(editor.effective.as_ref().unwrap());
        assert!(fresh.terrain_reconstruction);
        assert_eq!(fresh.terrain_filter, settings::TerrainFilter::Nearest);
        assert_eq!(
            editor
                .effective
                .as_ref()
                .unwrap()
                .graphics_settings()
                .anisotropy,
            before
        );
        assert_eq!(editor.saved.graphics.anisotropy, before);
        select(&mut editor, "/graphics/antialiasing");
        editor.adjust(1); // Off -> FXAA.
        assert_eq!(
            value_label(editor.field(), &editor.value(editor.field())),
            "FXAA"
        );
        editor.save_pending().unwrap();
        let effective = editor.effective.as_ref().unwrap();
        fresh.inherit_preferences(effective);
        assert_eq!(fresh.antialiasing, settings::Antialiasing::Fxaa);
        assert_eq!(fresh.graphics_settings().msaa_samples, 1);
        assert!(fresh.graphics_settings().fxaa().enabled);
        select(&mut editor, "/graphics/shadow_mode");
        editor.adjust(-1); // Full -> Simple.
        assert_eq!(
            value_label(editor.field(), &editor.value(editor.field())),
            "Simple"
        );
        editor.save_pending().unwrap();
        fresh.inherit_preferences(editor.effective.as_ref().unwrap());
        assert_eq!(
            fresh.graphics_settings().shadow_mode,
            settings::ShadowMode::Simple
        );
        // Full car shadows still need the map.
        assert_eq!(fresh.graphics_settings().shadow_map_size, 1024);
        select(&mut editor, "/graphics/car_shadow_mode");
        editor.adjust(-1); // Full -> Simple.
        assert_eq!(
            value_label(editor.field(), &editor.value(editor.field())),
            "Simple"
        );
        editor.save_pending().unwrap();
        fresh.inherit_preferences(editor.effective.as_ref().unwrap());
        assert_eq!(
            fresh.graphics_settings().car_shadow_mode,
            settings::ShadowMode::Simple
        );
        assert_eq!(fresh.graphics_settings().shadow_map_size, 1);
        assert_eq!(editor.saved.graphics.shadow_map_size, 1024);
        assert_eq!(
            settings::read(&fixture.0.join("settings.json"))
                .unwrap()
                .graphics
                .antialiasing,
            settings::Antialiasing::Fxaa
        );
    }

    #[test]
    fn remember_camera_adjustments_controls_framing_but_not_mode_or_explicit_edits() {
        use reverserally_core::camera::{Chase, Settings};

        let fixture = Fixture::new();
        let mut editor = fixture.editor();
        select(&mut editor, "/camera/remember_adjustments");
        assert!(!editor.row_visible(editor.row));
        assert!(editor.saved.camera.remember_adjustments);
        editor.set_value("/camera/mode", json!("follow")).unwrap();
        assert!(editor.row_visible(editor.row));
        editor.adjust(-1);
        editor
            .set_value("/camera/match_track_camera", json!(false))
            .unwrap();
        editor.set_value("/camera/view_height", json!(82)).unwrap();
        editor.save_pending().unwrap();

        let next_race = |editor: &Editor| Settings::from_args(editor.effective.as_ref().unwrap());
        let baseline = next_race(&editor).chase();
        assert_eq!(baseline.view_height, 82);
        let adjusted = Chase {
            view_height: 44,
            tilt: 65,
            rotation: 90,
            dynamic_zoom: true,
            dynamic_pan: true,
        };
        editor.remember_chase_camera(adjusted);
        assert!(editor.remembered_updates.is_empty());
        assert_eq!(next_race(&editor).chase(), baseline);
        assert!(editor.remember_camera_mode(settings::CameraMode::Track));
        editor.flush_window_state();
        let stored = fixture.editor().saved.camera.clone();
        assert_eq!(stored.mode, settings::CameraMode::Track);
        assert_eq!(stored.view_height, 82);
        assert!(!stored.remember_adjustments);

        editor.set_value("/camera/mode", json!("follow")).unwrap();
        editor
            .set_value("/camera/remember_adjustments", json!(true))
            .unwrap();
        editor.save_pending().unwrap();
        editor.remember_chase_camera(adjusted);
        assert_eq!(next_race(&editor).chase(), adjusted);
        editor.flush_window_state();
        assert_eq!(fixture.editor().saved.camera.view_height, 44);
    }

    #[test]
    fn options_preferences_are_editable_and_saves_preserve_unrelated_values_and_overrides() {
        let fixture = Fixture::new();
        let path = fixture.0.join("settings.json");
        let mut config = settings::read(&path).unwrap();
        config.game.seed = 42;
        config.game.start_index = 5;
        config.game.reverse_track = true;
        settings::save(&path, &config).unwrap();
        let mut editor = fixture.editor();
        editor.show();
        let original = fs::read(fixture.0.join("settings.json")).unwrap();
        let effective = editor.effective.as_ref().unwrap().render_fps;
        let mut remaining = serde_json::to_value(&editor.saved).unwrap();
        for (_, fields) in TABS {
            for field in *fields {
                assert!(
                    !remaining.pointer(field.pointer).unwrap().is_null()
                        || matches!(
                            field.kind,
                            Kind::Path
                                | Kind::Choice(_)
                                | Kind::Palette
                                | Kind::SoundPack
                                | Kind::OptionalInteger(..)
                        )
                );
                *remaining.pointer_mut(field.pointer).unwrap() = Value::Null;
                select(&mut editor, field.pointer);
                if matches!(field.kind, Kind::Palette) {
                    let assets = reverserally_core::test_fixture::Fixture::new();
                    let path = fixture.0.join("example.pal");
                    fs::copy(assets.0.join("test.pal"), &path).unwrap();
                    editor.commit(*field, json!(path)).unwrap();
                } else if matches!(field.kind, Kind::SoundPack) {
                    let path = fixture.0.join("example-sounds");
                    write_sound_pack(&path, 12);
                    editor.commit(*field, json!(path)).unwrap();
                } else if matches!(field.kind, Kind::Keybind) {
                    editor.commit(*field, json!(["F24"])).unwrap();
                } else if matches!(field.kind, Kind::Path) {
                    editor.begin_edit();
                    editor.edit.as_mut().unwrap().text = "samples".into();
                    editor.save_edit();
                    assert!(
                        editor.edit.is_none(),
                        "{}: {}",
                        field.pointer,
                        editor.status
                    );
                } else {
                    let before = editor.value(*field);
                    editor.adjust(1);
                    if field.pointer == "/data/mode" && editor.edit.is_some() {
                        editor.edit.as_mut().unwrap().text = "samples".into();
                        editor.save_edit();
                    }
                    if editor.value(*field) == before {
                        editor.adjust(-1);
                    }
                }
                assert!(
                    editor.pending.contains(field.pointer),
                    "{}: {}",
                    field.pointer,
                    editor.status
                );
            }
        }
        fn empty(value: &Value) -> bool {
            match value {
                Value::Object(o) => o.values().all(empty),
                Value::Array(a) => a.iter().all(empty),
                Value::Null => true,
                _ => false,
            }
        }
        // Driving has its own row alongside the profile bindings.
        editor.adjust_field(STICK_DEADZONE, 12);
        assert_eq!(editor.draft.stick_deadzone, 12);
        assert!(editor.pending.contains(STICK_DEADZONE.pointer));
        *remaining.pointer_mut(STICK_DEADZONE.pointer).unwrap() = Value::Null;
        remaining.as_object_mut().unwrap().remove("schema_version");
        // Race setup edits its own fields, and direct-launch defaults are outside Options.
        for field in RACE {
            *remaining.pointer_mut(field.pointer).unwrap() = Value::Null;
        }
        for pointer in [
            "/game/seed",
            "/game/start_index",
            "/game/reverse_track",
            "/game/race_laps",
            "/game/hotlap",
            "/game/race_distance",
            "/game/race_minutes",
            "/game/race_kilometers",
            "/game/qualifying",
            "/game/rally/enabled",
        ] {
            *remaining.pointer_mut(pointer).unwrap() = Value::Null;
        }
        // Graphics API selection is exposed only on Windows.
        #[cfg(not(target_os = "windows"))]
        {
            *remaining.pointer_mut("/graphics/windows_backend").unwrap() = Value::Null;
        }
        assert!(
            empty(&remaining),
            "Preferences missing from Options: {remaining}"
        );
        assert_eq!(fs::read(fixture.0.join("settings.json")).unwrap(), original);
        assert_eq!(editor.effective.as_ref().unwrap().render_fps, effective);
        assert!(editor.changed.is_empty());
        editor.save_pending().unwrap();
        assert!(editor.pending.is_empty());
        let saved = settings::read(&path).unwrap();
        assert_eq!(saved.stick_deadzone, 12);
        assert_eq!(saved.game.seed, 42);
        assert_eq!(saved.game.start_index, 5);
        assert!(saved.game.reverse_track);
        assert_eq!(
            serde_json::to_value(&editor.draft.settings).unwrap(),
            serde_json::to_value(settings::read(&fixture.0.join("settings.json")).unwrap())
                .unwrap()
        );
        assert_eq!(
            editor.effective.as_ref().unwrap().antialiasing,
            editor.saved.graphics.antialiasing
        );
        assert_eq!(
            editor.effective.as_ref().unwrap().camera,
            Some(settings::CameraMode::Follow)
        );
        // A later external edit survives an unrelated menu change.
        let mut config = settings::read(&fixture.0.join("settings.json")).unwrap();
        config.camera.tilt = 65;
        settings::save(&fixture.0.join("settings.json"), &config).unwrap();
        select(&mut editor, "/sound/volume");
        editor.adjust(1);
        editor.save_pending().unwrap();
        assert_eq!(
            settings::read(&fixture.0.join("settings.json"))
                .unwrap()
                .camera
                .tilt,
            65
        );
        let mut fresh = fixture.editor();
        fresh.show();
        select(&mut fresh, "/graphics/shadow_mode");
        fresh.adjust(1);
        fresh.save_pending().unwrap();
        assert_eq!(fresh.effective.as_ref().unwrap().render_fps, 165);
        assert_eq!(fresh.effective.as_ref().unwrap().sound_volume, 32);
    }

    #[test]
    fn data_location_saves_separately_and_keeps_the_running_root_until_restart() {
        let fixture = Fixture::new();
        let mut editor = fixture.editor();
        editor.effective.as_mut().unwrap().data_dir = Some(fixture.0.clone());
        let settings_before = fs::read(fixture.0.join("settings.json")).unwrap();
        editor.show();
        editor.set_value("/data/mode", json!("custom")).unwrap();
        assert!(editor.save_pending().is_err());
        assert!(!fixture.0.join("data-location.json").exists());
        editor
            .set_value("/data/custom_path", json!(fixture.0.join("other")))
            .unwrap();
        editor.save();
        editor.wait_for_save();
        assert!(editor.pending.is_empty(), "{}", editor.status);
        assert!(editor.status.is_empty());
        select(&mut editor, "/data/mode");
        assert!(editor.help().contains("Restart required"));
        let location = paths::read_location(&fixture.0.join("data-location.json")).unwrap();
        assert_eq!(location.mode, paths::DataMode::Custom);
        assert_eq!(location.custom_path, Some(fixture.0.join("other")));
        assert_eq!(
            editor.effective.as_ref().unwrap().data_dir,
            Some(fixture.0.clone())
        );
        assert_eq!(
            fs::read(fixture.0.join("settings.json")).unwrap(),
            settings_before
        );
        let mut fresh = fixture.editor();
        assert_eq!(fresh.saved.data, location);
        fresh.show();
        fresh.set_value("/data/mode", json!("global")).unwrap();
        fresh.close();
        assert_eq!(
            paths::read_location(&fixture.0.join("data-location.json")).unwrap(),
            location
        );
    }

    #[test]
    fn readonly_local_settings_allow_switching_to_global_and_failed_selector_saves_restore_location()
     {
        let fixture = Fixture::new();
        paths::save_location(
            &fixture.0.join("data-location.json"),
            &DataLocation {
                mode: paths::DataMode::Local,
                custom_path: None,
            },
        )
        .unwrap();
        let settings_path = fixture.0.join("settings.json");
        let original = fs::metadata(&settings_path).unwrap().permissions();
        let mut readonly = original.clone();
        readonly.set_readonly(true);
        fs::set_permissions(&settings_path, readonly).unwrap();
        let mut editor = fixture.editor();
        editor.show();
        editor.remember_window_value("/window/resolution", json!([1600, 900]));
        editor.set_value("/data/mode", json!("global")).unwrap();
        editor.save();
        editor.wait_for_save();
        fs::set_permissions(&settings_path, original).unwrap();
        assert!(editor.pending.is_empty(), "{}", editor.status);
        let locator = fixture.0.join("data-location.json");
        assert_eq!(
            paths::read_location(&locator).unwrap().mode,
            paths::DataMode::Global
        );
        let original = fs::metadata(&locator).unwrap().permissions();
        let mut readonly = original.clone();
        readonly.set_readonly(true);
        fs::set_permissions(&locator, readonly).unwrap();
        editor.set_value("/data/mode", json!("local")).unwrap();
        editor.set_value("/sound/volume", json!(43)).unwrap();
        editor.save();
        editor.wait_for_save();
        fs::set_permissions(&locator, original).unwrap();
        assert!(editor.status.contains("Could not save"));
        assert!(editor.pending.is_empty());
        assert_eq!(editor.draft.data.mode, paths::DataMode::Global);
        assert_eq!(editor.draft.sound.volume, 43);
        assert_eq!(settings::read(&settings_path).unwrap().sound.volume, 43);
        assert_eq!(
            paths::read_location(&locator).unwrap().mode,
            paths::DataMode::Global
        );
        editor.set_value("/data/mode", json!("local")).unwrap();
        editor.save_pending().unwrap();
        assert_eq!(
            paths::read_location(&locator).unwrap().mode,
            paths::DataMode::Local
        );
    }

    #[test]
    fn text_validation_and_failed_saves_restore_saved_settings() {
        let fixture = Fixture::new();
        let path = fixture.0.join("settings.json");
        let mut editor = fixture.editor();
        editor.show();
        select(&mut editor, "/sound/engine_volume");
        editor.adjust(-1);
        assert!(
            editor.pending.contains("/sound/engine_volume"),
            "{}",
            editor.status
        );
        assert_eq!(settings::read(&path).unwrap().sound.engine_volume, 100);
        editor.save_pending().unwrap();
        assert_eq!(settings::read(&path).unwrap().sound.engine_volume, 99);
        let original = fs::read(&path).unwrap();
        select(&mut editor, "/window/resolution");
        editor.begin_edit();
        editor.edit.as_mut().unwrap().text = "0x1080".into();
        editor.save_edit();
        assert!(editor.edit.is_some());
        assert_eq!(fs::read(&path).unwrap(), original);
        editor.edit.as_mut().unwrap().text = "1536x864".into();
        editor.save_edit();
        assert!(editor.edit.is_none(), "{}", editor.status);
        assert_eq!(editor.draft.window.resolution, [1536, 864]);
        assert_eq!(fs::read(&path).unwrap(), original);
        let previous = editor.saved.sound.volume;
        let bytes = fs::read(&path).unwrap();
        let permissions = fs::metadata(&path).unwrap().permissions();
        let mut readonly = permissions.clone();
        readonly.set_readonly(true);
        fs::set_permissions(&path, readonly).unwrap();
        select(&mut editor, "/sound/volume");
        editor.adjust(1);
        assert_eq!(editor.saved.sound.volume, previous);
        assert_eq!(editor.draft.sound.volume, previous + 1);
        editor.save();
        editor.wait_for_save();
        assert_eq!(editor.saved.sound.volume, previous);
        assert_eq!(
            editor.draft.window.resolution,
            editor.saved.window.resolution
        );
        assert_eq!(editor.draft.sound.volume, previous);
        assert!(editor.pending.is_empty());
        assert_eq!(fs::read(&path).unwrap(), bytes);
        assert!(editor.status.contains("Could not save"));
        fs::set_permissions(&path, permissions).unwrap();
        editor
            .set_value("/window/resolution", json!([1536, 864]))
            .unwrap();
        editor
            .set_value("/sound/volume", json!(previous + 1))
            .unwrap();
        editor.save();
        editor.wait_for_save();
        assert!(editor.pending.is_empty(), "{}", editor.status);
        assert_eq!(settings::read(&path).unwrap().sound.volume, previous + 1);
        assert_eq!(
            settings::read(&path).unwrap().window.resolution,
            [1536, 864]
        );
        assert_eq!(fs::read_dir(&fixture.0).unwrap().count(), 1);
    }
    #[test]
    fn keyboard_mouse_and_text_entry_stay_isolated_and_idle_frames_do_not_rebuild() {
        let fixture = Fixture::new();
        let mut editor = fixture.editor();
        editor.show();
        select(&mut editor, "/assets/root");
        let mut app = App::new();
        app.insert_resource(editor)
            .insert_resource(reverserally_core::hooks::RenderHooks::NONE)
            .init_resource::<ButtonInput<Key>>()
            .add_message::<KeyboardInput>();
        configure(&mut app);
        let window = app
            .world_mut()
            .spawn(Window {
                focused: true,
                ..default()
            })
            .id();
        app.update();
        let revision = app.world().resource::<Editor>().revision;
        app.update();
        assert_eq!(app.world().resource::<Editor>().revision, revision);
        app.world_mut()
            .resource_mut::<ButtonInput<Key>>()
            .press(Key::Space);
        app.update();
        app.world_mut().write_message(KeyboardInput {
            key_code: KeyCode::Digit2,
            logical_key: Key::Character("external/example".into()),
            state: ButtonState::Pressed,
            text: Some("external/example".into()),
            repeat: false,
            window,
        });
        app.update();
        assert!(app.world().resource::<Editor>().edit.is_some());
        assert_eq!(app.world().resource::<Editor>().draft.sound.volume, 70);
        app.world_mut()
            .resource_mut::<ButtonInput<Key>>()
            .press(Key::Escape);
        app.update();
        assert!(app.world().resource::<Editor>().open);
        select(
            &mut app.world_mut().resource_mut::<Editor>(),
            "/sound/volume",
        );
        let volume_row = app.world().resource::<Editor>().row;
        let button = app
            .world_mut()
            .spawn((
                Action::Adjust(volume_row, -1),
                Interaction::Pressed,
                BackgroundColor(INK),
            ))
            .id();
        app.update();
        assert_eq!(app.world().resource::<Editor>().draft.sound.volume, 69);
        app.world_mut().despawn(button);
        app.world_mut().get_mut::<Window>(window).unwrap().focused = false;
        app.world_mut()
            .resource_mut::<ButtonInput<Key>>()
            .press(Key::ArrowRight);
        app.update();
        assert_eq!(app.world().resource::<Editor>().draft.sound.volume, 69);
        app.world_mut().get_mut::<Window>(window).unwrap().focused = true;
        app.world_mut()
            .resource_mut::<ButtonInput<Key>>()
            .press(Key::Escape);
        app.update();
        app.world_mut().resource_mut::<Editor>().wait_for_save();
        assert!(!app.world().resource::<Editor>().open);
        assert_eq!(app.world().resource::<Editor>().draft.sound.volume, 69);
        assert!(app.world().resource::<Editor>().pending.is_empty());
        assert_eq!(
            settings::read(&fixture.0.join("settings.json"))
                .unwrap()
                .sound
                .volume,
            69
        );
        assert!(
            app.world()
                .resource::<ButtonInput<Key>>()
                .get_pressed()
                .next()
                .is_none()
        );
    }

    #[test]
    fn back_flushes_edits_and_stays_open_after_restoring_a_failed_edit() {
        let fixture = Fixture::new();
        let path = fixture.0.join("settings.json");
        let mut editor = fixture.editor();
        editor.show();
        editor.set_value("/sound/volume", json!(41)).unwrap();
        editor.request_close();
        editor.wait_for_save();
        assert!(!editor.open && editor.close_requested);
        assert_eq!(settings::read(&path).unwrap().sound.volume, 41);
        editor.show();
        editor.set_value("/sound/volume", json!(42)).unwrap();
        editor.path = Some(fixture.0.join("missing/settings.json"));
        editor.request_close();
        editor.wait_for_save();
        assert!(editor.open);
        assert_eq!(editor.draft.sound.volume, 41);
        assert!(editor.status.contains("Could not save"));
        editor.path = Some(path.clone());
        editor.request_close();
        editor.wait_for_save();
        assert!(!editor.open);
        assert_eq!(settings::read(&path).unwrap().sound.volume, 41);
    }

    #[test]
    fn autosave_debounces_edits_and_preserves_changes_made_during_a_write() {
        let fixture = Fixture::new();
        let path = fixture.0.join("settings.json");
        let mut editor = fixture.editor();
        editor.show();
        let original = fs::read(&path).unwrap();
        editor.set_value("/sound/volume", json!(41)).unwrap();
        let first = editor.updated_at.unwrap();
        editor.save_if_due(first + Duration::from_millis(499));
        assert!(editor.saving.is_none());
        assert_eq!(fs::read(&path).unwrap(), original);
        editor.set_value("/sound/volume", json!(42)).unwrap();
        let last = first + Duration::from_millis(400);
        editor.updated_at = Some(last);
        editor.save_if_due(first + Duration::from_millis(500));
        assert!(editor.saving.is_none());
        editor.save_if_due(last + Duration::from_millis(500));
        assert!(editor.saving.is_some());
        // Revert an in-flight field, and edit another field in the same batch.
        editor.set_value("/sound/volume", json!(70)).unwrap();
        editor.set_value("/sound/engine_volume", json!(25)).unwrap();
        // Complete this batch without advancing the next edit's debounce clock.
        let mut save = editor.saving.take().unwrap();
        let completed = save.task.finish();
        editor.complete_save(save, completed);
        assert_eq!(settings::read(&path).unwrap().sound.volume, 42);
        assert_eq!(editor.draft.sound.volume, 70);
        assert_eq!(editor.draft.sound.engine_volume, 25);
        assert!(editor.pending.contains("/sound/volume"));
        let last = editor.updated_at.unwrap();
        editor.save_if_due(last + Duration::from_millis(500));
        editor.wait_for_save();
        assert_eq!(settings::read(&path).unwrap().sound.volume, 70);
        assert_eq!(settings::read(&path).unwrap().sound.engine_volume, 25);
        assert!(editor.pending.is_empty());
        editor.set_value("/sound/volume", json!(33)).unwrap();
        editor.flush_window_state();
        assert_eq!(settings::read(&path).unwrap().sound.volume, 33);
    }

    #[test]
    fn reverting_an_edit_clears_pending_changes_without_writing() {
        let fixture = Fixture::new();
        let path = fixture.0.join("settings.json");
        let original = fs::read(&path).unwrap();
        let mut editor = fixture.editor();
        editor.show();
        select(&mut editor, "/sound/volume");
        editor.adjust(1);
        assert_eq!(editor.pending.len(), 1);
        editor.adjust(-1);
        assert!(editor.pending.is_empty());
        editor.path = None;
        editor.save();
        assert!(editor.status.is_empty());
        assert_eq!(fs::read(&path).unwrap(), original);
        assert!(editor.changed.is_empty());
    }
}
