//! Cross-crate unit tests that combine `render::start` / `control_input_world` with `audio`, `hud`, `controller_ui`, `simple_shadows` or `simulation`.

mod audio_cross {
    use crate::audio::{Mix, *};
    use crate::render::ViewState;
    use std::io::Cursor;
    use std::time::Instant;

    use crate::race_ui::{Flow, Phase};
    use crate::session_tests::menu_session::{Fixture, control_input_world};
    use crate::simulation::Simulation;
    use bevy::{camera::ScalingMode, prelude::*};
    use std::fs;
    use std::time::Duration;

    fn sine_wav(channels: u16) -> AudioSource {
        let sample_rate: u32 = 22050;
        let frames: u32 = 45225;
        let bits_per_sample: u16 = 16;
        let block_align = channels * (bits_per_sample / 8);
        let data_bytes = frames * u32::from(block_align);
        let mut out = Vec::with_capacity(44 + data_bytes as usize);
        out.extend_from_slice(b"RIFF");
        out.extend_from_slice(&(36 + data_bytes).to_le_bytes());
        out.extend_from_slice(b"WAVEfmt ");
        out.extend_from_slice(&16u32.to_le_bytes());
        out.extend_from_slice(&1u16.to_le_bytes());
        out.extend_from_slice(&channels.to_le_bytes());
        out.extend_from_slice(&sample_rate.to_le_bytes());
        out.extend_from_slice(&(sample_rate * u32::from(block_align)).to_le_bytes());
        out.extend_from_slice(&block_align.to_le_bytes());
        out.extend_from_slice(&bits_per_sample.to_le_bytes());
        out.extend_from_slice(b"data");
        out.extend_from_slice(&data_bytes.to_le_bytes());
        for i in 0..frames {
            let sample = ((i as f32 * 0.25).sin() * 12000.0) as i16;
            for _ in 0..channels {
                out.extend_from_slice(&sample.to_le_bytes());
            }
        }
        AudioSource { bytes: out.into() }
    }

    #[test]
    fn category_mix_scales_each_voice_and_master_mutes_every_category() {
        let mut sound = reverserally_game::settings::Sound {
            engine_volume: 20,
            skid_volume: 40,
            effects_volume: 60,
            rain_volume: 80,
            ..default()
        };
        let voices = [
            Voice::Engine(0),
            Voice::Skid,
            Voice::Effect {
                expires: Instant::now(),
                gain: 0.7,
            },
            Voice::Rain,
            Voice::HeavyRain,
            Voice::Thunder,
        ];
        let mix = Mix::new(50, &sound);
        for (voice, expected) in voices.into_iter().zip([0.1, 0.2, 0.3, 0.4, 0.4, 0.4]) {
            assert_eq!(mix.gain(voice), expected);
            assert_eq!(Mix::new(0, &sound).gain(voice), 0.);
        }
        sound.engine_volume = 0;
        sound.skid_volume = 0;
        sound.effects_volume = 0;
        sound.rain_volume = 0;
        for voice in voices {
            assert_eq!(Mix::new(100, &sound).gain(voice), 0.);
            assert_eq!(Mix::new(100, &default()).gain(voice), 1.);
        }
        // The trackside has its own two volumes, at its own gain.
        sound.ambience_volume = 60;
        sound.passby_volume = 30;
        let gasp = Voice::Crowd {
            expires: Instant::now(),
            gain: 0.7,
        };
        let mix = Mix::new(50, &sound);
        for (voice, gain) in [
            (Voice::Bed(Bed::Murmur), CROWD_GAIN),
            (Voice::Bed(Bed::Cheer), CROWD_GAIN),
            (Voice::Bed(Bed::Water), NATURE_GAIN),
            (Voice::Bed(Bed::Birds), NATURE_GAIN),
            (gasp, CROWD_GAIN),
        ] {
            assert_eq!(mix.gain(voice), gain * 0.3);
            assert_eq!(Mix::new(0, &sound).gain(voice), 0.);
        }
        assert_eq!(mix.gain(Voice::Rush), RUSH_GAIN * 0.15);
        sound.passby_volume = 0;
        assert_eq!(Mix::new(100, &sound).gain(Voice::Rush), 0.);
        assert_eq!(Mix::new(100, &sound).gain(gasp), CROWD_GAIN * 0.6);
    }

