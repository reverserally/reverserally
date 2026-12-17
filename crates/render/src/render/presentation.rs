//! HUD visibility, camera presentation, effects and screenshot completion.
use super::*;
use reverserally_core::input::ShortcutInput;

type HudInput<'w> = (
    Res<'w, ButtonInput<KeyCode>>,
    Option<Res<'w, reverserally_core::options_state::Editor>>,
);

type HudPanels<'w, 's> = Query<
    'w,
    's,
    (
        &'static mut Visibility,
        Option<&'static DrivingHints>,
        Option<&'static DebugPanel>,
    ),
    With<Hud>,
>;

pub fn toggle_hud(
    input: HudInput<'_>,
    window: Single<&Window>,
    mut panels: HudPanels,
    flow: Res<reverserally_race_ui::race_ui::Flow>,
    mut view: ResMut<ViewState>,
    sim: NonSend<Simulation>,
    effects: Res<reverserally_core::particle_debug::DebugControls>,
) {
    let (keys, options) = input;
    let hotkeys = reverserally_core::input::shortcuts(options.as_deref());
    if options.as_ref().is_none_or(|e| !e.open)
        && window.focused
        && (flow.phase == reverserally_race_ui::race_ui::Phase::Racing || sim.playback.is_some())
        && flow.save_dialog.is_none()
    {
        if hotkeys.just_pressed(&keys, "hud") {
            view.hud_hidden = !view.hud_hidden;
        }
        if sim.script.is_none()
            && sim.log.settings.benchmark.is_none()
            && hotkeys.just_pressed(&keys, "car_name_labels")
        {
            view.car_names_hidden = !view.car_names_hidden;
        }
        if hotkeys.just_pressed(&keys, "replay_controls") {
            view.replay_controls_hidden = !view.replay_controls_hidden;
        }
    }
    // The standings cover the race; HUD text would show through their glass.
    let standings = flow.standings_open();
    for (mut visibility, hints, debug) in &mut panels {
        *visibility = if debug.is_some() {
            if effects.open
                && (flow.phase == reverserally_race_ui::race_ui::Phase::Racing
                    || sim.playback.is_some())
            {
                Visibility::Inherited
            } else {
                Visibility::Hidden
            }
        } else if (hints.is_none() && (view.hud_hidden || standings))
            || (hints.is_some()
                && (!effects.open
                    || (flow.phase != reverserally_race_ui::race_ui::Phase::Racing
                        && sim.playback.is_none())
                    || sim.playback.is_some()
                    || sim.rewinding()))
        {
            Visibility::Hidden
        } else {
            Visibility::Inherited
        };
    }
}

pub fn layout_debug(
    debug: Res<reverserally_core::particle_debug::DebugControls>,
    mut panels: Query<&mut Node, With<DebugPanel>>,
    mut fonts: Query<(&DebugFont, &mut TextFont)>,
) {
    use reverserally_engine::settings::HudCorner;
    let factor = f32::from(debug.scale) / 100.;
    for mut node in &mut panels {
        let right = matches!(debug.corner, HudCorner::TopRight | HudCorner::BottomRight);
        let bottom = matches!(debug.corner, HudCorner::BottomLeft | HudCorner::BottomRight);
        node.left = if right { Val::Auto } else { px(28.) };
        node.right = if right { px(28.) } else { Val::Auto };
        node.top = if bottom { Val::Auto } else { px(24.) };
        node.bottom = if bottom { px(24.) } else { Val::Auto };
        node.padding = UiRect::all(px(18. * factor));
        node.row_gap = px(9. * factor);
    }
    for (base, mut font) in &mut fonts {
        font.font_size = FontSize::Px(base.0 * factor);
    }
}

type DisplayScene<'w, 's> = (
    Res<'w, reverserally_core::track::View>,
    ResMut<'w, Rig>,
    Single<'w, 's, &'static Window>,
    Option<Res<'w, super::gr2_debug::ReplayDebug>>,
);

