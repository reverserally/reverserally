use super::startup::{StartupError, startup_error_view};
use super::{
    test_fixture::{Fixture, fixture_entry},
    *,
};
use crate::{Args, race_ui::*, render, simulation::Simulation};
use bevy::prelude::*;
use reverserally_game::settings;
use serde_json::json;
use std::fs;

#[test]
fn startup_error_is_readable_without_starting_a_native_session() {
    let mut app = App::new();
    app.add_plugins(MinimalPlugins);
    app.insert_resource(StartupError(
        "Cannot publish settings: Permission denied".into(),
    ));
    app.add_systems(Startup, startup_error_view);
    app.update();
    let world = app.world_mut();
    let texts: Vec<_> = world
        .query::<&Text>()
        .iter(world)
        .map(|text| text.0.clone())
        .collect();
    assert!(
        texts
            .iter()
            .any(|text| text == "ReverseRally could not start")
    );
    assert!(texts.iter().any(|text| text.contains("Permission denied")));
    assert!(!world.contains_non_send::<Simulation>());
}

#[test]
fn startup_preserves_saved_settings_roster_assets_and_unrelated_stages() {
    let fixture = Fixture::new();
    let args = prepare(fixture.0.clone()).unwrap();
    let settings_path = args.settings_file.unwrap();
    let roster_path = args.roster.unwrap();
    let mut settings = settings::read(&settings_path).unwrap();
    settings.sound.volume = 17;
    settings.game.race_laps = 7;
    settings::save(&settings_path, &settings).unwrap();
    let saved_settings = fs::read(&settings_path).unwrap();
    let mut roster: serde_json::Value =
        serde_json::from_slice(&fs::read(&roster_path).unwrap()).unwrap();
    roster[0]["name"] = json!("Returning Player");
    let saved_roster = serde_json::to_vec_pretty(&roster).unwrap();
    fs::write(&roster_path, &saved_roster).unwrap();
    let asset_path = fixture.0.join("assets").join(CAR);
    let bundled = fs::read(&asset_path).unwrap();
    let mut edited = bundled.clone();
    edited.extend_from_slice(b"preserved opaque data");
    fs::write(&asset_path, &edited).unwrap();
    let interrupted = asset_path.with_extension("extracting");
    fs::write(&interrupted, b"unrelated interrupted extraction").unwrap();
    let old_roster_stage = roster_path.with_extension("json.tmp");
    fs::write(&old_roster_stage, b"unrelated interrupted roster").unwrap();

    for _ in 0..2 {
        seed_asset(&fixture.0, &fixture_entry(CAR), &bundled).unwrap();
        prepare(fixture.0.clone()).unwrap();
        assert_eq!(fs::read(&settings_path).unwrap(), saved_settings);
        assert_eq!(fs::read(&roster_path).unwrap(), saved_roster);
        assert_eq!(fs::read(&asset_path).unwrap(), edited);
        assert_eq!(
            fs::read(&interrupted).unwrap(),
            b"unrelated interrupted extraction"
        );
        assert_eq!(
            fs::read(&old_roster_stage).unwrap(),
            b"unrelated interrupted roster"
        );
    }
}

#[test]
fn app_first_use_settings_are_the_desktop_defaults_with_mobile_graphics() {
    let fixture = Fixture::empty();
    let args = app_configuration(fixture.0.clone()).unwrap();
    let seeded = settings::read(args.settings_file.as_ref().unwrap()).unwrap();
    let mut expected = settings::defaults().unwrap();
    expected.graphics.shadow_mode = crate::graphics::ShadowMode::Simple;
    expected.graphics.car_shadow_mode = crate::graphics::ShadowMode::Simple;
    expected.graphics.anisotropy = 1;
    expected.graphics.render_fps = 60;
    expected.graphics.scene_resolution = 720;
    expected.camera.mode = crate::CameraMode::Follow;
    expected.game.gr2_ai_planning = reverserally_engine::physics::gr2_ai::Planning::Economy;
    assert_eq!(
        serde_json::to_value(&seeded).unwrap(),
        serde_json::to_value(&expected).unwrap()
    );
    assert_eq!(
        seeded.game.ai_skill_mode,
        reverserally_engine::ai_skills::Mode::Dynamic
    );
    assert!(seeded.effects.show_replay_controls);
}

