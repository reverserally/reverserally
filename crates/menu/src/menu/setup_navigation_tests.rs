use super::*;
use clap::Parser;

fn app(count: usize) -> App {
    let menu = Menu {
        screen: Screen::Race,
        setup_component: ComponentFocus::Track,
        preferences: Some(Args::parse_from(["game"])),
        laps: 5,
        minutes: 3,
        kilometers: 3,
        groups: vec!["Tracks".into(), "Empty".into()],
        catalog: Catalog {
            tracks: (0..count)
                .map(|i| Entry {
                    lap_length: 0,
                    path: format!("track-{i}.trk").into(),
                    name: format!("Track {i}"),
                    group: "Tracks".into(),
                    index: 0,
                    error: None,
                    stats: None,
                    grid_slots: 6,
                    hd: false,
                    hd_wheels: false,
                    hd_head: false,
                    hd_texture: false,
                    gr2: false,
                    ai_route: true,
                    pit_crews: true,
                })
                .collect(),
            ..default()
        },
        drivers: default_drivers(None),
        roster: vec![0],
        track: Some(0),
        selected_tracks: vec![0],
        dirty: true,
        ..default()
    };
    let mut app = App::new();
    let mut menu = menu;
    menu.preferences
        .as_mut()
        .unwrap()
        .preferences
        .game
        .ai_skill_mode = reverserally_engine::ai_skills::Mode::Fixed;
    app.insert_resource(menu)
        .init_resource::<reverserally_core::preview::State>()
        .init_resource::<ButtonInput<Key>>()
        .init_resource::<ButtonInput<KeyCode>>()
        .add_message::<AppExit>()
        .add_systems(Update, (poll_menu_saves, keyboard, buttons, paint).chain());
    app.world_mut().spawn(Window {
        focused: true,
        ..default()
    });
    app.update();
    app.update();
    app
}

fn press(app: &mut App, key: Key, backwards: bool) {
    if backwards {
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::ShiftLeft);
        app.world_mut()
            .resource_mut::<ButtonInput<Key>>()
            .press(Key::Shift);
    }
    app.world_mut()
        .resource_mut::<ButtonInput<Key>>()
        .press(key);
    app.update();
    app.world_mut()
        .resource_mut::<ButtonInput<KeyCode>>()
        .reset_all();
    app.world_mut()
        .resource_mut::<ButtonInput<Key>>()
        .reset_all();
    app.update();
}

#[test]
fn random_popup_blocks_background_actions_and_consumes_keyboard_and_outside_clicks() {
    let mut app = app(4);
    press(&mut app, Key::Character("r".into()), false);
    app.world_mut().spawn((
        Action::Track(2),
        Interaction::Pressed,
        BackgroundColor(PAPER),
    ));
    app.update();
    assert_eq!(app.world().resource::<Menu>().selected_tracks, [0]);
    press(&mut app, Key::Character("2".into()), false);
    press(&mut app, Key::Enter, false);
    let menu = app.world().resource::<Menu>();
    assert!(!menu.modals.random_tracks.open);
    assert_eq!(menu.selected_tracks.len(), 2);
    assert!(menu.pending.is_none());
    press(&mut app, Key::Character("r".into()), false);
    let selected = app.world().resource::<Menu>().selected_tracks.clone();
    press(&mut app, Key::Escape, false);
    assert_eq!(app.world().resource::<Menu>().selected_tracks, selected);
    assert_eq!(app.world().resource::<Menu>().screen, Screen::Race);
    press(&mut app, Key::Character("r".into()), false);
    let outside = app
        .world_mut()
        .query::<(Entity, &Action, &Node)>()
        .iter(app.world())
        .find_map(|(entity, action, node)| {
            (matches!(action, Action::RandomTracks(track_picker::Edit::Cancel))
                && node.width == percent(100))
            .then_some(entity)
        })
        .unwrap();
    app.world_mut()
        .entity_mut(outside)
        .insert(Interaction::Pressed);
    app.world_mut().spawn((
        Action::Track(1),
        Interaction::Pressed,
        BackgroundColor(PAPER),
    ));
    app.update();
    assert!(!app.world().resource::<Menu>().modals.random_tracks.open);
    assert_eq!(app.world().resource::<Menu>().selected_tracks, selected);
    assert!(app.world().resource::<Menu>().pending.is_none());
}

