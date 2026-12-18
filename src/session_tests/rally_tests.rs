use reverserally_game::settings::{QualifyingLength, QualifyingStart};
pub(crate) fn rally_sim(
    f: &Fixture,
    name: &str,
    humans: &[usize],
    count: usize,
) -> crate::simulation::Simulation {
    rally_sim_interval(f, name, humans, count, 3.)
}

fn rally_sim_interval(
    f: &Fixture,
    name: &str,
    humans: &[usize],
    count: usize,
    interval: f64,
) -> crate::simulation::Simulation {
    individual_start_sim(f, name, humans, count, interval, None)
}

fn individual_start_sim(
    f: &Fixture,
    name: &str,
    humans: &[usize],
    count: usize,
    interval: f64,
    qualifying: Option<reverserally_game::settings::QualifyingLength>,
) -> crate::simulation::Simulation {
    test_race_sim(
        f, name, humans, count, Some(interval),
        qualifying.map(|length| (length, QualifyingStart::Staggered)),
    )
}

fn test_race_sim(
    f: &Fixture,
    name: &str,
    humans: &[usize],
    count: usize,
    interval: Option<f64>,
    qualifying: Option<(QualifyingLength, QualifyingStart)>,
) -> crate::simulation::Simulation {
    test_race_sim_with(f, name, humans, count, interval, qualifying, |_| {})
}

fn test_race_sim_with(
    f: &Fixture,
    name: &str,
    humans: &[usize],
    count: usize,
    interval: Option<f64>,
    qualifying: Option<(QualifyingLength, QualifyingStart)>,
    configure: impl FnOnce(&mut reverserally_game::settings::GameSettings),
) -> crate::simulation::Simulation {
    use crate::simulation::Simulation;
    let skill = if interval.is_none() { 40 } else { 100 };
    let mut roster: Vec<_> = (0..count).map(|i| json!({
        "car":"test.car", "car_index":0, "name":format!("Driver {i}"),
        "controller":if humans.contains(&i) {"human"} else {"ai"}, "skill":if humans.contains(&i) {serde_json::Value::Null} else {json!(skill)},
        "grid_slot":i
    })).collect();
    for (i, entry) in roster.iter_mut().enumerate() {
        if entry["controller"] == "human" {
            entry.as_object_mut().unwrap().remove("skill");
            entry["input_slot"] = json!(humans.iter().position(|&h| h == i).unwrap());
        }
    }
    fs::write(
        f.0.join("roster.json"),
        serde_json::to_vec(&roster).unwrap(),
    )
    .unwrap();
    let mut config = reverserally_game::settings::GameSettings::default();
    config.game.rally = reverserally_game::settings::RallySettings {
        enabled: interval.is_some() && qualifying.is_none(),
        start_interval: interval.unwrap_or(3.),
    };
    config.game.qualifying.start = qualifying.map_or(QualifyingStart::Flying, |(_, start)| start);
    config.game.ai_skill_randomisation = 0;
    config.game.ai_skill_mode = reverserally_game::ai_skills::Mode::Fixed;
    config.game.use_track_weather = false;
    config.game.weather.set_preset(reverserally_game::weather::Preset::Clear);
    config.consumables.fuel_use = 0;
    config.consumables.tyre_wear = 0;
    config.consumables.damage = 0;
    config.consumables.car_collision_damage = 0;
    config.consumables.scenery_collision_damage = 0;
    configure(&mut config);
    fs::write(
        f.0.join("settings.json"),
        serde_json::to_vec(&config).unwrap(),
    )
    .unwrap();
    let (bridge, ready) = crate::bridge::Bridge::start(&f.0, json!({
        "roster":f.0.join("roster.json"),"track":f.0.join("test.trk"),"palette":f.0.join("test.pal"),
        "settings_file":f.0.join("settings.json"),"seed":123,"no_scenery":true,"laps":if qualifying.is_none() {Some(1)} else {None}, "qualifying":qualifying.map(|(length, _)| length),
        "ai_skill_assignment":f.skill_assignment(&config.game)
    })).unwrap();
    Simulation::new(bridge, ready, &f.0.join(name), json!({"mode":"interactive","recording":"rrr","diagnostic_replay":true, "points":reverserally_game::settings::Points::default()}), None, Some(1)).unwrap()
}

#[test]
fn rally_whole_second_interval_preserves_native_checkpoint_and_replay() {
    let f = Fixture::new();
    let mut sim = rally_sim_interval(&f, "whole-seconds.rrr", &[2], 3, 4.);
    let target = crate::simulation::RaceSkip::Countdown {
        driver: 2,
        tick: 590,
    };
    assert_eq!(sim.skip_target(), Some(target));
    assert!(sim.advance_skip(target, 1000).unwrap());
    assert_eq!(sim.current.source_tick, 590);
    assert_eq!(sim.current.released_at[1], Some(400));
    let checkpoint = sim.bridge.checkpoint().unwrap();
    let restored =
        reverserally_game::session::Session::from_checkpoint(checkpoint, &json!({})).unwrap();
    reverserally_game::assert_same_fields!(&restored.world, sim.bridge.world().unwrap());
    sim.finish("interrupted", None).unwrap();
    crate::replay::verify_binary(&f.0.join("whole-seconds.rrr"), true).unwrap();
}