#[test]
fn rejected_saved_settings_are_preserved_without_reseeding_the_roster() {
    let fixture = Fixture::new();
    let args = prepare(fixture.0.clone()).unwrap();
    let path = args.settings_file.unwrap();
    let mut settings: serde_json::Value =
        serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    settings["window"].as_object_mut().unwrap().remove("mode");
    let rejected = serde_json::to_vec_pretty(&settings).unwrap();
    fs::write(&path, &rejected).unwrap();
    let roster_path = args.roster.unwrap();
    fs::write(&roster_path, b"preserve existing roster even on failure").unwrap();
    let error = prepare(fixture.0.clone()).unwrap_err();
    assert!(format!("{error:#}").contains("missing field `mode`"));
    assert_eq!(fs::read(path).unwrap(), rejected);
    assert_eq!(
        fs::read(roster_path).unwrap(),
        b"preserve existing roster even on failure"
    );
}

#[test]
fn bundled_asset_seeding_rejects_unknown_paths_and_oversized_payloads() {
    let fixture = Fixture::new();
    for name in ["../outside", "/outside", "cars/unknown.exe"] {
        assert!(
            reverserally_engine::android_bundle::Entry::new(name.to_owned(), b"payload").is_err()
        );
    }
    let palette = fixture.0.join("assets/palettes/RR/ReverseRally.pal");
    let original = fs::read(&palette).unwrap();
    let oversized = vec![0; 64 * 1024 + 1];
    assert!(
        seed_asset(
            &fixture.0,
            &fixture_entry("palettes/RR/ReverseRally.pal"),
            &oversized
        )
        .is_err()
    );
    assert_eq!(fs::read(&palette).unwrap(), original);
    fs::remove_file(&palette).unwrap();
    assert!(
        seed_asset(
            &fixture.0,
            &fixture_entry("palettes/RR/ReverseRally.pal"),
            &oversized
        )
        .is_err()
    );
    assert!(!palette.exists());
    seed_asset(
        &fixture.0,
        &fixture_entry("palettes/RR/ReverseRally.pal"),
        &original,
    )
    .unwrap();
    assert_eq!(fs::read(palette).unwrap(), original);
}

#[test]
fn rejected_existing_assets_are_not_replaced_by_bundled_defaults() {
    let fixture = Fixture::new();
    let path = fixture.0.join("assets").join(CAR);
    let bundled = fs::read(&path).unwrap();
    fs::write(&path, b"invalid existing car").unwrap();
    seed_asset(&fixture.0, &fixture_entry(CAR), &bundled).unwrap();
    let args = prepare(fixture.0.clone()).unwrap();
    assert!(
        crate::run_session_with(args, |_, _| {
            panic!("Rejected car must not start a session using fallback assets")
        })
        .is_err()
    );
    assert_eq!(fs::read(path).unwrap(), b"invalid existing car");
}

#[test]
fn concurrent_first_use_seeding_publishes_one_complete_file() {
    let fixture = Fixture::new();
    let path = fixture.0.join("concurrent.json");
    let barrier = std::sync::Barrier::new(2);
    std::thread::scope(|scope| {
        for value in *b"ab" {
            let path = &path;
            let barrier = &barrier;
            scope.spawn(move || {
                barrier.wait();
                seed_file(path, &vec![value; 65536]).unwrap();
            });
        }
    });
    let published = fs::read(&path).unwrap();
    assert!(published == vec![b'a'; 65536] || published == vec![b'b'; 65536]);
    seed_file(&path, b"must not replace the published file").unwrap();
    assert_eq!(fs::read(path).unwrap(), published);
    assert!(fs::read_dir(&fixture.0).unwrap().all(|entry| {
        !entry
            .unwrap()
            .file_name()
            .to_string_lossy()
            .starts_with(".android-seed-")
    }));
}