#[test]
fn multiplayer_uses_tabbed_tracks_and_open_slots_with_lobby_actions() {
    let fixture = test_fixture::Fixture::new();
    let mut app = app(47);
    {
        let mut menu = app.world_mut().resource_mut::<Menu>();
        menu.catalog.cars = serde_json::from_value(json!([
            {"path":"test.car", "name":"Formula", "group":"Cars"}
        ]))
        .unwrap();
        menu.drivers = default_drivers(menu.catalog.cars.first());
        menu.driver_settings = fixture.0.join("settings/profiles");
        profiles::save(&menu.driver_settings, &profiles::multiplayer::draft()).unwrap();
        navigate(&mut menu, Screen::Home);
    }
    app.update();
    focus_action(&mut app, |a| {
        matches!(a, Action::Navigate(Screen::Multiplayer))
    });
    press(&mut app, Key::Space, false);
    focus_action(&mut app, |a| matches!(a, Action::Navigate(Screen::Race)));
    press(&mut app, Key::Space, false);
    assert_eq!(app.world().resource::<Menu>().setup_mode, Mode::Multiplayer);

    press(&mut app, Key::Tab, false);
    assert_eq!(
        app.world().resource::<Menu>().setup_component,
        ComponentFocus::Track
    );
    app.update();
    let columns: std::collections::BTreeSet<_> = app
        .world()
        .resource::<Menu>()
        .setup_actions
        .iter()
        .filter(|c| matches!(c.action, Action::Track(_)))
        .map(|c| c.rect[0] as i32)
        .collect();
    assert_eq!(columns.len(), track_grid::COLUMNS);
    press(&mut app, Key::Character("f".into()), false);
    assert!(app.world().resource::<Menu>().modals.folder_dropdown);
    press(&mut app, Key::Escape, false);

    let offline = app.world().resource::<Menu>().offline_drivers.clone();
    focus_action(&mut app, |a| matches!(a, Action::AddMultiplayerSlot));
    press(&mut app, Key::Space, true);
    assert_eq!(app.world().resource::<Menu>().roster, [0, 1]);
    assert_eq!(app.world().resource::<Menu>().offline_drivers, offline);
    assert!(
        app.world()
            .resource::<Menu>()
            .modals
            .driver_picker
            .is_none()
    );
    let labels: Vec<_> = app
        .world_mut()
        .query::<&Text>()
        .iter(app.world())
        .map(|text| text.0.as_str())
        .collect();
    for label in [
        "Cars & tracks",
        "Settings",
        "Add driver",
        "Host",
        "Open",
        "Host race",
    ] {
        assert!(labels.contains(&label), "Missing {label}");
    }
    assert!(!labels.contains(&"Add human") && !labels.contains(&"Add AI"));

    for expected in [ComponentFocus::Ai, ComponentFocus::Settings] {
        press(&mut app, Key::Tab, false);
        assert_eq!(app.world().resource::<Menu>().setup_component, expected);
    }
    focus_action(
        &mut app,
        |a| matches!(a, Action::RaceSetting(i, _) if RACE[*i].pointer == "/game/lighting/cycle_minutes"),
    );
    press(&mut app, Key::Space, false);
    let menu = app.world().resource::<Menu>();
    assert_eq!(menu.screen, Screen::Race);
    assert_eq!(menu.setup_component.tab(), RaceTab::Settings);
    assert_eq!(menu.selected_tracks, [0]);
    assert_eq!(menu.roster, [0, 1]);
    assert!(matches!(start_action(menu), Some(Action::LanEosHost)));
    // Hosting is the setup action itself, without a host/join modal.
    assert!(!app.world().resource::<Menu>().modals.lan_open);
}

#[test]
fn setup_buttons_leave_the_track_footer_clear_even_with_too_many_drivers() {
    let mut app = app(1);
    {
        let mut menu = app.world_mut().resource_mut::<Menu>();
        menu.roster = (0..7).collect();
        menu.catalog.tracks[0].ai_route = false;
        menu.dirty = true;
    }
    app.update();
    let menu = app.world().resource::<Menu>();
    let [left, _, width, _] = ComponentFocus::Track.bounds_in(menu);
    let buttons: Vec<_> = menu
        .setup_actions
        .iter()
        .filter(|c| matches!(c.action, Action::RaceSetups(_)))
        .collect();
    assert_eq!(buttons.len(), 2);
    assert!(buttons.iter().all(|c| c.rect[0] >= left + width));

    let labels: Vec<_> = app
        .world_mut()
        .query::<(&Text, &Node)>()
        .iter(app.world())
        .map(|(text, node)| (text.0.as_str(), node.left))
        .collect();
    assert!(labels.contains(&("Drivers (7/6) · Remove 1", px(RIGHT_X))));
    assert!(
        labels
            .iter()
            .any(|(label, _)| label.starts_with("No AI route:"))
    );
}

#[test]
fn extended_grid_lives_in_drivers_and_updates_capacity_and_saved_settings() {
    let fixture = test_fixture::Fixture::new();
    let path = fixture.0.join("grid-settings.json");
    reverserally_engine::settings::load(&path, true).unwrap();
    let mut app = app(16);
    app.world_mut()
        .resource_mut::<Menu>()
        .preferences
        .as_mut()
        .unwrap()
        .settings_file = Some(path.clone());
    focus_action(
        &mut app,
        |a| matches!(a, Action::RaceSetting(i, _) if RACE[*i].pointer == EXTENDED_GRID.0),
    );
    assert_eq!(
        app.world().resource::<Menu>().setup_component,
        ComponentFocus::Drivers
    );
    for (expected_limit, enabled) in [(24, true), (6, false)] {
        press(&mut app, Key::Space, false);
        app.world_mut().resource_mut::<Menu>().wait_for_save();
        app.update();
        assert_eq!(
            app.world().resource::<Menu>().driver_limit(),
            expected_limit
        );
        assert_eq!(
            reverserally_engine::settings::read(&path)
                .unwrap()
                .game
                .extended_starting_grid,
            enabled
        );
        for interaction in [Interaction::Hovered, Interaction::None] {
            let entity = app
                .world_mut()
                .query::<(Entity, &Action)>()
                .iter(app.world())
                .find_map(|(e, a)| {
                    matches!(a, Action::RaceSetting(i, _) if RACE[*i].pointer == EXTENDED_GRID.0)
                        .then_some(e)
                })
                .unwrap();
            *app.world_mut().get_mut::<Interaction>(entity).unwrap() = interaction;
            app.update();
            assert_eq!(
                app.world().get::<BackgroundColor>(entity).unwrap().0 == BLUE,
                enabled
            );
        }
    }
    select_tab(
        &mut app.world_mut().resource_mut::<Menu>(),
        RaceTab::Settings,
    );
    app.update();
    assert!(!app.world().resource::<Menu>().setup_actions.iter().any(
        |c| matches!(c.action, Action::RaceSetting(i, _) if RACE[i].pointer == EXTENDED_GRID.0)
    ));
}

