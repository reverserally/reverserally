//! Session ownership, season advancement and return to the same menu window.
use super::*;
use crate::options::EditorUi as _;
use reverserally_core::hooks::{EditorHooks, RenderHooks};

#[derive(Component)]
pub struct MenuCamera;

pub use reverserally_core::menu_shared::{
    DrivingError, NextMultiplayerRace, NextRace, ReturnToHome, ReturnToMenu, Season, Session,
    idle_updates, menu_updates,
};
pub fn menu_active(world: &World) -> bool {
    !reverserally_core::render_shared::active(world)
        && reverserally_core::loading::idle(world)
        && reverserally_core::quit::inactive(world)
        && !world.contains_resource::<reverserally_core::editor_handoff::Session>()
}
#[derive(Resource)]
pub struct SessionLoad {
    pub task: reverserally_core::loading::Task<(
        reverserally_core::simulation::Simulation,
        Args,
        Option<reverserally_core::track::Asset>,
    )>,
    pub retained: Option<std::collections::HashSet<Entity>>,
    pub season: Option<Season>,
}

pub fn poll_menu_saves(
    mut menu: ResMut<Menu>,
    time: Option<Res<Time<Real>>>,
    window: Option<Single<&mut Window>>,
    mut exit: MessageWriter<AppExit>,
) {
    let flush = menu.after_save.is_some();
    menu.poll_saves(time.map_or(Duration::ZERO, |time| time.elapsed()), flush);
    if !menu.saves_pending()
        && let Some(mut window) = window
        && let Some(action) = menu.after_save.take()
    {
        input::act(action, &mut menu, &mut window, &mut exit);
    }
}

pub fn sync_options(world: &mut World) {
    // Between queued tracks the renderer is stopped, but the menu is still hidden.
    // Leave saved edits available for the next session's apply_saved_options.
    if reverserally_core::render_shared::active(world)
        || !reverserally_core::loading::idle(world)
        || !world.contains_resource::<Menu>()
    {
        return;
    }
    let preferences = world.resource_scope(|world, mut editor: Mut<crate::options::Editor>| {
        let mut menu = world.resource_mut::<Menu>();
        if editor.close_requested {
            menu.modals.options_open = false;
            editor.close_requested = false;
            menu.dirty = true;
        }
        // Creating a profile temporarily owns input. Resume the same Settings draft.
        if menu.modals.resume_keybinds && menu.modals.profile_editor.is_none() {
            menu.modals.resume_keybinds = false;
            editor.driving = default();
            menu.modals.options_open = true;
            editor.open = true;
            editor.revision += 1;
        } else if menu.modals.options_open && !editor.open {
            if let Some(args) = &menu.preferences {
                editor.sync_race_setup(args);
            }
            editor.show();
        }
        if menu.option_revision != editor.revision {
            menu.option_revision = editor.revision;
            if !editor.changed.is_empty() {
                if let Some(current) = &menu.preferences {
                    editor.preserve_race_setup(current);
                }
                menu.preferences = editor.effective.clone();
                editor.changed.clear();
                menu.dirty = true;
                return editor.effective.clone();
            }
            menu.dirty = true;
        }
        None
    });
    if let (Some(args), Some(mut preview)) = (
        preferences,
        world.get_resource_mut::<reverserally_core::preview::State>(),
    ) {
        preview.config.palette = args.preview_palette();
        preview.config.no_scenery = args.no_scenery;
        preview.config.force_object_style = args.preferences.game.force_object_style;
        preview.config.shadow_mode = args.shadow_mode;
        preview.config.terrain_filter = Some(args.terrain_filter);
        preview.config.terrain_reconstruction = args.terrain_reconstruction;
        preview.config.outside_world = args.outside_world;
        preview.config.no_boundary_wall = !args.preferences.graphics.boundary_wall;
        preview.config.scenery_cache = args
            .data_dir
            .as_ref()
            .filter(|_| args.android_app)
            .map(|root| root.join("cache/scenery"));
    }
    let request = world
        .resource_mut::<crate::options::Editor>()
        .benchmark_request
        .take();
    if let Some(cars) = request {
        let result = world.resource_mut::<Menu>().start_benchmark(cars);
        match result {
            Ok(()) => world.resource_mut::<crate::options::Editor>().close(),
            Err(error) => world
                .resource_mut::<crate::options::Editor>()
                .benchmark_error(format!("Cannot benchmark: {error:#}")),
        }
    }
}

