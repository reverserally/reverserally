//! Ordered controller events reduced to binary controls before the fixed-tick queue.
use crate::profiles::{GAMEPAD_CONTROLS, gamepad_binding};
use bevy::{
    input::{
        InputSystems,
        gamepad::{GamepadConnectionEvent, GamepadEvent},
    },
    prelude::*,
};

pub struct ControllerPlugin;
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct Collect;
impl Plugin for ControllerPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Gamepads>()
            .add_systems(PreUpdate, collect.after(InputSystems).in_set(Collect));
    }
}

#[derive(Default)]
struct Pad {
    entity: Option<Entity>,
    connected: bool,
    held: [bool; GAMEPAD_CONTROLS.len()],
    pressed: [bool; GAMEPAD_CONTROLS.len()],
    blocked: bool,
    press_order: Vec<usize>,
}

/// Slots never compact on disconnect. Reconnecting the same entity reuses its slot;
/// a new controller takes the first vacant slot. Connection order assigns numbers.
#[derive(Resource, Default)]
pub struct Gamepads {
    pads: [Pad; crate::physics::world::MAX_DRIVERS],
    disconnected: [bool; crate::physics::world::MAX_DRIVERS],
}

impl Gamepads {
    pub fn connected(&self, slot: usize) -> bool {
        self.pads.get(slot).is_some_and(|pad| pad.connected)
    }
    pub fn disconnected(&self, binding: &str) -> bool {
        gamepad_binding(binding).is_some_and(|(slot, _)| self.disconnected[slot])
    }
    pub fn held(&self, binding: &str) -> bool {
        gamepad_binding(binding).is_some_and(|(slot, control)| {
            let pad = &self.pads[slot];
            pad.connected && !pad.blocked && pad.held[control]
        })
    }

    pub fn pressed(&self, binding: &str) -> bool {
        gamepad_binding(binding).is_some_and(|(slot, control)| {
            let pad = &self.pads[slot];
            pad.connected && !pad.blocked && pad.pressed[control]
        })
    }

    pub fn capture_inputs(&self, slot: usize, edges: bool) -> Vec<String> {
        let Some(pad) = self
            .pads
            .get(slot)
            .filter(|pad| pad.connected && !pad.blocked)
        else {
            return Vec::new();
        };
        let controls: Vec<_> = if edges {
            pad.press_order.clone()
        } else {
            pad.held
                .iter()
                .enumerate()
                .filter_map(|(i, held)| held.then_some(i))
                .collect()
        };
        controls
            .into_iter()
            .map(|i| format!("Pad{}:{}", slot + 1, GAMEPAD_CONTROLS[i]))
            .collect()
    }
    pub fn capture(&self) -> Option<String> {
        self.pads.iter().enumerate().find_map(|(slot, pad)| {
            (pad.connected && !pad.blocked)
                .then(|| {
                    pad.pressed
                        .iter()
                        .position(|p| *p)
                        .map(|control| format!("Pad{}:{}", slot + 1, GAMEPAD_CONTROLS[control]))
                })
                .flatten()
        })
    }

    fn begin_frame(&mut self) {
        self.disconnected.fill(false);
        for pad in &mut self.pads {
            pad.pressed.fill(false);
            pad.press_order.clear();
        }
    }

