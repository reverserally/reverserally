//! Read-only replay transport. Commands are consumed before live driving input.
mod touch;
use bevy::{prelude::*, ui::RelativeCursorPosition};
use reverserally_core::simulation::Simulation;

pub use reverserally_core::replay_shared::{Action, Controls, Transport, keyboard};
#[derive(Component)]
pub struct Panel {
    live: bool,
    unit: f32,
}
#[derive(Component)]
pub struct Status;
#[derive(Component)]
pub struct HelpButton;
#[derive(Component)]
pub struct ShortcutHelp;
#[derive(Component)]
pub struct Timeline;
#[derive(Component)]
pub struct Fill;
#[derive(Component)]
pub struct FreeCameraButton;
const BUTTON_SURFACE: Color = Color::srgba(1., 1., 1., 0.09);
/// A yellow tint dark enough for the white caption.
const ACTIVE_SURFACE: Color = Color::srgba(1., 0.92, 0.1, 0.3);
#[derive(Component)]
pub struct PlayIcon;
type PanelFilter = (With<Panel>, Without<Fill>);
type ButtonChanges<'w, 's> = Query<
    'w,
    's,
    (
        &'static Interaction,
        Option<&'static Action>,
        Has<FreeCameraButton>,
        Has<HelpButton>,
    ),
    Changed<Interaction>,
