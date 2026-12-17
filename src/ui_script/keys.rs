//! Script keys become the keyboard events a real key sends.
use bevy::{
    input::{
        ButtonState,
        keyboard::{Key, KeyboardInput},
    },
    prelude::*,
};

/// Where a step runs: Bevy reads these keys like a real keyboard in this frame.
fn logical_key(code: KeyCode, shift: bool) -> (Key, Option<&'static str>) {
    let character = |lower: &'static str, upper: &'static str| {
        let text = if shift { upper } else { lower };
        (Key::Character(text.into()), Some(text))
    };
    macro_rules! letters {
        ($($code:ident $lower:literal $upper:literal),* $(,)?) => {
            match code {
                $(KeyCode::$code => return character($lower, $upper),)*
                _ => (),
            }
        };
    }
    letters!(
        KeyA "a" "A", KeyB "b" "B", KeyC "c" "C", KeyD "d" "D", KeyE "e" "E", KeyF "f" "F",
        KeyG "g" "G", KeyH "h" "H", KeyI "i" "I", KeyJ "j" "J", KeyK "k" "K", KeyL "l" "L",
        KeyM "m" "M", KeyN "n" "N", KeyO "o" "O", KeyP "p" "P", KeyQ "q" "Q", KeyR "r" "R",
        KeyS "s" "S", KeyT "t" "T", KeyU "u" "U", KeyV "v" "V", KeyW "w" "W", KeyX "x" "X",
        KeyY "y" "Y", KeyZ "z" "Z",
        Digit0 "0" ")", Digit1 "1" "!", Digit2 "2" "@", Digit3 "3" "#", Digit4 "4" "$",
        Digit5 "5" "%", Digit6 "6" "^", Digit7 "7" "&", Digit8 "8" "*", Digit9 "9" "(",
        Numpad0 "0" "0", Numpad1 "1" "1", Numpad2 "2" "2", Numpad3 "3" "3", Numpad4 "4" "4",
        Numpad5 "5" "5", Numpad6 "6" "6", Numpad7 "7" "7", Numpad8 "8" "8", Numpad9 "9" "9",
        Comma "," "<", Period "." ">", Slash "/" "?", Semicolon ";" ":", Quote "'" "\"",
        BracketLeft "[" "{", BracketRight "]" "}", Backslash "\\" "|", Backquote "`" "~",
        Minus "-" "_", Equal "=" "+", NumpadAdd "+" "+", NumpadSubtract "-" "-",
        NumpadMultiply "*" "*", NumpadDivide "/" "/", NumpadDecimal "." ".",
    );
    let key = match code {
        KeyCode::Enter => Key::Enter,
        KeyCode::Escape => Key::Escape,
        KeyCode::Space => return (Key::Space, Some(" ")),
        KeyCode::Tab => Key::Tab,
        KeyCode::Backspace => Key::Backspace,
        KeyCode::Delete => Key::Delete,
        KeyCode::Insert => Key::Insert,
        KeyCode::Home => Key::Home,
        KeyCode::End => Key::End,
        KeyCode::PageUp => Key::PageUp,
        KeyCode::PageDown => Key::PageDown,
        KeyCode::ArrowUp => Key::ArrowUp,
        KeyCode::ArrowDown => Key::ArrowDown,
        KeyCode::ArrowLeft => Key::ArrowLeft,
        KeyCode::ArrowRight => Key::ArrowRight,
        KeyCode::ShiftLeft | KeyCode::ShiftRight => Key::Shift,
        KeyCode::ControlLeft | KeyCode::ControlRight => Key::Control,
        KeyCode::AltLeft | KeyCode::AltRight => Key::Alt,
        KeyCode::SuperLeft | KeyCode::SuperRight => Key::Super,
        KeyCode::F1 => Key::F1,
        KeyCode::F2 => Key::F2,
        KeyCode::F3 => Key::F3,
        KeyCode::F4 => Key::F4,
        KeyCode::F5 => Key::F5,
        KeyCode::F6 => Key::F6,
        KeyCode::F7 => Key::F7,
        KeyCode::F8 => Key::F8,
        KeyCode::F9 => Key::F9,
        KeyCode::F10 => Key::F10,
        KeyCode::F11 => Key::F11,
        KeyCode::F12 => Key::F12,
        KeyCode::F13 => Key::F13,
        KeyCode::F14 => Key::F14,
        KeyCode::F15 => Key::F15,
        KeyCode::F16 => Key::F16,
        KeyCode::F17 => Key::F17,
        KeyCode::F18 => Key::F18,
        KeyCode::F19 => Key::F19,
        KeyCode::F20 => Key::F20,
        KeyCode::F21 => Key::F21,
        KeyCode::F22 => Key::F22,
        KeyCode::F23 => Key::F23,
        KeyCode::F24 => Key::F24,
        _ => Key::Unidentified(bevy::input::keyboard::NativeKey::Unidentified),
    };
    (key, None)
}

pub(super) fn send(
    world: &mut World,
    window: Entity,
    code: KeyCode,
    state: ButtonState,
    shift: bool,
) {
    let window = if window == Entity::PLACEHOLDER {
        world
            .query_filtered::<Entity, With<Window>>()
            .iter(world)
            .next()
            .unwrap_or(window)
    } else {
        window
    };
    let (logical_key, text) = logical_key(code, shift);
    world.write_message(KeyboardInput {
        key_code: code,
        logical_key,
        state,
        text: text
            .filter(|_| state == ButtonState::Pressed)
            .map(Into::into),
        repeat: false,
        window,
    });
}
