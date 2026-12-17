//! Opt-in UI scripts drive the real game window the way a keyboard does and
//! report each step. Keys enter as keyboard events, waits read game state,
//! and the window counts as focused while the script runs, so it can run
//! behind other windows. The script only supplies controls: physics, saved
//! data and replays are unchanged. Without `--ui-script` nothing here is
//! registered.
#[cfg(editor)]
mod controls;
mod keys;
mod runner;
mod script;
mod state;
#[cfg(test)]
mod tests;

use crate::Args;
use anyhow::{Context, Result, ensure};
use bevy::{
    input::{InputSystems, keyboard::KeyboardFocusLost},
    prelude::*,
    window::CursorMoved,
};
use runner::Runner;
use script::Script;

/// The script's result. `App::run` moves the app out, so the caller keeps a
/// handle and reads it after the app stops.
pub(crate) use reverserally_core::hooks::UiScriptOutcome as Outcome;

/// Prepare a script before the window opens: parse it and create its report.
/// Without `--ui-script` there is nothing to check afterwards.
pub(crate) fn configure(app: &mut App, args: &Args) -> Result<Option<Outcome>> {
    let (Some(script), Some(report)) = (&args.ui_script, &args.ui_report) else {
        return Ok(None);
    };
    ensure!(
        args.mode == crate::Mode::Interactive,
        "--ui-script drives an interactive window"
    );
    let text = std::fs::read_to_string(script)
        .with_context(|| format!("Cannot read UI script {}", script.display()))?;
    let parsed =
        Script::parse(&text).with_context(|| format!("Invalid UI script {}", script.display()))?;
    std::fs::create_dir(report)
        .with_context(|| format!("Cannot create new UI report directory {}", report.display()))?;
    // As the menu finds it: the chosen file, else the data folder's.
    let settings = match &args.settings_file {
        Some(file) => Some(file.clone()),
        None => reverserally_game::paths::data_directory(args.data_dir.as_deref())
            .ok()
            .map(|data| data.join("settings/settings.json")),
    };
    let runner = Runner::new(
        std::path::absolute(script)?,
        std::path::absolute(report)?,
        settings,
        parsed,
    );
    runner.write_report()?;
    println!(
        "UI script {}: {} steps, report {}",
        runner.script.display(),
        runner.steps.len(),
        runner.report.display()
    );
    Ok(Some(register(app, runner)))
}

/// The runner's systems: steps run first in each frame, before Bevy reads the
/// keyboard events they send.
fn register(app: &mut App, runner: Runner) -> Outcome {
    let outcome = Outcome::default();
    app.insert_resource(runner)
        .insert_resource(outcome.clone())
        .add_systems(First, (runner::step, hide_pointer))
        .add_systems(PreUpdate, keep_keys.before(InputSystems))
        .add_systems(Last, runner::interrupted.before(bevy::window::ExitSystems));
    outcome
}

/// The OS pointer neither hovers nor highlights menu or editor controls while
/// a script runs, wherever it rests: menus see no cursor and egui no pointer
/// moves. Only a script's own clicks move egui's pointer. Clearing the
/// position never warps the real cursor.
fn hide_pointer(
    mut windows: Query<&mut Window>,
    moved: Option<ResMut<Messages<CursorMoved>>>,
    #[cfg(editor)] egui: Option<ResMut<bevy_egui::EguiGlobalSettings>>,
) {
    for mut window in &mut windows {
        if window.physical_cursor_position().is_some() {
            window.set_physical_cursor_position(None);
        }
    }
    if let Some(mut moved) = moved {
        moved.clear();
    }
    #[cfg(editor)]
    if let Some(mut egui) = egui
        && egui
            .input_system_settings
            .run_write_window_pointer_moved_messages
    {
        egui.input_system_settings
            .run_write_window_pointer_moved_messages = false;
    }
}

/// Losing focus releases every key in Bevy; script keys stay held.
fn keep_keys(mut lost: ResMut<Messages<KeyboardFocusLost>>) {
    lost.clear();
}