#[test]
fn roster_names_edit_the_selected_profile_and_only_remove_buttons_remove_drivers() {
    let fixture = test_fixture::Fixture::new();
    let mut app = app(16);
    {
        let mut menu = app.world_mut().resource_mut::<Menu>();
        menu.roster = vec![0, 1];
        menu.driver_settings = fixture.0.join("profiles");
        for driver in &mut menu.drivers {
            driver.car = fixture.0.join("test.car");
        }
        menu.save_drivers().unwrap();
        menu.dirty = true;
    }
    app.update();
    let ids: Vec<_> = app
        .world()
        .resource::<Menu>()
        .drivers
        .iter()
        .map(|d| d.id.clone())
        .collect();
    for profile in [0, 1] {
        focus_action(
            &mut app,
            |a| matches!(a, Action::RosterDriver(i) if *i == profile),
        );
        press(&mut app, Key::Space, false);
        let menu = app.world().resource::<Menu>();
        assert_eq!(
            menu.modals.profile_editor.as_ref().unwrap().draft.id,
            ids[profile]
        );
        assert_eq!(menu.roster, [0, 1]);
        press(&mut app, Key::Escape, false);
        assert_eq!(app.world().resource::<Menu>().roster, [0, 1]);
    }
    let name = app
        .world_mut()
        .query::<(Entity, &Action)>()
        .iter(app.world())
        .find_map(|(e, a)| matches!(a, Action::RosterDriver(1)).then_some(e))
        .unwrap();
    *app.world_mut().get_mut::<Interaction>(name).unwrap() = Interaction::Pressed;
    app.update();
    app.update();
    assert_eq!(
        app.world()
            .resource::<Menu>()
            .modals
            .profile_editor
            .as_ref()
            .unwrap()
            .draft
            .id,
        ids[1]
    );
    assert_eq!(app.world().resource::<Menu>().roster, [0, 1]);
    press(&mut app, Key::Escape, false);
    let remove = app
        .world_mut()
        .query::<(Entity, &Action)>()
        .iter(app.world())
        .find_map(|(e, a)| matches!(a, Action::RemoveRaceDriver(1)).then_some(e))
        .unwrap();
    *app.world_mut().get_mut::<Interaction>(remove).unwrap() = Interaction::Pressed;
    app.update();
    assert_eq!(app.world().resource::<Menu>().roster, [0]);
}

#[test]
fn ai_override_rows_toggle_adjust_and_save_without_editing_profiles() {
    let fixture = test_fixture::Fixture::new();
    let path = fixture.0.join("race-ai-settings.json");
    reverserally_engine::settings::load(&path, true).unwrap();
    let mut app = app(16);
    let profiles = app.world().resource::<Menu>().drivers.clone();
    {
        let mut menu = app.world_mut().resource_mut::<Menu>();
        menu.preferences.as_mut().unwrap().settings_file = Some(path.clone());
        select_tab(&mut menu, RaceTab::CarsTracks);
    }
    app.update();
    app.update();
    for (pointer, initial, maximum) in [
        ("/game/ai_consistency_override", 10, 10),
        ("/game/ai_aggression_override", 5, 10),
    ] {
        let index = RACE.iter().position(|f| f.pointer == pointer).unwrap();
        let cursor = app
            .world()
            .resource::<Menu>()
            .setup_actions
            .iter()
            .position(|c| matches!(c.action, Action::RaceSetting(i, _) if i == index))
            .unwrap();
        focus_control(&mut app.world_mut().resource_mut::<Menu>(), cursor);
        app.update();
        press(&mut app, Key::Space, false);
        app.world_mut().resource_mut::<Menu>().wait_for_save();
        app.update();
        let saved =
            || serde_json::to_value(reverserally_engine::settings::read(&path).unwrap()).unwrap();
        assert_eq!(saved().pointer(pointer), Some(&json!(initial)));
        press(&mut app, Key::ArrowLeft, false);
        app.world_mut().resource_mut::<Menu>().wait_for_save();
        app.update();
        assert_eq!(saved().pointer(pointer), Some(&json!(initial - 1)));
        {
            let mut menu = app.world_mut().resource_mut::<Menu>();
            menu.save_race_edit(RaceEdit::Setting(index, 999));
            menu.wait_for_save();
        }
        app.update();
        assert_eq!(saved().pointer(pointer), Some(&json!(maximum)));
        press(&mut app, Key::Space, false);
        app.world_mut().resource_mut::<Menu>().wait_for_save();
        app.update();
        assert_eq!(saved().pointer(pointer), Some(&Value::Null));
    }
    let index = RACE
        .iter()
        .position(|f| f.pointer == "/game/ai_skill_randomisation")
        .unwrap();
    for (delta, expected) in [
        (1, 5),
        (1, 10),
        (1, 20),
        (1, 0),
        (-1, 20),
        (-1, 10),
        (-1, 5),
        (-1, 0),
    ] {
        let mut menu = app.world_mut().resource_mut::<Menu>();
        menu.save_race_edit(RaceEdit::Setting(index, delta));
        menu.wait_for_save();
        assert_eq!(
            reverserally_engine::settings::read(&path)
                .unwrap()
                .game
                .ai_skill_randomisation,
            expected
        );
    }
    assert_eq!(app.world().resource::<Menu>().drivers, profiles);
}