pub fn transition(world: &mut World) {
    if world.contains_resource::<SessionLoad>() {
        poll_session_load(world);
        return;
    }
    if world.remove_resource::<ReturnToMenu>().is_some() {
        world.remove_resource::<NextMultiplayerRace>();
        if world.contains_resource::<super::request::Request>() {
            super::request::finish(world);
        } else {
            restore_menu(world);
        }
        return;
    }
    if world.contains_resource::<NextMultiplayerRace>() {
        let result = (|| -> Result<()> {
            if world.resource::<NextMultiplayerRace>().0.is_none() {
                stop_driving(world)?;
                lobby::continue_series(&mut world.resource_mut::<Menu>())?;
                world.resource_mut::<NextMultiplayerRace>().0 = Some(std::time::Instant::now());
                reverserally_core::loading::begin(world, "Preparing next series race...");
            }
            ensure!(
                world.resource::<NextMultiplayerRace>().0.unwrap().elapsed()
                    < Duration::from_secs(90),
                "Preparing next multiplayer race timed out"
            );
            let next = lobby::poll_series(&mut world.resource_mut::<Menu>())?;
            if let Some((args, season)) = next {
                world.remove_resource::<NextMultiplayerRace>();
                world.remove_resource::<Season>();
                queue_session(world, args, None, season);
                world.resource_mut::<ButtonInput<Key>>().reset_all();
            }
            Ok(())
        })();
        if let Err(error) = result {
            world.remove_resource::<NextMultiplayerRace>();
            world.resource_mut::<Menu>().lobby = None;
            load_failed(world, error, true);
        }
        return;
    }
    if world.remove_resource::<NextRace>().is_some() {
        advance_season(world);
        return;
    }
    if world.resource::<Menu>().editor_request.is_some() {
        editing::open_requested(world);
        return;
    }
    let Some(args) = world.resource_mut::<Menu>().pending.take() else {
        return;
    };
    let season = world.resource_mut::<Menu>().pending_season.take();
    reverserally_core::render_warmup::stop(world);
    let mut query = world.query::<Entity>();
    let retained = query.iter(world).collect();
    queue_session(world, args, Some(retained), season);
}

pub fn queue_session(
    world: &mut World,
    mut args: Args,
    retained: Option<std::collections::HashSet<Entity>>,
    season: Option<Season>,
) {
    let progress = args
        .multiplayer_join()
        .then(reverserally_net::lan::private::Progress::default);
    args.join_progress = progress.clone();
    let label = if args.watch.is_some() {
        "Opening replay..."
    } else {
        "Preparing track and drivers..."
    };
    let skill_capture = season
        .as_ref()
        .or_else(|| world.get_resource::<Season>())
        .and_then(|season| season.saved.as_ref())
        .map(|saved| (saved.path.clone(), saved.config.clone()));
    let track_validation = season
        .as_ref()
        .and_then(|season| season.saved.as_ref())
        .map(|saved| saved.config.clone());
    match reverserally_core::loading::Task::spawn(move || {
        if let Some(config) = &track_validation {
            launch::validate_season_tracks(&args, config)?;
        }
        let prepared = reverserally_core::prepare_session(args)?;
        if let Some((path, mut config)) = skill_capture {
            capture_baseline(
                &mut config.ai_skill_assignments,
                prepared.1.ai_skill_assignment.as_ref(),
            );
            let persisted = reverserally_core::seasons::SavedSeason::read(&path)?;
            if persisted.ai_skill_assignments != config.ai_skill_assignments {
                config.write(&path, false)?;
            }
        }
        Ok(prepared)
    }) {
        Ok(task) => {
            reverserally_core::loading::begin(world, label);
            if let Some(progress) = progress {
                reverserally_core::loading::joining(world, progress);
            }
            world.insert_resource(SessionLoad {
                task,
                retained,
                season,
            });
        }
        Err(error) => load_failed(world, error, retained.is_none()),
    }
}