    /// A racing human in slot 0 and an AI in slot 1, with every sample.
    fn human_and_ai_world(
        sound: &reverserally_game::settings::Sound,
    ) -> (
        crate::session_tests::menu_session::Fixture,
        World,
        crate::Args,
    ) {
        use clap::Parser;
        let fixture = crate::session_tests::menu_session::Fixture::new();
        std::fs::write(
            fixture.0.join("roster.json"),
            serde_json::to_vec(&serde_json::json!([
                {"car":"test.car", "car_index":0, "controller":"human"},
                {"car":"test.car", "car_index":0, "controller":"ai", "skill":100}
            ]))
            .unwrap(),
        )
        .unwrap();
        for name in NAMES {
            std::fs::write(fixture.0.join(format!("{name}.wav")), &sine_wav(1).bytes).unwrap();
        }
        let mut world = crate::session_tests::menu_session::control_input_world(
            &fixture, true, false, false, false, 2.,
        );
        let mut args = crate::Args::try_parse_from(["game", "--sound-volume", "100"]).unwrap();
        args.sounds_dir = fixture.0.clone();
        args.preferences.sound = sound.clone();
        initialize(&mut world, &args);
        world.resource_mut::<Flow>().phase = Phase::Racing;
        world.resource_mut::<ViewState>().paused = false;
        (fixture, world, args)
    }

    #[test]
    fn optional_samples_are_validated_and_replay_plays_the_local_pack() {
        use clap::Parser;
        use reverserally_game::recording::{COMPATIBILITY, Reader, Writer};
        use serde_json::json;
        for has_optional in [false, true] {
            let fixture = crate::session_tests::menu_session::Fixture::new();
            let wav = sine_wav(1);
            for name in reverserally_game::assets::sounds::REQUIRED_NAMES {
                std::fs::write(fixture.0.join(format!("{name}.wav")), &wav.bytes).unwrap();
            }
            assert!(validate_pack(&fixture.0).is_ok());
            assert!(reverserally_game::assets::sounds::complete(&fixture.0));
            // A malformed optional file rejects pack selection without rewriting it.
            std::fs::write(fixture.0.join("p24.wav"), b"invalid wav").unwrap();
            let error = validate_pack(&fixture.0).unwrap_err();
            assert!(format!("{error:#}").contains("p24.wav"));
            assert_eq!(
                std::fs::read(fixture.0.join("p24.wav")).unwrap(),
                b"invalid wav"
            );
            std::fs::remove_file(fixture.0.join("p24.wav")).unwrap();
            let optional = sine_wav(2);
            for name in ["fuel.wav", "p24.wav"] {
                if has_optional {
                    std::fs::write(fixture.0.join(name), &optional.bytes).unwrap();
                }
            }
            assert!(validate_pack(&fixture.0).is_ok());
            // The replay carries no samples; the viewer's pack decides what plays.
            let replay = fixture.0.join("sounds.rrr");
            Writer::new(
                &replay,
                json!({"compatibility":COMPATIBILITY,"observation_schema":5,
                    "schema":{"fields":[["/test","raw"]],"constants":[]},"metadata":{}}),
                vec![0],
            )
            .unwrap()
            .finish("completed")
            .unwrap();
            let mut world = crate::session_tests::menu_session::control_input_world(
                &fixture, true, false, false, false, 2.,
            );
            world.non_send_mut::<Simulation>().playback = Some(crate::simulation::Playback {
                reader: Reader::open(&replay).unwrap(),
                paused: false,
                speed: 1.,
            });
            let mut args = crate::Args::try_parse_from(["game"]).unwrap();
            args.sounds_dir = fixture.0.clone();
            initialize(&mut world, &args);
            let samples = &world.resource::<Playback>().samples;
            let bytes = |index: usize| {
                samples[index].as_ref().map(|sample| {
                    match world.resource::<Assets<Sound>>().get(&sample.handle) {
                        Some(Sound::Plain(source)) => source.bytes.clone(),
                        _ => panic!("{} is not played as authored", NAMES[index]),
                    }
                })
            };
            assert_eq!(bytes(3), Some(wav.bytes.clone()));
            // Car sounds are decoded once for placement.
            for sample in &samples[..PLACED] {
                assert!(sample.as_ref().unwrap().pcm.is_some());
            }
            for index in [5, FIRST_POSITION + 23] {
                assert_eq!(bytes(index), has_optional.then(|| optional.bytes.clone()));
            }
        }
    }

