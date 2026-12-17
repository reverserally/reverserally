//! Race presentation is separate from the 100 Hz race clock and native session.
pub use reverserally_core::race::earned_points;
use reverserally_core::simulation::Simulation;
mod finish_text;
pub mod pause_standings;
mod standings;
mod touch;
use bevy::{
    input::{
        ButtonState,
        keyboard::{Key, KeyboardInput},
    },
    prelude::*,
};
pub use standings::{distance, performance};
use std::path::PathBuf;

use reverserally_core::ui_theme::{self, Part};
const PAPER: Color = Color::srgb_u8(220, 230, 238);
const INK: Color = Color::srgb_u8(0, 55, 76);
const BLUE: Color = Color::srgb_u8(0, 108, 150);
const MUTED: Color = Color::srgb_u8(85, 113, 132);
const LIGHT: Color = Color::srgb_u8(245, 245, 238);
const YELLOW: Color = ui_theme::rgb(ui_theme::YELLOW);
pub use reverserally_core::race_flow::{
    Action, COUNTDOWN_DURATION, Flow, LIGHT_INTERVAL, OpeningReplay, Phase, RESULTS_GUARD,
    ResultsPage, SaveDialog, TouchScrollSet,
};

const PAUSE_ITEMS: [(&str, Option<Action>); 7] = [
    ("Resume", Some(Action::Resume)),
    ("Restart", Some(Action::RequestRestart)),
    ("Replay", Some(Action::OpenReplay)),
    ("Settings", Some(Action::Options)),
    ("Standings", Some(Action::OpenStandings)),
    ("End session", Some(Action::RequestLeave)),
    ("End season", Some(Action::RequestEndSeason)),
];

/// What the paused session lets the pause menu offer.
#[derive(Clone, Copy, Debug, Default)]
struct PauseMenu {
    /// A rewind is resuming: only resuming and leaving remain.
    preparing: bool,
    qualifying: bool,
    /// The session has standings to show.
    standings: bool,
}

impl PauseMenu {
    fn of(sim: &Simulation, flow: &Flow) -> Self {
        Self {
            preparing: sim.rewind_resume_pending(),
            qualifying: sim.race.as_ref().is_some_and(|race| race.qualifying),
            standings: pause_standings::available(sim, flow),
        }
    }

    /// Whether the paused session can act on this choice now.
    fn offers(self, action: Action) -> bool {
        (action != Action::OpenStandings || self.standings)
            && (!self.preparing
                || matches!(
                    action,
                    Action::Resume | Action::RequestLeave | Action::RequestEndSeason
                ))
    }
}

fn pause_action(index: usize, menu: PauseMenu) -> Option<Action> {
    PAUSE_ITEMS[index]
        .1
        .map(|action| {
            if menu.qualifying && action == Action::RequestLeave {
                Action::RequestEndSession
            } else {
                action
            }
        })
        .filter(|&action| menu.offers(action))
}
#[derive(Component)]
pub struct PauseChoice(usize);
#[derive(Component)]
struct DisabledPauseItem;
#[derive(Component)]
pub struct PauseCaption {
    index: usize,
}
type ActionButton<'a> = (
    &'a Interaction,
    &'a Action,
    &'a mut BackgroundColor,
    Option<&'a PauseChoice>,
    Has<standings::YellowButton>,
    Has<pause_standings::DriverRow>,
    Has<pause_standings::Tab>,
);
type Presentation<'w> = (
    Res<'w, UiScale>,
    Option<Res<'w, reverserally_core::options_state::Editor>>,
    Option<Res<'w, reverserally_core::menu_shared::Season>>,
    Option<Res<'w, Cards>>,
    Option<Res<'w, crate::hud::modern::Preferences>>,
    Option<Res<'w, reverserally_core::input::PromptDevice>>,
    Option<Res<'w, crate::skill_estimate::Estimate>>,
    Option<Res<'w, crate::skill_estimate::Preference>>,
    Option<Res<'w, reverserally_core::render_shared::ViewState>>,
    Option<Res<'w, crate::skill_estimate::ShowAiSkills>>,
    Option<Res<'w, reverserally_core::custom_camera::CustomCamera>>,
);

#[derive(Resource, Default)]
pub struct Cards {
    path: PathBuf,
    started: serde_json::Value,
    generation: serde_json::Value,
    drivers: Vec<Option<Handle<Image>>>,
    pub(super) record: Option<Handle<Image>>,
    job: Option<std::thread::JoinHandle<anyhow::Result<Image>>>,
    revision: u64,
}

