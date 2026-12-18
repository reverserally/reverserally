use reverserally_game::{
    physics::{
        persistence,
        records::{Definition, ObjectRecord},
    },
    session::{self, Session},
};
use serde_json::{Value, json};
#[path = "native_session/blue_flags.rs"]
mod blue_flags;
#[path = "native_session/default_cars.rs"]
mod default_cars;
#[path = "native_session/hd_cars.rs"]
mod hd_cars;
#[path = "support/hd_pack.rs"]
mod hd_pack;
#[path = "native_session/multiplayer.rs"]
mod multiplayer;
#[path = "native_session/rolling_start.rs"]
mod rolling_start;
#[path = "native_session/scenery_penalty.rs"]
mod scenery_penalty;
#[path = "native_session/speed_governors.rs"]
mod speed_governors;
#[path = "native_session/takeover.rs"]
mod takeover;

#[test]
fn slipstream_is_captured_restored_and_disabled_for_time_trials() {
    use reverserally_game::{physics::slipstream::Slipstream, settings};
    let f = Fixture::with_race_gates(true);
    let options = json!({"car":f.0.join("test.car"),"track":f.0.join("test.trk"),"palette":f.0.join("test.pal"),"settings_file":f.0.join("settings.json"),"no_scenery":true});
    let mut config = settings::GameSettings::default();
    for level in [
        Slipstream::Off,
        Slipstream::Low,
        Slipstream::Moderate,
        Slipstream::High,
    ] {
        config.game.slipstream = level;
        settings::save(&f.0.join("settings.json"), &config).unwrap();
        let mut live = Session::new(&options, &f.0).unwrap();
        assert_eq!(live.world.slipstream, level);
        assert_eq!(live.metadata.launch_options.slipstream, level);
        let controls = json!({"Player":[1,0,0,0]});
        request(
            &mut live,
            1,
            "step",
            json!({"controls":vec![controls.clone();100]}),
        )
        .unwrap();
        let checkpoint = live.checkpoint().unwrap();
        assert!(
            Session::from_checkpoint(checkpoint.clone(), &json!({"slipstream":"off"})).is_err()
        );
        config.game.slipstream = Slipstream::Off;
        settings::save(&f.0.join("settings.json"), &config).unwrap();
        let mut restored = Session::from_checkpoint(checkpoint, &json!({})).unwrap();
        reverserally_game::assert_same_fields!(live.world, restored.world);
        for (session, id) in [(&mut live, 2), (&mut restored, 1)] {
            request(
                session,
                id,
                "step",
                json!({"controls":vec![controls.clone();25]}),
            )
            .unwrap();
        }
        reverserally_game::assert_same_fields!(live.world, restored.world);
    }
    for mode in ["hotlap", "qualifying"] {
        let mut enabled = options.clone();
        if mode == "qualifying" {
            enabled["track"] = json!(
                PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("assets/tracks/RR/kaward.trk")
            );
        }
        enabled[mode] = if mode == "qualifying" {
            json!({"distance":"laps", "length":1})
        } else {
            json!(true)
        };
        enabled["slipstream"] = json!("high");
        let mut on = Session::new(&enabled, &f.0).unwrap();
        enabled["slipstream"] = json!("off");
        let mut off = Session::new(&enabled, &f.0).unwrap();
        assert_eq!(on.world.slipstream, Slipstream::Off);
        for session in [&mut on, &mut off] {
            request(
                session,
                1,
                "step",
                json!({"controls":vec![json!({"Player":[1,0,0,0]});200]}),
            )
            .unwrap();
        }
        reverserally_game::assert_same_fields!(on.world, off.world);
    }
}

#[test]
fn automated_launches_keep_output_and_errors_on_the_console_and_leave_rr_log_untouched() {
    use reverserally_game::settings;
    let fixture = Fixture::new();
    let data = fixture.0.join("data folder");
    let path = fixture.0.join("settings.json");
    let log = data.join("rr.log");
    let launch = |track: &str, output: &str| {
        std::process::Command::new(env!("CARGO_BIN_EXE_reverserally-game"))
            .current_dir(&fixture.0)
            .env_remove("REVERSERALLY_EXTERNAL_ASSETS")
            .env("REVERSERALLY_SCENERY_CACHE", "off")
            .arg("--data-dir")
            .arg(&data)
            .args([
                "--settings",
                "settings.json",
                "--mode",
                "headless",
                "--car",
                "test.car",
                "--car-index",
                "0",
                "--track",
                track,
                "--palette",
                "test.pal",
                "--no-scenery",
                "--ticks",
                "1",
                "--out",
                output,
            ])
            .output()
            .unwrap()
    };
    // Only interactive launches write rr.log. Headless runs keep output and
    // fatal errors on the console whatever the saved toggle says.
    for enabled in [false, true] {
        settings::save_fields(&path, &[("/log_to_file", json!(enabled))]).unwrap();
        let completed = launch("test.trk", &format!("completed-{enabled}"));
        assert!(completed.status.success(), "{completed:?}");
        let stderr = String::from_utf8_lossy(&completed.stderr);
        assert!(stderr.contains("Initializing native physics"), "{stderr}");
        let stdout = String::from_utf8_lossy(&completed.stdout);
        assert!(stdout.contains("Completed 1 ticks"), "{stdout}");
        assert!(!log.exists());

        let failed = launch("missing.trk", &format!("failed-{enabled}"));
        assert!(!failed.status.success());
        let stderr = String::from_utf8_lossy(&failed.stderr);
        assert!(
            stderr.contains("ReverseRally: Cannot read missing.trk"),
            "{stderr}"
        );
        assert!(!stderr.contains("Diagnostic log"), "{stderr}");
        assert!(!log.exists());
    }
    assert!(!fixture.0.join("rr.log").exists());

    // A previous interactive log survives automated launches, and an unusable
    // log path cannot stop them.
    fs::create_dir_all(&data).unwrap();
    fs::write(&log, "previous interactive log\n").unwrap();
    let preserved = launch("test.trk", "preserved");
    assert!(preserved.status.success(), "{preserved:?}");
    assert_eq!(
        fs::read_to_string(&log).unwrap(),
        "previous interactive log\n"
    );
    fs::remove_file(&log).unwrap();
    fs::create_dir(&log).unwrap();
    let blocked = launch("test.trk", "blocked");
    assert!(blocked.status.success(), "{blocked:?}");
    assert!(String::from_utf8_lossy(&blocked.stdout).contains("Completed 1 ticks"));

    // Machine-readable helpers must keep stdout, even with logging enabled.
    let helper = std::process::Command::new(env!("CARGO_BIN_EXE_reverserally-game"))
        .current_dir(&fixture.0)
        .arg("--data-dir")
        .arg(&data)
        .args([
            "--list-cars",
            "--car",
            "test.car",
            "--cars-dir",
            ".",
            "--settings",
            "settings.json",
        ])
        .output()
        .unwrap();
    assert!(helper.status.success(), "{helper:?}");
    assert!(serde_json::from_slice::<Value>(&helper.stdout).is_ok());
    assert!(log.is_dir());
}

#[test]
fn lan_diagnostic_harness_keeps_readiness_in_its_captured_console_files() {
    let fixture = Fixture::with_race_gates(true);
    let output = fixture.0.join("pair");
    let result = std::process::Command::new(env!("CARGO_BIN_EXE_native-lan-test"))
        .env_remove("REVERSERALLY_EXTERNAL_ASSETS")
        .arg("--game")
        .arg(env!("CARGO_BIN_EXE_reverserally-game"))
        .arg("--car")
        .arg(fixture.0.join("test.car"))
        .arg("--track")
        .arg(fixture.0.join("test.trk"))
        .arg("--palette")
        .arg(fixture.0.join("test.pal"))
        .arg("--output")
        .arg(&output)
        .args(["--ticks", "60"])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{result:?}\nHost: {}\nClient: {}",
        fs::read_to_string(output.join("host.stderr")).unwrap_or_default(),
        fs::read_to_string(output.join("client.stderr")).unwrap_or_default()
    );
    assert!(
        !reverserally_game::settings::read(&output.join("settings.json"))
            .unwrap()
            .log_to_file
    );
    assert!(
        fs::read_to_string(output.join("host.stderr"))
            .unwrap()
            .contains("Hosting ")
    );
    assert!(!output.join("host/rr.log").exists());
    assert!(!output.join("client/rr.log").exists());
}

#[test]
fn force_object_style_survives_checkpoint_and_changed_preferences() {
    use reverserally_game::{
        settings,
        track_editor::{Document, Layer, Record},
    };
    let f = Fixture::new();
    let path = f.0.join("objects.track");
    let mut doc = Document::create(&Default::default()).unwrap();
    for (i, kind) in [73, 77].into_iter().enumerate() {
        doc.put_record(
            Layer::Objects,
            i,
            &Record {
                kind,
                style: 0,
                values: vec![50. + i as f32 * 30., 70., 0.],
            },
        )
        .unwrap();
    }
    let bytes = doc.encode().unwrap();
    fs::write(&path, &bytes).unwrap();
    fs::write(
        f.0.join("roster.json"),
        serde_json::to_vec(&json!([{"car":"test.car","car_index":0,"controller":"human"}]))
            .unwrap(),
    )
    .unwrap();
    for style in [
        settings::ForceObjectStyle::Gr1,
        settings::ForceObjectStyle::Gr2,
    ] {
        settings::save_fields(
            &f.0.join("settings.json"),
            &[("/game/force_object_style", json!(style))],
        )
        .unwrap();
        let options = json!({"roster":f.0.join("roster.json"),"track":path,"settings_file":f.0.join("settings.json"),"palette":f.0.join("test.pal"),"no_scenery":true});
        let mut live = Session::new(&options, &f.0).unwrap();
        assert_eq!(live.metadata.launch_options.force_object_style, style);
        let controls: Value = live
            .world
            .ids
            .iter()
            .map(|id| (id.clone(), json!([0, 0, 0, 0])))
            .collect();
        request(
            &mut live,
            1,
            "step",
            json!({"controls":vec![controls.clone();20]}),
        )
        .unwrap();
        let checkpoint = live.checkpoint().unwrap();
        assert!(
            Session::from_checkpoint(checkpoint.clone(), &json!({"force_object_style":"off"}))
                .is_err()
        );
        settings::save_fields(
            &f.0.join("settings.json"),
            &[("/game/force_object_style", json!("off"))],
        )
        .unwrap();
        let mut restored = Session::from_checkpoint(checkpoint, &json!({})).unwrap();
        reverserally_game::assert_same_fields!(live.world, restored.world);
        for (s, id) in [(&mut live, 2), (&mut restored, 1)] {
            request(s, id, "step", json!({"controls":vec![controls.clone();20]})).unwrap();
        }
        reverserally_game::assert_same_fields!(live.world, restored.world);
        assert_eq!(fs::read(&path).unwrap(), bytes);
    }
}

#[test]
fn gr2_planning_is_captured_restored_and_part_of_world_identity() {
    use reverserally_game::{physics::gr2_ai::Planning, settings};
    let f = Fixture::new();
    let assets = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("assets");
    fs::write(
        f.0.join("roster.json"),
        serde_json::to_vec(&json!([
            {"car":assets.join("cars/RR/ReverseRally.car"),"car_name":"Marshal","controller":"ai","skill":100},
            {"car":assets.join("cars/RR/ReverseRally.car"),"car_name":"Marshal","controller":"ai","skill":100}
        ]))
        .unwrap(),
    )
    .unwrap();
    for planning in [Planning::Full, Planning::Economy] {
        let mut config = settings::GameSettings::default();
        config.game.gr2_ai_planning = planning;
        settings::save(&f.0.join("settings.json"), &config).unwrap();
        let options = json!({"roster":f.0.join("roster.json"),"track":assets.join("tracks/RR/Aragon.track"),"settings_file":f.0.join("settings.json"),"palette":f.0.join("test.pal"),"no_scenery":true});
        let mut live = Session::new(&options, &f.0).unwrap();
        assert_eq!(live.world.gr2_ai.as_ref().unwrap().planning, planning);
        assert_eq!(live.metadata.launch_options.gr2_ai_planning, planning);
        let controls: Value = live
            .world
            .ids
            .iter()
            .map(|id| (id.clone(), json!([0, 0, 0, 0])))
            .collect();
        request(
            &mut live,
            1,
            "step",
            json!({"controls":vec![controls.clone();100]}),
        )
        .unwrap();
        let checkpoint = live.checkpoint().unwrap();
        assert!(
            Session::from_checkpoint(checkpoint.clone(), &json!({"gr2_ai_planning":"economy"}))
                .is_err()
        );
        config.game.gr2_ai_planning = if planning == Planning::Full {
            Planning::Economy
        } else {
            Planning::Full
        };
        settings::save(&f.0.join("settings.json"), &config).unwrap();
        let mut restored = Session::from_checkpoint(checkpoint, &json!({})).unwrap();
        assert_eq!(restored.world.gr2_ai.as_ref().unwrap().planning, planning);
        reverserally_game::assert_same_fields!(live.world, restored.world);
        let mut foreign = live.world.clone();
        foreign.gr2_ai.as_mut().unwrap().planning = config.game.gr2_ai_planning;
        assert!(persistence::restore_binary(&foreign, live.world.fields()).is_err());
        for (session, id) in [(&mut live, 2), (&mut restored, 1)] {
            request(
                session,
                id,
                "step",
                json!({"controls":vec![controls.clone();25]}),
            )
            .unwrap();
        }
        reverserally_game::assert_same_fields!(live.world, restored.world);
    }
    let benchmark = Session::new(&json!({
        "car":assets.join("cars/RR/ReverseRally.car"), "car_name":"Marshal",
        "track":assets.join("tracks/RR/Aragon.track"), "palette":f.0.join("test.pal"),
        "benchmark_cars":8,"benchmark_skill":100,"benchmark_human":false,
        "benchmark_consumables":settings::GameSettings::default().consumables,
        "benchmark_recovery":false,"benchmark_lighting":reverserally_game::lighting::Lighting::default(),
        "benchmark_gr2_ai_planning":"economy", "no_scenery":true
    }), &f.0).unwrap();
    assert_eq!(
        benchmark.world.gr2_ai.as_ref().unwrap().planning,
        Planning::Economy
    );
}

#[test]
fn gr2_mud_and_ice_endpoints_survive_checkpoint_continuation() {
    use reverserally_game::track_editor::{self, Document, NewTrack};
    let f = Fixture::new();
    for (surface, material) in [(5, 15), (7, 27)] {
        let track = f.0.join(format!("surface-{surface}.track"));
        let document = Document::create(&NewTrack {
            surface,
            ..Default::default()
        })
        .unwrap();
        track_editor::save_as(&document, &track, None).unwrap();
        let options = json!({"car":f.0.join("test.car"),"track":track,
            "palette":f.0.join("test.pal"),"settings_file":f.0.join("settings.json"),"no_scenery":true});
        let mut live = Session::new(&options, &f.0).unwrap();
        assert!(live.world.material.iter().all(|&id| id == material));
        request(&mut live, 1, "init", json!({})).unwrap();
        let controls = json!({"Player":[1,0,0,1]});
        request(
            &mut live,
            2,
            "step",
            json!({"controls":vec![&controls; 20]}),
        )
        .unwrap();
        // Continue from a tick-20 checkpoint and compare the entire world at
        // tick 40, not just vehicle telemetry.
        let mut continued =
            Session::from_checkpoint(live.checkpoint().unwrap(), &json!({})).unwrap();
        for (session, id) in [(&mut live, 3), (&mut continued, 1)] {
            request(session, id, "step", json!({"controls":vec![&controls; 20]})).unwrap();
        }
        reverserally_game::assert_same_fields!(continued.world, live.world);
    }
}

#[test]
fn gr2_human_only_sessions_drive_without_ai_routes_and_restore_complete_worlds() {
    use reverserally_game::assets::track::Track;
    let f = Fixture::new();
    let assets = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("assets");
    let grass = f.0.join("blank.track");
    let blank = reverserally_game::track_editor::Document::create(&Default::default()).unwrap();
    fs::write(&grass, blank.encode().unwrap()).unwrap();
    let track = Track::decode(&fs::read(&grass).unwrap()).unwrap();
    assert!(track.gr2.as_ref().unwrap().racing.is_empty());
    let aragon = assets.join("tracks/RR/Aragon.track");
    // The route-less grass track is the contract. One session on a track with
    // routes shows that human-only racing builds no GR2 planner there either.
    for (humans, path, reverse) in [
        (1, &grass, false),
        (1, &grass, true),
        (2, &grass, false),
        (2, &grass, true),
        (1, &aragon, false),
    ] {
        let roster = vec![
            json!({
                "car":"test.car", "car_index":0, "controller":"human"
            });
            humans
        ];
        fs::write(
            f.0.join("roster.json"),
            serde_json::to_vec(&roster).unwrap(),
        )
        .unwrap();
        let options = json!({
            "roster":f.0.join("roster.json"), "track":path,
            "palette":f.0.join("test.pal"), "no_scenery":true,
            "settings_file":f.0.join("settings.json"), "reverse_track":reverse
        });
        if reverse {
            let error = Session::new(&options, &f.0).err().unwrap();
            assert!(
                error
                    .to_string()
                    .contains("Reverse track requires a finish checkpoint")
            );
            continue;
        }
        let mut live = Session::new(&options, &f.0).unwrap();
        assert_eq!(
            live.metadata.ai_controller,
            reverserally_game::physics::ai_module::AiModule::Gr2
        );
        assert!(live.world.gr2_ai.is_none());
        assert_eq!(live.world.skills, vec![None; humans]);
        let initial = live.world.fields();
        let position = live.world.cars[0].state.vec(0x58);
        let controls: Value = live
            .world
            .ids
            .iter()
            .map(|id| (id.clone(), json!([1, 0, 0, 0])))
            .collect();
        request(
            &mut live,
            1,
            "step",
            json!({"controls":vec![controls.clone();25]}),
        )
        .unwrap();
        assert_ne!(live.world.cars[0].state.vec(0x58), position);
        let mut restored =
            Session::from_checkpoint(live.checkpoint().unwrap(), &json!({})).unwrap();
        reverserally_game::assert_same_fields!(restored.world, live.world);
        for (session, id) in [(&mut live, 2), (&mut restored, 1)] {
            request(
                session,
                id,
                "step",
                json!({"controls":vec![controls.clone();25]}),
            )
            .unwrap();
        }
        reverserally_game::assert_same_fields!(restored.world, live.world);
        request(&mut live, 3, "reset", json!({})).unwrap();
        assert_eq!(live.world.fields(), initial);
    }
    // Adding any AI must still reject the same track instead of using GR1 AI.
    for controllers in [vec!["ai"], vec!["human", "ai"]] {
        let roster: Vec<_> = controllers
            .iter()
            .map(|controller| {
                let mut entry = json!({
                    "car":"test.car", "car_index":0, "controller":controller
                });
                if *controller == "ai" {
                    entry["skill"] = json!(100);
                }
                entry
            })
            .collect();
        fs::write(
            f.0.join("roster.json"),
            serde_json::to_vec(&roster).unwrap(),
        )
        .unwrap();
        let error = Session::new(
            &json!({
                "roster":f.0.join("roster.json"), "track":grass,
                "palette":f.0.join("test.pal"), "no_scenery":true,
                "settings_file":f.0.join("settings.json")
            }),
            &f.0,
        )
        .err()
        .unwrap();
        assert!(
            error.to_string().contains("AI requires two racing points"),
            "{error:#}"
        );
    }
}

#[test]
fn brake_demand_tracks_human_and_ai_controls_and_survives_recorded_world_restoration() {
    use reverserally_game::{
        physics::step,
        recording::{
            Schema,
            rewind::{Config, History},
        },
    };
    let f = Fixture::new();
    let mut s = f.session();
    s.world.cars[0].state.raw[1] = 0;
    let schema = Schema::new(&s.world);
    let network = reverserally_game::lan::state::State::new(&s.world).unwrap();
    let roster = observed_roster(&s.checkpoint().unwrap().metadata.roster);
    let mut history = History::new(
        Config::seconds(1),
        0,
        schema.capture(&s.world, &Value::Null).unwrap(),
    )
    .unwrap();
    let mut frames = Vec::new();
    for brake in [true, false, true] {
        let events = step::advance_observed(
            &mut s.world,
            &[[false, brake, false, false], [false; 4]],
            None,
        )
        .unwrap();
        let frame = session::observation::Frame::from_world(&s.world).unwrap();
        assert_eq!(frame.braking[0], brake);
        assert_eq!(
            frame.braking[1],
            events.decisions[1].as_ref().unwrap().action <= 0
        );
        assert_eq!(
            session::observation::Frame::parse(&session::frame(&s.world).unwrap(), &s.world.ids)
                .unwrap(),
            frame
        );
        let restored = persistence::restore(&s.world, persistence::capture(&s.world)).unwrap();
        reverserally_game::assert_same_fields!(restored, s.world);
        let image = schema.capture(&s.world, &Value::Null).unwrap();
        assert_eq!(
            network
                .complete(&network.capture(&s.world, &Value::Null, None).unwrap())
                .unwrap(),
            image
        );
        assert_eq!(
            schema
                .observe_cached(&image, &roster, s.world.tick, 0)
                .unwrap()
                .frame
                .braking,
            frame.braking
        );
        history.push(s.world.tick, image).unwrap();
        frames.push(frame.braking);
    }
    for tick in [1, 2, 3, 0, 3] {
        history.seek(tick).unwrap();
        let observed = schema
            .observe_cached(history.image(), &roster, tick, 0)
            .unwrap();
        assert_eq!(
            observed.frame.braking,
            if tick == 0 {
                [false; session::observation::MAX_PLAYERS]
            } else {
                frames[tick as usize - 1]
            }
        );
    }
    let mut invalid = persistence::capture(&s.world);
    invalid
        .iter_mut()
        .find(|f| f.path == "/world/braking")
        .unwrap()
        .hex = "0200".into();
    assert!(persistence::restore(&s.world, invalid).is_err());
}

#[test]
fn ai_overrides_apply_before_randomisation_and_resume_keeps_captured_values() {
    use reverserally_game::settings;
    let f = Fixture::new();
    let baseline = f.session();
    let roster_before = fs::read(f.0.join("roster.json")).unwrap();
    let mut config = settings::GameSettings::default();
    config.game.ai_dynamic_baseline = 150;
    config.game.ai_dynamic_range = reverserally_game::ai_skills::Range::None;
    config.game.ai_consistency_override = Some(0);
    config.game.ai_aggression_override = Some(9);
    config.game.ai_skill_randomisation = 10;
    settings::save(&f.0.join("settings.json"), &config).unwrap();
    let overridden = f.session();
    assert_eq!(overridden.world.skills, [None, Some(150)]);
    assert!((140..=160).contains(&overridden.world.cars[1].state.u32(0x4c)));
    assert_eq!(
        overridden.world.cars[0].state.raw,
        baseline.world.cars[0].state.raw
    );
    assert_eq!(overridden.metadata.roster[1].skill, Some(150));
    assert_eq!(overridden.metadata.roster[1].consistency, 10); // GR1 ignores consistency.
    assert_eq!(overridden.metadata.roster[1].aggression, 5); // And aggression.
    assert_eq!(overridden.metadata.ai_overrides.aggression, Some(9));
    assert!(overridden.world.gr2_ai.is_none());
    assert_eq!(fs::read(f.0.join("roster.json")).unwrap(), roster_before);
    let checkpoint = overridden.checkpoint().unwrap();
    config.game.ai_dynamic_baseline = 20;
    config.game.ai_consistency_override = Some(10);
    config.game.ai_aggression_override = Some(1);
    config.game.ai_skill_randomisation = 0;
    settings::save(&f.0.join("settings.json"), &config).unwrap();
    let resumed = Session::from_checkpoint(checkpoint, &json!({})).unwrap();
    reverserally_game::assert_same_fields!(resumed.world, overridden.world);
    assert_eq!(
        resumed.metadata.ai_overrides,
        overridden.metadata.ai_overrides
    );
    assert_eq!(f.session().world.skills, [None, Some(20)]);
    config.game.ai_skill_mode = reverserally_game::ai_skills::Mode::Fixed;
    settings::save(&f.0.join("settings.json"), &config).unwrap();
    reverserally_game::assert_same_fields!(f.session().world, baseline.world);
}

#[test]
fn ai_skill_randomisation_preserves_checkpoint_replay_and_transactional_steps() {
    use reverserally_game::{physics::skill_randomisation, recording::Schema, settings};
    let f = Fixture::new();
    let disabled = f.session();
    let mut unchanged = disabled.world.clone();
    skill_randomisation::configure(
        &mut unchanged,
        skill_randomisation::Variation::Skill(0),
        999,
        None,
        None,
    )
    .unwrap();
    reverserally_game::assert_same_fields!(unchanged, disabled.world);
    let mut config = settings::GameSettings::default();
    config.game.ai_skill_mode = reverserally_game::ai_skills::Mode::Fixed;
    config.game.ai_skill_randomisation = 10;
    settings::save(&f.0.join("settings.json"), &config).unwrap();
    let mut original = f.session();
    assert_eq!(original.world.skills, [None, Some(100)]);
    assert_eq!(
        original.world.cars[0].state.raw,
        disabled.world.cars[0].state.raw
    );
    assert_eq!(original.world.rng.cursor, disabled.world.rng.cursor);
    assert!((90..=110).contains(&original.world.cars[1].state.u32(0x4c)));
    let initial = original.world.skill_randomisation.clone();
    // Jump to the first due tick without spending 30-60 seconds on unrelated physics.
    let bytes = initial.state_bytes();
    let due = u64::from_le_bytes(bytes[37..45].try_into().unwrap());
    assert!((3000..=6000).contains(&due));
    original.world.tick = due - 1;
    original.tick = due - 1;
    let saved = original.checkpoint().unwrap();
    config.game.ai_skill_randomisation = 0;
    settings::save(&f.0.join("settings.json"), &config).unwrap();
    original = Session::from_checkpoint(saved.clone(), &json!({})).unwrap();
    let mut restored = Session::from_checkpoint(saved.clone(), &json!({})).unwrap();
    let mut recorded = Session::from_checkpoint(saved, &json!({})).unwrap();
    let schema = Schema::new(&original.world);
    let initial_image = schema.capture(&original.world, &Value::Null).unwrap();
    let initial_skill = original.world.cars[1].state.u32(0x4c) as u8;
    let roster = observed_roster(&original.checkpoint().unwrap().metadata.roster);
    let network = reverserally_game::lan::state::State::new(&original.world).unwrap();
    let keys = input(&original);
    let before = original.world.fields();
    assert!(
        request(
            &mut original,
            1,
            "step",
            json!({"controls":[keys],"recorded":[{}]})
        )
        .is_err()
    );
    assert_eq!(original.world.fields(), before);
    for id in 2..=4 {
        let result = request(&mut original, id, "step", json!({"controls":[keys]})).unwrap();
        request(&mut restored, id - 1, "step", json!({"controls":[keys]})).unwrap();
        request(
            &mut recorded,
            id - 1,
            "step",
            json!({"controls":[keys],"recorded":[result["events"][0]["decisions"]]}),
        )
        .unwrap();
        reverserally_game::assert_same_fields!(original.world, restored.world);
        reverserally_game::assert_same_fields!(original.world, recorded.world);
        let expected_skill = original.world.cars[1].state.u32(0x4c) as u8;
        let observed = session::observation::Frame::from_world(&original.world).unwrap();
        assert_eq!(&observed.ai_skills[..2], &[None, Some(expected_skill)]);
        assert_eq!(
            session::observation::Frame::parse(
                &session::frame(&original.world).unwrap(),
                &original.world.ids
            )
            .unwrap(),
            observed
        );
        let replay = schema
            .observe_cached(
                &schema.capture(&original.world, &Value::Null).unwrap(),
                &roster,
                original.tick,
                0,
            )
            .unwrap();
        assert_eq!(replay.frame.ai_skills, observed.ai_skills);
        let rewound = schema
            .observe_cached(&initial_image, &roster, 0, 0)
            .unwrap();
        assert_eq!(&rewound.frame.ai_skills[..2], &[None, Some(initial_skill)]);
        assert_eq!(
            network
                .complete(
                    &network
                        .capture(&original.world, &Value::Null, None)
                        .unwrap()
                )
                .unwrap(),
            schema.capture(&original.world, &Value::Null).unwrap()
        );
        assert_eq!(
            schema.capture(&original.world, &Value::Null).unwrap(),
            schema.capture(&restored.world, &Value::Null).unwrap()
        );
        if id == 2 {
            assert_eq!(original.world.skill_randomisation, initial);
        } else {
            assert_ne!(original.world.skill_randomisation, initial);
        }
    }
    let round_trip = Session::from_checkpoint(original.checkpoint().unwrap(), &json!({})).unwrap();
    reverserally_game::assert_same_fields!(round_trip.world, original.world);
    let mut corrupt = original.world.clone();
    corrupt.cars[1].state.set_u32(0x4c, 200);
    assert!(persistence::restore(&original.world, persistence::capture(&corrupt)).is_err());
}

#[test]
fn dynamic_skill_full_gr1_field_keeps_base_assignment_through_grid_restore_and_variation() {
    use reverserally_game::{
        ai_skills::{Assignment, Mode, Range, curve},
        recording::Schema,
        settings,
    };
    let fixture = Fixture::new();
    let rows: Vec<_> = (0..24).map(|i| {
        let mut row = json!({"profile_id":format!("driver-{i}"), "car":"test.car", "car_index":0,
            "controller":"ai", "skill":100, "pace": i % 10 + 1, "grid_slot":23-i});
        if i == 0 { row["controller"] = json!("human"); row.as_object_mut().unwrap().remove("skill"); }
        row
    }).collect();
    let bytes = serde_json::to_vec(&rows).unwrap();
    fs::write(fixture.0.join("roster.json"), &bytes).unwrap();
    let mut config = settings::GameSettings::default();
    config.game.extended_starting_grid = true;
    config.game.ai_dynamic_baseline = 80;
    config.game.ai_dynamic_baseline_mode = reverserally_game::ai_skills::BaselineMode::Manual;
    config.game.ai_dynamic_range = Range::High;
    settings::save(&fixture.0.join("settings.json"), &config).unwrap();
    let drivers: Vec<_> = (0..24u8)
        .map(|i| session::Driver {
            profile_id: Some(format!("driver-{i}")),
            controller: if i == 0 {
                session::metadata::Controller::Human
            } else {
                session::metadata::Controller::Ai
            },
            skill: (i != 0).then_some(100),
            pace: i % 10 + 1,
            ..Default::default()
        })
        .collect();
    let assignment = Assignment::new(&drivers, &config.game, 67).unwrap();
    let options = json!({"roster":fixture.0.join("roster.json"),"track":fixture.0.join("test.trk"),
        "palette":fixture.0.join("test.pal"),"no_scenery":true,"settings_file":fixture.0.join("settings.json"),
        "ai_skill_assignment":assignment});
    let mut original = Session::new(&options, &fixture.0).unwrap();
    let levels = curve(80, Range::High, 67).unwrap();
    assert_eq!(original.world.skills[0], None);
    for i in 1..24 {
        assert_eq!(original.world.skills[i], Some(levels[i % 10]));
    }
    let initial = original.world.fields();
    // Captured allocation wins over preferences changed between launches.
    config.game.ai_skill_mode = Mode::Fixed;
    config.game.ai_dynamic_baseline = 0;
    settings::save(&fixture.0.join("settings.json"), &config).unwrap();
    let same = Session::new(&options, &fixture.0).unwrap();
    assert_eq!(same.world.fields(), initial);
    let keys = input(&original);
    request(
        &mut original,
        1,
        "step",
        json!({"controls":[keys,keys,keys]}),
    )
    .unwrap();
    let schema = Schema::new(&original.world);
    let image = schema.capture(&original.world, &Value::Null).unwrap();
    let restored = original.fork_recorded(&schema, &image).unwrap();
    reverserally_game::assert_same_fields!(restored.world, original.world);
    let continued = Session::from_checkpoint(original.checkpoint().unwrap(), &json!({})).unwrap();
    reverserally_game::assert_same_fields!(continued.world, original.world);
    assert_eq!(continued.metadata.ai_skill_assignment, assignment);
    let base = original.world.skills.clone();
    let rng = original.world.rng.cursor;
    reverserally_game::physics::skill_randomisation::configure(
        &mut original.world,
        reverserally_game::physics::skill_randomisation::Variation::Skill(20),
        11,
        None,
        None,
    )
    .unwrap();
    assert_eq!(original.world.skills, base);
    assert_eq!(original.world.rng.cursor, rng);
    assert_eq!(original.metadata.ai_skill_assignment, assignment);
    assert!((1..24).any(|i| original.world.cars[i].state.u32(0x4c) != u32::from(base[i].unwrap())));
    assert_eq!(fs::read(fixture.0.join("roster.json")).unwrap(), bytes);
}

#[test]
fn ai_probe_runs_once_and_only_when_the_launch_asks_for_it() {
    use reverserally_game::lap_database;
    let fixture = Fixture::new();
    let rows = json!([
        {"profile_id":"player","car":"test.car","car_index":0,"controller":"human"},
        {"profile_id":"ai-1","car":"test.car","car_index":0,"controller":"ai","skill":100,"pace":5}
    ]);
    fs::write(
        fixture.0.join("roster.json"),
        serde_json::to_vec(&rows).unwrap(),
    )
    .unwrap();
    reverserally_game::settings::save(
        &fixture.0.join("settings.json"),
        &reverserally_game::settings::GameSettings::default(),
    )
    .unwrap();
    let mut options = json!({"roster":fixture.0.join("roster.json"),"track":fixture.0.join("test.trk"),
        "palette":fixture.0.join("test.pal"),"no_scenery":true,
        "settings_file":fixture.0.join("settings.json"),"laps":5});
    let database = fixture.0.join(lap_database::FILE_NAME);
    // Scripted, headless and test launches never probe or create lap storage.
    Session::new(&options, &fixture.0).unwrap();
    assert!(!database.exists());
    options["ai_probe"] = json!(true);
    let probed = Session::new(&options, &fixture.0).unwrap();
    // The probe drives its own world: the session has not started.
    assert_eq!((probed.world.tick, probed.tick), (0, 0));
    let sessions = || -> Vec<(String, String, u32)> {
        let db = rusqlite::Connection::open(&database).unwrap();
        db.prepare(
            "SELECT s.mode, s.run_source, (SELECT count(*) FROM laps l WHERE l.session_id=s.id)
             FROM sessions s",
        )
        .unwrap()
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
        .unwrap()
        .collect::<rusqlite::Result<_>>()
        .unwrap()
    };
    // This course has no checkpoints to lap, which is remembered too.
    assert_eq!(sessions(), [("calibration".into(), "headless".into(), 0)]);
    Session::new(&options, &fixture.0).unwrap();
    assert_eq!(sessions().len(), 1);
    // A captured round never probes: its baseline is already chosen.
    fs::remove_file(&database).unwrap();
    options["ai_skill_assignment"] = json!(probed.metadata.ai_skill_assignment);
    Session::new(&options, &fixture.0).unwrap();
    assert!(!database.exists());
}

#[test]
fn ai_probe_waits_only_for_an_auto_field_of_ai() {
    use reverserally_game::{
        ai_skills::{BaselineMode, Mode},
        lap_database,
        settings::{Game, GameSettings},
    };
    let fixture = Fixture::new();
    let database = fixture.0.join(lap_database::FILE_NAME);
    let player = json!({"profile_id":"player","car":"test.car","car_index":0,"controller":"human"});
    let ai = json!({"profile_id":"ai-1","car":"test.car","car_index":0,"controller":"ai",
        "skill":100,"pace":5});
    let options = json!({"roster":fixture.0.join("roster.json"),"track":fixture.0.join("test.trk"),
        "palette":fixture.0.join("test.pal"),"no_scenery":true,
        "settings_file":fixture.0.join("settings.json"),"laps":5,"ai_probe":true});
    let probes = |rows: Value, game: Game| {
        fs::write(
            fixture.0.join("roster.json"),
            serde_json::to_vec(&rows).unwrap(),
        )
        .unwrap();
        reverserally_game::settings::save(
            &fixture.0.join("settings.json"),
            &GameSettings {
                game,
                ..Default::default()
            },
        )
        .unwrap();
        let _ = fs::remove_file(&database);
        Session::new(&options, &fixture.0).unwrap();
        database.exists()
    };
    // A human driving alone has no field to calibrate.
    assert!(!probes(json!([player]), Game::default()));
    // Manual and Fixed fields never look up an adaptive baseline.
    let manual = Game {
        ai_dynamic_baseline_mode: BaselineMode::Manual,
        ..Default::default()
    };
    assert!(!probes(json!([player, ai]), manual));
    let fixed = Game {
        ai_skill_mode: Mode::Fixed,
        ..Default::default()
    };
    assert!(!probes(json!([player, ai]), fixed));
    assert!(probes(json!([player, ai]), Game::default()));
}

#[test]
fn catch_up_slows_ai_ahead_of_the_player_and_survives_restore() {
    use reverserally_game::{
        ai_skills::{CatchUp, Mode},
        physics::skill_catch_up,
        recording::Schema,
        settings::GameSettings,
    };
    // A checkpoint half way round, then the finish line.
    let fixture = Fixture::with_race_gates(true);
    let rows: Vec<_> = (0..3)
        .map(|i| match i {
            0 => json!({"profile_id":"player","car":"test.car","car_index":0,"controller":"human"}),
            _ => json!({"profile_id":format!("ai-{i}"),"car":"test.car","car_index":0,
                "controller":"ai","skill":90,"pace":5}),
        })
        .collect();
    fs::write(
        fixture.0.join("roster.json"),
        serde_json::to_vec(&rows).unwrap(),
    )
    .unwrap();
    let options = json!({"roster":fixture.0.join("roster.json"),"track":fixture.0.join("test.trk"),
        "palette":fixture.0.join("test.pal"),"no_scenery":true,
        "settings_file":fixture.0.join("settings.json"),"laps":6});
    let mut settings = GameSettings::default();
    settings.game.ai_skill_mode = Mode::Fixed;
    reverserally_game::settings::save(&fixture.0.join("settings.json"), &settings).unwrap();
    // Off by default: nothing is configured.
    let off = Session::new(&options, &fixture.0).unwrap();
    assert_eq!(
        off.world.skill_randomisation.catch_up,
        skill_catch_up::CatchUp::disabled(3)
    );
    settings.game.ai_catch_up = CatchUp::Medium;
    reverserally_game::settings::save(&fixture.0.join("settings.json"), &settings).unwrap();
    let mut session = Session::new(&options, &fixture.0).unwrap();
    assert_eq!(
        session.metadata.ai_skill_assignment.catch_up,
        CatchUp::Medium
    );
    // Hotlap never catches up.
    let mut hotlap = options.clone();
    hotlap["hotlap"] = json!(true);
    hotlap.as_object_mut().unwrap().remove("laps");
    assert_eq!(
        Session::new(&hotlap, &fixture.0)
            .unwrap()
            .world
            .skill_randomisation
            .catch_up,
        skill_catch_up::CatchUp::disabled(3)
    );
    let keys = input(&session);
    // A lap is two timing lines. The player laps in 30 s, the first AI in
    // 20 s and the second in 24 s.
    fn drive(session: &mut Session, id: &mut u64, keys: &Value, until: u64) {
        const LINE: [u64; 3] = [1500, 1000, 1200];
        while session.world.tick < until {
            let tick = session.world.tick;
            *id += 1;
            if tick > 0 && LINE.iter().any(|line| tick.is_multiple_of(*line)) {
                let lines = LINE.map(|line| (tick / line).min(12));
                request(
                    session,
                    *id,
                    "step",
                    json!({"controls":[keys],"race_context":{"tick":session.tick,"laps":6,
                        "completed":lines.map(|n| n / 2),"gates":lines.map(|n| n % 2)}}),
                )
                .unwrap();
            } else {
                let next = LINE
                    .iter()
                    .map(|line| tick / line * line + line)
                    .min()
                    .unwrap()
                    .min(tick + 1000)
                    .min(until);
                request(
                    session,
                    *id,
                    "step",
                    json!({"controls":vec![keys; (next - tick) as usize]}),
                )
                .unwrap();
            }
        }
    }
    let effective = |session: &Session| [1, 2].map(|slot| session.world.cars[slot].state.u32(0x4c));
    let share = |session: &Session| {
        [1, 2].map(|slot| session.world.skill_randomisation.catch_up.share(slot))
    };
    let mut id = 0;
    // Nothing is known until the player has crossed a line too.
    drive(&mut session, &mut id, &keys, 1500);
    assert_eq!((effective(&session), share(&session)), ([90, 90], [0, 0]));
    // Half way round its first lap the player times both: 5 s and 3 s ahead
    // ask for 2.5% and 1.1%, and a step is a quarter of the limit.
    drive(&mut session, &mut id, &keys, 1501);
    assert_eq!(share(&session), [150, 105]);
    let slowed = effective(&session);
    assert!(slowed[0] < 90 && slowed[1] < 90, "{slowed:?}");
    assert_eq!(session.world.skills, [None, Some(90), Some(90)]);
    // The finish line times them again: 10 s and 6 s ahead.
    drive(&mut session, &mut id, &keys, 3001);
    assert_eq!(share(&session), [397, 255]);

    let schema = Schema::new(&session.world);
    let image = schema.capture(&session.world, &Value::Null).unwrap();
    let forked = session.fork_recorded(&schema, &image).unwrap();
    reverserally_game::assert_same_fields!(forked.world, session.world);
    let mut continued =
        Session::from_checkpoint(session.checkpoint().unwrap(), &json!({})).unwrap();
    reverserally_game::assert_same_fields!(continued.world, session.world);
    // The continuation keeps adjusting identically through the player's next
    // line. The lib tests cover the fade over the player's last two laps.
    let mut other = 0;
    drive(&mut session, &mut id, &keys, 4501);
    drive(&mut continued, &mut other, &keys, 4501);
    assert_eq!(
        continued.world.skill_randomisation,
        session.world.skill_randomisation
    );
    reverserally_game::assert_same_fields!(continued.world, session.world);
    // Three player laps in, both cars are 10 s or more ahead: the full limit.
    drive(&mut session, &mut id, &keys, 9001);
    assert_eq!(share(&session), [600, 600]);
}

#[test]
fn adaptive_baseline_follows_stored_races_and_the_race_trim_survives_restore() {
    use reverserally_game::{
        ai_skills::{Assignment, Source, curve},
        lap_database,
        physics::skill_trim::Trim,
        recording::Schema,
    };
    // A checkpoint half way round, then the finish line.
    let fixture = Fixture::with_race_gates(true);
    let rows: Vec<_> = [None, Some(2), Some(5), Some(9)]
        .into_iter()
        .enumerate()
        .map(|(i, pace)| match pace {
            Some(pace) => json!({"profile_id":format!("ai-{i}"),"car":"test.car","car_index":0,
                "controller":"ai","skill":100,"pace":pace}),
            None => {
                json!({"profile_id":"player","car":"test.car","car_index":0,"controller":"human"})
            }
        })
        .collect();
    fs::write(
        fixture.0.join("roster.json"),
        serde_json::to_vec(&rows).unwrap(),
    )
    .unwrap();
    let options = json!({"roster":fixture.0.join("roster.json"),"track":fixture.0.join("test.trk"),
        "palette":fixture.0.join("test.pal"),"no_scenery":true,
        "settings_file":fixture.0.join("settings.json"),"laps":50});
    // Shipped defaults: Dynamic skills with an Auto baseline.
    reverserally_game::settings::save(
        &fixture.0.join("settings.json"),
        &reverserally_game::settings::GameSettings::default(),
    )
    .unwrap();
    let captured =
        |session: &Session| -> Assignment { session.metadata.ai_skill_assignment.clone() };
    // No lap history: the configured baseline, widest in-race authority.
    let empty = Session::new(&options, &fixture.0).unwrap();
    let assignment = captured(&empty);
    let adaptive = assignment.adaptive.as_ref().unwrap();
    let resolution = adaptive.resolution.as_ref().unwrap();
    assert_eq!(
        (assignment.baseline, resolution.source),
        (100, Source::Configured)
    );
    assert_eq!(resolution.target.as_deref(), Some("player"));
    assert_eq!(adaptive.trim_authority(), Some(([600, 1200], 3, 300)));
    // Never probed here: no adjustment to find the player with, so no
    // catch-up while it does.
    assert_eq!(adaptive.assist(), 0);
    assert_eq!(
        empty.world.skill_randomisation.catch_up,
        reverserally_game::physics::skill_catch_up::CatchUp::disabled(4)
    );
    assert!(!fixture.0.join(lap_database::FILE_NAME).exists());

    // The course's probe in the player's car, and an earlier race there in
    // which the player lapped 5% slower than skill 100 does. The probe is
    // written as it is stored.
    let (track, car) = (
        empty.metadata.source.track_sha256.clone(),
        empty.metadata.roster[0].definition_sha256.clone(),
    );
    let record = |session: &str, mode: &str, source: &str, laps: &[(Option<f64>, u64, u64)]| {
        let writer = lap_database::Writer::open(
            &fixture.0.join(lap_database::FILE_NAME),
            lap_database::Context {
                session_id: Some(session.into()),
                track_sha256: track.clone(),
                track_name: "Test".into(),
                mode: mode.into(),
                track_format: None,
                run_source: source.into(),
                resumed: false,
                game_version: None,
                physics: lap_database::Physics::Probe {
                    physics: reverserally_game::release::stamp(session::PHYSICS),
                },
                official_record: None,
                lap_start: 0,
                resumed_from: None,
                tick_hz: None,
                traffic: None,
                probe: Some(
                    json!({"version":reverserally_game::ai_probe::VERSION,"kind":"dry",
                    "car_sha256":car}),
                ),
            },
        )
        .unwrap();
        for (slot, (skill, ticks, count)) in laps.iter().enumerate() {
            for number in 1..=*count {
                writer
                    .record(lap_database::Lap {
                        weather: Default::default(),
                        participant: session::Driver {
                            id: format!("driver{slot}"),
                            label: "driver".into(),
                            profile_id: Some(if skill.is_some() { "ai" } else { "player" }.into()),
                            controller: if skill.is_some() {
                                session::metadata::Controller::Ai
                            } else {
                                session::metadata::Controller::Human
                            },
                            skill: skill.map(|skill| skill as u8),
                            car_name: "Formula".into(),
                            car: "test.car".into(),
                            definition_sha256: car.clone(),
                            ..Default::default()
                        },
                        effective_skill: *skill,
                        peak_skill: None,
                        number: number as usize + 1,
                        start_tick: number * ticks,
                        end_tick: (number + 1) * ticks,
                        start_sample_tick: number * ticks,
                        start: Default::default(),
                        end: Default::default(),
                        grip: Some(reverserally_game::physics::tyres::LapGrip {
                            tyre: 1.,
                            water: 1.,
                        }),
                        in_lap: false,
                        out_lap: false,
                        service_ticks: 0,
                        pit_stops: 0,
                        partial: false,
                        traffic_samples: 0,
                        traffic_fraction: None,
                        excursion_ticks: None,
                        sectors: Vec::new(),
                        trajectory: None,
                    })
                    .unwrap();
            }
        }
        writer.flush().unwrap();
    };
    let probe: Vec<_> = reverserally_game::ai_probe::SKILLS
        .iter()
        .map(|skill| {
            let slower = reverserally_game::physics::skill_trim::response(*skill);
            (Some(f64::from(*skill)), (2000 + slower / 5) as u64, 1)
        })
        .collect();
    record("probe", "calibration", "headless", &probe);
    record("earlier", "race", "interactive", &[(None, 2100, 6)]);

    let mut adapted = Session::new(&options, &fixture.0).unwrap();
    let assignment = captured(&adapted);
    let adaptive = assignment.adaptive.as_ref().unwrap();
    let resolution = adaptive.resolution.as_ref().unwrap();
    assert_eq!(
        (resolution.source, resolution.track_sessions),
        (Source::Track, 1)
    );
    // Skill 76 laps 5% slower than 100; the configured 100 keeps a little
    // weight. Balanced and an estimate from one session start the field a
    // little below the player.
    assert!(
        (75..=78).contains(&resolution.player_skill)
            && (resolution.player_skill - 8..resolution.player_skill - 1)
                .contains(&assignment.baseline),
        "{assignment:?}"
    );
    assert_eq!(resolution.reference, Some(2000));
    let (limits, find, hold) = adaptive.trim_authority().unwrap();
    assert!(
        (300..600).contains(&limits[0]) && limits[1] == 2 * limits[0] && (find, hold) == (0, 300),
        "{adaptive:?}"
    );
    // The player has raced this course in this car and the estimate is
    // fairly sure: the race holds the pace from the start, with nothing to
    // find and no catch-up to assist it.
    assert!(
        resolution.pair_sessions == 1 && !adaptive.finding(),
        "{adaptive:?}"
    );
    assert_eq!(adaptive.assist(), 0);
    assert_eq!(
        assignment.catch_up,
        reverserally_game::ai_skills::CatchUp::None
    );
    assert_eq!(
        adapted.world.skill_randomisation.catch_up,
        reverserally_game::physics::skill_catch_up::CatchUp::disabled(4)
    );
    let levels = curve(assignment.baseline, assignment.range, assignment.seed).unwrap();
    let skills = [None, Some(levels[1]), Some(levels[4]), Some(levels[8])];
    assert_eq!(adapted.world.skills, skills);
    // Qualifying resolves before its laps. One flying lap there at skill
    // 100's pace counts, and the race after it resolves again with it,
    // starting a faster field and capturing that for good.
    let mut qualified = options.clone();
    qualified["ai_skill_assignment"] = json!(assignment);
    qualified["ai_skill_assignment"]["adaptive"]["qualifying"] = json!(true);
    record(
        "qualifying",
        "qualifying",
        "interactive",
        &[(None, 2000, 1)],
    );
    let raced = captured(&Session::new(&qualified, &fixture.0).unwrap());
    let requalified = raced.adaptive.as_ref().unwrap();
    let after = requalified.resolution.as_ref().unwrap();
    assert!(!raced.after_qualifying() && raced.seed == assignment.seed);
    assert_eq!(after.track_sessions, 2);
    assert!(
        after.player_skill > resolution.player_skill && raced.baseline > assignment.baseline,
        "{raced:?}"
    );
    let mut pinned = options.clone();
    pinned["ai_skill_assignment"] = json!(raced);
    record("later", "race", "interactive", &[(None, 2300, 6)]);
    assert_eq!(captured(&Session::new(&pinned, &fixture.0).unwrap()), raced);
    // The capture wins over later evidence; Hotlap and qualifying never trim.
    fs::remove_file(fixture.0.join(lap_database::FILE_NAME)).unwrap();
    let mut pinned = options.clone();
    pinned["ai_skill_assignment"] = json!(assignment);
    let repeat = Session::new(&pinned, &fixture.0).unwrap();
    assert_eq!(captured(&repeat), assignment);
    reverserally_game::assert_same_fields!(repeat.world, adapted.world);
    // A saved round from before wet skill was captured starts neutral.
    let mut old = pinned.clone();
    for field in ["wet_skill", "wet_sessions", "wet_uncertainty"] {
        old["ai_skill_assignment"]["adaptive"]["resolution"]
            .as_object_mut()
            .unwrap()
            .remove(field);
    }
    assert_eq!(
        captured(&Session::new(&old, &fixture.0).unwrap()),
        assignment
    );
    // A sampled wet sector confirms the shower. Every AI adopts the learned
    // difference, and a checkpoint mid-transition resumes the same ramp.
    let mut wet_options = pinned.clone();
    wet_options["ai_skill_assignment"]["adaptive"]["resolution"]["wet_skill"] = json!(-12);
    wet_options["ai_skill_assignment"]["adaptive"]["resolution"]["exponents"] = json!([450, 520]);
    wet_options["ai_skill_assignment"]["adaptive"]["resolution"]["wet_sessions"] = json!(1);
    let mut wet = Session::new(&wet_options, &fixture.0).unwrap();
    assert!(!wet.world.skill_randomisation.trim.finding());
    wet.world.wetness = 0.3;
    let controls = input(&wet);
    request(&mut wet, 1, "step", json!({"controls":vec![&controls;100]})).unwrap();
    assert_eq!(wet.world.skill_randomisation.trim.value(), 0);
    let crossing = json!({"tick":wet.tick,"laps":50,"completed":[0,0,0,0],"gates":[1,1,1,1]});
    request(
        &mut wet,
        2,
        "step",
        json!({"controls":[&controls],"race_context":crossing}),
    )
    .unwrap();
    let mut resumed = Session::from_checkpoint(wet.checkpoint().unwrap(), &json!({})).unwrap();
    for (session, id) in [(&mut wet, 3), (&mut resumed, 1)] {
        request(
            session,
            id,
            "step",
            json!({"controls":vec![&controls; 100]}),
        )
        .unwrap();
    }
    reverserally_game::assert_same_fields!(resumed.world, wet.world);
    assert_eq!(wet.world.skill_randomisation.trim.value(), -12);
    assert!(wet.world.skill_randomisation.trim.finding());
    for (slot, skill) in skills.iter().enumerate().skip(1) {
        assert_eq!(
            wet.world.cars[slot].state.u32(0x4c),
            u32::from(skill.unwrap().saturating_sub(12))
        );
    }
    // A lapped finisher need not have reached the scheduled lap count.
    let finish = json!({"tick":wet.tick,"laps":50,"completed":[1,1,1,1],
        "gates":[0,0,0,0],"finished":[true,false,false,false]});
    request(
        &mut wet,
        4,
        "step",
        json!({"controls":[&controls],"race_context":finish}),
    )
    .unwrap();
    let held = wet.world.skill_randomisation.trim.clone();
    wet.world.wetness = 0.;
    request(&mut wet, 5, "step", json!({"controls":vec![&controls;150]})).unwrap();
    assert_eq!(wet.world.skill_randomisation.trim, held);
    pinned["hotlap"] = json!(true);
    pinned.as_object_mut().unwrap().remove("laps");
    let hotlap = Session::new(&pinned, &fixture.0).unwrap();
    assert_eq!(hotlap.world.skill_randomisation.trim, Trim::disabled());
    // A course never probed in the player's car has nothing to read the
    // player's laps on: no in-race adjustment.
    let mut unprobed = pinned.clone();
    let mut blind = assignment.clone();
    blind
        .adaptive
        .as_mut()
        .unwrap()
        .resolution
        .as_mut()
        .unwrap()
        .reference = None;
    unprobed["ai_skill_assignment"] = json!(blind);
    unprobed["laps"] = json!(50);
    unprobed.as_object_mut().unwrap().remove("hotlap");
    let unprobed = Session::new(&unprobed, &fixture.0).unwrap();
    assert_eq!(unprobed.world.skill_randomisation.trim, Trim::disabled());

    // The human laps in 10 s, a timing line every 5 s: twice as fast as the
    // probe's skill 100. What the field laps in says nothing.
    let keys = input(&adapted);
    // A continuation restarts its session clock; lap crossings follow the world's.
    fn drive(session: &mut Session, id: &mut u64, keys: &Value, until: u64) {
        while session.world.tick < until {
            let tick = session.world.tick;
            *id += 1;
            if tick > 0 && (tick.is_multiple_of(500) || tick.is_multiple_of(1200)) {
                let field = tick / 1200;
                request(
                    session,
                    *id,
                    "step",
                    json!({"controls":[keys],"race_context":{"tick":session.tick,"laps":50,
                        "completed":[tick / 1000, field, field, field],
                        "gates":[tick / 500 % 2, 0, 0, 0]}}),
                )
                .unwrap();
            } else {
                let next = (tick / 500 * 500 + 500)
                    .min(tick / 1200 * 1200 + 1200)
                    .min(until);
                request(
                    session,
                    *id,
                    "step",
                    json!({"controls":vec![keys; (next - tick) as usize]}),
                )
                .unwrap();
            }
        }
    }
    let effective = |session: &Session| -> Vec<u32> {
        (1..4)
            .map(|i| session.world.cars[i].state.u32(0x4c))
            .collect()
    };
    let base: Vec<u32> = skills[1..].iter().map(|s| u32::from(s.unwrap())).collect();
    let mut id = 0;
    // The race's first sector starts on the grid and is no evidence, so
    // both sectors have a time at the first line of the second lap. A field
    // holding the pace speeds up only once a whole lap of lines has shown
    // the player faster: at the second lap's finish.
    drive(&mut adapted, &mut id, &keys, 2000);
    assert_eq!(adapted.world.skill_randomisation.trim.value(), 0);
    assert_eq!(effective(&adapted), base);
    // There the correction is commanded and every AI adopts it at once.
    drive(&mut adapted, &mut id, &keys, 2001);
    let first = adapted.world.skill_randomisation.trim.value();
    // A small move towards a faster field.
    assert!((1..=7).contains(&first), "{first}");
    assert_eq!(
        effective(&adapted),
        base.iter()
            .map(|s| (s + first as u32).min(100))
            .collect::<Vec<_>>()
    );
    assert_eq!(
        adapted.world.skills, skills,
        "captured skills are unchanged"
    );

    let schema = Schema::new(&adapted.world);
    let image = schema.capture(&adapted.world, &Value::Null).unwrap();
    let forked = adapted.fork_recorded(&schema, &image).unwrap();
    reverserally_game::assert_same_fields!(forked.world, adapted.world);
    let mut continued =
        Session::from_checkpoint(adapted.checkpoint().unwrap(), &json!({})).unwrap();
    reverserally_game::assert_same_fields!(continued.world, adapted.world);
    assert_eq!(captured(&continued), assignment);
    // The continuation keeps trimming identically through the player's next
    // line.
    let mut other = 0;
    drive(&mut adapted, &mut id, &keys, 2501);
    drive(&mut continued, &mut other, &keys, 2501);
    reverserally_game::assert_same_fields!(continued.world, adapted.world);
    assert_eq!(
        continued.world.skill_randomisation,
        adapted.world.skill_randomisation
    );
    // Later lines close the rest and stop at the lap-time limit.
    drive(&mut adapted, &mut id, &keys, 8001);
    let last = adapted.world.skill_randomisation.trim.value();
    assert!(last > first && last <= 30, "{first} {last}");
}

#[test]
fn hd_car_visuals_preserve_full_physics_and_checkpoint_appearance_without_source_files() {
    check_hd_visuals(include_bytes!("../fixtures/hd-car-synthetic.glb"), 300);
    // A textured model reaches a session only while the game admits textures.
    if reverserally_game::assets::car_hd::TEXTURES {
        check_hd_visuals(include_bytes!("../fixtures/hd-car-textured.glb"), 18);
    }
}

fn check_hd_visuals(glb: &[u8], index_count: usize) {
    use reverserally_game::assets::{car, car_hd, sha256};
    let f = Fixture::new();
    let mut original = f.session();
    let pack = fs::read(f.0.join("test.car")).unwrap();
    let source = car::decode_pack(&pack).unwrap().remove(0);
    let entry = car_hd::Entry {
        car_index: 0,
        appearance_sha256: car_hd::appearance_hash(&source),
        payload_offset: 0,
        payload_length: glb.len(),
        payload_sha256: sha256(glb),
        palette_materials: [(0, 0)].into(),
        triangle_lights: [
            (0, car_hd::Light::Headlight),
            (1, car_hd::Light::BrakeLight),
        ]
        .into(),
        wheel_style: Some(car_hd::WheelStyle::Cylinder),
        head_style: Some(car_hd::HeadStyle::Sphere),
        wheel_radius: None,
        wheel_width: None,
        wheel_rim: None,
        replace_wheels: false,
        replace_head: false,
    };
    fs::write(
        f.0.join("test.car"),
        hd_pack::append(
            &pack,
            &car_hd::Manifest {
                models: vec![entry],
            },
            glb,
        )
        .unwrap(),
    )
    .unwrap();
    let mut hd = f.session();
    let options = json!({"no_scenery":true});
    let (launch, _) = hd.launch(&options).unwrap();
    let stored =
        car_hd::storage::resolve(launch.visual("Player").unwrap(), &launch.metadata.hd_models)
            .unwrap();
    let model = stored.hd_model.as_ref().unwrap();
    assert_eq!(model.wheel_style, car_hd::WheelStyle::Cylinder);
    assert_eq!(model.head_style, car_hd::HeadStyle::Sphere);
    assert_eq!(model.indices.len(), index_count);
    let (plain, _) = original.launch(&options).unwrap();
    assert!(plain.visual("Player").unwrap().hd_model.is_none());
    for _ in 0..100 {
        let inputs = [[true, false, false, false], [false; 4]];
        reverserally_game::physics::step::advance(&mut original.world, &inputs).unwrap();
        reverserally_game::physics::step::advance(&mut hd.world, &inputs).unwrap();
        assert_eq!(
            serde_json::to_value(persistence::capture(&original.world)).unwrap(),
            serde_json::to_value(persistence::capture(&hd.world)).unwrap()
        );
    }
    let checkpoint = hd.checkpoint().unwrap();
    assert_eq!(checkpoint.metadata.hd_models.len(), 1);
    assert!(checkpoint.metadata.roster[0].hd_model.is_none());
    fs::remove_file(f.0.join("test.car")).unwrap();
    let restored = Session::from_checkpoint(checkpoint, &json!({})).unwrap();
    assert_eq!(
        restored.launch(&options).unwrap().0.visuals,
        hd.launch(&options).unwrap().0.visuals
    );
}

#[test]
fn local_water_rubber_buildup_fades_on_wet_pavement_and_uses_local_line() {
    use reverserally_game::physics::wheel;
    let f = Fixture::new();
    let base = f.session().world;
    let mut car = base.cars[0].clone();
    car.state.set_vec(0x64, [12., 0., 8.]);
    car.state.set(0xa0, 0.);
    car.state.set(0xbc, 10.);
    car.state.set(0xc0, 10.);
    for wheel in 0..4 {
        car.set_point(wheel, [30. + wheel as f32 * 3., 0., 30.]);
        car.state.set(0xa4 + wheel * 4, 1.);
        car.state.raw[0xe4 + wheel] = 0;
    }
    let deposits = |wetness, line| {
        let mut world = base.clone();
        world.material.fill(1);
        world.counters.fill(120);
        world.wetness = wetness;
        if line {
            for wheel in 0..4 {
                for _ in 0..400 {
                    world
                        .local_water
                        .dry(0, car.point(wheel), wetness, 20., 1., 1);
                }
            }
        }
        wheel::update(&car, &mut world, 20.).unwrap();
        world
            .material
            .iter()
            .map(|&v| u64::from(v - 1))
            .sum::<u64>()
    };
    let levels = [0., 0.01, 0.25, 0.5, 0.7, 1.].map(|wet| deposits(wet, false));
    assert!(levels[0] > 0 && levels[1] > 0);
    assert!(levels.windows(2).all(|pair| pair[0] >= pair[1]));
    assert!(levels[3] < levels[0]);
    assert_eq!(levels[5], 0);
    assert!(deposits(0.5, true) > deposits(0.5, false));
}

#[test]
fn local_water_native_grip_is_shared_by_solo_hotlap_humans_and_ai() {
    use reverserally_game::{local_water, physics::vehicle};
    let f = Fixture::new();
    let base = f.session().world;
    for solo in [false, true] {
        for ai in [false, true] {
            for material in [2, 7, 28, 39, 8, 16, 20, 24, 40] {
                let mut wet = base.clone();
                wet.wetness = 1.;
                wet.material.fill(material);
                wet.hotlap = solo;
                if solo {
                    wet.ids.truncate(1);
                }
                let mut line = wet.clone();
                let mut car = wet.cars[0].clone();
                car.state.set_u32(0x48, u32::from(!ai));
                car.state.raw[1] = 0;
                car.state.set_vec(0x64, [10., 0., 0.]);
                for wheel in 0..4 {
                    let p = [30. + wheel as f32 * 3., 0., 30.];
                    car.set_point(wheel, p);
                    car.state.set(0xa4 + wheel * 4, 1.);
                    car.state.raw[0xe4 + wheel] = 1;
                    if local_water::paved(material) {
                        for _ in 0..400 {
                            line.local_water.dry(0, p, 1., 20., 1., 1);
                        }
                    }
                }
                let mut a = car.clone();
                let mut b = car;
                vehicle::before_world(&mut a, &mut wet, [false; 4], |_, _| Ok((0, 0.))).unwrap();
                vehicle::before_world(&mut b, &mut line, [false; 4], |_, _| Ok((0, 0.))).unwrap();
                for wheel in 0..4 {
                    let a = a.state.get(0xa4 + wheel * 4);
                    let b = b.state.get(0xa4 + wheel * 4);
                    if local_water::paved(material) {
                        assert!(b > a * 1.1);
                    } else {
                        assert_eq!(a.to_bits(), b.to_bits());
                    }
                }
                assert_eq!(wet.rng.cursor, line.rng.cursor);
                if !local_water::paved(material) {
                    assert!(line.local_water.cells.iter().all(|b| *b == 0));
                }
            }
        }
    }
}

#[test]
fn local_water_real_contact_gates_and_complete_restoration() {
    use reverserally_game::{
        physics::{step, vehicle},
        recording::Schema,
    };
    let f = Fixture::new();
    let mut base = f.session().world;
    base.wetness = 1.;
    base.material.fill(2);
    for (speed, load, flag, dries) in [
        (0., 1., 1, false),
        (20., 0., 1, false),
        (20., 1., 2, false),
        (20., 1., 1, true),
    ] {
        let mut w = base.clone();
        let mut car = w.cars[0].clone();
        car.state.set_u32(0x48, 1);
        car.state.raw[1] = 0;
        car.state.set_vec(0x64, [speed, 0., 0.]);
        for i in 0..4 {
            car.state.set(0xa4 + i * 4, load);
            car.state.raw[0xe4 + i] = flag;
        }
        vehicle::before_world(&mut car, &mut w, [false; 4], |_, _| Ok((0, 0.))).unwrap();
        assert_eq!(w.local_water.cells.iter().any(|b| *b != 0), dries);
    }
    for _ in 0..100 {
        base.local_water
            .dry(0, [30., 0., 30.], 1., 20., 1., base.ids.len());
    }
    let schema = Schema::new(&base);
    let mut restored = persistence::restore(&base, persistence::capture(&base)).unwrap();
    for _ in 0..10 {
        step::advance(&mut base, &[[false; 4]; 2]).unwrap();
        step::advance(&mut restored, &[[false; 4]; 2]).unwrap();
        assert_eq!(
            schema.capture(&base, &Value::Null).unwrap(),
            schema.capture(&restored, &Value::Null).unwrap()
        );
    }
    let observed = session::observation::Frame::from_world(&base).unwrap();
    // Complete checkpoint admission rejects corrupt water and contact identities.
    let mut fields = persistence::capture(&base);
    fields
        .iter_mut()
        .find(|f| f.path == "/world/local_water_rain")
        .unwrap()
        .hex = reverserally_game::assets::hex(&f64::NAN.to_le_bytes());
    assert!(persistence::restore(&base, fields).is_err());
    assert!(
        observed.wheel_water[0]
            .wetness
            .iter()
            .all(|v| (0. ..=1.).contains(v))
    );
}

#[test]
fn session_weather_pacing_captures_lap_and_timed_lengths_once() {
    use reverserally_game::settings;
    let fixture = Fixture::new();
    let mut config = settings::GameSettings::default();
    settings::save(&fixture.0.join("settings.json"), &config).unwrap();
    let launch = |distance: Value| {
        let mut options = json!({"roster":fixture.0.join("roster.json"),"track":fixture.0.join("test.trk"),"palette":fixture.0.join("test.pal"),"no_scenery":true,"settings_file":fixture.0.join("settings.json")});
        options
            .as_object_mut()
            .unwrap()
            .extend(distance.as_object().unwrap().clone());
        Session::new(&options, &fixture.0).unwrap()
    };
    assert_eq!(launch(json!({"laps":3})).world.weather_cycle_ticks, 6000);
    // This disposable unfinished-track fixture has no stored lap length.
    let track_path = fixture.0.join("test.trk");
    let mut raw = fs::read(&track_path).unwrap();
    let main_end = reverserally_game::assets::track::Track::decode(&raw)
        .unwrap()
        .main_end;
    raw[main_end - 4..main_end].copy_from_slice(&1000u32.to_le_bytes());
    fs::write(track_path, raw).unwrap();
    let short = launch(json!({"laps":3}));
    let long = launch(json!({"laps":999}));
    assert!(short.world.weather_cycle_ticks >= 3000);
    assert!(long.world.weather_cycle_ticks > short.world.weather_cycle_ticks);
    let timed = launch(json!({"minutes":15}));
    assert_eq!(timed.world.weather_cycle_ticks, 9000);
    assert_eq!(timed.metadata.weather_cycle_ticks, 9000);
    // New preferences cannot change captured timing during continuation.
    config.game.weather.cycle_minutes = 2;
    settings::save(&fixture.0.join("settings.json"), &config).unwrap();
    let restored = Session::from_checkpoint(timed.checkpoint().unwrap(), &json!({})).unwrap();
    reverserally_game::assert_same_fields!(restored.world, timed.world);
    // Fixed minutes ignore the race estimate.
    for distance in [
        json!({"minutes":15}),
        json!({"laps":3}),
        json!({"laps":999}),
    ] {
        assert_eq!(launch(distance).world.weather_cycle_ticks, 12000);
    }
}

#[test]
fn random_starting_weather_resolves_once_and_matches_the_explicit_preset() {
    use reverserally_game::weather::{Mode, Preset, Scenario, StartingWeather};
    let fixture = Fixture::new();
    let path = fixture.0.join("settings.json");
    let mut config = reverserally_game::settings::read(&path).unwrap();
    let launch = |config: &reverserally_game::settings::GameSettings, seed| {
        let options = json!({
            "roster": fixture.0.join("roster.json"),
            "track": fixture.0.join("test.trk"),
            "palette": fixture.0.join("test.pal"),
            "no_scenery": true,
            "weather_seed": seed,
        });
        Session::with_settings_and_ai_seed(&options, &fixture.0, config.clone(), Some(0)).unwrap()
    };

    for (mode, scenario) in [
        (Mode::Fixed, Scenario::PassingRain),
        (Mode::Scenario, Scenario::Clearing),
        (Mode::Scenario, Scenario::Random),
    ] {
        config.game.weather.mode = mode;
        config.game.weather.scenario = scenario;
        for (seed, preset) in Preset::ALL.into_iter().enumerate() {
            config.game.weather.preset = StartingWeather::Random;
            let mut drawn = launch(&config, seed);
            assert_eq!(drawn.metadata.weather.mode, mode);
            assert_eq!(drawn.metadata.weather.preset(), preset);
            assert_eq!(drawn.world.wetness, preset.conditions().1.initial_wetness());
            let initial = drawn.world.clone();

            config.game.weather.set_preset(preset);
            let explicit = launch(&config, seed);
            assert_eq!(drawn.metadata.weather, explicit.metadata.weather);
            reverserally_game::assert_same_fields!(drawn.world, explicit.world);

            let schedule = drawn.world.weather_schedule();
            let weather = drawn.world.weather;
            if mode == Mode::Fixed {
                assert_eq!(
                    weather.sample(schedule.cycle_ticks * 5, 0., schedule),
                    weather.sample(0, 0., schedule),
                );
            } else if scenario == Scenario::Clearing && preset != Preset::Clear {
                let after = weather.sample(schedule.cycle_ticks, 0., schedule);
                assert_eq!([after.cloud, after.fog, after.rain], [0.; 3]);
            }
            let controls: serde_json::Map<String, Value> = drawn
                .world
                .ids
                .iter()
                .map(|id| (id.clone(), json!([0, 0, 0, 0])))
                .collect();
            request(&mut drawn, 1, "step", json!({"controls": [controls]})).unwrap();
            let restored =
                Session::from_checkpoint(drawn.checkpoint().unwrap(), &json!({})).unwrap();
            reverserally_game::assert_same_fields!(drawn.world, restored.world);
            request(&mut drawn, 2, "reset", json!({})).unwrap();
            reverserally_game::assert_same_fields!(drawn.world, initial);
        }
    }
}

#[test]
fn weather_checkpoints_keep_seed_timing_and_complete_world_across_a_cycle() {
    use reverserally_game::{
        physics::step,
        settings::GameSettings,
        weather::{Mode, Preset, Scenario, Variability},
    };
    let fixture = Fixture::new();
    let options = json!({
        "roster": fixture.0.join("roster.json"),
        "track": fixture.0.join("test.trk"),
        "palette": fixture.0.join("test.pal"),
        "no_scenery": true,
        "minutes": 1,
        "weather_seed": 17,
    });
    // Physics tests cover individual patterns. Exercise each way a session picks its forecast.
    for (mode, scenario) in [
        (Mode::Random, Scenario::default()),
        (Mode::Scenario, Scenario::Random),
        (Mode::Scenario, Scenario::Showers),
    ] {
        let mut config = GameSettings::default();
        config.game.use_track_weather = false;
        config.game.weather.mode = mode;
        config.game.weather.scenario = scenario;
        config.game.weather.set_preset(Preset::LightRain);
        config.game.weather.variability = Variability::High;
        let session =
            Session::with_settings_and_ai_seed(&options, &fixture.0, config, Some(0)).unwrap();
        assert_eq!(session.world.weather.mode, mode);
        if mode == Mode::Scenario {
            assert_eq!(session.world.weather.scenario, scenario);
        }
        let restored = Session::from_checkpoint(session.checkpoint().unwrap(), &json!({})).unwrap();
        assert_eq!(session.world.weather_seed, restored.world.weather_seed);
        assert_eq!(
            session.world.weather_cycle_ticks,
            restored.world.weather_cycle_ticks
        );
        reverserally_game::assert_same_fields!(session.world, restored.world);
        let template = session.world.clone();
        let mut a = session.world;
        let mut b = restored.world;
        for _ in 0..a.weather_cycle_ticks + 100 {
            step::advance(&mut a, &[[false; 4]; 2]).unwrap();
            step::advance(&mut b, &[[false; 4]; 2]).unwrap();
        }
        reverserally_game::assert_same_fields!(a, b);
        let fields = persistence::capture(&a);
        let resumed = persistence::restore(&template, fields.clone()).unwrap();
        reverserally_game::assert_same_fields!(resumed, a);
        let mut wrong = template.clone();
        wrong.weather_seed ^= 1;
        assert!(persistence::restore(&wrong, fields.clone()).is_err());
        let mut wrong = template;
        wrong.weather_cycle_ticks += 1;
        assert!(persistence::restore(&wrong, fields).is_err());
    }
}

#[test]
fn weather_wheel_grip_reduces_every_surface_and_special_contact_without_changing_dry_rng() {
    use reverserally_game::physics::{tyres, vehicle};
    let fixture = Fixture::new();
    let initial = fixture.session().world;
    for material in 0..48 {
        for flag in 0..4 {
            let mut dry = initial.clone();
            dry.material.fill(material);
            let mut wet = dry.clone();
            wet.wetness = 1.;
            let mut a = dry.cars[0].clone();
            a.state.set_u32(0x48, 1);
            a.state.raw[1] = 0;
            for wheel in 0..4 {
                a.state.set(0xa4 + wheel * 4, 1.);
                a.state.raw[0xe4 + wheel] = flag;
            }
            let mut b = a.clone();
            vehicle::before_world(&mut a, &mut dry, [false; 4], |_, _| Ok((0, 0.))).unwrap();
            vehicle::before_world(&mut b, &mut wet, [false; 4], |_, _| Ok((0, 0.))).unwrap();
            for wheel in 0..4 {
                assert_eq!(
                    b.state.get(0xa4 + wheel * 4),
                    a.state.get(0xa4 + wheel * 4) * tyres::grip(false, material, flag, 1.)
                );
            }
            assert_eq!(dry.rng.cursor, wet.rng.cursor);
        }
    }
}

#[test]
fn weather_checkpoint_restores_wetting_and_rejects_changed_configuration() {
    use reverserally_game::{
        physics::step,
        weather::{Preset, Rain, StartingWeather, WeatherChoice},
    };
    let fixture = Fixture::new();
    let mut settings = reverserally_game::settings::GameSettings::default();
    settings.game.weather = WeatherChoice {
        preset: StartingWeather::Fixed(Preset::HeavyRain),
        ..WeatherChoice::default()
    };
    reverserally_game::settings::save(&fixture.0.join("settings.json"), &settings).unwrap();
    let session = fixture.session();
    let mut template = session.world.clone();
    let p = [
        template.drawing.size / 256. * 40.5,
        0.,
        template.drawing.size / 256. * 40.5,
    ];
    for _ in 0..1000 {
        template.local_water.dry(0, p, template.wetness, 20., 1., 1);
    }
    let mut world = template.clone();
    for _ in 0..40 {
        let old_global = world.wetness;
        let old_line = world.local_water.sample(0, p, old_global);
        step::advance(&mut world, &[[false; 4]; 2]).unwrap();
        assert!(
            (world.local_water.sample(0, p, world.wetness)
                - old_line
                - (world.wetness - old_global)
                - reverserally_game::local_water::RAIN_REWET_PER_SECOND / 100.)
                .abs()
                < 1e-6
        );
    }
    let fields = persistence::capture(&world);
    let mut restored = persistence::restore(&template, fields.clone()).unwrap();
    reverserally_game::assert_same_fields!(restored, world);
    for _ in 0..40 {
        step::advance(&mut world, &[[false; 4]; 2]).unwrap();
        step::advance(&mut restored, &[[false; 4]; 2]).unwrap();
        reverserally_game::assert_same_fields!(restored, world);
    }
    assert!(world.wetness > template.wetness);
    let mut wrong = template;
    wrong.weather.rain = Rain::Light;
    assert!(persistence::restore(&wrong, fields).is_err());
}

#[test]
fn track_file_records_rank_seven_laps_and_move_cars_dates_without_changing_the_course() {
    use reverserally_game::{
        assets::{sha256, track::Track},
        track_records::{Lap, save},
    };
    let f = Fixture::new();
    let path = f.0.join("test.trk");
    let original = fs::read(&path).unwrap();
    let track = Track::decode(&original).unwrap();
    let end = track.main_end;
    let hash = track.course_sha256();
    let car = fs::read(f.0.join("test.car")).unwrap()[8..8 + 1344].to_vec();
    let old: Vec<_> = (0..7)
        .map(|i| Lap {
            centiseconds: (i + 1) * 100,
            driver: format!("Old {i}"),
            car_definition: car.clone(),
            unix_ms: 1790726400000 + i * 86400000,
        })
        .collect();
    assert!(save(&path, &hash, &old).unwrap().changed);
    let mut before = fs::read(&path).unwrap();
    before.extend_from_slice(b"Opaque original trailer footer, keep every byte");
    fs::write(&path, &before).unwrap();
    let mut new_car = car.clone();
    new_car[..16].fill(0);
    new_car[..6].copy_from_slice(b"ModelB");
    let laps = [Lap {
        centiseconds: 50,
        driver: "  Hännä€😊ABCDEFGHIJK ".into(),
        car_definition: new_car.clone(),
        unix_ms: 1790726400000 + 3723456,
    }];
    let result = save(&path, &hash, &laps).unwrap();
    assert!(result.changed);
    let after = fs::read(&path).unwrap();
    assert_eq!(&after[..end], &original[..end]);
    assert_eq!(&after[end + 9625..], &before[end + 9625..]);
    assert_eq!(after.len(), before.len());
    assert_eq!(Track::decode(&after).unwrap().course_sha256(), hash);
    assert_ne!(sha256(&after), sha256(&before));
    let records = Track::decode(&after).unwrap().records();
    let times: Vec<_> = records
        .slots
        .iter()
        .map(|r| r.as_ref().unwrap().centiseconds)
        .collect();
    assert_eq!(times, [50, 100, 200, 300, 400, 500, 600]);
    let best = records.best().unwrap();
    assert_eq!(best.driver, "Hännä€?ABCDE");
    assert_eq!(best.car_name.as_deref(), Some("ModelB"));
    assert_eq!(best.date.as_deref(), Some("2026-09-30"));
    assert_eq!(&after[end + 105..end + 105 + 1344], &new_car);
    assert_eq!(
        &after[end + 105 + 1344..end + 105 + 2 * 1344],
        &before[end + 105..end + 105 + 1344]
    );
    assert_eq!(
        &after[end + 9513 + 16..end + 9513 + 32],
        &before[end + 9513..end + 9513 + 16]
    );
    let date: Vec<_> = after[end + 9513..end + 9529]
        .as_chunks::<2>()
        .0
        .iter()
        .map(|v| u16::from_le_bytes(*v))
        .collect();
    assert_eq!(date, [2026, 9, 3, 30, 1, 2, 3, 456]);
    assert!(!save(&path, &hash, &laps).unwrap().changed);
    assert_eq!(fs::read(&path).unwrap(), after);
    let tie = [Lap {
        centiseconds: 50,
        driver: "Equal lap".into(),
        car_definition: car.clone(),
        unix_ms: 1790726400001,
    }];
    let result = save(&path, &hash, &tie).unwrap();
    assert_eq!(
        result.records.slots[0].as_ref().unwrap().driver,
        "Hännä€?ABCDE"
    );
    assert_eq!(
        result.records.slots[1].as_ref().unwrap().driver,
        "Equal lap"
    );
    let before = fs::read(&path).unwrap();
    let slower = [Lap {
        centiseconds: 1000,
        driver: "Slow lap".into(),
        car_definition: car.clone(),
        unix_ms: 0,
    }];
    assert!(!save(&path, &hash, &slower).unwrap().changed);
    assert_eq!(fs::read(&path).unwrap(), before);
    assert!(save(&path, &"0".repeat(64), &slower).is_err());
    let bad = [Lap {
        centiseconds: 1,
        driver: "Bad model".into(),
        car_definition: vec![0; 10],
        unix_ms: 0,
    }];
    assert!(save(&path, &hash, &bad).is_err());
    let mut permission = fs::metadata(&path).unwrap().permissions();
    permission.set_readonly(true);
    fs::set_permissions(&path, permission.clone()).unwrap();
    let fast = [Lap {
        centiseconds: 1,
        driver: "Fast lap".into(),
        car_definition: car,
        unix_ms: 0,
    }];
    let rejected = save(&path, &hash, &fast);
    #[expect(
        clippy::permissions_set_readonly_false,
        reason = "restores write access to a test file it made read-only"
    )]
    {
        permission.set_readonly(false);
    }
    fs::set_permissions(&path, permission).unwrap();
    assert!(rejected.is_err());
    assert_eq!(fs::read(&path).unwrap(), before);
}

#[test]
fn track_defaults_without_metadata_use_noon_and_clear_after_manual_overrides() {
    use reverserally_game::{
        lighting::StartTime,
        settings,
        weather::{Atmosphere, Preset, StartingWeather},
    };
    let fixture = Fixture::new();
    let mut config = settings::GameSettings::default();
    config.game.lighting.start_time = StartTime::EVENING.into();
    for (use_time, use_weather) in [(false, false), (true, false), (false, true), (true, true)] {
        config.game.use_track_time = use_time;
        config.game.weather.preset = if use_weather {
            StartingWeather::Default
        } else {
            StartingWeather::Fixed(Preset::Foggy)
        };
        settings::save(&fixture.0.join("settings.json"), &config).unwrap();
        let session = fixture.session();
        assert_eq!(
            session.metadata.lighting.start_time.minutes(),
            if use_time { 720 } else { 1080 }
        );
        assert_eq!(
            session.world.weather.atmosphere,
            Some(if use_weather {
                Atmosphere::Clear
            } else {
                Atmosphere::Foggy
            })
        );
    }
    assert_eq!(
        settings::read(&fixture.0.join("settings.json"))
            .unwrap()
            .game
            .lighting
            .start_time,
        StartTime::EVENING.into()
    );
    assert_eq!(
        settings::read(&fixture.0.join("settings.json"))
            .unwrap()
            .game
            .weather
            .preset,
        StartingWeather::Default
    );
}

#[test]
fn lighting_changes_no_world_state_and_checkpoints_retain_the_captured_clock() {
    use reverserally_game::lighting::{RandomTime, StartTime, StartTimeChoice};
    for time in [
        StartTime::NIGHT.into(),
        StartTimeChoice::Random(RandomTime::Random),
        StartTimeChoice::Random(RandomTime::RandomDay),
    ] {
        check_captured_lighting(time);
    }
}

fn check_captured_lighting(start_time: reverserally_game::lighting::StartTimeChoice) {
    use reverserally_game::{
        lighting::{Lighting, LightingChoice},
        settings,
    };
    let f = Fixture::new();
    let mut day = f.session();
    let mut config = settings::defaults().unwrap();
    config.game.use_track_time = false;
    config.game.lighting = LightingChoice {
        start_time,
        cycle_minutes: 1,
    };
    settings::save(&f.0.join("settings.json"), &config).unwrap();
    let mut night = Session::new(&json!({
        "roster":f.0.join("roster.json"),"track":f.0.join("test.trk"),
        "palette":f.0.join("test.pal"),"settings_file":f.0.join("settings.json"),"no_scenery":true,
        "ai_skill_assignment":day.metadata.ai_skill_assignment
    }), &f.0).unwrap();
    let captured = night.metadata.lighting;
    let time = captured.start_time;
    if start_time
        == reverserally_game::lighting::StartTimeChoice::Random(
            reverserally_game::lighting::RandomTime::RandomDay,
        )
    {
        assert!((480..=1080).contains(&time.minutes()));
    }
    let keys: Value = day
        .world
        .ids
        .iter()
        .enumerate()
        .map(|(slot, id)| (id.clone(), json!([u8::from(slot == 0), 0, 0, 0])))
        .collect();
    for id in 1..=3 {
        request(
            &mut day,
            id,
            "step",
            json!({"controls":vec![keys.clone();100]}),
        )
        .unwrap();
        request(
            &mut night,
            id,
            "step",
            json!({"controls":vec![keys.clone();100]}),
        )
        .unwrap();
        assert_eq!(
            day.checkpoint().unwrap().world,
            night.checkpoint().unwrap().world
        );
    }
    let checkpoint = night.checkpoint().unwrap();
    config.game.lighting = Lighting::default().into();
    settings::save(&f.0.join("settings.json"), &config).unwrap();
    let restored = Session::from_checkpoint(checkpoint.clone(), &json!({})).unwrap();
    assert_eq!(restored.world.tick, 300);
    assert_eq!(restored.metadata.lighting, captured);
    assert_eq!(restored.checkpoint().unwrap().world, checkpoint.world);
    reverserally_game::assert_same_fields!(restored.world, night.world);
    // Missing, random or unknown lighting fields no longer fit a typed
    // checkpoint; an out-of-range cycle still does and must be rejected.
    let mut bad = checkpoint;
    bad.metadata.lighting = Lighting {
        start_time: time,
        cycle_minutes: 61,
    };
    assert!(Session::from_checkpoint(bad, &json!({})).is_err());
}

#[test]
fn unknown_and_retired_launch_options_are_rejected() {
    for (field, message) in [
        ("unknown_option", "Unknown session option"),
        (
            "consumables_settings",
            "Separate consumables settings are unsupported",
        ),
    ] {
        for value in [json!("legacy.json"), Value::Null] {
            let error = Session::new(&json!({(field): value}), std::path::Path::new("."))
                .err()
                .unwrap();
            assert!(error.to_string().contains(message), "{error}");
        }
    }
}

#[test]
fn reverse_course_preserves_assets_and_reverses_routes_grid_and_crew() {
    use reverserally_game::assets::{sha256, track::Track};
    let f = Fixture::new();
    let bytes = fs::read(f.0.join("test.trk")).unwrap();
    let mut track = Track::decode(&bytes).unwrap();
    track.checkpoints = vec![
        [700, 400, 700, 800],
        [400, 700, 800, 700],
        [600, 400, 600, 800],
    ];
    track.pit_line = vec![[400, 500], [500, 600], [650, 500]];
    track.pits = vec![[500, 600, 0], [520, 600, 15708], [540, 600, 50000]];
    track.limiters = vec![[400, 500, 450, 550]];
    for (i, start) in track.objects[..6].iter_mut().enumerate() {
        start.angle = i as u16 * 10000;
        start.auxiliary = i as u8;
    }
    let original = track.clone();
    track.reverse().unwrap();
    assert_eq!(track.raw, bytes);
    assert_eq!(track.land, original.land);
    assert_eq!(track.heights, original.heights);
    assert_eq!(
        track.checkpoints,
        [
            original.checkpoints[1],
            original.checkpoints[0],
            original.checkpoints[2]
        ]
    );
    assert_eq!(
        track.ai_line,
        original.ai_line.into_iter().rev().collect::<Vec<_>>()
    );
    assert_eq!(
        track.pit_line,
        original.pit_line.into_iter().rev().collect::<Vec<_>>()
    );
    assert_eq!(track.limiters, original.limiters);
    assert_eq!(
        track.pits,
        [[500, 600, 31416], [520, 600, 47124], [540, 600, 18584]]
    );
    for (start, source) in track.objects[..6]
        .iter()
        .zip(original.objects[..6].iter().rev())
    {
        assert_eq!(start.x, source.x);
        assert_eq!(start.z, source.z);
        assert_eq!(
            start.angle,
            ((u32::from(source.angle) + 31416) % 62832) as u16
        );
        assert_eq!(start.auxiliary, source.auxiliary);
    }
    assert_eq!(
        track.objects[0].auxiliary, 5,
        "Original #6 becomes reverse #1"
    );
    assert_eq!(
        track.objects[5].auxiliary, 0,
        "Original #1 becomes reverse #6"
    );
    assert_ne!(track.course_sha256(), sha256(&bytes));
    let lap = reverserally_game::track_records::Lap {
        centiseconds: 100,
        driver: "Player".into(),
        car_definition: fs::read(f.0.join("test.car")).unwrap()[8..8 + 1344].to_vec(),
        unix_ms: 1790726400000,
    };
    assert!(
        reverserally_game::track_records::save(
            &f.0.join("test.trk"),
            &track.course_sha256(),
            &[lap]
        )
        .is_err()
    );
    assert!(track.records().slots.iter().all(Option::is_none));
    assert!(track.reverse().is_err());
    assert_eq!(fs::read(f.0.join("test.trk")).unwrap(), bytes);
}

fn fixture_track_with_finish_gate(f: &Fixture) -> Vec<u8> {
    let mut bytes = fs::read(f.0.join("test.trk")).unwrap();
    // Fixture's gate count follows the six starts and empty pit list.
    let gate_offset = 8 + 8 + 4 + 65 * 2 + 2 + 4096 + 2 + 6 * 8 + 1;
    bytes[gate_offset] = 1;
    bytes.splice(
        gate_offset + 1..gate_offset + 1,
        [600u16, 400, 600, 800]
            .into_iter()
            .flat_map(u16::to_le_bytes),
    );
    let end = bytes.len() as u32;
    bytes[4..8].copy_from_slice(&end.to_le_bytes());
    bytes
}

#[test]
fn trk_record_dates_follow_slot_order_and_preserve_missing_invalid_and_reset_records() {
    use reverserally_game::assets::track::Track;
    let fixture = Fixture::new();
    let source = fixture_track_with_finish_gate(&fixture);
    let end = Track::decode(&source).unwrap().main_end;
    let mut bytes = source[..end].to_vec();
    bytes.resize(end + 9625, 0);
    let dates = [
        [2005u16, 10, 6, 15, 7, 22, 31, 174],
        [2024, 2, 4, 29, 0, 0, 0, 0],
        [1900, 2, 0, 29, 0, 0, 0, 0],
        [2000, 2, 0, 29, 0, 0, 0, 0],
        [0; 8],
        [2026, 4, 0, 31, 0, 0, 0, 0],
        [1601, 1, 1, 1, 0, 0, 0, 0],
    ];
    for (slot, date) in dates.into_iter().enumerate() {
        bytes[end + slot * 2..end + slot * 2 + 2]
            .copy_from_slice(&(900u16 + slot as u16).to_le_bytes());
        let name = format!("Driver {slot}");
        let name_start = end + 14 + slot * 13;
        bytes[name_start..name_start + name.len()].copy_from_slice(name.as_bytes());
        let stamp: Vec<_> = date.into_iter().flat_map(u16::to_le_bytes).collect();
        let offset = end + 9513 + slot * 16;
        bytes[offset..offset + 16].copy_from_slice(&stamp);
    }
    let track = Track::decode(&bytes).unwrap();
    let records = track.records();
    let expected = [
        Some("2005-10-15"),
        Some("2024-02-29"),
        None,
        Some("2000-02-29"),
        None,
        None,
        Some("1601-01-01"),
    ];
    for (slot, date) in expected.into_iter().enumerate() {
        let record = records.slots[slot].as_ref().unwrap();
        assert_eq!(record.date.as_deref(), date);
        assert_eq!(record.centiseconds, 900 + slot as u64);
    }
    for size in [105, 9513, 9528] {
        let truncated = Track::decode(&bytes[..end + size]).unwrap().records();
        let record = truncated.best().unwrap();
        assert_eq!(record.driver, "Driver 0");
        assert!(record.date.is_none());
    }
    let first_date_only = Track::decode(&bytes[..end + 9529]).unwrap().records();
    assert_eq!(
        first_date_only.slots[0].as_ref().unwrap().date.as_deref(),
        Some("2005-10-15")
    );
    assert!(first_date_only.slots[1].as_ref().unwrap().date.is_none());
    let cleared = track.cleared_records().unwrap();
    assert_eq!(cleared[end + 105..], bytes[end + 105..]);
    assert!(
        Track::decode(&cleared)
            .unwrap()
            .records()
            .slots
            .iter()
            .all(Option::is_none)
    );
    assert_eq!(track.raw, bytes);
}

#[test]
fn trk_record_car_names_use_embedded_slots_without_a_car_pack_and_ignore_padding() {
    use reverserally_game::assets::track::Track;
    let fixture = Fixture::new();
    let source = fixture_track_with_finish_gate(&fixture);
    let end = Track::decode(&source).unwrap().main_end;
    let mut bytes = source[..end].to_vec();
    bytes.resize(end + 105 + 7 * 1344, 0);
    let car_names: [&[u8]; 7] = [
        b"McLaren",
        b"123456789ABC",
        b"Caf\xe9\tGT",
        b"",
        b"\t\r\n \xa0\xad",
        b"Formula",
        b"Renault",
    ];
    for (slot, name) in car_names.into_iter().enumerate() {
        bytes[end + slot * 2..end + slot * 2 + 2].copy_from_slice(&900u16.to_le_bytes());
        let driver = format!("Driver {slot}");
        let name_start = end + 14 + slot * 13;
        bytes[name_start..name_start + driver.len()].copy_from_slice(driver.as_bytes());
        let offset = end + 105 + slot * 1344;
        bytes[offset..offset + name.len()].copy_from_slice(name);
        bytes[offset + 12..offset + 16].copy_from_slice(b"JUNK");
    }
    fs::remove_file(fixture.0.join("test.car")).unwrap();
    let track = Track::decode(&bytes).unwrap();
    let records = track.records();
    for (slot, name) in [
        Some("McLaren"),
        Some("123456789ABC"),
        Some("Café GT"),
        None,
        None,
        Some("Formula"),
        Some("Renault"),
    ]
    .into_iter()
    .enumerate()
    {
        let record = records.slots[slot].as_ref().unwrap();
        assert_eq!(record.car_name.as_deref(), name);
        assert!(record.date.is_none());
    }
    for size in [105, 117, 105 + 1344 - 1] {
        let records = Track::decode(&bytes[..end + size]).unwrap().records();
        let record = records.best().unwrap();
        assert_eq!(record.driver, "Driver 0");
        assert!(record.car_name.is_none());
    }
    let first_car = Track::decode(&bytes[..end + 105 + 1344]).unwrap().records();
    assert_eq!(
        first_car.slots[0].as_ref().unwrap().car_name.as_deref(),
        Some("McLaren")
    );
    assert!(first_car.slots[1].as_ref().unwrap().car_name.is_none());
    let cleared = track.cleared_records().unwrap();
    assert_eq!(cleared[end + 105..], bytes[end + 105..]);
    assert!(
        Track::decode(&cleared)
            .unwrap()
            .records()
            .slots
            .iter()
            .all(Option::is_none)
    );
    assert_eq!(track.raw, bytes);
}

#[test]
fn embedded_record_models_validate_geometry_without_rejecting_record_metadata() {
    use reverserally_game::assets::track::Track;
    let fixture = Fixture::new();
    let source = fixture_track_with_finish_gate(&fixture);
    let end = Track::decode(&source).unwrap().main_end;
    let pack = fs::read(fixture.0.join("test.car")).unwrap();
    let mut definition = Definition::from_bytes(&pack[8..8 + 1344]).unwrap();
    definition.raw[..16].fill(0);
    definition.raw[..8].copy_from_slice(b"Embedded");
    definition.raw[12..16].fill(0x81);
    definition.raw[0xbc] = 3;
    definition.raw[0xbe] = 3;
    definition.raw[0xc1..0xc4].copy_from_slice(&[0, 1, 2]);
    for (i, point) in [[0., 0., 0.], [1., 0., 0.], [0., 0., 2.]]
        .into_iter()
        .enumerate()
    {
        definition.set_vec(0x180 + i * 12, point);
        definition.set_vec(0x2e8 + i * 12, [0., 1., 0.]);
    }
    let mut bytes = source[..end].to_vec();
    bytes.resize(end + 9625, 0);
    bytes[end..end + 2].copy_from_slice(&900u16.to_le_bytes());
    bytes[end + 14..end + 20].copy_from_slice(b"Winner");
    bytes[end + 105..end + 105 + 1344].copy_from_slice(&definition.raw);
    let decoded = Track::decode(&bytes).unwrap();
    let mut normalized = definition.clone();
    normalized.raw[12..16].fill(0);
    assert_eq!(
        decoded.records().best().unwrap().car_definition.as_deref(),
        Some(&normalized.raw[..])
    );
    assert_eq!(decoded.raw, bytes);
    for corrupt in [0xbc, 0xc1, 0xc0] {
        let mut malformed = bytes.clone();
        malformed[end + 105 + corrupt] = 255;
        let records = Track::decode(&malformed).unwrap().records();
        let record = records.best().unwrap();
        assert_eq!(record.driver, "Winner");
        assert_eq!(record.car_name.as_deref(), Some("Embedded"));
        assert!(record.car_definition.is_none());
    }
    bytes[end + 105 + 0x180..end + 105 + 0x184].copy_from_slice(&f32::NAN.to_le_bytes());
    assert!(
        Track::decode(&bytes)
            .unwrap()
            .records()
            .best()
            .unwrap()
            .car_definition
            .is_none()
    );
}

#[test]
fn track_course_identity_ignores_entire_record_trailer_but_preserves_authored_data_and_direction() {
    use reverserally_game::assets::{sha256, track::Track};
    let f = Fixture::new();
    let source = fixture_track_with_finish_gate(&f);
    let main_end = Track::decode(&source).unwrap().main_end;
    let course = |bytes: &[u8], reverse| {
        let mut track = Track::decode(bytes).unwrap();
        if reverse {
            track.reverse().unwrap();
        }
        track.course_sha256()
    };
    let mut original = source[..main_end].to_vec();
    original.extend([42; 105]);
    original.extend(vec![17; 7 * 1344 + 132]); // Record cars, timestamp and signature.
    assert_ne!(course(&original, false), course(&original, true));
    for reverse in [false, true] {
        let identity = course(&original, reverse);
        for offset in [0, 14, 104, 105, 1448, 9513, original.len() - main_end - 1] {
            let mut changed = original.clone();
            changed[main_end + offset] ^= 255;
            assert_eq!(course(&changed, reverse), identity, "record byte {offset}");
            assert_ne!(sha256(&changed), sha256(&original));
        }
        let cleared = Track::decode(&original).unwrap().cleared_records().unwrap();
        assert_eq!(course(&cleared, reverse), identity);
        assert_eq!(&cleared[..main_end], &original[..main_end]);
        assert_eq!(&cleared[main_end + 105..], &original[main_end + 105..]);
        for offset in [9, main_end - 500] {
            let mut changed = original.clone();
            changed[offset] ^= 1;
            assert_ne!(
                course(&changed, reverse),
                identity,
                "authored byte {offset}"
            );
        }
        // Absent, partial, complete and extended saved-record trailers all
        // describe the same authored course.
        let identity = course(&source[..main_end], reverse);
        for length in [1, 14, 104, 105, 9645, 10000] {
            let mut changed = source[..main_end].to_vec();
            changed.extend(vec![42; length]);
            assert_eq!(course(&changed, reverse), identity);
        }
    }
}

#[test]
fn custom_camera_survives_track_rename_move_full_trailer_update_and_record_reset() {
    use reverserally_game::{
        assets::{records, sha256, track::Track},
        lap_database::cameras,
    };
    let f = Fixture::new();
    let path = f.0.join("test.trk");
    let mut bytes = fixture_track_with_finish_gate(&f);
    bytes.extend([42; 105]);
    bytes.extend(vec![17; 7 * 1344 + 132]);
    fs::write(&path, &bytes).unwrap();
    let mut track = Track::decode(&bytes).unwrap();
    for reverse in [false, true] {
        if reverse {
            track.reverse().unwrap();
        }
        let identity = track.course_sha256();
        let pose = cameras::Pose {
            position: [50., 80., -120.],
            yaw: 0.4,
            pitch: -0.8,
            fov: 1.,
        };
        cameras::save(&f.0.join("rr.sqlite"), &identity, pose).unwrap();
        let moved = f.0.join(format!("moved-{reverse}/renamed.trk"));
        fs::create_dir_all(moved.parent().unwrap()).unwrap();
        fs::copy(&path, &moved).unwrap();
        records::reset(&moved, &sha256(&bytes)).unwrap();
        let mut changed = fs::read(&moved).unwrap();
        let main_end = Track::decode(&changed).unwrap().main_end;
        changed[main_end + 105] ^= 1; // Saved record car.
        changed[main_end + 9513] ^= 1; // Save timestamp.
        *changed.last_mut().unwrap() ^= 1; // Signature.
        fs::write(&moved, &changed).unwrap();
        assert_ne!(sha256(&changed), sha256(&bytes));
        let mut reloaded = Track::decode(&changed).unwrap();
        if reverse {
            reloaded.reverse().unwrap();
        }
        let loaded_id = reloaded.course_sha256();
        assert_eq!(loaded_id, identity);
        assert_eq!(
            cameras::load(&f.0.join("rr.sqlite"), &loaded_id).unwrap(),
            Some(pose)
        );
    }
    assert_eq!(fs::read(&path).unwrap(), bytes);
}

#[test]
fn session_course_identity_survives_record_updates_and_checkpoint_keeps_exact_file_provenance() {
    use reverserally_game::assets::{sha256, track::Track};
    let f = Fixture::new();
    let path = f.0.join("test.trk");
    let original = fs::read(&path).unwrap();
    let before = f.session();
    let mut played = original.clone();
    played.extend(vec![42; 9645]);
    fs::write(&path, &played).unwrap();
    let after = f.session();
    assert_eq!(
        before.metadata.source.track_sha256,
        after.metadata.source.track_sha256
    );
    assert_eq!(
        after.metadata.source.track_sha256,
        Track::decode(&played).unwrap().course_sha256()
    );
    assert_eq!(after.metadata.source.track_file_sha256, sha256(&played));
    assert_ne!(
        before.metadata.source.track_file_sha256,
        after.metadata.source.track_file_sha256
    );
    let checkpoint = after.checkpoint().unwrap();
    let restored = Session::from_checkpoint(checkpoint.clone(), &json!({})).unwrap();
    reverserally_game::assert_same_fields!(after.world, restored.world);
    assert_eq!(checkpoint.track, restored.checkpoint().unwrap().track);
    // A freshly signed checkpoint cannot lie about the embedded file or course.
    for file in [false, true] {
        let mut bad = checkpoint.clone();
        let source = &mut bad.metadata.source;
        let field = if file {
            &mut source.track_file_sha256
        } else {
            &mut source.track_sha256
        };
        *field = "00".repeat(32);
        assert!(Session::from_checkpoint(bad, &json!({})).is_err());
    }
}

#[test]
fn reverse_course_rejects_unusable_grid_without_partial_mutation() {
    use reverserally_game::assets::track::Track;
    let f = Fixture::new();
    for gate in [None, Some([600, 400, 600, 400]), Some([512, 0, 512, 1024])] {
        let mut track = Track::decode(&fs::read(f.0.join("test.trk")).unwrap()).unwrap();
        track.checkpoints = gate.into_iter().collect();
        let before = track.decoded_value();
        assert!(track.reverse().is_err());
        assert_eq!(track.decoded_value(), before);
    }
}

#[test]
fn reverse_diagonal_grid_keeps_authored_coordinates_and_reverses_slot_order() {
    use reverserally_game::assets::track::Track;
    let f = Fixture::new();
    let mut track = Track::decode(&fs::read(f.0.join("test.trk")).unwrap()).unwrap();
    track.checkpoints = vec![[468, 870, 474, 1024], [212, 888, 364, 808]];
    for (start, [x, z]) in track.objects[..6].iter_mut().zip([
        [258, 830],
        [216, 818],
        [232, 776],
        [190, 764],
        [206, 722],
        [164, 710],
    ]) {
        start.x = x;
        start.z = z;
        start.angle = 51666;
    }
    track.reverse().unwrap();
    for (start, [x, z]) in track.objects[..6].iter().zip([
        [164, 710],
        [206, 722],
        [190, 764],
        [232, 776],
        [216, 818],
        [258, 830],
    ]) {
        assert_eq!([start.x, start.z], [x, z]);
        assert_eq!(start.angle, 20250);
    }
    let car = reverserally_game::assets::car::decode_pack(&fs::read(f.0.join("test.car")).unwrap())
        .unwrap()
        .remove(0);
    let participants: Vec<_> = (0..6)
        .map(|i| reverserally_game::physics::world::Participant {
            id: reverserally_game::physics::world::IDS[i].into(),
            car: car.clone(),
            skill: None,
        })
        .collect();
    let mut world = reverserally_game::physics::world::World::construct(
        &track,
        &participants,
        1,
        Default::default(),
        0,
        None,
        false,
    )
    .unwrap();
    for (car, start) in world.cars.iter().zip(&track.objects[..6]) {
        let position = car.state.vec(0x58);
        let scale = f32::from(track.size) / 1024.;
        assert!((position[0] - f32::from(start.x) * scale).abs() < 1e-5);
        assert!((position[2] - f32::from(start.z) * scale).abs() < 1e-5);
    }
    for _ in 0..10 {
        reverserally_game::physics::step::advance(&mut world, &[[false; 4]; 6]).unwrap();
    }
}

#[test]
fn forward_and_reverse_recovery_accept_both_finish_crossing_directions() {
    use reverserally_game::{assets::track::Track, physics::recovery::Recovery};
    let f = Fixture::new();
    let mut track = Track::decode(&fs::read(f.0.join("test.trk")).unwrap()).unwrap();
    track.checkpoints = vec![
        [700, 400, 700, 800],
        [400, 700, 800, 700],
        [600, 400, 600, 800],
    ];
    track.reverse().unwrap();
    let cars = f.session().world.cars;
    let reversed = Recovery::new(&track, [0.; 6], &cars);
    track.reversed = false;
    let forward = Recovery::new(&track, [0.; 6], &cars);
    let scale = f32::from(track.size) / 1024.;
    for (mut recovery, before_x, after_x, direction) in [
        (reversed.clone(), 650., 550., 1),
        (reversed, 550., 650., -1),
        (forward.clone(), 650., 550., 1),
        (forward, 550., 650., -1),
    ] {
        let mut cars = cars.clone();
        recovery.cars[0].next_gate = 2;
        recovery.cars[0].last_gate = Some(1);
        recovery.cars[0].direction = 1;
        let mut before: Vec<_> = cars.iter().map(|car| car.state.vec(0x58)).collect();
        before[0] = [before_x * scale, 0., 512. * scale];
        cars[0]
            .state
            .set_vec(0x58, [after_x * scale, 0., 512. * scale]);
        recovery.observe(1, &before, &cars, &vec![false; cars.len()]);
        assert_eq!(recovery.cars[0].last_gate, Some(2));
        assert_eq!(recovery.cars[0].next_gate, 0);
        assert_eq!(recovery.cars[0].direction, direction);
        recovery.validate_state(cars.len(), 1).unwrap();
    }
}

#[test]
fn reverse_session_restores_complete_world_and_course_from_embedded_checkpoint() {
    let f = Fixture::new();
    let path = f.0.join("test.trk");
    let mut bytes = fs::read(&path).unwrap();
    // Synthetic fixture: the gate count follows the six starts and empty pit list.
    let gate_offset = 8 + 8 + 4 + 65 * 2 + 2 + 4096 + 2 + 6 * 8 + 1;
    let gates: Vec<u8> = [
        [700u16, 400, 700, 800],
        [400, 700, 800, 700],
        [600, 400, 600, 800],
    ]
    .into_iter()
    .flatten()
    .flat_map(u16::to_le_bytes)
    .collect();
    bytes[gate_offset] = 3;
    bytes.splice(gate_offset + 1..gate_offset + 1, gates);
    let end = bytes.len() as u32;
    bytes[4..8].copy_from_slice(&end.to_le_bytes());
    fs::write(&path, &bytes).unwrap();
    let mut config = reverserally_game::settings::GameSettings::default();
    config.game.reverse_track = true;
    fs::write(
        f.0.join("settings.json"),
        serde_json::to_vec(&config).unwrap(),
    )
    .unwrap();
    let options = json!({"roster":f.0.join("roster.json"),"track":path,"palette":f.0.join("test.pal"),"no_scenery":true,"settings_file":f.0.join("settings.json")});
    let mut session = Session::new(&options, &f.0).unwrap();
    let (launch, payload) = session.launch(&json!({"no_scenery":true})).unwrap();
    assert!(session.metadata.launch_options.reverse_track);
    assert_eq!(launch.track.starts[0].raw_position, [552, 512]);
    assert_eq!(
        launch.track.checkpoints,
        [
            [400., 700., 800., 700.],
            [700., 400., 700., 800.],
            [600., 400., 600., 800.]
        ]
    );
    assert_eq!(launch.track.name, "test (Reverse)");
    let keys = json!({"Player":[1,0,0,0], "Jukka da Kre":[0,0,0,0]});
    request(
        &mut session,
        1,
        "step",
        json!({"controls":vec![keys.clone();20]}),
    )
    .unwrap();
    let checkpoint = session.checkpoint().unwrap();
    fs::remove_file(&path).unwrap();
    config.game.reverse_track = false;
    fs::write(
        f.0.join("settings.json"),
        serde_json::to_vec(&config).unwrap(),
    )
    .unwrap();
    let mut restored = Session::from_checkpoint(checkpoint, &json!({})).unwrap();
    reverserally_game::assert_same_fields!(&restored.world, &session.world);
    let (restored_launch, restored_payload) = restored.launch(&json!({"no_scenery":true})).unwrap();
    assert_eq!(restored_launch.track, launch.track);
    assert_eq!(restored_payload, payload);
    request(
        &mut session,
        2,
        "step",
        json!({"controls":vec![keys.clone();40]}),
    )
    .unwrap();
    request(&mut restored, 1, "step", json!({"controls":vec![keys;40]})).unwrap();
    reverserally_game::assert_same_fields!(&restored.world, &session.world);
}

#[test]
fn ai_stall_detector_allows_movement_but_catches_rocking_after_three_seconds() {
    use reverserally_game::physics::recovery::{AI_STUCK_TICKS, stalled_ai};
    let f = Fixture::new();
    let mut world = f.session().world;
    let anchor = world.cars[1].state.vec(0x58);
    for tick in 0..=AI_STUCK_TICKS {
        world.tick = tick;
        // Reversing, rolling and wheels spinning do not imply useful displacement.
        world.cars[1]
            .state
            .set_vec(0x58, [anchor[0] + (tick % 2) as f32, anchor[1], anchor[2]]);
        world.cars[1].state.set_vec(0x64, [10., 0., -10.]);
        world.cars[1].state.set_u32(0xc, (tick % 400) as u32);
        assert_eq!(
            stalled_ai(&mut world),
            if tick == AI_STUCK_TICKS {
                vec![1]
            } else {
                vec![]
            }
        );
        assert!(world.recovery.cars[0].ai_stuck.is_none());
    }
    assert_eq!(world.recovery.cars[1].ai_stuck.as_ref().unwrap().since, 0);
    world.cars[1]
        .state
        .set_vec(0x58, [anchor[0] + 4., anchor[1], anchor[2]]);
    assert!(stalled_ai(&mut world).is_empty());
    assert_eq!(
        world.recovery.cars[1].ai_stuck.as_ref().unwrap().since,
        AI_STUCK_TICKS
    );
    // Steady slow progress keeps resetting the window; no speed cutoff is needed.
    for tick in AI_STUCK_TICKS + 1..=4 * AI_STUCK_TICKS {
        world.tick = tick;
        world.cars[1].state.set_vec(
            0x58,
            [
                anchor[0] + 4. + (tick - AI_STUCK_TICKS) as f32 * 0.02,
                anchor[1],
                anchor[2],
            ],
        );
        assert!(stalled_ai(&mut world).is_empty());
    }
}

#[test]
fn ai_recovery_excludes_finished_cars_service_and_actual_pit_waits() {
    use reverserally_game::physics::{
        pits,
        recovery::{AI_STUCK_TICKS, stalled_ai},
    };
    let f = Fixture::new();
    let mut world = pit_session(&f).world;
    // Classic crews still serialize service and can intentionally hold another car.
    world.pit_traffic = None;
    pits::assign(&mut world.pits[0], 0);
    let slot = 6;
    for (other, car) in world.cars.iter_mut().enumerate() {
        if other != slot {
            car.state.raw[2] = 2;
        }
    }
    let target = world.pits[0].vec(0x16c);
    world.cars[slot].state.set_vec(0x58, target);
    world.cars[slot].state.raw[1] = 3;
    for tick in [0, AI_STUCK_TICKS, 2 * AI_STUCK_TICKS] {
        world.tick = tick;
        assert!(
            stalled_ai(&mut world).is_empty(),
            "Waiting at a crew is intentional"
        );
        assert!(world.recovery.cars[slot].ai_stuck.is_none());
    }
    pits::assign(&mut world.pits[0], slot);
    assert!(
        stalled_ai(&mut world).is_empty(),
        "An owned crew is servicing"
    );
    assert!(world.recovery.cars[slot].ai_stuck.is_none());
    world.pits[0].raw[0] = 6;
    world.cars[slot].state.raw[2] = 2;
    assert!(stalled_ai(&mut world).is_empty());
    assert!(world.recovery.cars[slot].ai_stuck.is_none());
    world.cars[slot].state.raw[2] = 0;
    // A reservation or pit approach alone must not hide an actually stuck car.
    world.cars[slot].state.raw[1] = 3;
    world.cars[slot]
        .state
        .set_vec(0x58, [target[0] + 20., target[1], target[2]]);
    assert!(stalled_ai(&mut world).is_empty());
    world.tick += AI_STUCK_TICKS;
    assert_eq!(stalled_ai(&mut world), [slot]);
    // Recovery gives the AI the complete three-second limiter before watching again.
    reverserally_game::physics::recovery::recover(&mut world, &[slot]).unwrap();
    let until = world.recovery.cars[slot].until.unwrap();
    world.tick = until - 1;
    assert!(stalled_ai(&mut world).is_empty());
    assert!(world.recovery.cars[slot].ai_stuck.is_none());
    world.tick = until;
    assert!(stalled_ai(&mut world).is_empty());
    assert_eq!(
        world.recovery.cars[slot].ai_stuck.as_ref().unwrap().since,
        until
    );
}

#[test]
fn recovery_respects_independent_shared_pit_service() {
    use reverserally_game::physics::{
        pit_traffic::Service,
        pits,
        recovery::{recover, stalled_ai},
    };
    let f = Fixture::new();
    let mut world = pit_session(&f).world;
    for (slot, car) in world.cars.iter_mut().enumerate() {
        car.state.raw[2] = if matches!(slot, 0 | 6) { 0 } else { 2 };
    }
    for slot in [0, 6] {
        let mut record = world.pits[0].clone();
        pits::assign(&mut record, slot);
        world.pit_traffic.as_mut().unwrap().services[slot] = Some(Service { crew: 0, record });
    }
    // A visible crew owner does not determine another car's independent service.
    pits::assign(&mut world.pits[0], 0);
    for tick in [0, 300, 600] {
        world.tick = tick;
        assert!(stalled_ai(&mut world).is_empty());
        assert!(world.recovery.cars[6].ai_stuck.is_none());
    }
    let other = world.pit_traffic.as_ref().unwrap().services[6]
        .clone()
        .unwrap();
    // Off its pit route the car loses its service and its reservation.
    let mut racing = world.clone();
    racing.cars[0].state.raw[1] = 0;
    recover(&mut racing, &[0]).unwrap();
    let traffic = racing.pit_traffic.as_ref().unwrap();
    assert!(traffic.services[0].is_none());
    assert!(traffic.targets[0].is_none());
    // Serviced at crew 0, it is pitting: recovery puts it back in the lane,
    // interrupting the service but keeping its crew.
    assert_eq!(world.cars[0].state.raw[1], 3);
    recover(&mut world, &[0]).unwrap();
    assert_eq!(world.cars[0].state.raw[1], 1);
    let traffic = world.pit_traffic.as_ref().unwrap();
    assert!(traffic.services[0].is_none());
    assert_eq!(traffic.targets[0], Some(0));
    assert_eq!(
        traffic.services[6].as_ref().unwrap().record.raw,
        other.record.raw
    );
    assert_eq!(traffic.targets[6], Some(0));
    assert!(stalled_ai(&mut world).is_empty());
}

#[test]
fn unreleased_ai_cars_do_not_accumulate_stall_time() {
    use reverserally_game::physics::recovery::stalled_ai;
    let f = Fixture::new();
    let mut world = wave_session(&f, 7).world;
    assert!(world.waiting(6));
    for tick in [0, 1000, 2000] {
        world.tick = tick;
        assert!(stalled_ai(&mut world).is_empty());
        assert!(world.recovery.cars[6].ai_stuck.is_none());
    }
    world.start_grid.as_mut().unwrap().released = 7;
    assert!(stalled_ai(&mut world).is_empty());
    assert_eq!(
        world.recovery.cars[6].ai_stuck.as_ref().unwrap().since,
        2000
    );
}

#[test]
fn automatic_ai_recovery_is_opt_in_transactional_and_replays_from_saved_timer() {
    use reverserally_game::physics::recovery::{AI_STUCK_TICKS, AiStuck};
    let f = Fixture::new();
    let mut disabled = f.session();
    let keys = input(&disabled);
    request(&mut disabled, 1, "step", json!({"controls":[keys]})).unwrap();
    assert!(disabled.world.recovery.cars[1].ai_stuck.is_none());
    let mut settings = reverserally_game::settings::GameSettings::default();
    settings.game.recovery = true;
    fs::write(
        f.0.join("settings.json"),
        serde_json::to_vec(&settings).unwrap(),
    )
    .unwrap();
    let mut original = f.session();
    let start = original.world.cars[0].state.vec(0x58);
    let position = [180., 8., 170.];
    original.world.cars[1].state.set_vec(0x58, position);
    original.world.recovery.cars[1].ai_stuck = Some(AiStuck { position, since: 0 });
    original.world.tick = AI_STUCK_TICKS - 1;
    original.tick = AI_STUCK_TICKS - 1;
    let saved = original.checkpoint().unwrap();
    original = Session::from_checkpoint(saved.clone(), &json!({})).unwrap();
    let mut restored = Session::from_checkpoint(saved.clone(), &json!({})).unwrap();
    let mut recorded = Session::from_checkpoint(saved, &json!({})).unwrap();
    let keys = input(&original);
    let ai = original.world.ids[1].clone();
    let before = original.world.fields();
    assert!(
        request(
            &mut original,
            1,
            "step",
            json!({"controls":[keys],"recorded":[{}]})
        )
        .is_err()
    );
    assert_eq!(original.world.fields(), before);
    for id in 2..=3 {
        let result = request(&mut original, id, "step", json!({"controls":[keys]})).unwrap();
        let regener = request(&mut restored, id - 1, "step", json!({"controls":[keys]})).unwrap();
        let playback = request(
            &mut recorded,
            id - 1,
            "step",
            json!({"controls":[keys], "recorded":[result["events"][0]["decisions"]]}),
        )
        .unwrap();
        assert_eq!(result["events"], regener["events"]);
        assert_eq!(result["events"], playback["events"]);
        reverserally_game::assert_same_fields!(original.world, restored.world);
        reverserally_game::assert_same_fields!(original.world, recorded.world);
        if id == 2 {
            assert!(result["events"][0]["auto_recover"].is_null());
        } else {
            assert_eq!(result["events"][0]["auto_recover"], json!([ai]));
            assert_eq!(result["events"][0]["recovery_positions"][&ai], json!(start));
            assert!(result["events"][0]["recover"].is_null());
        }
    }
    assert_eq!(
        original.world.recovery.cars[1].until,
        Some(AI_STUCK_TICKS + 300)
    );
    assert!(original.world.recovery.cars[1].ghost);
    assert!(original.world.recovery.cars[1].ai_stuck.is_none());
    let round_trip = Session::from_checkpoint(original.checkpoint().unwrap(), &json!({})).unwrap();
    reverserally_game::assert_same_fields!(original.world, round_trip.world);
}

#[test]
fn recovery_defaults_off_and_checkpoints_retain_the_captured_option() {
    let f = Fixture::new();
    let mut disabled = f.session();
    assert!(!disabled.metadata.launch_options.recovery);
    let before = disabled.world.fields();
    let keys = input(&disabled);
    let human = disabled.world.ids[0].clone();
    let error = request(
        &mut disabled,
        1,
        "step",
        json!({"controls":[keys], "recover":[human]}),
    )
    .unwrap_err();
    assert!(error.to_string().contains("disabled"));
    assert_eq!(disabled.world.fields(), before);
    request(&mut disabled, 2, "step", json!({"controls":[keys]})).unwrap();
    assert_eq!(disabled.tick, 1);
    let mut settings = reverserally_game::settings::GameSettings::default();
    settings.game.recovery = true;
    fs::write(
        f.0.join("settings.json"),
        serde_json::to_vec(&settings).unwrap(),
    )
    .unwrap();
    let enabled = f.session();
    let checkpoint = enabled.checkpoint().unwrap();
    settings.game.recovery = false;
    fs::write(
        f.0.join("settings.json"),
        serde_json::to_vec(&settings).unwrap(),
    )
    .unwrap();
    let mut resumed = Session::from_checkpoint(checkpoint.clone(), &json!({})).unwrap();
    assert!(resumed.metadata.launch_options.recovery);
    request(
        &mut resumed,
        1,
        "step",
        json!({"controls":[keys], "recover":[human]}),
    )
    .unwrap();
    assert!(resumed.world.recovery.cars[0].ghost);
}

#[test]
fn human_recovery_ghosts_skip_pair_contacts_and_round_trip_complete_world() {
    use reverserally_game::physics::{recovery, step};
    let f = Fixture::new();
    let mut s = f.session();
    let original = s.world.cars[0].clone();
    let consumables = original.state.raw[0xdc..0xe4].to_vec();
    s.world.cars[0].state.set_vec(0x58, [180., 8., 170.]);
    s.world.cars[0].state.set_vec(0x64, [10., -20., 30.]);
    recovery::recover(&mut s.world, &[0]).unwrap();
    assert_eq!(s.world.cars[0].state.vec(0x58), original.state.vec(0x58));
    assert_eq!(s.world.cars[0].state.vec(0x64), [0.; 3]);
    assert_eq!(&s.world.cars[0].state.raw[0xdc..0xe4], &consumables);
    // Even a solid AI sitting directly on the destination must not receive a pair impulse.
    let position = s.world.cars[0].state.vec(0x58);
    s.world.cars[1].state.set_vec(0x58, position);
    let event = step::advance_observed(&mut s.world, &[[false; 4]; 2], None).unwrap();
    assert!(event.contacts.is_empty());
    s.tick = s.world.tick;
    let schema = reverserally_game::recording::Schema::new(&s.world);
    let image = schema.capture(&s.world, &Value::Null).unwrap();
    let observed = schema
        .observe_cached(
            &image,
            &observed_roster(&s.metadata.roster),
            s.tick,
            s.generation,
        )
        .unwrap();
    assert_eq!(
        observed.frame,
        session::observation::Frame::parse(&session::frame(&s.world).unwrap(), &s.world.ids)
            .unwrap()
    );
    let mut resumed = Session::from_checkpoint(s.checkpoint().unwrap(), &json!({})).unwrap();
    reverserally_game::assert_same_fields!(s.world, resumed.world);
    let keys = input(&s);
    request(
        &mut s,
        1,
        "step",
        json!({"controls":vec![keys.clone();300]}),
    )
    .unwrap();
    request(&mut resumed, 1, "step", json!({"controls":vec![keys;300]})).unwrap();
    reverserally_game::assert_same_fields!(s.world, resumed.world);
    assert!(!s.world.recovery.limited(0, s.world.tick));
}

#[test]
fn recovery_requests_are_recorded_and_invalid_batches_roll_back() {
    let f = Fixture::new();
    let mut settings = reverserally_game::settings::GameSettings::default();
    settings.game.recovery = true;
    fs::write(
        f.0.join("settings.json"),
        serde_json::to_vec(&settings).unwrap(),
    )
    .unwrap();
    let mut s = f.session();
    let keys = input(&s);
    let human = s.world.ids[0].clone();
    let ai = s.world.ids[1].clone();
    for (id, recover) in [
        (1, json!([ai])),
        (2, json!(["unknown"])),
        (3, json!([human, human])),
    ] {
        let before = s.world.fields();
        assert!(
            request(
                &mut s,
                id,
                "step",
                json!({"controls":[keys],"recover":recover})
            )
            .is_err()
        );
        assert_eq!(s.world.fields(), before);
    }
    let initial = s.checkpoint().unwrap();
    let response = request(
        &mut s,
        4,
        "step",
        json!({"controls":[keys],"recover":[human]}),
    )
    .unwrap();
    assert_eq!(response["events"][0]["recover"], json!([human]));
    let c = &response["states"][0]["cars"][&human]["consumables"];
    assert_eq!(c["ghost"], true);
    assert_eq!(c["pit_limiter"], true);
    let mut replay = Session::from_checkpoint(initial, &json!({})).unwrap();
    let applied = &response["events"][0];
    let replayed = request(
        &mut replay,
        1,
        "step",
        json!({"controls":[keys],"recover":applied["recover"],"recorded":[applied["decisions"]]}),
    )
    .unwrap();
    assert_eq!(response["events"], replayed["events"]);
    reverserally_game::assert_same_fields!(s.world, replay.world);
}

#[test]
fn recovery_speed_uses_the_pit_limiter_and_expires_after_exactly_300_steps() {
    use reverserally_game::physics::{recovery, step};
    let f = Fixture::new();
    fs::write(
        f.0.join("roster.json"),
        serde_json::to_vec(&json!([{"car":"test.car","car_index":0,"controller":"human"}]))
            .unwrap(),
    )
    .unwrap();
    let mut world = f.session().world;
    recovery::recover(&mut world, &[0]).unwrap();
    let mut pit = world.clone();
    pit.recovery.cars[0].until = None;
    pit.recovery.cars[0].ghost = false;
    pit.cars[0].state.raw[0xd8] = 1;
    for tick in 1..=300 {
        step::advance(&mut world, &[[true, false, false, false]]).unwrap();
        step::advance(&mut pit, &[[true, false, false, false]]).unwrap();
        let mut a = world.cars[0].clone();
        let mut b = pit.cars[0].clone();
        a.state.raw[0xd8] = 0;
        b.state.raw[0xd8] = 0;
        assert_eq!(a, b, "same pit-limited physics at tick {tick}");
        assert_eq!(world.recovery.limited(0, world.tick), tick < 300);
        assert_eq!(world.recovery.cars[0].ghost, tick < 300);
    }
    let recovery_frame = session::frame(&world).unwrap();
    assert_eq!(
        recovery_frame["cars"][&world.ids[0]]["consumables"]["pit_limiter"],
        false
    );
    // Isolate force generation from fixture terrain contacts to check release.
    let mut released_car = world.cars[0].clone();
    let mut limited_car = released_car.clone();
    for car in [&mut released_car, &mut limited_car] {
        car.state.set(0xa0, 18.);
        car.state.set_u32(0xc, 0);
        car.state.raw[3] = 10;
        car.state.set_vec(0x88, [0., 1., 0.]);
    }
    limited_car.state.raw[0xd8] = 1;
    reverserally_game::physics::vehicle::before_world(
        &mut released_car,
        &mut world,
        [true, false, false, false],
        |_, _| unreachable!(),
    )
    .unwrap();
    reverserally_game::physics::vehicle::before_world(
        &mut limited_car,
        &mut pit,
        [true, false, false, false],
        |_, _| unreachable!(),
    )
    .unwrap();
    assert!(released_car.state.get(0xa0) > 15.);
    assert!(limited_car.state.get(0xa0) <= 15.);
}

#[test]
fn debug_edit_preserves_owned_world_and_continues_exactly_from_full_checkpoint() {
    use reverserally_game::physics::math::{add, sqrt, xyz};
    let f = Fixture::new();
    let mut s = f.session();
    let keys = input(&s);
    request(&mut s, 1, "step", json!({"controls":vec![keys.clone();20]})).unwrap();
    let before = s.world.clone();
    let player = s.world.ids[1].clone();
    let response = request(
        &mut s,
        2,
        "debug_edit",
        json!({"player":player,"delta":[2.,3.,4.],"rotation":[0.,0.],"speed":null}),
    )
    .unwrap();
    let observed = session::observation::Frame::parse(&response["state"], &s.world.ids).unwrap();
    assert_eq!(
        observed,
        session::observation::Frame::from_world(&s.world).unwrap()
    );
    let mut translated = before.clone();
    let car = &mut translated.cars[1];
    car.state
        .set_vec(0x58, add(car.state.vec(0x58), [2., 3., 4.]));
    for wheel in 0..4 {
        car.set_point(wheel, add(car.point(wheel), [2., 3., 4.]));
    }
    reverserally_game::assert_same_fields!(s.world, translated);
    let position = s.world.cars[1].state.vec(0x58);
    let distances: Vec<_> = (0..4)
        .map(|i| {
            let point = s.world.cars[1].point(i);
            let relative = std::array::from_fn(|axis| point[axis] - position[axis]);
            xyz(relative, relative)
        })
        .collect();
    request(
        &mut s,
        3,
        "debug_edit",
        json!({"player":player,"delta":[0.,0.,0.],"rotation":[-0.3,1.2],"speed":-12.}),
    )
    .unwrap();
    assert_eq!(s.world.tick, before.tick);
    assert_eq!(s.tick, 20);
    for (i, distance) in distances.iter().enumerate() {
        let point = s.world.cars[1].point(i);
        let relative = std::array::from_fn(|axis| point[axis] - position[axis]);
        assert!((xyz(relative, relative) - distance).abs() < 1e-4);
    }
    let velocity = s.world.cars[1].state.vec(0x64);
    assert!((sqrt(xyz(velocity, velocity)) - 12.).abs() < 1e-5);
    assert!(xyz(velocity, s.world.cars[1].basis(2)) < 0.);
    let edited = s.world.fields();
    translated.cars[1] = s.world.cars[1].clone();
    reverserally_game::assert_same_fields!(s.world, translated);
    // Rejected requests consume their ID, but commit no world changes.
    assert!(
        request(
            &mut s,
            4,
            "debug_edit",
            json!({"player":"missing","delta":[1.,0.,0.],"rotation":[0.,0.],"speed":null})
        )
        .is_err()
    );
    assert!(
        request(
            &mut s,
            5,
            "debug_edit",
            json!({"player":player,"delta":[10001.,0.,0.],"rotation":[0.,0.],"speed":null})
        )
        .is_err()
    );
    assert_eq!(s.world.fields(), edited);
    let mut restored = Session::from_checkpoint(s.checkpoint().unwrap(), &json!({})).unwrap();
    reverserally_game::assert_same_fields!(s.world, restored.world);
    request(&mut s, 6, "step", json!({"controls":vec![keys.clone();25]})).unwrap();
    request(&mut restored, 1, "step", json!({"controls":vec![keys;25]})).unwrap();
    reverserally_game::assert_same_fields!(s.world, restored.world);
}

#[test]
fn debug_world_edge_clamps_leave_room_for_resuming_at_full_speed() {
    let f = Fixture::new();
    for direction in [-1., 1.] {
        let mut s = f.session();
        let keys = input(&s);
        let player = s.world.ids[0].clone();
        let speed = s.world.cars[0].param(0xa8) * direction;
        request(&mut s, 1, "debug_edit", json!({"player":player,"delta":[10000.*direction,0.,10000.*direction],"rotation":[0.,0.],"speed":speed})).unwrap();
        let point = s.world.cars[0].state.vec(0x58);
        assert!(point[0] > 0. && point[0] < s.world.heightmap.size);
        assert!(point[2] > 0. && point[2] < s.world.heightmap.size);
        request(&mut s, 2, "step", json!({"controls":[keys]})).unwrap();
        assert_eq!(s.world.tick, 1);
    }
}
use std::{
    fs,
    path::PathBuf,
    sync::atomic::{AtomicU64, Ordering},
};
#[test]
fn imported_drawing_uses_raster_dimensions_without_resizing_material() {
    use reverserally_game::physics::wheel;
    let f = Fixture::new();
    let mut w = f.session().world;
    w.heightmap.samples.fill(0);
    w.material.fill(2);
    let d = &mut w.drawing;
    d.width = 1024;
    d.rows = 768;
    d.camera = [0., 100., 0.];
    d.depth_axis = [0., -1., 0.];
    d.horizontal = [1., 0., 0.];
    d.vertical = [0., 0., 1.];
    d.scale = 1024.;
    d.aspect = 0.75;
    d.depth_scale = 1.;
    d.base = vec![0; d.width * d.rows].into();
    d.pixels = vec![1; d.width * d.rows].into();
    d.depth = vec![65535; d.width * d.rows].into();
    d.light[2] = 10;
    d.dark[2] = 8;
    let before = w.rng.cursor;
    wheel::draw(&mut w, 32, 32).unwrap();
    let changed: Vec<_> = w
        .drawing
        .base
        .iter()
        .enumerate()
        .filter_map(|(i, &b)| (b == 10).then_some(i))
        .collect();
    assert!(!changed.is_empty());
    assert!(changed.iter().all(|&i| i % 1024 > 512));
    assert_eq!(w.rng.cursor.wrapping_sub(before), changed.len() as u8);
    assert_eq!(w.material.as_slice(), vec![2; 512 * 512]);
    assert_eq!(w.fields()["/drawing/base"].layout, "array:|u1:[768,1024]");
    let d = &mut w.drawing;
    d.pixels.fill(144);
    d.base.fill(144);
    d.depth.fill(97);
    let before = w.rng.cursor;
    wheel::mark(&mut w, [16., 0., 16.], 3, 0.5, 1.).unwrap();
    let changed: Vec<_> = w
        .drawing
        .base
        .iter()
        .enumerate()
        .filter_map(|(i, &b)| (b == 148).then_some(i))
        .collect();
    assert!(!changed.is_empty());
    assert!(changed.iter().all(|&i| i % 1024 > 512 && i / 1024 > 512));
    assert_eq!(w.rng.cursor.wrapping_sub(before), changed.len() as u8);
}

struct Fixture(PathBuf);

#[test]
fn borrowed_snapshot_fields_preserve_sorted_schema_endianness_and_float_bits() {
    use reverserally_game::{physics::fields::Data, recording::Schema};
    let f = Fixture::new();
    let mut s = f.session();
    s.world.cars[0].state.set(0x64, -0.0);
    s.world.drawing.depth[0] = 0x1234;
    s.world.drawing.depth[1] = 0xabcd;
    let views = s.world.field_views();
    assert!(views.windows(2).all(|v| v[0].path < v[1].path));
    for path in [
        "/world/material",
        "/drawing/base",
        "/drawing/pixels",
        "/cars/0",
        "/definitions/0",
    ] {
        assert!(matches!(
            views.iter().find(|v| v.path == path).unwrap().data,
            Data::Borrowed(_) | Data::PagedBytes(_)
        ));
    }
    assert!(matches!(
        views
            .iter()
            .find(|v| v.path == "/drawing/depth")
            .unwrap()
            .data,
        Data::PagedU16(_)
    ));
    let schema = Schema::new(&s.world);
    let image = schema.capture(&s.world, &Value::Null).unwrap();
    let (fields, race) = schema.decode_binary(&image).unwrap();
    assert_eq!(fields, s.world.fields());
    assert!(race.is_null());
    assert_eq!(
        &fields["/drawing/depth"].data[..4],
        &[0x34, 0x12, 0xcd, 0xab]
    );
    assert_eq!(
        &fields["/cars/0"].data[0x64..0x68],
        &(-0.0f32).to_le_bytes()
    );
    let capacity = image.capacity();
    let again = schema.capture_into(&s.world, &Value::Null, image).unwrap();
    assert_eq!(again.capacity(), capacity);
}

#[test]
fn compiled_snapshot_plan_reuses_layout_and_rejects_shape_changes() {
    use reverserally_game::recording::Schema;
    let f = Fixture::new();
    let mut s = f.session();
    s.world.settings.car_collision_damage = -1;
    s.world.drawing.camera[0] = -0.0;
    let schema = Schema::new(&s.world);
    let parsed = Schema::parse(&schema.value()).unwrap();
    for tick in 0..4 {
        s.world.tick = tick;
        s.world.rng.cursor = tick as u8;
        s.world.cars[0].state.set(0x64, tick as f32);
        let image = schema.capture(&s.world, &Value::Null).unwrap();
        assert_eq!(schema.decode_binary(&image).unwrap().0, s.world.fields());
        assert_eq!(image, parsed.capture(&s.world, &Value::Null).unwrap());
    }
    s.world.skills[0] = Some(100);
    assert!(schema.capture(&s.world, &Value::Null).is_err());
    s.world.skills[0] = None;
    s.world.ai_applied[0] = Some((-100, -0.0));
    assert!(schema.capture(&s.world, &Value::Null).is_err());
    let ai_schema = Schema::new(&s.world);
    let image = ai_schema.capture(&s.world, &Value::Null).unwrap();
    assert_eq!(ai_schema.decode_binary(&image).unwrap().0, s.world.fields());
    s.world.ai_racing.push([0.; 3]);
    assert!(ai_schema.capture(&s.world, &Value::Null).is_err());
}

fn moving_cone(gr2: bool) -> ObjectRecord {
    let mut cone = ObjectRecord::default();
    cone.raw[0] = if gr2 { 174 } else { 36 };
    cone.raw[1] = if gr2 { 3 } else { 0 };
    cone.set_vec(16, [1., 0., 0.]);
    cone.raw[28] = 1;
    cone.set(32, if gr2 { 0. } else { 0.001 });
    cone.set(48, if gr2 { 0.48 } else { 0.8 });
    cone
}

#[test]
fn replay_constants_exclude_heights_routes_and_static_objects_but_restore_every_bit() {
    use reverserally_game::{
        physics::terrain::Heightmap,
        recording::{COMPATIBILITY, Reader, Schema, Writer},
    };
    let f = Fixture::new();
    for side in [64, 256] {
        let mut s = f.session();
        let heights = if side == 64 {
            vec![128; 4096]
        } else {
            (0..65536)
                .flat_map(|i| {
                    if i == 0 {
                        (-0.0_f32).to_le_bytes()
                    } else {
                        (i as f32 / 65536.).to_le_bytes()
                    }
                })
                .collect()
        };
        s.world.heightmap = Heightmap::new(&heights, s.world.drawing.size)
            .unwrap()
            .into();
        let base_schema = Schema::new(&s.world);
        let base_bytes = base_schema.capture(&s.world, &Value::Null).unwrap().len();
        let mut objects = s.world.objects.iter().cloned().collect::<Vec<_>>();
        objects.extend((0..1024).map(|_| ObjectRecord::default()));
        let static_slot = objects.len() - 1;
        let moving_slot = objects.len();
        objects.push(moving_cone(side == 256));
        s.world.objects = objects.into();
        let schema = Schema::new(&s.world);
        assert!(schema.fields().iter().all(|(p, _)| !matches!(
            p.as_str(),
            "/drawing/heights"
                | "/world/heights"
                | "/world/ai_racing"
                | "/world/ai_pit"
                | "/definitions/0"
        )));
        let initial = schema.capture(&s.world, &Value::Null).unwrap();
        assert_eq!(
            initial.len(),
            base_bytes + 52,
            "Static scenery must add no per-tick bytes"
        );
        let decoded = schema.decode_binary(&initial).unwrap().0;
        assert_eq!(decoded, s.world.fields());
        let mut at = 0;
        for (path, _) in schema.fields() {
            let len = u32::from_le_bytes(initial[at..at + 4].try_into().unwrap()) as usize;
            if path == "/objects" {
                assert!(len < 1024 * 52);
                assert!(len >= 52);
            }
            at += 4 + len;
        }
        // A saved schema can reconstruct the entire world without external assets.
        let parsed = Schema::parse(&schema.value()).unwrap();
        assert_eq!(parsed.decode_binary(&initial).unwrap().0, decoded);
        let mut changed = s.world.clone();
        changed.objects[moving_slot].set_vec(36, [-0.0, 2., 3.]);
        changed.laps += 1; // Timed-race AI horizons are mutable, unlike route geometry.
        let image = schema.capture(&changed, &Value::Null).unwrap();
        assert_eq!(parsed.decode_binary(&image).unwrap().0, changed.fields());
        let path = f.0.join(format!("constants-{side}.rrr"));
        let mut writer = Writer::new(
            &path,
            json!({"compatibility":COMPATIBILITY,"observation_schema":5,"schema":schema.value()}),
            initial.clone(),
        )
        .unwrap();
        // Cross the seek-keyframe boundary and verify restoration in both directions.
        for tick in 1..=501 {
            changed.tick = tick;
            let captured = writer
                .capture_world(&schema, &changed, &Value::Null)
                .unwrap();
            writer
                .push_prepared(tick, captured, json!({}), true)
                .unwrap();
        }
        writer.finish("completed").unwrap();
        let mut reader = Reader::open_verified(&path).unwrap();
        for tick in [501, 500, 1, 0] {
            reader.seek(tick).unwrap();
            if tick == 0 {
                assert_eq!(reader.image, initial);
            } else {
                changed.tick = tick;
                assert_eq!(
                    reader.schema.decode_binary(&reader.image).unwrap().0,
                    changed.fields()
                );
            }
        }
        let mut bad = s.world.clone();
        bad.heightmap.samples[0] ^= 1;
        assert!(schema.capture(&bad, &Value::Null).is_err());
        let mut bad = s.world.clone();
        bad.objects[static_slot].set(4, 1.);
        assert!(schema.capture(&bad, &Value::Null).is_err());
        let mut bad = s.world.clone();
        bad.ai_racing[0][0] += 1.;
        assert!(schema.capture(&bad, &Value::Null).is_err());
        let mut bad = s.world.clone();
        bad.weather.rain_chance = (bad.weather.rain_chance + 1) % 101;
        assert!(schema.capture(&bad, &Value::Null).is_err());
        let mut bad = s.world.clone();
        bad.local_water.grid.size += 1.;
        assert!(schema.capture(&bad, &Value::Null).is_err());
        let mut bad = s.world.clone();
        bad.objects.push(ObjectRecord::default());
        assert!(schema.capture(&bad, &Value::Null).is_err());
        // A new explicit session schema admits edits; an existing session never loses them silently.
        let edited = Schema::new(&bad);
        assert_eq!(
            edited
                .decode_binary(&edited.capture(&bad, &Value::Null).unwrap())
                .unwrap()
                .0,
            bad.fields()
        );
        let mut malformed = schema.value();
        let duplicate = malformed["constants"][0].clone();
        malformed["constants"]
            .as_array_mut()
            .unwrap()
            .push(duplicate);
        assert!(Schema::parse(&malformed).is_err());
    }
}

#[test]
fn recording_patches_reuse_retained_images_when_race_tail_sizes_change() {
    use reverserally_game::recording::{
        COMPATIBILITY, Reader, Schema, Writer,
        rewind::{Config, History},
    };
    let f = Fixture::new();
    let session = f.session();
    let schema = Schema::new(&session.world);
    let initial = schema.capture(&session.world, &Value::Null).unwrap();
    let path = f.0.join("recycled-capture.rrr");
    let mut writer = Writer::new(
        &path,
        json!({"compatibility": COMPATIBILITY, "observation_schema":5, "schema": schema.value()}),
        initial.clone(),
    )
    .unwrap();
    let mut history = History::new(Config::seconds(1), 0, initial).unwrap();
    let mut pointer = std::ptr::null();
    let mut images = Vec::new();
    for tick in 1..=20 {
        let race = json!({"tick": tick, "tail": "x".repeat((tick % 7) as usize * 97)});
        let full = schema.capture(&session.world, &race).unwrap();
        let captured = writer
            .capture_world(&schema, &session.world, &race)
            .unwrap();
        history.push_prepared(tick, &captured).unwrap();
        if tick > 1 {
            assert_eq!(history.image().as_ptr(), pointer);
        }
        pointer = history.image().as_ptr();
        assert_eq!(history.image(), full);
        assert!(history.memory().total_bytes() <= history.config.max_bytes);
        writer
            .push_prepared(tick, captured, json!({}), true)
            .unwrap();
        images.push(full);
    }
    writer.finish("completed").unwrap();
    let mut reader = Reader::open(&path).unwrap();
    for tick in (1..=20).rev() {
        reader.seek(tick).unwrap();
        history.seek(tick).unwrap();
        assert_eq!(reader.image, images[tick as usize - 1]);
        assert_eq!(history.image(), reader.image);
    }
}

#[test]
fn incremental_terrain_capture_matches_full_images_and_rewinds_across_branches() {
    use reverserally_game::recording::{
        COMPATIBILITY, Reader, Schema, Writer,
        rewind::{Config, History},
    };
    let f = Fixture::new();
    for side in [512, 2048] {
        let mut s = f.session();
        s.world.material = vec![2; side * side].into();
        s.world.drawing.width = side;
        s.world.drawing.rows = side;
        s.world.drawing.base = vec![3; side * side].into();
        s.world.drawing.pixels = vec![3; side * side].into();
        s.world.drawing.depth = vec![65535; side * side].into();
        let schema = Schema::new(&s.world);
        let initial = schema.capture(&s.world, &Value::Null).unwrap();
        let mut history = History::new(
            Config {
                ticks: 30,
                max_bytes: 64 * 1024 * 1024,
            },
            0,
            initial.clone(),
        )
        .unwrap();
        let path = f.0.join(format!("incremental-{side}.rrr"));
        let mut writer = Writer::new(
            &path,
            json!({"compatibility": COMPATIBILITY, "observation_schema":5, "schema": schema.value()}),
            initial.clone(),
        )
        .unwrap();
        let mut images = vec![initial];
        for tick in 1..=8 {
            let old_world = s.world.clone();
            let mut transaction = s.world.clone();
            transaction
                .local_water
                .dry(0, [30. + tick as f32, 0., 30.], 1., 20., 1., 1);
            transaction.local_water.advance_rain(0.5, 1., 1.);
            for i in [0, 4095, 4096, side * side - 1] {
                transaction.material[i] = tick as u8;
                transaction.drawing.base[i] = 9 + tick as u8;
                transaction.drawing.pixels[i] = 19 + tick as u8;
                transaction.drawing.depth[i] = 0x1234 + tick as u16;
            }
            // Failed scratch work cannot change either world or cached history.
            reverserally_game::assert_same_fields!(old_world, s.world);
            s.world = transaction;
            s.world.cars[0].state.set(0x64, -0.0);
            if tick == 4 {
                s.world.drawing.base.fill(7);
            }
            if tick == 5 {
                s.world
                    .drawing
                    .pixels
                    .copy_from_slice(&vec![1; side * side]);
            }
            let race = json!({"tick": tick, "variable": "x".repeat((tick % 3) as usize * 50)});
            let full = schema.capture(&s.world, &race).unwrap();
            let captured = writer.capture_world(&schema, &s.world, &race).unwrap();
            if tick % 2 == 0 {
                history.push_world(tick, &schema, &s.world, &race).unwrap();
            } else {
                history.push_prepared(tick, &captured).unwrap();
            }
            assert_eq!(history.image(), full);
            assert!(history.memory().total_bytes() <= history.config.max_bytes);
            images.push(full);
            writer
                .push_prepared(tick, captured, json!({}), true)
                .unwrap();
        }
        writer.finish("completed").unwrap();
        let mut reader = Reader::open(&path).unwrap();
        for tick in [0, 8, 3, 7, 2] {
            reader.seek(tick).unwrap();
            assert_eq!(reader.image, images[tick as usize]);
            history.seek(tick).unwrap();
            assert_eq!(history.image(), images[tick as usize]);
        }
        history.branch();
        let full = schema.capture(&s.world, &Value::Null).unwrap();
        history
            .push_world(3, &schema, &s.world, &Value::Null)
            .unwrap();
        assert_eq!(history.image(), full);
        history.seek(2).unwrap();
        assert_eq!(history.image(), images[2]);
        // A history too small for cached terrain still captures exactly.
        let mut small = History::new(
            Config {
                ticks: 30,
                max_bytes: full.len() + 65536,
            },
            0,
            full,
        )
        .unwrap();
        for tick in 1..=3 {
            small
                .push_world(tick, &schema, &s.world, &Value::Null)
                .unwrap();
            assert_eq!(small.memory().cache_bytes, 0);
            assert!(small.memory().total_bytes() <= small.config.max_bytes);
        }
    }
}

#[test]
fn tracked_terrain_deltas_match_whole_map_comparison_at_every_tick() {
    let f = Fixture::new();
    let mut s = f.session();
    s.world.material.fill(12);
    request(&mut s, 1, "init", json!({})).unwrap();
    let keys = input(&s);
    for id in 2..=101 {
        let before = s.world.material.clone();
        let result = request(&mut s, id, "step", json!({"controls":[keys]})).unwrap();
        let expected: Vec<_> = s
            .world
            .material
            .iter()
            .zip(before.iter().copied())
            .enumerate()
            .filter_map(|(i, (&after, before))| {
                (after != before).then_some([s.tick, i as u64, u64::from(after)])
            })
            .collect();
        assert_eq!(
            result["terrain"]["changes"],
            json!(expected),
            "tick {}",
            s.tick
        );
    }
}

#[test]
fn wheel_material_changes_match_full_map_for_ruts_and_loose_scattering() {
    use reverserally_game::physics::wheel;
    let f = Fixture::new();
    let mut s = f.session();
    let mut car = s.world.cars[0].clone();
    car.state.set_vec(0x64, [12., 0., 8.]);
    car.state.set(0xa0, 0.);
    car.state.set(0xbc, 10.);
    car.state.set(0xc0, 10.);
    for i in 0..4 {
        car.state.set(0xa4 + i * 4, 1.);
        car.state.raw[0xe4 + i] = 0;
    }
    for kind in [12, 40] {
        s.world.material.fill(kind);
        let mut changed = false;
        for tick in 1..=20 {
            s.world.counters.fill(120);
            for i in 0..4 {
                car.set_point(i, [110. + tick as f32 + i as f32, 0., 110. + i as f32]);
            }
            let before = s.world.material.clone();
            wheel::update(&car, &mut s.world, 20.).unwrap();
            let mut actual = Vec::new();
            s.world.append_material_changes(tick, &mut actual);
            let expected: Vec<_> = s
                .world
                .material
                .iter()
                .zip(before.iter().copied())
                .enumerate()
                .filter_map(|(i, (&after, before))| {
                    (after != before).then_some([tick, i as u64, u64::from(after)])
                })
                .collect();
            changed |= !expected.is_empty();
            assert_eq!(actual, expected, "material {kind}, tick {tick}");
        }
        assert!(changed, "Material {kind} must exercise wheel writes");
    }
}

#[test]
fn lan_two_processes_start_automatically_replicate_exact_worlds_and_verify_replay() {
    lan_process_pair(false, false, false, false);
}

#[test]
fn lan_two_processes_predict_under_delay_and_keep_authoritative_results() {
    lan_process_pair(true, false, false, false);
}

#[test]
fn lan_two_processes_recover_deltas_under_message_loss_and_jitter_at_50hz() {
    lan_process_pair(true, true, false, false);
}

#[test]
fn native_unoccupied_ai_two_processes_predict_and_verify_authoritative_replay() {
    lan_process_pair(true, true, true, true);
}

#[test]
fn lan_two_processes_predict_a_full_grid_and_verify_authoritative_replay() {
    lan_process_pair_assets(true, false, true, reverserally_game::lan::CAR_LIMIT, false);
}

fn lan_process_pair(prediction: bool, stressed: bool, private: bool, host_ai: bool) {
    lan_process_pair_assets(
        prediction,
        stressed,
        private,
        if host_ai { 3 } else { 0 },
        false,
    );
}

/// The address a LAN host reports in its captured console once it listens.
fn hosting_address(log: &str) -> Option<String> {
    log.lines().find_map(|line| {
        // Text follows the address, so a line still being written cannot
        // yield a truncated port.
        let mut words = line.strip_prefix("Hosting ")?.split_whitespace();
        let address = words.next()?;
        words.next()?;
        Some(address.to_owned())
    })
}

#[test]
fn lan_two_processes_download_missing_track_and_car_then_verify_complete_world_replay() {
    lan_process_pair_assets(true, false, true, 0, true);
}

/// `ai_roster` cars, if any: host AI, the guest, then unoccupied places that
/// host AI drives. Otherwise the default host and guest pair.
fn lan_process_pair_assets(
    prediction: bool,
    stressed: bool,
    private: bool,
    ai_roster: usize,
    missing: bool,
) {
    use std::{
        net::TcpListener,
        process::{Command, Stdio},
        time::{Duration, Instant},
    };
    let f = Fixture::with_race_gates(true);
    let host_ai = ai_roster > 0;
    if host_ai {
        let roster: Vec<_> = (0..ai_roster)
            .map(|slot| match slot {
                0 => json!({"car":"test.car","car_index":0,"controller":"ai","skill":80,"name":"Host AI"}),
                1 => json!({"car":"test.car","car_index":0,"controller":"human","name":"Guest"}),
                _ => json!({"car":"test.car","car_index":0,"controller":"human","input_slot":slot,"name":format!("Unoccupied AI {slot}")}),
            })
            .collect();
        fs::write(
            f.0.join("ai-roster.json"),
            serde_json::to_vec(&roster).unwrap(),
        )
        .unwrap();
    }
    fs::write(
        f.0.join("impairment.json"),
        if stressed {
            br#"{"delay_ms":50,"jitter_ms":30,"loss_per_mille":50,"seed":174}"#.as_slice()
        } else {
            br#"{"delay_ms":50,"seed":173}"#.as_slice()
        },
    )
    .unwrap();
    let track = fs::read(f.0.join("test.trk")).unwrap();
    let mut client_track = track.clone();
    let boundary = reverserally_game::assets::track::Track::decode(&track)
        .unwrap()
        .main_end;
    client_track.truncate(boundary);
    client_track.extend_from_slice(&[0; 105]);
    fs::write(f.0.join("client.trk"), client_track).unwrap();
    // A private host advertises its address before it listens, so it needs a
    // free port up front. Other hosts listen on any port and report it.
    let address = if private {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.local_addr().unwrap().to_string()
    } else {
        "127.0.0.1:0".to_owned()
    };
    let keys: Vec<_> = (0..120)
        .map(|tick| {
            [
                // Establish held controls during readiness, before either peer's
                // observed race tick can jump over a short scripted press window.
                u8::from(tick < 70),
                0,
                u8::from(tick < 30),
                0,
            ]
        })
        .collect();
    fs::write(
        f.0.join("client-input.json"),
        serde_json::to_vec(&keys).unwrap(),
    )
    .unwrap();
    let command = |role: &str| {
        let mut c = Command::new(env!("CARGO_BIN_EXE_reverserally-game"));
        if host_ai && role == "host" {
            c.args(["--roster", "ai-roster.json"]);
        } else {
            c.args([
                "--car",
                if missing && role == "client" {
                    "absent/test.car"
                } else {
                    "test.car"
                },
                "--car-index",
                "0",
            ]);
        }
        if missing && role == "client" {
            c.args(["--cars-dir", "absent/cars", "--tracks-dir", "absent/tracks"]);
            c.env_remove("REVERSERALLY_EXTERNAL_ASSETS");
        }
        if private && role == "host" {
            c.args([
                "--lan-private",
                "--lan-advertise",
                &address,
                "--lan-invite-out",
                "invitation.txt",
            ]);
        }
        c.args(["--lan-hz", if stressed { "50" } else { "30" }]);
        c.args(["--settings", "settings.json"]);
        if prediction {
            c.args(["--lan-impairment", "impairment.json"]);
            if role == "client" {
                c.arg("--lan-predict");
            }
        }
        c.current_dir(&f.0)
            .args([
                "--mode",
                "headless",
                "--track",
                if role == "client" && missing {
                    "absent/test.trk"
                } else if role == "client" {
                    "client.trk"
                } else {
                    "test.trk"
                },
                "--palette",
                "test.pal",
                "--no-scenery",
                "--data-dir",
                role,
                "--mp-report",
            ])
            .arg(format!("{role}-report"))
            .stdout(Stdio::from(
                fs::File::create(f.0.join(format!("{role}.stdout"))).unwrap(),
            ))
            .stderr(Stdio::from(
                fs::File::create(f.0.join(format!("{role}.stderr"))).unwrap(),
            ));
        c
    };
    let mut host = command("host")
        .args([
            "--lan-host",
            &address,
            "--ticks",
            "120",
            "--out",
            "host-history",
        ])
        .spawn()
        .unwrap();
    let start = Instant::now();
    while if private {
        !fs::read_to_string(f.0.join("invitation.txt")).is_ok_and(|s| {
            s.parse::<reverserally_game::lan::private::Endpoint>()
                .is_ok()
        })
    } else {
        !fs::read_to_string(f.0.join("host.stderr"))
            .is_ok_and(|log| hosting_address(&log).is_some())
    } {
        if host.try_wait().unwrap().is_some() || start.elapsed() > Duration::from_secs(20) {
            let _ = host.kill();
            let _ = host.wait();
            panic!(
                "LAN host did not listen: {}",
                fs::read_to_string(f.0.join("host.stderr")).unwrap()
            );
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    let join = if private {
        fs::read_to_string(f.0.join("invitation.txt")).unwrap()
    } else {
        hosting_address(&fs::read_to_string(f.0.join("host.stderr")).unwrap()).unwrap()
    };
    let mut client = command("client")
        .args(["--lan-join", &join, "--lan-script", "client-input.json"])
        .spawn()
        .unwrap();
    let deadline = Instant::now();
    loop {
        if host.try_wait().unwrap().is_some() && client.try_wait().unwrap().is_some() {
            break;
        }
        if deadline.elapsed() > Duration::from_secs(25) {
            let _ = host.kill();
            let _ = client.kill();
            let _ = host.wait();
            let _ = client.wait();
            panic!(
                "LAN processes did not terminate; host: {}\nclient: {}",
                fs::read_to_string(f.0.join("host.stderr")).unwrap(),
                fs::read_to_string(f.0.join("client.stderr")).unwrap(),
            );
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    let host_status = host.wait().unwrap();
    let client_status = client.wait().unwrap();
    assert!(!private || !f.0.join("invitation.txt").exists());
    assert!(
        host_status.success() && client_status.success(),
        "host ({host_status}): {}\nclient ({client_status}): {}",
        fs::read_to_string(f.0.join("host.stderr")).unwrap(),
        fs::read_to_string(f.0.join("client.stderr")).unwrap()
    );
    if missing {
        for (kind, source) in [("tracks", "test.trk"), ("cars", "test.car")] {
            let cached: Vec<_> =
                fs::read_dir(f.0.join("client/assets").join(kind).join("[Multiplayer]"))
                    .unwrap()
                    .map(|entry| entry.unwrap().path())
                    .collect();
            assert_eq!(cached.len(), 1);
            assert_eq!(
                fs::read(&cached[0]).unwrap(),
                fs::read(f.0.join(source)).unwrap()
            );
        }
    }
    let manifest: Value =
        serde_json::from_slice(&fs::read(f.0.join("host-history/manifest.json")).unwrap()).unwrap();
    assert_eq!(
        manifest["physics"]["launch_options"]["extended_starting_grid"], true,
        "Multiplayer must override the default offline grid option"
    );
    let settings: Value =
        serde_json::from_slice(&fs::read(f.0.join("settings.json")).unwrap()).unwrap();
    assert_eq!(
        settings["game"]["extended_starting_grid"], false,
        "Hosting changed the offline preference"
    );
    let trace = |role| -> Vec<Value> {
        fs::read_to_string(f.0.join(format!("{role}-report/trace.jsonl")))
            .unwrap()
            .lines()
            .map(|s| serde_json::from_str(s).unwrap())
            .collect()
    };
    let host = trace("host");
    let client = trace("client");
    let phases: Vec<_> = client
        .iter()
        .filter(|v| v["event"] == "session_state")
        .map(|v| v["phase"].as_str().unwrap())
        .collect();
    assert_eq!(phases, ["Ready", "Countdown", "Racing", "Results"]);
    assert!(
        client
            .iter()
            .any(|v| v["event"] == "snapshot" && v["baseline"].is_u64()),
        "No acknowledged delta delivered"
    );
    assert!(
        client
            .iter()
            .any(|v| v["event"] == "snapshot" && v["baseline"].is_null()),
        "Initial full snapshot did not arrive"
    );
    if prediction {
        assert!(client.iter().any(|v| v["event"] == "reconcile" && v["replayed"].as_u64().is_some_and(|n| n > 0)));
        let terminal = client
            .iter()
            .rev()
            .find(|v| v["event"] == "reconcile")
            .unwrap();
        assert_eq!(terminal["replayed"], 0);
        assert_eq!(terminal["predicted_tick"], 120);
    }
    assert_eq!(host.iter().filter(|v| v["event"] == "applied").count(), 120);
    if host_ai {
        assert!(
            host.iter()
                .filter(|v| v["event"] == "applied")
                .all(|v| v["inputs"][0] == json!([0, 0, 0, 0])
                    && v["inputs"].as_array().unwrap().len() == ai_roster)
        );
        let events: Vec<Value> =
            fs::read_to_string(f.0.join("host-history/applied-controls.jsonl"))
                .unwrap()
                .lines()
                .map(|line| serde_json::from_str(line).unwrap())
                .collect();
        assert!(
            events.iter().any(|v| v["decisions"]
                .as_object()
                .unwrap()
                .values()
                .any(|d| !d.is_null())),
            "Native AI decisions were not recorded"
        );
        assert!(
            events.iter().all(|v| !v["context"].is_null()),
            "AI race context missing"
        );
    }
    assert!(
        host.iter()
            .any(|v| v["event"] == "applied" && v["inputs"][1][0] == 1)
    );
    // Controls may legitimately expire during countdown. Readiness must admit
    // the script, while the separate applied checks below require actual driving.
    assert!(
        host.iter().any(|v| v["event"] == "input"
            && v["accepted"] == true
            && v["host_tick"] == 0
            && v["message"]["keys"] == json!([1, 0, 1, 0])),
        "Scripted controls were not admitted before racing"
    );
    let pressed = host
        .iter()
        .position(|v| v["event"] == "applied" && v["inputs"][1] == json!([1, 0, 1, 0]))
        .expect("Steering press never applied");
    assert!(
        host.iter()
            .skip(pressed + 1)
            .any(|v| v["event"] == "applied" && v["inputs"][1] == json!([0, 0, 0, 0])),
        "Scripted release never applied"
    );
    let mut previous_tick = 0;
    let mut received = 0;
    for snapshot in client.iter().filter(|v| v["event"] == "snapshot") {
        let sent = host
            .iter()
            .find(|v| v["event"] == "sent_snapshot" && v["sequence"] == snapshot["sequence"])
            .expect("Client received unsent snapshot");
        assert_eq!(sent["tick"], snapshot["tick"]);
        assert_eq!(
            sent["sha256"], snapshot["sha256"],
            "Wire changed the full world/race image"
        );
        let tick = snapshot["tick"].as_u64().unwrap();
        let acknowledged = snapshot["acknowledged"].as_u64().unwrap();
        if acknowledged > 0 {
            assert!(
                host.iter().any(|event| event["event"] == "applied"
                    && event["sequences"][0]["sequence"] == acknowledged
                    && event["tick"].as_u64().is_some_and(|applied| applied < tick)),
                "Snapshot acknowledged an input before any completed host tick used it"
            );
        }
        assert!(tick >= previous_tick);
        previous_tick = tick;
        received += 1;
    }
    assert!(received > 2);
    assert_eq!(previous_tick, 120);
    for role in ["host", "client"] {
        let report: Value = serde_json::from_slice(
            &fs::read(f.0.join(format!("{role}-report/report.json"))).unwrap(),
        )
        .unwrap();
        assert_eq!(
            report["results_acknowledged"], true,
            "{role} results were not acknowledged"
        );
        assert!(
            report["error"].is_null(),
            "{role} reported an endpoint error: {report}"
        );
    }
    assert_eq!(
        host.iter().rev().find(|v| v["event"] == "results").unwrap()["race"],
        client
            .iter()
            .rev()
            .find(|v| v["event"] == "results")
            .unwrap()["race"]
    );
    let replay = Command::new(env!("CARGO_BIN_EXE_reverserally-game"))
        .current_dir(&f.0)
        .args(["--replay", "host-history"])
        .output()
        .unwrap();
    assert!(
        replay.status.success(),
        "Applied-input reference failed: {}",
        String::from_utf8_lossy(&replay.stderr)
    );
}

#[test]
fn weather_lan_prediction_restores_complete_world_replays_only_pending_and_bounds_outages() {
    use reverserally_game::{
        lan::prediction::{Authority, MAX_PENDING, Prediction},
        recording::Schema,
        session::{observation::MAX_PLAYERS, transport::StepRequest},
    };
    let f = Fixture::new();
    fs::write(
        f.0.join("roster.json"),
        serde_json::to_vec(&json!([
            {"car":"test.car","car_index":0,"controller":"human"},
            {"car":"test.car","car_index":0,"controller":"human"}
        ]))
        .unwrap(),
    )
    .unwrap();
    let mut config = reverserally_game::settings::GameSettings::default();
    config
        .game
        .weather
        .set_preset(reverserally_game::weather::Preset::HeavyRain);
    reverserally_game::settings::save(&f.0.join("settings.json"), &config).unwrap();
    let mut host = f.session();
    for _ in 0..100 {
        host.world
            .local_water
            .dry(0, [30., 0., 30.], 0.5, 20., 1., 1);
    }
    assert!(host.world.local_water.cells.iter().any(|b| *b != 0));
    let step = |s: &mut Session, local: [u8; 4], remote: [u8; 4]| {
        let mut input = [[0; 4]; MAX_PLAYERS];
        input[0] = remote;
        input[1] = local;
        s.step_native(StepRequest {
            id: s.tick + 1,
            tick: s.tick,
            generation: 0,
            controls: &[input],
            race_context: None,
            recover: &[],
        })
        .unwrap()
    };
    let steering = [75, 12, 37, 0].map(reverserally_game::physics::controls::encode);
    let remote_throttle = [49, 0, 0, 0].map(reverserally_game::physics::controls::encode);
    step(&mut host, [0; 4], [0; 4]);
    let schema = Schema::new(&host.world);
    let image = schema.capture(&host.world, &Value::Null).unwrap();
    let admitted = Session::from_checkpoint(host.checkpoint().unwrap(), &json!({})).unwrap();
    let mut prediction = Prediction::new(admitted, 1).unwrap();
    let observe = |s: &Session| session::observation::Frame::from_world(&s.world).unwrap();
    assert_eq!(prediction.frame(), observe(&host));
    assert_eq!(prediction.previous_frame(), prediction.frame());
    assert!(!prediction.predict(1, [0; 4]).unwrap());
    assert_eq!(prediction.frame(), observe(&host));
    prediction
        .reconcile(
            &schema,
            &image,
            None,
            Authority {
                tick: 1,
                acknowledged: 0,
                controls: vec![remote_throttle, [0; 4]],
                racing: true,
                start_lead: 0,
            },
        )
        .unwrap();
    let mut expected = host.fork_recorded(&schema, &image).unwrap();
    assert_eq!(prediction.frame(), observe(&expected));
    for sequence in 1..=10 {
        let keys = if sequence > 4 { steering } else { [1, 0, 0, 0] };
        let before = observe(&expected);
        assert!(prediction.predict(sequence + 1, keys).unwrap());
        step(&mut expected, keys, remote_throttle);
        assert_eq!(prediction.previous_frame(), before);
        assert_eq!(prediction.frame(), observe(&expected));
    }
    assert_eq!(
        schema.capture(prediction.world(), &Value::Null).unwrap(),
        schema.capture(&expected.world, &Value::Null).unwrap()
    );
    // Host applies a different remote control and acknowledges only the first four commands.
    for _ in 0..4 {
        step(&mut host, [1, 0, 0, 0], [0, 1, 0, 0]);
    }
    let corrected = schema.capture(&host.world, &Value::Null).unwrap();
    assert_eq!(
        prediction
            .reconcile(
                &schema,
                &corrected,
                None,
                Authority {
                    tick: 5,
                    acknowledged: 5,
                    controls: vec![[0, 1, 0, 0], [0; 4]],
                    racing: true,
                    start_lead: 0
                }
            )
            .unwrap(),
        6
    );
    let mut expected = host.fork_recorded(&schema, &corrected).unwrap();
    for _ in 5..=10 {
        let before = observe(&expected);
        step(&mut expected, steering, [0, 1, 0, 0]);
        if expected.world.tick == prediction.world().tick {
            assert_eq!(prediction.previous_frame(), before);
        }
    }
    assert_eq!(prediction.frame(), observe(&expected));
    assert_eq!(
        schema.capture(prediction.world(), &Value::Null).unwrap(),
        schema.capture(&expected.world, &Value::Null).unwrap()
    );
    for sequence in 11..=54 {
        assert!(prediction.predict(sequence + 1, [1, 0, 0, 0]).unwrap());
        let remote = if expected.tick < 25 {
            [0, 1, 0, 0]
        } else {
            [0; 4]
        };
        step(&mut expected, [1, 0, 0, 0], remote);
    }
    assert_eq!(
        schema.capture(prediction.world(), &Value::Null).unwrap(),
        schema.capture(&expected.world, &Value::Null).unwrap()
    );
    assert_eq!(prediction.pending(), MAX_PENDING);
    assert_eq!(prediction.interpolation_alpha(0.2), 1.);
    assert_eq!(prediction.interpolation_alpha(0.9), 1.);
    let held = schema.capture(prediction.world(), &Value::Null).unwrap();
    let held_frame = prediction.frame();
    let held_previous = prediction.previous_frame();
    assert!(!prediction.predict(56, [1, 0, 0, 0]).unwrap());
    assert_eq!(prediction.frame(), observe(&expected));
    assert_eq!(prediction.previous_frame(), held_previous);
    assert_eq!(
        schema.capture(prediction.world(), &Value::Null).unwrap(),
        held
    );
    assert!(
        prediction
            .reconcile(
                &schema,
                &corrected,
                None,
                Authority {
                    tick: 5,
                    acknowledged: 3,
                    controls: vec![[0; 4], [0; 4]],
                    racing: true,
                    start_lead: 0
                }
            )
            .is_err()
    );
    assert!(
        prediction
            .reconcile(
                &schema,
                &corrected,
                None,
                Authority {
                    tick: 6,
                    acknowledged: 55,
                    controls: vec![[0; 4], [0; 4]],
                    racing: true,
                    start_lead: 0
                }
            )
            .is_err()
    );
    assert_eq!(prediction.frame(), held_frame);
    assert_eq!(prediction.previous_frame(), held_previous);
    prediction
        .reconcile(
            &schema,
            &corrected,
            None,
            Authority {
                tick: 5,
                acknowledged: 55,
                controls: vec![[0; 4], [0; 4]],
                racing: false,
                start_lead: 0,
            },
        )
        .unwrap();
    assert_eq!(prediction.pending(), 0);
    assert!(!prediction.active());
    assert_eq!(prediction.frame(), observe(&host));
    assert_eq!(prediction.previous_frame(), prediction.frame());
    assert_eq!(
        schema.capture(prediction.world(), &Value::Null).unwrap(),
        corrected
    );
}

#[test]
fn lan_prediction_keeps_time_when_host_holds_or_supersedes_commands() {
    use reverserally_game::{
        lan::prediction::{Authority, MAX_PENDING, Prediction},
        recording::Schema,
        session::{observation::MAX_PLAYERS, transport::StepRequest},
    };
    let f = Fixture::new();
    fs::write(
        f.0.join("roster.json"),
        serde_json::to_vec(&json!([
            {"car":"test.car","car_index":0,"controller":"human"},
            {"car":"test.car","car_index":0,"controller":"human"}
        ]))
        .unwrap(),
    )
    .unwrap();
    let mut host = f.session();
    let step = |session: &mut Session| {
        let mut controls = [[0; 4]; MAX_PLAYERS];
        controls[1] = [1, 0, 0, 0];
        session
            .step_native(StepRequest {
                id: session.tick + 1,
                tick: session.tick,
                generation: 0,
                controls: &[controls],
                race_context: None,
                recover: &[],
            })
            .unwrap();
    };
    step(&mut host);
    let schema = Schema::new(&host.world);
    let mut prediction = Prediction::new(
        Session::from_checkpoint(host.checkpoint().unwrap(), &json!({})).unwrap(),
        1,
    )
    .unwrap();
    let authority = |tick, acknowledged, start_lead| Authority {
        tick,
        acknowledged,
        controls: vec![[0; 4], [0; 4]],
        racing: true,
        start_lead,
    };
    prediction
        .reconcile(
            &schema,
            &schema.capture(&host.world, &Value::Null).unwrap(),
            None,
            authority(host.world.tick, 624, 0),
        )
        .unwrap();
    for sequence in 625..=640 {
        assert!(prediction.predict(sequence, [1, 0, 0, 0]).unwrap());
    }
    let mut sequence = 640;
    // The first two acknowledgement patterns reproduce the Windows trace:
    // four host ticks consume nine commands, then four ticks reuse one command.
    // All controls are identical, so the complete speculative world should be
    // unchanged by a restore at the same presentation time, regardless of ack.
    for acknowledged in [633, 633, 642, 642, 646, 651] {
        for _ in 0..4 {
            step(&mut host);
            sequence += 1;
            assert!(prediction.predict(sequence, [1, 0, 0, 0]).unwrap());
        }
        let before = schema.capture(prediction.world(), &Value::Null).unwrap();
        let before_tick = prediction.world().tick;
        let previous = prediction.previous_frame();
        assert_eq!(
            prediction
                .reconcile(
                    &schema,
                    &schema.capture(&host.world, &Value::Null).unwrap(),
                    None,
                    authority(host.world.tick, acknowledged, 40)
                )
                .unwrap(),
            16
        );
        assert_eq!(prediction.world().tick, before_tick);
        assert_eq!(prediction.previous_frame(), previous);
        assert_eq!(
            schema.capture(prediction.world(), &Value::Null).unwrap(),
            before
        );
    }
    // A command that was already acknowledged can remain held while the local
    // clock advances. Stop at the authority-relative horizon, not at ack age.
    while prediction.pending() < MAX_PENDING {
        sequence += 1;
        assert!(prediction.predict(sequence, [1, 0, 0, 0]).unwrap());
    }
    let held_tick = prediction.world().tick;
    sequence += 1;
    assert!(!prediction.predict(sequence, [1, 0, 0, 0]).unwrap());
    assert_eq!(prediction.world().tick, held_tick);
    for _ in 0..4 {
        step(&mut host);
    }
    prediction
        .reconcile(
            &schema,
            &schema.capture(&host.world, &Value::Null).unwrap(),
            None,
            authority(host.world.tick, 651, 0),
        )
        .unwrap();
    assert_eq!(prediction.world().tick, held_tick);
    sequence += 1;
    assert!(prediction.predict(sequence, [1, 0, 0, 0]).unwrap());
}

struct PredictionHost {
    session: Session,
    schema: reverserally_game::recording::Schema,
    keys: [u8; 4],
}

impl PredictionHost {
    fn start() -> (Self, reverserally_game::lan::prediction::Prediction) {
        use reverserally_game::{lan::prediction::Prediction, recording::Schema};
        let f = Fixture::new();
        fs::write(
            f.0.join("roster.json"),
            serde_json::to_vec(&json!([
                {"car":"test.car","car_index":0,"controller":"human"},
                {"car":"test.car","car_index":0,"controller":"human"}
            ]))
            .unwrap(),
        )
        .unwrap();
        let session = f.session();
        let mut host = Self {
            schema: Schema::new(&session.world),
            session,
            keys: [0; 4],
        };
        host.step([0; 4]);
        let guest =
            Session::from_checkpoint(host.session.checkpoint().unwrap(), &json!({})).unwrap();
        let mut prediction = Prediction::new(guest, 1).unwrap();
        assert_eq!(host.restore(&mut prediction, 0, 0), 0);
        (host, prediction)
    }

    fn step(&mut self, keys: [u8; 4]) {
        use reverserally_game::session::{observation::MAX_PLAYERS, transport::StepRequest};
        self.keys = keys;
        let session = &mut self.session;
        let mut controls = [[0; 4]; MAX_PLAYERS];
        controls[1] = keys;
        session
            .step_native(StepRequest {
                id: session.tick + 1,
                tick: session.tick,
                generation: 0,
                controls: &[controls],
                race_context: None,
                recover: &[],
            })
            .unwrap();
    }

    fn restore(
        &self,
        prediction: &mut reverserally_game::lan::prediction::Prediction,
        acknowledged: u64,
        start_lead: usize,
    ) -> usize {
        use reverserally_game::lan::prediction::Authority;
        let world = &self.session.world;
        prediction
            .reconcile(
                &self.schema,
                &self.schema.capture(world, &Value::Null).unwrap(),
                None,
                Authority {
                    tick: world.tick,
                    acknowledged,
                    controls: vec![[0; 4], self.keys],
                    racing: true,
                    start_lead,
                },
            )
            .unwrap()
    }
}

#[test]
fn lan_prediction_recovers_the_command_clock_and_steering_after_a_snapshot_backlog() {
    use reverserally_game::lan::prediction::MAX_PENDING;
    let (mut host, mut prediction) = PredictionHost::start();
    // Ten commands, including a one-tick steering tap, arrive while the
    // speculative world is frozen. The host still receives them normally.
    let keys = |sequence: u64| [1, 0, u8::from(sequence == 54), u8::from(sequence >= 58)];
    for sequence in 1..=60 {
        assert_eq!(
            prediction.predict(sequence, keys(sequence)).unwrap(),
            sequence <= 50
        );
    }
    assert_eq!(prediction.pending(), MAX_PENDING);
    for sequence in 1..=48 {
        host.step(keys(sequence));
        if sequence == 5 {
            // A partially drained queue still cannot advance past the bound.
            assert_eq!(host.restore(&mut prediction, 5, 50), MAX_PENDING);
        }
    }
    assert_eq!(host.restore(&mut prediction, 48, 12), 12);
    for sequence in 49..=60 {
        host.step(keys(sequence));
    }
    reverserally_game::assert_same_fields!(prediction.world(), host.session.world);
    assert!(prediction.predict(61, [1, 0, 1, 0]).unwrap());
    host.step([1, 0, 1, 0]);
    reverserally_game::assert_same_fields!(prediction.world(), host.session.world);
}

#[test]
fn lan_prediction_never_backdates_an_evicted_steering_tap() {
    use reverserally_game::lan::prediction::MAX_PENDING;
    let (mut host, mut prediction) = PredictionHost::start();
    // The tap is the last command evicted. The queue now holds 61..=110.
    let keys = |sequence| [1, 0, u8::from(sequence == 60), 0];
    for sequence in 1..=110 {
        prediction.predict(sequence, keys(sequence)).unwrap();
    }
    for sequence in 1..=5 {
        host.step(keys(sequence));
    }
    // The first replay ends before the tap. The next one crosses it once.
    for acknowledged in [5, 55] {
        assert_eq!(host.restore(&mut prediction, acknowledged, 50), MAX_PENDING);
        for sequence in acknowledged + 1..=acknowledged + 50 {
            host.step(keys(sequence));
        }
        reverserally_game::assert_same_fields!(prediction.world(), host.session.world);
    }
}

#[test]
fn lan_prediction_sheds_excess_lead_after_a_host_stall() {
    use reverserally_game::lan::prediction::MAX_PENDING;
    // The stale update can advance partway or all the way to the command clock.
    for (stale_tick, replayed) in [(39, MAX_PENDING), (55, 46)] {
        let (mut host, mut prediction) = PredictionHost::start();
        let keys = |sequence| [1, 0, u8::from(sequence == 98), u8::from(sequence >= 103)];
        for sequence in 1..=100 {
            prediction.predict(sequence, keys(sequence)).unwrap();
        }
        for sequence in 1..stale_tick {
            host.step(keys(sequence));
        }
        assert_eq!(host.restore(&mut prediction, stale_tick - 5, 50), replayed);
        // The host discarded time, then resumed with an 80 ms input echo.
        for sequence in 101..=104 {
            prediction.predict(sequence, keys(sequence)).unwrap();
        }
        for _ in 0..8 {
            host.step(keys(96));
        }
        assert_eq!(host.restore(&mut prediction, 96, 8), 8);
        for sequence in 97..=104 {
            host.step(keys(sequence));
        }
        reverserally_game::assert_same_fields!(prediction.world(), host.session.world);
        for sequence in 105..=112 {
            assert!(prediction.predict(sequence, keys(sequence)).unwrap());
        }
        // Once recovered, normal echo variation must leave the clock alone.
        assert_eq!(host.restore(&mut prediction, 106, 6), 8);
        for sequence in 105..=112 {
            host.step(keys(sequence));
        }
        reverserally_game::assert_same_fields!(prediction.world(), host.session.world);
    }
}

#[test]
fn network_projection_retains_rng_dependencies_and_restores_the_complete_world() {
    use reverserally_game::{
        lan::{
            prediction::{Authority, Prediction},
            state::State,
        },
        physics::{
            records::{ObjectRecord, PitRecord},
            step,
        },
        recording::Schema,
    };
    let f = Fixture::new();
    fs::write(
        f.0.join("roster.json"),
        serde_json::to_vec(&json!([
            {"car":"test.car","car_index":0,"controller":"human"},
            {"car":"test.car","car_index":0,"controller":"human"}
        ]))
        .unwrap(),
    )
    .unwrap();
    let mut session = f.session();
    let mut objects = session.world.objects.to_vec();
    let mut cone = ObjectRecord::default();
    cone.raw[0] = 36;
    cone.raw[28] = 1;
    cone.set_vec(4, [10., 0., 10.]);
    cone.set(32, 1.);
    cone.set(48, 0.8);
    objects.push(cone);
    session.world.objects = objects.into();
    let mut pit = PitRecord::default();
    pit.raw[0] = 6;
    session.world.pits.push(pit);
    session.world.material.fill(2);
    let race = json!({"racers":[{"gates":[[1,2],[3,4]],"lap":0}],"rules":"fixed"});
    let codec = State::new(&session.world).unwrap();
    let schema = Schema::new(&session.world);
    let seed = codec.capture(&session.world, &race, None).unwrap();
    assert!(seed.encode(&seed).unwrap().len() < 64);
    let mut changed = session.world.clone();
    changed.rng.cursor = 117;
    changed.ring = 42;
    changed.particles[0].raw[0] = 3;
    changed.particles[0].raw[1] = 200;
    changed.particles[0].set_vec(4, [10., 50., 10.]);
    changed.drawing.base[100] = 55;
    changed.drawing.pixels[101] = 99;
    changed.drawing.depth[102] = 1;
    assert_ne!(
        codec.capture(&changed, &race, Some(&seed)).unwrap().hash(),
        seed.hash(),
        "Shared-RNG dependencies were omitted"
    );
    changed.tick = 10;
    changed.material[123] = 41;
    changed.material[124] = 7;
    changed.objects[6].set_vec(4, [11., 0., 10.]);
    changed.pits[0].set_vec(0x4c, [2., 0., 3.]);
    changed.cars[1].state.set_vec(0x64, [2., 0., 1.]);
    changed.cars[0].state.raw[3] = 123;
    let next_race =
        json!({"racers":[{"gates":[[1,2],[3,4]],"lap":1,"finished":true}],"rules":"fixed"});
    let compact = codec.capture(&changed, &next_race, Some(&seed)).unwrap();
    assert!(
        compact.encode(&seed).unwrap().len() < 2048,
        "Sparse changes repeated immutable context"
    );
    let full = codec.complete(&compact).unwrap();
    assert_eq!(full, schema.capture(&changed, &next_race).unwrap());
    let expanded = codec.expand(&compact).unwrap();
    assert_eq!(
        codec.complete(&seed).unwrap(),
        schema.capture(&session.world, &race).unwrap()
    );
    let mut restored = session.fork_prediction(&schema, &full).unwrap();
    let mut prediction = Prediction::new(session, 1).unwrap();
    let authority = || Authority {
        tick: 10,
        acknowledged: 0,
        controls: vec![[0; 4], [0; 4]],
        racing: true,
        start_lead: 0,
    };
    let rasters = Some(compact.rasters());
    prediction
        .reconcile(&schema, &expanded, rasters, authority())
        .unwrap();
    assert_eq!(prediction.particles().items[0].remaining, 200);
    assert_eq!(prediction.surface()[124], 7);
    let surface = prediction.surface().clone();
    prediction
        .reconcile(&schema, &expanded, rasters, authority())
        .unwrap();
    assert!(
        prediction
            .surface()
            .unshared_pages(&surface)
            .next()
            .is_none(),
        "Unchanged surface triggered a texture upload"
    );
    let mut repaired = changed.clone();
    repaired.material[124] = 2;
    let repair = codec
        .capture(&repaired, &next_race, Some(&compact))
        .unwrap();
    prediction
        .reconcile(
            &schema,
            &codec.expand(&repair).unwrap(),
            Some(repair.rasters()),
            authority(),
        )
        .unwrap();
    assert_eq!(
        prediction.surface()[124],
        2,
        "Speculative rubber survived an authoritative correction"
    );
    assert!(
        prediction
            .surface()
            .unshared_pages(&surface)
            .next()
            .is_some()
    );
    assert_eq!(
        schema.capture(prediction.world(), &next_race).unwrap(),
        codec.complete(&repair).unwrap()
    );
    assert!(prediction.predict(1, [0; 4]).unwrap());
    assert_eq!(prediction.particles().items[0].remaining, 199);
    assert_eq!(prediction.particles().tick, 11);
    for _ in 0..30 {
        step::advance(&mut changed, &[[true, false, true, false]; 2]).unwrap();
        step::advance(&mut restored.world, &[[true, false, true, false]; 2]).unwrap();
        assert_eq!(
            schema.capture(&changed, &next_race).unwrap(),
            schema.capture(&restored.world, &next_race).unwrap()
        );
    }
}

#[test]
fn network_accumulated_marks_keep_recent_deltas_small_and_exact() {
    use reverserally_game::{
        lan::{
            replication::{History, Sender},
            state::State,
        },
        recording::Schema,
    };
    let f = Fixture::new();
    fs::write(
        f.0.join("roster.json"),
        serde_json::to_vec(&json!([
            {"car":"test.car","car_index":0,"controller":"human"},
            {"car":"test.car","car_index":0,"controller":"human"}
        ]))
        .unwrap(),
    )
    .unwrap();
    let mut session = f.session();
    let mut race = json!({"laps":[],"position":0.0,"tick":0});
    let codec = State::new(&session.world).unwrap();
    let schema = Schema::new(&session.world);
    let initial = std::sync::Arc::new(codec.capture(&session.world, &race, None).unwrap());
    let mut sender = Sender::default();
    let mut receiver = History::default();
    sender.admit(initial.clone());
    receiver.admit(initial.clone());
    sender.sent(1, initial.clone(), 0).unwrap();
    receiver.insert(1, initial.clone()).unwrap();
    sender.acknowledge(1).unwrap();
    let mut previous = initial;
    // Insert marks at scattered addresses, including before older marks. The old
    // packed race-start representation shifted all later spans on each insertion.
    // Growing race history and signed zero must not shift physical buffers either.
    for seq in 2u64..=257 {
        let index = (seq as usize * 7919) % (512 * 512);
        session.world.drawing.base[index] ^= 31;
        session.world.drawing.pixels[index] ^= 127;
        session.world.drawing.depth[index] ^= 1;
        session.world.material[index] = (session.world.material[index] + 1) % 48;
        session.world.tick = seq;
        session.world.rng.cursor = seq as u8;
        race["tick"] = json!(seq);
        race["position"] = json!(if seq % 2 == 0 { -0.0 } else { 0.0 });
        if seq % 16 == 0 {
            race["laps"].as_array_mut().unwrap().push(json!(seq));
        }
        let image = std::sync::Arc::new(
            codec
                .capture(&session.world, &race, Some(&previous))
                .unwrap(),
        );
        let (baseline, patch) = sender.encode(&image, seq * 34).unwrap().unwrap();
        assert_eq!(baseline, Some(seq - 1), "Unnecessary full snapshot");
        assert!(
            patch.len() < 1024,
            "Accumulated marks inflated delta at {seq}: {}",
            patch.len()
        );
        let decoded = receiver
            .decode(baseline, seq, image.hash(), &patch)
            .unwrap()
            .unwrap();
        assert_eq!(decoded.state(), image.state());
        assert_eq!(decoded.rasters(), image.rasters());
        assert_eq!(
            codec.complete(&decoded).unwrap(),
            schema.capture(&session.world, &race).unwrap()
        );
        sender.sent(seq, image.clone(), seq * 34).unwrap();
        receiver.insert(seq, std::sync::Arc::new(decoded)).unwrap();
        sender.acknowledge(seq).unwrap();
        previous = image;
    }
}

#[test]
fn network_surface_and_rng_restore_matches_native_rubber_and_gravel_evolution() {
    use reverserally_game::{lan::state::State, physics::step, recording::Schema};
    let f = Fixture::new();
    fs::write(
        f.0.join("roster.json"),
        serde_json::to_vec(&json!([
            {"car":"test.car","car_index":0,"controller":"human"},
            {"car":"test.car","car_index":0,"controller":"human"}
        ]))
        .unwrap(),
    )
    .unwrap();
    for surface in [2, 41, 12] {
        let mut session = f.session();
        session.world.material.fill(surface);
        for car in &mut session.world.cars {
            car.state.set_vec(0x64, [10., 0., 8.]);
            car.state.set_u16(0xe2, 10000);
        }
        let mut host = session.world.clone();
        let codec = State::new(&host).unwrap();
        let schema = Schema::new(&host);
        let mut client = host.clone();
        for tick in 0..150 {
            // Deliberate loaded, slipping contacts exercise the native mark
            // generator on each surface, independently of fixture driving pace.
            if tick % 10 == 0 {
                for world in [&mut host, &mut client] {
                    let mut car = world.cars[0].clone();
                    car.state.set_vec(0x64, [12., 0., 8.]);
                    car.state.set(0xa0, 0.);
                    car.state.set(0xbc, 10.);
                    car.state.set(0xc0, 10.);
                    world.counters.fill(120);
                    world
                        .local_water
                        .dry(0, [110. + tick as f32, 0., 110.], 1., 20., 1., 1);
                    world.local_water.advance_rain(0.5, 1., 1.);
                    for i in 0..4 {
                        car.state.set(0xa4 + i * 4, 1.);
                        car.state.raw[0xe4 + i] = 0;
                        car.set_point(
                            i,
                            [110. + (tick / 10) as f32 + i as f32, 0., 110. + i as f32],
                        );
                    }
                    reverserally_game::physics::wheel::update(&car, world, 20.).unwrap();
                }
            }
            step::advance(&mut host, &[[true, false, true, false]; 2]).unwrap();
            step::advance(&mut client, &[[true, false, true, false]; 2]).unwrap();
            let complete = schema.capture(&host, &Value::Null).unwrap();
            assert_eq!(schema.capture(&client, &Value::Null).unwrap(), complete);
            if tick % 11 == 0 {
                let image = codec.capture(&host, &Value::Null, None).unwrap();
                assert_eq!(codec.complete(&image).unwrap(), complete);
                let expanded = codec.expand(&image).unwrap();
                client = session
                    .fork_prediction_paged(&schema, &expanded, image.rasters())
                    .unwrap()
                    .0
                    .world;
            }
        }
        assert!(
            host.material.iter().any(|&cell| cell != surface),
            "Fixture did not exercise surface {surface} changes"
        );
    }
}
#[test]
fn lan_prediction_driving_cornering_side_by_side_and_repeated_contacts_match_full_world() {
    use reverserally_game::{
        lan::prediction::{Authority, Prediction},
        recording::Schema,
        session::{observation::MAX_PLAYERS, transport::StepRequest},
    };
    let f = Fixture::new();
    fs::write(
        f.0.join("roster.json"),
        serde_json::to_vec(&json!([
            {"car":"test.car","car_index":0,"controller":"human"},
            {"car":"test.car","car_index":0,"controller":"human"}
        ]))
        .unwrap(),
    )
    .unwrap();
    for scenario in ["ordinary", "cornering", "side-by-side", "impact"] {
        let mut host = f.session();
        host.world.tick = 1;
        let mut prediction = Prediction::new(
            Session::from_checkpoint(host.checkpoint().unwrap(), &json!({})).unwrap(),
            1,
        )
        .unwrap();
        let schema = Schema::new(&host.world);
        let projection = reverserally_game::lan::state::State::new(&host.world).unwrap();
        let mut sequence = 0;
        for _ in 0..3 {
            // Repeat a deliberate contact setup, asserting evidence for each impact.
            if scenario == "impact" || scenario == "side-by-side" {
                let mut position = host.world.cars[0].state.vec(0x58);
                position[0] += if scenario == "impact" { 0.4 } else { 3. };
                host.world.cars[1].state.set_vec(0x58, position);
                if scenario == "impact" {
                    host.world.cars[1].state.set_vec(0x64, [-5., 0., 0.]);
                }
            }
            let image = projection.capture(&host.world, &Value::Null, None).unwrap();
            assert_eq!(
                projection.complete(&image).unwrap(),
                schema.capture(&host.world, &Value::Null).unwrap()
            );
            prediction
                .reconcile(
                    &schema,
                    &projection.expand(&image).unwrap(),
                    Some(image.rasters()),
                    Authority {
                        tick: host.world.tick,
                        acknowledged: sequence,
                        controls: vec![[1, 0, 0, 0], [0; 4]],
                        racing: true,
                        start_lead: 0,
                    },
                )
                .unwrap();
            let mut contacts = 0;
            for _ in 0..20 {
                sequence += 1;
                let keys = [1, 0, u8::from(scenario == "cornering"), 0];
                prediction.predict(sequence, keys).unwrap();
                let mut input = [[0; 4]; MAX_PLAYERS];
                input[0] = [1, 0, 0, 0];
                input[1] = keys;
                let result = host
                    .step_native(StepRequest {
                        id: host.tick + 1,
                        tick: host.tick,
                        generation: 0,
                        controls: &[input],
                        race_context: None,
                        recover: &[],
                    })
                    .unwrap();
                contacts += result.events[0].contacts.len();
                // Presentation observations follow global world time even when
                // restore restarts the prediction session's request clock.
                let (scene, previous) = prediction.scenes();
                assert_eq!(scene.tick, host.world.tick);
                assert_eq!(previous.tick + 1, scene.tick);
                assert_eq!(
                    serde_json::to_value(&scene.pits).unwrap(),
                    serde_json::to_value(&result.scene.pits).unwrap()
                );
                assert_eq!(
                    serde_json::to_value(&scene.objects).unwrap(),
                    serde_json::to_value(&result.scene.objects).unwrap()
                );
                assert_eq!(*prediction.surface(), host.world.material);
                assert_eq!(
                    schema.capture(prediction.world(), &Value::Null).unwrap(),
                    schema.capture(&host.world, &Value::Null).unwrap(),
                    "{scenario} sequence {sequence}"
                );
            }
            if scenario == "impact" {
                assert!(contacts > 0, "Impact scenario never contacted");
            }
        }
    }
}

impl Fixture {
    fn new() -> Self {
        Self::with_race_gates(false)
    }
    fn with_race_gates(racing: bool) -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let dir = std::env::temp_dir().join(format!(
            "native-session-{}-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed),
            reverserally_game::profiles::new_id(),
        ));
        fs::create_dir(&dir).unwrap();
        let mut d = Definition::default();
        d.raw[..7].copy_from_slice(b"Formula");
        d.set_vec(0x10, [1., 1., 2.]);
        for i in 0..4 {
            d.set(0x1c + i * 4, 0.3);
            d.set_vec(
                0x504 + i * 12,
                [
                    if i % 2 == 0 { 0.5 } else { -0.5 },
                    0.,
                    if i < 2 { 0.8 } else { -0.8 },
                ],
            );
        }
        for i in 0..14 {
            d.set(0x2c + i * 4, 1.);
            d.set(0x64 + i * 4, 0.01);
        }
        for (offset, value) in [
            (0x9c, 0.01),
            (0xa0, 1.),
            (0xa4, 2.),
            (0xa8, 20.),
            (0xac, 1.),
            (0xb0, 100.),
            (0xb4, 0.5),
            (0xb8, 1.),
        ] {
            d.set(offset, value);
        }
        let mut pack = Vec::from(1344u32.to_le_bytes());
        pack.extend(1u32.to_le_bytes());
        pack.extend(d.raw);
        fs::write(dir.join("test.car"), pack).unwrap();
        let mut body = vec![255, 0];
        body.extend(450i16.to_le_bytes());
        body.extend(0i16.to_le_bytes());
        body.extend([105, 1]);
        body.extend(65u32.to_le_bytes());
        for _ in 0..64 {
            body.extend((4095u16 * 16 + 1).to_le_bytes());
        }
        body.extend((64u16 * 16 + 1).to_le_bytes());
        body.extend(4096u16.to_le_bytes());
        body.extend([0; 4096]);
        body.extend(6u16.to_le_bytes());
        for i in 0..6 {
            body.extend([0, 0]);
            body.extend((512u16 + i * 8).to_le_bytes());
            body.extend(512u16.to_le_bytes());
            body.extend(0u16.to_le_bytes());
        }
        body.extend([0, if racing { 2 } else { 0 }]);
        if racing {
            for row in [[400u16, 600, 650, 600], [650, 450, 400, 450]] {
                for value in row {
                    body.extend(value.to_le_bytes());
                }
            }
        }
        body.push(0);
        body.extend(4u16.to_le_bytes());
        for [x, z] in [[512u16, 512u16], [700, 512], [700, 700], [512, 700]] {
            body.extend(x.to_le_bytes());
            body.extend(z.to_le_bytes());
        }
        body.push(0);
        body.extend([0; 538]);
        let mut track = Vec::from(0x120u16.to_le_bytes());
        track.extend(b"GR");
        track.extend((body.len() as u32 + 8).to_le_bytes());
        track.extend(body);
        fs::write(dir.join("test.trk"), track).unwrap();
        let mut palette = Vec::from(&b"RIFF"[..]);
        palette.extend(1040u32.to_le_bytes());
        palette.extend(b"PAL data");
        palette.extend(1028u32.to_le_bytes());
        palette.extend(0x300u16.to_le_bytes());
        palette.extend(256u16.to_le_bytes());
        for c in 0..=255 {
            palette.extend([c, c, c, 0]);
        }
        fs::write(dir.join("test.pal"), palette).unwrap();
        fs::write(dir.join("roster.json"),serde_json::to_vec(&json!([{"car":"test.car","car_index":0,"controller":"human"},{"car":"test.car","car_index":0,"controller":"ai","skill":100}])).unwrap()).unwrap();
        fs::write(
            dir.join("settings.json"),
            serde_json::to_vec(&reverserally_game::settings::GameSettings {
                // These fixtures inspect console output; log capture has its own process test.
                log_to_file: false,
                game: reverserally_game::settings::Game {
                    ai_skill_mode: reverserally_game::ai_skills::Mode::Fixed,
                    ..Default::default()
                },
                ..Default::default()
            })
            .unwrap(),
        )
        .unwrap();
        Self(dir)
    }
    fn session(&self) -> Session {
        Session::new(&json!({"roster":self.0.join("roster.json"),"track":self.0.join("test.trk"),"palette":self.0.join("test.pal"),"no_scenery":true,"settings_file":self.0.join("settings.json")}),&self.0).unwrap()
    }
    fn save(&self, s: &Session) -> PathBuf {
        let path = self.0.join("save.rrcp");
        s.checkpoint().unwrap().write_new(&path).unwrap();
        path
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        if std::thread::panicking() {
            eprintln!("Native session failure artifacts: {}", self.0.display());
        } else {
            fs::remove_dir_all(&self.0).unwrap();
        }
    }
}
/// A session's roster as replay observation reads it.
fn observed_roster(roster: &[session::Driver]) -> reverserally_game::recording::Roster {
    reverserally_game::recording::Roster::from_drivers(roster).unwrap()
}
/// Drive a session through its typed interface from a JSON test description.
/// Responses are diagnostic JSON for the assertions.
fn request(s: &mut Session, id: u64, op: &str, mut extra: Value) -> anyhow::Result<Value> {
    use anyhow::Context;
    use session::transport;
    let header = transport::Request {
        id,
        tick: s.tick,
        generation: s.generation,
    };
    let ids = s.world.ids.clone();
    match op {
        "init" => {
            anyhow::ensure!(id == 1, "Duplicate or incompatible initialization");
            extra["no_scenery"] = json!(true);
            // The launch in the form replay headers store it.
            let (launch, payload, _) = s.initialize(&extra)?;
            launch.stored(&payload)
        }
        "step" => {
            let controls = extra["controls"]
                .as_array()
                .context("Missing batch controls")?
                .iter()
                .map(|frame| session::input_frame(frame, &ids))
                .collect::<anyhow::Result<Vec<_>>>()?;
            let context: Option<transport::RaceContext> =
                serde_json::from_value(extra["race_context"].clone())?;
            let recover: Vec<String> = if extra["recover"].is_null() {
                Vec::new()
            } else {
                serde_json::from_value(extra["recover"].clone())?
            };
            let recorded = extra
                .get("recorded")
                .filter(|v| !v.is_null())
                .map(|recorded| {
                    anyhow::Ok(
                        recorded
                            .as_array()
                            .context("Invalid recorded decisions")?
                            .iter()
                            .map(|decisions| {
                                // The session rejects a short roster after
                                // consuming the request ID, as it rejects any
                                // other invalid request.
                                transport::Applied::recorded_decisions(
                                    &json!({ "decisions": decisions }),
                                    &ids,
                                )
                                .unwrap_or_default()
                            })
                            .collect::<Vec<_>>(),
                    )
                })
                .transpose()?;
            Ok(s.step_diagnostic(
                transport::StepRequest {
                    id,
                    tick: header.tick,
                    generation: header.generation,
                    controls: &controls,
                    race_context: context.as_ref(),
                    recover: &recover,
                },
                recorded.as_deref(),
            )?
            .into_packet())
        }
        "reset" => {
            s.reset(header)?;
            Ok(json!({"state": session::frame(&s.world)?}))
        }
        "debug_edit" => {
            // An unknown car is still a request the session rejects.
            let slot = ids
                .iter()
                .position(|id| extra["player"] == *id)
                .unwrap_or(usize::MAX);
            let (_, changed) = s.debug_edit(
                header,
                slot,
                serde_json::from_value(extra["delta"].clone())?,
                serde_json::from_value(extra["rotation"].clone())?,
                serde_json::from_value(extra["speed"].clone())?,
            )?;
            Ok(json!({"state": session::frame(&s.world)?, "changed": changed}))
        }
        op => anyhow::bail!("Unknown native operation: {op}"),
    }
}

#[test]
fn typed_steps_match_diagnostic_frames_and_complete_worlds() {
    use session::{observation::Frame, transport::StepRequest};
    let fixture = Fixture::new();
    let mut diagnostic = fixture.session();
    let mut native = diagnostic.clone();
    for (id, count) in [(1, 1), (2, 4), (3, 7)] {
        let mut inputs = vec![[[0; 4]; session::observation::MAX_PLAYERS]; count];
        for (i, input) in inputs.iter_mut().enumerate() {
            input[0] = [1, 0, u8::from(i % 2 == 0), 0];
        }
        let controls: Vec<Value> = inputs
            .iter()
            .map(|input| {
                diagnostic
                    .world
                    .ids
                    .iter()
                    .enumerate()
                    .map(|(slot, name)| (name.clone(), json!(input[slot])))
                    .collect::<serde_json::Map<_, _>>()
                    .into()
            })
            .collect();
        let tick = native.tick;
        let generation = native.generation;
        let actual = native
            .step_native(StepRequest {
                id,
                tick,
                generation,
                controls: &inputs,
                race_context: None,
                recover: &[],
            })
            .unwrap();
        let expected = request(&mut diagnostic, id, "step", json!({"controls":controls})).unwrap();
        assert_eq!(
            actual.states,
            expected["states"]
                .as_array()
                .unwrap()
                .iter()
                .map(|state| Frame::parse(state, &native.world.ids).unwrap())
                .collect::<Vec<_>>()
        );
        assert_eq!(json!(actual.events), expected["events"]);
        assert_eq!(actual.excursions, vec![None; count]); // GR1 has no boundary measurement.
        assert_eq!(json!(actual.terrain), expected["terrain"]);
        assert_eq!(json!(actual.scene), expected["scene"]);
        assert_eq!(json!(actual.scene_previous), expected["scene_previous"]);
        assert_eq!(json!(actual.particles), expected["particles"]);
        reverserally_game::assert_same_fields!(native.world, diagnostic.world);
        assert_eq!(
            native.checkpoint().unwrap(),
            diagnostic.checkpoint().unwrap()
        );
    }
}

#[test]
fn typed_recording_preserves_named_evidence_and_recovery_observations() {
    use reverserally_game::{
        physics::step::Decision,
        recording::{COMPATIBILITY, NativeEvent, Reader, Schema, Writer},
        session::{
            observation::Frame,
            transport::{Applied, RaceContext},
        },
    };
    let fixture = Fixture::new();
    let mut session = fixture.session();
    let schema = Schema::new(&session.world);
    let initial = schema.capture(&session.world, &Value::Null).unwrap();
    let header = json!({"compatibility":COMPATIBILITY,"observation_schema":5,
        "schema":schema.value(),"checkpoint_hex":reverserally_game::assets::hex(&session.checkpoint().unwrap().encode().unwrap())});
    let path = fixture.0.join("typed-evidence.rrr");
    let mut writer = Writer::new(&path, header, initial).unwrap();
    let applied = Applied {
        tick: 1,
        ids: session.world.ids.clone().into(),
        decisions: vec![
            None,
            Some(Decision {
                gr2_state: None,
                action: -100,
                steering: -1.,
                before: Some("a".repeat(64)),
                writes: Some(vec![(0, 255), (403, 1)]),
                rng_before: Some(255),
                rng_after: Some(0),
                righting: Some(true),
            }),
        ],
        contacts: vec![(1, 0)],
        context: Some(RaceContext {
            completed: vec![0, 0],
            ..Default::default()
        }),
        recover: vec![0],
        auto_recover: vec![1],
        recovery_positions: vec![(0, [-0.0, 2., 3.]), (1, [4., 5., 6.])],
    };
    let expected = applied.diagnostic();
    let before = Frame::from_world(&session.world).unwrap();
    assert_eq!(
        before.recovery_before_native(&before, &applied),
        before.recovery_before(&before, &session.world.ids, &expected)
    );
    session.world.tick = 1;
    let captured = writer
        .prepare(schema.capture(&session.world, &Value::Null).unwrap())
        .unwrap();
    writer
        .push_prepared(
            1,
            captured,
            NativeEvent {
                input: vec![[0; 4]; 2],
                applied,
                pit_changed: true,
                race: None,
            },
            true,
        )
        .unwrap();
    writer.finish("completed").unwrap();
    let mut reader = Reader::open(&path).unwrap();
    let event = reader.transition(0).unwrap();
    assert_eq!(event["applied"], expected);
    assert_eq!(event["input"], json!([[0, 0, 0, 0], [0, 0, 0, 0]]));
    assert_eq!(event["pit_changed"], true);
}

#[test]
fn world_clones_share_track_buffers_and_isolate_every_mutation() {
    let fixture = Fixture::new();
    let original = fixture.session();
    let before = original.world.fields();
    let mut scratch = original.world.clone();
    assert_eq!(
        scratch.heightmap.samples.as_ptr(),
        original.world.heightmap.samples.as_ptr()
    );
    assert_eq!(
        scratch.ai_racing.as_ptr(),
        original.world.ai_racing.as_ptr()
    );
    // Raster storage shares pages; as_ptr() materializes a separate flat export
    // cache and does not identify the pages used by the simulation.
    let page = reverserally_game::physics::paged::PAGE;
    for i in (0..scratch.material.len()).step_by(page) {
        assert!(std::ptr::eq(
            &scratch.material[i],
            &original.world.material[i]
        ));
        assert!(std::ptr::eq(
            &scratch.drawing.depth[i],
            &original.world.drawing.depth[i]
        ));
        assert!(std::ptr::eq(
            &scratch.drawing.base[i],
            &original.world.drawing.base[i]
        ));
        assert!(std::ptr::eq(
            &scratch.drawing.pixels[i],
            &original.world.drawing.pixels[i]
        ));
    }
    scratch.heightmap.samples[0] ^= 1;
    scratch.ai_racing[0][0] += 1.;
    scratch.material[0] ^= 1;
    scratch.drawing.depth[0] ^= 1;
    scratch.drawing.base[0] ^= 1;
    scratch.drawing.pixels[0] ^= 1;
    assert_eq!(original.world.fields(), before);
    for i in (0..scratch.material.len()).step_by(page) {
        let shared = i != 0;
        assert_eq!(
            std::ptr::eq(&scratch.material[i], &original.world.material[i]),
            shared
        );
        assert_eq!(
            std::ptr::eq(&scratch.drawing.depth[i], &original.world.drawing.depth[i]),
            shared
        );
        assert_eq!(
            std::ptr::eq(&scratch.drawing.base[i], &original.world.drawing.base[i]),
            shared
        );
        assert_eq!(
            std::ptr::eq(
                &scratch.drawing.pixels[i],
                &original.world.drawing.pixels[i]
            ),
            shared
        );
    }
    let restored =
        persistence::restore(&original.world, persistence::capture(&original.world)).unwrap();
    assert_eq!(restored.fields(), before);
    assert_eq!(
        restored.ai_racing.as_ptr(),
        original.world.ai_racing.as_ptr()
    );
}

#[test]
fn lightweight_ai_roster_views_match_native_vehicles_in_sequential_order() {
    use reverserally_game::physics::{
        ai,
        math::{add, scale, sub},
    };
    let fixture = Fixture::new();
    let session = shared_pit_session(&fixture, 24, 2);
    for route in [0, 1] {
        let mut native = session.world.clone();
        native.pit_traffic = None;
        native.tick = 100;
        let line = if route == 0 {
            &native.ai_racing
        } else {
            &native.ai_pit
        };
        let position = add(line[1], scale(sub(line[1], line[0]), 0.1));
        for (i, car) in native.cars.iter_mut().enumerate() {
            car.state.raw[1] = route;
            car.state.set_u32(0xc, 0);
            car.state.set_u32(0x50, 1);
            car.state.set(0xcc, 1.);
            car.state
                .set_vec(0x58, add(position, [i as f32 * 0.1, 0., 0.]));
            car.state.set_vec(0x64, [0., 0., 3.]);
        }
        let mut viewed = native.clone();
        let mut observed = native.clone();
        for slot in 0..24 {
            let vehicles = native.cars.clone();
            let views = ai::nearby(&viewed.cars);
            let mut expected = native.cars[slot].clone();
            let mut actual = viewed.cars[slot].clone();
            let mut observed_car = observed.cars[slot].clone();
            let (decision, error) = ai::decide_with_steering_error(
                &mut observed_car,
                &views[..24],
                slot,
                &mut observed,
            )
            .unwrap();
            assert_eq!(
                ai::decide(&mut expected, &vehicles, slot, &mut native).unwrap(),
                decision,
            );
            assert_eq!(
                ai::decide(&mut actual, &views[..24], slot, &mut viewed).unwrap(),
                decision
            );
            assert_eq!(actual, expected);
            assert_eq!(observed_car, expected);
            assert_eq!(error.is_some(), route == 0);
            if let Some(error) = error {
                assert_eq!(decision.1, if error < 0. { 1. } else { -1. });
            }
            // Later drivers must see this earlier driver's changed position.
            let position = add(actual.state.vec(0x58), [1., 0., 2.]);
            actual.state.set_vec(0x58, position);
            expected.state.set_vec(0x58, position);
            observed_car.state.set_vec(0x58, position);
            native.cars[slot] = expected;
            viewed.cars[slot] = actual;
            observed.cars[slot] = observed_car;
            reverserally_game::assert_same_fields!(native, viewed);
            reverserally_game::assert_same_fields!(native, observed);
        }
    }
}

#[test]
fn replay_material_deltas_match_full_maps_forward_backward_and_after_seeks() {
    use reverserally_game::recording::{COMPATIBILITY, Material, Reader, Schema, Writer};
    let fixture = Fixture::new();
    let mut session = fixture.session();
    let schema = Schema::new(&session.world);
    let initial = schema.capture(&session.world, &Value::Null).unwrap();
    let header = json!({"compatibility":COMPATIBILITY,"observation_schema":5,
        "schema":schema.value(),"checkpoint_hex":reverserally_game::assets::hex(&session.checkpoint().unwrap().encode().unwrap())});
    let path = fixture.0.join("material-deltas.rrr");
    let mut writer = Writer::new(&path, header, initial).unwrap();
    let mut maps = vec![session.world.material.clone()];
    for tick in 1..=13 {
        session.world.tick = tick;
        if tick == 13 {
            session.world.material[0] = 255;
        } else if tick % 4 != 0 {
            session.world.material[(tick as usize * 997) % 262144] = tick as u8;
        }
        maps.push(session.world.material.clone());
        writer
            .push_blocking(
                tick,
                schema.capture(&session.world, &Value::Null).unwrap(),
                json!({}),
            )
            .unwrap();
    }
    writer.finish("completed").unwrap();
    let mut reader = Reader::open(&path).unwrap();
    let mut displayed = maps[0].clone();
    for target in [1, 2, 3, 4, 3, 2, 9, 10, 9, 0, 1] {
        let from = reader.tick;
        reader.seek(target).unwrap();
        let observed = reader.observation_since(7, from).unwrap();
        match observed.material {
            Material::Delta { from_tick, changes } => {
                assert_eq!(from_tick, from);
                assert_eq!(from.abs_diff(target), 1);
                let expected = maps[from as usize]
                    .iter()
                    .zip(maps[target as usize].iter())
                    .enumerate()
                    .filter_map(|(i, (&a, &b))| (a != b).then_some((i, b)))
                    .collect::<Vec<_>>();
                assert_eq!(changes, expected);
                for (index, value) in changes {
                    displayed[index] = value;
                }
            }
            Material::Full(cells) => {
                assert!(from.abs_diff(target) > 1);
                displayed = cells.into();
            }
            Material::Pages(_) => panic!("Replay observations never share network pages"),
        }
        assert_eq!(displayed, maps[target as usize]);
        assert_eq!(
            reader.observation(7).unwrap().material,
            Material::Full(displayed.to_vec())
        );
        // A consumer with a different source tick receives a full replacement.
        assert!(matches!(
            reader.observation_since(7, 100).unwrap().material,
            Material::Full(_)
        ));
    }
    reader.seek(12).unwrap();
    reader.seek(13).unwrap();
    assert!(reader.observation_since(7, 12).is_err());
}

#[test]
fn typed_steps_keep_counter_checks_and_transactional_rollback() {
    use session::{
        observation::MAX_PLAYERS,
        transport::{RaceContext, StepRequest},
    };
    let fixture = Fixture::new();
    let mut native = fixture.session();
    let before = native.world.fields();
    let mut inputs = [[[0; 4]; MAX_PLAYERS]; 2];
    inputs[1][0][2] = 2;
    assert!(
        native
            .step_native(StepRequest {
                id: 1,
                tick: 0,
                generation: 0,
                controls: &inputs,
                race_context: None,
                recover: &[]
            })
            .is_err()
    );
    assert_eq!(native.world.fields(), before);
    inputs[1][0][2] = 0;
    assert!(
        native
            .step_native(StepRequest {
                id: 2,
                tick: 0,
                generation: 1,
                controls: &inputs,
                race_context: None,
                recover: &[]
            })
            .is_err()
    );
    assert_eq!(native.world.fields(), before);
    let context = RaceContext {
        tick: 0,
        laps: 0,
        completed: vec![0; 2],
        ..Default::default()
    };
    assert!(
        native
            .step_native(StepRequest {
                id: 3,
                tick: 0,
                generation: 0,
                controls: &inputs[..1],
                race_context: Some(&context),
                recover: &[]
            })
            .is_err()
    );
    assert_eq!(native.world.fields(), before);
    // A distant static cone does not touch the cars. Its invalid observation
    // fails final scene validation after the scratch batch has integrated.
    let mut cone = reverserally_game::physics::records::ObjectRecord::default();
    cone.raw[0] = 36;
    cone.set_vec(4, [200., 200., 200.]);
    cone.set_vec(16, [f32::NAN, 0., 0.]);
    native.world.objects.push(cone);
    let before = native.world.fields();
    assert!(
        native
            .step_native(StepRequest {
                id: 4,
                tick: 0,
                generation: 0,
                controls: &inputs,
                race_context: None,
                recover: &[]
            })
            .is_err()
    );
    assert_eq!(native.world.fields(), before);
    assert_eq!(native.tick, 0);
}

#[test]
fn hotlap_overrides_consumables_and_preserves_full_world_on_resume_and_reset() {
    let f = Fixture::new();
    let settings = f.0.join("settings.json");
    let mut config = reverserally_game::settings::load(&settings, true).unwrap();
    config.consumables = reverserally_game::physics::world::Settings {
        tyre_wear: 100,
        fuel_use: 100,
        damage: 100,
        car_collision_damage: 100,
        scenery_collision_damage: 100,
        fuel_mass: 200,
        terminal_damage: true,
    };
    reverserally_game::settings::save(&settings, &config).unwrap();
    let original = fs::read(&settings).unwrap();
    let mut options = json!({"roster":f.0.join("roster.json"),"track":f.0.join("test.trk"),
        "palette":f.0.join("test.pal"),"no_scenery":true,"settings_file":settings,"hotlap":true});
    let mut s = Session::new(&options, &f.0).unwrap();
    assert!(s.world.hotlap);
    assert!(s.metadata.launch_options.hotlap);
    assert_eq!(
        s.metadata.settings,
        reverserally_game::physics::world::Settings::default()
    );
    assert_eq!(fs::read(&settings).unwrap(), original);
    let initial = persistence::capture(&s.world);
    let initial_frame = session::frame(&s.world).unwrap();
    request(&mut s, 1, "init", json!({})).unwrap();
    let keys = input(&s);
    request(
        &mut s,
        2,
        "step",
        json!({"controls":vec![keys.clone();100]}),
    )
    .unwrap();
    let frame = session::frame(&s.world).unwrap();
    for id in &s.world.ids {
        for field in [
            "tyre_condition_raw",
            "fuel_raw",
            "damage_raw",
            "runtime_mass",
        ] {
            assert_eq!(
                frame["cars"][id]["consumables"][field],
                initial_frame["cars"][id]["consumables"][field]
            );
        }
    }
    let path = f.save(&s);
    let mut resumed = Session::new(&json!({"resume_checkpoint":path}), &f.0).unwrap();
    assert!(resumed.world.hotlap);
    reverserally_game::assert_same_fields!(&s.world, &resumed.world);
    request(&mut resumed, 1, "init", json!({})).unwrap();
    let advanced = request(&mut s, 3, "step", json!({"controls":vec![keys.clone();30]})).unwrap();
    let decisions = advanced["events"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["decisions"].clone())
        .collect::<Vec<_>>();
    request(
        &mut resumed,
        2,
        "step",
        json!({"controls":vec![keys;30],"recorded":decisions}),
    )
    .unwrap();
    reverserally_game::assert_same_fields!(&s.world, &resumed.world);
    request(&mut s, 4, "reset", json!({})).unwrap();
    assert_eq!(persistence::capture(&s.world), initial);
    options["hotlap"] = json!(false);
    let practice = Session::new(&options, &f.0).unwrap();
    assert!(!practice.world.hotlap);
    // Practice has no race for terminal damage to end.
    assert_eq!(
        practice.metadata.settings,
        reverserally_game::physics::world::Settings {
            terminal_damage: false,
            ..config.consumables
        }
    );
    options["laps"] = json!(1);
    let race = Session::new(&options, &f.0).unwrap();
    assert_eq!(race.metadata.settings, config.consumables);
    options["laps"] = Value::Null;
    options["hotlap"] = json!(true);
    for distance in ["laps", "minutes", "kilometers"] {
        options[distance] = json!(1);
        assert!(Session::new(&options, &f.0).is_err());
        options[distance] = Value::Null;
    }
}

#[test]
fn calibration_drives_a_flying_hotlap_beside_ai_around_the_player() {
    let (f, _) = rolling_start::fixture(1, false);
    let settings = f.0.join("settings.json");
    reverserally_game::settings::save(
        &settings,
        &reverserally_game::settings::GameSettings::default(),
    )
    .unwrap();
    let alone =
        json!([{"profile_id":"player","car":"test.car","car_index":0,"controller":"human"}]);
    fs::write(f.0.join("roster.json"), serde_json::to_vec(&alone).unwrap()).unwrap();
    let mut options = json!({"roster":f.0.join("roster.json"),"track":f.0.join("test.trk"),
        "palette":f.0.join("test.pal"),"no_scenery":true,"settings_file":settings,
        "hotlap":true,"calibration":true});
    let session = Session::new(&options, &f.0).unwrap();
    // Without lap history the player is expected at the configured baseline.
    let skills = reverserally_game::ai_pace::calibration_skills(100);
    let roster = &session.metadata.roster;
    assert_eq!(roster.len(), 1 + skills.len());
    assert_eq!(roster[0].profile_id.as_deref(), Some("player"));
    for (entry, skill) in roster[1..].iter().zip(&skills) {
        assert_eq!(
            (entry.is_ai(), entry.skill, &entry.label),
            (true, Some(*skill), &format!("AI {skill}"))
        );
        assert_eq!((entry.consistency, &entry.car), (10, &roster[0].car));
        assert!(entry.profile_id.is_none());
    }
    assert_eq!(
        session.world.skills[1..].to_vec(),
        skills.iter().copied().map(Some).collect::<Vec<_>>()
    );
    // A ghosted flying start for everyone, as in qualifying.
    assert!(session.world.hotlap && session.world.start_grid.is_none());
    let pole = session.world.cars[0].state.vec(0x58);
    assert!(
        session
            .world
            .cars
            .iter()
            .all(|car| car.state.vec(0x58) == pole)
    );
    assert!(session.metadata.launch_options.calibration);
    // The round's assignment is the player's alone.
    let assignment = &session.metadata.ai_skill_assignment;
    assert_eq!(assignment.drivers.len(), 1);
    assert!(!assignment.pending());
    let restored = Session::from_checkpoint(session.checkpoint().unwrap(), &json!({})).unwrap();
    reverserally_game::assert_same_fields!(&session.world, &restored.world);
    // A repeat reuses the capture and drives the same field.
    options["ai_skill_assignment"] = json!(session.metadata.ai_skill_assignment);
    let repeat = Session::new(&options, &f.0).unwrap();
    assert_eq!(repeat.metadata.roster, session.metadata.roster);
    // Calibration is a Hotlap for one human.
    options["hotlap"] = json!(false);
    assert!(Session::new(&options, &f.0).is_err());
    options["hotlap"] = json!(true);
    let pair = json!([
        {"profile_id":"player","car":"test.car","car_index":0,"controller":"human"},
        {"car":"test.car","car_index":0,"controller":"ai","skill":90}
    ]);
    fs::write(f.0.join("roster.json"), serde_json::to_vec(&pair).unwrap()).unwrap();
    options["ai_skill_assignment"] = Value::Null;
    assert!(Session::new(&options, &f.0).is_err());
}

#[test]
fn hotlap_and_qualifying_share_their_start_pose_without_changing_logical_grid() {
    for count in [6, 24] {
        let (f, _) = rolling_start::fixture(count, false);
        let settings = f.0.join("settings.json");
        let mut config = reverserally_game::settings::GameSettings::default();
        config.game.extended_starting_grid = count > 6;
        reverserally_game::settings::save(&settings, &config).unwrap();
        let roster = (0..count)
        .map(|i| json!({"car":"test.car","car_index":0,"controller":"human","grid_slot":count-1-i,"input_slot":i}))
        .collect::<Vec<_>>();
        fs::write(
            f.0.join("roster.json"),
            serde_json::to_vec(&roster).unwrap(),
        )
        .unwrap();
        let mut options = json!({"roster":f.0.join("roster.json"),"track":f.0.join("test.trk"),
        "palette":f.0.join("test.pal"),"no_scenery":true,"settings_file":settings});
        let normal = Session::new(&options, &f.0).unwrap();
        let first = normal.world.cars[count - 1].state.vec(0x58);
        assert_ne!(normal.world.cars[0].state.vec(0x58), first);
        for qualifier in [
            Value::Null,
            json!({"distance":"laps","length":1}),
            json!({"distance":"laps","length":999}),
            json!({"distance":"minutes","length":1}),
        ] {
            options["hotlap"] = json!(true);
            options["qualifying"] = qualifier;
            let session = Session::new(&options, &f.0).unwrap();
            if options["qualifying"]["distance"] == "laps" {
                assert_eq!(
                    u64::from(session.metadata.launch_options.laps.unwrap()),
                    options["qualifying"]["length"].as_u64().unwrap() + 1
                );
                let mut obsolete = session.checkpoint().unwrap();
                obsolete.laps =
                    serde_json::from_value(options["qualifying"]["length"].clone()).unwrap();
                obsolete.metadata.launch_options.laps = obsolete.laps;
                assert!(Session::from_checkpoint(obsolete, &json!({})).is_err());
            }
            assert!(session.world.cars.iter().all(|c| c.state.vec(0x58)
                == if options["qualifying"].is_null() {
                    first
                } else {
                    session.world.cars[0].state.vec(0x58)
                }));
            assert_eq!(session.metadata.roster, normal.metadata.roster);
            assert!(session.world.start_grid.is_none());
            let checkpoint = f.save(&session);
            let restored = Session::new(&json!({"resume_checkpoint":&checkpoint}), &f.0).unwrap();
            fs::remove_file(checkpoint).unwrap();
            reverserally_game::assert_same_fields!(&session.world, &restored.world);
        }
        fs::write(
            f.0.join("roster.json"),
            serde_json::to_vec(&vec![roster[count - 1].clone()]).unwrap(),
        )
        .unwrap();
        options["qualifying"] = Value::Null;
        options["start_index"] = json!(5);
        let solo = Session::new(&options, &f.0).unwrap();
        assert_eq!(solo.world.cars[0].state.vec(0x58), first);
        assert_eq!(solo.metadata.source.start_index, 0);
    }
}

#[test]
fn multi_lap_rally_skips_pair_collisions_and_restores_the_same_world() {
    use reverserally_game::physics::{step, vehicle};
    let f = Fixture::with_race_gates(true);
    // Human controls keep AI avoidance from masking a collision.
    fs::write(
        f.0.join("roster.json"),
        serde_json::to_vec(&json!([
            {"car":"test.car","car_index":0,"controller":"human","input_slot":0},
            {"car":"test.car","car_index":0,"controller":"human","input_slot":1}
        ]))
        .unwrap(),
    )
    .unwrap();
    let settings_path = f.0.join("settings.json");
    let mut config = reverserally_game::settings::read(&settings_path).unwrap();
    config.consumables = reverserally_game::physics::world::Settings {
        tyre_wear: 100,
        fuel_use: 100,
        damage: 100,
        car_collision_damage: 100,
        scenery_collision_damage: 100,
        fuel_mass: 100,
        terminal_damage: false,
    };
    reverserally_game::settings::save(&settings_path, &config).unwrap();
    let saved_settings = fs::read(&settings_path).unwrap();
    let keys = [[false; 4]; 2];
    for rally in [false, true] {
        for laps in [1, 2] {
            let mut live = Session::new(
                &json!({
                    "roster":f.0.join("roster.json"),"track":f.0.join("test.trk"),
                    "palette":f.0.join("test.pal"),"settings_file":settings_path,
                    "no_scenery":true,"laps":laps,
                    "rally":{"enabled":rally,"start_interval":1.0}
                }),
                &f.0,
            )
            .unwrap();
            assert!(!live.world.hotlap);
            assert_eq!(
                serde_json::to_value(live.world.settings).unwrap(),
                serde_json::to_value(config.consumables).unwrap()
            );
            // Clear pole and consume every tick until both cars are released
            // and ordinary start overlap protection has ended.
            let mut position = live.world.cars[0].state.vec(0x58);
            position[0] += 10.;
            live.world.cars[0].state.set_vec(0x58, position);
            for _ in 0..101 {
                step::advance(&mut live.world, &keys).unwrap();
            }
            assert!((0..2).all(|i| !live.world.waiting(i) && !live.world.ghost(i)));
            let bindings = live.world.cars[1].state.raw[0x48..0x58].to_vec();
            live.world.cars[1].state = live.world.cars[0].state.clone();
            live.world.cars[1].state.raw[0x48..0x58].copy_from_slice(&bindings);
            let mut position = live.world.cars[1].state.vec(0x58);
            position[0] += 0.4;
            live.world.cars[1].state.set_vec(0x58, position);
            live.world.cars[1].state.set_vec(0x64, [-5., 0., 0.]);
            let mut restored =
                Session::from_checkpoint(live.checkpoint().unwrap(), &json!({})).unwrap();
            reverserally_game::assert_same_fields!(&live.world, &restored.world);
            for session in [&mut live, &mut restored] {
                let events = step::advance_observed(&mut session.world, &keys, None).unwrap();
                assert_eq!(
                    events.contacts.is_empty(),
                    rally && laps > 1,
                    "rally {rally}, laps {laps}"
                );
                let mut car = session.world.cars[0].clone();
                let damage = car.state.u16(0xe2);
                vehicle::scenery_impact(&mut car, &mut session.world, 100., [0.; 3], false);
                assert!(car.state.u16(0xe2) > damage);
                assert!(session.world.impact > 0.);
            }
            reverserally_game::assert_same_fields!(&live.world, &restored.world);
        }
    }
    assert_eq!(fs::read(&settings_path).unwrap(), saved_settings);
}

#[test]
fn hotlap_skips_pair_response_but_preserves_environment_contacts() {
    use reverserally_game::physics::{step, vehicle};
    let f = Fixture::new();
    // Use humans so AI traffic avoidance cannot hide a pair collision.
    fs::write(
        f.0.join("roster.json"),
        serde_json::to_vec(&json!([
            {"car":"test.car","car_index":0,"controller":"human","input_slot":0},
            {"car":"test.car","car_index":0,"controller":"human","input_slot":1}
        ]))
        .unwrap(),
    )
    .unwrap();
    let mut ghost = f.session().world;
    ghost.hotlap = true;
    ghost.cars[1].state = ghost.cars[0].state.clone();
    let mut position = ghost.cars[1].state.vec(0x58);
    position[0] += 0.4;
    ghost.cars[1].state.set_vec(0x58, position);
    ghost.cars[1].state.set_vec(0x64, [-5., 0., 0.]);
    let mut solid = ghost.clone();
    solid.hotlap = false;
    let keys = [[false; 4]; 2];
    let ghost_events = step::advance_observed(&mut ghost, &keys, None).unwrap();
    let solid_events = step::advance_observed(&mut solid, &keys, None).unwrap();
    assert!(ghost_events.contacts.is_empty());
    assert!(!solid_events.contacts.is_empty());
    assert_ne!(ghost.cars[0].state.raw, solid.cars[0].state.raw);
    // Fuel contributes no mass even while its gauge remains full.
    let full_mass = ghost.cars[0].state.get(0xc8);
    ghost.cars[0].state.set_u16(0xe0, 0);
    step::advance(&mut ghost, &keys).unwrap();
    assert_eq!(ghost.cars[0].state.get(0xc8), full_mass);
    assert_eq!(full_mass, ghost.cars[0].param(0xb0));
    let mut car = ghost.cars[0].clone();
    // An environmental impact still occurs without causing hotlap damage.
    vehicle::impact(&mut car, &mut ghost, 100., [0.; 3], false);
    assert_eq!(car.state.u16(0xe2), 0);
    assert!(ghost.impact > 0.);
}

#[test]
fn retained_restore_shares_constants_and_unchanged_pages_and_rejects_corruption() {
    use reverserally_game::{
        physics::{persistence, terrain::Heightmap},
        recording::Schema,
    };
    fn span(schema: &Schema, image: &[u8], wanted: &str) -> std::ops::Range<usize> {
        let mut at = 0;
        for (path, _) in schema.fields() {
            let len = u32::from_le_bytes(image[at..at + 4].try_into().unwrap()) as usize;
            if path == wanted {
                return at + 4..at + 4 + len;
            }
            at += 4 + len;
        }
        panic!("Missing {wanted}");
    }
    let fixture = Fixture::new();
    for gr2 in [false, true] {
        let mut live = fixture.session();
        live.metadata.launch_options.minutes = Some(1);
        if gr2 {
            let samples = (0..65536)
                .flat_map(|_| (-0.0_f32).to_le_bytes())
                .collect::<Vec<_>>();
            live.world.heightmap = Heightmap::new(&samples, live.world.drawing.size)
                .unwrap()
                .into();
            live.world.material = vec![0; 2048 * 2048].into();
        }
        let mut objects = live.world.objects.iter().cloned().collect::<Vec<_>>();
        objects.extend((0..1024).map(|_| ObjectRecord::default()));
        let static_slot = objects.len() - 128;
        let moving_slot = objects.len();
        objects.push(moving_cone(gr2));
        live.world.objects = objects.into();
        let schema = Schema::new(&live.world);
        let mut selected = live.world.clone();
        selected.laps += 2;
        selected.material[4096] ^= 1;
        selected.drawing.base[0] ^= 1;
        selected.drawing.pixels[0] ^= 1;
        selected.drawing.depth[0] ^= 1;
        selected.objects[moving_slot].set_vec(4, [1., 0., 2.]);
        if gr2 {
            selected.objects[moving_slot].set_vec(16, [0., 0.75, 1.]);
        }
        let image = schema.capture(&selected, &Value::Null).unwrap();
        let before = live.world.fields();
        let mut template = live.world.clone();
        template.laps = selected.laps;
        let reference =
            persistence::restore_binary(&template, schema.decode_binary(&image).unwrap().0)
                .unwrap();
        for schema in [&schema, &Schema::parse(&schema.value()).unwrap()] {
            let restored = live.fork_recorded(schema, &image).unwrap();
            reverserally_game::assert_same_fields!(restored.world, reference);
            assert!(restored.world.heightmap.ptr_eq(&live.world.heightmap));
            assert!(restored.world.ai_racing.ptr_eq(&live.world.ai_racing));
            assert!(restored.world.ai_pit.ptr_eq(&live.world.ai_pit));
            assert!(restored.world.limiters.ptr_eq(&live.world.limiters));
            assert!(std::ptr::eq(
                &restored.world.objects[static_slot],
                &live.world.objects[static_slot]
            ));
            assert!(!std::ptr::eq(
                &restored.world.objects[moving_slot],
                &live.world.objects[moving_slot]
            ));
            assert!(std::ptr::eq(
                &restored.world.material[0],
                &live.world.material[0]
            ));
            assert!(!std::ptr::eq(
                &restored.world.material[4096],
                &live.world.material[4096]
            ));
            assert!(std::ptr::eq(
                &restored.world.drawing.base[4096],
                &live.world.drawing.base[4096]
            ));
            assert!(std::ptr::eq(
                &restored.world.drawing.pixels[4096],
                &live.world.drawing.pixels[4096]
            ));
            assert!(std::ptr::eq(
                &restored.world.drawing.depth[4096],
                &live.world.drawing.depth[4096]
            ));
            let again = restored.fork_prediction(schema, &image).unwrap();
            assert!(std::ptr::eq(
                &again.world.objects[moving_slot],
                &restored.world.objects[moving_slot]
            ));
            assert!(std::ptr::eq(
                &again.world.material[4096],
                &restored.world.material[4096]
            ));
            // Invalid dynamic state must not mutate the parked world or be accepted
            // just because its static session identity was already admitted.
            for (path, offset, byte) in [("/world/material", 0, 255), ("/cars/0", 0xd8, 255)] {
                let mut bad = image.clone();
                let range = span(schema, &bad, path);
                bad[range.start + offset] = byte;
                assert!(live.fork_prediction(schema, &bad).is_err());
            }
            let mut bad = image.clone();
            let objects = span(schema, &bad, "/objects");
            let cone = objects.end - 52;
            bad[cone + 28] = 0;
            assert!(live.fork_prediction(schema, &bad).is_err());
            if gr2 {
                let mut bad = image.clone();
                // A zero direction cannot define the cone's tumble plane.
                bad[cone + 16..cone + 28].fill(0);
                assert!(live.fork_prediction(schema, &bad).is_err());
            }
            assert!(
                live.fork_prediction(schema, &image[..image.len() - 1])
                    .is_err()
            );
            assert_eq!(live.world.fields(), before);
        }
        live.world.objects[static_slot].raw[1] = 1;
        assert!(live.fork_prediction(&schema, &image).is_err());
        live.world.objects[static_slot].raw[1] = 0;
        live.world.heightmap.samples[0] ^= 1;
        assert!(live.fork_prediction(&schema, &image).is_err());
    }
}

#[test]
fn retained_binary_world_forks_loaded_context_transactionally_and_preserves_next_ticks() {
    let f = Fixture::new();
    assert_retained_binary_world_fork(f.session());
}

#[test]
fn retained_binary_world_gr2_fork_preserves_restart_and_next_ticks() {
    let f = Fixture::new();
    let track = f.0.join("aragon.track");
    fs::copy(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/tracks/RR/Aragon.track"),
        &track,
    )
    .unwrap();
    let live = Session::new(&json!({"roster":f.0.join("roster.json"),"track":track,"palette":f.0.join("test.pal"),"no_scenery":true,"settings_file":f.0.join("settings.json")}), &f.0).unwrap();
    assert_retained_binary_world_fork(live);
}

fn assert_retained_binary_world_fork(mut live: Session) {
    request(&mut live, 1, "init", json!({})).unwrap();
    let initial = live.checkpoint().unwrap();
    let controls = json!({"Player":[1,0,0,0],"Jukka da Kre":[0,0,0,0]});
    request(
        &mut live,
        2,
        "step",
        json!({"controls":vec![controls.clone();25]}),
    )
    .unwrap();
    let schema = reverserally_game::recording::Schema::new(&live.world);
    let retained = schema.capture(&live.world, &Value::Null).unwrap();
    request(
        &mut live,
        3,
        "step",
        json!({"controls":vec![controls.clone();25]}),
    )
    .unwrap();
    let expected = live.world.fields();
    let mut resumed = live.fork_recorded(&schema, &retained).unwrap();
    let (cached, _) = live.launch(&json!({"no_scenery":true})).unwrap();
    let expected_frame =
        reverserally_game::session::observation::Frame::from_world(&resumed.world).unwrap();
    let expected_material: Vec<_> = resumed.world.material.iter().copied().collect();
    let (launch, observations) = resumed.initialize_cached(&cached).unwrap();
    assert_eq!(observations.frame, expected_frame);
    assert_eq!(observations.material, expected_material);
    observations.scene.validate(0, 0).unwrap();
    observations.particles.validate(0, 0).unwrap();
    assert_eq!(launch.visuals, cached.visuals);
    assert_eq!(launch.track, cached.track);
    assert!(launch.controls.is_none());
    assert_eq!(resumed.tick, 0);
    assert_eq!(resumed.world.tick, 25);
    request(
        &mut resumed,
        2,
        "step",
        json!({"controls":vec![controls;25]}),
    )
    .unwrap();
    assert_eq!(resumed.world.fields(), expected);
    assert_eq!(live.world.fields(), expected);
    request(&mut resumed, 3, "reset", json!({})).unwrap();
    assert_eq!(resumed.tick, 0);
    assert_eq!(resumed.world.tick, 0);
    assert_eq!(resumed.checkpoint().unwrap(), initial);
    let mut corrupt = retained;
    let mut at = 0;
    for (path, _) in schema.fields() {
        let n = u32::from_le_bytes(corrupt[at..at + 4].try_into().unwrap()) as usize;
        if path == "/world/material" {
            corrupt[at + 4] = 255;
            break;
        }
        at += 4 + n;
    }
    assert!(live.fork_recorded(&schema, &corrupt).is_err());
    assert_eq!(live.world.fields(), expected);
}

#[test]
fn collision_damage_overrides_route_independently_and_preserve_impact_effects() {
    use reverserally_game::physics::{collision, pair_generated, vehicle, world::Settings};
    let fixture = Fixture::new();
    let base = fixture.session().world;
    for kind in 0..4 {
        let run = |settings: Settings| {
            let mut w = base.clone();
            w.settings = settings;
            let mut a = w.cars[0].clone();
            let mut b = a.clone();
            a.state.set_vec(0x58, [50., 1., 50.]);
            b.state.set_vec(0x58, [51., 1., 50.]);
            a.state.set_vec(0x64, [200., 0., 0.]);
            b.state.set_vec(0x64, [-200., 0., 0.]);
            match kind {
                0 => {
                    assert!(pair_generated::pair(&mut a, &mut b, &mut w));
                }
                1 | 2 => {
                    a.state.set_vec(0x58, [0.5, 1., 50.]);
                    a.state.set_vec(0x64, [-200., 0., 0.]);
                    let response = collision::Response {
                        thickness: 1.,
                        friction: 1.,
                        bounce: 0.5,
                        correction: 0.03,
                    };
                    if kind == 1 {
                        assert!(
                            collision::plane(&mut a, &mut w, [0., 0., 50.], [1., 0., 0.], response)
                                .active
                        );
                    } else {
                        assert!(
                            collision::radial(
                                &mut a,
                                &mut w,
                                [0., 0., 50.],
                                Some([0., 1., 0.]),
                                response
                            )
                            .active
                        );
                    }
                }
                // Other impacts, including the terrain stage, retain general Damage.
                _ => vehicle::impact(&mut a, &mut w, 1000., [0.; 3], false),
            }
            (a, b, w)
        };
        let (a, b, effects) = run(Settings {
            damage: 100,
            ..Default::default()
        });
        let damage = [a.state.u16(0xe2), b.state.u16(0xe2)];
        assert!(damage.iter().any(|&v| v > 0), "contact kind {kind}");
        for (general, car, scenery, enabled) in [
            (100, -7, -3, true),
            (100, 0, -1, kind != 0),
            (100, -1, 0, kind == 0 || kind == 3),
            (0, 100, -1, kind == 0),
            (0, -1, 100, kind == 1 || kind == 2),
        ] {
            let (actual, other, w) = run(Settings {
                damage: general,
                car_collision_damage: car,
                scenery_collision_damage: scenery,
                ..Default::default()
            });
            assert_eq!(
                [actual.state.u16(0xe2), other.state.u16(0xe2)],
                if enabled { damage } else { [0, 0] }
            );
            assert_eq!(w.impact.to_bits(), effects.impact.to_bits());
            assert_eq!(w.ring, effects.ring);
            assert_eq!(w.rng.cursor, effects.rng.cursor);
            assert_eq!(
                w.particles.iter().map(|p| p.raw).collect::<Vec<_>>(),
                effects.particles.iter().map(|p| p.raw).collect::<Vec<_>>()
            );
        }
    }
}

#[test]
fn ai_without_pits_starts_circuits_rally_and_network_sessions_with_consumables() {
    for extended in [false, true] {
        for mode in ["circuit", "rally", "network"] {
            let f = Fixture::with_race_gates(true);
            if mode == "network" {
                fs::write(
                    f.0.join("roster.json"),
                    serde_json::to_vec(&json!([
                        {"car":"test.car","car_index":0,"controller":"human","input_slot":0},
                        {"car":"test.car","car_index":0,"controller":"human","input_slot":1}
                    ]))
                    .unwrap(),
                )
                .unwrap();
            }
            let path = f.0.join("settings.json");
            let mut config = reverserally_game::settings::read(&path).unwrap();
            config.consumables = reverserally_game::physics::world::Settings {
                fuel_use: 100,
                tyre_wear: 100,
                damage: 100,
                ..Default::default()
            };
            config.game.extended_starting_grid = extended;
            config.game.rally.enabled = mode == "rally";
            reverserally_game::settings::save(&path, &config).unwrap();
            let original = fs::read(&path).unwrap();
            let options = json!({"roster":f.0.join("roster.json"),"track":f.0.join("test.trk"),
                "palette":f.0.join("test.pal"),"settings_file":path,"no_scenery":true,
                "laps":3,"network_controllers":mode == "network"});
            let mut s = Session::new(&options, &f.0).unwrap();
            assert!(s.world.ai_pit.is_empty() && s.world.pits.is_empty());
            assert_eq!(s.metadata.settings, config.consumables);
            request(&mut s, 1, "init", json!({})).unwrap();
            let keys = input(&s);
            request(&mut s, 2, "step", json!({"controls":vec![keys.clone();20]})).unwrap();
            let mut resumed =
                Session::from_checkpoint(s.checkpoint().unwrap(), &json!({})).unwrap();
            reverserally_game::assert_same_fields!(&resumed.world, &s.world);
            request(&mut resumed, 1, "init", json!({})).unwrap();
            request(&mut s, 3, "step", json!({"controls":vec![keys.clone();20]})).unwrap();
            request(&mut resumed, 2, "step", json!({"controls":vec![keys;20]})).unwrap();
            reverserally_game::assert_same_fields!(&resumed.world, &s.world);
            assert_eq!(fs::read(&path).unwrap(), original);
        }
    }
}

#[test]
fn collision_overrides_survive_checkpoint_and_allow_ai_without_pits() {
    use reverserally_game::recording::{COMPATIBILITY, Reader, Schema, Writer};
    let f = Fixture::new();
    let path = f.0.join("overrides.json");
    let mut config = reverserally_game::settings::load(&path, true).unwrap();
    config.consumables.car_collision_damage = 75;
    config.consumables.scenery_collision_damage = 0;
    reverserally_game::settings::save(&path, &config).unwrap();
    let mut options = json!({"car":f.0.join("test.car"),"track":f.0.join("test.trk"),"palette":f.0.join("test.pal"),"settings_file":path,"no_scenery":true});
    let mut s = Session::new(&options, &f.0).unwrap();
    let ready = request(&mut s, 1, "init", json!({})).unwrap();
    let schema = Schema::new(&s.world);
    let initial_checkpoint = s.checkpoint().unwrap();
    let replay_path = f.0.join("overrides.rrr");
    let header = json!({"compatibility":COMPATIBILITY,"observation_schema":5,"schema":schema.value(),"checkpoint_hex":reverserally_game::assets::hex(&initial_checkpoint.encode().unwrap()),"ready":ready,"metadata":{}});
    let mut writer = Writer::new(
        &replay_path,
        header,
        schema.capture(&s.world, &Value::Null).unwrap(),
    )
    .unwrap();
    let controls = input(&s);
    let response = request(&mut s, 2, "step", json!({"controls":[controls.clone()]})).unwrap();
    writer
        .push_blocking(
            1,
            schema.capture(&s.world, &Value::Null).unwrap(),
            json!({"input":controls,"applied":response["events"][0]}),
        )
        .unwrap();
    writer.finish("completed").unwrap();
    let resumed = Session::from_checkpoint(s.checkpoint().unwrap(), &json!({})).unwrap();
    assert_eq!(resumed.world.settings.car_collision_damage, 75);
    assert_eq!(resumed.world.settings.scenery_collision_damage, 0);
    reverserally_game::assert_same_fields!(resumed.world, s.world);
    let mut reader = Reader::open(&replay_path).unwrap();
    reader.seek(1).unwrap();
    let continued = Session::from_checkpoint(reader.continuation().unwrap(), &json!({})).unwrap();
    reverserally_game::assert_same_fields!(continued.world, s.world);
    let mut regenerated = Session::from_checkpoint(initial_checkpoint, &json!({})).unwrap();
    request(&mut regenerated, 1, "step", json!({"controls":[controls]})).unwrap();
    reverserally_game::assert_same_fields!(regenerated.world, s.world);
    options["roster"] = json!(f.0.join("roster.json"));
    let ai = Session::new(&options, &f.0).unwrap();
    assert_eq!(ai.world.settings.car_collision_damage, 75);
    config.consumables.car_collision_damage = 0;
    config.consumables.scenery_collision_damage = 100;
    reverserally_game::settings::save(&path, &config).unwrap();
    let ai = Session::new(&options, &f.0).unwrap();
    assert_eq!(ai.world.settings.scenery_collision_damage, 100);
}

#[test]
fn format_maximum_objects_load_step_restore_and_replay() {
    use reverserally_game::{
        assets::track::{MAX_OBJECTS, Track},
        recording::{COMPATIBILITY, Reader, Schema, Writer},
    };
    let f = Fixture::new();
    let path = f.0.join("test.trk");
    let mut bytes = fs::read(&path).unwrap();
    let count_offset = 20 + 65 * 2 + 2 + 4096;
    bytes[count_offset..count_offset + 2].copy_from_slice(&u16::MAX.to_le_bytes());
    let mut scenery = vec![];
    for id in 6..MAX_OBJECTS {
        // Kind 31 emits no geometry. A cone in the final slot exercises scene
        // identities beyond the old limit without constructing a huge mesh.
        scenery.extend([if id == MAX_OBJECTS - 1 { 36 } else { 31 }, 0]);
        scenery.extend(0u16.to_le_bytes());
        scenery.extend(0u16.to_le_bytes());
        scenery.extend(0u16.to_le_bytes());
    }
    let object_end = count_offset + 2 + 6 * 8;
    bytes.splice(object_end..object_end, scenery);
    let end = bytes.len() as u32;
    bytes[4..8].copy_from_slice(&end.to_le_bytes());
    let mut track = Track::decode(&bytes).unwrap();
    assert_eq!(track.objects.len(), 65_535);
    track.validate_handling().unwrap();
    track.objects.push(track.objects.last().unwrap().clone());
    assert!(track.validate_handling().is_err());
    fs::write(&path, bytes).unwrap();

    let mut s = f.session();
    let ready = request(&mut s, 1, "init", json!({})).unwrap();
    assert_eq!(s.world.objects.len(), MAX_OBJECTS);
    let schema = Schema::new(&s.world);
    let initial = schema.capture(&s.world, &Value::Null).unwrap();
    let header = json!({"compatibility":COMPATIBILITY,"observation_schema":5,"schema":schema.value(),"checkpoint_hex":reverserally_game::assets::hex(&s.checkpoint().unwrap().encode().unwrap()),"ready":ready,"metadata":{}});
    let replay_path = f.0.join("maximum-objects.rrr");
    let mut writer = Writer::new(&replay_path, header, initial).unwrap();
    let keys = input(&s);
    let response = request(&mut s, 2, "step", json!({"controls":[keys.clone()]})).unwrap();
    let image = schema.capture(&s.world, &Value::Null).unwrap();
    writer
        .push_blocking(
            1,
            image.clone(),
            json!({"input":keys,"applied":response["events"][0],"transition":0}),
        )
        .unwrap();
    writer.finish("completed").unwrap();

    let restored =
        Session::from_checkpoint(s.checkpoint().unwrap(), &json!({"no_scenery":true})).unwrap();
    reverserally_game::assert_same_fields!(restored.world, s.world);
    let mut reader = Reader::open(&replay_path).unwrap();
    reader.seek(1).unwrap();
    assert_eq!(reader.image, image);
    let observed = reader.observation(0).unwrap();
    assert_eq!(observed.scene.objects.len(), 1);
    assert_eq!(observed.scene.objects[0].id, MAX_OBJECTS - 1);
    let mut invalid_scene = observed.scene;
    invalid_scene.objects[0].id = MAX_OBJECTS;
    assert!(
        invalid_scene
            .validate(invalid_scene.generation, invalid_scene.tick)
            .unwrap_err()
            .to_string()
            .contains("object identity")
    );
    let resumed =
        Session::from_checkpoint(reader.continuation().unwrap(), &json!({"no_scenery":true}))
            .unwrap();
    reverserally_game::assert_same_fields!(resumed.world, s.world);

    let duplicate = s.world.objects.last().unwrap().clone();
    s.world.objects.push(duplicate);
    assert!(
        schema
            .capture(&s.world, &Value::Null)
            .unwrap_err()
            .to_string()
            .contains("object count")
    );
}

#[test]
fn nonfinite_legacy_normals_survive_checkpoint_and_complete_world_continuation() {
    let f = Fixture::new();
    let path = f.0.join("test.car");
    let mut bytes = fs::read(&path).unwrap();
    let mut definition = Definition::from_bytes(&bytes[8..]).unwrap();
    definition.raw[0xbc] = 3;
    definition.raw[0xbe] = 3;
    definition.raw[0xc1..0xc4].copy_from_slice(&[0, 1, 2]);
    definition.set_vec(0x18c, [1., 0., 0.]);
    definition.set_vec(0x198, [0., 1., 0.]);
    definition.set_vec(0x2e8, [0., f32::from_bits(0xffff_ffff), f32::INFINITY]);
    bytes[8..].copy_from_slice(&definition.raw);
    fs::write(&path, &bytes).unwrap();
    let options = json!({"car":path,"track":f.0.join("test.trk"),"palette":f.0.join("test.pal"),"no_scenery":true,"settings_file":f.0.join("settings.json")});
    let mut live = Session::new(&options, &f.0).unwrap();
    let controls = json!({"Player":[1,0,0,0]});
    request(
        &mut live,
        1,
        "step",
        json!({"controls":vec![controls.clone(); 20]}),
    )
    .unwrap();
    assert_eq!(live.world.cars[0].definition.raw, definition.raw);
    assert_eq!(fs::read(&path).unwrap(), bytes);
    let checkpoint = live.checkpoint().unwrap();
    fs::remove_file(&path).unwrap();
    let mut restored = Session::from_checkpoint(checkpoint, &json!({"no_scenery":true})).unwrap();
    reverserally_game::assert_same_fields!(restored.world, live.world);
    request(
        &mut live,
        2,
        "step",
        json!({"controls":vec![controls.clone(); 20]}),
    )
    .unwrap();
    request(
        &mut restored,
        1,
        "step",
        json!({"controls":vec![controls; 20]}),
    )
    .unwrap();
    reverserally_game::assert_same_fields!(restored.world, live.world);
    assert_eq!(restored.world.cars[0].definition.raw, definition.raw);
}

#[test]
fn gr1_grid_markers_preserve_starts_scenery_and_complete_worlds() {
    use reverserally_game::assets::{catalog, track::Track, visual};
    let f = Fixture::new();
    let path = f.0.join("test.trk");
    let mut bytes = fs::read(&path).unwrap();
    let count_offset = 20 + 65 * 2 + 2 + 4096;
    let grid_offset = count_offset + 2;
    // A genuine kind-1 wall after the grid must remain visible and physical.
    bytes[count_offset..grid_offset].copy_from_slice(&7u16.to_le_bytes());
    let mut wall = vec![1, 0];
    for value in [512u16, 512, 0] {
        wall.extend(value.to_le_bytes());
    }
    bytes.splice(grid_offset + 6 * 8..grid_offset + 6 * 8, wall);
    let end = bytes.len() as u32;
    bytes[4..8].copy_from_slice(&end.to_le_bytes());
    fs::write(&path, &bytes).unwrap();
    let options = json!({"car":f.0.join("test.car"),"car_index":0,"track":path,"palette":f.0.join("test.pal"),"scenery_cache":"off","settings_file":f.0.join("settings.json"),"seed":7});
    let baseline = Session::new(&options, &f.0).unwrap();
    let preview = visual::preview(&options).unwrap();
    assert_eq!(
        preview["track"]["scenery"]["rendered_objects"],
        json!({"1":1})
    );
    for markers in [[1; 6], [0, 1, 0, 1, 0, 1]] {
        for (i, kind) in markers.into_iter().enumerate() {
            bytes[grid_offset + i * 8] = kind;
        }
        fs::write(&path, &bytes).unwrap();
        let track = Track::decode(&bytes).unwrap();
        track.validate_handling().unwrap();
        assert_eq!(track.raw, bytes);
        let decoded = track.decoded_value();
        assert_eq!(decoded["starts"].as_array().unwrap().len(), 6);
        assert_eq!(decoded["omitted_objects"], json!({"1":1}));
        for (i, kind) in markers.into_iter().enumerate() {
            assert_eq!(decoded["starts"][i]["kind"], kind);
            assert_eq!(
                decoded["starts"][i]["raw_position"],
                preview["track"]["starts"][i]["raw_position"]
            );
        }
        let menu = catalog::catalog(&f.0, &f.0, None, None);
        assert!(menu["tracks"][0].get("error").is_none());
        let actual_preview = visual::preview(&options).unwrap();
        assert_eq!(
            actual_preview["track"]["scenery"],
            preview["track"]["scenery"]
        );
        let mut actual = Session::new(&options, &f.0).unwrap();
        let mut expected = baseline.clone();
        for tick in 0..=100 {
            let mut comparable = actual.world.clone();
            for (i, kind) in markers.into_iter().enumerate() {
                assert_eq!(comparable.objects[i].raw[0], kind);
                comparable.objects[i].raw[0] = 0;
            }
            reverserally_game::assert_same_fields!(comparable, expected.world, "tick {tick}");
            if tick < 100 {
                let controls = json!({"Player":[1,0,0,0]});
                for session in [&mut actual, &mut expected] {
                    request(session, tick + 1, "step", json!({"controls":[controls]})).unwrap();
                }
            }
        }
        let mut restored =
            Session::from_checkpoint(actual.checkpoint().unwrap(), &options).unwrap();
        reverserally_game::assert_same_fields!(restored.world, actual.world);
        let controls = input(&actual);
        request(&mut actual, 101, "step", json!({"controls":[controls]})).unwrap();
        request(&mut restored, 1, "step", json!({"controls":[controls]})).unwrap();
        reverserally_game::assert_same_fields!(restored.world, actual.world);
        assert_eq!(fs::read(&path).unwrap(), bytes);
        let mut reversed = track.clone();
        // The fixture has no race gates, so exercise reversal with explicit gates.
        reversed.checkpoints = vec![[400, 600, 650, 600], [650, 450, 400, 450]];
        reversed.reverse().unwrap();
        assert_eq!(reversed.raw, bytes);
        assert_eq!(reversed.decoded_value()["starts"][0]["kind"], markers[5]);
        let mut invalid = track;
        invalid.objects[0].kind = 36;
        assert!(invalid.validate_handling().is_err());
        invalid.objects[0].kind = 1;
        invalid.objects[0].x = 1025;
        assert!(invalid.validate_handling().is_err());
        invalid.objects[0].x = 512;
        invalid.objects[6].kind = 0;
        assert!(invalid.validate_handling().is_err());
    }
}

#[test]
fn reserved_land_and_outside_scenery_load_and_restore() {
    let f = Fixture::new();
    let path = f.0.join("test.trk");
    let mut bytes = fs::read(&path).unwrap();
    bytes[8] = 200;
    // Fixture has 65 land runs, followed by the 4096-byte heightmap.
    let height_count = 20 + 65 * 2;
    bytes[height_count + 2..height_count + 2 + 4096].fill(128);
    let object_count = height_count + 2 + 4096;
    bytes[object_count..object_count + 2].copy_from_slice(&7u16.to_le_bytes());
    let mut stand = vec![14, 0];
    stand.extend(768u16.to_le_bytes());
    stand.extend(1038u16.to_le_bytes());
    stand.extend(0u16.to_le_bytes());
    let object_end = object_count + 2 + 6 * 8;
    bytes.splice(object_end..object_end, stand);
    let end = bytes.len() as u32;
    bytes[4..8].copy_from_slice(&end.to_le_bytes());
    let options = json!({"roster":f.0.join("roster.json"),"track":path,"palette":f.0.join("test.pal"),"scenery_cache":"off","settings_file":f.0.join("settings.json")});
    let mut expected = None;
    for kind in 13..=15 {
        for word in bytes[20..height_count].as_chunks_mut::<2>().0 {
            word[0] = (word[0] & 0xf0) | kind;
        }
        fs::write(&path, &bytes).unwrap();
        let mut s = Session::new(&options, &f.0).unwrap();
        // Original loader retains authored X/Z and clamps terrain sampling only.
        assert_eq!(s.world.objects[6].vec(4), [150., 6.4, 202.734_38]);
        assert!(s.world.material.iter().all(|&v| v == 16));
        if let Some(fields) = &expected {
            assert_eq!(&s.world.fields(), fields);
        } else {
            expected = Some(s.world.fields());
        }
        let controls = input(&s);
        request(&mut s, 1, "step", json!({"controls":[controls]})).unwrap();
        let restored =
            Session::from_checkpoint(s.checkpoint().unwrap(), &json!({"scenery_cache":"off"}))
                .unwrap();
        reverserally_game::assert_same_fields!(s.world, restored.world);
        let mut decoded = reverserally_game::assets::track::Track::decode(&bytes).unwrap();
        assert_eq!(decoded.decoded_value()["unknown_land_ids"], json!([]));
        decoded.objects[6].x = u16::MAX;
        decoded.objects[6].z = u16::MAX;
        decoded.validate_handling().unwrap();
        decoded.objects[0].z = 1038;
        assert!(decoded.validate_handling().is_err());
        decoded.objects[0].z = 512;
        decoded.land[0] = 16;
        assert!(decoded.validate_handling().is_err());
    }
    assert_eq!(
        reverserally_game::assets::track::LAND_PALETTE[13..],
        [67; 3]
    );
}

#[test]
fn kilometer_launch_uses_stored_length_and_keeps_large_ai_horizon() {
    let f = Fixture::new();
    let path = f.0.join("test.trk");
    let mut bytes = fs::read(&path).unwrap();
    let end = bytes.len();
    bytes[end - 4..end].copy_from_slice(&250u32.to_le_bytes());
    fs::write(&path, &bytes).unwrap();
    let options = json!({"roster":f.0.join("roster.json"),"track":path,"palette":f.0.join("test.pal"),"no_scenery":true,"kilometers":999});
    let mut s = Session::new(&options, &f.0).unwrap();
    let mut decoded = reverserally_game::assets::track::Track::decode(&bytes).unwrap();
    assert_eq!(decoded.calculated_lap_length_meters(), 187);
    assert_eq!(decoded.ai_track_length(), 250);
    decoded.heights.fill(255);
    decoded.pit_line = vec![[0, 0], [1024, 1024]];
    assert_eq!(decoded.calculated_lap_length_meters(), 187);
    assert_eq!(s.world.laps, 3997);
    assert_eq!(s.metadata.launch_options.laps, Some(3997));
    assert_eq!(s.metadata.launch_options.kilometers, Some(999));
    let keys: Value = s
        .world
        .ids
        .iter()
        .map(|id| (id.clone(), json!([0, 0, 0, 0])))
        .collect::<serde_json::Map<_, _>>()
        .into();
    request(
        &mut s,
        1,
        "step",
        json!({"controls":[keys],"race_context":{"tick":0,"laps":3997,"completed":[0,0]}}),
    )
    .unwrap();
    let restored = Session::from_checkpoint(s.checkpoint().unwrap(), &json!({})).unwrap();
    reverserally_game::assert_same_fields!(s.world, restored.world);
    for field in ["laps", "minutes"] {
        let mut conflict = options.clone();
        conflict[field] = json!(1);
        assert!(Session::new(&conflict, &f.0).is_err());
    }
    bytes[end - 4..end].fill(0);
    fs::write(&path, bytes).unwrap();
    assert!(Session::new(&options, &f.0).is_err());
    let mut laps = options.clone();
    laps["kilometers"] = Value::Null;
    laps["laps"] = json!(3);
    assert!(Session::new(&laps, &f.0).is_ok());
}

#[test]
fn timed_ai_horizon_finishes_lapped_cars_and_restores_complete_world() {
    let f = Fixture::new();
    let mut s = Session::new(&json!({"roster":f.0.join("roster.json"),"track":f.0.join("test.trk"),"palette":f.0.join("test.pal"),"no_scenery":true,"minutes":1}), &f.0).unwrap();
    let keys: Value = s
        .world
        .ids
        .iter()
        .map(|id| (id.clone(), json!([0, 0, 0, 0])))
        .collect::<serde_json::Map<_, _>>()
        .into();
    for (id, laps, completed, finished) in [
        (1, 999, vec![0, 0], vec![false, false]),
        (2, 1000, vec![1, 1], vec![false, false]),
        (3, 3, vec![2, 1], vec![false, false]),
        (4, 3, vec![3, 2], vec![true, true]),
    ] {
        let tick = s.tick;
        request(&mut s, id, "step", json!({"controls":[keys.clone()],"race_context":{"tick":tick,"laps":laps,"completed":completed,"timed":true,"finished":finished}})).unwrap();
        assert_eq!(s.world.laps, laps);
        let restored = Session::from_checkpoint(s.checkpoint().unwrap(), &json!({})).unwrap();
        reverserally_game::assert_same_fields!(s.world, restored.world);
    }
    assert_eq!(s.world.cars[1].state.raw[2], 2);
    let before = s.world.fields();
    let tick = s.tick;
    assert!(request(&mut s, 5, "step", json!({"controls":[keys],"race_context":{"tick":tick,"laps":0,"completed":[3,2],"timed":true,"finished":[true,true]}})).is_err());
    assert_eq!(s.world.fields(), before);
    let mut cp = s.checkpoint().unwrap();
    cp.metadata.launch_options.minutes = None;
    assert!(Session::from_checkpoint(cp, &json!({})).is_err());
}
#[test]
fn fixed_race_flags_put_lapped_and_dnf_ai_into_finished_driving() {
    let f = Fixture::new();
    let mut s = Session::new(&json!({"roster":f.0.join("roster.json"),"track":f.0.join("test.trk"),"palette":f.0.join("test.pal"),"no_scenery":true,"laps":3}), &f.0).unwrap();
    let keys = input(&s);
    request(&mut s, 1, "step", json!({"controls":[keys.clone()],"race_context":{"tick":0,"laps":3,"completed":[0,1],"finished":[false,true]}})).unwrap();
    assert_eq!(s.world.cars[1].state.raw[2], 2);
    assert_eq!(s.world.cars[1].state.u16(0xd4), 1);
    let restored = Session::from_checkpoint(s.checkpoint().unwrap(), &json!({})).unwrap();
    reverserally_game::assert_same_fields!(s.world, restored.world);
    let before = s.world.fields();
    assert!(request(&mut s, 2, "step", json!({"controls":[keys],"race_context":{"tick":1,"laps":3,"completed":[0,1],"finished":[true]}})).is_err());
    assert_eq!(s.world.fields(), before);
}

fn input(s: &Session) -> Value {
    Value::Object(
        s.world
            .ids
            .iter()
            .enumerate()
            .map(|(i, id)| {
                (
                    id.clone(),
                    json!([u8::from(s.world.skills[i].is_none()), 0, 0, 0]),
                )
            })
            .collect(),
    )
}

fn expanded_settings(fuel_use: u8, fuel_mass: u8) -> reverserally_game::settings::GameSettings {
    let mut config = reverserally_game::settings::GameSettings::default();
    config.game.extended_starting_grid = true;
    // These fixtures were timed against the fixed default; Auto has its own tests.
    config.game.extended_grid_wave_time = reverserally_game::physics::start_grid::WaveChoice::Fixed(
        reverserally_game::physics::start_grid::WaveTime::default(),
    );
    config.consumables.fuel_use = fuel_use;
    config.consumables.fuel_mass = fuel_mass;
    config
}

fn wave_session(f: &Fixture, count: usize) -> Session {
    // Fixture layout has six grid records followed by pit/checkpoint counts.
    let mut bytes = fs::read(f.0.join("test.trk")).unwrap();
    let checkpoint_count = 8 + 12 + 65 * 2 + 2 + 4096 + 2 + 6 * 8 + 1;
    assert_eq!(bytes[checkpoint_count], 0);
    bytes[checkpoint_count] = 2;
    let gates: Vec<_> = [900u16, 0, 900, 1024, 850, 0, 850, 1024]
        .into_iter()
        .flat_map(u16::to_le_bytes)
        .collect();
    bytes.splice(checkpoint_count + 1..checkpoint_count + 1, gates);
    let len = bytes.len() as u32;
    bytes[4..8].copy_from_slice(&len.to_le_bytes());
    fs::write(f.0.join("test.trk"), bytes).unwrap();
    let roster: Vec<_> = (0..count)
        .map(|i| {
            if i < 6 {
                json!({"car":"test.car","car_index":0,"input_slot":0})
            } else {
                json!({"car":"test.car","car_index":0,"controller":"ai","skill":100})
            }
        })
        .collect();
    fs::write(
        f.0.join("roster.json"),
        serde_json::to_vec(&roster).unwrap(),
    )
    .unwrap();
    fs::write(
        f.0.join("settings.json"),
        serde_json::to_vec(&expanded_settings(0, 0)).unwrap(),
    )
    .unwrap();
    f.session()
}

fn pit_session(f: &Fixture) -> Session {
    shared_pit_session(f, 12, 1)
}

#[test]
fn fresh_grids_share_forecast_tyre_fitting_across_humans_ai_and_restoration() {
    use reverserally_game::{
        settings,
        weather::{Mode, Preset, Scenario},
    };
    let f = Fixture::new();
    let _ = wave_session(&f, 24);
    let path = f.0.join("settings.json");
    let mut config = settings::read(&path).unwrap();
    config.game.use_track_weather = false;
    for (preset, mode, scenario, rain_chance) in [
        (Preset::LightRain, Mode::Fixed, Scenario::PassingRain, 100),
        (
            Preset::ModerateRain,
            Mode::Fixed,
            Scenario::PassingRain,
            100,
        ),
        (Preset::HeavyRain, Mode::Fixed, Scenario::PassingRain, 100),
        (Preset::Clear, Mode::Random, Scenario::PassingRain, 100),
        (Preset::Clear, Mode::Random, Scenario::PassingRain, 0),
        (Preset::Clear, Mode::Fixed, Scenario::PassingRain, 100),
        (Preset::Clear, Mode::Scenario, Scenario::PassingRain, 100),
        (
            Preset::ModerateRain,
            Mode::Scenario,
            Scenario::Clearing,
            100,
        ),
        (Preset::Clear, Mode::Scenario, Scenario::Random, 100),
    ] {
        config.game.weather.set_preset(preset);
        config.game.weather.mode = mode;
        config.game.weather.scenario = scenario;
        config.game.weather.rain_chance = rain_chance;
        settings::save(&path, &config).unwrap();
        let session = f.session();
        assert_eq!(session.world.cars.len(), 24);
        let world = &session.world;
        let expected_wets = (0..world.cars.len())
            .map(|slot| {
                world.wetness > 0.
                    && reverserally_game::physics::tyres::grid_wet(&world.cars[slot], slot, world)
            })
            .collect::<Vec<_>>();
        assert_eq!(
            session.world.wetness,
            session
                .world
                .weather
                .initial_wetness(session.world.weather_schedule())
        );
        assert!(session.world.skills.iter().any(Option::is_none));
        assert!(session.world.skills.iter().any(Option::is_some));
        assert!(
            session
                .world
                .tyres
                .iter()
                .zip(&expected_wets)
                .all(|(t, &wet)| t.wet == wet && t.service_wet == wet),
            "{preset:?}, {mode:?}, {scenario:?}, chance {rain_chance}%"
        );
        let observation = session::observation::Frame::from_world(&session.world).unwrap();
        assert!(
            observation.consumables[..24]
                .iter()
                .zip(&expected_wets)
                .all(|(c, &wet)| c.wet_tyres == wet)
        );
        let restored = Session::from_checkpoint(session.checkpoint().unwrap(), &json!({})).unwrap();
        reverserally_game::assert_same_fields!(restored.world, session.world);
    }
}

#[test]
fn pit_wheel_points_select_last_classic_crew_and_independent_extended_services() {
    use reverserally_game::physics::{pit_traffic::Service, pits, records::PitRecord};
    let f = Fixture::new();
    let mut s = pit_session(&f);
    let crew = |slot, x| {
        let mut p = PitRecord::default();
        pits::assign(&mut p, slot);
        p.raw[3..7].fill(150);
        for i in 0..4 {
            p.set_vec(0x64 + i * 12, [x, 99., 50.]);
        }
        p
    };
    s.world.heightmap.samples.fill(20);
    // The visible crew mirrors just one service; other cars use their own.
    s.world.pits = vec![crew(0, 10.)];
    let traffic = s.world.pit_traffic.as_mut().unwrap();
    traffic.services[0] = Some(Service {
        crew: 0,
        record: crew(0, 20.),
    });
    traffic.services[6] = Some(Service {
        crew: 0,
        record: crew(6, 30.),
    });
    let mut cars = s.world.cars.clone();
    pits::update_wheel_points(&mut cars, &s.world);
    for i in 0..4 {
        assert_eq!(cars[0].point(i), [20., 1., 50.]);
        assert_eq!(cars[6].point(i), [30., 1., 50.]);
    }
    assert_eq!(cars[1], s.world.cars[1]);
    s.world.pit_traffic = None;
    s.world.pits = vec![crew(0, 10.), crew(0, 20.), crew(6, 30.)];
    let mut cars = s.world.cars.clone();
    pits::update_wheel_points(&mut cars, &s.world);
    assert_eq!(cars[0].point(0), [20., 1., 50.]);
    assert_eq!(cars[6].point(0), [30., 1., 50.]);
    for p in &mut s.world.pits {
        p.raw[0] = 100;
    }
    let mut cars = s.world.cars.clone();
    pits::update_wheel_points(&mut cars, &s.world);
    assert_eq!(
        cars, s.world.cars,
        "Cooldown crews must not move wheel samples"
    );
}

#[test]
fn pit_wheel_sampling_runs_in_headless_ticks_and_survives_full_world_restore() {
    use reverserally_game::physics::{pits, step};
    let f = Fixture::new();
    let mut s = classic_fuel_session(&f, 0, 200, 3);
    let w = &mut s.world;
    w.cars[0].state.set_vec(0x58, w.pits[0].vec(0x16c));
    for p in &mut w.pits {
        p.raw[0] = 100;
    }
    pits::assign(&mut w.pits[0], 0);
    w.pits[0].raw[3..7].fill(150);
    let controls = vec![[false; 4]; w.cars.len()];
    step::advance(w, &controls).unwrap();
    assert_eq!(pits::owner(&w.pits[0]), Some(0));
    for i in 0..4 {
        let mut expected = w.pits[0].vec(0x64 + i * 12);
        expected[1] = w.heightmap.height(expected, true);
        assert_eq!(w.cars[0].point(i), expected);
    }
    let mut restored = persistence::restore(w, persistence::capture(w)).unwrap();
    for _ in 0..20 {
        step::advance(w, &controls).unwrap();
        step::advance(&mut restored, &controls).unwrap();
        reverserally_game::assert_same_fields!(w, restored);
    }
}

fn classic_fuel_session(f: &Fixture, fuel_use: u8, length: u32, laps: u16) -> Session {
    let _ = shared_pit_session(f, 12, 3);
    let roster: Value =
        serde_json::from_slice(&fs::read(f.0.join("roster.json")).unwrap()).unwrap();
    fs::write(
        f.0.join("roster.json"),
        serde_json::to_vec(&roster.as_array().unwrap()[..6]).unwrap(),
    )
    .unwrap();
    let mut track = fs::read(f.0.join("test.trk")).unwrap();
    let end = track.len();
    track[end - 4..].copy_from_slice(&length.to_le_bytes());
    fs::write(f.0.join("test.trk"), track).unwrap();
    let mut config = expanded_settings(fuel_use, 100);
    config.game.extended_starting_grid = false;
    fs::write(
        f.0.join("settings.json"),
        serde_json::to_vec(&config).unwrap(),
    )
    .unwrap();
    Session::new(&json!({"roster":f.0.join("roster.json"),"track":f.0.join("test.trk"),"palette":f.0.join("test.pal"),"no_scenery":true,"settings_file":f.0.join("settings.json"),"laps":laps}), &f.0).unwrap()
}

fn classic_entry(
    world: &mut reverserally_game::physics::world::World,
    slot: usize,
) -> reverserally_game::physics::records::Vehicle {
    use reverserally_game::physics::{
        ai,
        math::{add, scale, sub},
    };
    let mut car = world.cars[slot].clone();
    car.state.raw[1] = 0;
    car.state.set_u32(0xc, 0);
    let cursor = (world.ai_entry + world.ai_racing.len() - 1) % world.ai_racing.len();
    let previous = (cursor + world.ai_racing.len() - 1) % world.ai_racing.len();
    let a = world.ai_racing[previous];
    let b = world.ai_racing[cursor];
    car.state.set_vec(0x58, add(b, scale(sub(b, a), 0.1)));
    car.state.set_u32(0x50, cursor as u32);
    let others = world.cars.clone();
    ai::decide(&mut car, &others, slot, world).unwrap();
    car
}

#[test]
fn classic_fuel_warning_is_initialized_before_the_first_pit_entry() {
    // Estoril's authored estimate at 66% exceeds a full tank at the 1.8-lap
    // warning threshold. Rahli at 20% starts without that warning.
    for (fuel_use, length, laps, flagged) in [
        (66, 693, 4, true),
        (20, 472, 8, false),
        (66, 693, 1, false),
        (0, 693, 4, false),
        (50, 728, 4, false), // Threshold 65520, just below a full tank.
        (50, 729, 4, true),  // Threshold 65610, just above a full tank.
    ] {
        let f = Fixture::new();
        let session = classic_fuel_session(&f, fuel_use, length, laps);
        assert!(!session.world.extended_starting_grid);
        assert!(session.world.pit_traffic.is_none());
        assert_eq!(session.world.track_length, length);
        for car in &session.world.cars {
            assert_eq!(car.state.u16(0xd4), 0);
            assert_eq!(car.state.u16(0xe0), 65535);
            assert_eq!(
                car.state.raw[2],
                u8::from(flagged),
                "use={fuel_use}, length={length}, laps={laps}"
            );
        }
        // The startup flag survives checkpoint/resume without being recomputed.
        let restored = Session::from_checkpoint(session.checkpoint().unwrap(), &json!({})).unwrap();
        reverserally_game::assert_same_fields!(restored.world, session.world);
        if flagged {
            for random in [0.01, 0.5, 0.99] {
                let mut world = restored.world.clone();
                world.rng.table.fill(random);
                for slot in 0..6 {
                    world.cars[slot].state.set_u16(0xe0, 27000);
                    let car = classic_entry(&mut world, slot);
                    assert_eq!(car.state.raw[1], 1, "car={slot}, random={random}");
                    assert_eq!(car.state.u32(0x50), 1);
                }
            }
        }
    }
}

#[test]
fn classic_pit_entry_preserves_the_latched_warning_and_optional_rng_decision() {
    let f = Fixture::new();
    let session = classic_fuel_session(&f, 20, 472, 8);
    // Rahli's first divergent decision: completed=5, fuel=13975. The fuel
    // crossed the warning threshold after the last lap crossing. Pit entry
    // must still use the optional strategy until a warning is latched.
    for (flag, random, should_pit, draws) in
        [(0, 0.99, false, 1), (0, 0.01, true, 1), (1, 0.99, true, 0)]
    {
        let mut world = session.world.clone();
        world.leader_lap = 5;
        world.rng.table.fill(random);
        world.cars[0].state.set_u16(0xd4, 5);
        world.cars[0].state.set_u16(0xe0, 13975);
        world.cars[0].state.set_u16(0xe2, 0);
        world.cars[0].state.raw[2] = flag;
        let before = world.rng.cursor;
        let car = classic_entry(&mut world, 0);
        assert_eq!(
            car.state.raw[1] == 1,
            should_pit,
            "flag={flag}, random={random}"
        );
        // Advancing the racing-line cursor also draws one avoidance value.
        assert_eq!(world.rng.cursor, before.wrapping_add(1 + draws));
    }
}

#[test]
fn extended_pit_strategy_plans_fuel_from_pit_entry_to_the_finish() {
    use reverserally_game::physics::{
        ai,
        math::{add, scale, sub},
    };
    let f = Fixture::new();
    let _ = shared_pit_session(&f, 12, 3);
    let session = Session::new(&json!({"roster":f.0.join("roster.json"),"track":f.0.join("test.trk"),"palette":f.0.join("test.pal"),"no_scenery":true,"settings_file":f.0.join("settings.json"),"laps":4}), &f.0).unwrap();
    assert_eq!(
        u32::from(session.world.settings.fuel_use) * session.world.track_length,
        16000
    );
    for (done, fuel, damage, leader, flagged, should_pit) in [
        (3, 8000, 0, 3, false, false),
        (3, 8000, 50000, 3, false, false),
        // Pit entry sits half a lap before the finish line: 1.5 laps and a
        // quarter-lap reserve need 28000.
        (2, 17000, 0, 2, false, true),
        (2, 28000, 0, 2, false, false),
        (2, 1000, 0, 2, false, true),
        (1, 65535, 50000, 1, false, true),
        (1, 1000, 0, 4, false, false),
        (1, 1000, 0, 2, true, false),
    ] {
        let mut world = session.world.clone();
        world.leader_lap = leader;
        let mut car = world.cars[0].clone();
        car.state.set_u32(0xc, 0);
        let cursor = (world.ai_entry + world.ai_racing.len() - 1) % world.ai_racing.len();
        let previous = (cursor + world.ai_racing.len() - 1) % world.ai_racing.len();
        let a = world.ai_racing[previous];
        let b = world.ai_racing[cursor];
        car.state.set_vec(0x58, add(b, scale(sub(b, a), 0.1)));
        car.state.set_u32(0x50, cursor as u32);
        car.state.set_u16(0xd4, done);
        car.state.set_u16(0xe0, fuel);
        car.state.set_u16(0xe2, damage);
        car.state.raw[2] = if flagged { 2 } else { 0 };
        let others = world.cars.clone();
        ai::decide(&mut car, &others, 0, &mut world).unwrap();
        assert_eq!(
            car.state.raw[1] == 1,
            should_pit,
            "pit entry: completed={done}, fuel={fuel}, damage={damage}, leader={leader}, flagged={flagged}"
        );
    }
}

fn shared_pit_session(f: &Fixture, count: usize, crews: usize) -> Session {
    let _ = wave_session(f, count);
    let mut bytes = fs::read(f.0.join("test.trk")).unwrap();
    let pit_count = 8 + 12 + 65 * 2 + 2 + 4096 + 2 + 6 * 8;
    bytes[pit_count] = crews as u8;
    let crew: Vec<_> = (0..crews)
        .flat_map(|i| [512u16 + i as u16 * 20, 512, 0])
        .flat_map(u16::to_le_bytes)
        .collect();
    bytes.splice(pit_count + 1..pit_count + 1, crew);
    let pit_line_count = bytes.len() - 538 - 1;
    bytes[pit_line_count] = 3;
    let line: Vec<_> = [500u16, 512, 600, 512, 700, 512]
        .into_iter()
        .flat_map(u16::to_le_bytes)
        .collect();
    bytes.splice(pit_line_count + 1..pit_line_count + 1, line);
    let len = bytes.len();
    bytes[4..8].copy_from_slice(&(len as u32).to_le_bytes());
    bytes[len - 4..].copy_from_slice(&800u32.to_le_bytes());
    fs::write(f.0.join("test.trk"), bytes).unwrap();
    let roster: Vec<_> = (0..count)
        .map(|_| json!({"car":"test.car","car_index":0,"controller":"ai","skill":100}))
        .collect();
    fs::write(
        f.0.join("roster.json"),
        serde_json::to_vec(&roster).unwrap(),
    )
    .unwrap();
    fs::write(
        f.0.join("settings.json"),
        serde_json::to_vec(&expanded_settings(20, 100)).unwrap(),
    )
    .unwrap();
    let mut s = Session::new(&json!({"roster":f.0.join("roster.json"),"track":f.0.join("test.trk"),"palette":f.0.join("test.pal"),"no_scenery":true,"settings_file":f.0.join("settings.json"),"laps":3}), &f.0).unwrap();
    if let Some(grid) = s.world.start_grid.as_mut() {
        grid.released = count;
        grid.countdown = None;
        grid.released_at.fill(Some(0));
        grid.ghost.fill(false);
    }
    for car in &mut s.world.cars {
        car.state.raw[1] = 1;
        car.state.set_u32(0x50, 1);
        car.state.set_u16(0xe0, 3000);
    }
    reverserally_game::physics::pit_traffic::refresh(&mut s.world);
    for slot in 0..count {
        let crew = s.world.pit_traffic.as_ref().unwrap().targets[slot].unwrap();
        let center = s.world.pits[crew].vec(0x16c);
        s.world.cars[slot]
            .state
            .set_vec(0x58, [center[0], 1., center[2]]);
        s.world.cars[slot].state.raw[1] = (crew + 3) as u8;
    }
    reverserally_game::physics::pit_traffic::refresh(&mut s.world);
    s
}

#[test]
fn extended_grid_option_gates_rosters_pit_ghosts_and_survives_settings_changes() {
    use reverserally_game::{physics::pit_traffic, settings};
    let f = Fixture::new();
    let _ = pit_session(&f);
    let roster_path = f.0.join("roster.json");
    let full_roster: Value = serde_json::from_slice(&fs::read(&roster_path).unwrap()).unwrap();
    let mut config = settings::defaults().unwrap();
    config.consumables.fuel_use = 20;
    let options = json!({"roster":roster_path,"track":f.0.join("test.trk"),"palette":f.0.join("test.pal"),"no_scenery":true,"settings_file":f.0.join("settings.json"),"laps":3});
    for enabled in [false, true] {
        config.game.extended_starting_grid = enabled;
        settings::save(&f.0.join("settings.json"), &config).unwrap();
        fs::write(&roster_path, serde_json::to_vec(&full_roster).unwrap()).unwrap();
        let twelve = Session::new(&options, &f.0);
        if enabled {
            let twelve = twelve.unwrap();
            assert_eq!(twelve.world.cars.len(), 12);
            assert!(twelve.world.start_grid.is_some());
        } else {
            assert!(
                twelve
                    .err()
                    .unwrap()
                    .to_string()
                    .contains("One to 6 participants")
            );
        }
        fs::write(
            &roster_path,
            serde_json::to_vec(&full_roster.as_array().unwrap()[..6]).unwrap(),
        )
        .unwrap();
        let mut s = Session::new(&options, &f.0).unwrap();
        assert_eq!(s.world.extended_starting_grid, enabled);
        assert_eq!(
            s.world.pit_traffic.is_some(),
            enabled,
            "mode applies even with six cars"
        );
        assert!(s.world.start_grid.is_none());
        let center = s.world.pits[0].vec(0x16c);
        for car in &mut s.world.cars {
            car.state.set_vec(0x58, [center[0], 1., center[2]]);
            car.state.raw[1] = 3;
        }
        pit_traffic::refresh(&mut s.world);
        assert!((1..6).all(|slot| s.world.ghost(slot) == enabled));
        let checkpoint = s.checkpoint().unwrap();
        config.game.extended_starting_grid = !enabled;
        settings::save(&f.0.join("settings.json"), &config).unwrap();
        let resumed = Session::from_checkpoint(checkpoint.clone(), &options).unwrap();
        reverserally_game::assert_same_fields!(resumed.world, s.world);
        assert_eq!(resumed.world.extended_starting_grid, enabled);
        let mut corrupt = checkpoint;
        corrupt.extended_starting_grid = !enabled;
        assert!(Session::from_checkpoint(corrupt, &json!({})).is_err());
    }
}

#[test]
fn human_pit_animation_priority_preserves_ai_service_replay_and_rollback() {
    use reverserally_game::physics::{pit_traffic, pits};
    let f = Fixture::new();
    let _ = pit_session(&f);
    let track_path = f.0.join("test.trk");
    let mut bytes = fs::read(&track_path).unwrap();
    let pit_count = 8 + 12 + 65 * 2 + 2 + 4096 + 2 + 6 * 8;
    bytes[pit_count] = 2;
    bytes.splice(
        pit_count + 7..pit_count + 7,
        [640u16, 512, 0].into_iter().flat_map(u16::to_le_bytes),
    );
    let len = bytes.len() as u32;
    bytes[4..8].copy_from_slice(&len.to_le_bytes());
    fs::write(&track_path, bytes).unwrap();
    let mut roster: Value =
        serde_json::from_slice(&fs::read(f.0.join("roster.json")).unwrap()).unwrap();
    roster[11]["controller"] = json!("human");
    roster[11]["input_slot"] = json!(0);
    roster[11].as_object_mut().unwrap().remove("skill");
    fs::write(
        f.0.join("roster.json"),
        serde_json::to_vec(&roster).unwrap(),
    )
    .unwrap();
    let mut s = Session::new(&json!({"roster":f.0.join("roster.json"),"track":track_path,"palette":f.0.join("test.pal"),"no_scenery":true,"settings_file":f.0.join("settings.json"),"laps":3}), &f.0).unwrap();
    let grid = s.world.start_grid.as_mut().unwrap();
    grid.released = 12;
    grid.countdown = None;
    grid.released_at.fill(Some(0));
    grid.ghost.fill(false);
    for (slot, car) in s.world.cars.iter_mut().enumerate() {
        car.state.set_vec(0x58, [50. + slot as f32 * 6., 1., 50.]);
        car.state.raw[1] = 0;
    }
    let center = s.world.pits[0].vec(0x16c);
    s.world.cars[0]
        .state
        .set_vec(0x58, [center[0], 1., center[2]]);
    s.world.cars[0].state.raw[1] = 3;
    s.world.cars[0].state.set_u32(0x50, 1);
    pit_traffic::refresh(&mut s.world);
    assert_eq!(s.world.pit_traffic.as_ref().unwrap().targets[0], Some(0));
    s.world.cars[0].state.set_u16(0xe0, 3000);
    let mut cars = std::mem::take(&mut s.world.cars);
    for _ in 0..100 {
        pits::update(&mut cars, &mut s.world, &[[false; 4]; 24]).unwrap();
    }
    s.world.cars = cars;
    assert_eq!(pits::owner(&s.world.pits[0]), Some(0));
    let ai_fuel_before = s.world.cars[0].state.u16(0xe0);
    // The human is last in the roster and arrives during the AI's service.
    s.world.cars[11]
        .state
        .set_vec(0x58, [center[0], 1., center[2]]);
    s.world.cars[11].state.set_u16(0xe0, 0);
    let checkpoint = s.checkpoint().unwrap();
    let mut recorded = Session::from_checkpoint(checkpoint.clone(), &json!({})).unwrap();
    let mut resumed = Session::from_checkpoint(checkpoint, &json!({})).unwrap();
    let controls: Value = s
        .world
        .ids
        .iter()
        .map(|id| (id.clone(), json!([0, 0, 0, 0])))
        .collect();
    let before = s.world.fields();
    let mut invalid = controls.clone();
    invalid[&s.world.ids[0]] = json!([1, 0, 0, 0]);
    assert!(
        request(
            &mut s,
            1,
            "step",
            json!({"controls":[controls.clone(),invalid]})
        )
        .is_err()
    );
    assert_eq!(
        s.world.fields(),
        before,
        "failed batch rolls back the human service and visible crew choice"
    );
    assert_eq!(s.tick, 0);
    let first = request(&mut s, 2, "step", json!({"controls":[controls.clone()]})).unwrap();
    assert_eq!(pits::owner(&s.world.pits[0]), Some(11));
    assert!(s.world.pit_traffic.as_ref().unwrap().service(0).is_some());
    assert!(s.world.cars[0].state.u16(0xe0) >= ai_fuel_before);
    assert_eq!(s.world.pit_traffic.as_ref().unwrap().targets[0], Some(0));
    assert_eq!(s.world.cars[0].state.raw[1], 3);
    let rest = request(
        &mut s,
        3,
        "step",
        json!({"controls":vec![controls.clone();249]}),
    )
    .unwrap();
    assert!(
        s.world.cars[11].state.u16(0xe0) > 0,
        "the human actually receives fuel"
    );
    let decisions: Vec<_> = first["events"]
        .as_array()
        .unwrap()
        .iter()
        .chain(rest["events"].as_array().unwrap())
        .map(|event| event["decisions"].clone())
        .collect();
    request(
        &mut recorded,
        1,
        "step",
        json!({"controls":vec![controls.clone();250],"recorded":decisions}),
    )
    .unwrap();
    request(
        &mut resumed,
        1,
        "step",
        json!({"controls":vec![controls;250]}),
    )
    .unwrap();
    reverserally_game::assert_same_fields!(s.world, recorded.world);
    reverserally_game::assert_same_fields!(s.world, resumed.world);
    let restored = Session::from_checkpoint(s.checkpoint().unwrap(), &json!({})).unwrap();
    reverserally_game::assert_same_fields!(s.world, restored.world);
}

#[test]
fn twelve_ai_share_one_crew_without_contacts_and_preserve_full_world() {
    use reverserally_game::{
        physics::{pit_traffic, pits},
        recording::Schema,
    };
    let f = Fixture::new();
    let mut s = pit_session(&f);
    let cp = s.checkpoint().unwrap();
    let mut recorded = Session::from_checkpoint(cp.clone(), &json!({})).unwrap();
    let mut resumed = Session::from_checkpoint(cp, &json!({})).unwrap();
    let controls: Value = s
        .world
        .ids
        .iter()
        .map(|id| (id.clone(), json!([0, 0, 0, 0])))
        .collect();
    let result = request(
        &mut s,
        1,
        "step",
        json!({"controls":vec![controls.clone();250]}),
    )
    .unwrap();
    assert_eq!(pits::owner(&s.world.pits[0]), Some(0));
    assert!(s.world.cars[0].state.u16(0xe0) > 3000);
    let mut servicing = s.world.cars[0].clone();
    let others = s.world.cars.clone();
    assert_eq!(
        reverserally_game::physics::ai::decide(&mut servicing, &others, 0, &mut s.world)
            .unwrap()
            .0,
        0,
        "the owner must brake until service is complete"
    );
    for slot in 1..12 {
        assert!(
            s.world
                .pit_traffic
                .as_ref()
                .unwrap()
                .service(slot)
                .is_some()
        );

        assert!(s.world.ghost(slot));
        assert!(s.world.cars[slot].state.u16(0xe0) > 3000);
        assert_eq!(
            s.world.cars[slot].state.u32(0xc),
            0,
            "service must not trigger recovery"
        );
    }
    assert!(
        result["events"]
            .as_array()
            .unwrap()
            .iter()
            .all(|event| event["contacts"].as_array().unwrap().is_empty())
    );
    let decisions: Vec<_> = result["events"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["decisions"].clone())
        .collect();
    request(
        &mut recorded,
        1,
        "step",
        json!({"controls":vec![controls.clone();250],"recorded":decisions}),
    )
    .unwrap();
    request(
        &mut resumed,
        1,
        "step",
        json!({"controls":vec![controls.clone();250]}),
    )
    .unwrap();
    reverserally_game::assert_same_fields!(s.world, recorded.world);
    reverserally_game::assert_same_fields!(s.world, resumed.world);
    let before_failure = s.world.fields();
    let mut invalid = controls.clone();
    invalid[&s.world.ids[11]] = json!([1, 0, 0, 0]);
    assert!(
        request(
            &mut s,
            2,
            "step",
            json!({"controls":[controls.clone(),invalid]})
        )
        .is_err()
    );
    assert_eq!(
        s.world.fields(),
        before_failure,
        "failed batch must restore all independent service records"
    );
    let schema = Schema::new(&s.world);
    let image = schema.capture(&s.world, &Value::Null).unwrap();
    let observed = schema
        .observe_cached(
            &image,
            &observed_roster(&s.metadata.roster),
            s.tick,
            s.generation,
        )
        .unwrap();
    assert_eq!(
        observed.frame,
        session::observation::Frame::parse(&session::frame(&s.world).unwrap(), &s.world.ids)
            .unwrap()
    );
    assert!(observed.frame.servicing[11]);

    assert_eq!(
        observed.frame.consumables[11].pit_allocated_at_tick,
        Some(0)
    );
    // A departing car leaves through ghosts while every other service continues.
    s.world.cars[0].state.raw[1] = 2;
    s.world.cars[0].state.set_vec(0x58, [140., 1., 127.5]);
    let mut cars = std::mem::take(&mut s.world.cars);
    pits::update(&mut cars, &mut s.world, &[[false; 4]; 24]).unwrap();
    pits::update(&mut cars, &mut s.world, &[[false; 4]; 24]).unwrap();
    s.world.cars = cars;
    pit_traffic::refresh(&mut s.world);
    assert_eq!(pits::owner(&s.world.pits[0]), Some(1));
    assert!(s.world.ghost(1), "AI remains ghosted throughout service");
    assert!(s.world.cars[11].state.u16(0xe0) > 3000);
    let checkpoint = s.checkpoint().unwrap();
    let handoff = Session::from_checkpoint(checkpoint, &json!({})).unwrap();
    reverserally_game::assert_same_fields!(s.world, handoff.world);
}

#[test]
fn sharing_crews_does_not_change_an_individual_cars_service_duration() {
    use reverserally_game::physics::{pit_traffic, pits};
    let f = Fixture::new();
    let mut shared = shared_pit_session(&f, 24, 6).world;
    for car in &mut shared.cars {
        car.state.set_u16(0xde, 20000);
        car.state.set_u16(0xe2, 20000);
    }
    let mut alone = shared.clone();
    for car in &mut alone.cars[1..] {
        car.state.set_vec(0x58, [50., 1., 50.]);
        car.state.raw[1] = 0;
    }
    pit_traffic::refresh(&mut alone);
    for _ in 0..600 {
        for world in [&mut shared, &mut alone] {
            let mut cars = std::mem::take(&mut world.cars);
            pits::update(&mut cars, world, &[[false; 4]; 24]).unwrap();
            world.cars = cars;
        }
        assert_eq!(shared.cars[0].state, alone.cars[0].state);
        assert_eq!(
            shared.pit_traffic.as_ref().unwrap().service(0),
            alone.pit_traffic.as_ref().unwrap().service(0)
        );
    }
    assert_eq!(shared.cars[0].state.u16(0xe0), 65535);
    assert_eq!(shared.cars[0].state.u16(0xe2), 0);
    assert_eq!(shared.cars[0].state.u16(0xde), 65535);
}

#[test]
fn catch_up_counts_each_pit_service_once() {
    use reverserally_game::physics::{
        skill_catch_up::{CatchUp, Config},
        skill_trim::GENERIC,
    };
    let f = Fixture::new();
    let mut s = shared_pit_session(&f, 24, 6);
    for car in &mut s.world.cars {
        car.state.set_u16(0xde, 20000);
        car.state.set_u16(0xe2, 20000);
    }
    let config = Config {
        limit: 600,
        assist: [0; 2],
        target: 0,
        curve: GENERIC.to_vec(),
    };
    s.world.skill_randomisation.catch_up = CatchUp::new(Some(config), 24, 1).unwrap();
    let controls: Value = s
        .world
        .ids
        .iter()
        .map(|id| (id.clone(), json!([0, 0, 0, 0])))
        .collect();
    request(&mut s, 1, "step", json!({"controls":vec![controls;400]})).unwrap();
    let stops: Vec<_> = (0..24)
        .map(|slot| s.world.skill_randomisation.catch_up.stops(slot))
        .collect();
    assert_eq!(stops, [1; 24]);
}

#[test]
fn twenty_four_ai_receive_parallel_service_at_six_balanced_crews() {
    let f = Fixture::new();
    let mut s = shared_pit_session(&f, 24, 6);
    assert!((0..6).all(|crew| { s.world.pit_traffic.as_ref().unwrap().load(crew) == 4 }));
    for car in &mut s.world.cars {
        car.state.set_u16(0xde, 20000);
        car.state.set_u16(0xe2, 20000);
    }
    let controls: Value = s
        .world
        .ids
        .iter()
        .map(|id| (id.clone(), json!([0, 0, 0, 0])))
        .collect();
    let result = request(&mut s, 1, "step", json!({"controls":vec![controls;400]})).unwrap();
    for (slot, car) in s.world.cars.iter().enumerate() {
        assert!(car.state.u16(0xe0) > 3000, "car {slot} received no fuel");
        assert!(car.state.u16(0xde) > 20000, "car {slot} received no tyres");
        assert!(car.state.u16(0xe2) < 20000, "car {slot} received no repair");
    }
    assert!(
        result["events"]
            .as_array()
            .unwrap()
            .iter()
            .all(|event| event["contacts"].as_array().unwrap().is_empty())
    );
    let restored = Session::from_checkpoint(s.checkpoint().unwrap(), &json!({})).unwrap();
    reverserally_game::assert_same_fields!(s.world, restored.world);
}

#[test]
fn network_pit_services_restore_exact_world_through_human_handoff_and_departure() {
    use reverserally_game::{
        lan::state::State,
        physics::{pit_traffic, pits},
        recording::Schema,
    };
    let f = Fixture::new();
    let _ = shared_pit_session(&f, 2, 1);
    let mut roster: Value =
        serde_json::from_slice(&fs::read(f.0.join("roster.json")).unwrap()).unwrap();
    roster[1]["controller"] = json!("human");
    roster[1].as_object_mut().unwrap().remove("skill");
    fs::write(
        f.0.join("roster.json"),
        serde_json::to_vec(&roster).unwrap(),
    )
    .unwrap();
    let mut host = f.session();
    assert!(host.world.extended_starting_grid);
    let center = host.world.pits[0].vec(0x16c);
    for (slot, car) in host.world.cars.iter_mut().enumerate() {
        car.state.set_vec(0x58, [center[0], 1., center[2]]);
        car.state.raw[1] = if slot == 0 { 3 } else { 0 };
        car.state.set_u32(0x50, 1);
        car.state.set_u16(0xe0, 3000);
        car.state.set_u16(0xde, 20000);
        car.state.set_u16(0xe2, 20000);
    }
    pit_traffic::refresh(&mut host.world);
    let schema = Schema::new(&host.world);
    let projection = State::new(&host.world).unwrap();
    let initial = schema.capture(&host.world, &Value::Null).unwrap();
    let mut client = host.fork_prediction(&schema, &initial).unwrap();
    let controls: Value = host
        .world
        .ids
        .iter()
        .map(|id| (id.clone(), json!([0, 0, 0, 0])))
        .collect();
    let mut shared = 0;
    let mut visible_human = 0;
    let mut visible_ai_after_departure = 0;
    let mut client_request = 1;
    for tick in 1..=350 {
        if tick == 201 {
            for session in [&mut host, &mut client] {
                session.world.cars[1].state.set_vec(0x58, [50., 1., 50.]);
            }
        }
        request(
            &mut host,
            tick,
            "step",
            json!({"controls":[controls.clone()]}),
        )
        .unwrap();
        request(
            &mut client,
            client_request,
            "step",
            json!({"controls":[controls.clone()]}),
        )
        .unwrap();
        client_request += 1;
        let full = schema.capture(&host.world, &Value::Null).unwrap();
        assert_eq!(
            schema.capture(&client.world, &Value::Null).unwrap(),
            full,
            "Prediction diverged at {tick}"
        );
        let image = projection.capture(&host.world, &Value::Null, None).unwrap();
        assert_eq!(
            projection.complete(&image).unwrap(),
            full,
            "Pit projection changed complete world at {tick}"
        );
        if tick % 17 == 0 {
            client = host
                .fork_prediction_paged(
                    &schema,
                    &projection.expand(&image).unwrap(),
                    image.rasters(),
                )
                .unwrap()
                .0;
            client_request = 1;
        }
        let traffic = host.world.pit_traffic.as_ref().unwrap();
        shared += usize::from(traffic.services.iter().all(Option::is_some));
        visible_human += usize::from(pits::owner(&host.world.pits[0]) == Some(1));
        visible_ai_after_departure +=
            usize::from(tick > 201 && pits::owner(&host.world.pits[0]) == Some(0));
    }
    assert!(shared > 0 && visible_human > 0 && visible_ai_after_departure > 0);
    assert!(host.world.cars[1].state.u16(0xe0) > 3000);
}

#[test]
fn ai_recovers_at_pit_exit_without_reading_past_authored_line() {
    use reverserally_game::physics::ai;
    let f = Fixture::new();
    let mut s = pit_session(&f);
    s.world.tick = 200;
    let mut car = s.world.cars[0].clone();
    car.state.raw[1] = 2;
    car.state.set_u32(0xc, 140);
    car.state.set_u32(0x50, s.world.ai_pit.len() as u32 - 1);
    car.state.set_vec(0x58, *s.world.ai_pit.last().unwrap());
    let others = s.world.cars.clone();
    assert_eq!(
        ai::decide(&mut car, &others, 0, &mut s.world).unwrap().0,
        -100
    );
    assert_eq!(car.state.u32(0xc), 141);
}

#[test]
fn ai_allocates_reachable_crews_and_shares_busy_crews() {
    use reverserally_game::physics::{ai, pit_traffic};
    let f = Fixture::new();
    let mut s = pit_session(&f);
    s.world.pits[0].raw[0] = 6;
    let mut second = s.world.pits[0].clone();
    let center = second.vec(0x16c);
    second.set_vec(0x16c, [center[0] + 3., center[1], center[2]]);
    s.world.pits.push(second);
    s.world.pit_traffic = Some(pit_traffic::PitTraffic::for_track(
        12,
        &s.world.pits,
        &s.world.ai_pit,
    ));
    s.world.ai_pit = vec![
        [120., 0., 127.5],
        [125., 0., 127.5],
        [137., 0., 127.5],
        [160., 0., 127.5],
    ]
    .into();
    for car in &mut s.world.cars {
        let entry = s.world.ai_pit[0];
        car.state.set_vec(0x58, [entry[0] - 2., 1., entry[2]]);
        car.state.raw[1] = 1;
        car.state.set_u32(0xc, 0);
        car.state.set(0xcc, 10.);
    }
    pit_traffic::refresh(&mut s.world);
    for slot in 0..12 {
        let mut car = s.world.cars[slot].clone();
        let others = s.world.cars.clone();
        ai::decide(&mut car, &others, slot, &mut s.world).unwrap();
        assert!(
            matches!(car.state.raw[1], 3 | 4),
            "must select a crew even when all are occupied"
        );
        s.world.cars[slot] = car;
        pit_traffic::refresh(&mut s.world);
    }
    let traffic = s.world.pit_traffic.as_ref().unwrap();
    assert_eq!(traffic.load(0), 6);
    assert_eq!(traffic.load(1), 6);
    for slot in 2..12 {
        assert!(
            traffic.ghost[slot],
            "all AI arrivals stay ghosted throughout the pit route"
        );
    }
}

#[test]
fn pit_and_spawn_ghosts_restore_safely_together_and_preserve_complete_worlds() {
    use reverserally_game::{physics::pit_traffic, recording::Schema};
    let f = Fixture::new();
    let mut s = pit_session(&f);
    s.world.start_grid.as_mut().unwrap().ghost[0] = true;
    s.world.cars[0].state.raw[1] = 2;
    s.world.cars[1].state.raw[1] = 2;
    pit_traffic::refresh(&mut s.world);
    assert!(s.world.pit_traffic.as_ref().unwrap().ghost[0]);
    assert!(s.world.pit_traffic.as_ref().unwrap().ghost[1]);
    s.world.tick = 150;
    s.tick = 150;
    pit_traffic::refresh(&mut s.world);
    assert!(!s.world.pit_traffic.as_ref().unwrap().ghost[0]);
    assert!(!s.world.pit_traffic.as_ref().unwrap().ghost[1]);
    assert!(s.world.ghost(0));
    assert!(
        !s.world.ghost(1),
        "a spawn ghost does not block pit restoration"
    );

    s.world.start_grid.as_mut().unwrap().observe(
        0,
        &s.world.cars,
        Some(&s.world.pit_traffic.as_ref().unwrap().ghost),
    );
    assert!(
        s.world.ghost(0),
        "the now-solid departure blocks the spawn ghost"
    );
    s.world.cars[1].state.set(0x58, 150.);
    s.world.start_grid.as_mut().unwrap().observe(
        0,
        &s.world.cars,
        Some(&s.world.pit_traffic.as_ref().unwrap().ghost),
    );
    assert!(
        !s.world.ghost(0),
        "service ghosts do not block spawn restoration"
    );

    s.world.cars[2].state.raw[1] = 2;
    pit_traffic::refresh(&mut s.world);
    assert!(s.world.pit_traffic.as_ref().unwrap().ghost[2]);
    let frame = session::observation::Frame::from_world(&s.world).unwrap();
    assert!(frame.consumables[2].pit_ghost);

    let checkpoint = s.checkpoint().unwrap();
    let mut recorded = Session::from_checkpoint(checkpoint.clone(), &json!({})).unwrap();
    let mut regenerated = Session::from_checkpoint(checkpoint, &json!({})).unwrap();
    reverserally_game::assert_same_fields!(s.world, recorded.world);
    let controls: Value = s
        .world
        .ids
        .iter()
        .map(|id| (id.clone(), json!([0, 0, 0, 0])))
        .collect();
    let result = request(
        &mut s,
        1,
        "step",
        json!({"controls":vec![controls.clone();160]}),
    )
    .unwrap();
    let decisions: Vec<_> = result["events"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["decisions"].clone())
        .collect();
    request(
        &mut recorded,
        1,
        "step",
        json!({"controls":vec![controls.clone();160],"recorded":decisions}),
    )
    .unwrap();
    request(
        &mut regenerated,
        1,
        "step",
        json!({"controls":vec![controls;160]}),
    )
    .unwrap();
    reverserally_game::assert_same_fields!(s.world, recorded.world);
    reverserally_game::assert_same_fields!(s.world, regenerated.world);
    let restored = Session::from_checkpoint(s.checkpoint().unwrap(), &json!({})).unwrap();
    reverserally_game::assert_same_fields!(s.world, restored.world);
    let schema = Schema::new(&s.world);
    let image = schema.capture(&s.world, &Value::Null).unwrap();
    let observation = schema
        .observe_cached(
            &image,
            &observed_roster(&s.metadata.roster),
            s.tick,
            s.generation,
        )
        .unwrap();
    assert_eq!(
        observation.frame,
        session::observation::Frame::parse(&session::frame(&s.world).unwrap(), &s.world.ids)
            .unwrap()
    );
}

#[test]
fn half_second_wave_prevents_native_rear_end_contact_and_restores_complete_world() {
    use reverserally_game::physics::{start_grid::StartGrid, step};
    let f = Fixture::new();
    let mut world = wave_session(&f, 12).world;
    world.skills.fill(None);
    world.pit_traffic = None;
    let place =
        |car: &mut reverserally_game::physics::records::Vehicle, x: f32, z: f32, speed: f32| {
            let position = [x, car.param(0x14), z];
            car.state.set_vec(0x58, position);
            car.state.set_vec(0x7c, [1., 0., 0.]);
            car.state.set_vec(0x88, [0., 1., 0.]);
            car.state.set_vec(0x94, [0., 0., 1.]);
            car.state.set_vec(0x64, [0., 0., speed]);
            for wheel in 0..4 {
                let local = car.wheel(wheel);
                car.set_point(wheel, [x + local[0], 0., z + local[2]]);
            }
        };
    for (slot, car) in world.cars.iter_mut().enumerate() {
        place(car, 30. + slot as f32 * 8., 50., 0.);
    }
    place(&mut world.cars[6], 100., 100., 0.);
    place(&mut world.cars[5], 100., 92., 20.);
    StartGrid::configure(&mut world, 0.5.try_into().unwrap()).unwrap();
    world.tick = 49;
    let mut keys = vec![[false; 4]; 12];
    keys[5][0] = true;
    step::advance_observed(&mut world, &keys, None).unwrap();
    assert_eq!(world.tick, 50);
    assert!(!world.waiting(6));
    assert!(
        world.ghost(6),
        "clear spawn must be protected from the approaching P6"
    );
    let template = world.clone();
    let mut restored = persistence::restore(&template, persistence::capture(&world)).unwrap();
    let mut unprotected = world.clone();
    unprotected.start_grid.as_mut().unwrap().ghost[6] = false;
    let mut rear_end_without_guard = false;
    let mut passed = false;
    for tick in 51..=180 {
        let events = step::advance_observed(&mut world, &keys, None).unwrap();
        assert!(
            !events.contacts.contains(&(5, 6)),
            "protected rear-end contact at tick {tick}"
        );
        step::advance_observed(&mut restored, &keys, None).unwrap();
        reverserally_game::assert_same_fields!(&world, &restored);
        let control = step::advance_observed(&mut unprotected, &keys, None).unwrap();
        rear_end_without_guard |= control.contacts.contains(&(5, 6));
        if tick < 150 {
            assert!(world.ghost(6));
        }
        passed |= world.cars[5].state.get(0x60) > world.cars[6].state.get(0x60) + 4.25;
    }
    assert!(
        rear_end_without_guard,
        "control run must reproduce the rear-end collision"
    );
    assert!(
        passed,
        "earlier-wave P6 must actually pass the new pole car"
    );
    assert!(!world.ghost(6), "solid after the hold and safe clearance");
}

#[test]
fn ten_car_wave_waits_without_physics_then_resumes_and_replays_exactly() {
    use reverserally_game::recording::Schema;
    let f = Fixture::new();
    let mut s = wave_session(&f, 10);
    assert!(
        s.world.start_grid.as_ref().unwrap().ghost[..6]
            .iter()
            .any(|g| !*g)
    );
    let initial = persistence::capture(&s.world);
    request(&mut s, 1, "init", json!({})).unwrap();
    let neutral: Value = s
        .world
        .ids
        .iter()
        .map(|id| (id.clone(), json!([0, 0, 0, 0])))
        .collect();
    let waiting = s.world.cars[6..].to_vec();
    request(
        &mut s,
        2,
        "step",
        json!({"controls":vec![neutral.clone();209]}),
    )
    .unwrap();
    assert_eq!(s.world.cars[6..], waiting);
    assert_eq!(s.world.start_grid.as_ref().unwrap().released, 6);
    assert!(
        s.world.start_grid.as_ref().unwrap().ghost[..6]
            .iter()
            .any(|g| !*g),
        "released cars restore collision only where clear"
    );
    assert!(
        s.world.start_grid.as_ref().unwrap().ghost[6..]
            .iter()
            .all(|g| *g)
    );
    let checkpoint = f.save(&s);
    let mut resumed = Session::new(&json!({"resume_checkpoint":checkpoint}), &f.0).unwrap();
    request(&mut resumed, 1, "init", json!({})).unwrap();
    let result = request(
        &mut s,
        3,
        "step",
        json!({"controls":vec![neutral.clone();21]}),
    )
    .unwrap();
    assert_eq!(
        result["states"][0]["cars"][&s.world.ids[6]]["consumables"]["waiting"],
        false
    );
    assert_eq!(s.world.start_grid.as_ref().unwrap().released, 10);
    assert_ne!(s.world.cars[6..], waiting);
    assert!(result["events"][0]["decisions"][&s.world.ids[6]].is_null());
    let decisions: Vec<_> = result["events"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["decisions"].clone())
        .collect();
    request(
        &mut resumed,
        2,
        "step",
        json!({"controls":vec![neutral;21], "recorded":decisions}),
    )
    .unwrap();
    reverserally_game::assert_same_fields!(&s.world, &resumed.world);
    let schema = Schema::new(&s.world);
    let image = schema.capture(&s.world, &Value::Null).unwrap();
    let (fields, _) = schema.decode(&image).unwrap();
    assert_eq!(fields, persistence::capture(&s.world));
    let observation = schema
        .observe_cached(
            &image,
            &observed_roster(&s.metadata.roster),
            s.tick,
            s.generation,
        )
        .unwrap();
    assert_eq!(
        observation.frame,
        session::observation::Frame::parse(&session::frame(&s.world).unwrap(), &s.world.ids)
            .unwrap()
    );
    request(&mut s, 4, "reset", json!({})).unwrap();
    assert_eq!(persistence::capture(&s.world), initial);
}

/// A Kaward start with the real car pack and Auto wave time; the first
/// `humans` grid slots are human.
fn auto_wave_session(f: &Fixture, humans: usize, count: usize) -> Session {
    let assets = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("assets");
    let roster: Vec<_> = (0..count)
        .map(|i| {
            let car = assets.join("cars/RR/ReverseRally.car");
            if i < humans {
                json!({"car":car,"car_index":0,"input_slot":0})
            } else {
                json!({"car":car,"car_index":0,"controller":"ai","skill":100})
            }
        })
        .collect();
    fs::write(
        f.0.join("roster.json"),
        serde_json::to_vec(&roster).unwrap(),
    )
    .unwrap();
    reverserally_game::settings::save_fields(
        &f.0.join("settings.json"),
        &[
            ("/game/extended_starting_grid", json!(true)),
            ("/game/extended_grid_wave_time", json!("auto")),
        ],
    )
    .unwrap();
    Session::new(
        &json!({"roster":f.0.join("roster.json"),"track":assets.join("tracks/RR/kaward.trk"),
            "palette":assets.join("palettes/RR/ReverseRally.pal"),"no_scenery":true,
            "settings_file":f.0.join("settings.json")}),
        &f.0,
    )
    .unwrap()
}

#[test]
fn auto_wave_time_releases_each_later_wave_as_the_one_before_clears_the_grid() {
    use reverserally_game::physics::{start_grid::WaveTime, step};
    let f = Fixture::new();
    // Every car is AI, so the race drives the start as it was measured.
    let mut s = auto_wave_session(&f, 0, 18);
    let time = s.metadata.launch_options.extended_grid_wave_time;
    assert!(
        WaveTime::covering(10) < time && time < WaveTime::MAX,
        "measured {time:?}"
    );
    assert_eq!(
        auto_wave_session(&f, 0, 18)
            .metadata
            .launch_options
            .extended_grid_wave_time,
        time,
        "the same start measures the same time"
    );
    let restored = Session::from_checkpoint(s.checkpoint().unwrap(), &json!({})).unwrap();
    assert_eq!(restored.world.start_grid, s.world.start_grid);
    let ticks = time.ticks();
    let neutral = vec![[false; 4]; 18];
    for wave in 1..3 {
        while s.world.tick < wave * ticks {
            step::advance(&mut s.world, &neutral).unwrap();
        }
        let grid = s.world.start_grid.as_ref().unwrap();
        for slot in wave as usize * 6..(wave as usize + 1) * 6 {
            assert_eq!(grid.released_at[slot], Some(wave * ticks));
            // Cleared slots and nobody behind: each starter is solid at once.
            assert!(!s.world.ghost(slot), "wave {} slot {slot}", wave + 1);
        }
    }
}

#[test]
fn auto_wave_time_never_waits_for_a_car_left_on_the_grid() {
    use reverserally_game::physics::step;
    let f = Fixture::new();
    // The first wave is six humans, who drive the measured start as AI.
    let mut s = auto_wave_session(&f, 6, 12);
    let ticks = s.metadata.launch_options.extended_grid_wave_time.ticks();
    assert!(ticks < 300, "measured {ticks} ticks");
    // In the race they never move off their slots.
    let neutral = vec![[false; 4]; 12];
    while s.world.tick < ticks {
        step::advance(&mut s.world, &neutral).unwrap();
    }
    let grid = s.world.start_grid.as_ref().unwrap();
    assert_eq!(grid.released, 12);
    assert!((6..12).all(|slot| grid.released_at[slot] == Some(ticks) && s.world.ghost(slot)));
}

#[test]
fn extended_grid_wave_time_preserves_complete_world_and_zero_starts_together() {
    use reverserally_game::{recording::Schema, settings};
    for seconds in [0., 0.1, 2.1, 3.] {
        let f = Fixture::new();
        let _ = wave_session(&f, 10);
        settings::save_fields(
            &f.0.join("settings.json"),
            &[("/game/extended_grid_wave_time", json!(seconds))],
        )
        .unwrap();
        let mut original = f.session();
        let ticks = f64::from(original.metadata.launch_options.extended_grid_wave_time) * 100.;
        let ticks = ticks.round() as u64;
        let grid = original.world.start_grid.as_ref().unwrap();
        assert_eq!(grid.released, if ticks == 0 { 10 } else { 6 });
        if ticks == 0 {
            assert!(grid.countdown.is_none());
            assert!(grid.released_at.iter().all(|tick| *tick == Some(0)));
        }
        let checkpoint = original.checkpoint().unwrap();
        settings::save_fields(
            &f.0.join("settings.json"),
            &[("/game/extended_grid_wave_time", json!(1.7))],
        )
        .unwrap();
        let mut restored = Session::from_checkpoint(checkpoint.clone(), &json!({})).unwrap();
        let mut recorded = Session::from_checkpoint(checkpoint.clone(), &json!({})).unwrap();
        assert!(
            Session::from_checkpoint(checkpoint.clone(), &json!({"extended_grid_wave_time":1.7}))
                .is_err()
        );
        let mut corrupt = checkpoint;
        corrupt.metadata.launch_options.extended_grid_wave_time =
            reverserally_game::physics::start_grid::WaveTime::try_from(1.7).unwrap();
        assert!(Session::from_checkpoint(corrupt, &json!({})).is_err());
        let neutral: Value = original
            .world
            .ids
            .iter()
            .map(|id| (id.clone(), json!([0, 0, 0, 0])))
            .collect();
        for (id, count) in [(1, ticks.saturating_sub(1).max(1)), (2, 2)] {
            let result = request(
                &mut original,
                id,
                "step",
                json!({"controls":vec![neutral.clone();count as usize]}),
            )
            .unwrap();
            request(
                &mut restored,
                id,
                "step",
                json!({"controls":vec![neutral.clone();count as usize]}),
            )
            .unwrap();
            let decisions: Vec<_> = result["events"]
                .as_array()
                .unwrap()
                .iter()
                .map(|event| event["decisions"].clone())
                .collect();
            request(
                &mut recorded,
                id,
                "step",
                json!({"controls":vec![neutral.clone();count as usize],"recorded":decisions}),
            )
            .unwrap();
            reverserally_game::assert_same_fields!(original.world, restored.world);
            reverserally_game::assert_same_fields!(original.world, recorded.world);
            let schema = Schema::new(&original.world);
            let image = schema.capture(&original.world, &Value::Null).unwrap();
            assert_eq!(
                schema.decode(&image).unwrap().0,
                persistence::capture(&original.world)
            );
            let resumed =
                Session::from_checkpoint(original.checkpoint().unwrap(), &json!({})).unwrap();
            reverserally_game::assert_same_fields!(original.world, resumed.world);
        }
        assert_eq!(original.world.start_grid.as_ref().unwrap().released, 10);
    }
}

#[test]
fn wave_release_rolls_back_if_later_recorded_ai_is_invalid() {
    let f = Fixture::new();
    let mut s = wave_session(&f, 12);
    request(&mut s, 1, "init", json!({})).unwrap();
    let neutral: Value = s
        .world
        .ids
        .iter()
        .map(|id| (id.clone(), json!([0, 0, 0, 0])))
        .collect();
    request(
        &mut s,
        2,
        "step",
        json!({"controls":vec![neutral.clone();209]}),
    )
    .unwrap();
    let before = persistence::capture(&s.world);
    let null_decisions: Value = s
        .world
        .ids
        .iter()
        .map(|id| (id.clone(), Value::Null))
        .collect();
    assert!(request(&mut s, 3, "step", json!({"controls":[neutral.clone(),neutral],"recorded":[null_decisions.clone(),null_decisions]})).is_err());
    assert_eq!(persistence::capture(&s.world), before);
    assert_eq!(s.tick, 209);
}

#[test]
fn additional_driver_owns_and_releases_pit_without_aliasing_idle_state() {
    use reverserally_game::{
        assets::{car::Car, track::Track},
        physics::{
            pits,
            world::{Participant, World},
        },
    };
    let f = Fixture::new();
    let s = wave_session(&f, 10);
    let mut track = Track::decode(&fs::read(f.0.join("test.trk")).unwrap()).unwrap();
    track.pits.push([900, 900, 0]);
    let car = Car {
        name: "Formula".into(),
        hd: None,
        hd_warning: None,
        definition: s.world.cars[0].definition.clone(),
    };
    let participants: Vec<_> = s
        .world
        .ids
        .iter()
        .map(|id| Participant {
            id: id.clone(),
            car: car.clone(),
            skill: None,
        })
        .collect();
    let mut world =
        World::construct(&track, &participants, 0, Default::default(), 0, None, true).unwrap();
    world.start_grid.as_mut().unwrap().released = 10;
    world.start_grid.as_mut().unwrap().countdown = None;
    world.start_grid.as_mut().unwrap().released_at.fill(Some(0));
    world.cars[9].state.set_vec(0x58, world.pits[0].vec(0x16c));
    let mut cars = std::mem::take(&mut world.cars);
    pits::update(&mut cars, &mut world, &[[false; 4]; 24]).unwrap();
    assert_eq!(pits::owner(&world.pits[0]), Some(9));
    pits::update(&mut cars, &mut world, &[[false; 4]; 24]).unwrap();
    assert_eq!(pits::owner(&world.pits[0]), Some(9));
    world.cars = cars;
    let frame = session::frame(&world).unwrap();
    assert_eq!(
        frame["cars"][&world.ids[9]]["consumables"]["service"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    world.cars[9].state.set_vec(0x58, [0.; 3]);
    let mut cars = std::mem::take(&mut world.cars);
    pits::update(&mut cars, &mut world, &[[false; 4]; 24]).unwrap();
    assert_eq!(pits::owner(&world.pits[0]), None);
}

#[test]
fn original_start_hold_blocks_all_controls_and_preserves_checkpoint_world() {
    let f = Fixture::new();
    let options = json!({"roster":f.0.join("roster.json"),"track":f.0.join("test.trk"),"palette":f.0.join("test.pal"),"no_scenery":true,"laps":3,"settings_file":f.0.join("settings.json")});
    // Delays from original x86 execution: full countdown, final 50 updates,
    // release before GO, and release/repress on GO respectively.
    for hold in [211u8, 50, 0, 1] {
        let mut s = Session::new(&options, &f.0).unwrap();
        let mut expected = Session::new(&options, &f.0).unwrap();
        let held = json!({s.world.ids[0].clone():[1,0,1,0],s.world.ids[1].clone():[0,0,0,0]});
        let neutral = json!({s.world.ids[0].clone():[0,0,0,0],s.world.ids[1].clone():[0,0,0,0]});
        let braking = json!({s.world.ids[0].clone():[0,1,0,1],s.world.ids[1].clone():[0,0,0,0]});
        let context = json!({"tick":0,"laps":3,"completed":[0,0],"start_hold":[hold,0]});
        let response = request(
            &mut s,
            1,
            "step",
            json!({"controls":[held.clone()],"race_context":context}),
        )
        .unwrap();
        assert_eq!(
            response["events"][0]["context"]["start_hold"],
            json!([hold, 0])
        );
        request(
            &mut expected,
            1,
            "step",
            json!({"controls":[if hold == 0 { &held } else { &neutral }]}),
        )
        .unwrap();
        assert_eq!(s.world.cars[0].state.raw[1], hold.saturating_sub(1));
        let mut resumed = Session::from_checkpoint(s.checkpoint().unwrap(), &json!({})).unwrap();
        if hold > 1 {
            // Releasing and pressing AFTER GO still consumes the remaining counter.
            let frames: Vec<_> = (1..hold)
                .map(|tick| {
                    if tick == 1 {
                        neutral.clone()
                    } else if tick == 2 {
                        braking.clone()
                    } else {
                        held.clone()
                    }
                })
                .collect();
            request(&mut s, 2, "step", json!({"controls":frames})).unwrap();
            request(&mut resumed, 1, "step", json!({"controls":frames})).unwrap();
            request(
                &mut expected,
                2,
                "step",
                json!({"controls":vec![neutral.clone(); usize::from(hold-1)]}),
            )
            .unwrap();
            reverserally_game::assert_same_fields!(s.world, resumed.world);
        }
        reverserally_game::assert_same_fields!(s.world, expected.world);
        request(
            &mut s,
            if hold > 1 { 3 } else { 2 },
            "step",
            json!({"controls":[held.clone()]}),
        )
        .unwrap();
        request(
            &mut expected,
            if hold > 1 { 3 } else { 2 },
            "step",
            json!({"controls":[held]}),
        )
        .unwrap();
        reverserally_game::assert_same_fields!(s.world, expected.world);
    }
}

#[test]
fn countdown_hold_applies_only_to_the_first_wave() {
    let f = Fixture::new();
    let _ = wave_session(&f, 7);
    let roster: Vec<_> = (0..7)
        .map(|i| json!({"car":"test.car","car_index":0,"controller":"human","input_slot":i}))
        .collect();
    fs::write(
        f.0.join("roster.json"),
        serde_json::to_vec(&roster).unwrap(),
    )
    .unwrap();
    let mut s = Session::new(&json!({"roster":f.0.join("roster.json"),"track":f.0.join("test.trk"),"palette":f.0.join("test.pal"),"no_scenery":true,"laps":3,"settings_file":f.0.join("settings.json")}), &f.0).unwrap();
    let keys = input(&s);
    let horizon = s.world.laps;
    request(&mut s, 1, "step", json!({"controls":[keys],"race_context":{"tick":0,"laps":horizon,"completed":vec![0;7],"start_hold":vec![50;7]}})).unwrap();
    assert!(s.world.cars[..6].iter().all(|car| car.state.raw[1] == 49));
    assert_eq!(s.world.cars[6].state.raw[1], 0);
    let restored = Session::from_checkpoint(s.checkpoint().unwrap(), &json!({})).unwrap();
    reverserally_game::assert_same_fields!(s.world, restored.world);
}

#[test]
fn invalid_start_hold_context_rolls_back_the_complete_world() {
    let f = Fixture::new();
    let options = json!({"roster":f.0.join("roster.json"),"track":f.0.join("test.trk"),"palette":f.0.join("test.pal"),"no_scenery":true,"laps":3});
    for holds in [json!([50]), json!([50, 1]), json!([256, 0])] {
        let mut s = Session::new(&options, &f.0).unwrap();
        let before = s.world.fields();
        let keys = input(&s);
        assert!(request(&mut s, 1, "step", json!({"controls":[keys],"race_context":{"tick":0,"laps":3,"completed":[0,0],"start_hold":holds}})).is_err());
        assert_eq!(s.world.fields(), before);
        assert_eq!(s.tick, 0);
    }
    let mut s = Session::new(&options, &f.0).unwrap();
    let keys = input(&s);
    request(&mut s, 1, "step", json!({"controls":[keys.clone()]})).unwrap();
    let before = s.world.fields();
    assert!(request(&mut s, 2, "step", json!({"controls":[keys],"race_context":{"tick":1,"laps":3,"completed":[0,0],"start_hold":[50,0]}})).is_err());
    assert_eq!(s.world.fields(), before);
}

#[test]
fn righting_bypasses_the_human_start_counter() {
    use reverserally_game::physics::vehicle;
    let f = Fixture::new();
    let mut world = f.session().world;
    let mut car = world.cars[0].clone();
    car.state.raw[1] = 50;
    car.state.set_u32(0xc, 1000);
    let output =
        vehicle::before_world(&mut car, &mut world, [true; 4], |_, _| unreachable!()).unwrap();
    assert!(output.recovery);
    assert_eq!(car.state.raw[1], 50);
}

#[test]
fn ai_reverse_turns_its_nose_with_steering_while_human_controls_stay_reversed() {
    use reverserally_game::physics::vehicle;
    let f = Fixture::new();
    let s = f.session();
    for reverse in [false, true] {
        for steering in [-1.0, 1.0] {
            let mut turns = Vec::new();
            for ai in [false, true] {
                let mut w = s.world.clone();
                let mut v = w.cars[usize::from(ai)].clone();
                v.state.set_vec(0x7c, [1., 0., 0.]);
                v.state.set_vec(0x88, [0., 1., 0.]);
                v.state.set_vec(0x94, [0., 0., 1.]);
                v.state
                    .set_vec(0x64, [0., 0., if reverse { -10. } else { 10. }]);
                v.state.set_vec(0x70, [0.; 3]);
                v.state.set_u32(0xc, 0);
                v.state.set(0xa0, if reverse { -10. } else { 10. });
                for offset in [0xa4, 0xa8, 0xac, 0xb0] {
                    v.state.set(offset, 1.);
                }
                v.state.set(0xb4, 0.);
                let keys = [false, false, steering > 0., steering < 0.];
                vehicle::before_world(&mut v, &mut w, keys, |_, _| Ok((1, steering))).unwrap();
                turns.push(v.state.get(0x74));
            }
            assert!(
                turns[1] * steering > 0.,
                "AI nose must follow its steering request"
            );
            assert_eq!(turns[0], if reverse { -turns[1] } else { turns[1] });
        }
    }
}

#[test]
fn reversing_ai_checkpoint_continuation_and_failed_batch_preserve_complete_world() {
    let f = Fixture::new();
    let mut original = f.session();
    original.world.cars[1].state.set_vec(0x64, [0., 0., -10.]);
    original.world.cars[1].state.set_u32(0xc, 0);
    let cp = original.checkpoint().unwrap();
    let mut old = cp.clone();
    old.build = "another build".into();
    let error = Session::from_checkpoint(old, &json!({})).err().unwrap();
    assert!(
        error
            .to_string()
            .contains("Checkpoint was written by another build")
    );
    let mut a = Session::from_checkpoint(cp.clone(), &json!({"no_scenery":true})).unwrap();
    let mut b = Session::from_checkpoint(cp, &json!({"no_scenery":true})).unwrap();
    let controls: Value = a
        .world
        .ids
        .iter()
        .map(|id| (id.clone(), json!([0, 0, 0, 0])))
        .collect::<serde_json::Map<_, _>>()
        .into();
    let mut bad = controls.clone();
    bad[&a.world.ids[1]] = json!([1, 0, 0, 0]);
    let before = a.world.fields();
    assert!(
        request(
            &mut a,
            1,
            "step",
            json!({"controls":[controls.clone(),bad]})
        )
        .is_err()
    );
    assert_eq!(a.world.fields(), before);
    request(
        &mut a,
        2,
        "step",
        json!({"controls":vec![controls.clone();30]}),
    )
    .unwrap();
    request(&mut b, 1, "step", json!({"controls":vec![controls;30]})).unwrap();
    reverserally_game::assert_same_fields!(a.world, b.world);
}

#[test]
fn manual_replay_snapshots_preserve_retained_and_autosave_recorders() {
    use reverserally_game::recording::{Reader, Writer};
    use std::time::Duration;
    let f = Fixture::new();
    let image = |tick: u64| {
        let mut image = vec![0; 1024 + (tick % 17) as usize];
        image[..8].copy_from_slice(&tick.to_le_bytes());
        image
    };
    let header = json!({"compatibility":reverserally_game::recording::COMPATIBILITY,"observation_schema":5,"schema":{"fields":[["/test","opaque"]],"constants":[]}});
    for disk in [false, true] {
        let automatic = f.0.join(if disk { "retained.rrr" } else { "autosave.rrr" });
        let mut writer = if disk {
            Writer::new(&automatic, header.clone(), image(0)).unwrap()
        } else {
            Writer::autosave(&f.0, header.clone(), image(0)).unwrap()
        };
        for tick in 0..=535 {
            if tick != 0 {
                writer
                    .push_blocking(tick, image(tick), json!({"tick":tick}))
                    .unwrap();
            }
            if [0, 107, 501, 535].contains(&tick) {
                let path = f.0.join(format!("snapshot-{disk}-{tick}.rrr"));
                writer
                    .save(&path)
                    .unwrap()
                    .recv_timeout(Duration::from_secs(10))
                    .unwrap()
                    .unwrap();
                let before = fs::read(&path).unwrap();
                assert!(
                    writer
                        .save(&path)
                        .unwrap()
                        .recv_timeout(Duration::from_secs(10))
                        .unwrap()
                        .is_err()
                );
                assert_eq!(fs::read(&path).unwrap(), before);
                let mut reader = Reader::open(&path).unwrap();
                assert!(!reader.incomplete);
                assert_eq!(reader.ticks, tick);
                for t in [tick, 0, tick.saturating_sub(1)] {
                    reader.seek(t).unwrap();
                    assert_eq!(reader.image, image(t));
                    if t != 0 {
                        assert_eq!(reader.transition(t - 1).unwrap()["tick"], t);
                    }
                }
            }
        }
        writer.finish("completed").unwrap();
        let mut reader = Reader::open(&automatic).unwrap();
        assert_eq!(reader.ticks, 535);
        reader.seek(535).unwrap();
        assert_eq!(reader.image, image(535));
        assert!(!automatic.with_extension("rrr.partial").exists());
    }
}
#[test]
fn autosave_replaces_only_finished_races_and_preserves_interrupted_prefixes() {
    use reverserally_game::recording::{Reader, Writer};
    let f = Fixture::new();
    let header = json!({"compatibility":reverserally_game::recording::COMPATIBILITY,"observation_schema":5,"schema":{"fields":[["/test","opaque"]],"constants":[]}});
    let path = f.0.join("autosave.rrr");
    let partial = path.with_extension("rrr.partial");
    Writer::autosave(&f.0, header.clone(), vec![0])
        .unwrap()
        .finish("completed")
        .unwrap();
    let original = fs::read(&path).unwrap();
    let mut interrupted = Writer::autosave(&f.0, header.clone(), vec![0]).unwrap();
    assert_eq!(fs::read(&path).unwrap(), original);
    let prefix = fs::read(&partial).unwrap();
    assert!(Writer::autosave(&f.0, header.clone(), vec![0]).is_err());
    assert_eq!(fs::read(&partial).unwrap(), prefix);
    interrupted.push_blocking(1, vec![1], json!({})).unwrap();
    drop(interrupted);
    assert_eq!(fs::read(&path).unwrap(), original);
    let mut recovered = Reader::open(&partial).unwrap();
    recovered.seek(1).unwrap();
    assert_eq!(recovered.image, [1]);
    assert!(recovered.incomplete);
    drop(recovered);
    let mut replacement = Writer::autosave(&f.0, header.clone(), vec![0]).unwrap();
    let recovery = fs::read_dir(&f.0)
        .unwrap()
        .map(|e| e.unwrap().path())
        .find(|p| {
            p.file_name()
                .unwrap()
                .to_string_lossy()
                .starts_with("interrupted-autosave-")
        })
        .unwrap();
    assert_eq!(Reader::open(&recovery).unwrap().ticks, 1);
    assert_eq!(fs::read(&path).unwrap(), original);
    replacement.push_blocking(1, vec![2], json!({})).unwrap();
    assert!(replacement.save(&path).unwrap().recv().unwrap().is_err());
    assert_eq!(fs::read(&path).unwrap(), original);
    replacement.finish("completed").unwrap();
    let mut reader = Reader::open(&path).unwrap();
    reader.seek(1).unwrap();
    assert_eq!(reader.image, [2]);
    assert!(!reader.incomplete);
    assert!(!partial.exists());
    assert!(recovery.exists());
    assert!(Writer::new(&path, header, vec![0]).is_err());
}
#[test]
fn replay_effects_ranges_validate_material_changes_and_cancel_on_gr1_and_gr2_maps() {
    use reverserally_game::recording::{COMPATIBILITY, Prefix, Reader, Schema, Writer};
    let fixture = Fixture::new();
    for side in [512, 2048] {
        let mut session = fixture.session();
        session.world.material = vec![2; side * side].into();
        let schema = Schema::new(&session.world);
        let mut other_header = None;
        for corrupt in [false, true] {
            session.world.material.fill(2);
            session.world.tick = 0;
            let path = fixture.0.join(format!("effects-{side}-{corrupt}.rrr"));
            let checkpoint = std::sync::Arc::new(session.checkpoint().unwrap());
            let mut writer = Writer::session(
                &path,
                json!({
                    "compatibility": COMPATIBILITY, "observation_schema": 5,
                    "metadata": {"corrupt_fixture": corrupt}
                }),
                schema.capture(&session.world, &Value::Null).unwrap(),
                schema.clone(),
                checkpoint.clone(),
                false,
            )
            .unwrap();
            let cached_header = writer.cached_header();
            for tick in 1..=8 {
                session.world.tick = tick;
                // Include the far end of GR2 terrain, beyond GR1's entire map.
                session.world.material[side * side - 1] =
                    if corrupt && tick == 4 { 48 } else { tick as u8 };
                writer
                    .push_blocking(
                        tick,
                        schema.capture(&session.world, &Value::Null).unwrap(),
                        json!({}),
                    )
                    .unwrap();
            }
            let finished = writer.finish_retained("completed").unwrap();
            let mut reader = Reader::open(&path).unwrap();
            reader.seek(8).unwrap();
            let prefix = finished.prefix(8, reader.image.clone()).unwrap();
            assert!(std::sync::Arc::ptr_eq(
                &checkpoint,
                &prefix.checkpoint().unwrap()
            ));
            let join = |world: &reverserally_game::physics::world::World, race: Value| {
                prefix.continuation_schema(|schema| schema.capture(world, &race))
            };
            assert!(join(&session.world, Value::Null).is_ok());
            assert!(join(&session.world, json!({"wrong":"race"})).is_err());
            let mut changed = session.world.clone();
            changed.material[0] ^= 1;
            assert!(join(&changed, Value::Null).is_err());
            let mut changed = session.world.clone();
            changed.water += 1.;
            assert!(join(&changed, Value::Null).is_err());
            assert_eq!(
                prefix.header(),
                Prefix::open(&path, 8, reader.image.clone())
                    .unwrap()
                    .header()
            );
            if let Some(other) = &other_header {
                assert!(Prefix::open_cached(&path, 8, reader.image.clone(), Some(other)).is_err());
            }
            other_header = Some(cached_header);
            let mut reference = reader.fork().unwrap();
            let mut visited = Vec::new();
            let result = reader.visit_history(0..9, &|| false, |tick, observed| {
                visited.push(tick);
                reference.seek(tick).unwrap();
                let expected = reference.history_observation().unwrap();
                assert_eq!(observed.material, expected.material);
                assert_eq!(observed.cars, expected.cars);
                assert_eq!(observed.wheel_water, expected.wheel_water);
                assert_eq!(observed.wetness.to_bits(), expected.wetness.to_bits());
            });
            if corrupt {
                assert!(
                    result
                        .unwrap_err()
                        .to_string()
                        .contains("Invalid recorded material")
                );
                assert_eq!(visited, [0, 1, 2, 3]);
                // A new range must validate its first map even at the current tick.
                assert!(
                    reader
                        .visit_history(4..5, &|| false, |_, _| panic!("Invalid map accepted"))
                        .is_err()
                );
            } else {
                assert!(result.unwrap());
                assert_eq!(visited, (0..9).collect::<Vec<_>>());
                let visits = std::cell::Cell::new(0);
                assert!(
                    !reader
                        .visit_history(1..9, &|| visits.get() == 3, |_, _| visits
                            .set(visits.get() + 1))
                        .unwrap()
                );
                assert_eq!(reader.tick, 3);
                // Superseded passes and backwards jumps cannot reuse validation.
                assert!(reader.visit_history(0..2, &|| false, |_, _| {}).unwrap());
            }
        }
    }
}

#[test]
fn binary_replay_seeks_and_resumes_complete_world_without_source_assets() {
    use reverserally_game::{
        assets,
        recording::{COMPATIBILITY, Reader, Schema, Writer},
    };
    let f = Fixture::new();
    let mut config = reverserally_game::settings::GameSettings::default();
    config
        .game
        .weather
        .set_preset(reverserally_game::weather::Preset::HeavyRain);
    reverserally_game::settings::save(&f.0.join("settings.json"), &config).unwrap();
    let mut s = f.session();
    for _ in 0..100 {
        s.world.local_water.dry(0, [30., 0., 30.], 1., 20., 1., 1);
    }
    let ready = request(&mut s, 1, "init", json!({})).unwrap();
    let schema = Schema::new(&s.world);
    let header = json!({"compatibility":COMPATIBILITY,"observation_schema":5,"schema":schema.value(),"checkpoint_hex":reverserally_game::assets::hex(&s.checkpoint().unwrap().encode().unwrap()),"ready":ready,"metadata":{}});
    let path = f.0.join("race.rrr");
    let initial = schema.capture(&s.world, &Value::Null).unwrap();
    let mut expected = vec![assets::sha256(&initial)];
    let mut writer = Writer::new(&path, header.clone(), initial).unwrap();
    let keys = input(&s);
    for tick in 1..=520 {
        let response =
            request(&mut s, tick + 1, "step", json!({"controls":[keys.clone()]})).unwrap();
        let image = schema.capture(&s.world, &Value::Null).unwrap();
        expected.push(assets::sha256(&image));
        writer
            .push_blocking(
                tick,
                image,
                json!({"input":keys,"applied":response["events"][0],"transition":tick-1}),
            )
            .unwrap();
    }
    writer.finish("completed").unwrap();
    assert!(Writer::new(&path, header.clone(), vec![]).is_err());
    fs::remove_file(f.0.join("test.car")).unwrap();
    fs::remove_file(f.0.join("test.trk")).unwrap();
    let mut reader = Reader::open(&path).unwrap();
    assert_eq!(reader.ticks, 520);
    reader.seek(520).unwrap();
    for tick in (0..520).rev() {
        reader.seek(tick).unwrap();
        assert_eq!(assets::sha256(&reader.image), expected[tick as usize]);
    }
    for tick in [520, 499, 0, 501, 13, 99, 100, 101, 500, 519] {
        reader.seek(tick).unwrap();
        assert_eq!(assets::sha256(&reader.image), expected[tick as usize]);
        let observed = reader.observation(0).unwrap();
        let mut resumed =
            Session::from_checkpoint(reader.continuation().unwrap(), &json!({})).unwrap();
        assert_eq!(
            observed.frame,
            session::observation::Frame::parse(
                &session::frame(&resumed.world).unwrap(),
                &resumed.world.ids
            )
            .unwrap()
        );
        assert_eq!(
            schema.capture(&resumed.world, &Value::Null).unwrap(),
            reader.image
        );
        request(&mut resumed, 1, "init", json!({})).unwrap();
        for advance in 1..=10.min(520 - tick) {
            request(
                &mut resumed,
                advance + 1,
                "step",
                json!({"controls":[keys.clone()]}),
            )
            .unwrap();
            assert_eq!(
                assets::sha256(&schema.capture(&resumed.world, &Value::Null).unwrap()),
                expected[(tick + advance) as usize]
            );
        }
    }
    // Diagnostics can be requested out of order without disturbing the seek cursor.
    for tick in 0..=520 {
        reader.seek(tick).unwrap();
        let full = reader.observation(0).unwrap();
        let history = reader.history_observation().unwrap();
        assert_eq!(
            &history.wheel_water,
            &full.frame.wheel_water[..history.cars.len()]
        );
        let reverserally_game::recording::HistoryMaterial::Flat(cells) = history.material else {
            panic!("Diagnostic history must borrow the recorded material");
        };
        assert_eq!(
            reverserally_game::recording::Material::Full(cells.to_vec()),
            full.material
        );
        for (i, values) in history.cars.iter().enumerate() {
            let expected = full.frame.cars[i].values;
            assert_eq!(values.map(f64::to_bits), expected.map(f64::to_bits));
        }
        let particles: Vec<_> = history.particles.iter().map(|p| json!({"slot":p.slot,"kind":p.kind,"remaining":p.remaining,"position":p.position,"velocity":p.velocity})).collect();
        assert_eq!(json!(particles), json!(full.particles.items));
    }
    let mut reference = reader.fork().unwrap();
    assert!(
        reader
            .visit_history(0..521, &|| false, |tick, observed| {
                reference.seek(tick).unwrap();
                let expected = reference.history_observation().unwrap();
                assert_eq!(observed.material, expected.material);
                assert_eq!(observed.wheel_water, expected.wheel_water);
                for (actual, expected) in observed.cars.iter().zip(&expected.cars) {
                    assert_eq!(actual.map(f64::to_bits), expected.map(f64::to_bits));
                }
                let particles = |items: &[reverserally_game::recording::HistoryParticle]| {
                    items
                        .iter()
                        .map(|p| json!([p.slot, p.kind, p.remaining, p.position, p.velocity]))
                        .collect::<Vec<_>>()
                };
                assert_eq!(
                    particles(&observed.particles),
                    particles(&expected.particles)
                );
            })
            .unwrap()
    );
    for tick in [519, 0, 100, 99, 500, 499, 101] {
        assert_eq!(reader.transition(tick).unwrap()["transition"], tick);
        reader.seek(tick + 1).unwrap();
        assert_eq!(assets::sha256(&reader.image), expected[tick as usize + 1]);
    }
    assert!(reader.transition(520).is_err());
    std::sync::Arc::make_mut(&mut reader.header)["compatibility"] = json!("future-engine");
    assert!(reader.continuation().is_err());
    reader.observation(0).unwrap();
    drop(reader);
    let bytes = fs::read(&path).unwrap();
    let partial = f.0.join("recovered.rrr.partial");
    let mut offset = 64;
    let mut batches = Vec::new();
    while offset + 72 <= bytes.len() {
        let length =
            u64::from_le_bytes(bytes[offset + 24..offset + 32].try_into().unwrap()) as usize;
        if &bytes[offset..offset + 4] == b"TICK" {
            batches.push((
                offset,
                length,
                u32::from_le_bytes(bytes[offset + 12..offset + 16].try_into().unwrap()),
            ));
        }
        offset += 72 + length;
    }
    assert_eq!(
        batches.iter().map(|b| b.2).collect::<Vec<_>>(),
        [100, 100, 100, 100, 100, 20]
    );
    // A crash within a compressed block recovers only preceding complete blocks.
    let (offset, length, _) = batches[2];
    fs::write(&partial, &bytes[..offset + 72 + length / 2]).unwrap();
    let mut recovered = Reader::open(&partial).unwrap();
    assert_eq!(recovered.ticks, 200);
    recovered.seek(200).unwrap();
    assert_eq!(assets::sha256(&recovered.image), expected[200]);
    drop(recovered);
    fs::write(&partial, &bytes[..bytes.len() - 64]).unwrap();
    let mut recovered = Reader::open(&partial).unwrap();
    assert!(recovered.incomplete);
    recovered.seek(recovered.ticks).unwrap();
    assert_eq!(assets::sha256(&recovered.image), expected[520]);
    drop(recovered);
    fs::write(&partial, &bytes[..bytes.len() - 1]).unwrap();
    assert!(Reader::open(&partial).unwrap().incomplete);
    let corrupt = f.0.join("corrupt.rrr");
    let mut bad = bytes.clone();
    bad[120] ^= 1;
    fs::write(&corrupt, &bad).unwrap();
    assert!(Reader::open(&corrupt).is_err());
    // Indexed startup audits metadata, then verifies state blocks on access.
    let mut bad_tick = bytes.clone();
    bad_tick[batches[0].0 + 72] ^= 1;
    fs::write(&corrupt, &bad_tick).unwrap();
    let mut lazy = Reader::open(&corrupt).unwrap();
    assert!(lazy.seek(1).is_err());
    assert!(Reader::open_verified(&corrupt).is_err());
    drop(lazy);
    // Graceful abandonment drains and flushes the last short batch without publishing.
    let abandoned = f.0.join("abandoned.rrr");
    let image = schema.capture(&s.world, &Value::Null).unwrap();
    let mut writer = Writer::new(&abandoned, header.clone(), image.clone()).unwrap();
    for tick in 1..=7 {
        writer
            .push_blocking(tick, image.clone(), json!({"tick":tick}))
            .unwrap();
    }
    drop(writer);
    assert!(!abandoned.exists());
    let mut abandoned = Reader::open(&abandoned.with_extension("rrr.partial")).unwrap();
    assert_eq!(abandoned.ticks, 7);
    assert!(abandoned.incomplete);
    abandoned.seek(7).unwrap();
    assert_eq!(abandoned.image, image);
    fs::write(&corrupt, &bytes[..bytes.len() - 1]).unwrap();
    assert!(Reader::open(&corrupt).is_err());
    let zero = f.0.join("zero.rrr");
    Writer::new(
        &zero,
        header,
        schema.capture(&s.world, &Value::Null).unwrap(),
    )
    .unwrap()
    .finish("completed")
    .unwrap();
    assert_eq!(Reader::open(&zero).unwrap().ticks, 0);
}
#[test]
fn twenty_four_car_checkpoints_resume_between_every_wave_in_grid_order() {
    use reverserally_game::recording::Schema;
    let f = Fixture::new();
    let _ = wave_session(&f, 24);
    let mut roster: Vec<Value> =
        serde_json::from_slice(&fs::read(f.0.join("roster.json")).unwrap()).unwrap();
    for (i, entry) in roster.iter_mut().enumerate() {
        entry["grid_slot"] = json!(23 - i);
    }
    fs::write(
        f.0.join("roster.json"),
        serde_json::to_vec(&roster).unwrap(),
    )
    .unwrap();
    let mut s = f.session();
    request(&mut s, 1, "init", json!({})).unwrap();
    let schema = Schema::new(&s.world);
    let world_size = schema.capture(&s.world, &Value::Null).unwrap().len();
    let keys = input(&s);
    for (stage, (ticks, released)) in [
        (20, 6),
        (189, 6),
        (1, 12),
        (209, 12),
        (1, 18),
        (209, 18),
        (1, 24),
    ]
    .into_iter()
    .enumerate()
    {
        let waiting: Vec<_> = (0..24)
            .filter(|&i| s.world.waiting(i))
            .map(|i| (i, s.world.cars[i].clone()))
            .collect();
        let path = f.0.join(format!("wave-{stage}.rrcp"));
        s.checkpoint().unwrap().write_new(&path).unwrap();
        let mut resumed = Session::new(&json!({"resume_checkpoint":path}), &f.0).unwrap();
        request(&mut resumed, 1, "init", json!({})).unwrap();
        request(
            &mut s,
            stage as u64 + 2,
            "step",
            json!({"controls":vec![keys.clone();ticks]}),
        )
        .unwrap();
        request(
            &mut resumed,
            2,
            "step",
            json!({"controls":vec![keys.clone();ticks]}),
        )
        .unwrap();
        reverserally_game::assert_same_fields!(&s.world, &resumed.world);
        for (i, car) in waiting {
            assert_eq!(
                s.world.cars[i], car,
                "waiting car does not integrate on its release tick"
            );
        }
        assert_eq!(s.world.start_grid.as_ref().unwrap().released, released);
        for i in 0..24 {
            assert_eq!(s.world.waiting(i), i < 24 - released);
        }
        let image = schema.capture(&s.world, &Value::Null).unwrap();
        assert_eq!(
            image.len(),
            world_size,
            "wave updates keep world offsets fixed"
        );
        let observed = schema
            .observe_cached(
                &image,
                &observed_roster(&s.metadata.roster),
                s.tick,
                s.generation,
            )
            .unwrap();
        assert_eq!(
            observed.frame,
            session::observation::Frame::parse(&session::frame(&s.world).unwrap(), &s.world.ids)
                .unwrap()
        );
    }
}

#[test]
fn reordered_twelve_car_waves_preserve_full_world_checkpoint_and_observation() {
    use reverserally_game::recording::Schema;
    let f = Fixture::new();
    let _ = wave_session(&f, 12);
    let mut roster: Vec<Value> =
        serde_json::from_slice(&fs::read(f.0.join("roster.json")).unwrap()).unwrap();
    for (i, entry) in roster.iter_mut().enumerate() {
        entry["grid_slot"] = json!(11 - i);
    }
    fs::write(
        f.0.join("roster.json"),
        serde_json::to_vec(&roster).unwrap(),
    )
    .unwrap();
    let mut s = f.session();
    for i in 0..12 {
        assert_eq!(s.world.waiting(i), i < 6);
    }
    request(&mut s, 1, "init", json!({})).unwrap();
    let keys = input(&s);
    request(&mut s, 2, "step", json!({"controls":vec![keys.clone();20]})).unwrap();
    let waiting = s.world.cars[..6].to_vec();
    let path = f.save(&s);
    let mut resumed = Session::new(&json!({"resume_checkpoint":path}), &f.0).unwrap();
    reverserally_game::assert_same_fields!(&s.world, &resumed.world);
    let schema = Schema::new(&s.world);
    let image = schema.capture(&s.world, &Value::Null).unwrap();
    let observation = schema
        .observe_cached(
            &image,
            &observed_roster(&s.metadata.roster),
            s.tick,
            s.generation,
        )
        .unwrap();
    assert_eq!(
        observation.frame,
        session::observation::Frame::parse(&session::frame(&s.world).unwrap(), &s.world.ids)
            .unwrap()
    );
    assert!(observation.frame.consumables[0].waiting);
    request(&mut resumed, 1, "init", json!({})).unwrap();
    request(
        &mut s,
        3,
        "step",
        json!({"controls":vec![keys.clone();190]}),
    )
    .unwrap();
    request(&mut resumed, 2, "step", json!({"controls":vec![keys;190]})).unwrap();
    assert_eq!(s.world.cars[..6], waiting);
    assert!((0..12).all(|i| !s.world.waiting(i)));
    reverserally_game::assert_same_fields!(&s.world, &resumed.world);
}

#[test]
fn six_driver_names_skills_full_world_continuation_and_replay() {
    let f = Fixture::new();
    let mut roster = (0..6).map(|i| {
        if i == 5 { json!({"name":"Player","car":"test.car","car_index":0,"controller":"human","input_slot":0}) }
        else { json!({"name":format!("AI {}",i+1),"car":"test.car","car_index":0,"controller":"ai","skill":i*30+40}) }
    }).collect::<Vec<_>>();
    fs::write(
        f.0.join("roster.json"),
        serde_json::to_vec(&roster).unwrap(),
    )
    .unwrap();
    let baseline = f.session();
    let baseline_frame = session::frame(&baseline.world).unwrap();
    let grid = [3, 0, 5, 2, 1, 4];
    for (entry, slot) in roster.iter_mut().zip(grid) {
        entry["grid_slot"] = json!(slot);
    }
    fs::write(
        f.0.join("roster.json"),
        serde_json::to_vec(&roster).unwrap(),
    )
    .unwrap();
    let mut s = f.session();
    assert_eq!(s.world.ids, baseline.world.ids);
    let frame = session::frame(&s.world).unwrap();
    for (i, slot) in grid.into_iter().enumerate() {
        assert_eq!(
            frame["cars"][&s.world.ids[i]]["pose"],
            baseline_frame["cars"][&baseline.world.ids[slot]]["pose"]
        );
    }
    let initial = persistence::capture(&s.world);
    let ready = request(&mut s, 1, "init", json!({})).unwrap();
    assert_eq!(ready["metadata"]["roster"].as_array().unwrap().len(), 6);
    assert_eq!(ready["metadata"]["roster"][5]["label"], "Player");
    assert_eq!(ready["metadata"]["roster"][5]["input_slot"], 0);
    let keys = input(&s);
    request(&mut s, 2, "step", json!({"controls":vec![keys.clone();20]})).unwrap();
    let path = f.save(&s);
    let mut resumed = Session::new(&json!({"resume_checkpoint":path}), &f.0).unwrap();
    reverserally_game::assert_same_fields!(&s.world, &resumed.world);
    request(&mut resumed, 1, "init", json!({})).unwrap();
    let advanced = request(&mut s, 3, "step", json!({"controls":vec![keys.clone();30]})).unwrap();
    let decisions = advanced["events"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["decisions"].clone())
        .collect::<Vec<_>>();
    request(
        &mut resumed,
        2,
        "step",
        json!({"controls":vec![keys;30],"recorded":decisions}),
    )
    .unwrap();
    reverserally_game::assert_same_fields!(&s.world, &resumed.world);
    request(&mut s, 4, "reset", json!({})).unwrap();
    assert_eq!(persistence::capture(&s.world), initial);
    for invalid in [json!(0), json!(6), json!(-1), Value::Null] {
        let mut bad = roster.clone();
        bad[0]["grid_slot"] = invalid;
        fs::write(f.0.join("roster.json"), serde_json::to_vec(&bad).unwrap()).unwrap();
        assert!(Session::new(&json!({"roster":f.0.join("roster.json"),"track":f.0.join("test.trk"),"palette":f.0.join("test.pal")}), &f.0).is_err());
    }
    let mut too_many = roster;
    too_many.resize(25, too_many[0].clone());
    fs::write(
        f.0.join("roster.json"),
        serde_json::to_vec(&too_many).unwrap(),
    )
    .unwrap();
    assert!(Session::new(&json!({"roster":f.0.join("roster.json"),"track":f.0.join("test.trk"),"palette":f.0.join("test.pal")}), &f.0).is_err());
}

#[test]
fn complete_saves_resume_reset_and_recorded_ai_agree() {
    let f = Fixture::new();
    let mut s = f.session();
    let initial = persistence::capture(&s.world);
    request(&mut s, 1, "init", json!({})).unwrap();
    let keys = input(&s);
    request(&mut s, 2, "step", json!({"controls":vec![keys.clone();20]})).unwrap();
    let path = f.save(&s);
    assert!(session::write_new(&path, &json!({"overwrite":true})).is_err());
    let mut resumed = Session::new(&json!({"resume_checkpoint":path}), &f.0).unwrap();
    reverserally_game::assert_same_fields!(&s.world, &resumed.world);
    request(&mut resumed, 1, "init", json!({})).unwrap();
    let a = request(&mut s, 3, "step", json!({"controls":vec![keys.clone();30]})).unwrap();
    let recorded = a["events"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["decisions"].clone())
        .collect::<Vec<_>>();
    request(
        &mut resumed,
        2,
        "step",
        json!({"controls":vec![keys;30],"recorded":recorded}),
    )
    .unwrap();
    reverserally_game::assert_same_fields!(&s.world, &resumed.world);
    request(&mut s, 4, "reset", json!({})).unwrap();
    assert_eq!(persistence::capture(&s.world), initial);
    assert_eq!((s.tick, s.generation), (0, 1));
    // A checksum-valid but internally inconsistent save must still be rejected.
    let mut bad = resumed.checkpoint().unwrap();
    bad.source_tick += 1;
    let path = f.0.join("bad.rrcp");
    bad.write_new(&path).unwrap();
    assert!(Session::new(&json!({"resume_checkpoint":path}), &f.0).is_err());
}
#[test]
fn failing_second_tick_rolls_back_entire_batch() {
    let f = Fixture::new();
    let mut s = f.session();
    request(&mut s, 1, "init", json!({})).unwrap();
    let initial = persistence::capture(&s.world);
    let keys = input(&s);
    let mut oracle = f.session();
    request(&mut oracle, 1, "init", json!({})).unwrap();
    let result = request(&mut oracle, 2, "step", json!({"controls":[keys.clone()]})).unwrap();
    let first = result["events"][0]["decisions"].clone();
    let mut bad = first.clone();
    bad[&s.world.ids[1]]["before"] = json!("invalid");
    assert!(
        request(
            &mut s,
            2,
            "step",
            json!({"controls":[keys.clone(),keys.clone()],"recorded":[first,bad]})
        )
        .is_err()
    );
    assert_eq!(persistence::capture(&s.world), initial);
    assert_eq!(s.tick, 0);
    request(&mut s, 3, "step", json!({"controls":[keys]})).unwrap();
    reverserally_game::assert_same_fields!(&s.world, &oracle.world);
}

#[test]
fn additive_catalog_keeps_local_external_and_overlapping_assets() {
    let f = Fixture::new();
    let local = f.0.join("local");
    let external = f.0.join("external");
    for root in [&local, &external] {
        fs::create_dir_all(root.join("cars")).unwrap();
        fs::create_dir_all(root.join("tracks/Shared")).unwrap();
        fs::copy(f.0.join("test.car"), root.join("cars/Cars.car")).unwrap();
        fs::copy(f.0.join("test.trk"), root.join("tracks/Shared/Test.trk")).unwrap();
    }
    fs::create_dir_all(external.join("cars/Extra")).unwrap();
    fs::copy(f.0.join("test.car"), external.join("cars/Extra/Cars.car")).unwrap();
    fs::copy(
        f.0.join("test.trk"),
        external.join("tracks/Shared/Extra.trk"),
    )
    .unwrap();
    fs::create_dir(external.join("tracks/Empty")).unwrap();
    fs::write(local.join("tracks/Bad.trk"), b"invalid local track").unwrap();
    fs::copy(f.0.join("test.trk"), external.join("tracks/Bad.trk")).unwrap();
    let local_cars = local.join("cars");
    let external_cars = external.join("cars");
    let local_tracks = local.join("tracks");
    let external_tracks = external.join("tracks");
    let missing = f.0.join("missing");
    let inventory = reverserally_game::assets::catalog::catalog_directories(
        &[&local_cars, &external_cars, &local],
        &[
            &local_tracks,
            &external_tracks,
            &local_tracks.join("Shared"),
            &missing,
        ],
        Some(&local_cars.join("Cars.car")),
        Some(&local_tracks.join("Shared/Test.trk")),
    );
    let cars = inventory["cars"].as_array().unwrap();
    let tracks = inventory["tracks"].as_array().unwrap();
    assert_eq!(cars.len(), 2);
    assert_ne!(cars[0]["path"], cars[1]["path"]);
    assert_eq!(
        cars[0]["path"],
        reverserally_game::assets::display_path(
            &local_cars.join("Cars.car").canonicalize().unwrap()
        )
    );
    assert!(cars.iter().all(|c| c["path"]
        != reverserally_game::assets::display_path(
            &external_cars.join("Cars.car").canonicalize().unwrap()
        )));
    assert_eq!(tracks.len(), 3);
    assert_eq!(tracks.iter().filter(|t| t["error"].is_null()).count(), 2);
    assert!(tracks.iter().any(|t| t["path"]
        == reverserally_game::assets::display_path(
            &local_tracks.join("Bad.trk").canonicalize().unwrap()
        )
        && !t["error"].is_null()));
    assert!(tracks.iter().all(|t| {
        t["path"]
            != reverserally_game::assets::display_path(
                &external_tracks
                    .join("Shared/Test.trk")
                    .canonicalize()
                    .unwrap(),
            )
    }));
    assert!(
        inventory["groups"]
            .as_array()
            .unwrap()
            .contains(&json!("Empty"))
    );
    assert_eq!(inventory["warnings"].as_array().unwrap().len(), 2);
    let explicit_external = reverserally_game::assets::catalog::catalog_directories(
        &[&local_cars, &external_cars],
        &[&local_tracks, &external_tracks],
        Some(&external_cars.join("Cars.car")),
        Some(&external_tracks.join("Shared/Test.trk")),
    );
    assert_eq!(explicit_external["cars"].as_array().unwrap().len(), 3);
    assert_eq!(explicit_external["tracks"].as_array().unwrap().len(), 4);
    // The menu's summaries list the same, whether stored now or reused.
    let summaries = f.0.join("data/cache/asset-catalog.json");
    let shared = local_tracks.join("Shared");
    let all_cars: [&std::path::Path; 3] = [&local_cars, &external_cars, &local];
    let all_tracks: [&std::path::Path; 4] = [&local_tracks, &external_tracks, &shared, &missing];
    let both_cars: [&std::path::Path; 2] = [&local_cars, &external_cars];
    let both_tracks: [&std::path::Path; 2] = [&local_tracks, &external_tracks];
    for _ in 0..2 {
        for (cars, tracks, car, track, expected) in [
            (
                &all_cars[..],
                &all_tracks[..],
                local_cars.join("Cars.car"),
                local_tracks.join("Shared/Test.trk"),
                &inventory,
            ),
            (
                &both_cars[..],
                &both_tracks[..],
                external_cars.join("Cars.car"),
                external_tracks.join("Shared/Test.trk"),
                &explicit_external,
            ),
        ] {
            let listed = reverserally_game::assets::catalog::catalog_directories_cached(
                cars,
                tracks,
                Some(&car),
                Some(&track),
                Some(&summaries),
            );
            assert_eq!(&listed, expected);
        }
    }
    assert!(summaries.is_file());
}

#[test]
fn runtime_settings_default_to_global_and_preserve_saved_locations_and_edits() {
    let f = Fixture::new();
    let install = f.0.join("install");
    fs::create_dir(&install).unwrap();
    fs::create_dir_all(install.join("assets/palettes/RR")).unwrap();
    fs::copy(
        f.0.join("test.pal"),
        install.join("assets/palettes/RR/ReverseRally.pal"),
    )
    .unwrap();
    let source = std::path::Path::new(env!("CARGO_BIN_EXE_reverserally-game"));
    let binary = install.join(source.file_name().unwrap());
    fs::copy(source, &binary).unwrap();
    let user = f.0.join("user");
    let global = if cfg!(target_os = "windows") {
        user.join("ReverseRally")
    } else if cfg!(target_os = "macos") {
        user.join("Library/Application Support/ReverseRally")
    } else {
        user.join(".local/share/ReverseRally")
    };
    let locator = global
        .join("locations")
        .join(reverserally_game::assets::sha256(
            install.to_string_lossy().as_bytes(),
        ))
        .join("data-location.json");
    let command = || {
        let mut command = std::process::Command::new(&binary);
        command
            .current_dir(&f.0)
            .env("PATH", "")
            .env("LOCALAPPDATA", &user)
            .env("HOME", &user)
            .env_remove("XDG_DATA_HOME")
            .env_remove("REVERSERALLY_DATA_DIR")
            .env_remove("REVERSERALLY_EXTERNAL_ASSETS")
            .env("REVERSERALLY_SCENERY_CACHE", "off");
        command
    };
    let run = |out: &str, extra: &[&str], env_data: Option<&std::path::Path>| {
        let mut command = command();
        command
            .args([
                "--mode",
                "headless",
                "--car",
                "test.car",
                "--car-index",
                "0",
                "--track",
                "test.trk",
                "--ticks",
                "1",
                "--out",
                out,
            ])
            .args(extra);
        if let Some(path) = env_data {
            command.env("REVERSERALLY_DATA_DIR", path);
        }
        let result = command.output().unwrap();
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
    };
    fs::create_dir_all(global.join("assets/palettes/RR")).unwrap();
    fs::copy(
        f.0.join("test.pal"),
        global.join("assets/palettes/RR/ReverseRally.pal"),
    )
    .unwrap();
    // First launch uses Global without creating a selector or local settings.
    run("global-first", &[], None);
    assert!(global.join("settings/settings.json").is_file());
    assert!(!install.join("settings/settings.json").exists());
    assert!(!locator.exists());
    fs::create_dir_all(locator.parent().unwrap()).unwrap();
    fs::write(&locator, br#"{"mode":"local","custom_path":null}"#).unwrap();
    run("portable-first", &[], None);
    let path = install.join("settings/settings.json");
    let mut config = reverserally_game::settings::read(&path).unwrap();
    config.sound.volume = 23;
    let external = f.0.join("external");
    fs::create_dir_all(external.join("palettes/RR")).unwrap();
    config.assets.root = Some("../../external".into());
    reverserally_game::settings::save(&path, &config).unwrap();
    let edited = fs::read(&path).unwrap();
    run("portable-second", &[], None);
    assert_eq!(fs::read(&path).unwrap(), edited);
    fs::remove_file(&locator).unwrap();
    run("portable-without-selector", &[], None);
    let portable: Value = serde_json::from_slice(
        &fs::read(f.0.join("portable-without-selector/manifest.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(portable["sound_launch"]["volume"], json!(23));
    assert_eq!(
        portable["lap_database_path"],
        json!(install.join("rr.sqlite"))
    );
    assert!(!locator.exists());
    // Local assets take priority even when the external copy is invalid.
    fs::write(
        external.join("palettes/RR/ReverseRally.pal"),
        b"invalid external palette",
    )
    .unwrap();
    run("portable-local-priority", &[], None);
    let local_palette = install.join("assets/palettes/RR/ReverseRally.pal");
    fs::remove_file(&local_palette).unwrap();
    // With the local palette absent, an invalid external copy is reported.
    let failed = command()
        .current_dir(&f.0)
        .env_remove("REVERSERALLY_EXTERNAL_ASSETS")
        .env_remove("REVERSERALLY_DATA_DIR")
        .args([
            "--mode",
            "headless",
            "--car",
            "test.car",
            "--car-index",
            "0",
            "--track",
            "test.trk",
            "--ticks",
            "1",
            "--out",
            "bad-external-palette",
        ])
        .output()
        .unwrap();
    assert!(!failed.status.success());
    fs::copy(
        f.0.join("test.pal"),
        external.join("palettes/RR/ReverseRally.pal"),
    )
    .unwrap();
    run("portable-external", &[], None);
    fs::write(&local_palette, b"invalid local palette").unwrap();
    let invalid_local = command()
        .current_dir(&f.0)
        .env_remove("REVERSERALLY_EXTERNAL_ASSETS")
        .env_remove("REVERSERALLY_DATA_DIR")
        .args([
            "--mode",
            "headless",
            "--car",
            "test.car",
            "--car-index",
            "0",
            "--track",
            "test.trk",
            "--ticks",
            "1",
            "--out",
            "bad-local-palette",
        ])
        .output()
        .unwrap();
    assert!(!invalid_local.status.success());
    fs::copy(f.0.join("test.pal"), &local_palette).unwrap();
    let environment_assets = f.0.join("environment-assets");
    fs::create_dir_all(environment_assets.join("palettes/RR")).unwrap();
    fs::create_dir_all(environment_assets.join("cars")).unwrap();
    fs::copy(
        f.0.join("test.car"),
        environment_assets.join("cars/test.car"),
    )
    .unwrap();
    fs::write(
        f.0.join("environment-roster.json"),
        serde_json::to_vec(&json!([{
            "car": "${REVERSERALLY_EXTERNAL_ASSETS}/cars/test.car", "car_index": 0
        }]))
        .unwrap(),
    )
    .unwrap();
    fs::write(
        environment_assets.join("palettes/RR/ReverseRally.pal"),
        b"invalid environment palette",
    )
    .unwrap();
    let environment_run = |out: &str| {
        command()
            .current_dir(&f.0)
            .env_remove("REVERSERALLY_DATA_DIR")
            .env("REVERSERALLY_EXTERNAL_ASSETS", "environment-assets")
            .env("REVERSERALLY_SCENERY_CACHE", "off")
            .args([
                "--mode",
                "headless",
                "--roster",
                "environment-roster.json",
                "--track",
                "test.trk",
                "--ticks",
                "1",
                "--out",
                out,
            ])
            .output()
            .unwrap()
    };
    // Local assets also take priority over the environment's external root.
    let local_result = environment_run("local-before-environment-palette");
    assert!(
        local_result.status.success(),
        "{}",
        String::from_utf8_lossy(&local_result.stderr)
    );
    fs::remove_file(&local_palette).unwrap();
    // Without local assets, the environment root wins over the root in JSON.
    assert!(!environment_run("bad-environment-palette").status.success());
    fs::copy(
        f.0.join("test.pal"),
        environment_assets.join("palettes/RR/ReverseRally.pal"),
    )
    .unwrap();
    let environment_result = environment_run("environment-palette");
    assert!(
        environment_result.status.success(),
        "{}",
        String::from_utf8_lossy(&environment_result.stderr)
    );
    fs::copy(f.0.join("test.pal"), &local_palette).unwrap();
    assert!(!f.0.join("settings/settings.json").exists());
    let env_data = f.0.join("env-data");
    for data in [&env_data, &f.0.join("cli-data")] {
        fs::create_dir_all(data.join("assets/palettes/RR")).unwrap();
        fs::copy(
            f.0.join("test.pal"),
            data.join("assets/palettes/RR/ReverseRally.pal"),
        )
        .unwrap();
    }
    run("portable-env", &[], Some(&env_data));
    assert!(env_data.join("settings/settings.json").is_file());
    run("portable-cli", &["--data-dir", "cli-data"], Some(&env_data));
    assert!(f.0.join("cli-data/settings/settings.json").is_file());
    assert_eq!(fs::read(&path).unwrap(), edited);
    fs::create_dir_all(locator.parent().unwrap()).unwrap();
    fs::create_dir_all(global.join("assets/palettes/RR")).unwrap();
    fs::copy(
        f.0.join("test.pal"),
        global.join("assets/palettes/RR/ReverseRally.pal"),
    )
    .unwrap();
    fs::write(&locator, br#"{"mode":"global","custom_path":null}"#).unwrap();
    run("global-location", &[], None);
    assert!(global.join("settings/settings.json").is_file());
    let manifest = |name: &str| -> Value {
        serde_json::from_slice(&fs::read(f.0.join(name).join("manifest.json")).unwrap()).unwrap()
    };
    assert_eq!(
        manifest("global-location")["lap_database_path"],
        json!(global.join("rr.sqlite"))
    );
    let custom = f.0.join("custom-data");
    fs::create_dir_all(custom.join("assets/palettes/RR")).unwrap();
    fs::copy(
        f.0.join("test.pal"),
        custom.join("assets/palettes/RR/ReverseRally.pal"),
    )
    .unwrap();
    fs::write(
        &locator,
        serde_json::to_vec(&json!({"mode":"custom","custom_path":custom})).unwrap(),
    )
    .unwrap();
    run("custom-location", &[], None);
    assert!(custom.join("settings/settings.json").is_file());
    assert_eq!(
        manifest("custom-location")["lap_database_path"],
        json!(custom.join("rr.sqlite"))
    );
    for name in ["global-location", "custom-location"] {
        assert_eq!(
            manifest(name)["physics"]["initial_fingerprint"],
            manifest("portable-first")["physics"]["initial_fingerprint"]
        );
    }
    let selection = fs::read(&locator).unwrap();
    run("env-over-custom", &[], Some(&env_data));
    run(
        "cli-over-custom-and-env",
        &["--data-dir", "cli-data"],
        Some(&env_data),
    );
    assert_eq!(fs::read(&locator).unwrap(), selection);
    assert_eq!(fs::read(&path).unwrap(), edited);
}

#[test]
fn chosen_car_styles_launch_with_their_driver_and_are_recorded_for_playback() {
    use reverserally_game::recording::{COMPATIBILITY, Reader, Schema, Writer};
    let f = Fixture::new();
    let style = json!({"hd_model":false,"wheels":"cylinder"});
    fs::write(
        f.0.join("roster.json"),
        serde_json::to_vec(&json!([
            {"car":"test.car","car_index":0,"car_style":style},
            {"car":"test.car","car_index":0,"controller":"ai","car_style":{}},
            {"car":"test.car","car_index":0,"controller":"ai"}
        ]))
        .unwrap(),
    )
    .unwrap();
    let mut s = f.session();
    // Only a real choice travels; drivers on the defaults keep the viewer's options.
    let chosen = |roster: &[session::Driver]| {
        roster
            .iter()
            .map(|driver| driver.car_style.map(|style| json!(style)))
            .collect::<Vec<_>>()
    };
    assert_eq!(
        chosen(&s.metadata.roster),
        [Some(style.clone()), None, None]
    );
    let ready = request(&mut s, 1, "init", json!({})).unwrap();
    let ids = s.world.ids.clone();
    let recorded = |ready: &Value| {
        ids.iter()
            .map(|id| ready["visuals"][id].get("car_style").cloned())
            .collect::<Vec<_>>()
    };
    assert_eq!(recorded(&ready), [Some(style.clone()), None, None]);
    let schema = Schema::new(&s.world);
    let header = json!({"compatibility":COMPATIBILITY,"observation_schema":5,"schema":schema.value(),"checkpoint_hex":reverserally_game::assets::hex(&s.checkpoint().unwrap().encode().unwrap()),"ready":ready,"metadata":{}});
    let path = f.0.join("styled.rrr");
    let initial = schema.capture(&s.world, &Value::Null).unwrap();
    Writer::new(&path, header, initial)
        .unwrap()
        .finish("completed")
        .unwrap();
    fs::remove_file(f.0.join("test.car")).unwrap();
    let reader = Reader::open(&path).unwrap();
    assert_eq!(recorded(&reader.header["ready"]), [Some(style), None, None]);
    for invalid in [
        r#"{"car":"a","car_style":null}"#,
        r#"{"car":"a","car_style":{"paint":"red"}}"#,
        r#"{"car":"a","car_style":{"wheels":"square"}}"#,
        r#"{"car":"a","car_style":{"hd_model":1}}"#,
    ] {
        assert!(
            serde_json::from_str::<reverserally_game::assets::launch::Entry>(invalid).is_err(),
            "{invalid}"
        );
    }
}

#[test]
fn standalone_game_preview_save_and_replay_need_no_external_programs() {
    let f = Fixture::new();
    let run = |args: &[&str]| {
        let output = std::process::Command::new(env!("CARGO_BIN_EXE_reverserally-game"))
            .current_dir(&f.0)
            .env("PATH", "")
            .env_remove("REVERSERALLY_EXTERNAL_ASSETS")
            .env("REVERSERALLY_SCENERY_CACHE", "off")
            .env("REVERSERALLY_DATA_DIR", f.0.join("data"))
            .args(args)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
    };
    run(&[
        "--mode",
        "headless",
        "--roster",
        "roster.json",
        "--track",
        "test.trk",
        "--palette",
        "test.pal",
        "--ticks",
        "30",
        "--out",
        "run",
        "--save-checkpoint",
        "save.json",
    ]);
    run(&["--replay", "run"]);
    run(&["--replay", "run", "--regenerate-ai"]);
    let source_manifest = fs::read(f.0.join("run/manifest.json")).unwrap();
    run(&[
        "--import-replay",
        "run",
        "--record",
        "imported.rrr",
        "--diagnostic-replay",
    ]);
    run(&["--replay", "imported.rrr", "--regenerate-ai"]);
    assert_eq!(
        fs::read(f.0.join("run/manifest.json")).unwrap(),
        source_manifest
    );
    run(&[
        "--mode",
        "headless",
        "--resume-checkpoint",
        "save.json",
        "--ticks",
        "20",
        "--out",
        "resumed",
    ]);
    run(&["--replay", "resumed", "--regenerate-ai"]);
    let six = (0..6).map(|i| {
        if i == 5 { json!({"name":"Player","car":"test.car","car_index":0,"controller":"human","input_slot":0}) }
        else { json!({"name":format!("AI {}",i+1),"car":"test.car","car_index":0,"controller":"ai","skill":80+i*20}) }
    }).collect::<Vec<_>>();
    fs::write(f.0.join("six.json"), serde_json::to_vec(&six).unwrap()).unwrap();
    run(&[
        "--mode",
        "headless",
        "--roster",
        "six.json",
        "--track",
        "test.trk",
        "--palette",
        "test.pal",
        "--ticks",
        "30",
        "--out",
        "six-run",
        "--save-checkpoint",
        "six-save.json",
    ]);
    run(&["--replay", "six-run", "--regenerate-ai"]);
    run(&[
        "--mode",
        "headless",
        "--resume-checkpoint",
        "six-save.json",
        "--ticks",
        "20",
        "--out",
        "six-resumed",
    ]);
    run(&["--replay", "six-resumed", "--regenerate-ai"]);
    fs::write(
        f.0.join("preview.json"),
        br#"{"track":"test.trk","palette":"test.pal"}"#,
    )
    .unwrap();
    run(&[
        "--asset-helper",
        "preview",
        "--helper-request",
        "preview.json",
        "--helper-output",
        "preview-result.json",
    ]);
    run(&["--car", "test.car", "--list-cars"]);
    let catalog = reverserally_game::assets::catalog::catalog(&f.0, &f.0, None, None);
    let cars = catalog["cars"].as_array().unwrap();
    let tracks = catalog["tracks"].as_array().unwrap();
    assert_eq!(cars.len(), 1);
    assert_eq!(tracks.len(), 1);
    assert!(
        cars.iter()
            .any(|c| c["path"].as_str().unwrap().ends_with("test.car"))
    );
    assert!(tracks.iter().any(|t| t["name"] == "test"));
    // Explicit record reset touches only the fixed trailer prefix, on a copy.
    let original = fs::read(f.0.join("test.trk")).unwrap();
    let mut copy = original.clone();
    copy.extend([42; 112]);
    fs::write(f.0.join("records.trk"), &copy).unwrap();
    fs::write(f.0.join("reset.json"),serde_json::to_vec(&json!({"track":"records.trk","expected_sha256":reverserally_game::assets::sha256(&copy)})).unwrap()).unwrap();
    run(&[
        "--asset-helper",
        "records",
        "--helper-request",
        "reset.json",
        "--helper-output",
        "reset-result.json",
    ]);
    let reset = fs::read(f.0.join("records.trk")).unwrap();
    assert_eq!(&reset[..original.len()], original);
    assert_eq!(
        &reset[original.len() + 105..],
        &copy[original.len() + 105..]
    );
    assert_ne!(reset, copy);
    assert!(f.0.join("data/settings/settings.json").is_file());
    // Saved preferences affect launch presentation, while checkpoints retain physics.
    let mut config = reverserally_game::settings::GameSettings::default();
    config.window.resolution = [1920, 1080];
    config.graphics.shadow_map_size = 4096;
    config.graphics.anisotropy = 8;
    config.graphics.render_fps = 60;
    config.sound.volume = 13;
    config.consumables.tyre_wear = 25;
    let config_path = f.0.join("custom-settings.json");
    fs::write(&config_path, serde_json::to_vec(&config).unwrap()).unwrap();
    let saved_config = fs::read(&config_path).unwrap();
    run(&[
        "--mode",
        "headless",
        "--roster",
        "roster.json",
        "--track",
        "test.trk",
        "--palette",
        "test.pal",
        "--settings",
        "custom-settings.json",
        "--ticks",
        "5",
        "--out",
        "configured",
        "--save-checkpoint",
        "configured-save.json",
    ]);
    let manifest = |name: &str| -> Value {
        serde_json::from_slice(&fs::read(f.0.join(name).join("manifest.json")).unwrap()).unwrap()
    };
    let configured = manifest("configured");
    assert_eq!(configured["window_size"], json!([1920, 1080]));
    assert_eq!(configured["render_fps"], 60);
    assert_eq!(configured["sound_launch"]["volume"], 13);
    assert_eq!(configured["physics"]["settings"]["tyre_wear"], 25);
    run(&[
        "--mode",
        "headless",
        "--roster",
        "roster.json",
        "--track",
        "test.trk",
        "--palette",
        "test.pal",
        "--settings",
        "custom-settings.json",
        "--ticks",
        "5",
        "--out",
        "overridden",
        "--window-size",
        "1280",
        "800",
        "--render-fps",
        "144",
        "--sound-volume",
        "70",
    ]);
    let overridden = manifest("overridden");
    assert_eq!(overridden["window_size"], json!([1280, 800]));
    assert_eq!(overridden["render_fps"], 144);
    assert_eq!(overridden["sound_launch"]["volume"], 70);
    assert_eq!(fs::read(&config_path).unwrap(), saved_config);
    config.consumables.tyre_wear = 0;
    reverserally_game::settings::save(&config_path, &config).unwrap();
    run(&[
        "--mode",
        "headless",
        "--resume-checkpoint",
        "configured-save.json",
        "--settings",
        "custom-settings.json",
        "--ticks",
        "5",
        "--out",
        "configured-resumed",
    ]);
    assert_eq!(
        manifest("configured-resumed")["physics"]["settings"]["tyre_wear"],
        25
    );
    run(&["--replay", "configured-resumed", "--regenerate-ai"]);
    fs::write(&config_path, b"invalid JSON").unwrap();
    run(&[
        "--settings",
        "custom-settings.json",
        "--replay",
        "configured",
        "--regenerate-ai",
    ]);
    // Do not accept truncated, extra or modified logged observations.
    use std::io::Write;
    fs::OpenOptions::new()
        .append(true)
        .open(f.0.join("run/states.csv"))
        .unwrap()
        .write_all(b"extra\n")
        .unwrap();
    let status = std::process::Command::new(env!("CARGO_BIN_EXE_reverserally-game"))
        .current_dir(&f.0)
        .args(["--replay", "run"])
        .output()
        .unwrap();
    assert!(!status.status.success());
}
