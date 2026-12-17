use super::*;
use bevy::ecs::system::RunSystemOnce;

fn menu() -> (crate::android::tests::Fixture, Menu) {
    let fixture = crate::android::tests::Fixture::new();
    let args = crate::android::app_configuration(fixture.0.clone()).unwrap();
    assert!(args.opens_menu());
    assert!(!args.is_android_spike());
    assert!(args.android_app);
    assert!(args.additional_cars_dirs.is_empty());
    assert!(args.additional_tracks_dirs.is_empty());
    assert!(args.additional_sounds_dirs.is_empty());
    assert_eq!(args.data_location_file, None);
    let menu = launch::prepare_menu(&args).unwrap();
    (fixture, menu)
}

#[test]
fn settings_benchmark_runs_an_android_session_with_a_private_report() {
    let (fixture, mut menu) = menu();
    menu.toggle_track(0);
    let human = menu
        .drivers
        .iter()
        .position(|driver| driver.controller == "human")
        .unwrap();
    menu.toggle_driver(human);
    menu.start_benchmark(6).unwrap();
    let pending = menu.pending.take().unwrap();
    assert!(pending.android_app);
    assert_eq!(pending.benchmark, Some(6));
    let mut benchmark = None;
    crate::run_session_with(pending, |sim, _| {
        assert!(sim.is_android_app());
        benchmark = sim.log.settings.benchmark.clone();
        Ok(())
    })
    .unwrap();
    let benchmark = benchmark.unwrap();
    assert_eq!(benchmark.cars, Some(6));
    assert!(
        benchmark
            .report
            .unwrap()
            .starts_with(fixture.0.join("benchmarks"))
    );
}

#[test]
fn a_fresh_install_races_on_the_bundled_rr_collection_without_imports() {
    let fixture = crate::android::tests::Fixture::empty();
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("assets");
    let files = reverserally_game::assets::distribution::distribution_files(&source).unwrap();
    // What startup does with the APK's inventory on every launch.
    let seed = || {
        for path in &files {
            let bytes = fs::read(source.join(path)).unwrap();
            let entry =
                reverserally_game::android_bundle::Entry::new(path.clone(), &bytes).unwrap();
            crate::android::seed_asset(&fixture.0, &entry, &bytes).unwrap();
        }
    };
    seed();
    // An imported GR1 pack does not displace RR as the automatic choice.
    let gr1 = fixture.0.join("assets/sounds/Default");
    fs::create_dir_all(&gr1).unwrap();
    for name in ["engine", "skid", "damage", "ding", "yeah"] {
        fs::copy(
            source.join(format!("sounds/RR/{name}.wav")),
            gr1.join(format!("{name}.wav")),
        )
        .unwrap();
    }
    let args = crate::android::app_configuration(fixture.0.clone()).unwrap();
    let assets = fixture.0.join("assets");
    assert_eq!(
        args.palette.as_ref().unwrap().canonicalize().unwrap(),
        assets
            .join("palettes/RR/ReverseRally.pal")
            .canonicalize()
            .unwrap()
    );
    assert_eq!(args.sounds_dir, assets.join("sounds/RR"));
    let mut menu = launch::prepare_menu(&args).unwrap();
    let tracks: Vec<_> = files.iter().filter(|p| p.ends_with(".track")).collect();
    assert!(!tracks.is_empty());
    for track in &tracks {
        assert!(
            menu.catalog
                .tracks
                .iter()
                .any(|entry| entry.error.is_none() && entry.path.ends_with(track)),
            "Missing {track}: {:?}",
            menu.catalog.warnings
        );
    }
    let human = menu
        .drivers
        .iter()
        .position(|driver| driver.controller == "human")
        .unwrap();
    menu.toggle_driver(human);
    menu.toggle_track(0);
    menu.start().unwrap();
    crate::run_session_with(menu.pending.take().unwrap(), |mut sim, _| {
        assert!(sim.is_android_app());
        sim.advance(1, [[0; 4]; crate::bridge::MAX_PLAYERS])?;
        sim.finish("test", None)?;
        Ok(())
    })
    .unwrap();
    // Seeding again on the next launch keeps records saved into a track.
    let track = assets.join(tracks[0]);
    let mut saved = fs::read(&track).unwrap();
    saved.extend_from_slice(b"saved records");
    fs::write(&track, &saved).unwrap();
    seed();
    assert_eq!(fs::read(&track).unwrap(), saved);
}

#[test]
fn android_home_exposes_offline_workflows_and_rejects_multiplayer() {
    let (_fixture, menu) = menu();
    let mut app = App::new();
    app.insert_resource(menu);
    app.add_message::<AppExit>();
    app.world_mut()
        .run_system_once(|mut commands: Commands, mut menu: ResMut<Menu>| {
            let root = commands.spawn_empty().id();
            touch::draw(
                &mut commands,
                root,
                &mut menu,
                &default(),
                &Window::default(),
                1.,
            );
        })
        .unwrap();
    let texts: Vec<_> = app
        .world_mut()
        .query::<&Text>()
        .iter(app.world())
        .map(|text| text.0.clone())
        .collect();
    assert!(texts.iter().any(|text| text == "Race"));
    assert!(texts.iter().any(|text| text == "Settings"));
    assert!(texts.iter().any(|text| text == "Add assets"));
    assert!(capabilities::allows(true, Action::AddAssets));
    assert!(!capabilities::allows(false, Action::AddAssets));
    for available in ["Seasons", "Replays", "Help", "Credits", "Drivers"] {
        assert!(texts.iter().any(|text| text == available));
    }
    for action in [
        Action::Navigate(setup::Screen::Multiplayer),
        Action::Lan,
        Action::LanEosHost,
        Action::BrowseRaces,
    ] {
        assert!(!capabilities::allows(true, action));
        assert!(capabilities::allows(false, action));
        // The same guard is used by keyboard and pointer action dispatch.
        app.world_mut()
            .run_system_once(
                move |mut menu: ResMut<Menu>, mut exit: MessageWriter<AppExit>| {
                    act(action, &mut menu, &mut Window::default(), &mut exit);
                },
            )
            .unwrap();
        let menu = app.world().resource::<Menu>();
        assert_eq!(menu.screen, setup::Screen::Home);
        assert!(menu.pending.is_none());
        assert!(!menu.modals.lan_open && !menu.modals.options_open);
        assert!(menu.modals.profile_editor.is_none());
    }
}

