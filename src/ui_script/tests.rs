use super::{
    runner::{Phase, Runner, step},
    script::{Script, Step},
    state::{Reads, read_state},
    *,
};
use crate::input::ShortcutInput;
use bevy::ecs::schedule::Schedule;
use bevy::input::keyboard::{Key, KeyboardInput};
use reverserally_core::test_fixture::Fixture;
use serde_json::{Value, json};
use std::path::Path;
use std::time::{Duration, Instant};

/// The bundled smoke script without its screenshots, which these worlds do
/// not render, split after Start into its menu and race halves.
fn smoke() -> (Value, Value) {
    let document: Value =
        serde_json::from_str(include_str!("../../resources/ui-scripts/smoke.json")).unwrap();
    let steps: Vec<Value> = document["steps"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|step| step.get("screenshot").is_none())
        .cloned()
        .collect();
    let start = steps
        .iter()
        .position(|step| step["name"] == "Start")
        .unwrap();
    let half = |steps: &[Value]| json!({"timeout": document["timeout"], "steps": steps});
    (half(&steps[..=start]), half(&steps[start + 1..]))
}

fn runner(report: &Path, script: Value) -> Runner {
    runner_with_settings(report, None, script)
}

fn runner_with_settings(report: &Path, settings: Option<&Path>, script: Value) -> Runner {
    std::fs::create_dir(report).unwrap();
    let parsed = Script::parse(&script.to_string()).unwrap();
    Runner::new(
        report.join("script.json"),
        report.to_owned(),
        settings.map(Path::to_owned),
        parsed,
    )
}

/// Bevy's keyboard pipeline with the script's frame step before it.
fn keyboard_world(report: &Path, script: Value, focused: bool) -> (World, Schedule) {
    let mut world = World::new();
    world.init_resource::<ButtonInput<KeyCode>>();
    world.init_resource::<ButtonInput<Key>>();
    world.init_resource::<Messages<KeyboardInput>>();
    world.init_resource::<Messages<KeyboardFocusLost>>();
    world.init_resource::<Messages<AppExit>>();
    world.init_resource::<Outcome>();
    world.spawn(Window {
        focused,
        ..default()
    });
    world.insert_resource(runner(report, script));
    let mut schedule = Schedule::default();
    schedule.add_systems(
        (
            step,
            keep_keys,
            bevy::input::keyboard::keyboard_input_system,
            |mut messages: ResMut<Messages<KeyboardInput>>| messages.update(),
        )
            .chain(),
    );
    (world, schedule)
}