pub fn cards(
    sim: NonSend<Simulation>,
    mut cards: ResMut<Cards>,
    images: Option<ResMut<Assets<Image>>>,
) {
    let Some(mut images) = images else {
        return;
    };
    if cards.path != sim.log.path
        || cards.started != sim.log.manifest["started_unix_ms"]
        || cards.generation != sim.log.manifest["generation"]
    {
        let record = cards.record.take();
        for image in cards.drivers.drain(..).flatten().chain(record) {
            images.remove(image.id());
        }
        cards.path = sim.log.path.clone();
        cards.started = sim.log.manifest["started_unix_ms"].clone();
        cards.generation = sim.log.manifest["generation"].clone();
        cards.job = None;
        for player in &sim.log.launch.metadata.roster {
            let image = sim
                .log
                .launch
                .visual(&player.id)
                .and_then(|visual| {
                    reverserally_engine::assets::car_hd::storage::resolve(
                        visual,
                        &sim.log.launch.metadata.hd_models,
                    )
                })
                .inspect_err(|error| {
                    eprintln!("No card image for driver {}: {error:#}", player.id);
                })
                .ok()
                .map(reverserally_core::car::Asset::from)
                .map(|asset| images.add(asset.preview_image()));
            cards.drivers.push(image);
        }
        if let Some(record) = sim.log.launch.track.records.best().cloned()
            && (record.car_definition.is_some() || record.car_mesh.is_some())
        {
            let track = PathBuf::from(&sim.log.launch.track.source);
            let palette = Some(PathBuf::from(&sim.log.launch.track.palette_source));
            cards.job = Some(std::thread::spawn(move || {
                reverserally_core::record_preview::load_record_preview(
                    &record,
                    &track,
                    palette.as_deref(),
                    None,
                )
            }));
        }
        cards.revision += 1;
    }
    if cards.job.as_ref().is_some_and(|job| job.is_finished()) {
        match cards.job.take().unwrap().join() {
            Ok(Ok(image)) => cards.record = Some(images.add(image)),
            Ok(Err(error)) => eprintln!("No card image for the lap record car: {error:#}"),
            // The panic message has already been printed.
            Err(_) => {}
        }
        cards.revision += 1;
    }
}

trait FlowPauseExt {
    fn pause_action(&self, index: usize, menu: PauseMenu) -> Option<Action>;
    fn move_pause_cursor(&mut self, direction: isize, menu: PauseMenu);
}

impl FlowPauseExt for Flow {
    fn pause_action(&self, index: usize, menu: PauseMenu) -> Option<Action> {
        if self.network_pause {
            match index {
                0 => Some(Action::Resume),
                3 => Some(Action::Options),
                5 => Some(Action::Leave),
                _ => None,
            }
        } else {
            pause_action(index, menu)
        }
    }

    fn move_pause_cursor(&mut self, direction: isize, menu: PauseMenu) {
        let count = PAUSE_ITEMS.len();
        for _ in 0..count {
            self.pause_cursor =
                (self.pause_cursor as isize + direction).rem_euclid(count as isize) as usize;
            if self.pause_action(self.pause_cursor, menu).is_some() {
                break;
            }
        }
    }
}

#[derive(Component)]
pub struct Overlay;

pub fn allows_input(
    flow: Option<Res<Flow>>,
    benchmark: Option<Res<reverserally_core::benchmark::Run>>,
) -> bool {
    benchmark.is_none()
        && flow.is_some_and(|flow| {
            flow.save_dialog.is_none() && matches!(flow.phase, Phase::Racing | Phase::Paused)
        })
}

pub fn buttons(
    mut flow: ResMut<Flow>,
    mut interactions: Query<ActionButton<'_>, Changed<Interaction>>,
    window: Single<&Window>,
) {
    for (interaction, action, mut background, pause, yellow, row, tab) in &mut interactions {
        if let Some(choice) = pause {
            if window.focused && matches!(interaction, Interaction::Hovered | Interaction::Pressed)
            {
                flow.pause_cursor = choice.0;
            }
        } else if !matches!(action, Action::ConfirmDecision | Action::CancelDecision)
            // The standings colour their rows and tabs themselves.
            && !row
            && !tab
        {
            background.0 = if yellow {
                if *interaction == Interaction::Hovered {
                    Color::srgb_u8(255, 245, 115)
                } else {
                    YELLOW
                }
            } else if *interaction == Interaction::Hovered {
                BLUE
            } else {
                INK
            };
        }
        if window.focused && *interaction == Interaction::Pressed {
            flow.action = Some(*action);
        }
    }
}

pub fn pause_keyboard(
    mut flow: ResMut<Flow>,
    mut keys: ResMut<ButtonInput<Key>>,
    window: Single<&Window>,
    sim: NonSend<Simulation>,
    options: Option<Res<reverserally_core::options_state::Editor>>,
    custom: Option<Res<reverserally_core::custom_camera::CustomCamera>>,
) {
    if (flow.phase != Phase::Paused && flow.confirmation.is_none())
        || custom.is_some_and(|camera| camera.editing())
        || flow.save_dialog.is_some()
        || flow.standings.is_some()
        || sim.playback.is_some()
        || !window.focused
        || options.is_some_and(|editor| editor.open)
    {
        return;
    }
    if flow.confirmation.is_some() {
        if keys.just_pressed(Key::Escape) {
            flow.action = Some(Action::CancelDecision);
            keys.reset_all();
        } else if reverserally_core::input::confirm_pressed(&keys) {
            flow.action = Some(Action::ConfirmDecision);
            keys.reset_all();
        }
        return;
    }
    let menu = PauseMenu::of(&sim, &flow);
    if keys.just_pressed(Key::ArrowUp) || (keys.just_pressed(Key::Tab) && keys.pressed(Key::Shift))
    {
        flow.move_pause_cursor(-1, menu);
    } else if keys.just_pressed(Key::ArrowDown) || keys.just_pressed(Key::Tab) {
        flow.move_pause_cursor(1, menu);
    }
    if keys.just_pressed(Key::Enter) {
        flow.action = flow.pause_action(flow.pause_cursor, menu);
        keys.reset_all();
    }
}

