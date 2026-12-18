include!("session_tests/rally_tests.rs");
include!("session_tests/track_validation_tests.rs");
use super::session::SessionLoad;
use super::*;
use crate::car_lighting::Material as LitCarMaterial;
use reverserally_game::ai_skills::BaselineMode;

// Complete-world fixture assertions deliberately opt into developer traces.
fn diagnostic_args(mut args: Args) -> Args {
    args.diagnostic_replay = true;
    args
}

use clap::{CommandFactory, FromArgMatches};

#[test]
fn human_only_grass_driving_records_replays_and_continues_without_ai_guidance() {
    use crate::simulation::Simulation;
    let fixture = Fixture::new();
    fs::write(
        fixture.0.join("roster.json"),
        serde_json::to_vec(&json!([{
            "car":"test.car", "car_index":0, "controller":"human"
        }]))
        .unwrap(),
    )
    .unwrap();
    fs::copy(
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("assets/tracks/RR/Aragon.track"),
        fixture.0.join("test.trk"),
    )
    .unwrap();
    let path = fixture.0.join("input-source.rrr");
    let mut sim = input_simulation(&fixture, false, false, &Default::default());
    let controls = [[1, 0, 0, 0]; crate::bridge::MAX_PLAYERS];
    assert!(sim.bridge.world().unwrap().gr2_ai.is_none());
    sim.advance(50, controls).unwrap();
    let expected = sim.bridge.world().unwrap().fields();
    sim.finish("interrupted", None).unwrap();
    crate::replay::verify_binary(&path, true).unwrap();
    let mut playback = Simulation::open_replay(&path, &fixture.0.join("viewer.rrr")).unwrap();
    playback.seek_replay(25).unwrap();
    playback
        .resume_replay(true, Some(&fixture.0.join("continued.rrr")))
        .unwrap();
    playback.log.settings.mode = crate::simulation::RunMode::Headless;
    playback.advance(25, controls).unwrap();
    assert_eq!(playback.bridge.world().unwrap().fields(), expected);
    playback.finish("completed", None).unwrap();
}

#[test]
fn benchmark_runs_both_grids_without_recording_or_player_records() {
    for (count, human) in [
        (1, false),
        (1, true),
        (6, false),
        (8, false),
        (24, false),
        (6, true),
        (24, true),
    ] {
        let f = Fixture::new();
        let report = f.0.join("benchmark.json");
        let mut args = Args::try_parse_from([
            "game",
            "--benchmark",
            &count.to_string(),
            "--track",
            f.0.join("test.trk").to_str().unwrap(),
            "--car",
            f.0.join("test.car").to_str().unwrap(),
            "--car-index",
            "0",
            "--palette",
            f.0.join("test.pal").to_str().unwrap(),
            "--benchmark-seconds",
            "1",
            // Measurement still waits for every start wave to be released.
            "--benchmark-warmup",
            "1",
            "--benchmark-report",
            report.to_str().unwrap(),
            "--no-scenery",
            "--sound-volume",
            "0",
        ])
        .unwrap();
        args.data_dir = Some(f.0.clone());
        args.benchmark_human = human;
        args.preferences.game.rewind = false;
        let lighting = reverserally_game::lighting::Lighting {
            start_time: reverserally_game::lighting::StartTime::NIGHT,
            cycle_minutes: 3,
        };
        args.preferences.game.lighting = lighting.into();
        args.preferences.graphics.headlights = false;
        let mut world = render_test_world();
        crate::run_session(diagnostic_args(args), Some(&mut world)).unwrap();
        world
            .resource_mut::<crate::benchmark::Run>()
            .set_test_build_processes(&[]);
        let sim = world.non_send::<crate::simulation::Simulation>();
        assert_eq!(sim.current.count, count);
        assert_eq!(sim.bridge.ai[0], !human);
        assert!(sim.bridge.ai[1..count].iter().all(|ai| *ai));
        assert_eq!(sim.lighting, lighting);
        assert!(!world.resource::<crate::graphics::Settings>().headlights);
        assert_eq!(
            sim.log
                .launch
                .metadata
                .launch_options
                .extended_starting_grid,
            count > 6
        );
        assert!(!sim.tracks_profile_statistics());
        let mut neutral_oracle = None;
        for _ in 0..400 {
            if human {
                // Physical driving/recovery keys must not feed benchmark inputs.
                let mut keys = world.resource_mut::<ButtonInput<KeyCode>>();
                keys.press(KeyCode::ArrowUp);
                keys.press(KeyCode::ArrowLeft);
                keys.press(KeyCode::Digit1);
            }
            crate::render::check_drive_after(&mut world, Duration::from_millis(80));
            if human
                && neutral_oracle.is_none()
                && world
                    .non_send::<crate::simulation::Simulation>()
                    .bridge
                    .tick
                    > 0
            {
                let checkpoint = world
                    .non_send_mut::<crate::simulation::Simulation>()
                    .bridge
                    .checkpoint()
                    .unwrap();
                neutral_oracle = Some(
                    crate::bridge::Bridge::from_session(
                        reverserally_game::session::Session::from_checkpoint(
                            checkpoint,
                            &json!({}),
                        )
                        .unwrap(),
                        json!({}),
                    )
                    .unwrap()
                    .0,
                );
            }
            if world.resource::<crate::benchmark::Run>().done {
                break;
            }
        }
        assert!(world.resource::<crate::benchmark::Run>().done);
        if let Some(mut oracle) = neutral_oracle {
            let sim = world.non_send::<crate::simulation::Simulation>();
            // A checkpoint starts a new bridge's request tick at zero while
            // retaining the authoritative world's cumulative native tick.
            let ticks = (sim.bridge.world().unwrap().tick - oracle.world().unwrap().tick) as usize;
            oracle
                .step(&vec![[[0; 4]; crate::bridge::MAX_PLAYERS]; ticks], None)
                .unwrap();
            let actual = sim.bridge.world().unwrap().fields();
            let expected = oracle.world().unwrap().fields();
            let differences: Vec<_> = actual
                .iter()
                .filter(|(key, value)| expected.get(*key) != Some(*value))
                .map(|(key, _)| key)
                .collect();
            assert!(
                differences.is_empty(),
                "Neutral benchmark differs from headless continuation: {differences:?}"
            );
        }
        let value: serde_json::Value = serde_json::from_slice(&fs::read(&report).unwrap()).unwrap();
        assert_eq!(value["status"], "completed");
        assert_eq!(value["build_activity_guard"]["conflicts"], json!([]));
        assert!(value["build_activity_guard"]["error"].is_null());
        assert_eq!(value["requested"]["cars"], count);
        assert_eq!(value["requested"]["human"], human);
        assert_eq!(value["setup"]["human"], human);
        assert!(value["timing"]["frames"].as_u64().unwrap() >= 12);
        assert!(value["simulation_ticks"].as_u64().unwrap() >= 90);
        assert!(
            world
                .non_send::<crate::simulation::Simulation>()
                .current
                .released_at[..count]
                .iter()
                .all(Option::is_some)
        );
        assert!(!f.0.join("rr.sqlite").exists());
        assert!(!f.0.join("track-records").exists());
        assert!(!f.0.join("replays").exists());
        crate::render::stop(&mut world).unwrap();
        assert!(world.get_resource::<crate::benchmark::Run>().is_none());

        // Reruns use the captured effective setup, without an original settings file.
        let configure = |flags: &[&str]| {
            let mut tokens = vec![
                OsString::from("game"),
                "--benchmark-from".into(),
                report.clone().into_os_string(),
                "--data-dir".into(),
                f.0.clone().into_os_string(),
            ];
            tokens.extend(flags.iter().map(OsString::from));
            let matches = Args::command().try_get_matches_from(tokens).unwrap();
            Args::from_arg_matches(&matches)
                .unwrap()
                .configured(&matches)
                .unwrap()
        };
        let rerun = configure(&[]);
        assert!(rerun.settings_file.is_none());
        assert_eq!(rerun.benchmark, Some(count as u8));
        assert_eq!(rerun.benchmark_human, human);
        assert_eq!(rerun.benchmark_seconds, 1);
        assert_eq!(rerun.preferences.game.lighting, lighting.into());
        assert!(!rerun.preferences.graphics.headlights);
        assert!(!rerun.preferences.game.rewind);
        assert!(rerun.benchmark_report.is_none());
        let mut restored = render_test_world();
        crate::run_session(rerun, Some(&mut restored)).unwrap();
        let sim = restored.non_send::<crate::simulation::Simulation>();
        assert_eq!(sim.lighting, lighting);
        assert_eq!(sim.log.manifest["benchmark_setup"], value["setup"]);
        assert_eq!(
            json!(sim.log.launch.metadata.initial_fingerprint),
            value["physics"]["initial_fingerprint"]
        );
        assert_eq!(sim.log.manifest["benchmark_source_report"], json!(report));
        crate::render::stop(&mut restored).unwrap();

        // Command-line overrides do not depend on the captured case; check them once.
        if (count, human) == (24, true) {
            let changed = configure(&[
                "--benchmark",
                "6",
                "--car-index",
                "0",
                "--seed",
                "19",
                "--benchmark-seconds",
                "2",
                "--benchmark-skill",
                "80",
                "--benchmark-human=false",
                "--benchmark-uncapped",
                "--shadow-mode",
                "simple",
                "--render-fps",
                "60",
                "--camera",
                "follow",
                "--view-height",
                "70",
            ]);
            assert_eq!(changed.benchmark, Some(6));
            assert_eq!(changed.seed, Some(19));
            assert_eq!(changed.benchmark_seconds, 2);
            assert_eq!(changed.benchmark_skill, 80);
            assert!(
                changed.benchmark_uncapped
                    && changed.shadow_mode == crate::graphics::ShadowMode::Simple
            );
            assert_eq!(changed.render_fps, 60);
            assert_eq!(changed.view_height, 70);
            let mut modified = render_test_world();
            crate::run_session(changed, Some(&mut modified)).unwrap();
            let sim = modified.non_send::<crate::simulation::Simulation>();
            assert_eq!(sim.current.count, 6);
            assert_eq!(
                sim.log.manifest["benchmark_setup"]["settings"]["graphics"]["shadow_mode"],
                "simple"
            );
            assert_eq!(
                sim.log.manifest["benchmark_setup"]["settings"]["graphics"]["shadow_map_size"],
                2048
            );
            serde_json::from_value::<reverserally_game::settings::GameSettings>(
                sim.log.manifest["benchmark_setup"]["settings"].clone(),
            )
            .unwrap()
            .validate()
            .unwrap();
            assert_eq!(sim.log.launch.metadata.seed, 19);
            assert_eq!(sim.log.launch.metadata.roster[0].skill, Some(80));
            crate::render::stop(&mut modified).unwrap();
        }
        assert_eq!(
            serde_json::from_slice::<serde_json::Value>(&fs::read(&report).unwrap()).unwrap(),
            value
        );
    }
}

/// How long tests wait for background workers. Generous because the full suite
/// competes for CPU and disk; polling keeps fast work fast.
const BACKGROUND_TIMEOUT: Duration = Duration::from_secs(60);

/// Polls `ready` until it holds or [`BACKGROUND_TIMEOUT`] passes, and returns
/// whether it held. Callers assert on the result with their own message.
#[must_use]
pub(crate) fn wait_until(mut ready: impl FnMut() -> bool) -> bool {
    let deadline = std::time::Instant::now() + BACKGROUND_TIMEOUT;
    loop {
        if ready() {
            return true;
        }
        if std::time::Instant::now() >= deadline {
            return false;
        }
        std::thread::sleep(Duration::from_millis(1));
    }
}

/// Exercise the actual asynchronous transition without needing a GPU/event loop.
pub(crate) fn test_transition(world: &mut World) {
    insert_hooks(world);
    transition(world);
    assert!(
        wait_until(|| {
            if world.contains_resource::<SessionLoad>() {
                crate::loading::complete_for_test(world);
                transition(world);
            }
            !world.contains_resource::<SessionLoad>()
        }),
        "Session loading did not finish"
    );
    crate::loading::clear(world);
    crate::render::reset_loading_clock(world);
}

#[test]
fn weather_and_lighting_survive_replay_seek_continuation_rewind_and_reset() {
    weather_replay_roundtrip(
        false,
        reverserally_game::lighting::StartTime::EVENING.into(),
    );
}

#[test]
fn random_weather_and_start_times_survive_replay_seek_continuation_rewind_and_reset() {
    use reverserally_game::lighting::{RandomTime, StartTimeChoice};
    weather_replay_roundtrip(true, StartTimeChoice::Random(RandomTime::Random));
    weather_replay_roundtrip(false, StartTimeChoice::Random(RandomTime::RandomDay));
}

fn weather_replay_roundtrip(
    random: bool,
    start_time: reverserally_game::lighting::StartTimeChoice,
) {
    use crate::simulation::Simulation;
    use reverserally_game::{lighting::Lighting, settings};
    let f = Fixture::new();
    let mut config = settings::defaults().unwrap();
    config.game.lighting.start_time = start_time;
    config.game.lighting.cycle_minutes = 1;
    config.game.use_track_time = false;
    config.game.weather = reverserally_game::weather::WeatherChoice {
        preset: reverserally_game::weather::StartingWeather::Fixed(
            reverserally_game::weather::Preset::HeavyRain,
        ),
        mode: if random {
            reverserally_game::weather::Mode::Random
        } else {
            reverserally_game::weather::Mode::Fixed
        },
        rain_chance: 100,
        // One cycle spans the open-ended session's ten-minute estimate, so a
        // certain wet race must start raining.
        cycle_minutes: 10,
        variability: reverserally_game::weather::Variability::High,
        ..Default::default()
    };
    let settings_path = f.0.join("lighting-settings.json");
    fs::write(&settings_path, serde_json::to_vec(&config).unwrap()).unwrap();
    let options = json!({"roster":f.0.join("roster.json"),"track":f.0.join("test.trk"),"palette":f.0.join("test.pal"),"settings_file":settings_path,"no_scenery":true});
    let (bridge, ready) = crate::bridge::Bridge::start(&f.0, options).unwrap();
    let path = f.0.join("lighting.rrr");
    let mut sim = Simulation::new(
        bridge,
        ready,
        &path,
        json!({"mode":"headless","recording":"rrr","diagnostic_replay":true,"points":settings::Points::default()}),
        None,
        None,
    )
    .unwrap();
    let light = sim.lighting;
    assert_eq!(
        sim.log.launch.metadata.lighting.start_time,
        light.start_time
    );
    let input = [[1, 0, 0, 0]; crate::bridge::MAX_PLAYERS];
    let initial_compounds: Vec<_> = sim.current.consumables[..sim.current.count]
        .iter()
        .map(|c| c.wet_tyres)
        .collect();
    if !random {
        assert!(initial_compounds.iter().all(|&wet| wet));
    }
    sim.enable_rewind(reverserally_game::recording::rewind::Config::seconds(2))
        .unwrap();
    sim.advance(160, input).unwrap();
    let later_weather = sim.current.weather;
    let later = light.sample(sim.current.source_tick, 0.);
    sim.begin_rewind().unwrap();
    sim.seek_rewind(80).unwrap();
    assert_eq!(sim.lighting, light);
    assert_eq!(sim.current.source_tick, 80);
    assert!(sim.current.weather.wetness < later_weather.wetness);
    assert_ne!(light.sample(sim.current.source_tick, 0.), later);
    sim.cancel_rewind().unwrap();
    assert_eq!(light.sample(sim.current.source_tick, 0.), later);
    sim.finish("completed", None).unwrap();
    config.game.lighting = Lighting::default().into();
    settings::save(&settings_path, &config).unwrap();
    let mut playback = Simulation::open_replay(&path, &f.0.join("viewer")).unwrap();
    for tick in [160, 40, 0, 80] {
        playback.seek_replay(tick).unwrap();
        assert_eq!(playback.lighting, light);
        assert_eq!(playback.current.source_tick, tick);
        let expected = playback.weather.sample(
            tick,
            playback.current.weather.wetness,
            captured_schedule(&playback.log.launch.metadata),
        );
        assert_eq!(playback.current.weather, expected);
        assert_eq!(
            playback.current.consumables[..playback.current.count]
                .iter()
                .map(|c| c.wet_tyres)
                .collect::<Vec<_>>(),
            initial_compounds
        );
    }
    playback
        .resume_replay(true, Some(&f.0.join("lighting-continued.rrr")))
        .unwrap();
    assert_eq!(playback.current.source_tick, 80);
    assert_eq!(playback.lighting, light);
    playback.log.settings.mode = crate::simulation::RunMode::Headless;
    playback.advance(80, input).unwrap();
    assert_eq!(light.sample(playback.current.source_tick, 0.), later);
    assert_eq!(playback.current.weather, later_weather);
    playback.reset().unwrap();
    assert_eq!(playback.current.source_tick, 80);
    assert_eq!(playback.lighting, light);
    playback.finish("completed", None).unwrap();
    crate::replay::verify_binary(&path, true).unwrap();
}

#[test]
fn season_captures_weather_and_lighting_and_reloading_ignores_new_preferences() {
    use reverserally_game::{
        lighting::{Lighting, StartTime},
        settings,
    };
    let f = Fixture::new();
    let mut world = season_world(&f, "legacy");
    world.insert_resource(ReturnToMenu);
    test_transition(&mut world);
    let path = f.0.join("settings/settings.json");
    let mut config = settings::read(&path).unwrap();
    let light = Lighting {
        start_time: StartTime::MORNING,
        cycle_minutes: 10,
    };
    config.game.lighting = light.into();
    config.game.use_track_time = false;
    config.game.use_track_weather = false;
    let weather = reverserally_game::weather::Weather {
        atmosphere: Some(reverserally_game::weather::Atmosphere::Overcast),
        rain: reverserally_game::weather::Rain::Light,
        mode: reverserally_game::weather::Mode::Scenario,
        scenario: reverserally_game::weather::Scenario::Clearing,
        cycle_minutes: 7,
        variability: reverserally_game::weather::Variability::Low,
        rain_chance: 65,
    };
    config.game.weather = weather.into();
    settings::save(&path, &config).unwrap();
    {
        let mut menu = world.resource_mut::<Menu>();
        let args = menu.preferences.as_mut().unwrap();
        args.preferences = config;
        args.settings_file = Some(path.clone());
        menu.launch_args = vec![
            "--no-menu".into(),
            "--out".into(),
            f.0.join("lighting-race").into_os_string(),
        ];
        for round in menu.modals.season_races.as_mut().unwrap() {
            round.rules.use_track_time = false;
            round.rules.use_track_weather = false;
            round.rules.lighting = light.into();
            round.rules.weather = weather.into();
        }
        menu.start().unwrap();
    }
    test_transition(&mut world);
    let saved = world
        .resource::<Season>()
        .saved
        .as_ref()
        .unwrap()
        .path
        .clone();
    assert_eq!(
        crate::seasons::SavedSeason::read(&saved)
            .unwrap()
            .rules(0)
            .lighting,
        light.into()
    );
    assert_eq!(
        crate::seasons::SavedSeason::read(&saved)
            .unwrap()
            .rules(0)
            .weather
            .resolve(0),
        weather
    );
    assert_eq!(
        world.non_send::<crate::simulation::Simulation>().lighting,
        light
    );
    world.insert_resource(ReturnToMenu);
    test_transition(&mut world);
    let mut config = settings::read(&path).unwrap();
    config.game.lighting = Lighting::default().into();
    config.game.weather = Default::default();
    settings::save(&path, &config).unwrap();
    world
        .resource_mut::<Menu>()
        .preferences
        .as_mut()
        .unwrap()
        .preferences = config;
    world.resource_mut::<Menu>().load_season(&saved).unwrap();
    test_transition(&mut world);
    assert_eq!(
        world.non_send::<crate::simulation::Simulation>().lighting,
        light
    );
    assert_eq!(
        world.resource::<Season>().args.preferences.game.lighting,
        light.into()
    );
    assert_eq!(
        world.non_send::<crate::simulation::Simulation>().weather,
        weather
    );
    assert_eq!(
        world
            .resource::<Season>()
            .args
            .preferences
            .game
            .weather
            .resolve(0),
        weather
    );
}

#[test]
fn configured_season_rounds_keep_distances_direction_and_lighting_through_qualifying_repeat_and_reload()
 {
    use super::season_editor::{self, Edit};
    use crate::race_ui::{Action as RaceAction, Flow, Phase};
    use reverserally_game::lighting::StartTime;
    let fixture = Fixture::new();
    let mut world = season_world(&fixture, "legacy");
    world.insert_resource(ReturnToMenu);
    test_transition(&mut world);
    {
        let mut menu = world.resource_mut::<Menu>();
        menu.launch_args = vec![
            "--no-menu".into(),
            "--out".into(),
            fixture.0.join("custom-run").into_os_string(),
        ];
        setup::switch_mode(&mut menu, setup::Mode::Season);
        season_editor::new_draft(&mut menu);
        menu.modals.season_name = "Spring Cup".into();
        for track in [2, 0] {
            menu.toggle_track(track);
        }
        for edit in [
            Edit::Duplicate(0),
            Edit::RaceUnit(Some(1)),
            Edit::RaceLength(Some(1), 1),
            Edit::QualiLength(Some(1), 1),
            Edit::Reverse(Some(1)),
            Edit::Condition(Some(1), "/game/lighting/start_time", 1),
            Edit::Condition(Some(1), "/game/lighting/start_time", 1),
            Edit::Condition(Some(1), "/game/lighting/start_time", 1),
            Edit::Condition(Some(1), "/game/lighting/start_time", 1),
            Edit::Condition(Some(1), "/game/lighting/start_time", 1),
            Edit::Condition(Some(1), "/game/lighting/cycle_minutes", 17),
            Edit::Condition(Some(1), "/game/weather/preset", 1),
            Edit::Condition(Some(1), "/game/weather/mode", 1),
            Edit::Condition(Some(1), "/game/weather/mode", 1),
            Edit::Condition(Some(1), "/game/weather/variability", 1),
            Edit::Condition(Some(1), "/game/use_track_weather", 1),
            Edit::Condition(Some(1), "/game/weather/rain_chance", 1),
            Edit::RaceUnit(Some(2)),
            Edit::RaceUnit(Some(2)),
        ] {
            season_editor::act(&mut menu, edit);
        }
        assert_eq!(menu.selected_tracks, [2, 2, 0]);
        menu.start().unwrap();
    }
    test_transition(&mut world);
    let saved = world.resource::<Season>().saved.as_ref().unwrap();
    let path = saved.path.clone();
    let rules = saved.config.all_rules();
    assert_eq!(saved.config.name.as_deref(), Some("Spring Cup"));
    assert_eq!(rules[1].minutes, Some(2));
    assert_eq!(rules[1].lighting.start_time, StartTime::NIGHT.into());
    assert_eq!(
        rules[1].weather.variability,
        reverserally_game::weather::Variability::High
    );
    assert_eq!(
        rules[1].weather.mode,
        reverserally_game::weather::Mode::Random
    );
    assert_eq!(rules[1].weather.rain_chance, 40);
    assert_eq!(rules[2].kilometers, Some(1));
    finish_season_round(&mut world);
    advance_past_results(&mut world);
    test_transition(&mut world);
    assert_eq!(world.resource::<Season>().race, 2);
    {
        let sim = world.non_send::<crate::simulation::Simulation>();
        assert!(sim.race.as_ref().unwrap().qualifying);
        assert!(sim.log.launch.metadata.launch_options.reverse_track);
        assert_eq!(sim.lighting, rules[1].lighting.resolve().unwrap());
        assert_eq!(sim.weather, rules[1].weather.resolve(0));
        assert_eq!(sim.log.launch.track.name, "round-2 (Reverse)");
    }
    world.resource_mut::<Flow>().phase = Phase::Paused;
    world.resource_mut::<Flow>().action = Some(RaceAction::EndSession);
    crate::render::check_drive(&mut world);
    advance_past_results(&mut world);
    test_transition(&mut world);
    let initial_wetness = {
        let sim = world.non_send::<crate::simulation::Simulation>();
        assert!(!sim.race.as_ref().unwrap().qualifying);
        assert_eq!(sim.race.as_ref().unwrap().minutes, Some(2));
        assert_eq!(sim.lighting, rules[1].lighting.resolve().unwrap());
        assert_eq!(sim.weather, rules[1].weather.resolve(0));
        assert!(world.resource::<Season>().args.reverse_track);
        sim.current.weather.wetness
    };
    world.resource_mut::<Flow>().action = Some(RaceAction::Restart);
    crate::render::check_drive(&mut world);
    assert_eq!(
        world
            .non_send::<crate::simulation::Simulation>()
            .current
            .weather
            .wetness,
        initial_wetness
    );
    assert_eq!(
        world.non_send::<crate::simulation::Simulation>().lighting,
        rules[1].lighting.resolve().unwrap()
    );
    let physical = world
        .non_send_mut::<crate::simulation::Simulation>()
        .bridge
        .checkpoint()
        .unwrap()
        .world
        .clone();
    world.insert_resource(ReturnToMenu);
    test_transition(&mut world);
    {
        let mut menu = world.resource_mut::<Menu>();
        menu.preferences.as_mut().unwrap().preferences.game.lighting = Default::default();
        menu.preferences
            .as_mut()
            .unwrap()
            .preferences
            .game
            .reverse_track = false;
        menu.load_season(&path).unwrap();
    }
    test_transition(&mut world);
    let sim = world.non_send_mut::<crate::simulation::Simulation>();
    assert_eq!(sim.lighting, rules[1].lighting.resolve().unwrap());
    assert_eq!(sim.weather, rules[1].weather.resolve(0));
    assert_eq!(sim.race.as_ref().unwrap().minutes, Some(2));
    assert_eq!(
        sim.current.weather.wetness,
        sim.weather
            .initial_wetness(captured_schedule(&sim.log.launch.metadata))
    );
    let native = sim.bridge.world().unwrap();
    assert!(native.tyres.iter().enumerate().all(|(slot, tyre)| {
        let wet = reverserally_game::physics::tyres::grid_wet(&native.cars[slot], slot, native);
        tyre.wet == wet && tyre.service_wet == wet && tyre.hold == 0
    }));
    let reloaded = sim.bridge.checkpoint().unwrap().world.clone();
    // Loading the season starts a fresh race and therefore a fresh forecast.
    // Starting water and fitted tyres follow that forecast.
    // The other initial physical fields must still be identical.
    for (path, field) in &reloaded {
        if matches!(
            path.as_str(),
            "/world/weather_seed" | "/world/wetness" | "/world/tyres"
        ) {
            continue;
        }
        assert!(
            Some(field) == physical.get(path),
            "Changed initial field {path}"
        );
    }
    assert_eq!(
        crate::seasons::SavedSeason::read(&path)
            .unwrap()
            .all_rules(),
        rules
    );
    world.insert_resource(ReturnToMenu);
    test_transition(&mut world);
    verify_season_round(&fixture.0.join("custom-run"));
    verify_season_round(&fixture.0.join("custom-run/qualifying-0002"));
}

#[test]
fn reverse_race_collects_ordered_checkpoints_and_verifies_replay() {
    use crate::simulation::Simulation;
    let f = Fixture::new();
    let original = fs::read(f.0.join("test.trk")).unwrap();
    let options = json!({"roster":f.0.join("roster.json"),"track":f.0.join("test.trk"),
        "palette":f.0.join("test.pal"),"no_scenery":true,"reverse_track":true,"laps":2});
    let (bridge, ready) = crate::bridge::Bridge::start(&f.0, options).unwrap();
    let path = f.0.join("reverse.rrr");
    let mut sim = Simulation::new(bridge, ready, &path,
        json!({"points":reverserally_game::settings::Points::default(),"recording":"rrr","diagnostic_replay":true,"mode":"headless"}),
        None, Some(2)).unwrap();
    let track = &sim.log.launch.track;
    assert_ne!(track.file_sha256, track.course_sha256);
    let start = [127.5, 120.];
    let mut observer = crate::race::Race::new(track, 1, start, 10000).unwrap();
    let mut forward_track = track.clone();
    forward_track.reversed = false;
    let mut forward_observer = crate::race::Race::new(&forward_track, 1, start, 10000).unwrap();
    let route = [
        [127.5, 120.],
        [127.5, 140.],
        [127.5, 160.],
        [80., 160.],
        [80., 90.],
        [127.5, 90.],
        [127.5, 120.],
    ];
    for (tick, points) in route.windows(2).enumerate() {
        observer.observe((tick + 1) as u64, points[0], points[1]);
        forward_observer.observe((tick + 1) as u64, points[0], points[1]);
        if tick == 0 {
            assert!(
                observer.lap_ticks.is_empty(),
                "Leaving the reversed grid cannot score a lap"
            );
        }
    }
    assert_eq!(observer.lap_ticks, [6]);
    assert_eq!(
        observer.best_lap(),
        None,
        "The Reverse opening lap is not a record candidate"
    );
    assert_eq!(forward_observer.lap_ticks, [6]);
    sim.advance(100, [[0; 4]; crate::bridge::MAX_PLAYERS])
        .unwrap();
    let expected = sim.bridge.checkpoint().unwrap().world.clone();
    sim.finish("completed", None).unwrap();
    crate::replay::verify_binary(&path, true).unwrap();
    let mut playback = Simulation::open_replay(&path, &f.0.join("viewer")).unwrap();
    playback.seek_replay(40).unwrap();
    playback
        .resume_replay(true, Some(&f.0.join("reverse-continued.rrr")))
        .unwrap();
    playback.log.settings.mode = crate::simulation::RunMode::Headless;
    playback
        .advance(60, [[0; 4]; crate::bridge::MAX_PLAYERS])
        .unwrap();
    assert_eq!(playback.bridge.checkpoint().unwrap().world, expected);
    playback.finish("completed", None).unwrap();
    crate::replay::verify_binary(&f.0.join("reverse-continued.rrr"), true).unwrap();
    assert_eq!(fs::read(f.0.join("test.trk")).unwrap(), original);
}

#[test]
fn menu_direction_persists_and_season_reload_retains_its_captured_direction() {
    let f = Fixture::new();
    let mut world = season_world(&f, "legacy");
    world.insert_resource(ReturnToMenu);
    test_transition(&mut world);
    {
        let mut menu = world.resource_mut::<Menu>();
        menu.preferences.as_mut().unwrap().settings_file = Some(f.0.join("settings/settings.json"));
        menu.launch_args = vec![
            "--no-menu".into(),
            "--out".into(),
            f.0.join("reverse-run").into_os_string(),
        ];
        menu.save_race_edit(RaceEdit::ReverseTrack(true));
        assert!(
            !menu.save_in_progress(),
            "The edit waits for the values to settle"
        );
        assert!(
            menu.preferences
                .as_ref()
                .unwrap()
                .preferences
                .game
                .reverse_track
        );
        menu.wait_for_save();
        assert!(
            menu.preferences
                .as_ref()
                .unwrap()
                .preferences
                .game
                .reverse_track
        );
        for round in menu.modals.season_races.as_mut().unwrap() {
            round.rules.reverse_track = true;
        }
        menu.start().unwrap();
    }
    test_transition(&mut world);
    let saved = world
        .resource::<Season>()
        .saved
        .as_ref()
        .unwrap()
        .path
        .clone();
    assert!(
        crate::seasons::SavedSeason::read(&saved)
            .unwrap()
            .rules(0)
            .reverse_track
    );
    assert!(
        world
            .non_send::<crate::simulation::Simulation>()
            .log
            .launch
            .track
            .reversed
    );
    world.insert_resource(ReturnToMenu);
    test_transition(&mut world);
    {
        let mut menu = world.resource_mut::<Menu>();
        menu.save_race_edit(RaceEdit::ReverseTrack(false));
        menu.wait_for_save();
        assert!(
            !reverserally_game::settings::read(&f.0.join("settings/settings.json"))
                .unwrap()
                .game
                .reverse_track
        );
        menu.load_season(&saved).unwrap();
    }
    test_transition(&mut world);
    assert!(
        world
            .non_send::<crate::simulation::Simulation>()
            .log
            .launch
            .metadata
            .launch_options
            .reverse_track
    );
    let season = world.resource::<Season>();
    let config = &season.saved.as_ref().unwrap().config;
    let mut args = season.args.clone();
    args.reverse_track = false;
    configure_round_args(&mut args, config, 1);
    assert!(args.reverse_track);
    let mut incomplete = serde_json::to_value(config).unwrap();
    incomplete["default_rules"]
        .as_object_mut()
        .unwrap()
        .remove("reverse_track");
    assert!(serde_json::from_value::<crate::seasons::SavedSeason>(incomplete).is_err());
}

#[test]
fn ai_skill_randomisation_verifies_binary_replay_across_a_mid_race_change() {
    use crate::simulation::Simulation;
    use reverserally_game::{session::Session, settings};
    let f = Fixture::new();
    let mut config = settings::GameSettings::default();
    config.game.ai_skill_randomisation = 20;
    fs::create_dir_all(f.0.join("settings")).unwrap();
    fs::write(
        f.0.join("settings/settings.json"),
        serde_json::to_vec(&config).unwrap(),
    )
    .unwrap();
    fs::write(
        f.0.join("roster.json"),
        serde_json::to_vec(&json!([
            {"car":"test.car","car_index":0,"controller":"ai","skill":100},
            {"car":"test.car","car_index":0,"controller":"human"}
        ]))
        .unwrap(),
    )
    .unwrap();
    let mut session = Session::new(&json!({"roster":f.0.join("roster.json"),"track":f.0.join("test.trk"),"palette":f.0.join("test.pal"),"no_scenery":true,"laps":50}), &f.0).unwrap();
    let bytes = session.world.skill_randomisation.state_bytes();
    let due = u64::from_le_bytes(bytes[18..26].try_into().unwrap());
    session.world.tick = due - 1;
    session.tick = due - 1;
    let session = Session::from_checkpoint(session.checkpoint().unwrap(), &json!({})).unwrap();
    let (bridge, ready) = crate::bridge::Bridge::from_session(session, json!({})).unwrap();
    let path = f.0.join("skill-randomisation.rrr");
    let mut sim = Simulation::new(
        bridge,
        ready,
        &path,
        json!({"points":settings::Points::default(),"recording":"rrr","diagnostic_replay":true,"mode":"interactive"}),
        None,
        Some(50),
    )
    .unwrap();
    sim.advance(10, [[0; 4]; crate::bridge::MAX_PLAYERS])
        .unwrap();
    // A reroll schedules the AI's next change at least a minimum interval later.
    let bytes = sim
        .bridge
        .world()
        .unwrap()
        .skill_randomisation
        .state_bytes();
    let next = u64::from_le_bytes(bytes[18..26].try_into().unwrap());
    assert!(next > due, "skill did not change during the recording");
    sim.finish("completed", None).unwrap();
    crate::replay::verify_binary(&path, true).unwrap();
}

#[test]
fn automatic_ai_recovery_verifies_binary_replay_without_advancing_race_gates() {
    use crate::simulation::Simulation;
    use reverserally_game::{
        physics::recovery::{AI_STUCK_TICKS, AiStuck},
        session::Session,
    };
    let f = Fixture::new();
    let mut settings = reverserally_game::settings::GameSettings::default();
    settings.game.recovery = true;
    fs::create_dir_all(f.0.join("settings")).unwrap();
    fs::write(
        f.0.join("settings/settings.json"),
        serde_json::to_vec(&settings).unwrap(),
    )
    .unwrap();
    fs::write(
        f.0.join("roster.json"),
        serde_json::to_vec(&json!([
            {"car":"test.car","car_index":0,"controller":"ai","skill":100},
            {"car":"test.car","car_index":0,"controller":"human"}
        ]))
        .unwrap(),
    )
    .unwrap();
    let mut session = Session::new(&json!({"roster":f.0.join("roster.json"),"track":f.0.join("test.trk"),"palette":f.0.join("test.pal"),"no_scenery":true,"laps":50}), &f.0).unwrap();
    let position = [180., 8., 170.];
    session.world.cars[0].state.set_vec(0x58, position);
    session.world.recovery.cars[0].ai_stuck = Some(AiStuck { position, since: 0 });
    session.world.tick = AI_STUCK_TICKS;
    session.tick = AI_STUCK_TICKS;
    // Continuations retain cumulative world time and restart local transport at zero.
    let session = Session::from_checkpoint(session.checkpoint().unwrap(), &json!({})).unwrap();
    let (bridge, ready) = crate::bridge::Bridge::from_session(session, json!({})).unwrap();
    let path = f.0.join("ai-recovery.rrr");
    let mut sim = Simulation::new(bridge, ready, &path, json!({"points":reverserally_game::settings::Points::default(),"recording":"rrr","diagnostic_replay":true,"mode":"interactive"}), None, Some(50)).unwrap();
    let before = json!(sim.race.as_ref().unwrap().racers[0].events);
    sim.advance(1, [[0; 4]; crate::bridge::MAX_PLAYERS])
        .unwrap();
    assert_eq!(
        sim.bridge.events[0].diagnostic()["auto_recover"],
        json!([sim.bridge.ids[0]])
    );
    assert_eq!(json!(sim.race.as_ref().unwrap().racers[0].events), before);
    assert!(sim.current.consumables[0].ghost);
    assert!(sim.current.consumables[0].pit_limiter);
    sim.advance(320, [[0; 4]; crate::bridge::MAX_PLAYERS])
        .unwrap();
    assert!(!sim.current.consumables[0].pit_limiter);
    sim.finish("completed", None).unwrap();
    crate::replay::verify_binary(&path, true).unwrap();
}

#[test]
fn recovery_uses_profile_bindings_with_reordered_grids_and_verifies_binary_replay() {
    use crate::simulation::Simulation;
    let f = Fixture::new();
    let mut settings = reverserally_game::settings::GameSettings::default();
    settings.game.recovery = true;
    fs::create_dir_all(f.0.join("settings")).unwrap();
    fs::write(
        f.0.join("settings/settings.json"),
        serde_json::to_vec(&settings).unwrap(),
    )
    .unwrap();
    fs::write(
        f.0.join("roster.json"),
        serde_json::to_vec(&json!([
            {"car":"test.car","car_index":0,"controller":"ai","skill":100,"grid_slot":5},
            {"car":"test.car","car_index":0,"controller":"human","input_slot":2,"grid_slot":4,"recovery_binding":"Digit3"},
            {"car":"test.car","car_index":0,"controller":"ai","skill":100,"grid_slot":3},
            {"car":"test.car","car_index":0,"controller":"human","input_slot":0,"grid_slot":2,"recovery_binding":"KeyB"},
            {"car":"test.car","car_index":0,"controller":"human","input_slot":1,"grid_slot":1,"recovery_binding":"Digit2"},
            {"car":"test.car","car_index":0,"controller":"human","input_slot":23,"grid_slot":0,"recovery_binding":"Numpad1"}
        ]))
        .unwrap(),
    )
    .unwrap();
    let (bridge, ready) = crate::bridge::Bridge::start(&f.0, json!({"roster":f.0.join("roster.json"),"track":f.0.join("test.trk"),"palette":f.0.join("test.pal"),"no_scenery":true,"laps":50})).unwrap();
    let path = f.0.join("recovery.rrr");
    let mut sim = Simulation::new(bridge, ready, &path, json!({"points":reverserally_game::settings::Points::default(),"recording":"rrr","diagnostic_replay":true,"mode":"interactive"}), None, Some(50)).unwrap();
    let neutral = [[0; 4]; crate::bridge::MAX_PLAYERS];
    sim.advance(20, neutral).unwrap();
    for (key, slot) in [
        (bevy::prelude::KeyCode::Digit3, 1),
        (bevy::prelude::KeyCode::KeyB, 3),
        (bevy::prelude::KeyCode::Digit2, 4),
        (bevy::prelude::KeyCode::Numpad1, 5),
    ] {
        let progress = json!(sim.race.as_ref().unwrap().racers[slot].events);
        let mut physical = bevy::prelude::ButtonInput::default();
        physical.press(key);
        let mut input = crate::input::PlayersInput::default();
        input.observe_recovery(&physical, &sim.bridge.recovery_bindings);
        sim.queue_recovery(input.take_recovery()).unwrap();
        sim.advance(1, neutral).unwrap();
        assert_eq!(
            sim.bridge.events[0].diagnostic()["recover"],
            json!([sim.bridge.ids[slot]])
        );
        assert_eq!(
            json!(sim.race.as_ref().unwrap().racers[slot].events),
            progress
        );
        assert!(sim.current.consumables[slot].ghost);
        assert!(sim.current.consumables[slot].pit_limiter);
    }
    sim.queue_recovery(0b111111).unwrap();
    sim.advance(320, neutral).unwrap();
    assert!(
        (0..sim.current.count)
            .filter(|&s| !sim.bridge.ai[s])
            .all(|s| {
                !sim.bridge
                    .world()
                    .unwrap()
                    .recovery
                    .limited(s, sim.bridge.world().unwrap().tick)
            })
    );
    sim.finish("completed", None).unwrap();
    crate::replay::verify_binary(&path, true).unwrap();
}

#[test]
fn disabled_recovery_ignores_profile_keys_without_stopping_driving() {
    use bevy::prelude::*;
    let f = Fixture::new();
    let mut world = render_input_world(&f, true, false, false);
    world.resource_mut::<crate::race_ui::Flow>().phase = crate::race_ui::Phase::Racing;
    world
        .non_send_mut::<crate::simulation::Simulation>()
        .bridge
        .recovery_bindings[0] = Some("Digit1".into());
    assert!(
        !world
            .non_send::<crate::simulation::Simulation>()
            .bridge
            .recovery_enabled
    );
    world
        .resource_mut::<ButtonInput<KeyCode>>()
        .press(KeyCode::Digit1);
    crate::render::check_drive_after(&mut world, std::time::Duration::from_millis(10));
    let sim = world.non_send::<crate::simulation::Simulation>();
    assert!(sim.bridge.tick > 0);
    assert!(sim.bridge.events[0].recover.is_empty());
    assert!(sim.bridge.world().unwrap().recovery.cars[0].until.is_none());
    assert!(!sim.current.consumables[0].ghost);
    crate::render::stop(&mut world).unwrap();
}

#[test]
fn recovery_keyboard_taps_clear_on_pause_and_do_not_run_during_countdown() {
    use crate::{
        race_ui::{Action, Flow, Phase},
        simulation::Simulation,
    };
    use bevy::prelude::*;
    use std::time::Duration;
    let f = Fixture::new();
    let mut settings = reverserally_game::settings::GameSettings::default();
    settings.game.recovery = true;
    fs::create_dir_all(f.0.join("settings")).unwrap();
    fs::write(
        f.0.join("settings/settings.json"),
        serde_json::to_vec(&settings).unwrap(),
    )
    .unwrap();
    let mut world = render_input_world(&f, true, false, false);
    world.non_send_mut::<Simulation>().bridge.recovery_bindings[0] = Some("Digit1".into());
    world.resource_mut::<Flow>().phase = Phase::Racing;
    // A tap without a physics tick must survive the next rendered frame.
    world
        .resource_mut::<ButtonInput<KeyCode>>()
        .press(KeyCode::Digit1);
    crate::render::check_drive_after(&mut world, Duration::ZERO);
    world.resource_mut::<ButtonInput<KeyCode>>().reset_all();
    crate::render::check_drive_after(&mut world, Duration::from_millis(10));
    assert_eq!(
        world.non_send::<Simulation>().bridge.events[0].diagnostic()["recover"],
        json!(["Player"])
    );
    let until = world
        .non_send::<Simulation>()
        .bridge
        .world()
        .unwrap()
        .recovery
        .cars[0]
        .until;
    world
        .resource_mut::<ButtonInput<KeyCode>>()
        .press(KeyCode::Digit1);
    crate::render::check_drive_after(&mut world, Duration::ZERO);
    world
        .resource_mut::<ButtonInput<bevy::input::keyboard::Key>>()
        .press(bevy::input::keyboard::Key::Escape);
    crate::render::check_drive_after(&mut world, Duration::ZERO);
    world.resource_mut::<ButtonInput<KeyCode>>().reset_all();
    world.resource_mut::<Flow>().action = Some(Action::Resume);
    crate::render::check_drive_after(&mut world, Duration::ZERO);
    world
        .resource_mut::<ButtonInput<KeyCode>>()
        .press(KeyCode::Digit1);
    crate::render::check_drive_after(&mut world, Duration::from_secs(3));
    world.resource_mut::<ButtonInput<KeyCode>>().reset_all();
    crate::render::check_drive_after(&mut world, Duration::from_millis(10));
    assert_eq!(
        world
            .non_send::<Simulation>()
            .bridge
            .world()
            .unwrap()
            .recovery
            .cars[0]
            .until,
        until
    );
    crate::render::stop(&mut world).unwrap();
}
#[test]
fn ghost_capture_and_selection_preserve_the_complete_native_world() {
    let f = Fixture::new();
    let assignment = f.skill_assignment(&reverserally_game::settings::Game::default());
    let create = |name: &str, capture: bool| {
        let (bridge,ready)=crate::bridge::Bridge::start(&f.0,json!({"roster":f.0.join("roster.json"),"track":f.0.join("test.trk"),"palette":f.0.join("test.pal"),"no_scenery":true,"hotlap":true,"seed":123,"ai_skill_assignment":assignment})).unwrap();
        let mut metadata = json!({"points":reverserally_game::settings::Points::default(),"mode":"interactive","recording":"rrr","diagnostic_replay":true});
        if capture {
            metadata["lap_database_path"] = json!(f.0.join("ghost.sqlite3"));
        }
        crate::simulation::Simulation::new(
            bridge,
            ready,
            &f.0.join(format!("{name}.rrr")),
            metadata,
            None,
            None,
        )
        .unwrap()
    };
    let mut with = create("with", true);
    let mut without = create("without", false);
    assert!(with.recording_error.is_none());
    assert!(without.recording_error.is_none());
    for tick in 0..400 {
        let mut input = [[0; 4]; crate::bridge::MAX_PLAYERS];
        input[0] = [1, 0, u8::from(tick > 200), 0];
        with.advance(1, input).unwrap();
        without.advance(1, input).unwrap();
        let _ = with.ghost_view(0, 0.5);
    }
    assert!(with.lap_database_error.is_none());
    assert_eq!(
        with.bridge.checkpoint().unwrap(),
        without.bridge.checkpoint().unwrap()
    );
    drop(with);
    drop(without);
}

#[test]
fn six_human_profiles_normalize_independent_bindings_in_grid_order() {
    let fixture = Fixture::new();
    let sets = [
        ["ArrowUp", "ArrowDown", "ArrowLeft", "ArrowRight"],
        ["KeyW", "KeyS", "KeyA", "KeyD"],
        ["KeyI", "KeyK", "KeyJ", "KeyL"],
        ["Digit4", "Digit0", "Digit9", "Minus"],
        ["Digit5", "Digit6", "Digit7", "Digit8"],
        ["Numpad8", "Numpad5", "Numpad4", "Numpad6"],
    ];
    let mut menu = Menu {
        screen: setup::Screen::Race,
        drivers: default_drivers(None),
        roster: (0..6).rev().collect(),
        ..default()
    };
    for (i, d) in menu.drivers.iter_mut().take(6).enumerate() {
        d.controller = "human".into();
        d.skill = None;
        d.bindings = sets[i].map(str::to_owned);
        d.primary_color = [i as u8, 99, 250];
        d.secondary_color = [230, i as u8, 17];
        d.car = fixture.0.join("test.car");
    }
    profiles::validate_human_keys(menu.roster.iter().map(|i| &menu.drivers[*i]), true).unwrap();
    let entries: Vec<reverserally_game::assets::launch::Entry> =
        serde_json::from_value(json!(menu.roster_entries())).unwrap();
    let (_, normalized) =
        reverserally_game::assets::launch::roster(&entries, &fixture.0, None, false, 0).unwrap();
    for i in 0..6 {
        assert_eq!(normalized[i].input_slot, Some(i as u8));
        assert_eq!(normalized[i].bindings, Some(sets[5 - i].map(str::to_owned)));
        assert_eq!(normalized[i].primary_color, Some([5 - i as u8, 99, 250]));
        assert_eq!(normalized[i].secondary_color, Some([230, 5 - i as u8, 17]));
    }
}
use clap::Parser;
use reverserally_game::physics::records::Definition;
use serde_json::json;
use std::sync::atomic::{AtomicU64, Ordering};

#[test]
fn captured_pole_awards_its_finished_driver_once_and_retirement_counts_nothing() {
    let f = Fixture::new();
    let directory = f.0.join("settings/profiles");
    profiles::initialize(&directory).unwrap();
    fs::write(f.0.join("roster.json"), serde_json::to_vec(&json!([
        {"car":"test.car","car_index":0,"controller":"human","profile_id":"default-01","statistics_epoch":0},
        {"car":"test.car","car_index":0,"controller":"ai","skill":100,"profile_id":"default-02","statistics_epoch":0}
    ])).unwrap()).unwrap();
    let points = reverserally_game::settings::Points {
        pole: 5,
        ..Default::default()
    };
    let create = |name: &str, pole: usize| {
        let (bridge,ready) = crate::bridge::Bridge::start(&f.0,json!({"roster":f.0.join("roster.json"),"track":f.0.join("test.trk"),"palette":f.0.join("test.pal"),"no_scenery":true,"laps":1})).unwrap();
        crate::simulation::Simulation::new(
            bridge,
            ready,
            &f.0.join(name),
            json!({"points":points,"pole":pole,"mode":"interactive","recording":"off","profile_directory":directory}),
            None,
            Some(1),
        )
    };
    assert!(create("outside", 2).is_err());
    let classify = |sim: &mut crate::simulation::Simulation, all: bool| {
        let race = sim.race.as_mut().unwrap();
        race.racers[0].lap_ticks = vec![100].into();
        race.racers[0].elapsed_ticks = 100;
        race.finish_order = vec![0];
        if all {
            race.racers[1].lap_ticks = vec![100].into();
            race.racers[1].elapsed_ticks = 101;
            race.finish_order.push(1);
        } else {
            race.racers[1].dnf = true;
        }
    };
    let mut retired = create("retired", 1).unwrap();
    assert_eq!(retired.log.settings.pole, Some(1));
    classify(&mut retired, false);
    retired.finish("completed", None).unwrap();
    let drivers = profiles::read(&directory).unwrap();
    assert_eq!(drivers[0].statistics.total_points, 11);
    assert!(drivers.iter().all(|d| d.statistics.pole_positions == 0));
    let mut race = create("race", 1).unwrap();
    classify(&mut race, true);
    race.finish("completed", None).unwrap();
    race.finish("completed", None).unwrap();
    let drivers = profiles::read(&directory).unwrap();
    assert_eq!(drivers[0].statistics.pole_positions, 0);
    assert_eq!(drivers[1].statistics.pole_positions, 1);
    assert_eq!(drivers[0].statistics.total_points, 11 + 11);
    // Second place, a shared fastest lap and the pole bonus.
    assert_eq!(drivers[1].statistics.total_points, 6 + 1 + 5);
}

#[test]
fn completed_classification_awards_once_and_abandoned_practice_and_headless_do_not() {
    let f = Fixture::new();
    let directory = f.0.join("settings/profiles");
    profiles::initialize(&directory).unwrap();
    fs::write(f.0.join("roster.json"), serde_json::to_vec(&json!([
        {"car":"test.car","car_index":0,"controller":"human","profile_id":"default-01","statistics_epoch":0},
        {"car":"test.car","car_index":0,"controller":"ai","skill":100,"profile_id":"default-02","statistics_epoch":0}
    ])).unwrap()).unwrap();
    let create = |name: &str, mode: &str, laps: Option<u32>| {
        let (bridge,ready) = crate::bridge::Bridge::start(&f.0,json!({"roster":f.0.join("roster.json"),"track":f.0.join("test.trk"),"palette":f.0.join("test.pal"),"no_scenery":true,"laps":laps,"hotlap":name=="hotlap"})).unwrap();
        crate::simulation::Simulation::new(
            bridge,
            ready,
            &f.0.join(name),
            json!({"points":reverserally_game::settings::Points::default(),"mode":mode,"recording":"off","profile_directory":directory}),
            None,
            laps,
        )
        .unwrap()
    };
    let classify = |sim: &mut crate::simulation::Simulation, all: bool| {
        let race = sim.race.as_mut().unwrap();
        race.racers[0].lap_ticks = vec![100].into();
        race.racers[0].elapsed_ticks = 100;
        race.finish_order = vec![0];
        if all {
            race.racers[1].lap_ticks = vec![100].into();
            race.racers[1].elapsed_ticks = 101;
            race.finish_order.push(1);
        }
    };
    let mut abandoned = create("abandoned", "interactive", Some(1));
    classify(&mut abandoned, false);
    abandoned.finish("completed", None).unwrap();
    let mut practice = create("practice", "interactive", None);
    practice.finish("completed", None).unwrap();
    let mut hotlap = create("hotlap", "interactive", None);
    hotlap.finish("completed", None).unwrap();
    let mut verification = create("verification", "headless", Some(1));
    classify(&mut verification, true);
    verification.finish("completed", None).unwrap();
    assert!(
        profiles::read(&directory)
            .unwrap()
            .iter()
            .all(|d| d.statistics.races() == 0)
    );
    let mut race = create("race", "interactive", Some(1));
    let first_id = race.log.settings.profile_race_id.clone();
    classify(&mut race, true);
    race.finish("completed", None).unwrap();
    race.finish("completed", None).unwrap();
    let drivers = profiles::read(&directory).unwrap();
    assert_eq!(drivers[0].statistics.finishes[0], 1);
    assert_eq!(drivers[1].statistics.finishes[1], 1);
    assert_eq!(drivers[0].statistics.fastest_laps, 1);
    assert_eq!(drivers[1].statistics.fastest_laps, 1);
    assert_eq!(drivers[0].statistics.total_points, 11);
    assert_eq!(drivers[1].statistics.total_points, 7);
    race.reset().unwrap();
    assert_ne!(race.log.settings.profile_race_id, first_id);
    classify(&mut race, true);
    race.finish("completed", None).unwrap();
    assert_eq!(profiles::read(&directory).unwrap()[0].statistics.races(), 2);
    assert_eq!(
        profiles::read(&directory).unwrap()[0]
            .statistics
            .total_points,
        22
    );
    let mut custom = create("custom", "interactive", Some(1));
    custom.log.settings.points = Some(reverserally_game::settings::Points {
        positions: [
            17, 4, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        ],
        fastest_lap: 3,
        lead_lap: 0,
        most_laps_led: 0,
        pole: 0,
    });
    classify(&mut custom, true);
    custom.finish("completed", None).unwrap();
    assert_eq!(
        profiles::read(&directory).unwrap()[0]
            .statistics
            .total_points,
        42
    );
    let mut continuation = create("continued", "interactive", Some(1));
    continuation.log.settings.statistics_untracked = true;
    continuation.reset().unwrap();
    classify(&mut continuation, true);
    continuation.finish("completed", None).unwrap();
    assert_eq!(profiles::read(&directory).unwrap()[0].statistics.races(), 3);
}
pub(crate) use reverserally_core::test_fixture::{
    Fixture, lap_context, picture_definition, seed_reverse_record_laps,
};

/// Gives a test pack the RR pack's weather and pass-by loops, which a session
/// spawns only for the samples its pack holds.
fn copy_pack_loops(pack: &std::path::Path) {
    let rr = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/sounds/RR");
    for name in ["rain-soft", "rain-heavy", "thunder", "whoosh"] {
        let file = format!("{name}.wav");
        fs::copy(rr.join(&file), pack.join(file)).unwrap();
    }
}

fn rewind_input_world(f: &Fixture, racing: bool, rewind: bool) -> bevy::prelude::World {
    render_input_world(f, racing, rewind, false)
}

pub(crate) fn render_input_world(
    f: &Fixture,
    racing: bool,
    rewind: bool,
    hotlap: bool,
) -> bevy::prelude::World {
    control_input_world(f, racing, rewind, hotlap, false, 2.)
}

fn debug_input_world(
    f: &Fixture,
    racing: bool,
    rewind: bool,
    debug_controls: bool,
) -> bevy::prelude::World {
    control_input_world(f, racing, rewind, false, debug_controls, 2.)
}

fn lap_color_sim(fixture: &Fixture, count: usize, reverse: bool) -> crate::simulation::Simulation {
    let mut settings = reverserally_game::settings::GameSettings::default();
    settings.game.extended_starting_grid = count > 6;
    settings.game.ai_skill_mode = reverserally_game::ai_skills::Mode::Fixed;
    let settings_file = fixture.0.join("settings/settings.json");
    fs::create_dir_all(settings_file.parent().unwrap()).unwrap();
    fs::write(&settings_file, serde_json::to_vec(&settings).unwrap()).unwrap();
    let roster: Vec<_> = (0..count)
        .map(|i| {
            let name = ["Session best", "Track record", "Personal best", "First lap"]
                .get(i)
                .map_or_else(|| format!("Driver {i}"), |s| s.to_string());
            let mut driver = json!({"car":"test.car","car_index":0,
                "controller":if i==0 {"human"}else{"ai"},"name":name});
            if i > 0 {
                driver["skill"] = json!(100);
            }
            driver
        })
        .collect();
    fs::write(
        fixture.0.join("roster.json"),
        serde_json::to_vec(&roster).unwrap(),
    )
    .unwrap();
    let options = json!({"roster":fixture.0.join("roster.json"),"track":fixture.0.join("test.trk"),
        "palette":fixture.0.join("test.pal"),"no_scenery":true,"reverse_track":reverse,
        "settings_file":settings_file,"laps":50});
    let (bridge, ready) = crate::bridge::Bridge::start(&fixture.0, options).unwrap();
    crate::simulation::Simulation::new(bridge,ready,&fixture.0.join("colors.rrr"),
        json!({"points":reverserally_game::settings::Points::default(),"recording":"off","mode":"headless"}),
        None,Some(50)).unwrap()
}

pub(crate) fn control_input_world(
    f: &Fixture,
    racing: bool,
    rewind: bool,
    hotlap: bool,
    debug_controls: bool,
    water_amount: f32,
) -> bevy::prelude::World {
    control_input_world_with_game(
        f,
        racing,
        rewind,
        hotlap,
        debug_controls,
        water_amount,
        reverserally_game::settings::Game::default(),
    )
}

fn input_simulation(
    f: &Fixture,
    racing: bool,
    hotlap: bool,
    game: &reverserally_game::settings::Game,
) -> crate::simulation::Simulation {
    let mut options = json!({"roster":f.0.join("roster.json"),"track":f.0.join("test.trk"),"palette":f.0.join("test.pal"),"no_scenery":true,"hotlap":hotlap});
    options["ai_skill_assignment"] = json!(f.skill_assignment(game));
    if game.qualifying.enabled() {
        f.qualifying_route(false);
        options["qualifying"] = json!(game.qualifying.length());
    } else if racing {
        options["laps"] = json!(50);
    }
    let (bridge, ready) = crate::bridge::Bridge::start(&f.0, options).unwrap();
    crate::simulation::Simulation::new(
        bridge,
        ready,
        &f.0.join("input-source.rrr"),
        json!({"points":reverserally_game::settings::Points::default(),"recording":"rrr","diagnostic_replay":true,"mode":"interactive"}),
        None,
        racing.then_some(50),
    )
    .unwrap()
}

fn control_input_world_with_game(
    f: &Fixture,
    racing: bool,
    rewind: bool,
    hotlap: bool,
    debug_controls: bool,
    water_amount: f32,
    game: reverserally_game::settings::Game,
) -> bevy::prelude::World {
    let sim = input_simulation(f, racing, hotlap, &game);
    let expected = sim.bridge.checkpoint().unwrap();
    let mut world = render_test_world();
    let mut args =
        Args::try_parse_from(["game", "--no-menu", "--no-scenery", "--sound-volume", "0"]).unwrap();
    args.data_dir = Some(f.0.clone());
    args.preferences.game = game;
    args.preferences.game.rewind = rewind;
    args.preferences.game.debug_controls = debug_controls;
    args.preferences.effects.water.amount = water_amount;
    crate::render::start(&mut world, sim, &args).unwrap();
    assert_eq!(
        world
            .non_send_mut::<crate::simulation::Simulation>()
            .bridge
            .checkpoint()
            .unwrap(),
        expected
    );
    world
}

pub(crate) fn check_local_frame_pacing(source: &Args, cap: u32) {
    let fixture = Fixture::new();
    let mut sim = lap_color_sim(&fixture, 2, false);
    // Received race metadata may describe another machine. Renderer setup
    // must take its cap from the local launch arguments instead.
    sim.log.manifest["render_fps"] = json!(if cap == 144 { 120 } else { 144 });
    let mut args = source.clone();
    args.data_dir = Some(fixture.0.clone());
    args.palette = Some(fixture.0.join("test.pal"));
    args.sound_volume = 0;
    args.preferences.game.rewind = false;
    let mut world = render_test_world();
    crate::render::start(&mut world, sim, &args).unwrap();
    assert_eq!(world.resource::<crate::render::ViewState>().fps_target, cap);
    crate::render::stop(&mut world).unwrap();
}

/// The hooks of the game's menu App, which has the race and the editor too.
pub(crate) fn insert_hooks(world: &mut World) {
    world.insert_resource(crate::render::HOOKS);
    world.insert_resource(crate::menu::HOOKS);
    #[cfg(editor)]
    world.insert_resource(crate::editor::HOOKS);
}

pub(crate) fn render_test_world() -> World {
    let mut world = reverserally_core::test_fixture::render_test_world();
    insert_hooks(&mut world);
    world
}

#[test]
fn race_focus_loss_opens_pause_and_requires_resume_without_queued_driving_input() {
    use crate::{
        race_ui::{Action, Flow, Phase},
        simulation::Simulation,
    };
    use bevy::prelude::*;
    use std::time::Duration;
    // This comparison needs the same AI skills in both independent sessions.
    // Fresh sessions otherwise draw separate dynamic-skill assignments.
    let fixed_fixture = || {
        let fixture = Fixture::new();
        let path = fixture.0.join("settings/settings.json");
        let mut settings = reverserally_game::settings::load(&path, true).unwrap();
        settings.game.ai_skill_mode = reverserally_game::ai_skills::Mode::Fixed;
        reverserally_game::settings::save(&path, &settings).unwrap();
        fixture
    };
    for hotlap in [false, true] {
        let f = fixed_fixture();
        let mut world = render_input_world(&f, !hotlap, false, hotlap);
        world.resource_mut::<Flow>().phase = Phase::Racing;
        let neutral = [[0; 4]; crate::bridge::MAX_PLAYERS];
        world
            .non_send_mut::<Simulation>()
            .advance(20, neutral)
            .unwrap();
        let checkpoint = world
            .non_send_mut::<Simulation>()
            .bridge
            .checkpoint()
            .unwrap();
        let race = json!(world.non_send::<Simulation>().race);
        let window = world
            .query::<Entity>()
            .iter(&world)
            .find(|&e| world.get::<Window>(e).is_some())
            .unwrap();
        // Queue a short throttle tap between physics ticks before the interruption.
        world
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::ArrowUp);
        crate::render::check_drive_after(&mut world, Duration::ZERO);
        world.resource_mut::<ButtonInput<KeyCode>>().reset_all();
        world.get_mut::<Window>(window).unwrap().focused = false;
        crate::render::check_drive_after(&mut world, Duration::from_millis(100));
        assert_eq!(world.resource::<Flow>().phase, Phase::Paused);
        assert_eq!(world.non_send::<Simulation>().clock.accumulator, 0.);
        // Focus restoration and driving keys cannot resume the race.
        world.get_mut::<Window>(window).unwrap().focused = true;
        world
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::ArrowUp);
        crate::render::check_drive_after(&mut world, Duration::from_secs(2));
        assert_eq!(world.resource::<Flow>().phase, Phase::Paused);
        assert_eq!(
            world
                .non_send_mut::<Simulation>()
                .bridge
                .checkpoint()
                .unwrap(),
            checkpoint
        );
        assert_eq!(json!(world.non_send::<Simulation>().race), race);
        world.resource_mut::<ButtonInput<KeyCode>>().reset_all();
        world.resource_mut::<Flow>().action = Some(Action::Resume);
        crate::render::check_drive_after(&mut world, Duration::ZERO);
        assert_eq!(world.resource::<Flow>().phase, Phase::Countdown);
        crate::render::check_drive_after(&mut world, Duration::from_secs(3));
        assert_eq!(world.resource::<Flow>().phase, Phase::Racing);
        assert_eq!(
            world
                .non_send_mut::<Simulation>()
                .bridge
                .checkpoint()
                .unwrap(),
            checkpoint
        );
        assert_eq!(json!(world.non_send::<Simulation>().race), race);
        crate::render::check_drive_after(&mut world, Duration::from_millis(10));
        assert_eq!(world.non_send::<Simulation>().bridge.tick, 21);
        // The next complete world/race must match uninterrupted neutral input.
        let expected_fixture = fixed_fixture();
        let mut expected = render_input_world(&expected_fixture, !hotlap, false, hotlap);
        expected
            .non_send_mut::<Simulation>()
            .advance(21, neutral)
            .unwrap();
        let actual_fields = world
            .non_send::<Simulation>()
            .bridge
            .world()
            .unwrap()
            .fields();
        let expected_fields = expected
            .non_send::<Simulation>()
            .bridge
            .world()
            .unwrap()
            .fields();
        let different: Vec<_> = actual_fields
            .iter()
            .filter(|(path, field)| expected_fields.get(*path) != Some(*field))
            .map(|(path, _)| path)
            .collect();
        assert!(
            different.is_empty(),
            "Pause continuation differs at {different:?}"
        );
        let schema = reverserally_game::recording::Schema::new(
            world.non_send::<Simulation>().bridge.world().unwrap(),
        );
        let capture = |world: &World| {
            let sim = world.non_send::<Simulation>();
            schema
                .capture(
                    sim.bridge.world().unwrap(),
                    &crate::race::recording::capture(&sim.race).unwrap(),
                )
                .unwrap()
        };
        assert_eq!(capture(&world), capture(&expected));
        crate::render::stop(&mut expected).unwrap();
        crate::render::stop(&mut world).unwrap();
    }
}

#[test]
fn car_hud_slow_motion_is_held_only_and_keeps_complete_worlds_and_replays_exact() {
    use crate::{
        race_ui::{Flow, Phase},
        render::ViewState,
        simulation::Simulation,
    };
    for (key, controller_action) in [
        (Some(KeyCode::KeyM), None),
        (Some(KeyCode::KeyN), None),
        (None, Some("peek_humans")),
        (None, Some("peek_all")),
    ] {
        let fixture = Fixture::new();
        let mut world = control_input_world(&fixture, true, false, false, false, 2.);
        world.resource_mut::<Flow>().phase = Phase::Racing;
        world
            .non_send_mut::<Simulation>()
            .advance(20, [[0; 4]; crate::bridge::MAX_PLAYERS])
            .unwrap();
        let checkpoint = world
            .non_send_mut::<Simulation>()
            .bridge
            .checkpoint()
            .unwrap();
        let (mut oracle, _) = crate::bridge::Bridge::from_session(
            reverserally_game::session::Session::from_checkpoint(checkpoint, &json!({})).unwrap(),
            json!({}),
        )
        .unwrap();
        let source = world.non_send::<Simulation>().log.path.clone();
        let mut options = Args::try_parse_from(["game", "--no-menu"]).unwrap();
        options.data_dir = Some(fixture.0.clone());
        options.preferences.effects.car_hud_slow_motion = true;
        options.preferences.effects.car_name_labels = true;
        world.insert_resource(crate::options::Editor::new(&options).unwrap());
        let fields = std::collections::HashSet::from([
            "/effects/car_hud_slow_motion",
            "/effects/car_name_labels",
        ]);
        crate::render::apply_options(&mut world, &options, &fields);
        world
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::ArrowUp);
        for (held, hidden, enabled, expected) in [
            (true, false, true, 1),
            (true, false, true, 1),
            (false, false, true, 4),
            (true, true, true, 4),
            (true, false, true, 1),
            (true, false, false, 4),
            (true, false, true, 1),
        ] {
            if let Some(key) = key {
                if held {
                    world.resource_mut::<ButtonInput<KeyCode>>().press(key);
                } else {
                    world.resource_mut::<ButtonInput<KeyCode>>().release(key);
                }
            }
            if let Some(action) = controller_action {
                let mut editor = world.resource_mut::<crate::options::Editor>();
                if held {
                    editor.controller_actions.held.insert(action.into());
                } else {
                    editor.controller_actions.held.remove(action);
                }
            }
            world.resource_mut::<ViewState>().hud_hidden = hidden;
            options.preferences.effects.car_hud_slow_motion = enabled;
            crate::render::apply_options(&mut world, &options, &fields);
            let inputs = crate::input::sample_driving(
                world.resource::<ButtonInput<KeyCode>>(),
                &world.non_send::<Simulation>().bridge.bindings,
                None,
            )
            .0;
            let tick = world.non_send::<Simulation>().bridge.tick;
            crate::render::check_drive_after(&mut world, Duration::from_millis(40));
            let sim = world.non_send::<Simulation>();
            assert_eq!(sim.bridge.tick - tick, expected);
            oracle.step(&vec![inputs; expected as usize], None).unwrap();
            reverserally_game::assert_same_fields!(
                sim.bridge.world().unwrap(),
                oracle.world().unwrap()
            );
            world.resource_mut::<ButtonInput<KeyCode>>().clear();
        }
        world
            .resource_mut::<crate::options::Editor>()
            .controller_actions
            .held
            .clear();
        // Both HUD keys still request quarter speed, and releasing either one
        // keeps it until the other is released.
        world
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::KeyM);
        world
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::KeyN);
        let tick = world.non_send::<Simulation>().bridge.tick;
        crate::render::check_drive_after(&mut world, Duration::from_millis(40));
        assert_eq!(world.non_send::<Simulation>().bridge.tick - tick, 1);
        world
            .resource_mut::<ButtonInput<KeyCode>>()
            .release(KeyCode::KeyM);
        crate::render::check_drive_after(&mut world, Duration::from_millis(40));
        assert_eq!(world.non_send::<Simulation>().bridge.tick - tick, 2);
        world.resource_mut::<Flow>().phase = Phase::Paused;
        crate::render::check_drive_after(&mut world, Duration::from_millis(40));
        assert_eq!(world.non_send::<Simulation>().bridge.tick - tick, 2);
        crate::render::stop(&mut world).unwrap();
        crate::replay::verify_binary(&source, true).unwrap();
    }
}

#[test]
fn debug_control_noop_preserves_recording_prior_pause_and_focus_or_escape_releases_it() {
    use crate::{
        race_ui::{Flow, Phase},
        render::ViewState,
        simulation::Simulation,
    };
    use bevy::{input::keyboard::Key, prelude::*};
    use std::time::Duration;
    let f = Fixture::new();
    let mut world = debug_input_world(&f, true, false, true);
    // Briefing and countdown do not allow car editing.
    for phase in [
        Phase::Briefing,
        Phase::Countdown,
        Phase::Paused,
        Phase::Results,
    ] {
        world.resource_mut::<Flow>().phase = phase;
        world
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::F12);
        crate::render::check_drive_after(&mut world, Duration::ZERO);
        assert!(!world.non_send::<Simulation>().debug_control_active());
        world.resource_mut::<ButtonInput<KeyCode>>().reset_all();
    }
    world.resource_mut::<Flow>().phase = Phase::Racing;
    world.resource_mut::<ButtonInput<Key>>().press(Key::Space);
    crate::render::check_drive_after(&mut world, Duration::ZERO);
    let checkpoint = world
        .non_send_mut::<Simulation>()
        .bridge
        .checkpoint()
        .unwrap();
    let source = world.non_send::<Simulation>().log.path.clone();
    world
        .resource_mut::<ButtonInput<KeyCode>>()
        .press(KeyCode::F12);
    crate::render::check_drive_after(&mut world, Duration::ZERO);
    assert!(world.non_send::<Simulation>().debug_control_active());
    world.resource_mut::<ButtonInput<KeyCode>>().reset_all();
    crate::render::check_drive_after(&mut world, Duration::ZERO);
    assert!(world.resource::<ViewState>().debug_paused);
    assert!(world.resource::<ViewState>().sound_paused());
    assert_eq!(world.non_send::<Simulation>().log.path, source);
    assert_eq!(
        world
            .non_send_mut::<Simulation>()
            .bridge
            .checkpoint()
            .unwrap(),
        checkpoint
    );
    world.resource_mut::<ButtonInput<Key>>().press(Key::Space);
    crate::render::check_drive_after(&mut world, Duration::ZERO);
    world
        .resource_mut::<ButtonInput<KeyCode>>()
        .press(KeyCode::F12);
    crate::render::check_drive_after(&mut world, Duration::ZERO);
    let window = world
        .query_filtered::<Entity, With<Window>>()
        .single(&world)
        .unwrap();
    world.get_mut::<Window>(window).unwrap().focused = false;
    crate::render::check_drive_after(&mut world, Duration::from_millis(100));
    assert!(!world.non_send::<Simulation>().debug_control_active());
    assert_eq!(
        world
            .non_send_mut::<Simulation>()
            .bridge
            .checkpoint()
            .unwrap(),
        checkpoint
    );
    world.get_mut::<Window>(window).unwrap().focused = true;
    world.resource_mut::<ButtonInput<KeyCode>>().reset_all();
    world
        .resource_mut::<ButtonInput<KeyCode>>()
        .press(KeyCode::F12);
    crate::render::check_drive_after(&mut world, Duration::ZERO);
    world.resource_mut::<ButtonInput<Key>>().press(Key::Escape);
    crate::render::check_drive_after(&mut world, Duration::ZERO);
    assert!(!world.non_send::<Simulation>().debug_control_active());
    assert_eq!(world.resource::<Flow>().phase, Phase::Paused);
    crate::render::stop(&mut world).unwrap();
}

#[test]
fn debug_edit_diagnostic_and_binary_continuations_verify_and_repeated_edits_stay_untracked() {
    use crate::{bridge::Bridge, simulation::Simulation};
    let f = Fixture::new();
    let (bridge, ready) = Bridge::start(&f.0, json!({"roster":f.0.join("roster.json"),"track":f.0.join("test.trk"),"palette":f.0.join("test.pal"),"no_scenery":true,"laps":50})).unwrap();
    let source = f.0.join("diagnostic-source");
    let mut sim = Simulation::new(
        bridge,
        ready,
        &source,
        json!({"points":reverserally_game::settings::Points::default(),"mode":"interactive","recording":"legacy"}),
        None,
        Some(50),
    )
    .unwrap();
    let mut held = [0; crate::bridge::MAX_PLAYERS];
    held[0] = 50;
    sim.arm_start(held);
    sim.begin_debug_control().unwrap();
    sim.edit_debug_car(0, [1., 0., 0.], [0., 0.], None).unwrap();
    sim.end_debug_control().unwrap();
    sim.advance(1, [[0; 4]; crate::bridge::MAX_PLAYERS])
        .unwrap();
    assert_eq!(sim.bridge.world().unwrap().cars[0].state.raw[1], 49);
    sim.advance(19, [[0; 4]; crate::bridge::MAX_PLAYERS])
        .unwrap();
    for step in 0..2 {
        let tick = sim.bridge.world().unwrap().tick;
        let race = json!(sim.race);
        sim.begin_debug_control().unwrap();
        sim.edit_debug_car(0, [1., 1., 1.], [0.1, 0.2], Some(5.))
            .unwrap();
        let edited = sim.bridge.world().unwrap().fields();
        sim.end_debug_control().unwrap();
        assert_eq!(sim.bridge.world().unwrap().fields(), edited);
        assert_eq!(json!(sim.race), race);
        assert_eq!(sim.bridge.tick, 0);
        assert_eq!(sim.log.launch.metadata.source_tick, tick);
        let path = sim.log.path.clone();
        sim.advance(15, [[0; 4]; crate::bridge::MAX_PLAYERS])
            .unwrap();
        assert!(sim.log.settings.statistics_untracked);
        if step == 1 {
            sim.finish("completed", None).unwrap();
            crate::replay::verify(&path, false).unwrap();
            let mut reader =
                reverserally_game::recording::Reader::open(&f.0.join("autosave.rrr")).unwrap();
            reader.seek(15).unwrap();
            let restored = reverserally_game::session::Session::from_checkpoint(
                reader.continuation().unwrap(),
                &json!({}),
            )
            .unwrap();
            reverserally_game::assert_same_fields!(restored.world, sim.bridge.world().unwrap());
        }
    }
}

#[test]
fn disabled_live_rewind_retains_no_history_and_r_does_not_start_transport() {
    use crate::{
        race_ui::{Flow, Phase},
        simulation::Simulation,
    };
    use bevy::prelude::*;
    for racing in [true, false] {
        let f = Fixture::new();
        let mut world = rewind_input_world(&f, racing, false);
        world.resource_mut::<Flow>().phase = Phase::Racing;
        world
            .non_send_mut::<Simulation>()
            .advance(20, [[0; 4]; crate::bridge::MAX_PLAYERS])
            .unwrap();
        assert!(world.non_send::<Simulation>().rewind_range().is_none());
        assert!(world.non_send::<Simulation>().rewind_memory().is_none());
        let checkpoint = world
            .non_send_mut::<Simulation>()
            .bridge
            .checkpoint()
            .unwrap();
        world
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::KeyR);
        crate::render::check_drive_after(&mut world, std::time::Duration::ZERO);
        assert!(!world.non_send::<Simulation>().rewinding());
        assert!(world.non_send::<Simulation>().rewind_error.is_none());
        assert_eq!(world.resource::<Flow>().phase, Phase::Racing);
        assert_eq!(
            world
                .non_send_mut::<Simulation>()
                .bridge
                .checkpoint()
                .unwrap(),
            checkpoint
        );
        world.resource_mut::<ButtonInput<KeyCode>>().reset_all();
        world
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::ShiftLeft);
        world
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::KeyR);
        crate::render::check_drive_after(&mut world, std::time::Duration::ZERO);
        assert!(world.non_send::<Simulation>().rewind_range().is_none());
        assert_eq!(
            world.non_send::<Simulation>().bridge.world().unwrap().tick,
            20
        );
        assert_eq!(
            world
                .non_send_mut::<Simulation>()
                .bridge
                .checkpoint()
                .unwrap(),
            checkpoint
        );
        crate::render::stop(&mut world).unwrap();
    }
}

#[test]
fn delayed_rewind_resume_shows_banner_and_opens_the_gate_without_more_lights() {
    use crate::{
        race_ui::{Flow, Phase},
        simulation::Simulation,
    };
    use bevy::ecs::system::RunSystemOnce;
    let fixture = Fixture::new();
    let mut world = rewind_input_world(&fixture, true, true);
    world.resource_mut::<Flow>().phase = Phase::Racing;
    {
        let mut sim = world.non_send_mut::<Simulation>();
        sim.advance(8, [[1, 0, 0, 0]; crate::bridge::MAX_PLAYERS])
            .unwrap();
        sim.begin_rewind().unwrap();
        sim.seek_rewind(4).unwrap();
        sim.release_rewind(true, Some(&fixture.0.join("delayed.rrr")))
            .unwrap();
    }
    crate::render::check_drive_after(&mut world, Duration::ZERO);
    // Force the deadline before polling the worker, independent of machine speed.
    assert!(
        !world
            .resource_mut::<Flow>()
            .update_ready(2.1, true, false, false)
    );
    world.run_system_once(crate::race_ui::paint).unwrap();
    assert!(
        world
            .query::<&crate::ui_theme::Notice>()
            .iter(&world)
            .any(|text| text.0 == "Resuming...")
    );
    let deadline = std::time::Instant::now() + Duration::from_secs(10);
    while !world.non_send::<Simulation>().rewind_resume_ready() {
        assert!(std::time::Instant::now() < deadline);
        world
            .non_send_mut::<Simulation>()
            .poll_rewind_resume()
            .unwrap();
        std::thread::yield_now();
    }
    crate::render::check_drive_after(&mut world, Duration::ZERO);
    assert_eq!(world.resource::<Flow>().phase, Phase::Racing);
    assert_eq!(world.resource::<Flow>().lit_lights(), 0);
    assert!(!world.non_send::<Simulation>().rewind_resume_pending());
    assert_eq!(
        world.non_send::<Simulation>().bridge.world().unwrap().tick,
        4
    );
    assert!(world.resource::<Flow>().replay_status.is_empty());
    world.run_system_once(crate::race_ui::paint).unwrap();
    assert!(
        !world
            .query::<&crate::ui_theme::Notice>()
            .iter(&world)
            .any(|text| text.0 == "Resuming...")
    );
}

#[test]
fn r_transport_starts_lights_in_the_enter_frame() {
    use crate::{
        race_ui::{Flow, Phase},
        simulation::Simulation,
    };
    use bevy::{input::keyboard::Key, prelude::*};
    use std::time::{Duration, Instant};
    let f = Fixture::new();
    let mut world = rewind_input_world(&f, true, true);
    assert_eq!(
        world.non_send::<Simulation>().rewind_range().unwrap(),
        0..=0
    );
    let input = [[1, 0, 0, 0]; crate::bridge::MAX_PLAYERS];
    let schema = reverserally_game::recording::Schema::new(
        world.non_send::<Simulation>().bridge.world().unwrap(),
    );
    let mut expected = Vec::new();
    for _ in 0..160 {
        let mut sim = world.non_send_mut::<Simulation>();
        sim.advance(1, input).unwrap();
        expected.push(
            schema
                .capture(
                    sim.bridge.world().unwrap(),
                    &crate::race::recording::capture(&sim.race).unwrap(),
                )
                .unwrap(),
        );
    }
    world
        .resource_mut::<ButtonInput<KeyCode>>()
        .press(KeyCode::KeyR);
    crate::render::check_drive_after(&mut world, Duration::ZERO);
    assert!(
        !world.non_send::<Simulation>().rewinding(),
        "Briefing blocks R"
    );
    world.resource_mut::<ButtonInput<KeyCode>>().reset_all();
    world.resource_mut::<Flow>().phase = Phase::Racing;
    world
        .resource_mut::<ButtonInput<KeyCode>>()
        .press(KeyCode::KeyR);
    crate::render::check_drive_after(&mut world, Duration::ZERO);
    assert!(world.non_send::<Simulation>().rewinding());
    assert_eq!(
        world.non_send::<Simulation>().bridge.world().unwrap().tick,
        160
    );
    world.resource_mut::<ButtonInput<KeyCode>>().clear();
    for _ in 0..10 {
        crate::render::check_drive_after(&mut world, Duration::from_millis(80));
    }
    assert_eq!(world.non_send::<Simulation>().bridge.tick, 80);
    assert!(
        world
            .resource::<ButtonInput<KeyCode>>()
            .pressed(KeyCode::KeyR)
    );
    world
        .resource_mut::<ButtonInput<KeyCode>>()
        .release(KeyCode::KeyR);
    crate::render::check_drive_after(&mut world, Duration::ZERO);
    assert!(world.non_send::<Simulation>().rewinding());
    assert!(!world.non_send::<Simulation>().rewind_resume_pending());
    // Frame scheduling can add wall time while transport is playing. Select
    // the continuation point explicitly rather than depending on that overhead.
    world.resource_mut::<crate::replay_ui::Controls>().action =
        Some(crate::replay_ui::Action::Seek(80));
    crate::render::check_drive_after(&mut world, Duration::ZERO);
    assert!(
        world
            .resource::<crate::replay_ui::Controls>()
            .live
            .unwrap()
            .paused
    );
    crate::render::check_drive_after(&mut world, Duration::from_millis(100));
    assert_eq!(world.non_send::<Simulation>().rewind_tick(), Some(80));
    world.resource_mut::<ButtonInput<Key>>().press(Key::Enter);
    crate::render::check_drive_after(&mut world, Duration::ZERO);
    assert!(world.non_send::<Simulation>().rewind_resume_pending());
    assert_eq!(world.resource::<Flow>().phase, Phase::Countdown);
    assert_eq!(
        world.resource::<Flow>().lit_lights(),
        1,
        "Lights must start in the Enter frame"
    );
    let deadline = Instant::now() + Duration::from_secs(10);
    while !world.non_send::<Simulation>().rewind_resume_ready() {
        assert!(Instant::now() < deadline);
        crate::render::check_drive_after(&mut world, Duration::ZERO);
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(world.non_send::<Simulation>().bridge.tick, 0);
    assert!(
        world
            .non_send::<Simulation>()
            .log
            .settings
            .statistics_untracked
    );
    assert!(
        world
            .non_send::<Simulation>()
            .log
            .settings
            .profile_race_id
            .is_none()
    );
    assert_eq!(
        world.non_send::<Simulation>().bridge.world().unwrap().tick,
        80
    );
    crate::render::check_drive_after(&mut world, Duration::from_millis(2090));
    assert_eq!(world.resource::<Flow>().lit_lights(), 3);
    assert_eq!(world.non_send::<Simulation>().bridge.tick, 0);
    crate::render::check_drive_after(&mut world, Duration::from_millis(20));
    assert_eq!(world.resource::<Flow>().phase, Phase::Racing);
    assert_eq!(world.non_send::<Simulation>().bridge.tick, 0);
    {
        let mut sim = world.non_send_mut::<Simulation>();
        sim.advance(1, input).unwrap();
        assert_eq!(
            schema
                .capture(
                    sim.bridge.world().unwrap(),
                    &crate::race::recording::capture(&sim.race).unwrap()
                )
                .unwrap(),
            expected[80]
        );
    }
    // A second R tap keeps transport active, even before moving a tick.
    let checkpoint = world
        .non_send_mut::<Simulation>()
        .bridge
        .checkpoint()
        .unwrap();
    world.resource_mut::<ButtonInput<KeyCode>>().reset_all();
    world
        .resource_mut::<ButtonInput<KeyCode>>()
        .press(KeyCode::KeyR);
    crate::render::check_drive_after(&mut world, Duration::ZERO);
    world
        .resource_mut::<ButtonInput<KeyCode>>()
        .release(KeyCode::KeyR);
    crate::render::check_drive_after(&mut world, Duration::ZERO);
    assert!(world.non_send::<Simulation>().rewinding());
    assert!(!world.non_send::<Simulation>().rewind_resume_pending());
    assert_eq!(world.resource::<Flow>().phase, Phase::Racing);
    crate::render::check_drive_after(&mut world, Duration::from_millis(80));
    world.resource_mut::<ButtonInput<Key>>().press(Key::Escape);
    crate::render::check_drive_after(&mut world, Duration::ZERO);
    assert_eq!(
        world
            .non_send_mut::<Simulation>()
            .bridge
            .checkpoint()
            .unwrap(),
        checkpoint
    );
    assert_eq!(world.resource::<Flow>().phase, Phase::Paused);
    world.resource_mut::<Flow>().action = Some(crate::race_ui::Action::Resume);
    crate::render::check_drive_after(&mut world, Duration::ZERO);
    crate::render::check_drive_after(&mut world, Duration::from_millis(2100));
    assert_eq!(world.resource::<Flow>().phase, Phase::Racing);
    {
        let mut sim = world.non_send_mut::<Simulation>();
        sim.advance(1, input).unwrap();
        assert_eq!(
            schema
                .capture(
                    sim.bridge.world().unwrap(),
                    &crate::race::recording::capture(&sim.race).unwrap()
                )
                .unwrap(),
            expected[81],
            "Esc cancellation after a branch must allow the next live tick"
        );
    }
    world.resource_mut::<ButtonInput<Key>>().press(Key::Escape);
    crate::render::check_drive_after(&mut world, Duration::ZERO);
    assert_eq!(world.resource::<Flow>().phase, Phase::Paused);
    world.resource_mut::<Flow>().action = Some(crate::race_ui::Action::Restart);
    crate::render::check_drive_after(&mut world, Duration::ZERO);
    assert_eq!(
        world.non_send::<Simulation>().bridge.world().unwrap().tick,
        0
    );
    // Live rewind preserves the original race start for a fresh restart.
    assert_eq!(world.non_send::<Simulation>().bridge.tick, 0);
    assert_eq!(
        world.non_send::<Simulation>().rewind_range().unwrap(),
        0..=0
    );
    assert_eq!(world.resource::<Flow>().phase, Phase::Briefing);
    crate::render::stop(&mut world).unwrap();
}

#[test]
fn live_r_transport_controls_focus_and_ignores_shift_r_in_race_and_practice() {
    use crate::{
        race_ui::{Flow, Phase},
        simulation::Simulation,
    };
    use bevy::{input::keyboard::Key, prelude::*};
    use std::time::Duration;
    for racing in [true, false] {
        let f = Fixture::new();
        let mut world = rewind_input_world(&f, racing, true);
        world.resource_mut::<Flow>().phase = Phase::Racing;
        world
            .non_send_mut::<Simulation>()
            .advance(20, [[0; 4]; crate::bridge::MAX_PLAYERS])
            .unwrap();
        let checkpoint = world
            .non_send_mut::<Simulation>()
            .bridge
            .checkpoint()
            .unwrap();
        let schema = reverserally_game::recording::Schema::new(
            world.non_send::<Simulation>().bridge.world().unwrap(),
        );
        let native_image = schema
            .capture(
                world.non_send::<Simulation>().bridge.world().unwrap(),
                &serde_json::Value::Null,
            )
            .unwrap();
        world
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::KeyR);
        crate::render::check_drive_after(&mut world, Duration::ZERO);
        world.resource_mut::<ButtonInput<KeyCode>>().clear();
        for _ in 0..3 {
            crate::render::check_drive_after(&mut world, Duration::from_millis(80));
        }
        assert_eq!(world.non_send::<Simulation>().bridge.tick, 0);
        crate::render::check_drive_after(&mut world, Duration::from_millis(100));
        assert_eq!(
            world.non_send::<Simulation>().bridge.tick,
            0,
            "Oldest state holds"
        );
        let window = world
            .query::<Entity>()
            .iter(&world)
            .find(|&e| world.get::<Window>(e).is_some())
            .unwrap();
        world.get_mut::<Window>(window).unwrap().focused = false;
        crate::render::check_drive_after(&mut world, Duration::ZERO);
        assert!(world.non_send::<Simulation>().rewinding());
        assert!(
            world
                .resource::<crate::replay_ui::Controls>()
                .live
                .unwrap()
                .paused
        );
        world.get_mut::<Window>(window).unwrap().focused = true;
        crate::render::check_drive_after(&mut world, Duration::from_millis(100));
        assert_eq!(world.non_send::<Simulation>().rewind_tick(), Some(0));
        let command = |world: &mut World, action| {
            let key = match action {
                crate::replay_ui::Action::Reverse => Some(Key::ArrowLeft),
                crate::replay_ui::Action::Forward => Some(Key::ArrowRight),
                crate::replay_ui::Action::Slower => Some(Key::ArrowDown),
                crate::replay_ui::Action::Faster => Some(Key::ArrowUp),
                crate::replay_ui::Action::StepBack => Some(Key::Character(",".into())),
                crate::replay_ui::Action::StepForward => Some(Key::Character(".".into())),
                crate::replay_ui::Action::Play => Some(Key::Space),
                crate::replay_ui::Action::Start => Some(Key::Home),
                crate::replay_ui::Action::End => Some(Key::End),
                _ => None,
            };
            if let Some(key) = key {
                world.resource_mut::<ButtonInput<Key>>().press(key);
            } else {
                world.resource_mut::<crate::replay_ui::Controls>().action = Some(action);
            }
            crate::render::check_drive_after(world, Duration::ZERO);
        };
        use crate::replay_ui::Action as A;
        command(&mut world, A::Forward);
        assert_eq!(
            world
                .resource::<crate::replay_ui::Controls>()
                .live
                .unwrap()
                .speed,
            1.
        );
        command(&mut world, A::Forward);
        assert_eq!(
            world
                .resource::<crate::replay_ui::Controls>()
                .live
                .unwrap()
                .speed,
            1.25
        );
        command(&mut world, A::Slower);
        command(&mut world, A::Faster);
        assert_eq!(
            world
                .resource::<crate::replay_ui::Controls>()
                .live
                .unwrap()
                .speed,
            1.25
        );
        for _ in 0..3 {
            crate::render::check_drive_after(&mut world, Duration::from_millis(80));
        }
        assert_eq!(world.non_send::<Simulation>().rewind_tick(), Some(20));
        assert!(
            world
                .resource::<crate::replay_ui::Controls>()
                .live
                .unwrap()
                .paused
        );
        command(&mut world, A::StepBack);
        assert_eq!(world.non_send::<Simulation>().rewind_tick(), Some(19));
        command(&mut world, A::StepForward);
        assert_eq!(world.non_send::<Simulation>().rewind_tick(), Some(20));
        command(&mut world, A::Seek(7));
        assert_eq!(world.non_send::<Simulation>().rewind_tick(), Some(7));
        command(&mut world, A::Reverse);
        assert_eq!(
            world
                .resource::<crate::replay_ui::Controls>()
                .live
                .unwrap()
                .speed,
            -1.
        );
        command(&mut world, A::Reverse);
        assert_eq!(
            world
                .resource::<crate::replay_ui::Controls>()
                .live
                .unwrap()
                .speed,
            -1.25
        );
        command(&mut world, A::Play);
        assert!(
            world
                .resource::<crate::replay_ui::Controls>()
                .live
                .unwrap()
                .paused
        );
        command(&mut world, A::End);
        assert_eq!(world.non_send::<Simulation>().rewind_tick(), Some(20));
        assert!(
            world
                .resource::<crate::replay_ui::Controls>()
                .live
                .unwrap()
                .paused
        );
        command(&mut world, A::Start);
        assert_eq!(world.non_send::<Simulation>().rewind_tick(), Some(0));
        assert_eq!(
            schema
                .capture(
                    world.non_send::<Simulation>().bridge.world().unwrap(),
                    &serde_json::Value::Null
                )
                .unwrap(),
            native_image,
            "Transport never integrates physics"
        );
        world.resource_mut::<ButtonInput<Key>>().press(Key::Escape);
        crate::render::check_drive_after(&mut world, Duration::ZERO);
        assert!(!world.non_send::<Simulation>().rewinding());
        assert_eq!(
            world
                .non_send_mut::<Simulation>()
                .bridge
                .checkpoint()
                .unwrap(),
            checkpoint
        );
        world.resource_mut::<Flow>().phase = Phase::Racing;
        world.resource_mut::<ButtonInput<KeyCode>>().reset_all();
        world
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::ShiftLeft);
        world
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::KeyR);
        crate::render::check_drive_after(&mut world, Duration::ZERO);
        assert!(!world.non_send::<Simulation>().rewinding());
        assert_eq!(
            world.non_send::<Simulation>().bridge.world().unwrap().tick,
            20
        );
        assert_eq!(
            world
                .non_send_mut::<Simulation>()
                .bridge
                .checkpoint()
                .unwrap(),
            checkpoint
        );
        crate::render::stop(&mut world).unwrap();
    }
}

fn rewind_fixture(f: &Fixture) -> crate::simulation::Simulation {
    rewind_fixture_with_rules(f, false, false)
}

fn rewind_fixture_with_rules(
    f: &Fixture,
    reverse_track: bool,
    qualifying: bool,
) -> crate::simulation::Simulation {
    if qualifying {
        f.qualifying_route(false);
    }
    let length = qualifying.then_some(reverserally_game::settings::QualifyingLength {
        distance: reverserally_game::settings::QualifyingDistance::Laps,
        length: 50,
    });
    let (bridge,ready) = crate::bridge::Bridge::start(&f.0,json!({"roster":f.0.join("roster.json"),"track":f.0.join("test.trk"),"palette":f.0.join("test.pal"),"no_scenery":true,"laps":(!qualifying).then_some(50),"reverse_track":reverse_track,"qualifying":length})).unwrap();
    let mut sim = crate::simulation::Simulation::new(
        bridge,
        ready,
        &f.0.join("rewind-source.rrr"),
        json!({"points":reverserally_game::settings::Points::default(),"recording":"rrr","diagnostic_replay":true,"mode":"headless",
            "lap_database_path":f.0.join(reverserally_game::lap_database::FILE_NAME)}),
        None,
        Some(50),
    )
    .unwrap();
    sim.enable_rewind(reverserally_game::recording::rewind::Config::seconds(1))
        .unwrap();
    sim
}

#[test]
fn rewind_without_disk_recording_captures_exact_world_and_race() {
    let f = Fixture::new();
    let mut sim = rewind_fixture(&f);
    sim.abort_recording();
    let input = [[1, 0, 0, 0]; crate::bridge::MAX_PLAYERS];
    let mut expected = Vec::new();
    for _ in 0..40 {
        sim.advance(1, input).unwrap();
        expected.push(sim.current);
    }
    assert!(sim.rewind_error.is_none(), "{:?}", sim.rewind_error);
    let before = sim.bridge.checkpoint().unwrap();
    let race = crate::race::recording::capture(&sim.race).unwrap();
    sim.begin_rewind().unwrap();
    for tick in [20, 40, 1, 30] {
        sim.seek_rewind(tick).unwrap();
        assert_eq!(sim.current, expected[tick as usize - 1]);
    }
    sim.cancel_rewind().unwrap();
    assert_eq!(sim.bridge.checkpoint().unwrap(), before);
    assert_eq!(crate::race::recording::capture(&sim.race).unwrap(), race);
    assert!(sim.rewind_error.is_none(), "{:?}", sim.rewind_error);
}

#[test]
fn unpaced_interactive_tick_runs_record_every_state_with_backpressure() {
    let f = Fixture::new();
    let mut sim = rewind_fixture(&f);
    sim.log.settings.mode = crate::simulation::RunMode::Interactive;
    sim.advance(1000, [[1, 0, 0, 0]; crate::bridge::MAX_PLAYERS])
        .unwrap();
    sim.finish("completed", None).unwrap();
    assert!(sim.recording_error.is_none(), "{:?}", sim.recording_error);
    let reader =
        reverserally_game::recording::Reader::open(&f.0.join("rewind-source.rrr")).unwrap();
    assert_eq!(reader.ticks, 1000);
    crate::replay::verify_binary(&f.0.join("rewind-source.rrr"), true).unwrap();
}

fn await_rewind(sim: &mut crate::simulation::Simulation) -> anyhow::Result<()> {
    let mut result = Ok(());
    let finished = wait_until(|| match sim.poll_rewind_resume() {
        Ok(poll) => poll != crate::simulation::ResumePoll::Preparing,
        Err(error) => {
            result = Err(error);
            true
        }
    });
    assert!(finished, "Rewind continuation did not finish");
    result
}

// Independent cases let nextest schedule the same coverage without one long tail.
#[test]
fn pause_restart_after_repeated_rewinds_restores_launch_world_and_fresh_session_race() {
    pause_restart_after_repeated_rewinds_restores_launch_world_and_fresh_session_case("race");
}

#[test]
fn pause_restart_after_repeated_rewinds_restores_launch_world_and_fresh_session_practice() {
    pause_restart_after_repeated_rewinds_restores_launch_world_and_fresh_session_case("practice");
}

#[test]
fn pause_restart_after_repeated_rewinds_restores_launch_world_and_fresh_session_hotlap() {
    pause_restart_after_repeated_rewinds_restores_launch_world_and_fresh_session_case("hotlap");
}

#[test]
fn pause_restart_after_repeated_rewinds_restores_launch_world_and_fresh_session_qualifying_laps() {
    pause_restart_after_repeated_rewinds_restores_launch_world_and_fresh_session_case(
        "qualifying_laps",
    );
}

#[test]
fn pause_restart_after_repeated_rewinds_restores_launch_world_and_fresh_session_qualifying_minutes()
{
    pause_restart_after_repeated_rewinds_restores_launch_world_and_fresh_session_case(
        "qualifying_minutes",
    );
}

fn pause_restart_after_repeated_rewinds_restores_launch_world_and_fresh_session_case(mode: &str) {
    use crate::{race_ui::Phase, simulation::Simulation};
    use bevy::prelude::*;
    use bevy::{ecs::system::RunSystemOnce, input::keyboard::Key};
    use reverserally_game::recording::{Reader, Schema};
    use std::time::Duration;

    let f = Fixture::new();
    let qualifying = mode.starts_with("qualifying");
    let game = reverserally_game::settings::Game {
        qualifying: reverserally_game::settings::QualifyingSettings {
            distance: if mode == "qualifying_minutes" {
                QualifyingDistance::Minutes
            } else {
                QualifyingDistance::Laps
            },
            laps: if qualifying { 50 } else { 0 },
            minutes: if qualifying { 1 } else { 0 },
            ..default()
        },
        ..default()
    };
    let mut world = control_input_world_with_game(
        &f,
        mode == "race" || qualifying,
        true,
        mode == "hotlap",
        false,
        2.,
        game,
    );
    assert_eq!(
        world
            .non_send::<Simulation>()
            .race
            .as_ref()
            .is_some_and(|race| race.qualifying),
        qualifying,
    );
    assert_eq!(
        world
            .non_send::<Simulation>()
            .bridge
            .world()
            .unwrap()
            .hotlap,
        mode == "hotlap" || qualifying,
    );
    world
        .non_send_mut::<Simulation>()
        .enable_rewind(reverserally_game::recording::rewind::Config::seconds(1))
        .unwrap();
    let schema = Schema::new(world.non_send::<Simulation>().bridge.world().unwrap());
    let capture = |sim: &Simulation| {
        schema
            .capture(
                sim.bridge.world().unwrap(),
                &crate::race::recording::capture(&sim.race).unwrap(),
            )
            .unwrap()
    };
    let original = capture(world.non_send::<Simulation>());
    let original_checkpoint = world
        .non_send_mut::<Simulation>()
        .bridge
        .checkpoint()
        .unwrap();
    let original_physics = world.non_send::<Simulation>().log.launch.metadata.clone();
    let input = [[1, 0, 1, 0]; crate::bridge::MAX_PLAYERS];
    for (restart, keep) in [true, false].into_iter().enumerate() {
        let session_id = world
            .non_send::<Simulation>()
            .log
            .settings
            .session_id
            .clone();
        world.resource_mut::<crate::race_ui::Flow>().phase = Phase::Racing;
        {
            let mut sim = world.non_send_mut::<Simulation>();
            sim.advance(160, input).unwrap();
            for tick in [80, 70] {
                sim.begin_rewind().unwrap();
                sim.seek_rewind(tick).unwrap();
                sim.release_rewind(keep, None).unwrap();
                await_rewind(&mut sim).unwrap();
                sim.complete_rewind_resume().unwrap();
                sim.advance(10, input).unwrap();
            }
            assert_ne!(capture(&sim), original);
        }
        world.resource_mut::<ButtonInput<Key>>().press(Key::Escape);
        crate::render::check_drive_after(&mut world, Duration::ZERO);
        assert_eq!(
            world.resource::<crate::race_ui::Flow>().phase,
            Phase::Paused
        );
        world.resource_mut::<crate::race_ui::Flow>().action =
            Some(crate::race_ui::Action::RequestRestart);
        crate::render::check_drive_after(&mut world, Duration::ZERO);
        assert_eq!(
            world.resource::<crate::race_ui::Flow>().confirmation,
            Some(crate::race_ui::Action::Restart)
        );
        let continued = capture(world.non_send::<Simulation>());
        world.resource_mut::<ButtonInput<Key>>().press(Key::Escape);
        world
            .run_system_once(crate::race_ui::pause_keyboard)
            .unwrap();
        crate::render::check_drive_after(&mut world, Duration::ZERO);
        assert_eq!(world.resource::<crate::race_ui::Flow>().confirmation, None);
        assert_eq!(
            world.resource::<crate::race_ui::Flow>().phase,
            Phase::Paused
        );
        assert_eq!(capture(world.non_send::<Simulation>()), continued);
        if mode == "practice" {
            world.resource_mut::<crate::race_ui::Flow>().action =
                Some(crate::race_ui::Action::Resume);
            crate::render::check_drive_after(&mut world, Duration::ZERO);
            assert_eq!(
                world.resource::<crate::race_ui::Flow>().phase,
                Phase::Racing
            );
            assert_eq!(capture(world.non_send::<Simulation>()), continued);
            world.resource_mut::<ButtonInput<Key>>().press(Key::Escape);
            crate::render::check_drive_after(&mut world, Duration::ZERO);
        }
        world.resource_mut::<crate::race_ui::Flow>().action =
            Some(crate::race_ui::Action::RequestRestart);
        crate::render::check_drive_after(&mut world, Duration::ZERO);
        assert_eq!(
            world.resource::<crate::race_ui::Flow>().confirmation,
            Some(crate::race_ui::Action::Restart)
        );
        world.resource_mut::<ButtonInput<Key>>().press(Key::Enter);
        world
            .run_system_once(crate::race_ui::pause_keyboard)
            .unwrap();
        crate::render::check_drive_after(&mut world, Duration::ZERO);
        let mut sim = world.non_send_mut::<Simulation>();
        assert_eq!(capture(&sim), original);
        assert_eq!(sim.bridge.checkpoint().unwrap(), original_checkpoint);
        assert_eq!(sim.log.launch.metadata, original_physics);
        assert!(sim.log.settings.resumed_from.is_none());
        assert!(!sim.log.settings.statistics_untracked);
        assert_ne!(sim.log.settings.session_id, session_id);
        assert_eq!(sim.bridge.tick, 0);
        assert_eq!(sim.rewind_range().unwrap(), 0..=0);
        assert!(sim.recording_error.is_none(), "{:?}", sim.recording_error);
        sim.advance(10, input).unwrap();
        let replay_path = f.0.join(format!("restart-{restart}.rrr"));
        sim.save_replay(&replay_path)
            .unwrap()
            .recv()
            .unwrap()
            .unwrap();
        let mut reader = Reader::open(&replay_path).unwrap();
        assert_eq!(reader.ticks, 10);
        reader.seek(0).unwrap();
        assert_eq!(reader.image, original);
        crate::replay::verify_binary(&replay_path, true).unwrap();
    }
    crate::render::stop(&mut world).unwrap();
}

#[test]
fn live_rewind_cancel_and_repeat_branches_preserve_exact_world_race_and_recordings() {
    for (keep, reverse_track, qualifying) in [
        (true, false, false),
        (false, false, false),
        (true, true, true),
        (false, true, true),
    ] {
        let f = Fixture::new();
        let mut sim = rewind_fixture_with_rules(&f, reverse_track, qualifying);
        assert_eq!(sim.race.as_ref().unwrap().qualifying, qualifying);
        let schema = reverserally_game::recording::Schema::new(sim.bridge.world().unwrap());
        let input = [[1, 0, 0, 0]; crate::bridge::MAX_PLAYERS];
        let mut expected = Vec::new();
        for _ in 0..160 {
            sim.advance(1, input).unwrap();
            expected.push(reverserally_game::assets::sha256(
                &schema
                    .capture(
                        sim.bridge.world().unwrap(),
                        &crate::race::recording::capture(&sim.race).unwrap(),
                    )
                    .unwrap(),
            ));
        }
        assert_eq!(sim.rewind_range().unwrap(), 60..=160);
        sim.bridge.bindings[0][0] = "KeyU".into();
        sim.bridge.recovery_bindings[0] = Some("KeyY".into());
        let before = sim.bridge.checkpoint().unwrap();
        sim.begin_rewind().unwrap();
        assert!(sim.seek_rewind(59).is_err());
        sim.advance_rewind(0.04, 1.).unwrap();
        assert_eq!(sim.bridge.tick, 156);
        assert_eq!(sim.bridge.world().unwrap().tick, 160);
        assert!(sim.advance(1, input).is_err());
        sim.cancel_rewind().unwrap();
        assert_eq!(sim.bridge.checkpoint().unwrap(), before);
        for (iteration, tick) in [80, 70].into_iter().enumerate() {
            sim.begin_rewind().unwrap();
            sim.seek_rewind(tick).unwrap();
            let destination = f.0.join(format!("branch-{iteration}.rrr"));
            sim.release_rewind(keep, keep.then_some(destination.as_path()))
                .unwrap();
            assert!(sim.complete_rewind_resume().is_err());
            assert!(sim.advance(1, input).is_err());
            await_rewind(&mut sim).unwrap();
            assert_eq!(sim.bridge.bindings[0][0], "KeyU");
            assert_eq!(sim.bridge.recovery_bindings[0].as_deref(), Some("KeyY"));
            assert!(
                sim.lap_database_error.is_none(),
                "{:?}",
                sim.lap_database_error
            );
            let db =
                rusqlite::Connection::open(f.0.join(reverserally_game::lap_database::FILE_NAME))
                    .unwrap();
            assert_eq!(
                db.query_row("SELECT COUNT(*) FROM sessions", [], |r| r.get::<_, u32>(0))
                    .unwrap(),
                1
            );
            drop(db);
            assert!(
                sim.advance(1, input).is_err(),
                "Prepared world must still wait for GO"
            );
            assert_eq!(sim.bridge.tick, 0);
            assert_eq!(sim.bridge.world().unwrap().tick, tick);
            assert_eq!(sim.race.as_ref().unwrap().elapsed_ticks, tick);
            assert_eq!(*sim.rewind_range().unwrap().end(), tick);
            sim.complete_rewind_resume().unwrap();
            assert_eq!(
                reverserally_game::assets::sha256(
                    &schema
                        .capture(
                            sim.bridge.world().unwrap(),
                            &crate::race::recording::capture(&sim.race).unwrap()
                        )
                        .unwrap()
                ),
                expected[(tick - 1) as usize]
            );
            let before = sim.bridge.checkpoint().unwrap();
            for selected in [tick, tick - 10] {
                sim.begin_rewind().unwrap();
                sim.seek_rewind(selected).unwrap();
                sim.cancel_rewind().unwrap();
                assert_eq!(sim.bridge.tick, 0);
                assert_eq!(sim.bridge.checkpoint().unwrap(), before);
            }
            for step in 1..=10 {
                sim.advance(1, input).unwrap();
                assert_eq!(
                    reverserally_game::assets::sha256(
                        &schema
                            .capture(
                                sim.bridge.world().unwrap(),
                                &crate::race::recording::capture(&sim.race).unwrap()
                            )
                            .unwrap()
                    ),
                    expected[(tick + step - 1) as usize]
                );
            }
        }
        sim.finish("completed", None).unwrap();
        assert!(sim.recording_error.is_none());
        let source =
            reverserally_game::recording::Reader::open(&f.0.join("rewind-source.rrr")).unwrap();
        assert_eq!(source.ticks, 160);
        for path in if keep {
            vec![f.0.join("branch-0.rrr"), f.0.join("branch-1.rrr")]
        } else {
            vec![f.0.join("autosave.rrr")]
        } {
            crate::replay::verify_binary(&path, true).unwrap();
        }
    }
}

#[test]
fn live_rewind_after_moving_a_cone_resumes_and_keeps_recording() {
    use reverserally_game::recording::{Prefix, Reader, Schema};
    for keep in [true, false] {
        // A cone at track coordinates (516, 512), just ahead of the human grid slot.
        let f = Fixture::with_objects(&[[36, 0, 4, 2, 0, 2, 0, 0]]);
        let mut sim = rewind_fixture(&f);
        let schema = Schema::new(sim.bridge.world().unwrap());
        let capture = |sim: &crate::simulation::Simulation| {
            schema
                .capture(
                    sim.bridge.world().unwrap(),
                    &crate::race::recording::capture(&sim.race).unwrap(),
                )
                .unwrap()
        };
        let input = [[1, 0, 0, 0]; crate::bridge::MAX_PLAYERS];
        sim.advance(400, input).unwrap();
        let selected = capture(&sim);
        assert!(
            schema.value() != Schema::new(sim.bridge.world().unwrap()).value(),
            "The cone must move before the selected rewind point"
        );
        sim.advance(20, input).unwrap();
        let future = capture(&sim);
        let mut paths = vec![f.0.join("rewind-source.rrr")];
        for iteration in 0..2 {
            sim.begin_rewind().unwrap();
            sim.seek_rewind(400).unwrap();
            let destination = f.0.join(format!("cone-branch-{iteration}.rrr"));
            sim.release_rewind(keep, keep.then_some(destination.as_path()))
                .unwrap();
            await_rewind(&mut sim).unwrap();
            sim.complete_rewind_resume().unwrap();
            assert_eq!(capture(&sim), selected);
            sim.advance(20, input).unwrap();
            assert_eq!(capture(&sim), future);
            assert!(sim.recording_error.is_none(), "{:?}", sim.recording_error);
            if keep {
                paths.push(destination);
            }
        }
        sim.finish("completed", None).unwrap();
        assert!(sim.recording_error.is_none(), "{:?}", sim.recording_error);
        if !keep {
            paths.push(f.0.join("autosave.rrr"));
        }
        for path in paths {
            crate::replay::verify_binary(&path, true).unwrap();
            let mut reader = Reader::open(&path).unwrap();
            assert_eq!(reader.header["schema"], schema.value());
            reader.seek(400).unwrap();
            assert_eq!(reader.image, selected);
        }
        // Continuation still rejects a different world or race at the join.
        let prefix = Prefix::open(&f.0.join("rewind-source.rrr"), 420, future).unwrap();
        let world = sim.bridge.world().unwrap();
        assert!(
            prefix
                .continuation_schema(|schema| crate::race::recording::image(
                    schema, world, &sim.race
                ))
                .is_ok()
        );
        assert!(
            prefix
                .continuation_schema(|schema| schema.capture(world, &serde_json::Value::Null))
                .is_err()
        );
        let mut changed = world.clone();
        changed.water += 1.;
        assert!(
            prefix
                .continuation_schema(|schema| crate::race::recording::image(
                    schema, &changed, &sim.race
                ))
                .is_err()
        );
    }
}

#[test]
fn lap_accumulators_share_the_native_rewind_memory_budget() {
    let f = Fixture::new();
    let mut sim = rewind_fixture(&f);
    let initial = sim.rewind_memory().unwrap();
    assert!(
        sim.enable_rewind(reverserally_game::recording::rewind::Config {
            ticks: 1000,
            max_bytes: initial.image_bytes
        })
        .is_err()
    );
    assert_eq!(
        sim.rewind_memory().unwrap().total_bytes(),
        initial.total_bytes()
    );
    let max_bytes = sim.rewind_memory().unwrap().total_bytes() + 4096;
    sim.enable_rewind(reverserally_game::recording::rewind::Config {
        ticks: 1000,
        max_bytes,
    })
    .unwrap();
    for _ in 0..100 {
        sim.advance(1, [[1, 0, 0, 0]; crate::bridge::MAX_PLAYERS])
            .unwrap();
        assert!(sim.rewind_memory().unwrap().total_bytes() <= max_bytes);
    }
    assert!(*sim.rewind_range().unwrap().start() > 0);
    sim.finish("completed", None).unwrap();
}

#[test]
fn rewound_race_replay_keeps_the_start_and_only_the_chosen_timeline() {
    use crate::simulation::{ReplaySnapshot, Simulation};
    use reverserally_game::recording::{Reader, Schema, rewind::Config};
    for keep in [true, false] {
        let f = Fixture::new();
        let mut sim = rewind_fixture(&f);
        sim.enable_rewind(Config::seconds(10)).unwrap();
        let schema = Schema::new(sim.bridge.world().unwrap());
        let state_hash = |sim: &Simulation| {
            reverserally_game::assets::sha256(
                &schema
                    .capture(
                        sim.bridge.world().unwrap(),
                        &crate::race::recording::capture(&sim.race).unwrap(),
                    )
                    .unwrap(),
            )
        };
        // The second rewind crosses the previous continuation boundary and the
        // third lands on the keyframe at 500; the last rewinds all the way to
        // the original starting grid.
        let branches: [u64; 4] = [550, 530, 500, 0];
        // Full-state hashes cost a multi-megabyte capture each, so the timeline
        // keeps every 50th tick, both sides of each branch point (500 is also
        // a keyframe) and every tick a branch adds.
        let sampled = |tick: u64| {
            tick.is_multiple_of(50) || branches.iter().any(|&branch| tick.abs_diff(branch) <= 1)
        };
        let mut timeline = std::collections::BTreeMap::from([(0, state_hash(&sim))]);
        sim.arm_start([200; crate::bridge::MAX_PLAYERS]);
        for tick in 1..=700 {
            sim.advance(1, [[1, 0, 0, 0]; crate::bridge::MAX_PLAYERS])
                .unwrap();
            if sampled(tick) {
                timeline.insert(tick, state_hash(&sim));
            }
        }
        for (branch, selected) in branches.into_iter().enumerate() {
            sim.begin_rewind().unwrap();
            sim.seek_rewind(selected).unwrap();
            sim.release_rewind(keep, None).unwrap();
            await_rewind(&mut sim).unwrap();
            sim.complete_rewind_resume().unwrap();
            timeline.retain(|&tick, _| tick <= selected);
            assert_eq!(state_hash(&sim), timeline[&selected]);
            for step in 1..=10 {
                // New inputs deliberately differ from the discarded future.
                let control = if branch == 0 {
                    [0, 1, 0, 0]
                } else {
                    [1, 0, 1, 0]
                };
                sim.advance(1, [control; crate::bridge::MAX_PLAYERS])
                    .unwrap();
                timeline.insert(selected + step, state_hash(&sim));
            }
            let snapshot = ReplaySnapshot::new().unwrap();
            sim.save_replay(&snapshot.0)
                .unwrap()
                .recv()
                .unwrap()
                .unwrap();
            let native_before = sim.bridge.checkpoint().unwrap();
            sim.open_race_replay(snapshot).unwrap();
            assert_eq!(sim.playback.as_ref().unwrap().reader.ticks, selected + 10);
            assert_eq!(sim.bridge.tick, 0, "viewer starts at the original grid");
            assert_eq!(sim.race.as_ref().unwrap().elapsed_ticks, 0);
            let exported = f.0.join(format!("saved-{branch}.rrr"));
            sim.seek_replay((selected + 10) / 2).unwrap();
            sim.save_replay(&exported).unwrap().recv().unwrap().unwrap();
            sim.return_to_race().unwrap();
            assert_eq!(sim.bridge.checkpoint().unwrap(), native_before);
            let mut reader = Reader::open(&exported).unwrap();
            assert_eq!(reader.ticks, selected + 10, "save exports the entire race");
            assert_eq!(reader.checkpoint().unwrap().unwrap().source_tick, 0);
            for (&tick, expected) in &timeline {
                reader.seek(tick).unwrap();
                assert_eq!(
                    reverserally_game::assets::sha256(&reader.image),
                    *expected,
                    "retained/new state at branch {branch}, tick {tick}"
                );
            }
            assert!(
                reader.seek(selected + 11).is_err(),
                "discarded future is absent"
            );
            // Regenerate the export that crosses both the previous continuation
            // and the keyframe; the others need only container integrity.
            crate::replay::verify_binary(&exported, selected == 530).unwrap();
        }
        sim.finish("completed", None).unwrap();
        let reader = Reader::open(&sim.log.path).unwrap();
        assert_eq!(reader.ticks, 10);
        crate::replay::verify_binary(&sim.log.path, true).unwrap();
    }
}

#[test]
fn live_rewind_failed_destination_keeps_selected_state_and_allows_retry() {
    let f = Fixture::new();
    let mut sim = rewind_fixture(&f);
    let input = [[0; 4]; crate::bridge::MAX_PLAYERS];
    sim.advance(30, input).unwrap();
    let occupied = f.0.join("occupied.rrr");
    fs::write(&occupied, b"preserve me").unwrap();
    sim.begin_rewind().unwrap();
    sim.seek_rewind(20).unwrap();
    sim.release_rewind(true, Some(&occupied)).unwrap();
    assert!(await_rewind(&mut sim).is_err());
    assert_eq!(fs::read(&occupied).unwrap(), b"preserve me");
    assert_eq!(sim.bridge.tick, 20);
    assert!(sim.rewinding());
    assert!(sim.advance(1, input).is_err());
    sim.cancel_rewind().unwrap();
    sim.advance(1, input).unwrap();
    assert!(sim.recording_error.is_none());
    sim.begin_rewind().unwrap();
    sim.seek_rewind(20).unwrap();
    sim.release_rewind(true, Some(&f.0.join("retry.rrr")))
        .unwrap();
    await_rewind(&mut sim).unwrap();
    sim.complete_rewind_resume().unwrap();
    assert_eq!(sim.bridge.world().unwrap().tick, 20);
    sim.advance(1, input).unwrap();
    sim.finish("completed", None).unwrap();
    crate::replay::verify_binary(&f.0.join("retry.rrr"), true).unwrap();
}

#[test]
fn live_rewind_finishes_original_diagnostic_stream_before_branching() {
    let f = Fixture::new();
    let (bridge,ready) = crate::bridge::Bridge::start(&f.0,json!({"roster":f.0.join("roster.json"),"track":f.0.join("test.trk"),"palette":f.0.join("test.pal"),"no_scenery":true,"laps":50})).unwrap();
    let output = f.0.join("diagnostics");
    let mut sim = crate::simulation::Simulation::new(
        bridge,
        ready,
        &output,
        json!({"points":reverserally_game::settings::Points::default(),"recording":"legacy","mode":"headless"}),
        None,
        Some(50),
    )
    .unwrap();
    sim.enable_rewind(reverserally_game::recording::rewind::Config::seconds(1))
        .unwrap();
    sim.advance(10, [[0; 4]; crate::bridge::MAX_PLAYERS])
        .unwrap();
    sim.begin_rewind().unwrap();
    sim.seek_rewind(5).unwrap();
    sim.release_rewind(true, Some(&f.0.join("branch.rrr")))
        .unwrap();
    await_rewind(&mut sim).unwrap();
    let manifest: serde_json::Value =
        serde_json::from_slice(&fs::read(output.join("manifest.json")).unwrap()).unwrap();
    assert_eq!(manifest["status"], "rewound");
    assert_eq!(manifest["ticks"], 10);
    assert_eq!(manifest["race"]["elapsed_ticks"], 10);
    assert_eq!(
        fs::read_to_string(output.join("states.csv"))
            .unwrap()
            .lines()
            .count(),
        1 + 11 * 2
    );
    sim.complete_rewind_resume().unwrap();
    sim.finish("completed", None).unwrap();
}

pub(crate) fn open_race_viewer(
    flow: &mut crate::race_ui::Flow,
    sim: &mut crate::simulation::Simulation,
) {
    assert!(flow.replay_action(Some(crate::race_ui::Action::OpenReplay), sim));
    let settled = wait_until(|| {
        if sim.playback.is_some() || flow.replay_status != "Opening replay…" {
            return true;
        }
        flow.replay_action(None, sim);
        false
    });
    assert!(settled, "Replay viewer did not open");
    assert!(sim.playback.is_some(), "{}", flow.replay_status);
}

pub(crate) fn season_world(fixture: &Fixture, recording: &str) -> World {
    season_world_with_points(fixture, recording, Default::default())
}

fn season_world_with_points(
    fixture: &Fixture,
    recording: &str,
    points: reverserally_game::settings::Points,
) -> World {
    season_world_with_distance(fixture, recording, points, RaceDistance::Laps)
}

fn season_world_with_distance(
    fixture: &Fixture,
    recording: &str,
    points: reverserally_game::settings::Points,
    distance: RaceDistance,
) -> World {
    season_world_with_qualifying(fixture, recording, points, distance, Default::default())
}

fn season_world_with_qualifying(
    fixture: &Fixture,
    recording: &str,
    points: reverserally_game::settings::Points,
    distance: RaceDistance,
    qualifying: reverserally_game::settings::QualifyingSettings,
) -> World {
    session_world_with_qualifying(fixture, recording, points, distance, qualifying, false)
}

fn session_world_with_qualifying(
    fixture: &Fixture,
    recording: &str,
    points: reverserally_game::settings::Points,
    distance: RaceDistance,
    qualifying: reverserally_game::settings::QualifyingSettings,
    single: bool,
) -> World {
    session_world_with_grid_rules(
        fixture,
        recording,
        SessionRules {
            points,
            distance,
            qualifying,
            single,
            extended_starting_grid: false,
            count: 2,
            wave_time: Default::default(),
            ai_baseline: BaselineMode::Auto,
        },
    )
}

fn season_world_with_grid(
    fixture: &Fixture,
    recording: &str,
    points: reverserally_game::settings::Points,
    distance: RaceDistance,
    extended_starting_grid: bool,
    count: usize,
) -> World {
    session_world_with_grid_rules(
        fixture,
        recording,
        SessionRules {
            points,
            distance,
            qualifying: Default::default(),
            single: false,
            extended_starting_grid,
            count,
            wave_time: Default::default(),
            ai_baseline: BaselineMode::Auto,
        },
    )
}

/// The rules a test season or single race is saved with.
struct SessionRules {
    points: reverserally_game::settings::Points,
    distance: RaceDistance,
    qualifying: reverserally_game::settings::QualifyingSettings,
    /// One race instead of a three-round season.
    single: bool,
    extended_starting_grid: bool,
    /// The roster size.
    count: usize,
    wave_time: reverserally_game::physics::start_grid::WaveChoice,
    ai_baseline: BaselineMode,
}

fn prepared_season_menu(fixture: &Fixture, recording: &str, rules: SessionRules) -> Menu {
    let SessionRules {
        points,
        distance,
        qualifying,
        single,
        extended_starting_grid,
        count,
        wave_time,
        ai_baseline,
    } = rules;
    if qualifying.enabled() {
        fixture.qualifying_route(true);
    }
    let old_gates: Vec<u8> = [[400u16, 600, 650, 600], [650, 450, 400, 450]]
        .into_iter()
        .flatten()
        .flat_map(u16::to_le_bytes)
        .collect();
    let new_gates: Vec<u8> = [[540u16, 300, 540, 750], [560, 300, 560, 750]]
        .into_iter()
        .flatten()
        .flat_map(u16::to_le_bytes)
        .collect();
    let mut track = fs::read(fixture.0.join("test.trk")).unwrap();
    let offset = track
        .windows(old_gates.len())
        .position(|bytes| bytes == old_gates)
        .unwrap();
    track[offset..offset + new_gates.len()].copy_from_slice(&new_gates);
    // Place the two human drivers in separate lanes, facing increasing X.
    for i in 0..6u16 {
        let mut start = vec![0, 0];
        start.extend((512 + i * 8).to_le_bytes());
        start.extend(512u16.to_le_bytes());
        start.extend(0u16.to_le_bytes());
        let offset = track
            .windows(start.len())
            .position(|bytes| bytes == start)
            .unwrap();
        track[offset + 2..offset + 4].copy_from_slice(&512u16.to_le_bytes());
        track[offset + 4..offset + 6].copy_from_slice(&(512 + i * 32).to_le_bytes());
    }
    let entry = |path: PathBuf, name: &str| Entry {
        lap_length: 0,
        path,
        name: name.into(),
        group: "test".into(),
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
    };
    let tracks = (0..3)
        .map(|i| {
            let name = format!("round-{i}");
            let path = fixture.0.join(format!("{name}.trk"));
            fs::write(&path, &track).unwrap();
            entry(path, &name)
        })
        .collect();
    let car = entry(fixture.0.join("test.car"), "Formula");
    let mut drivers = default_drivers(Some(&car));
    drivers[1].controller = "human".into();
    drivers[1].skill = None;
    drivers[1].bindings = ["KeyW", "KeyS", "KeyA", "KeyD"].map(str::to_owned);
    let config = fixture.0.join("settings/settings.json");
    let mut saved = reverserally_game::settings::GameSettings {
        points,
        ..default()
    };
    saved.game.qualifying = qualifying;
    // The synthetic track has no pit route. Only human-only fixtures can race
    // with consumables; full-season admission also checks the race after qualifying.
    if qualifying.enabled() && count == 2 {
        saved.consumables = reverserally_game::physics::world::Settings {
            tyre_wear: 1,
            fuel_use: 1,
            damage: 1,
            fuel_mass: 10,
            ..default()
        };
    }
    saved.game.extended_starting_grid = extended_starting_grid;
    saved.game.extended_grid_wave_time = wave_time;
    saved.game.ai_dynamic_baseline_mode = ai_baseline;
    fs::create_dir_all(config.parent().unwrap()).unwrap();
    fs::write(&config, serde_json::to_vec_pretty(&saved).unwrap()).unwrap();
    let mut preferences =
        Args::try_parse_from(["game", "--no-scenery", "--sound-volume", "0", "--seed", "7"])
            .unwrap();
    preferences.data_dir = Some(fixture.0.clone());
    preferences.diagnostic_replay = true;
    preferences.palette = Some(fixture.0.join("test.pal"));
    preferences.preferences = saved;
    preferences.preferences.replay.auto_save = recording != "autosave";
    fs::create_dir(fixture.0.join("output")).unwrap();
    let mut launch_args = vec!["--no-menu".into()];
    if recording == "legacy" {
        launch_args.extend(["--out".into(), fixture.0.join("run").into_os_string()]);
    } else if recording == "explicit" {
        launch_args.extend([
            "--record".into(),
            fixture.0.join("season.rrr").into_os_string(),
        ]);
    }
    let mut menu = Menu {
        screen: setup::Screen::Race,
        catalog: Catalog {
            cars: vec![car],
            tracks,
            ..default()
        },
        drivers,
        roster: if count == 2 {
            vec![1, 0]
        } else {
            (0..count).collect()
        },
        selected_tracks: if single { vec![2] } else { vec![2, 0, 1] },
        laps: 1,
        minutes: 1,
        kilometers: 1,
        distance,
        driver_settings: fixture.0.join("settings/profiles"),
        log: fixture.0.join("output/menu.log"),
        launch_args,
        preferences: Some(preferences),
        ..default()
    };
    if !single {
        menu.setup_mode = setup::Mode::Season;
        let rules = season_editor::defaults(&menu);
        menu.modals.season_races = Some(
            menu.selected_tracks
                .iter()
                .map(|&track| season_editor::Race {
                    track,
                    rules,
                    custom: true,
                })
                .collect(),
        );
    }
    menu.save_drivers().unwrap();
    menu.start().unwrap();
    let roster_path = menu.pending.as_ref().unwrap().roster.as_ref().unwrap();
    let mut roster: serde_json::Value =
        serde_json::from_slice(&fs::read(roster_path).unwrap()).unwrap();
    if count == 2 {
        roster[1]["input_slot"] = json!(1);
    }
    fs::write(roster_path, serde_json::to_vec(&roster).unwrap()).unwrap();
    menu
}

fn session_world_with_grid_rules(fixture: &Fixture, recording: &str, rules: SessionRules) -> World {
    let menu = prepared_season_menu(fixture, recording, rules);
    let mut world = World::new();
    world.insert_resource(menu);
    world.init_resource::<Assets<Mesh>>();
    world.init_resource::<Assets<StandardMaterial>>();
    world.init_resource::<Assets<Image>>();
    world.init_resource::<Assets<crate::ground_material::GroundMaterial>>();
    world.init_resource::<Assets<crate::cloud_material::CloudMaterial>>();
    world.init_resource::<Assets<crate::cloud_material::sprites::SpriteMaterial>>();
    world.init_resource::<Assets<bevy::render::storage::ShaderBuffer>>();
    world.init_resource::<crate::particle_render::CloudTextures>();
    world.init_resource::<crate::replay_ui::Controls>();
    world.init_resource::<ButtonInput<Key>>();
    world.init_resource::<ButtonInput<KeyCode>>();
    world.init_resource::<UiScale>();
    world.init_resource::<Messages<WindowCloseRequested>>();
    world.init_resource::<Messages<AppExit>>();
    world.spawn(Window {
        focused: true,
        ..default()
    });
    world.spawn((Camera2d, IsDefaultUiCamera, MenuCamera));
    world.spawn(Page);
    test_transition(&mut world);
    assert!(
        crate::render::active(&world),
        "{}",
        world.resource::<Menu>().status
    );
    world
}

fn advance_past_results(world: &mut World) {
    use crate::race_ui::{Action, Flow, ResultsPage};
    let championship = world
        .get_resource::<Season>()
        .is_some_and(Season::championship)
        && !world
            .non_send::<crate::simulation::Simulation>()
            .race
            .as_ref()
            .unwrap()
            .qualifying
        && world.resource::<Flow>().results_page == ResultsPage::Race;
    // Continue waits until results have been on screen, then each page acts.
    let held = |world: &mut World| {
        if world.resource::<Flow>().phase != crate::race_ui::Phase::Results {
            return;
        }
        let page = world.resource::<Flow>().results_page;
        world.resource_mut::<Flow>().action = Some(Action::Continue);
        crate::render::check_drive(world);
        assert_eq!(
            world.resource::<Flow>().phase,
            crate::race_ui::Phase::Results
        );
        assert_eq!(world.resource::<Flow>().results_page, page);
        assert!(!world.contains_resource::<NextRace>());
        world.resource_mut::<Flow>().age_results();
    };
    world.resource_mut::<Flow>().guard_results();
    held(world);
    world.resource_mut::<Flow>().action = Some(Action::Continue);
    crate::render::check_drive(world);
    if championship {
        assert_eq!(world.resource::<Flow>().results_page, ResultsPage::Season);
        assert!(!world.contains_resource::<NextRace>());
        held(world);
        world.resource_mut::<Flow>().action = Some(Action::Continue);
        crate::render::check_drive(world);
    }
}

fn finish_season_round(world: &mut World) {
    use bevy::ecs::system::RunSystemOnce;
    world.resource_mut::<crate::race_ui::Flow>().phase = crate::race_ui::Phase::Racing;
    // Finish the first driver while the other stays on the grid.
    let throttle = [1, 0, 0, 0];
    {
        let mut sim = world.non_send_mut::<crate::simulation::Simulation>();
        // Synthetic ticks run faster than real time: keep recording lossless.
        sim.log.settings.mode = crate::simulation::RunMode::Headless;
        for _ in 0..2000 {
            let mut input = [[0; 4]; crate::bridge::MAX_PLAYERS];
            input[0] = throttle;
            sim.advance(1, input).unwrap();
            if !sim.race.as_ref().unwrap().finish_order.is_empty() {
                break;
            }
        }
        assert_eq!(
            sim.race.as_ref().unwrap().finish_order.len(),
            1,
            "position {:?}, race {:?}",
            sim.current.cars[0].values,
            sim.race
        );
    }
    for _ in 0..4 {
        crate::render::check_drive(world);
    }
    assert!(!world.contains_resource::<NextRace>());
    assert!(world.resource::<Season>().round_points.is_none());
    if let Some(saved) = &world.resource::<Season>().saved {
        assert!(
            crate::seasons::SavedSeason::read(&saved.path)
                .unwrap()
                .results[world.resource::<Season>().race - 1]
                .is_none()
        );
    }
    {
        let mut sim = world.non_send_mut::<crate::simulation::Simulation>();
        for _ in 0..2000 {
            let mut input = [[0; 4]; crate::bridge::MAX_PLAYERS];
            input[1] = throttle;
            sim.advance(1, input).unwrap();
            if sim.race.as_ref().unwrap().complete() {
                break;
            }
        }
        assert!(sim.race.as_ref().unwrap().complete());
        assert!(sim.remaining() > 0);
        assert!(!sim.finished);
        let tick = sim.bridge.tick;
        let result = serde_json::to_value(&sim.race).unwrap();
        sim.advance(20, [[1, 0, 0, 0]; crate::bridge::MAX_PLAYERS])
            .unwrap();
        assert_eq!(sim.bridge.tick, tick + 20);
        assert_eq!(serde_json::to_value(&sim.race).unwrap(), result);
    }
    world.run_system_once(crate::race_ui::paint).unwrap();
    assert!(
        world
            .query::<&crate::ui_theme::Notice>()
            .iter(world)
            .any(|text| text.0 == "Race complete. Press Enter to continue")
    );
    world.resource_mut::<ButtonInput<Key>>().press(Key::Enter);
    crate::render::check_drive(world);
    assert!(world.non_send::<crate::simulation::Simulation>().finished);
    assert!(
        world
            .non_send::<crate::simulation::Simulation>()
            .recording_error
            .is_none()
    );
    // Restore the real launch mode after using blocking writes for fast fixture ticks.
    // Race Again retains the live profile-award eligibility of a menu launch.
    world
        .non_send_mut::<crate::simulation::Simulation>()
        .log
        .settings
        .mode = crate::simulation::RunMode::Interactive;
}

fn verify_season_round(path: &std::path::Path) {
    if path.is_dir() {
        crate::replay::verify(path, false).unwrap();
    } else {
        crate::replay::verify_binary(path, false).unwrap();
    }
}

#[test]
fn race_timeout_keeps_driving_until_enter_and_saves_dnf_season_and_replay() {
    use bevy::ecs::system::RunSystemOnce;
    let fixture = Fixture::new();
    let mut world = season_world(&fixture, "rrr");
    world.resource_mut::<crate::race_ui::Flow>().phase = crate::race_ui::Phase::Racing;
    let path;
    {
        let mut sim = world.non_send_mut::<crate::simulation::Simulation>();
        sim.log.settings.mode = crate::simulation::RunMode::Headless;
        path = sim.log.path.clone();
        let mut input = [[0; 4]; crate::bridge::MAX_PLAYERS];
        input[0] = [1, 0, 0, 0];
        for _ in 0..2000 {
            sim.advance(1, input).unwrap();
            if !sim.race.as_ref().unwrap().finish_order.is_empty() {
                break;
            }
        }
        let winner_tick = sim.race.as_ref().unwrap().winner_finish_tick.unwrap();
        let deadline = winner_tick + crate::race::FINISH_TIMEOUT_TICKS;
        while sim.bridge.tick < deadline {
            sim.advance(1000, [[0; 4]; crate::bridge::MAX_PLAYERS])
                .unwrap();
        }
        let race = sim.race.as_ref().unwrap();
        assert!(race.complete());
        assert_eq!(race.finish_order, [0]);
        assert!(race.racers[1].dnf);
        assert_eq!(race.racers[1].elapsed_ticks, deadline);
        race.validate(&race.ids).unwrap();
        let result = serde_json::to_value(race).unwrap();
        let tick = sim.bridge.tick;
        sim.advance(20, input).unwrap();
        assert_eq!(sim.bridge.tick, tick + 20);
        assert_eq!(
            serde_json::to_value(sim.race.as_ref().unwrap()).unwrap(),
            result
        );
    }
    world.run_system_once(crate::race_ui::paint).unwrap();
    assert!(
        world
            .query::<&crate::ui_theme::Notice>()
            .iter(&world)
            .any(|t| t.0 == "Race complete. Press Enter to continue")
    );
    assert!(!world.non_send::<crate::simulation::Simulation>().finished);
    world.resource_mut::<ButtonInput<Key>>().press(Key::Enter);
    crate::render::check_drive_after(&mut world, Duration::ZERO);
    assert_eq!(
        world.resource::<crate::race_ui::Flow>().phase,
        crate::race_ui::Phase::Results
    );
    let sim = world.non_send::<crate::simulation::Simulation>();
    assert!(sim.finished);
    assert_eq!(sim.log.manifest["race"]["participants"][1]["status"], "dnf");
    let saved = world.resource::<Season>().saved.as_ref().unwrap();
    let saved = crate::seasons::SavedSeason::read(&saved.path).unwrap();
    let result = saved.results[0].as_ref().unwrap();
    assert_eq!(result.finish_order, [0]);
    assert_eq!(result.drivers[1].points, 0);
    let mut invalid = saved.clone();
    invalid.results[0].as_mut().unwrap().drivers[1].elapsed_ticks -= 1;
    assert!(invalid.validate().is_err());
    crate::replay::verify_binary(&path, true).unwrap();
}

#[test]
fn terminal_damage_retirement_saves_a_pointless_season_dnf_and_the_season_continues() {
    use bevy::ecs::system::RunSystemOnce;
    let fixture = Fixture::new();
    let mut world = season_world(&fixture, "legacy");
    world
        .resource_mut::<Season>()
        .saved
        .as_mut()
        .unwrap()
        .config
        .consumables
        .terminal_damage = true;
    world.resource_mut::<crate::race_ui::Flow>().phase = crate::race_ui::Phase::Racing;
    {
        let mut sim = world.non_send_mut::<crate::simulation::Simulation>();
        sim.log.settings.mode = crate::simulation::RunMode::Headless;
        let mut input = [[0; 4]; crate::bridge::MAX_PLAYERS];
        input[0] = [1, 0, 0, 0];
        sim.advance(100, input).unwrap();
        // Terminal damage stops the second car long before the winner finishes.
        let racer = &mut sim.race.as_mut().unwrap().racers[1];
        racer.dnf = true;
        racer.retired = true;
        for _ in 0..2000 {
            sim.advance(1, input).unwrap();
            if !sim.race.as_ref().unwrap().finish_order.is_empty() {
                break;
            }
        }
        let race = sim.race.as_ref().unwrap();
        assert!(race.complete());
        assert_eq!(race.finish_order, [0]);
    }
    world.run_system_once(crate::race_ui::paint).unwrap();
    world.resource_mut::<ButtonInput<Key>>().press(Key::Enter);
    crate::render::check_drive_after(&mut world, Duration::ZERO);
    assert_eq!(
        world.resource::<crate::race_ui::Flow>().phase,
        crate::race_ui::Phase::Results,
        "{}",
        world.resource::<Menu>().status
    );
    let saved = world.resource::<Season>().saved.as_ref().unwrap();
    let saved = crate::seasons::SavedSeason::read(&saved.path).unwrap();
    let result = saved.results[0].as_ref().unwrap();
    assert_eq!(result.finish_order, [0]);
    assert!(result.drivers[1].retired && !result.drivers[0].retired);
    assert_eq!(result.drivers[1].points, 0);
    assert_eq!(saved.next_race(), Some(1));
    // Retirements belong to seasons with terminal damage, never to finishers.
    let mut invalid = saved.clone();
    invalid.consumables.terminal_damage = false;
    assert!(invalid.validate().is_err());
    let mut invalid = saved.clone();
    invalid.results[0].as_mut().unwrap().drivers[0].retired = true;
    assert!(invalid.validate().is_err());
}

#[test]
fn season_grid_mode_is_captured_for_small_rosters_reloads_repeats_and_later_rounds() {
    for extended in [false, true] {
        let fixture = Fixture::new();
        let mut world = season_world_with_grid(
            &fixture,
            "legacy",
            Default::default(),
            RaceDistance::Laps,
            extended,
            2,
        );
        let path = world
            .resource::<Season>()
            .saved
            .as_ref()
            .unwrap()
            .path
            .clone();
        let document: serde_json::Value =
            serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        assert_eq!(document["extended_starting_grid"], extended);
        assert!(document.get("rolling_start").is_none());
        assert_eq!(document["default_rules"]["rolling_start"], false);
        assert_eq!(document["extended_grid_wave_time"], "auto");
        assert_eq!(document["consumables"]["damage"], 0);
        for field in [
            "extended_starting_grid",
            "extended_grid_wave_time",
            "default_rules",
            "races",
            "qualifying_results",
        ] {
            let mut previous = document.clone();
            previous.as_object_mut().unwrap().remove(field);
            assert!(serde_json::from_value::<crate::seasons::SavedSeason>(previous).is_err());
        }
        let assert_mode = |world: &World| {
            let sim = world.non_send::<crate::simulation::Simulation>();
            assert_eq!(
                f64::from(
                    sim.log
                        .launch
                        .metadata
                        .launch_options
                        .extended_grid_wave_time
                ),
                2.1
            );
            assert_eq!(
                sim.log
                    .launch
                    .metadata
                    .launch_options
                    .extended_starting_grid,
                extended
            );
            assert_eq!(sim.current.count, 2);
            assert_eq!(sim.log.launch.metadata.settings.damage, 0);
            assert_eq!(
                world
                    .resource::<Season>()
                    .args
                    .preferences
                    .game
                    .extended_starting_grid,
                extended
            );
        };
        assert_mode(&world);
        finish_season_round(&mut world);
        world.insert_resource(ReturnToMenu);
        test_transition(&mut world);
        let settings_path = fixture.0.join("settings/settings.json");
        let mut changed = reverserally_game::settings::read(&settings_path).unwrap();
        changed.game.extended_starting_grid = !extended;
        changed.game.extended_grid_wave_time =
            reverserally_game::physics::start_grid::WaveChoice::Fixed(1.3.try_into().unwrap());
        changed.game.rolling_start = true;
        changed.consumables.damage = 100;
        reverserally_game::settings::save(&settings_path, &changed).unwrap();
        world
            .resource_mut::<Menu>()
            .preferences
            .as_mut()
            .unwrap()
            .preferences = changed;
        world.resource_mut::<Menu>().load_season(&path).unwrap();
        test_transition(&mut world);
        assert_mode(&world);
        finish_season_round(&mut world);
        world.resource_mut::<crate::race_ui::Flow>().action = Some(crate::race_ui::Action::Restart);
        crate::render::check_drive(&mut world);
        assert_mode(&world);
        finish_season_round(&mut world);
        advance_past_results(&mut world);
        test_transition(&mut world);
        assert_mode(&world);
        assert_eq!(
            crate::seasons::SavedSeason::read(&path)
                .unwrap()
                .extended_starting_grid,
            extended
        );
    }
}

#[test]
fn rolling_start_series_resolves_each_course_without_changing_saved_rules() {
    let fixture = Fixture::new();
    let mut menu = prepared_season_menu(
        &fixture,
        "legacy",
        SessionRules {
            points: Default::default(),
            distance: RaceDistance::Laps,
            qualifying: Default::default(),
            single: false,
            extended_starting_grid: true,
            count: 24,
            wave_time: Default::default(),
            // Test grid selection without driving AI calibration laps on every course.
            ai_baseline: BaselineMode::Manual,
        },
    );
    let season = menu.pending_season.take().unwrap();
    let saved_path = season.saved.as_ref().unwrap().path.clone();
    let mut config = season.saved.as_ref().unwrap().config.clone();
    let mut args = season.args.clone();
    for round in config.each_rules_mut() {
        round.rolling_start = true;
    }
    let assets = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("assets");
    // Give the middle round a valid lap too short for the 24-car rolling grid.
    let short = fixture.0.join("short.trk");
    let mut bytes = fs::read(assets.join("tracks/RR/kaward.trk")).unwrap();
    bytes[8] = 30;
    fs::write(&short, bytes).unwrap();
    config.set_tracks([
        assets.join("tracks/RR/Aragon.track"),
        short,
        assets.join("tracks/RR/kaward.trk"),
    ]);
    config.write(&saved_path, false).unwrap();
    for (round, rolling) in [true, false, true].into_iter().enumerate() {
        let captured = crate::seasons::SavedSeason::read(&saved_path).unwrap();
        crate::menu::launch::configure_round_args(&mut args, &captured, round);
        args.track = Some(config.track(round).to_path_buf());
        args.out = None;
        args.record = Some(fixture.0.join(format!("rolling-round-{round}.rrr")));
        let (mut sim, _, _) = crate::prepare_session(diagnostic_args(args.clone())).unwrap();
        assert_eq!(sim.current.count, 24);
        assert_eq!(
            sim.log.launch.metadata.launch_options.rolling_start, rolling,
            "round {round}"
        );
        assert!(args.preferences.game.rolling_start);
        assert!(config.rules(round).rolling_start);
        assert!(captured.rules(round).rolling_start);
        let checkpoint = sim.bridge.checkpoint().unwrap();
        let restored =
            reverserally_game::session::Session::from_checkpoint(checkpoint, &json!({})).unwrap();
        reverserally_game::assert_same_fields!(sim.bridge.world().unwrap(), restored.world);
        if !rolling {
            let grid = restored.world.start_grid.as_ref().unwrap();
            assert!(grid.rolling.is_none());
            assert_eq!(grid.released, 6);
            assert!(grid.countdown.is_some());
        }
        sim.finish("interrupted", None).unwrap();
    }
}

#[test]
fn rolling_queue_reaches_the_line_without_checkpoints_laps_or_penalties() {
    use crate::simulation::Simulation;
    use reverserally_game::{session::Session, settings};
    let f = Fixture::new();
    let mut config = settings::GameSettings::default();
    config.game.rolling_start = true;
    config.game.extended_starting_grid = true;
    config.game.missed_checkpoints = settings::MissedCheckpoints::TimePenalty;
    fs::create_dir_all(f.0.join("settings")).unwrap();
    fs::write(
        f.0.join("settings/settings.json"),
        serde_json::to_vec(&config).unwrap(),
    )
    .unwrap();
    // Kaward's 24-car queue reaches back past its last checkpoints.
    fs::copy(
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("assets/tracks/RR/kaward.trk"),
        f.0.join("kaward.trk"),
    )
    .unwrap();
    let roster: Vec<_> = (0..24)
        .map(|_| json!({"car":"test.car","car_index":0,"controller":"ai","skill":100}))
        .collect();
    fs::write(
        f.0.join("roster.json"),
        serde_json::to_vec(&roster).unwrap(),
    )
    .unwrap();
    let session = Session::new(&json!({"roster":f.0.join("roster.json"),"track":f.0.join("kaward.trk"),"palette":f.0.join("test.pal"),"no_scenery":true,"laps":3}), &f.0).unwrap();
    let (bridge, ready) = crate::bridge::Bridge::from_session(session, json!({})).unwrap();
    let mut sim = Simulation::new(
        bridge,
        ready,
        &f.0.join("rolling.rrr"),
        json!({"points":settings::Points::default(),"recording":"rrr","mode":"interactive"}),
        None,
        Some(3),
    )
    .unwrap();
    assert!(sim.log.launch.metadata.launch_options.rolling_start);
    let gates = sim.race.as_ref().unwrap().racers[0].gate_count();
    let mut ticks = 0;
    while sim
        .race
        .as_ref()
        .unwrap()
        .racers
        .iter()
        .any(|r| r.events.is_empty())
    {
        assert!(ticks < 6000, "the queue did not reach the line");
        sim.advance(100, [[0; 4]; crate::bridge::MAX_PLAYERS])
            .unwrap();
        ticks += 100;
    }
    for (i, racer) in sim.race.as_ref().unwrap().racers.iter().enumerate() {
        assert!(racer.penalties.is_empty(), "car {i}");
        assert!(racer.lap_ticks.is_empty(), "car {i}");
        // Each car's first collection follows its finish crossing.
        assert_eq!(racer.events[0].gate, 1, "car {i}");
        assert!(racer.events.iter().all(|e| e.gate < gates), "car {i}");
    }
    sim.finish("interrupted", None).unwrap();
}

#[test]
fn expanded_seasons_accept_twenty_four_and_reload_reordered_waves_with_classic_options() {
    use crate::seasons::{DriverResult, RoundResult, SavedSeason};
    let fixture = Fixture::new();
    let mut world = season_world_with_grid(
        &fixture,
        "legacy",
        Default::default(),
        RaceDistance::Laps,
        true,
        24,
    );
    let path = world
        .resource::<Season>()
        .saved
        .as_ref()
        .unwrap()
        .path
        .clone();
    assert_eq!(
        world
            .non_send::<crate::simulation::Simulation>()
            .current
            .count,
        24
    );
    let mut config = SavedSeason::read(&path).unwrap();
    assert!(config.extended_starting_grid);
    config.points.fastest_lap = 0;
    config.points.positions = std::array::from_fn(|i| (24 - i) as u32);
    config.starting_order = reverserally_game::settings::StartingOrder::Points;
    config.results[0] = Some(RoundResult {
        session_ended: false,
        finish_order: (0..24).rev().collect(),
        drivers: (0..24)
            .map(|i| DriverResult {
                laps_led: u32::from(i == 23),
                points: config.points.positions.get(23 - i).copied().unwrap_or(0),
                elapsed_ticks: 400,
                lap_ticks: vec![300],
                penalty_laps: Vec::new(),
                retired: false,
            })
            .collect(),
        lap_meters: None,
    });
    config.write(&path, false).unwrap();
    let mut invalid = config.clone();
    invalid.extended_starting_grid = false;
    assert!(invalid.validate().is_err());
    invalid.extended_starting_grid = true;
    invalid.driver_ids.push("driver-extra".into());
    assert!(invalid.validate().is_err());
    world.insert_resource(ReturnToMenu);
    test_transition(&mut world);
    world
        .resource_mut::<Menu>()
        .preferences
        .as_mut()
        .unwrap()
        .preferences
        .game
        .extended_starting_grid = false;
    world.resource_mut::<Menu>().load_season(&path).unwrap();
    test_transition(&mut world);
    let sim = world.non_send::<crate::simulation::Simulation>();
    assert_eq!(sim.current.count, 24);
    assert_eq!(sim.log.settings.points, Some(config.points));
    assert_eq!(world.resource::<Season>().total_points(0), 1);
    assert_eq!(world.resource::<Season>().total_points(23), 24);
    assert!(
        sim.log
            .launch
            .metadata
            .launch_options
            .extended_starting_grid
    );
    let grid = config.starting_grid(1);
    for (slot, i) in grid.into_iter().enumerate() {
        assert_eq!(
            sim.log.launch.metadata.roster[i].grid_slot,
            Some(slot as u8)
        );
        assert_eq!(sim.current.consumables[i].waiting, slot >= 6);
    }
    let mut previous: serde_json::Value = serde_json::to_value(config).unwrap();
    previous
        .as_object_mut()
        .unwrap()
        .remove("extended_starting_grid");
    assert!(serde_json::from_value::<SavedSeason>(previous).is_err());
}

#[test]
fn season_starting_order_keeps_first_grid_and_resolves_points_ties_and_random() {
    use crate::seasons::{DriverResult, RoundResult};
    use reverserally_game::settings::StartingOrder;
    let fixture = Fixture::new();
    let world = season_world(&fixture, "legacy");
    let mut config = world
        .resource::<Season>()
        .saved
        .as_ref()
        .unwrap()
        .config
        .clone();
    config.driver_ids = (0..6).map(|i| format!("driver-{i}")).collect();
    config.entries = None;
    config.ai_skill_assignments.fill(None);
    config.points.fastest_lap = 0;
    let result = |order: Vec<usize>| {
        let mut drivers = vec![
            DriverResult {
                laps_led: 0,
                points: 0,
                elapsed_ticks: 400,
                lap_ticks: vec![300],
                penalty_laps: Vec::new(),
                retired: false,
            };
            6
        ];
        for (position, &i) in order.iter().enumerate() {
            drivers[i].points = config.points.positions[position];
            drivers[i].laps_led = u32::from(position == 0);
        }
        RoundResult {
            session_ended: false,
            finish_order: order,
            drivers,
            lap_meters: None,
        }
    };
    config.results[0] = Some(result(vec![2, 0, 4, 1, 5, 3]));
    config.results[1] = Some(result(vec![0, 2, 1, 4, 3, 5]));
    config.validate().unwrap();
    assert_eq!(config.starting_grid(1), [2, 0, 4, 1, 5, 3]);
    assert_eq!(config.starting_grid(2), [0, 2, 1, 4, 3, 5]);
    config.starting_order = StartingOrder::PointsReversed;
    assert_eq!(config.starting_grid(1), [3, 5, 1, 4, 0, 2]);
    assert_eq!(config.starting_grid(2), [3, 5, 1, 4, 0, 2]);
    let mut grids = std::collections::HashSet::new();
    config.starting_order = StartingOrder::Random;
    for i in 0..32 {
        config.season_id = format!("grid-season-{i}");
        let grid = config.starting_grid(2);
        assert_eq!(grid, config.starting_grid(2));
        let mut slots = grid.clone();
        slots.sort_unstable();
        assert_eq!(slots, [0, 1, 2, 3, 4, 5]);
        grids.insert(grid);
    }
    assert!(grids.len() > 1);
    for mode in [
        StartingOrder::Points,
        StartingOrder::PointsReversed,
        StartingOrder::Random,
    ] {
        config.starting_order = mode;
        assert_eq!(config.starting_grid(0), [0, 1, 2, 3, 4, 5]);
    }
    // Rounds without qualifying have no pole.
    assert!((0..3).all(|round| config.pole(round).is_none()));
    for round in config.each_rules_mut() {
        round.qualifying = QualifyingSettings {
            laps: 3,
            ..default()
        };
    }
    config.qualifying_results = vec![
        Some(crate::seasons::QualifyingResult {
            dnf: Vec::new(),
            best_laps: vec![None; 6],
        });
        3
    ];
    // Without times, or with every time equal, each order keeps the grid it
    // uses before qualifying has run, also after a save and reload.
    for mode in [
        StartingOrder::Points,
        StartingOrder::PointsReversed,
        StartingOrder::Random,
    ] {
        let mut qualified = config.clone();
        qualified.starting_order = mode;
        let mut untimed = qualified.clone();
        untimed.qualifying_results[2] = None;
        let fallback = untimed.starting_grid(2);
        qualified.qualifying_results[2].as_mut().unwrap().best_laps = vec![Some(100); 6];
        qualified.validate().unwrap();
        assert_eq!(
            qualified.starting_grid(2),
            fallback,
            "Equal times retain fallback grid"
        );
        qualified.qualifying_results[2]
            .as_mut()
            .unwrap()
            .best_laps
            .fill(None);
        assert_eq!(qualified.starting_grid(2), fallback);
        let loaded: crate::seasons::SavedSeason =
            serde_json::from_value(serde_json::to_value(&qualified).unwrap()).unwrap();
        assert_eq!(loaded.starting_grid(2), fallback);
    }
    config.qualifying_results[2].as_mut().unwrap().best_laps =
        vec![None, None, Some(200), None, Some(200), Some(100)];
    config.validate().unwrap();
    config.starting_order = StartingOrder::Points;
    assert_eq!(config.starting_grid(2), [5, 2, 4, 0, 1, 3]);
    assert_eq!(config.pole(2), Some(5));
    // Nobody timed: the fallback grid has no pole.
    assert_eq!(config.pole(1), None);
    config.qualifying_results[2].as_mut().unwrap().best_laps[5] = Some(200);
    // Equal times give pole to the first of them in fallback order, which
    // is who starts first.
    for mode in [StartingOrder::Points, StartingOrder::PointsReversed] {
        config.starting_order = mode;
        let first = config.starting_grid(2)[0];
        assert!([2, 4, 5].contains(&first));
        assert_eq!(config.pole(2), Some(first));
    }
    config.qualifying_results[2].as_mut().unwrap().best_laps[5] = Some(100);
    config.starting_order = StartingOrder::PointsReversed;
    assert_eq!(config.starting_grid(2), [5, 4, 2, 3, 1, 0]);
    let restored: crate::seasons::SavedSeason =
        serde_json::from_value(serde_json::to_value(&config).unwrap()).unwrap();
    restored.validate().unwrap();
    assert_eq!(restored.starting_grid(2), [5, 4, 2, 3, 1, 0]);
}

#[test]
fn single_race_qualifies_or_ends_then_awards_only_race_statistics() {
    for end_early in [false, true] {
        let fixture = Fixture::new();
        let mut world = session_world_with_qualifying(
            &fixture,
            "legacy",
            Default::default(),
            RaceDistance::Laps,
            QualifyingSettings {
                laps: 1,
                ..default()
            },
            true,
        );
        assert_eq!(world.resource::<Season>().total_races(), 1);
        assert_eq!(
            world.resource::<crate::race_ui::Flow>().phase,
            crate::race_ui::Phase::Briefing
        );
        let path = world
            .resource::<Season>()
            .saved
            .as_ref()
            .unwrap()
            .path
            .clone();
        assert!(!fixture.0.join("seasons").exists());
        let sim = world.non_send::<crate::simulation::Simulation>();
        assert_eq!(
            sim.current.cars[0].values[..3],
            sim.current.cars[1].values[..3]
        );
        if end_early {
            world.resource_mut::<crate::race_ui::Flow>().action =
                Some(crate::race_ui::Action::EndSession);
            crate::render::check_drive(&mut world);
        } else {
            {
                let mut sim = world.non_send_mut::<crate::simulation::Simulation>();
                sim.log.settings.mode = crate::simulation::RunMode::Headless;
                for slot in [1, 0] {
                    drive_qualifying_laps(&mut sim, slot, 2);
                }
                assert!(sim.race.as_ref().unwrap().complete());
                sim.log.settings.mode = crate::simulation::RunMode::Interactive;
            }
            confirm_qualifying_completion(&mut world);
        }
        assert_eq!(
            world.resource::<crate::race_ui::Flow>().phase,
            crate::race_ui::Phase::Results
        );
        advance_past_results(&mut world);
        test_transition(&mut world);
        assert!(!world.resource::<Season>().qualifying());
        assert_eq!(
            world.resource::<crate::race_ui::Flow>().phase,
            crate::race_ui::Phase::Briefing
        );
        let sim = world.non_send::<crate::simulation::Simulation>();
        assert!(!sim.bridge.world().unwrap().hotlap);
        assert_ne!(
            sim.current.cars[0].values[..3],
            sim.current.cars[1].values[..3]
        );
        finish_season_round(&mut world);
        assert!(world.resource::<Season>().champions().is_empty());
        assert!(!world.resource::<Season>().has_next_race());
        assert!(path.is_file());
        assert!(!fixture.0.join("seasons").exists());
        let before = profiles::read(&fixture.0.join("settings/profiles")).unwrap();
        assert!(
            before
                .iter()
                .filter(|p| world
                    .resource::<Season>()
                    .saved
                    .as_ref()
                    .unwrap()
                    .config
                    .driver_ids
                    .contains(&p.id))
                .all(|p| p.statistics.races() == 1 && p.statistics.seasons() == 0)
        );
        advance_past_results(&mut world);
        assert!(world.contains_resource::<ReturnToMenu>());
    }
}

/// A menu world back on Home after its own race, ready for a race request,
/// and the request file racing round-2 with both fixture profiles.
fn request_world(fixture: &Fixture, request: serde_json::Value) -> (World, PathBuf) {
    let mut world = session_world_with_qualifying(
        fixture,
        "autosave",
        Default::default(),
        RaceDistance::Laps,
        QualifyingSettings {
            laps: 1,
            ..default()
        },
        true,
    );
    world.insert_resource(ReturnToMenu);
    test_transition(&mut world);
    let ids: Vec<_> = {
        let menu = world.resource::<Menu>();
        menu.roster
            .iter()
            .map(|&i| menu.drivers[i].id.clone())
            .collect()
    };
    let mut value = json!({"schema":1,"request_id":"career-round-3","track":"round-2.trk","laps":1,
        "roster":[{"profile_id":ids[0]},{"profile_id":ids[1],"name":"Rival"}]});
    for (key, field) in request.as_object().unwrap() {
        value[key] = field.clone();
    }
    crate::addon_schemas::assert_valid("race-request.v1.json", &value);
    let path = fixture.0.join("race-request.json");
    fs::write(&path, serde_json::to_vec(&value).unwrap()).unwrap();
    (world, path)
}

fn conclude_request(
    world: &mut World,
    request: crate::race_request::Request,
    result: &std::path::Path,
) -> (Result<()>, serde_json::Value) {
    let mut args = world.resource::<Menu>().preferences.clone().unwrap();
    args.race_request = Some(request);
    args.result = Some(result.to_owned());
    // `App::run` takes the world with it: only the shared handle remains.
    let handle = world.resource::<super::request::Request>().clone();
    let concluded = super::request::conclude(&handle, &args, None);
    let file = serde_json::from_slice(&fs::read(result).unwrap()).unwrap();
    crate::addon_schemas::assert_valid("race-result.v1.json", &file);
    (concluded, file)
}

#[test]
fn race_requests_qualify_race_and_exit_with_their_published_result() {
    use crate::race_ui::{Flow, Phase};
    let fixture = Fixture::new();
    let qualifying = serde_json::to_value(QualifyingSettings {
        laps: 1,
        ..default()
    })
    .unwrap();
    let (mut world, path) = request_world(&fixture, json!({"qualifying":qualifying}));
    let request = crate::race_request::Request::read(&path).unwrap();
    super::request::begin(&mut world, &request);
    test_transition(&mut world);
    assert!(world.resource::<Season>().qualifying());
    assert_eq!(world.resource::<Flow>().phase, Phase::Briefing);
    {
        let mut sim = world.non_send_mut::<crate::simulation::Simulation>();
        sim.log.settings.mode = crate::simulation::RunMode::Headless;
        for slot in [1, 0] {
            drive_qualifying_laps(&mut sim, slot, 2);
        }
        sim.log.settings.mode = crate::simulation::RunMode::Interactive;
    }
    confirm_qualifying_completion(&mut world);
    advance_past_results(&mut world);
    test_transition(&mut world);
    assert!(!world.resource::<Season>().qualifying());
    let names: Vec<_> = world
        .non_send::<crate::simulation::Simulation>()
        .log
        .launch
        .metadata
        .roster
        .iter()
        .map(|driver| driver.label.clone())
        .collect();
    assert!(names.contains(&"Rival".to_owned()), "{names:?}");
    finish_season_round(&mut world);
    advance_past_results(&mut world);
    assert!(world.contains_resource::<ReturnToMenu>());
    test_transition(&mut world);
    // Leaving the request exits through the quit saves instead of opening Home.
    assert!(!crate::render::active(&world));
    assert!(!world.contains_resource::<Season>());
    let outcome = world
        .resource::<super::request::Request>()
        .state()
        .outcome
        .clone()
        .unwrap();
    assert_eq!(outcome["request"], json!({"id":"career-round-3"}));
    assert_eq!(outcome["participants"].as_array().unwrap().len(), 2);
    let result = fixture.0.join("result.json");
    let (concluded, file) = conclude_request(&mut world, request, &result);
    concluded.unwrap();
    assert_eq!(file["status"], "completed");
    assert_eq!(file["request_id"], "career-round-3");
    assert_eq!(file["result"], outcome);
}

#[test]
fn race_requests_race_and_report_each_driver_s_tuned_car() {
    let fixture = Fixture::new();
    let (mut world, path) = request_world(&fixture, json!({}));
    let mut value: serde_json::Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    value["roster"][1]["car_tuning"] = json!({"power":1.25,"grip":{"tarmac":0.8}});
    crate::addon_schemas::assert_valid("race-request.v1.json", &value);
    fs::write(&path, serde_json::to_vec(&value).unwrap()).unwrap();
    let tuned_id = value["roster"][1]["profile_id"].clone();
    let request = crate::race_request::Request::read(&path).unwrap();
    super::request::begin(&mut world, &request);
    test_transition(&mut world);
    let roster = world
        .non_send::<crate::simulation::Simulation>()
        .log
        .launch
        .metadata
        .roster
        .clone();
    let stock = |driver: &reverserally_game::session::Driver| {
        reverserally_game::assets::car::decode_pack(&fs::read(&driver.car).unwrap()).unwrap()
            [driver.car_index]
            .definition
            .clone()
    };
    let (untuned, tuned) = (&roster[0], &roster[1]);
    assert_eq!(untuned.definition, stock(untuned).raw);
    let base = stock(tuned);
    let mut expected = base.clone();
    for (offset, factor) in [(0xa4, 1.25), (0x30, 0.8)] {
        expected.set(offset, (f64::from(base.get(offset)) * factor) as f32);
    }
    assert_eq!(tuned.definition, expected.raw);
    assert_eq!(
        tuned.definition_sha256,
        reverserally_game::assets::sha256(&expected.raw)
    );
    assert_ne!(
        tuned.definition_sha256,
        reverserally_game::assets::sha256(&base.raw)
    );
    finish_season_round(&mut world);
    let published = world
        .non_send::<crate::simulation::Simulation>()
        .published_result()
        .cloned()
        .unwrap();
    let car = published["participants"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["profile_id"] == tuned_id)
        .unwrap()["car"]
        .clone();
    assert_eq!(car["sha256"], json!(tuned.definition_sha256));
}

#[test]
fn closing_the_window_on_a_finished_request_reports_the_result_on_screen() {
    use bevy::ecs::system::RunSystemOnce;
    let fixture = Fixture::new();
    let (mut world, path) = request_world(&fixture, json!({}));
    let request = crate::race_request::Request::read(&path).unwrap();
    super::request::begin(&mut world, &request);
    test_transition(&mut world);
    finish_season_round(&mut world);
    let published = world
        .non_send::<crate::simulation::Simulation>()
        .published_result()
        .cloned()
        .unwrap();
    // Closing the window confirms the quit prompt, which exits without the
    // menu transition; the race is still on screen.
    world.init_resource::<Messages<AppExit>>();
    world
        .run_system_once(super::request::capture_on_exit)
        .unwrap();
    assert!(
        world
            .resource::<super::request::Request>()
            .state()
            .outcome
            .is_none()
    );
    world.write_message(AppExit::Success);
    world
        .run_system_once(super::request::capture_on_exit)
        .unwrap();
    let (concluded, file) = conclude_request(&mut world, request, &fixture.0.join("closed.json"));
    concluded.unwrap();
    assert_eq!(file["status"], "completed");
    assert_eq!(file["result"], published);
}

#[test]
fn a_menu_that_cannot_boot_fails_the_race_request_after_the_app_stops() {
    let mut world = World::new();
    crate::loading::begin(&mut world, "Finding cars, tracks and drivers...");
    let boot = super::launch::MenuBootError::default();
    let request = super::request::Request::default();
    world.insert_resource(boot.clone());
    world.insert_resource(request.clone());
    super::launch::MenuBootError::report(&mut world, "Cannot open menu: broken".into());
    drop(world);
    assert_eq!(boot.message().as_deref(), Some("Cannot open menu: broken"));
    assert_eq!(
        request.state().error.as_deref(),
        Some("Cannot open menu: broken")
    );
}

/// A windowless app showing the loading screen, whose player presses Escape
/// every frame: it closes once the screen shows a failure, as dismissing the
/// error does.
fn dismissed_loading_app(label: &str) -> App {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, crate::loading::Plugin))
        .init_resource::<ButtonInput<Key>>()
        .add_systems(PreUpdate, |mut keys: ResMut<ButtonInput<Key>>| {
            keys.press(Key::Escape);
        });
    let started = std::time::Instant::now();
    app.add_systems(Last, move |mut exit: MessageWriter<AppExit>| {
        if started.elapsed() > Duration::from_secs(60) {
            exit.write(AppExit::error());
        }
    });
    crate::loading::begin(app.world_mut(), label);
    app
}

#[test]
fn a_direct_launch_that_cannot_start_reports_its_error_after_the_window_closes() {
    let mut app = dismissed_loading_app("Preparing track and drivers...");
    app.insert_resource(crate::render::lifecycle::LaunchTask(
        crate::loading::Task::spawn(|| Err(anyhow::anyhow!("unreadable track"))).unwrap(),
    ))
    .add_systems(PostUpdate, crate::render::lifecycle::poll_launch);
    let error = crate::render::lifecycle::run_launch(app, None).unwrap_err();
    assert_eq!(
        format!("{error:#}"),
        "Cannot start driving: unreadable track"
    );
}

#[test]
fn abandoned_and_failed_race_requests_report_their_status_without_a_result() {
    let fixture = Fixture::new();
    let (mut world, path) = request_world(&fixture, json!({}));
    let request = crate::race_request::Request::read(&path).unwrap();
    super::request::begin(&mut world, &request);
    test_transition(&mut world);
    assert!(crate::render::active(&world));
    world.insert_resource(ReturnToMenu);
    test_transition(&mut world);
    let (concluded, file) =
        conclude_request(&mut world, request.clone(), &fixture.0.join("left.json"));
    let status = concluded.unwrap_err();
    assert_eq!(status.downcast_ref::<crate::ExitStatus>().unwrap().0, 2);
    assert_eq!(file["status"], "abandoned");
    assert_eq!(file["result"], serde_json::Value::Null);
    // A car that cannot load fails the request instead of opening the menu.
    let broken_car = fixture.0.join("broken.car");
    fs::write(&broken_car, b"not a car").unwrap();
    let mut broken = request;
    broken.roster[0]["car"] = json!(broken_car);
    super::request::begin(&mut world, &broken);
    test_transition(&mut world);
    assert!(!crate::render::active(&world));
    let (concluded, file) = conclude_request(&mut world, broken, &fixture.0.join("failed.json"));
    let error = format!("{:#}", concluded.unwrap_err());
    assert!(error.contains("Cannot start the race"), "{error}");
    assert_eq!(file["status"], "failed");
    assert_eq!(file["error"].as_str(), Some(error.as_str()));
    assert_eq!(file["result"], serde_json::Value::Null);
}

fn confirm_qualifying_completion(world: &mut World) {
    use crate::{
        race_ui::{Flow, Phase},
        simulation::Simulation,
    };
    use bevy::ecs::system::RunSystemOnce;
    world.resource_mut::<Flow>().phase = Phase::Racing;
    {
        let mut sim = world.non_send_mut::<Simulation>();
        assert!(sim.race.as_ref().unwrap().qualifying);
        assert!(sim.race.as_ref().unwrap().complete());
        assert!(sim.remaining() > 0);
        assert!(!sim.finished);
        let tick = sim.bridge.tick;
        let classification = serde_json::to_value(&sim.race).unwrap();
        sim.advance(20, [[1, 0, 0, 0]; crate::bridge::MAX_PLAYERS])
            .unwrap();
        assert_eq!(sim.bridge.tick, tick + 20);
        assert_eq!(serde_json::to_value(&sim.race).unwrap(), classification);
    }
    crate::render::check_drive_after(world, Duration::ZERO);
    assert_eq!(world.resource::<Flow>().phase, Phase::Racing);
    assert!(!world.non_send::<Simulation>().finished);
    world.run_system_once(crate::race_ui::paint).unwrap();
    assert!(
        world
            .query::<&crate::ui_theme::Notice>()
            .iter(world)
            .any(|text| { text.0 == "Qualifying complete. Press Enter to continue" })
    );
    world.resource_mut::<ButtonInput<Key>>().press(Key::Enter);
    crate::render::check_drive_after(world, Duration::ZERO);
    assert_eq!(world.resource::<Flow>().phase, Phase::Results);
    assert!(world.non_send::<Simulation>().finished);
}

// The synthetic course has parallel gates. Return past the first gate in
// reverse gear, then cross the finish in the racing direction for each full lap.
fn drive_qualifying_laps(sim: &mut crate::simulation::Simulation, slot: usize, laps: usize) {
    for lap in sim.race.as_ref().unwrap().racers[slot].lap_ticks.len()..laps {
        if lap > 0 {
            for _ in 0..2000 {
                let mut input = [[0; 4]; crate::bridge::MAX_PLAYERS];
                input[slot] = [0, 1, 0, 0];
                sim.advance(1, input).unwrap();
                if sim.current.cars[slot].values[0] < 130. {
                    break;
                }
            }
            assert!(sim.current.cars[slot].values[0] < 130.);
        }
        for _ in 0..2000 {
            let mut input = [[0; 4]; crate::bridge::MAX_PLAYERS];
            input[slot] = [1, 0, 0, 0];
            sim.advance(1, input).unwrap();
            if sim.race.as_ref().unwrap().racers[slot].lap_ticks.len() > lap {
                break;
            }
        }
        assert_eq!(
            sim.race.as_ref().unwrap().racers[slot].lap_ticks.len(),
            lap + 1
        );
    }
}

#[test]
fn qualifying_completion_load_repeat_and_continue_preserve_grid_and_race_rules() {
    use reverserally_game::settings::QualifyingSettings;
    let fixture = Fixture::new();
    let qualifying = QualifyingSettings {
        laps: 1,
        ..Default::default()
    };
    let points = reverserally_game::settings::Points {
        pole: 3,
        ..Default::default()
    };
    let mut world =
        season_world_with_qualifying(&fixture, "legacy", points, RaceDistance::Laps, qualifying);
    let path = world
        .resource::<Season>()
        .saved
        .as_ref()
        .unwrap()
        .path
        .clone();
    let original_profiles = profiles::read(&fixture.0.join("settings/profiles")).unwrap();
    let ids = world
        .non_send::<crate::simulation::Simulation>()
        .bridge
        .ids
        .clone();
    let bindings = world
        .non_send::<crate::simulation::Simulation>()
        .bridge
        .bindings
        .clone();
    assert!(world.resource::<Season>().qualifying());
    {
        let mut sim = world.non_send_mut::<crate::simulation::Simulation>();
        assert!(sim.race.as_ref().unwrap().qualifying);
        assert!(sim.bridge.world().unwrap().hotlap);
        assert!(!sim.tracks_profile_statistics());
        sim.log.settings.mode = crate::simulation::RunMode::Headless;
        for slot in [1, 0] {
            drive_qualifying_laps(&mut sim, slot, 1);
            if slot == 0 {
                // A slower full lap, rather than the later opening lap, sets this grid.
                sim.advance(100, [[0; 4]; crate::bridge::MAX_PLAYERS])
                    .unwrap();
            }
            drive_qualifying_laps(&mut sim, slot, 2);
        }
        assert_eq!(sim.race.as_ref().unwrap().qualifying_order(), [1, 0]);
        assert!(sim.race.as_ref().unwrap().complete());
        sim.log.settings.mode = crate::simulation::RunMode::Interactive;
    }
    confirm_qualifying_completion(&mut world);
    assert!(world.resource::<Season>().round_points.is_none());
    assert!(!fixture.0.join("track-records").exists());
    let saved = crate::seasons::SavedSeason::read(&path).unwrap();
    assert_eq!(saved.next_race(), Some(0));
    assert_eq!(saved.starting_grid(0), [1, 0]);
    assert_eq!(saved.pole(0), Some(1));
    assert_eq!(saved.points.pole, 3);
    assert!(!saved.needs_qualifying(0));
    assert_eq!(
        profiles::read(&fixture.0.join("settings/profiles")).unwrap(),
        original_profiles
    );
    crate::replay::verify(&fixture.0.join("run/qualifying-0001"), true).unwrap();
    let completed_qualifying = world
        .non_send::<crate::simulation::Simulation>()
        .race
        .as_ref()
        .unwrap()
        .clone();
    // Repeating qualifying clears its saved result while retaining the same stage.
    world.resource_mut::<crate::race_ui::Flow>().action = Some(crate::race_ui::Action::Restart);
    crate::render::check_drive(&mut world);
    assert!(
        crate::seasons::SavedSeason::read(&path)
            .unwrap()
            .needs_qualifying(0)
    );
    assert!(world.resource::<Season>().qualifying());
    world
        .resource_mut::<Season>()
        .record_result(&completed_qualifying)
        .unwrap();
    // Loading a resolved qualifier goes directly to the race, even after options change.
    world.insert_resource(ReturnToMenu);
    test_transition(&mut world);
    world
        .resource_mut::<Menu>()
        .preferences
        .as_mut()
        .unwrap()
        .preferences
        .game
        .qualifying
        .laps = 0;
    world.resource_mut::<Menu>().load_season(&path).unwrap();
    test_transition(&mut world);
    let sim = world.non_send::<crate::simulation::Simulation>();
    assert_eq!(world.resource::<Season>().race, 1);
    assert!(!world.resource::<Season>().qualifying());
    assert!(!sim.race.as_ref().unwrap().qualifying);
    assert!(!sim.bridge.world().unwrap().hotlap);
    assert_eq!(sim.log.launch.metadata.settings.fuel_mass, 10);
    assert_eq!(sim.log.launch.metadata.settings.damage, 1);
    for (driver, slot) in [(1, 0), (0, 1)] {
        let start = sim.bridge.world().unwrap().objects[slot].vec(4);
        assert_eq!(sim.current.cars[driver].values[0], f64::from(start[0]));
        assert_eq!(sim.current.cars[driver].values[2], f64::from(start[2]));
    }
    assert_eq!(sim.bridge.ids, ids);
    assert_eq!(sim.bridge.bindings, bindings);
    assert_eq!(sim.log.settings.pole, Some(1));
    assert_eq!(world.resource::<crate::race_ui::Flow>().pole, Some(1));
    finish_season_round(&mut world);
    {
        let sim = world.non_send::<crate::simulation::Simulation>();
        let race = sim.race.as_ref().unwrap();
        let without = race.classification(&points, None);
        let result = crate::seasons::SavedSeason::read(&path).unwrap().results[0]
            .clone()
            .unwrap();
        assert!(race.finish_order.contains(&1));
        assert_eq!(result.drivers[0].points, without[0].points);
        assert_eq!(result.drivers[1].points, without[1].points + 3);
        // Saved rounds must carry the pole bonus their rules award.
        let mut unscored = crate::seasons::SavedSeason::read(&path).unwrap();
        unscored.results[0].as_mut().unwrap().drivers[1].points -= 3;
        assert!(unscored.validate().is_err());
    }
    advance_past_results(&mut world);
    test_transition(&mut world);
    assert_eq!(world.resource::<Season>().race, 2);
    assert!(world.resource::<Season>().qualifying());
    assert_eq!(
        world
            .non_send::<crate::simulation::Simulation>()
            .log
            .launch
            .track
            .name,
        "round-0"
    );
}

#[test]
fn dynamic_skill_assignments_survive_qualifying_repeat_reload_and_new_round() {
    use reverserally_game::ai_skills::{Assignment, Mode};
    use reverserally_game::settings::QualifyingSettings;
    for single in [true, false] {
        let fixture = Fixture::new();
        let mut world = session_world_with_grid_rules(
            &fixture,
            "legacy",
            SessionRules {
                points: Default::default(),
                distance: RaceDistance::Laps,
                qualifying: QualifyingSettings {
                    laps: 1,
                    ..Default::default()
                },
                single,
                extended_starting_grid: true,
                count: 24,
                // Keep wave spacing fixed while checking skill assignments across rounds.
                wave_time: reverserally_game::physics::start_grid::WaveChoice::Fixed(
                    Default::default(),
                ),
                ai_baseline: BaselineMode::Auto,
            },
        );
        let path = world
            .resource::<Season>()
            .saved
            .as_ref()
            .unwrap()
            .path
            .clone();
        let assignment = world
            .non_send::<crate::simulation::Simulation>()
            .log
            .launch
            .metadata
            .ai_skill_assignment
            .clone();
        let captured: Assignment = assignment.clone();
        assert_eq!(captured.drivers.len(), 24);
        // Qualifying resolves before its laps, so the race resolves again.
        assert!(captured.after_qualifying());
        assert!(
            captured.drivers[..2]
                .iter()
                .all(|d| d.resolved_skill.is_none())
        );
        assert!(
            captured.drivers[2..]
                .iter()
                .all(|d| d.resolved_skill.is_some())
        );
        assert_eq!(
            world
                .resource::<Season>()
                .saved
                .as_ref()
                .unwrap()
                .config
                .ai_skill_assignments[0]
                .as_ref(),
            Some(&captured)
        );
        // Ending qualifying publishes its classification. Without laps of
        // qualifying's the race resolves the same allocation again, and its
        // capture is the round's from then on.
        world.resource_mut::<crate::race_ui::Flow>().phase = crate::race_ui::Phase::Paused;
        world.resource_mut::<crate::race_ui::Flow>().action =
            Some(crate::race_ui::Action::EndSession);
        crate::render::check_drive(&mut world);
        advance_past_results(&mut world);
        test_transition(&mut world);
        let mut raced = captured.clone();
        raced.adaptive.as_mut().unwrap().qualifying = false;
        let (assignment, captured) = (raced.clone(), raced);
        assert_eq!(
            crate::seasons::SavedSeason::read(&path)
                .unwrap()
                .ai_skill_assignments[0]
                .as_ref(),
            Some(&captured)
        );
        assert_eq!(
            world
                .non_send::<crate::simulation::Simulation>()
                .log
                .launch
                .metadata
                .ai_skill_assignment,
            assignment
        );
        world.resource_mut::<crate::race_ui::Flow>().action = Some(crate::race_ui::Action::Restart);
        crate::render::check_drive(&mut world);
        assert_eq!(
            world
                .non_send::<crate::simulation::Simulation>()
                .log
                .launch
                .metadata
                .ai_skill_assignment,
            assignment
        );
        world.insert_resource(ReturnToMenu);
        test_transition(&mut world);
        let profile_dir = fixture.0.join("settings/profiles");
        let mut driver = profiles::read(&profile_dir).unwrap().remove(2);
        driver.pace = 10;
        driver.skill = Some(0);
        profiles::save(&profile_dir, &driver).unwrap();
        world
            .resource_mut::<Menu>()
            .preferences
            .as_mut()
            .unwrap()
            .preferences
            .game
            .ai_skill_mode = Mode::Fixed;
        world.resource_mut::<Menu>().load_season(&path).unwrap();
        test_transition(&mut world);
        assert_eq!(
            world
                .non_send::<crate::simulation::Simulation>()
                .log
                .launch
                .metadata
                .ai_skill_assignment,
            assignment
        );
        assert_eq!(
            world
                .non_send::<crate::simulation::Simulation>()
                .bridge
                .world()
                .unwrap()
                .skills,
            captured
                .drivers
                .iter()
                .map(|d| d.resolved_skill)
                .collect::<Vec<_>>()
        );
        if !single {
            // Supply a structurally valid completed first round, then load the next one.
            world.insert_resource(ReturnToMenu);
            test_transition(&mut world);
            let mut config = crate::seasons::SavedSeason::read(&path).unwrap();
            config.points.positions = [0; 24];
            config.points.fastest_lap = 0;
            config.results[0] = Some(crate::seasons::RoundResult {
                session_ended: false,
                finish_order: (0..24).collect(),
                lap_meters: None,
                drivers: (0..24)
                    .map(|i| crate::seasons::DriverResult {
                        laps_led: u32::from(i == 0),
                        points: 0,
                        elapsed_ticks: 100,
                        lap_ticks: vec![100],
                        penalty_laps: Vec::new(),
                        retired: false,
                    })
                    .collect(),
            });
            config.write(&path, false).unwrap();
            world.resource_mut::<Menu>().load_season(&path).unwrap();
            test_transition(&mut world);
            let next = crate::seasons::SavedSeason::read(&path).unwrap();
            assert_eq!(next.ai_skill_assignments[0].as_ref(), Some(&captured));
            // Neither the profile nor race setup edits reach the season: the
            // round races the skill and AI mode the season started with.
            let started = next.entries.as_ref().unwrap()[2].skill;
            assert_ne!(started, Some(0));
            let mode = next.race_setup.unwrap().ai_skill_mode;
            assert_ne!(mode, Mode::Fixed);
            let assignment = next.ai_skill_assignments[1].as_ref().unwrap();
            assert_ne!(assignment.seed, captured.seed);
            assert_eq!(assignment.mode, mode);
            assert_eq!(assignment.drivers[2].profile_skill, started);
            // A season saved before it kept them takes race setup's choices.
            world.insert_resource(ReturnToMenu);
            test_transition(&mut world);
            let mut old = crate::seasons::SavedSeason::read(&path).unwrap();
            old.race_setup = None;
            old.ai_skill_assignments[1] = None;
            old.write(&path, false).unwrap();
            world.resource_mut::<Menu>().load_season(&path).unwrap();
            test_transition(&mut world);
            let old = crate::seasons::SavedSeason::read(&path).unwrap();
            assert_eq!(
                old.ai_skill_assignments[1].as_ref().unwrap().mode,
                Mode::Fixed
            );
        }
    }
}

#[test]
fn ending_partial_qualifying_uses_best_laps_saves_results_and_preserves_replay() {
    use crate::race_ui::{Action, Flow, Phase};
    use bevy::ecs::system::RunSystemOnce;
    for distance in [QualifyingDistance::Laps, QualifyingDistance::Minutes] {
        let fixture = Fixture::new();
        let mut world = season_world_with_qualifying(
            &fixture,
            "rrr",
            Default::default(),
            RaceDistance::Laps,
            QualifyingSettings {
                distance,
                laps: 3,
                minutes: 3,
                ..default()
            },
        );
        let profiles_before = profiles::read(&fixture.0.join("settings/profiles")).unwrap();
        let path;
        let before;
        let racers;
        let tick;
        {
            let mut sim = world.non_send_mut::<crate::simulation::Simulation>();
            path = sim.log.path.clone();
            sim.log.settings.mode = crate::simulation::RunMode::Headless;
            drive_qualifying_laps(&mut sim, 1, 2);
            let race = sim.race.as_ref().unwrap();
            assert!(!race.complete());
            assert_eq!(race.racers[0].best_lap(), None);
            assert!(race.racers[1].best_lap().is_some());
            racers = serde_json::to_value(&race.racers).unwrap();
            tick = sim.bridge.tick;
            before = sim.bridge.world().unwrap().fields();
            sim.log.settings.mode = crate::simulation::RunMode::Interactive;
        }
        world.resource_mut::<Flow>().phase = Phase::Paused;
        world.run_system_once(crate::race_ui::paint).unwrap();
        assert!(
            world
                .query::<&Text>()
                .iter(&world)
                .any(|t| t.0 == "End session")
        );
        world.resource_mut::<Flow>().action = Some(Action::RequestEndSession);
        crate::render::check_drive_after(&mut world, Duration::from_secs(2));
        assert_eq!(world.resource::<Flow>().phase, Phase::Paused);
        assert_eq!(
            world.resource::<Flow>().confirmation,
            Some(Action::EndSession)
        );
        assert_eq!(
            world
                .non_send::<crate::simulation::Simulation>()
                .bridge
                .tick,
            tick
        );
        world.resource_mut::<ButtonInput<Key>>().press(Key::Enter);
        world
            .run_system_once(crate::race_ui::pause_keyboard)
            .unwrap();
        crate::render::check_drive_after(&mut world, Duration::ZERO);
        assert_eq!(world.resource::<Flow>().phase, Phase::Results);
        assert!(!world.contains_resource::<NextRace>());
        {
            let sim = world.non_send::<crate::simulation::Simulation>();
            assert!(sim.finished);
            assert_eq!(sim.remaining(), 0);
            assert_eq!(sim.bridge.tick, tick);
            assert_eq!(sim.bridge.world().unwrap().fields(), before);
            let race = sim.race.as_ref().unwrap();
            assert!(race.complete());
            assert!(race.session_ended);
            assert_eq!(race.finish_order, [1, 0]);
            assert_eq!(serde_json::to_value(&race.racers).unwrap(), racers);
            assert_eq!(sim.log.manifest["race"]["status"], "finished");
            assert_eq!(sim.log.manifest["status"], "completed");
        }
        assert_eq!(
            profiles::read(&fixture.0.join("settings/profiles")).unwrap(),
            profiles_before
        );
        assert!(!fixture.0.join("track-records").exists());
        let saved = world.resource::<Season>().saved.as_ref().unwrap();
        let saved_path = saved.path.clone();
        let saved = crate::seasons::SavedSeason::read(&saved.path).unwrap();
        let result = saved.qualifying_results[0].as_ref().unwrap();
        assert!(result.dnf.is_empty());
        assert_eq!(result.best_laps[0], None);
        assert!(result.best_laps[1].is_some());
        assert_eq!(saved.starting_grid(0), [1, 0]);
        let current = fs::read(&saved_path).unwrap();
        let document: serde_json::Value = serde_json::from_slice(&current).unwrap();
        assert!(document["qualifying_results"][0].get("skipped").is_none());
        for skipped in [false, true] {
            let mut retired = document.clone();
            retired["qualifying_results"][0]["skipped"] = json!(skipped);
            let bytes = serde_json::to_vec(&retired).unwrap();
            fs::write(&saved_path, &bytes).unwrap();
            assert!(crate::seasons::SavedSeason::read(&saved_path).is_err());
            assert_eq!(fs::read(&saved_path).unwrap(), bytes);
        }
        fs::write(&saved_path, current).unwrap();
        crate::replay::verify_binary(&path, true).unwrap();
        let mut reader = reverserally_game::recording::Reader::open(&path).unwrap();
        reader.seek(reader.ticks).unwrap();
        assert_eq!(reader.ticks, tick);
        // The recording ends on the last driving state, before the menu decision.
        let packet = reader.observation(0).unwrap();
        assert_eq!(
            serde_json::to_value(
                crate::race::recording::restore_recorded(
                    &reader.schema,
                    packet.race.clone(),
                    None,
                    &reader.history,
                    &reader.history.ids
                )
                .unwrap()
            )
            .unwrap()["racers"],
            racers
        );
        advance_past_results(&mut world);
        test_transition(&mut world);
        assert!(!world.resource::<Season>().qualifying());
        let sim = world.non_send::<crate::simulation::Simulation>();
        assert_eq!(sim.log.launch.metadata.roster[1].grid_slot, Some(0));
        assert_eq!(sim.log.launch.metadata.roster[0].grid_slot, Some(1));
    }
}

#[test]
fn qualifying_timeout_saves_dnf_and_replay_and_waits_for_enter_laps() {
    qualifying_timeout_saves_dnf_and_replay_and_waits_for_enter_case(QualifyingDistance::Laps);
}

#[test]
fn qualifying_timeout_saves_dnf_and_replay_and_waits_for_enter_minutes() {
    qualifying_timeout_saves_dnf_and_replay_and_waits_for_enter_case(QualifyingDistance::Minutes);
}

fn qualifying_timeout_saves_dnf_and_replay_and_waits_for_enter_case(distance: QualifyingDistance) {
    use bevy::ecs::system::RunSystemOnce;
    use reverserally_game::settings::{QualifyingDistance, QualifyingSettings};
    let fixture = Fixture::new();
    let mut world = season_world_with_qualifying(
        &fixture,
        "rrr",
        Default::default(),
        RaceDistance::Laps,
        QualifyingSettings {
            distance,
            laps: 1,
            minutes: 1,
            ..default()
        },
    );
    world.resource_mut::<crate::race_ui::Flow>().phase = crate::race_ui::Phase::Racing;
    let path;
    {
        let mut sim = world.non_send_mut::<crate::simulation::Simulation>();
        path = sim.log.path.clone();
        sim.log.settings.mode = crate::simulation::RunMode::Headless;
        if distance == QualifyingDistance::Minutes {
            for _ in 0..6 {
                sim.advance(1000, [[0; 4]; crate::bridge::MAX_PLAYERS])
                    .unwrap();
            }
            assert_eq!(
                sim.race.as_ref().unwrap().qualifying_finish_tick,
                Some(6000)
            );
        }
        drive_qualifying_laps(
            &mut sim,
            0,
            if distance == QualifyingDistance::Laps {
                2
            } else {
                1
            },
        );
        assert!(sim.race.as_ref().unwrap().racers[0].complete());
        let deadline = sim.race.as_ref().unwrap().qualifying_finish_tick.unwrap()
            + crate::race::FINISH_TIMEOUT_TICKS;
        while sim.bridge.tick < deadline {
            let ticks = (deadline - sim.bridge.tick).min(1000) as usize;
            sim.advance(ticks, [[0; 4]; crate::bridge::MAX_PLAYERS])
                .unwrap();
        }
        let race = sim.race.as_ref().unwrap();
        assert!(race.complete());
        assert!(race.racers[1].dnf);
        assert_eq!(race.racers[1].elapsed_ticks, deadline);
        assert_eq!(race.finish_order, [0, 1]);
        race.validate(&race.ids).unwrap();
    }
    confirm_qualifying_completion(&mut world);
    let sim = world.non_send::<crate::simulation::Simulation>();
    assert_eq!(sim.log.manifest["race"]["participants"][1]["status"], "dnf");
    world.run_system_once(crate::race_ui::paint).unwrap();
    assert!(world.query::<&Text>().iter(&world).any(|t| t.0 == "DNF"));
    let saved = world.resource::<Season>().saved.as_ref().unwrap();
    let saved = crate::seasons::SavedSeason::read(&saved.path).unwrap();
    let result = saved.qualifying_results[0].as_ref().unwrap();
    assert_eq!(result.dnf, [false, true]);
    assert_eq!(
        result.best_laps[0].is_some(),
        distance == QualifyingDistance::Laps
    );
    assert_eq!(result.best_laps[1], None);
    assert_eq!(saved.starting_grid(0), [0, 1]);
    let mut invalid = saved.clone();
    invalid.qualifying_results[0].as_mut().unwrap().dnf.pop();
    assert!(invalid.validate().is_err());
    // The timed case records a minute of idle cars before its timeout, so
    // only the lap case regenerates the timeout DNF tick by tick.
    crate::replay::verify_binary(&path, distance == QualifyingDistance::Laps).unwrap();
}

#[test]
fn timed_qualifying_continues_to_timed_race_without_extra_qualifying_laps() {
    use reverserally_game::settings::{QualifyingDistance, QualifyingSettings};
    let fixture = Fixture::new();
    let mut world = season_world_with_qualifying(
        &fixture,
        "legacy",
        Default::default(),
        RaceDistance::Minutes,
        QualifyingSettings {
            start: reverserally_game::settings::QualifyingStart::Flying,
            distance: QualifyingDistance::Minutes,
            minutes: 1,
            ..Default::default()
        },
    );
    let profiles_before = profiles::read(&fixture.0.join("settings/profiles")).unwrap();
    let path = world
        .resource::<Season>()
        .saved
        .as_ref()
        .unwrap()
        .path
        .clone();
    {
        let mut sim = world.non_send_mut::<crate::simulation::Simulation>();
        sim.log.settings.mode = crate::simulation::RunMode::Headless;
        for _ in 0..6 {
            sim.advance(1000, [[0; 4]; crate::bridge::MAX_PLAYERS])
                .unwrap();
        }
        assert_eq!(sim.bridge.tick, 6000);
        assert!(sim.remaining() > 0);
        assert!(!sim.race.as_ref().unwrap().complete());
        assert!(sim.race.as_ref().unwrap().finish_order.is_empty());
        for slot in [0, 1] {
            for _ in 0..2000 {
                let mut input = [[0; 4]; crate::bridge::MAX_PLAYERS];
                input[slot] = [1, 0, 0, 0];
                sim.advance(1, input).unwrap();
                if sim.race.as_ref().unwrap().racers[slot].complete() {
                    break;
                }
            }
        }
        assert!(sim.remaining() > 0);
        assert_eq!(sim.race.as_ref().unwrap().final_lap_target, None);
        assert!(
            sim.race
                .as_ref()
                .unwrap()
                .racers
                .iter()
                .all(|r| r.lap_ticks.len() == 1)
        );
        sim.log.settings.mode = crate::simulation::RunMode::Interactive;
    }
    confirm_qualifying_completion(&mut world);
    assert_eq!(
        profiles::read(&fixture.0.join("settings/profiles")).unwrap(),
        profiles_before
    );
    assert!(
        crate::seasons::SavedSeason::read(&path)
            .unwrap()
            .qualifying_results[0]
            .is_some()
    );
    advance_past_results(&mut world);
    assert!(world.contains_resource::<NextRace>());
    test_transition(&mut world);
    let sim = world.non_send::<crate::simulation::Simulation>();
    assert_eq!(sim.bridge.tick, 0);
    assert_eq!(world.resource::<Season>().race, 1);
    assert!(!sim.race.as_ref().unwrap().qualifying);
    assert_eq!(
        sim.race.as_ref().unwrap().distance_label(),
        "1 min + 2 laps"
    );
    assert!(!sim.bridge.world().unwrap().hotlap);
    assert_eq!(sim.log.launch.metadata.settings.fuel_mass, 10);
}

#[test]
fn qualifying_replay_regeneration_resume_and_reset_preserve_complete_world() {
    let f = Fixture::new();
    f.qualifying_route(false);
    for distance in ["laps", "minutes"] {
        let path = f.0.join(format!("qual-{distance}.rrr"));
        let (bridge, ready) = crate::bridge::Bridge::start(
            &f.0,
            json!({"roster":f.0.join("roster.json"),"track":f.0.join("test.trk"),
                "palette":f.0.join("test.pal"),"no_scenery":true,
                "qualifying":{"distance":distance,"length":3}}),
        )
        .unwrap();
        let mut sim = crate::simulation::Simulation::new(
            bridge,
            ready,
            &path,
            json!({"points":reverserally_game::settings::Points::default(),"recording":"rrr","diagnostic_replay":true,"mode":"headless", "lap_database_path":f.0.join("rr.sqlite")}),
            Some(60),
            None,
        )
        .unwrap();
        assert!(sim.race.as_ref().unwrap().qualifying);
        let db = rusqlite::Connection::open(f.0.join("rr.sqlite")).unwrap();
        let disabled:u32=db.query_row("SELECT COUNT(*) FROM sessions WHERE json_extract(context_json,'$.traffic.enabled')=0 AND json_extract(context_json,'$.traffic.sample_hz')=0",[],|r|r.get(0)).unwrap();
        assert_eq!(disabled, if distance == "laps" { 1 } else { 2 });
        let qualifying: u32 = db.query_row(
            "SELECT COUNT(*) FROM sessions WHERE mode='qualifying' AND json_extract(context_json,'$.mode')='qualifying'",
            [], |r| r.get(0),
        ).unwrap();
        assert_eq!(qualifying, disabled);
        drop(db);
        let neutral = [[0; 4]; crate::bridge::MAX_PLAYERS];
        sim.advance(20, neutral).unwrap();
        let race_at_20 = serde_json::to_value(&sim.race).unwrap();
        let checkpoint = sim.bridge.checkpoint().unwrap();
        let restored =
            reverserally_game::session::Session::from_checkpoint(checkpoint, &json!({})).unwrap();
        reverserally_game::assert_same_fields!(restored.world, sim.bridge.world().unwrap());
        sim.advance(10, neutral).unwrap();
        let expected = sim.bridge.world().unwrap().fields();
        sim.finish("completed", None).unwrap();
        crate::replay::verify_binary(&path, true).unwrap();
        let mut playback = crate::simulation::Simulation::open_replay(
            &path,
            &f.0.join(format!("continued-{distance}.rrr")),
        )
        .unwrap();
        playback.seek_replay(20).unwrap();
        assert_eq!(serde_json::to_value(&playback.race).unwrap(), race_at_20);
        playback.resume_replay(true, None).unwrap();
        playback.log.settings.mode = crate::simulation::RunMode::Headless;
        assert!(playback.bridge.world().unwrap().hotlap);
        playback.advance(10, neutral).unwrap();
        assert_eq!(playback.bridge.world().unwrap().fields(), expected);
        playback.reset().unwrap();
        assert_eq!(serde_json::to_value(&playback.race).unwrap(), race_at_20);
        playback.finish("completed", None).unwrap();
    }
}

#[test]
fn season_grid_moves_cars_without_reordering_identity_controls_or_saved_results() {
    use reverserally_game::settings::{Points, StartingOrder};
    // With two drivers Random gives one of these grids; its resolution is
    // covered by season_starting_order_keeps_first_grid_and_resolves_points_ties_and_random.
    for mode in [StartingOrder::Points, StartingOrder::PointsReversed] {
        let fixture = Fixture::new();
        let awards = Points {
            positions: [
                6, 10, 4, 2, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
            ],
            fastest_lap: 0,
            lead_lap: 0,
            most_laps_led: 0,
            pole: 0,
        };
        let mut world = season_world_with_points(&fixture, "legacy", awards);
        let initial = world.non_send::<crate::simulation::Simulation>().current;
        let ids = world
            .non_send::<crate::simulation::Simulation>()
            .bridge
            .ids
            .clone();
        let bindings = world
            .non_send::<crate::simulation::Simulation>()
            .bridge
            .bindings
            .clone();
        let roster = world
            .non_send::<crate::simulation::Simulation>()
            .log
            .launch
            .metadata
            .roster
            .clone();
        let path = world
            .resource::<Season>()
            .saved
            .as_ref()
            .unwrap()
            .path
            .clone();
        {
            let mut season = world.resource_mut::<Season>();
            let saved = season.saved.as_mut().unwrap();
            let mut config = saved.config.clone();
            config.starting_order = mode;
            saved.update(config).unwrap();
        }
        finish_season_round(&mut world);
        let config = crate::seasons::SavedSeason::read(&path).unwrap();
        let grid = config.starting_grid(1);
        if mode == StartingOrder::Points {
            assert_eq!(grid, [1, 0]);
        }
        if mode == StartingOrder::PointsReversed {
            assert_eq!(grid, [0, 1]);
        }
        let first_bytes = fs::read(&path).unwrap();
        verify_season_round(&fixture.0.join("run"));
        advance_past_results(&mut world);
        test_transition(&mut world);
        let physical = world
            .non_send::<crate::simulation::Simulation>()
            .bridge
            .world()
            .unwrap()
            .fields();
        for (slot, &driver) in grid.iter().enumerate() {
            let sim = world.non_send::<crate::simulation::Simulation>();
            assert_eq!(
                &sim.current.cars[driver].values[..3],
                &initial.cars[slot].values[..3]
            );
            assert_eq!(
                sim.log.launch.metadata.roster[driver].grid_slot,
                Some(slot as u8)
            );
            assert_eq!(
                sim.log.launch.metadata.roster[driver].profile_id,
                roster[driver].profile_id
            );
        }
        assert_eq!(
            world.non_send::<crate::simulation::Simulation>().bridge.ids,
            ids
        );
        assert_eq!(
            world
                .non_send::<crate::simulation::Simulation>()
                .bridge
                .bindings,
            bindings
        );
        assert_eq!(world.resource::<Season>().total_points(0), 6);
        assert_eq!(world.resource::<Season>().total_points(1), 10);
        assert_only_new_round_skill_capture(&path, &first_bytes, 1);
        // Loading uses captured season rules even after options change.
        world.insert_resource(ReturnToMenu);
        test_transition(&mut world);
        world
            .resource_mut::<Menu>()
            .preferences
            .as_mut()
            .unwrap()
            .preferences
            .game
            .starting_order = StartingOrder::Random;
        world.resource_mut::<Menu>().load_season(&path).unwrap();
        test_transition(&mut world);
        assert_eq!(
            physical,
            world
                .non_send::<crate::simulation::Simulation>()
                .bridge
                .world()
                .unwrap()
                .fields()
        );
        finish_season_round(&mut world);
        let second = world
            .non_send::<crate::simulation::Simulation>()
            .log
            .path
            .clone();
        verify_season_round(&second);
        let sim = world.non_send::<crate::simulation::Simulation>();
        let stats_roster = &sim.log.launch.metadata.roster;
        let saved = world.resource::<Season>().saved.as_ref().unwrap();
        assert_eq!(
            saved.config.driver_ids[0],
            stats_roster[0].profile_id.as_deref().unwrap()
        );
        assert_eq!(
            saved.config.results[1].as_ref().unwrap().drivers[0].points,
            6
        );
        assert_eq!(
            saved.config.results[1].as_ref().unwrap().drivers[1].points,
            10
        );
        world.resource_mut::<crate::race_ui::Flow>().action = Some(crate::race_ui::Action::Restart);
        crate::render::check_drive(&mut world);
        assert_eq!(
            physical,
            world
                .non_send::<crate::simulation::Simulation>()
                .bridge
                .world()
                .unwrap()
                .fields()
        );
        // Single races ignore the season setting and retain the menu roster order.
        world.insert_resource(ReturnToMenu);
        test_transition(&mut world);
        let mut menu = world.resource_mut::<Menu>();
        setup::switch_mode(&mut menu, setup::Mode::Single);
        menu.selected_tracks = vec![2];
        menu.preferences
            .as_mut()
            .unwrap()
            .preferences
            .game
            .starting_order = mode;
        menu.start().unwrap();
        assert!(menu.pending_season.is_none());
        let entries: serde_json::Value = serde_json::from_slice(
            &fs::read(menu.pending.as_ref().unwrap().roster.as_ref().unwrap()).unwrap(),
        )
        .unwrap();
        assert_eq!(entries[0]["profile_id"], json!(roster[0].profile_id));
        assert_eq!(entries[1]["profile_id"], json!(roster[1].profile_id));
        assert!(
            entries
                .as_array()
                .unwrap()
                .iter()
                .all(|entry| entry.get("grid_slot").is_none())
        );
    }
}

fn assert_only_new_round_skill_capture(path: &std::path::Path, before: &[u8], round: usize) {
    let expected: serde_json::Value = serde_json::from_slice(before).unwrap();
    let mut actual: serde_json::Value = serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
    assert!(expected["ai_skill_assignments"][round].is_null());
    assert!(actual["ai_skill_assignments"][round].is_object());
    actual["ai_skill_assignments"][round] = serde_json::Value::Null;
    assert_eq!(actual, expected);
}

#[test]
fn resumed_season_updates_profile_points_places_and_repeated_final_round_once() {
    let fixture = Fixture::new();
    let points = reverserally_game::settings::Points {
        positions: [
            31, 12, 7, 4, 2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        ],
        fastest_lap: 1,
        lead_lap: 0,
        most_laps_led: 0,
        pole: 0,
    };
    let mut world = season_world_with_points(&fixture, "legacy", points);
    let directory = fixture.0.join("settings/profiles");
    let path = world
        .resource::<Season>()
        .saved
        .as_ref()
        .unwrap()
        .path
        .clone();
    finish_season_round(&mut world);
    world
        .non_send_mut::<crate::simulation::Simulation>()
        .flush_result_history();
    let results_db = rusqlite::Connection::open(fixture.0.join("rr.sqlite")).unwrap();
    let recorded_season: (String, u32) = results_db
        .query_row(
            "SELECT season_id,round_number FROM current_results_v1",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap();
    assert_eq!(
        recorded_season,
        (
            world
                .resource::<Season>()
                .saved
                .as_ref()
                .unwrap()
                .config
                .season_id
                .clone(),
            1
        )
    );
    let mut winner = profiles::read_one(&directory.join("default-02.json")).unwrap();
    assert_eq!(winner.statistics.total_points, 32);
    assert_eq!(winner.statistics.seasons(), 0);
    winner.name = "Renamed winner".into();
    winner.primary_color = [10, 20, 30];
    profiles::save(&directory, &winner).unwrap();
    world.insert_resource(ReturnToMenu);
    test_transition(&mut world);
    world.resource_mut::<Menu>().load_season(&path).unwrap();
    test_transition(&mut world);
    for round in 2..=3 {
        assert_eq!(world.resource::<Season>().race, round);
        finish_season_round(&mut world);
        if round == 2 {
            assert_eq!(
                profiles::read_one(&directory.join("default-02.json"))
                    .unwrap()
                    .statistics
                    .seasons(),
                0
            );
            advance_past_results(&mut world);
            test_transition(&mut world);
        }
    }
    let winner = profiles::read_one(&directory.join("default-02.json")).unwrap();
    assert_eq!(winner.name, "Renamed winner");
    assert_eq!(winner.primary_color, [10, 20, 30]);
    assert_eq!(winner.statistics.total_points, 96);
    assert_eq!(
        winner.statistics.season_finishes,
        [
            1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0
        ]
    );
    let second = profiles::read_one(&directory.join("default-01.json")).unwrap();
    assert_eq!(second.statistics.total_points, 36);
    assert_eq!(
        second.statistics.season_finishes,
        [
            0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0
        ]
    );
    let archived = path
        .parent()
        .unwrap()
        .join("finished")
        .join(path.file_name().unwrap());
    assert_eq!(
        world.resource::<Season>().saved.as_ref().unwrap().path,
        archived
    );
    assert!(!path.exists());
    world.resource_mut::<crate::race_ui::Flow>().action = Some(crate::race_ui::Action::Restart);
    crate::render::check_drive(&mut world);
    assert_eq!(
        world.resource::<Season>().saved.as_ref().unwrap().path,
        path
    );
    assert!(!archived.exists());
    world
        .non_send_mut::<crate::simulation::Simulation>()
        .flush_result_history();
    assert_eq!(
        results_db
            .query_row("SELECT COUNT(*) FROM current_results_v1", [], |r| r
                .get::<_, u32>(0))
            .unwrap(),
        2
    );
    assert_eq!(results_db.query_row("SELECT COUNT(*) FROM result_events_v1 WHERE event='invalidated' AND reason='repeat'",[],|r|r.get::<_,u32>(0)).unwrap(),1);
    assert_eq!(
        crate::seasons::SavedSeason::read(&path)
            .unwrap()
            .next_race(),
        Some(2)
    );
    finish_season_round(&mut world);
    world
        .non_send_mut::<crate::simulation::Simulation>()
        .flush_result_history();
    assert_eq!(
        results_db
            .query_row("SELECT COUNT(*) FROM current_results_v1", [], |r| r
                .get::<_, u32>(0))
            .unwrap(),
        3
    );
    assert_eq!(
        results_db
            .query_row(
                "SELECT COUNT(*) FROM results_v1 WHERE round_number=3",
                [],
                |r| r.get::<_, u32>(0)
            )
            .unwrap(),
        2
    );
    assert_eq!(
        world.resource::<Season>().saved.as_ref().unwrap().path,
        archived
    );
    assert!(!path.exists());
    assert_eq!(
        profiles::read_one(&directory.join("default-02.json"))
            .unwrap()
            .statistics
            .total_points,
        128
    );
    assert_eq!(
        profiles::read_one(&directory.join("default-02.json"))
            .unwrap()
            .statistics
            .seasons(),
        1
    );
    assert_eq!(world.resource::<Season>().total_points(0), 96);
    let roster = world
        .non_send::<crate::simulation::Simulation>()
        .log
        .launch
        .metadata
        .roster
        .clone();
    // Equal season totals award a win to both profiles.
    let mut tied = crate::seasons::SavedSeason::read(&archived).unwrap();
    tied.points.positions = [0; 24];
    tied.points.fastest_lap = 0;
    for result in tied.results.iter_mut().flatten() {
        for driver in &mut result.drivers {
            driver.points = 0;
        }
    }
    tied.validate().unwrap();
    let award = tied.profile_result(&roster).unwrap();
    assert!(award.awards.iter().all(|a| a.position == 1));
    reverserally_game::profile_stats::apply(&directory, &award).unwrap();
    assert_eq!(
        profiles::read_one(&directory.join("default-01.json"))
            .unwrap()
            .statistics
            .season_finishes,
        [
            1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0
        ]
    );
}

#[test]
fn saved_season_distances_resume_with_standings_and_practice_stays_single_track() {
    use crate::seasons::{RoundResult, SavedSeason};
    for distance in [RaceDistance::Minutes, RaceDistance::Kilometers] {
        let fixture = Fixture::new();
        let mut world =
            season_world_with_distance(&fixture, "legacy", Default::default(), distance);
        let path = world
            .resource::<Season>()
            .saved
            .as_ref()
            .unwrap()
            .path
            .clone();
        let sim = world.non_send::<crate::simulation::Simulation>();
        let race = sim.race.as_ref().unwrap();
        let meters = race.kilometer_distance.as_ref().map(|d| d.lap_meters);
        let mut completed = race.clone();
        assert_eq!(
            race.minutes,
            (distance == RaceDistance::Minutes).then_some(1)
        );
        assert_eq!(
            race.kilometer_distance.is_some(),
            distance == RaceDistance::Kilometers
        );
        let laps = if distance == RaceDistance::Minutes {
            4
        } else {
            race.target_laps as usize
        };
        world.insert_resource(ReturnToMenu);
        test_transition(&mut world);
        let mut config = SavedSeason::read(&path).unwrap();
        assert_eq!(config.rules(0).laps, 0);
        assert_eq!(
            config.rules(0).minutes,
            (distance == RaceDistance::Minutes).then_some(1)
        );
        assert_eq!(
            config.rules(0).kilometers,
            (distance == RaceDistance::Kilometers).then_some(1)
        );
        // Exercise saved-result conversion with synthetic completed race rows.
        completed.finish_order = vec![0, 1];
        for (i, driver) in completed.racers.iter_mut().enumerate() {
            let count = if i == 1 && distance == RaceDistance::Minutes {
                3
            } else {
                laps
            };
            driver.target_laps = count as u32;
            driver.lap_ticks = vec![2000 + i as u64 * 1000; count].into();
            driver.elapsed_ticks = driver.lap_ticks.iter().sum();
            driver.events = (0..count)
                .map(|lap| crate::race::GateEvent {
                    tick: (lap as u64 + 1) * (2000 + i as u64 * 1000),
                    gate: driver.gate_count(),
                    completed_laps: lap as u32 + 1,
                    crossing_fraction: 0.5,
                })
                .collect();
        }
        config.results[0] = Some(RoundResult::from_race(&completed, &config.points, None));
        assert_eq!(config.results[0].as_ref().unwrap().lap_meters, meters);
        config.write(&path, false).unwrap();
        let saved = fs::read(&path).unwrap();
        let mut invalid = config.clone();
        invalid.results[0].as_mut().unwrap().drivers[0]
            .lap_ticks
            .pop();
        assert!(invalid.write(&path, false).is_err());
        assert_eq!(fs::read(&path).unwrap(), saved);
        {
            let mut menu = world.resource_mut::<Menu>();
            let args = menu.preferences.as_mut().unwrap();
            args.laps = Some(7);
            args.minutes = Some(8);
            args.kilometers = Some(9);
            menu.load_season(&path).unwrap();
            let pending = menu.pending.as_ref().unwrap();
            assert_eq!(pending.laps, None);
            assert_eq!(pending.minutes, config.rules(0).minutes);
            assert_eq!(pending.kilometers, config.rules(0).kilometers);
        }
        test_transition(&mut world);
        assert!(
            crate::render::active(&world),
            "{}",
            world.resource::<Menu>().status
        );
        assert_eq!(world.resource::<Season>().race, 2);
        assert_eq!(world.resource::<Season>().total_points(0), 11);
        assert_eq!(world.resource::<Season>().total_points(1), 6);
        assert_eq!(
            world
                .non_send::<crate::simulation::Simulation>()
                .race
                .as_ref()
                .unwrap()
                .minutes,
            config.rules(0).minutes
        );
        assert_only_new_round_skill_capture(&path, &saved, 1);
        world.insert_resource(ReturnToMenu);
        test_transition(&mut world);
        {
            // Seasons always race; practice belongs to race setup, on one track.
            let mut menu = world.resource_mut::<Menu>();
            setup::switch_mode(&mut menu, setup::Mode::Single);
            menu.laps = 0;
            menu.minutes = 0;
            menu.kilometers = 0;
            menu.selected_tracks.truncate(1);
            menu.start().unwrap();
            assert!(menu.pending_season.is_none());
            let args = menu.pending.as_ref().unwrap();
            assert_eq!(
                (args.laps, args.minutes, args.kilometers),
                (None, None, None)
            );
        }
    }
}

#[test]
fn season_drivers_keep_their_starting_cars_and_colours_and_follow_current_names_and_controls() {
    let fixture = Fixture::new();
    let mut world = season_world(&fixture, "legacy");
    let path = world
        .resource::<Season>()
        .saved
        .as_ref()
        .unwrap()
        .path
        .clone();
    let bytes = fs::read(&path).unwrap();
    let document: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(
        document["schema"],
        json!(reverserally_game::data_migration::SEASON.stamp())
    );
    assert_eq!(document["driver_ids"], json!(["default-02", "default-01"]));
    assert!(document.get("roster").is_none());
    // The season's own name, never a driver's.
    assert_eq!(document["name"], "My season");
    let entries = crate::seasons::SavedSeason::read(&path)
        .unwrap()
        .entries
        .unwrap();
    assert_eq!(entries.len(), 2);
    let started = entries[0].clone();
    assert!(started.car.is_absolute());
    for field in [
        "bindings",
        "recovery_binding",
        "car",
        "car_index",
        "controller",
        "skill",
        "primary_color",
        "secondary_color",
        "statistics_epoch",
    ] {
        assert!(document.get(field).is_none());
    }
    world.insert_resource(ReturnToMenu);
    test_transition(&mut world);
    let directory = fixture.0.join("settings/profiles");
    let profile_path = directory.join("default-02.json");
    let mut driver = profiles::read_one(&profile_path).unwrap();
    driver.name = "Current profile".into();
    driver.controller = "ai".into();
    driver.skill = Some(110);
    driver.primary_color = [10, 20, 30];
    driver.secondary_color = [40, 50, 60];
    driver.bindings = ["KeyI", "KeyK", "KeyJ", "KeyL"].map(str::to_owned);
    driver.car = fixture.0.join("current.car");
    fs::copy(fixture.0.join("test.car"), &driver.car).unwrap();
    profiles::save(&directory, &driver).unwrap();
    let error = world.resource_mut::<Menu>().load_season(&path).unwrap_err();
    assert!(format!("{error:#}").contains("Captured AI controller differs"));
    assert_eq!(fs::read(&path).unwrap(), bytes);
    driver.controller = "human".into();
    driver.skill = None;
    profiles::save(&directory, &driver).unwrap();
    let mut human = reverserally_game::profile_stats::reset(&directory, "default-01").unwrap();
    human.recovery_binding = Some("Numpad1".into());
    profiles::save(&directory, &human).unwrap();
    world.resource_mut::<Menu>().drivers.clear();
    world.resource_mut::<Menu>().load_season(&path).unwrap();
    let pending = world.resource::<Menu>().pending.as_ref().unwrap();
    let roster: serde_json::Value =
        serde_json::from_slice(&fs::read(pending.roster.as_ref().unwrap()).unwrap()).unwrap();
    // The name, controller and controls follow the profile; the car and
    // colours stay as the season started.
    assert_eq!(roster[0]["profile_id"], driver.id);
    assert_eq!(roster[0]["name"], driver.name);
    assert_eq!(roster[0]["car"], json!(started.car));
    assert_ne!(roster[0]["car"], json!(driver.car));
    assert_eq!(roster[0]["controller"], "human");
    assert!(roster[0].get("skill").is_none());
    assert_eq!(roster[0]["primary_color"], json!(started.primary_color));
    assert_eq!(roster[0]["secondary_color"], json!(started.secondary_color));
    assert_eq!(roster[0]["bindings"], json!(driver.bindings));
    assert_eq!(roster[1]["bindings"], json!(human.bindings));
    assert_eq!(roster[1]["recovery_binding"], json!(human.recovery_binding));
    assert_eq!(roster[1]["statistics_epoch"], 1);
    assert_eq!(roster[1]["input_slot"], 1);
    assert_eq!(fs::read(&path).unwrap(), bytes);
    // A season car that has gone stops the round with its path.
    let mut moved = crate::seasons::SavedSeason::read(&path).unwrap();
    moved.entries.as_mut().unwrap()[0].car = fixture.0.join("gone.car");
    fs::write(&path, serde_json::to_vec(&moved).unwrap()).unwrap();
    let error = world.resource_mut::<Menu>().load_season(&path).unwrap_err();
    assert!(format!("{error:#}").contains("gone.car"), "{error:#}");
    fs::write(&path, &bytes).unwrap();
    // Seasons saved before entries existed race the current profiles.
    let mut old = crate::seasons::SavedSeason::read(&path).unwrap();
    old.entries = None;
    fs::write(&path, serde_json::to_vec(&old).unwrap()).unwrap();
    world.resource_mut::<Menu>().load_season(&path).unwrap();
    let pending = world.resource::<Menu>().pending.as_ref().unwrap();
    let roster: serde_json::Value =
        serde_json::from_slice(&fs::read(pending.roster.as_ref().unwrap()).unwrap()).unwrap();
    assert_eq!(roster[0]["car"], json!(driver.car));
    assert_eq!(roster[0]["primary_color"], json!(driver.primary_color));
    fs::write(&path, &bytes).unwrap();
    fs::remove_file(&profile_path).unwrap();
    let error = world.resource_mut::<Menu>().load_season(&path).unwrap_err();
    assert!(format!("{error:#}").contains("default-02"));
    assert_eq!(fs::read(&path).unwrap(), bytes);
    fs::write(&profile_path, b"{broken").unwrap();
    assert!(world.resource_mut::<Menu>().load_season(&path).is_err());
    assert_eq!(fs::read(&path).unwrap(), bytes);
}

#[test]
fn season_saves_require_qualifying_configuration_and_all_round_slots() {
    let fixture = Fixture::new();
    let world = season_world(&fixture, "legacy");
    let path = world
        .resource::<Season>()
        .saved
        .as_ref()
        .unwrap()
        .path
        .clone();
    let current: serde_json::Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    for field in ["default_rules", "races", "qualifying_results"] {
        let mut old = current.clone();
        old.as_object_mut().unwrap().remove(field);
        let original = serde_json::to_vec(&old).unwrap();
        fs::write(&path, &original).unwrap();
        assert!(crate::seasons::SavedSeason::read(&path).is_err());
        assert_eq!(fs::read(&path).unwrap(), original);
    }
    for field in ["qualifying", "lighting", "reverse_track", "laps"] {
        let mut incomplete = current.clone();
        incomplete["default_rules"]
            .as_object_mut()
            .unwrap()
            .remove(field);
        assert!(serde_json::from_value::<crate::seasons::SavedSeason>(incomplete).is_err());
    }
    let mut old = current;
    old["qualifying_results"] = json!([]);
    let original = serde_json::to_vec(&old).unwrap();
    fs::write(&path, &original).unwrap();
    assert!(crate::seasons::SavedSeason::read(&path).is_err());
    assert_eq!(fs::read(&path).unwrap(), original);
}

#[test]
fn season_saves_reject_embedded_driver_data_and_invalid_profile_ids() {
    let fixture = Fixture::new();
    let mut world = season_world(&fixture, "legacy");
    let path = world
        .resource::<Season>()
        .saved
        .as_ref()
        .unwrap()
        .path
        .clone();
    finish_season_round(&mut world);
    let original = fs::read(&path).unwrap();
    let mut document: serde_json::Value = serde_json::from_slice(&original).unwrap();
    assert_eq!(
        document["schema"],
        json!(reverserally_game::data_migration::SEASON.stamp())
    );
    assert_eq!(document["driver_ids"], json!(["default-02", "default-01"]));
    assert!(document.get("roster").is_none());
    assert_eq!(
        crate::seasons::SavedSeason::read(&path)
            .unwrap()
            .next_race(),
        Some(1)
    );
    let mut invalid = crate::seasons::SavedSeason::read(&path).unwrap();
    for current in ["default_rules", "races", "qualifying_results"] {
        let mut invalid = document.clone();
        let value = invalid.as_object_mut().unwrap().remove(current).unwrap();
        invalid["unknown_option"] = value;
        assert!(serde_json::from_value::<crate::seasons::SavedSeason>(invalid).is_err());
    }
    for ids in [
        vec!["default-01".into(); 2],
        vec!["../default-01".into()],
        vec![],
    ] {
        invalid.driver_ids = ids;
        assert!(invalid.write(&path, false).is_err());
        assert_eq!(fs::read(&path).unwrap(), original);
    }
    document["roster"] = json!(
        world
            .non_send::<crate::simulation::Simulation>()
            .log
            .launch
            .metadata
            .roster
    );
    fs::write(&path, serde_json::to_vec(&document).unwrap()).unwrap();
    let before = fs::read(&path).unwrap();
    let error = crate::seasons::SavedSeason::read(&path)
        .err()
        .unwrap()
        .to_string();
    assert!(error.contains("unknown field `roster`"));
    assert_eq!(fs::read(&path).unwrap(), before);
    document.as_object_mut().unwrap().remove("driver_ids");
    document["schema"] = json!(1);
    fs::write(&path, serde_json::to_vec(&document).unwrap()).unwrap();
    assert!(crate::seasons::SavedSeason::read(&path).is_err());
}

#[test]
fn saved_season_resumes_next_round_and_updates_the_original_file() {
    use bevy::ecs::system::RunSystemOnce;
    let fixture = Fixture::new();
    let custom = reverserally_game::settings::Points {
        positions: [
            25, 12, 9, 7, 5, 3, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        ],
        fastest_lap: 7,
        lead_lap: 0,
        most_laps_led: 0,
        pole: 0,
    };
    let mut world = season_world_with_points(&fixture, "legacy", custom);
    let path = world
        .resource::<Season>()
        .saved
        .as_ref()
        .unwrap()
        .path
        .clone();
    let read = || crate::seasons::SavedSeason::read(&path).unwrap();
    let season_id = read().season_id;
    assert_eq!(path.parent().unwrap(), fixture.0.join("seasons"));
    assert_eq!(
        read()
            .tracks()
            .iter()
            .map(|p| p.file_stem().unwrap().to_str().unwrap())
            .collect::<Vec<_>>(),
        ["round-2", "round-0", "round-1"]
    );
    assert_eq!(read().next_race(), Some(0));
    finish_season_round(&mut world);
    assert_eq!(read().next_race(), Some(1));
    assert_eq!(
        read().results[0]
            .as_ref()
            .unwrap()
            .drivers
            .iter()
            .map(|d| d.points)
            .collect::<Vec<_>>(),
        [32, 12]
    );
    verify_season_round(&fixture.0.join("run"));
    world.insert_resource(ReturnToMenu);
    test_transition(&mut world);
    // Discard the old Season resource and replace mutable preferences/profiles.
    assert!(!world.contains_resource::<Season>());
    world.resource_mut::<Menu>().drivers.clear();
    let config = fixture.0.join("settings/settings.json");
    let mut options = reverserally_game::settings::read(&config).unwrap();
    options.points = reverserally_game::settings::Points {
        positions: [100; 24],
        fastest_lap: 0,
        lead_lap: 0,
        most_laps_led: 0,
        pole: 0,
    };
    options.consumables.damage = 100;
    reverserally_game::settings::save(&config, &options).unwrap();
    world
        .resource_mut::<Menu>()
        .preferences
        .as_mut()
        .unwrap()
        .preferences = options;
    world
        .resource_mut::<Menu>()
        .preferences
        .as_mut()
        .unwrap()
        .settings_file = Some(config.clone());
    let completed = fs::read(&path).unwrap();
    world.resource_mut::<Menu>().load_season(&path).unwrap();
    assert_eq!(fs::read(&path).unwrap(), completed);
    test_transition(&mut world);
    assert!(
        crate::render::active(&world),
        "{}",
        world.resource::<Menu>().status
    );
    assert_eq!(world.resource::<Season>().race, 2);
    assert_eq!(world.resource::<Season>().total_points(0), 32);
    assert_eq!(world.resource::<Season>().total_points(1), 12);
    assert_eq!(
        world.resource::<crate::race_ui::Flow>().phase,
        crate::race_ui::Phase::Briefing
    );
    let sim = world.non_send::<crate::simulation::Simulation>();
    assert_eq!(sim.log.launch.track.name, "round-0");
    assert_eq!(sim.log.settings.points, Some(custom));
    assert_eq!(sim.log.launch.metadata.settings.damage, 0);
    assert_eq!(sim.log.launch.metadata.roster[0].label, "AI 1");
    finish_season_round(&mut world);
    assert_eq!(read().next_race(), Some(2));
    let second = world
        .non_send::<crate::simulation::Simulation>()
        .log
        .path
        .clone();
    verify_season_round(&second);
    assert_eq!(world.resource::<Season>().total_points(0), 64);
    // Repeating marks this round unfinished on disk immediately.
    world.resource_mut::<crate::race_ui::Flow>().action = Some(crate::race_ui::Action::Restart);
    crate::render::check_drive(&mut world);
    assert_eq!(read().next_race(), Some(1));
    assert_eq!(world.resource::<Season>().total_points(0), 32);
    finish_season_round(&mut world);
    assert_eq!(world.resource::<Season>().total_points(0), 64);
    let repeated = world
        .non_send::<crate::simulation::Simulation>()
        .log
        .path
        .clone();
    verify_season_round(&repeated);
    advance_past_results(&mut world);
    test_transition(&mut world);
    assert_eq!(world.resource::<Season>().race, 3);
    finish_season_round(&mut world);
    let final_path = world
        .non_send::<crate::simulation::Simulation>()
        .log
        .path
        .clone();
    verify_season_round(&final_path);
    let archived = path
        .parent()
        .unwrap()
        .join("finished")
        .join(path.file_name().unwrap());
    assert_eq!(
        world.resource::<Season>().saved.as_ref().unwrap().path,
        archived
    );
    assert!(!path.exists());
    let finished = crate::seasons::SavedSeason::read(&archived).unwrap();
    assert_eq!(finished.next_race(), None);
    assert_eq!(finished.season_id, season_id);
    assert_eq!(world.resource::<Season>().total_points(0), 96);
    assert_eq!(world.resource::<Season>().champions(), [0]);
    assert_eq!(fs::read_dir(fixture.0.join("seasons")).unwrap().count(), 1);
    assert_eq!(
        fs::read_dir(fixture.0.join("seasons/finished"))
            .unwrap()
            .count(),
        1
    );
    world.insert_resource(ReturnToMenu);
    test_transition(&mut world);
    world.init_resource::<crate::preview::State>();
    let browser = world
        .spawn((
            Action::Navigate(setup::Screen::Seasons),
            Interaction::Pressed,
            BackgroundColor(PAPER),
        ))
        .id();
    world.run_system_once(buttons).unwrap();
    world.despawn(browser);
    {
        // The finished season is listed from seasons/finished and cannot continue.
        let mut menu = world.resource_mut::<Menu>();
        let entries = &menu.modals.seasons.entries;
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].path, archived);
        assert_eq!(entries[0].season.as_ref().unwrap().next_race(), None);
        super::season_editor::hub::act(&mut menu, super::season_editor::hub::Edit::Continue);
        assert!(menu.pending.is_none());
    }
    let final_bytes = fs::read(&archived).unwrap();
    assert!(
        world
            .resource_mut::<Menu>()
            .load_season(&archived)
            .unwrap_err()
            .to_string()
            .contains("complete")
    );
    assert_eq!(fs::read(&archived).unwrap(), final_bytes);
}

#[test]
fn season_relocation_failures_preserve_both_files_and_allow_retry() {
    let fixture = Fixture::new();
    let mut world = season_world(&fixture, "legacy");
    finish_season_round(&mut world);
    let saved = world.resource::<Season>().saved.as_ref().unwrap();
    let path = saved.path.clone();
    let original = fs::read(&path).unwrap();
    let mut complete = saved.config.clone();
    let result = complete.results[0].clone();
    complete.results.fill(result);
    let directory = path.parent().unwrap().join("finished");
    let archived = directory.join(path.file_name().unwrap());
    let mut save = crate::seasons::Save {
        path: path.clone(),
        config: saved.config.clone(),
    };

    // A blocked archive directory must leave the active save resumable.
    fs::write(&directory, b"blocked directory").unwrap();
    assert!(save.update(complete.clone()).is_err());
    assert_eq!(save.path, path);
    assert_eq!(save.config.next_race(), Some(1));
    assert_eq!(fs::read(&path).unwrap(), original);
    fs::remove_file(&directory).unwrap();
    fs::create_dir(&directory).unwrap();
    // Never overwrite an existing archive with the same filename.
    fs::write(&archived, b"another season").unwrap();
    assert!(save.update(complete.clone()).is_err());
    assert_eq!(fs::read(&path).unwrap(), original);
    assert_eq!(fs::read(&archived).unwrap(), b"another season");
    fs::remove_file(&archived).unwrap();
    let writable = fs::metadata(&path).unwrap().permissions();
    let mut readonly = writable.clone();
    readonly.set_readonly(true);
    fs::set_permissions(&path, readonly).unwrap();
    assert!(save.update(complete.clone()).is_err());
    assert!(!archived.exists());
    assert_eq!(fs::read(&path).unwrap(), original);
    fs::set_permissions(&path, writable).unwrap();
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        // If publication succeeds but the source cannot be removed, roll back
        // the destination and retain both the saved and in-memory progress.
        let locked = fs::OpenOptions::new()
            .read(true)
            .share_mode(1)
            .open(&path)
            .unwrap();
        assert!(save.update(complete.clone()).is_err());
        assert!(!archived.exists());
        assert_eq!(fs::read(&path).unwrap(), original);
        assert_eq!(save.path, path);
        assert_eq!(save.config.next_race(), Some(1));
        drop(locked);
    }
    save.update(complete.clone()).unwrap();
    assert_eq!(save.path, archived);
    assert!(!path.exists());
    assert_eq!(
        crate::seasons::SavedSeason::read(&archived)
            .unwrap()
            .season_id,
        complete.season_id
    );
    let final_bytes = fs::read(&archived).unwrap();
    let mut unfinished = complete;
    *unfinished.results.last_mut().unwrap() = None;
    // Reopening a final round has the same no-overwrite guarantee.
    fs::write(&path, b"another active season").unwrap();
    assert!(save.update(unfinished.clone()).is_err());
    assert_eq!(save.path, archived);
    assert_eq!(save.config.next_race(), None);
    assert_eq!(fs::read(&archived).unwrap(), final_bytes);
    assert_eq!(fs::read(&path).unwrap(), b"another active season");
    fs::remove_file(&path).unwrap();
    save.update(unfinished).unwrap();
    assert_eq!(save.path, path);
    assert!(!archived.exists());
    assert_eq!(
        crate::seasons::SavedSeason::read(&path)
            .unwrap()
            .next_race(),
        Some(2)
    );
}

#[test]
fn season_save_validation_and_failures_preserve_completed_results() {
    let fixture = Fixture::new();
    let mut world = season_world(&fixture, "legacy");
    let path = world
        .resource::<Season>()
        .saved
        .as_ref()
        .unwrap()
        .path
        .clone();
    finish_season_round(&mut world);
    let original = fs::read(&path).unwrap();
    let saved = crate::seasons::SavedSeason::read(&path).unwrap();
    let mut invalid = saved.clone();
    invalid.schema = reverserally_game::release::Version::parse("9.0.0").unwrap();
    assert!(invalid.write(&path, false).is_err());
    invalid = saved.clone();
    invalid.results[0].as_mut().unwrap().drivers[0].points += 1;
    assert!(invalid.write(&path, false).is_err());
    invalid = saved.clone();
    invalid.results.swap(0, 1);
    assert!(invalid.write(&path, false).is_err());
    invalid = saved.clone();
    invalid.results[0].as_mut().unwrap().finish_order = vec![0, 0];
    assert!(invalid.write(&path, false).is_err());
    invalid = saved.clone();
    invalid.results[0].as_mut().unwrap().drivers[0]
        .lap_ticks
        .clear();
    assert!(invalid.write(&path, false).is_err());
    assert!(saved.write(&path, true).is_err());
    assert_eq!(fs::read(&path).unwrap(), original);
    let writable = fs::metadata(&path).unwrap().permissions();
    let mut readonly = writable.clone();
    readonly.set_readonly(true);
    fs::set_permissions(&path, readonly).unwrap();
    assert!(world.resource_mut::<Season>().repeat_round().is_err());
    assert_eq!(world.resource::<Season>().total_points(0), 11);
    assert_eq!(fs::read(&path).unwrap(), original);
    fs::set_permissions(&path, writable.clone()).unwrap();
    world.insert_resource(ReturnToMenu);
    test_transition(&mut world);
    // Missing assets are diagnosed before launching; the saved progress survives.
    fs::remove_file(fixture.0.join("round-0.trk")).unwrap();
    world.resource_mut::<Menu>().load_season(&path).unwrap();
    test_transition(&mut world);
    assert!(!crate::render::active(&world));
    assert!(
        world
            .resource::<Menu>()
            .status
            .contains("Cannot start driving")
    );
    assert_eq!(fs::read(&path).unwrap(), original);
    fs::write(&path, b"{broken").unwrap();
    assert!(world.resource_mut::<Menu>().load_season(&path).is_err());
    assert!(world.resource::<Menu>().pending.is_none());
    assert_eq!(fs::read(&path).unwrap(), b"{broken");
    // A failed completed-round save reports the error and keeps the earlier round.
    fs::write(&path, &original).unwrap();
    fs::copy(fixture.0.join("round-1.trk"), fixture.0.join("round-0.trk")).unwrap();
    world.resource_mut::<Menu>().load_season(&path).unwrap();
    test_transition(&mut world);
    let original = fs::read(&path).unwrap();
    let mut readonly = writable.clone();
    readonly.set_readonly(true);
    fs::set_permissions(&path, readonly).unwrap();
    finish_season_round(&mut world);
    assert!(world.contains_resource::<ReturnToMenu>());
    test_transition(&mut world);
    assert!(
        world
            .resource::<Menu>()
            .status
            .contains("Season file is read-only")
    );
    assert_eq!(fs::read(&path).unwrap(), original);
    fs::set_permissions(&path, writable).unwrap();
}

#[test]
fn reverse_pre_race_reads_sqlite_record_and_captured_car_without_using_forward_trk() {
    use bevy::ecs::system::RunSystemOnce;
    let fixture = Fixture::new();
    let source = fixture.0.join("test.trk");
    let original = fs::read(&source).unwrap();
    let definition = picture_definition(
        Definition::from_bytes(&fs::read(fixture.0.join("test.car")).unwrap()[8..8 + 1344])
            .unwrap(),
    );
    let options = json!({"roster":fixture.0.join("roster.json"),"track":source,
        "palette":fixture.0.join("test.pal"),"no_scenery":true,"reverse_track":true,"laps":20});
    let (bridge, ready) = crate::bridge::Bridge::start(&fixture.0, options).unwrap();
    let hash = ready.track.course_sha256.clone();
    let database = seed_reverse_record_laps(&fixture, &hash, &definition);
    let sim = crate::simulation::Simulation::new(
        bridge,
        ready,
        &fixture.0.join("reverse.rrr"),
        json!({"points":reverserally_game::settings::Points::default(),"recording":"rrr","diagnostic_replay":true,
            "mode":"interactive","lap_database_path":database}),
        None,
        Some(20),
    )
    .unwrap();
    assert_eq!(
        sim.log.launch.track.records.best().unwrap().centiseconds,
        740
    );
    fs::remove_file(fixture.0.join("test.car")).unwrap();
    let mut world = World::new();
    world.insert_non_send(sim);
    world.insert_resource(crate::race_ui::Flow::new(true));
    world.insert_resource(UiScale::default());
    world.insert_resource(Assets::<Image>::default());
    world.init_resource::<crate::race_ui::Cards>();
    world.spawn(Window::default());
    assert!(
        wait_until(|| {
            world.run_system_once(crate::race_ui::cards).unwrap();
            world.run_system_once(crate::race_ui::paint).unwrap();
            world
                .query::<&Name>()
                .iter(&world)
                .any(|n| n.as_str() == "Reverse record car")
        }),
        "Reverse car picture did not load"
    );
    let labels: Vec<_> = world
        .query::<&Text>()
        .iter(&world)
        .map(|t| t.0.clone())
        .collect();
    for label in ["Track record", "Reverse driver", "0:07.40", "Reverse laps"] {
        assert!(labels.iter().any(|s| s == label), "{labels:?}");
    }
    assert!(
        !labels
            .iter()
            .any(|s| s.contains("From TRK") || s == "0:07.40*")
    );
    assert_eq!(fs::read(&source).unwrap(), original);
}

#[test]
fn one_lap_live_races_do_not_set_records_or_edit_tracks() {
    let fixture = Fixture::new();
    let mut world = season_world(&fixture, "legacy");
    let track = fixture.0.join("round-2.trk");
    let original = fs::read(&track).unwrap();
    finish_season_round(&mut world);

    {
        let mut sim = world.non_send_mut::<crate::simulation::Simulation>();
        sim.finished = false;
        sim.finish("completed", None).unwrap();
        assert!(sim.log.launch.track.records.best().is_none());
        assert!(sim.race.as_ref().unwrap().racers[0].best_lap().is_some());
        let source = sim.log.path.clone();
        crate::replay::verify(&source, false).unwrap();
        sim.reset().unwrap();
        assert!(sim.log.launch.track.records.best().is_none());
    }
    assert_eq!(fs::read(&track).unwrap(), original);
    world.resource_mut::<Season>().repeat_round().unwrap();
    world.resource_mut::<crate::race_ui::Flow>().reset();
    finish_season_round(&mut world);
    advance_past_results(&mut world);
    test_transition(&mut world);
    // These fixture tracks share identical original bytes, so the next briefing loads the same record.
    let sim = world.non_send::<crate::simulation::Simulation>();
    assert!(sim.log.launch.track.records.best().is_none());
}

#[test]
fn standings_use_total_distance_and_lap_deficits_at_the_winners_finish() {
    let fixture = Fixture::new();
    let mut world = season_world(&fixture, "legacy");
    let mut sim = world.non_send_mut::<crate::simulation::Simulation>();
    sim.log.launch.track.lap_length_meters = 279;
    let race = sim.race.as_mut().unwrap();
    race.finish_order = vec![0, 1];
    for racer in &mut race.racers {
        racer.target_laps = 3;
        racer.lap_ticks = vec![1000; 3].into();
    }
    race.racers[0].elapsed_ticks = 3000;
    race.racers[1].elapsed_ticks = 3102;
    race.racers[1].events = vec![crate::race::GateEvent {
        tick: 2000,
        gate: 2,
        completed_laps: 2,
        crossing_fraction: 0.5,
    }];
    assert_eq!(crate::race_ui::distance(&sim), "3 laps / 0.837 km");
    assert_eq!(crate::race_ui::performance(&sim, 0), "100.44 kph");
    assert_eq!(crate::race_ui::performance(&sim, 1), "+1.02s");
    sim.race.as_mut().unwrap().racers[1].events[0].completed_laps = 1;
    assert_eq!(crate::race_ui::performance(&sim, 1), "+1 lap");
    sim.race.as_mut().unwrap().racers[1].events.clear();
    assert_eq!(crate::race_ui::performance(&sim, 1), "+2 laps");
    sim.race.as_mut().unwrap().minutes = Some(2);
    assert_eq!(
        crate::race_ui::distance(&sim),
        "2 min + 2 laps / 0.279 km per lap"
    );
    sim.race.as_mut().unwrap().final_lap_target = Some(4);
    assert_eq!(crate::race_ui::distance(&sim), "2 min + 2 laps / 1.116 km");
}

#[test]
fn season_race_again_repeats_current_round_and_next_briefing_can_exit() {
    let fixture = Fixture::new();
    let mut world = season_world(&fixture, "legacy");
    finish_season_round(&mut world);
    assert_eq!(world.resource::<Season>().total_points(0), 11);
    world.resource_mut::<crate::race_ui::Flow>().action = Some(crate::race_ui::Action::Restart);
    crate::render::check_drive(&mut world);
    assert_eq!(
        world.resource::<crate::race_ui::Flow>().phase,
        crate::race_ui::Phase::Briefing
    );
    assert_eq!(
        world
            .non_send::<crate::simulation::Simulation>()
            .bridge
            .tick,
        0
    );
    assert_eq!(
        world
            .non_send::<crate::simulation::Simulation>()
            .log
            .launch
            .track
            .name,
        "round-2"
    );
    assert_eq!(world.resource::<Season>().tracks.len(), 2);
    assert_eq!(world.resource::<Season>().total_points(0), 0);
    crate::replay::verify(&fixture.0.join("run"), false).unwrap();
    finish_season_round(&mut world);
    assert_eq!(world.resource::<Season>().total_points(0), 11);
    advance_past_results(&mut world);
    test_transition(&mut world);
    assert_eq!(
        world.resource::<crate::race_ui::Flow>().phase,
        crate::race_ui::Phase::Briefing
    );
    assert_eq!(
        world
            .non_send::<crate::simulation::Simulation>()
            .log
            .launch
            .track
            .name,
        "round-0"
    );
    world.resource_mut::<ButtonInput<Key>>().press(Key::Escape);
    crate::render::check_drive(&mut world);
    assert_eq!(
        world.resource::<crate::race_ui::Flow>().phase,
        crate::race_ui::Phase::Paused
    );
    world.resource_mut::<crate::race_ui::Flow>().action = Some(crate::race_ui::Action::Leave);
    crate::render::check_drive(&mut world);
    test_transition(&mut world);
    assert!(!crate::render::active(&world));
    assert!(!world.contains_resource::<Season>());
    crate::replay::verify(&fixture.0.join("run/restart-0001"), false).unwrap();
    crate::replay::verify(&fixture.0.join("run/race-0002"), false).unwrap();
}

#[test]
fn season_results_replay_preserves_saved_standings_and_continues_the_season() {
    let fixture = Fixture::new();
    let points = reverserally_game::settings::Points {
        positions: [
            25, 12, 9, 7, 5, 3, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        ],
        fastest_lap: 7,
        lead_lap: 0,
        most_laps_led: 0,
        pole: 0,
    };
    let mut world = season_world_with_points(&fixture, "legacy", points);
    finish_season_round(&mut world);
    let path = world
        .resource::<Season>()
        .saved
        .as_ref()
        .unwrap()
        .path
        .clone();
    let saved = fs::read(&path).unwrap();
    let physical_world = reverserally_game::physics::persistence::capture(
        world
            .non_send::<crate::simulation::Simulation>()
            .bridge
            .world()
            .unwrap(),
    );
    world.resource_mut::<crate::race_ui::Flow>().action = Some(crate::race_ui::Action::OpenReplay);
    let deadline = std::time::Instant::now() + Duration::from_secs(10);
    while world
        .non_send::<crate::simulation::Simulation>()
        .playback
        .is_none()
    {
        assert!(std::time::Instant::now() < deadline);
        crate::render::check_drive(&mut world);
    }
    assert_eq!(world.resource::<Season>().total_points(0), 32);
    assert_eq!(world.resource::<Season>().total_points(1), 12);
    assert_eq!(world.resource::<crate::race_ui::Flow>().points, points);
    world
        .non_send_mut::<crate::simulation::Simulation>()
        .seek_replay(0)
        .unwrap();
    crate::render::check_drive(&mut world);
    assert_eq!(fs::read(&path).unwrap(), saved);
    world.resource_mut::<crate::replay_ui::Controls>().action =
        Some(crate::replay_ui::Action::Return);
    crate::render::check_drive(&mut world);
    assert!(
        world
            .non_send::<crate::simulation::Simulation>()
            .playback
            .is_none()
    );
    assert_eq!(
        world.resource::<crate::race_ui::Flow>().phase,
        crate::race_ui::Phase::Results
    );
    assert_eq!(world.resource::<crate::race_ui::Flow>().points, points);
    assert_eq!(world.resource::<Season>().total_points(0), 32);
    assert_eq!(fs::read(&path).unwrap(), saved);
    assert_eq!(
        physical_world,
        reverserally_game::physics::persistence::capture(
            world
                .non_send::<crate::simulation::Simulation>()
                .bridge
                .world()
                .unwrap(),
        )
    );
    advance_past_results(&mut world);
    test_transition(&mut world);
    assert_eq!(world.resource::<Season>().race, 2);
    assert_eq!(world.resource::<Season>().total_points(0), 32);
    assert_eq!(
        world.resource::<crate::race_ui::Flow>().phase,
        crate::race_ui::Phase::Briefing
    );
    assert_eq!(world.resource::<crate::race_ui::Flow>().points, points);
    world.insert_resource(ReturnToMenu);
    test_transition(&mut world);
    verify_season_round(&fixture.0.join("run"));
    verify_season_round(&fixture.0.join("run/race-0002"));
}

#[test]
fn season_points_follow_finish_order_and_repeats_replace_results() {
    use bevy::ecs::system::RunSystemOnce;
    let fixture = Fixture::new();
    let mut world = season_world(&fixture, "legacy");
    finish_season_round(&mut world);
    let mut race = world
        .non_send::<crate::simulation::Simulation>()
        .race
        .as_ref()
        .unwrap()
        .clone();
    race.racers = vec![race.racers[0].clone(); 6];
    race.finish_order = vec![5, 3, 1, 4, 0, 2];
    let mut season = Season {
        args: Args::try_parse_from(["game"]).unwrap(),
        tracks: [PathBuf::from("next.trk")].into(),
        race: 1,
        points: vec![0; 6],
        round_points: None,
        saved: None,
        request: None,
    };
    season.record_result(&race).unwrap();
    season.record_result(&race).unwrap();
    let totals = |season: &Season| (0..6).map(|i| season.total_points(i)).collect::<Vec<_>>();
    assert_eq!(totals(&season), [2, 5, 1, 7, 3, 11]);
    assert!(season.champions().is_empty());
    season.repeat_round().unwrap();
    assert_eq!(totals(&season), [0; 6]);
    race.finish_order.reverse();
    season.record_result(&race).unwrap();
    assert_eq!(totals(&season), [7, 3, 11, 2, 5, 1]);
    // Prior-round points are fixed; the last round can be repeated independently.
    season.points = season.round_points.take().unwrap();
    season.tracks.clear();
    race.finish_order.reverse();
    season.record_result(&race).unwrap();
    assert_eq!(totals(&season), [9, 8, 12, 9, 8, 12]);
    assert_eq!(season.champions(), [2, 5]);
    season.repeat_round().unwrap();
    race.racers[2].reset();
    race.finish_order.retain(|&i| i != 2);
    season.record_result(&race).unwrap();
    assert!(season.round_points.is_none());
    assert!(season.champions().is_empty());
    assert_eq!(
        crate::race_ui::earned_points(&race, 2, &Default::default()),
        0
    );

    // The actual post-race UI exposes earned/season points and the champion.
    world.run_system_once(crate::race_ui::paint).unwrap();
    let labels: Vec<_> = world
        .query::<&Text>()
        .iter(&world)
        .map(|text| text.0.clone())
        .collect();
    assert!(labels.iter().any(|s| s == "Official standings"));
    assert!(!labels.iter().any(|s| s == "Championship points"));
    assert!(labels.iter().any(|s| s.ends_with("L1 (+1)")));
    assert!(!labels.iter().any(|s| s.starts_with("Season champion")));
    world.resource_mut::<Season>().tracks.clear();
    world.resource_mut::<crate::race_ui::Flow>().results_page = crate::race_ui::ResultsPage::Season;
    world.run_system_once(crate::race_ui::paint).unwrap();
    let labels: Vec<_> = world
        .query::<&Text>()
        .iter(&world)
        .map(|text| text.0.clone())
        .collect();
    assert!(
        labels.iter().any(|s| s == "Season champion: AI 1"),
        "{labels:?}"
    );
}

#[test]
fn fastest_lap_bonus_uses_any_lap_and_can_change_the_season_champion() {
    let fixture = Fixture::new();
    let mut world = season_world(&fixture, "legacy");
    finish_season_round(&mut world);
    let mut race = world
        .non_send::<crate::simulation::Simulation>()
        .race
        .as_ref()
        .unwrap()
        .clone();
    race.racers = vec![race.racers[0].clone(); 6];
    race.finish_order = vec![5, 3, 1, 4, 0, 2];
    for (driver, racer) in race.racers.iter_mut().enumerate() {
        racer.target_laps = 2;
        racer.lap_ticks = vec![150 + driver as u64, 110 + driver as u64].into();
    }
    race.racers[2].lap_ticks = vec![200, 90].into();
    let points = |race: &crate::race::Session| {
        (0..6)
            .map(|driver| crate::race_ui::earned_points(race, driver, &Default::default()))
            .collect::<Vec<_>>()
    };
    // The sixth-place driver receives the bonus for lap two.
    assert_eq!(points(&race), [1, 4, 1, 6, 2, 10]);
    let custom = reverserally_game::settings::Points {
        positions: [
            0, 0, 0, 0, 0, 100, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        ],
        fastest_lap: 100,
        lead_lap: 0,
        most_laps_led: 0,
        pole: 0,
    };
    assert_eq!(crate::race_ui::earned_points(&race, 2, &custom), 200);
    assert_eq!(crate::race_ui::earned_points(&race, 5, &custom), 0);
    let disabled = reverserally_game::settings::Points {
        fastest_lap: 0,
        ..Default::default()
    };
    assert_eq!(crate::race_ui::earned_points(&race, 2, &disabled), 0);
    race.racers[3].lap_ticks[0] = 90;
    assert_eq!(points(&race), [1, 4, 1, 7, 2, 10]);
    let mut season = Season {
        args: Args::try_parse_from(["game"]).unwrap(),
        tracks: Default::default(),
        race: 2,
        points: vec![0, 0, 10, 0, 0, 0],
        round_points: None,
        saved: None,
        request: None,
    };
    season.record_result(&race).unwrap();
    season.record_result(&race).unwrap();
    assert_eq!(season.total_points(2), 11);
    assert_eq!(season.champions(), [2]);
    season.repeat_round().unwrap();
    race.racers[5].lap_ticks[1] = 80;
    season.record_result(&race).unwrap();
    assert_eq!(season.total_points(2), 10);
    assert_eq!(season.total_points(5), 11);
    assert_eq!(season.champions(), [5]);
    race.racers[0].reset();
    race.finish_order.retain(|&driver| driver != 0);
    assert_eq!(points(&race), [0, 4, 1, 6, 2, 10]);
    race.reset();
    assert_eq!(points(&race), [0; 6]);
}

#[test]
fn twenty_four_car_awards_reach_results_seasons_and_profile_recovery() {
    let fixture = Fixture::new();
    let custom = reverserally_game::settings::Points {
        positions: std::array::from_fn(|i| (24 - i) as u32),
        fastest_lap: 5,
        lead_lap: 100,
        most_laps_led: 100,
        pole: 0,
    };
    let mut world =
        season_world_with_grid(&fixture, "legacy", custom, RaceDistance::Laps, true, 24);
    let directory = fixture.0.join("settings/profiles");
    let blocked_id = &world
        .resource::<Season>()
        .saved
        .as_ref()
        .unwrap()
        .config
        .driver_ids[11];
    let blocked_path = directory.join(format!("{blocked_id}.json"));
    let permissions = fs::metadata(&blocked_path).unwrap().permissions();
    let mut readonly = permissions.clone();
    readonly.set_readonly(true);
    fs::set_permissions(&blocked_path, readonly).unwrap();
    let race = {
        let mut sim = world.non_send_mut::<crate::simulation::Simulation>();
        let race = sim.race.as_mut().unwrap();
        race.finish_order = (0..24).rev().collect();
        for (i, racer) in race.racers.iter_mut().enumerate() {
            racer.elapsed_ticks = 400;
            racer.lap_ticks = vec![300 + i as u64].into();
            racer.events = vec![crate::race::GateEvent {
                tick: 300 + i as u64,
                gate: racer.gate_count(),
                completed_laps: 1,
                crossing_fraction: 0.5,
            }];
        }
        let race = race.clone();
        let checkpoint = sim.bridge.checkpoint().unwrap();
        sim.finish("completed", None).unwrap();
        assert!(sim.profile_statistics_error.is_some());
        sim.flush_result_history();
        assert!(sim.result_database_error.is_none());
        assert_eq!(sim.bridge.checkpoint().unwrap(), checkpoint);
        race
    };
    fs::set_permissions(&blocked_path, permissions).unwrap();
    assert!(
        reverserally_game::profile_stats::recover(&directory)
            .unwrap()
            .is_empty()
    );
    // Retrying the live award after journal recovery must not count it twice.
    world
        .non_send_mut::<crate::simulation::Simulation>()
        .finish("completed", None)
        .unwrap();
    let outcomes = race.classification(&custom, None);
    for (driver, outcome) in outcomes.iter().enumerate() {
        assert_eq!(outcome.position_points, driver as u32 + 1);
        assert_eq!(outcome.lead_lap_points, if driver == 0 { 100 } else { 0 });
        assert_eq!(outcome.laps_led, u32::from(driver == 0));
        assert_eq!(
            outcome.most_laps_led_points,
            if driver == 0 { 100 } else { 0 }
        );

        assert_eq!(outcome.fastest_lap_points, if driver == 0 { 5 } else { 0 });
    }
    for (driver, place) in [(12, 12), (11, 13), (0, 24)] {
        assert_eq!(outcomes[driver].position, Some(place));
    }
    let db = rusqlite::Connection::open(fixture.0.join("rr.sqlite")).unwrap();
    let snapshot: String = db
        .query_row("SELECT snapshot_json FROM current_results_v1", [], |row| {
            row.get(0)
        })
        .unwrap();
    let snapshot: serde_json::Value = serde_json::from_str(&snapshot).unwrap();
    assert_eq!(snapshot["rules"]["points"], json!(custom));
    let ids = world
        .resource::<Season>()
        .saved
        .as_ref()
        .unwrap()
        .config
        .driver_ids
        .clone();
    for (driver, outcome) in outcomes.iter().enumerate() {
        assert_eq!(snapshot["participants"][driver]["points"], outcome.points);
        assert_eq!(
            snapshot["participants"][driver]["lead_lap_points"],
            outcome.lead_lap_points
        );
        assert_eq!(
            snapshot["participants"][driver]["laps_led"],
            outcome.laps_led
        );
        assert_eq!(
            snapshot["participants"][driver]["most_laps_led_points"],
            outcome.most_laps_led_points
        );

        let profile = profiles::read_one(&directory.join(format!("{}.json", ids[driver]))).unwrap();
        assert_eq!(profile.statistics.total_points, outcome.points as u64);
        assert_eq!(profile.statistics.finishes[23 - driver], 1);
        assert_eq!(profile.statistics.races(), 1);
    }
    world
        .resource_mut::<Menu>()
        .preferences
        .as_mut()
        .unwrap()
        .preferences
        .points = Default::default();
    {
        let mut season = world.resource_mut::<Season>();
        season.record_result(&race).unwrap();
        let saved = season.saved.as_ref().unwrap();
        let restored = crate::seasons::SavedSeason::read(&saved.path).unwrap();
        assert_eq!(restored.points, custom);
        for (driver, outcome) in outcomes.iter().enumerate() {
            assert_eq!(season.total_points(driver), outcome.points);
            assert_eq!(
                restored.results[0].as_ref().unwrap().drivers[driver].points,
                outcome.points
            );
        }
        let mut invalid = restored.clone();
        invalid.results[0].as_mut().unwrap().drivers[0].laps_led = 0;
        invalid.results[0].as_mut().unwrap().drivers[0].points -=
            custom.lead_lap + custom.most_laps_led;
        assert!(invalid.validate().is_err());
        let mut invalid = restored.clone();
        invalid.results[0].as_mut().unwrap().drivers[0].laps_led = 2;
        assert!(invalid.validate().is_err());
        let mut old = json!(restored);
        old["points"]["positions"] = json!(vec![0; 12]);
        assert!(serde_json::from_value::<crate::seasons::SavedSeason>(old).is_err());
    }
    let disabled = reverserally_game::settings::Points {
        positions: [0; 24],
        fastest_lap: 0,
        lead_lap: 0,
        most_laps_led: 0,
        pole: 0,
    };
    assert!(
        race.classification(&disabled, None)
            .iter()
            .all(|outcome| outcome.points == 0)
    );
    assert_eq!(
        race.classification(&Default::default(), None)[11].position_points,
        0
    );
}

#[test]
fn season_setup_rejects_unsupported_later_tracks_and_rounds_keep_their_distance() {
    let fixture = Fixture::new();
    let mut world = season_world(&fixture, "legacy");
    world.insert_resource(ReturnToMenu);
    test_transition(&mut world);
    let mut menu = world.resource_mut::<Menu>();
    menu.catalog.tracks[1].error = Some("Unsupported format".into());
    assert!(!menu.can_start());
    assert!(menu.start().is_err());
    menu.toggle_track(1);
    assert!(menu.can_start());
    menu.toggle_track(1);
    assert!(menu.status.contains("Unsupported format"));
    menu.catalog.tracks[1].error = None;
    // Each round races its own distance, whatever race setup holds.
    menu.laps = 0;
    menu.start().unwrap();
    let season = menu.pending_season.as_ref().unwrap();
    assert_eq!(season.saved.as_ref().unwrap().config.round_count(), 3);
    assert_eq!(
        menu.pending.as_ref().unwrap().track,
        Some(fixture.0.join("round-2.trk"))
    );
    menu.laps = 1;
    setup::switch_mode(&mut menu, setup::Mode::Single);
    menu.selected_tracks = vec![0];
    menu.start().unwrap();
    assert!(menu.pending_season.is_none());
}

#[test]
fn quick_race_series_capture_shared_rules_and_order_without_a_season_editor() {
    let fixture = Fixture::new();
    let mut world = season_world(&fixture, "quick-series");
    world.insert_resource(ReturnToMenu);
    test_transition(&mut world);
    let mut menu = world.resource_mut::<Menu>();
    menu.setup_mode = setup::Mode::Single;
    menu.modals.season_races = None;
    menu.selected_tracks = vec![1, 0];
    menu.apply_race_edit(RaceEdit::Length(RaceDistance::Laps, 7));
    menu.apply_race_edit(RaceEdit::ReverseTrack(true));
    menu.apply_race_edit(RaceEdit::QualifyingLength(QualifyingDistance::Laps, 2));
    let expected = season_editor::defaults(&menu);
    menu.start().unwrap();
    let config = &menu
        .pending_season
        .as_ref()
        .unwrap()
        .saved
        .as_ref()
        .unwrap()
        .config;
    assert_eq!(
        config.tracks(),
        [
            menu.catalog.tracks[1].path.clone(),
            menu.catalog.tracks[0].path.clone()
        ]
    );
    assert_eq!(config.all_rules(), [expected, expected]);
    assert_eq!(
        config.driver_ids,
        menu.roster
            .iter()
            .map(|&i| menu.drivers[i].id.clone())
            .collect::<Vec<_>>()
    );
    let path = menu
        .pending_season
        .as_ref()
        .unwrap()
        .saved
        .as_ref()
        .unwrap()
        .path
        .clone();
    let saved = crate::seasons::SavedSeason::read(&path).unwrap();
    assert_eq!(saved.all_rules(), config.all_rules());
    assert_eq!(saved.tracks(), config.tracks());
    menu.apply_race_edit(RaceEdit::Length(RaceDistance::Laps, 3));
    assert_eq!(
        menu.pending_season
            .as_ref()
            .unwrap()
            .saved
            .as_ref()
            .unwrap()
            .config
            .all_rules(),
        [expected, expected]
    );
}

#[test]
fn saved_session_options_reach_queued_races_without_changing_captured_rules() {
    for qualifying in [false, true] {
        let fixture = Fixture::new();
        queued_session_options_world(&fixture, qualifying);
    }
}

fn queued_session_options_world(fixture: &Fixture, qualifying: bool) -> (World, Args) {
    use crate::{
        options::Editor,
        race_ui::{Action, Flow},
        simulation::Simulation,
    };
    use reverserally_game::settings::{Antialiasing, ShadowMode, TerrainFilter, WheelOverride};

    let mut world = season_world_with_qualifying(
        fixture,
        "legacy",
        default(),
        RaceDistance::Laps,
        QualifyingSettings {
            laps: u32::from(qualifying),
            contact_penalty: reverserally_game::physics::scenery_penalty::SceneryPenalty::On,
            ..default()
        },
    );
    if qualifying {
        assert_eq!(
            json!(
                world
                    .non_send::<Simulation>()
                    .log
                    .launch
                    .metadata
                    .launch_options
                    .qualifying_contact_penalty
            ),
            json!("on")
        );
    }
    // This unedited launch override differs from the editor's saved defaults.
    world.resource_mut::<Season>().args.shadow_mode = ShadowMode::Off;
    let original = world.resource::<Season>().args.clone();
    let captured = |world: &World| {
        let mut value = json!(world.resource::<Season>().saved.as_ref().unwrap().config);
        for field in ["results", "qualifying_results", "ai_skill_assignments"] {
            value.as_object_mut().unwrap().remove(field);
        }
        value
    };
    let rules = captured(&world);
    // The local driving editor updates the parked profile. Queued rounds
    // should use its new input, even with the original season roster file.
    let edited_id = world.resource::<Menu>().drivers[0].id.clone();
    world.resource_mut::<Menu>().drivers[0].bindings[0] = "KeyU".into();
    world.resource_mut::<Menu>().drivers[0].recovery_binding = Some("KeyY".into());
    let mut editor_args = original.clone();
    editor_args.settings_file = Some(fixture.0.join("settings/settings.json"));
    let pack = fixture.0.join("settings/sounds");
    fs::create_dir_all(&pack).unwrap();
    for name in ["engine", "skid", "damage", "ding", "yeah"] {
        fs::copy(
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(format!("assets/sounds/RR/{name}.wav")),
            pack.join(format!("{name}.wav")),
        )
        .unwrap();
    }
    let mut editor = Editor::new(&editor_args).unwrap();
    for (pointer, value) in [
        ("/graphics/antialiasing", json!("fxaa")),
        ("/graphics/anisotropy", json!(16)),
        ("/graphics/terrain_filter", json!("nearest")),
        ("/graphics/terrain_reconstruction", json!(true)),
        ("/graphics/hd_cars", json!(true)),
        ("/graphics/default_wheel_style", json!("cylinder")),
        ("/graphics/default_sd_head", json!(true)),
        ("/graphics/hd_car_textures", json!(false)),
        ("/sound/pack", json!("sounds")),
        ("/game/gr2_ai_planning", json!("economy")),
        #[cfg(target_os = "windows")]
        ("/graphics/windows_backend", json!("vulkan")),
        ("/points/positions/0", json!(100)),
    ] {
        editor
            .set_value(pointer, value)
            .unwrap_or_else(|error| panic!("{pointer}: {error:#}"));
    }
    world.insert_resource(editor);
    let checkpoint = world
        .non_send_mut::<Simulation>()
        .bridge
        .checkpoint()
        .unwrap();
    let race = json!(world.non_send::<Simulation>().race);
    let graphics = *world.resource::<crate::graphics::Settings>();
    world.resource_mut::<Editor>().save_pending().unwrap();
    crate::options::check_sync(&mut world);
    assert_eq!(
        json!(world.resource::<crate::graphics::Settings>()),
        json!(graphics)
    );
    assert_eq!(
        world
            .non_send_mut::<Simulation>()
            .bridge
            .checkpoint()
            .unwrap(),
        checkpoint
    );
    assert_eq!(json!(world.non_send::<Simulation>().race), race);
    assert_eq!(captured(&world), rules);

    for stage in 0..2 {
        world.resource_mut::<Flow>().action = Some(Action::EndSession);
        crate::render::check_drive_after(&mut world, Duration::ZERO);
        advance_past_results(&mut world);
        transition(&mut world);
        assert!(world.contains_resource::<SessionLoad>());
        crate::options::check_sync(&mut world);
        test_transition(&mut world);
        let sim = world.non_send::<Simulation>();
        let index = sim
            .log
            .launch
            .metadata
            .roster
            .iter()
            .position(|driver| driver.profile_id.as_ref() == Some(&edited_id))
            .unwrap();
        assert_eq!(
            sim.bridge.bindings[sim.bridge.input_slots[index]][0],
            "KeyU"
        );
        assert_eq!(sim.bridge.recovery_bindings[index].as_deref(), Some("KeyY"));
        assert_eq!(sim.bridge.bindings[0][0], "KeyW");
        let graphics = world.resource::<crate::graphics::Settings>();
        assert_eq!(
            graphics.antialiasing,
            if stage == 0 {
                Antialiasing::Fxaa
            } else {
                Antialiasing::Off
            }
        );
        assert_eq!(graphics.anisotropy, 16);
        assert_eq!(graphics.terrain_filter, TerrainFilter::Nearest);
        assert!(graphics.terrain_reconstruction);
        assert!(graphics.hd_cars);
        assert_eq!(graphics.default_wheel_style, WheelOverride::Cylinder);
        assert!(graphics.default_sd_head);
        assert!(!graphics.hd_car_textures);
        assert_eq!(graphics.shadow_mode, ShadowMode::Off);
        let args = &world.resource::<Season>().args;
        assert_eq!(
            json!(args.preferences.game),
            json!(original.preferences.game)
        );
        assert_eq!(args.preferences.points, original.preferences.points);
        assert_eq!(
            json!(args.preferences.consumables),
            json!(original.preferences.consumables)
        );
        assert_eq!(
            args.preferences.graphics.windows_backend,
            original.preferences.graphics.windows_backend
        );
        assert_eq!(captured(&world), rules);
        assert_eq!(
            PathBuf::from(
                world.non_send::<Simulation>().log.manifest["audio"]["sounds_dir"]
                    .as_str()
                    .unwrap()
            ),
            pack
        );
        assert_eq!(
            world.resource::<Season>().race_number(),
            if qualifying { 1 + stage } else { 2 + stage }
        );
        if stage == 0 {
            world
                .resource_mut::<Editor>()
                .set_value("/graphics/antialiasing", json!("off"))
                .unwrap();
            world.resource_mut::<Editor>().save_pending().unwrap();
            crate::options::check_sync(&mut world);
        }
    }
    let mut args = world.resource::<Season>().args.clone();
    world.resource::<Editor>().apply_session_options(&mut args);
    (world, args)
}

#[test]
fn custom_points_are_captured_for_the_season_and_options_apply_to_the_next_start() {
    use bevy::ecs::system::RunSystemOnce;
    let fixture = Fixture::new();
    let custom = reverserally_game::settings::Points {
        positions: [
            25, 12, 9, 7, 5, 3, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        ],
        fastest_lap: 7,
        lead_lap: 0,
        most_laps_led: 0,
        pole: 0,
    };
    let mut world = season_world_with_points(&fixture, "legacy", custom);
    let mut editor_args = world
        .resource::<Menu>()
        .preferences
        .as_ref()
        .unwrap()
        .clone();
    editor_args.settings_file = Some(fixture.0.join("settings/settings.json"));
    let mut editor = crate::options::Editor::new(&editor_args).unwrap();
    editor.set_value("/points/positions/0", json!(100)).unwrap();
    editor.set_value("/points/fastest_lap", json!(0)).unwrap();
    editor.set_value("/sound/volume", json!(41)).unwrap();
    editor.set_value("/graphics/render_fps", json!(90)).unwrap();
    editor.set_value("/graphics/vsync", json!(false)).unwrap();
    editor
        .set_value("/effects/water/amount", json!(0.5))
        .unwrap();
    editor.save_pending().unwrap();
    world.insert_resource(editor);
    crate::options::check_sync(&mut world);
    finish_season_round(&mut world);
    assert_eq!(world.resource::<Season>().total_points(0), 32);
    assert_eq!(world.resource::<Season>().total_points(1), 12);
    assert_eq!(world.resource::<crate::race_ui::Flow>().points, custom);
    assert_eq!(
        world
            .non_send::<crate::simulation::Simulation>()
            .log
            .settings
            .points,
        Some(custom)
    );
    world.run_system_once(crate::race_ui::paint).unwrap();
    assert!(
        world
            .query::<&Text>()
            .iter(&world)
            .any(|text| text.0.ends_with("L1 (+7)"))
    );
    world.resource_mut::<crate::race_ui::Flow>().action = Some(crate::race_ui::Action::Restart);
    crate::render::check_drive(&mut world);
    assert_eq!(world.resource::<crate::race_ui::Flow>().points, custom);
    finish_season_round(&mut world);
    assert_eq!(world.resource::<Season>().total_points(0), 32);
    for round in 2..=3 {
        advance_past_results(&mut world);
        test_transition(&mut world);
        assert_eq!(world.resource::<crate::race_ui::Flow>().points, custom);
        assert_eq!(world.resource::<crate::render::ViewState>().fps_target, 90);
        assert_eq!(
            world
                .query::<&Window>()
                .single(&world)
                .unwrap()
                .present_mode,
            bevy::window::PresentMode::AutoNoVsync
        );
        assert_eq!(
            world
                .resource::<crate::particle_debug::DebugControls>()
                .water
                .amount,
            0.5
        );
        assert_eq!(
            world
                .non_send::<crate::simulation::Simulation>()
                .log
                .manifest["audio"]["volume"],
            41
        );
        finish_season_round(&mut world);
        assert_eq!(world.resource::<Season>().total_points(0), 32 * round);
        assert_eq!(world.resource::<Season>().total_points(1), 12 * round);
    }
    assert_eq!(world.resource::<Season>().champions(), [0]);
    advance_past_results(&mut world);
    test_transition(&mut world);
    sync_options(&mut world);
    {
        let mut menu = world.resource_mut::<Menu>();
        menu.launch_args = vec![
            "--out".into(),
            fixture.0.join("next-season").into_os_string(),
        ];
        menu.start().unwrap();
        let roster_path = menu.pending.as_ref().unwrap().roster.as_ref().unwrap();
        let mut roster: serde_json::Value =
            serde_json::from_slice(&fs::read(roster_path).unwrap()).unwrap();
        roster[1]["input_slot"] = json!(1);
        fs::write(roster_path, serde_json::to_vec(&roster).unwrap()).unwrap();
    }
    test_transition(&mut world);
    assert_eq!(
        world.resource::<crate::race_ui::Flow>().points.positions[0],
        100
    );
    assert_eq!(
        world.resource::<crate::race_ui::Flow>().points.fastest_lap,
        0
    );
    finish_season_round(&mut world);
    assert_eq!(world.resource::<Season>().total_points(0), 100);
    world.run_system_once(crate::race_ui::paint).unwrap();
    assert!(
        !world
            .query::<&Text>()
            .iter(&world)
            .any(|text| text.0.contains("(+0)"))
    );
    for path in [
        "run",
        "run/restart-0001",
        "run/race-0002",
        "run/race-0003",
        "next-season",
    ] {
        crate::replay::verify(&fixture.0.join(path), false).unwrap();
    }
}

#[test]
fn end_season_returns_to_menu_from_race_and_qualifying_without_advancing() {
    use crate::{
        race_ui::{Action, Flow, Phase},
        simulation::Simulation,
    };
    use bevy::ecs::system::RunSystemOnce;

    for qualifying in [false, true] {
        for stage in ["briefing", "driving", "results"] {
            let fixture = Fixture::new();
            let mut world = season_world_with_qualifying(
                &fixture,
                "legacy",
                Default::default(),
                RaceDistance::Laps,
                QualifyingSettings {
                    laps: if qualifying { 1 } else { 0 },
                    ..default()
                },
            );
            if stage == "results" {
                if qualifying {
                    world.resource_mut::<Flow>().action = Some(Action::EndSession);
                    crate::render::check_drive_after(&mut world, Duration::ZERO);
                } else {
                    finish_season_round(&mut world);
                }
                assert_eq!(world.resource::<Flow>().phase, Phase::Results);
            } else if stage == "driving" {
                world.resource_mut::<Flow>().phase = Phase::Racing;
                world
                    .non_send_mut::<Simulation>()
                    .advance(20, [[0; 4]; crate::bridge::MAX_PLAYERS])
                    .unwrap();
            }
            world.resource_mut::<ButtonInput<Key>>().press(Key::Escape);
            crate::render::check_drive_after(&mut world, Duration::ZERO);
            assert_eq!(world.resource::<Flow>().phase, Phase::Paused);
            world.run_system_once(crate::race_ui::paint).unwrap();
            let button = world
                .query::<(Entity, &Action)>()
                .iter(&world)
                .find(|(_, action)| **action == Action::RequestEndSeason)
                .unwrap()
                .0;
            *world.get_mut::<Interaction>(button).unwrap() = Interaction::Pressed;
            world.run_system_once(crate::race_ui::buttons).unwrap();
            let checkpoint = world
                .non_send_mut::<Simulation>()
                .bridge
                .checkpoint()
                .unwrap();
            let saved_path = world
                .resource::<Season>()
                .saved
                .as_ref()
                .unwrap()
                .path
                .clone();
            let saved = fs::read(&saved_path).unwrap();
            crate::render::check_drive_after(&mut world, Duration::from_secs(1));
            assert_eq!(
                world.resource::<Flow>().confirmation,
                Some(Action::EndSeason)
            );
            world.run_system_once(crate::race_ui::paint).unwrap();
            assert_confirmation_has_no_selection(&mut world);
            assert!(
                world
                    .query::<&Text>()
                    .iter(&world)
                    .any(|text| text.0 == "Are you sure you want to end the season?")
            );
            world.resource_mut::<ButtonInput<Key>>().press(Key::Escape);
            world
                .run_system_once(crate::race_ui::pause_keyboard)
                .unwrap();
            crate::render::check_drive_after(&mut world, Duration::ZERO);
            assert_eq!(world.resource::<Flow>().confirmation, None);
            assert_eq!(world.resource::<Flow>().phase, Phase::Paused);
            assert!(!world.contains_resource::<ReturnToMenu>());
            world.resource_mut::<Flow>().action = Some(Action::RequestEndSeason);
            crate::render::check_drive_after(&mut world, Duration::ZERO);
            world.resource_mut::<ButtonInput<Key>>().press(Key::Enter);
            world
                .run_system_once(crate::race_ui::pause_keyboard)
                .unwrap();
            crate::render::check_drive_after(&mut world, Duration::from_secs(1));
            assert!(world.contains_resource::<ReturnToMenu>());
            assert!(world.contains_resource::<ReturnToHome>());
            assert!(!world.contains_resource::<NextRace>());
            assert_eq!(
                world
                    .non_send_mut::<Simulation>()
                    .bridge
                    .checkpoint()
                    .unwrap(),
                checkpoint
            );
            // A queued continuation must not override an explicit season exit.
            world.insert_resource(NextRace);
            test_transition(&mut world);
            assert!(!crate::render::active(&world));
            assert_eq!(
                world.resource::<Menu>().screen,
                crate::menu::setup::Screen::Home
            );
            assert!(!world.contains_resource::<Season>());
            assert!(!world.contains_resource::<NextRace>());
            assert!(!world.contains_resource::<SessionLoad>());
            assert_eq!(world.resource::<Menu>().selected_tracks, vec![2, 0, 1]);
            assert_eq!(fs::read(&saved_path).unwrap(), saved);
        }
    }
}

#[test]
fn end_session_with_a_queued_race_records_dnf_results_then_advances() {
    use crate::{
        race_ui::{Action, Flow, Phase},
        simulation::Simulation,
    };
    use bevy::ecs::system::RunSystemOnce;

    for (recording, distance) in [
        ("legacy", RaceDistance::Laps),
        ("rrr", RaceDistance::Laps),
        ("rrr", RaceDistance::Minutes),
        ("rrr", RaceDistance::Kilometers),
    ] {
        let fixture = Fixture::new();
        let mut world =
            season_world_with_distance(&fixture, recording, Default::default(), distance);
        let recording_path = world.non_send::<Simulation>().log.path.clone();
        world.resource_mut::<Flow>().phase = Phase::Racing;
        world
            .non_send_mut::<Simulation>()
            .advance(20, [[0; 4]; crate::bridge::MAX_PLAYERS])
            .unwrap();
        let checkpoint = world
            .non_send_mut::<Simulation>()
            .bridge
            .checkpoint()
            .unwrap();
        world.resource_mut::<ButtonInput<Key>>().press(Key::Escape);
        crate::render::check_drive_after(&mut world, Duration::ZERO);
        world.resource_mut::<Flow>().action = Some(Action::RequestLeave);
        crate::render::check_drive_after(&mut world, Duration::ZERO);
        assert_eq!(
            world.resource::<Flow>().confirmation,
            Some(Action::EndSession)
        );
        world.resource_mut::<Flow>().action = Some(Action::ConfirmDecision);
        crate::render::check_drive_after(&mut world, Duration::ZERO);
        assert_eq!(
            world.resource::<Flow>().phase,
            Phase::Results,
            "{}",
            world.resource::<Flow>().replay_status
        );
        assert!(!world.contains_resource::<ReturnToMenu>());
        assert!(world.non_send::<Simulation>().log.manifest["profile_statistics_error"].is_null());
        let race = world.non_send::<Simulation>().race.as_ref().unwrap();
        assert!(race.complete());
        assert!(race.racers.iter().all(|r| r.dnf));
        assert!(race.finish_order.is_empty());
        race.validate(&race.ids).unwrap();
        assert_eq!(
            world
                .non_send_mut::<Simulation>()
                .bridge
                .checkpoint()
                .unwrap(),
            checkpoint
        );
        let saved = world.resource::<Season>().saved.as_ref().unwrap();
        let saved = crate::seasons::SavedSeason::read(&saved.path).unwrap();
        assert!(saved.results[0].as_ref().unwrap().finish_order.is_empty());
        assert!(
            saved.results[0]
                .as_ref()
                .unwrap()
                .drivers
                .iter()
                .all(|r| r.points == 0)
        );
        world.run_system_once(crate::race_ui::paint).unwrap();
        assert_eq!(
            world
                .query::<&Text>()
                .iter(&world)
                .filter(|t| t.0 == "DNF")
                .count(),
            2
        );
        let recording_path = if recording == "legacy" {
            recording_path
        } else {
            let path = fixture.0.join("ended-session.rrr");
            world
                .non_send_mut::<Simulation>()
                .save_replay(&path)
                .unwrap()
                .recv()
                .unwrap()
                .unwrap();
            path
        };
        if recording == "legacy" {
            crate::replay::verify(&recording_path, false).unwrap();
        } else {
            crate::replay::verify_binary(&recording_path, true).unwrap();
        }
        advance_past_results(&mut world);
        assert!(world.contains_resource::<NextRace>());
        test_transition(&mut world);
        assert_eq!(world.resource::<Season>().race_number(), 2);
        assert_eq!(world.resource::<Flow>().phase, Phase::Briefing);
        assert!(
            !world
                .non_send::<Simulation>()
                .race
                .as_ref()
                .unwrap()
                .complete()
        );
        world.insert_resource(ReturnToMenu);
        test_transition(&mut world);
    }
}

#[test]
fn end_session_waits_for_pending_rewind_before_classifying_the_selected_state() {
    use crate::{
        race_ui::{Action, Flow, Phase},
        simulation::Simulation,
    };
    let fixture = Fixture::new();
    let mut world = season_world(&fixture, "rrr");
    {
        let mut sim = world.non_send_mut::<Simulation>();
        sim.enable_rewind(reverserally_game::recording::rewind::Config::seconds(1))
            .unwrap();
        sim.advance(20, [[0; 4]; crate::bridge::MAX_PLAYERS])
            .unwrap();
        sim.begin_rewind().unwrap();
        sim.seek_rewind(10).unwrap();
        sim.release_rewind(true, Some(&fixture.0.join("ended-branch.rrr")))
            .unwrap();
    }
    world.resource_mut::<Flow>().phase = Phase::Paused;
    world.resource_mut::<Flow>().action = Some(Action::RequestLeave);
    crate::render::check_drive_after(&mut world, Duration::ZERO);
    world.resource_mut::<Flow>().action = Some(Action::ConfirmDecision);
    // The continuation worker can take seconds while the suite competes for CPU.
    let classified = wait_until(|| {
        crate::render::check_drive_after(&mut world, Duration::ZERO);
        world.resource::<Flow>().phase == Phase::Results
    });
    assert!(classified, "{:?}", world.resource::<Flow>().phase);
    let race = world.non_send::<Simulation>().race.as_ref().unwrap();
    assert_eq!(race.elapsed_ticks, 10);
    assert!(race.racers.iter().all(|r| r.dnf));
    world.insert_resource(ReturnToMenu);
    test_transition(&mut world);
}

#[test]
fn season_exit_and_failed_next_track_restore_the_menu() {
    for missing_track in [false, true] {
        let fixture = Fixture::new();
        let mut world = season_world(&fixture, "legacy");
        if missing_track {
            fs::remove_file(fixture.0.join("round-0.trk")).unwrap();
            finish_season_round(&mut world);
            advance_past_results(&mut world);
        } else {
            world.resource_mut::<crate::race_ui::Flow>().action =
                Some(crate::race_ui::Action::Leave);
            crate::render::check_drive(&mut world);
        }
        test_transition(&mut world);
        assert!(!crate::render::active(&world));
        assert!(!world.contains_resource::<Season>());
        assert_eq!(world.resource::<Menu>().selected_tracks, vec![2, 0, 1]);
        assert_eq!(
            world
                .resource::<Menu>()
                .status
                .contains("Cannot continue season"),
            missing_track
        );
        assert_eq!(
            world
                .query_filtered::<Entity, With<Camera3d>>()
                .iter(&world)
                .count(),
            0
        );
        crate::replay::verify(&fixture.0.join("run"), false).unwrap();
    }
}

#[test]
fn drone_camera_preserves_replay_and_suspended_world_and_releases_mouse() {
    for binding in ["KeyF", "F10"] {
        replay_drone_preserves_world(binding);
    }
}

fn replay_drone_preserves_world(binding: &str) {
    use crate::free_camera::{self, FreeCamera};
    use bevy::ecs::system::RunSystemOnce;
    use bevy::{
        input::mouse::AccumulatedMouseMotion,
        window::{CursorGrabMode, CursorOptions},
    };
    let fixture = Fixture::new();
    let mut world = control_input_world(&fixture, true, false, false, false, 0.);
    let args = Args::try_parse_from(["game"]).unwrap();
    let mut editor = crate::options::Editor::new(&args).unwrap();
    std::sync::Arc::make_mut(&mut editor.saved.keybinds.0)
        .insert("free_camera".into(), vec![binding.into()]);
    world.insert_resource(editor);
    world.init_resource::<ButtonInput<MouseButton>>();
    world.init_resource::<AccumulatedMouseMotion>();
    world.init_resource::<Time<Real>>();
    world
        .resource_mut::<Time<Real>>()
        .advance_by(Duration::from_millis(20));
    let window = world
        .query_filtered::<Entity, With<Window>>()
        .single(&world)
        .unwrap();
    let camera = world
        .query_filtered::<Entity, With<crate::render::FollowCamera>>()
        .single(&world)
        .unwrap();
    let initial_pose = *world.get::<Transform>(camera).unwrap();
    let settings = world.resource::<crate::camera::Rig>().settings;
    let press_toggle = |world: &mut World| {
        let mut keys = world.resource_mut::<ButtonInput<KeyCode>>();
        keys.press(crate::input::physical_key(binding).unwrap());
    };
    // The shortcut cannot enable flight while racing.
    press_toggle(&mut world);
    world.run_system_once(free_camera::update).unwrap();
    assert!(!world.resource::<FreeCamera>().enabled());
    world.resource_mut::<ButtonInput<KeyCode>>().reset_all();
    let checkpoint = {
        let mut sim = world.non_send_mut::<crate::simulation::Simulation>();
        sim.advance(20, [[0; 4]; crate::bridge::MAX_PLAYERS])
            .unwrap();
        sim.bridge.checkpoint().unwrap()
    };
    world.resource_scope(|world, mut flow: Mut<crate::race_ui::Flow>| {
        flow.phase = crate::race_ui::Phase::Paused;
        open_race_viewer(
            &mut flow,
            &mut world.non_send_mut::<crate::simulation::Simulation>(),
        );
    });
    let image = world
        .non_send::<crate::simulation::Simulation>()
        .playback
        .as_ref()
        .unwrap()
        .reader
        .image
        .clone();
    if binding != "KeyF" {
        // The removed fixed Shift+F shortcut must not bypass a rebound toggle.
        let mut keys = world.resource_mut::<ButtonInput<KeyCode>>();
        keys.press(KeyCode::ShiftLeft);
        keys.press(KeyCode::KeyF);
        world.run_system_once(free_camera::update).unwrap();
        assert!(!world.resource::<FreeCamera>().enabled());
        world.resource_mut::<ButtonInput<KeyCode>>().reset_all();
    }
    world.run_system_once(crate::replay_ui::paint).unwrap();
    let help = world
        .query_filtered::<Entity, With<crate::replay_ui::HelpButton>>()
        .single(&world)
        .unwrap();
    let row = world
        .query_filtered::<Entity, With<crate::replay_ui::ShortcutHelp>>()
        .single(&world)
        .unwrap();
    assert_eq!(world.get::<Node>(row).unwrap().display, Display::None);
    *world.get_mut::<Interaction>(help).unwrap() = Interaction::Pressed;
    world.run_system_once(crate::replay_ui::input).unwrap();
    world.run_system_once(crate::replay_ui::paint).unwrap();
    assert_eq!(world.get::<Node>(row).unwrap().display, Display::Flex);
    let shortcuts = world.get::<Text>(row).unwrap();
    let drone_key = shortcuts
        .lines()
        .find_map(|line| line.strip_prefix("Toggle drone"))
        .unwrap()
        .trim();
    assert_eq!(drone_key, crate::input::Keybinds::key_label(binding));
    *world.get_mut::<Interaction>(help).unwrap() = Interaction::None;
    let button = world
        .query_filtered::<Entity, With<crate::replay_ui::FreeCameraButton>>()
        .single(&world)
        .unwrap();
    let inactive_color = *world.get::<BackgroundColor>(button).unwrap();
    *world.get_mut::<Interaction>(button).unwrap() = Interaction::Pressed;
    world.run_system_once(crate::replay_ui::input).unwrap();
    world.run_system_once(free_camera::update).unwrap();
    assert!(world.resource::<FreeCamera>().enabled());
    let before_turn = world.resource::<FreeCamera>().pose().unwrap();
    let size = f32::from(
        world
            .non_send::<crate::simulation::Simulation>()
            .log
            .launch
            .track
            .world_size,
    );
    let [x, y, z] = before_turn.position;
    for (shift, expected) in [(false, -90_f32), (true, 0.)] {
        let mut keys = world.resource_mut::<ButtonInput<KeyCode>>();
        if shift {
            keys.press(KeyCode::ShiftRight);
        }
        keys.press(KeyCode::KeyG);
        world.run_system_once(free_camera::update).unwrap();
        let turned = world.resource::<FreeCamera>().pose().unwrap();
        let relative_yaw = (turned.yaw - before_turn.yaw).to_degrees();
        assert!(((relative_yaw - expected + 180.).rem_euclid(360.) - 180.).abs() < 0.001);
        let expected_position = if shift { [x, y, z] } else { [-z, y, x - size] };
        assert!(Vec3::from(turned.position).abs_diff_eq(Vec3::from(expected_position), 1e-4));
        assert_eq!(turned.pitch, before_turn.pitch);
        assert_eq!(turned.fov, before_turn.fov);
        world.resource_mut::<ButtonInput<KeyCode>>().clear();
        world.run_system_once(free_camera::update).unwrap();
        assert_eq!(
            world.resource::<FreeCamera>().pose().unwrap().yaw,
            turned.yaw
        );
        world.resource_mut::<ButtonInput<KeyCode>>().reset_all();
    }
    for (key, expected) in [(KeyCode::KeyZ, 20.), (KeyCode::KeyX, 25.)] {
        world.resource_mut::<ButtonInput<KeyCode>>().press(key);
        world.run_system_once(free_camera::update).unwrap();
        assert_eq!(world.resource::<FreeCamera>().drone_speed(), expected);
        world.resource_mut::<ButtonInput<KeyCode>>().clear();
        world.run_system_once(free_camera::update).unwrap();
        assert_eq!(world.resource::<FreeCamera>().drone_speed(), expected);
        world.resource_mut::<ButtonInput<KeyCode>>().reset_all();
    }
    world.run_system_once(crate::replay_ui::paint).unwrap();
    let status = world
        .query_filtered::<&Text, With<crate::replay_ui::Status>>()
        .single(&world)
        .unwrap();
    assert!(status.contains("25.0 m/s"));
    let caption = world.get::<Children>(button).unwrap()[0];
    assert_eq!(world.get::<Text>(caption).unwrap().as_str(), "Drone");
    assert_ne!(
        *world.get::<BackgroundColor>(button).unwrap(),
        inactive_color
    );
    assert_eq!(
        world
            .resource::<FreeCamera>()
            .frame(1.6)
            .unwrap()
            .0
            .translation,
        initial_pose.translation
    );
    world
        .resource_mut::<ButtonInput<KeyCode>>()
        .press(KeyCode::KeyW);
    world
        .resource_mut::<ButtonInput<MouseButton>>()
        .press(MouseButton::Right);
    world.run_system_once(free_camera::update).unwrap();
    assert_eq!(
        world.get::<CursorOptions>(window).unwrap().grab_mode,
        CursorGrabMode::Locked
    );
    assert!(!world.get::<CursorOptions>(window).unwrap().visible);
    world.resource_mut::<AccumulatedMouseMotion>().delta = Vec2::new(40., -30.);
    world.run_system_once(free_camera::update).unwrap();
    let flown = world.resource::<FreeCamera>().frame(1.6).unwrap().0;
    assert!(flown.translation.distance(initial_pose.translation) > 0.05);
    assert!(flown.rotation.angle_between(initial_pose.rotation) > 0.005);
    assert_eq!(world.resource::<crate::camera::Rig>().settings, settings);
    let sim = world.non_send::<crate::simulation::Simulation>();
    assert_eq!(sim.playback.as_ref().unwrap().reader.tick, 0);
    assert_eq!(sim.playback.as_ref().unwrap().reader.image, image);
    assert!(sim.playback.as_ref().unwrap().paused);
    // Losing focus and entering Save both suspend held movement and release capture.
    world.get_mut::<Window>(window).unwrap().focused = false;
    world.run_system_once(free_camera::update).unwrap();
    assert_eq!(world.resource::<FreeCamera>().frame(1.6).unwrap().0, flown);
    assert_eq!(
        world.get::<CursorOptions>(window).unwrap().grab_mode,
        CursorGrabMode::None
    );
    assert!(world.get::<CursorOptions>(window).unwrap().visible);
    world.get_mut::<Window>(window).unwrap().focused = true;
    world.run_system_once(free_camera::update).unwrap();
    assert!(!world.get::<CursorOptions>(window).unwrap().visible);
    let flown = world.resource::<FreeCamera>().frame(1.6).unwrap().0;
    let mut quit = crate::quit::Prompt::default();
    quit.request();
    world.insert_resource(quit);
    world.run_system_once(free_camera::update).unwrap();
    assert!(world.get::<CursorOptions>(window).unwrap().visible);
    assert_eq!(
        world.get::<CursorOptions>(window).unwrap().grab_mode,
        CursorGrabMode::None
    );
    assert_eq!(world.resource::<FreeCamera>().frame(1.6).unwrap().0, flown);
    world.remove_resource::<crate::quit::Prompt>();
    world.resource_scope(|world, mut flow: Mut<crate::race_ui::Flow>| {
        flow.save_action(
            Some(crate::race_ui::Action::SaveReplay),
            &mut world.non_send_mut::<crate::simulation::Simulation>(),
        );
    });
    press_toggle(&mut world);
    world.run_system_once(free_camera::update).unwrap();
    assert_eq!(world.resource::<FreeCamera>().frame(1.6).unwrap().0, flown);
    assert!(world.get::<CursorOptions>(window).unwrap().visible);
    world.resource_mut::<crate::race_ui::Flow>().save_dialog = None;
    world.resource_mut::<ButtonInput<KeyCode>>().reset_all();
    world.resource_mut::<AccumulatedMouseMotion>().delta = Vec2::ZERO;
    world.resource_mut::<ButtonInput<MouseButton>>().reset_all();
    // Seeking and reverse transport retain the independent camera and recorded states.
    {
        let mut sim = world.non_send_mut::<crate::simulation::Simulation>();
        sim.seek_replay(15).unwrap();
        sim.playback.as_mut().unwrap().play_direction(true);
        sim.advance_playback(0.03).unwrap();
        assert_eq!(sim.bridge.tick, 12);
        let mut reference = sim.playback.as_ref().unwrap().reader.fork().unwrap();
        reference.seek(12).unwrap();
        assert_eq!(sim.playback.as_ref().unwrap().reader.image, reference.image);
    }
    world.run_system_once(free_camera::update).unwrap();
    assert_eq!(world.resource::<FreeCamera>().frame(1.6).unwrap().0, flown);
    // Keyboard exit and re-entry work, then returning restores the suspended world.
    press_toggle(&mut world);
    world.run_system_once(free_camera::update).unwrap();
    assert!(!world.resource::<FreeCamera>().enabled());
    world.run_system_once(crate::replay_ui::paint).unwrap();
    assert_eq!(
        *world.get::<BackgroundColor>(button).unwrap(),
        inactive_color
    );
    assert_eq!(world.get::<Text>(caption).unwrap().as_str(), "Drone");
    world.resource_mut::<ButtonInput<KeyCode>>().reset_all();
    press_toggle(&mut world);
    world
        .resource_mut::<ButtonInput<MouseButton>>()
        .press(MouseButton::Right);
    world.run_system_once(free_camera::update).unwrap();
    assert!(world.resource::<FreeCamera>().enabled());
    world.resource_mut::<ButtonInput<KeyCode>>().reset_all();
    world
        .non_send_mut::<crate::simulation::Simulation>()
        .return_to_race()
        .unwrap();
    world.run_system_once(free_camera::update).unwrap();
    assert!(!world.resource::<FreeCamera>().enabled());
    assert!(world.get::<CursorOptions>(window).unwrap().visible);
    assert_eq!(
        world.get::<CursorOptions>(window).unwrap().grab_mode,
        CursorGrabMode::None
    );
    assert_eq!(
        world
            .non_send_mut::<crate::simulation::Simulation>()
            .bridge
            .checkpoint()
            .unwrap(),
        checkpoint
    );
    crate::render::stop(&mut world).unwrap();
}

#[test]
fn custom_camera_adjustment_freezes_world_saves_reloads_and_resumes_through_lights() {
    camera_adjustment_freezes_world_saves_reloads_and_resumes(None);
}

fn camera_adjustment_freezes_world_saves_reloads_and_resumes(preset: Option<usize>) {
    use crate::{
        custom_camera, free_camera,
        race_ui::{Flow, Phase},
    };
    use bevy::{ecs::system::RunSystemOnce, input::mouse::AccumulatedMouseMotion};
    let fixture = Fixture::new();
    let mut world = control_input_world(&fixture, true, false, false, false, 0.);
    world.init_resource::<ButtonInput<MouseButton>>();
    world.init_resource::<AccumulatedMouseMotion>();
    world.init_resource::<Time<Real>>();
    world
        .resource_mut::<Time<Real>>()
        .advance_by(Duration::from_millis(20));
    world.resource_mut::<Flow>().phase = Phase::Racing;
    let mode = if preset.is_some() {
        crate::CameraMode::Preset
    } else {
        crate::CameraMode::Custom
    };
    let action = preset.map_or("custom_camera", |slot| {
        reverserally_game::keybinds::CAMERA_PRESETS[slot - 1].1
    });
    let name = preset.map_or("CUSTOM CAMERA".into(), |slot| {
        format!("CAMERA PRESET {slot}")
    });
    world.resource_mut::<crate::camera::Rig>().settings.mode = mode;
    world
        .resource_mut::<crate::camera::Rig>()
        .settings
        .default_preset = preset.unwrap_or(1) as u32;
    /// The notice as read: its title when shown, then its text.
    fn hint(world: &mut World) -> (String, Visibility) {
        world.run_system_once(custom_camera::paint).unwrap();
        let visibility = *world
            .query_filtered::<&Visibility, With<custom_camera::Hint>>()
            .single(world)
            .unwrap();
        let (node, title) = world
            .query_filtered::<(&Node, &Text), With<custom_camera::HintTitle>>()
            .single(world)
            .unwrap();
        let title = (node.display != Display::None).then(|| title.0.clone());
        let body = world
            .query_filtered::<&Text, With<custom_camera::HintBody>>()
            .single(world)
            .unwrap();
        let mut label = title.map_or_else(String::new, |title| format!("{title}\n"));
        label.push_str(&body.0);
        for position in world
            .query_filtered::<&TextSpan, With<custom_camera::PoseReadout>>()
            .iter(world)
        {
            label.push_str(&position.0);
        }
        (label, visibility)
    }
    assert_eq!(hint(&mut world).1, Visibility::Hidden); // Saved view still loading.
    world
        .non_send_mut::<crate::simulation::Simulation>()
        .advance(20, [[0; 4]; crate::bridge::MAX_PLAYERS])
        .unwrap();
    let checkpoint = world
        .non_send_mut::<crate::simulation::Simulation>()
        .bridge
        .checkpoint()
        .unwrap();
    let race =
        serde_json::to_value(&world.non_send::<crate::simulation::Simulation>().race).unwrap();
    let hash = world
        .non_send::<crate::simulation::Simulation>()
        .log
        .launch
        .track
        .course_sha256
        .clone();
    // Wait for the background read, rather than assuming it finishes within
    // a fixed number of frames while the full suite competes for disk access.
    assert!(
        wait_until(|| {
            world.run_system_once(custom_camera::update).unwrap();
            hint(&mut world).1 == Visibility::Inherited
        }),
        "Custom camera background read did not finish"
    );
    assert_eq!(
        hint(&mut world),
        (
            format!(
                "{name} | {}: set camera",
                if preset.is_some() { "Ctrl + 3" } else { "F4" }
            ),
            Visibility::Inherited
        )
    );
    let args = Args::try_parse_from(["game"]).unwrap();
    let mut editor = crate::options::Editor::new(&args).unwrap();
    std::sync::Arc::make_mut(&mut editor.saved.keybinds.0)
        .insert(action.into(), vec!["F10".into()]);
    world.insert_resource(editor);
    assert_eq!(
        hint(&mut world),
        (format!("{name} | F10: set camera"), Visibility::Inherited)
    );
    world
        .resource_mut::<ButtonInput<KeyCode>>()
        .press(KeyCode::F10);
    world.run_system_once(custom_camera::update).unwrap();
    assert!(world.resource::<custom_camera::CustomCamera>().editing());
    assert!(hint(&mut world).0.contains("F10: save and resume"));
    let initial_hint = hint(&mut world).0;
    assert_eq!(
        initial_hint.lines().nth(1),
        Some("WASD move · Q/E down/up · RMB look · G / Shift + G rotate 90°")
    );
    assert_eq!(
        initial_hint.lines().nth(2),
        Some("I / U / wheel zoom · F10: save and resume · Esc: cancel")
    );
    let mut editor = world.resource_mut::<crate::options::Editor>();
    let bindings = std::sync::Arc::make_mut(&mut editor.saved.keybinds.0);
    bindings.insert("flight_turn_right".into(), vec!["KeyT".into()]);
    bindings.insert("flight_turn_left".into(), vec!["Shift+KeyT".into()]);
    let rebound_hint = hint(&mut world).0;
    assert_eq!(
        rebound_hint.lines().nth(1),
        Some("WASD move · Q/E down/up · RMB look · T / Shift + T rotate 90°")
    );
    assert!(initial_hint.contains("\nX "));
    assert_eq!(world.resource::<Flow>().phase, Phase::Racing); // No pause menu.
    world.resource_mut::<ButtonInput<KeyCode>>().reset_all();
    let before_turn = world.resource::<free_camera::FreeCamera>().pose().unwrap();
    world
        .resource_mut::<ButtonInput<KeyCode>>()
        .press(KeyCode::KeyT);
    world.run_system_once(free_camera::update).unwrap();
    let turned = world.resource::<free_camera::FreeCamera>().pose().unwrap();
    let relative_yaw = (turned.yaw - before_turn.yaw).to_degrees();
    assert!((relative_yaw.rem_euclid(360.) - 270.).abs() < 0.001);
    let size = f32::from(
        world
            .non_send::<crate::simulation::Simulation>()
            .log
            .launch
            .track
            .world_size,
    );
    let [x, y, z] = before_turn.position;
    assert!(Vec3::from(turned.position).abs_diff_eq(Vec3::new(-z, y, x - size), 1e-4));
    world.resource_mut::<ButtonInput<KeyCode>>().reset_all();
    world
        .resource_mut::<ButtonInput<KeyCode>>()
        .press(KeyCode::KeyW);
    world
        .resource_mut::<ButtonInput<KeyCode>>()
        .press(KeyCode::KeyE);
    world
        .resource_mut::<ButtonInput<MouseButton>>()
        .press(MouseButton::Right);
    world.run_system_once(free_camera::update).unwrap();
    world.resource_mut::<AccumulatedMouseMotion>().delta = Vec2::new(50., -20.);
    world.run_system_once(free_camera::update).unwrap();
    let moved = world.resource::<free_camera::FreeCamera>().pose().unwrap();
    let [x, y, z] = moved.position;
    let moved_hint = hint(&mut world).0;
    assert!(moved_hint.contains(&format!("X {x:.2} · Y {y:.2} · Z {z:.2}")));
    assert!(moved_hint.contains(&format!(
        "Yaw {:.2}° · Pitch {:.2}° · FOV {:.2}°",
        f64::from(moved.yaw).to_degrees(),
        f64::from(moved.pitch).to_degrees(),
        f64::from(moved.fov).to_degrees(),
    )));
    assert_ne!(rebound_hint, moved_hint);
    // Zoom follows its keybinds and the wheel, and the hint names the bindings.
    world.resource_mut::<ButtonInput<KeyCode>>().reset_all();
    world.resource_mut::<ButtonInput<MouseButton>>().reset_all();
    world.resource_mut::<AccumulatedMouseMotion>().delta = Vec2::ZERO;
    let fov = |world: &World| {
        world
            .resource::<free_camera::FreeCamera>()
            .pose()
            .unwrap()
            .fov
    };
    let wide = fov(&world);
    world
        .resource_mut::<ButtonInput<KeyCode>>()
        .press(KeyCode::KeyI);
    world.run_system_once(free_camera::update).unwrap();
    let zoomed = fov(&world);
    assert!(zoomed < wide);
    let mut editor = world.resource_mut::<crate::options::Editor>();
    let bindings = std::sync::Arc::make_mut(&mut editor.saved.keybinds.0);
    bindings.insert("zoom_in".into(), vec!["KeyY".into()]);
    bindings.insert("zoom_out".into(), vec!["KeyO".into()]);
    assert_eq!(
        hint(&mut world).0.lines().nth(2),
        Some("Y / O / wheel zoom · F10: save and resume · Esc: cancel")
    );
    world.run_system_once(free_camera::update).unwrap();
    assert_eq!(fov(&world), zoomed);
    world.resource_mut::<ButtonInput<KeyCode>>().reset_all();
    world
        .resource_mut::<ButtonInput<KeyCode>>()
        .press(KeyCode::KeyO);
    world.run_system_once(free_camera::update).unwrap();
    assert!((fov(&world) - wide).abs() < 1e-5);
    world.resource_mut::<ButtonInput<KeyCode>>().reset_all();
    let window = world
        .query_filtered::<Entity, With<Window>>()
        .single(&world)
        .unwrap();
    for (y, unit) in [
        (1., bevy::input::mouse::MouseScrollUnit::Line),
        (50., bevy::input::mouse::MouseScrollUnit::Pixel),
    ] {
        world.write_message(bevy::input::mouse::MouseWheel {
            unit,
            x: 0.,
            y,
            window,
            phase: bevy::input::touch::TouchPhase::Moved,
        });
    }
    world.run_system_once(free_camera::update).unwrap();
    // Two wheel steps narrow the lens like the track camera's wheel zoom.
    let tangent = (wide * 0.5).tan() * (-0.24_f32).exp();
    assert!((fov(&world) - 2. * tangent.atan()).abs() < 1e-5);
    let moved = world.resource::<free_camera::FreeCamera>().pose().unwrap();
    world.resource_mut::<ButtonInput<Key>>().press(Key::ArrowUp);
    crate::render::check_drive_after(&mut world, Duration::from_secs(1));
    assert_eq!(
        world
            .non_send_mut::<crate::simulation::Simulation>()
            .bridge
            .checkpoint()
            .unwrap(),
        checkpoint
    );
    assert_eq!(world.resource::<Messages<AppExit>>().len(), 0);
    // Focus loss cannot open the pause menu or move cars.
    world
        .query::<&mut Window>()
        .single_mut(&mut world)
        .unwrap()
        .focused = false;
    world.run_system_once(custom_camera::update).unwrap();
    world.run_system_once(free_camera::update).unwrap();
    crate::render::check_drive(&mut world);
    assert_eq!(world.resource::<Flow>().phase, Phase::Racing);
    world
        .query::<&mut Window>()
        .single_mut(&mut world)
        .unwrap()
        .focused = true;
    world.resource_mut::<ButtonInput<KeyCode>>().reset_all();
    world
        .resource_mut::<ButtonInput<KeyCode>>()
        .press(KeyCode::F10);
    world.run_system_once(custom_camera::update).unwrap();
    world.resource_mut::<ButtonInput<KeyCode>>().reset_all();
    // The SQLite save may wait out another connection's lock.
    assert!(
        wait_until(|| {
            world.run_system_once(custom_camera::update).unwrap();
            !world.resource::<custom_camera::CustomCamera>().saving()
        }),
        "Camera save did not finish"
    );
    assert!(!world.resource::<custom_camera::CustomCamera>().editing());
    assert!(!world.resource::<free_camera::FreeCamera>().enabled());
    assert_eq!(world.resource::<Flow>().phase, Phase::Countdown);
    assert_eq!(world.resource::<Flow>().lit_lights(), 1);
    let stored = if let Some(slot) = preset {
        assert_eq!(
            reverserally_game::lap_database::cameras::load(&fixture.0.join("rr.sqlite"), &hash)
                .unwrap(),
            None
        );
        reverserally_game::lap_database::cameras::load_presets(&fixture.0.join("rr.sqlite"))
            .unwrap()[slot - 1]
            .unwrap()
    } else {
        reverserally_game::lap_database::cameras::load(&fixture.0.join("rr.sqlite"), &hash)
            .unwrap()
            .unwrap()
    };
    assert_eq!(stored, moved);
    crate::render::check_drive_after(&mut world, Duration::from_millis(700));
    assert_eq!(world.resource::<Flow>().lit_lights(), 2);
    assert_eq!(
        world
            .non_send_mut::<crate::simulation::Simulation>()
            .bridge
            .checkpoint()
            .unwrap(),
        checkpoint
    );
    crate::render::check_drive_after(&mut world, Duration::from_millis(700));
    assert_eq!(world.resource::<Flow>().lit_lights(), 3);
    crate::render::check_drive_after(&mut world, Duration::from_millis(700));
    assert_eq!(world.resource::<Flow>().phase, Phase::Racing);
    assert_eq!(hint(&mut world).1, Visibility::Hidden);
    if preset.is_some() {
        world
            .resource_mut::<crate::camera::Rig>()
            .settings
            .default_preset = 2;
        assert_eq!(hint(&mut world), ("PRESET 2".into(), Visibility::Inherited));
        world
            .resource_mut::<Time<Real>>()
            .advance_by(Duration::from_millis(1999));
        assert_eq!(hint(&mut world).1, Visibility::Inherited);
        world
            .resource_mut::<Time<Real>>()
            .advance_by(Duration::from_millis(1));
        assert_eq!(
            hint(&mut world),
            (
                "CAMERA PRESET 2 | Ctrl + 2: set camera".into(),
                Visibility::Inherited
            )
        );
        world.resource_mut::<crate::camera::Rig>().settings.mode = crate::CameraMode::Track;
        assert_eq!(hint(&mut world), ("TRACK".into(), Visibility::Inherited));
        world
            .resource_mut::<Time<Real>>()
            .advance_by(Duration::from_secs(2));
        assert_eq!(hint(&mut world).1, Visibility::Hidden);
    }
    assert!(!world.resource::<crate::render::ViewState>().sound_paused());
    assert_eq!(
        world
            .non_send_mut::<crate::simulation::Simulation>()
            .bridge
            .checkpoint()
            .unwrap(),
        checkpoint
    );
    assert_eq!(
        serde_json::to_value(&world.non_send::<crate::simulation::Simulation>().race).unwrap(),
        race
    );
    crate::render::stop(&mut world).unwrap();
    let mut next = control_input_world(&fixture, true, false, false, false, 0.);
    if preset.is_some() {
        // A new course identity must still load the same global preset.
        next.insert_resource(custom_camera::CustomCamera::new(
            fixture.0.clone(),
            Some("another-course"),
        ));
    }
    assert!(
        wait_until(|| {
            next.run_system_once(custom_camera::update).unwrap();
            let rig = next.resource::<crate::camera::Rig>();
            if let Some(slot) = preset {
                rig.presets[slot - 1].is_some()
            } else {
                rig.custom.is_some()
            }
        }),
        "Saved camera did not load"
    );
    let mut rig = next.resource_mut::<crate::camera::Rig>();
    if let Some(slot) = preset {
        assert_eq!(rig.presets[slot - 1], Some(stored));
    } else {
        assert_eq!(rig.custom, Some(stored));
    }
    rig.settings.mode = mode;
    rig.settings.default_preset = preset.unwrap_or(1) as u32;
    let first = rig.sample(Vec3::ZERO, Default::default(), 1.6, 0.);
    let second = rig.sample(Vec3::splat(50.), Default::default(), 1.6, 0.1);
    assert_eq!(first.0, second.0);
    assert_eq!(first.0.translation.to_array(), stored.position);
    next.resource_mut::<Flow>().phase = Phase::Racing;
    next.init_resource::<Time<Real>>();
    assert_eq!(hint(&mut next).1, Visibility::Hidden);
    crate::render::stop(&mut next).unwrap();
}

#[test]
fn timed_replay_crosses_expiry_and_continuation_keeps_race_and_ai_horizon() {
    use reverserally_game::recording::{COMPATIBILITY, Schema, Writer};
    for qualifying in [false, true] {
        let f = Fixture::new();
        if qualifying {
            f.qualifying_route(false);
        }
        let (mut bridge, ready) = crate::bridge::Bridge::start(&f.0,
        json!({"roster":f.0.join("roster.json"),"track":f.0.join("test.trk"),"palette":f.0.join("test.pal"),"no_scenery":true,"minutes":if qualifying { None } else { Some(1) },"qualifying":if qualifying { Some(reverserally_game::settings::QualifyingLength { distance: QualifyingDistance::Minutes, length: 1 }) } else { None }})).unwrap();
        let mut previous = bridge.initial_frame().unwrap();
        let mut race =
            crate::race::Session::new_timed(&ready.track, 1, &previous, bridge.ids.clone())
                .unwrap();
        if qualifying {
            race.enable_qualifying();
        }
        race.observe(5999, &previous, &previous);
        let schema = Schema::new(bridge.world().unwrap());
        let initial = schema
            .capture(
                bridge.world().unwrap(),
                &crate::race::recording::capture(&Some(race.clone())).unwrap(),
            )
            .unwrap();
        let path = f.0.join("timed.rrr");
        // Stored as a recording stores it, with the payload in the track view.
        let ready = ready.stored(&bridge.payload).unwrap();
        let mut writer = Writer::new(&path, json!({"compatibility":COMPATIBILITY,"observation_schema":5,"race_history":crate::race::recording::history(&Some(race.clone())).unwrap(),"schema":schema.value(),"checkpoint_hex":reverserally_game::assets::hex(&bridge.checkpoint().unwrap().encode().unwrap()),"ready":ready,"metadata":{"points":reverserally_game::settings::Points::default(),"recording":"rrr","diagnostic_replay":true,"mode":"headless"}}), initial).unwrap();
        let neutral = [[0; 4]; crate::bridge::MAX_PLAYERS];
        for tick in 0..20 {
            let current = bridge
                .step(&[neutral], Some(race.ai_context(tick)))
                .unwrap()[0];
            race.observe(6000 + tick, &previous, &current);
            race.validate(&bridge.ids).unwrap();
            writer
                .push_blocking(
                    tick + 1,
                    schema
                        .capture(
                            bridge.world().unwrap(),
                            &crate::race::recording::capture(&Some(race.clone())).unwrap(),
                        )
                        .unwrap(),
                    json!({"input":neutral[..previous.count],"applied":bridge.events[0]}),
                )
                .unwrap();
            previous = current;
        }
        writer.finish("completed").unwrap();
        crate::replay::verify_binary(&path, true).unwrap();
        let mut playback =
            crate::simulation::Simulation::open_replay(&path, &f.0.join("continued.rrr")).unwrap();
        playback.seek_replay(0).unwrap();
        assert_eq!(playback.race.as_ref().unwrap().time_remaining(), Some(1));
        playback.seek_replay(10).unwrap();
        let race_before = serde_json::to_value(&playback.race).unwrap();
        let target = playback.race.as_ref().unwrap().ai_context(10)["laps"]
            .as_u64()
            .unwrap() as u32;
        playback.resume_replay(true, None).unwrap();
        assert_eq!(serde_json::to_value(&playback.race).unwrap(), race_before);
        assert_eq!(playback.bridge.world().unwrap().laps as u32, target);
        playback.advance(1, neutral).unwrap();
        assert_eq!(playback.race.as_ref().unwrap().elapsed_ticks, 6010);
        playback.reset().unwrap();
        assert_eq!(serde_json::to_value(&playback.race).unwrap(), race_before);
        playback.finish("completed", None).unwrap();
    }
}

#[test]
fn hotlap_binary_replay_regeneration_seek_continuation_and_reset() {
    let f = Fixture::new();
    let path = f.0.join("hotlap.rrr");
    let (bridge, ready) = crate::bridge::Bridge::start(&f.0,
        json!({"roster":f.0.join("roster.json"),"track":f.0.join("test.trk"),"palette":f.0.join("test.pal"),"no_scenery":true,"hotlap":true})).unwrap();
    let mut sim = crate::simulation::Simulation::new(
        bridge,
        ready,
        &path,
        json!({"points":reverserally_game::settings::Points::default(),"recording":"rrr","diagnostic_replay":true,"mode":"headless", "lap_database_path":f.0.join("rr.sqlite")}),
        Some(30),
        None,
    )
    .unwrap();
    assert!(sim.race.is_none());
    assert!(sim.bridge.world().unwrap().hotlap);
    let neutral = [[0; 4]; crate::bridge::MAX_PLAYERS];
    sim.advance(30, neutral).unwrap();
    sim.finish("completed", None).unwrap();
    let db = rusqlite::Connection::open(f.0.join("rr.sqlite")).unwrap();
    let context: String = db
        .query_row("SELECT context_json FROM sessions", [], |r| r.get(0))
        .unwrap();
    let context: serde_json::Value = serde_json::from_str(&context).unwrap();
    assert_eq!(context["traffic"]["enabled"], false);
    assert_eq!(context["traffic"]["sample_hz"], 0);
    // Laps name their cars by pack, index and hash: the context keeps no car
    // records, HD models or presentation.
    let roster = context["physics"]["roster"].as_array().unwrap();
    assert!(!roster.is_empty());
    assert!(roster.iter().all(|p| p.get("definition_hex").is_none()
        && p["definition_sha256"].is_string()
        && p["car"].is_string()));
    assert!(context["physics"].get("hd_models").is_none());
    assert!(context.get("visuals").is_none());
    drop(db);
    let final_world = sim.bridge.world().unwrap().fields();
    crate::replay::verify_binary(&path, true).unwrap();
    crate::replay::verify_binary(&path, false).unwrap();
    let mut playback =
        crate::simulation::Simulation::open_replay(&path, &f.0.join("continued-hotlap.rrr"))
            .unwrap();
    playback.seek_replay(20).unwrap();
    playback.resume_replay(true, None).unwrap();
    assert!(playback.bridge.world().unwrap().hotlap);
    assert!(playback.race.is_none());
    let resumed_world = playback.bridge.world().unwrap().fields();
    playback.advance(10, neutral).unwrap();
    assert_eq!(playback.bridge.world().unwrap().fields(), final_world);
    playback.reset().unwrap();
    assert_eq!(playback.bridge.world().unwrap().fields(), resumed_world);
    playback.finish("completed", None).unwrap();
}

#[test]
fn kilometer_replay_regeneration_seek_continuation_and_reset() {
    let f = Fixture::new();
    let path = f.0.join("kilometers.rrr");
    let (bridge, ready) = crate::bridge::Bridge::start(&f.0,
        json!({"roster":f.0.join("roster.json"),"track":f.0.join("test.trk"),"palette":f.0.join("test.pal"),"no_scenery":true,"kilometers":1})).unwrap();
    let mut sim = crate::simulation::Simulation::new(
        bridge,
        ready,
        &path,
        json!({"points":reverserally_game::settings::Points::default(),"recording":"rrr","diagnostic_replay":true,"mode":"headless"}),
        Some(30),
        None,
    )
    .unwrap();
    assert_eq!(sim.race.as_ref().unwrap().target_laps, 6);
    assert_eq!(sim.bridge.world().unwrap().laps, 6);
    let neutral = [[0; 4]; crate::bridge::MAX_PLAYERS];
    sim.advance(30, neutral).unwrap();
    sim.finish("completed", None).unwrap();
    crate::replay::verify_binary(&path, true).unwrap();
    let mut playback =
        crate::simulation::Simulation::open_replay(&path, &f.0.join("continued.rrr")).unwrap();
    playback.seek_replay(20).unwrap();
    let race_before = serde_json::to_value(&playback.race).unwrap();
    assert_eq!(
        playback
            .race
            .as_ref()
            .unwrap()
            .kilometer_distance
            .as_ref()
            .unwrap()
            .lap_meters,
        187
    );
    playback.resume_replay(true, None).unwrap();
    assert_eq!(serde_json::to_value(&playback.race).unwrap(), race_before);
    playback.advance(1, neutral).unwrap();
    playback.reset().unwrap();
    assert_eq!(serde_json::to_value(&playback.race).unwrap(), race_before);
    playback.finish("completed", None).unwrap();
}

#[test]
fn start_penalties_survive_replay_continuation_and_clear_on_reset() {
    check_start("laps", 3, &[0], false);
    check_start("laps", 3, &[50], true);
    // Different penalties in the same race also catch swapped input slots.
    check_start("kilometers", 1, &[0, 50], false);
    check_start("minutes", 1, &[50, 0], false);
    check_start("hotlap", 0, &[0, 50], false);
}

fn check_start(distance: &str, target: u32, holds: &[u8], mixed_grid: bool) {
    let f = Fixture::new();
    if !mixed_grid {
        let roster =
            vec![json!({"car":"test.car","car_index":0,"controller":"human"}); holds.len()];
        fs::write(
            f.0.join("roster.json"),
            serde_json::to_vec(&roster).unwrap(),
        )
        .unwrap();
    }
    let path = f.0.join("start.rrr");
    let mut options = json!({"roster":f.0.join("roster.json"),"track":f.0.join("test.trk"),"palette":f.0.join("test.pal"),"no_scenery":true});
    options[distance] = if distance == "hotlap" {
        json!(true)
    } else {
        json!(target)
    };
    let (bridge, ready) = crate::bridge::Bridge::start(&f.0, options).unwrap();
    let mut sim = crate::simulation::Simulation::new(
        bridge,
        ready,
        &path,
        // These ticks run faster than wall time; use lossless blocking writes.
        json!({"points":reverserally_game::settings::Points::default(),"recording":"rrr","diagnostic_replay":true,"mode":"headless"}),
        Some(60),
        (distance == "laps").then_some(target),
    )
    .unwrap();
    let held = [[1, 0, 0, 0]; crate::bridge::MAX_PLAYERS];
    // Resuming at tick zero must still arm the start penalty.
    sim.arm_start([211; crate::bridge::MAX_PLAYERS]);
    let mut penalties = [0; crate::bridge::MAX_PLAYERS];
    penalties[..holds.len()].copy_from_slice(holds);
    sim.arm_start(penalties);
    sim.advance(10, held).unwrap();
    let world = sim.bridge.world().unwrap();
    if !mixed_grid {
        assert_eq!(world.cars.len(), holds.len());
    }
    for (car, hold) in world.cars.iter().zip(holds) {
        assert_eq!(car.state.raw[1], hold.saturating_sub(10));
    }
    if !mixed_grid && distance != "minutes" {
        assert_eq!(world.laps, 10);
    }
    // Later resume countdowns cannot replace the remaining delay.
    sim.arm_start([211; crate::bridge::MAX_PLAYERS]);
    sim.advance(10, held).unwrap();
    let expected = sim.bridge.world().unwrap().fields();
    sim.finish("completed", None).unwrap();
    crate::replay::verify_binary(&path, true).unwrap();
    let mut playback =
        crate::simulation::Simulation::open_replay(&path, &path.with_extension("continued.rrr"))
            .unwrap();
    playback.seek_replay(10).unwrap();
    playback.resume_replay(true, None).unwrap();
    playback.log.settings.mode = crate::simulation::RunMode::Headless;
    playback.arm_start([211; crate::bridge::MAX_PLAYERS]);
    playback.advance(10, held).unwrap();
    assert_eq!(playback.bridge.world().unwrap().fields(), expected);
    playback.finish("completed", None).unwrap();
    if mixed_grid {
        sim.reset().unwrap();
        assert_eq!(sim.bridge.world().unwrap().cars[0].state.raw[1], 0);
        sim.advance(1, held).unwrap();
        assert_eq!(sim.bridge.world().unwrap().cars[0].state.raw[1], 0);
        sim.finish("completed", None).unwrap();
    }
}

#[test]
fn race_viewer_preserves_world_exports_whole_replay_and_continues_recording() {
    let f = Fixture::new();
    for (keep, legacy) in [(false, false), (true, false), (false, true)] {
        let directory = f.0.join(format!("viewer-{keep}-{legacy}"));
        let path = directory.join(if legacy { "diagnostics" } else { "race.rrr" });
        let (bridge, ready) = crate::bridge::Bridge::start(&f.0, json!({"roster":f.0.join("roster.json"),"track":f.0.join("test.trk"),"palette":f.0.join("test.pal"),"no_scenery":true,"laps":3})).unwrap();
        let mut sim = crate::simulation::Simulation::new(
            bridge,
            ready,
            &path,
            json!({"points":reverserally_game::settings::Points::default(),"recording":if legacy {"legacy"} else if keep {"rrr"} else {"autosave"},"diagnostic_replay":true,"mode":"headless"}),
            None,
            Some(3),
        )
        .unwrap();
        let mut flow = crate::race_ui::Flow::new(true);
        flow.phase = crate::race_ui::Phase::Paused;
        flow.replay_directory = directory.clone();
        open_race_viewer(&mut flow, &mut sim);
        assert_eq!(sim.playback.as_ref().unwrap().reader.ticks, 0);
        sim.return_to_race().unwrap();
        for _ in 0..14 {
            sim.advance(8, [[0; 4]; crate::bridge::MAX_PLAYERS])
                .unwrap();
        }
        let checkpoint = sim.bridge.checkpoint().unwrap();
        let race = serde_json::to_value(&sim.race).unwrap();
        open_race_viewer(&mut flow, &mut sim);
        assert_eq!(sim.playback.as_ref().unwrap().reader.ticks, 112);
        assert!(sim.playback.as_ref().unwrap().paused);
        assert!(sim.bridge.world().is_err());
        // A direction change starts at 1x; repeated presses add 0.25x.
        sim.seek_replay(100).unwrap();
        let mut reference = sim.playback.as_ref().unwrap().reader.fork().unwrap();
        for (reverse, speed, elapsed, tick) in [
            (true, -1., 0.02, 98),
            (true, -1.25, 0.04, 93),
            (true, -1.5, 0.02, 90),
            (false, 1., 0.02, 92),
            (false, 1.25, 0.04, 97),
            (false, 1.5, 0.02, 100),
        ] {
            sim.playback.as_mut().unwrap().play_direction(reverse);
            assert_eq!(sim.playback.as_ref().unwrap().speed, speed);
            sim.advance_playback(elapsed).unwrap();
            assert_eq!(sim.bridge.tick, tick);
            // Pass the bounded reverse cache, then replay from zero so the
            // reference remains independent of the viewer's reverse transitions.
            reference.seek(reference.ticks).unwrap();
            reference.seek(0).unwrap();
            reference.seek(tick).unwrap();
            assert_eq!(sim.playback.as_ref().unwrap().reader.image, reference.image);
            assert_eq!(
                sim.suspended_race
                    .as_mut()
                    .unwrap()
                    .bridge
                    .checkpoint()
                    .unwrap(),
                checkpoint
            );
        }
        // Release the Windows file handle before the viewer removes its snapshot.
        drop(reference);
        for _ in 0..12 {
            sim.playback.as_mut().unwrap().play_direction(false);
        }
        assert_eq!(sim.playback.as_ref().unwrap().speed, 4.5);
        sim.playback.as_mut().unwrap().play_direction(true);
        assert_eq!(sim.playback.as_ref().unwrap().speed, -1.);
        sim.seek_replay(2).unwrap();
        sim.advance_playback(0.04).unwrap();
        assert_eq!(sim.bridge.tick, 0);
        assert!(sim.playback.as_ref().unwrap().paused);
        assert_eq!(sim.clock.accumulator, 0.);
        sim.playback.as_mut().unwrap().play_direction(false);
        sim.seek_replay(110).unwrap();
        sim.advance_playback(0.04).unwrap();
        assert_eq!(sim.bridge.tick, 112);
        assert!(sim.playback.as_ref().unwrap().paused);
        assert_eq!(sim.clock.accumulator, 0.);
        sim.advance_playback(1.).unwrap();
        assert_eq!(sim.bridge.tick, 112);
        sim.seek_replay(100).unwrap();
        sim.playback.as_mut().unwrap().play_direction(true);
        sim.playback.as_mut().unwrap().play_direction(true);
        for _ in 0..10 {
            sim.advance_playback(0.003).unwrap();
        }
        assert_eq!(sim.bridge.tick, 97);
        assert!((sim.clock.accumulator - 0.0075).abs() < 1e-12);
        sim.advance_playback(0.002).unwrap();
        assert_eq!(sim.bridge.tick, 96);
        assert!(sim.clock.accumulator.abs() < 1e-12);
        sim.seek_replay(20).unwrap();
        flow.save_action(Some(crate::race_ui::Action::SaveReplay), &mut sim);
        flow.save_dialog.as_mut().unwrap().name = "autosave".into();
        flow.save_action(Some(crate::race_ui::Action::ConfirmSave), &mut sim);
        assert!(
            flow.save_dialog
                .as_ref()
                .unwrap()
                .status
                .starts_with("Could not save:")
        );
        flow.save_dialog.as_mut().unwrap().name = "highlight".into();
        flow.save_action(Some(crate::race_ui::Action::ConfirmSave), &mut sim);
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        while flow.save_dialog.as_ref().unwrap().status == "Saving replay…" {
            assert!(std::time::Instant::now() < deadline);
            // Export's cloned source handle must not interfere with viewing.
            sim.seek_replay(2).unwrap();
            sim.seek_replay(90).unwrap();
            flow.save_action(None, &mut sim);
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert_eq!(
            flow.save_dialog.as_ref().unwrap().status,
            "Saved: highlight.rrr"
        );
        let export = directory.join("highlight.rrr");
        let mut saved = reverserally_game::recording::Reader::open_verified(&export).unwrap();
        let mut pinned = sim.playback.as_ref().unwrap().reader.fork().unwrap();
        assert_eq!(saved.ticks, pinned.ticks);
        for tick in 0..=pinned.ticks {
            saved.seek(tick).unwrap();
            pinned.seek(tick).unwrap();
            assert_eq!(saved.image, pinned.image);
        }
        drop(saved);
        drop(pinned);
        crate::replay::verify_binary(&export, true).unwrap();
        flow.save_action(Some(crate::race_ui::Action::ConfirmSave), &mut sim);
        while flow.save_dialog.as_ref().unwrap().status == "Saving replay…" {
            assert!(std::time::Instant::now() < deadline);
            std::thread::sleep(std::time::Duration::from_millis(5));
            flow.save_action(None, &mut sim);
        }
        assert!(
            flow.save_dialog
                .as_ref()
                .unwrap()
                .status
                .starts_with("Could not save:")
        );
        flow.save_action(Some(crate::race_ui::Action::CancelSave), &mut sim);
        sim.return_to_race().unwrap();
        assert_eq!(flow.phase, crate::race_ui::Phase::Paused);
        assert_eq!(sim.bridge.checkpoint().unwrap(), checkpoint);
        assert_eq!(serde_json::to_value(&sim.race).unwrap(), race);
        sim.advance(3, [[0; 4]; crate::bridge::MAX_PLAYERS])
            .unwrap();
        sim.finish("completed", None).unwrap();
        let recording = if keep {
            path
        } else {
            directory.join("autosave.rrr")
        };
        crate::replay::verify_binary(&recording, true).unwrap();
        assert_eq!(
            reverserally_game::recording::Reader::open(&recording)
                .unwrap()
                .ticks,
            115
        );
        flow.phase = crate::race_ui::Phase::Results;
        open_race_viewer(&mut flow, &mut sim);
        assert_eq!(sim.playback.as_ref().unwrap().reader.ticks, 115);
        sim.return_to_race().unwrap();
        assert!(sim.finished);
        assert_eq!(flow.phase, crate::race_ui::Phase::Results);
    }
}

#[test]
fn twenty_four_car_graphical_launch_and_tick_fit_a_one_megabyte_stack() {
    // Windows executables have a 1 MiB main stack; the test harness normally has more.
    // Exercise the real menu-to-race call chain and the first graphical update there.
    std::thread::Builder::new()
        .stack_size(1024 * 1024)
        .spawn(|| {
            use bevy::prelude::*;
            assert!(std::mem::size_of::<crate::simulation::Simulation>() < 48 * 1024);
            let f = Fixture::new();
            let mut config = reverserally_game::settings::GameSettings::default();
            config.game.extended_starting_grid = true;
            fs::write(
                f.0.join("settings.json"),
                serde_json::to_vec(&config).unwrap(),
            )
            .unwrap();
            let roster: Vec<_> = (0..24)
                .map(|_| json!({"car":"test.car","car_index":0,"controller":"ai","skill":100}))
                .collect();
            fs::write(
                f.0.join("roster.json"),
                serde_json::to_vec(&roster).unwrap(),
            )
            .unwrap();
            let mut world = World::new();
            world.init_resource::<Assets<Mesh>>();
            world.init_resource::<Assets<StandardMaterial>>();
            world.init_resource::<Assets<Image>>();
            world.init_resource::<Assets<crate::ground_material::GroundMaterial>>();
            world.init_resource::<Assets<crate::cloud_material::CloudMaterial>>();
            world.init_resource::<Assets<crate::cloud_material::sprites::SpriteMaterial>>();
            world.init_resource::<Assets<bevy::render::storage::ShaderBuffer>>();
            world.init_resource::<ButtonInput<bevy::input::keyboard::Key>>();
            world.init_resource::<ButtonInput<KeyCode>>();
            world.init_resource::<UiScale>();
            world.init_resource::<Messages<bevy::window::WindowCloseRequested>>();
            world.init_resource::<Messages<bevy::app::AppExit>>();
            world.spawn(Window {
                focused: true,
                ..default()
            });

            let mut args =
                Args::try_parse_from(["game", "--no-menu", "--no-scenery", "--sound-volume", "0"])
                    .unwrap();
            args.data_dir = Some(f.0.clone());
            args.settings_file = Some(f.0.join("settings.json"));
            args.roster = Some(f.0.join("roster.json"));
            args.track = Some(f.0.join("test.trk"));
            args.palette = Some(f.0.join("test.pal"));
            args.preferences = config;
            args.laps = Some(5);
            crate::run_session(diagnostic_args(args), Some(&mut world)).unwrap();
            assert_eq!(
                world
                    .non_send::<crate::simulation::Simulation>()
                    .current
                    .count,
                24
            );
            world.resource_mut::<crate::race_ui::Flow>().phase = crate::race_ui::Phase::Racing;
            crate::render::check_drive_after(&mut world, std::time::Duration::from_millis(10));
            assert_eq!(
                world
                    .non_send::<crate::simulation::Simulation>()
                    .bridge
                    .tick,
                1
            );
            crate::render::stop(&mut world).unwrap();
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn twenty_four_car_simulation_bridge_accepts_waiting_ai_and_wave_release() {
    let f = Fixture::new();
    let mut config = reverserally_game::settings::GameSettings::default();
    config.game.extended_starting_grid = true;
    // Timed against the fixed default; the fixture track defeats Auto's drive.
    config.game.extended_grid_wave_time = reverserally_game::physics::start_grid::WaveChoice::Fixed(
        reverserally_game::physics::start_grid::WaveTime::default(),
    );
    fs::write(
        f.0.join("settings.json"),
        serde_json::to_vec(&config).unwrap(),
    )
    .unwrap();
    let roster: Vec<_> = (0..24)
        .map(|_| json!({"car":"test.car","car_index":0,"controller":"ai","skill":100}))
        .collect();
    fs::write(
        f.0.join("roster.json"),
        serde_json::to_vec(&roster).unwrap(),
    )
    .unwrap();
    let options = json!({"roster":f.0.join("roster.json"),"track":f.0.join("test.trk"),"palette":f.0.join("test.pal"),"no_scenery":true,"laps":3});
    let mut options = options;
    options["settings_file"] = json!(f.0.join("settings.json"));
    let (bridge, ready) = crate::bridge::Bridge::start(&f.0, options).unwrap();
    let mut sim = crate::simulation::Simulation::new(
        bridge,
        ready,
        &f.0.join("wave.rrr"),
        json!({"mode":"headless","recording":"rrr","diagnostic_replay":true,"points":reverserally_game::settings::Points::default()}),
        Some(700),
        Some(3),
    )
    .unwrap();
    assert!(sim.current.consumables[6..24].iter().all(|c| c.waiting));
    let mut countdowns = std::collections::BTreeSet::new();
    let mut go = std::collections::BTreeSet::new();
    // The last wave releases at 630; later ticks would only repeat the light checks.
    for tick in 0usize..=700 {
        if tick > 0 {
            sim.advance(1, [[0; 4]; crate::bridge::MAX_PLAYERS])
                .unwrap();
        }
        if let Some(lights) = crate::wave_start::lights(&sim)
            && !lights.go
        {
            countdowns.insert((lights.wave, lights.lit));
        }
        assert_eq!(
            crate::wave_start::visible_lights(&sim),
            crate::wave_start::lights(&sim)
        );
        if let Some(release) = crate::wave_start::release(&sim) {
            go.insert(release.wave);
        }
        if tick.is_multiple_of(210) && tick <= 630 {
            for wave in 0..4 {
                assert_eq!(
                    sim.current.released_at[wave * 6],
                    (wave * 210 <= tick).then_some((wave * 210) as u64)
                );
            }
            if tick < 630 {
                let lights = crate::wave_start::lights(&sim).unwrap();
                assert_eq!(
                    (lights.wave, lights.lit, lights.go),
                    (tick / 210 + 2, 1, false)
                );
            }
        }
    }
    assert_eq!(
        countdowns,
        (2..=4)
            .flat_map(|w| (1..=3).map(move |lit| (w, lit)))
            .collect()
    );
    assert_eq!(go, [2, 3, 4].into_iter().collect());
    assert!(sim.current.consumables[..24].iter().all(|c| !c.waiting));
    assert_eq!(sim.race.as_ref().unwrap().racers[9].elapsed_ticks, 700);
    sim.finish("completed", None).unwrap();
    crate::replay::verify_binary(&f.0.join("wave.rrr"), true).unwrap();
}

fn assert_confirmation_has_no_selection(world: &mut World) {
    use crate::race_ui::{Action, Flow};
    use bevy::ecs::system::RunSystemOnce;
    let target = world.resource::<Flow>().confirmation;
    assert!(target.is_some());
    for key in [
        Key::ArrowLeft,
        Key::ArrowRight,
        Key::ArrowUp,
        Key::ArrowDown,
        Key::Tab,
    ] {
        world.resource_mut::<ButtonInput<Key>>().press(key);
        world
            .run_system_once(crate::race_ui::pause_keyboard)
            .unwrap();
        assert_eq!(world.resource::<Flow>().action, None);
        crate::render::check_drive_after(world, Duration::ZERO);
        assert_eq!(world.resource::<Flow>().confirmation, target);
    }
    let buttons: Vec<_> = world
        .query::<(Entity, &Action)>()
        .iter(world)
        .filter(|(_, action)| matches!(action, Action::ConfirmDecision | Action::CancelDecision))
        .map(|(entity, _)| entity)
        .collect();
    assert_eq!(buttons.len(), 2);
    for entity in &buttons {
        *world.get_mut::<Interaction>(*entity).unwrap() = Interaction::Hovered;
        world.run_system_once(crate::race_ui::buttons).unwrap();
        world
            .run_system_once(crate::race_ui::pause_selection)
            .unwrap();
        assert_eq!(world.resource::<Flow>().action, None);
        for button in &buttons {
            assert_eq!(
                world.get::<BackgroundColor>(*button).unwrap().0,
                Color::srgb_u8(0, 55, 76)
            );
        }
        *world.get_mut::<Interaction>(*entity).unwrap() = Interaction::None;
        world.run_system_once(crate::race_ui::buttons).unwrap();
    }
}

#[test]
fn replay_save_chords_open_dialog_and_export_without_changing_the_suspended_race() {
    use crate::{
        race_ui::{Flow, Phase},
        simulation::Simulation,
    };
    use bevy::ecs::system::RunSystemOnce;
    for (binding, modifier, trigger, letter, name) in [
        (
            "Ctrl+KeyS",
            KeyCode::ControlLeft,
            KeyCode::KeyS,
            "s",
            "shortcut-left",
        ),
        (
            "Ctrl+KeyS",
            KeyCode::ControlRight,
            KeyCode::KeyS,
            "S",
            "shortcut-right",
        ),
        (
            "Shift+KeyP",
            KeyCode::ShiftLeft,
            KeyCode::KeyP,
            "p",
            "shortcut-rebound",
        ),
    ] {
        let fixture = Fixture::new();
        let mut world = rewind_input_world(&fixture, true, true);
        world.init_resource::<crate::options::Editor>();
        std::sync::Arc::make_mut(
            &mut world
                .resource_mut::<crate::options::Editor>()
                .saved
                .keybinds
                .0,
        )
        .insert("save_replay".into(), vec![binding.into()]);
        world.init_resource::<Messages<bevy::input::keyboard::KeyboardInput>>();
        world
            .non_send_mut::<Simulation>()
            .advance(20, [[0; 4]; crate::bridge::MAX_PLAYERS])
            .unwrap();
        let checkpoint = world
            .non_send_mut::<Simulation>()
            .bridge
            .checkpoint()
            .unwrap();
        world.resource_mut::<Flow>().phase = Phase::Paused;
        world.resource_mut::<Flow>().replay_directory = fixture.0.join("exports");
        world.resource_scope(|world, mut flow: Mut<Flow>| {
            open_race_viewer(&mut flow, &mut world.non_send_mut::<Simulation>());
        });
        world
            .resource_mut::<crate::render::ViewState>()
            .replay_controls_hidden = true;
        let window = world
            .query_filtered::<Entity, With<Window>>()
            .single(&world)
            .unwrap();
        // Only the complete physical chord in a focused window may open the dialog.
        world.resource_mut::<ButtonInput<KeyCode>>().reset(trigger);
        world.resource_mut::<ButtonInput<KeyCode>>().press(trigger);
        world
            .resource_mut::<ButtonInput<Key>>()
            .press(Key::Character(letter.into()));
        crate::render::check_drive_after(&mut world, Duration::ZERO);
        assert!(world.resource::<Flow>().save_dialog.is_none());
        world.get_mut::<Window>(window).unwrap().focused = false;
        world.resource_mut::<ButtonInput<KeyCode>>().press(modifier);
        world.resource_mut::<ButtonInput<KeyCode>>().reset(trigger);
        world.resource_mut::<ButtonInput<KeyCode>>().press(trigger);
        world
            .resource_mut::<ButtonInput<Key>>()
            .press(Key::Character(letter.into()));
        crate::render::check_drive_after(&mut world, Duration::ZERO);
        assert!(world.resource::<Flow>().save_dialog.is_none());
        world.get_mut::<Window>(window).unwrap().focused = true;
        world.resource_mut::<ButtonInput<KeyCode>>().reset(trigger);
        world.resource_mut::<ButtonInput<KeyCode>>().press(trigger);
        world
            .resource_mut::<ButtonInput<Key>>()
            .press(Key::Character(letter.into()));
        crate::render::check_drive_after(&mut world, Duration::ZERO);
        assert!(
            world
                .non_send::<Simulation>()
                .playback
                .as_ref()
                .unwrap()
                .paused
        );
        assert!(world.resource::<Flow>().save_dialog.is_some());
        world
            .resource_mut::<Flow>()
            .save_dialog
            .as_mut()
            .unwrap()
            .name = name.into();
        // A repeated save shortcut leaves an edited name intact.
        world.resource_mut::<ButtonInput<KeyCode>>().reset(trigger);
        world.resource_mut::<ButtonInput<KeyCode>>().press(trigger);
        world
            .resource_mut::<ButtonInput<Key>>()
            .press(Key::Character(letter.into()));
        crate::render::check_drive_after(&mut world, Duration::ZERO);
        assert_eq!(
            world.resource::<Flow>().save_dialog.as_ref().unwrap().name,
            name
        );
        world.resource_mut::<ButtonInput<Key>>().press(Key::Enter);
        world
            .run_system_once(crate::race_ui::save_keyboard)
            .unwrap();
        crate::render::check_drive_after(&mut world, Duration::ZERO);
        let deadline = std::time::Instant::now() + Duration::from_secs(10);
        while world
            .resource::<Flow>()
            .save_dialog
            .as_ref()
            .unwrap()
            .status
            == "Saving replay…"
        {
            assert!(std::time::Instant::now() < deadline);
            std::thread::sleep(Duration::from_millis(1));
            crate::render::check_drive_after(&mut world, Duration::ZERO);
        }
        assert_eq!(
            world
                .resource::<Flow>()
                .save_dialog
                .as_ref()
                .unwrap()
                .status,
            format!("Saved: {name}.rrr")
        );
        let saved = reverserally_game::recording::Reader::open(
            &fixture.0.join(format!("exports/{name}.rrr")),
        )
        .unwrap();
        assert_eq!(saved.ticks, 20);
        drop(saved);
        world.resource_mut::<ButtonInput<Key>>().press(Key::Escape);
        world
            .run_system_once(crate::race_ui::save_keyboard)
            .unwrap();
        crate::render::check_drive_after(&mut world, Duration::ZERO);
        assert!(world.resource::<Flow>().save_dialog.is_none());
        assert!(world.non_send::<Simulation>().playback.is_some());
        world.non_send_mut::<Simulation>().return_to_race().unwrap();
        assert_eq!(
            world
                .non_send_mut::<Simulation>()
                .bridge
                .checkpoint()
                .unwrap(),
            checkpoint
        );
        crate::render::stop(&mut world).unwrap();
    }
}

#[test]
fn recording_toggle_reset_failure_and_replay_controls() {
    let f = Fixture::new();
    let options = json!({"roster":f.0.join("roster.json"),"track":f.0.join("test.trk"),"palette":f.0.join("test.pal"),"no_scenery":true,"laps":3});
    for enabled in [false, true] {
        let path = f.0.join(format!("output-{enabled}/race.rrr"));
        let (bridge, ready) = crate::bridge::Bridge::start(&f.0, options.clone()).unwrap();
        let mut sim = crate::simulation::Simulation::new(
            bridge,
            ready,
            &path,
            json!({"points":reverserally_game::settings::Points::default(),"recording":if enabled {"rrr"}else{"off"},"diagnostic_replay":true,"mode":"headless"}),
            Some(12),
            Some(3),
        )
        .unwrap();
        sim.advance(12, [[0; 4]; crate::bridge::MAX_PLAYERS])
            .unwrap();
        let world = reverserally_game::physics::persistence::capture(sim.bridge.world().unwrap());
        let mut flow = crate::race_ui::Flow::new(true);
        flow.phase = crate::race_ui::Phase::Paused;
        flow.replay_directory = f.0.join("replays");
        flow.save_action(Some(crate::race_ui::Action::SaveReplay), &mut sim);
        let name = format!("manual-{enabled}");
        flow.save_dialog.as_mut().unwrap().name = name.clone();
        flow.save_action(Some(crate::race_ui::Action::ConfirmSave), &mut sim);
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        while flow.save_dialog.as_ref().unwrap().status == "Saving replay…" {
            assert!(std::time::Instant::now() < deadline);
            std::thread::sleep(std::time::Duration::from_millis(5));
            flow.save_action(None, &mut sim);
        }
        assert_eq!(
            flow.save_dialog.as_ref().unwrap().status,
            format!("Saved: {name}.rrr")
        );
        assert_eq!(flow.phase, crate::race_ui::Phase::Paused);
        assert_eq!(sim.bridge.tick, 12);
        crate::replay::verify_binary(&f.0.join(format!("replays/{name}.rrr")), true).unwrap();
        assert_eq!(
            world,
            reverserally_game::physics::persistence::capture(sim.bridge.world().unwrap())
        );
        flow.save_action(Some(crate::race_ui::Action::CancelSave), &mut sim);
        assert!(flow.save_dialog.is_none());
        sim.finish("completed", None).unwrap();
        assert!(sim.recording_error.is_none());
        if !enabled {
            assert_eq!(sim.log.path, path.parent().unwrap().join("autosave.rrr"));
            crate::replay::verify_binary(&sim.log.path, true).unwrap();
            sim.reset().unwrap();
            sim.advance(2, [[0; 4]; crate::bridge::MAX_PLAYERS])
                .unwrap();
            sim.finish("completed", None).unwrap();
            assert_eq!(
                reverserally_game::recording::Reader::open(&sim.log.path)
                    .unwrap()
                    .ticks,
                2
            );
            continue;
        }
        crate::replay::verify_binary(&path, true).unwrap();
        let reader = reverserally_game::recording::Reader::open(&path).unwrap();
        for key in ["physics", "visual", "visuals", "track", "initial_state"] {
            assert!(reader.header["metadata"].get(key).is_none());
        }
        let mut replay =
            crate::simulation::Simulation::open_replay(&path, &f.0.join("resumes/new.rrr"))
                .unwrap();
        assert_eq!(replay.log.launch.metadata, sim.log.launch.metadata);
        assert_eq!(replay.log.launch.visuals, sim.log.launch.visuals);
        assert_eq!(replay.log.launch.track, sim.log.launch.track);
        assert_eq!(
            replay.bridge.initial_frame().unwrap(),
            sim.bridge.initial_frame().unwrap()
        );
        replay.seek_replay(12).unwrap();
        let copy = f.0.join("standalone-copy.rrr");
        replay.save_replay(&copy).unwrap().recv().unwrap().unwrap();
        crate::replay::compare(&path, &copy).unwrap();
        replay.resume_replay(false, None).unwrap();
        assert_eq!(
            world,
            reverserally_game::physics::persistence::capture(replay.bridge.world().unwrap())
        );
        replay
            .advance(1, [[0; 4]; crate::bridge::MAX_PLAYERS])
            .unwrap();
        assert_eq!(replay.race.as_ref().unwrap().elapsed_ticks, 13);
        replay.reset().unwrap();
        assert_eq!(replay.race.as_ref().unwrap().elapsed_ticks, 12);
        assert_eq!(
            world,
            reverserally_game::physics::persistence::capture(replay.bridge.world().unwrap())
        );
        assert!(f.0.join("resumes/autosave.rrr").exists());
        assert!(f.0.join("resumes/autosave.rrr.partial").exists());
        sim.reset().unwrap();
        sim.advance(2, [[0; 4]; crate::bridge::MAX_PLAYERS])
            .unwrap();
        sim.finish("completed", None).unwrap();
        assert_eq!(
            reverserally_game::recording::Reader::open(&sim.log.path)
                .unwrap()
                .ticks,
            2
        );
        assert_eq!(
            reverserally_game::recording::Reader::open(&path)
                .unwrap()
                .ticks,
            12
        );
        let mut app = App::new();
        app.insert_non_send(
            crate::simulation::Simulation::open_replay(&path, &f.0.join("unused.rrr")).unwrap(),
        )
        .init_resource::<crate::replay_ui::Controls>()
        .insert_resource(crate::race_ui::Flow::new(false))
        .init_resource::<ButtonInput<MouseButton>>()
        .add_systems(Update, crate::replay_ui::input);
        app.world_mut().spawn(Window {
            focused: true,
            ..default()
        });
        app.world_mut().spawn((
            crate::replay_ui::Timeline,
            Interaction::Pressed,
            bevy::ui::RelativeCursorPosition {
                cursor_over: true,
                normalized: Some(Vec2::new(0., 0.)),
            },
        ));
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .press(MouseButton::Left);
        app.update();
        assert!(matches!(
            app.world().resource::<crate::replay_ui::Controls>().action,
            Some(crate::replay_ui::Action::Seek(6))
        ));
        app.world_mut()
            .resource_mut::<crate::replay_ui::Controls>()
            .action = None;
        app.world_mut()
            .resource_scope(|world, mut flow: Mut<crate::race_ui::Flow>| {
                let mut sim = world.non_send_mut::<crate::simulation::Simulation>();
                flow.save_action(Some(crate::race_ui::Action::SaveReplay), &mut sim);
            });
        app.update();
        assert!(
            app.world()
                .resource::<crate::replay_ui::Controls>()
                .action
                .is_none()
        );
        drop(app);
        let (bridge, ready) = crate::bridge::Bridge::start(&f.0, options.clone()).unwrap();
        let mut blocked = crate::simulation::Simulation::new(
            bridge,
            ready,
            &path,
            json!({"points":reverserally_game::settings::Points::default(),"recording":"rrr","diagnostic_replay":true}),
            Some(1),
            Some(3),
        )
        .unwrap();
        assert!(blocked.recording_error.is_some());
        let checkpoint = blocked.bridge.checkpoint().unwrap();
        let mut flow = crate::race_ui::Flow::new(true);
        flow.phase = crate::race_ui::Phase::Paused;
        flow.replay_action(Some(crate::race_ui::Action::OpenReplay), &mut blocked);
        assert!(flow.replay_status.starts_with("Could not open replay:"));
        assert!(blocked.playback.is_none());
        assert_eq!(blocked.bridge.checkpoint().unwrap(), checkpoint);
        blocked
            .advance(1, [[0; 4]; crate::bridge::MAX_PLAYERS])
            .unwrap();
        assert_eq!(blocked.bridge.tick, 1);
    }
}

#[test]
fn quit_prompt_freezes_live_world_and_cancel_resumes_without_catchup() {
    for racing in [false, true] {
        let fixture = Fixture::new();
        let mut world = render_input_world(&fixture, racing, false, false);
        world.resource_mut::<crate::race_ui::Flow>().phase = crate::race_ui::Phase::Racing;
        let checkpoint = world
            .non_send_mut::<crate::simulation::Simulation>()
            .bridge
            .checkpoint()
            .unwrap();
        let race = json!(world.non_send::<crate::simulation::Simulation>().race);
        let window = world
            .query_filtered::<Entity, With<Window>>()
            .single(&world)
            .unwrap();
        world.write_message(WindowCloseRequested { window });
        crate::render::check_drive_after(&mut world, Duration::from_secs(3));
        assert!(!crate::quit::inactive(&world));
        // This fixture drives systems directly instead of advancing app messages.
        world
            .resource_mut::<Messages<WindowCloseRequested>>()
            .clear();
        assert!(world.resource::<Messages<AppExit>>().is_empty());
        for _ in 0..3 {
            crate::render::check_drive_after(&mut world, Duration::from_secs(3));
            assert_eq!(
                world
                    .non_send_mut::<crate::simulation::Simulation>()
                    .bridge
                    .checkpoint()
                    .unwrap(),
                checkpoint
            );
            assert_eq!(
                json!(world.non_send::<crate::simulation::Simulation>().race),
                race
            );
        }
        world.resource_mut::<crate::quit::Prompt>().cancel();
        crate::render::check_drive_after(&mut world, Duration::ZERO);
        world.resource_mut::<crate::quit::Prompt>().begin_frame();
        crate::render::check_drive_after(&mut world, Duration::ZERO);
        assert_eq!(
            world
                .non_send::<crate::simulation::Simulation>()
                .bridge
                .tick,
            0
        );
        crate::render::check_drive_after(&mut world, Duration::from_millis(10));
        assert_eq!(
            world
                .non_send::<crate::simulation::Simulation>()
                .bridge
                .tick,
            1
        );
        assert!(world.resource::<Messages<AppExit>>().is_empty());
        crate::render::stop(&mut world).unwrap();
    }
}

#[test]
fn startup_and_restart_publish_complete_checkpoint_and_race_metadata() {
    let fixture = Fixture::new();
    for laps in [None, Some(3)] {
        let output = fixture.0.join(format!("logs-{laps:?}"));
        let options = json!({"car":fixture.0.join("test.car"),"car_index":0,
            "track":fixture.0.join("test.trk"),"palette":fixture.0.join("test.pal"),
            "no_scenery":true,"seed":7,"laps":laps});
        let (bridge, ready) = crate::bridge::Bridge::start(&fixture.0, options).unwrap();
        let mut sim = crate::simulation::Simulation::new(
            bridge,
            ready,
            &output,
            json!({"points":reverserally_game::settings::Points::default(),"mode":"interactive","recording":"legacy", "lap_database_path":fixture.0.join("rr.sqlite")}),
            Some(10),
            laps,
        )
        .unwrap();
        let assert_startup = |path: &std::path::Path, generation: u64| {
            let manifest: serde_json::Value =
                serde_json::from_slice(&fs::read(path.join("manifest.json")).unwrap()).unwrap();
            let checkpoint = reverserally_game::session::Checkpoint::read(
                &path.join(crate::simulation::INITIAL_CHECKPOINT),
            )
            .unwrap();
            assert_eq!(manifest["status"], "running");
            assert_eq!(manifest["generation"], generation);
            assert_eq!(
                manifest["initial_checkpoint_sha256"],
                checkpoint.sha256().unwrap()
            );
            assert_eq!(
                manifest["physics"]["participant_ids"]
                    .as_array()
                    .unwrap()
                    .len(),
                1
            );
            assert_eq!(manifest["race"].is_object(), laps.is_some());
            assert_eq!(path.join("race-events.jsonl").exists(), laps.is_some());
            assert_eq!(
                fs::read_to_string(path.join("states.csv"))
                    .unwrap()
                    .lines()
                    .count(),
                2
            );
            assert!(manifest.get("render_timing").is_none());
        };
        assert_startup(&output, 0);
        assert!(sim.lap_database_error.is_none());
        sim.advance(3, [[0; 4]; crate::bridge::MAX_PLAYERS])
            .unwrap();
        sim.log.manifest["render_timing"] = json!({"frames":10});
        sim.finish("completed", None).unwrap();
        crate::replay::verify(&output, false).unwrap();
        sim.reset().unwrap();
        assert!(sim.lap_database_error.is_none());
        let restart = output.join("restart-0001");
        assert_startup(&restart, 1);
        let previous: serde_json::Value =
            serde_json::from_slice(&fs::read(output.join("manifest.json")).unwrap()).unwrap();
        assert_eq!(previous["render_timing"]["frames"], 10);
        sim.advance(3, [[0; 4]; crate::bridge::MAX_PLAYERS])
            .unwrap();
        sim.finish("completed", None).unwrap();
        crate::replay::verify(&restart, false).unwrap();
        let db = rusqlite::Connection::open(fixture.0.join("rr.sqlite")).unwrap();
        let sessions: u32 = db
            .query_row("SELECT COUNT(*) FROM sessions", [], |r| r.get(0))
            .unwrap();
        assert_eq!(sessions, if laps.is_some() { 4 } else { 2 });
        let imported = fixture.0.join(format!("import-{laps:?}.rrr"));
        crate::replay::import(&restart, &imported, false).unwrap();
        let viewer =
            crate::simulation::Simulation::open_replay(&imported, &fixture.0.join("viewer.rrr"))
                .unwrap();
        assert!(viewer.log.settings.lap_database_path.is_none());
        assert_eq!(
            db.query_row("SELECT COUNT(*) FROM sessions", [], |r| r.get::<_, u32>(0))
                .unwrap(),
            sessions
        );
        drop(viewer);
        drop(db);
    }
}

#[test]
fn saved_shadow_options_switch_live_and_reuse_patches_without_advancing_world_or_replay() {
    use crate::{graphics::ShadowMode, options::Editor, simulation::Simulation};
    use bevy::{ecs::system::RunSystemOnce, light::DirectionalLightShadowMap};

    for context in ["racing", "replay"] {
        let fixture = Fixture::new();
        let settings_path = fixture.0.join("settings/settings.json");
        let mut config = reverserally_game::settings::load(&settings_path, true).unwrap();
        config.game.lighting = reverserally_game::lighting::Lighting {
            start_time: reverserally_game::lighting::StartTime::EVENING,
            cycle_minutes: 1,
        }
        .into();
        config.game.use_track_time = false;
        reverserally_game::settings::save(&settings_path, &config).unwrap();
        let mut world = control_input_world(&fixture, true, false, false, false, 0.);
        world
            .non_send_mut::<Simulation>()
            .advance(20, [[0; 4]; crate::bridge::MAX_PLAYERS])
            .unwrap();
        let checkpoint = world
            .non_send_mut::<Simulation>()
            .bridge
            .checkpoint()
            .unwrap();
        if context == "replay" {
            world.resource_scope(|world, mut flow: Mut<crate::race_ui::Flow>| {
                open_race_viewer(&mut flow, &mut world.non_send_mut::<Simulation>());
            });
        }
        world.resource_mut::<crate::race_ui::Flow>().phase = if context == "racing" {
            crate::race_ui::Phase::Racing
        } else {
            crate::race_ui::Phase::Paused
        };
        crate::render::check_drive_after(&mut world, Duration::ZERO);
        world.run_system_once(crate::render::display_cars).unwrap();
        crate::render::check_lighting(&mut world);
        let recorded = world
            .non_send::<Simulation>()
            .playback
            .as_ref()
            .map(|p| p.reader.image.clone());
        let race = json!(world.non_send::<Simulation>().race);
        let geometry: Vec<_> = world
            .query::<(Entity, &Mesh3d)>()
            .iter(&world)
            .map(|(e, mesh)| (e, mesh.0.clone()))
            .collect();
        let ground = world
            .query::<&MeshMaterial3d<crate::ground_material::GroundMaterial>>()
            .single(&world)
            .unwrap()
            .0
            .clone();
        let original = world
            .resource::<Assets<crate::ground_material::GroundMaterial>>()
            .get(&ground)
            .unwrap()
            .clone();
        let lighting = *world.query::<&DirectionalLight>().single(&world).unwrap();
        let antialiasing = world.resource::<crate::graphics::Settings>().antialiasing;
        let mut args = Args::try_parse_from(["game"]).unwrap();
        args.settings_file = Some(fixture.0.join("settings/settings.json"));
        reverserally_game::settings::load(args.settings_file.as_ref().unwrap(), true).unwrap();
        world.insert_resource(Editor::new(&args).unwrap());
        world.resource_mut::<Editor>().show();

        // A draft, discarded draft and failed save must not alter the renderer.
        world
            .resource_mut::<Editor>()
            .set_value("/graphics/shadow_mode", json!("simple"))
            .unwrap();
        crate::options::check_sync(&mut world);
        assert_eq!(
            world.resource::<crate::graphics::Settings>().shadow_mode,
            ShadowMode::Full
        );
        assert!(!world.contains_resource::<crate::simple_shadows::CarShadows>());
        world.resource_mut::<Editor>().show();
        world
            .resource_mut::<Editor>()
            .set_value("/graphics/shadow_mode", json!("off"))
            .unwrap();
        let path = args.settings_file.as_ref().unwrap();
        let permissions = fs::metadata(path).unwrap().permissions();
        let mut readonly = permissions.clone();
        readonly.set_readonly(true);
        fs::set_permissions(path, readonly).unwrap();
        assert!(world.resource_mut::<Editor>().save_pending().is_err());
        fs::set_permissions(path, permissions).unwrap();
        crate::options::check_sync(&mut world);
        assert!(
            world
                .query::<&DirectionalLight>()
                .single(&world)
                .unwrap()
                .shadow_maps_enabled
        );
        world.resource_mut::<Editor>().show();

        let mut cached = None;
        let mut patch = None;
        for (mode, cars, resolution) in [
            (ShadowMode::Simple, ShadowMode::Simple, 512),
            (ShadowMode::Off, ShadowMode::Off, 1024),
            (ShadowMode::Full, ShadowMode::Simple, 4096),
            (ShadowMode::Simple, ShadowMode::Simple, 512),
        ] {
            let maps = mode == ShadowMode::Full || cars == ShadowMode::Full;
            {
                let mut editor = world.resource_mut::<Editor>();
                editor
                    .set_value("/graphics/shadow_mode", json!(mode))
                    .unwrap();
                editor
                    .set_value("/graphics/car_shadow_mode", json!(cars))
                    .unwrap();
                editor
                    .set_value("/graphics/shadow_map_size", json!(resolution))
                    .unwrap();
                editor
                    .set_value("/graphics/antialiasing", json!("msaa4"))
                    .unwrap();
                editor.save_pending().unwrap();
            }
            crate::options::check_sync(&mut world);
            let effective_size = if maps { resolution as usize } else { 1 };
            assert_eq!(
                world.resource::<crate::graphics::Settings>().shadow_mode,
                mode
            );
            assert_eq!(
                world
                    .resource::<crate::graphics::Settings>()
                    .car_shadow_mode,
                cars
            );
            // Scenery casts into the map only with Full scenery shadows.
            let casters: Vec<bool> = world
                .query_filtered::<Has<bevy::light::NotShadowCaster>, With<crate::track::SceneryCaster>>()
                .iter(&world)
                .collect();
            assert!(!casters.is_empty());
            assert!(
                casters
                    .iter()
                    .all(|&excluded| excluded == (mode != ShadowMode::Full))
            );
            assert_eq!(
                world.resource::<DirectionalLightShadowMap>().size,
                effective_size
            );
            assert_eq!(
                world.resource::<crate::graphics::Settings>().antialiasing,
                antialiasing
            );
            let sun = world.query::<&DirectionalLight>().single(&world).unwrap();
            assert_eq!(sun.shadow_maps_enabled, maps);
            assert_eq!(sun.illuminance, lighting.illuminance);
            assert_eq!(sun.color, lighting.color);
            assert_eq!(sun.shadow_depth_bias, lighting.shadow_depth_bias);
            assert_eq!(sun.shadow_normal_bias, lighting.shadow_normal_bias);
            let material = world
                .resource::<Assets<crate::ground_material::GroundMaterial>>()
                .get(&ground)
                .unwrap();
            assert_eq!(
                material.extension.strength.y,
                f32::from(mode == ShadowMode::Simple)
            );
            assert_eq!(
                material.base.base_color_texture,
                original.base.base_color_texture
            );
            assert_eq!(material.extension.surface, original.extension.surface);
            assert_eq!(material.extension.paint, original.extension.paint);
            assert_eq!(material.extension.skids, original.extension.skids);
            let texture = material.extension.ground_shadows.clone();
            assert_eq!(
                world
                    .resource::<Assets<Image>>()
                    .get(&texture)
                    .unwrap()
                    .width(),
                1024
            );
            assert_eq!(*cached.get_or_insert(texture.clone()), texture);
            let (entity, mesh, visibility) = world.query_filtered::<(Entity, &Mesh3d, &Visibility), With<crate::simple_shadows::Patch>>()
                .single(&world).unwrap();
            assert_eq!(
                *patch.get_or_insert((entity, mesh.0.clone())),
                (entity, mesh.0.clone())
            );
            assert_eq!(
                *visibility != Visibility::Hidden,
                cars == ShadowMode::Simple
            );
            for (entity, mesh) in &geometry {
                assert_eq!(&world.get::<Mesh3d>(*entity).unwrap().0, mesh);
            }
            // Cycle through dusk, night, dawn and noon, then seek backward.
            // Only the displayed source clock changes; the owned world and
            // recorded replay image must remain untouched by presentation.
            let source_tick = world.non_send::<Simulation>().current.source_tick;
            for tick in [0, 3000, source_tick] {
                world.non_send_mut::<Simulation>().current.source_tick = tick;
                crate::render::check_lighting(&mut world);
                world.run_system_once(crate::headlights::update).unwrap();
                world
                    .run_system_once(crate::simple_shadows::update)
                    .unwrap();
                let sample = world.non_send::<Simulation>().lighting.sample(tick, 0.);
                let sun = world.query::<&DirectionalLight>().single(&world).unwrap();
                assert_eq!(sun.shadow_maps_enabled, maps);
                assert_eq!(sun.illuminance, sample.illuminance);
                assert_eq!(
                    sun.color,
                    Color::srgb(sample.color[0], sample.color[1], sample.color[2])
                );
                assert_eq!(
                    world.resource::<GlobalAmbientLight>().brightness,
                    sample.ambient
                );
                assert!(
                    world
                        .query::<&SpotLight>()
                        .iter(&world)
                        .all(|lamp| !lamp.shadow_maps_enabled)
                );
                let material = world
                    .resource::<Assets<crate::ground_material::GroundMaterial>>()
                    .get(&ground)
                    .unwrap();
                assert_eq!(material.extension.ground_shadows, *cached.as_ref().unwrap());
                assert_eq!(
                    world
                        .query_filtered::<(Entity, &Mesh3d), With<crate::simple_shadows::Patch>>()
                        .single(&world)
                        .unwrap()
                        .0,
                    patch.as_ref().unwrap().0
                );
            }
            assert_eq!(json!(world.non_send::<Simulation>().race), race);
            assert_eq!(
                world
                    .non_send::<Simulation>()
                    .playback
                    .as_ref()
                    .map(|p| p.reader.image.clone()),
                recorded
            );
            if context != "replay" {
                assert_eq!(
                    world
                        .non_send_mut::<Simulation>()
                        .bridge
                        .checkpoint()
                        .unwrap(),
                    checkpoint
                );
            }
        }
        // A resolution-only edit keeps Simple active; Full later uses the saved choice.
        world
            .resource_mut::<Editor>()
            .set_value("/graphics/shadow_map_size", json!(2048))
            .unwrap();
        world.resource_mut::<Editor>().save_pending().unwrap();
        crate::options::check_sync(&mut world);
        assert_eq!(
            world.resource::<crate::graphics::Settings>().shadow_mode,
            ShadowMode::Simple
        );
        assert_eq!(world.resource::<DirectionalLightShadowMap>().size, 1);
        world
            .resource_mut::<Editor>()
            .set_value("/graphics/shadow_mode", json!("full"))
            .unwrap();
        world.resource_mut::<Editor>().save_pending().unwrap();
        crate::options::check_sync(&mut world);
        assert_eq!(world.resource::<DirectionalLightShadowMap>().size, 2048);
        world
            .resource_mut::<Editor>()
            .set_value("/graphics/shadow_map_size", json!(512))
            .unwrap();
        world.resource_mut::<Editor>().save_pending().unwrap();
        crate::options::check_sync(&mut world);
        assert_eq!(world.resource::<DirectionalLightShadowMap>().size, 512);
        assert_eq!(
            world.non_send::<Simulation>().log.manifest["graphics_current"]["shadow_mode"],
            "full"
        );
        if context == "replay" {
            world.non_send_mut::<Simulation>().return_to_race().unwrap();
        }
        assert_eq!(
            world
                .non_send_mut::<Simulation>()
                .bridge
                .checkpoint()
                .unwrap(),
            checkpoint
        );
        world.non_send_mut::<Simulation>().reset().unwrap();
        assert_eq!(
            world.resource::<crate::graphics::Settings>().shadow_mode,
            ShadowMode::Full
        );
        crate::render::stop(&mut world).unwrap();
        crate::replay::verify_binary(&fixture.0.join("input-source.rrr"), true).unwrap();
    }
}

#[test]
#[ignore = "opens a native race window and requires a GPU"]
fn native_race_options_resize_preserves_targets_and_resumes() {
    use crate::{
        options::Editor,
        race_ui::{Action, Flow, Phase},
        simulation::Simulation,
    };
    use bevy::{
        input::{
            ButtonState,
            keyboard::{Key, KeyboardInput},
        },
        render::view::screenshot::{Screenshot, save_to_disk},
        window::{ExitCondition, MonitorSelection, PrimaryWindow, VideoModeSelection, WindowMode},
        winit::WinitPlugin,
    };
    use std::{
        sync::{Arc, atomic::AtomicBool},
        time::Instant,
    };
    let fixture = Fixture::new();
    let mut source = render_input_world(&fixture, true, false, false);
    let sim = source.remove_non_send::<Simulation>().unwrap();
    let output = PathBuf::from("output/native-race-resize").join(stamp().to_string());
    fs::create_dir_all(&output).unwrap();
    let mut args =
        Args::try_parse_from(["game", "--no-menu", "--no-scenery", "--sound-volume", "0"]).unwrap();
    args.data_dir = Some(fixture.0.clone());
    args.settings_file = Some(fixture.0.join("settings/settings.json"));
    args.window_size = vec![1920, 1080];
    args.preferences.window.resolution = [1920, 1080];
    args.preferences.window.maximized = false;
    args.preferences.game.rewind = false;
    reverserally_game::settings::save(args.settings_file.as_ref().unwrap(), &args.preferences)
        .unwrap();
    let mut app = App::new();
    app.add_plugins(
        reverserally_game::graphics_plugins::GraphicsPlugins
            .build()
            .set(WinitPlugin {
                run_on_any_thread: true,
            })
            .set(WindowPlugin {
                primary_window: Some(crate::window_state::initial_window(
                    &args,
                    "ReverseRally race resize check",
                    bevy::window::PresentMode::AutoNoVsync,
                )),
                exit_condition: ExitCondition::DontExit,
                close_when_requested: false,
                ..default()
            }),
    );
    app.add_plugins(crate::ground_material::GroundPlugin);
    crate::render::configure(&mut app, &crate::PRESENTATION);
    app.insert_non_send(sim)
        .insert_resource(Editor::new(&args).unwrap());
    app.add_systems(Startup, move |world: &mut World| {
        let sim = world.remove_non_send::<Simulation>().unwrap();
        crate::render::start(world, sim, &args).unwrap();
        world.resource_mut::<Flow>().phase = Phase::Racing;
    });
    let completed = Arc::new(AtomicBool::new(false));
    let result = completed.clone();
    let started = Instant::now();
    let captures = output.clone();
    let mut stage = 0;
    let mut frames = 0;
    let mut checkpoint = None;
    let mut race = None;
    let mut paused_tick = 0;
    let mut screenshot = None;
    let sizes = [[1280, 800], [640, 480], [1600, 900]];
    let modes = [
        WindowMode::BorderlessFullscreen(MonitorSelection::Current),
        WindowMode::Fullscreen(MonitorSelection::Current, VideoModeSelection::Current),
        WindowMode::Windowed,
    ];
    let paused_stages = sizes.len() + modes.len();
    app.add_systems(
        Update,
        (move |world: &mut World| {
            assert!(
                started.elapsed().as_secs() < 60,
                "native race resize timed out in stage {stage}"
            );
            frames += 1;
            // Keep this scripted scenario independent of desktop focus changes.
            let mut windows = world.query_filtered::<&mut Window, With<PrimaryWindow>>();
            windows.single_mut(world).unwrap().focused = true;
            if frames < 30 {
                return;
            }
            if stage == 0 {
                assert!(world.non_send::<Simulation>().bridge.tick > 0);
                assert!(world.resource_mut::<Flow>().pause());
                let sim = world.non_send_mut::<Simulation>();
                paused_tick = sim.bridge.tick;
                checkpoint = Some(sim.bridge.checkpoint().unwrap());
                race = Some(json!(sim.race));
                let mut editor = world.resource_mut::<Editor>();
                editor.show();
                editor
                    .set_value("/window/resolution", json!(sizes[0]))
                    .unwrap();
                editor.save();
                let mut windows = world.query_filtered::<Entity, With<PrimaryWindow>>();
                let window = windows.single(world).unwrap();
                world.write_message(KeyboardInput {
                    key_code: KeyCode::Tab,
                    logical_key: Key::Tab,
                    state: ButtonState::Pressed,
                    repeat: false,
                    text: None,
                    window,
                });
                stage = 1;
                frames = 0;
                return;
            }
            if stage <= paused_stages {
                let size = sizes[(stage - 1).min(sizes.len() - 1)];
                if world.resource::<Editor>().saved.window.resolution != size {
                    return;
                }
                let mut windows = world.query_filtered::<&Window, With<PrimaryWindow>>();
                let window = windows.single(world).unwrap();
                if stage > sizes.len() && window.mode != modes[stage - sizes.len() - 1] {
                    return;
                }
                if stage <= sizes.len() || window.mode == WindowMode::Windowed {
                    assert_eq!(
                        [
                            window.width().round() as u32,
                            window.height().round() as u32
                        ],
                        size
                    );
                }
                let physical = window.physical_size();
                let mut cameras = world.query::<&Camera>();
                assert!(
                    cameras.iter(world).count() >= 2,
                    "race and overlay cameras must both render"
                );
                for camera in cameras.iter(world) {
                    assert_eq!(camera.physical_target_size(), Some(physical));
                }
                assert_eq!(
                    world
                        .non_send_mut::<Simulation>()
                        .bridge
                        .checkpoint()
                        .unwrap(),
                    *checkpoint.as_ref().unwrap()
                );
                assert_eq!(
                    json!(world.non_send::<Simulation>().race),
                    *race.as_ref().unwrap()
                );
            } else if world.resource::<Flow>().phase != Phase::Racing
                || world.non_send::<Simulation>().bridge.tick <= paused_tick
            {
                return;
            }
            if screenshot.is_none() {
                let path = captures.join(format!("stage-{stage}.png"));
                world
                    .spawn(Screenshot::primary_window())
                    .observe(save_to_disk(path.clone()));
                screenshot = Some(path);
                return;
            }
            if !screenshot.as_ref().unwrap().exists() {
                return;
            }
            screenshot = None;
            if stage < sizes.len() {
                let mut editor = world.resource_mut::<Editor>();
                editor
                    .set_value("/window/resolution", json!(sizes[stage]))
                    .unwrap();
                editor.save();
            } else if stage < sizes.len() + 2 {
                let mode = if stage == sizes.len() {
                    "windowed_fullscreen"
                } else {
                    "fullscreen"
                };
                let mut editor = world.resource_mut::<Editor>();
                editor.set_value("/window/mode", json!(mode)).unwrap();
                editor.save();
            } else if stage == sizes.len() + 2 {
                // The global chord must leave exclusive fullscreen without
                // saving Options, closing it, or resuming the paused race.
                let mut windows = world.query_filtered::<Entity, With<PrimaryWindow>>();
                let window = windows.single(world).unwrap();
                for (key_code, logical_key) in
                    [(KeyCode::AltLeft, Key::Alt), (KeyCode::Enter, Key::Enter)]
                {
                    world.write_message(KeyboardInput {
                        key_code,
                        logical_key,
                        state: ButtonState::Pressed,
                        repeat: false,
                        text: None,
                        window,
                    });
                }
            } else if stage == paused_stages {
                assert!(world.resource::<Editor>().open);
                assert_eq!(world.resource::<Flow>().phase, Phase::Paused);
                world.resource_mut::<ButtonInput<KeyCode>>().reset_all();
                world.resource_mut::<ButtonInput<Key>>().reset_all();
                world.resource_mut::<Editor>().open = false;
                world.resource_mut::<Flow>().action = Some(Action::Resume);
            } else {
                world
                    .non_send_mut::<Simulation>()
                    .finish("completed", None)
                    .unwrap();
                result.store(true, Ordering::SeqCst);
                world.write_message(AppExit::Success);
            }
            stage += 1;
            frames = 0;
        })
        .after(crate::options::Input)
        .before(crate::race_ui::buttons),
    );
    assert!(matches!(app.run(), AppExit::Success));
    assert!(
        completed.load(Ordering::SeqCst),
        "race must survive all resizes and resume"
    );
    crate::replay::verify_binary(&fixture.0.join("input-source.rrr"), true).unwrap();
    eprintln!("Native race resize screenshots: {}", output.display());
}

#[test]
fn native_races_return_and_restart_in_the_same_window() {
    use bevy::ecs::system::RunSystemOnce;
    let fixture = Fixture::new();
    for name in ["engine", "skid", "damage", "ding", "yeah"] {
        let spec = hound::WavSpec {
            channels: 1,
            sample_rate: 22050,
            bits_per_sample: 16,
            sample_format: hound::SampleFormat::Int,
        };
        let mut wav =
            hound::WavWriter::create(fixture.0.join(format!("{name}.wav")), spec).unwrap();
        for _ in 0..2205 {
            wav.write_sample(12_i16).unwrap();
        }
        wav.finalize().unwrap();
    }
    copy_pack_loops(&fixture.0);
    let mut world = World::new();
    world.insert_resource(Menu {
        screen: setup::Screen::Race,
        roster: vec![0],
        selected_tracks: vec![0],
        ..default()
    });
    world.init_resource::<Assets<Mesh>>();
    world.init_resource::<Assets<StandardMaterial>>();
    world.init_resource::<Assets<Image>>();
    world.init_resource::<Assets<crate::ground_material::GroundMaterial>>();
    world.init_resource::<Assets<crate::cloud_material::CloudMaterial>>();
    world.init_resource::<Assets<crate::cloud_material::sprites::SpriteMaterial>>();
    world.init_resource::<Assets<bevy::render::storage::ShaderBuffer>>();
    world.init_resource::<crate::particle_render::CloudTextures>();
    let shared_textures = world
        .resource::<crate::particle_render::CloudTextures>()
        .0
        .clone();
    world.init_resource::<ButtonInput<Key>>();
    world.init_resource::<ButtonInput<KeyCode>>();
    world.init_resource::<Messages<bevy::input::keyboard::KeyboardInput>>();
    world.init_resource::<UiScale>();
    world.init_resource::<Messages<WindowCloseRequested>>();
    world.init_resource::<Messages<AppExit>>();
    let mut editor_args = Args::try_parse_from(["game"]).unwrap();
    editor_args.settings_file = Some(fixture.0.join("settings/settings.json"));
    reverserally_game::settings::load(editor_args.settings_file.as_ref().unwrap(), true).unwrap();
    world.insert_resource(crate::options::Editor::new(&editor_args).unwrap());
    let window = world
        .spawn(Window {
            title: "ReverseRally".into(),
            resolution: (1111, 777).into(),
            focused: true,
            ..default()
        })
        .id();
    world.spawn((Camera2d, IsDefaultUiCamera, MenuCamera));
    world.spawn(Page);
    for race in 0..2 {
        let output = fixture.0.join(format!("run-{race}"));
        let mut args = Args::try_parse_from([
            "game",
            "--no-menu",
            "--no-scenery",
            "--seed",
            "7",
            "--laps",
            "3",
        ])
        .unwrap();
        args.car = Some(fixture.0.join("test.car"));
        args.car_index = Some(0);
        args.track = Some(fixture.0.join("test.trk"));
        args.palette = Some(fixture.0.join("test.pal"));
        args.data_dir = Some(fixture.0.clone());
        args.sounds_dir = fixture.0.clone();
        args.out = Some(output.clone());
        args.settings_file = editor_args.settings_file.clone();
        if race == 0 {
            args.laps = None;
        }
        world.resource_mut::<Menu>().pending = Some(args);
        world.resource_mut::<ButtonInput<Key>>().press(Key::Enter);
        test_transition(&mut world);
        assert!(
            crate::render::active(&world),
            "{}",
            world.resource::<Menu>().status
        );
        assert_eq!(world.query::<&Window>().iter(&world).count(), 1);
        let retained_window = world.get::<Window>(window).unwrap();
        assert_eq!(retained_window.title, "ReverseRally");
        assert!(retained_window.visible);
        assert_eq!(retained_window.width(), 1111.);
        assert_eq!(retained_window.height(), 777.);
        assert_eq!(
            world
                .query_filtered::<Entity, With<MenuCamera>>()
                .iter(&world)
                .count(),
            0
        );
        assert!(!world.resource::<ButtonInput<Key>>().pressed(Key::Enter));
        assert_eq!(
            world
                .query_filtered::<Entity, With<crate::audio::Voice>>()
                .iter(&world)
                .count(),
            6 // Engine, skid, soft/heavy rain, thunder and pass-by loops.
        );
        let checkpoint = world
            .non_send_mut::<crate::simulation::Simulation>()
            .bridge
            .checkpoint()
            .unwrap();
        world.run_system_once(crate::audio::update).unwrap();
        assert_eq!(
            world
                .non_send_mut::<crate::simulation::Simulation>()
                .bridge
                .checkpoint()
                .unwrap(),
            checkpoint
        );
        assert!(
            world
                .query_filtered::<&PlaybackSettings, With<crate::audio::Voice>>()
                .iter(&world)
                .all(|s| !s.paused)
        );
        if race == 1 {
            world
                .resource_mut::<crate::race_ui::Flow>()
                .update(0., true, true);
            world.run_system_once(crate::audio::update).unwrap();
            assert_eq!(
                world
                    .query_filtered::<Entity, With<crate::audio::Voice>>()
                    .iter(&world)
                    .count(),
                7 // The six loops plus the countdown cue.
            );
            // No audio device/plugin in this test: pending cues must still stay bounded.
            for _ in 0..30 {
                world.resource_mut::<crate::race_ui::Flow>().reset();
                world.run_system_once(crate::audio::update).unwrap();
                world
                    .resource_mut::<crate::race_ui::Flow>()
                    .update(0., true, true);
                world.run_system_once(crate::audio::update).unwrap();
            }
            assert!(
                world
                    .query_filtered::<Entity, With<crate::audio::Voice>>()
                    .iter(&world)
                    .count()
                    <= 22 // Six loops and at most sixteen pending effects.
            );
            world.resource_mut::<crate::race_ui::Flow>().pause();
            world.resource_mut::<crate::race_ui::Flow>().action =
                Some(crate::race_ui::Action::Options);
            crate::render::check_drive(&mut world);
            assert!(world.resource::<crate::options::Editor>().open);
            let captured = world
                .non_send_mut::<crate::simulation::Simulation>()
                .bridge
                .checkpoint()
                .unwrap();
            world
                .resource_mut::<crate::options::Editor>()
                .set_value("/game/gr2_ai_planning", json!("economy"))
                .unwrap();
            world
                .resource_mut::<crate::options::Editor>()
                .save_pending()
                .unwrap();
            world.resource_mut::<ButtonInput<Key>>().press(Key::Enter);
            crate::render::check_drive(&mut world);
            assert_eq!(
                world.resource::<crate::race_ui::Flow>().phase,
                crate::race_ui::Phase::Paused
            );
            assert_eq!(
                world
                    .non_send_mut::<crate::simulation::Simulation>()
                    .bridge
                    .checkpoint()
                    .unwrap(),
                captured
            );
            world.resource_mut::<crate::options::Editor>().open = false;
        }
        world.get_mut::<Window>(window).unwrap().focused = false;
        world.run_system_once(crate::audio::update).unwrap();
        assert_eq!(
            world
                .query_filtered::<Entity, With<crate::audio::Voice>>()
                .iter(&world)
                .count(),
            6
        );
        assert!(
            world
                .query_filtered::<&PlaybackSettings, With<crate::audio::Voice>>()
                .iter(&world)
                .all(|s| s.paused)
        );
        world.get_mut::<Window>(window).unwrap().focused = true;
        {
            let mut sim = world.non_send_mut::<crate::simulation::Simulation>();
            assert_eq!(sim.bridge.tick, 0);
            sim.advance(3, [[0; 4]; crate::bridge::MAX_PLAYERS])
                .unwrap();
        }
        if race == 1 {
            let checkpoint = world
                .non_send_mut::<crate::simulation::Simulation>()
                .bridge
                .checkpoint()
                .unwrap();
            world.resource_mut::<crate::race_ui::Flow>().action =
                Some(crate::race_ui::Action::OpenReplay);
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
            while world
                .non_send::<crate::simulation::Simulation>()
                .playback
                .is_none()
            {
                assert!(std::time::Instant::now() < deadline);
                crate::render::check_drive(&mut world);
            }
            for (key, direction) in [(Key::ArrowLeft, -1.), (Key::ArrowRight, 1.)] {
                world.resource_mut::<ButtonInput<Key>>().press(key);
                crate::render::check_drive(&mut world);
                assert_eq!(
                    world
                        .non_send::<crate::simulation::Simulation>()
                        .playback
                        .as_ref()
                        .unwrap()
                        .speed,
                    direction
                );
                // Keep this three-tick fixture paused so boundary pauses cannot
                // obscure whether speed keys preserve direction and pause state.
                world
                    .non_send_mut::<crate::simulation::Simulation>()
                    .playback
                    .as_mut()
                    .unwrap()
                    .paused = true;
                for (key, magnitude) in [
                    (Key::ArrowUp, 1.25),
                    (Key::ArrowUp, 1.5),
                    (Key::ArrowDown, 1.25),
                    (Key::ArrowDown, 1.),
                    (Key::ArrowDown, 0.75),
                    (Key::ArrowDown, 0.5),
                    (Key::ArrowDown, 0.25),
                    (Key::ArrowDown, 0.25),
                    (Key::ArrowUp, 0.5),
                ] {
                    let paused = world
                        .non_send::<crate::simulation::Simulation>()
                        .playback
                        .as_ref()
                        .unwrap()
                        .paused;
                    world.resource_mut::<ButtonInput<Key>>().press(key);
                    crate::render::check_drive(&mut world);
                    let p = world
                        .non_send::<crate::simulation::Simulation>()
                        .playback
                        .as_ref()
                        .unwrap();
                    assert_eq!(p.speed, direction * magnitude);
                    assert_eq!(p.paused, paused);
                }
            }
            world
                .resource_mut::<ButtonInput<Key>>()
                .press(Key::Character(",".into()));
            crate::render::check_drive(&mut world);
            // Single-step seeks run on a worker; finish the backward step before
            // reading its tick or asking for the forward step.
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
            while world
                .non_send::<crate::simulation::Simulation>()
                .replay_seeking()
            {
                world
                    .non_send_mut::<crate::simulation::Simulation>()
                    .poll_replay_seek()
                    .unwrap();
                assert!(std::time::Instant::now() < deadline);
                std::thread::sleep(std::time::Duration::from_millis(1));
            }
            let tick = world
                .non_send::<crate::simulation::Simulation>()
                .bridge
                .tick;
            assert!(
                world
                    .non_send::<crate::simulation::Simulation>()
                    .playback
                    .as_ref()
                    .unwrap()
                    .paused
            );
            world
                .resource_mut::<ButtonInput<Key>>()
                .press(Key::Character(".".into()));
            crate::render::check_drive(&mut world);
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
            while world
                .non_send::<crate::simulation::Simulation>()
                .replay_seeking()
            {
                world
                    .non_send_mut::<crate::simulation::Simulation>()
                    .poll_replay_seek()
                    .unwrap();
                assert!(std::time::Instant::now() < deadline);
                std::thread::sleep(std::time::Duration::from_millis(1));
            }
            assert_eq!(
                world
                    .non_send::<crate::simulation::Simulation>()
                    .bridge
                    .tick,
                (tick + 1).min(3)
            );
            assert!(
                world
                    .non_send::<crate::simulation::Simulation>()
                    .playback
                    .as_ref()
                    .unwrap()
                    .paused
            );
            world
                .non_send_mut::<crate::simulation::Simulation>()
                .seek_replay(0)
                .unwrap();
            world.resource_mut::<crate::replay_ui::Controls>().action =
                Some(crate::replay_ui::Action::Save);
            crate::render::check_drive(&mut world);
            assert!(
                world
                    .resource::<crate::race_ui::Flow>()
                    .save_dialog
                    .is_some()
            );
            world.resource_mut::<ButtonInput<Key>>().press(Key::Enter);
            world
                .run_system_once(crate::race_ui::save_keyboard)
                .unwrap();
            crate::render::check_drive(&mut world);
            while world
                .resource::<crate::race_ui::Flow>()
                .save_dialog
                .as_ref()
                .unwrap()
                .status
                == "Saving replay…"
            {
                assert!(std::time::Instant::now() < deadline);
                crate::render::check_drive(&mut world);
            }
            assert!(
                world
                    .resource::<crate::race_ui::Flow>()
                    .save_dialog
                    .as_ref()
                    .unwrap()
                    .status
                    .starts_with("Saved:")
            );
            world.resource_mut::<ButtonInput<Key>>().press(Key::Escape);
            world
                .run_system_once(crate::race_ui::save_keyboard)
                .unwrap();
            crate::render::check_drive(&mut world);
            assert!(
                world
                    .non_send::<crate::simulation::Simulation>()
                    .playback
                    .is_some()
            );
            world.resource_mut::<crate::replay_ui::Controls>().action =
                Some(crate::replay_ui::Action::Play);
            // Check audio immediately: three recorded ticks can end during wall-time load.
            crate::render::check_drive_after(&mut world, Duration::ZERO);
            world.run_system_once(crate::audio::update).unwrap();
            assert!(
                world
                    .query_filtered::<&PlaybackSettings, With<crate::audio::Voice>>()
                    .iter(&world)
                    .any(|s| !s.paused)
            );
            world.resource_mut::<ButtonInput<Key>>().press(Key::Escape);
            crate::render::check_drive(&mut world);
            assert!(
                world
                    .non_send::<crate::simulation::Simulation>()
                    .playback
                    .is_none()
            );
            assert_eq!(
                world.resource::<crate::race_ui::Flow>().phase,
                crate::race_ui::Phase::Paused
            );
            assert_eq!(
                world
                    .non_send_mut::<crate::simulation::Simulation>()
                    .bridge
                    .checkpoint()
                    .unwrap(),
                checkpoint
            );
            // Closing the window/menu while viewing must still finalize the live race.
            world.resource_mut::<crate::race_ui::Flow>().action =
                Some(crate::race_ui::Action::OpenReplay);
            while world
                .non_send::<crate::simulation::Simulation>()
                .playback
                .is_none()
            {
                assert!(std::time::Instant::now() < deadline);
                crate::render::check_drive(&mut world);
            }
        }
        world.spawn(crate::race_ui::Overlay);
        world.insert_resource(ReturnToMenu);
        test_transition(&mut world);
        assert!(!crate::render::active(&world));
        assert_eq!(
            world
                .query_filtered::<Entity, With<crate::audio::Voice>>()
                .iter(&world)
                .count(),
            0
        );
        assert_eq!(
            world.resource::<crate::particle_render::CloudTextures>().0,
            shared_textures
        );
        assert!(
            shared_textures
                .iter()
                .all(|handle| world.resource::<Assets<Image>>().get(handle).is_some())
        );
        assert_eq!(world.query::<&Window>().iter(&world).count(), 1);
        assert_eq!(world.get::<Window>(window).unwrap().title, "ReverseRally");
        assert_eq!(
            world
                .query_filtered::<Entity, With<Camera3d>>()
                .iter(&world)
                .count(),
            0
        );
        assert_eq!(
            world
                .query_filtered::<Entity, With<crate::race_ui::Overlay>>()
                .iter(&world)
                .count(),
            0
        );
        assert_eq!(
            world
                .query_filtered::<Entity, With<MenuCamera>>()
                .iter(&world)
                .count(),
            1
        );
        assert_eq!(world.resource::<Menu>().roster, vec![0]);
        assert_eq!(world.resource::<Menu>().selected_tracks, vec![0]);
        assert!(world.resource::<Menu>().dirty);
        let manifest: serde_json::Value =
            serde_json::from_slice(&fs::read(output.join("manifest.json")).unwrap()).unwrap();
        assert_eq!(manifest["status"], "completed");
        crate::replay::verify(&output, false).unwrap();
    }
    let mut args = Args::try_parse_from(["game", "--no-menu"]).unwrap();
    args.data_dir = Some(fixture.0.clone());
    args.car = Some(fixture.0.join("missing.car"));
    args.track = Some(fixture.0.join("test.trk"));
    world.resource_mut::<Menu>().pending = Some(args);
    test_transition(&mut world);
    assert!(!crate::render::active(&world));
    assert!(world.get::<Window>(window).unwrap().visible);
    assert!(
        world
            .resource::<Menu>()
            .status
            .starts_with("Cannot start driving:")
    );
    assert_eq!(world.resource::<Menu>().roster, vec![0]);
}

fn captured_schedule(
    physics: &reverserally_game::session::Metadata,
) -> reverserally_game::weather::Schedule {
    reverserally_game::weather::Schedule::new(
        physics.weather_seed,
        physics.weather_cycle_ticks,
        physics.weather_race_cycles,
    )
}