#[test]
fn scripts_parse_each_step_and_reject_mistakes_before_the_window_opens() {
    let script = Script::parse(
        &json!({"timeout": 5, "steps": [
            {"wait": {"screen": "home"}, "timeout": 90, "name": "menu ready"},
            {"tap": "Enter"},
            {"press": ["ShiftLeft", "ArrowUp"]},
            {"release": "ArrowUp"},
            {"release": "ShiftLeft"},
            {"wait": {"grid_distance": {"at_least": 2}}},
            {"check": {"drivers": [{"human": true, "car": "Reaper"}], "tracks": ["Aragon"]}},
            {"check": {"notice": null}},
            {"screenshot": "home-1"},
            {"tap": "Escape", "when": {"notice": "Asset warnings"}}
        ]})
        .to_string(),
    )
    .unwrap();
    let described: Vec<_> = script.steps.iter().map(Step::describe).collect();
    assert_eq!(described[0], "wait screen=\"home\" (timeout 90 s)");
    assert_eq!(described[2], "press ShiftLeft+ArrowUp");
    assert_eq!(
        described[5],
        "wait grid_distance={\"at_least\":2.0} (timeout 5 s)"
    );
    assert_eq!(described[7], "check notice=null");
    assert_eq!(script.steps[0].name.as_deref(), Some("menu ready"));
    assert_eq!(described[9], "tap Escape when notice=\"Asset warnings\"");

    for (steps, error) in [
        (json!([]), "The steps list is empty"),
        (json!([{"tap": "Return"}]), "Unknown key \"Return\""),
        (json!([{"tap": []}]), "Expected at least one key"),
        (
            json!([{"wait": {"screen": "garage"}}]),
            "Unknown screen \"garage\"",
        ),
        (json!([{"wait": {}}]), "Name at least one value"),
        (json!([{"wait": {"speed": 3}}]), "unknown field `speed`"),
        (
            json!([{"wait": {"grid_distance": {}}}]),
            "needs at_least or at_most",
        ),
        (
            json!([{"wait": {"paused": true}, "timeout": 0}]),
            "between 0 and 3600",
        ),
        (
            json!([{"tap": "Enter", "timeout": 3}]),
            "Unknown field \"timeout\" for tap",
        ),
        (
            json!([{"tap": "Enter", "press": "Space"}]),
            "Name exactly one of",
        ),
        (json!([{"release": "Enter"}]), "Enter is not held"),
        (
            json!([{"press": "Enter"}, {"press": "Enter"}]),
            "Enter is already held",
        ),
        (
            json!([{"press": "Enter"}, {"tap": "Enter"}]),
            "release it before tapping",
        ),
        (json!([{"screenshot": "../x"}]), "Screenshot names use"),
        (json!([{"screenshot": "a"}, {"screenshot": "a"}]), "repeats"),
        (
            json!([{"press": "Enter", "when": {"paused": true}}]),
            "Unknown field \"when\" for press",
        ),
    ] {
        let message = format!(
            "{:#}",
            Script::parse(&json!({"steps": steps}).to_string()).unwrap_err()
        );
        assert!(message.contains(error), "{steps}: {message}");
    }
    assert!(Script::parse(r#"{"steps": [{"tap": "Enter"}], "retries": 1}"#).is_err());
    let repeated = Script::parse(
        &json!({"steps": [
            {"tap": "ArrowDown", "until": {"car_picker": {"pack": "Aeon Battle"}}, "max_taps": 200},
            {"tap": "ArrowDown", "until": {"car_picker": null}}
        ]})
        .to_string(),
    )
    .unwrap();
    assert_eq!(
        repeated.steps[0].describe(),
        "tap ArrowDown until car_picker={\"pack\":\"Aeon Battle\"} (at most 200)"
    );
    assert_eq!(
        repeated.steps[1].describe(),
        "tap ArrowDown until car_picker=null (at most 50)"
    );
    for (step, error) in [
        (
            json!({"tap": "Enter", "max_taps": 3}),
            "max_taps needs until",
        ),
        (
            json!({"tap": "Enter", "until": {"paused": true}, "max_taps": 0}),
            "max_taps is between 1 and 1000",
        ),
        (
            json!({"wait": {"car_picker": {"seat": 1}}}),
            "unknown field `seat`",
        ),
        (
            json!({"tap": "Enter", "fail_when": {"lobby": null}}),
            "fail_when needs until",
        ),
        (
            json!({"wait": {"paused": true}, "fail_when": []}),
            "fail_when needs a condition",
        ),
        (
            json!({"wait": {"paused": true}, "fail_when": [{"lobby": {"seat": 1}}]}),
            "unknown field `seat`",
        ),
        (
            json!({"check": {"paused": true}, "fail_when": {"lobby": null}}),
            "Unknown field \"fail_when\" for check",
        ),
    ] {
        let message = format!(
            "{:#}",
            Script::parse(&json!({"steps": [step]}).to_string()).unwrap_err()
        );
        assert!(message.contains(error), "{step}: {message}");
    }
}

/// Every bundled script parses, so a format change cannot strand one.
#[test]
fn every_bundled_script_parses() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("resources/ui-scripts");
    let mut count = 0;
    for entry in std::fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_some_and(|e| e == "json") {
            let text = std::fs::read_to_string(&path).unwrap();
            Script::parse(&text).unwrap_or_else(|error| panic!("{}: {error:#}", path.display()));
            count += 1;
        }
    }
    assert!(count >= 5);
}