fn assert_stage_worlds_equal(a: &crate::simulation::Simulation, b: &crate::simulation::Simulation) {
    reverserally_game::assert_same_fields!(a.bridge.world().unwrap(), b.bridge.world().unwrap());
    assert_eq!(
        serde_json::to_value(&a.race).unwrap(),
        serde_json::to_value(&b.race).unwrap()
    );
}

#[test]
fn rally_skip_stays_disabled_while_one_human_drives_and_another_waits() {
    let f = Fixture::new();
    let mut sim = rally_sim(&f, "humans.rrr", &[0, 2], 3);
    assert!(sim.skip_target().is_none());
    sim.advance(100, [[0; 4]; crate::bridge::MAX_PLAYERS])
        .unwrap();
    assert!(sim.skip_target().is_none());
    sim.finish("interrupted", None).unwrap();
}

#[test]
fn rally_skip_stops_at_last_humans_countdown_and_matches_every_watched_tick() {
    use crate::simulation::RaceSkip;
    let f = Fixture::new();
    let mut watched = rally_sim(&f, "watched.rrr", &[3], 4);
    let mut skipped = rally_sim(&f, "skipped.rrr", &[3], 4);
    let target = RaceSkip::Countdown {
        driver: 3,
        tick: 690,
    };
    assert_eq!(skipped.skip_target(), Some(target));
    let waiting = skipped.bridge.world().unwrap().cars[3].clone();
    for _ in 0..3000 {
        watched
            .advance_realtime(1, [[0; 4]; crate::bridge::MAX_PLAYERS])
            .unwrap();
        let done = skipped.advance_skip(target, 1).unwrap();
        assert_stage_worlds_equal(&watched, &skipped);
        if done {
            break;
        }
    }
    assert_eq!(skipped.race.as_ref().unwrap().elapsed_ticks, 690);
    assert!(skipped.skip_target().is_none());
    assert_eq!(crate::wave_start::lights(&skipped).unwrap().lit, 1);
    assert_eq!(skipped.bridge.world().unwrap().cars[3], waiting);
    let checkpoint = skipped.bridge.checkpoint().unwrap();
    let restored =
        reverserally_game::session::Session::from_checkpoint(checkpoint, &json!({})).unwrap();
    reverserally_game::assert_same_fields!(&restored.world, skipped.bridge.world().unwrap());
    let mut throttle = [[0; 4]; crate::bridge::MAX_PLAYERS];
    throttle[skipped.bridge.input_slots[3]][0] = 1;
    for _ in 0..211 {
        watched.advance_realtime(1, throttle).unwrap();
        skipped.advance(1, throttle).unwrap();
        assert_stage_worlds_equal(&watched, &skipped);
    }
    assert_eq!(skipped.current.released_at[3], Some(900));
    watched.finish("interrupted", None).unwrap();
    skipped.finish("interrupted", None).unwrap();
    crate::replay::verify_binary(&f.0.join("skipped.rrr"), true).unwrap();
}

#[cfg(feature = "android-spike")]
#[test]
fn android_skip_button_starts_and_cancels_a_rally_skip() {
    use crate::{
        android::touch::{SkipButton, SkipCaption, skip_control},
        race_ui::{Action, Flow, Phase},
        simulation::Simulation,
    };
    let f = Fixture::new();
    let mut sim = rally_sim(&f, "touch-skip.rrr", &[2], 3);
    sim.log.settings.android_app = true;
    let mut world = render_test_world();
    let mut args =
        Args::try_parse_from(["game", "--no-menu", "--no-scenery", "--sound-volume", "0"]).unwrap();
    args.data_dir = Some(f.0.clone());
    crate::render::start(&mut world, sim, &args).unwrap();
    world.init_resource::<UiScale>();
    world.resource_mut::<Flow>().phase = Phase::Racing;
    world.resource_mut::<crate::render::ViewState>().paused = false;
    let system = world.register_system(skip_control);
    world.run_system(system).unwrap();
    let button = world
        .query_filtered::<Entity, With<SkipButton>>()
        .single(&world)
        .unwrap();
    let caption = |world: &mut World| {
        world
            .query_filtered::<&Text, With<SkipCaption>>()
            .single(world)
            .unwrap()
            .0
            .clone()
    };
    let press = |world: &mut World| {
        *world.get_mut::<Interaction>(button).unwrap() = Interaction::None;
        world.run_system(system).unwrap();
        *world.get_mut::<Interaction>(button).unwrap() = Interaction::Pressed;
        world.run_system(system).unwrap();
        assert_eq!(world.resource::<Flow>().action, Some(Action::SkipWait));
        crate::render::check_drive_after(world, Duration::ZERO);
        world.run_system(system).unwrap();
    };
    assert_eq!(caption(&mut world), "Skip wait");
    assert_eq!(*world.get::<Visibility>(button).unwrap(), Visibility::Inherited);
    press(&mut world);
    assert!(world.resource::<Flow>().race_skip.is_some());
    assert_eq!(world.non_send::<Simulation>().bridge.tick, 32);
    assert_eq!(caption(&mut world), "Cancel");
    press(&mut world);
    assert!(world.resource::<Flow>().race_skip.is_none());
    assert_eq!(world.non_send::<Simulation>().bridge.tick, 32);
    // Paused, nothing can be skipped and the button hides.
    world.resource_mut::<Flow>().phase = Phase::Paused;
    world.run_system(system).unwrap();
    assert_eq!(*world.get::<Visibility>(button).unwrap(), Visibility::Hidden);
    world
        .non_send_mut::<Simulation>()
        .finish("interrupted", None)
        .unwrap();
}