    #[test]
    fn choosing_another_pack_mid_race_plays_it_without_replaying_cues() {
        use bevy::ecs::system::RunSystemOnce;
        let (fixture, mut world, mut args) = human_and_ai_world(&default());
        world.run_system_once(update).unwrap();
        let engine = |world: &mut World| {
            world
                .query::<(&Voice, &AudioPlayer<Sound>, &PlaybackSettings)>()
                .iter(world)
                .find(|(voice, ..)| matches!(voice, Voice::Engine(0)))
                .map(|(_, player, settings)| (player.0.id(), settings.paused))
                .unwrap()
        };
        let (before, paused) = engine(&mut world);
        assert!(!paused);
        world.resource_mut::<Playback>().called_positions[0] = Some(1);
        let laps = world.resource::<Playback>().laps.clone();

        // The same pack, saved again, keeps every voice as it is.
        reload_pack(&mut world, &args);
        assert_eq!(engine(&mut world).0, before);

        let other = fixture.0.join("other-pack");
        std::fs::create_dir(&other).unwrap();
        for name in REQUIRED_NAMES {
            std::fs::write(other.join(format!("{name}.wav")), &sine_wav(2).bytes).unwrap();
        }
        args.sounds_dir = other.clone();
        reload_pack(&mut world, &args);
        world.run_system_once(update).unwrap();
        let (after, paused) = engine(&mut world);
        assert_ne!(after, before);
        assert!(!paused);
        let playback = world.resource::<Playback>();
        assert_eq!(playback.directories, std::slice::from_ref(&other));
        assert_eq!(playback.called_positions[0], Some(1));
        assert_eq!(playback.laps, laps);
        // The new pack has no rain, pit or trackside samples to fall back on.
        assert!(
            playback.samples[REQUIRED_NAMES.len()..]
                .iter()
                .all(Option::is_none)
        );
        assert_eq!(
            world.non_send::<Simulation>().log.manifest["audio"]["sounds_dir"],
            serde_json::json!(other)
        );
    }

    #[test]
    fn volume_changes_update_existing_rain_engines_and_effects_without_restarting() {
        use bevy::ecs::system::RunSystemOnce;
        // The unplaced mix keeps one fixed level per car, whatever its distance.
        let unplaced = reverserally_game::settings::Sound {
            spatial: false,
            ..default()
        };
        let (_fixture, mut world, mut args) = human_and_ai_world(&unplaced);
        world.non_send_mut::<Simulation>().current.weather.rain = 1.;
        world.run_system_once(update).unwrap();
        let mut sample = world.resource::<Playback>().samples[2].clone();
        sample.as_mut().unwrap().seconds = 60.;
        cue(
            &mut world.commands(),
            &sample,
            1.,
            0.6,
            &Mix::new(100, &default()),
            &mut 0,
        );
        world.flush();
        let entities: Vec<_> = world
            .query_filtered::<Entity, With<Voice>>()
            .iter(&world)
            .collect();
        let volumes = |world: &mut World| {
            world.run_system_once(update).unwrap();
            let mut result = [0.; 5];
            for (voice, settings) in world.query::<(&Voice, &PlaybackSettings)>().iter(world) {
                match voice {
                    Voice::Engine(0) => result[0] = settings.volume.to_linear(),
                    Voice::Rain | Voice::HeavyRain => result[1] += settings.volume.to_linear(),
                    Voice::Effect { .. } => result[2] = settings.volume.to_linear(),
                    Voice::Engine(1) => result[3] = settings.volume.to_linear(),
                    Voice::Thunder => result[4] = settings.volume.to_linear(),
                    _ => {}
                }
            }
            result
        };
        let full = volumes(&mut world);
        assert_eq!(&full[..4], &[1., 3.04, 0.6, 0.4467]);
        assert!((full[4] - 0.85).abs() < 1e-6);
        let mut sound = reverserally_game::settings::Sound {
            engine_volume: 50,
            ai_volume: 25,
            effects_volume: 25,
            rain_volume: 0,
            ..unplaced.clone()
        };
        set_volumes(&mut world, 80, &sound);
        let actual = volumes(&mut world);
        for (actual, expected) in actual.into_iter().zip([0.4, 0., 0.12, 0.04467, 0.]) {
            assert!((actual - expected).abs() < 1e-6);
        }
        sound.ai_volume = 0;
        set_volumes(&mut world, 80, &sound);
        let actual = volumes(&mut world);
        for (actual, expected) in actual.into_iter().zip([0.4, 0., 0.12, 0., 0.]) {
            assert!((actual - expected).abs() < 1e-6);
        }
        set_volumes(&mut world, 0, &sound);
        assert_eq!(volumes(&mut world), [0.; 5]);
        set_volumes(&mut world, 100, &unplaced);
        assert_eq!(volumes(&mut world), full);
        world.non_send_mut::<Simulation>().current.weather.rain = 0.55;
        let moderate = volumes(&mut world);
        assert!(moderate[1] > 0.);
        assert_eq!(moderate[4], 0.);
        world.non_send_mut::<Simulation>().current.weather.rain = 1.;
        args.preferences.sound.ai_volume = 0;
        crate::render::apply_options(
            &mut world,
            &args,
            &std::collections::HashSet::from(["/sound/ai_volume"]),
        );
        let mut human_only = full;
        human_only[3] = 0.;
        assert_eq!(volumes(&mut world), human_only);
        assert_eq!(
            world.non_send::<Simulation>().log.manifest["audio"]["ai_volume"],
            0
        );
        args.preferences.sound.ai_volume = 100;
        crate::render::apply_options(
            &mut world,
            &args,
            &std::collections::HashSet::from(["/sound/ai_volume"]),
        );
        assert_eq!(volumes(&mut world), full);
        assert_eq!(
            world
                .query_filtered::<Entity, With<Voice>>()
                .iter(&world)
                .collect::<Vec<_>>(),
            entities
        );
    }