#[test]
fn spike_starts_human_first_and_twenty_three_native_ai_without_recording() {
    let fixture = Fixture::new();
    let args = prepare(fixture.0.clone()).unwrap();
    assert!(args.watch.is_none());
    assert!(args.is_android_spike());
    assert!(!args.opens_menu());
    assert_eq!(args.laps, Some(3));
    assert_eq!(args.render_fps, 120);
    assert_eq!(args.camera_mode(), crate::CameraMode::Follow);
    assert_eq!(args.preferences.camera.mode, crate::CameraMode::Follow);
    assert_eq!(
        args.preferences.graphics.show_fps,
        settings::FpsDisplay::Graph
    );
    assert_eq!(
        args.graphics_settings().shadow_mode,
        crate::graphics::ShadowMode::Simple
    );
    assert_eq!(
        args.graphics_settings().car_shadow_mode,
        crate::graphics::ShadowMode::Simple
    );
    assert!(!args.preferences.effects.show_replay_controls);
    let mut sim = fixture.simulation();
    assert_eq!(sim.current.count, 24);
    assert!(!sim.bridge.ai[0]);
    assert!(sim.bridge.ai[1..24].iter().all(|ai| *ai));
    assert_eq!(sim.bridge.input_slots[0], 0);
    assert!(sim.bridge.world().is_ok());
    assert!(sim.playback.is_none());
    assert_eq!(
        sim.log.settings.recording,
        crate::simulation::Recording::Off
    );
    assert!(sim.log.settings.statistics_untracked);
    assert!(sim.log.settings.lap_database_path.is_none());
    assert!(sim.save_replay(&fixture.0.join("unavailable.rrr")).is_err());
    let mut flow = Flow::new(true);
    let before = sim.bridge.checkpoint().unwrap();
    assert!(!control_race_flow(&mut sim, &mut flow, false).unwrap());
    assert!(flow.action.is_none());
    control_race_flow(&mut sim, &mut flow, true).unwrap();
    assert!(matches!(flow.action, Some(Action::Start)));
    assert_eq!(sim.bridge.checkpoint().unwrap(), before);
    assert!(!fixture.0.join("replays").exists());
}

#[test]
fn unattended_frame_driver_starts_and_resumes_without_consuming_background_ticks() {
    let fixture = reverserally_core::test_fixture::Fixture::new();
    let mut world = crate::session_tests::menu_session::control_input_world(
        &fixture, true, false, false, false, 0.,
    );
    let initial = world
        .non_send_mut::<Simulation>()
        .bridge
        .checkpoint()
        .unwrap();
    // Merely enabling the feature must not take over an ordinary desktop session.
    update_race_flow(&mut world);
    assert!(world.resource::<Flow>().action.is_none());
    assert_eq!(world.resource::<Flow>().phase, Phase::Briefing);
    world
        .non_send_mut::<Simulation>()
        .log
        .settings
        .android_spike = true;
    update_race_flow(&mut world);
    assert_eq!(
        world
            .non_send_mut::<Simulation>()
            .bridge
            .checkpoint()
            .unwrap(),
        initial
    );
    let frame = std::time::Duration::from_millis(50);
    for _ in 0..55 {
        update_race_flow(&mut world);
        render::check_drive_after(&mut world, frame);
    }
    assert_eq!(world.resource::<Flow>().phase, Phase::Racing);
    assert!(world.non_send::<Simulation>().bridge.tick > 0);
    let paused_tick = world.non_send::<Simulation>().bridge.tick;
    let paused = world
        .non_send_mut::<Simulation>()
        .bridge
        .checkpoint()
        .unwrap();
    world
        .query::<&mut Window>()
        .single_mut(&mut world)
        .unwrap()
        .focused = false;
    for _ in 0..20 {
        update_race_flow(&mut world);
        render::check_drive_after(&mut world, frame);
    }
    assert_eq!(world.resource::<Flow>().phase, Phase::Paused);
    assert_eq!(
        world
            .non_send_mut::<Simulation>()
            .bridge
            .checkpoint()
            .unwrap(),
        paused
    );
    world
        .query::<&mut Window>()
        .single_mut(&mut world)
        .unwrap()
        .focused = true;
    update_race_flow(&mut world);
    render::check_drive_after(&mut world, frame);
    assert_eq!(world.resource::<Flow>().phase, Phase::Countdown);
    assert_eq!(
        world
            .non_send_mut::<Simulation>()
            .bridge
            .checkpoint()
            .unwrap(),
        paused
    );
    for _ in 0..55 {
        update_race_flow(&mut world);
        render::check_drive_after(&mut world, frame);
    }
    assert_eq!(world.resource::<Flow>().phase, Phase::Racing);
    assert!(world.non_send::<Simulation>().bridge.tick > paused_tick);
    render::stop(&mut world).unwrap();
}