pub fn pause_selection(
    flow: Res<Flow>,
    mut rows: Query<(&PauseChoice, &mut BackgroundColor)>,
    mut captions: Query<(&PauseCaption, &mut TextColor)>,
) {
    for (choice, mut background) in &mut rows {
        background.0 = if choice.0 == flow.pause_cursor {
            Color::srgb_u8(200, 215, 226)
        } else {
            Color::NONE
        };
    }
    for (caption, mut color) in &mut captions {
        color.0 = if caption.index == flow.pause_cursor {
            Color::srgb_u8(230, 0, 0)
        } else {
            Color::srgb_u8(0, 55, 76)
        };
    }
}

pub fn save_keyboard(
    mut flow: ResMut<Flow>,
    mut keys: ResMut<ButtonInput<Key>>,
    physical_keys: Res<ButtonInput<KeyCode>>,
    mut events: MessageReader<KeyboardInput>,
    window: Single<(Entity, &Window)>,
    #[cfg(target_os = "android")] mut text_open: Local<bool>,
) {
    #[cfg(target_os = "android")]
    if flow.android_app {
        events.clear();
        keys.reset_all();
        touch::save_keyboard(&mut flow, &mut text_open);
        return;
    }
    let Some(dialog) = &mut flow.save_dialog else {
        events.clear();
        return;
    };
    let (entity, window) = *window;
    if window.focused && dialog.pending.is_none() {
        if keys.just_pressed(Key::Escape) {
            flow.action = Some(Action::CancelSave);
        } else if keys.just_pressed(Key::Enter) {
            flow.action = Some(Action::ConfirmSave);
        } else if (physical_keys.pressed(KeyCode::ControlLeft)
            || physical_keys.pressed(KeyCode::ControlRight)
            || physical_keys.pressed(KeyCode::SuperLeft)
            || physical_keys.pressed(KeyCode::SuperRight))
            && (keys.just_pressed(Key::Character("a".into()))
                || keys.just_pressed(Key::Character("A".into())))
        {
            dialog.select_all = true;
        } else {
            for event in events
                .read()
                .filter(|e| e.state == ButtonState::Pressed && e.window == entity)
            {
                if event.logical_key == Key::Backspace {
                    if dialog.select_all {
                        dialog.name.clear();
                    } else {
                        dialog.name.pop();
                    }
                    dialog.select_all = false;
                    dialog.status.clear();
                } else if let Some(text) = &event.text
                    && !text.chars().any(char::is_control)
                {
                    if dialog.select_all {
                        dialog.name.clear();
                    }
                    dialog.select_all = false;
                    if dialog.name.len() + text.len() <= 120 {
                        dialog.name.push_str(text);
                    }
                    dialog.status.clear();
                }
            }
        }
    }
    events.clear();
    keys.reset_all();
}

fn text(
    commands: &mut Commands,
    parent: Entity,
    value: impl Into<String>,
    size: f32,
    color: Color,
) {
    commands.spawn((
        Text::new(value),
        TextFont {
            font_size: FontSize::Px(size),
            ..default()
        },
        TextColor(color),
        ChildOf(parent),
    ));
}

fn column(commands: &mut Commands, parent: Entity, width: f32, compact: bool) -> Entity {
    commands
        .spawn((
            Node {
                width: percent(width),
                flex_direction: FlexDirection::Column,
                row_gap: px(if compact { 6. } else { 14. }),
                padding: UiRect::all(px(18)),
                ..default()
            },
            ChildOf(parent),
        ))
        .id()
}

