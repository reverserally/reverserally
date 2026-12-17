//! Transient race-setup help. Never edits settings or native session state.
use super::*;

const HOVER_DELAY: Duration = Duration::from_millis(700);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Topic {
    Setting(usize),
    Mode,
    Distance,
    Qualifying,
    Reverse,
    /// The roster's columns: Pace, or Skill under Profiles, then
    /// consistency, aggression and a human's level.
    Pace,
    ProfileSkill,
    Consistency,
    Aggression,
    Level,
}

pub fn topic(action: Action) -> Option<Topic> {
    Some(match action {
        Action::RaceSetting(i, _) | Action::RaceSlider(i) | Action::RaceSettingHelp(i) => {
            Topic::Setting(i)
        }
        Action::RaceMode => Topic::Mode,
        Action::Distance | Action::Laps(_) => Topic::Distance,
        Action::QualifyingDistance | Action::QualifyingLength(_) => Topic::Qualifying,
        Action::ReverseTrack => Topic::Reverse,
        _ => return None,
    })
}

#[derive(Component, Clone, Copy)]
pub struct Target {
    pub topic: Topic,
    pub rect: [f32; 4],
}

#[derive(Component)]
pub struct Panel;

#[derive(Default)]
pub struct State {
    hover: Option<(Target, Duration)>,
    pub visible: Option<Target>,
    keyboard: bool,
    suppressed: bool,
    pointer: Option<Vec2>,
}

pub fn region(commands: &mut Commands, root: Entity, topic: Topic, rect: [f32; 4]) {
    commands.spawn((
        Target { topic, rect },
        Node {
            position_type: PositionType::Absolute,
            left: px(rect[0]),
            top: px(rect[1]),
            width: px(rect[2]),
            height: px(rect[3]),
            ..default()
        },
        Interaction::None,
        // Read hover over labels and disabled controls without taking their clicks.
        bevy::ui::FocusPolicy::Pass,
        GlobalZIndex(1),
        ChildOf(root),
    ));
}

pub fn dismiss(menu: &mut Menu) -> bool {
    let visible = menu.tooltips.visible.take().is_some();
    menu.tooltips.keyboard = false;
    menu.tooltips.suppressed = true;
    menu.dirty |= visible;
    visible
}

pub fn toggle(menu: &mut Menu) -> bool {
    let Some(control) = menu.setup_actions.get(menu.setup_cursor) else {
        return false;
    };
    let Some(topic) = topic(control.action) else {
        return false;
    };
    if menu
        .tooltips
        .visible
        .is_some_and(|target| target.topic == topic)
    {
        dismiss(menu);
    } else {
        menu.tooltips.visible = Some(Target {
            topic,
            rect: control.rect,
        });
        menu.tooltips.keyboard = true;
        menu.dirty = true;
    }
    true
}

fn available(menu: &Menu, preview: &reverserally_core::preview::State) -> bool {
    let m = &menu.modals;
    menu.screen == setup::Screen::Race
        && menu.pending.is_none()
        && !menu.quit_requested
        && !menu.assets_busy()
        && menu.discovery.is_none()
        && menu.lobby.as_ref().is_none_or(|s| s.editing)
        && m.notices.is_empty()
        && !m.options_open
        && m.info_page.is_none()
        && !m.lan_open
        && !m.random_tracks.open
        && !m.folder_dropdown
        && !m.car_dropdown
        && m.driver_picker.is_none()
        && m.profile_editor.is_none()
        && m.driver_stats.is_none()
        && m.replay_files.is_none()
        && m.race_setups.is_none()
        && preview.info.is_none()
}

pub fn tick(
    mut menu: ResMut<Menu>,
    preview: Res<reverserally_core::preview::State>,
    window: Single<&Window>,
    time: Option<Res<Time<Real>>>,
    targets: Query<(&Target, &Interaction)>,
) {
    if !window.focused || !available(&menu, &preview) {
        dismiss(&mut menu);
        menu.tooltips.hover = None;
        return;
    }
    let now = time.as_ref().map_or(Duration::ZERO, |t| t.elapsed());
    let pointer = window.cursor_position();
    let moved = menu.tooltips.pointer != pointer;
    menu.tooltips.pointer = pointer;
    if menu.tooltips.keyboard {
        if !moved {
            return;
        }
        dismiss(&mut menu);
    }
    let target = targets
        .iter()
        .find(|(_, interaction)| **interaction != Interaction::None);
    let hovered = target.map(|(target, _)| *target);
    let changed = menu.tooltips.hover.map(|(t, _)| t.topic) != hovered.map(|t| t.topic);
    if changed {
        dismiss(&mut menu);
        menu.tooltips.hover = hovered.map(|t| (t, now));
        menu.tooltips.suppressed = false;
    }
    if target.is_some_and(|(_, interaction)| *interaction == Interaction::Pressed) {
        dismiss(&mut menu);
    }
    if !menu.tooltips.suppressed
        && menu.tooltips.visible.is_none()
        && let Some((target, since)) = menu.tooltips.hover
        && now.saturating_sub(since) >= HOVER_DELAY
    {
        menu.tooltips.visible = Some(target);
        menu.dirty = true;
    }
}