#[test]
fn touch_frame_driver_matches_native_human_controls_for_the_complete_world() {
    use bevy::input::touch::{TouchInput, TouchPhase};
    let assets = Fixture::new();
    let shell = reverserally_core::test_fixture::Fixture::new();
    let mut world = crate::session_tests::menu_session::control_input_world(
        &shell, true, false, false, false, 0.,
    );
    render::stop(&mut world).unwrap();
    let args = prepare(assets.0.clone()).unwrap();
    render::start(&mut world, assets.simulation(), &args).unwrap();
    let mut reference = assets.simulation();
    reference.wait_for_race_confirmation = true;
    world.resource_mut::<Flow>().phase = Phase::Racing;
    world.init_resource::<touch::Controls>();
    world.init_resource::<Messages<TouchInput>>();
    let touch_system = world.register_system(touch::update);
    let (entity, size) = world
        .query::<(Entity, &Window)>()
        .single(&world)
        .map(|(id, window)| (id, Vec2::new(window.width(), window.height())))
        .unwrap();
    let bounds = touch::layout(Rect::from_corners(Vec2::ZERO, size));
    for (id, key) in [(1, 0), (2, 2)] {
        world.write_message(TouchInput {
            id,
            phase: TouchPhase::Started,
            position: Vec2::new(
                bounds.arrows[key].center().x,
                bounds.arrows[key].max.y + 20.,
            ),
            window: entity,
            force: None,
        });
    }
    // Real touch system -> normal frame driver -> owned native session.
    for frame in 0..30 {
        world.run_system(touch_system).unwrap();
        render::check_drive_after(&mut world, std::time::Duration::from_millis(10));
        let mut input = [[0; 4]; crate::bridge::MAX_PLAYERS];
        input[0] = if frame < 15 { [1, 0, 1, 0] } else { [0; 4] };
        reference.advance_realtime(1, input).unwrap();
        assert!(
            reverserally_engine::physics::persistence::capture(
                world.non_send::<Simulation>().bridge.world().unwrap()
            ) == reverserally_engine::physics::persistence::capture(
                reference.bridge.world().unwrap()
            ),
            "Complete native world differs at frame {frame}"
        );
        assert_eq!(
            crate::race::recording::capture(&world.non_send::<Simulation>().race).unwrap(),
            crate::race::recording::capture(&reference.race).unwrap()
        );
        if frame == 14 {
            for id in [1, 2] {
                world.write_message(TouchInput {
                    id,
                    phase: TouchPhase::Ended,
                    position: Vec2::ZERO,
                    window: entity,
                    force: None,
                });
            }
        }
    }
    assert_eq!(world.resource::<render::ViewState>().follow_player, 0);
    render::stop(&mut world).unwrap();
}