#[test]
fn android_import_busy_state_keeps_desktop_entries_hidden_and_blocks_navigation() {
    let (_fixture, mut menu) = menu();
    menu.asset_import = Some(asset_import::State::Picking);
    let mut app = App::new();
    app.insert_resource(menu).add_message::<AppExit>();
    app.world_mut()
        .run_system_once(|mut commands: Commands, mut menu: ResMut<Menu>| {
            let root = commands.spawn_empty().id();
            touch::draw(
                &mut commands,
                root,
                &mut menu,
                &default(),
                &Window::default(),
                1.,
            );
        })
        .unwrap();
    let texts: Vec<_> = app
        .world_mut()
        .query::<&Text>()
        .iter(app.world())
        .map(|t| t.0.as_str())
        .collect();
    assert!(!texts.contains(&"Multiplayer"));
    let actions: Vec<_> = app
        .world_mut()
        .query::<&Action>()
        .iter(app.world())
        .copied()
        .collect();
    assert_eq!(actions.len(), 1);
    assert!(matches!(actions[0], Action::Exit));
    app.world_mut()
        .run_system_once(|mut menu: ResMut<Menu>, mut exit: MessageWriter<AppExit>| {
            act(
                Action::Navigate(setup::Screen::Race),
                &mut menu,
                &mut Window::default(),
                &mut exit,
            );
        })
        .unwrap();
    assert_eq!(app.world().resource::<Menu>().screen, setup::Screen::Home);
}

#[test]
fn android_back_closes_picker_and_settings_then_leaves_setup_and_confirms_quit() {
    use bevy::{
        input::{ButtonState, keyboard::KeyboardInput},
        prelude::*,
    };
    let (_fixture, mut menu) = menu();
    menu.screen = setup::Screen::Race;
    menu.setup_component = setup::ComponentFocus::Rules;
    driver_picker::open(&mut menu, driver_picker::Mode::Add);
    let editor = crate::options::Editor::new(menu.preferences.as_ref().unwrap()).unwrap();
    let mut app = App::new();
    crate::session_tests::menu_session::insert_hooks(app.world_mut());
    app.insert_resource(menu)
        .insert_resource(editor)
        .init_resource::<crate::preview::State>()
        .add_message::<KeyboardInput>();
    crate::options::configure(&mut app);
    crate::controller_ui::configure(&mut app);
    crate::quit::configure(&mut app);
    crate::android::configure_navigation(&mut app);
    app.add_systems(Update, keyboard.after(crate::options::Input));
    let window = app.world_mut().spawn(Window::default()).id();
    let back = |app: &mut App| {
        app.world_mut().write_message(KeyboardInput {
            window,
            key_code: KeyCode::BrowserBack,
            logical_key: Key::BrowserBack,
            state: ButtonState::Pressed,
            repeat: false,
            text: None,
        });
        app.update();
    };
    back(&mut app);
    assert!(
        app.world()
            .resource::<Menu>()
            .modals
            .driver_picker
            .is_none()
    );
    assert_eq!(app.world().resource::<Menu>().screen, setup::Screen::Race);
    app.world_mut().resource_mut::<Menu>().modals.options_open = true;
    app.update();
    app.world_mut()
        .resource_mut::<crate::options::Editor>()
        .set_value("/sound/volume", serde_json::json!(41))
        .unwrap();
    back(&mut app);
    // Back flushes the current autosaving settings editor before closing it.
    app.world_mut()
        .resource_mut::<crate::options::Editor>()
        .wait_for_save();
    app.update();
    assert!(!app.world().resource::<crate::options::Editor>().open);
    assert_eq!(
        app.world()
            .resource::<crate::options::Editor>()
            .saved
            .sound
            .volume,
        41
    );
    // A single race steps back from its options to drivers, then tracks,
    // before leaving setup.
    for step in [setup::ComponentFocus::Drivers, setup::ComponentFocus::Track] {
        assert_eq!(app.world().resource::<Menu>().screen, setup::Screen::Race);
        back(&mut app);
        assert_eq!(app.world().resource::<Menu>().setup_component, step);
    }
    back(&mut app);
    assert_eq!(app.world().resource::<Menu>().screen, setup::Screen::Home);
    app.world_mut().resource_mut::<Menu>().modals.info_page = Some(InfoPage::Credits);
    back(&mut app);
    assert!(app.world().resource::<Menu>().modals.info_page.is_none());
    assert!(!app.world().resource::<crate::quit::Prompt>().blocking());
    back(&mut app);
    assert!(app.world().resource::<crate::quit::Prompt>().blocking());
    back(&mut app);
    app.update();
    assert!(!app.world().resource::<crate::quit::Prompt>().blocking());
}