    #[test]
    fn a_pack_without_weather_storms_silently_and_plays_the_loops_it_has() {
        use bevy::ecs::system::RunSystemOnce;
        let (fixture, mut world, args) = human_and_ai_world(&default());
        world.non_send_mut::<Simulation>().current.weather.rain = 1.;
        let rain = |world: &mut World| {
            world.run_system_once(update).unwrap();
            let mut voices: Vec<_> = world
                .query::<(&Voice, &PlaybackSettings)>()
                .iter(world)
                .filter_map(|(voice, settings)| match voice {
                    Voice::Rain => Some(("soft", settings.paused)),
                    Voice::HeavyRain => Some(("heavy", settings.paused)),
                    Voice::Thunder => Some(("thunder", settings.paused)),
                    _ => None,
                })
                .collect();
            voices.sort();
            voices
        };
        assert_eq!(
            rain(&mut world),
            [("heavy", false), ("soft", false), ("thunder", false)]
        );
        std::fs::remove_file(fixture.0.join("rain-soft.wav")).unwrap();
        initialize(&mut world, &args);
        assert_eq!(rain(&mut world), [("heavy", false), ("thunder", false)]);
        std::fs::remove_file(fixture.0.join("rain-heavy.wav")).unwrap();
        initialize(&mut world, &args);
        assert_eq!(rain(&mut world), [("thunder", false)]);
        std::fs::remove_file(fixture.0.join("thunder.wav")).unwrap();
        initialize(&mut world, &args);
        assert!(rain(&mut world).is_empty());
        // The cars carry on.
        let playback = world.resource::<Playback>();
        assert!(playback.samples[RAIN].is_none() && playback.samples[THUNDER].is_none());
        assert!(
            playback
                .samples
                .iter()
                .take(REQUIRED_NAMES.len())
                .all(Option::is_some)
        );
        assert!(
            world
                .query::<&Voice>()
                .iter(&world)
                .any(|voice| matches!(voice, Voice::Engine(0)))
        );
        let available = &world.non_send::<Simulation>().log.manifest["audio"]["available"];
        assert!(!available.as_array().unwrap().contains(&"thunder".into()));
    }
}

mod controller_cross {
    use crate::controller_ui::*;
    use bevy::input::{InputPlugin, gamepad::*};
    fn app() -> (App, Entity) {
        let mut app = App::new();
        app.add_plugins((
            MinimalPlugins,
            InputPlugin,
            reverserally_visual::gamepad::ControllerPlugin,
        ));
        app.init_resource::<crate::options::Editor>();
        configure(&mut app);
        app.world_mut().spawn(Window::default());
        let pad = app.world_mut().spawn_empty().id();
        app.world_mut().write_message(GamepadConnectionEvent::new(
            pad,
            GamepadConnection::Connected {
                name: "Test pad".into(),
                vendor_id: None,
                product_id: None,
            },
        ));
        app.update();
        (app, pad)
    }
    fn button(app: &mut App, pad: Entity, button: GamepadButton, value: f32) {
        app.world_mut()
            .write_message(RawGamepadEvent::Button(RawGamepadButtonChangedEvent::new(
                pad, button, value,
            )));
    }
    use crate::race_ui::{Flow, Phase};
    use crate::session_tests::menu_session::{Fixture, control_input_world};
    use crate::simulation::Simulation;
    use bevy::input::keyboard::Key;
    use bevy::prelude::*;
    use reverserally_game::settings::HudStyle;
    use reverserally_visual::gamepad::Gamepads;
    use std::time::Duration;