#[test]
fn script_keys_enter_as_keyboard_events_with_short_taps_holds_and_chords() {
    let fixture = Fixture::new();
    let (mut world, mut schedule) = keyboard_world(
        &fixture.0.join("report"),
        json!({"steps": [
            {"tap": "KeyW"},
            {"press": "ArrowDown"},
            {"wait": {"screen": "quit_prompt"}},
            {"release": "ArrowDown"},
            {"press": "ShiftLeft"},
            {"tap": "ArrowUp"},
            {"tap": "KeyA"},
            {"release": "ShiftLeft"},
            {"wait": {"screen": "home"}, "timeout": 60}
        ]}),
        false,
    );
    let bindings = reverserally_game::keybinds::Keybinds::default();
    let keys = |world: &World| world.resource::<ButtonInput<KeyCode>>().clone();
    let logical = |world: &World| world.resource::<ButtonInput<Key>>().clone();

    // A tap presses and releases within one frame, shorter than any frame, as
    // a quick real key press can. Driving keeps it until the next tick.
    schedule.run(&mut world);
    assert!(world.query::<&Window>().single(&world).unwrap().focused);
    let (physical, typed) = (keys(&world), logical(&world));
    assert!(physical.just_pressed(KeyCode::KeyW) && physical.just_released(KeyCode::KeyW));
    assert!(!physical.pressed(KeyCode::KeyW));
    assert!(typed.just_pressed(Key::Character("w".into())));
    let mut live = crate::input::LiveInput::default();
    live.observe(
        [0; 4],
        [u8::from(physical.just_pressed(KeyCode::KeyW)), 0, 0, 0],
    );
    assert_eq!(live.take([0; 4]), [1, 0, 0, 0]);

    // A hold stays down across frames, including through focus loss, until
    // its release.
    schedule.run(&mut world);
    assert!(keys(&world).just_pressed(KeyCode::ArrowDown));
    world.write_message(KeyboardFocusLost);
    for _ in 0..3 {
        schedule.run(&mut world);
        let physical = keys(&world);
        assert!(physical.pressed(KeyCode::ArrowDown) && !physical.just_pressed(KeyCode::ArrowDown));
        assert!(world.query::<&Window>().single(&world).unwrap().focused);
    }
    assert_eq!(world.resource::<Runner>().index, 2);
    // The wait holds now; the release follows in the same frame.
    world.init_resource::<crate::quit::Prompt>();
    world.resource_mut::<crate::quit::Prompt>().request();
    schedule.run(&mut world);
    world.remove_resource::<crate::quit::Prompt>();
    assert!(keys(&world).just_released(KeyCode::ArrowDown));
    assert_eq!(world.resource::<Runner>().index, 4);

    // Shift held while ArrowUp is tapped: the chord matches its Shift binding
    // and not the plain key's, as for a real keyboard.
    schedule.run(&mut world);
    schedule.run(&mut world);
    let physical = keys(&world);
    assert!(physical.pressed(KeyCode::ShiftLeft) && physical.just_pressed(KeyCode::ArrowUp));
    assert!(bindings.just_pressed(&physical, "move_driver_up"));
    let mut plain = bindings.clone();
    std::sync::Arc::make_mut(&mut plain.0).insert("plain".into(), vec!["ArrowUp".into()]);
    assert!(!plain.just_pressed(&physical, "plain"));
    schedule.run(&mut world);
    assert!(logical(&world).just_pressed(Key::Character("A".into())));

    schedule.run(&mut world);
    let physical = keys(&world);
    assert!(physical.just_released(KeyCode::ShiftLeft));
    assert!(physical.get_pressed().next().is_none());
    // The last step waits for the menu, which this world never shows.
    schedule.run(&mut world);
    let runner = world.resource::<Runner>();
    assert_eq!(runner.index, 8);
    assert!(matches!(runner.phase, Phase::Running));
    let report: Value =
        serde_json::from_slice(&std::fs::read(fixture.0.join("report/report.json")).unwrap())
            .unwrap();
    assert_eq!(report["status"], "running");
    assert_eq!(report["steps"].as_array().unwrap().len(), 8);
    assert_eq!(
        report["steps"][2]["action"],
        "wait screen=\"quit_prompt\" (timeout 30 s)"
    );
    assert_eq!(report["steps"][2]["state"]["screen"], "quit_prompt");
}