#[test]
fn touch_view_tray_cycles_cars_toggles_the_hud_and_holds_zoom_through_shortcuts() {
    use crate::input::ShortcutInput;
    use bevy::input::{
        keyboard::Key,
        touch::{TouchInput, TouchPhase},
    };
    let assets = Fixture::new();
    let shell = reverserally_core::test_fixture::Fixture::new();
    let mut world = crate::session_tests::menu_session::control_input_world(
        &shell, true, false, false, false, 0.,
    );
    render::stop(&mut world).unwrap();
    let args = prepare(assets.0.clone()).unwrap();
    render::start(&mut world, assets.simulation(), &args).unwrap();
    world.resource_mut::<Flow>().phase = Phase::Racing;
    world.insert_resource(crate::options::Editor::new(&args).unwrap());
    world.init_resource::<crate::controller_ui::Navigation>();
    world.init_resource::<crate::input::PromptDevice>();
    world.init_resource::<crate::controller_ui::TouchActions>();
    world.init_resource::<view_controls::ViewControls>();
    world.init_resource::<Messages<TouchInput>>();
    let paint = world.register_system(view_controls::paint);
    let input = world.register_system(view_controls::input);
    let window = world
        .query_filtered::<Entity, With<Window>>()
        .single(&world)
        .unwrap();
    let mut next_id = 0;
    let mut touch = |world: &mut World, phase, position| {
        if phase == TouchPhase::Started {
            next_id += 1;
        }
        world.write_message(TouchInput {
            id: next_id,
            phase,
            position,
            window,
            force: None,
        });
    };
    let frame = |world: &mut World| {
        world.run_system(input).unwrap();
        crate::controller_ui::resolve(world);
    };
    let center = |world: &World, label: &str| {
        world
            .resource::<view_controls::ViewControls>()
            .buttons()
            .iter()
            .find(|(entry, _)| entry.label == label)
            .unwrap_or_else(|| panic!("{label} is missing"))
            .1
            .center()
    };
    let shortcut = |world: &World, action: &str, held: bool| {
        let shortcuts = crate::input::shortcuts(world.get_resource());
        let keys = world.resource::<ButtonInput<Key>>();
        if held {
            shortcuts.pressed(keys, action)
        } else {
            shortcuts.just_pressed(keys, action)
        }
    };

    world.run_system(paint).unwrap();
    assert_eq!(
        world
            .resource::<view_controls::ViewControls>()
            .buttons()
            .len(),
        1,
        "only the View toggle until it opens"
    );
    let view = center(&world, "View");
    touch(&mut world, TouchPhase::Started, view);
    touch(&mut world, TouchPhase::Ended, view);
    frame(&mut world);
    world.run_system(paint).unwrap();
    let next = center(&world, "Next car");

    // Next car taps the rebindable focus shortcut, which the frame reads as Tab.
    touch(&mut world, TouchPhase::Started, next);
    frame(&mut world);
    assert!(!world.resource::<ButtonInput<Key>>().just_pressed(Key::Tab));
    touch(&mut world, TouchPhase::Ended, next);
    frame(&mut world);
    assert!(world.resource::<ButtonInput<Key>>().just_pressed(Key::Tab));
    let watched = world.resource::<render::ViewState>().follow_player;
    render::check_drive_after(&mut world, std::time::Duration::from_millis(10));
    assert_ne!(world.resource::<render::ViewState>().follow_player, watched);
    frame(&mut world);
    assert!(!world.resource::<ButtonInput<Key>>().pressed(Key::Tab));

    // A tap that slides off its button does nothing.
    let hud = center(&world, "HUD");
    touch(&mut world, TouchPhase::Started, hud);
    touch(&mut world, TouchPhase::Ended, Vec2::ZERO);
    frame(&mut world);
    assert!(!shortcut(&world, "hud", false));
    touch(&mut world, TouchPhase::Started, hud);
    touch(&mut world, TouchPhase::Ended, hud);
    frame(&mut world);
    assert!(shortcut(&world, "hud", false));

    // Zoom holds while the finger stays, beside a thumb on an arrow. Sliding
    // the zoom finger onto another arrow releases zoom without steering.
    world.init_resource::<touch::Controls>();
    let drive = world.register_system(touch::update);
    let size = world
        .query::<&Window>()
        .single(&world)
        .map(|window| Vec2::new(window.width(), window.height()))
        .unwrap();
    let arrows = touch::layout(Rect::from_corners(Vec2::ZERO, size)).arrows;
    let steering = |world: &World| {
        world
            .resource::<touch::Controls>()
            .merge(
                [[0; 4]; crate::bridge::MAX_PLAYERS],
                [[0; 4]; crate::bridge::MAX_PLAYERS],
            )
            .0[0]
    };
    let zoom = center(&world, "Zoom in");
    touch(&mut world, TouchPhase::Started, arrows[0].center());
    touch(&mut world, TouchPhase::Started, zoom);
    frame(&mut world);
    world.run_system(drive).unwrap();
    assert!(shortcut(&world, "zoom_in", true));
    assert_eq!(steering(&world), [1, 0, 0, 0]);
    frame(&mut world);
    assert!(shortcut(&world, "zoom_in", true), "held without new events");
    assert!(
        !world.resource::<crate::controller_ui::Navigation>().used(),
        "touch never shows pad focus"
    );
    touch(&mut world, TouchPhase::Moved, arrows[2].center());
    frame(&mut world);
    world.run_system(drive).unwrap();
    assert!(!shortcut(&world, "zoom_in", true));
    assert_eq!(steering(&world), [1, 0, 0, 0], "a tray finger never steers");
    touch(&mut world, TouchPhase::Ended, arrows[2].center());
    frame(&mut world);
    world.run_system(drive).unwrap();
    assert_eq!(steering(&world), [1, 0, 0, 0]);

    // Pause hides the tray and releases its shortcuts.
    touch(&mut world, TouchPhase::Started, zoom);
    frame(&mut world);
    world.resource_mut::<Flow>().phase = Phase::Paused;
    world.run_system(paint).unwrap();
    frame(&mut world);
    assert!(
        world
            .resource::<view_controls::ViewControls>()
            .buttons()
            .is_empty()
    );
    assert!(!shortcut(&world, "zoom_in", true));
    render::stop(&mut world).unwrap();
}

