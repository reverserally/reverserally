//! Direct launch, presentation resources and native session startup/shutdown.
use super::*;
use reverserally_core::hooks::Presentation;

#[derive(Resource, Clone, Default)]
pub struct Outcome(Arc<Mutex<Option<String>>>);

/// A direct launch's session, arguments and track, prepared off the UI thread.
pub type Launch = (
    Simulation,
    reverserally_core::Args,
    Option<reverserally_core::track::Asset>,
);

#[derive(Resource)]
pub struct LaunchTask(pub reverserally_core::loading::Task<Launch>);

/// Why a direct launch could not start driving. `App::run` moves the app out,
/// so [`run_launch`] keeps a clone of this handle to read after it stops.
#[derive(Resource, Clone, Default)]
pub struct LaunchError(Arc<Mutex<Option<String>>>);

/// Open the window before doing asset/session IO, including direct CLI launches.
pub fn launch(args: &reverserally_core::Args, presentation: &Presentation) -> Result<()> {
    reverserally_visual::graphics_plugins::GraphicsPlugins::prepare(
        args.preferences.graphics.windows_backend,
    )?;
    let mut app = App::new();
    app.insert_resource(reverserally_core::options_state::Editor::new(args)?);
    app.add_plugins(
        reverserally_visual::graphics_plugins::GraphicsPlugins
            .with_windows_backend(args.preferences.graphics.windows_backend)
            .set(WindowPlugin {
                primary_window: Some(reverserally_core::window_state::initial_window(
                    args,
                    "ReverseRally",
                    PresentMode::AutoVsync,
                )),
                exit_condition: ExitCondition::DontExit,
                close_when_requested: false,
                ..default()
            }),
    );
    if reverserally_core::gpu_timing::enabled(args) {
        app.add_plugins(reverserally_core::gpu_timing::Plugin);
    }
    app.add_plugins(reverserally_core::ground_material::GroundPlugin);
    configure(&mut app, presentation);
    let script = (presentation.ui_script)(&mut app, args)?;
    app.add_systems(PostUpdate, poll_launch);
    let preparation = args.clone();
    app.insert_resource(LaunchTask(reverserally_core::loading::Task::spawn(
        move || reverserally_core::prepare_session(preparation),
    )?));
    reverserally_core::loading::begin(
        app.world_mut(),
        if args.watch.is_some() {
            "Opening replay..."
        } else {
            "Preparing track and drivers..."
        },
    );
    run_launch(app, script)
}

/// Run a direct launch until its window closes and report how it ended.
/// `App::run` moves the app out, so the handles that a failed launch and its
/// session report through are cloned first.
pub fn run_launch(
    mut app: App,
    script: Option<reverserally_core::hooks::UiScriptOutcome>,
) -> Result<()> {
    let launch_error = app
        .world_mut()
        .get_resource_or_init::<LaunchError>()
        .clone();
    let outcome = app.world_mut().get_resource_or_init::<Outcome>().clone();
    let result = app.run();
    if let Some(script) = script {
        script.check()?;
    }
    if let Some(error) = launch_error.0.lock().unwrap().clone() {
        bail!("{error}");
    }
    if let Some(error) = outcome.0.lock().unwrap().clone() {
        bail!("{error}");
    }
    anyhow::ensure!(
        matches!(result, AppExit::Success),
        "Game stopped after an error"
    );
    Ok(())
}

pub fn poll_launch(world: &mut World) {
    if !reverserally_core::loading::presented(world) {
        return;
    }
    let Some(result) = world
        .get_resource::<LaunchTask>()
        .and_then(|task| task.0.poll())
    else {
        return;
    };
    world.remove_resource::<LaunchTask>();
    match result.and_then(|(sim, args, track)| start_prepared(world, sim, &args, track)) {
        Ok(()) => reverserally_core::loading::scene_ready(world),
        Err(error) => {
            let message = format!("Cannot start driving: {error:#}");
            eprintln!("{message}");
            reverserally_core::loading::fail(world, &message);
            *world
                .get_resource_or_init::<LaunchError>()
                .0
                .lock()
                .unwrap() = Some(message);
        }
    }
}

pub fn reset_loading_clock(world: &mut World) {
    if let Some(mut view) = world.get_resource_mut::<ViewState>() {
        view.last_frame = Instant::now();
        view.input.clear();
    }
    if world.contains_non_send::<Simulation>() {
        world.non_send_mut::<Simulation>().clock.clear();
    }
}