/// Up and Down turn the roster page past a page's first or last driver in the
/// same column, and leave the last driver for the Match row and the pager.
#[test]
fn arrows_walk_every_roster_row_across_pages() {
    let mut app = app(16);
    {
        let mut menu = app.world_mut().resource_mut::<Menu>();
        menu.catalog.cars = serde_json::from_value(json!([
            {"path":"test.car", "name":"Formula", "group":"Cars"}
        ]))
        .unwrap();
        menu.drivers = default_drivers(menu.catalog.cars.first());
        menu.roster = (0..20).rev().collect();
        menu.focus = MenuFocus::Roster;
        menu.preferences
            .as_mut()
            .unwrap()
            .preferences
            .game
            .extended_starting_grid = true;
        menu.dirty = true;
    }
    app.update();
    let profile = |action: Action| match action {
        Action::RosterDriver(i) | Action::OpenCars(i) | Action::RemoveRaceDriver(i) => Some(i),
        _ => None,
    };
    let roster = app.world().resource::<Menu>().roster.clone();
    for column in [
        (|a: &Action| matches!(a, Action::RosterDriver(_))) as fn(&Action) -> bool,
        |a| matches!(a, Action::OpenCars(_)),
        |a| matches!(a, Action::RemoveRaceDriver(_)),
    ] {
        focus_action(&mut app, |a| column(a) && profile(*a) == Some(roster[0]));
        for &expected in &roster[1..] {
            press(&mut app, Key::ArrowDown, false);
            assert!(column(&focused(&app)), "{:?}", focused(&app));
            assert_eq!(profile(focused(&app)), Some(expected));
            let menu = app.world().resource::<Menu>();
            assert_eq!(menu.roster_page(), menu.roster_row / ROSTER_ROWS);
            assert_eq!(menu.roster[menu.roster_row], expected);
        }
        for &expected in roster[..19].iter().rev() {
            press(&mut app, Key::ArrowUp, false);
            assert!(column(&focused(&app)));
            assert_eq!(profile(focused(&app)), Some(expected));
        }
    }
    // Below the last driver come the Match row, or the pager under Remove.
    for (column, below) in [
        (
            (|a: &Action| matches!(a, Action::OpenCars(_))) as fn(&Action) -> bool,
            (|a: &Action| matches!(a, Action::MatchRosterPack)) as fn(&Action) -> bool,
        ),
        (
            |a| matches!(a, Action::RemoveRaceDriver(_)),
            |a| matches!(a, Action::RosterPage(1)),
        ),
    ] {
        // Back to the first page, where driver 1 is drawn.
        {
            let mut menu = app.world_mut().resource_mut::<Menu>();
            menu.roster_row = 0;
            menu.dirty = true;
        }
        app.update();
        focus_action(&mut app, |a| column(a) && profile(*a) == Some(roster[0]));
        for _ in 1..20 {
            press(&mut app, Key::ArrowDown, false);
        }
        assert_eq!(profile(focused(&app)), Some(roster[19]));
        press(&mut app, Key::ArrowDown, false);
        assert!(below(&focused(&app)), "{:?}", focused(&app));
    }
}