pub fn display(
    sim: NonSend<Simulation>,
    view: Res<ViewState>,
    scene: DisplayScene,
    mut camera: Single<(&mut Transform, &mut Projection), CameraOnly>,
    mut readout: Single<&mut Text, With<Readout>>,
    effects: Res<reverserally_core::particle_debug::DebugControls>,
    free: Res<reverserally_core::free_camera::FreeCamera>,
) {
    let (track, mut rig, window, debug) = scene;
    #[cfg(feature = "ai-profile")]
    let _profile = reverserally_engine::ai_profile::CpuScope::new("camera_and_debug_hud");
    let alpha = view.render_alpha(&sim) as f64;
    let previous = sim.previous.cars[view.follow_player].readout();
    let current = sim.current.cars[view.follow_player].readout();
    let state: [f64; 10] =
        std::array::from_fn(|i| previous[i] + alpha * (current[i] - previous[i]));
    let followed_pose = super::cars::displayed_pose(&sim, view.follow_player, alpha as f32);
    let ground_height = track.asset.as_ref().map_or(6.4, |a| {
        a.height(followed_pose.translation.x, -followed_pose.translation.z)
    });
    let target = Vec3::new(
        followed_pose.translation.x,
        ground_height,
        followed_pose.translation.z,
    );
    let speed = current[2].hypot(current[3]);
    let aspect = window.width() / window.height().max(1.);
    let motion = reverserally_core::camera::Motion {
        velocity: Vec2::new(state[2] as f32, -state[3] as f32),
        player: view.follow_player,
        generation: sim.bridge.generation,
    };
    // The HUD overlays the full-window view; it must not refit the camera.
    let normal = if sim.playback.is_some() && view.captures() {
        rig.still(target, motion, aspect)
    } else {
        rig.sample(target, motion, aspect, (view.frame_ms * 0.001) as f32)
    };
    let (transform, projection) = free.frame(aspect).unwrap_or(normal);
    *camera.0 = transform;
    *camera.1 = projection;
    if !effects.open {
        return;
    }
    let status = if sim.debug_control_active() {
        "DEBUG CONTROL"
    } else if sim.rewinding() {
        "REWINDING"
    } else if sim.race.as_ref().is_some_and(|r| r.complete()) {
        "FINISHED"
    } else if sim.finished {
        "STOPPED"
    } else if view.paused {
        "PAUSED"
    } else if sim.script.is_some() {
        "SCRIPTED"
    } else {
        "LIVE"
    };
    let boundary = if track
        .asset
        .as_ref()
        .is_some_and(|a| !a.contains(state[0] as f32, state[1] as f32))
    {
        "\nOUTSIDE TRACK / no boundary collisions"
    } else {
        ""
    };
    readout.0 = format!(
        "{speed:05.1} u/s     {:06.2} s     {status}\nX {:8.2}   Z {:8.2}   heading {:6.1} deg\n100 Hz simulation   |   {:4.1} ms/frame\nGlobal wetness {:.1}%  |  Delta {:+.2} pp/s  |  Rain {:.1}%",
        sim.current.cars[view.follow_player].values[19],
        current[0],
        current[1],
        current[4].to_degrees(),
        view.frame_ms,
        sim.current.weather.wetness * 100.,
        sim.current.weather.wetness_change_per_second(
            sim.weather
                .water_rate(sim.log.launch.metadata.weather_cycle_ticks)
        ),
        sim.current.weather.rain * 100.
    );
    readout.0.push_str(boundary);
    if let Some(world) = debug.as_ref().map_or_else(
        || sim.bridge.world().ok().map(Into::into),
        |d| d.world(&sim),
    ) && let Some(ai) = &world.gr2_ai
    {
        let driver = &ai.drivers[view.follow_player];
        let footprint = reverserally_engine::physics::gr2_ai::corridor::footprint(
            &world.cars[view.follow_player],
        );
        let clearance = ai.clearance(view.follow_player, &footprint);
        readout.0.push_str(&format!("\nGR2 clearance {clearance:+.2} m | target {:.1} m/s\nYellow: left  Green: right  Cyan: path  Orange: target\nRed body: outside boundary  Pink target: driving mistake",driver.target_speed));
        if world.skills[view.follow_player].is_some() {
            readout.0.push_str(&format!(
                "\nConsistency {} | aggression {} | mistake {:?}",
                driver.consistency.rating,
                driver.aggression.get(),
                driver.consistency.active(world.tick)
            ));
        }
        if !ai.pits.is_empty() {
            readout.0.push_str(&format!(
                "\nPit {:?} | crew {} | stops {}",
                driver.pit.phase,
                driver
                    .pit
                    .crew
                    .map_or("-".to_owned(), |c| (c + 1).to_string()),
                driver.pit.stops
            ));
        }
    }
    if sim.debug_control_active() {
        let speed = sim.debug_car_speed(view.follow_player).unwrap_or(0.);
        readout.0.push_str(&format!("\nResume speed {speed:+.1} u/s\nRelease F12: resume  |  Tab: select car\nArrows: move  PgUp/Dn: height  Shift: faster\nW/S: pitch  A/D: turn  +/-: resume speed"));
    }
    if let Some(error) = &sim.debug_error {
        readout.0.push_str(&format!("\nDEBUG CONTROL: {error}"));
    }
    if let Some(error) = debug.as_ref().and_then(|d| d.error.as_ref()) {
        readout.0.push_str(&format!("\nREPLAY AI DEBUG: {error}"));
    }
    if let Some(error) = &sim.recording_error {
        readout.0.push_str(&format!("\nREPLAY NOT SAVING: {error}"));
    }
    if let Some(error) = &sim.lap_database_error {
        readout.0.push_str(&format!("\nLAPS NOT SAVING: {error}"));
    }
    if let Some(error) = &sim.result_database_error {
        readout
            .0
            .push_str(&format!("\nRESULTS NOT SAVING: {error}"));
    }
    if let Some(error) = &sim.rewind_error {
        readout.0.push_str(&format!("\nREWIND: {error}"));
    }
    readout.0.push_str(&format!(
        "\nFollowing {}  |  Tab: next car",
        sim.log
            .launch
            .metadata
            .roster
            .get(view.follow_player)
            .map_or("Driver", |driver| driver.label.as_str())
    ));
    for i in 0..sim.current.count {
        let c = sim.current.consumables[i];
        let player = sim.log.launch.metadata.roster.get(i);
        let driver = if let Some(skill) = sim.current.ai_skills[i] {
            format!(
                "{} ({})",
                player.map_or("AI", |player| player.label.as_str()),
                skill
            )
        } else {
            player
                .map_or("Player", |player| player.label.as_str())
                .to_string()
        };
        readout.0.push_str(&format!("\n{driver}"));
        if let Some(session) = &sim.race {
            let race = &session.racers[i];
            readout.0.push_str(&format!(
                "  {}{} laps{}",
                race.lap_ticks.len() + usize::from(!race.complete()),
                if race.target_laps > 0 {
                    format!("/{}", race.target_laps)
                } else {
                    String::new()
                },
                if race.complete() { " FINISHED" } else { "" }
            ));
        }
        readout.0.push_str(&format!(
            "  Fuel {:.1}%  Tyres {:.1}%  Damage {:.1}%{}{}{}",
            f64::from(c.fuel_raw) * 100. / 65535.,
            f64::from(c.tyre_condition_raw) * 100. / 65535.,
            f64::from(c.damage_raw) * 100. / 65535.,
            if c.ghost {
                "  GHOST".to_owned()
            } else {
                String::new()
            },
            if sim.current.servicing[i] {
                "  PIT SERVICE"
            } else {
                ""
            },
            if c.pit_limiter { "  LIMITER" } else { "" }
        ));
    }
    if let Some(session) = &sim.race {
        let race = &session.racers[view.follow_player];
        let best = race
            .best_lap()
            .map(reverserally_core::race::format_ticks)
            .unwrap_or_else(|| "--".into());
        let last = race
            .lap_ticks
            .last()
            .copied()
            .map(reverserally_core::race::format_ticks)
            .unwrap_or_else(|| "--".into());
        let progress = if race.dnf {
            "DNF  |  Did not finish within one minute of the winner".into()
        } else if session.qualifying && race.complete() && !session.complete() {
            "LAP COMPLETE  |  Waiting for other drivers".into()
        } else if race.complete() {
            format!(
                "FINISHED  |  Position {} / {}  |  {} / {} laps\nTotal {}  |  {}Pause menu",
                session
                    .finish_order
                    .iter()
                    .position(|i| *i == view.follow_player)
                    .unwrap_or(0)
                    + 1,
                session.racers.len(),
                race.lap_ticks.len(),
                race.target_laps,
                reverserally_core::race::format_ticks(race.elapsed_ticks),
                if view.rewind_enabled && !sim.rewind_closed_by_finish() {
                    "Rewind available  "
                } else {
                    ""
                }
            )
        } else if sim.finished {
            format!(
                "RACE STOPPED  |  {}{} laps completed  |  Pause menu",
                race.lap_ticks.len(),
                if race.target_laps > 0 {
                    format!(" / {}", race.target_laps)
                } else {
                    String::new()
                }
            )
        } else if let Some(remaining) = session.time_remaining() {
            let phase = if remaining > 0 {
                format!(
                    "TIME LEFT {}",
                    reverserally_core::race::format_ticks(remaining)
                )
            } else if session.qualifying {
                "FINISH THIS LAP".into()
            } else if session.finish_order.is_empty() {
                format!(
                    "{} LEADER LAPS LEFT",
                    session
                        .final_lap_target
                        .unwrap()
                        .saturating_sub(session.leader_laps())
                )
            } else {
                "FINISH THIS LAP".into()
            };
            format!(
                "{phase}  |  Lap {}  |  Gate {} / {}  |  Current {}",
                race.lap_ticks.len() + 1,
                race.next_gate + 1,
                race.gate_count(),
                reverserally_core::race::format_ticks(race.current_lap_ticks())
            )
        } else if let Some(distance) = &session.kilometer_distance {
            format!(
                "LAP {} / {}  |  {:.3} / {:.3} km  |  Gate {} / {}  |  Current {}",
                race.lap_ticks.len() + 1,
                race.target_laps,
                race.lap_ticks.len() as f64 * f64::from(distance.lap_meters) / 1000.,
                f64::from(race.target_laps) * f64::from(distance.lap_meters) / 1000.,
                race.next_gate + 1,
                race.gate_count(),
                reverserally_core::race::format_ticks(race.current_lap_ticks())
            )
        } else {
            format!(
                "LAP {} / {}  |  Gate {} / {}  |  Current {}",
                race.lap_ticks.len() + 1,
                race.target_laps,
                race.next_gate + 1,
                race.gate_count(),
                reverserally_core::race::format_ticks(race.current_lap_ticks())
            )
        };
        readout
            .0
            .push_str(&format!("\n{progress}\nLast {last}  |  Best {best}"));
    }
    readout.0.push('\n');
    readout.0.push_str(&rig.label());
    if let Some(saved) = sim.log.manifest["last_checkpoint"].as_str()
        && let Some(name) = std::path::Path::new(saved).file_name()
    {
        readout
            .0
            .push_str(&format!("\nSaved: {}", name.to_string_lossy()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::ecs::system::RunSystemOnce;
    use clap::Parser;

    #[test]
    fn car_name_hotkey_toggles_once_rebinds_and_preserves_live_and_replay_state() {
        for replay in [false, true] {
            let fixture = crate::test_support::Fixture::new();
            let mut world = crate::test_support::control_input_world(&fixture);
            world
                .resource_mut::<reverserally_race_ui::race_ui::Flow>()
                .phase = reverserally_race_ui::race_ui::Phase::Racing;
            if replay {
                let mut sim = world.non_send_mut::<Simulation>();
                sim.advance(20, [[0; 4]; reverserally_core::bridge::MAX_PLAYERS])
                    .unwrap();
                let viewer = sim.prepare_race_replay().unwrap().recv().unwrap().unwrap();
                sim.install_race_replay(viewer).unwrap();
            }
            let checkpoint = (!replay).then(|| {
                world
                    .non_send_mut::<Simulation>()
                    .bridge
                    .checkpoint()
                    .unwrap()
            });
            let observation = world.non_send::<Simulation>().current;
            let race = serde_json::to_value(&world.non_send::<Simulation>().race).unwrap();
            let recorded = world
                .non_send::<Simulation>()
                .playback
                .as_ref()
                .map(|p| p.reader.image.clone());
            assert!(world.resource::<ViewState>().car_names_hidden);
            world
                .resource_mut::<ButtonInput<KeyCode>>()
                .press(KeyCode::KeyB);
            world.run_system_once(toggle_hud).unwrap();
            assert!(!world.resource::<ViewState>().car_names_hidden);
            world.resource_mut::<ButtonInput<KeyCode>>().clear();
            world.run_system_once(toggle_hud).unwrap();
            assert!(
                !world.resource::<ViewState>().car_names_hidden,
                "holding does not repeat"
            );
            let mut args = reverserally_core::Args::try_parse_from(["game"]).unwrap();
            args.data_dir = Some(fixture.0.clone());
            let mut editor = reverserally_core::options_state::Editor::new(&args).unwrap();
            std::sync::Arc::make_mut(&mut editor.saved.keybinds.0)
                .insert("car_name_labels".into(), vec!["Digit5".into()]);
            world.insert_resource(editor);
            for (key, focused, open, hidden) in [
                (KeyCode::KeyB, true, false, false),
                (KeyCode::Digit5, false, false, false),
                (KeyCode::Digit5, true, true, false),
                (KeyCode::Digit5, true, false, true),
                (KeyCode::Digit5, true, false, false),
            ] {
                world.resource_mut::<ButtonInput<KeyCode>>().reset_all();
                world.resource_mut::<ButtonInput<KeyCode>>().press(key);
                world
                    .query::<&mut Window>()
                    .single_mut(&mut world)
                    .unwrap()
                    .focused = focused;
                world
                    .resource_mut::<reverserally_core::options_state::Editor>()
                    .open = open;
                world.run_system_once(toggle_hud).unwrap();
                assert_eq!(world.resource::<ViewState>().car_names_hidden, hidden);
                assert!(!world.resource::<ViewState>().hud_hidden);
            }
            // A saved setting replaces the temporary shortcut choice.
            crate::render::apply_options(
                &mut world,
                &args,
                &std::collections::HashSet::from(["/effects/car_name_labels"]),
            );
            assert!(world.resource::<ViewState>().car_names_hidden);
            if let Some(checkpoint) = checkpoint {
                assert_eq!(
                    world
                        .non_send_mut::<Simulation>()
                        .bridge
                        .checkpoint()
                        .unwrap(),
                    checkpoint
                );
            }
            let sim = world.non_send::<Simulation>();
            assert_eq!(sim.current, observation);
            assert_eq!(serde_json::to_value(&sim.race).unwrap(), race);
            assert_eq!(
                sim.playback.as_ref().map(|p| p.reader.image.clone()),
                recorded
            );
            crate::render::stop(&mut world).unwrap();
        }
    }

    #[test]
    fn replay_visibility_toggles_independently_and_blocks_hidden_buttons() {
        let fixture = crate::test_support::Fixture::new();
        let mut world = crate::test_support::control_input_world(&fixture);
        world
            .resource_mut::<reverserally_race_ui::race_ui::Flow>()
            .phase = reverserally_race_ui::race_ui::Phase::Racing;
        world.init_resource::<ButtonInput<MouseButton>>();
        world
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::KeyV);
        world.run_system_once(toggle_hud).unwrap();
        assert!(world.resource::<ViewState>().hud_hidden);
        world.resource_mut::<ViewState>().hud_hidden = false;
        {
            let mut sim = world.non_send_mut::<Simulation>();
            sim.advance(20, [[0; 4]; reverserally_core::bridge::MAX_PLAYERS])
                .unwrap();
            let viewer = sim.prepare_race_replay().unwrap().recv().unwrap().unwrap();
            sim.install_race_replay(viewer).unwrap();
        }
        let recorded = world
            .non_send::<Simulation>()
            .playback
            .as_ref()
            .unwrap()
            .reader
            .image
            .clone();
        let args = reverserally_core::Args::try_parse_from(["game"]).unwrap();
        let mut editor = reverserally_core::options_state::Editor::new(&args).unwrap();
        std::sync::Arc::make_mut(&mut editor.saved.keybinds.0)
            .insert("replay_controls".into(), vec!["Digit5".into()]);
        world.insert_resource(editor);
        world
            .run_system_once(reverserally_race_ui::replay_ui::paint)
            .unwrap();
        for (logical, physical, controls_hidden, hud_hidden) in [
            (Key::F1, KeyCode::F1, false, false),
            (Key::Character("?".into()), KeyCode::Slash, false, false),
            (Key::Character("5".into()), KeyCode::Digit5, true, false),
            (Key::Character("v".into()), KeyCode::KeyV, true, true),
            (Key::Character("5".into()), KeyCode::Digit5, false, true),
            (Key::Character("v".into()), KeyCode::KeyV, false, false),
            (Key::Character("5".into()), KeyCode::Digit5, true, false),
            (Key::Character("5".into()), KeyCode::Digit5, false, false),
        ] {
            world.resource_mut::<ButtonInput<KeyCode>>().reset_all();
            world.resource_mut::<ButtonInput<KeyCode>>().press(physical);
            world.resource_mut::<ButtonInput<Key>>().reset_all();
            world.resource_mut::<ButtonInput<Key>>().press(logical);
            // Exercise real playback first: it consumes logical key events.
            crate::render::check_drive_after(&mut world, Duration::ZERO);
            world.run_system_once(toggle_hud).unwrap();
            world
                .run_system_once(reverserally_race_ui::replay_ui::paint)
                .unwrap();
            assert!(
                world
                    .query::<&Text>()
                    .iter(&world)
                    .any(|t| t.0.contains("5 to hide"))
            );
            assert_eq!(world.resource::<ViewState>().hud_hidden, hud_hidden);
            assert_eq!(
                world.resource::<ViewState>().replay_controls_hidden,
                controls_hidden
            );
            let panel = world
                .query_filtered::<&Node, With<reverserally_race_ui::replay_ui::Panel>>()
                .single(&world)
                .unwrap();
            assert_eq!(
                panel.display,
                if controls_hidden {
                    Display::None
                } else {
                    Display::Flex
                }
            );
            let button = world
                .query_filtered::<Entity, With<reverserally_race_ui::replay_ui::FreeCameraButton>>()
                .single(&world)
                .unwrap();
            *world.get_mut::<Interaction>(button).unwrap() = Interaction::Pressed;
            world
                .run_system_once(reverserally_race_ui::replay_ui::input)
                .unwrap();
            assert_eq!(
                world
                    .resource::<reverserally_race_ui::replay_ui::Controls>()
                    .free_camera_toggle,
                !controls_hidden
            );
            world
                .resource_mut::<reverserally_race_ui::replay_ui::Controls>()
                .free_camera_toggle = false;
            *world.get_mut::<Interaction>(button).unwrap() = Interaction::None;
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
        }
        crate::render::stop(&mut world).unwrap();
    }
}