/// Background time is never replay catch-up time on a mobile device.
#[cfg(feature = "android-spike")]
pub fn spike_lifecycle(
    mut lifecycle: MessageReader<bevy::window::AppLifecycle>,
    mut sim: NonSendMut<Simulation>,
    mut view: ResMut<ViewState>,
    mut touch: ResMut<reverserally_race_ui::android::touch::Controls>,
    mut flow: ResMut<reverserally_race_ui::race_ui::Flow>,
) {
    if lifecycle.read().count() > 0 && sim.is_android() {
        view.last_frame = Instant::now();
        view.input.clear();
        touch.clear();
        sim.clock.clear();
        if sim.is_android_app()
            && matches!(
                flow.phase,
                reverserally_race_ui::race_ui::Phase::Racing
                    | reverserally_race_ui::race_ui::Phase::Countdown
                    | reverserally_race_ui::race_ui::Phase::Preparing
            )
        {
            flow.pause();
            flow.action = None;
        }
    }
}

pub fn apply_replay_camera(world: &mut World, args: &reverserally_core::Args) {
    if world.non_send::<Simulation>().playback.is_some()
        && let Some(pose) = args.replay_camera
    {
        world
            .resource_mut::<reverserally_core::free_camera::FreeCamera>()
            .set_pose(pose);
    }
}

pub fn run(
    mut sim: Simulation,
    args: &reverserally_core::Args,
    presentation: &Presentation,
) -> Result<()> {
    reverserally_visual::graphics_plugins::GraphicsPlugins::prepare(
        args.preferences.graphics.windows_backend,
    )?;
    let track = prepare_track(&mut sim, args)?;
    let mut app = App::new();
    app.insert_resource(reverserally_core::options_state::Editor::new(args)?);
    app.add_plugins(
        reverserally_visual::graphics_plugins::GraphicsPlugins
            .with_windows_backend(args.preferences.graphics.windows_backend)
            .set(WindowPlugin {
                primary_window: Some(reverserally_core::window_state::initial_window(
                    args,
                    "ReverseRally",
                    reverserally_core::window_state::driving_present_mode(args.vsync),
                )),
                exit_condition: ExitCondition::DontExit,
                close_when_requested: false,
                ..default()
            }),
    );
    if reverserally_core::gpu_timing::enabled(args) {
        app.add_plugins(reverserally_core::gpu_timing::Plugin);
    }
    app.add_plugins(reverserally_core::ground_material::GroundPlugin);
    configure(&mut app, presentation);
    app.insert_resource(
        reverserally_core::render_shared::CheckpointVisualEnabled::new(
            &sim,
            args.preferences.game.missed_checkpoints,
        ),
    );
    app.insert_resource(crate::finish_visual::Enabled(
        args.preferences.game.start_finish_line,
    ));
    app.insert_resource(crate::grid_visual::Enabled(
        args.preferences.game.draw_starting_grid,
    ));
    initialize_prepared(
        app.world_mut(),
        sim,
        Config {
            fps: args.render_fps,
            fps_display: args.preferences.graphics.show_fps,
            camera_settings: Settings {
                tilt: args.camera_tilt as f32,
                span: args.view_height as f32,
                dynamic: args.dynamic_zoom,
                dynamic_pan: args.dynamic_pan,
                rotation: args.camera_rotation as f32,
                mode: args.camera_mode(),
                default_preset: args.preferences.camera.default_preset,
            },
            screenshots: args.screenshot_shots(),
            graphics: args.graphics_settings(),
            effects: args.preferences.effects.clone(),
            rewind_enabled: args.preferences.game.rewind,
            debug_controls: args.preferences.game.debug_controls,
            replay_directory: reverserally_engine::paths::data_directory(args.data_dir.as_deref())?
                .join("replays"),
        },
        track,
    )?;
    app.world_mut()
        .resource_mut::<ViewState>()
        .set_pause_on_focus_loss(args);
    apply_replay_camera(app.world_mut(), args);
    reverserally_audio::audio::initialize(app.world_mut(), args);
    super::palette::apply_initial(app.world_mut(), args)?;
    apply_saved_options(app.world_mut());
    let outcome = app.world().resource::<Outcome>().clone();
    app.add_systems(Startup, start_scene);
    let result = app.run();
    if let Some(error) = outcome.0.lock().unwrap().as_ref() {
        bail!("{error}");
    }
    if !matches!(result, AppExit::Success) {
        bail!("Game stopped after an error; see run manifest");
    }
    Ok(())
}

