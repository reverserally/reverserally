//! Offer a newer signed release on the main menu and stage it on a worker.
//! The swap itself runs after the window closes; see `reverserally_visual::updater`.
use super::{
    Action, Menu,
    layout::{button, label, line},
};
use anyhow::{Result, anyhow};
use bevy::prelude::*;
use reverserally_visual::updater::{
    self,
    feed::Release,
    stage::{Cancelled, Progress},
};
use std::{sync::atomic::Ordering, thread::JoinHandle};

const INK: Color = Color::srgb_u8(0, 55, 76);
const BLUE: Color = Color::srgb_u8(0, 108, 150);
const RED: Color = Color::srgb_u8(170, 30, 30);
const PAPER: Color = Color::srgb_u8(220, 230, 238);
const MUTED: Color = Color::srgb_u8(80, 105, 120);

#[derive(Default)]
pub enum State {
    /// No check: a development build, checks turned off, or nothing newer.
    #[default]
    Idle,
    Checking(JoinHandle<Result<Option<Release>>>),
    Offered(Release),
    Preparing {
        release: Release,
        progress: Progress,
        worker: JoinHandle<Result<()>>,
        /// Percent last drawn, so the menu repaints only when it changes.
        shown: u64,
    },
    Failed {
        release: Release,
        error: String,
    },
    /// Staged; the window is closing to install it.
    Installing(Release),
}

/// Whether this launch may check: a feed-enabled package, checks on, a person at the menu.
pub fn allowed(args: &reverserally_core::Args) -> bool {
    updater::configured() && args.preferences.check_for_updates && !args.automated()
}

/// Start the check when the menu opens. It never delays the menu, and a
/// failure only reaches the log.
pub fn start(menu: &mut Menu) {
    if let Some(notice) = updater::take_notice() {
        // Startup recovery ran before the log opened.
        eprintln!("{notice}");
        menu.notify("Update", notice);
    }
    if !matches!(menu.update, State::Idle) || !menu.preferences.as_ref().is_some_and(allowed) {
        return;
    }
    let worker = std::thread::Builder::new()
        .name("update-check".into())
        .spawn(updater::check_for_updates);
    match worker {
        Ok(worker) => menu.update = State::Checking(worker),
        Err(error) => eprintln!("Cannot check for updates: {error}"),
    }
}

fn joined<T>(worker: JoinHandle<Result<T>>) -> Result<T> {
    worker
        .join()
        .unwrap_or_else(|_| Err(anyhow!("Update worker panicked")))
}

pub fn poll(mut menu: ResMut<Menu>, mut prompt: ResMut<reverserally_core::quit::Prompt>) {
    let finished = match &menu.update {
        State::Checking(worker) => worker.is_finished(),
        State::Preparing { worker, .. } => worker.is_finished(),
        _ => false,
    };
    if !finished {
        if let State::Preparing {
            release,
            progress,
            shown,
            ..
        } = &mut menu.update
        {
            let percent = progress.received.load(Ordering::Relaxed) * 100 / release.bytes;
            if percent != *shown {
                *shown = percent;
                menu.dirty = true;
            }
        }
        return;
    }
    menu.dirty = true;
    menu.update = match std::mem::take(&mut menu.update) {
        State::Checking(worker) => match joined(worker) {
            Ok(Some(release)) => {
                eprintln!("Update available: {}", release.version);
                State::Offered(release)
            }
            Ok(None) => State::Idle,
            Err(error) => {
                eprintln!("Update check failed: {error:#}");
                State::Idle
            }
        },
        State::Preparing {
            release, worker, ..
        } => match joined(worker) {
            Ok(()) => {
                updater::request_install(release.clone());
                // Flush pending edits and close the window, as a confirmed quit does.
                prompt.confirm();
                State::Installing(release)
            }
            Err(error) if error.is::<Cancelled>() => State::Offered(release),
            Err(error) => {
                eprintln!("Update failed: {error:#}");
                State::Failed {
                    release,
                    error: format!("{error:#}"),
                }
            }
        },
        other => other,
    };
}

pub fn act(menu: &mut Menu, action: Action) {
    menu.dirty = true;
    match action {
        Action::OpenUpdateNotes => {
            menu.update_notes = panel(&menu.update).is_some_and(|panel| panel.notes_button);
            return;
        }
        Action::CloseUpdateNotes => {
            menu.update_notes = false;
            return;
        }
        Action::InstallUpdate => menu.update_notes = false,
        _ => (),
    }
    match (action, std::mem::take(&mut menu.update)) {
        (Action::InstallUpdate, State::Offered(release) | State::Failed { release, .. }) => {
            let progress = Progress::default();
            let worker = {
                let (release, progress) = (release.clone(), progress.clone());
                std::thread::Builder::new()
                    .name("update-download".into())
                    .spawn(move || {
                        updater::stage::prepare(
                            &reverserally_engine::paths::executable_directory()?,
                            &release,
                            &progress,
                        )
                    })
            };
            menu.update = match worker {
                Ok(worker) => State::Preparing {
                    release,
                    progress,
                    worker,
                    shown: 0,
                },
                Err(error) => State::Failed {
                    release,
                    error: error.to_string(),
                },
            };
        }
        (Action::CancelUpdate, state) => {
            if let State::Preparing { progress, .. } = &state {
                progress.cancel.store(true, Ordering::Relaxed);
            }
            menu.update = state;
        }
        (_, state) => menu.update = state,
    }
}

