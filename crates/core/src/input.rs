use crate::bridge::Controls;
use bevy::input::keyboard::Key;
use reverserally_engine::physics::controls::with_taps;

pub use reverserally_engine::keybinds::Keybinds;
pub trait ShortcutKey: Clone + Eq + std::hash::Hash + Send + Sync + 'static {
    fn from_token(token: &str) -> Option<Self>;
    fn matches(&self, other: &Self) -> bool {
        self == other
    }
}
impl ShortcutKey for bevy::input::keyboard::KeyCode {
    fn from_token(token: &str) -> Option<Self> {
        physical_key(token)
    }
}
impl ShortcutKey for bevy::input::keyboard::Key {
    fn from_token(token: &str) -> Option<Self> {
        use bevy::input::keyboard::Key;
        Some(match token {
            "Enter" => Key::Enter,
            "Escape" => Key::Escape,
            "Space" => Key::Space,
            "Tab" => Key::Tab,
            "Backspace" => Key::Backspace,
            "Delete" => Key::Delete,
            "Insert" => Key::Insert,
            "Home" => Key::Home,
            "End" => Key::End,
            "PageUp" => Key::PageUp,
            "PageDown" => Key::PageDown,
            "ArrowUp" => Key::ArrowUp,
            "ArrowDown" => Key::ArrowDown,
            "ArrowLeft" => Key::ArrowLeft,
            "ArrowRight" => Key::ArrowRight,
            "ShiftLeft" | "ShiftRight" => Key::Shift,
            "ControlLeft" | "ControlRight" => Key::Control,
            "AltLeft" | "AltRight" => Key::Alt,
            "SuperLeft" | "SuperRight" => Key::Super,
            "Comma" => Key::Character(",".into()),
            "Period" => Key::Character(".".into()),
            "Minus" | "NumpadSubtract" => Key::Character("-".into()),
            "Equal" => Key::Character("=".into()),
            "NumpadAdd" => Key::Character("+".into()),
            "Slash" | "NumpadDivide" => Key::Character("/".into()),
            "NumpadMultiply" => Key::Character("*".into()),
            "NumpadDecimal" => Key::Character(".".into()),
            "Semicolon" => Key::Character(";".into()),
            "Quote" => Key::Character("'".into()),
            "BracketLeft" => Key::Character("[".into()),
            "BracketRight" => Key::Character("]".into()),
            "Backslash" => Key::Character("\\".into()),
            "Backquote" => Key::Character("`".into()),
            _ if token.starts_with("Key") => Key::Character(token[3..].to_lowercase().into()),
            _ if token.starts_with("Digit") => Key::Character(token[5..].into()),
            _ if token.starts_with("Numpad") => Key::Character(token[6..].into()),
            "F1" => Key::F1,
            "F2" => Key::F2,
            "F3" => Key::F3,
            "F4" => Key::F4,
            "F5" => Key::F5,
            "F6" => Key::F6,
            "F7" => Key::F7,
            "F8" => Key::F8,
            "F9" => Key::F9,
            "F10" => Key::F10,
            "F11" => Key::F11,
            "F12" => Key::F12,
            "F13" => Key::F13,
            "F14" => Key::F14,
            "F15" => Key::F15,
            "F16" => Key::F16,
            "F17" => Key::F17,
            "F18" => Key::F18,
            "F19" => Key::F19,
            "F20" => Key::F20,
            "F21" => Key::F21,
            "F22" => Key::F22,
            "F23" => Key::F23,
            "F24" => Key::F24,
            _ => return None,
        })
    }
    fn matches(&self, other: &Self) -> bool {
        use bevy::input::keyboard::Key;
        match (self, other) {
            (Key::Character(a), Key::Character(b)) => {
                a.eq_ignore_ascii_case(b) || (a == "+" && b == "=")
            }
            _ => self == other,
        }
    }
}
pub trait ShortcutInput {
    fn just_pressed<K: ShortcutKey>(
        &self,
        keys: &bevy::prelude::ButtonInput<K>,
        action: &str,
    ) -> bool;
    fn pressed<K: ShortcutKey>(&self, keys: &bevy::prelude::ButtonInput<K>, action: &str) -> bool;
}
fn component<K: ShortcutKey>(
    keys: &bevy::prelude::ButtonInput<K>,
    token: &str,
    edge: bool,
) -> bool {
    let aliases = reverserally_engine::keybinds::modifier_keys(token);
    let matches = |token: &str| {
        K::from_token(token).is_some_and(|key| {
            if edge {
                keys.get_just_pressed().any(|k| k.matches(&key))
            } else {
                keys.get_pressed().any(|k| k.matches(&key))
            }
        })
    };
    if aliases.is_empty() {
        matches(token)
    } else {
        aliases.iter().any(|t| matches(t))
    }
}
fn keyboard_chord<K: ShortcutKey>(
    keys: &bevy::prelude::ButtonInput<K>,
    binding: &str,
    edge: bool,
) -> bool {
    use reverserally_engine::keybinds::{binding_parts, modifier};
    let parts = binding_parts(binding);
    let Some(trigger) = parts.last() else {
        return false;
    };
    let modifiers_match = ["Shift", "Ctrl", "Alt", "Super"].iter().all(|group| {
        let required = parts.iter().any(|p| modifier(p) == Some(group));
        !component(keys, group, false) || required || (!edge && *group == "Shift")
    });
    modifiers_match
        && component(keys, trigger, edge)
        && parts[..parts.len() - 1]
            .iter()
            .all(|p| component(keys, p, false) || (edge && component(keys, p, true)))
}
impl ShortcutInput for Keybinds {
    fn just_pressed<K: ShortcutKey>(
        &self,
        keys: &bevy::prelude::ButtonInput<K>,
        action: &str,
    ) -> bool {
        self.0[action]
            .iter()
            .any(|binding| keyboard_chord(keys, binding, true))
    }
    fn pressed<K: ShortcutKey>(&self, keys: &bevy::prelude::ButtonInput<K>, action: &str) -> bool {
        self.0[action]
            .iter()
            .any(|binding| keyboard_chord(keys, binding, false))
    }
}
/// Canonical logical controls after application binding resolution.
pub fn key_just_pressed(keys: &bevy::prelude::ButtonInput<Key>, token: &str) -> bool {
    Key::from_token(token)
        .is_some_and(|key| keys.get_just_pressed().any(|pressed| pressed.matches(&key)))
}
/// The shared select action; callers handle context-specific confirmation.
pub fn menu_select(keys: &bevy::prelude::ButtonInput<Key>) -> bool {
    keys.just_pressed(Key::Space)
}