fn content(topic: Topic) -> (&'static str, &'static str) {
    match topic {
        Topic::Setting(i) if crate::options::RACE[i].pointer == setup::SKILL => (
            "AI mode",
            "Dynamic sets a shared baseline before each round from your saved lap times, and drivers spread around it by Range and pace rating. Fixed uses the Skill you set instead.",
        ),
        Topic::Setting(i) if crate::options::RACE[i].pointer == setup::BASELINE => (
            "AI skill",
            "A baseline skill you set, 0-200, not every AI's skill: each driver starts above or below it by their Pace rating, spread within Range. Range None gives every AI the baseline. Click the value to use each driver's own profile skill instead. Above 100, AI get physics help and cannot set track records.",
        ),
        Topic::Setting(i) => {
            let field = crate::options::RACE[i];
            (field.name, field.help)
        }
        Topic::Pace => (
            "Pace",
            "The AI driver's pace rating, 1-10. Each driver starts above or below the shared baseline skill by their rating, spread within Range, so a higher rating is never slower. Saved in the driver's profile.",
        ),
        Topic::ProfileSkill => (
            "Skill",
            "The AI driver's own skill, 0-200, used as set while AI Skill is Profiles. Above 100, AI get physics help and cannot set track records. Saved in the driver's profile.",
        ),
        Topic::Consistency => (
            "Consistency",
            "How rarely a GR2 AI driver makes mistakes, 0-10: braking late, turning in late or carrying too much speed into a corner. Lower ratings make them more often and worse; 10 never does. The AI Consistency setting replaces every driver's rating. Saved in the driver's profile.",
        ),
        Topic::Aggression => (
            "Aggression",
            "How boldly a GR2 AI driver races in traffic, 1-10: higher ratings attack cars they are barely faster than, claim the inside from further back and crowd others more; 5 is neutral. It also leans each AI's call to stop for weather. The AI Aggression setting replaces every driver's rating. Saved in the driver's profile.",
        ),
        Topic::Level => (
            "Your level",
            "Read from your saved lap times. The first number is your base skill. T adjusts it for the first selected track: how much faster (+) or slower (-) you are there than your base. C adjusts it for the car you have selected: how much faster or slower you are in that car than in others. Dynamic mode sets the AI baseline from their sum and Challenge.",
        ),
        Topic::Mode => (
            "Race mode",
            "Race: finishing order over a set distance. Rally stage: cars start one by one, ranked by time. Hotlap: open time trial without consumables or slipstream. Practice: free driving without results.",
        ),
        Topic::Distance => (
            "Race distance",
            "Laps sets a lap count. Minutes races to the time limit, then two more laps. Kilometers converts the track length to whole laps.",
        ),
        Topic::Qualifying => (
            "Qualifying",
            "Qualifying before the race, limited by laps or minutes. Best valid laps set the grid. Rally stages have none.",
        ),
        Topic::Reverse => (
            "Reverse track",
            "Drive the course backwards with checkpoints reversed. The track file is unchanged.",
        ),
    }
}

pub fn draw(commands: &mut Commands, root: Entity, menu: &Menu) {
    let Some(target) = menu.tooltips.visible else {
        return;
    };
    let (title, help) = content(target.topic);
    let [x, y, w, h] = target.rect;
    let panel = panel(
        commands,
        root,
        Node {
            left: px((x + w - WIDTH).clamp(12., 568.)),
            top: if y < 385. { px(y + h + 8.) } else { Val::Auto },
            bottom: if y >= 385. {
                px(770. - y + 8.)
            } else {
                Val::Auto
            },
            ..default()
        },
        title,
        help,
    );
    commands.entity(panel).insert((Panel, GlobalZIndex(2)));
}

pub const WIDTH: f32 = 460.;