#[test]
fn touch_recovery_targets_the_human_after_ai_and_survives_a_frame_without_a_tick() {
    use bevy::input::touch::{TouchInput, TouchPhase};
    fn first_difference(
        left: &serde_json::Value,
        right: &serde_json::Value,
        path: String,
    ) -> String {
        if let (Some(left), Some(right)) = (left.as_object(), right.as_object()) {
            for (key, value) in left {
                if right.get(key) != Some(value) {
                    return first_difference(
                        value,
                        right.get(key).unwrap_or(&serde_json::Value::Null),
                        format!("{path}/{key}"),
                    );
                }
            }
        } else if let (Some(left), Some(right)) = (left.as_array(), right.as_array()) {
            for (i, value) in left.iter().enumerate() {
                if right.get(i) != Some(value) {
                    return first_difference(
                        value,
                        right.get(i).unwrap_or(&serde_json::Value::Null),
                        format!("{path}/{i}"),
                    );
                }
            }
        }
        path
    }
    let assets = Fixture::new();
    let mut args = prepare(assets.0.clone()).unwrap();
    args.preferences.game.recovery = true;
    settings::save_fields(
        args.settings_file.as_ref().unwrap(),
        &[("/game/recovery", json!(true))],
    )
    .unwrap();
    let roster_path = args.roster.as_ref().unwrap();
    let mut roster: Vec<serde_json::Value> =
        serde_json::from_slice(&fs::read(roster_path).unwrap()).unwrap();
    roster.swap(0, 1);
    fs::write(roster_path, serde_json::to_vec(&roster).unwrap()).unwrap();
    let create = |args: &Args| {
        let mut result = None;
        crate::run_session_with(args.clone(), |mut sim, _| {
            sim.wait_for_race_confirmation = true;
            sim.advance(20, [[0; 4]; crate::bridge::MAX_PLAYERS])?;
            result = Some(sim);
            Ok(())
        })
        .unwrap();
        result.unwrap()
    };
    let mut reference = create(&args);
    // Both sessions must own the same captured round assignment, including its
    // independent seed, for a complete checkpoint comparison.
    let template = reference.bridge.checkpoint().unwrap();
    args.ai_skill_assignment = Some(template.metadata.ai_skill_assignment.clone());
    let sim = create(&args);
    assert!(sim.bridge.ai[0] && !sim.bridge.ai[1]);
    assert!(sim.bridge.recovery_enabled);
    let shell = reverserally_core::test_fixture::Fixture::new();
    let mut world = crate::session_tests::menu_session::control_input_world(
        &shell, true, false, false, false, 0.,
    );
    render::stop(&mut world).unwrap();
    render::start(&mut world, sim, &args).unwrap();
    world.resource_mut::<Flow>().phase = Phase::Racing;
    world.init_resource::<touch::Controls>();
    world.init_resource::<Messages<TouchInput>>();
    let touch_system = world.register_system(touch::update);
    let (window, area) = world
        .query::<(Entity, &Window)>()
        .single(&world)
        .map(|(entity, window)| (entity, touch::usable_rect(window)))
        .unwrap();
    let bounds = touch::layout(area);
    for (id, phase, position) in [
        (2, TouchPhase::Started, bounds.arrows[0].center()),
        (1, TouchPhase::Started, bounds.recovery.center()),
        (1, TouchPhase::Ended, bounds.recovery.center()),
    ] {
        world.write_message(TouchInput {
            window,
            id,
            phase,
            position,
            force: None,
        });
    }
    world.run_system(touch_system).unwrap();
    render::check_drive_after(&mut world, std::time::Duration::ZERO);
    assert_eq!(world.non_send::<Simulation>().bridge.tick, 20);
    world.run_system(touch_system).unwrap();
    render::check_drive_after(&mut world, std::time::Duration::from_millis(10));
    let mut input = [[0; 4]; crate::bridge::MAX_PLAYERS];
    input[0][0] = 1;
    reference.queue_recovery(1 << 1).unwrap();
    reference.advance_realtime(1, input).unwrap();
    assert_eq!(
        world.non_send::<Simulation>().bridge.events[0].diagnostic()["recover"],
        json!([reference.bridge.ids[1]])
    );
    let actual = world
        .non_send_mut::<Simulation>()
        .bridge
        .checkpoint()
        .unwrap();
    let expected = reference.bridge.checkpoint().unwrap();
    assert!(
        actual == expected,
        "Checkpoint differs at {}",
        first_difference(
            &serde_json::to_value(&actual).unwrap(),
            &serde_json::to_value(&expected).unwrap(),
            String::new()
        )
    );
    world.run_system(touch_system).unwrap();
    render::check_drive_after(&mut world, std::time::Duration::from_millis(10));
    reference.advance_realtime(1, input).unwrap();
    let actual = world
        .non_send_mut::<Simulation>()
        .bridge
        .checkpoint()
        .unwrap();
    let expected = reference.bridge.checkpoint().unwrap();
    assert!(
        actual == expected,
        "Checkpoint differs at {}",
        first_difference(
            &serde_json::to_value(&actual).unwrap(),
            &serde_json::to_value(&expected).unwrap(),
            String::new()
        )
    );
    render::stop(&mut world).unwrap();
}