#[cfg(feature = "android-spike")]
#[test]
fn android_offers_the_skip_to_results_once_every_player_has_stopped() {
    let f = Fixture::new();
    stage_circuit_assets(&f);
    let mut sim = test_race_sim_with(&f, "touch-results.rrr", &[0], 2, None, None, |config| {
        config.consumables.fuel_use = 1;
        config.consumables.terminal_damage = true;
    });
    sim.log.settings.android_app = true;
    let mut flow = crate::race_ui::Flow::new(true);
    flow.phase = crate::race_ui::Phase::Racing;
    let neutral = [[0; 4]; crate::bridge::MAX_PLAYERS];
    sim.advance(100, neutral).unwrap();
    let caption = crate::android::touch::skip_button;
    assert_eq!(caption(&sim, &flow, None), None);
    // A completed calibration leaves as desktop Confirm does, once there is
    // nothing to skip.
    let calibrated = reverserally_race_ui::skill_estimate::Estimate::complete_for_test();
    assert_eq!(
        caption(&sim, &flow, Some(&calibrated)),
        Some(("Continue", crate::race_ui::Action::Leave))
    );
    // The tank runs dry and terminal damage retires the only player.
    sim.bridge.world_mut().cars[0].state.set_u16(0xe0, 0);
    sim.advance(1, neutral).unwrap();
    assert_eq!(sim.skip_target(), Some(crate::simulation::RaceSkip::Results));
    for estimate in [None, Some(&calibrated)] {
        assert_eq!(
            caption(&sim, &flow, estimate),
            Some(("Skip to results", crate::race_ui::Action::SkipWait))
        );
    }
    flow.race_skip = Some(crate::simulation::RaceSkip::Results);
    assert_eq!(
        caption(&sim, &flow, None),
        Some(("Cancel", crate::race_ui::Action::SkipWait))
    );
    sim.finish("interrupted", None).unwrap();
}

#[test]
fn rally_skip_to_results_matches_normal_ai_simulation_and_removes_finishers() {
    use crate::simulation::RaceSkip;
    let f = Fixture::new();
    let assets = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("assets");
    fs::copy(assets.join("cars/RR/ReverseRally.car"), f.0.join("test.car")).unwrap();
    fs::copy(
        assets.join("tracks/RR/kaward.trk"),
        f.0.join("test.trk"),
    )
    .unwrap();
    let mut watched = rally_sim(&f, "ai-watched.rrr", &[], 3);
    let mut skipped = rally_sim(&f, "ai-skipped.rrr", &[], 3);
    let mut removed = false;
    for _ in 0..300 {
        if skipped.advance_skip(RaceSkip::Results, 32).unwrap() {
            break;
        }
        while watched.bridge.tick < skipped.bridge.tick {
            watched
                .advance_realtime(1, [[0; 4]; crate::bridge::MAX_PLAYERS])
                .unwrap();
        }
        assert_stage_worlds_equal(&watched, &skipped);
        let world = skipped.bridge.world().unwrap();
        removed |= (0..3).any(|i| world.start_grid.as_ref().unwrap().removed(i, world.tick));
    }
    while watched.bridge.tick < skipped.bridge.tick {
        watched
            .advance_realtime(1, [[0; 4]; crate::bridge::MAX_PLAYERS])
            .unwrap();
    }
    assert_stage_worlds_equal(&watched, &skipped);
    assert!(
        skipped.race.as_ref().unwrap().complete(),
        "AI did not complete stage"
    );
    assert!(
        removed,
        "first finisher should leave active traffic before the last finishes"
    );
    assert_eq!(skipped.race.as_ref().unwrap().finish_order.len(), 3);
    let checkpoint = skipped.bridge.checkpoint().unwrap();
    let restored =
        reverserally_game::session::Session::from_checkpoint(checkpoint, &json!({})).unwrap();
    reverserally_game::assert_same_fields!(&restored.world, skipped.bridge.world().unwrap());
    assert_eq!(skipped.bridge.world().unwrap().leader_lap, 0);
    watched.finish("completed", None).unwrap();
    skipped.finish("completed", None).unwrap();
    crate::replay::verify_binary(&f.0.join("ai-skipped.rrr"), true).unwrap();
}

