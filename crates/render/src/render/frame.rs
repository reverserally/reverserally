//! Frame pacing, input, pause/replay transitions and fixed-tick session driving.
use super::*;
use anyhow::Context;
use reverserally_core::input::ShortcutInput;
use reverserally_core::loading::Ready;
use reverserally_core::simulation::{Recording, RunMode};

pub fn leave(commands: &mut Commands, exit: &mut MessageWriter<AppExit>, has_menu: bool) {
    if has_menu {
        commands.insert_resource(reverserally_core::menu_shared::ReturnToMenu);
    } else {
        exit.write(AppExit::Success);
    }
}

fn leave_requested(commands: &mut Commands, exit: &mut MessageWriter<AppExit>, has_menu: bool) {
    if has_menu {
        leave(commands, exit, true);
    } else {
        reverserally_core::quit::request(commands);
    }
}

/// Keep the replay paused at each pose through rendering and GPU readback.
/// Several requested ticks can share the last frame of a short recording.
fn capture_replay(
    sim: &mut Simulation,
    view: &mut ViewState,
    pipelines: &Ready,
    commands: &mut Commands,
) -> Result<bool> {
    view.paused = true;
    if !view.screenshots_saving.is_empty() {
        if !view.screenshots_saving.iter().all(|file| file.is_file()) {
            if view
                .screenshot_started
                .is_some_and(|t| t.elapsed() > Duration::from_secs(10))
            {
                bail!("Replay screenshot was not saved");
            }
            return Ok(false);
        }
        view.screenshots_saving.clear();
        view.screenshot_started = None;
    }
    let Some(tick) = view.next_screenshot_tick() else {
        return Ok(true);
    };
    let end = sim.playback.as_ref().unwrap().reader.ticks;
    let Some(started) = view.screenshot_started else {
        sim.seek_replay(tick.min(end))?;
        pipelines.reset();
        view.screenshot_started = Some(Instant::now());
        return Ok(false);
    };
    // Allow extraction of the new scene and compilation of any new effects.
    if pipelines.idle_frames() < 8 {
        if started.elapsed() > Duration::from_secs(30) {
            bail!("Replay screenshot pipelines did not become ready at tick {tick}");
        }
        return Ok(false);
    }
    let mut capture = commands.spawn(Screenshot::primary_window());
    for path in view.take_due_screenshots(sim.bridge.tick, sim.bridge.tick == end) {
        capture.observe(save_to_disk(path));
    }
    Ok(false)
}

#[derive(bevy::ecs::system::SystemParam)]
pub struct Presentation<'w> {
    pub pipelines: Option<Res<'w, Ready>>,
    pub physical_keys: Res<'w, ButtonInput<KeyCode>>,
    pub gamepads: Option<Res<'w, reverserally_visual::gamepad::Gamepads>>,
    #[cfg(feature = "android-spike")]
    pub touch: Option<Res<'w, reverserally_race_ui::android::touch::Controls>>,
    pub car_hud: Res<'w, reverserally_race_ui::hud::floating::Preferences>,
    pub view: ResMut<'w, ViewState>,
    pub flow: ResMut<'w, reverserally_race_ui::race_ui::Flow>,
    pub menu_session: Option<Res<'w, reverserally_core::menu_shared::Session>>,
    pub season: Option<ResMut<'w, reverserally_core::menu_shared::Season>>,
    pub options: Option<ResMut<'w, reverserally_core::options_state::Editor>>,
    pub replay_controls: ResMut<'w, reverserally_race_ui::replay_ui::Controls>,
    pub clouds: ResMut<'w, reverserally_core::particle_render::CloudHistory>,
    pub benchmark: Option<ResMut<'w, reverserally_core::benchmark::Run>>,
    pub diagnostics: Option<Res<'w, bevy::diagnostic::DiagnosticsStore>>,
    pub custom: Option<Res<'w, reverserally_core::custom_camera::CustomCamera>>,
    pub test_elapsed: Option<Res<'w, TestElapsed>>,
    pub quit: Option<ResMut<'w, reverserally_core::quit::Prompt>>,
    pub skill_estimate: Option<Res<'w, reverserally_race_ui::skill_estimate::Estimate>>,
}

pub fn check_drive(world: &mut World) {
    use bevy::ecs::system::RunSystemOnce;
    world.run_system_once(drive).unwrap();
}

pub fn check_drive_after(world: &mut World, elapsed: Duration) {
    let mut view = world.resource_mut::<ViewState>();
    view.last_frame = Instant::now() - elapsed;
    view.frame_period = Duration::ZERO;
    view.frames = 20;
    world.insert_resource(TestElapsed(elapsed));
    check_drive(world);
    world.remove_resource::<TestElapsed>();
}

#[derive(Resource)]
pub struct TestElapsed(Duration);