pub struct Config {
    pub fps: u32,
    pub fps_display: reverserally_engine::settings::FpsDisplay,
    pub camera_settings: Settings,
    /// Screenshots to take, as (tick, file), earliest first.
    pub screenshots: Vec<(u64, PathBuf)>,
    pub graphics: Graphics,
    pub effects: reverserally_engine::settings::Effects,
    pub rewind_enabled: bool,
    pub debug_controls: bool,
    pub replay_directory: PathBuf,
}

pub fn start(world: &mut World, mut sim: Simulation, args: &reverserally_core::Args) -> Result<()> {
    let track = prepare_track(&mut sim, args)?;
    start_prepared(world, sim, args, track)
}

pub use reverserally_core::track::prepare_track_source;
pub use reverserally_core::track::{prepare_track, pristine_material};

/// Set up the CPU side of a race, including its camera rig and sound sources.
/// Offline audio needs the same presentation state without creating a GPU scene.
pub fn prepare_presentation(
    world: &mut World,
    sim: Simulation,
    args: &reverserally_core::Args,
    track: Option<reverserally_core::track::Asset>,
) -> Result<()> {
    world.insert_resource(
        reverserally_core::render_shared::CheckpointVisualEnabled::new(
            &sim,
            args.preferences.game.missed_checkpoints,
        ),
    );
    world.insert_resource(crate::finish_visual::Enabled(
        args.preferences.game.start_finish_line,
    ));
    world.insert_resource(crate::grid_visual::Enabled(
        args.preferences.game.draw_starting_grid,
    ));
    initialize_prepared(
        world,
        sim,
        Config {
            fps: args.render_fps,
            fps_display: args.preferences.graphics.show_fps,
            camera_settings: Settings {
                tilt: args.camera_tilt as f32,
                span: args.view_height as f32,
                dynamic: args.dynamic_zoom,
                dynamic_pan: args.dynamic_pan,
                rotation: args.camera_rotation as f32,
                mode: args.camera_mode(),
                default_preset: args.preferences.camera.default_preset,
            },
            screenshots: args.screenshot_shots(),
            graphics: args.graphics_settings(),
            effects: args.preferences.effects.clone(),
            rewind_enabled: args.preferences.game.rewind,
            debug_controls: args.preferences.game.debug_controls,
            replay_directory: reverserally_engine::paths::data_directory(args.data_dir.as_deref())?
                .join("replays"),
        },
        track,
    )?;
    world
        .resource_mut::<ViewState>()
        .set_pause_on_focus_loss(args);
    apply_replay_camera(world, args);
    reverserally_audio::audio::initialize(world, args);
    Ok(())
}

pub fn start_prepared(
    world: &mut World,
    sim: Simulation,
    args: &reverserally_core::Args,
    track: Option<reverserally_core::track::Asset>,
) -> Result<()> {
    use bevy::ecs::system::RunSystemOnce;
    prepare_presentation(world, sim, args, track)?;
    super::palette::apply_initial(world, args)?;
    for mut window in world.query::<&mut Window>().iter_mut(world) {
        window.present_mode = reverserally_core::window_state::driving_present_mode(args.vsync);
    }
    apply_saved_options(world);
    world
        .run_system_once(setup)
        .map_err(|e| anyhow::anyhow!("Scene setup: {e:?}"))?;
    world
        .run_system_once(record_device)
        .map_err(|e| anyhow::anyhow!("Render device: {e:?}"))?;
    if let Some(notice) = world
        .resource::<reverserally_core::track::View>()
        .asset
        .as_ref()
        .and_then(|asset| asset.reconstruction_notice.clone())
    {
        world.spawn((
            Text::new(notice),
            TextFont {
                font_size: bevy::text::FontSize::Px(reverserally_core::ui_theme::FONT_LARGE),
                ..default()
            },
            TextColor(reverserally_core::ui_theme::rgb(
                reverserally_core::ui_theme::TEXT,
            )),
            reverserally_core::ui_theme::SHADOW,
            BackgroundColor(reverserally_core::ui_theme::GLASS),
            Node {
                position_type: PositionType::Absolute,
                top: px(45),
                left: px(12),
                padding: UiRect::all(px(6)),
                ..default()
            },
            GlobalZIndex(90),
        ));
    }
    world.resource_mut::<ViewState>().last_frame = Instant::now();
    Ok(())
}