#[test]
fn starting_grid_starts_once_and_live_icon_and_back_both_pause() {
    use bevy::input::keyboard::Key;
    let shell = reverserally_core::test_fixture::Fixture::new();
    let mut world = crate::session_tests::menu_session::control_input_world(
        &shell, true, false, false, false, 0.,
    );
    world.non_send_mut::<Simulation>().log.settings.android_app = true;
    world.resource_mut::<Flow>().android_app = true;
    world.resource_mut::<Flow>().phase = Phase::Briefing;
    world.init_resource::<touch::Controls>();
    let system = world.register_system(touch::menu_controls);
    world.run_system(system).unwrap();
    let button = world
        .query_filtered::<Entity, With<touch::MenuButton>>()
        .single(&world)
        .unwrap();
    *world.get_mut::<Interaction>(button).unwrap() = Interaction::Pressed;
    world.run_system(system).unwrap();
    assert_eq!(
        *world.get::<Visibility>(button).unwrap(),
        Visibility::Hidden
    );
    assert_eq!(world.resource::<Flow>().action, None);
    *world.get_mut::<Interaction>(button).unwrap() = Interaction::None;
    world.init_resource::<UiScale>();
    let paint = world.register_system(crate::race_ui::paint);
    world.run_system(paint).unwrap();
    // The touch briefing carries the desktop briefing's session and record.
    let texts: Vec<String> = world
        .query::<&Text>()
        .iter(&world)
        .map(|text| text.0.clone())
        .collect();
    assert!(texts.iter().any(|t| t == "Race distance"), "{texts:?}");
    assert!(texts.iter().any(|t| t == "Track record"), "{texts:?}");
    assert!(
        texts
            .iter()
            .any(|t| t == "No record yet" || t == "Records unavailable" || t.contains(" / ")),
        "{texts:?}"
    );
    let start = world
        .query::<(Entity, &Action)>()
        .iter(&world)
        .find(|(_, action)| **action == Action::Start)
        .unwrap()
        .0;
    *world.get_mut::<Interaction>(start).unwrap() = Interaction::Pressed;
    let input = world.register_system(crate::race_ui::buttons);
    world.run_system(input).unwrap();
    assert_eq!(world.resource::<Flow>().action, Some(Action::Start));
    render::check_drive_after(&mut world, std::time::Duration::from_millis(10));
    assert_eq!(world.resource::<Flow>().phase, Phase::Countdown);
    // Revealing the live pause icon after Start must not produce another action.
    for _ in 0..5 {
        world.run_system(system).unwrap();
    }
    assert_eq!(world.resource::<Flow>().phase, Phase::Countdown);
    world.resource_mut::<Flow>().phase = Phase::Racing;
    world.run_system(system).unwrap();
    assert_eq!(
        *world.get::<Visibility>(button).unwrap(),
        Visibility::Inherited
    );
    world.resource_mut::<Flow>().phase = Phase::Countdown;
    let frozen = world
        .non_send_mut::<Simulation>()
        .bridge
        .checkpoint()
        .unwrap();
    *world.get_mut::<Interaction>(button).unwrap() = Interaction::None;
    world.run_system(system).unwrap();
    *world.get_mut::<Interaction>(button).unwrap() = Interaction::Pressed;
    world.run_system(system).unwrap();
    assert_eq!(world.resource::<Flow>().phase, Phase::Paused);
    assert_eq!(world.get::<Node>(button).unwrap().width, px(56.));
    assert_eq!(world.get::<BackgroundColor>(button).unwrap().0, Color::NONE);
    for _ in 0..3 {
        update_race_flow(&mut world);
        render::check_drive_after(&mut world, std::time::Duration::from_secs(5));
    }
    assert_eq!(world.resource::<Flow>().phase, Phase::Paused);
    assert_eq!(
        world
            .non_send_mut::<Simulation>()
            .bridge
            .checkpoint()
            .unwrap(),
        frozen
    );
    world.resource_mut::<Flow>().action = Some(Action::Resume);
    render::check_drive_after(&mut world, std::time::Duration::from_millis(10));
    assert_eq!(world.resource::<Flow>().phase, Phase::Countdown);
    // Android Back injects Escape; it remains an alternative to the icon.
    world.resource_mut::<ButtonInput<Key>>().press(Key::Escape);
    render::check_drive_after(&mut world, std::time::Duration::ZERO);
    assert_eq!(world.resource::<Flow>().phase, Phase::Paused);
    world.resource_mut::<Flow>().reset();
    assert!(world.resource::<Flow>().android_app);
    render::stop(&mut world).unwrap();
}