/// Yes/no prompts accept either confirmation key.
pub fn confirm_pressed(keys: &bevy::prelude::ButtonInput<Key>) -> bool {
    keys.any_just_pressed([Key::Enter, Key::Space])
}

#[derive(Clone, Default)]
pub struct ControllerActions {
    pub held: std::collections::HashSet<String>,
    pub pressed: std::collections::HashSet<String>,
}

/// Most recently used input device, retained across menus and races for prompts.
#[derive(bevy::prelude::Resource, Default)]
pub struct PromptDevice(pub Option<usize>);

pub fn action_label(bindings: &Keybinds, action: &str, device: Option<usize>) -> String {
    if let Some(slot) = device {
        let labels = &bindings.controller(slot)[action];
        if labels.is_empty() {
            return "Unbound".into();
        }
        labels
            .iter()
            .map(|binding| Keybinds::binding_label(binding))
            .collect::<Vec<_>>()
            .join(" / ")
    } else {
        bindings.label(action)
    }
}
pub struct Shortcuts {
    bindings: Keybinds,
    controllers: ControllerActions,
}
impl std::ops::Deref for Shortcuts {
    type Target = Keybinds;
    fn deref(&self) -> &Keybinds {
        &self.bindings
    }
}
impl ShortcutInput for Shortcuts {
    fn just_pressed<K: ShortcutKey>(
        &self,
        keys: &bevy::prelude::ButtonInput<K>,
        action: &str,
    ) -> bool {
        self.controllers.pressed.contains(action) || self.bindings.just_pressed(keys, action)
    }
    fn pressed<K: ShortcutKey>(&self, keys: &bevy::prelude::ButtonInput<K>, action: &str) -> bool {
        self.controllers.held.contains(action) || self.bindings.pressed(keys, action)
    }
}
impl Shortcuts {
    pub fn controller_held(&self, action: &str) -> bool {
        self.controllers.held.contains(action)
    }
    /// Presentation controls only. Never pass these keys to driving input.
    pub fn physical(
        &self,
        keys: &bevy::prelude::ButtonInput<bevy::prelude::KeyCode>,
    ) -> bevy::prelude::ButtonInput<bevy::prelude::KeyCode> {
        let mut held = Vec::new();
        let mut pressed = Vec::new();
        for shortcut in reverserally_engine::keybinds::SHORTCUTS {
            if matches!(
                shortcut.id,
                "save_replay"
                    | "focus_previous"
                    | "previous_pack_page"
                    | "next_pack_page"
                    | "alternate_select"
                    | "move_driver_up"
                    | "move_driver_down"
                    | "skill_up"
                    | "skill_down"
            ) {
                continue;
            }
            for token in reverserally_engine::keybinds::action_controls(shortcut.id) {
                if let Some(key) = physical_key(token) {
                    if self.pressed(keys, shortcut.id) {
                        held.push(key);
                    }
                    if self.just_pressed(keys, shortcut.id) {
                        pressed.push(key);
                    }
                }
            }
        }
        for token in [
            "ShiftLeft",
            "ShiftRight",
            "ControlLeft",
            "ControlRight",
            "AltLeft",
            "AltRight",
        ] {
            if let Some(key) = physical_key(token) {
                if keys.pressed(key) {
                    held.push(key);
                }
                if keys.just_pressed(key) {
                    pressed.push(key);
                }
            }
        }
        buttons(held, pressed)
    }
    pub fn flight_keys(
        &self,
        keys: &bevy::prelude::ButtonInput<bevy::prelude::KeyCode>,
    ) -> bevy::prelude::ButtonInput<bevy::prelude::KeyCode> {
        let mut held = Vec::new();
        let mut pressed = Vec::new();
        for action in [
            "flight_forward",
            "flight_back",
            "flight_left",
            "flight_right",
            "flight_up",
            "flight_down",
            "flight_boost",
        ] {
            let controls = match action {
                "flight_right" => &["KeyD"][..],
                _ => reverserally_engine::keybinds::action_controls(action),
            };
            for token in controls {
                if let Some(key) = physical_key(token) {
                    if self.pressed(keys, action) {
                        held.push(key);
                    }
                    if self.just_pressed(keys, action) {
                        pressed.push(key);
                    }
                }
            }
        }
        for (action, token) in [
            ("up", "ArrowUp"),
            ("down", "ArrowDown"),
            ("left", "ArrowLeft"),
            ("right", "ArrowRight"),
        ] {
            if self.controller_held(action)
                && let Some(key) = physical_key(token)
            {
                held.push(key);
            }
        }
        buttons(held, pressed)
    }
}
pub fn buttons<K: Clone + Eq + std::hash::Hash + Send + Sync + 'static>(
    held: Vec<K>,
    pressed: Vec<K>,
) -> bevy::prelude::ButtonInput<K> {
    let mut result = bevy::prelude::ButtonInput::default();
    for key in held.iter().filter(|key| !pressed.contains(key)) {
        result.press(key.clone());
    }
    result.clear();
    for key in pressed {
        result.press(key.clone());
        if !held.contains(&key) {
            result.release(key);
        }
    }
    result
}
pub fn shortcuts(editor: Option<&crate::options_state::Editor>) -> Shortcuts {
    static DEFAULT: std::sync::LazyLock<Keybinds> = std::sync::LazyLock::new(Keybinds::default);
    Shortcuts {
        bindings: editor
            .map(|e| e.saved.keybinds.clone())
            .unwrap_or_else(|| DEFAULT.clone()),
        controllers: editor
            .map(|e| e.controller_actions.clone())
            .unwrap_or_default(),
    }
}
pub fn shortcut_name(key: bevy::input::keyboard::KeyCode) -> Option<String> {
    let name = format!("{key:?}");
    reverserally_engine::keybinds::key_allowed(&name).then_some(name)
}
/// Page shortcuts for the active menu; callers handle text entry first.
pub fn menu_page_delta(
    keys: &bevy::prelude::ButtonInput<bevy::input::keyboard::Key>,
) -> Option<i32> {
    let pressed = |key: Key| keys.get_just_pressed().any(|k| k.matches(&key));
    if pressed(Key::PageUp) || pressed(Key::Character("p".into())) {
        Some(-1)
    } else if pressed(Key::PageDown) || pressed(Key::Character("n".into())) {
        Some(1)
    } else {
        None
    }
}

