//! The menu hands the window to the desktop editor and back: what to open,
//! how the editor closes, and the session while the editor owns the window.
use bevy::prelude::*;
use std::path::PathBuf;

/// What to open in the desktop editor: a `.car` pack opens in Car mode, anything else in Track mode.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Request {
    pub file: Option<PathBuf>,
    /// Car to select once the pack has loaded.
    pub car: Option<u32>,
}

/// How the editor is being closed once unsaved changes are settled.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Leave {
    Menu,
    Quit,
}

/// Present while the editor owns the window, including during a test drive.
#[derive(Resource, Default)]
pub struct Session {
    /// A test drive is loading or running.
    pub suspended: bool,
    /// Exclusive fullscreen was switched to borderless for native dialogs.
    pub restore_fullscreen: bool,
    /// A toolbar button or window close asked to leave.
    pub leave: Option<Leave>,
    /// The window was closed during a test drive; ask about unsaved changes
    /// once the editor is back.
    pub quit_after_drive: bool,
}
