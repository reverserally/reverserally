//! Behavioral coverage for menu selection and modal isolation.
use super::*;
use clap::Parser;

#[test]
fn menu_preserves_direct_and_automated_launches() {
    assert!(Args::parse_from(["game"]).opens_menu());
    for flags in [
        vec!["--no-menu"],
        vec!["--track", "a.trk"],
        vec!["--mode", "headless", "--ticks", "1"],
        vec!["--mode", "scripted", "--scenario", "a.json"],
        vec!["--car", "a.car", "--list-cars"],
    ] {
        assert!(!Args::parse_from([vec!["game"], flags].concat()).opens_menu());
    }
    assert!(Args::parse_from(["game", "--menu", "--track", "a.trk"]).opens_menu());
}
#[test]
fn selected_assets_replace_cli_assets_without_losing_settings() {
    let original = [
        "--menu",
        "--hotlap",
        "--car=old.car",
        "--car-name",
        "Mini",
        "--track",
        "old.trk",
        "--cars-dir",
        "C:/my cars",
        "--antialiasing",
        "msaa2",
        "--shadow-mode",
        "off",
        "--laps=99",
        "--laps",
        "3",
        "--eos-invite-out",
        "invite.txt",
    ];
    let args = forwarded_args(original.map(OsString::from));
    assert_eq!(
        args,
        [
            "--antialiasing",
            "msaa2",
            "--shadow-mode",
            "off",
            "--no-menu"
        ]
        .map(OsString::from)
    );
}
#[test]
fn profile_defaults_assign_cars_and_preserve_saved_choices() {
    let dir = std::env::temp_dir().join(format!("rr-profile-defaults-{}", stamp()));
    let path = dir.join("profiles");
    let car = Entry {
        lap_length: 0,
        path: "first.car".into(),
        name: "First".into(),
        group: "Cars".into(),
        index: 2,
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
    };
    let drivers = drivers_for_menu(&path, Some(&car)).unwrap();
    assert!(
        drivers
            .iter()
            .all(|d| d.car == car.path && d.car_index == 2)
    );
    let mut menu = Menu {
        screen: setup::Screen::Race,
        driver_settings: path.clone(),
        drivers,
        ..default()
    };
    menu.drivers[2].car = "selected.car".into();
    menu.drivers[2].car_index = 3;
    menu.drivers[2].skill = Some(147);
    menu.save_drivers().unwrap();
    let loaded = drivers_for_menu(&path, Some(&car)).unwrap();
    assert_eq!(loaded[2].car, PathBuf::from("selected.car"));
    assert_eq!(loaded[2].skill, Some(147));
    menu.drivers[1].skill = Some(201);
    assert!(menu.save_drivers().is_err());
    assert_eq!(load_drivers(&path).unwrap()[1].skill, Some(100));
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn profiles_toggle_driver_capacity_order_and_empty_start() {
    let dir = std::env::temp_dir().join(format!("rr-profile-roster-{}", stamp()));
    let catalog: Catalog = serde_json::from_value(serde_json::json!({
        "cars":[{"path":"test.car","name":"Formula","group":"Cars"}],
        "tracks":[{"path":"test.trk","name":"Oval","group":"Default"}],
        "groups":["Default"], "warnings":[]
    }))
    .unwrap();
    let mut menu = Menu {
        screen: setup::Screen::Race,
        drivers: default_drivers(catalog.cars.first()),
        driver_settings: dir.join("profiles"),
        catalog,
        track: Some(0),
        selected_tracks: vec![0],
        ..default()
    };
    assert!(!menu.can_start());
    assert_eq!(menu.drivers.len(), MAX_DRIVERS + 1);
    for i in 1..=MAX_DRIVERS {
        menu.toggle_driver(i);
    }
    assert_eq!(menu.roster, [1, 2, 3, 4, 5, 6]);
    assert!(menu.status.contains("full (6 drivers)"));
    menu.roster.clear();
    let mut preferences = Args::parse_from(["reverserally-game"]);
    preferences.preferences.game.extended_starting_grid = true;
    menu.preferences = Some(preferences);
    assert!(
        menu.drivers[1..]
            .iter()
            .all(|d| d.skill.is_some_and(|skill| skill <= 200))
    );
    for i in 1..=MAX_DRIVERS {
        menu.toggle_driver(i);
    }
    assert!(menu.can_start());
    assert_eq!(menu.roster, (1..=MAX_DRIVERS).collect::<Vec<_>>());
    menu.toggle_driver(0);
    assert_eq!(menu.roster.len(), MAX_DRIVERS);
    assert!(menu.status.contains("full"));
    menu.toggle_driver(3);
    menu.toggle_driver(0);
    assert_eq!(
        menu.roster,
        (1..=MAX_DRIVERS)
            .filter(|&i| i != 3)
            .chain([0])
            .collect::<Vec<_>>()
    );
    assert_eq!(menu.roster_entries()[MAX_DRIVERS - 1]["name"], "Player");
    assert_eq!(menu.roster_entries()[MAX_DRIVERS - 1]["input_slot"], 0);
    assert!(
        menu.roster_entries()[MAX_DRIVERS - 1]
            .get("skill")
            .is_none()
    );
    assert!(!dir.exists()); // Roster editing performs no settings writes.
    menu.save_drivers().unwrap();
    let profile_bytes = load_drivers(&menu.driver_settings).unwrap();
    menu.driver_settings = dir.join("missing/profiles");
    fs::write(dir.join("missing"), "not a directory").unwrap();
    menu.toggle_driver(0);
    assert_eq!(
        menu.roster,
        (1..=MAX_DRIVERS).filter(|&i| i != 3).collect::<Vec<_>>()
    );
    assert_eq!(load_drivers(&dir.join("profiles")).unwrap(), profile_bytes);
    fs::remove_file(dir.join("missing")).unwrap();
    fs::remove_dir_all(dir.join("profiles")).unwrap();
    fs::remove_dir(dir).unwrap();
}

#[test]
fn matching_roster_cars_keeps_saved_profiles_and_rolls_back_the_failed_edit() {
    let fixture = test_fixture::Fixture::new();
    let directory = fixture.0.join("match-profiles");
    let mut menu = Menu {
        screen: setup::Screen::Race,
        focus: MenuFocus::Roster,
        drivers: default_drivers(None),
        driver_settings: directory.clone(),
        roster: vec![0, 1, 2],
        roster_row: 2,
        catalog: serde_json::from_value(serde_json::json!({
            "cars": [{"path":"test.car","name":"General","index":2,"group":"Cars"}],
            "tracks": [], "groups": [], "warnings": []
        }))
        .unwrap(),
        ..default()
    };
    menu.drivers[2].car = "test.car".into();
    menu.drivers[2].car_index = 2;
    let original = menu.drivers[1].clone();
    // Only the second write should fail.
    fs::create_dir_all(directory.join(format!("{}.json", original.id))).unwrap();
    menu.match_roster_cars(false);
    menu.wait_for_save();
    let saved =
        profiles::read_one(&directory.join(format!("{}.json", menu.drivers[0].id))).unwrap();
    assert_eq!(saved.car_index, 2);
    assert_eq!(saved, menu.drivers[0]);
    assert_eq!(menu.drivers[1], original);
    assert!(!menu.modals.notices.is_empty());
}

#[test]
fn missing_selected_profiles_keep_the_roster_until_the_files_are_restored() {
    let fixture = test_fixture::Fixture::new();
    let directory = fixture.0.join("profiles");
    let drivers = profiles::load(&directory).unwrap().drivers;
    let missing = directory.join(format!("{}.json", drivers[0].id));
    let bytes = fs::read(&missing).unwrap();
    let mut menu = Menu {
        screen: setup::Screen::Race,
        drivers,
        roster: vec![0, 1],
        driver_settings: directory,
        ..default()
    };
    let before = serde_json::to_value(&menu.drivers).unwrap();
    fs::remove_file(&missing).unwrap();
    let error = menu.reload_profiles().unwrap_err();
    assert!(error.to_string().contains("Profiles missing or unreadable"));
    assert!(menu.profiles_need_reload);
    assert_eq!(menu.roster, [0, 1]);
    assert_eq!(serde_json::to_value(&menu.drivers).unwrap(), before);
    assert!(menu.start().is_err());
    assert!(
        !missing.exists(),
        "Start must not silently recreate the missing profile"
    );
    fs::write(missing, bytes).unwrap();
    menu.reload_profiles().unwrap();
    assert!(!menu.profiles_need_reload);
    assert_eq!(menu.roster, [0, 1]);
}

#[test]
fn race_tabs_keep_ordered_track_selection_and_reject_invalid_rounds() {
    let tracks: Vec<_> = (0..24)
        .map(|i| {
            serde_json::json!({
                "path": format!("track-{i}.trk"), "name": format!("Track {i}"),
                "group": if i < 22 { "Default" } else { "Other" },
                "error": if i == 23 { Some("Unsupported format") } else { None }
            })
        })
        .collect();
    let catalog: Catalog = serde_json::from_value(serde_json::json!({
        "cars": [{"path":"test.car", "name":"Formula", "group":"Cars"}],
        "tracks": tracks, "groups": ["Default", "Other"], "warnings": []
    }))
    .unwrap();
    let mut app = App::new();
    app.insert_resource(Menu {
        screen: setup::Screen::Race,
        drivers: default_drivers(catalog.cars.first()),
        roster: vec![0],
        groups: catalog.groups.clone(),
        catalog,
        track: Some(0),
        laps: 3,
        dirty: true,
        ..default()
    })
    .init_resource::<reverserally_core::preview::State>()
    .init_resource::<ButtonInput<Key>>()
    .add_message::<AppExit>()
    .add_systems(Update, (keyboard, buttons, paint).chain());
    app.world_mut().spawn(Window {
        focused: true,
        ..default()
    });
    app.update();
    assert!(
        app.world_mut()
            .query::<&Action>()
            .iter(app.world())
            .any(|a| matches!(a, Action::OpenDriverPicker(_)))
    );
    assert!(
        app.world_mut()
            .query::<&Action>()
            .iter(app.world())
            .any(|a| matches!(a, Action::OpenCars(_)))
    );
    assert!(
        !app.world_mut()
            .query::<&Action>()
            .iter(app.world())
            .any(|a| match a {
                // Cars & tracks only edits the driver limit and the AI grid.
                Action::RaceSetting(i, _) | Action::RaceSlider(i) => {
                    let pointer = crate::options::RACE[*i].pointer;
                    pointer != "/game/extended_starting_grid"
                        && !setup::AI_GRID.iter().flatten().any(|(p, _)| *p == pointer)
                }
                _ => false,
            })
    );
    let switch_tab = |app: &mut App, tab| {
        let entity = app
            .world_mut()
            .query::<(Entity, &Action)>()
            .iter(app.world())
            .find_map(|(e, a)| matches!(a, Action::RaceTab(t) if *t == tab).then_some(e))
            .unwrap();
        *app.world_mut().get_mut::<Interaction>(entity).unwrap() = Interaction::Pressed;
        app.update();
        app.update();
    };
    switch_tab(&mut app, setup::RaceTab::Settings);
    assert!(
        !app.world_mut()
            .query::<&Action>()
            .iter(app.world())
            .any(|a| {
                matches!(
                    a,
                    Action::Track(_)
                        | Action::OpenDriverPicker(_)
                        | Action::OpenCars(_)
                        | Action::RaceMode
                )
            })
    );
    for pointer in [
        "/consumables/fuel_use",
        "/consumables/tyre_wear",
        "/consumables/damage",
        "/consumables/car_collision_damage",
        "/consumables/scenery_collision_damage",
        "/consumables/fuel_mass",
    ] {
        assert!(app.world_mut().query::<&Action>().iter(app.world()).any(|a| {
            matches!(a, Action::RaceSlider(i) if crate::options::RACE[*i].pointer == pointer)
        }), "missing {pointer}");
    }
    assert!(!app.world_mut().query::<&Action>().iter(app.world()).any(|a| {
        matches!(a, Action::RaceSetting(i, _) if crate::options::RACE[*i].pointer == "/game/starting_order")
    }));
    switch_tab(&mut app, setup::RaceTab::CarsTracks);
    assert_eq!(app.world().resource::<Menu>().roster, [0]);
    for (selected, expected) in [(0, vec![0]), (1, vec![0, 1]), (1, vec![0]), (2, vec![0, 2])] {
        let entity = app
            .world_mut()
            .query::<(Entity, &Action)>()
            .iter(app.world())
            .find_map(|(e, a)| matches!(a, Action::Track(i) if *i == selected).then_some(e))
            .unwrap();
        *app.world_mut().get_mut::<Interaction>(entity).unwrap() = Interaction::Pressed;
        app.update();
        let menu = app.world().resource::<Menu>();
        assert_eq!(menu.selected_tracks, expected);
        assert!(menu.can_start());
    }
    // Keyboard selection appends in the same order as the pointer.
    {
        let mut menu = app.world_mut().resource_mut::<Menu>();
        menu.setup_cursor = menu
            .setup_actions
            .iter()
            .position(|a| matches!(a.action, Action::Track(3)))
            .unwrap();
    }
    app.world_mut()
        .resource_mut::<ButtonInput<Key>>()
        .press(Key::Space);
    app.update();
    assert_eq!(app.world().resource::<Menu>().selected_tracks, [0, 2, 3]);
    {
        let mut menu = app.world_mut().resource_mut::<Menu>();
        menu.selected_tracks = vec![0, 1];
        assert!(
            menu.can_start(),
            "a race series can start without the season editor"
        );
        menu.toggle_track(23);
        assert_eq!(menu.selected_tracks, [0, 1, 23]);
        assert!(!menu.can_start());
        assert!(menu.status.contains("Unsupported format"));
        menu.toggle_track(23);
        menu.toggle_track(21);
        track_grid::step_folder(&mut menu, 1);
        assert_eq!(
            menu.selected_tracks,
            [0, 1, 21],
            "browsing must not change the chosen track"
        );
        menu.toggle_track(22);
        assert_eq!(menu.selected_tracks, [0, 1, 21, 22]);
    }
}

#[test]
fn statistics_reset_requires_confirmation_and_preserves_profile_and_roster() {
    let dir = std::env::temp_dir().join(format!("rr-reset-ui-{}", profiles::new_id()));
    profiles::initialize(&dir).unwrap();
    reverserally_engine::profile_stats::apply(
        &dir,
        &reverserally_engine::profile_stats::RaceResult {
            race_id: profiles::new_id(),
            season: false,
            awards: vec![reverserally_engine::profile_stats::Award {
                profile_id: "default-01".into(),
                epoch: 0,
                position: 1,
                fastest_lap: true,
                pole: true,
                points: 11,
            }],
        },
    )
    .unwrap();
    let drivers = profiles::read(&dir).unwrap();
    assert_eq!(drivers[0].statistics.pole_positions, 1);
    let original = drivers[0].clone();
    let mut app = App::new();
    app.insert_resource(Menu {
        screen: setup::Screen::Race,
        modals: modals::State {
            driver_stats: Some(0),
            ..default()
        },
        drivers,
        roster: vec![0, 2],
        driver_settings: dir.clone(),
        dirty: true,
        ..default()
    })
    .init_resource::<reverserally_core::preview::State>()
    .init_resource::<ButtonInput<Key>>()
    .add_message::<AppExit>()
    .add_systems(Update, (keyboard, buttons, paint).chain());
    app.world_mut().spawn(Window {
        focused: true,
        ..default()
    });
    app.update();
    let reset = |app: &mut App| {
        let mut query = app.world_mut().query::<(Entity, &Action)>();
        let entity = query
            .iter(app.world())
            .find_map(|(e, a)| matches!(a, Action::ResetDriverStats).then_some(e))
            .unwrap();
        app.world_mut()
            .entity_mut(entity)
            .insert(Interaction::Pressed);
        app.update();
    };
    reset(&mut app);
    assert!(app.world().resource::<Menu>().modals.stats_reset_confirm);
    app.world_mut()
        .resource_mut::<ButtonInput<Key>>()
        .press(Key::Escape);
    app.update();
    app.world_mut()
        .resource_mut::<ButtonInput<Key>>()
        .reset_all();
    assert_eq!(
        profiles::read_one(&dir.join("default-01.json"))
            .unwrap()
            .statistics
            .races(),
        1
    );
    reset(&mut app);
    app.world_mut()
        .resource_mut::<ButtonInput<Key>>()
        .press(Key::Enter);
    app.update();
    app.world_mut().resource_mut::<Menu>().wait_for_save();
    let saved = profiles::read_one(&dir.join("default-01.json")).unwrap();
    assert_eq!(saved.statistics.races(), 0);
    assert_eq!(saved.statistics.fastest_laps, 0);
    assert_eq!(saved.statistics.pole_positions, 0);
    let mut expected = original;
    expected.statistics = saved.statistics.clone();
    assert_eq!(saved, expected);
    assert_eq!(app.world().resource::<Menu>().roster, vec![0, 2]);
    assert_eq!(app.world().resource::<Menu>().modals.driver_stats, Some(0));
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn car_dropdown_isolates_inputs_and_updates_only_its_profile() {
    let dir = std::env::temp_dir().join(format!("rr-profile-dropdown-{}", stamp()));
    let catalog: Catalog = serde_json::from_value(serde_json::json!({
            "cars":[{"path":"test.car","name":"Formula","group":"Cars"},{"path":"test.car","name":"General","index":1,"group":"Cars"}],
            "tracks":[], "groups":[], "warnings":[]
        })).unwrap();
    let mut app = App::new();
    app.insert_resource(Menu {
        screen: setup::Screen::Race,
        modals: modals::State {
            car_driver: 6,
            car_dropdown: true,
            car_tier: true,
            ..default()
        },
        drivers: default_drivers(catalog.cars.first()),
        roster: vec![6, 0],
        driver_slot: 6,
        car: Some(0),
        driver_settings: dir.join("profiles"),
        catalog,
        ..default()
    })
    .init_resource::<reverserally_core::preview::State>()
    .init_resource::<ButtonInput<Key>>()
    .add_message::<AppExit>()
    .add_systems(Update, (poll_menu_saves, keyboard, buttons).chain());
    app.world_mut().spawn(Window {
        focused: true,
        ..default()
    });
    app.world().resource::<Menu>().save_drivers().unwrap();
    let stale_profile = app
        .world_mut()
        .spawn((
            Action::RemoveRaceDriver(6),
            Interaction::Pressed,
            BackgroundColor(PAPER),
        ))
        .id();
    app.update();
    assert_eq!(app.world().resource::<Menu>().roster, vec![6, 0]);
    app.world_mut().entity_mut(stale_profile).despawn();
    for key in [
        Key::ArrowDown,
        Key::Character("i".into()),
        Key::Character("o".into()),
    ] {
        app.world_mut()
            .resource_mut::<ButtonInput<Key>>()
            .press(key);
        app.update();
    }
    assert_eq!(app.world().resource::<Menu>().drivers[6].car_index, 0);
    assert_eq!(app.world().resource::<Menu>().laps, 0);
    assert!(
        app.world()
            .resource::<reverserally_core::preview::State>()
            .info
            .is_none()
    );
    app.world_mut()
        .resource_mut::<ButtonInput<Key>>()
        .press(Key::Enter);
    app.update();
    assert!(app.world().resource::<Menu>().modals.car_dropdown);
    assert_eq!(app.world().resource::<Menu>().drivers[6].car_index, 0);
    app.world_mut()
        .resource_mut::<ButtonInput<Key>>()
        .press(Key::Space);
    app.update();
    app.world_mut().resource_mut::<Menu>().wait_for_save();
    app.update();
    let menu = app.world().resource::<Menu>();
    assert!(!menu.modals.car_dropdown);
    assert_eq!(menu.drivers[6].car_index, 1);
    assert_eq!(menu.drivers[0].car_index, 0);
    assert_eq!(load_drivers(&menu.driver_settings).unwrap()[6].car_index, 1);
    assert!(menu.pending.is_none());
    assert_eq!(app.world().resource::<Messages<AppExit>>().len(), 0);
    fs::remove_dir_all(dir.join("profiles")).unwrap();
    app.world_mut().resource_mut::<Menu>().modals.car_dropdown = true;
    let backdrop = app
        .world_mut()
        .spawn((
            Action::DismissCars,
            Interaction::Pressed,
            BackgroundColor(Color::NONE),
        ))
        .id();
    app.update();
    assert!(!app.world().resource::<Menu>().modals.car_dropdown);
    assert_eq!(
        app.world().get::<BackgroundColor>(backdrop).unwrap().0,
        Color::NONE
    );
    fs::remove_dir(dir).unwrap();
}

#[test]
fn folder_dropdown_selects_adds_scrolls_and_blocks_background_controls() {
    fn press(app: &mut App, key: Key) {
        app.world_mut()
            .resource_mut::<ButtonInput<Key>>()
            .reset_all();
        app.world_mut()
            .resource_mut::<ButtonInput<Key>>()
            .press(key);
        app.update();
    }
    fn press_shifted(app: &mut App, key: Key) {
        let mut keys = app.world_mut().resource_mut::<ButtonInput<Key>>();
        keys.reset_all();
        keys.press(Key::Shift);
        keys.press(key);
        app.update();
        app.world_mut()
            .resource_mut::<ButtonInput<Key>>()
            .release(Key::Shift);
    }
    fn click(app: &mut App, action: Action) {
        let entity = app
            .world_mut()
            .spawn((action, Interaction::Pressed, BackgroundColor(PAPER)))
            .id();
        app.update();
        app.world_mut().despawn(entity);
    }
    let mut app = App::new();
    app.insert_resource(Menu {
        screen: setup::Screen::Race,
        groups: (0..10).map(|i| format!("Folder {i}")).collect(),
        catalog: Catalog {
            tracks: vec![Entry {
                lap_length: 0,
                path: "test.trk".into(),
                name: "Test".into(),
                group: "Folder 0".into(),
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
            }],
            ..default()
        },
        track: Some(0),
        selected_tracks: vec![0],
        laps: 3,
        ..default()
    })
    .init_resource::<reverserally_core::preview::State>()
    .init_resource::<ButtonInput<Key>>()
    .add_message::<AppExit>()
    .add_systems(Update, (keyboard, buttons).chain());
    app.world_mut().spawn(Window {
        focused: true,
        ..default()
    });

    click(&mut app, Action::OpenFolders);
    assert!(app.world().resource::<Menu>().modals.folder_dropdown);
    assert!(app.world().resource::<Menu>().track_list.folders.is_empty());
    for action in [
        Action::Start,
        Action::Folder(1),
        Action::Laps(1),
        Action::Options,
        Action::Track(0),
        Action::SearchTracks,
    ] {
        click(&mut app, action);
    }
    for key in [
        Key::Tab,
        Key::Character("o".into()),
        Key::Character("i".into()),
    ] {
        press(&mut app, key);
    }
    let menu = app.world().resource::<Menu>();
    assert!(menu.modals.folder_dropdown);
    assert!(menu.track_list.folders.is_empty());
    assert!(!menu.track_list.typing);
    // Letters type into the folder search instead of reaching menu hotkeys.
    assert_eq!(menu.modals.folder_query, "oi");
    assert!(track_grid::folder_matches(menu).is_empty());
    assert_eq!(menu.laps, 3);
    assert_eq!(menu.selected_tracks, vec![0]);
    assert!(!menu.modals.options_open && menu.pending.is_none());
    assert!(
        app.world()
            .resource::<reverserally_core::preview::State>()
            .info
            .is_none()
    );
    press(&mut app, Key::Backspace);
    press(&mut app, Key::Backspace);
    assert!(
        app.world()
            .resource::<Menu>()
            .modals
            .folder_query
            .is_empty()
    );
    // The cursor stays on the first folder the search matched.
    assert_eq!(app.world().resource::<Menu>().modals.folder_cursor, 1);
    press(&mut app, Key::Home);
    // Row 0 is All folders; ten folders follow it.
    press(&mut app, Key::ArrowUp);
    assert_eq!(app.world().resource::<Menu>().modals.folder_cursor, 10);
    assert_eq!(app.world().resource::<Menu>().modals.folder_scroll, 4);
    press(&mut app, Key::ArrowDown);
    assert_eq!(app.world().resource::<Menu>().modals.folder_cursor, 0);
    assert_eq!(app.world().resource::<Menu>().modals.folder_scroll, 0);
    press(&mut app, Key::Escape);
    assert!(!app.world().resource::<Menu>().modals.folder_dropdown);
    assert!(app.world().resource::<Menu>().track_list.folders.is_empty());
    assert!(app.world().resource::<Messages<AppExit>>().is_empty());

    press(&mut app, Key::Character("f".into()));
    assert_eq!(app.world().resource::<Menu>().modals.folder_cursor, 0);
    press(&mut app, Key::End);
    press(&mut app, Key::Space);
    let menu = app.world().resource::<Menu>();
    assert!(!menu.modals.folder_dropdown);
    assert_eq!(menu.track_list.folders, ["Folder 9"]);
    assert_eq!(menu.track_list.scroll, 0);
    assert_eq!(menu.track, None);
    assert_eq!(menu.selected_tracks, vec![0]);
    assert_eq!(menu.focus, MenuFocus::Tracks);

    // The list opens at the shown folder; Page Up moves the cursor a list height.
    click(&mut app, Action::OpenFolders);
    assert_eq!(app.world().resource::<Menu>().modals.folder_cursor, 10);
    assert_eq!(app.world().resource::<Menu>().modals.folder_scroll, 4);
    click(&mut app, Action::Folders(-1));
    assert_eq!(app.world().resource::<Menu>().modals.folder_cursor, 3);
    assert_eq!(app.world().resource::<Menu>().modals.folder_scroll, 3);
    click(&mut app, Action::SelectFolder(1));
    assert_eq!(
        app.world().resource::<Menu>().track_list.folders,
        ["Folder 0"]
    );
    assert_eq!(app.world().resource::<Menu>().track, Some(0));
    // Shift adds folders and keeps the list open; again removes one.
    click(&mut app, Action::OpenFolders);
    press_shifted(&mut app, Key::ArrowDown);
    press_shifted(&mut app, Key::Space);
    let menu = app.world().resource::<Menu>();
    assert!(menu.modals.folder_dropdown);
    assert_eq!(menu.track_list.folders, ["Folder 0", "Folder 1"]);
    click(&mut app, Action::AddFolder(5));
    click(&mut app, Action::AddFolder(1));
    let menu = app.world().resource::<Menu>();
    assert_eq!(menu.track_list.folders, ["Folder 1", "Folder 4"]);
    assert_eq!(menu.track, None);
    assert_eq!(track_grid::folder_label(menu), "2 folders");
    click(&mut app, Action::AddFolder(0));
    assert!(app.world().resource::<Menu>().track_list.folders.is_empty());
    assert_eq!(app.world().resource::<Menu>().track, Some(0));
    click(&mut app, Action::DismissFolders);
    assert!(!app.world().resource::<Menu>().modals.folder_dropdown);
    assert!(app.world().resource::<Menu>().track_list.folders.is_empty());
}