fn button(commands: &mut Commands, parent: Entity, label: &str, action: Action) {
    let entity = commands
        .spawn((
            Button,
            action,
            Node {
                padding: UiRect::axes(px(25), px(14)),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            BackgroundColor(INK),
            ChildOf(parent),
        ))
        .id();
    text(commands, entity, label, 20., PAPER);
}

fn pause_label(
    commands: &mut Commands,
    parent: Entity,
    value: &str,
    rgb: [u8; 3],
    factor: f32,
) -> Entity {
    commands
        .spawn((
            Text::new(value),
            TextFont {
                font_size: FontSize::Px(22. * factor),
                ..default()
            },
            TextColor(Color::srgb_u8(rgb[0], rgb[1], rgb[2])),
            TextLayout::no_wrap(),
            Node {
                flex_shrink: 0.,
                ..default()
            },
            bevy::ui::FocusPolicy::Pass,
            ChildOf(parent),
        ))
        .id()
}

fn pause_menu(commands: &mut Commands, root: Entity, flow: &Flow, factor: f32, menu: PauseMenu) {
    let panel = commands
        .spawn((
            Node {
                width: px(if flow.android_app { 300. } else { 260. } * factor),
                height: px(if flow.android_app {
                    312. * factor
                } else if flow.network_pause {
                    224. * factor
                } else {
                    368. * factor
                }),
                border: UiRect::all(px(3. * factor)),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                padding: UiRect::top(px(17. * factor)),
                ..default()
            },
            BackgroundColor(PAPER),
            BorderColor::all(BLUE),
            ChildOf(root),
        ))
        .id();
    pause_label(
        commands,
        panel,
        if flow.network_pause {
            "Paused · AI"
        } else {
            "Game paused"
        },
        [0, 108, 150],
        factor,
    );
    commands.spawn((
        Node {
            width: px(212. * factor),
            height: px(3. * factor),
            flex_shrink: 0.,
            margin: UiRect {
                top: px(13. * factor),
                bottom: px(20. * factor),
                ..default()
            },
            ..default()
        },
        BackgroundColor(Color::srgb_u8(159, 180, 198)),
        ChildOf(panel),
    ));
    for (index, (label, _)) in PAUSE_ITEMS.iter().enumerate() {
        if (flow.network_pause || flow.android_app) && flow.pause_action(index, menu).is_none() {
            continue;
        }
        let label = if flow.network_pause && index == 5 {
            &"Leave race"
        } else {
            label
        };
        let row = commands
            .spawn((
                Node {
                    width: px(if flow.android_app { 260. } else { 188. } * factor),
                    height: px(if flow.android_app { 52. } else { 36. } * factor),
                    flex_shrink: 0.,
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    ..default()
                },
                BackgroundColor(Color::NONE),
                ChildOf(panel),
            ))
            .id();
        if let Some(action) = flow.pause_action(index, menu) {
            commands
                .entity(row)
                .insert((Button, action, PauseChoice(index)));
            let caption = pause_label(commands, row, label, [0, 55, 76], factor);
            commands.entity(caption).insert(PauseCaption { index });
        } else {
            commands.entity(row).insert(DisabledPauseItem);
            pause_label(commands, row, label, [140, 156, 170], factor);
        }
    }
}

pub fn paint(
    mut commands: Commands,
    sim: NonSend<Simulation>,
    flow: Res<Flow>,
    window: Single<&Window>,
    overlays: (
        Query<Entity, With<Overlay>>,
        Query<Entity, With<ui_theme::NoticeStack>>,
    ),
    mut previous: Local<Option<String>>,
    presentation: Presentation<'_>,
) {
    let (scale, options, season, cards, hud, device, estimate, preference, view, ai_skills, custom) =
        presentation;
    // The lights hold, and say so, only while focus loss pauses.
    let attended = view
        .as_ref()
        .map_or(window.focused, |view| view.attended(&window));
    let ai_skills = ai_skills.is_some_and(|show| show.0);
    // The briefing and the results include the adaptive AI's estimate.
    let skill = estimate
        .as_deref()
        .filter(|_| matches!(flow.phase, Phase::Briefing | Phase::Results))
        .and_then(|estimate| estimate.on_screens(preference.as_deref()));
    let modern = hud.as_ref().is_some_and(|hud| hud.is_modern());
    let prompt = reverserally_core::input::action_label(
        &reverserally_core::input::shortcuts(options.as_deref()),
        "confirm",
        device.as_ref().and_then(|d| d.0),
    );
    let rewinding = sim.rewinding() && !sim.rewind_resume_pending();
    let wave_lights = (flow.phase == Phase::Racing)
        .then(|| reverserally_core::wave_start::visible_lights(&sim))
        .flatten();
    // Camera adjustment clears the view; its own notice explains the controls.
    let kind = if options.as_ref().is_some_and(|editor| editor.open)
        || custom.is_some_and(|camera| camera.editing())
        || rewinding
        || (sim.playback.is_some() && flow.save_dialog.is_none())
    {
        String::new()
    } else if flow.race_skip.is_some() && flow.phase == Phase::Racing {
        "race-skip".into()
    } else if flow.phase == Phase::Racing && sim.skip_target().is_some() {
        if sim
            .race
            .as_ref()
            .is_some_and(|race| race.individual_starts())
        {
            "rally-wait".into()
        } else {
            "circuit-finish-wait".into()
        }
    } else if let Some(lights) = wave_lights {
        format!(
            "wave-{}-{}-{}-{}-{modern}",
            lights.key, lights.lit, lights.go, attended
        )
    } else if let Some(action) = flow.confirmation {
        format!(
            "confirm-{action:?}-{}-{}",
            window.physical_width(),
            window.physical_height()
        )
    } else if flow.save_dialog.is_none()
        && flow.phase != Phase::Paused
        && !sim.has_start_sequence()
        && !sim.rewind_resume_pending()
        && !sim.rewinding()
    {
        String::new()
    } else if let Some(d) = &flow.save_dialog {
        format!(
            "save-{:?}",
            (&d.name, &d.status, d.select_all, d.pending.is_some())
        )
    } else {
        match flow.phase {
            Phase::Briefing => format!(
                "briefing-{}-{}-{skill:?}-{ai_skills}",
                flow.driver_page,
                cards.as_ref().map_or(0, |c| c.revision)
            ),
            Phase::Countdown => format!("countdown-{}-{}-{modern}", flow.lit_lights(), attended),
            Phase::Preparing => "preparing".into(),
            Phase::Racing if sim.race.as_ref().is_some_and(|race| race.complete()) => {
                "race-complete".into()
            }
            Phase::Racing => String::new(),
            Phase::Paused => format!(
                "paused-{}-{}-{}-{:?}-{}-{ai_skills}",
                flow.replay_status,
                window.physical_width(),
                window.physical_height(),
                pause_standings::key(
                    &sim,
                    &flow,
                    season.as_deref(),
                    hud.as_ref().map(|hud| hud.positions()).unwrap_or_default()
                ),
                cards.as_ref().map_or(0, |c| c.revision)
            ),
            Phase::Results => format!(
                "results-{}-{:?}-{:?}-{:?}-{:?}-{}-{}-{:?}-{:?}-{skill:?}-{ai_skills}",
                flow.replay_status,
                sim.profile_statistics_error,
                sim.result_database_error,
                season.as_ref().map(|season| {
                    (
                        (0..sim.current.count)
                            .map(|driver| season.standing_key(driver))
                            .collect::<Vec<_>>(),
                        season.champions(),
                        season.next_form(),
                    )
                }),
                flow.results_page,
                cards.as_ref().map_or(0, |c| c.revision),
                flow.driver_page,
                (
                    sim.log.launch.track.records.available,
                    sim.log.launch.track.records.best().map(|r| r.centiseconds)
                ),
                pause_standings::key(
                    &sim,
                    &flow,
                    season.as_deref(),
                    hud.as_ref().map(|hud| hud.positions()).unwrap_or_default()
                ),
            ),
        }
    };
    let overlay_key = format!("{kind}-{prompt}");
    if previous.as_ref() == Some(&overlay_key) {
        return;
    }
    *previous = Some(overlay_key);
    let (old, stacks) = overlays;
    for entity in &old {
        commands.entity(entity).despawn();
    }
    if kind.is_empty() {
        return;
    }
    // Prompts sit at the top centre with the other notices, not over the track.
    let notice = |commands: &mut Commands, root: Entity, title: Option<&str>, line: &[Part]| {
        let parent = stacks.iter().next().unwrap_or(root);
        let notice = ui_theme::notice(commands, parent, title, line);
        commands.entity(notice).insert(Overlay);
    };
    let root = commands
        .spawn((
            Overlay,
            GlobalZIndex(50),
            Node {
                position_type: PositionType::Absolute,
                width: percent(100),
                height: percent(100),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            BackgroundColor(if flow.save_dialog.is_some() {
                Color::srgba(0.015, 0.04, 0.06, 0.65)
            } else if flow.standings_open() {
                // Dims the track so the tables read cleanly.
                Color::srgba(0.015, 0.04, 0.06, 0.45)
            } else {
                Color::NONE
            }),
        ))
        .id();
    if flow.android_app
        && (flow.confirmation.is_some()
            || flow.save_dialog.is_some()
            || matches!(flow.phase, Phase::Paused | Phase::Briefing | Phase::Results))
    {
        touch::draw(
            &mut commands,
            root,
            touch::View {
                sim: &sim,
                flow: &flow,
                season: season.as_deref(),
                cards: cards.as_deref(),
                skills: standings::Skills {
                    estimate: skill.as_ref(),
                    ai: ai_skills,
                },
                positions: hud.as_ref().map(|hud| hud.positions()).unwrap_or_default(),
            },
            scale.0,
            reverserally_core::touch_ui::usable_rect(&window),
        );
        return;
    }
    if flow.android_app
        && matches!(
            kind.as_str(),
            "race-skip" | "rally-wait" | "circuit-finish-wait"
        )
    {
        // Touch skips and cancels with the button beside pause.
        let line = match kind.as_str() {
            "race-skip" => "Simulating... Tap Cancel to stop",
            "rally-wait" => "Tap Skip wait to jump to your start",
            _ => "Tap Skip to results to finish the race",
        };
        notice(&mut commands, root, None, &[Part::Text(line)]);
        return;
    }
    if matches!(
        kind.as_str(),
        "race-skip" | "rally-wait" | "circuit-finish-wait"
    ) {
        let destination = if kind == "circuit-finish-wait" {
            "to skip to results"
        } else {
            "to skip wait"
        };
        let unbound = format!("Bind Confirm {destination}");
        let line = if kind == "race-skip" {
            vec![
                Part::Text("Simulating... Press"),
                Part::Key(&prompt),
                Part::Text("to cancel"),
            ]
        } else if prompt == "Unbound" {
            vec![Part::Text(&unbound)]
        } else {
            vec![
                Part::Text("Press"),
                Part::Key(&prompt),
                Part::Text(destination),
            ]
        };
        notice(&mut commands, root, None, &line);
        return;
    }
    if kind == "preparing" {
        notice(&mut commands, root, None, &[Part::Text("Resuming...")]);
        return;
    }
    if kind == "race-complete" {
        let title = if sim.race.as_ref().is_some_and(|race| race.qualifying) {
            "Qualifying complete"
        } else {
            "Race complete"
        };
        let line = if flow.android_app {
            Vec::new()
        } else if prompt == "Unbound" {
            vec![Part::Text("Bind Confirm to continue")]
        } else {
            vec![
                Part::Text("Press"),
                Part::Key(&prompt),
                Part::Text("to continue"),
            ]
        };
        notice(&mut commands, root, Some(title), &line);
        return;
    }
    if flow.phase == Phase::Countdown || wave_lights.is_some() {
        let corner = commands
            .spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left: px(if modern {
                        (window.width() / scale.0 - 174.) * 0.5
                    } else {
                        24.
                    }),
                    top: px(24),
                    flex_direction: FlexDirection::Column,
                    row_gap: px(12),
                    ..default()
                },
                ChildOf(root),
            ))
            .id();
        // A square glass housing like the other panels; the lamps stay round.
        let lights = commands
            .spawn((
                Node {
                    column_gap: px(12),
                    padding: UiRect::all(px(12)),
                    ..default()
                },
                BackgroundColor(ui_theme::GLASS),
                ChildOf(corner),
            ))
            .id();
        for index in 0..3 {
            commands.spawn((
                Node {
                    width: px(42),
                    height: px(42),
                    border_radius: BorderRadius::MAX,
                    ..default()
                },
                BackgroundColor(if wave_lights.is_some_and(|lights| lights.go) {
                    Color::srgb_u8(48, 230, 100)
                } else if index < wave_lights.map_or_else(|| flow.lit_lights(), |lights| lights.lit)
                {
                    Color::srgb_u8(255, 48, 36)
                } else {
                    Color::srgb_u8(66, 31, 31)
                }),
                ChildOf(lights),
            ));
        }
        if !attended {
            ui_theme::notice(
                &mut commands,
                corner,
                None,
                &[Part::Text("Countdown paused / return to the game")],
            );
        }
        return;
    }
    if let Some(action) = flow.confirmation {
        let panel = commands
            .spawn((
                Node {
                    width: px(500.),
                    border: UiRect::all(px(3)),
                    padding: UiRect::all(px(28)),
                    flex_direction: FlexDirection::Column,
                    row_gap: px(24),
                    ..default()
                },
                BackgroundColor(PAPER),
                BorderColor::all(BLUE),
                ChildOf(root),
            ))
            .id();
        text(
            &mut commands,
            panel,
            if action == Action::Restart {
                "Are you sure you want to restart the session?"
            } else if action == Action::EndSeason {
                "Are you sure you want to end the season?"
            } else {
                "Are you sure you want to end the session?"
            },
            24.,
            INK,
        );
        let actions = commands
            .spawn((
                Node {
                    column_gap: px(16),
                    justify_content: JustifyContent::End,
                    ..default()
                },
                ChildOf(panel),
            ))
            .id();
        button(&mut commands, actions, "Yes", Action::ConfirmDecision);
        button(&mut commands, actions, "No", Action::CancelDecision);
        return;
    }
    if flow.standings_open() && flow.save_dialog.is_none() {
        pause_standings::paint(
            &mut commands,
            root,
            &pause_standings::Screen {
                sim: &sim,
                flow: &flow,
                season: season.as_deref(),
                cards: cards.as_deref(),
                positions: hud.as_ref().map(|hud| hud.positions()).unwrap_or_default(),
                ai_skills,
            },
        );
        return;
    }
    if flow.phase == Phase::Paused && flow.save_dialog.is_none() {
        let factor = if flow.android_app {
            1. / scale.0.max(0.01)
        } else {
            (window.width() / 1280.).min(window.height() / 734.) / scale.0.max(0.01)
        };
        pause_menu(
            &mut commands,
            root,
            &flow,
            factor,
            PauseMenu::of(&sim, &flow),
        );
        return;
    }
    let panel = commands
        .spawn((
            Node {
                width: px(890),
                padding: UiRect::all(px(if flow.phase == Phase::Results { 24 } else { 30 })),
                flex_direction: FlexDirection::Column,
                row_gap: px(if sim.current.count > 6 {
                    3
                } else if flow.phase == Phase::Results {
                    8
                } else {
                    16
                }),
                ..default()
            },
            BackgroundColor(if flow.save_dialog.is_some() {
                PAPER
            } else {
                ui_theme::GLASS
            }),
            ChildOf(root),
        ))
        .id();
    if let Some(dialog) = &flow.save_dialog {
        text(&mut commands, panel, "SAVE REPLAY", 36., INK);
        text(
            &mut commands,
            panel,
            "Save the entire available recording, including every recorded driver.",
            21.,
            INK,
        );
        text(
            &mut commands,
            panel,
            "Replay name (.rrr is added automatically)",
            20.,
            BLUE,
        );
        let field = commands
            .spawn((
                Node {
                    padding: UiRect::all(px(16)),
                    min_height: px(56),
                    ..default()
                },
                BackgroundColor(if dialog.select_all { BLUE } else { INK }),
                ChildOf(panel),
            ))
            .id();
        text(
            &mut commands,
            field,
            format!("{}|", dialog.name),
            23.,
            PAPER,
        );
        text(
            &mut commands,
            panel,
            "Type to edit / Backspace to delete / Ctrl+A to select all",
            18.,
            MUTED,
        );
        text(
            &mut commands,
            panel,
            format!("Folder: {}", flow.replay_directory.display()),
            18.,
            MUTED,
        );
        if !dialog.status.is_empty() {
            text(&mut commands, panel, &dialog.status, 20., BLUE);
        }
        if dialog.pending.is_none() {
            let actions = commands
                .spawn((
                    Node {
                        column_gap: px(16),
                        justify_content: JustifyContent::End,
                        ..default()
                    },
                    ChildOf(panel),
                ))
                .id();
            button(&mut commands, actions, "Back / Esc", Action::CancelSave);
            button(&mut commands, actions, "Save / Enter", Action::ConfirmSave);
        }
        return;
    }
    if flow.phase == Phase::Results {
        standings::results(
            &mut commands,
            panel,
            &sim,
            season.as_deref(),
            &flow,
            cards.as_deref(),
            standings::Skills {
                estimate: skill.as_ref(),
                ai: ai_skills,
            },
        );
        return;
    }
    standings::briefing(
        &mut commands,
        panel,
        &sim,
        &flow,
        cards.as_deref(),
        standings::Skills {
            estimate: skill.as_ref(),
            ai: ai_skills,
        },
    );
}