#[test]
fn tab_cycles_components_and_pointer_focus_stays_in_its_component() {
    /// Only the active page's tab is blue, also after hovering the tabs.
    fn assert_tabs(app: &mut App, active: RaceTab) {
        for interaction in [Interaction::Hovered, Interaction::None] {
            for (action, mut state) in app
                .world_mut()
                .query::<(&Action, &mut Interaction)>()
                .iter_mut(app.world_mut())
            {
                if matches!(action, Action::RaceTab(_)) {
                    *state = interaction;
                }
            }
            app.update();
            for (action, background) in app
                .world_mut()
                .query::<(&Action, &BackgroundColor)>()
                .iter(app.world())
            {
                if let Action::RaceTab(tab) = action {
                    assert_eq!(background.0 == BLUE, *tab == active);
                }
            }
        }
    }
    let mut app = app(47);
    assert_tabs(&mut app, RaceTab::CarsTracks);
    assert_eq!(ComponentFocus::default(), ComponentFocus::Format);
    for expected in [
        ComponentFocus::Drivers,
        ComponentFocus::Ai,
        ComponentFocus::Settings,
        ComponentFocus::Rules,
        ComponentFocus::Conditions,
        ComponentFocus::Season,
        ComponentFocus::Display,
        ComponentFocus::Format,
        ComponentFocus::Track,
    ] {
        press(&mut app, Key::Tab, false);
        let menu = app.world().resource::<Menu>();
        assert_eq!(menu.setup_component, expected);
        assert_eq!(
            menu.setup_actions[menu.setup_cursor].component,
            Some(expected)
        );
        let [x, y, width, height] = expected.bounds();
        let mut boxes = app
            .world_mut()
            .query_filtered::<&Node, With<ComponentBox>>();
        let node = boxes.single(app.world()).unwrap();
        assert_eq!(
            (node.left, node.top, node.width, node.height),
            (px(x), px(y), px(width), px(height))
        );
    }
    for expected in [
        ComponentFocus::Format,
        ComponentFocus::Display,
        ComponentFocus::Season,
        ComponentFocus::Conditions,
        ComponentFocus::Rules,
        ComponentFocus::Settings,
        ComponentFocus::Ai,
        ComponentFocus::Drivers,
        ComponentFocus::Track,
        ComponentFocus::Format,
        ComponentFocus::Display,
    ] {
        press(&mut app, Key::Tab, true);
        let menu = app.world().resource::<Menu>();
        assert_eq!(menu.setup_component, expected);
        assert_eq!(
            menu.setup_actions[menu.setup_cursor].component,
            Some(expected)
        );
    }
    let fuel = RACE
        .iter()
        .position(|f| f.pointer == "/consumables/fuel_use")
        .unwrap();
    let entity = app
        .world_mut()
        .query::<(Entity, &Action)>()
        .iter(app.world())
        .find_map(|(e, a)| matches!(a, Action::RaceSetting(i, 1) if *i == fuel).then_some(e))
        .unwrap();
    *app.world_mut().get_mut::<Interaction>(entity).unwrap() = Interaction::Pressed;
    app.update();
    app.update();
    assert_eq!(
        app.world().resource::<Menu>().setup_component,
        ComponentFocus::Settings
    );
    press(&mut app, Key::ArrowDown, false);
    assert_eq!(
        app.world().resource::<Menu>().setup_component,
        ComponentFocus::Settings
    );
    assert_tabs(&mut app, RaceTab::Settings);
    let texts: Vec<_> = app
        .world_mut()
        .query::<&Text>()
        .iter(app.world())
        .map(|t| t.0.clone())
        .collect();
    assert!(texts.iter().any(|s| s == "Race settings"));
    assert!(texts.iter().any(|s| s == "Fuel mass (kg)"));
    assert!(texts.iter().any(|s| s == "Auto"));
    let menu = app.world().resource::<Menu>();
    assert!(
        menu.setup_actions
            .iter()
            .any(|c| c.component == Some(ComponentFocus::Rules)
                && matches!(c.action, Action::RaceSetting(i, _) if RACE[i].pointer == "/game/recovery"))
    );
}

fn focused(app: &App) -> Action {
    let menu = app.world().resource::<Menu>();
    menu.setup_actions[menu.setup_cursor].action
}

#[test]
fn ai_skill_limits_humans_and_failed_saves_preserve_profiles() {
    let fixture = test_fixture::Fixture::new();
    let directory = fixture.0.join("profiles");
    let mut menu = Menu {
        preferences: Some({
            let mut args = Args::parse_from(["game"]);
            args.preferences.game.ai_skill_mode = reverserally_engine::ai_skills::Mode::Fixed;
            args
        }),
        drivers: default_drivers(None),
        driver_settings: directory.clone(),
        ..default()
    };
    menu.save_drivers().unwrap();
    let human = menu.drivers[0].clone();
    menu.adjust_driver_skill(0, 1);
    assert_eq!(menu.drivers[0], human);
    menu.adjust_driver_skill(1, 1000);
    assert_eq!(menu.drivers[1].skill, Some(200));
    menu.adjust_driver_skill(1, 1);
    assert_eq!(menu.drivers[1].skill, Some(200));
    menu.adjust_driver_skill(1, -1000);
    assert_eq!(menu.drivers[1].skill, Some(0));
    menu.adjust_driver_skill(1, -1);
    assert_eq!(menu.drivers[1].skill, Some(0));
    menu.wait_for_save();
    let before = menu.drivers[1].clone();
    let saved = fs::read(directory.join(format!("{}.json", before.id))).unwrap();
    let blocker = fixture.0.join("not-a-directory");
    fs::write(&blocker, "blocked").unwrap();
    menu.driver_settings = blocker;
    menu.adjust_driver_skill(1, 1);
    menu.wait_for_save();
    assert_eq!(menu.drivers[1], before);
    assert!(!menu.modals.notices.is_empty());
    assert_eq!(
        fs::read(directory.join(format!("{}.json", before.id))).unwrap(),
        saved
    );
    menu.driver_settings = directory;
    menu.profiles_need_reload = true;
    menu.adjust_driver_skill(1, 1);
    assert_eq!(menu.drivers[1], before);
}

fn focus_action(app: &mut App, predicate: impl Fn(&Action) -> bool) {
    {
        let mut menu = app.world_mut().resource_mut::<Menu>();
        let index = menu
            .setup_actions
            .iter()
            .position(|c| predicate(&c.action))
            .unwrap();
        focus_control(&mut menu, index);
    }
    app.update();
    app.update();
}

