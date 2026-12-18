use super::*;
use crate::{
    input::{controller_app, controller_button},
    race_ui::{Flow, Phase},
    render::ViewState,
    simulation::Simulation,
};
use bevy::input::gamepad::*;
use reverserally_game::gamepad::Gamepads;
use serde_json::json;

fn transfer_pads(app: &mut App, world: &mut World) {
    world.insert_resource(app.world_mut().remove_resource::<Gamepads>().unwrap());
}
fn return_pads(app: &mut App, world: &mut World) {
    app.insert_resource(world.remove_resource::<Gamepads>().unwrap());
}

fn controller_world(fixture: &session_tests::Fixture) -> World {
    let path = fixture.0.join("roster.json");
    let mut roster: serde_json::Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    roster[0]["bindings"] = json!(profiles::gamepad_bindings(0));
    roster[0]["recovery_binding"] = json!("Pad1:South");
    fs::write(path, serde_json::to_vec(&roster).unwrap()).unwrap();
    let world = session_tests::control_input_world(fixture, true, false, false, false, 2.);
    assert_eq!(
        world.non_send::<Simulation>().bridge.bindings[0],
        profiles::gamepad_bindings(0)
    );
    assert_eq!(
        world.non_send::<Simulation>().bridge.recovery_bindings[0].as_deref(),
        Some("Pad1:South")
    );
    world
}

#[test]
fn gamepad_live_driving_pause_taps_and_scripts_preserve_complete_world_and_replay() {
    let fixture = session_tests::Fixture::new();
    let mut world = controller_world(&fixture);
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
    let (mut app, entity) = controller_app();
    controller_button(&mut app, entity, GamepadButton::RightTrigger2, 1.);
    app.update();
    transfer_pads(&mut app, &mut world);
    let mut throttle = [[0; 4]; crate::bridge::MAX_PLAYERS];
    throttle[0][0] = 1;
    let neutral = [[0; 4]; crate::bridge::MAX_PLAYERS];
    let check = |world: &World, oracle: &crate::bridge::Bridge| {
        assert_eq!(
            world
                .non_send::<Simulation>()
                .bridge
                .world()
                .unwrap()
                .fields(),
            oracle.world().unwrap().fields()
        );
    };
    crate::render::check_drive_after(&mut world, Duration::from_millis(20));
    oracle.step(&[throttle; 2], None).unwrap();
    check(&world, &oracle);
    world.resource_mut::<Flow>().phase = Phase::Paused;
    world.resource_mut::<ViewState>().paused = true;
    crate::render::check_drive_after(&mut world, Duration::from_millis(20));
    check(&world, &oracle);
    world.resource_mut::<Flow>().phase = Phase::Racing;
    world.resource_mut::<ViewState>().paused = false;
    crate::render::check_drive_after(&mut world, Duration::from_millis(20));
    oracle.step(&[neutral; 2], None).unwrap();
    check(&world, &oracle);
    // Returning to neutral rearms the queue. A tap between physics ticks applies once.
    return_pads(&mut app, &mut world);
    controller_button(&mut app, entity, GamepadButton::RightTrigger2, 0.);
    app.update();
    transfer_pads(&mut app, &mut world);
    crate::render::check_drive_after(&mut world, Duration::ZERO);
    return_pads(&mut app, &mut world);
    controller_button(&mut app, entity, GamepadButton::RightTrigger2, 1.);
    controller_button(&mut app, entity, GamepadButton::RightTrigger2, 0.);
    app.update();
    transfer_pads(&mut app, &mut world);
    crate::render::check_drive_after(&mut world, Duration::ZERO);
    return_pads(&mut app, &mut world);
    app.update();
    transfer_pads(&mut app, &mut world);
    crate::render::check_drive_after(&mut world, Duration::from_millis(20));
    oracle.step(&[throttle, neutral], None).unwrap();
    check(&world, &oracle);
    // Real raw axis events and both triggers must reach every fixed tick
    // and survive full replay regeneration with exactly the same world.
    return_pads(&mut app, &mut world);
    controller_button(&mut app, entity, GamepadButton::RightTrigger2, 0.75);
    controller_button(&mut app, entity, GamepadButton::LeftTrigger2, 0.25);
    app.world_mut()
        .write_message(RawGamepadEvent::Axis(RawGamepadAxisChangedEvent::new(
            entity,
            GamepadAxis::LeftStickX,
            -0.375,
        )));
    app.update();
    transfer_pads(&mut app, &mut world);
    let mut analog = neutral;
    analog[0] = [75, 25, 37, 0].map(reverserally_game::physics::controls::encode);
    crate::render::check_drive_after(&mut world, Duration::from_millis(20));
    oracle.step(&[analog; 2], None).unwrap();
    check(&world, &oracle);
    // At 10% deadzone the same 37.5% deflection gives 30% steering.
    // The headless world and replay consume the final input exactly once.
    world.resource_mut::<Gamepads>().set_stick_deadzone(10);
    analog[0] = [75, 25, 30, 0].map(reverserally_game::physics::controls::encode);
    crate::render::check_drive_after(&mut world, Duration::from_millis(20));
    oracle.step(&[analog; 2], None).unwrap();
    check(&world, &oracle);
    // Live throttle cannot replace a script's neutral controls.
    return_pads(&mut app, &mut world);
    controller_button(&mut app, entity, GamepadButton::RightTrigger2, 1.);
    app.update();
    transfer_pads(&mut app, &mut world);
    world.non_send_mut::<Simulation>().script = Some(vec![neutral; 128]);
    world.non_send_mut::<Simulation>().limit = Some(128);
    crate::render::check_drive_after(&mut world, Duration::from_millis(20));
    oracle.step(&[neutral; 2], None).unwrap();
    check(&world, &oracle);
    crate::render::stop(&mut world).unwrap();
    crate::replay::verify_binary(&source, true).unwrap();
}

#[test]
fn gamepad_starts_briefing_and_samples_binary_countdown_throttle() {
    let fixture = session_tests::Fixture::new();
    let mut world = controller_world(&fixture);
    let (mut app, entity) = controller_app();
    controller_button(&mut app, entity, GamepadButton::RightTrigger2, 1.);
    app.update();
    transfer_pads(&mut app, &mut world);
    crate::render::check_drive_after(&mut world, Duration::ZERO);
    assert_eq!(world.resource::<Flow>().phase, Phase::Countdown);
    crate::render::check_drive_after(&mut world, Duration::from_millis(2100));
    assert_eq!(world.resource::<Flow>().phase, Phase::Racing);
    assert_eq!(world.resource::<Flow>().start_hold.counters[0], 211);
    assert_eq!(world.non_send::<Simulation>().bridge.tick, 0);
    crate::render::stop(&mut world).unwrap();
}