pub fn start_pressed(keys: &ButtonInput<Key>, action: Option<Action>) -> bool {
    keys.just_pressed(Key::Enter) || matches!(action, Some(Action::Start | Action::Resume))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pause_navigation_wraps_and_skips_unavailable_actions() {
        let menu = |preparing, qualifying, standings| PauseMenu {
            preparing,
            qualifying,
            standings,
        };
        let practice = menu(false, false, false);
        let mut flow = Flow::new(true);
        flow.phase = Phase::Racing;
        assert!(flow.pause());
        assert_eq!(PAUSE_ITEMS[flow.pause_cursor].1, Some(Action::Resume));
        for expected in [
            Action::RequestRestart,
            Action::OpenReplay,
            Action::Options,
            Action::RequestLeave,
            Action::RequestEndSeason,
            Action::Resume,
        ] {
            flow.move_pause_cursor(1, practice);
            assert_eq!(PAUSE_ITEMS[flow.pause_cursor].1, Some(expected));
        }
        flow.move_pause_cursor(-1, practice);
        assert_eq!(
            PAUSE_ITEMS[flow.pause_cursor].1,
            Some(Action::RequestEndSeason)
        );
        flow.move_pause_cursor(-1, practice);
        assert_eq!(PAUSE_ITEMS[flow.pause_cursor].1, Some(Action::RequestLeave));
        flow.move_pause_cursor(-1, practice);
        assert_eq!(PAUSE_ITEMS[flow.pause_cursor].1, Some(Action::Options));
        // A session with a field stops at the standings.
        flow.move_pause_cursor(1, menu(false, false, true));
        assert_eq!(
            flow.pause_action(flow.pause_cursor, menu(false, false, true)),
            Some(Action::OpenStandings)
        );
        flow.reset();
        assert_eq!(flow.pause_cursor, 0);
        let preparing = menu(true, false, true);
        flow.move_pause_cursor(1, preparing);
        assert_eq!(
            pause_action(flow.pause_cursor, preparing),
            Some(Action::RequestLeave)
        );
        flow.move_pause_cursor(1, preparing);
        assert_eq!(
            pause_action(flow.pause_cursor, preparing),
            Some(Action::RequestEndSeason)
        );
        flow.move_pause_cursor(1, preparing);
        assert_eq!(
            pause_action(flow.pause_cursor, preparing),
            Some(Action::Resume)
        );
        assert!(pause_action(1, preparing).is_none());
        assert!(pause_action(2, preparing).is_none());
        assert!(pause_action(4, preparing).is_none());
        let qualifying = menu(false, true, false);
        flow.move_pause_cursor(-1, qualifying);
        assert_eq!(
            pause_action(flow.pause_cursor, qualifying),
            Some(Action::RequestEndSeason)
        );
        flow.move_pause_cursor(-1, qualifying);
        assert_eq!(
            pause_action(flow.pause_cursor, qualifying),
            Some(Action::RequestEndSession)
        );
        assert!(pause_action(flow.pause_cursor, menu(true, true, false)).is_none());
        flow.move_pause_cursor(1, menu(true, true, false));
        assert_eq!(
            pause_action(flow.pause_cursor, menu(true, true, false)),
            Some(Action::RequestEndSeason)
        );
        // Network pauses keep their own menu.
        flow.network_pause = true;
        assert!(flow.pause_action(4, menu(false, false, true)).is_none());
    }

    #[test]
    fn countdown_samples_go_once_and_freezes_on_focus_loss() {
        let mut flow = Flow::new(true);
        let held = [[1, 0, 0, 0]; reverserally_core::bridge::MAX_PLAYERS];
        flow.update_inputs(20., true, false, held);
        assert_eq!(flow.start_hold.counters[0], 0);
        flow.update_inputs(0., true, true, held);
        assert_eq!(flow.start_hold.counters[0], 1);
        flow.update_inputs(50., false, false, held);
        assert_eq!(flow.start_hold.counters[0], 1);
        assert!(flow.update_inputs(2.1, true, false, held));
        assert_eq!(flow.start_hold.counters[0], 211);
        flow.update_inputs(1., true, false, held);
        assert_eq!(flow.start_hold.counters[0], 211);
        flow.reset();
        assert_eq!(flow.start_hold.counters[0], 0);
    }
    #[test]
    fn save_dialog_consumes_text_and_does_not_resume_the_race() {
        let mut flow = Flow::new(true);
        flow.phase = Phase::Paused;
        flow.save_dialog = Some(SaveDialog {
            name: "race-default".into(),
            status: String::new(),
            select_all: true,
            pending: None,
            saved_name: String::new(),
        });
        let mut app = App::new();
        app.insert_resource(flow)
            .init_resource::<ButtonInput<Key>>()
            .init_resource::<ButtonInput<KeyCode>>()
            .add_message::<KeyboardInput>()
            .add_systems(Update, save_keyboard);
        let window = app
            .world_mut()
            .spawn(Window {
                focused: true,
                ..default()
            })
            .id();
        app.world_mut().write_message(KeyboardInput {
            key_code: KeyCode::KeyR,
            logical_key: Key::Character("r".into()),
            state: ButtonState::Pressed,
            text: Some("Surkit race".into()),
            repeat: false,
            window,
        });
        app.update();
        assert_eq!(
            app.world()
                .resource::<Flow>()
                .save_dialog
                .as_ref()
                .unwrap()
                .name,
            "Surkit race"
        );
        app.world_mut()
            .resource_mut::<ButtonInput<Key>>()
            .press(Key::Enter);
        app.update();
        assert!(matches!(
            app.world().resource::<Flow>().action,
            Some(Action::ConfirmSave)
        ));
        assert_eq!(app.world().resource::<Flow>().phase, Phase::Paused);
        assert!(
            !app.world()
                .resource::<ButtonInput<Key>>()
                .pressed(Key::Enter)
        );
        app.world_mut()
            .resource_mut::<ButtonInput<Key>>()
            .press(Key::Escape);
        app.update();
        assert!(matches!(
            app.world().resource::<Flow>().action,
            Some(Action::CancelSave)
        ));
        assert_eq!(app.world().resource::<Flow>().phase, Phase::Paused);
    }
    #[test]
    fn briefing_requires_start_then_three_short_light_intervals() {
        let mut flow = Flow::new(true);
        assert!(!flow.update(100., true, false));
        assert_eq!(flow.phase, Phase::Briefing);
        assert!(!flow.update(5., false, true));
        assert!(!flow.update(5., true, true));
        assert_eq!(flow.lit_lights(), 1);
        assert!(!flow.update(0.69, true, false));
        assert_eq!(flow.lit_lights(), 1);
        assert!(!flow.update(0.01, true, false));
        assert_eq!(flow.lit_lights(), 2);
        assert!(!flow.update(100., false, false));
        assert_eq!(flow.lit_lights(), 2);
        assert!(!flow.update(0.69, true, false));
        assert_eq!(flow.lit_lights(), 2);
        assert!(!flow.update(0.01, true, false));
        assert_eq!(flow.lit_lights(), 3);
        assert!(!flow.update(0.69, true, false));
        assert_eq!(flow.lit_lights(), 3);
        assert!(flow.blocking());
        assert!(flow.update(0.01, true, false));
        assert_eq!(flow.lit_lights(), 0);
        assert!(!flow.blocking());
        flow.reset();
        assert_eq!(flow.phase, Phase::Briefing);
    }
    #[test]
    fn countdown_is_independent_of_frame_rate_and_scripted_runs_skip_it() {
        for fps in [30, 60, 144, 360] {
            let mut flow = Flow::new(true);
            flow.update(0., true, true);
            let frames = (2.1 * fps as f64).ceil() as u32;
            for _ in 0..frames - 1 {
                assert!(!flow.update(1. / fps as f64, true, false));
            }
            assert!(flow.update(1. / fps as f64, true, false));
            assert_eq!(flow.lit_lights(), 0);
            assert!(!flow.update(1. / fps as f64, true, false));
        }
        let mut flow = Flow::new(false);
        flow.reset();
        assert!(!flow.blocking());
        assert!(!flow.pause());
    }

    #[test]
    fn resume_requires_a_fresh_short_sequence_and_can_be_paused_again() {
        let mut flow = Flow::new(true);
        flow.update(0., true, true);
        assert!(flow.update(2.1, true, false));
        assert!(flow.pause());
        assert!(flow.blocking());
        assert!(!flow.update(60., true, false));
        assert_eq!(flow.phase, Phase::Paused);
        // Unfocused resume input cannot start the lights.
        assert!(!flow.update(60., false, true));
        assert_eq!(flow.phase, Phase::Paused);
        assert!(!flow.update(60., true, true));
        assert_eq!(flow.lit_lights(), 1);
        assert!(!flow.update(1.4, true, false));
        assert_eq!(flow.lit_lights(), 3);
        assert!(flow.pause());
        assert!(!flow.update(0., true, true));
        assert_eq!(flow.lit_lights(), 1);
        assert!(!flow.update(2.09, true, false));
        assert!(flow.blocking());
        assert!(flow.update(0.01, true, false));
        assert_eq!(flow.phase, Phase::Racing);
        assert!(!flow.blocking());
    }
}