pub fn initialize(world: &mut World, mut sim: Simulation, config: Config) -> Result<()> {
    let track = prepare_track_source(&mut sim, config.graphics)?;
    initialize_prepared(world, sim, config, track)
}
pub fn initialize_prepared(
    world: &mut World,
    mut sim: Simulation,
    config: Config,
    mut track: Option<reverserally_core::track::Asset>,
) -> Result<()> {
    world.init_resource::<ghosts::Scene>();
    world.init_resource::<reverserally_core::render_shared::CheckpointVisualEnabled>();
    world.init_resource::<crate::finish_visual::Enabled>();
    world.init_resource::<crate::grid_visual::Enabled>();
    enable_live_rewind(&mut sim, config.rewind_enabled)?;
    reverserally_core::free_camera::reset(world);
    world.remove_resource::<reverserally_core::car_lighting::Cache>();
    world.insert_resource(reverserally_race_ui::replay_ui::Controls::default());
    world.insert_resource(reverserally_core::free_camera::FreeCamera::default());
    world.init_resource::<reverserally_core::particle_render::CloudTextures>();
    let Config {
        fps,
        fps_display,
        camera_settings,
        screenshots,
        graphics,
        effects,
        rewind_enabled,
        debug_controls,
        replay_directory,
    } = config;
    validate_msaa(world, graphics)?;
    world.insert_resource(reverserally_race_ui::hud::modern::Preferences::for_track(
        &effects,
        sim.log.launch.track.is_gr2(),
    ));
    world.insert_resource(reverserally_race_ui::hud::floating::Preferences::from(
        &effects,
    ));
    world.insert_resource(reverserally_race_ui::skill_estimate::Preference(
        effects.skill_estimate,
    ));
    world.insert_resource(reverserally_race_ui::skill_estimate::ShowAiSkills(
        effects.show_ai_skills,
    ));
    let visual = reverserally_core::car::Visual(
        sim.bridge
            .ids
            .iter()
            .map(|id| -> Result<reverserally_core::car::Asset> {
                let mut asset = reverserally_core::car::Asset::from(
                    reverserally_engine::assets::car_hd::storage::resolve(
                        sim.log.launch.visual(id)?,
                        &sim.log.launch.metadata.hd_models,
                    )?,
                );
                asset.apply_style((
                    graphics.hd_cars,
                    graphics.default_wheel_style,
                    !graphics.default_sd_head,
                    graphics.hd_car_textures,
                ));
                Ok(asset)
            })
            .collect::<Result<Vec<_>>>()?,
    );
    if let Some(asset) = &track {
        asset.validate()?;
        if let Some(terrain) = &sim.bridge.terrain {
            let colors = &asset.runtime_colors;
            anyhow::ensure!(
                terrain
                    .cells
                    .iter()
                    .all(|&cell| (cell as usize) < colors.len()),
                "Runtime material exceeds palette"
            );
        }
    }
    let pristine = match &mut track {
        Some(asset) if sim.bridge.terrain.is_some() => match asset.pristine.take() {
            Some(pristine) => Some(pristine),
            None => Some(pristine_material(&sim, asset)?),
        },
        _ => None,
    };
    let mut rig = Rig::new(camera_settings, track.as_ref().map(|a| a.camera()));
    let follow_player = {
        let mut humans = sim.local_humans();
        let first = humans.next().unwrap_or(0);
        rig.set_follow_available(humans.next().is_none());
        first
    };
    world.insert_resource(reverserally_core::custom_camera::CustomCamera::new(
        replay_directory
            .parent()
            .unwrap_or(std::path::Path::new("."))
            .to_owned(),
        if sim.log.settings.benchmark.is_none() {
            Some(sim.log.launch.track.course_sha256.as_str())
        } else {
            None
        },
    ));
    if let Some(asset) = &track {
        rig = rig.with_route(&asset.ai_line, asset.world_size);
    }
    let bounds = ShadowScene(track.as_ref().map(|a| a.bounds()));
    let lighting = sim.light();
    let background = if track.is_some() {
        Color::srgb(lighting.sky[0], lighting.sky[1], lighting.sky[2])
    } else {
        Color::srgb(0.035, 0.047, 0.062)
    };
    sim.log.manifest["camera_current"] = rig.metadata();
    sim.log.manifest["render_experiments"] = serde_json::json!({
        "no_trees": !graphics.trees,
        "no_bushes": !graphics.bushes,
        "foliage_reduction": "overlap"
    });
    if let Some(mode) = world.get_resource::<reverserally_core::graphics::Atmosphere>() {
        sim.log.manifest["render_experiments"]["atmosphere"] = serde_json::json!(mode);
    }
    let debug = reverserally_core::particle_debug::DebugControls {
        smoke_dust_style: effects.smoke_dust_style,
        particle_size: effects.particle_size,
        enabled: debug_controls,
        open: debug_controls,
        fps: fps_display,
        dust: effects.dust.tuning(),
        smoke: effects.smoke.smoke_tuning(),
        water: effects.water.tuning(),
        ..Default::default()
    };
    sim.log.manifest["cloud_debug"] = serde_json::to_value(&debug).unwrap();
    // A direct launch reads its handle after `App::run`; each session starts
    // without the previous one's failure.
    let outcome = world.get_resource::<Outcome>().cloned().unwrap_or_default();
    *outcome.0.lock().unwrap() = None;
    let interactive = sim.log.settings.mode == reverserally_core::simulation::RunMode::Interactive;
    let mut race_flow =
        reverserally_race_ui::race_ui::Flow::new(sim.has_start_sequence() && interactive);
    race_flow.android_app = sim.is_android_app();
    race_flow.pause_enabled = interactive && sim.script.is_none();
    race_flow.points = sim.log.settings.captured_points()?;
    race_flow.pole = sim.log.settings.pole;
    race_flow.replay_directory = replay_directory;
    sim.wait_for_race_confirmation = interactive && sim.race.is_some();
    world.remove_resource::<reverserally_core::benchmark::Run>();
    if let Some(benchmark) = &sim.log.settings.benchmark {
        world.insert_resource(reverserally_core::benchmark::Run::new(benchmark)?);
        race_flow.phase = reverserally_race_ui::race_ui::Phase::Countdown;
    }
    world.insert_non_send(sim);
    world.insert_resource(race_flow);
    world.insert_resource(visual);
    world.insert_resource(graphics);
    world.insert_resource(bounds);
    world.insert_resource(DirectionalLightShadowMap {
        size: graphics.shadow_map_size,
    });
    world.insert_resource(reverserally_core::track::View {
        asset: track,
        pristine,
    });
    world.insert_resource(rig);
    world.insert_resource(outcome.clone());
    world.insert_resource(ViewState {
        paused: false,
        debug_controls,
        debug_paused: false,
        debug_control_was_paused: false,
        follow_player,
        input: PlayersInput::default(),
        last_frame: Instant::now(),
        frame_period: if fps == 0 {
            Duration::ZERO
        } else {
            Duration::from_secs_f64(1.0 / fps as f64)
        },
        screenshots,
        screenshots_saving: Vec::new(),
        frames: 0,
        frame_ms: 0.0,
        frame_times: FrameTimes::default(),
        fps_history: reverserally_race_ui::fps::History::default(),
        fps_target: fps,
        screenshot_started: None,
        hud_hidden: !effects.hud,
        car_names_hidden: !effects.car_name_labels,
        replay_controls_hidden: !effects.show_replay_controls,
        suspended_clouds: None,
        resume_lights_started: false,
        rewind_clouds: None,
        rewind_key_origin: None,
        rewind_enabled,
        pause_on_focus_loss: true,
    });
    if world
        .non_send::<Simulation>()
        .log
        .settings
        .benchmark
        .as_ref()
        .is_some_and(|benchmark| benchmark.uncapped)
    {
        world.resource_mut::<ViewState>().frame_period = Duration::ZERO;
    }
    world.insert_resource(ClearColor(background));
    world.insert_resource(GlobalAmbientLight {
        color: Color::srgb(
            lighting.ambient_color[0],
            lighting.ambient_color[1],
            lighting.ambient_color[2],
        ),
        brightness: lighting.ambient,
        ..default()
    });
    world.insert_resource(WinitSettings::continuous());
    world.insert_resource(reverserally_core::particle_render::CloudHistory::default());
    world.insert_resource(debug);
    Ok(())
}