>;
type Captions<'w, 's> = Query<
    'w,
    's,
    (&'static mut Text, Has<PlayIcon>, Has<ShortcutHelp>),
    Or<(With<Status>, With<PlayIcon>, With<ShortcutHelp>)>,
>;
type TransportNodes<'w, 's> = (
    Query<'w, 's, (Entity, &'static Panel, &'static mut Node), PanelFilter>,
    Query<'w, 's, &'static mut Node, (With<ShortcutHelp>, Without<Panel>, Without<Fill>)>,
    Query<'w, 's, &'static mut BackgroundColor, With<FreeCameraButton>>,
);
type Presentation<'w, 's> = (
    Single<'w, 's, &'static Window>,
    Res<'w, UiScale>,
    Option<Res<'w, crate::hud::modern::Preferences>>,
    Option<Res<'w, reverserally_core::free_camera::FreeCamera>>,
    Option<Res<'w, reverserally_core::render_shared::ViewState>>,
    Option<Res<'w, reverserally_core::options_state::Editor>>,
);

pub fn input(
    mut controls: ResMut<Controls>,
    sim: NonSend<Simulation>,
    interactions: ButtonChanges<'_, '_>,
    slider: Query<(&Interaction, &RelativeCursorPosition), With<Timeline>>,
    pointer: (Res<ButtonInput<MouseButton>>, Option<Res<Touches>>),
    presentation: (
        Single<&Window>,
        Option<Res<reverserally_core::render_shared::ViewState>>,
    ),
    flow: Res<crate::race_ui::Flow>,
) {
    let (mouse, touches) = pointer;
    let (window, view) = presentation;
    let live = controls.live.is_some() && sim.rewinding() && !sim.rewind_resume_pending();
    if (sim.playback.is_none() && !live)
        || !window.focused
        || flow.save_dialog.is_some()
        || view.is_some_and(|v| v.replay_controls_hidden)
        || controls.covered
    {
        return;
    }
    for (interaction, action, free, help) in &interactions {
        if *interaction == Interaction::Pressed {
            if help {
                controls.help_open = !controls.help_open;
            } else if free && sim.playback.is_some() {
                controls.free_camera_toggle = true;
            } else if let Some(action) = action {
                controls.action = Some(*action);
            }
        }
    }
    if mouse.pressed(MouseButton::Left)
        || (sim.is_android_app() && touches.is_some_and(|touches| touches.iter().count() == 1))
    {
        for (interaction, cursor) in &slider {
            if *interaction == Interaction::Pressed
                && let Some(p) = cursor.normalized
            {
                let fraction = (p.x + 0.5).clamp(0., 1.);
                let range = if live {
                    sim.rewind_range().unwrap()
                } else {
                    0..=sim.playback.as_ref().unwrap().reader.ticks
                };
                controls.action = Some(Action::Seek(
                    *range.start()
                        + (fraction as f64 * (range.end() - range.start()) as f64).round() as u64,
                ));
            }
        }
    }
}

pub fn paint(
    mut commands: Commands,
    sim: NonSend<Simulation>,
    controls: Res<Controls>,
    nodes: TransportNodes<'_, '_>,
    mut captions: Captions<'_, '_>,
    mut fill: Query<&mut Node, (With<Fill>, Without<Panel>)>,
    presentation: Presentation<'_, '_>,
) {
    let (mut panel, mut help_rows, mut drone_buttons) = nodes;
    if sim.is_android_app() {
        touch::paint(commands, sim, controls, panel, captions, fill, presentation);
        return;
    }
    let (window, scale, preferences, free, view, options) = presentation;
    let flying = free.as_ref().is_some_and(|f| f.enabled());
    let drone_surface = BackgroundColor(if flying {
        ACTIVE_SURFACE
    } else {
        BUTTON_SURFACE
    });
    for mut color in &mut drone_buttons {
        color.set_if_neq(drone_surface);
    }
    let hotkeys = reverserally_core::input::shortcuts(options.as_deref());
    let live = controls
        .live
        .filter(|_| sim.rewinding() && !sim.rewind_resume_pending());
    let p = sim.playback.as_ref();
    let display = if view.is_some_and(|v| v.replay_controls_hidden) {
        Display::None
    } else {
        Display::Flex
    };
    if p.is_none() && live.is_none() {
        for (entity, _, _) in &panel {
            commands.entity(entity).despawn();
        }
        return;
    }
    let range = if live.is_some() {
        sim.rewind_range().unwrap()
    } else {
        0..=p.unwrap().reader.ticks
    };
    let tick = if live.is_some() {
        sim.rewind_tick().unwrap()
    } else {
        sim.replay_seek_target().unwrap_or(p.unwrap().reader.tick)
    };
    let paused = live.map_or_else(|| p.unwrap().paused, |t| t.paused);
    let speed = live.map_or_else(|| p.unwrap().speed, |t| t.speed);
    let ui_scale = scale.0.max(0.01);
    let unit = preferences.as_ref().map_or(1., |p| p.overlay_scale()) / ui_scale;
    let u = |value: f32| px(value * unit);
    let bottom = if preferences.as_ref().is_some_and(|p| p.is_modern()) {
        8. / ui_scale
    } else {
        (crate::hud::height(&window) + 8.) / ui_scale
    };
    for (_, _, mut node) in &mut panel {
        node.bottom = px(bottom);
        node.display = display;
    }
    let help_display = if controls.help_open {
        Display::Flex
    } else {
        Display::None
    };
    for mut node in &mut help_rows {
        node.display = help_display;
    }
    let rebuild = panel
        .iter()
        .any(|(_, panel, _)| panel.live != live.is_some() || panel.unit != unit);
    if rebuild {
        for (entity, _, _) in &panel {
            commands.entity(entity).despawn();
        }
    }
    if panel.is_empty() || rebuild {
        let root = commands
            .spawn((
                Panel {
                    live: live.is_some(),
                    unit,
                },
                Node {
                    display,
                    position_type: PositionType::Absolute,
                    left: px(8. / ui_scale),
                    bottom: px(bottom),
                    max_width: percent(98),
                    padding: UiRect::axes(u(8.), u(6.)),
                    flex_direction: FlexDirection::Column,
                    row_gap: u(3.),
                    ..default()
                },
                BackgroundColor(reverserally_core::ui_theme::GLASS),
                GlobalZIndex(30),
            ))
            .id();
        commands.spawn((
            Status,
            Text::new("Replay"),
            TextFont {
                font_size: FontSize::Px(reverserally_core::ui_theme::FONT_BODY * unit),
                ..default()
            },
            TextColor(Color::WHITE),
            reverserally_core::ui_theme::SHADOW,
            ChildOf(root),
        ));
        let bar = commands
            .spawn((
                Timeline,
                Button,
                RelativeCursorPosition::default(),
                Node {
                    align_self: AlignSelf::Stretch,
                    height: u(12.),
                    padding: UiRect::vertical(u(4.)),
                    ..default()
                },
                // A recessed slot in the glass.
                BackgroundColor(Color::srgba(0., 0., 0., 0.4)),
                ChildOf(root),
            ))
            .id();
        commands.spawn((
            Fill,
            Node {
                width: percent(0),
                height: percent(100),
                ..default()
            },
            BackgroundColor(reverserally_core::ui_theme::rgb(
                reverserally_core::ui_theme::YELLOW,
            )),
            ChildOf(bar),
            bevy::ui::FocusPolicy::Pass,
        ));
        let row = commands
            .spawn((
                Node {
                    flex_direction: FlexDirection::Row,
                    column_gap: u(2.),
                    row_gap: u(2.),
                    flex_wrap: FlexWrap::Wrap,
                    ..default()
                },
                ChildOf(root),
            ))
            .id();
        for (glyph, name, action) in [
            ("◄◄", "Reverse", Action::Reverse),
            (
                if paused { "►" } else { "▮▮" },
                "Play / pause",
                Action::Play,
            ),
            ("►►", "Forward", Action::Forward),
            ("│◄", "Previous tick", Action::StepBack),
            ("►│", "Next tick", Action::StepForward),
            ("−", "Slower", Action::Slower),
            ("+", "Faster", Action::Faster),
        ] {
            let (button, caption) = transport_button(&mut commands, row, glyph, unit);
            commands.entity(button).insert((action, Name::new(name)));
            if matches!(action, Action::Play) {
                commands.entity(caption).insert(PlayIcon);
            }
        }
        let mut actions = vec![
            (
                if live.is_some() { "Oldest" } else { "Start" },
                Action::Start,
            ),
            ("End", Action::End),
        ];
        if live.is_some() {
            actions.extend([("Resume", Action::Resume), ("Cancel", Action::Return)]);
        } else {
            if sim.suspended_race.is_some() {
                actions.push(("Back to race", Action::Return));
            } else if !p.unwrap().reader.schema.is_view() {
                actions.push(("Resume from here", Action::Resume));
            }
            actions.push(("Save", Action::Save));
        }
        for (label, action) in actions {
            let (button, _) = transport_button(&mut commands, row, label, unit);
            commands.entity(button).insert(action);
        }
        if live.is_none() {
            let (button, _) = transport_button(&mut commands, row, "Drone", unit);
            commands
                .entity(button)
                .insert((FreeCameraButton, drone_surface));
        }
        let (help, _) = transport_button(&mut commands, row, "?", unit);
        commands
            .entity(help)
            .insert((HelpButton, Name::new("Replay shortcuts")));
        commands.spawn((
            ShortcutHelp,
            Text::default(),
            TextFont {
                font_size: FontSize::Px(reverserally_core::ui_theme::FONT_BODY * unit),
                ..default()
            },
            Node {
                display: help_display,
                position_type: PositionType::Absolute,
                left: px(0),
                bottom: percent(100),
                width: percent(100),
                padding: UiRect::all(u(10.)),
                ..default()
            },
            BackgroundColor(reverserally_core::ui_theme::SOLID),
            reverserally_core::ui_theme::SHADOW,
            ChildOf(root),
        ));
    }
    let mut message = format!(
        "{}  {} / {}  {speed:.2}×  {}  {} to hide",
        if live.is_some() { "REWIND" } else { "REPLAY" },
        clock(tick - range.start()),
        clock(range.end() - range.start()),
        if sim.replay_seeking() {
            "Seeking…"
        } else if paused {
            "Paused"
        } else {
            "Playing"
        },
        hotkeys.label("replay_controls"),
    );
    if flying {
        message.push_str(&format!(
            "   {:.1} m/s",
            free.as_ref().unwrap().drone_speed()
        ));
    }
    if p.is_some_and(|p| p.reader.incomplete) {
        message.push_str(" | INCOMPLETE RECORDING");
    }
    if let Some(error) = &controls.error {
        message.push_str(&format!(" | {error}"));
    }
    if let Some(pose) = free.as_ref().and_then(|f| f.pose()) {
        message.push('\n');
        message.push_str(&reverserally_core::free_camera::cli_value(pose));
    }
    for (mut text, is_play, is_help) in &mut captions {
        let help;
        let label = if is_play {
            if paused { "►" } else { "▮▮" }
        } else if is_help {
            if !controls.help_open {
                continue;
            }
            help = shortcuts_text(&hotkeys, &sim, live.is_some(), flying);
            &help
        } else {
            &message
        };
        if text.as_str() != label {
            **text = label.to_owned();
        }
    }
    for mut node in &mut fill {
        node.width = percent(if range.start() == range.end() {
            0.
        } else {
            100. * (tick - range.start()) as f32 / (range.end() - range.start()) as f32
        });
    }
}

fn clock(ticks: u64) -> String {
    format!(
        "{}:{:02}.{:02}",
        ticks / 6000,
        ticks / 100 % 60,
        ticks % 100
    )
}

fn transport_button(
    commands: &mut Commands,
    parent: Entity,
    label: &str,
    unit: f32,
) -> (Entity, Entity) {
    let button = commands
        .spawn((
            Button,
            Node {
                min_width: px(26. * unit),
                flex_grow: 1.,
                justify_content: JustifyContent::Center,
                padding: UiRect::axes(px(6. * unit), px(4. * unit)),
                ..default()
            },
            BackgroundColor(BUTTON_SURFACE),
            ChildOf(parent),
        ))
        .id();
    let caption = commands
        .spawn((
            Text::new(label),
            TextFont {
                font_size: FontSize::Px(reverserally_core::ui_theme::FONT_BODY * unit),
                ..default()
            },
            reverserally_core::ui_theme::SHADOW,
            ChildOf(button),
        ))
        .id();
    (button, caption)
}

fn shortcuts_text(
    keys: &reverserally_core::input::Keybinds,
    sim: &Simulation,
    live: bool,
    flying: bool,
) -> String {
    use std::fmt::Write;
    let mut text = String::from("REPLAY SHORTCUTS");
    let mut line = |label: &str, actions: &[&str]| {
        let keys = actions
            .iter()
            .map(|id| keys.label(id))
            .collect::<Vec<_>>()
            .join("  /  ");
        write!(text, "\n{label:<22} {keys}").unwrap();
    };
    line("Play / pause", &["select"]);
    line("Reverse / forward", &["left", "right"]);
    line("Slower / faster", &["down", "up"]);
    line("Previous / next tick", &["step_back", "step_forward"]);
    line("First / last frame", &["seek_first", "end"]);
    line("Previous / next car", &["focus_previous", "focus"]);
    line("Controls / HUD", &["replay_controls", "hud"]);
    line("Cycle camera", &["camera_mode"]);
    if live {
        line("Resume", &["confirm"]);
        line("Cancel rewind", &["back"]);
    } else {
        line("Save replay", &["save_replay"]);
        line("Toggle drone", &["free_camera"]);
        if sim.suspended_race.is_some() {
            line("Back to race", &["back", "confirm"]);
        } else {
            line("Leave replay", &["back"]);
            if sim
                .playback
                .as_ref()
                .is_some_and(|p| !p.reader.schema.is_view())
            {
                line("Resume from here", &["confirm"]);
            }
        }
    }
    if flying {
        line("Fly forward / back", &["flight_forward", "flight_back"]);
        line("Fly left / right", &["flight_left", "flight_right"]);
        line("Fly down / up", &["flight_down", "flight_up"]);
        line(
            "Turn left / right 90°",
            &["flight_turn_left", "flight_turn_right"],
        );
        line("Zoom in/out (or wheel)", &["zoom_in", "zoom_out"]);
        line("Drone slower / faster", &["flight_slower", "flight_faster"]);
        line("Boost", &["flight_boost"]);
        text.push_str("\nLook                   Hold right mouse");
    }
    text
}