#[cfg(feature = "android-spike")]
#[test]
fn android_continue_leaves_a_completed_calibration_as_confirm_does() {
    use crate::{
        android::touch::{SkipButton, SkipCaption, skip_control},
        race_ui::{Action, Flow, Phase},
    };
    let f = Fixture::new();
    stage_circuit_assets(&f);
    let mut sim = test_race_sim_with(&f, "touch-calibration.rrr", &[0], 2, None, None, |_| {});
    sim.log.settings.android_app = true;
    let mut world = render_test_world();
    let mut args =
        Args::try_parse_from(["game", "--no-menu", "--no-scenery", "--sound-volume", "0"]).unwrap();
    args.data_dir = Some(f.0.clone());
    crate::render::start(&mut world, sim, &args).unwrap();
    world.init_resource::<UiScale>();
    world.resource_mut::<Flow>().phase = Phase::Racing;
    world.resource_mut::<crate::render::ViewState>().paused = false;
    let system = world.register_system(skip_control);
    world.run_system(system).unwrap();
    let button = world
        .query_filtered::<Entity, With<SkipButton>>()
        .single(&world)
        .unwrap();
    assert_eq!(*world.get::<Visibility>(button).unwrap(), Visibility::Hidden);
    world.insert_resource(reverserally_race_ui::skill_estimate::Estimate::complete_for_test());
    world.run_system(system).unwrap();
    assert_eq!(*world.get::<Visibility>(button).unwrap(), Visibility::Inherited);
    let caption = world
        .query_filtered::<&Text, With<SkipCaption>>()
        .single(&world)
        .unwrap()
        .0
        .clone();
    assert_eq!(caption, "Continue");
    *world.get_mut::<Interaction>(button).unwrap() = Interaction::Pressed;
    world.run_system(system).unwrap();
    assert_eq!(world.resource::<Flow>().action, Some(Action::Leave));
    crate::render::check_drive_after(&mut world, Duration::ZERO);
    assert!(
        world
            .get_resource::<crate::quit::Prompt>()
            .is_some_and(|prompt| prompt.blocking()),
        "a session without a menu asks to quit, as desktop Confirm does"
    );
    world
        .non_send_mut::<crate::simulation::Simulation>()
        .finish("interrupted", None)
        .unwrap();
}

fn stage_circuit_assets(f: &Fixture) {
    let assets = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("assets");
    for (source, target) in [
        ("cars/RR/ReverseRally.car", "test.car"),
        ("tracks/RR/kaward.trk", "test.trk"),
        ("palettes/RR/ReverseRally.pal", "test.pal"),
    ] {
        fs::copy(assets.join(source), f.0.join(target)).unwrap();
    }
}

fn drive_circuit_to_cooldown(sim: &mut crate::simulation::Simulation) -> Vec<crate::bridge::InputFrame> {
    let mut bot = crate::multiplayer::TestBot::new(sim.bridge.world().unwrap(), 0, 100, 1).unwrap();
    let mut inputs = Vec::new();
    for _ in 0..6_000 {
        assert!(sim.skip_target().is_none());
        let race = sim.race.as_ref().unwrap();
        if race.racers[0].complete() {
            assert!(!race.complete());
            let neutral = [[0; 4]; crate::bridge::MAX_PLAYERS];
            sim.advance(1, neutral).unwrap();
            inputs.push(neutral);
            assert_eq!(sim.skip_target(), Some(crate::simulation::RaceSkip::Results));
            return inputs;
        }
        let mut keys = [[0; 4]; crate::bridge::MAX_PLAYERS];
        keys[0] = bot.controls(sim.bridge.world().unwrap(), &race.ai_context_typed(sim.bridge.tick)).unwrap();
        sim.advance(1, keys).unwrap();
        inputs.push(keys);
    }
    panic!("Player car did not finish the circuit");
}