/// Original countdown samples throttle at ticks 0..=210 (100 Hz), including GO.
/// The byte counts the uninterrupted hold and wraps just like the original car.
#[derive(Default)]
pub struct StartHold {
    pub counters: [u8; crate::bridge::MAX_PLAYERS],
    sampled: usize,
}

impl StartHold {
    pub fn restart_clock(&mut self) {
        self.sampled = 0;
    }

    pub fn observe(&mut self, elapsed: f64, held: crate::bridge::InputFrame) {
        let due = ((elapsed.max(0.) * 100. + 1e-7).floor() as usize + 1).min(211);
        while self.sampled < due {
            for (counter, keys) in self.counters.iter_mut().zip(held) {
                *counter = if keys[0] != 0 {
                    counter.wrapping_add(1)
                } else {
                    0
                };
            }
            self.sampled += 1;
        }
    }
}

#[derive(Default)]
pub struct PlayersInput {
    players: [LiveInput; crate::bridge::MAX_PLAYERS],
    recovery: u32,
}

impl PlayersInput {
    pub fn clear_disconnected(
        &mut self,
        pads: &reverserally_visual::gamepad::Gamepads,
        bindings: &[[String; 4]; crate::bridge::MAX_PLAYERS],
        recovery: &[Option<String>; crate::bridge::MAX_PLAYERS],
    ) {
        for (input, bindings) in self.players.iter_mut().zip(bindings) {
            if bindings.iter().any(|binding| pads.disconnected(binding)) {
                input.clear();
            }
        }
        for (i, binding) in recovery.iter().enumerate() {
            if binding
                .as_deref()
                .is_some_and(|binding| pads.disconnected(binding))
            {
                self.recovery &= !(1 << i);
            }
        }
    }
    pub fn clear(&mut self) {
        self.recovery = 0;
        for input in &mut self.players {
            input.clear();
        }
    }
    pub fn observe_recovery(
        &mut self,
        keys: &bevy::prelude::ButtonInput<bevy::input::keyboard::KeyCode>,
        bindings: &[Option<String>; crate::bridge::MAX_PLAYERS],
    ) {
        for (i, binding) in bindings.iter().enumerate() {
            if binding
                .as_deref()
                .and_then(physical_key)
                .is_some_and(|key| keys.just_pressed(key))
            {
                self.request_recovery(i);
            }
        }
    }
    pub fn take_recovery(&mut self) -> u32 {
        std::mem::take(&mut self.recovery)
    }
    pub fn request_recovery(&mut self, slot: usize) {
        self.recovery |= 1 << slot;
    }
    pub fn observe_gamepad_recovery(
        &mut self,
        pads: &reverserally_visual::gamepad::Gamepads,
        bindings: &[Option<String>; crate::bridge::MAX_PLAYERS],
    ) {
        for (i, binding) in bindings.iter().enumerate() {
            if binding
                .as_deref()
                .is_some_and(|binding| pads.pressed(binding))
            {
                self.request_recovery(i);
            }
        }
    }
    pub fn observe(&mut self, held: crate::bridge::InputFrame, pressed: crate::bridge::InputFrame) {
        for (i, input) in self.players.iter_mut().enumerate() {
            input.observe(held[i], pressed[i]);
        }
    }
    pub fn take(&mut self, held: crate::bridge::InputFrame) -> crate::bridge::InputFrame {
        std::array::from_fn(|i| self.players[i].take(held[i]))
    }
}

/// Keep presses between physics ticks, including a press/release in one frame.
/// Pause/focus/reset discard pending input and require a neutral observation.
#[derive(Default)]
pub struct LiveInput {
    pending: Controls,
    blocked: bool,
}

impl LiveInput {
    pub fn clear(&mut self) {
        self.pending = [0; 4];
        self.blocked = true;
    }

    pub fn observe(&mut self, held: Controls, pressed: Controls) {
        if self.blocked {
            if held == [0; 4] && pressed == [0; 4] {
                self.blocked = false;
            }
            return;
        }
        self.pending = with_taps(pressed, self.pending);
    }

