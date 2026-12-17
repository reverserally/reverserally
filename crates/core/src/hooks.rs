//! Calls between presentation crates that cannot depend on each other.
//!
//! `menu`, `render`, `race-ui` and `editor` compile in parallel, so where one
//! needs another the owner hands out its entry points instead:
//!
//! - [`Presentation`] holds the plugins of crates the App builder cannot name.
//!   The executable fills it and passes it to `menu::run`, `render::launch`
//!   and `render::run`.
//! - [`RenderHooks`] is inserted by `render::configure`, so every App that
//!   presents a session has it.
//! - [`MenuHooks`] is inserted by the menu App. Direct races have none.
//! - [`EditorHooks`] is inserted by `editor::configure`. Only desktop builds
//!   have the editor.
use crate::{Args, editor_handoff, simulation::Simulation, track};
use anyhow::Result;
use bevy::prelude::{App, Resource, World};
use std::{collections::HashSet, path::PathBuf};

/// A car's primary and secondary colours.
pub type CarColors = [[u8; 3]; 2];

/// Plugins configured by a crate that cannot depend on theirs.
#[derive(Clone, Copy)]
pub struct Presentation {
    /// `reverserally_render::render::configure`.
    pub render: fn(&mut App, &Presentation),
    /// `reverserally_menu::options::configure`. The race configures it for
    /// its pause menu.
    pub options: fn(&mut App),
    /// `reverserally_editor::editor::configure`, in builds with the editor.
    pub editor: Option<fn(&mut App)>,
    /// The executable's `--ui-script` runner.
    pub ui_script: fn(&mut App, &Args) -> Result<Option<UiScriptOutcome>>,
}

/// Result handle for an opt-in `--ui-script` run.
#[derive(Resource, Clone, Default)]
pub struct UiScriptOutcome(
    pub std::sync::Arc<std::sync::Mutex<Option<std::result::Result<(), String>>>>,
);

impl UiScriptOutcome {
    /// A script that did not finish failed.
    pub fn check(&self) -> Result<()> {
        match self.0.lock().unwrap().clone() {
            Some(Ok(())) => Ok(()),
            Some(Err(error)) => anyhow::bail!("UI script failed: {error}"),
            None => anyhow::bail!("UI script did not finish"),
        }
    }
}

/// Session presentation, for the menu and core loading.
#[derive(Resource, Clone, Copy)]
pub struct RenderHooks {
    pub start_prepared: fn(&mut World, Simulation, &Args, Option<track::Asset>) -> Result<()>,
    pub stop: fn(&mut World) -> Result<()>,
    /// Forget time spent loading so the race does not catch it up.
    pub reset_loading_clock: fn(&mut World),
    /// Apply live Options edits to the running scene.
    pub apply_options: fn(&mut World, &Args, &HashSet<&str>),
}

impl RenderHooks {
    /// For tests of crates below `render`, which present no scene.
    pub const NONE: Self = Self {
        start_prepared: |_, _, _, _| anyhow::bail!("No renderer in this test"),
        stop: |_| Ok(()),
        reset_loading_clock: |_| {},
        apply_options: |_, _, _| {},
    };

    pub fn get(world: &World) -> Self {
        *world
            .get_resource::<Self>()
            .expect("render::configure inserts RenderHooks")
    }
}

/// The main menu, for the editor, quit prompt and controller prompts.
#[derive(Resource, Clone, Copy)]
pub struct MenuHooks {
    /// Show the menu after the editor closed; `true` re-reads asset folders.
    pub show: fn(&mut World, bool),
    /// Queue the editor's test drive with this car, track and colours.
    pub start_test_drive: fn(&mut World, PathBuf, PathBuf, CarColors) -> Result<()>,
    pub take_quit_request: fn(&mut World) -> bool,
    /// Save menu state on exit: `None` while saving, then whether it saved.
    pub poll_quit_save: fn(&mut World, bool) -> Option<bool>,
    pub report_error: fn(&mut World, &str),
    /// Menu focus: open, profile key capture, typing, car picker.
    pub controller_context: fn(&World) -> (bool, bool, bool, bool),
}

impl MenuHooks {
    /// The menu's hooks, or `None` in a race started without the menu.
    pub fn get(world: &World) -> Option<Self> {
        world.get_resource::<Self>().copied()
    }
}

/// The track and car editor, for the menu and quit prompt.
#[derive(Resource, Clone, Copy)]
pub struct EditorHooks {
    pub open: fn(&mut World, editor_handoff::Request, &Args),
    /// Return from a test drive, with its error if it failed.
    pub resume: fn(&mut World, Option<String>),
    /// Whether the editor waits for its test drive.
    pub suspended: fn(&World) -> bool,
    /// The test drive started.
    pub driving: fn(&mut World),
    /// Ask about unsaved documents before the application exits; `true`
    /// when the editor took the request.
    pub intercept_quit: fn(&mut World) -> bool,
}

impl EditorHooks {
    /// The editor's hooks, or `None` in builds and Apps without it.
    pub fn get(world: &World) -> Option<Self> {
        world.get_resource::<Self>().copied()
    }

    /// Whether the editor waits for a test drive this App is running.
    pub fn suspended(world: &World) -> bool {
        Self::get(world).is_some_and(|editor| (editor.suspended)(world))
    }
}