#[test]
fn android_driver_profiles_reach_racing_and_unavailable_drivers_and_page_through_them() {
    let (_fixture, mut menu) = menu();
    let humans: Vec<_> = (0..menu.drivers.len())
        .filter(|&i| menu.drivers[i].controller == "human")
        .collect();
    menu.toggle_driver(humans[0]);
    driver_picker::open(&mut menu, driver_picker::Mode::Profiles);
    let entries = driver_picker::listed(&menu, None, None, driver_picker::Mode::Profiles);
    assert_eq!(entries.len(), menu.drivers.len());
    assert!(!driver_picker::addable(&menu, humans[0]));
    if let Some(&other) = humans.get(1) {
        // One touch driver per race, but the profile stays editable.
        assert!(entries.contains(&other));
        assert!(!driver_picker::addable(&menu, other));
    }
    menu.modals.driver_picker.as_mut().unwrap().profile = Some(humans[0]);
    driver_picker::act(&mut menu, Action::ShowPickedDriverInfo);
    assert_eq!(menu.modals.driver_stats, Some(humans[0]));
    menu.modals.driver_stats = None;
    let roster = menu.roster.clone();
    driver_picker::act(&mut menu, Action::AddDriverProfile(humans[0]));
    assert_eq!(menu.roster, roster);
    // Paging moves the selection, which the touch list follows.
    assert!(entries.len() > driver_picker::ROWS);
    driver_picker::act(&mut menu, Action::PickDriver(entries[0]));
    driver_picker::act(&mut menu, Action::DriverPickerPage(1));
    assert_eq!(
        menu.modals.driver_picker.as_ref().unwrap().profile,
        Some(entries[driver_picker::ROWS])
    );
    let picks: Vec<_> = touch_actions(&mut menu)
        .into_iter()
        .filter_map(|action| match action {
            Action::PickDriver(i) => Some(i),
            _ => None,
        })
        .collect();
    assert!(picks.contains(&entries[driver_picker::ROWS]));
    assert!(!picks.contains(&entries[0]));
    // Add all fills the race without dropping the racing driver or adding
    // a second touch driver.
    driver_picker::act(&mut menu, Action::AddListedDrivers);
    assert!(menu.roster.contains(&humans[0]));
    assert!(humans[1..].iter().all(|i| !menu.roster.contains(i)));
    assert_eq!(menu.roster.len(), menu.driver_limit());
}

#[test]
fn android_race_drivers_offer_the_desktop_roster_controls() {
    let (_fixture, mut menu) = menu();
    menu.screen = setup::Screen::Race;
    menu.setup_component = setup::ComponentFocus::Drivers;
    let human = (0..menu.drivers.len())
        .find(|&i| menu.drivers[i].controller == "human")
        .unwrap();
    let ai = (0..menu.drivers.len())
        .find(|&i| menu.drivers[i].controller == "ai")
        .unwrap();
    menu.toggle_driver(human);
    menu.toggle_driver(ai);
    let grid = setup::extended_grid_setting();
    // An AI driver's rating steppers stay folded into one line until opened.
    let actions = touch_actions(&mut menu);
    assert!(!actions.iter().any(|a| matches!(a, Action::DriverSkill(..))));
    menu.touch_ratings = Some(ai);
    let actions = touch_actions(&mut menu);
    let has = |test: &dyn Fn(&Action) -> bool| actions.iter().any(test);
    assert!(has(&|a| matches!(a, Action::OpenCars(i) if *i == ai)));
    assert!(has(&|a| matches!(a, Action::DriverStats(i) if *i == human)));
    assert!(has(&|a| matches!(a, Action::DriverSkill(i, _) if *i == ai)));
    assert!(has(
        &|a| matches!(a, Action::DriverConsistency(i, _) if *i == ai)
    ));
    assert!(has(
        &|a| matches!(a, Action::DriverAggression(i, _) if *i == ai)
    ));
    assert!(!has(
        &|a| matches!(a, Action::DriverConsistency(i, _) if *i == human)
    ));
    assert!(has(
        &|a| matches!(a, Action::RaceSetting(i, 1) if *i == grid)
    ));
    // The switch raises the driver limit as the desktop one does.
    let limit = menu.driver_limit();
    assert!(!setup::settings(&menu).game.extended_starting_grid);
    setup::apply_setting(&mut menu, grid, 1);
    assert!(setup::settings(&menu).game.extended_starting_grid);
    assert!(menu.driver_limit() > limit);
    // Touch has no roster focus: Match gives everyone the car of the
    // driver whose picker is open.
    assert!(menu.roster_car_to_match().is_none());
    menu.modals.car_dropdown = true;
    menu.modals.car_driver = human;
    let actions = touch_actions(&mut menu);
    assert!(actions.iter().any(|a| matches!(a, Action::MatchRosterCars)));
    assert!(actions.iter().any(|a| matches!(a, Action::MatchRosterPack)));
    menu.drivers[ai].car_index += 1;
    menu.match_roster_cars(false);
    assert_eq!(menu.drivers[ai].car, menu.drivers[human].car);
    assert_eq!(menu.drivers[ai].car_index, menu.drivers[human].car_index);
    menu.modals.car_dropdown = false;
    // A race-wide override locks every driver's rating.
    menu.preferences
        .as_mut()
        .unwrap()
        .preferences
        .game
        .ai_consistency_override = Some(4);
    let actions = touch_actions(&mut menu);
    assert!(
        !actions
            .iter()
            .any(|a| matches!(a, Action::DriverConsistency(..)))
    );
}