    pub fn take(&mut self, held: Controls) -> Controls {
        if self.blocked {
            return [0; 4];
        }
        let control = with_taps(held, self.pending);
        self.pending = [0; 4];
        control
    }
}

/// Stable file tokens map explicitly to physical Bevy keys.
pub fn physical_key(name: &str) -> Option<bevy::input::keyboard::KeyCode> {
    use bevy::input::keyboard::KeyCode;
    Some(match name {
        "Enter" => KeyCode::Enter,
        "Escape" => KeyCode::Escape,
        "Space" => KeyCode::Space,
        "Tab" => KeyCode::Tab,
        "Backspace" => KeyCode::Backspace,
        "Delete" => KeyCode::Delete,
        "Insert" => KeyCode::Insert,
        "Home" => KeyCode::Home,
        "End" => KeyCode::End,
        "PageUp" => KeyCode::PageUp,
        "PageDown" => KeyCode::PageDown,
        "SuperLeft" => KeyCode::SuperLeft,
        "SuperRight" => KeyCode::SuperRight,
        "F1" => KeyCode::F1,
        "F2" => KeyCode::F2,
        "F3" => KeyCode::F3,
        "F4" => KeyCode::F4,
        "F5" => KeyCode::F5,
        "F6" => KeyCode::F6,
        "F7" => KeyCode::F7,
        "F8" => KeyCode::F8,
        "F9" => KeyCode::F9,
        "F10" => KeyCode::F10,
        "F11" => KeyCode::F11,
        "F12" => KeyCode::F12,
        "F13" => KeyCode::F13,
        "F14" => KeyCode::F14,
        "F15" => KeyCode::F15,
        "F16" => KeyCode::F16,
        "F17" => KeyCode::F17,
        "F18" => KeyCode::F18,
        "F19" => KeyCode::F19,
        "F20" => KeyCode::F20,
        "F21" => KeyCode::F21,
        "F22" => KeyCode::F22,
        "F23" => KeyCode::F23,
        "F24" => KeyCode::F24,
        "ArrowUp" => KeyCode::ArrowUp,
        "ArrowDown" => KeyCode::ArrowDown,
        "ArrowLeft" => KeyCode::ArrowLeft,
        "ArrowRight" => KeyCode::ArrowRight,
        "KeyA" => KeyCode::KeyA,
        "KeyB" => KeyCode::KeyB,
        "KeyC" => KeyCode::KeyC,
        "KeyD" => KeyCode::KeyD,
        "KeyE" => KeyCode::KeyE,
        "KeyF" => KeyCode::KeyF,
        "KeyG" => KeyCode::KeyG,
        "KeyH" => KeyCode::KeyH,
        "KeyI" => KeyCode::KeyI,
        "KeyJ" => KeyCode::KeyJ,
        "KeyK" => KeyCode::KeyK,
        "KeyL" => KeyCode::KeyL,
        "KeyM" => KeyCode::KeyM,
        "KeyN" => KeyCode::KeyN,
        "KeyO" => KeyCode::KeyO,
        "KeyP" => KeyCode::KeyP,
        "KeyQ" => KeyCode::KeyQ,
        "KeyR" => KeyCode::KeyR,
        "KeyS" => KeyCode::KeyS,
        "KeyT" => KeyCode::KeyT,
        "KeyU" => KeyCode::KeyU,
        "KeyV" => KeyCode::KeyV,
        "KeyW" => KeyCode::KeyW,
        "KeyX" => KeyCode::KeyX,
        "KeyY" => KeyCode::KeyY,
        "KeyZ" => KeyCode::KeyZ,
        "Digit0" => KeyCode::Digit0,
        "Digit1" => KeyCode::Digit1,
        "Digit2" => KeyCode::Digit2,
        "Digit3" => KeyCode::Digit3,
        "Digit4" => KeyCode::Digit4,
        "Digit5" => KeyCode::Digit5,
        "Digit6" => KeyCode::Digit6,
        "Digit7" => KeyCode::Digit7,
        "Digit8" => KeyCode::Digit8,
        "Digit9" => KeyCode::Digit9,
        "Numpad0" => KeyCode::Numpad0,
        "Numpad1" => KeyCode::Numpad1,
        "Numpad2" => KeyCode::Numpad2,
        "Numpad3" => KeyCode::Numpad3,
        "Numpad4" => KeyCode::Numpad4,
        "Numpad5" => KeyCode::Numpad5,
        "Numpad6" => KeyCode::Numpad6,
        "Numpad7" => KeyCode::Numpad7,
        "Numpad8" => KeyCode::Numpad8,
        "Numpad9" => KeyCode::Numpad9,
        "Comma" => KeyCode::Comma,
        "Period" => KeyCode::Period,
        "Slash" => KeyCode::Slash,
        "Semicolon" => KeyCode::Semicolon,
        "Quote" => KeyCode::Quote,
        "BracketLeft" => KeyCode::BracketLeft,
        "BracketRight" => KeyCode::BracketRight,
        "Backslash" => KeyCode::Backslash,
        "Backquote" => KeyCode::Backquote,
        "Minus" => KeyCode::Minus,
        "Equal" => KeyCode::Equal,
        "ShiftLeft" => KeyCode::ShiftLeft,
        "ShiftRight" => KeyCode::ShiftRight,
        "ControlLeft" => KeyCode::ControlLeft,
        "ControlRight" => KeyCode::ControlRight,
        "AltLeft" => KeyCode::AltLeft,
        "AltRight" => KeyCode::AltRight,
        "NumpadAdd" => KeyCode::NumpadAdd,
        "NumpadSubtract" => KeyCode::NumpadSubtract,
        "NumpadMultiply" => KeyCode::NumpadMultiply,
        "NumpadDivide" => KeyCode::NumpadDivide,
        "NumpadDecimal" => KeyCode::NumpadDecimal,
        _ => return None,
    })
}
pub fn binding_name(key: bevy::input::keyboard::KeyCode) -> Option<&'static str> {
    use bevy::input::keyboard::KeyCode;
    let name = match key {
        KeyCode::ArrowUp => "ArrowUp",
        KeyCode::ArrowDown => "ArrowDown",
        KeyCode::ArrowLeft => "ArrowLeft",
        KeyCode::ArrowRight => "ArrowRight",
        KeyCode::KeyA => "KeyA",
        KeyCode::KeyB => "KeyB",
        KeyCode::KeyC => "KeyC",
        KeyCode::KeyD => "KeyD",
        KeyCode::KeyE => "KeyE",
        KeyCode::KeyF => "KeyF",
        KeyCode::KeyG => "KeyG",
        KeyCode::KeyH => "KeyH",
        KeyCode::KeyI => "KeyI",
        KeyCode::KeyJ => "KeyJ",
        KeyCode::KeyK => "KeyK",
        KeyCode::KeyL => "KeyL",
        KeyCode::KeyM => "KeyM",
        KeyCode::KeyN => "KeyN",
        KeyCode::KeyO => "KeyO",
        KeyCode::KeyP => "KeyP",
        KeyCode::KeyQ => "KeyQ",
        KeyCode::KeyR => "KeyR",
        KeyCode::KeyS => "KeyS",
        KeyCode::KeyT => "KeyT",
        KeyCode::KeyU => "KeyU",
        KeyCode::KeyV => "KeyV",
        KeyCode::KeyW => "KeyW",
        KeyCode::KeyX => "KeyX",
        KeyCode::KeyY => "KeyY",
        KeyCode::KeyZ => "KeyZ",
        KeyCode::Digit0 => "Digit0",
        KeyCode::Digit1 => "Digit1",
        KeyCode::Digit2 => "Digit2",
        KeyCode::Digit3 => "Digit3",
        KeyCode::Digit4 => "Digit4",
        KeyCode::Digit5 => "Digit5",
        KeyCode::Digit6 => "Digit6",
        KeyCode::Digit7 => "Digit7",
        KeyCode::Digit8 => "Digit8",
        KeyCode::Digit9 => "Digit9",
        KeyCode::Numpad0 => "Numpad0",
        KeyCode::Numpad1 => "Numpad1",
        KeyCode::Numpad2 => "Numpad2",
        KeyCode::Numpad3 => "Numpad3",
        KeyCode::Numpad4 => "Numpad4",
        KeyCode::Numpad5 => "Numpad5",
        KeyCode::Numpad6 => "Numpad6",
        KeyCode::Numpad7 => "Numpad7",
        KeyCode::Numpad8 => "Numpad8",
        KeyCode::Numpad9 => "Numpad9",
        KeyCode::Comma => "Comma",
        KeyCode::Period => "Period",
        KeyCode::Slash => "Slash",
        KeyCode::Semicolon => "Semicolon",
        KeyCode::Quote => "Quote",
        KeyCode::BracketLeft => "BracketLeft",
        KeyCode::BracketRight => "BracketRight",
        KeyCode::Backslash => "Backslash",
        KeyCode::Backquote => "Backquote",
        KeyCode::Minus => "Minus",
        KeyCode::Equal => "Equal",
        KeyCode::ShiftLeft => "ShiftLeft",
        KeyCode::ShiftRight => "ShiftRight",
        KeyCode::ControlLeft => "ControlLeft",
        KeyCode::ControlRight => "ControlRight",
        KeyCode::AltLeft => "AltLeft",
        KeyCode::AltRight => "AltRight",
        KeyCode::NumpadAdd => "NumpadAdd",
        KeyCode::NumpadSubtract => "NumpadSubtract",
        KeyCode::NumpadMultiply => "NumpadMultiply",
        KeyCode::NumpadDivide => "NumpadDivide",
        KeyCode::NumpadDecimal => "NumpadDecimal",
        _ => return None,
    };
    reverserally_engine::profiles::key_allowed(name).then_some(name)
}
pub fn sample_bindings(
    keys: &bevy::prelude::ButtonInput<bevy::input::keyboard::KeyCode>,
    bindings: &[[String; 4]; crate::bridge::MAX_PLAYERS],
) -> (crate::bridge::InputFrame, crate::bridge::InputFrame) {
    sample_driving(keys, bindings, None)
}

