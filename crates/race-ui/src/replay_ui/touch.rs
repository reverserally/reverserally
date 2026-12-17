//! Touch transport presentation over the shared replay/rewind commands.
use super::*;
use reverserally_core::touch_ui::{self as skin, Tone, Ui};

pub(super) fn paint(
    mut commands: Commands,
    sim: NonSend<Simulation>,
    controls: Res<Controls>,
    mut panel: Query<(Entity, &Panel, &mut Node), PanelFilter>,
    mut captions: Captions<'_, '_>,
    mut fill: Query<&mut Node, (With<Fill>, Without<Panel>)>,
    presentation: Presentation<'_, '_>,
) {
    let (window, scale, _, _, view, _) = presentation;
    let unit = 1. / scale.0.max(0.01);
    let live = controls
        .live
        .filter(|_| sim.rewinding() && !sim.rewind_resume_pending());
    let playback = sim.playback.as_ref();
    if playback.is_none() && live.is_none() {
        for (entity, _, _) in &panel {
            commands.entity(entity).despawn();
        }
        return;
    }
    let range = if live.is_some() {
        sim.rewind_range().unwrap()
    } else {
        0..=playback.unwrap().reader.ticks
    };
    let tick = if live.is_some() {
        sim.rewind_tick().unwrap()
    } else {
        sim.replay_seek_target()
            .unwrap_or(playback.unwrap().reader.tick)
    };
    let paused = live.map_or_else(|| playback.unwrap().paused, |t| t.paused);
    let speed = live.map_or_else(|| playback.unwrap().speed, |t| t.speed);
    let area = reverserally_core::touch_ui::usable_rect(&window);
    let display = if controls.covered || view.is_some_and(|v| v.replay_controls_hidden) {
        Display::None
    } else {
        Display::Flex
    };
    let bottom = px((window.height() - area.max.y + 12.) * unit);
    let left = px((area.min.x + 12.) * unit);
    let width = px((area.width() - 24.) * unit);
    for (_, _, mut node) in &mut panel {
        node.bottom = bottom;
        node.left = left;
        node.width = width;
        node.display = display;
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
                    left,
                    bottom,
                    width,
                    padding: UiRect::all(px(10. * unit)),
                    flex_direction: FlexDirection::Column,
                    row_gap: px(6. * unit),
                    ..default()
                },
                BackgroundColor(skin::BACKGROUND),
                GlobalZIndex(30),
            ))
            .id();
        commands.spawn((
            Status,
            Text::new("Replay"),
            TextFont {
                font: reverserally_core::ui_font::LABEL.into(),
                font_size: FontSize::Px(16. * unit),
                ..default()
            },
            TextColor(Color::WHITE),
            ChildOf(root),
        ));
        let bar = commands
            .spawn((
                Timeline,
                skin::DragControl,
                Button,
                RelativeCursorPosition::default(),
                Node {
                    width: percent(100),
                    height: px(48. * unit),
                    ..default()
                },
                BackgroundColor(skin::RAISED),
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
            BackgroundColor(skin::ACCENT),
            ChildOf(bar),
            bevy::ui::FocusPolicy::Pass,
        ));
        for &tick in playback
            .into_iter()
            .flat_map(|p| p.reader.bookmarks.iter())
            .take(4096)
        {
            commands.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left: percent(tick as f32 / *range.end().max(&1) as f32 * 100.),
                    width: px(2),
                    height: percent(100),
                    ..default()
                },
                BackgroundColor(Color::srgb(1., 0.65, 0.2)),
                bevy::ui::FocusPolicy::Pass,
                ChildOf(bar),
            ));
        }
        let row = commands
            .spawn((
                Node {
                    column_gap: px(6. * unit),
                    row_gap: px(6. * unit),
                    flex_wrap: FlexWrap::Wrap,
                    ..default()
                },
                ChildOf(root),
            ))
            .id();
        let mut ui = Ui::new(&mut commands, scale.0);
        for (label, action) in actions(&sim, live.is_some()) {
            ui.button(
                row,
                label,
                Some(action),
                if matches!(action, Action::Play | Action::Resume) {
                    Tone::Primary
                } else {
                    Tone::Secondary
                },
            );
        }
    }
    let mut message = format!(
        "{}  {:.2} / {:.2} s  {:.2}x",
        if paused { "Paused" } else { "Playing" },
        (tick - range.start()) as f64 / 100.,
        (range.end() - range.start()) as f64 / 100.,
        speed
    );
    if playback.is_some_and(|p| p.reader.incomplete) {
        message.push_str(" | INCOMPLETE RECORDING");
    }
    if let Some(error) = &controls.error {
        message.push_str(&format!(" | {error}"));
    }
    for (mut text, ..) in &mut captions {
        if **text != message {
            **text = message.clone();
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

fn actions(sim: &Simulation, live: bool) -> Vec<(&'static str, Action)> {
    let mut actions = vec![
        ("Play / Pause", Action::Play),
        (if live { "Oldest" } else { "Restart" }, Action::Start),
        ("Last frame", Action::End),
        ("Reverse", Action::Reverse),
        ("Forward", Action::Forward),
        ("Tick back", Action::StepBack),
        ("Tick forward", Action::StepForward),
        ("Slower", Action::Slower),
        ("Faster", Action::Faster),
    ];
    if live {
        actions.extend([("Resume", Action::Resume), ("Cancel", Action::Return)]);
    } else if sim.suspended_race.is_some() {
        actions.push(("Back to race", Action::Return));
    } else {
        if !sim.playback.as_ref().unwrap().reader.schema.is_view() {
            actions.push(("Resume from here", Action::Resume));
        }
        actions.push(("Back to menu", Action::Return));
    }
    actions.push(("Next driver", Action::NextDriver));
    if !live {
        actions.extend([
            ("Previous event", Action::PreviousEvent),
            ("Next event", Action::NextEvent),
            ("Save replay", Action::Save),
        ]);
    }
    actions
}