    fn event(&mut self, event: &GamepadEvent) {
        if let GamepadEvent::Connection(event) = event {
            if event.disconnected() {
                if let Some((slot, pad)) = self
                    .pads
                    .iter_mut()
                    .enumerate()
                    .find(|(_, p)| p.entity == Some(event.gamepad))
                {
                    pad.connected = false;
                    pad.held.fill(false);
                    pad.pressed.fill(false);
                    pad.blocked = true;
                    self.disconnected[slot] = true;
                }
            } else {
                if self
                    .pads
                    .iter()
                    .any(|p| p.entity == Some(event.gamepad) && p.connected)
                {
                    return;
                }
                let slot = self
                    .pads
                    .iter()
                    .position(|p| p.entity == Some(event.gamepad))
                    .or_else(|| self.pads.iter().position(|p| !p.connected));
                if let Some(slot) = slot {
                    self.pads[slot] = Pad {
                        entity: Some(event.gamepad),
                        connected: true,
                        blocked: true,
                        ..default()
                    };
                }
            }
            return;
        }
        let (entity, name, value, axis) = match event {
            GamepadEvent::Button(e) => (e.entity, format!("{:?}", e.button), e.value, false),
            GamepadEvent::Axis(e) => (e.entity, format!("{:?}", e.axis), e.value, true),
            GamepadEvent::Connection(_) => unreachable!(),
        };
        let Some(pad) = self
            .pads
            .iter_mut()
            .find(|p| p.entity == Some(entity) && p.connected)
        else {
            return;
        };
        // Reject non-finite values as neutral. Hysteresis avoids chatter near the threshold.
        let value = if value.is_finite() { value } else { 0. };
        for (i, control) in GAMEPAD_CONTROLS.iter().enumerate() {
            let strength = if axis {
                if control.strip_suffix('-') == Some(name.as_str()) {
                    -value
                } else if control.strip_suffix('+') == Some(name.as_str()) {
                    value
                } else {
                    continue;
                }
            } else if *control == name {
                value
            } else {
                continue;
            };
            let held = strength >= if pad.held[i] { 0.35 } else { 0.5 };
            if held && !pad.held[i] && !pad.press_order.contains(&i) {
                pad.press_order.push(i);
            }
            pad.pressed[i] |= held && !pad.held[i];
            pad.held[i] = held;
        }
    }

    fn finish_frame(&mut self, focused: bool) {
        for pad in &mut self.pads {
            if !focused {
                pad.blocked = true;
            }
            if pad.blocked {
                if focused && !pad.held.iter().any(|v| *v) && !pad.pressed.iter().any(|v| *v) {
                    pad.blocked = false;
                }
                pad.pressed.fill(false);
            }
        }
    }
}