#[test]
fn enter_starts_from_setup_components_and_selects_home_but_not_modal_items() {
    let fixture = test_fixture::Fixture::new();
    for component in ComponentFocus::ALL {
        let mut app = app(16);
        {
            let mut menu = app.world_mut().resource_mut::<Menu>();
            menu.catalog.cars = serde_json::from_value(serde_json::json!([
                {"path":"test.car", "name":"Formula", "group":"Cars"}
            ]))
            .unwrap();
            menu.drivers = default_drivers(menu.catalog.cars.first());
            menu.driver_settings = fixture.0.join(format!("{component:?}"));
            menu.log = fixture.0.join("race.log");
            menu.save_drivers().unwrap();
            menu.setup_component = component;
            menu.dirty = true;
        }
        app.update();
        app.update();
        press(&mut app, Key::Enter, false);
        let menu = app.world().resource::<Menu>();
        assert!(menu.pending.is_some(), "{:?}: {}", component, menu.status);
        assert_eq!(menu.roster, [0]);
        assert_eq!(menu.selected_tracks, [0]);
    }
    // Enter leaves a setup that cannot start in place.
    let mut invalid = app(16);
    {
        let mut menu = invalid.world_mut().resource_mut::<Menu>();
        menu.catalog.cars = serde_json::from_value(serde_json::json!([
            {"path":"test.car", "name":"Formula", "group":"Cars"}
        ]))
        .unwrap();
        menu.drivers = default_drivers(menu.catalog.cars.first());
        menu.selected_tracks.clear();
        menu.dirty = true;
    }
    invalid.update();
    press(&mut invalid, Key::Enter, false);
    let menu = invalid.world().resource::<Menu>();
    assert!(!menu.can_start());
    assert!(menu.pending.is_none());
    assert_eq!(menu.screen, Screen::Race);
    assert!(!menu.modals.car_dropdown && menu.modals.profile_editor.is_none());
    let mut app = app(16);
    navigate(&mut app.world_mut().resource_mut::<Menu>(), Screen::Home);
    app.update();
    press(&mut app, Key::ArrowDown, false);
    press(&mut app, Key::ArrowDown, false);
    press(&mut app, Key::Enter, false);
    assert_eq!(app.world().resource::<Menu>().screen, Screen::Seasons);
    assert!(app.world().resource::<Menu>().pending.is_none());
    press(&mut app, Key::Escape, false);
    assert_eq!(app.world().resource::<Menu>().screen, Screen::Home);
    press(&mut app, Key::Enter, false);
    assert_eq!(app.world().resource::<Menu>().screen, Screen::Race);
    press(&mut app, Key::Character("f".into()), false);
    press(&mut app, Key::ArrowDown, false);
    press(&mut app, Key::Enter, false);
    assert!(app.world().resource::<Menu>().modals.folder_dropdown);
    assert!(app.world().resource::<Menu>().track_list.folders.is_empty());
    press(&mut app, Key::Space, false);
    assert!(!app.world().resource::<Menu>().modals.folder_dropdown);
    assert_eq!(
        app.world().resource::<Menu>().track_list.folders,
        ["Tracks"]
    );
}

fn field(pointer: &str) -> usize {
    RACE.iter()
        .position(|field| field.pointer == pointer)
        .unwrap()
}

fn advance_controls(app: &mut App, milliseconds: u64) {
    app.world_mut()
        .resource_mut::<Time<Real>>()
        .advance_by(Duration::from_millis(milliseconds));
    app.update();
}

#[test]
fn held_race_arrows_stop_on_focus_loss() {
    let mut app = app(1);
    app.init_resource::<Time<Real>>();
    select_tab(
        &mut app.world_mut().resource_mut::<Menu>(),
        RaceTab::Settings,
    );
    let fuel = field("/consumables/fuel_use");
    apply_setting(&mut app.world_mut().resource_mut::<Menu>(), fuel, -100);
    app.update();
    focus_action(
        &mut app,
        |a| matches!(a, Action::RaceSlider(i) if *i == fuel),
    );
    app.world_mut()
        .resource_mut::<ButtonInput<Key>>()
        .press(Key::ArrowRight);
    app.world_mut()
        .resource_mut::<ButtonInput<KeyCode>>()
        .press(KeyCode::ArrowRight);
    app.update();
    app.world_mut()
        .query::<&mut Window>()
        .single_mut(app.world_mut())
        .unwrap()
        .focused = false;
    advance_controls(&mut app, 500);
    app.world_mut()
        .query::<&mut Window>()
        .single_mut(app.world_mut())
        .unwrap()
        .focused = true;
    advance_controls(&mut app, 500);
    assert_eq!(
        settings(app.world().resource::<Menu>())
            .consumables
            .fuel_use,
        1
    );
}