    #[test]
    fn controller_start_confirms_briefing_and_race_completion_and_pauses_during_driving() {
        use crate::{
            race_ui::{Action, Flow, Phase},
            session_tests::menu_session as session_tests,
            simulation::Simulation,
        };
        use bevy::ecs::system::RunSystemOnce;
        use std::time::Duration;

        let fixture = session_tests::Fixture::new();
        let mut world = session_tests::control_input_world(&fixture, true, false, false, false, 0.);
        world.init_resource::<crate::options::Editor>();
        world.init_resource::<crate::input::PromptDevice>();
        world.init_resource::<Navigation>();
        let (mut app, pad) = app();
        let frame = |app: &mut App, world: &mut World, elapsed| {
            app.update();
            world.insert_resource(app.world_mut().remove_resource::<Gamepads>().unwrap());
            resolve(world);
            crate::render::check_drive_after(world, elapsed);
            app.insert_resource(world.remove_resource::<Gamepads>().unwrap());
        };
        let tap_start = |app: &mut App, world: &mut World| {
            button(app, pad, GamepadButton::Start, 1.);
            button(app, pad, GamepadButton::Start, 0.);
            frame(app, world, Duration::ZERO);
        };

        assert_eq!(world.resource::<Flow>().phase, Phase::Briefing);
        world
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::Escape);
        tap_start(&mut app, &mut world);
        assert_eq!(world.resource::<Flow>().phase, Phase::Paused);
        world.resource_mut::<ButtonInput<KeyCode>>().reset_all();
        world.resource_mut::<Flow>().action = Some(Action::Resume);
        frame(&mut app, &mut world, Duration::ZERO);
        assert_eq!(world.resource::<Flow>().phase, Phase::Briefing);
        let checkpoint = world
            .non_send_mut::<Simulation>()
            .bridge
            .checkpoint()
            .unwrap();
        tap_start(&mut app, &mut world);
        assert_eq!(world.resource::<Flow>().phase, Phase::Countdown);
        assert_eq!(
            world
                .non_send_mut::<Simulation>()
                .bridge
                .checkpoint()
                .unwrap(),
            checkpoint
        );

        frame(&mut app, &mut world, Duration::from_millis(2100));
        assert_eq!(world.resource::<Flow>().phase, Phase::Racing);
        tap_start(&mut app, &mut world);
        assert_eq!(world.resource::<Flow>().phase, Phase::Paused);
        world.resource_mut::<Flow>().action = Some(Action::Resume);
        frame(&mut app, &mut world, Duration::ZERO);
        frame(&mut app, &mut world, Duration::from_millis(2100));
        assert_eq!(world.resource::<Flow>().phase, Phase::Racing);