fn collect(
    mut pads: ResMut<Gamepads>,
    mut connections: MessageReader<GamepadConnectionEvent>,
    mut events: MessageReader<GamepadEvent>,
    windows: Query<&Window>,
) {
    pads.begin_frame();
    // Gilrs reports already-connected devices at startup only through this stream.
    // Runtime connections also appear in the ordered event stream below.
    for event in connections.read() {
        pads.event(&GamepadEvent::Connection(event.clone()));
    }
    for event in events.read() {
        pads.event(event);
    }
    pads.finish_frame(windows.iter().all(|window| window.focused));
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::input::{ButtonState, InputPlugin, gamepad::*};

    fn connection(entity: Entity, connected: bool) -> GamepadEvent {
        GamepadConnectionEvent::new(
            entity,
            if connected {
                GamepadConnection::Connected {
                    name: "Xbox test".into(),
                    vendor_id: None,
                    product_id: None,
                }
            } else {
                GamepadConnection::Disconnected
            },
        )
        .into()
    }
    fn axis(entity: Entity, value: f32) -> GamepadEvent {
        GamepadAxisChangedEvent::new(entity, GamepadAxis::LeftStickX, value).into()
    }
    fn button(entity: Entity, button: GamepadButton, value: f32) -> GamepadEvent {
        GamepadButtonChangedEvent::new(
            entity,
            button,
            if value >= 0.5 {
                ButtonState::Pressed
            } else {
                ButtonState::Released
            },
            value,
        )
        .into()
    }
    fn frame(pads: &mut Gamepads, events: &[GamepadEvent], focused: bool) {
        pads.begin_frame();
        for event in events {
            pads.event(event);
        }
        pads.finish_frame(focused);
    }

    #[test]
    fn gamepad_thresholds_hysteresis_directions_and_short_taps() {
        let mut world = World::new();
        let entity = world.spawn_empty().id();
        let mut pads = Gamepads::default();
        frame(&mut pads, &[connection(entity, true)], true);
        frame(&mut pads, &[axis(entity, 0.49)], true);
        assert!(!pads.held("Pad1:LeftStickX+"));
        frame(&mut pads, &[axis(entity, 0.5)], true);
        assert!(pads.held("Pad1:LeftStickX+"));
        assert!(pads.pressed("Pad1:LeftStickX+"));
        frame(&mut pads, &[axis(entity, 0.4)], true);
        assert!(pads.held("Pad1:LeftStickX+"));
        assert!(!pads.pressed("Pad1:LeftStickX+"));
        frame(&mut pads, &[axis(entity, -0.8)], true);
        assert!(!pads.held("Pad1:LeftStickX+"));
        assert!(pads.held("Pad1:LeftStickX-"));
        frame(&mut pads, &[axis(entity, 0.)], true);
        frame(
            &mut pads,
            &[
                axis(entity, -1.),
                axis(entity, 0.),
                button(entity, GamepadButton::RightTrigger2, 1.),
                button(entity, GamepadButton::RightTrigger2, 0.),
            ],
            true,
        );
        assert!(!pads.held("Pad1:LeftStickX-"));
        assert!(pads.pressed("Pad1:LeftStickX-"));
        assert!(!pads.held("Pad1:RightTrigger2"));
        assert!(pads.pressed("Pad1:RightTrigger2"));
        frame(&mut pads, &[], true);
        assert!(pads.capture().is_none());
        frame(&mut pads, &[axis(entity, f32::NAN)], true);
        assert!(!pads.held("Pad1:LeftStickX-"));
    }

    #[test]
    fn gamepad_disconnect_keeps_other_slots_and_reconnect_and_focus_require_neutral() {
        let mut world = World::new();
        let a = world.spawn_empty().id();
        let b = world.spawn_empty().id();
        let mut pads = Gamepads::default();
        frame(&mut pads, &[connection(a, true), connection(b, true)], true);
        frame(
            &mut pads,
            &[
                button(a, GamepadButton::South, 1.),
                button(b, GamepadButton::DPadLeft, 1.),
            ],
            true,
        );
        frame(&mut pads, &[connection(a, false)], true);
        assert!(pads.disconnected("Pad1:South"));
        assert!(!pads.held("Pad1:South"));
        assert!(pads.held("Pad2:DPadLeft"));
        frame(
            &mut pads,
            &[connection(a, true), button(a, GamepadButton::South, 1.)],
            true,
        );
        assert!(!pads.held("Pad1:South"));
        frame(&mut pads, &[], true);
        assert!(!pads.held("Pad1:South"));
        frame(&mut pads, &[button(a, GamepadButton::South, 0.)], true);
        frame(&mut pads, &[button(a, GamepadButton::South, 1.)], true);
        assert!(pads.pressed("Pad1:South"));
        frame(&mut pads, &[], false);
        frame(&mut pads, &[], true);
        assert!(!pads.held("Pad1:South"));
        assert!(!pads.held("Pad2:DPadLeft"));
        frame(
            &mut pads,
            &[
                button(a, GamepadButton::South, 0.),
                button(b, GamepadButton::DPadLeft, 0.),
            ],
            true,
        );
        frame(&mut pads, &[button(b, GamepadButton::DPadLeft, 1.)], true);
        assert!(pads.pressed("Pad2:DPadLeft"));
        frame(
            &mut pads,
            &[button(b, GamepadButton::DPadLeft, 0.), connection(b, false)],
            true,
        );
        assert!(!pads.pressed("Pad2:DPadLeft"));
    }

    #[test]
    fn gamepad_plugin_handles_startup_connections_and_ordered_raw_taps() {
        let mut app = App::new();
        app.add_plugins((InputPlugin, ControllerPlugin));
        let entity = app.world_mut().spawn_empty().id();
        let GamepadEvent::Connection(event) = connection(entity, true) else {
            unreachable!()
        };
        // Actual Gilrs startup emits only a typed connection event, not RawGamepadEvent.
        app.world_mut().write_message(event);
        app.update();
        for value in [1., 0.] {
            app.world_mut().write_message(RawGamepadEvent::Button(
                RawGamepadButtonChangedEvent::new(entity, GamepadButton::South, value),
            ));
            app.world_mut()
                .write_message(RawGamepadEvent::Axis(RawGamepadAxisChangedEvent::new(
                    entity,
                    GamepadAxis::LeftStickX,
                    -value,
                )));
        }
        app.update();
        let pads = app.world().resource::<Gamepads>();
        assert!(pads.pressed("Pad1:South"));
        assert!(pads.pressed("Pad1:LeftStickX-"));
        assert!(!pads.held("Pad1:South"));
        assert!(!pads.held("Pad1:LeftStickX-"));
        app.update();
        assert!(app.world().resource::<Gamepads>().capture().is_none());
    }
}