#[test]
fn terminal_damage_stops_a_human_and_offers_the_skip_to_results() {
    let f = Fixture::new();
    stage_circuit_assets(&f);
    let mut sim = test_race_sim_with(&f, "terminal.rrr", &[0], 2, None, None, |config| {
        config.consumables.fuel_use = 1;
        config.consumables.terminal_damage = true;
    });
    assert!(sim.race.as_ref().unwrap().terminal_damage.is_some());
    let mut bot =
        crate::multiplayer::TestBot::new(sim.bridge.world().unwrap(), 0, 100, 1).unwrap();
    let mut drive = |sim: &mut crate::simulation::Simulation| {
        let race = sim.race.as_ref().unwrap();
        let mut keys = [[0; 4]; crate::bridge::MAX_PLAYERS];
        keys[0] = bot
            .controls(sim.bridge.world().unwrap(), &race.ai_context_typed(sim.bridge.tick))
            .unwrap();
        sim.advance(1, keys).unwrap();
    };
    for _ in 0..500 {
        drive(&mut sim);
    }
    let speed = |sim: &crate::simulation::Simulation| {
        let v = sim.bridge.world().unwrap().cars[0].state.vec(0x64);
        (v[0] * v[0] + v[2] * v[2]).sqrt()
    };
    assert!(speed(&sim) > 5., "the player car should be under way: {}", speed(&sim));
    assert!(sim.skip_target().is_none());
    // The tank runs dry.
    sim.bridge.world_mut().cars[0].state.set_u16(0xe0, 0);
    drive(&mut sim);
    let racer = &sim.race.as_ref().unwrap().racers[0];
    assert!(racer.retired && racer.dnf);
    assert_eq!(sim.skip_target(), Some(crate::simulation::RaceSkip::Results));
    // Neither the driver nor recovery moves it, and it stays solid for
    // almost three seconds.
    let retired_at = sim.bridge.world().unwrap().retired_at[0].unwrap();
    for _ in 0..280 {
        sim.queue_recovery(1).unwrap();
        drive(&mut sim);
    }
    let world = sim.bridge.world().unwrap();
    assert!(!world.removed(0) && !world.ghost(0) && !sim.left_track(0));
    assert!(speed(&sim) < 0.05, "retired car still moving: {}", speed(&sim));
    let parked = world.cars[0].state.vec(0x58);
    // Then it leaves the track, as a rally finisher does.
    for _ in 0..40 {
        drive(&mut sim);
    }
    let world = sim.bridge.world().unwrap();
    assert!(world.tick - retired_at >= reverserally_game::physics::world::RETIRED_REMOVAL_TICKS);
    assert!(world.removed(0) && world.waiting(0) && world.ghost(0) && sim.left_track(0));
    assert_eq!(crate::render::car_opacity(&sim, 0, 100.), 0.);
    assert_eq!(crate::render::car_opacity(&sim, 1, 100.), 1.);
    let moved = world.cars[0].state.vec(0x58);
    assert!((moved[0] - parked[0]).hypot(moved[2] - parked[2]) < 0.01);
    let checkpoint = sim.bridge.checkpoint().unwrap();
    let restored =
        reverserally_game::session::Session::from_checkpoint(checkpoint, &json!({})).unwrap();
    reverserally_game::assert_same_fields!(&restored.world, sim.bridge.world().unwrap());
    let mut done = false;
    for _ in 0..1_000 {
        if sim.advance_skip(crate::simulation::RaceSkip::Results, 32).unwrap() {
            done = true;
            break;
        }
    }
    assert!(done, "the AI did not finish");
    let race = sim.race.as_ref().unwrap();
    assert!(race.complete());
    assert_eq!(race.finish_order, [1]);
    let points = reverserally_game::settings::Points::default();
    let classification = race.classification(&points, None);
    assert_eq!(
        (classification[0].position, classification[0].status.as_str(), classification[0].points),
        (None, "dnf", 0)
    );
    sim.finish("completed", None).unwrap();
}

#[test]
fn circuit_skip_uses_confirm_and_opens_results_at_the_last_crossing() {
    use bevy::ecs::system::RunSystemOnce;
    use crate::{race_ui::{Flow, Phase}, simulation::Simulation};
    let f = Fixture::new();
    stage_circuit_assets(&f);
    let mut skipped = test_race_sim(&f, "circuit-skipped.rrr", &[0], 2, None, None);
    let mut watched = test_race_sim(&f, "circuit-watched.rrr", &[0], 2, None, None);
    skipped.wait_for_race_confirmation = true;
    for keys in drive_circuit_to_cooldown(&mut skipped) {
        watched.advance(1, keys).unwrap();
    }
    assert_stage_worlds_equal(&watched, &skipped);

    let mut world = render_test_world();
    let args = Args::parse_from(["game", "--no-menu", "--no-scenery", "--sound-volume", "0"]);
    crate::render::start(&mut world, skipped, &args).unwrap();
    world.resource_mut::<Flow>().phase = Phase::Racing;
    world.resource_mut::<crate::render::ViewState>().paused = false;
    world.init_resource::<crate::options::Editor>();
    std::sync::Arc::make_mut(&mut world.resource_mut::<crate::options::Editor>().saved.keybinds.0)
        .insert("confirm".into(), vec!["F3".into()]);
    world.run_system_once(crate::race_ui::paint).unwrap();
    assert!(
        world
            .query::<&crate::ui_theme::Notice>()
            .iter(&world)
            .any(|t| t.0 == "Press F3 to skip to results")
    );

    // The default controller Start resolves to both Confirm and Pause.
    let mut keys = world.resource_mut::<ButtonInput<Key>>();
    keys.press(Key::Escape);
    keys.press(Key::Enter);
    for _ in 0..190 {
        crate::render::check_drive_after(&mut world, Duration::ZERO);
        if world.resource::<Flow>().phase == Phase::Results {
            break;
        }
        assert!(world.resource::<Flow>().race_skip.is_some());
    }
    let skipped = world.non_send::<Simulation>();
    assert_eq!(world.resource::<Flow>().phase, Phase::Results);
    assert!(world.resource::<Flow>().race_skip.is_none());
    assert!(skipped.race_confirmed && skipped.finished);
    assert_eq!(skipped.race.as_ref().unwrap().finish_order.len(), 2);
    while watched.bridge.tick < skipped.bridge.tick {
        watched.advance(1, [[0; 4]; crate::bridge::MAX_PLAYERS]).unwrap();
    }
    assert_stage_worlds_equal(&watched, skipped);
    watched.finish("completed", None).unwrap();
    crate::replay::verify_binary(&f.0.join("circuit-skipped.rrr"), true).unwrap();
}