#[test]
fn rules_group_keeps_consumables_separate_and_saves_rewind_and_missed_checkpoints() {
    let fixture = test_fixture::Fixture::new();
    let path = fixture.0.join("race-rules.json");
    reverserally_engine::settings::load(&path, true).unwrap();
    let mut app = app(16);
    app.world_mut()
        .resource_mut::<Menu>()
        .preferences
        .as_mut()
        .unwrap()
        .settings_file = Some(path.clone());
    select_tab(
        &mut app.world_mut().resource_mut::<Menu>(),
        RaceTab::Settings,
    );
    app.update();
    press(&mut app, Key::Tab, false);
    assert_eq!(
        app.world().resource::<Menu>().setup_component,
        ComponentFocus::Rules
    );
    for (pointer, expected) in [
        ("/game/rewind", serde_json::json!(true)),
        ("/game/missed_checkpoints", serde_json::json!("warn")),
        ("/game/blue_flags", serde_json::json!(true)),
    ] {
        let index = field(pointer);
        assert!(matches!(focused(&app), Action::RaceSetting(i, _) if i == index));
        press(&mut app, Key::Space, false);
        app.world_mut().resource_mut::<Menu>().wait_for_save();
        app.update();
        let saved = reverserally_engine::settings::read(&path).unwrap();
        assert_eq!(
            serde_json::to_value(saved).unwrap().pointer(pointer),
            Some(&expected)
        );
        assert!(settings(app.world().resource::<Menu>()).game.rewind);
        press(&mut app, Key::ArrowDown, false);
    }
    let config = settings(app.world().resource::<Menu>());
    assert!(config.game.rewind);
    assert_eq!(
        config.game.missed_checkpoints,
        reverserally_engine::settings::MissedCheckpoints::Warn
    );
    assert!(config.game.blue_flags);
    assert!(!config.game.recovery && !config.game.rolling_start);
    assert_eq!(
        config.game.extended_grid_wave_time,
        reverserally_engine::physics::start_grid::WaveChoice::Auto
    );

    let start = field("/game/qualifying/start");
    focus_action(
        &mut app,
        |action| matches!(action, Action::RaceSetting(i, _) if *i == start),
    );
    for expected in ["staggered", "solo", "flying"] {
        press(&mut app, Key::ArrowRight, false);
        app.world_mut().resource_mut::<Menu>().wait_for_save();
        app.update();
        let saved = reverserally_engine::settings::read(&path).unwrap();
        assert_eq!(serde_json::json!(saved.game.qualifying.start), expected);
    }

    let penalty = field("/game/qualifying/contact_penalty");
    focus_action(
        &mut app,
        |action| matches!(action, Action::RaceSetting(i, _) if *i == penalty),
    );
    for expected in ["human_only", "on", "off"] {
        press(&mut app, Key::ArrowRight, false);
        app.world_mut().resource_mut::<Menu>().wait_for_save();
        app.update();
        let saved = reverserally_engine::settings::read(&path).unwrap();
        assert_eq!(
            serde_json::json!(saved.game.qualifying.contact_penalty),
            expected
        );
        assert_eq!(
            settings(app.world().resource::<Menu>()).game.qualifying,
            saved.game.qualifying
        );
    }

    for rally in [false, true] {
        {
            let mut menu = app.world_mut().resource_mut::<Menu>();
            menu.preferences
                .as_mut()
                .unwrap()
                .preferences
                .game
                .rally
                .enabled = rally;
            menu.dirty = true;
        }
        app.update();
        let menu = app.world().resource::<Menu>();
        let [left, top, width, height] = ComponentFocus::Rules.bounds();
        let mut pointers = Vec::new();
        for control in &menu.setup_actions {
            if let Action::RaceSetting(i, _) | Action::RaceSlider(i) = control.action {
                let pointer = RACE[i].pointer;
                if control.component == Some(ComponentFocus::Settings) {
                    assert!(pointer.starts_with("/consumables/"));
                } else if control.component == Some(ComponentFocus::Rules) {
                    pointers.push(pointer);
                    let [x, y, w, h] = control.rect;
                    assert!(
                        x >= left && y >= top && x + w <= left + width && y + h <= top + height
                    );
                }
            }
        }
        assert_eq!(
            pointers,
            if rally {
                vec![
                    "/game/rewind",
                    "/game/missed_checkpoints",
                    "/game/recovery",
                    "/game/slipstream",
                    "/game/rally/start_interval",
                ]
            } else {
                vec![
                    "/game/rewind",
                    "/game/missed_checkpoints",
                    "/game/blue_flags",
                    "/game/recovery",
                    "/game/rolling_start",
                    "/game/slipstream",
                    "/game/extended_grid_wave_time",
                    "/game/qualifying/start",
                    "/game/qualifying/contact_penalty",
                ]
            }
        );
    }
    let rewind = field("/game/rewind");
    assert!(capabilities::allows(true, Action::RaceSetting(rewind, 1)));
    assert!(capabilities::allows(true, Action::RaceSlider(rewind)));

    // Multiplayer locks blue flags on whatever the saved choice.
    let blue_flags = field("/game/blue_flags");
    {
        let mut menu = app.world_mut().resource_mut::<Menu>();
        menu.preferences
            .as_mut()
            .unwrap()
            .preferences
            .game
            .rally
            .enabled = false;
        menu.preferences
            .as_mut()
            .unwrap()
            .preferences
            .game
            .blue_flags = false;
        menu.setup_mode = Mode::Multiplayer;
        menu.dirty = true;
    }
    app.update();
    let menu = app.world().resource::<Menu>();
    assert!(!menu.setup_actions.iter().any(|control| matches!(
        control.action,
        Action::RaceSetting(i, _) | Action::RaceSlider(i) if i == blue_flags
    )));
    let texts: Vec<_> = app
        .world_mut()
        .query::<&Text>()
        .iter(app.world())
        .map(|t| t.0.clone())
        .collect();
    assert!(texts.iter().any(|t| t == "On (multiplayer)"), "{texts:?}");
}

fn type_text(app: &mut App, text: &str) {
    for c in text.chars() {
        let key = if c == ' ' {
            Key::Space
        } else {
            Key::Character(c.to_string().into())
        };
        press(app, key, false);
    }
}

fn ctrl_f(app: &mut App) {
    app.world_mut()
        .resource_mut::<ButtonInput<KeyCode>>()
        .press(KeyCode::ControlLeft);
    app.world_mut()
        .resource_mut::<ButtonInput<KeyCode>>()
        .press(KeyCode::KeyF);
    press(app, Key::Character("f".into()), false);
}