pub fn enable_live_rewind(sim: &mut Simulation, enabled: bool) -> Result<()> {
    if enabled
        && sim.network.is_none()
        && sim.playback.is_none()
        && sim.script.is_none()
        && sim.log.settings.mode == reverserally_core::simulation::RunMode::Interactive
        && sim.rewind_range().is_none()
    {
        sim.enable_rewind(reverserally_engine::recording::rewind::Config::seconds(30))?;
    }
    Ok(())
}

pub fn finish_on_exit(
    mut exits: MessageReader<AppExit>,
    mut sim: NonSendMut<Simulation>,
    outcome: Res<Outcome>,
    view: Res<ViewState>,
    benchmark: Option<ResMut<reverserally_core::benchmark::Run>>,
    window: Single<&Window>,
) {
    if exits.read().next().is_none() {
        return;
    }
    if let Some(mut benchmark) = benchmark
        && !benchmark.done
    {
        sim.log.manifest["benchmark_interruption_reason"] = serde_json::json!("application_exit");
        if let Err(error) = benchmark.finish(&mut sim, &window, "interrupted") {
            *outcome.0.lock().unwrap() = Some(format!("Cannot save benchmark: {error:#}"));
        }
    }
    finish_session(&mut sim, &view, &outcome);
}

pub fn stop(world: &mut World) -> Result<()> {
    use bevy::ecs::system::RunSystemOnce;
    world
        .run_system_once(
            |mut sim: NonSendMut<Simulation>, view: Res<ViewState>, outcome: Res<Outcome>| {
                finish_session(&mut sim, &view, &outcome);
            },
        )
        .map_err(|e| anyhow::anyhow!("Session shutdown: {e:?}"))?;
    let outcome = world.resource::<Outcome>().clone();
    reverserally_core::free_camera::reset(world);
    reverserally_audio::audio::stop(world);
    let rain: Vec<_> = world
        .query_filtered::<Entity, With<super::weather::Rain>>()
        .iter(world)
        .collect();
    for entity in rain {
        world.despawn(entity);
    }
    world
        .run_system_once(ghosts::clear)
        .map_err(|e| anyhow::anyhow!("Ghost shutdown: {e:?}"))?;
    world.remove_non_send::<Simulation>();
    world.remove_resource::<reverserally_core::car::Visual>();
    world.remove_resource::<reverserally_core::car_lighting::Cache>();
    world.remove_resource::<reverserally_core::track::View>();
    world.remove_resource::<Rig>();
    world.remove_resource::<reverserally_core::custom_camera::CustomCamera>();
    world.remove_resource::<ShadowScene>();
    world.remove_resource::<reverserally_core::simple_shadows::CarShadows>();
    world.remove_resource::<reverserally_core::rain_lights::Samples>();
    world.remove_resource::<ViewState>();
    world.remove_resource::<reverserally_core::benchmark::Run>();
    world.remove_resource::<reverserally_race_ui::race_ui::Flow>();
    if let Some(error) = outcome.0.lock().unwrap().as_ref() {
        bail!("{error}");
    }
    Ok(())
}