/// Replace the round's still-unresolved adaptive assignment with the baseline
/// its first session chose from lap evidence, and qualifying's with the one
/// the race after it chose again. Seeds identify the round.
fn capture_baseline(
    assignments: &mut [Option<reverserally_engine::ai_skills::Assignment>],
    resolved: Option<&reverserally_engine::ai_skills::Assignment>,
) {
    let Some(resolved) = resolved.filter(|assignment| !assignment.pending()) else {
        return;
    };
    for assignment in assignments.iter_mut().flatten() {
        if (assignment.pending() || assignment.after_qualifying() && !resolved.after_qualifying())
            && assignment.seed == resolved.seed
        {
            *assignment = resolved.clone();
        }
    }
}

pub fn poll_session_load(world: &mut World) {
    if reverserally_core::loading::join_cancelled(world) {
        let loading = world.remove_resource::<SessionLoad>().unwrap();
        load_failed(
            world,
            anyhow::anyhow!("Joining cancelled"),
            loading.retained.is_none(),
        );
        return;
    }
    if !reverserally_core::loading::presented(world) {
        return;
    }
    let Some(result) = world.resource::<SessionLoad>().task.poll() else {
        return;
    };
    let loading = world.remove_resource::<SessionLoad>().unwrap();
    let continuing = loading.retained.is_none();
    let mut resolved = None;
    let result = result.and_then(|(mut sim, args, track)| {
        resolved = args.ai_skill_assignment.clone();
        // Queued rounds (including qualifying -> race) reuse the launch roster.
        // A paused edit updated the permanent profile and its menu copy.
        if continuing
            && sim.network.is_none()
            && sim.playback.is_none()
            && sim.script.is_none()
            && let Some(menu) = world.get_resource::<Menu>()
        {
            for (i, driver) in sim.log.launch.metadata.roster.iter().enumerate() {
                if !driver.is_ai()
                    && let Some(id) = &driver.profile_id
                    && let Some(profile) = menu
                        .drivers
                        .iter()
                        .find(|p| p.id == *id && p.controller == "human")
                {
                    sim.bridge.bindings[sim.bridge.input_slots[i]].clone_from(&profile.bindings);
                    sim.bridge.recovery_bindings[i].clone_from(&profile.recovery_binding);
                }
            }
        }
        sim.set_result_season(
            loading
                .season
                .as_ref()
                .or_else(|| world.get_resource::<Season>()),
        );
        (RenderHooks::get(world).start_prepared)(world, sim, &args, track)
    });
    match result {
        Ok(()) => {
            if let Some(season) = loading.season {
                world.insert_resource(season);
            }
            if let Some(mut season) = world.get_resource_mut::<Season>() {
                let season = &mut *season;
                capture_baseline(
                    std::slice::from_mut(&mut season.args.ai_skill_assignment),
                    resolved.as_ref(),
                );
                if let Some(saved) = &mut season.saved {
                    capture_baseline(&mut saved.config.ai_skill_assignments, resolved.as_ref());
                }
            }
            if let Some(retained) = loading.retained {
                world.insert_resource(Session(retained));
            }
            let mut query = world.query_filtered::<Entity, Or<(With<Page>, With<MenuCamera>)>>();
            let entities: Vec<_> = query.iter(world).collect();
            despawn_scene(world, entities);
            if let Some(editor) = EditorHooks::get(world)
                && (editor.suspended)(world)
            {
                (editor.driving)(world);
            }
            world.resource_mut::<ButtonInput<Key>>().reset_all();
            reverserally_core::loading::scene_ready(world);
        }
        Err(error) => {
            if let Some(retained) = loading.retained {
                world.insert_resource(Session(retained));
            }
            load_failed(world, error, continuing);
        }
    }
}

pub fn load_failed(world: &mut World, error: anyhow::Error, continuing: bool) {
    if let Some(editor) = EditorHooks::get(world)
        && (editor.suspended)(world)
    {
        reverserally_core::loading::clear(world);
        let stopped = if world.contains_resource::<Session>() {
            let stopped = stop_driving(world);
            world.remove_resource::<Session>();
            stopped
        } else {
            Ok(())
        };
        let mut message = format!("Cannot start the test drive: {error:#}");
        if let Err(error) = stopped {
            message.push_str(&format!("\n{error:#}"));
        }
        (editor.resume)(world, Some(message));
        return;
    }
    if world.contains_resource::<super::request::Request>() {
        super::request::fail(world, format!("Cannot start the race: {error:#}"));
        return;
    }
    // Laps alone that never started do not start the race either.
    world.resource_mut::<Menu>().levels.race_after = false;
    reverserally_core::loading::clear(world);
    if world.contains_resource::<Session>() {
        restore_menu(world);
    }
    world.insert_resource(idle_updates());
    let mut menu = world.resource_mut::<Menu>();
    lobby::returned(&mut menu);
    let context = if continuing {
        "Cannot continue season"
    } else {
        "Cannot start driving"
    };
    menu.report_error(format!("{context}: {error:#}"));
    menu.dirty = true;
}