        let mut sim = world.non_send_mut::<Simulation>();
        sim.race.as_mut().unwrap().end_session().unwrap();
        assert!(sim.remaining() > 0);
        let checkpoint = sim.bridge.checkpoint().unwrap();
        let classification = serde_json::to_value(&sim.race).unwrap();
        world.run_system_once(crate::race_ui::paint).unwrap();
        assert!(
            world
                .query::<&crate::ui_theme::Notice>()
                .iter(&world)
                .any(|text| text.0 == "Race complete. Press Start to continue")
        );
        tap_start(&mut app, &mut world);
        assert_eq!(world.resource::<Flow>().phase, Phase::Results);
        let sim = world.non_send_mut::<Simulation>();
        assert!(sim.race_confirmed && sim.finished);
        assert_eq!(sim.bridge.checkpoint().unwrap(), checkpoint);
        assert_eq!(serde_json::to_value(&sim.race).unwrap(), classification);
    }

    #[test]
    fn replay_toolbar_and_drone_controller_modes_preserve_world_and_background_isolation() {
        use crate::{
            race_ui::{Flow, Phase},
            session_tests::menu_session as session_tests,
            simulation::Simulation,
        };
        let fixture = session_tests::Fixture::new();
        let mut world = session_tests::control_input_world(&fixture, true, false, false, false, 0.);
        world.insert_resource(crate::options::Editor::default());
        world.init_resource::<Navigation>();
        world.init_resource::<crate::input::PromptDevice>();
        world
            .non_send_mut::<Simulation>()
            .advance(5, [[0; 4]; crate::bridge::MAX_PLAYERS])
            .unwrap();
        world.resource_scope(|world, mut flow: Mut<Flow>| {
            flow.phase = Phase::Paused;
            session_tests::open_race_viewer(&mut flow, &mut world.non_send_mut::<Simulation>());
        });
        let checkpoint = world
            .non_send::<Simulation>()
            .suspended_race
            .as_ref()
            .unwrap()
            .bridge
            .world()
            .unwrap()
            .fields();
        for (keys, expected) in [
            (
                vec![KeyCode::ShiftLeft, KeyCode::Comma],
                Some(crate::replay_ui::Action::Start),
            ),
            (
                vec![KeyCode::ShiftRight, KeyCode::Period],
                Some(crate::replay_ui::Action::End),
            ),
            (vec![KeyCode::Home], None),
        ] {
            world.resource_mut::<ButtonInput<KeyCode>>().reset_all();
            world.resource_mut::<ButtonInput<Key>>().reset_all();
            for key in keys {
                world.resource_mut::<ButtonInput<KeyCode>>().press(key);
            }
            resolve(&mut world);
            assert_eq!(
                crate::replay_ui::keyboard(world.resource::<ButtonInput<Key>>())
                    .map(|a| std::mem::discriminant(&a)),
                expected.map(|a| std::mem::discriminant(&a))
            );
        }
        world.resource_mut::<ButtonInput<KeyCode>>().reset_all();
        world.resource_mut::<ButtonInput<Key>>().reset_all();
        world.spawn((
            Button,
            ComputedNode {
                size: Vec2::new(100., 30.),
                ..default()
            },
            UiGlobalTransform::from_translation(Vec2::splat(30.)),
            InheritedVisibility::VISIBLE,
        ));
        let (mut app, pad) = app();
        let send = |app: &mut App, world: &mut World, key: GamepadButton| {
            if let Some(pads) = world.remove_resource::<Gamepads>() {
                app.insert_resource(pads);
            }
            if key == GamepadButton::Start {
                button(app, pad, GamepadButton::LeftTrigger, 1.);
            }
            button(app, pad, key, 1.);
            button(app, pad, key, 0.);
            if key == GamepadButton::Start {
                button(app, pad, GamepadButton::LeftTrigger, 0.);
            }
            app.update();
            world.insert_resource(app.world_mut().remove_resource::<Gamepads>().unwrap());
            world.resource_mut::<ButtonInput<Key>>().reset_all();
            resolve(world);
        };
        send(&mut app, &mut world, GamepadButton::DPadRight);
        assert!(
            world
                .resource::<ButtonInput<Key>>()
                .just_pressed(Key::ArrowRight)
        );
        assert!(
            !world
                .resource::<crate::options::Editor>()
                .controller_navigation
        );
        send(&mut app, &mut world, GamepadButton::Start);
        assert!(
            world
                .resource::<crate::options::Editor>()
                .controller_navigation
        );
        assert!(!world.resource::<ButtonInput<Key>>().just_pressed(Key::Tab));
        world.resource_mut::<crate::options::Editor>().open = true;
        send(&mut app, &mut world, GamepadButton::Start);
        assert!(world.resource::<Navigation>().replay_focus);
        world.resource_mut::<crate::options::Editor>().open = false;
        send(&mut app, &mut world, GamepadButton::Start);
        assert!(
            !world
                .resource::<crate::options::Editor>()
                .controller_navigation
        );
        assert!(!world.resource::<ButtonInput<Key>>().just_pressed(Key::Tab));
        world
            .resource_mut::<crate::free_camera::FreeCamera>()
            .begin(Transform::default(), &Projection::default());
        send(&mut app, &mut world, GamepadButton::DPadRight);
        assert!(
            !world
                .resource::<ButtonInput<Key>>()
                .just_pressed(Key::ArrowRight)
        );
        let hotkeys = crate::input::shortcuts(Some(world.resource::<crate::options::Editor>()));
        assert!(
            hotkeys
                .physical(world.resource::<ButtonInput<KeyCode>>())
                .just_pressed(KeyCode::ArrowRight)
        );
        assert_eq!(
            world
                .non_send::<Simulation>()
                .suspended_race
                .as_ref()
                .unwrap()
                .bridge
                .world()
                .unwrap()
                .fields(),
            checkpoint
        );
        world.non_send_mut::<Simulation>().return_to_race().unwrap();
        assert_eq!(
            world
                .non_send::<Simulation>()
                .bridge
                .world()
                .unwrap()
                .fields(),
            checkpoint
        );
        crate::render::stop(&mut world).unwrap();
    }
}

mod modern_cross {
    use crate::hud::{
        Bar, WHITE, YELLOW,
        modern::{
            qa::{check_finish_feedback, final_lap_stages},
            *,
        },
    };
    use crate::session_tests::menu_session::{Fixture, rally_sim, render_test_world};
    use crate::{Args, simulation::Simulation};
    use bevy::ecs::system::RunSystemOnce;
    use bevy::prelude::*;
    use clap::Parser;
    use reverserally_game::settings::{Effects, HudStyle};