/// Draws the current touch screen into a bare world and lists its actions.
fn touch_actions(menu: &mut Menu) -> Vec<Action> {
    touch_screen(menu, &crate::preview::State::default()).0
}

/// Draws the current touch screen with a track preview and lists its
/// actions and texts.
fn touch_screen(menu: &mut Menu, preview: &crate::preview::State) -> (Vec<Action>, Vec<String>) {
    let mut world = World::new();
    let root = world.spawn(Node::default()).id();
    let window = Window::default();
    let mut queue = bevy::ecs::world::CommandQueue::default();
    {
        let mut commands = Commands::new(&mut queue, &world);
        touch::draw(&mut commands, root, menu, preview, &window, 1.);
    }
    queue.apply(&mut world);
    let actions = world.query::<&Action>().iter(&world).copied().collect();
    let texts = world
        .query::<&Text>()
        .iter(&world)
        .map(|text| text.0.clone())
        .collect();
    (actions, texts)
}

#[test]
fn android_profile_paint_sliders_follow_one_finger_and_stop_for_a_second() {
    use bevy::input::touch::{TouchInput, TouchPhase, Touches, touch_screen_input_system};
    use bevy::ui::RelativeCursorPosition;
    let (_fixture, mut menu) = menu();
    profile_editor::open(&mut menu, Some(0));
    let actions = touch_actions(&mut menu);
    assert!(actions.iter().any(|a| matches!(
        a,
        Action::EditProfile(profile_editor::EditAction::Color(1, 0, 1))
    )));
    let mut app = App::new();
    app.insert_resource(menu)
        .init_resource::<ButtonInput<MouseButton>>()
        .init_resource::<Touches>()
        .add_message::<TouchInput>()
        .add_systems(PreUpdate, touch_screen_input_system)
        .add_systems(Update, profile_editor::sliders);
    let window = app
        .world_mut()
        .spawn(Window {
            focused: true,
            ..default()
        })
        .id();
    let slider = |app: &mut App, x: f32, pressed: bool| {
        app.world_mut()
            .spawn((
                profile_editor::ColorSlider(1, 0),
                RelativeCursorPosition {
                    normalized: Some(Vec2::new(x, 0.)),
                    cursor_over: pressed,
                },
                if pressed {
                    Interaction::Pressed
                } else {
                    Interaction::None
                },
            ))
            .id()
    };
    let touch = |app: &mut App, id, phase| {
        app.world_mut().write_message(TouchInput {
            phase,
            position: Vec2::ZERO,
            window,
            id,
            force: None,
        });
        app.update();
    };
    let red = |app: &App| {
        app.world()
            .resource::<Menu>()
            .modals
            .profile_editor
            .as_ref()
            .unwrap()
            .draft
            .secondary_color[0]
    };
    let held = slider(&mut app, 0.5, true);
    touch(&mut app, 1, TouchPhase::Started);
    assert_eq!(red(&app), 255);
    // Redrawing replaces the slider; the drag follows the new one.
    app.world_mut().despawn(held);
    let held = slider(&mut app, -0.5, false);
    touch(&mut app, 1, TouchPhase::Moved);
    assert_eq!(red(&app), 0);
    // A second finger ends the drag.
    app.world_mut().despawn(held);
    slider(&mut app, 0., false);
    touch(&mut app, 2, TouchPhase::Started);
    assert_eq!(red(&app), 0);
    touch(&mut app, 2, TouchPhase::Ended);
    touch(&mut app, 1, TouchPhase::Moved);
    assert_eq!(red(&app), 0);
}

#[test]
fn android_car_picker_names_packs_marks_cars_and_previews_the_pack() {
    let (_fixture, mut menu) = menu();
    menu.screen = setup::Screen::Race;
    let human = (0..menu.drivers.len())
        .find(|&i| menu.drivers[i].controller == "human")
        .unwrap();
    menu.modals.car_dropdown = true;
    menu.modals.car_driver = human;
    menu.modals.car_tier = true;
    menu.modals.car_stats = true;
    let car = menu.car.unwrap();
    menu.catalog.cars[car].hd = true;
    menu.catalog.cars[car].error = Some("Broken".into());
    let name = menu.catalog.cars[car].name.clone();
    let (_, texts) = touch_screen(&mut menu, &crate::preview::State::default());
    assert!(texts.iter().any(|t| *t == format!("{name} [HD] *")));
    // A car that cannot race has no stats to show.
    assert!(texts.iter().any(|t| t == "Stats unavailable"));
    let pack = menu.car_file_label(car);
    assert!(texts.iter().any(|t| t == "Car pack"));
    assert!(texts.contains(&pack));

    // The pack list names packs by file, as the desktop picker does, and
    // shows the cars of the pack it is on.
    dispatch(&mut menu, Action::ChooseCarPack);
    assert!(!menu.modals.car_tier);
    let (actions, texts) = touch_screen(&mut menu, &crate::preview::State::default());
    assert!(texts.contains(&pack));
    assert!(texts.iter().any(|t| t == "Cars in this pack"));
    assert!(texts.iter().any(|t| *t == format!("{name} [HD] *")));
    assert!(actions.iter().any(|a| matches!(a, Action::CarFile(_))));
}