pub fn sample_driving(
    keys: &bevy::prelude::ButtonInput<bevy::input::keyboard::KeyCode>,
    bindings: &[[String; 4]; crate::bridge::MAX_PLAYERS],
    pads: Option<&reverserally_visual::gamepad::Gamepads>,
) -> (crate::bridge::InputFrame, crate::bridge::InputFrame) {
    let mut held = [[0; 4]; crate::bridge::MAX_PLAYERS];
    let mut pressed = held;
    for (i, bindings) in bindings.iter().enumerate() {
        for (j, binding) in bindings.iter().enumerate() {
            if let Some(key) = physical_key(binding) {
                held[i][j] = u8::from(keys.pressed(key));
                pressed[i][j] = u8::from(keys.just_pressed(key));
            } else if let Some(pads) = pads {
                (held[i][j], pressed[i][j]) = pads.driving(binding);
            }
        }
    }
    (held, pressed)
}

/// Driving bindings also dismiss the briefing and switch results pages.
/// Use ordinary button thresholds for those actions, even on a sensitive stick.
pub fn driving_shortcuts(
    keys: &bevy::prelude::ButtonInput<bevy::prelude::KeyCode>,
    bindings: &[[String; 4]; crate::bridge::MAX_PLAYERS],
    pads: Option<&reverserally_visual::gamepad::Gamepads>,
) -> crate::bridge::InputFrame {
    std::array::from_fn(|i| {
        std::array::from_fn(|j| {
            let binding = &bindings[i][j];
            u8::from(
                physical_key(binding).is_some_and(|k| keys.just_pressed(k))
                    || pads.is_some_and(|p| p.pressed(binding)),
            )
        })
    })
}