    #[test]
    fn finish_feedback_follows_individual_finishes_rewind_reset_and_dnf() {
        use bevy::ecs::system::RunSystemOnce;
        use clap::Parser;
        let f = crate::session_tests::menu_session::Fixture::new();
        let sim = crate::session_tests::menu_session::rally_sim(&f, "finish-feedback.rrr", &[0], 3);
        let mut world = crate::session_tests::menu_session::render_test_world();
        let args =
            crate::Args::parse_from(["game", "--no-menu", "--no-scenery", "--sound-volume", "0"]);
        crate::render::start(&mut world, sim, &args).unwrap();
        world.insert_resource(Preferences::from(&Effects {
            hud_style: HudStyle::Modern,
            ..default()
        }));
        for mode in 0..3 {
            let stages = final_lap_stages(mode);
            let mut reset = stages[2].clone();
            reset.reset();
            let mut dnf = stages[1].clone();
            dnf.racers[1].dnf = true;
            let mut qualifying = stages[2].clone();
            qualifying.enable_qualifying();
            let mut rally = stages[2].clone();
            rally.rally = true;
            let penalties = crate::hud::qa::penalty_stages();
            let mut penalised_qualifying = penalties[1].clone();
            penalised_qualifying.qualifying = true;
            for race in [
                &penalties[0],
                &penalties[1],
                &stages[0],
                &stages[1],
                &stages[2],
                &stages[1],
                &stages[0],
                &reset,
                &dnf,
                &qualifying,
                &rally,
                // After a different event key: standings are cached by events.
                &penalised_qualifying,
            ] {
                {
                    let mut sim = world.non_send_mut::<Simulation>();
                    sim.race = Some(race.clone());
                    sim.current.servicing[0] = true;
                    sim.current.consumables[2].pit_limiter = true;
                }
                let before = world
                    .non_send_mut::<Simulation>()
                    .bridge
                    .checkpoint()
                    .unwrap();
                world.run_system_once(crate::hud::update).unwrap();
                world.run_system_once(update).unwrap();
                check_finish_feedback(&mut world);
                let snapshot = world
                    .query::<&Bar>()
                    .single(&world)
                    .unwrap()
                    .previous
                    .as_ref()
                    .unwrap();
                for (i, racer) in race.racers.iter().enumerate() {
                    assert_eq!(snapshot.finished[i], racer.complete());
                    assert_eq!(snapshot.time_color(i) == YELLOW, racer.complete());
                }
                let sim = world.non_send_mut::<Simulation>();
                assert_eq!(sim.bridge.checkpoint().unwrap(), before);
                assert_eq!(
                    serde_json::to_value(&sim.race).unwrap(),
                    serde_json::to_value(Some(race)).unwrap()
                );
            }
        }
        world
            .non_send_mut::<Simulation>()
            .finish("interrupted", None)
            .unwrap();
    }
}

mod driving_laps_cross {
    use crate::session_tests::menu_session::{Fixture, control_input_world};
    use crate::simulation::Simulation;
    use bevy::ecs::system::RunSystemOnce;
    use bevy::prelude::*;
    use reverserally_game::settings::{Effects, HudStyle};

    #[test]
    fn unrestricted_laps_update_both_huds_without_a_database_and_follow_the_selected_tick() {
        for hotlap in [false, true] {
            let fixture = crate::session_tests::menu_session::Fixture::new();
            let mut world = crate::session_tests::menu_session::control_input_world(
                &fixture, false, false, hotlap, false, 2.,
            );
            let native = world
                .non_send_mut::<Simulation>()
                .bridge
                .checkpoint()
                .unwrap();
            for (number, end) in [100, 400, 600].into_iter().enumerate() {
                let mut sim = world.non_send_mut::<Simulation>();
                assert!(sim.lap_collector.is_none());
                for (tick, a, b) in [(end - 1, 140., 160.), (end, 120., 90.)] {
                    let mut before = sim.current;
                    let mut after = before;
                    before.cars[0].values[0] = 127.5;
                    before.cars[0].values[2] = a;
                    after.cars[0].values[0] = 127.5;
                    after.cars[0].values[2] = b;
                    after.source_tick = tick;
                    sim.observe_driving_laps(&before, &after);
                    sim.current.source_tick = tick;
                }
                assert_eq!(sim.lap_observers()[0].lap_ticks.len(), number + 1);
            }
            for (tick, time, count) in [
                (600, "2.00", "3"),
                (400, "3.00", "2"),
                (0, "--.--", "0"),
                (600, "2.00", "3"),
            ] {
                world.non_send_mut::<Simulation>().current.source_tick = tick;
                for style in [HudStyle::Classic, HudStyle::Modern] {
                    world.insert_resource(crate::hud::modern::Preferences::from(&Effects {
                        hud_style: style,
                        ..default()
                    }));
                    world.run_system_once(crate::hud::update).unwrap();
                    world.run_system_once(crate::hud::modern::update).unwrap();
                    let texts = world
                        .query::<&Text>()
                        .iter(&world)
                        .map(|t| t.0.clone())
                        .collect::<Vec<_>>();
                    let expected = if style == HudStyle::Modern { 2 } else { 1 };
                    assert!(
                        texts.iter().filter(|t| t.as_str() == time).count() >= expected,
                        "{style:?} {texts:?}"
                    );
                    if hotlap {
                        let split = match tick {
                            600 => "-1.00",
                            400 => "3.00",
                            _ => "--.--",
                        };
                        assert!(texts.iter().any(|t| t == split), "{texts:?}");
                    } else {
                        assert!(texts.iter().any(|t| t == count), "{texts:?}");
                    }
                }
            }
            assert_eq!(
                world
                    .non_send_mut::<Simulation>()
                    .bridge
                    .checkpoint()
                    .unwrap(),
                native
            );
            world.non_send_mut::<Simulation>().reset().unwrap();
            assert!(
                world
                    .non_send::<Simulation>()
                    .lap_observers()
                    .iter()
                    .all(|r| r.lap_ticks.is_empty())
            );
        }
    }
}

