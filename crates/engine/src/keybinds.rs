//! Application actions shared by menus, playback and driving presentation.
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};

mod conflicts;
pub use conflicts::{Context, warning_text};

pub struct Shortcut {
    pub id: &'static str,
    pub label: &'static str,
    pub category: &'static str,
    pub contexts: &'static [Context],
    pub pointer: &'static str,
    pub defaults: &'static [&'static str],
}
macro_rules! shortcuts {
    ($($category:literal => { $($id:literal, $label:literal, [$($key:literal),*], [$($context:ident),+];)* })*) => {
        pub const SHORTCUTS: &[Shortcut] = &[$($(Shortcut {
            id: $id, label: $label, category: $category,
            contexts: &[$(Context::$context),+],
            pointer: concat!("/keybinds/", $id), defaults: &[$($key),*],
        },)*)*];
    };
}
shortcuts! {
    "Menus" => {
        "select", "Select", ["Space"], [Menu, Results, Replay];
        "back", "Back", ["Escape"], [Menu, Results, Drone];
        "pause_menu", "Open pause menu", ["Escape"], [Race, Replay];
        "confirm", "Confirm", ["Enter"], [Menu, Results];
        "up", "Up", ["ArrowUp"], [Menu, Results];
        "down", "Down", ["ArrowDown"], [Menu, Results];
        "left", "Left", ["ArrowLeft"], [Menu, Results];
        "right", "Right", ["ArrowRight"], [Menu, Results];
        "focus", "Next panel / car", ["Tab"], [Menu, Race, Replay, Drone];
        "focus_previous", "Previous panel / car", ["Shift+Tab"], [Menu, Race, Replay, Drone];
        "previous_page", "Previous page", ["PageUp", "KeyP"], [Menu];
        "next_page", "Next page", ["PageDown", "KeyN"], [Menu];
        "previous_pack_page", "Previous pack preview page", ["Shift+PageUp", "Shift+KeyP"], [Menu];
        "next_pack_page", "Next pack preview page", ["Shift+PageDown", "Shift+KeyN"], [Menu];
        "options", "Settings", ["KeyO"], [Menu];
        "information", "Information", ["KeyI"], [Menu];
        "folders", "Folders", ["KeyF"], [Menu];
        "random_tracks", "Random tracks", ["KeyR"], [Menu];
        "lobby_car", "Choose car", ["KeyC"], [Menu];
        "lobby_edit", "Edit lobby setup", ["KeyE"], [Menu];
        "distance", "Race distance", ["KeyD"], [Menu];
        "decrease", "Decrease", ["Minus", "NumpadSubtract"], [Menu, Results];
        "increase", "Increase", ["Equal", "NumpadAdd"], [Menu, Results];
        "alternate_select", "Alternate select", ["Shift+Space"], [Menu];
        "move_driver_up", "Move driver up", ["Shift+ArrowUp"], [Menu];
        "move_driver_down", "Move driver down", ["Shift+ArrowDown"], [Menu];
        "skill_down", "Decrease driver skill", ["Shift+ArrowLeft"], [Menu];
        "skill_up", "Increase driver skill", ["Shift+ArrowRight"], [Menu];
    }
    "Replay" => {
        "step_back", "Step backward", ["Comma"], [Replay];
        "step_forward", "Step forward", ["Period"], [Replay];
        "seek_first", "Seek first frame", ["Shift+Comma"], [Replay];
        "end", "Seek last frame", ["Shift+Period"], [Replay];
        "save_replay", "Save replay", ["Ctrl+KeyS"], [Race, Results, Replay, Drone];
        "replay_focus", "Focus replay buttons", [], [Replay];
        "replay_controls", "Toggle replay controls", ["Slash"], [Replay, Drone];
    }
    "Camera" => {
        "camera_mode", "Cycle camera", ["KeyC"], [Race, Results, Replay];
        "camera_reset", "Reset camera", ["Home"], [Race, Results, Replay];
        "zoom_out", "Zoom out", ["KeyU"], [Race, Results, Replay, Drone];
        "zoom_in", "Zoom in", ["KeyI"], [Race, Results, Replay, Drone];
        "tilt_up", "Tilt up", ["KeyK"], [Race, Results, Replay, Drone];
        "tilt_down", "Tilt down", ["KeyJ"], [Race, Results, Replay, Drone];
        "rotate_left", "Rotate left", ["KeyH"], [Race, Results, Replay, Drone];
        "rotate_right", "Rotate right", ["KeyL"], [Race, Results, Replay, Drone];
        "flight_turn_left", "Quarter turn left", ["Shift+KeyG"], [Race, Results, Replay, Drone];
        "flight_turn_right", "Quarter turn right", ["KeyG"], [Race, Results, Replay, Drone];
        "dynamic_zoom", "Toggle dynamic zoom", ["KeyZ"], [Race, Results, Replay];
        "dynamic_pan", "Toggle dynamic pan", ["KeyX"], [Race, Results, Replay];
        "custom_camera", "Edit / save custom camera", ["F4"], [Race, Results, Drone];
        "camera_preset_1", "Camera preset 1", ["Digit1"], [Race, Results, Replay];
        "edit_camera_preset_1", "Edit / save camera preset 1", ["Ctrl+Digit1"], [Race, Results, Drone];
        "camera_preset_2", "Camera preset 2", ["Digit2"], [Race, Results, Replay];
        "edit_camera_preset_2", "Edit / save camera preset 2", ["Ctrl+Digit2"], [Race, Results, Drone];
        "camera_preset_3", "Camera preset 3", ["Digit3"], [Race, Results, Replay];
        "edit_camera_preset_3", "Edit / save camera preset 3", ["Ctrl+Digit3"], [Race, Results, Drone];
        "camera_preset_4", "Camera preset 4", ["Digit4"], [Race, Results, Replay];
        "edit_camera_preset_4", "Edit / save camera preset 4", ["Ctrl+Digit4"], [Race, Results, Drone];
        "camera_preset_5", "Camera preset 5", ["Digit5"], [Race, Results, Replay];
        "edit_camera_preset_5", "Edit / save camera preset 5", ["Ctrl+Digit5"], [Race, Results, Drone];
        "camera_preset_6", "Camera preset 6", ["Digit6"], [Race, Results, Replay];
        "edit_camera_preset_6", "Edit / save camera preset 6", ["Ctrl+Digit6"], [Race, Results, Drone];
        "camera_preset_7", "Camera preset 7", ["Digit7"], [Race, Results, Replay];
        "edit_camera_preset_7", "Edit / save camera preset 7", ["Ctrl+Digit7"], [Race, Results, Drone];
        "camera_preset_8", "Camera preset 8", ["Digit8"], [Race, Results, Replay];
        "edit_camera_preset_8", "Edit / save camera preset 8", ["Ctrl+Digit8"], [Race, Results, Drone];
        "camera_preset_9", "Camera preset 9", ["Digit9"], [Race, Results, Replay];
        "edit_camera_preset_9", "Edit / save camera preset 9", ["Ctrl+Digit9"], [Race, Results, Drone];
    }
    "Drone" => {
        "free_camera", "Toggle drone camera", ["KeyF"], [Replay, Drone];
        "flight_forward", "Move forward", ["KeyW"], [Drone];
        "flight_back", "Move backward", ["KeyS"], [Drone];
        "flight_left", "Move left", ["KeyA"], [Drone];
        "flight_right", "Move right", ["KeyD"], [Drone];
        "flight_down", "Move down", ["KeyQ"], [Drone];
        "flight_up", "Move up", ["KeyE"], [Drone];
        "flight_boost", "Boost speed", ["Shift"], [Drone];
        "flight_slower", "Slower", ["KeyZ"], [Drone];
        "flight_faster", "Faster", ["KeyX"], [Drone];
    }
    "HUD" => {
        "hud", "Toggle race HUD", ["KeyV"], [Race, Replay, Drone];
        "car_name_labels", "Toggle car name labels", ["KeyB"], [Race, Replay, Drone];
        "hud_corner", "Move leaderboard", ["F7"], [Race, Replay, Drone];
        "hud_smaller", "Smaller leaderboard", ["F8"], [Race, Replay, Drone];
        "hud_larger", "Larger leaderboard", ["F9"], [Race, Replay, Drone];
    }
    "Race" => {
        "peek_humans", "Show local car cards", ["KeyM"], [Race];
        "peek_all", "Show all car cards", ["KeyN"], [Race];
        "rewind", "Rewind", ["KeyR"], [Race];
    }
    "Debug" => {
        "checkpoint", "Save checkpoint", ["F5"], [Race];
        "debug_hud", "Toggle debug HUD", ["F6"], [Race];
        "debug_edit", "Edit car", ["F12"], [Race];
    }
}