#[test]
fn a_failed_step_stops_the_script_and_releases_held_keys() {
    let fixture = Fixture::new();
    let (mut world, mut schedule) = keyboard_world(
        &fixture.0.join("report"),
        json!({"steps": [
            {"tap": "Escape", "when": {"notice": "Asset warnings"}},
            {"press": "ArrowUp"},
            {"check": {"screen": "home"}, "name": "menu"},
            {"tap": "Enter"}
        ]}),
        true,
    );
    schedule.run(&mut world);
    assert!(
        !world
            .resource::<ButtonInput<KeyCode>>()
            .just_pressed(KeyCode::Escape)
    );
    schedule.run(&mut world);
    assert!(
        world
            .resource::<ButtonInput<KeyCode>>()
            .just_released(KeyCode::ArrowUp)
    );
    assert!(
        !world
            .resource::<ButtonInput<KeyCode>>()
            .just_pressed(KeyCode::Enter)
    );
    let runner = world.resource::<Runner>();
    assert!(matches!(
        runner.phase,
        Phase::Finishing { passed: false, .. }
    ));
    assert_eq!(
        runner.error.as_deref(),
        Some("step 3 (check screen=\"home\" (menu)): screen is loading, expected home")
    );
    assert_eq!(runner.results.len(), 3);
    // The notice never showed, so its Escape was skipped and never sent.
    assert!(runner.results[0].passed && runner.results[0].skipped);
    assert_eq!(
        runner.results[0].detail.as_deref(),
        Some("notice is None, expected Some(\"Asset warnings\")")
    );
    assert!(!runner.results[2].passed);
}

/// The smoke script's menu half against the real menu systems and the
/// development catalog, with the window behind others the whole time: it
/// fails here when race setup changes under it, not first at release.
#[test]
fn the_smoke_script_sets_up_its_race_in_the_real_menu() {
    let fixture = Fixture::new();
    let mut app = crate::menu::script_app(&menu_args(&fixture)).unwrap();
    let (menu, _) = smoke();
    let steps = menu["steps"].as_array().unwrap().len();
    register(&mut app, runner(&fixture.0.join("report"), menu));
    let started = Instant::now();
    while world_index(&app) < steps
        || crate::menu::pending_track(app.world())
            .unwrap_or_else(|notice| panic!("{notice}"))
            .is_none()
    {
        assert!(
            started.elapsed() < Duration::from_secs(60),
            "stuck at step {}: {:?}",
            world_index(&app) + 1,
            read_state(app.world(), Reads::NONE)
        );
        assert!(
            app.world().resource::<Runner>().error.is_none(),
            "{:?}",
            app.world().resource::<Runner>().error
        );
        app.update();
        for mut window in app
            .world_mut()
            .query::<&mut Window>()
            .iter_mut(app.world_mut())
        {
            assert!(window.focused);
            window.focused = false;
        }
        std::thread::yield_now();
    }
    let track = crate::menu::pending_track(app.world()).unwrap().unwrap();
    assert_eq!(track.file_stem().unwrap(), "Aragon");
    let runner = app.world().resource::<Runner>();
    assert!(
        runner.results.iter().all(|step| step.passed),
        "{:?}",
        runner.error
    );
}

fn world_index(app: &App) -> usize {
    app.world().resource::<Runner>().index
}

/// The menu on the development catalog, with a new data folder.
fn menu_args(fixture: &Fixture) -> crate::Args {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut args = <crate::Args as clap::Parser>::parse_from(["game"]);
    args.data_dir = Some(fixture.0.join("data"));
    args.cars_dir = root.join("assets/cars");
    args.tracks_dir = root.join("assets/tracks");
    args.additional_cars_dirs.clear();
    args.additional_tracks_dirs.clear();
    args
}