#[test]
fn track_search_filters_every_folder_keeps_selection_and_returns_to_the_grid() {
    let mut app = app(12);
    {
        let mut menu = app.world_mut().resource_mut::<Menu>();
        menu.groups = vec!["Circuits".into(), "Rally / Nordic".into()];
        for (i, track) in menu.catalog.tracks.iter_mut().enumerate() {
            track.group = if i < 6 { "Circuits" } else { "Rally / Nordic" }.into();
        }
        menu.catalog.tracks[2].name = "Windmill Loop".into();
        menu.catalog.tracks[8].name = "Winter Stage".into();
        menu.catalog.tracks[9].name = "Frozen Wind".into();
        menu.selected_tracks = vec![0, 9];
        // Only one folder is shown; the search still looks through all of them.
        menu.track_list.folders = vec!["Circuits".into()];
        menu.setup_component = ComponentFocus::Format;
    }
    app.update();
    ctrl_f(&mut app);
    let menu = app.world().resource::<Menu>();
    assert!(menu.track_list.typing);
    assert_eq!(menu.setup_component, ComponentFocus::Track);
    // Letters that are menu shortcuts type instead.
    type_text(&mut app, "WIN");
    let menu = app.world().resource::<Menu>();
    assert_eq!(menu.track_list.query, "WIN");
    assert_eq!(menu.tracks(), [2, 8, 9]);
    assert!(!menu.modals.folder_dropdown && !menu.modals.random_tracks.open);
    // Every word must appear in the name or folder.
    type_text(&mut app, " nordic");
    assert_eq!(app.world().resource::<Menu>().tracks(), [8, 9]);
    assert_eq!(app.world().resource::<Menu>().track, Some(8));
    press(&mut app, Key::Backspace, false);
    assert_eq!(app.world().resource::<Menu>().track_list.query, "WIN nordi");
    let mut drawn: Vec<_> = app
        .world_mut()
        .query::<(&TextSpan, &track_grid::SearchChar)>()
        .iter(app.world())
        .map(|(span, c)| (c.0, span.0.clone()))
        .collect();
    drawn.sort();
    assert_eq!(
        drawn.into_iter().map(|(_, c)| c).collect::<String>(),
        "WIN nordi"
    );
    let texts: Vec<_> = app
        .world_mut()
        .query::<&Text>()
        .iter(app.world())
        .map(|t| t.0.clone())
        .collect();
    assert!(texts.iter().any(|t| t == "Rally / Nordic"));
    // Enter returns to the grid with the search kept; arrows move again.
    press(&mut app, Key::Enter, false);
    let menu = app.world().resource::<Menu>();
    assert!(!menu.track_list.typing);
    assert_eq!(menu.track_list.query, "WIN nordi");
    assert_eq!(menu.setup_component, ComponentFocus::Track);
    assert!(matches!(focused(&app), Action::Track(8)));
    press(&mut app, Key::ArrowRight, false);
    assert_eq!(app.world().resource::<Menu>().track, Some(9));
    press(&mut app, Key::Space, false);
    assert_eq!(app.world().resource::<Menu>().selected_tracks, [0]);
    press(&mut app, Key::Space, false);
    assert_eq!(app.world().resource::<Menu>().selected_tracks, [0, 9]);
    // Escape in the box clears the search; clicking a track leaves the box.
    ctrl_f(&mut app);
    press(&mut app, Key::Escape, false);
    let menu = app.world().resource::<Menu>();
    assert!(!menu.track_list.typing && menu.track_list.query.is_empty());
    assert_eq!(menu.tracks().len(), 6);
    assert_eq!(menu.screen, Screen::Race);
    ctrl_f(&mut app);
    type_text(&mut app, "zzz");
    assert!(app.world().resource::<Menu>().tracks().is_empty());
    assert_eq!(app.world().resource::<Menu>().track, None);
    let texts: Vec<_> = app
        .world_mut()
        .query::<&Text>()
        .iter(app.world())
        .map(|t| t.0.clone())
        .collect();
    assert!(texts.iter().any(|t| t == "No tracks match the search."));
    // With nothing listed, no control takes focus and Enter keeps typing.
    let highlighted = |app: &mut App| {
        app.world_mut()
            .query_filtered::<(), With<KeyboardSelected>>()
            .iter(app.world())
            .count()
    };
    assert_eq!(highlighted(&mut app), 0);
    press(&mut app, Key::Enter, false);
    assert!(app.world().resource::<Menu>().track_list.typing);
    assert_eq!(highlighted(&mut app), 0);
    app.world_mut().spawn((
        Action::SearchTracks,
        Interaction::Pressed,
        BackgroundColor(PAPER),
    ));
    app.update();
    assert!(app.world().resource::<Menu>().track_list.typing);
    // Clicking the box while typing keeps the search and drops the selection.
    assert!(!app.world().resource::<Menu>().track_list.selected);
    // The clear button empties the search and keeps the box focused.
    app.world_mut().spawn((
        Action::ClearTrackSearch,
        Interaction::Pressed,
        BackgroundColor(PAPER),
    ));
    app.update();
    let menu = app.world().resource::<Menu>();
    assert!(menu.track_list.typing && menu.track_list.query.is_empty());
    assert_eq!(menu.tracks().len(), 6);
    press(&mut app, Key::Tab, false);
    let menu = app.world().resource::<Menu>();
    assert!(!menu.track_list.typing);
    assert_eq!(menu.setup_component, ComponentFocus::Drivers);
    assert_eq!(menu.selected_tracks, [0, 9]);
}