/// Spawns a help panel at `placement`'s offsets; settings reuse this look.
pub fn panel(
    commands: &mut Commands,
    parent: Entity,
    placement: Node,
    title: &str,
    help: &str,
) -> Entity {
    let panel = commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                width: px(WIDTH),
                padding: UiRect::all(px(16.)),
                border: UiRect::all(px(2.)),
                flex_direction: FlexDirection::Column,
                row_gap: px(10.),
                ..placement
            },
            BackgroundColor(PAPER),
            BorderColor::all(BLUE),
            bevy::ui::FocusPolicy::Pass,
            ChildOf(parent),
        ))
        .id();
    for (text, size, color) in [(title, 21., BLUE), (help, 18., INK)] {
        commands.spawn((
            Text::new(text),
            TextFont {
                font_size: FontSize::Px(size),
                ..default()
            },
            TextColor(color),
            TextLayout::linebreak(LineBreak::WordOrCharacter),
            Node {
                width: percent(100.),
                flex_shrink: 0.,
                ..default()
            },
            bevy::ui::FocusPolicy::Pass,
            ChildOf(panel),
        ));
    }
    panel
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::Parser;
    use serde_json::json;

    fn app() -> App {
        let mut app = App::new();
        app.insert_resource(Menu {
            screen: setup::Screen::Race,
            preferences: Some(Args::parse_from(["game"])),
            laps: 5,
            dirty: true,
            ..default()
        })
        .init_resource::<reverserally_core::preview::State>()
        .init_resource::<ButtonInput<Key>>()
        .init_resource::<Time<Real>>()
        .add_message::<AppExit>()
        .add_systems(Update, (keyboard, buttons, tick, paint).chain());
        app.world_mut().spawn(Window {
            focused: true,
            ..default()
        });
        app.update();
        app.update();
        app
    }

    fn press(app: &mut App, key: Key) {
        app.world_mut()
            .resource_mut::<ButtonInput<Key>>()
            .press(key);
        app.update();
    }

    fn focus(app: &mut App, pointer: &str) -> usize {
        let i = crate::options::RACE
            .iter()
            .position(|f| f.pointer == pointer)
            .unwrap();
        let component = if pointer.contains("/ai_") {
            setup::ComponentFocus::Ai
        } else {
            setup::ComponentFocus::Conditions
        };
        {
            let mut menu = app.world_mut().resource_mut::<Menu>();
            menu.setup_component = component;
            menu.dirty = true;
        }
        app.update();
        let mut menu = app.world_mut().resource_mut::<Menu>();
        let cursor = menu
            .setup_actions
            .iter()
            .position(|c| topic(c.action) == Some(Topic::Setting(i)))
            .unwrap();
        setup::focus_control(&mut menu, cursor);
        app.update();
        i
    }

    #[test]
    fn menu_help_preserves_complete_headless_checkpoint_and_tick_results() {
        let fixture = test_fixture::Fixture::new();
        let options = json!({"roster": fixture.0.join("roster.json"), "track": fixture.0.join("test.trk"), "palette": fixture.0.join("test.pal"), "no_scenery": true});
        let (source, _) = reverserally_core::bridge::Bridge::start(&fixture.0, options).unwrap();
        let checkpoint = source.checkpoint().unwrap();
        let oracle_session =
            reverserally_engine::session::Session::from_checkpoint(checkpoint.clone(), &json!({}))
                .unwrap();
        let (mut oracle, _) =
            reverserally_core::bridge::Bridge::from_session(oracle_session, json!({})).unwrap();
        let session =
            reverserally_engine::session::Session::from_checkpoint(checkpoint.clone(), &json!({}))
                .unwrap();
        let (with_menu, _) =
            reverserally_core::bridge::Bridge::from_session(session, json!({})).unwrap();
        // Both restorations carry the same checkpoint provenance as well as state.
        let initial = oracle.checkpoint().unwrap();
        let mut app = app();
        app.insert_non_send(with_menu);
        focus(&mut app, "/game/ai_dynamic_range");
        for _ in 0..3 {
            press(&mut app, Key::Character("i".into()));
            press(&mut app, Key::Escape);
        }
        assert!(
            app.world_mut()
                .non_send_mut::<reverserally_core::bridge::Bridge>()
                .checkpoint()
                .unwrap()
                == initial,
            "Menu help changed the complete native checkpoint"
        );
        let inputs = vec![[[0; 4]; reverserally_core::bridge::MAX_PLAYERS]; 25];
        oracle.step(&inputs, None).unwrap();
        let mut with_menu = app
            .world_mut()
            .non_send_mut::<reverserally_core::bridge::Bridge>();
        with_menu.step(&inputs, None).unwrap();
        assert!(
            with_menu.checkpoint().unwrap() == oracle.checkpoint().unwrap(),
            "Native ticks differ with menu help"
        );
    }
}