/// Multiplayer controls are local to this installation, not remote driver profiles.
pub fn sample_network(
    keys: &bevy::prelude::ButtonInput<bevy::input::keyboard::KeyCode>,
    pads: Option<&reverserally_visual::gamepad::Gamepads>,
) -> Controls {
    let bindings = reverserally_engine::profiles::gamepad_bindings(0);
    let arrows = [
        bevy::prelude::KeyCode::ArrowUp,
        bevy::prelude::KeyCode::ArrowDown,
        bevy::prelude::KeyCode::ArrowLeft,
        bevy::prelude::KeyCode::ArrowRight,
    ];
    std::array::from_fn(|i| {
        if keys.pressed(arrows[i]) || keys.just_pressed(arrows[i]) {
            1
        } else {
            pads.map_or(0, |pads| pads.driving_now(&bindings[i]))
        }
    })
}
pub fn controller_app() -> (bevy::prelude::App, bevy::prelude::Entity) {
    use bevy::{
        input::{InputPlugin, gamepad::*},
        prelude::*,
    };
    let mut app = App::new();
    app.add_plugins((InputPlugin, reverserally_visual::gamepad::ControllerPlugin));
    let entity = app.world_mut().spawn_empty().id();
    app.world_mut().write_message(GamepadConnectionEvent::new(
        entity,
        GamepadConnection::Connected {
            name: "Xbox test".into(),
            vendor_id: None,
            product_id: None,
        },
    ));
    app.update();
    (app, entity)
}

pub fn controller_button(
    app: &mut bevy::prelude::App,
    entity: bevy::prelude::Entity,
    button: bevy::input::gamepad::GamepadButton,
    value: f32,
) {
    use bevy::input::gamepad::*;
    app.world_mut()
        .write_message(RawGamepadEvent::Button(RawGamepadButtonChangedEvent::new(
            entity, button, value,
        )));
}

#[cfg(test)]
pub mod tests {
    use super::*;

    #[test]
    fn analog_gamepad_preserves_small_movements_trigger_taps_and_direction() {
        use bevy::{input::gamepad::*, prelude::*};
        use reverserally_engine::physics::controls::encode;
        use reverserally_visual::gamepad::Gamepads;
        let (mut app, entity) = controller_app();
        let bindings = std::array::from_fn(reverserally_engine::profiles::gamepad_bindings);
        let keys = ButtonInput::default();
        let stick =
            |app: &mut App, value| {
                app.world_mut().write_message(RawGamepadEvent::Axis(
                    RawGamepadAxisChangedEvent::new(entity, GamepadAxis::LeftStickX, value),
                ));
            };
        stick(&mut app, -328. / 32767.);
        controller_button(&mut app, entity, GamepadButton::RightTrigger2, 0.25);
        controller_button(&mut app, entity, GamepadButton::LeftTrigger2, 0.125);
        controller_button(&mut app, entity, GamepadButton::LeftTrigger2, 0.);
        app.update();
        let pads = app.world().resource::<Gamepads>();
        let (held, pressed) = sample_driving(&keys, &bindings, Some(pads));
        assert_eq!(held[0], [25, 0, 1, 0].map(encode));
        assert_eq!(driving_shortcuts(&keys, &bindings, Some(pads))[0], [0; 4]);
        assert_eq!(
            sample_network(&keys, Some(pads)),
            [25, 12, 1, 0].map(encode)
        );
        let mut queue = PlayersInput::default();
        queue.observe(held, pressed);
        assert_eq!(queue.take(held)[0], [25, 12, 1, 0].map(encode));
        assert_eq!(queue.take(held)[0], held[0]);
        stick(&mut app, 0.375);
        controller_button(&mut app, entity, GamepadButton::RightTrigger2, 0.75);
        app.update();
        let (held, pressed) = sample_driving(&keys, &bindings, Some(app.world().resource()));
        assert_eq!(held[0], [75, 0, 0, 37].map(encode));
        queue.observe(held, pressed);
        queue.clear();
        queue.observe(held, pressed);
        assert_eq!(queue.take(held)[0], [0; 4]);
    }

    #[test]
    fn gamepad_taps_recovery_and_keyboard_players_share_the_fixed_tick_queue() {
        use bevy::{input::gamepad::*, prelude::*};
        use reverserally_visual::gamepad::Gamepads;
        let (mut app, entity) = controller_app();
        let bindings = std::array::from_fn(|i| {
            if i == 0 {
                reverserally_engine::profiles::gamepad_bindings(0)
            } else {
                reverserally_engine::profiles::default_bindings()
            }
        });
        let mut keys = ButtonInput::default();
        keys.press(KeyCode::ArrowUp);
        controller_button(&mut app, entity, GamepadButton::RightTrigger2, 1.);
        controller_button(&mut app, entity, GamepadButton::RightTrigger2, 0.);
        controller_button(&mut app, entity, GamepadButton::South, 1.);
        app.update();
        let pads = app.world().resource::<Gamepads>();
        let (held, pressed) = sample_driving(&keys, &bindings, Some(pads));
        assert_eq!(held[0], [0; 4]);
        assert_eq!(pressed[0], [1, 0, 0, 0]);
        assert_eq!(held[1], [1, 0, 0, 0]);
        assert_eq!(
            sample_network(&ButtonInput::default(), Some(pads)),
            [1, 0, 0, 0]
        );
        let mut queue = PlayersInput::default();
        queue.observe(held, pressed);
        let recovery = std::array::from_fn(|i| (i == 0).then(|| "Pad1:South".into()));
        queue.observe_gamepad_recovery(pads, &recovery);
        assert_eq!(queue.take_recovery(), 1);
        assert_eq!(queue.take(held)[0], [1, 0, 0, 0]);
        assert_eq!(queue.take(held)[0], [0; 4]);
        // A disconnected pad drops queued presses while another player's keyboard stays held.
        queue.observe(held, pressed);
        app.world_mut().write_message(GamepadConnectionEvent::new(
            entity,
            GamepadConnection::Disconnected,
        ));
        app.update();
        let pads = app.world().resource::<Gamepads>();
        queue.clear_disconnected(pads, &bindings, &recovery);
        let (held, pressed) = sample_driving(&keys, &bindings, Some(pads));
        queue.observe(held, pressed);
        let applied = queue.take(held);
        assert_eq!(applied[0], [0; 4]);
        assert_eq!(applied[1], [1, 0, 0, 0]);
    }