pub fn stop_driving(world: &mut World) -> Result<()> {
    // Bevy stores resources on entities too. Only ordinary scene entities belong
    // to this cleanup, and the list must be captured before removing resources.
    let mut query = world
        .query_filtered::<(Entity, Option<&ChildOf>), Without<bevy::ecs::resource::IsResource>>();
    let retained = &world.resource::<Session>().0;
    let entities: Vec<_> = query
        .iter(world)
        .filter(|(entity, parent)| {
            !retained.contains(entity)
                && parent.is_none_or(|parent| retained.contains(&parent.parent()))
        })
        .map(|(entity, _)| entity)
        .collect();
    super::request::capture(world);
    let result = if reverserally_core::render_shared::active(world) {
        (RenderHooks::get(world).stop)(world)
    } else {
        Ok(())
    };
    despawn_scene(world, entities);
    result
}

pub fn advance_season(world: &mut World) {
    let result = (|| -> Result<()> {
        stop_driving(world)?;
        let mut args = world.resource::<Season>().args.clone();
        if let Some(editor) = world.get_resource::<crate::options::Editor>() {
            editor.apply_session_options(&mut args);
        }
        let mut season = world.resource_mut::<Season>();
        let same_round = season.qualifying();
        let track = if same_round {
            season
                .args
                .track
                .clone()
                .context("Missing qualifying track")?
        } else {
            season.tracks.pop_front().context("No next race selected")?
        };
        if !same_round && let Some(points) = season.round_points.take() {
            for (total, earned) in season.points.iter_mut().zip(points) {
                *total += earned;
            }
        }
        if !same_round {
            season.race += 1;
        }
        args.track = Some(track);
        let round = season.race - 1;
        if let Some(saved) = &mut season.saved {
            configure_round_args(&mut args, &saved.config, round);
            let source = args.roster.clone().context("Missing season roster")?;
            let mut entries: Vec<serde_json::Value> = serde_json::from_slice(
                &reverserally_engine::assets::records::read_bounded(&source, 65536)?,
            )?;
            if saved.config.ai_skill_assignments[round].is_none() {
                let mut config = saved.config.clone();
                config.ai_skill_assignments[round] = Some(config.assignment(
                    round,
                    &super::skill_roster(&entries)?,
                    &args.preferences.game,
                )?);
                saved.config = config;
            }
            args.ai_skill_assignment = saved
                .config
                .session_assignment(round, args.qualifying.is_some())?;
            apply_starting_grid(&mut entries, &saved.config.starting_grid(round))?;
            let path =
                source.with_file_name(format!("season-round-{:04}-{}.json", round + 1, stamp()));
            let file = fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&path)?;
            serde_json::to_writer_pretty(file, &entries)?;
            args.roster = Some(path);
            let settings =
                source.with_file_name(format!("season-settings-{:04}-{}.json", round + 1, stamp()));
            let file = fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&settings)?;
            serde_json::to_writer_pretty(file, &args.preferences)?;
            args.settings_file = Some(settings);
        }
        if let Some(output) = &season.args.out {
            args.out = Some(output.join(format!(
                "{}-{:04}",
                if args.qualifying.is_some() {
                    "qualifying"
                } else {
                    "race"
                },
                season.race
            )));
        }
        if let Some(record) = &season.args.record {
            let stem = record.file_stem().unwrap_or_default().to_string_lossy();
            args.record = Some(record.with_file_name(format!(
                "{stem}-{}-{:04}-{}.rrr",
                if args.qualifying.is_some() {
                    "qualifying"
                } else {
                    "race"
                },
                season.race,
                stamp()
            )));
        }
        args.screenshot = None;
        // Keep the current stage for repeats and qualifying -> race transitions.
        season.args.qualifying = args.qualifying;
        season.args.hotlap = args.hotlap;
        season.args.laps = args.laps;
        season.args.minutes = args.minutes;
        season.args.kilometers = args.kilometers;
        season.args.reverse_track = args.reverse_track;
        season.args.preferences = args.preferences.clone();
        season.args.settings_file = args.settings_file.clone();
        season.args.track = args.track.clone();
        season.args.roster = args.roster.clone();
        season.args.ai_skill_assignment = args.ai_skill_assignment.clone();
        queue_session(world, args, None, None);
        world.resource_mut::<ButtonInput<Key>>().reset_all();
        Ok(())
    })();
    if let Err(error) = result {
        restore_menu(world);
        let mut menu = world.resource_mut::<Menu>();
        menu.report_error(format!("Cannot continue season: {error:#}"));
        menu.dirty = true;
    }
}