/// The end-to-end host script up to hosting, without its screenshots,
/// against the real menu: it saves a profile, selects only Aragon, puts
/// the host in the Reaper and adds a guest place and four AI places, all of
/// them in the host's pack. The lobby itself needs EOS and a guest.
#[test]
fn the_multiplayer_e2e_host_script_sets_up_its_race_in_the_real_menu() {
    let fixture = Fixture::new();
    let mut app = crate::menu::script_app(&menu_args(&fixture)).unwrap();
    let document: Value = serde_json::from_str(include_str!(
        "../../resources/ui-scripts/multiplayer-e2e-host.json"
    ))
    .unwrap();
    let steps: Vec<Value> = document["steps"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|step| step.get("screenshot").is_none())
        .cloned()
        .collect();
    let host = steps
        .iter()
        .position(|step| step["name"] == "host the race")
        .unwrap();
    let script = json!({"timeout": document["timeout"], "steps": &steps[..host]});
    register(&mut app, runner(&fixture.0.join("report"), script));
    run_script(&mut app, Duration::from_secs(90));
    let runner = app.world().resource::<Runner>();
    assert_eq!(runner.results.len(), host, "{:?}", runner.error);
    assert!(
        runner.results.iter().all(|step| step.passed),
        "{:?}",
        runner.error
    );
    let state = read_state(app.world(), Reads::NONE);
    assert_eq!(state.tracks, Some(vec!["Aragon".to_owned()]));
    let drivers = state.drivers.unwrap();
    assert_eq!(drivers.len(), 6);
    assert!(drivers[0].human && drivers.iter().all(|d| d.car == "Reaper"));
}

/// The smoke script's race half against the real race flow and native
/// session, with the window behind others the whole time.
#[test]
fn the_smoke_script_starts_drives_and_pauses_a_race_behind_other_windows() {
    use crate::{race_ui::Phase as Race, simulation::Simulation};
    let fixture = Fixture::new();
    let mut world = crate::session_tests::menu_session::control_input_world(
        &fixture, true, false, false, false, 0.,
    );
    world.init_resource::<crate::options::Editor>();
    world.init_resource::<Messages<KeyboardInput>>();
    world.init_resource::<Messages<KeyboardFocusLost>>();
    world.init_resource::<Outcome>();
    for mut window in world.query::<&mut Window>().iter_mut(&mut world) {
        window.focused = false;
    }
    let (_, race) = smoke();
    let steps = race["steps"].as_array().unwrap().len();
    world.insert_resource(runner(&fixture.0.join("report"), race));
    let mut input = Schedule::default();
    input.add_systems(
        (
            step,
            keep_keys,
            bevy::input::keyboard::keyboard_input_system,
            |mut messages: ResMut<Messages<KeyboardInput>>| messages.update(),
        )
            .chain(),
    );
    let mut frames = 0;
    while world.resource::<Runner>().index < steps {
        frames += 1;
        assert!(
            frames < 2000,
            "stuck at step {}: {:?}",
            world.resource::<Runner>().index + 1,
            read_state(&world, Reads::NONE)
        );
        input.run(&mut world);
        let elapsed = if world.resource::<crate::race_ui::Flow>().phase == Race::Briefing {
            Duration::ZERO
        } else {
            Duration::from_millis(50)
        };
        crate::render::check_drive_after(&mut world, elapsed);
        // The window stays behind other windows; the game sees it focused.
        assert!(world.query::<&Window>().single(&world).unwrap().focused);
        for mut window in world.query::<&mut Window>().iter_mut(&mut world) {
            window.focused = false;
        }
    }
    input.run(&mut world);
    let runner = world.resource::<Runner>();
    assert!(runner.error.is_none(), "{:?}", runner.error);
    assert!(matches!(
        runner.phase,
        Phase::Finishing { passed: true, .. }
    ));
    let driven = runner
        .results
        .iter()
        .find(|step| step.action.starts_with("wait grid_distance"))
        .and_then(|step| step.state.grid_distance)
        .unwrap();
    assert!(driven >= 5., "{driven}");
    assert_eq!(world.resource::<crate::race_ui::Flow>().phase, Race::Paused);
    let sim = world.non_send::<Simulation>();
    assert!(sim.current.released_at[0].is_some());
    // The pause stopped the race: no held key reaches the native session.
    assert_eq!(sim.last_input[0], [0; 4]);
}

/// Run `app`'s script until it stops, failing the test after `limit`.
fn run_script(app: &mut App, limit: Duration) {
    let started = Instant::now();
    while matches!(app.world().resource::<Runner>().phase, Phase::Running) {
        assert!(
            started.elapsed() < limit,
            "stuck at step {}: {:?}",
            world_index(app) + 1,
            read_state(app.world(), Reads::NONE)
        );
        app.update();
        std::thread::yield_now();
    }
}