#[test]
fn android_home_shows_the_build_and_replays_list_their_files_and_sizes() {
    let (fixture, mut menu) = menu();
    let (_, texts) = touch_screen(&mut menu, &crate::preview::State::default());
    assert!(
        texts
            .iter()
            .any(|t| *t == format!("Build {}", crate::BUILD_VERSION))
    );
    let replay = fixture.0.join("Practice run.rrr");
    std::fs::write(&replay, vec![0; 1_048_576]).unwrap();
    menu.modals.replay_files = Some(vec![replay]);
    let (actions, texts) = touch_screen(&mut menu, &crate::preview::State::default());
    assert!(texts.iter().any(|t| t == "Practice run"));
    assert!(texts.iter().any(|t| t == "Practice run.rrr  ·  1.00 MiB"));
    assert!(actions.iter().any(|a| matches!(a, Action::Replay(0))));
}

#[test]
fn android_track_info_follows_the_desktop_loading_record_and_recalibrate_states() {
    let (_fixture, mut menu) = menu();
    menu.screen = setup::Screen::Race;
    let mut preview = crate::preview::State::default();
    preview.show("missing.trk".into(), "Test track".into(), None, false);
    let (actions, texts) = touch_screen(&mut menu, &preview);
    assert!(texts.iter().any(|t| t == "Loading preview..."));
    assert!(texts.iter().any(|t| t == "Author unknown"));
    // Without lap history choosing the baseline there is nothing to recalibrate.
    assert!(!texts.iter().any(|t| t == "Recalibrate AI"));
    assert!(!actions.iter().any(|a| matches!(a, Action::ResetRecords)));
    assert!(actions.iter().any(|a| matches!(a, Action::ClosePreview)));

    let info = preview.info.as_mut().unwrap();
    info.status.clear();
    info.image = Some(Handle::default());
    info.records = crate::preview::test_records(true, Some(6_543));
    info.records.slots[0].as_mut().unwrap().date = Some("2026-12-01".into());
    info.baseline.adaptive = true;
    info.baseline.value = "1.02".into();
    let (actions, texts) = touch_screen(&mut menu, &preview);
    assert!(texts.iter().any(|t| t == "Track factor 1.02"));
    assert!(texts.iter().any(|t| t == "2026-12-01 / Car unknown"));
    assert!(texts.iter().any(|t| t == "Recalibrate AI"));
    assert!(actions.iter().any(|a| matches!(a, Action::RecalibrateAi)));

    // While records reset nothing else can start and the screen stays open.
    let info = preview.info.as_mut().unwrap();
    info.resetting = true;
    let (actions, _) = touch_screen(&mut menu, &preview);
    assert!(!actions.iter().any(|a| matches!(a, Action::RecalibrateAi)));
    assert!(!actions.iter().any(|a| matches!(a, Action::ResetRecords)));
    assert!(!actions.iter().any(|a| matches!(a, Action::ClosePreview)));

    // Reverse laps keep their own records, which a track file cannot hold.
    let info = preview.info.as_mut().unwrap();
    info.resetting = false;
    info.reverse = true;
    info.records = crate::preview::test_records(false, None);
    let loading = info.record_notice == "Loading records...";
    let (_, texts) = touch_screen(&mut menu, &preview);
    assert!(texts.iter().any(|t| t == "Track record · reverse laps"));
    assert!(texts.iter().any(|t| t == "Track records unavailable"));
    assert_eq!(texts.iter().any(|t| t == "No record yet"), !loading);
    preview.info.as_mut().unwrap().record_notice.clear();
    let (_, texts) = touch_screen(&mut menu, &preview);
    assert!(texts.iter().any(|t| t == "No record yet"));
}

/// Runs an action through the menu's shared dispatch.
fn dispatch(menu: &mut Menu, action: Action) {
    let mut world = World::new();
    world.init_resource::<bevy::ecs::message::Messages<AppExit>>();
    let mut state = bevy::ecs::system::SystemState::<MessageWriter<AppExit>>::new(&mut world);
    let mut exit = state.get_mut(&mut world).unwrap();
    act(action, menu, &mut Window::default(), &mut exit);
}

