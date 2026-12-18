//! Raw axis magnitudes drive the car. Bevy's filtered events drive UI and shortcuts.
use crate::physics::controls::{encode, with_tap};
use crate::profiles::{GAMEPAD_CONTROLS, gamepad_binding};
use bevy::{
    input::{
        InputSystems,
        gamepad::{GamepadConnectionEvent, GamepadEvent, RawGamepadEvent},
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
    analog: [Analog; GAMEPAD_CONTROLS.len()],
    blocked: bool,
    press_order: Vec<usize>,
}

#[derive(Clone, Copy, Default)]
struct Analog {
    raw: f32,
    percent: u8,
    tap: u8,
    blocked: bool,
}

impl Analog {
    fn calibrated(&self, deadzone: u8) -> u8 {
        // Keep GR1's truncation after mapping the remaining
        // half-axis to the full range. Zero preserves the original rounding.
        let percent = self.raw * 100.;
        if deadzone == 0 {
            return percent as u8;
        }
        let cut = f32::from(deadzone);
        ((percent - cut).max(0.) * 100. / (100. - cut)) as u8
    }

    fn sample(&mut self, value: f32, deadzone: u8) {
        self.raw = if value.is_finite() {
            value.clamp(0., 1.)
        } else {
            0.
        };
        let percent = self.calibrated(deadzone);
        if value < 0. || !value.is_finite() {
            // Moving onto the opposite half-axis supersedes the earlier direction.
            self.tap = 0;
        } else if percent != 0 && (self.percent == 0 || self.tap != 0) {
            self.tap = percent;
        }
        self.percent = percent;
    }
}

/// Slots never compact on disconnect. Reconnecting the same entity reuses its slot;
/// a new controller takes the first vacant slot. Connection order assigns numbers.
#[derive(Resource, Default)]
pub struct Gamepads {
    stick_deadzone: u8,
    pads: [Pad; crate::physics::world::MAX_DRIVERS],
    disconnected: [bool; crate::physics::world::MAX_DRIVERS],
}

impl Gamepads {
    pub fn set_stick_deadzone(&mut self, deadzone: u8) {
        if self.stick_deadzone == deadzone {
            return;
        }
        self.stick_deadzone = deadzone;
        // A stationary stick may never emit another event after a settings edit.
        for pad in &mut self.pads {
            for (name, axis) in GAMEPAD_CONTROLS.iter().zip(&mut pad.analog) {
                if name.contains("Stick") {
                    axis.percent = axis.calibrated(deadzone);
                    axis.tap = 0;
                }
            }
        }
    }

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

    /// Encoded held value and short press, in that order.
    pub fn driving(&self, binding: &str) -> (u8, u8) {
        let Some((slot, control)) = gamepad_binding(binding) else {
            return (0, 0);
        };
        let pad = &self.pads[slot];
        if !pad.connected || pad.blocked {
            return (0, 0);
        }
        let name = GAMEPAD_CONTROLS[control];
        if name.ends_with(['+', '-']) || matches!(name, "LeftTrigger2" | "RightTrigger2") {
            let axis = pad.analog[control];
            if axis.blocked {
                (0, 0)
            } else {
                (encode(axis.percent), encode(axis.tap))
            }
        } else {
            (u8::from(pad.held[control]), u8::from(pad.pressed[control]))
        }
    }

    pub fn driving_now(&self, binding: &str) -> u8 {
        let (held, tap) = self.driving(binding);
        with_tap(held, tap)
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
            for axis in &mut pad.analog {
                axis.tap = 0;
            }
        }
    }

    fn raw(&mut self, event: &RawGamepadEvent) {
        let (entity, name, value) = match event {
            RawGamepadEvent::Axis(e) => (e.gamepad, format!("{:?}", e.axis), e.value),
            RawGamepadEvent::Button(e)
                if matches!(
                    e.button,
                    GamepadButton::LeftTrigger2 | GamepadButton::RightTrigger2
                ) =>
            {
                (e.gamepad, format!("{:?}", e.button), e.value)
            }
            _ => return,
        };
        let Some(pad) = self
            .pads
            .iter_mut()
            .find(|p| p.connected && p.entity == Some(entity))
        else {
            return;
        };
        let deadzone = if name.contains("Stick") {
            self.stick_deadzone
        } else {
            0
        };
        for (control, axis) in GAMEPAD_CONTROLS.iter().zip(&mut pad.analog) {
            if *control == name || control.strip_suffix('+') == Some(name.as_str()) {
                axis.sample(value, deadzone);
            } else if control.strip_suffix('-') == Some(name.as_str()) {
                axis.sample(-value, deadzone);
            }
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
            for axis in &mut pad.analog {
                if pad.blocked || axis.blocked {
                    axis.blocked = !focused || axis.percent != 0 || axis.tap != 0;
                    axis.tap = 0;
                }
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
    mut raw: MessageReader<RawGamepadEvent>,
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
    for event in raw.read() {
        pads.raw(event);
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
    fn analog_stick_uses_latest_half_and_requires_neutral_after_focus_loss() {
        let mut world = World::new();
        let entity = world.spawn_empty().id();
        let mut pads = Gamepads::default();
        frame(&mut pads, &[connection(entity, true)], true);
        let mut sample = |values: &[f32], focused| {
            pads.begin_frame();
            for &value in values {
                pads.raw(&RawGamepadEvent::Axis(RawGamepadAxisChangedEvent::new(
                    entity,
                    GamepadAxis::LeftStickX,
                    value,
                )));
            }
            pads.finish_frame(focused);
            ["Pad1:LeftStickX-", "Pad1:LeftStickX+"].map(|b| pads.driving_now(b))
        };
        assert_eq!(sample(&[-1., 1.], true), [0, 1]);
        assert_eq!(sample(&[0., -0.25], false), [0, 0]);
        assert_eq!(sample(&[], true), [0, 0]);
        assert_eq!(sample(&[0.], true), [0, 0]);
        assert_eq!(sample(&[-0.25], true), [encode(25), 0]);
        assert_eq!(sample(&[f32::NAN], true), [0, 0]);
        assert_eq!(sample(&[327. / 32767.], true), [0, 0]);
        assert_eq!(sample(&[328. / 32767.], true), [0, encode(1)]);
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