pub fn restore_menu(world: &mut World) {
    let home = world.remove_resource::<ReturnToHome>().is_some();
    reverserally_core::loading::clear(world);
    let result = stop_driving(world);
    world.remove_resource::<Session>();
    world.remove_resource::<Season>();
    world.remove_resource::<NextRace>();
    world.remove_resource::<NextMultiplayerRace>();
    if let Some(editor) = EditorHooks::get(world)
        && (editor.suspended)(world)
    {
        // A test drive returns to the editor, never to the menu.
        world.remove_resource::<reverserally_core::benchmark::Summary>();
        let error = match (world.remove_resource::<DrivingError>(), result) {
            (Some(error), _) => Some(format!("Test drive failed: {}", error.0)),
            (None, Ok(())) => None,
            (None, Err(error)) => Some(format!("Test drive failed: {error:#}")),
        };
        (editor.resume)(world, error);
        return;
    }
    let mut cameras = world.query_filtered::<Entity, With<MenuCamera>>();
    if cameras.iter(world).next().is_none() {
        world.spawn((Camera2d, Msaa::Off, IsDefaultUiCamera, MenuCamera));
    }
    world.insert_resource(ClearColor(PAPER));
    world.insert_resource(bevy::light::DirectionalLightShadowMap { size: 2048 });
    world.insert_resource(GlobalAmbientLight {
        color: Color::srgb(0.80, 0.89, 1.0),
        brightness: 450.,
        ..default()
    });
    world.insert_resource(idle_updates());
    world.resource_mut::<ButtonInput<Key>>().reset_all();
    let mut windows = world.query::<&mut Window>();
    for mut window in windows.iter_mut(world) {
        window.present_mode = PresentMode::AutoVsync;
    }
    let driving_error = world.remove_resource::<DrivingError>();
    let benchmark = world.remove_resource::<reverserally_core::benchmark::Summary>();
    let mut menu = world.resource_mut::<Menu>();
    // The session may have added laps.
    menu.levels.forget();
    if home {
        setup::navigate(&mut menu, setup::Screen::Home);
    }
    lobby::returned(&mut menu);
    // A round may have added results or moved its season to seasons/finished.
    if menu.screen == setup::Screen::Seasons {
        season_editor::hub::refresh(&mut menu);
    }
    let reload = menu.reload_profiles();
    if let Some(summary) = benchmark {
        menu.notify("Benchmark results", summary.0);
    }
    match (driving_error, result) {
        (Some(error), _) => menu.report_error(format!("Drive failed: {}", error.0)),
        (None, Ok(())) => (),
        (None, Err(error)) => menu.report_error(format!("Drive failed: {error:#}")),
    }
    if let Err(e) = reload {
        menu.report_error(format!("Cannot reload profiles: {e:#}"));
    }
    // Laps alone interrupted a race start: the race follows them.
    if std::mem::take(&mut menu.levels.race_after)
        && !home
        && menu.modals.notices.is_empty()
        && let Err(error) = menu.before_driving(Menu::start)
    {
        menu.report_error(format!(
            "Cannot start driving: {error:#}\n\nCorrect the problem and press Start again."
        ));
    }
    menu.dirty = true;
}

pub fn despawn_scene(world: &mut World, roots: Vec<Entity>) {
    for entity in roots {
        if world.get_entity(entity).is_ok() {
            world.despawn(entity);
        }
    }
}