#[test]
fn rally_short_intervals_stop_before_compressed_lights_and_preserve_every_tick() {
    // Gaps under 2.1 s compress the lights; 3 s shows them at full length,
    // as every longer gap does.
    for seconds in [1., 2., 3.] {
        let f = Fixture::new();
        let interval = seconds as u64 * 100;
        let duration = interval.min(210);
        let mut watched = rally_sim_interval(&f, "watched.rrr", &[2], 3, seconds);
        let mut skipped = rally_sim_interval(&f, "skipped.rrr", &[2], 3, seconds);
        let target = crate::simulation::RaceSkip::Countdown {
            driver: 2,
            tick: interval * 2 - duration,
        };
        assert_eq!(skipped.skip_target(), Some(target));
        while skipped.current.source_tick < interval * 2 - duration {
            watched
                .advance_realtime(1, [[0; 4]; crate::bridge::MAX_PLAYERS])
                .unwrap();
            skipped.advance_skip(target, 1).unwrap();
            assert_stage_worlds_equal(&watched, &skipped);
        }
        assert!(skipped.skip_target().is_none());
        assert_eq!(crate::wave_start::lights(&skipped).unwrap().lit, 1);
        let mut throttle = [[0; 4]; crate::bridge::MAX_PLAYERS];
        throttle[skipped.bridge.input_slots[2]][0] = 1;
        for tick in 0..=duration {
            if tick < duration {
                assert_eq!(
                    crate::wave_start::lights(&skipped).unwrap().lit,
                    1 + (tick * 3 / duration).min(2) as u32
                );
            }
            watched.advance_realtime(1, throttle).unwrap();
            skipped.advance(1, throttle).unwrap();
            assert_stage_worlds_equal(&watched, &skipped);
        }
        assert_eq!(skipped.current.released_at[2], Some(interval * 2));
        let checkpoint = skipped.bridge.checkpoint().unwrap();
        let restored =
            reverserally_game::session::Session::from_checkpoint(checkpoint, &json!({})).unwrap();
        reverserally_game::assert_same_fields!(&restored.world, skipped.bridge.world().unwrap());
        watched.finish("interrupted", None).unwrap();
        skipped.finish("interrupted", None).unwrap();
        crate::replay::verify_binary(&f.0.join("skipped.rrr"), true).unwrap();
    }
}