pub const X: f32 = 755.;
pub const WIDTH: f32 = 250.;
/// Level with Exit, the last of Home's main buttons.
pub const BUTTON: [f32; 4] = [X, 505., WIDTH, 52.];
pub const NOTES_BUTTON: [f32; 4] = [X, 455., WIDTH, 36.];
const NOTES_SIZE: f32 = 14.;
/// Fira Mono advances 0.6 em per character, so the panel fits this many.
const COLUMNS: usize = (WIDTH / (NOTES_SIZE * 0.6)) as usize;
/// Lines that fit between the version and the notes button.
const LINES: usize = 14;

/// What the home screen shows for the current update state.
pub struct Panel {
    pub title: String,
    pub failed: bool,
    /// Notes or status, wrapped to the panel and cut with an ellipsis.
    pub notes: String,
    pub progress: Option<f32>,
    /// The full release notes open in a dialog.
    pub notes_button: bool,
    pub button: &'static str,
    pub action: Option<Action>,
}

/// Wrap text to `columns` characters and keep `lines` of it, ending a cut with
/// an ellipsis instead of a half-hidden line.
fn preview(text: &str, columns: usize, lines: usize) -> String {
    let mut wrapped: Vec<String> = Vec::new();
    for paragraph in text.lines().map(str::trim_end) {
        if paragraph.trim().is_empty() {
            if wrapped.last().is_some_and(|line| !line.is_empty()) {
                wrapped.push(String::new());
            }
            continue;
        }
        let mut current = String::new();
        for word in paragraph.split_whitespace() {
            let mut word: Vec<char> = word.chars().collect();
            while !word.is_empty() {
                let used = current.chars().count();
                let gap = usize::from(used > 0);
                if used + gap + word.len().min(columns) > columns {
                    wrapped.push(std::mem::take(&mut current));
                    continue;
                }
                if gap == 1 {
                    current.push(' ');
                }
                let take = word.len().min(columns);
                current.extend(word.drain(..take));
            }
        }
        wrapped.push(current);
    }
    while wrapped.last().is_some_and(String::is_empty) {
        wrapped.pop();
    }
    if wrapped.len() <= lines {
        return wrapped.join("\n");
    }
    wrapped.truncate(lines);
    while wrapped.last().is_some_and(String::is_empty) {
        wrapped.pop();
    }
    if let Some(last) = wrapped.last_mut() {
        let mut chars: Vec<char> = last.chars().collect();
        chars.truncate(columns - 1);
        while chars.last().is_some_and(|c| c.is_whitespace()) {
            chars.pop();
        }
        *last = chars.into_iter().chain(['…']).collect();
    }
    wrapped.join("\n")
}

pub fn panel(state: &State) -> Option<Panel> {
    let (release, notes, button, action) = match state {
        State::Idle | State::Checking(_) => return None,
        State::Offered(release) => (
            release,
            release.notes.clone(),
            "Update and restart",
            Some(Action::InstallUpdate),
        ),
        State::Preparing {
            release, progress, ..
        } => {
            let received = progress.received.load(Ordering::Relaxed);
            let cancelling = progress.cancel.load(Ordering::Relaxed);
            // Only the download can stop part way; checking the files is quick.
            let downloading = received < release.bytes;
            (
                release,
                if downloading {
                    format!(
                        "Downloading {} of {} MB",
                        received >> 20,
                        release.bytes.div_ceil(1 << 20)
                    )
                } else {
                    "Checking the downloaded files...".into()
                },
                if cancelling {
                    "Cancelling..."
                } else if downloading {
                    "Cancel"
                } else {
                    "Checking..."
                },
                (downloading && !cancelling).then_some(Action::CancelUpdate),
            )
        }
        State::Failed { release, error } => (
            release,
            format!("The update failed: {error}"),
            "Try again",
            Some(Action::InstallUpdate),
        ),
        State::Installing(release) => (
            release,
            "Closing to install the update. The game starts again afterwards.".into(),
            "Installing...",
            None,
        ),
    };
    let notes = if notes.trim().is_empty() {
        "No release notes.".into()
    } else {
        notes
    };
    Some(Panel {
        title: format!("ReverseRally {}", release.version),
        failed: matches!(state, State::Failed { .. }),
        notes: preview(&notes, COLUMNS, LINES),
        notes_button: !matches!(state, State::Installing(_)),
        progress: match state {
            State::Preparing { progress, .. } => Some(
                (progress.received.load(Ordering::Relaxed) as f32 / release.bytes as f32)
                    .clamp(0., 1.),
            ),
            _ => None,
        },
        button,
        action,
    })
}