mod lobby_cross {
    use crate::Args;
    use crate::menu::{lobby::*, *};
    use crate::options::EditorUi as _;
    use clap::Parser;
    use reverserally_core::multiplayer::LobbyTransfer;
    use std::sync::{Arc, Mutex};

    #[test]
    fn host_and_guest_keep_local_caps_through_launch_rejoin_and_retained_lobby() {
        for (host, cap) in [(true, 144), (false, 120)] {
            let mut local = Args::parse_from(["game"]);
            local.render_fps = cap;
            local.preferences.graphics.render_fps = cap;
            local.vsync = false;
            let transfer = Arc::new(Mutex::new(LobbyTransfer {
                generation: 1,
                ..Default::default()
            }));
            let mut screen = Screen::new(
                local.clone(),
                host,
                transfer.clone(),
                Default::default(),
                None,
            )
            .unwrap();
            screen.args.laps = Some(7);
            let mut menu = Menu {
                preferences: Some(local.clone()),
                lobby: Some(screen),
                ..Default::default()
            };
            for generation in 1..=3 {
                transfer.lock().unwrap().generation = generation;
                let screen = menu.lobby.as_mut().unwrap();
                // Initial Start and an active-race rejoin use the same launch
                // handoff; returning to the lobby keeps its parked setup.
                for _ in 0..2 {
                    let loading = screen.launch_args(menu.preferences.as_ref());
                    assert_eq!(loading.render_fps, cap);
                    assert!(!loading.vsync);
                    assert_eq!(loading.laps, Some(7));
                    assert!(Arc::ptr_eq(
                        loading.lobby_transfer.as_ref().unwrap(),
                        &transfer
                    ));
                }
                screen.racing = true;
                transfer.lock().unwrap().returned = true;
                returned(&mut menu);
                assert!(!menu.lobby.as_ref().unwrap().racing);
            }
            // Reproduce stale retained arguments after a saved local cap edit.
            menu.preferences.as_mut().unwrap().render_fps = 90;
            let changed = menu
                .lobby
                .as_ref()
                .unwrap()
                .launch_args(menu.preferences.as_ref());
            assert_eq!(changed.render_fps, 90);
            assert_eq!(changed.laps, Some(7));
            // The effective CLI/local value wins, even if the saved default differs.
            assert_eq!(changed.preferences.graphics.render_fps, cap);
            assert_eq!(local.render_fps, cap);
            crate::session_tests::menu_session::check_local_frame_pacing(&changed, 90);
            crate::session_tests::menu_session::check_local_frame_pacing(&local, cap);
        }
    }
}

mod options_cross {
    use crate::Args;
    use crate::options::{self, EditorUi as _, qa_select as select, *};
    use bevy::prelude::*;
    use clap::Parser;
    use reverserally_game::{
        paths::{self, DataLocation},
        settings::{self, GameSettings},
    };
    use std::{collections::HashSet, fs, path::PathBuf};
}

mod binary_and_menu_cross {
    use crate::menu::*;
    use bevy::input::keyboard::Key;
    use bevy::prelude::*;

    #[cfg(windows)]
    #[test]
    fn windows_icon_resource_loads_without_external_files() {
        use winit::{dpi::PhysicalSize, platform::windows::IconExtWindows, window::Icon};

        for size in [16, 24, 32, 48, 64, 128, 256] {
            Icon::from_resource(1, Some(PhysicalSize::new(size, size)))
                .expect("Windows can load every embedded application icon size");
        }
    }
}