pub fn finish_session(sim: &mut Simulation, view: &ViewState, outcome: &Outcome) {
    let result = (|| -> Result<()> {
        if sim.suspended_race.is_some() {
            sim.return_to_race()?;
        }
        if !sim.finished {
            sim.log.manifest["render_timing"] = view.frame_times.report();
            let status = if sim.remaining() == 0 || sim.script.is_none() {
                "completed"
            } else {
                "interrupted"
            };
            sim.finish(status, None)?;
        }
        if sim.failed {
            // Preserve the rejected physics step's actual failure in the menu/log.
            let message = sim.log.manifest["error"]
                .as_str()
                .unwrap_or("Simulation failed; see run manifest")
                .to_owned();
            bail!("{message}");
        }
        if sim.log.settings.benchmark.is_none() && sim.playback.is_some() {
            println!("Replay closed at tick {}", sim.bridge.tick);
        } else if let Some(error) = &sim.recording_error {
            eprintln!("Recording incomplete: {error}");
        } else if sim.log.settings.benchmark.is_none() {
            println!(
                "Saved {} ticks to {}",
                sim.bridge.tick,
                sim.log.path.display()
            );
        }
        if sim.playback.is_none() && sim.log.settings.benchmark.is_none() {
            eprintln!("Render timing: {}", view.frame_times.report());
        }
        Ok(())
    })();
    if let Err(error) = result {
        let message = format!("{error:#}");
        if let Err(error) = sim.finish("failed", Some(message.clone())) {
            eprintln!(
                "Cannot finish the failed run in {}: {error:#}",
                sim.log.path.display()
            );
        }
        *outcome.0.lock().unwrap() = Some(message);
    }
}