#[test]
fn android_track_and_folder_searches_and_random_count_type_in_the_text_dialog() {
    let (_fixture, mut menu) = menu();
    menu.screen = setup::Screen::Race;
    menu.setup_component = setup::ComponentFocus::Track;
    // The fixture holds one track; copies give the search and the random
    // count a choice.
    let template = menu.catalog.tracks[0].clone();
    for name in ["Alpine Pass", "Harbour Loop"] {
        let mut track = template.clone();
        track.name = name.into();
        track.group = "Extra".into();
        menu.catalog.tracks.push(track);
    }
    menu.groups.push("Extra".into());
    menu.track_list.folders.clear();
    let harbour = menu.catalog.tracks.len() - 1;
    let actions = touch_actions(&mut menu);
    assert!(actions.iter().any(|a| matches!(a, Action::SearchTracks)));
    assert!(touch::text_request(&menu).is_none());

    // Track search: the dialog opens on the current search and its text
    // filters the grid.
    let all = menu.tracks().len();
    assert!(all > 2);
    let name = "Harbour Loop";
    dispatch(&mut menu, Action::SearchTracks);
    let (target, _, value, _, numeric) = touch::text_request(&menu).unwrap();
    assert_eq!(target, touch::TextTarget::TrackSearch);
    assert!(value.is_empty() && !numeric);
    touch::finish_text(&mut menu, target, Some(format!(" {name} ")));
    assert!(touch::text_request(&menu).is_none());
    assert_eq!(menu.track_list.query, name);
    assert_eq!(menu.tracks(), [harbour]);
    // Cancelling keeps the search; Clear search empties it without
    // reopening the dialog.
    dispatch(&mut menu, Action::SearchTracks);
    touch::finish_text(&mut menu, touch::TextTarget::TrackSearch, None);
    assert_eq!(menu.track_list.query, name);
    let actions = touch_actions(&mut menu);
    assert!(
        actions
            .iter()
            .any(|a| matches!(a, Action::ClearTrackSearch))
    );
    dispatch(&mut menu, Action::ClearTrackSearch);
    assert!(menu.track_list.query.is_empty());
    assert_eq!(menu.tracks().len(), all);
    assert!(touch::text_request(&menu).is_none());

    // Folder search narrows the folder list, which combines folders.
    dispatch(&mut menu, Action::OpenFolders);
    assert!(menu.modals.folder_dropdown);
    let rows = track_grid::folder_rows(&menu);
    let extra = (1..rows)
        .find(|&row| track_grid::folder_name(&menu, row) == "Extra")
        .unwrap();
    assert_eq!(track_grid::folder_track_count(&menu, extra), 2);
    let actions = touch_actions(&mut menu);
    assert!(actions.iter().any(|a| matches!(a, Action::SearchFolders)));
    assert!(
        actions
            .iter()
            .any(|a| matches!(a, Action::AddFolder(row) if *row == extra))
    );
    dispatch(&mut menu, Action::SearchFolders);
    let (target, _, _, _, _) = touch::text_request(&menu).unwrap();
    assert_eq!(target, touch::TextTarget::FolderSearch);
    touch::finish_text(&mut menu, target, Some("EXTRA".into()));
    assert_eq!(track_grid::folder_matches(&menu), [extra]);
    dispatch(&mut menu, Action::SearchFolders);
    touch::finish_text(&mut menu, target, Some("no such folder".into()));
    assert!(track_grid::folder_matches(&menu).is_empty());
    dispatch(&mut menu, Action::ClearFolderSearch);
    assert_eq!(track_grid::folder_matches(&menu).len(), rows);
    // Also show combines folders, as Shift-click does on desktop.
    dispatch(&mut menu, Action::SelectFolder(1));
    dispatch(&mut menu, Action::OpenFolders);
    dispatch(&mut menu, Action::AddFolder(extra));
    assert_eq!(menu.track_list.folders.len(), 2);
    dispatch(&mut menu, Action::SelectFolder(0));
    assert!(menu.track_list.folders.is_empty());
    assert!(!menu.modals.folder_dropdown);

    // The random count types digits.
    assert!(menu.multi_track());
    dispatch(&mut menu, Action::OpenRandomTracks);
    let actions = touch_actions(&mut menu);
    assert!(
        actions
            .iter()
            .any(|a| matches!(a, Action::RandomTracks(track_picker::Edit::TypeCount)))
    );
    dispatch(
        &mut menu,
        Action::RandomTracks(track_picker::Edit::TypeCount),
    );
    let (target, _, value, _, numeric) = touch::text_request(&menu).unwrap();
    assert_eq!(target, touch::TextTarget::RandomCount);
    assert_eq!(value, "1");
    assert!(numeric);
    touch::finish_text(&mut menu, target, Some("2".into()));
    assert!(touch::text_request(&menu).is_none());
    assert_eq!(track_picker::touch::touch_text(&menu), None);
    let summary = track_picker::summary(&menu);
    assert!(summary.available >= 2);
    assert!(summary.can_choose);
    dispatch(&mut menu, Action::RandomTracks(track_picker::Edit::Choose));
    assert!(!menu.modals.random_tracks.open);
    assert_eq!(menu.selected_tracks.len(), 2);
}

#[test]
fn android_menu_launch_inherits_private_offline_policy_and_one_touch_driver() {
    let (fixture, mut menu) = menu();
    let humans: Vec<_> = menu
        .drivers
        .iter()
        .enumerate()
        .filter(|(_, driver)| driver.controller == "human")
        .map(|(i, _)| i)
        .collect();
    menu.toggle_driver(humans[0]);
    if humans.len() > 1 {
        menu.toggle_driver(humans[1]);
        assert!(!menu.roster.contains(&humans[1]));
        assert!(!menu.available_profiles().contains(&humans[1]));
    }
    let ai = menu
        .drivers
        .iter()
        .position(|driver| driver.controller == "ai")
        .unwrap();
    menu.toggle_driver(ai);
    menu.toggle_track(0);
    assert_eq!(menu.launch_args, vec![OsString::from("--no-menu")]);
    menu.start().unwrap();
    assert!(menu.pending_season.is_none());
    let args = menu.pending.take().unwrap();
    assert!(args.android_app && !args.is_android_spike() && !args.opens_menu());
    assert_eq!(args.data_dir.as_ref(), Some(&fixture.0));
    assert!(!args.preferences.game.rewind);
    assert!(args.preferences.replay.auto_save);
    crate::run_session_with(args, |mut sim, _| {
        assert!(sim.is_android_app() && !sim.is_android_spike());
        assert_eq!(
            sim.log.settings.recording,
            crate::simulation::Recording::Rrr
        );
        assert_eq!(
            sim.log.settings.lap_database_path,
            Some(fixture.0.join(reverserally_game::lap_database::FILE_NAME))
        );
        assert_eq!(sim.current.count, 2);
        sim.advance(10, [[0; 4]; crate::bridge::MAX_PLAYERS])?;
        let before = sim.bridge.checkpoint()?;
        let saved = sim.save_replay(&fixture.0.join("saved.rrr"))?;
        saved.recv()??;
        assert_eq!(sim.bridge.checkpoint()?, before);
        assert!(fixture.0.join("saved.rrr").is_file());
        assert!(sim.save_checkpoint(&fixture.0.join("denied.json")).is_err());
        assert!(!fixture.0.join("denied.rrr").exists());
        assert!(!fixture.0.join("denied.json").exists());
        sim.finish("test", None)?;
        Ok(())
    })
    .unwrap();
}

