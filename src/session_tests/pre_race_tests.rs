//! Pre-race presentation must remain live without advancing physics or race time.
use crate::{
    audio::Voice,
    race_ui::{Flow, Phase},
};
use crate::{camera::Rig, render::*, simulation::Simulation};
use bevy::{
    input::{
        keyboard::Key,
        mouse::{MouseScrollUnit, MouseWheel},
    },
    prelude::*,
};
use std::time::Duration;

#[test]
fn scenario_fog_and_lighting_do_not_jump_on_the_first_race_tick() {
    use reverserally_game::{
        settings,
        weather::{Mode, Scenario, Variability},
    };
    let fixture = reverserally_core::test_fixture::Fixture::new();
    let path = fixture.0.join("settings/settings.json");
    let mut config = settings::load(&path, true).unwrap();
    config.game.use_track_weather = false;
    config.game.weather.mode = Mode::Scenario;
    config.game.weather.scenario = Scenario::Rain;
    config.game.weather.variability = Variability::High;
    settings::save(&path, &config).unwrap();
    let mut world = crate::session_tests::menu_session::control_input_world(
        &fixture, true, false, false, false, 2.,
    );
    world.init_resource::<Time<Real>>();
    let camera = world
        .spawn((FollowCamera, Transform::from_xyz(100., 150., -100.)))
        .id();
    let sun = world
        .spawn((RaceSun, DirectionalLight::default(), Transform::default()))
        .id();
    let mut schedule = Schedule::default();
    schedule.add_systems((update_lighting, weather::update).chain());
    for phase in [Phase::Briefing, Phase::Countdown, Phase::Racing] {
        world.resource_mut::<Flow>().phase = phase;
        let before = world
            .non_send_mut::<Simulation>()
            .bridge
            .checkpoint()
            .unwrap();
        schedule.run(&mut world);
        assert!(world.get::<DistanceFog>(camera).is_none());
        assert_eq!(
            world
                .non_send_mut::<Simulation>()
                .bridge
                .checkpoint()
                .unwrap(),
            before
        );
    }
    let illuminance = world.get::<DirectionalLight>(sun).unwrap().illuminance;
    {
        let mut sim = world.non_send_mut::<Simulation>();
        sim.arm_start([0; crate::bridge::MAX_PLAYERS]);
        sim.advance(1, [[0; 4]; crate::bridge::MAX_PLAYERS])
            .unwrap();
        assert_eq!(sim.current.source_tick, 1);
        assert!(sim.current.weather.fog > 0.);
    }
    let before = world
        .non_send_mut::<Simulation>()
        .bridge
        .checkpoint()
        .unwrap();
    let race = serde_json::to_value(&world.non_send::<Simulation>().race).unwrap();
    schedule.run(&mut world);
    assert!(world.get::<DistanceFog>(camera).unwrap().color.alpha() < 1e-5);
    assert!((world.get::<DirectionalLight>(sun).unwrap().illuminance - illuminance).abs() < 0.1);
    assert_eq!(
        world
            .non_send_mut::<Simulation>()
            .bridge
            .checkpoint()
            .unwrap(),
        before
    );
    assert_eq!(
        serde_json::to_value(&world.non_send::<Simulation>().race).unwrap(),
        race
    );
    world
        .non_send_mut::<Simulation>()
        .finish("completed", None)
        .unwrap();
    crate::replay::verify_binary(&fixture.0.join("input-source.rrr"), true).unwrap();
}