    #[test]
    fn configurable_shortcuts_replace_defaults_and_preserve_driving_keys() {
        use bevy::prelude::*;
        let mut bindings = Keybinds::default();
        std::sync::Arc::make_mut(&mut bindings.0).insert("rewind".into(), vec!["F8".into()]);
        let mut keys = ButtonInput::default();
        keys.press(KeyCode::KeyR);
        assert!(!bindings.just_pressed(&keys, "rewind"));
        keys.press(KeyCode::F8);
        assert!(bindings.just_pressed(&keys, "rewind"));
        keys.clear();
        assert!(!bindings.just_pressed(&keys, "rewind"));
        assert!(bindings.pressed(&keys, "rewind"));
        let profiles = std::array::from_fn(|_| reverserally_engine::profiles::default_bindings());
        keys.press(KeyCode::ArrowUp);
        assert_eq!(sample_bindings(&keys, &profiles).0[0], [1, 0, 0, 0]);
        for action in reverserally_engine::keybinds::SHORTCUTS {
            for binding in action.defaults {
                for key in reverserally_engine::keybinds::binding_parts(binding) {
                    assert!(
                        physical_key(key).is_some()
                            || !reverserally_engine::keybinds::modifier_keys(key).is_empty(),
                        "{key}"
                    );
                }
            }
        }
    }

    #[test]
    fn complete_keyboard_chords_have_precedence_over_their_plain_keys() {
        use bevy::prelude::*;
        let bindings = Keybinds::default();
        let mut keys = ButtonInput::default();
        keys.press(KeyCode::ControlRight);
        keys.press(KeyCode::KeyS);
        assert!(bindings.just_pressed(&keys, "save_replay"));
        assert!(!bindings.just_pressed(&keys, "flight_back"));
        keys.reset_all();
        keys.press(KeyCode::ShiftRight);
        keys.press(KeyCode::Period);
        assert!(bindings.just_pressed(&keys, "end"));
        assert!(!bindings.just_pressed(&keys, "step_forward"));
        keys.reset_all();
        keys.press(KeyCode::ShiftLeft);
        keys.press(KeyCode::Comma);
        assert!(bindings.just_pressed(&keys, "seek_first"));
        assert!(!bindings.just_pressed(&keys, "step_back"));
        keys.reset_all();
        keys.press(KeyCode::ShiftLeft);
        keys.press(KeyCode::Tab);
        assert!(bindings.just_pressed(&keys, "focus_previous"));
        assert!(!bindings.just_pressed(&keys, "focus"));
        keys.reset_all();
        keys.press(KeyCode::ShiftRight);
        keys.press(KeyCode::KeyW);
        assert!(bindings.pressed(&keys, "flight_forward"));
        assert!(bindings.pressed(&keys, "flight_boost"));
        assert!(!bindings.0.contains_key("control"));
        assert!(!bindings.0.contains_key("fast"));
    }
    #[test]
    fn canonical_replay_and_menu_actions_share_controls() {
        use crate::replay_shared::Action;
        use bevy::{input::keyboard::Key, prelude::ButtonInput};
        let mut keys = ButtonInput::default();
        keys.press(Key::PageDown);
        assert_eq!(menu_page_delta(&keys), Some(1));
        keys.reset_all();
        keys.press(Key::Character("B".into()));
        assert_eq!(menu_page_delta(&keys), None);
        keys.reset_all();
        keys.press(Key::Space);
        assert!(menu_select(&keys));
        for (key, expected) in [
            (Key::Space, Action::Play),
            (Key::ArrowLeft, Action::Reverse),
            (Key::ArrowRight, Action::Forward),
            (Key::ArrowUp, Action::Faster),
            (Key::ArrowDown, Action::Slower),
            (Key::Character(",".into()), Action::StepBack),
            (Key::Character(".".into()), Action::StepForward),
            (Key::Home, Action::Start),
            (Key::End, Action::End),
        ] {
            keys.reset_all();
            keys.press(key);
            let action = crate::replay_shared::keyboard(&keys).unwrap();
            assert_eq!(
                std::mem::discriminant(&action),
                std::mem::discriminant(&expected)
            );
            keys.clear();
            assert!(crate::replay_shared::keyboard(&keys).is_none());
        }
        keys.press(Key::Enter);
        assert!(!menu_select(&keys));
        assert!(matches!(
            crate::replay_shared::keyboard(&keys),
            Some(crate::replay_shared::Action::Resume)
        ));
    }