#[test]
fn rally_season_times_replace_points_for_grids_champions_reload_and_repeats() {
    use crate::seasons::{DriverResult, RoundResult};
    use reverserally_game::settings::StartingOrder;
    let f = Fixture::new();
    let mut world = season_world(&f, "legacy");
    let mut season = world.resource_mut::<Season>();
    season.args.preferences.game.rally.enabled = true;
    let saved = season.saved.as_mut().unwrap();
    let config = &mut saved.config;
    config.rally.enabled = true;
    config.ai_skill_assignments.fill(None);
    let result = |times: [u64; 2], finish_order| RoundResult {
        session_ended: true,
        finish_order,
        lap_meters: None,
        drivers: times
            .into_iter()
            .map(|ticks| DriverResult {
                laps_led: 0,
                points: 0,
                elapsed_ticks: ticks,
                lap_ticks: vec![ticks],
                penalty_laps: Vec::new(),
                retired: false,
            })
            .collect(),
    };
    config.results[0] = Some(result([1000, 1200], vec![0, 1]));
    config.results[1] = Some(result([1500, 1100], vec![1, 0]));
    config.validate().unwrap();
    assert_eq!(config.starting_grid(1), [0, 1]);
    assert_eq!(config.starting_grid(2), [1, 0]);
    config.starting_order = StartingOrder::PointsReversed;
    assert_eq!(config.starting_grid(1), [1, 0]);
    assert_eq!(config.starting_grid(2), [0, 1]);
    config.starting_order = StartingOrder::Random;
    assert_eq!(config.starting_grid(2), config.starting_grid(2));
    config.starting_order = StartingOrder::Points;
    config.results[2] = Some(result([100, 500], vec![1]));
    config.results[2].as_mut().unwrap().drivers[0]
        .lap_ticks
        .clear();
    config.validate().unwrap();
    assert_eq!(config.stage_total(0, 3), (1, 2600));
    assert_eq!(config.stage_total(1, 3), (0, 2800));
    // Missed-checkpoint penalties add to stage totals on completed laps.
    let penalties = &mut config.results[0].as_mut().unwrap().drivers[0].penalty_laps;
    *penalties = vec![1];
    config.validate().unwrap();
    assert_eq!(config.stage_total(0, 3), (1, 3100));
    config.results[0].as_mut().unwrap().drivers[0].penalty_laps = vec![2];
    assert!(config.validate().is_err());
    config.results[0].as_mut().unwrap().drivers[0].penalty_laps = Vec::new();
    let roster: Vec<_> = config
        .driver_ids
        .iter()
        .map(|id| reverserally_game::session::Driver {
            profile_id: Some(id.clone()),
            statistics_epoch: Some(0),
            ..Default::default()
        })
        .collect();
    let awards = config.profile_result(&roster).unwrap().awards;
    assert_eq!(awards[0].position, 2);
    assert_eq!(awards[1].position, 1);
    assert!(awards.iter().all(|a| a.points == 0));
    config.write(&saved.path, false).unwrap();
    let restored = crate::seasons::SavedSeason::read(&saved.path).unwrap();
    assert_eq!(restored.stage_total(1, 3), (0, 2800));
    assert_eq!(restored.starting_grid(2), [1, 0]);
    season.race = 3;
    season.tracks.clear();
    season.round_points = Some(vec![0; 2]);
    assert_eq!(season.champions(), [1]);
    season.repeat_round().unwrap();
    assert_eq!(season.stage_total(1), (0, 2300));
    assert!(season.champions().is_empty());
    let config = &mut season.saved.as_mut().unwrap().config;
    config.results[1].as_mut().unwrap().drivers[1].points = 1;
    assert!(config.validate().is_err());
}

#[test]
fn staggered_qualifying_skip_preserves_world_clocks_checkpoint_and_replay() {
    use reverserally_game::settings::QualifyingDistance;
    for distance in [QualifyingDistance::Laps, QualifyingDistance::Minutes] {
        let f = Fixture::new();
        let length = Some(QualifyingLength {
            distance,
            length: 1,
        });
        let mut watched = individual_start_sim(&f, "qualifying-watched.rrr", &[2], 3, 4., length);
        let mut skipped = individual_start_sim(&f, "qualifying-skipped.rrr", &[2], 3, 4., length);
        let target = crate::simulation::RaceSkip::Countdown {
            driver: 2,
            tick: 590,
        };
        assert_eq!(skipped.skip_target(), Some(target));
        assert!(skipped.advance_skip(target, 1000).unwrap());
        watched
            .advance(590, [[0; 4]; crate::bridge::MAX_PLAYERS])
            .unwrap();
        reverserally_game::assert_same_fields!(watched.bridge.world().unwrap(), skipped.bridge.world().unwrap());
        assert_eq!(
            serde_json::to_value(&watched.race).unwrap(),
            serde_json::to_value(&skipped.race).unwrap()
        );
        assert!(skipped.bridge.world().unwrap().hotlap);
        assert!(skipped.race.as_ref().unwrap().qualifying);
        assert!(!skipped.race.as_ref().unwrap().rally);
        assert_eq!(skipped.current.released_at[1], Some(400));
        // Stop on the release tick, then observe the first driven tick.
        skipped
            .advance(211, [[0; 4]; crate::bridge::MAX_PLAYERS])
            .unwrap();
        assert_eq!(skipped.race.as_ref().unwrap().racers[2].start_tick, 800);
        let restored = reverserally_game::session::Session::from_checkpoint(
            skipped.bridge.checkpoint().unwrap(),
            &json!({}),
        )
        .unwrap();
        reverserally_game::assert_same_fields!(&restored.world, skipped.bridge.world().unwrap());
        watched.finish("interrupted", None).unwrap();
        skipped.finish("interrupted", None).unwrap();
        crate::replay::verify_binary(&f.0.join("qualifying-skipped.rrr"), true).unwrap();
    }
}