pub fn validate_msaa(world: &World, graphics: Graphics) -> Result<()> {
    if let Some(adapter) = world.get_resource::<bevy::render::renderer::RenderAdapter>() {
        anyhow::ensure!(
            graphics.supports_msaa(adapter),
            "This GPU does not support {}x MSAA. Choose another Antialiasing value in Options → Graphics.",
            graphics.msaa_samples
        );
    }
    Ok(())
}

pub fn start_scene(world: &mut World) {
    use bevy::ecs::system::RunSystemOnce;
    let result = (|| -> Result<()> {
        validate_msaa(world, *world.resource::<Graphics>())?;
        world
            .run_system_once(setup)
            .map_err(|e| anyhow::anyhow!("Scene setup: {e:?}"))?;
        world
            .run_system_once(record_device)
            .map_err(|e| anyhow::anyhow!("Render device: {e:?}"))?;
        Ok(())
    })();
    if let Err(error) = result {
        let message = format!("{error:#}");
        *world.resource::<Outcome>().0.lock().unwrap() = Some(message.clone());
        world.resource_mut::<ViewState>().paused = true;
        let mut sim = world.non_send_mut::<Simulation>();
        if let Err(error) = sim.finish("failed", Some(message)) {
            eprintln!(
                "Cannot finish the failed run in {}: {error:#}",
                sim.log.path.display()
            );
        }
        world.write_message(AppExit::error());
    }
}