#[test]
fn android_menu_setup_reopens_with_saved_race_preferences_and_profile_identity() {
    let (fixture, mut menu) = menu();
    let profile = menu.drivers[0].clone();
    menu.save_race_edit(RaceEdit::Length(RaceDistance::Laps, 7));
    menu.wait_for_save();
    let args = crate::android::app_configuration(fixture.0.clone()).unwrap();
    let reopened = launch::prepare_menu(&args).unwrap();
    assert_eq!(reopened.laps, 7);
    assert_eq!(reopened.drivers[0].id, profile.id);
    assert_eq!(
        reopened.drivers[0].statistics.epoch,
        profile.statistics.epoch
    );
    assert_eq!(
        reopened.preferences.as_ref().unwrap().settings_file,
        args.settings_file
    );
}

#[test]
fn android_completed_race_uses_touch_results_and_rematch_without_auto_repeat() {
    use crate::{
        android::touch,
        race_ui::{Action as RaceAction, Flow, Phase},
        simulation::Simulation,
    };
    let (fixture, mut menu) = menu();
    menu.toggle_track(0);
    let ai = menu
        .drivers
        .iter()
        .position(|driver| driver.controller == "ai")
        .unwrap();
    let profile_path = menu
        .driver_settings
        .join(format!("{}.json", menu.drivers[ai].id));
    menu.toggle_driver(ai);
    let human = menu
        .drivers
        .iter()
        .position(|driver| driver.controller == "human")
        .unwrap();
    menu.toggle_driver(human);
    menu.start().unwrap();
    let args = menu.pending.take().unwrap();
    let mut simulation = None;
    crate::run_session_with(args.clone(), |sim, _| {
        simulation = Some(sim);
        Ok(())
    })
    .unwrap();
    let mut sim = simulation.unwrap();
    let initial = reverserally_game::physics::persistence::capture(sim.bridge.world().unwrap());
    sim.wait_for_race_confirmation = true;
    while !sim.race.as_ref().unwrap().complete() {
        assert!(sim.bridge.tick < 30000, "Android test race did not finish");
        sim.advance(25, [[0; 4]; crate::bridge::MAX_PLAYERS])
            .unwrap();
    }
    let shell = session_tests::Fixture::new();
    let mut world = session_tests::control_input_world(&shell, true, false, false, false, 0.);
    crate::render::stop(&mut world).unwrap();
    crate::render::start(&mut world, sim, &args).unwrap();
    assert_eq!(
        world.resource::<crate::render::ViewState>().follow_player,
        1
    );
    world.resource_mut::<Flow>().phase = Phase::Racing;
    world.init_resource::<touch::Controls>();
    let controls = world.register_system(touch::menu_controls);
    world.run_system(controls).unwrap();
    let button = world
        .query_filtered::<Entity, With<touch::MenuButton>>()
        .single(&world)
        .unwrap();
    *world.get_mut::<Interaction>(button).unwrap() = Interaction::Pressed;
    world.run_system(controls).unwrap();
    assert_eq!(
        world.resource::<Flow>().action,
        Some(RaceAction::RaceResults)
    );
    crate::render::check_drive_after(&mut world, Duration::from_millis(10));
    assert_eq!(world.resource::<Flow>().phase, Phase::Results);
    // The touch results carry the desktop classification's details.
    world.init_resource::<UiScale>();
    let paint = world.register_system(crate::race_ui::paint);
    world.run_system(paint).unwrap();
    let texts: Vec<String> = world
        .query::<&Text>()
        .iter(&world)
        .map(|text| text.0.clone())
        .collect();
    assert!(texts.iter().any(|t| t == "Official standings"), "{texts:?}");
    assert!(
        texts.iter().any(|t| t.starts_with("Best lap ")),
        "{texts:?}"
    );
    assert!(texts.iter().any(|t| t.ends_with(" pts")), "{texts:?}");
    let complete = world
        .non_send_mut::<Simulation>()
        .bridge
        .checkpoint()
        .unwrap();
    crate::android::update_race_flow(&mut world);
    crate::render::check_drive_after(&mut world, Duration::from_secs(5));
    assert_eq!(world.resource::<Flow>().phase, Phase::Results);
    assert_eq!(
        world
            .non_send_mut::<Simulation>()
            .bridge
            .checkpoint()
            .unwrap(),
        complete
    );
    let awarded = profiles::read_one(&profile_path).unwrap();
    assert_eq!(awarded.statistics.races(), 1);
    world.resource_mut::<Flow>().action = Some(RaceAction::Restart);
    crate::render::check_drive_after(&mut world, Duration::from_millis(10));
    assert_eq!(world.resource::<Flow>().phase, Phase::Briefing);
    assert!(world.resource::<Flow>().android_app);
    assert!(world.non_send::<Simulation>().is_android_app());
    assert_eq!(
        world.non_send::<Simulation>().log.settings.recording,
        crate::simulation::Recording::Rrr
    );
    assert!(
        reverserally_game::physics::persistence::capture(
            world.non_send::<Simulation>().bridge.world().unwrap()
        ) == initial
    );
    crate::android::update_race_flow(&mut world);
    crate::render::check_drive_after(&mut world, Duration::from_secs(5));
    assert_eq!(world.resource::<Flow>().phase, Phase::Briefing);
    assert_eq!(world.non_send::<Simulation>().bridge.tick, 0);
    world.insert_resource(crate::options::Editor::new(&args).unwrap());
    // Exercise the admitted pause-menu Settings route, not just an isolated
    // editor: applying saved display preferences must leave the whole world frozen.
    world.resource_mut::<Flow>().action = Some(RaceAction::Start);
    crate::render::check_drive_after(&mut world, Duration::from_millis(10));
    assert!(world.resource_mut::<Flow>().pause());
    let paused = world
        .non_send_mut::<Simulation>()
        .bridge
        .checkpoint()
        .unwrap();
    world.resource_mut::<Flow>().action = Some(RaceAction::Options);
    crate::render::check_drive_after(&mut world, Duration::from_millis(10));
    assert!(world.resource::<crate::options::Editor>().open);
    {
        let mut editor = world.resource_mut::<crate::options::Editor>();
        editor
            .set_value("/effects/hud", serde_json::json!(false))
            .unwrap();
        editor.save();
        editor.wait_for_save();
    }
    crate::options::check_sync(&mut world);
    assert!(world.resource::<crate::render::ViewState>().hud_hidden);
    crate::render::check_drive_after(&mut world, Duration::from_secs(5));
    assert_eq!(
        world
            .non_send_mut::<Simulation>()
            .bridge
            .checkpoint()
            .unwrap(),
        paused
    );
    assert_eq!(world.resource::<Flow>().phase, Phase::Paused);
    world.resource_mut::<crate::options::Editor>().close();
    let viewer = world
        .non_send_mut::<Simulation>()
        .prepare_race_replay()
        .unwrap()
        .recv()
        .unwrap()
        .unwrap();
    world
        .non_send_mut::<Simulation>()
        .install_race_replay(viewer)
        .unwrap();
    assert!(world.non_send::<Simulation>().is_android_app());
    let followed = world.resource::<crate::render::ViewState>().follow_player;
    world.resource_mut::<crate::replay_ui::Controls>().action =
        Some(crate::replay_ui::Action::NextDriver);
    crate::render::check_drive_after(&mut world, Duration::from_millis(10));
    assert_eq!(
        world.resource::<crate::render::ViewState>().follow_player,
        (followed + 1) % world.non_send::<Simulation>().current.count
    );
    world.non_send_mut::<Simulation>().return_to_race().unwrap();
    assert_eq!(
        world
            .non_send_mut::<Simulation>()
            .bridge
            .checkpoint()
            .unwrap(),
        paused
    );
    crate::render::stop(&mut world).unwrap();
    let reopened =
        launch::prepare_menu(&crate::android::app_configuration(fixture.0.clone()).unwrap())
            .unwrap();
    assert!(
        !reopened
            .preferences
            .as_ref()
            .unwrap()
            .preferences
            .effects
            .hud
    );
    assert_eq!(
        reopened
            .drivers
            .iter()
            .find(|driver| driver.id == awarded.id)
            .unwrap()
            .statistics,
        awarded.statistics
    );
}