#[test]
fn native_race_matches_fixed_tick_reference_and_restarts_full_world() {
    let fixture = Fixture::new();
    let mut sim = fixture.simulation();
    let mut reference = fixture.simulation();
    let mut flow = Flow::new(true);
    control_race_flow(&mut sim, &mut flow, true).unwrap();
    reference.wait_for_race_confirmation = true;
    let initial_world =
        reverserally_engine::physics::persistence::capture(sim.bridge.world().unwrap());
    let initial_race = crate::race::recording::capture(&sim.race).unwrap();
    let neutral = [[0; 4]; crate::bridge::MAX_PLAYERS];
    let schema = reverserally_engine::recording::Schema::new(sim.bridge.world().unwrap());
    while !sim.race.as_ref().unwrap().complete() {
        assert!(sim.bridge.tick < 18000, "Demo race did not complete");
        sim.advance(25, neutral).unwrap();
        for _ in 0..25 {
            reference.advance(1, neutral).unwrap();
        }
        assert_eq!(
            schema
                .capture(
                    sim.bridge.world().unwrap(),
                    &crate::race::recording::snapshot(&sim.race)
                )
                .unwrap(),
            schema
                .capture(
                    reference.bridge.world().unwrap(),
                    &crate::race::recording::snapshot(&reference.race)
                )
                .unwrap()
        );
        assert_eq!(
            crate::race::recording::history(&sim.race).unwrap(),
            crate::race::recording::history(&reference.race).unwrap()
        );
    }
    assert!(sim.bridge.tick > 0);
    assert!(control_race_flow(&mut sim, &mut flow, true).unwrap());
    assert_eq!(sim.bridge.tick, 0);
    assert_eq!(
        reverserally_engine::physics::persistence::capture(sim.bridge.world().unwrap()),
        initial_world
    );
    assert_eq!(
        crate::race::recording::capture(&sim.race).unwrap(),
        initial_race
    );
    assert!(matches!(flow.action, Some(Action::Start)));
    assert!(sim.playback.is_none());
    assert_eq!(
        sim.log.settings.recording,
        crate::simulation::Recording::Off
    );
    assert!(!fixture.0.join("replays").exists());
}