    #[test]
    fn menu_page_hotkeys_accept_both_cases_and_only_new_presses() {
        use bevy::{input::keyboard::Key, prelude::ButtonInput};
        for (key, delta) in [
            (Key::Character("n".into()), 1),
            (Key::Character("N".into()), 1),
            (Key::Character("p".into()), -1),
            (Key::Character("P".into()), -1),
            (Key::PageDown, 1),
            (Key::PageUp, -1),
        ] {
            let mut keys = ButtonInput::default();
            keys.press(key);
            assert_eq!(menu_page_delta(&keys), Some(delta));
            keys.clear();
            assert_eq!(menu_page_delta(&keys), None);
        }
    }

    #[test]
    fn recovery_taps_survive_until_the_next_tick_and_clear_on_pause() {
        use bevy::prelude::*;
        let mut input = PlayersInput::default();
        let mut bindings = std::array::from_fn(|_| None);
        bindings[1] = Some("Digit1".into());
        bindings[23] = Some("KeyB".into());
        let mut keys = ButtonInput::default();
        keys.press(KeyCode::Digit1);
        keys.press(KeyCode::KeyB);
        keys.press(KeyCode::Digit3);
        input.observe_recovery(&keys, &bindings);
        keys.release(KeyCode::Digit1);
        keys.release(KeyCode::KeyB);
        keys.clear();
        input.observe_recovery(&keys, &bindings);
        assert_eq!(input.take_recovery(), (1 << 1) | (1 << 23));
        assert_eq!(input.take_recovery(), 0);
        keys.press(KeyCode::Digit1);
        input.observe_recovery(&keys, &bindings);
        input.clear();
        assert_eq!(input.take_recovery(), 0);
        assert_eq!(binding_name(KeyCode::Digit1), Some("Digit1"));
        assert_eq!(binding_name(KeyCode::Digit2), Some("Digit2"));
        assert_eq!(binding_name(KeyCode::Digit3), Some("Digit3"));
    }

    #[test]
    fn start_hold_matches_original_instruction_measurements() {
        let held = [[1, 0, 0, 0]; crate::bridge::MAX_PLAYERS];
        let neutral = [[0; 4]; crate::bridge::MAX_PLAYERS];
        // Counters measured in GeneRally 1.2d.
        for (samples, expected) in [
            (vec![true; 211], 211),
            ([vec![false; 161], vec![true; 50]].concat(), 50),
            ([vec![true; 210], vec![false]].concat(), 0),
            ([vec![true; 209], vec![false, true]].concat(), 1),
            (vec![false; 211], 0),
        ] {
            let mut start = StartHold::default();
            for (tick, pressed) in samples.into_iter().enumerate() {
                start.observe(tick as f64 / 100., if pressed { held } else { neutral });
            }
            assert_eq!(start.counters, [expected; crate::bridge::MAX_PLAYERS]);
        }
        let mut start = StartHold::default();
        start.counters[0] = 255;
        start.observe(0., held);
        assert_eq!(start.counters[0], 0);
    }

    #[test]
    fn countdown_samples_at_100_hz_for_every_render_rate_and_player() {
        for fps in [30, 60, 144, 360] {
            let mut start = StartHold::default();
            let mut held = [[0; 4]; crate::bridge::MAX_PLAYERS];
            held[0][0] = 1;
            held[2][0] = 1;
            for frame in 0..=(2.1 * fps as f64).ceil() as usize {
                start.observe((frame as f64 / fps as f64).min(2.1), held);
            }
            let mut expected = [0; crate::bridge::MAX_PLAYERS];
            expected[0] = 211;
            expected[2] = 211;
            assert_eq!(start.counters, expected);
        }
    }

    #[test]
    fn physical_profile_bindings_keep_independent_short_taps() {
        use bevy::prelude::*;
        let mut bindings =
            std::array::from_fn(|_| reverserally_engine::profiles::default_bindings());
        bindings[1] = ["KeyW", "KeyS", "KeyA", "KeyD"].map(str::to_owned);
        let mut keys = ButtonInput::default();
        keys.press(KeyCode::ArrowUp);
        keys.press(KeyCode::KeyD);
        let (held, pressed) = sample_bindings(&keys, &bindings);
        assert_eq!(held[0], [1, 0, 0, 0]);
        assert_eq!(held[1], [0, 0, 0, 1]);
        let mut inputs = PlayersInput::default();
        inputs.observe(held, pressed);
        keys.release(KeyCode::ArrowUp);
        keys.release(KeyCode::KeyD);
        keys.clear();
        let (held, _) = sample_bindings(&keys, &bindings);
        let taps = inputs.take(held);
        assert_eq!(taps[0], [1, 0, 0, 0]);
        assert_eq!(taps[1], [0, 0, 0, 1]);
        assert_eq!(inputs.take(held), [[0; 4]; crate::bridge::MAX_PLAYERS]);
    }

    #[test]
    fn simultaneous_players_keep_taps_until_a_tick_and_block_held_keys_after_pause() {
        let mut input = PlayersInput::default();
        let neutral = [[0; 4]; crate::bridge::MAX_PLAYERS];
        let first = [[1, 0, 0, 1], [0, 1, 1, 0], [1, 0, 1, 0]];
        let pressed = std::array::from_fn(|i| first.get(i).copied().unwrap_or([0; 4]));
        input.observe(neutral, pressed);
        input.observe(neutral, neutral);
        assert_eq!(input.take(neutral), pressed);
        assert_eq!(input.take(neutral), neutral);

        input.observe(pressed, pressed);
        input.clear();
        input.observe(pressed, neutral);
        assert_eq!(input.take(pressed), neutral);
        input.observe(neutral, neutral);
        assert_eq!(input.take(neutral), neutral);
        input.observe(pressed, pressed);
        assert_eq!(input.take(pressed), pressed);
    }
}