#[test]
fn android_single_race_walks_tracks_then_drivers_to_start() {
    let (_fixture, mut menu) = menu();
    dispatch(&mut menu, Action::Navigate(setup::Screen::Race));
    assert_eq!(menu.screen, setup::Screen::Race);
    assert_eq!(menu.setup_component, setup::ComponentFocus::Track);
    let (actions, texts) = touch_screen(&mut menu, &crate::preview::State::default());
    assert!(texts.iter().any(|t| t == "Choose a track"));
    assert!(texts.iter().any(|t| t == "Next: drivers"));
    // Starting waits for the drivers step; the other sections wait behind it.
    assert!(!actions.iter().any(|a| matches!(a, Action::Start)));
    assert!(!texts.iter().any(|t| t == "Weather"));
    menu.toggle_track(0);
    menu.setup_component = setup::ComponentFocus::Drivers;
    let human = (0..menu.drivers.len())
        .find(|&i| menu.drivers[i].controller == "human")
        .unwrap();
    menu.toggle_driver(human);
    let (actions, texts) = touch_screen(&mut menu, &crate::preview::State::default());
    assert!(texts.iter().any(|t| t == "Choose drivers"));
    assert!(texts.iter().any(|t| t == "Options"));
    assert!(texts.iter().any(|t| t == "Start race"));
    assert_eq!(
        actions.iter().any(|a| matches!(a, Action::Start)),
        menu.can_start()
    );
    assert!(menu.can_start());
    menu.setup_component = setup::ComponentFocus::Format;
    let (actions, texts) = touch_screen(&mut menu, &crate::preview::State::default());
    assert!(texts.iter().any(|t| t == "Race options"));
    for tab in ["Format", "AI", "Race", "Rules", "Weather"] {
        assert!(texts.iter().any(|t| t == tab), "{tab}");
    }
    assert!(actions.iter().any(|a| matches!(a, Action::Start)));
    // Back walks the steps in reverse before leaving setup.
    dispatch(&mut menu, Action::Back);
    assert_eq!(menu.setup_component, setup::ComponentFocus::Drivers);
    dispatch(&mut menu, Action::Back);
    assert_eq!(menu.setup_component, setup::ComponentFocus::Track);
    dispatch(&mut menu, Action::Back);
    assert_eq!(menu.screen, setup::Screen::Home);
}