pub const CAMERA_PRESETS: [(&str, &str); 9] = [
    ("camera_preset_1", "edit_camera_preset_1"),
    ("camera_preset_2", "edit_camera_preset_2"),
    ("camera_preset_3", "edit_camera_preset_3"),
    ("camera_preset_4", "edit_camera_preset_4"),
    ("camera_preset_5", "edit_camera_preset_5"),
    ("camera_preset_6", "edit_camera_preset_6"),
    ("camera_preset_7", "edit_camera_preset_7"),
    ("camera_preset_8", "edit_camera_preset_8"),
    ("camera_preset_9", "edit_camera_preset_9"),
];

/// Components are stored in press order; the final component triggers the chord.
/// A controller axis can itself end in '+', so only '+Pad' separates components.
pub fn binding_parts(binding: &str) -> Vec<&str> {
    if binding.starts_with("Pad") {
        let mut start = 0;
        let mut parts = Vec::new();
        for (at, _) in binding.match_indices("+Pad") {
            parts.push(&binding[start..at]);
            start = at + 1;
        }
        parts.push(&binding[start..]);
        parts
    } else {
        binding.split('+').collect()
    }
}
pub fn modifier(token: &str) -> Option<&'static str> {
    match token {
        "Shift" | "ShiftLeft" | "ShiftRight" => Some("Shift"),
        "Ctrl" | "ControlLeft" | "ControlRight" => Some("Ctrl"),
        "Alt" | "AltLeft" | "AltRight" => Some("Alt"),
        "Super" | "SuperLeft" | "SuperRight" => Some("Super"),
        _ => None,
    }
}
pub fn modifier_keys(token: &str) -> &[&str] {
    match token {
        "Shift" => &["ShiftLeft", "ShiftRight"],
        "Ctrl" => &["ControlLeft", "ControlRight"],
        "Alt" => &["AltLeft", "AltRight"],
        "Super" => &["SuperLeft", "SuperRight"],
        _ => &[],
    }
}
/// Internal controls used by existing presentation handlers, independent of defaults.
pub fn action_controls(action: &str) -> &[&str] {
    match action {
        "focus_previous" => &["ShiftLeft", "Tab"],
        "next_page" => &["PageDown"],
        "previous_page" => &["PageUp"],
        "previous_pack_page" => &["ShiftLeft", "PageUp"],
        "next_pack_page" => &["ShiftLeft", "PageDown"],
        "information" => &["KeyI"],
        "folders" => &["KeyF"],
        "random_tracks" => &["KeyR"],
        "lobby_car" => &["KeyC"],
        "lobby_edit" => &["KeyE"],
        "seek_first" => &["Home"],
        "end" => &["End"],
        "save_replay" => &["F13"],
        "alternate_select" => &["ShiftLeft", "Space"],
        "move_driver_up" => &["ShiftLeft", "ArrowUp"],
        "move_driver_down" => &["ShiftLeft", "ArrowDown"],
        "skill_down" => &["ShiftLeft", "ArrowLeft"],
        "skill_up" => &["ShiftLeft", "ArrowRight"],
        "flight_boost" => &["ShiftLeft"],
        // Camera turns read physical shortcuts directly. Keep their default keys
        // out of the logical UI input filter.
        "flight_turn_left" | "flight_turn_right" => &[],
        _ => SHORTCUTS
            .iter()
            .find(|s| s.id == action)
            .map_or(&[], |s| s.defaults),
    }
}