pub fn drive(
    mut commands: Commands,
    mut sim: NonSendMut<Simulation>,
    presentation: Presentation,
    mut keys: ResMut<ButtonInput<Key>>,
    window: Single<&Window>,
    mut closes: MessageReader<WindowCloseRequested>,
    mut exit: MessageWriter<AppExit>,
) {
    let Presentation {
        pipelines,
        physical_keys,
        gamepads,
        #[cfg(feature = "android-spike")]
        touch,
        car_hud,
        mut view,
        mut flow,
        menu_session,
        mut season,
        mut options,
        mut replay_controls,
        mut clouds,
        benchmark,
        diagnostics,
        custom,
        test_elapsed,
        mut quit,
        skill_estimate,
    } = presentation;
    let hotkeys = reverserally_core::input::shortcuts(options.as_deref());
    let resolved_keys = hotkeys.physical(&physical_keys);
    let elapsed = view.last_frame.elapsed();
    if elapsed < view.frame_period {
        // Windows sleeps can overshoot by a fraction of a millisecond. Leave a
        // short bounded spin tail, otherwise a requested 144 cap runs near 138.
        // Android's hrtimer sleeps more accurately, though CFS wakeups can still
        // jitter by ~150 us; a 300 us tail holds 60 FPS pacing while saving heat.
        let remaining = view.frame_period - elapsed;
        let tail = if cfg!(target_os = "android") {
            Duration::from_micros(300)
        } else {
            Duration::from_micros(750)
        };
        if remaining > tail {
            std::thread::sleep(remaining - tail);
        }
        while view.last_frame.elapsed() < view.frame_period {
            std::hint::spin_loop();
        }
    }
    let now = Instant::now();
    #[cfg(target_os = "android")]
    reverserally_visual::graphics_plugins::android_perf::begin_frame_work();
    let elapsed = now.duration_since(view.last_frame).as_secs_f64();
    let elapsed = test_elapsed.map_or(elapsed, |elapsed| elapsed.0.as_secs_f64());
    view.last_frame = now;
    view.frame_ms = elapsed * 1000.0;
    if view.frames > 0 {
        view.fps_history.sample(elapsed);
    }
    view.frames += 1;
    let results_ready = flow.results_ready(elapsed);
    if !results_ready
        && matches!(
            flow.action,
            Some(reverserally_race_ui::race_ui::Action::Continue)
        )
    {
        flow.action = None;
    }
    #[cfg(feature = "ai-profile")]
    if reverserally_engine::ai_profile::enabled() {
        sim.log.manifest["profile_physical_resolution"] =
            serde_json::json!([window.physical_width(), window.physical_height()]);
    }
    sim.poll_result_history();
    if let Some(pads) = gamepads.as_deref() {
        view.input
            .clear_disconnected(pads, &sim.bridge.bindings, &sim.bridge.recovery_bindings);
    }
    if sim.network.is_some() {
        let mut network = sim.network.take().unwrap();
        if gamepads
            .as_ref()
            .is_some_and(|pads| pads.disconnected("Pad1:South"))
        {
            network.clear_live_input();
        }
        let menu_was_paused = flow.phase == reverserally_race_ui::race_ui::Phase::Paused;
        // A driver left the lobby before the countdown: everyone goes back.
        if menu_session.is_some() && network.start_cancelled() {
            match network.return_to_lobby() {
                Ok(()) => super::frame::leave(&mut commands, &mut exit, true),
                Err(error) => network.fail(error),
            }
            sim.network = Some(network);
            keys.reset_all();
            return;
        }
        if let Some(season) = season.as_deref_mut()
            && !season.result_recorded()
            && network.results_delivered()
            && let Some(race) = &sim.race
            && race.complete()
        {
            if let Err(error) = season.record_result(race) {
                network.fail(error);
            } else if !season.has_next_race() {
                flow.results_page = reverserally_race_ui::race_ui::ResultsPage::Season;
            }
        }
        if let Some(season) = season.as_deref()
            && season.has_next_race()
            && season.result_recorded()
            && network.results_delivered()
            && network.error.is_none()
            && menu_session.is_some()
        {
            let points = (0..sim.current.count)
                .map(|i| season.total_points(i))
                .collect();
            match network.continue_series(points) {
                Ok(()) => {
                    commands.insert_resource(
                        reverserally_core::menu_shared::NextMultiplayerRace::default(),
                    );
                }
                Err(error) => network.fail(error),
            }
            sim.network = Some(network);
            keys.reset_all();
            return;
        }
        if matches!(
            flow.action,
            Some(reverserally_race_ui::race_ui::Action::RaceResults)
        ) {
            flow.results_page = reverserally_race_ui::race_ui::ResultsPage::Race;
        }
        let enter =
            window.focused && !network.paused && results_ready && keys.just_pressed(Key::Enter);
        let continue_race = enter
            || matches!(
                flow.action,
                Some(reverserally_race_ui::race_ui::Action::Continue)
            );
        if menu_session.is_some()
            && network.has_retained_lobby()
            && network.phase == reverserally_net::lan::Phase::Results
            && continue_race
        {
            flow.action = None;
            if network.results_delivered() && network.error.is_none() {
                match network.return_to_lobby() {
                    Ok(()) => super::frame::leave(&mut commands, &mut exit, true),
                    Err(error) => network.fail(error),
                }
            }
            sim.network = Some(network);
            keys.reset_all();
            return;
        }
        let options_open = options.as_ref().is_some_and(|e| e.open);
        let escape = window.focused && keys.just_pressed(Key::Escape) && !options_open;
        if escape && network.error.is_none() {
            network.paused = !network.paused;
        }
        if matches!(
            flow.action,
            Some(reverserally_race_ui::race_ui::Action::Resume)
        ) {
            network.paused = false;
        }
        if matches!(
            flow.action,
            Some(reverserally_race_ui::race_ui::Action::Options)
        ) && let Some(editor) = &mut options
        {
            editor.show();
            network.paused = true;
        }
        let leave = (escape && network.error.is_some())
            || matches!(
                flow.action,
                Some(
                    reverserally_race_ui::race_ui::Action::Continue
                        | reverserally_race_ui::race_ui::Action::Leave
                        | reverserally_race_ui::race_ui::Action::RequestLeave
                )
            )
            || (enter && network.phase == reverserally_net::lan::Phase::Results);
        flow.action = None;
        if leave || closes.read().next().is_some() {
            network.leave();
            sim.network = Some(network);
            super::frame::leave(&mut commands, &mut exit, menu_session.is_some());
            keys.reset_all();
            return;
        }
        let controls = if window.focused {
            network.local_controls(&physical_keys, gamepads.as_deref())
        } else {
            [0; 4]
        };
        let network_started = network.profile_start();
        if network.error.is_none()
            && let Err(error) = network.update(&mut sim, elapsed, controls, window.focused)
        {
            network.fail(error);
            if let Err(error) = sim.finish("interrupted", network.error.clone()) {
                eprintln!(
                    "Cannot finish the interrupted run in {}: {error:#}",
                    sim.log.path.display()
                );
            }
        }
        // A per-frame diagnostic trace; a lost line must not stop or flood the race.
        let _ = network.trace_frame(
            &sim,
            elapsed,
            network_started,
            view.fps_target,
            [window.physical_width(), window.physical_height()],
        );
        flow.lan_phase(network.phase, network.countdown_ms);
        if network.paused {
            if !menu_was_paused {
                flow.pause();
            }
            flow.phase = reverserally_race_ui::race_ui::Phase::Paused;
        }
        view.paused =
            network.error.is_some() || network.phase != reverserally_net::lan::Phase::Racing;
        if let Some(slot) = network.slot() {
            view.follow_player = slot;
        }
        view.debug_controls = false;
        view.input.clear();
        if view.captures() {
            let delivered = network.results_delivered();
            for path in view.take_due_screenshots(sim.bridge.tick, delivered) {
                commands
                    .spawn(Screenshot::primary_window())
                    .observe(save_to_disk(path));
            }
            if (delivered && view.screenshots_saved()) || network.error.is_some() {
                exit.write(AppExit::Success);
            }
        }
        sim.network = Some(network);
        keys.reset_all();
        return;
    }
    if !view.attended(&window) || flow.phase != reverserally_race_ui::race_ui::Phase::Racing {
        flow.race_skip = None;
    }
    if let Some(prompt) = &mut quit {
        if prompt.blocking() {
            prompt.prior_paused.get_or_insert(view.paused);
            view.paused = true;
            view.input.clear();
            sim.clock.clear();
            flow.action = None;
            keys.reset_all();
            closes.clear();
            return;
        }
        if let Some(paused) = prompt.prior_paused.take() {
            view.paused = paused;
        }
    }
    let mut action = flow.action.take();
    if let Some(mut benchmark) = benchmark {
        if benchmark.done {
            return;
        }
        #[cfg(feature = "ai-profile")]
        if view.frames > 10 {
            reverserally_engine::ai_profile::frame(sim.current.source_tick, view.frame_ms);
        }
        let closed = closes.read().next().is_some();
        let reason = if let Some(reason) = benchmark.build_interruption() {
            Some(reason)
        } else if closed {
            Some("window_closed")
        } else if keys.just_pressed(Key::Escape) {
            Some("cancelled")
        } else if view.frames > 10 && !window.focused {
            Some("focus_lost")
        } else if view.frames > 10
            && !benchmark.accepts_resolution([window.physical_width(), window.physical_height()])
        {
            Some("resolution_changed")
        } else {
            None
        };
        let cancelled = reason.is_some();
        if let Some(reason) = reason {
            sim.log.manifest["benchmark_interruption_reason"] = serde_json::json!(reason);
        }
        let result = (|| -> Result<()> {
            if let Some(diagnostics) = diagnostics.as_deref() {
                benchmark.collect_pass_timings(diagnostics);
            }
            let completed = if cancelled || view.frames <= 10 {
                false
            } else if flow.blocking() {
                if flow.update_inputs(
                    elapsed,
                    true,
                    true,
                    [[0; 4]; reverserally_core::bridge::MAX_PLAYERS],
                ) {
                    sim.arm_start([0; reverserally_core::bridge::MAX_PLAYERS]);
                    sim.clock.clear();
                }
                false
            } else {
                let count = sim.clock.add(elapsed, false);
                {
                    #[cfg(feature = "ai-profile")]
                    let _profile = reverserally_engine::ai_profile::CpuScope::new("live_advance");
                    sim.advance_realtime(count, [[0; 4]; reverserally_core::bridge::MAX_PLAYERS])?;
                }
                benchmark.sample(
                    elapsed,
                    sim.bridge.tick,
                    sim.clock.discarded_seconds,
                    sim.current.released_at[..sim.current.count]
                        .iter()
                        .all(Option::is_some),
                )
            };
            if cancelled || completed {
                let status = if cancelled {
                    "interrupted"
                } else {
                    "completed"
                };
                let summary = benchmark.finish(&mut sim, &window, status)?;
                commands.insert_resource(reverserally_core::benchmark::Summary(summary));
                if closed {
                    exit.write(AppExit::Success);
                } else {
                    leave(&mut commands, &mut exit, menu_session.is_some());
                }
            }
            Ok(())
        })();
        keys.reset_all();
        if let Err(error) = result {
            benchmark.done = true;
            let message = format!("Benchmark failed: {error:#}");
            sim.log.manifest["benchmark_error"] = serde_json::json!(message);
            if let Err(error) = benchmark.finish(&mut sim, &window, "failed") {
                eprintln!("Cannot write the failed benchmark report: {error:#}");
            }
            if let Err(error) = sim.finish("failed", Some(message.clone())) {
                eprintln!(
                    "Cannot finish the failed run in {}: {error:#}",
                    sim.log.path.display()
                );
            }
            sim.failed = true;
            commands.insert_resource(reverserally_core::benchmark::Summary(message));
            leave(&mut commands, &mut exit, menu_session.is_some());
        }
        return;
    }
    if closes.read().next().is_some() {
        reverserally_core::quit::request(&mut commands);
        view.input.clear();
        sim.clock.clear();
        keys.reset_all();
        return;
    }
    if custom.as_ref().is_some_and(|c| c.editing()) {
        view.paused = true;
        view.input.clear();
        keys.reset_all();
        sim.clock.clear();
        return;
    }
    // The standings over the results take every press until Back closes
    // them: steering cannot turn the results page under them.
    if flow.phase == reverserally_race_ui::race_ui::Phase::Results && flow.standings.is_some() {
        view.input.clear();
        keys.reset_all();
        sim.clock.clear();
        return;
    }
    let confirmation_request = match action {
        Some(reverserally_race_ui::race_ui::Action::RequestRestart)
            if flow.phase == reverserally_race_ui::race_ui::Phase::Paused
                && !sim.rewind_resume_pending() =>
        {
            Some(reverserally_race_ui::race_ui::Action::Restart)
        }
        Some(reverserally_race_ui::race_ui::Action::RequestLeave)
            if flow.phase == reverserally_race_ui::race_ui::Phase::Paused =>
        {
            Some(reverserally_race_ui::race_ui::Action::EndSession)
        }
        Some(reverserally_race_ui::race_ui::Action::RequestEndSeason)
            if flow.phase == reverserally_race_ui::race_ui::Phase::Paused =>
        {
            Some(reverserally_race_ui::race_ui::Action::EndSeason)
        }
        Some(reverserally_race_ui::race_ui::Action::RequestEndSession)
            if sim.race.as_ref().is_some_and(|race| race.qualifying)
                && matches!(
                    flow.phase,
                    reverserally_race_ui::race_ui::Phase::Briefing
                        | reverserally_race_ui::race_ui::Phase::Paused
                )
                && !sim.rewind_resume_pending() =>
        {
            Some(reverserally_race_ui::race_ui::Action::EndSession)
        }
        _ => None,
    };
    if sim.playback.is_none() && (flow.confirmation.is_some() || confirmation_request.is_some()) {
        if window.focused
            && flow.confirmation.is_some()
            && matches!(
                action,
                Some(reverserally_race_ui::race_ui::Action::ConfirmDecision)
            )
        {
            action = flow.confirmation.take();
            if matches!(action, Some(reverserally_race_ui::race_ui::Action::Leave)) {
                keys.reset_all();
                view.input.clear();
                leave(&mut commands, &mut exit, menu_session.is_some());
                return;
            }
        } else {
            if window.focused {
                if let Some(request) = confirmation_request {
                    flow.confirmation = Some(request);
                } else if matches!(
                    action,
                    Some(reverserally_race_ui::race_ui::Action::CancelDecision)
                ) || keys.just_pressed(Key::Escape)
                {
                    flow.confirmation = None;
                }
            }
            view.paused = true;
            sim.clock.clear();
            view.input.clear();
            keys.reset_all();
            return;
        }
        keys.reset_all();
        view.input.clear();
    }
    if sim.playback.is_none()
        && (matches!(
            action,
            Some(reverserally_race_ui::race_ui::Action::EndSeason)
        ) || (matches!(
            action,
            Some(reverserally_race_ui::race_ui::Action::EndSession)
        ) && !sim.race.as_ref().is_some_and(|race| race.qualifying)
            && !season.as_ref().is_some_and(|season| season.has_next_race())))
    {
        commands.insert_resource(reverserally_core::menu_shared::ReturnToHome);
        leave(&mut commands, &mut exit, menu_session.is_some());
        return;
    }
    let shift =
        resolved_keys.pressed(KeyCode::ShiftLeft) || resolved_keys.pressed(KeyCode::ShiftRight);
    let control_held = view.debug_controls
        && window.focused
        && resolved_keys.pressed(KeyCode::F12)
        && !keys.just_pressed(Key::Escape);
    if sim.debug_control_active() {
        view.input.clear();
        sim.clock.clear();
        if !control_held {
            if let Err(error) = sim.end_debug_control() {
                sim.debug_error = Some(format!("Cannot resume debug edit: {error:#}"));
            }
            view.paused = view.debug_control_was_paused
                || flow.phase == reverserally_race_ui::race_ui::Phase::Paused;
            *clouds = Default::default();
            for trail in &mut sim.trails {
                trail.clear();
            }
            if !keys.just_pressed(Key::Escape) {
                if window.focused && !view.paused {
                    // Discard edit-mode taps, but accept driving keys still held.
                    view.input = PlayersInput::default();
                }
                keys.reset_all();
                return;
            }
        } else {
            if keys.just_pressed(Key::Tab) {
                view.follow_player =
                    next_camera_driver(&sim, view.follow_player, keys.pressed(Key::Shift));
            }
            let axis = |negative, positive| {
                (i32::from(resolved_keys.pressed(positive))
                    - i32::from(resolved_keys.pressed(negative))) as f32
            };
            let time = elapsed.min(0.1) as f32;
            let move_rate = time * if shift { 60. } else { 15. };
            let delta = [
                axis(KeyCode::ArrowLeft, KeyCode::ArrowRight) * move_rate,
                axis(KeyCode::PageDown, KeyCode::PageUp) * move_rate,
                axis(KeyCode::ArrowDown, KeyCode::ArrowUp) * move_rate,
            ];
            let rotation = [
                axis(KeyCode::KeyW, KeyCode::KeyS) * time,
                axis(KeyCode::KeyA, KeyCode::KeyD) * time,
            ];
            let speed_change = (i32::from(
                resolved_keys.pressed(KeyCode::Equal) || resolved_keys.pressed(KeyCode::NumpadAdd),
            ) - i32::from(
                resolved_keys.pressed(KeyCode::Minus)
                    || resolved_keys.pressed(KeyCode::NumpadSubtract),
            )) as f32
                * time
                * 10.;
            if delta != [0.; 3] || rotation != [0.; 2] || speed_change != 0. {
                let result = (|| -> Result<()> {
                    let speed = if speed_change != 0. {
                        Some(sim.debug_car_speed(view.follow_player)? + speed_change)
                    } else {
                        None
                    };
                    sim.edit_debug_car(view.follow_player, delta, rotation, speed)
                })();
                if let Err(error) = result {
                    sim.debug_error = Some(format!("Cannot edit car: {error:#}"));
                }
            }
            keys.reset_all();
            return;
        }
    } else if view.debug_controls
        && control_held
        && sim.playback.is_none()
        && !sim.rewinding()
        && !sim.rewind_resume_pending()
        && sim.script.is_none()
        && !sim.failed
        && !sim.finished
        && flow.phase == reverserally_race_ui::race_ui::Phase::Racing
    {
        if let Err(error) = sim.begin_debug_control() {
            sim.debug_error = Some(format!("Cannot enter debug control: {error:#}"));
        } else {
            view.debug_control_was_paused = view.paused;
            view.paused = true;
            view.input.clear();
            keys.reset_all();
            sim.clock.clear();
            return;
        }
    }
    if view.debug_controls
        && window.focused
        && keys.just_pressed(Key::Space)
        && sim.playback.is_none()
        && !sim.rewinding()
        && sim.script.is_none()
        && !sim.failed
        && !sim.finished
        && matches!(
            flow.phase,
            reverserally_race_ui::race_ui::Phase::Racing
                | reverserally_race_ui::race_ui::Phase::Countdown
        )
    {
        view.debug_paused = !view.debug_paused;
        view.paused = view.debug_paused;
        view.input.clear();
        if !view.debug_paused {
            // Debug resume continues the current physical hold without a neutral frame.
            view.input = PlayersInput::default();
        }
        keys.reset_all();
        sim.clock.clear();
        return;
    }
    if view.debug_paused {
        if window.focused && keys.just_pressed(Key::Escape) {
            view.debug_paused = false;
        } else {
            view.input.clear();
            keys.reset_all();
            sim.clock.clear();
            return;
        }
    }
    if sim.rewind_resume_pending() {
        if matches!(action, Some(reverserally_race_ui::race_ui::Action::Leave))
            || (window.focused
                && flow.phase == reverserally_race_ui::race_ui::Phase::Paused
                && keys.just_pressed(Key::Escape))
        {
            leave_requested(&mut commands, &mut exit, menu_session.is_some());
            return;
        }
        let first = !view.resume_lights_started;
        if first {
            flow.begin_resume();
            view.resume_lights_started = true;
            if view.rewind_clouds.is_none() {
                view.rewind_clouds = Some(std::mem::take(&mut *clouds));
            }
            keys.reset_all();
        }
        if !first
            && window.focused
            && matches!(
                flow.phase,
                reverserally_race_ui::race_ui::Phase::Countdown
                    | reverserally_race_ui::race_ui::Phase::Preparing
            )
            && keys.just_pressed(Key::Escape)
        {
            flow.phase = reverserally_race_ui::race_ui::Phase::Paused;
            keys.reset_all();
        }
        let resume = flow.phase == reverserally_race_ui::race_ui::Phase::Paused
            && ((window.focused && keys.just_pressed(Key::Enter))
                || matches!(action, Some(reverserally_race_ui::race_ui::Action::Resume)));
        if resume {
            flow.replay_status.clear();
        }
        let already_ready = sim.rewind_resume_ready();
        match sim.poll_rewind_resume() {
            Ok(reverserally_core::simulation::ResumePoll::Ready) => {
                if !already_ready {
                    view.rewind_key_origin = None;
                    replay_controls.live = None;
                    view.rewind_clouds = None;
                    *clouds = reverserally_core::particle_render::CloudHistory::default();
                }
            }
            Ok(reverserally_core::simulation::ResumePoll::Preparing) => {}
            Err(error) => {
                flow.phase = reverserally_race_ui::race_ui::Phase::Paused;
                flow.replay_status = format!("Could not resume rewind: {error:#}");
                if view.rewind_key_origin.is_some() {
                    flow.phase = reverserally_race_ui::race_ui::Phase::Racing;
                    replay_controls.live = Some(reverserally_race_ui::replay_ui::Transport {
                        paused: true,
                        speed: -1.,
                    });
                    replay_controls.error = Some(flow.replay_status.clone());
                }
                view.resume_lights_started = false;
                view.paused = true;
                view.input.clear();
                return;
            }
        }
        view.paused = true;
        view.input.clear();
        sim.clock.clear();
        if matches!(
            action,
            Some(reverserally_race_ui::race_ui::Action::EndSession)
        ) {
            if sim.rewind_resume_ready() {
                sim.complete_rewind_resume()
                    .expect("Readiness checked before ending session");
                view.resume_lights_started = false;
            }
            // Keep the confirmed decision while its selected world is prepared.
            // The next frame classifies it without releasing a driving tick.
            flow.phase = reverserally_race_ui::race_ui::Phase::Paused;
            flow.action = Some(reverserally_race_ui::race_ui::Action::EndSession);
            keys.reset_all();
            return;
        }
        let counting = flow.phase == reverserally_race_ui::race_ui::Phase::Countdown;
        if flow.update_ready(
            if first { 0. } else { elapsed },
            view.attended(&window),
            resume,
            sim.rewind_resume_ready(),
        ) {
            sim.complete_rewind_resume()
                .expect("Readiness checked before GO");
            view.paused = false;
            view.resume_lights_started = false;
            view.input = PlayersInput::default();
            view.last_frame = Instant::now();
            flow.replay_status.clear();
        } else if counting && flow.phase == reverserally_race_ui::race_ui::Phase::Preparing {
            flow.replay_status = "Resuming...".into();
        }
        return;
    }
    if sim.rewinding() {
        if view.rewind_key_origin.is_some() {
            use reverserally_race_ui::replay_ui::Action as A;
            let mut transport =
                replay_controls
                    .live
                    .unwrap_or(reverserally_race_ui::replay_ui::Transport {
                        paused: true,
                        speed: -1.,
                    });
            let mut transport_action = replay_controls.action.take();
            if window.focused {
                transport_action =
                    reverserally_race_ui::replay_ui::keyboard(&keys).or(transport_action);
                if keys.just_pressed(Key::Tab) {
                    view.follow_player =
                        next_camera_driver(&sim, view.follow_player, keys.pressed(Key::Shift));
                }
            } else {
                transport.paused = true;
                sim.clock.clear();
                transport_action = None;
            }
            if window.focused
                && (keys.just_pressed(Key::Escape) || matches!(transport_action, Some(A::Return)))
            {
                match sim.cancel_rewind() {
                    Ok(()) => {
                        flow.phase = view.rewind_key_origin.take().unwrap();
                        flow.pause();
                        view.paused = true;
                        replay_controls.live = None;
                        replay_controls.error = None;
                        if let Some(parked) = view.rewind_clouds.take() {
                            *clouds = parked;
                        }
                        flow.replay_status.clear();
                        view.last_frame = Instant::now();
                    }
                    Err(error) => {
                        replay_controls.error = Some(format!("Could not cancel rewind: {error:#}"))
                    }
                }
                view.input.clear();
                keys.reset_all();
                return;
            }
            let result = (|| -> Result<()> {
                let range = sim
                    .rewind_range()
                    .ok_or_else(|| anyhow::anyhow!("Rewind history unavailable"))?;
                let tick = sim.rewind_tick().unwrap();
                let target = match transport_action {
                    Some(A::Play) => {
                        transport.paused = !transport.paused;
                        None
                    }
                    Some(A::Reverse | A::Forward) => {
                        transport.play_direction(matches!(transport_action, Some(A::Reverse)));
                        None
                    }
                    Some(A::Slower) => {
                        transport.adjust_speed(-0.25);
                        None
                    }
                    Some(A::Faster) => {
                        transport.adjust_speed(0.25);
                        None
                    }
                    Some(A::Start) => Some(*range.start()),
                    Some(A::End) => Some(*range.end()),
                    Some(A::StepBack) => Some(tick.saturating_sub(1).max(*range.start())),
                    Some(A::StepForward) => Some(tick.saturating_add(1).min(*range.end())),
                    Some(A::Seek(t)) => Some(t.clamp(*range.start(), *range.end())),
                    Some(A::NextDriver) => {
                        view.follow_player = next_camera_driver(&sim, view.follow_player, false);
                        None
                    }
                    _ => None,
                };
                if transport_action.is_some() {
                    sim.clock.clear();
                }
                if let Some(tick) = target {
                    transport.paused = true;
                    sim.seek_rewind(tick)?;
                }
                if matches!(transport_action, Some(A::Resume)) {
                    let keep = options.as_ref().map_or(
                        sim.log.settings.recording != Recording::Autosave,
                        |editor| editor.saved.replay.auto_save,
                    );
                    sim.release_rewind(keep, None)?;
                    flow.replay_status.clear();
                    flow.begin_resume();
                    view.resume_lights_started = true;
                    view.last_frame = Instant::now();
                } else if !transport.paused {
                    sim.advance_rewind_playback(elapsed, transport.speed)?;
                    let boundary = if transport.speed < 0. {
                        *range.start()
                    } else {
                        *range.end()
                    };
                    if sim.rewind_tick() == Some(boundary) {
                        transport.paused = true;
                        sim.clock.clear();
                    }
                }
                Ok(())
            })();
            if let Err(error) = result {
                transport.paused = true;
                replay_controls.error = Some(format!("{error:#}"));
            } else if transport_action.is_some() {
                replay_controls.error = None;
            }
            replay_controls.live = if sim.rewind_resume_pending() {
                None
            } else {
                Some(transport)
            };
            view.paused = true;
            view.input.clear();
            keys.reset_all();
            return;
        }
        if matches!(action, Some(reverserally_race_ui::race_ui::Action::Leave))
            || (window.focused && keys.just_pressed(Key::Escape))
        {
            leave_requested(&mut commands, &mut exit, menu_session.is_some());
            return;
        }
        if view.rewind_clouds.is_none() {
            view.rewind_clouds = Some(std::mem::take(&mut *clouds));
        }
        view.paused = true;
        view.input.clear();
        return;
    }
    if let Some(parked) = view.rewind_clouds.take() {
        *clouds = parked;
    }
    if sim.playback.is_some() {
        use reverserally_race_ui::replay_ui::Action as A;
        let replay_action = replay_controls.action.take();
        let save_shortcut = window.focused
            && options.as_ref().is_none_or(|editor| !editor.open)
            && (keys.just_pressed(Key::F13) || hotkeys.just_pressed(&physical_keys, "save_replay"));
        if flow.save_dialog.is_some() || matches!(replay_action, Some(A::Save)) || save_shortcut {
            if flow.save_dialog.is_none() {
                sim.playback.as_mut().unwrap().paused = true;
                flow.save_action(
                    Some(reverserally_race_ui::race_ui::Action::SaveReplay),
                    &mut sim,
                );
            } else {
                flow.save_action(action, &mut sim);
            }
            view.paused = true;
            sim.clock.clear();
            view.input.clear();
            keys.reset_all();
            return;
        }
        if sim.suspended_race.is_some()
            && (matches!(replay_action, Some(A::Return | A::Resume))
                || (window.focused
                    && (keys.just_pressed(Key::Escape) || keys.just_pressed(Key::Enter))))
        {
            if let Err(error) = sim.return_to_race() {
                replay_controls.error = Some(format!("{error:#}"));
            } else {
                replay_controls.error = None;
            }
            *clouds = view.suspended_clouds.take().unwrap_or_default();
            view.paused = true;
            view.input.clear();
            keys.reset_all();
            view.last_frame = Instant::now();
            return;
        }
        if window.focused
            && (keys.just_pressed(Key::Escape)
                || matches!(
                    replay_action,
                    Some(reverserally_race_ui::replay_ui::Action::Return)
                ))
        {
            leave_requested(&mut commands, &mut exit, menu_session.is_some());
            return;
        }
        let mut action = replay_action;
        if window.focused {
            action = reverserally_race_ui::replay_ui::keyboard(&keys).or(action);
            if keys.just_pressed(Key::Tab) {
                view.follow_player =
                    next_camera_driver(&sim, view.follow_player, keys.pressed(Key::Shift));
            }
        }
        let result = (|| -> Result<()> {
            sim.poll_replay_seek()?;
            if view.captures() {
                let ready = pipelines.as_deref().context("Missing replay renderer")?;
                if capture_replay(&mut sim, &mut view, ready, &mut commands)? {
                    exit.write(AppExit::Success);
                }
                return Ok(());
            }
            if let Some(action) = action {
                replay_controls.error = None;
                let selected_tick = sim.replay_seek_target().unwrap_or(sim.bridge.tick);
                let next_driver = next_camera_driver(&sim, view.follow_player, false);
                let p = sim.playback.as_mut().unwrap();
                let target = match action {
                    A::Play => {
                        p.paused = !p.paused;
                        None
                    }
                    A::Slower => {
                        p.adjust_speed(-0.25);
                        None
                    }
                    A::Faster => {
                        p.adjust_speed(0.25);
                        None
                    }
                    A::Reverse | A::Forward => {
                        p.play_direction(matches!(action, A::Reverse));
                        None
                    }
                    A::Start => Some(0),
                    A::End => Some(p.reader.ticks),
                    A::StepBack => Some(selected_tick.saturating_sub(1)),
                    A::StepForward => Some((selected_tick + 1).min(p.reader.ticks)),
                    A::Seek(t) => Some(t),
                    A::PreviousEvent => p
                        .reader
                        .bookmarks
                        .iter()
                        .rev()
                        .find(|&&t| t < p.reader.tick)
                        .copied(),
                    A::NextEvent => p
                        .reader
                        .bookmarks
                        .iter()
                        .find(|&&t| t > p.reader.tick)
                        .copied(),
                    A::NextDriver => {
                        view.follow_player = next_driver;
                        None
                    }
                    A::Resume | A::Save | A::Return => None,
                };
                if let Some(t) = target {
                    p.paused = true;
                    sim.request_replay_seek(t)?;
                }
                if matches!(action, A::Reverse | A::Forward) {
                    sim.clock.clear();
                }
                if matches!(action, A::Resume) {
                    if sim
                        .playback
                        .as_ref()
                        .is_some_and(|p| p.reader.schema.is_view())
                    {
                        return Ok(());
                    }
                    let save = options.as_ref().is_none_or(|e| e.saved.replay.auto_save);
                    sim.resume_replay(save, None)?;
                    enable_live_rewind(&mut sim, view.rewind_enabled)?;
                    commands.insert_resource(
                        reverserally_core::particle_render::CloudHistory::default(),
                    );
                    let replay_directory = flow.replay_directory.clone();
                    let points = flow.points;
                    let pole = flow.pole;
                    *flow = reverserally_race_ui::race_ui::Flow::new(sim.has_start_sequence());
                    flow.android_app = sim.is_android_app();
                    sim.wait_for_race_confirmation = sim.race.is_some();
                    sim.race_confirmed = false;
                    flow.replay_directory = replay_directory;
                    flow.points = points;
                    flow.pole = pole;
                    if sim.has_start_sequence() {
                        flow.phase = reverserally_race_ui::race_ui::Phase::Paused;
                    }
                    view.paused = sim.has_start_sequence();
                    view.input.clear();
                    keys.reset_all();
                    view.last_frame = Instant::now();
                    return Ok(());
                }
            }
            sim.refresh_replay_effects_async()?;
            let p = sim.playback.as_ref().unwrap();
            view.paused = p.paused || !view.attended(&window);
            #[cfg(feature = "ai-profile")]
            if reverserally_engine::ai_profile::enabled() {
                view.paused = p.paused;
                if view.frames <= 3 {
                    sim.clock.clear();
                    return Ok(());
                }
            }
            if view.paused {
                sim.clock.clear();
                return Ok(());
            }
            #[cfg(feature = "ai-profile")]
            if view.frames > 10 {
                reverserally_engine::ai_profile::frame(sim.current.source_tick, view.frame_ms);
            }
            {
                #[cfg(feature = "ai-profile")]
                let _profile = reverserally_engine::ai_profile::CpuScope::new("playback_advance");
                sim.advance_playback(elapsed)?;
            }
            view.paused = sim.playback.as_ref().unwrap().paused;
            #[cfg(feature = "ai-profile")]
            if reverserally_engine::ai_profile::enabled()
                && sim
                    .playback
                    .as_ref()
                    .is_some_and(|p| p.reader.tick == p.reader.ticks)
            {
                sim.log.manifest["status"] = serde_json::json!("completed");
                reverserally_engine::ai_profile::write(&sim.log.run()?)?;
                exit.write(AppExit::Success);
            }
            Ok(())
        })();
        if let Err(e) = result {
            if view.captures() {
                eprintln!("Replay screenshot failed: {e:#}");
                exit.write(AppExit::error());
            }
            replay_controls.error = Some(format!("{e:#}"));
            if let Some(p) = &mut sim.playback {
                p.paused = true;
            }
        }
        view.input.clear();
        keys.reset_all();
        return;
    }
    if matches!(
        flow.phase,
        reverserally_race_ui::race_ui::Phase::Paused
            | reverserally_race_ui::race_ui::Phase::Results
    ) && flow.replay_action(action, &mut sim)
    {
        if sim.playback.is_some() {
            view.suspended_clouds = Some(std::mem::take(&mut *clouds));
        }
        replay_controls.error = None;
        replay_controls.action = None;
        view.paused = true;
        sim.clock.clear();
        view.input.clear();
        keys.reset_all();
        return;
    }
    if let Some(editor) = options.as_mut() {
        if flow.phase == reverserally_race_ui::race_ui::Phase::Paused
            && matches!(action, Some(reverserally_race_ui::race_ui::Action::Options))
        {
            editor.show();
            keys.reset_all();
        }
        if editor.open {
            sim.clock.clear();
            view.input.clear();
            keys.reset_all();
            return;
        }
    }
    let confirm = window.focused && keys.just_pressed(Key::Enter);
    let racing = window.focused && flow.phase == reverserally_race_ui::race_ui::Phase::Racing;
    let show_results = racing
        && (confirm
            || matches!(
                action,
                Some(reverserally_race_ui::race_ui::Action::RaceResults)
            ))
        && sim.race.as_ref().is_some_and(|race| race.complete());
    // Touch has no Enter: its skip button sends the same request.
    #[cfg(feature = "android-spike")]
    let skip_pressed = confirm
        || matches!(
            action,
            Some(reverserally_race_ui::race_ui::Action::SkipWait)
        );
    #[cfg(not(feature = "android-spike"))]
    let skip_pressed = confirm;
    let skip_target = if skip_pressed && racing && !view.paused {
        flow.race_skip.or_else(|| sim.skip_target())
    } else {
        None
    };
    // Controller Start defaults to both actions. Give Confirm priority when
    // the session can act on it, unless the keyboard also requests a pause.
    let confirming = confirm
        && (flow.phase == reverserally_race_ui::race_ui::Phase::Briefing
            || show_results
            || skip_target.is_some());
    let escape = window.focused
        && keys.just_pressed(Key::Escape)
        && (!confirming || (*hotkeys).just_pressed(&physical_keys, "pause_menu"));
    let qualifying = sim.race.as_ref().is_some_and(|r| r.qualifying);
    if window.focused
        && matches!(
            flow.phase,
            reverserally_race_ui::race_ui::Phase::Briefing
                | reverserally_race_ui::race_ui::Phase::Paused
        )
        && matches!(
            action,
            Some(reverserally_race_ui::race_ui::Action::EndSession)
        )
    {
        let result = sim.end_session().and_then(|()| {
            if let Some(season) = &mut season {
                season.record_result(sim.race.as_ref().unwrap())?;
            }
            Ok(())
        });
        match result {
            Ok(()) => {
                flow.phase = reverserally_race_ui::race_ui::Phase::Results;
                flow.results_page = reverserally_race_ui::race_ui::ResultsPage::Race;
                flow.replay_status.clear();
                view.paused = true;
            }
            Err(error) => {
                flow.replay_status = format!("Cannot end session: {error:#}");
            }
        }
        sim.clock.clear();
        view.input.clear();
        keys.reset_all();
        return;
    }
    if window.focused
        && matches!(
            flow.phase,
            reverserally_race_ui::race_ui::Phase::Briefing
                | reverserally_race_ui::race_ui::Phase::Results
        )
    {
        let pages = sim.current.count.div_ceil(12);
        let page_delta = reverserally_core::input::menu_page_delta(&keys);
        if matches!(
            action,
            Some(reverserally_race_ui::race_ui::Action::PreviousDrivers)
        ) || page_delta == Some(-1)
        {
            flow.driver_page = flow.driver_page.saturating_sub(1);
        } else if matches!(
            action,
            Some(reverserally_race_ui::race_ui::Action::NextDrivers)
        ) || page_delta == Some(1)
        {
            flow.driver_page = (flow.driver_page + 1).min(pages - 1);
        }
        if page_delta.is_some() {
            sim.clock.clear();
            view.input.clear();
            keys.reset_all();
            return;
        }
    }
    if flow.phase == reverserally_race_ui::race_ui::Phase::Results && window.focused {
        let pressed = reverserally_core::input::driving_shortcuts(
            &physical_keys,
            &sim.bridge.bindings,
            gamepads.as_deref(),
        );
        // Steering flips championship pages unless it also moves footer focus.
        let steering = season.as_ref().is_some_and(|s| s.championship())
            && !qualifying
            && !options
                .as_ref()
                .is_some_and(|editor| editor.controller_navigation);
        if matches!(
            action,
            Some(reverserally_race_ui::race_ui::Action::RaceResults)
        ) || steering && pressed.iter().any(|p| p[2] != 0)
        {
            flow.results_page = reverserally_race_ui::race_ui::ResultsPage::Race;
        } else if steering && pressed.iter().any(|p| p[3] != 0) {
            flow.results_page = reverserally_race_ui::race_ui::ResultsPage::Season;
        }
    }
    if flow.phase == reverserally_race_ui::race_ui::Phase::Results
        && window.focused
        && matches!(
            action,
            Some(reverserally_race_ui::race_ui::Action::Continue)
        )
    {
        if season.as_ref().is_some_and(|s| s.championship())
            && !qualifying
            && flow.results_page == reverserally_race_ui::race_ui::ResultsPage::Race
        {
            flow.results_page = reverserally_race_ui::race_ui::ResultsPage::Season;
            flow.restart_results_guard();
            keys.reset_all();
            return;
        }
        if sim.race.as_ref().is_some_and(|race| race.complete())
            && !sim.failed
            && season.as_ref().is_some_and(|season| season.has_next_race())
        {
            commands.insert_resource(reverserally_core::menu_shared::NextRace);
        } else {
            leave_requested(&mut commands, &mut exit, menu_session.is_some());
        }
        keys.reset_all();
        return;
    }
    if matches!(action, Some(reverserally_race_ui::race_ui::Action::Leave))
        || (window.focused
            && !view.paused
            && reverserally_race_ui::skill_estimate::confirmed(
                skill_estimate.as_deref(),
                &flow,
                keys.just_pressed(Key::Enter),
            ))
    {
        leave_requested(&mut commands, &mut exit, menu_session.is_some());
        keys.reset_all();
        return;
    }
    let focus_pause = !view.attended(&window)
        && sim.script.is_none()
        && flow.phase == reverserally_race_ui::race_ui::Phase::Racing;
    if (escape || focus_pause) && flow.pause() {
        view.paused = true;
        view.debug_paused = false;
        view.input.clear();
        keys.reset_all();
        sim.clock.clear();
        return;
    }
    let resume_key = escape && flow.phase == reverserally_race_ui::race_ui::Phase::Paused;
    if escape && !resume_key {
        leave_requested(&mut commands, &mut exit, menu_session.is_some());
        return;
    }
    if window.focused
        && (hotkeys.just_pressed(&physical_keys, "rewind")
            || matches!(
                action,
                Some(reverserally_race_ui::race_ui::Action::OpenRewind)
            ))
        && !shift
        && view.rewind_enabled
        && !sim.rewind_closed_by_finish()
        && (!view.paused
            || flow.phase == reverserally_race_ui::race_ui::Phase::Results
            || matches!(
                action,
                Some(reverserally_race_ui::race_ui::Action::OpenRewind)
            ))
        && !sim.failed
        && sim.script.is_none()
        && sim.log.settings.mode == RunMode::Interactive
        && (matches!(
            flow.phase,
            reverserally_race_ui::race_ui::Phase::Racing
                | reverserally_race_ui::race_ui::Phase::Results
        ) || matches!(
            action,
            Some(reverserally_race_ui::race_ui::Action::OpenRewind)
        ))
    {
        match sim.begin_rewind() {
            Ok(()) => {
                flow.race_skip = None;
                view.rewind_key_origin = Some(flow.phase);
                replay_controls.live = Some(reverserally_race_ui::replay_ui::Transport {
                    paused: false,
                    speed: -1.,
                });
                replay_controls.action = None;
                replay_controls.error = None;
                flow.phase = reverserally_race_ui::race_ui::Phase::Racing;
                flow.replay_status.clear();
                view.rewind_clouds = Some(std::mem::take(&mut *clouds));
                view.paused = true;
                view.input.clear();
                keys.reset_all();
                view.last_frame = Instant::now();
            }
            Err(error) => sim.rewind_error = Some(format!("Could not start rewind: {error:#}")),
        }
        return;
    }
    let restart = matches!(action, Some(reverserally_race_ui::race_ui::Action::Restart));
    if sim.finished
        && (!restart || sim.failed)
        && flow.phase != reverserally_race_ui::race_ui::Phase::Paused
    {
        return;
    }
    let result = (|| -> Result<()> {
        if window.focused
            && keys.just_pressed(Key::F5)
            && sim.race.is_none()
            && !sim.is_android_app()
        {
            let stamp = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)?
                .as_nanos();
            let parent = if sim.log.path.extension().is_some_and(|e| e == "rrr") {
                sim.log
                    .path
                    .parent()
                    .unwrap_or(std::path::Path::new("output"))
            } else {
                &sim.log.path
            };
            let path = parent.join(format!("checkpoint-{stamp}.json"));
            sim.save_checkpoint(&path)?;
            eprintln!("Checkpoint saved: {}", path.display());
        }
        if restart {
            sim.log.manifest["render_timing"] = view.frame_times.report();
            if sim.log.settings.recording != Recording::Legacy
                && let Some(editor) = &options
            {
                sim.log.settings.recording = if editor.saved.replay.auto_save {
                    Recording::Rrr
                } else {
                    Recording::Autosave
                };
            }
            if let Some(season) = &mut season {
                season.repeat_round()?;
            }
            sim.repeat_result(season.as_deref());
            sim.reset()?;
            enable_live_rewind(&mut sim, view.rewind_enabled)?;
            view.frame_times = FrameTimes::default();
            view.frames = 0;
            keys.reset_all();
            view.input.clear();
            view.paused = false;
            view.debug_paused = false;
            flow.reset();
            view.last_frame = Instant::now();
            return Ok(());
        }
        let (held, pressed) = reverserally_core::input::sample_driving(
            &physical_keys,
            &sim.bridge.bindings,
            gamepads.as_deref(),
        );
        let pressed = if flow.phase == reverserally_race_ui::race_ui::Phase::Briefing {
            reverserally_core::input::driving_shortcuts(
                &physical_keys,
                &sim.bridge.bindings,
                gamepads.as_deref(),
            )
        } else {
            pressed
        };
        #[cfg(feature = "android-spike")]
        let (held, pressed) = if sim.is_android()
            && sim.script.is_none()
            && let Some(touch) = touch.as_deref()
        {
            touch.merge(held, pressed)
        } else {
            (held, pressed)
        };
        if show_results {
            sim.race_confirmed = true;
            view.input.clear();
            sim.clock.clear();
            keys.reset_all();
        }
        if flow.blocking() {
            if flow.phase.pre_race() && window.focused && keys.just_pressed(Key::Tab) {
                view.follow_player =
                    next_camera_driver(&sim, view.follow_player, keys.pressed(Key::Shift));
            }
            let start = resume_key
                || reverserally_race_ui::race_ui::start_pressed(&keys, action)
                || (flow.phase == reverserally_race_ui::race_ui::Phase::Briefing
                    && (0..sim.bridge.ids.len()).any(|i| {
                        !sim.bridge.ai[i] && pressed[sim.bridge.input_slots[i]] != [0; 4]
                    }));
            let started = flow.update_inputs(
                if view.frames > 10 { elapsed } else { 0. },
                view.attended(&window),
                start,
                held,
            );
            sim.clock.clear();
            view.input.clear();
            if started {
                view.paused = false;
                sim.arm_start(flow.start_hold.counters);
                // Countdown taps stay discarded; native physics consumes the hold penalty.
                view.input = PlayersInput::default();
                view.last_frame = Instant::now();
                if sim.bridge.tick == 0 {
                    view.frame_times = FrameTimes::default();
                }
            }
            return Ok(());
        }
        let scripted = sim.script.is_some();
        if let Some(target) = skip_target {
            flow.race_skip = flow.race_skip.is_none().then_some(target);
            keys.reset(Key::Enter);
            view.input.clear();
            sim.clock.clear();
        }
        if let Some(target) = flow.race_skip {
            let done = sim.advance_skip(target, 32)?;
            view.input.clear();
            sim.clock.clear();
            if done {
                flow.race_skip = None;
                if let reverserally_core::simulation::RaceSkip::Countdown { driver, .. } = target {
                    view.follow_player = driver;
                }
                if sim.race.as_ref().is_some_and(|r| r.complete()) {
                    sim.race_confirmed = true;
                }
            }
            view.last_frame = Instant::now();
            keys.reset_all();
            if !sim.race_confirmed {
                return Ok(());
            }
        }
        if view.paused || (!scripted && !view.attended(&window)) {
            keys.reset_all();
            view.input.clear();
            sim.clock.clear();
            return Ok(());
        }
        if keys.just_pressed(Key::Tab) {
            view.follow_player =
                next_camera_driver(&sim, view.follow_player, keys.pressed(Key::Shift));
        }
        view.input.observe(held, pressed);
        if !scripted && sim.bridge.recovery_enabled {
            view.input
                .observe_recovery(&physical_keys, &sim.bridge.recovery_bindings);
            if let Some(pads) = gamepads.as_deref() {
                view.input
                    .observe_gamepad_recovery(pads, &sim.bridge.recovery_bindings);
            }
            #[cfg(feature = "android-spike")]
            if sim.is_android() && touch.as_ref().is_some_and(|touch| touch.recovery_pressed()) {
                for slot in 0..sim.current.count {
                    if !sim.bridge.ai[slot] && sim.bridge.input_slots[slot] == 0 {
                        view.input.request_recovery(slot);
                    }
                }
            }
        }
        // Startup GPU/shader work must not turn into launch-time catch-up.
        if view.frames <= 3 && !sim.race_confirmed {
            sim.clock.clear();
            return Ok(());
        }
        if view.frames > 10 {
            let ms = view.frame_ms;
            view.frame_times.push(ms);
            #[cfg(feature = "ai-profile")]
            reverserally_engine::ai_profile::frame(sim.current.source_tick, ms);
        }
        let rate = car_hud.simulation_rate(
            (&physical_keys, &hotkeys),
            &sim,
            &view,
            &flow,
            window.focused,
        );
        let mut count = sim.clock.add_scaled(elapsed, scripted, rate);
        // A scripted run stops at each screenshot tick until it is taken, so
        // every screenshot shows its own tick.
        if scripted && let Some(tick) = view.next_screenshot_tick() {
            let held = count.saturating_sub(tick.saturating_sub(sim.bridge.tick) as usize);
            sim.clock.defer(held);
            count -= held;
        }
        {
            #[cfg(feature = "ai-profile")]
            let _profile = reverserally_engine::ai_profile::CpuScope::new("live_advance");
            if scripted {
                sim.advance(count, [[0; 4]; reverserally_core::bridge::MAX_PLAYERS])?;
            } else {
                for _ in 0..count {
                    sim.queue_recovery(view.input.take_recovery())?;
                    sim.advance_realtime(1, view.input.take(held))?;
                }
            }
        }
        view.follow_player = sim.rally_camera_driver(view.follow_player);
        if sim.race.is_some() && sim.remaining() == 0 {
            flow.phase = reverserally_race_ui::race_ui::Phase::Results;
        }
        if view.frames > 10 {
            for path in view.take_due_screenshots(sim.bridge.tick, sim.remaining() == 0) {
                commands
                    .spawn(Screenshot::primary_window())
                    .observe(save_to_disk(path));
            }
        }
        if sim.remaining() == 0 {
            let capture_ready = view.screenshots_saved();
            if !capture_ready
                && view
                    .screenshot_started
                    .is_some_and(|t| t.elapsed() > Duration::from_secs(10))
            {
                bail!("Screenshot was not saved within ten seconds");
            }
            if capture_ready {
                sim.log.manifest["render_timing"] = view.frame_times.report();
                sim.finish("completed", None)?;
                if let (Some(season), Some(race)) = (&mut season, &sim.race) {
                    season.record_result(race)?;
                    if sim.tracks_profile_statistics()
                        && let Some(result) =
                            season.saved_profile_result(&sim.log.launch.metadata.roster)
                    {
                        let directory = sim.log.settings.profile_directory.as_deref().unwrap();
                        if let Err(error) =
                            reverserally_engine::profile_stats::apply(directory, &result)
                        {
                            sim.profile_statistics_error =
                                Some(format!("Season statistics could not be saved: {error:#}"));
                        }
                    }
                }
                if sim.race.is_none() || scripted || (sim.is_android_spike() && view.captures()) {
                    exit.write(AppExit::Success);
                }
            }
        }
        Ok(())
    })();
    if let Err(error) = result {
        sim.log.manifest["render_timing"] = view.frame_times.report();
        eprintln!("Simulation failed: {error:#}");
        if let Err(error) = sim.finish("failed", Some(format!("{error:#}"))) {
            eprintln!(
                "Cannot finish the failed run in {}: {error:#}",
                sim.log.path.display()
            );
        }
        if menu_session.is_some() {
            commands.insert_resource(reverserally_core::menu_shared::DrivingError(format!(
                "{error:#}"
            )));
            commands.insert_resource(reverserally_core::menu_shared::ReturnToMenu);
        } else {
            exit.write(AppExit::error());
        }
    }
}

fn next_camera_driver(sim: &Simulation, current: usize, backwards: bool) -> usize {
    let count = sim.current.count;
    (1..=count)
        .map(|step| (current + if backwards { count - step } else { step }) % count)
        .find(|&slot| !sim.prequalified(slot))
        .unwrap_or(current)
}