#[test]
fn staggered_qualifying_finishes_ai_field_and_regenerates_complete_results() {
    use reverserally_game::settings::QualifyingDistance;
    for distance in [QualifyingDistance::Laps, QualifyingDistance::Minutes] {
        let f = Fixture::new();
        let assets = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("assets");
        fs::copy(assets.join("cars/RR/ReverseRally.car"), f.0.join("test.car")).unwrap();
        fs::copy(
            assets.join("tracks/RR/kaward.trk"),
            f.0.join("test.trk"),
        )
        .unwrap();
        let mut sim = individual_start_sim(
            &f,
            "qualifying-finish.rrr",
            &[],
            3,
            3.,
            Some(QualifyingLength {
                distance,
                length: 1,
            }),
        );
        for _ in 0..1000 {
            if sim
                .advance_skip(crate::simulation::RaceSkip::Results, 32)
                .unwrap()
            {
                break;
            }
        }
        let race = sim.race.as_ref().unwrap();
        assert!(race.complete());
        assert_eq!(race.finish_order, race.qualifying_order());
        assert!(race.racers.iter().all(|r| r.best_lap().is_some() && !r.dnf));
        assert!(race.racers[1].start_tick >= 300);
        sim.finish("completed", None).unwrap();
        crate::replay::verify_binary(&f.0.join("qualifying-finish.rrr"), true).unwrap();
    }
}

#[test]
fn solo_qualifying_runs_ai_before_tick_zero_and_preserves_results_in_replays() {
    use reverserally_game::settings::QualifyingDistance;
    for distance in [QualifyingDistance::Laps, QualifyingDistance::Minutes] {
        let f = Fixture::new();
        let assets = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("assets");
        fs::copy(assets.join("cars/RR/ReverseRally.car"), f.0.join("test.car")).unwrap();
        // Both human cars follow the same first 300 ticks with or without the AI.
        fs::copy(assets.join("tracks/RR/Lakewai HL.trk"), f.0.join("test.trk")).unwrap();

        let length = QualifyingLength { distance, length: 1 };
        let mut solo = test_race_sim(
            &f, "solo.rrr", &[0, 2], 3, Some(3.), Some((length, QualifyingStart::Solo)),
        );
        let mut flying = test_race_sim(
            &f, "flying.rrr", &[0, 2], 3, Some(3.), Some((length, QualifyingStart::Flying)),
        );
        let race = solo.race.as_ref().unwrap();
        assert_eq!(solo.current.source_tick, 0);
        assert_eq!(race.qualifying_order()[0], 1);
        assert!(!race.complete());
        assert!(!race.racers[0].prequalified && !race.racers[2].prequalified);
        assert!(race.racers[1].prequalified && !race.racers[1].dnf);
        assert!(race.racers[1].best_lap().is_some());
        assert_eq!(race.racers[1].record_laps().count(), 0);
        assert_eq!(solo.initial.cars[..3], flying.initial.cars[..3]);
        assert_eq!(solo.current.released_at[..3], [Some(0), None, Some(0)]);
        let race_at_launch = race.clone();
        let initial_ai = serde_json::to_value(&race.racers[1]).unwrap();

        let mut controls = [[0; 4]; crate::bridge::MAX_PLAYERS];
        controls[0][0] = 1;
        controls[2][0] = 1;
        solo.advance(300, controls).unwrap();
        flying.advance(300, controls).unwrap();
        assert_eq!(solo.current.cars[0], flying.current.cars[0]);
        assert_eq!(solo.current.cars[2], flying.current.cars[2]);
        assert_eq!(solo.current.cars[1].values[..19], solo.initial.cars[1].values[..19]);
        assert!(solo.remaining() > 0);
        assert_eq!(solo.race.as_ref().unwrap().qualifying_finish_tick, None);
        let checkpoint = solo.bridge.checkpoint().unwrap();
        let restored = reverserally_game::session::Session::from_checkpoint(checkpoint, &json!({})).unwrap();
        reverserally_game::assert_same_fields!(&restored.world, solo.bridge.world().unwrap());

        let mut final_race = solo.race.clone().unwrap();
        final_race.end_qualifying().unwrap();
        assert_eq!(final_race.finish_order, [1, 0, 2]);
        let rewound = crate::race::recording::restore_parked(
            crate::race::recording::capture(&Some(race_at_launch.clone())).unwrap(),
            &mut solo.race.clone(),
            &solo.race,
        ).unwrap().unwrap();
        assert_eq!(serde_json::to_value(&rewound.racers[1]).unwrap(), initial_ai);

        solo.finish("interrupted", None).unwrap();
        flying.finish("interrupted", None).unwrap();
        let path = f.0.join("solo.rrr");
        crate::replay::verify_binary(&path, true).unwrap();
        let mut replay = crate::simulation::Simulation::open_replay(&path, &f.0.join("unused.rrr")).unwrap();
        for tick in [300, 0, 150, 1] {
            replay.seek_replay(tick).unwrap();
            let race = replay.race.as_ref().unwrap();
            assert_eq!(serde_json::to_value(&race.racers[1]).unwrap(), initial_ai);
            assert_eq!(race.qualifying_order()[0], 1);
        }
    }
}