pub fn record_device(
    info: Option<Res<RenderAdapterInfo>>,
    window: Single<&Window>,
    mut sim: NonSendMut<Simulation>,
) {
    let Some(info) = info else {
        return;
    };
    sim.log.manifest["render_device"] = serde_json::json!({
        "name":info.name, "driver":info.driver, "driver_info":info.driver_info,
        "backend":format!("{:?}", info.backend),
        "launch_resolution":[window.physical_width(),window.physical_height()],
        "shader_compiler": if info.backend.to_str() == "dx12" {
            serde_json::to_value(reverserally_visual::shader_compiler::selected()).unwrap()
        } else { serde_json::json!({"kind":"not_applicable"}) }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::ecs::system::RunSystemOnce;
    use clap::Parser;

    #[test]
    fn follow_camera_starts_on_first_human_and_preserves_manual_selection() {
        for humans in [vec![0], vec![5], vec![2, 5], vec![]] {
            let fixture = crate::test_support::Fixture::new();
            let roster: Vec<_> = (0..6)
                .map(|slot| {
                    let mut entry = serde_json::json!({
                        "car": "test.car", "car_index": 0,
                        "controller": if humans.contains(&slot) { "human" } else { "ai" },
                    });
                    if humans.contains(&slot) {
                        entry["input_slot"] = serde_json::json!(slot);
                    } else {
                        entry["skill"] = serde_json::json!(100);
                    }
                    entry
                })
                .collect();
            std::fs::write(
                fixture.0.join("roster.json"),
                serde_json::to_vec(&roster).unwrap(),
            )
            .unwrap();
            let mut world = crate::test_support::control_input_world(&fixture);
            let expected = humans.first().copied().unwrap_or(0);
            assert_eq!(world.resource::<ViewState>().follow_player, expected);
            let checkpoint = world
                .non_send_mut::<Simulation>()
                .bridge
                .checkpoint()
                .unwrap();
            let race = serde_json::to_value(&world.non_send::<Simulation>().race).unwrap();
            world.init_resource::<Time<Real>>();
            world.init_resource::<Messages<MouseWheel>>();
            world
                .resource_mut::<reverserally_race_ui::race_ui::Flow>()
                .phase = reverserally_race_ui::race_ui::Phase::Racing;
            // C changes framing without changing the selected driver, even at the back.
            for selected in [expected, (expected + 1) % 6] {
                if selected != expected {
                    world
                        .resource_mut::<reverserally_race_ui::race_ui::Flow>()
                        .phase = reverserally_race_ui::race_ui::Phase::Briefing;
                    world.resource_mut::<ButtonInput<Key>>().press(Key::Tab);
                    frame::check_drive_after(&mut world, Duration::ZERO);
                    world.resource_mut::<ButtonInput<Key>>().reset_all();
                    world
                        .resource_mut::<reverserally_race_ui::race_ui::Flow>()
                        .phase = reverserally_race_ui::race_ui::Phase::Racing;
                }
                world.resource_mut::<Rig>().settings.mode = reverserally_core::CameraMode::Track;
                let modes: &[_] = if humans.len() > 1 {
                    &[
                        reverserally_core::CameraMode::Custom,
                        reverserally_core::CameraMode::Preset,
                        reverserally_core::CameraMode::Track,
                    ]
                } else {
                    &[
                        reverserally_core::CameraMode::Follow,
                        reverserally_core::CameraMode::Custom,
                        reverserally_core::CameraMode::Preset,
                        reverserally_core::CameraMode::Track,
                    ]
                };
                for &mode in modes {
                    world
                        .resource_mut::<ButtonInput<KeyCode>>()
                        .press(KeyCode::KeyC);
                    world.run_system_once(camera::camera_input).unwrap();
                    world.resource_mut::<ButtonInput<KeyCode>>().reset_all();
                    assert_eq!(world.resource::<Rig>().settings.mode, mode);
                    assert_eq!(world.resource::<ViewState>().follow_player, selected);
                }
            }
            if humans.len() > 1 {
                let mut args =
                    reverserally_core::Args::try_parse_from(["game", "--camera", "follow"])
                        .unwrap();
                args.preferences.camera.mode = reverserally_core::CameraMode::Follow;
                apply_options(
                    &mut world,
                    &args,
                    &std::collections::HashSet::from(["/camera/mode"]),
                );
                assert_eq!(
                    world.resource::<Rig>().settings.mode,
                    reverserally_core::CameraMode::Track
                );
                world
                    .resource_mut::<ButtonInput<KeyCode>>()
                    .press(KeyCode::Home);
                world.run_system_once(camera::camera_input).unwrap();
                assert_eq!(
                    world.resource::<Rig>().settings.mode,
                    reverserally_core::CameraMode::Track
                );
                assert_eq!(
                    args.preferences.camera.mode,
                    reverserally_core::CameraMode::Follow
                );
            }
            assert_eq!(
                world
                    .non_send_mut::<Simulation>()
                    .bridge
                    .checkpoint()
                    .unwrap(),
                checkpoint
            );
            assert_eq!(
                serde_json::to_value(&world.non_send::<Simulation>().race).unwrap(),
                race
            );
            stop(&mut world).unwrap();
        }
    }

    #[test]
    fn replay_camera_launch_shows_pose_and_preserves_recorded_world() {
        let fixture = crate::test_support::Fixture::new();
        let mut world = crate::test_support::control_input_world(&fixture);
        let viewer = {
            let mut sim = world.non_send_mut::<Simulation>();
            sim.advance(20, [[0; 4]; reverserally_core::bridge::MAX_PLAYERS])
                .unwrap();
            sim.prepare_race_replay().unwrap().recv().unwrap().unwrap()
        };
        let recorded = viewer.playback.as_ref().unwrap().reader.image.clone();
        stop(&mut world).unwrap();
        let mut args = reverserally_core::Args::try_parse_from([
            "game",
            "--watch",
            "test.rrr",
            "--replay-camera=-10.267,50,-20,45,-30,60",
            "--sound-volume",
            "0",
        ])
        .unwrap();
        args.data_dir = Some(fixture.0.clone());
        start(&mut world, viewer, &args).unwrap();
        let pose = args.replay_camera.unwrap();
        assert_eq!(
            world
                .resource::<reverserally_core::free_camera::FreeCamera>()
                .pose(),
            Some(pose)
        );
        // Paint twice: creation is deferred on the first call.
        world
            .run_system_once(reverserally_race_ui::replay_ui::paint)
            .unwrap();
        world
            .run_system_once(reverserally_race_ui::replay_ui::paint)
            .unwrap();
        let caption = world
            .query_filtered::<&Text, With<reverserally_race_ui::replay_ui::Status>>()
            .single(&world)
            .unwrap();
        assert_eq!(
            caption.lines().nth(1),
            Some("-10.27, 50.00, -20.00, 45.00, -30.00, 60.00")
        );
        world
            .resource_mut::<reverserally_core::free_camera::FreeCamera>()
            .stop();
        world
            .run_system_once(reverserally_race_ui::replay_ui::paint)
            .unwrap();
        let caption = world
            .query_filtered::<&Text, With<reverserally_race_ui::replay_ui::Status>>()
            .single(&world)
            .unwrap();
        assert_eq!(caption.lines().count(), 1);
        assert_eq!(
            world
                .non_send::<Simulation>()
                .playback
                .as_ref()
                .unwrap()
                .reader
                .image,
            recorded
        );
        stop(&mut world).unwrap();
    }
}