/// The panel's notes or status, and the download bar while downloading.
pub fn details(commands: &mut Commands, root: Entity, panel: &Panel) {
    commands.spawn((
        Node {
            position_type: PositionType::Absolute,
            left: px(X - 10.),
            top: px(105.),
            width: px(WIDTH + 20.),
            height: px(BUTTON[1] + BUTTON[3] + 10. - 105.),
            border: UiRect::all(px(1)),
            ..default()
        },
        BorderColor::all(Color::srgba(0., 0.42, 0.59, 0.4)),
        ChildOf(root),
    ));
    label(
        commands,
        root,
        "Update available",
        X,
        117.,
        17.,
        if panel.failed { RED } else { BLUE },
    );
    label(commands, root, panel.title.clone(), X, 143., 14., INK);
    let top = if let Some(fraction) = panel.progress {
        for (width, color) in [
            (WIDTH, Color::srgba(0., 0.42, 0.59, 0.2)),
            (WIDTH * fraction, BLUE),
        ] {
            commands.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left: px(X),
                    top: px(172.),
                    width: px(width),
                    height: px(8.),
                    ..default()
                },
                BackgroundColor(color),
                ChildOf(root),
            ));
        }
        190.
    } else {
        172.
    };
    commands.spawn((
        Text::new(panel.notes.clone()),
        TextFont {
            font_size: FontSize::Px(NOTES_SIZE),
            ..default()
        },
        TextColor(INK),
        Node {
            position_type: PositionType::Absolute,
            left: px(X),
            top: px(top),
            width: px(WIDTH),
            max_height: px(NOTES_BUTTON[1] - 10. - top),
            overflow: Overflow::clip(),
            ..default()
        },
        ChildOf(root),
    ));
}

#[derive(Component)]
pub struct NotesScroll;

/// The full release notes over Home, with the update offer repeated.
pub fn notes_dialog(commands: &mut Commands, root: Entity, state: &State) {
    let Some(release) = (match state {
        State::Offered(release)
        | State::Preparing { release, .. }
        | State::Failed { release, .. } => Some(release),
        _ => None,
    }) else {
        return;
    };
    let overlay = commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                width: percent(100),
                height: percent(100),
                ..default()
            },
            GlobalZIndex(30),
            Interaction::default(),
            bevy::ui::FocusPolicy::Block,
            BackgroundColor(Color::srgba(0.86, 0.90, 0.93, 0.85)),
            ChildOf(root),
        ))
        .id();
    let panel = commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                left: px(120),
                top: px(90),
                width: px(800),
                height: px(590),
                border: UiRect::all(px(3)),
                ..default()
            },
            BorderColor::all(BLUE),
            BackgroundColor(PAPER),
            ChildOf(overlay),
        ))
        .id();
    label(
        commands,
        panel,
        format!("ReverseRally {}", release.version),
        25.,
        20.,
        25.,
        RED,
    );
    label(commands, panel, "Release notes", 25., 55., 16., BLUE);
    line(commands, panel, 25., 85., 744.);
    let content = commands
        .spawn((
            NotesScroll,
            ScrollPosition::default(),
            Node {
                position_type: PositionType::Absolute,
                left: px(25),
                top: px(100),
                width: px(744),
                height: px(390),
                overflow: Overflow::scroll_y(),
                ..default()
            },
            ChildOf(panel),
        ))
        .id();
    commands.spawn((
        Text::new(if release.notes.trim().is_empty() {
            "No release notes."
        } else {
            release.notes.as_str()
        }),
        TextFont {
            font_size: FontSize::Px(17.),
            ..default()
        },
        TextLayout::linebreak(LineBreak::WordOrCharacter),
        TextColor(INK),
        Node {
            width: percent(100),
            flex_shrink: 0.,
            ..default()
        },
        ChildOf(content),
    ));
    label(
        commands,
        panel,
        "Scroll: mouse wheel or Up / Down",
        25.,
        505.,
        14.,
        MUTED,
    );
    let install = matches!(state, State::Offered(_) | State::Failed { .. });
    if install {
        button(
            commands,
            panel,
            "Update now",
            [449., 530., 190., 36.],
            Some(Action::InstallUpdate),
            // Filled: Enter takes it.
            true,
            true,
        );
    }
    button(
        commands,
        panel,
        "Close",
        [649., 530., 120., 36.],
        Some(Action::CloseUpdateNotes),
        false,
        true,
    );
}