pub type Bindings = BTreeMap<String, Vec<String>>;
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Keybinds(
    pub std::sync::Arc<Bindings>,
    pub std::sync::Arc<BTreeMap<usize, Bindings>>,
);
#[derive(Serialize, Deserialize)]
struct StoredBindings {
    #[serde(with = "controller_profiles")]
    controllers: BTreeMap<usize, Bindings>,
    #[serde(flatten)]
    keyboard: Bindings,
}
mod controller_profiles {
    use super::*;
    pub fn serialize<S: serde::Serializer>(
        profiles: &BTreeMap<usize, Bindings>,
        serializer: S,
    ) -> std::result::Result<S::Ok, S::Error> {
        profiles.serialize(serializer)
    }
    pub fn deserialize<'de, D: serde::Deserializer<'de>>(
        deserializer: D,
    ) -> std::result::Result<BTreeMap<usize, Bindings>, D::Error> {
        let profiles = BTreeMap::<String, Bindings>::deserialize(deserializer)?;
        profiles
            .into_iter()
            .map(|(key, bindings)| {
                let slot = key.parse::<usize>().map_err(serde::de::Error::custom)?;
                if key != slot.to_string() {
                    return Err(serde::de::Error::custom(
                        "Controller numbers must be canonical decimal integers",
                    ));
                }
                Ok((slot, bindings))
            })
            .collect()
    }
}
impl Serialize for Keybinds {
    fn serialize<S: serde::Serializer>(
        &self,
        serializer: S,
    ) -> std::result::Result<S::Ok, S::Error> {
        StoredBindings {
            keyboard: (*self.0).clone(),
            controllers: (*self.1).clone(),
        }
        .serialize(serializer)
    }
}
impl<'de> Deserialize<'de> for Keybinds {
    fn deserialize<D: serde::Deserializer<'de>>(
        deserializer: D,
    ) -> std::result::Result<Self, D::Error> {
        let stored = StoredBindings::deserialize(deserializer)?;
        Ok(Self(stored.keyboard.into(), stored.controllers.into()))
    }
}
pub fn controller_defaults(slot: usize) -> Bindings {
    SHORTCUTS
        .iter()
        .map(|s| {
            let controls: &[&str] = match s.id {
                "select" => &["South"],
                "back" => &["East"],
                "pause_menu" => &["Start"],
                "confirm" => &["Start"],
                "up" => &["DPadUp", "LeftStickY+"],
                "down" => &["DPadDown", "LeftStickY-"],
                "left" => &["DPadLeft", "LeftStickX-"],
                "right" => &["DPadRight", "LeftStickX+"],
                "focus" => &["Select"],
                "focus_previous" => &["LeftTrigger&Select"],
                "replay_focus" => &["LeftTrigger&Start"],
                "previous_page" => &["LeftTrigger"],
                "next_page" => &["RightTrigger"],
                "options" => &["North"],
                "information" => &["West"],
                "flight_boost" => &["LeftThumb"],
                "rotate_left" => &["RightStickX-"],
                "rotate_right" => &["RightStickX+"],
                "tilt_up" => &["RightStickY+"],
                "tilt_down" => &["RightStickY-"],
                "flight_up" => &["RightTrigger2"],
                "flight_down" => &["LeftTrigger2"],
                "replay_controls" => &["RightThumb"],
                _ => &[],
            };
            (
                s.id.into(),
                controls
                    .iter()
                    .map(|c| {
                        c.split('&')
                            .map(|part| format!("Pad{}:{part}", slot + 1))
                            .collect::<Vec<_>>()
                            .join("+")
                    })
                    .collect(),
            )
        })
        .collect()
}
impl Default for Keybinds {
    fn default() -> Self {
        Self(
            SHORTCUTS
                .iter()
                .map(|s| {
                    (
                        s.id.into(),
                        s.defaults.iter().map(|k| (*k).into()).collect(),
                    )
                })
                .collect::<BTreeMap<_, _>>()
                .into(),
            BTreeMap::new().into(),
        )
    }
}
impl Keybinds {
    pub fn controller(&self, slot: usize) -> &Bindings {
        static DEFAULTS: std::sync::LazyLock<Vec<Bindings>> = std::sync::LazyLock::new(|| {
            (0..crate::physics::world::MAX_DRIVERS)
                .map(controller_defaults)
                .collect()
        });
        self.1.get(&(slot + 1)).unwrap_or(&DEFAULTS[slot])
    }
    pub fn label(&self, action: &str) -> String {
        let keys = &self.0[action];
        if keys.is_empty() {
            return "Unbound".into();
        }
        keys.iter()
            .map(|key| Self::binding_label(key))
            .collect::<Vec<_>>()
            .join(" / ")
    }
    pub fn binding_label(binding: &str) -> String {
        binding_parts(binding)
            .iter()
            .map(|part| Self::key_label(part))
            .collect::<Vec<_>>()
            .join(" + ")
    }
    pub fn key_label(key: &str) -> &str {
        let key = key.split_once(':').map_or(key, |(_, control)| control);
        match key {
            "DPadUp" => "D-Up",
            "DPadDown" => "D-Down",
            "DPadLeft" => "D-Left",
            "DPadRight" => "D-Right",
            "LeftStickX-" => "LS Left",
            "LeftStickX+" => "LS Right",
            "LeftStickY+" => "LS Up",
            "LeftStickY-" => "LS Down",
            "RightStickX-" => "RS Left",
            "RightStickX+" => "RS Right",
            "RightStickY+" => "RS Up",
            "RightStickY-" => "RS Down",
            "LeftTrigger" => "LB",
            "RightTrigger" => "RB",
            "LeftTrigger2" => "LT",
            "RightTrigger2" => "RT",
            "LeftThumb" => "LS click",
            "RightThumb" => "RS click",
            "ArrowUp" => "Up",
            "ArrowDown" => "Down",
            "ArrowLeft" => "Left",
            "ArrowRight" => "Right",
            "PageUp" => "PgUp",
            "PageDown" => "PgDn",
            "Escape" => "Esc",
            "ShiftLeft" => "LShift",
            "ShiftRight" => "RShift",
            "ControlLeft" => "LCtrl",
            "ControlRight" => "RCtrl",
            "AltLeft" => "LAlt",
            "AltRight" => "RAlt",
            "SuperLeft" => "LSuper",
            "SuperRight" => "RSuper",
            "NumpadAdd" => "Num +",
            "NumpadSubtract" => "Num -",
            "NumpadMultiply" => "Num *",
            "NumpadDivide" => "Num /",
            "NumpadDecimal" => "Num .",
            "Numpad0" => "Num 0",
            "Numpad1" => "Num 1",
            "Numpad2" => "Num 2",
            "Numpad3" => "Num 3",
            "Numpad4" => "Num 4",
            "Numpad5" => "Num 5",
            "Numpad6" => "Num 6",
            "Numpad7" => "Num 7",
            "Numpad8" => "Num 8",
            "Numpad9" => "Num 9",
            "Comma" => ",",
            "Period" => ".",
            "Minus" => "-",
            "Equal" => "=",
            "Slash" => "/",
            "Semicolon" => ";",
            "Quote" => "'",
            "BracketLeft" => "[",
            "BracketRight" => "]",
            "Backslash" => "\\",
            "Backquote" => "`",
            _ => key
                .strip_prefix("Key")
                .or_else(|| key.strip_prefix("Digit"))
                .unwrap_or(key),
        }
    }
    pub fn validate(&self) -> Result<()> {
        validate_bindings(&self.0, None)?;
        for (number, bindings) in self.1.iter() {
            ensure!(
                (1..=crate::physics::world::MAX_DRIVERS).contains(number),
                "Invalid controller number: {number}"
            );
            validate_bindings(bindings, Some(number - 1))?;
        }
        Ok(())
    }
}
fn validate_bindings(bindings: &Bindings, slot: Option<usize>) -> Result<()> {
    ensure!(
        bindings.len() == SHORTCUTS.len(),
        "Missing or extra application actions; replace keybinds with current defaults"
    );
    for shortcut in SHORTCUTS {
        let keys = bindings
            .get(shortcut.id)
            .ok_or_else(|| anyhow::anyhow!("Missing keybind: {}", shortcut.id))?;
        ensure!(
            keys.len() <= 2,
            "{} supports at most two bindings",
            shortcut.label
        );
        let mut used = HashSet::new();
        for key in keys {
            let parts = binding_parts(key);
            ensure!(
                (1..=4).contains(&parts.len()),
                "{}: use one to four chord components",
                shortcut.id
            );
            ensure!(
                slot.is_some()
                    || !(parts.iter().any(|p| modifier(p) == Some("Alt"))
                        && parts.last() == Some(&"Enter")),
                "Alt+Enter is reserved for fullscreen"
            );
            let mut components = HashSet::new();
            for (i, part) in parts.iter().enumerate() {
                let allowed = slot.map_or_else(
                    || key_allowed(part) || !modifier_keys(part).is_empty(),
                    |slot| crate::profiles::gamepad_binding(part).is_some_and(|(s, _)| s == slot),
                );
                ensure!(
                    allowed,
                    "{}: unsupported binding for this device: {key}",
                    shortcut.id
                );
                ensure!(
                    slot.is_some() || i + 1 == parts.len() || modifier(part).is_some(),
                    "Keyboard chords must start with modifiers: {key}"
                );
                ensure!(
                    components.insert(modifier(part).unwrap_or(part)),
                    "Duplicate chord component: {key}"
                );
            }
            ensure!(used.insert(key), "{}: duplicate binding {key}", shortcut.id);
        }
    }
    Ok(())
}