#[test]
fn pre_race_weather_audio_and_camera_work_without_advancing_the_world() {
    let fixture = reverserally_core::test_fixture::Fixture::new();
    let mut world = crate::session_tests::menu_session::control_input_world(
        &fixture, true, false, false, false, 2.,
    );
    let launch = world.resource::<Rig>().settings;
    world.init_resource::<Time<Real>>();
    world.init_resource::<Messages<MouseWheel>>();
    world.init_resource::<crate::free_camera::FreeCamera>();
    world
        .resource_mut::<Time<Real>>()
        .advance_by(Duration::from_millis(50));
    world.non_send_mut::<Simulation>().current.weather = reverserally_game::weather::Sample {
        rain: 0.8,
        fog: 0.4,
        wetness: 0.6,
        ..default()
    };
    let camera = world
        .spawn((FollowCamera, Transform::from_xyz(100., 150., -100.)))
        .id();
    let ground = world
        .resource_mut::<Assets<crate::ground_material::GroundMaterial>>()
        .add(crate::ground_material::GroundMaterial {
            base: StandardMaterial::default(),
            extension: crate::ground_material::GroundDetail {
                pattern_material: default(),
                pattern_palette: default(),
                pattern_ramps: [Vec4::ZERO; 48],
                atmosphere: Vec4::ZERO,
                wetness: Vec4::ZERO,
                water_cells: default(),
                water_material: default(),
                water_grid: Vec4::ZERO,
                strength: Vec4::ZERO,
                surface: default(),
                paint: default(),
                paint_colors: [Vec4::ZERO; 6],
                skids: default(),
                ground_shadows: default(),
                extra_paint: default(),
                scenery_lightmap: default(),
                scenery_light: Vec4::ZERO,
                paint_delta: default(),
            },
        });
    let engine = world
        .spawn((Voice::Engine(0), PlaybackSettings::LOOP.paused()))
        .id();
    let rain_voice = world
        .spawn((Voice::Rain, PlaybackSettings::LOOP.paused()))
        .id();
    let thunder_voice = world
        .spawn((Voice::Thunder, PlaybackSettings::LOOP.paused()))
        .id();
    let heavy_rain_voice = world
        .spawn((Voice::HeavyRain, PlaybackSettings::LOOP.paused()))
        .id();
    crate::audio::set_volumes(&mut world, 70, &default());
    let checkpoint = world
        .non_send_mut::<Simulation>()
        .bridge
        .checkpoint()
        .unwrap();
    let race = serde_json::to_value(&world.non_send::<Simulation>().race).unwrap();
    let mut schedule = Schedule::default();
    schedule.add_systems((camera::camera_input, weather::update, crate::audio::update).chain());

    // The shader animates precipitation from its material's clock.
    fn rain_positions(world: &mut World) -> String {
        let handle = world
            .query_filtered::<&MeshMaterial3d<crate::precipitation_material::PrecipitationMaterial>, With<weather::Rain>>()
            .single(world)
            .unwrap()
            .0
            .clone();
        format!(
            "{:?}",
            world
                .resource::<Assets<crate::precipitation_material::PrecipitationMaterial>>()
                .get(&handle)
                .unwrap()
                .extension
                .params
                .motion
        )
    }

    // A resumed briefing may retain ViewState::paused from the pause menu.
    world.resource_mut::<ViewState>().paused = true;
    for phase in [Phase::Briefing, Phase::Countdown, Phase::Preparing] {
        world.resource_mut::<Flow>().phase = phase;
        world
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::KeyC);
        let prior = world.resource::<Rig>().settings.mode;
        schedule.run(&mut world);
        assert_ne!(world.resource::<Rig>().settings.mode, prior);
        world.resource_mut::<ButtonInput<KeyCode>>().reset_all();
        let before = rain_positions(&mut world);
        let lens_before = *world.get::<lens_drops::LensDrops>(camera).unwrap();
        schedule.run(&mut world);
        assert_ne!(rain_positions(&mut world), before);
        assert_ne!(
            *world.get::<lens_drops::LensDrops>(camera).unwrap(),
            lens_before
        );
        let (mesh, visible) = world
            .query_filtered::<(&Mesh3d, &Visibility), With<weather::Rain>>()
            .single(&world)
            .unwrap();
        assert_eq!(*visible, Visibility::Visible);
        assert!(
            world
                .resource::<Assets<Mesh>>()
                .get(&mesh.0)
                .unwrap()
                .count_vertices()
                > 0
        );
        assert!(world.get::<DistanceFog>(camera).is_some());
        assert_eq!(
            world
                .resource::<Assets<crate::ground_material::GroundMaterial>>()
                .get(&ground)
                .unwrap()
                .extension
                .wetness
                .x,
            0.6
        );
        for entity in [engine, rain_voice, heavy_rain_voice, thunder_voice] {
            let settings = world.get::<PlaybackSettings>(entity).unwrap();
            assert!(!settings.paused);
            assert!(settings.speed > 0.);
            assert!(settings.volume.to_linear() > 0.);
        }
    }

    // Zoom, tilt, dynamic zoom and reset use the same controls as racing.
    world.resource_mut::<Flow>().phase = Phase::Briefing;
    world.resource_mut::<Rig>().settings.mode = crate::CameraMode::Follow;
    let initial = world.resource::<Rig>().settings;
    // The fixture's 450-degree track camera starts at the upper tilt limit.
    assert_eq!(initial.tilt, 90.);
    let window = world
        .query::<EntityRef>()
        .iter(&world)
        .find(|entity| entity.contains::<Window>())
        .unwrap()
        .id();
    world
        .resource_mut::<Messages<MouseWheel>>()
        .write(MouseWheel {
            unit: MouseScrollUnit::Line,
            x: 0.,
            y: 1.,
            window,
            phase: bevy::input::touch::TouchPhase::Moved,
        });
    world
        .resource_mut::<ButtonInput<KeyCode>>()
        .press(KeyCode::KeyJ);
    world
        .resource_mut::<ButtonInput<KeyCode>>()
        .press(KeyCode::KeyZ);
    schedule.run(&mut world);
    let changed = world.resource::<Rig>().settings;
    assert!(changed.span < initial.span);
    assert_eq!(changed.tilt, initial.tilt - 35. * 0.05);
    assert_ne!(changed.dynamic, initial.dynamic);
    world.resource_mut::<ButtonInput<KeyCode>>().reset_all();
    world
        .resource_mut::<ButtonInput<KeyCode>>()
        .press(KeyCode::Home);
    schedule.run(&mut world);
    assert_eq!(world.resource::<Rig>().settings, launch);
    world.resource_mut::<ButtonInput<KeyCode>>().reset_all();

    world.resource_mut::<ButtonInput<Key>>().press(Key::Tab);
    frame::check_drive_after(&mut world, Duration::from_millis(50));
    assert_eq!(world.resource::<ViewState>().follow_player, 1);
    world.resource_mut::<ButtonInput<Key>>().reset_all();
    assert_eq!(
        serde_json::to_value(&world.non_send::<Simulation>().race).unwrap(),
        race
    );
    assert_eq!(
        world
            .non_send_mut::<Simulation>()
            .bridge
            .checkpoint()
            .unwrap(),
        checkpoint
    );

    for paused in [true, false] {
        world.resource_mut::<Flow>().phase = if paused {
            Phase::Paused
        } else {
            Phase::Briefing
        };
        world.get_mut::<Window>(window).unwrap().focused = paused;
        let before = rain_positions(&mut world);
        let lens_before = *world.get::<lens_drops::LensDrops>(camera).unwrap();
        world
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::KeyC);
        let prior = world.resource::<Rig>().settings.mode;
        schedule.run(&mut world);
        assert_eq!(rain_positions(&mut world), before);
        assert_eq!(
            *world.get::<lens_drops::LensDrops>(camera).unwrap(),
            lens_before
        );
        // The pause menu takes camera keys; an unfocused window does not.
        assert_eq!(world.resource::<Rig>().settings.mode != prior, paused);
        assert!(world.get::<PlaybackSettings>(engine).unwrap().paused);
        assert!(world.get::<PlaybackSettings>(rain_voice).unwrap().paused);
        assert!(world.get::<PlaybackSettings>(thunder_voice).unwrap().paused);
        assert!(
            world
                .get::<PlaybackSettings>(heavy_rain_voice)
                .unwrap()
                .paused
        );
        world.resource_mut::<ButtonInput<KeyCode>>().reset_all();
    }
    assert_eq!(
        world
            .non_send_mut::<Simulation>()
            .bridge
            .checkpoint()
            .unwrap(),
        checkpoint
    );
    world.non_send_mut::<Simulation>().current.weather.rain = 0.2;
    schedule.run(&mut world);
    assert!(world.get::<lens_drops::LensDrops>(camera).is_none());
    stop(&mut world).unwrap();
}