pub fn scroll_notes(
    menu: Res<Menu>,
    keys: Res<ButtonInput<bevy::input::keyboard::Key>>,
    window: Single<&Window>,
    mut wheel: MessageReader<bevy::input::mouse::MouseWheel>,
    mut scrolls: Query<(&mut ScrollPosition, &ComputedNode), With<NotesScroll>>,
) {
    use bevy::input::keyboard::Key;
    let mut delta = 0.;
    for event in wheel.read() {
        delta -= event.y
            * if event.unit == bevy::input::mouse::MouseScrollUnit::Line {
                36.
            } else {
                1.
            };
    }
    if !menu.update_notes || !window.focused {
        return;
    }
    if keys.pressed(Key::ArrowDown) {
        delta += 18.;
    }
    if keys.pressed(Key::ArrowUp) {
        delta -= 18.;
    }
    for (mut position, computed) in &mut scrolls {
        let max = ((computed.content_size().y - computed.size().y)
            * computed.inverse_scale_factor())
        .max(0.);
        position.y = (position.y + delta).clamp(0., max);
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use bevy::ecs::system::RunSystemOnce;
    use clap::Parser;

    pub fn release() -> Release {
        Release {
            schema: 1,
            platform: "linux-x64".into(),
            version: "1.0.0".into(),
            commit: "0123456789abcdef0123456789abcdef01234567".into(),
            url: "https://downloads.example.org/package.zip".into(),
            bytes: 4 << 20,
            sha256: "0".repeat(64),
            notes: "Faster menus.".into(),
        }
    }

    fn finished<T: Send + 'static>(
        result: impl FnOnce() -> Result<T> + Send + 'static,
    ) -> JoinHandle<Result<T>> {
        let worker = std::thread::spawn(result);
        while !worker.is_finished() {
            std::thread::yield_now();
        }
        worker
    }

    #[test]
    fn development_builds_never_check() {
        assert!(!updater::configured());
        let args = reverserally_core::Args::try_parse_from(["game"]).unwrap();
        assert!(args.preferences.check_for_updates);
        assert!(!allowed(&args));
        let mut menu = Menu {
            preferences: Some(args),
            ..default()
        };
        start(&mut menu);
        assert!(matches!(menu.update, State::Idle));
    }

    #[test]
    fn release_notes_open_in_a_dialog_that_closes_or_updates() {
        let mut menu = Menu {
            update: State::Offered(release()),
            ..default()
        };
        act(&mut menu, Action::OpenUpdateNotes);
        assert!(menu.update_notes);
        act(&mut menu, Action::CloseUpdateNotes);
        assert!(!menu.update_notes);
        // Updating from the dialog closes it; the worker starts as from Home.
        menu.update = State::Installing(release());
        menu.update_notes = true;
        act(&mut menu, Action::InstallUpdate);
        assert!(!menu.update_notes);
        act(&mut menu, Action::OpenUpdateNotes);
        assert!(!menu.update_notes, "nothing to read once installing");
    }

    #[test]
    fn workers_become_offers_failures_or_the_closing_install() {
        let mut world = World::new();
        world.init_resource::<reverserally_core::quit::Prompt>();
        fn outcome_in(world: &mut World, state: State) -> State {
            world.insert_resource(Menu {
                update: state,
                ..default()
            });
            world.run_system_once(poll).unwrap();
            std::mem::take(&mut world.resource_mut::<Menu>().update)
        }
        let mut outcome = |state| outcome_in(&mut world, state);
        assert!(matches!(
            outcome(State::Checking(finished(|| Ok(Some(release()))))),
            State::Offered(_)
        ));
        assert!(matches!(
            outcome(State::Checking(finished(|| Ok(None)))),
            State::Idle
        ));
        assert!(matches!(
            outcome(State::Checking(finished(|| Err(anyhow!("offline"))))),
            State::Idle
        ));
        let preparing = |result: fn() -> Result<()>| State::Preparing {
            release: release(),
            progress: Progress::default(),
            worker: finished(result),
            shown: 0,
        };
        assert!(matches!(
            outcome(preparing(|| Err(Cancelled.into()))),
            State::Offered(_)
        ));
        let State::Failed { error, .. } = outcome(preparing(|| Err(anyhow!("disk full")))) else {
            panic!("A failed download offers a retry");
        };
        assert_eq!(error, "disk full");
        assert!(
            !world
                .resource::<reverserally_core::quit::Prompt>()
                .blocking()
        );
        assert!(matches!(
            outcome_in(&mut world, preparing(|| Ok(()))),
            State::Installing(_)
        ));
        // Staged: pending edits flush and the window closes, as after a confirmed quit.
        assert!(
            world
                .resource::<reverserally_core::quit::Prompt>()
                .blocking()
        );
    }
}