pub fn key_allowed(key: &str) -> bool {
    crate::profiles::key_allowed(key)
        || matches!(
            key,
            "KeyC"
                | "KeyH"
                | "KeyO"
                | "KeyR"
                | "KeyZ"
                | "Enter"
                | "Escape"
                | "Space"
                | "Tab"
                | "Backspace"
                | "Delete"
                | "Insert"
                | "Home"
                | "End"
                | "PageUp"
                | "PageDown"
                | "SuperLeft"
                | "SuperRight"
        )
        || key
            .strip_prefix('F')
            .and_then(|n| n.parse::<u8>().ok())
            .is_some_and(|n| (1..=24).contains(&n) && key == format!("F{n}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn defaults_and_saved_bindings_validate() {
        let mut bindings = Keybinds::default();
        bindings.validate().unwrap();
        std::sync::Arc::make_mut(&mut bindings.0).insert("rewind".into(), vec!["F8".into()]);
        let saved = serde_json::to_vec(&bindings).unwrap();
        let read: Keybinds = serde_json::from_slice(&saved).unwrap();
        assert_eq!(read, bindings);
        read.validate().unwrap();
        std::sync::Arc::make_mut(&mut bindings.0).insert("rewind".into(), vec!["unknown".into()]);
        assert!(bindings.validate().is_err());
        std::sync::Arc::make_mut(&mut bindings.0).remove("rewind");
        assert!(bindings.validate().is_err());
    }

    #[test]
    fn pause_menu_is_required_and_saved_independently_per_device() {
        let mut bindings = Keybinds::default();
        assert_eq!(bindings.0["pause_menu"], ["Escape"]);
        assert_eq!(bindings.controller(0)["pause_menu"], ["Pad1:Start"]);
        let mut profile = controller_defaults(1);
        profile.insert("pause_menu".into(), vec!["Pad2:West".into()]);
        std::sync::Arc::make_mut(&mut bindings.1).insert(2, profile);
        bindings.validate().unwrap();
        let saved = serde_json::to_vec(&bindings).unwrap();
        let mut read: Keybinds = serde_json::from_slice(&saved).unwrap();
        assert_eq!(read, bindings);
        assert_eq!(read.controller(1)["back"], ["Pad2:East"]);
        std::sync::Arc::make_mut(&mut read.1)
            .get_mut(&2)
            .unwrap()
            .remove("pause_menu");
        assert!(read.validate().is_err());
        std::sync::Arc::make_mut(&mut bindings.0).remove("pause_menu");
        assert!(bindings.validate().is_err());
    }

    #[test]
    fn chords_validate_device_components_and_preserve_axis_polarity() {
        let mut bindings = Keybinds::default();
        bindings.validate().unwrap();
        let mut reserved = bindings.clone();
        std::sync::Arc::make_mut(&mut reserved.0)
            .insert("save_replay".into(), vec!["Alt+Enter".into()]);
        assert!(reserved.validate().is_err());
        let mut profile = controller_defaults(0);
        profile.insert(
            "back".into(),
            vec![
                "Pad1:LeftTrigger+Pad1:South".into(),
                "Pad1:LeftStickY++Pad1:South".into(),
            ],
        );
        std::sync::Arc::make_mut(&mut bindings.1).insert(1, profile);
        bindings.validate().unwrap();
        assert_eq!(
            binding_parts("Pad1:LeftStickY++Pad1:South"),
            ["Pad1:LeftStickY+", "Pad1:South"]
        );
        assert_eq!(Keybinds::binding_label("Ctrl+KeyS"), "Ctrl + S");
        assert_eq!(
            Keybinds::binding_label("Pad1:LeftTrigger+Pad1:South"),
            "LB + South"
        );
        std::sync::Arc::make_mut(&mut bindings.1)
            .get_mut(&1)
            .unwrap()
            .insert("back".into(), vec!["Pad1:LeftTrigger+Pad2:South".into()]);
        assert!(bindings.validate().is_err());
        std::sync::Arc::make_mut(&mut bindings.0)
            .insert("save_replay".into(), vec!["Ctrl+Ctrl+KeyS".into()]);
        assert!(bindings.validate().is_err());
    }
    #[test]
    fn device_profiles_are_independent_and_strict() {
        let mut bindings = Keybinds::default();
        std::sync::Arc::make_mut(&mut bindings.1)
            .entry(2)
            .or_insert_with(|| controller_defaults(1))
            .insert("select".into(), vec!["Pad2:West".into()]);
        assert_eq!(bindings.0["select"], ["Space"]);
        assert_eq!(bindings.controller(0)["select"], ["Pad1:South"]);
        bindings.validate().unwrap();
        let read: Keybinds =
            serde_json::from_value(serde_json::to_value(&bindings).unwrap()).unwrap();
        assert_eq!(read, bindings);
        std::sync::Arc::make_mut(&mut bindings.1)
            .entry(2)
            .or_insert_with(|| controller_defaults(1))
            .insert("select".into(), vec!["Pad1:West".into()]);
        assert!(bindings.validate().is_err());
        std::sync::Arc::make_mut(&mut bindings.1).insert(2, controller_defaults(1));
        std::sync::Arc::make_mut(&mut bindings.0).insert("back".into(), vec!["KeyB".into()]);
        bindings.validate().unwrap();
        std::sync::Arc::make_mut(&mut bindings.0)
            .insert("select".into(), vec!["Pad1:South".into()]);
        assert!(bindings.validate().is_err());
    }
}
