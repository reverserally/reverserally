//! Race cursor visibility and replay/custom camera flight; never changes the native world.
use crate::input::ShortcutInput;
use bevy::{
    input::mouse::{AccumulatedMouseMotion, MouseScrollUnit, MouseWheel},
    prelude::*,
    window::{CursorGrabMode, CursorOptions},
};
use reverserally_engine::lap_database::cameras::Pose;

pub fn frame(pose: Pose, aspect: f32) -> (Transform, Projection) {
    (
        Transform::from_translation(Vec3::from_array(pose.position))
            .with_rotation(Quat::from_euler(EulerRot::YXZ, pose.yaw, pose.pitch, 0.)),
        Projection::Perspective(PerspectiveProjection {
            fov: pose.fov,
            aspect_ratio: aspect.max(0.1),
            near: 0.1,
            far: 5000.,
            ..default()
        }),
    )
}

#[derive(Resource)]
pub struct FreeCamera {
    flight: Option<Flight>,
    saved_cursor: Option<CursorOptions>,
    drone_speed: f32,
}

impl Default for FreeCamera {
    fn default() -> Self {
        Self {
            flight: None,
            saved_cursor: None,
            drone_speed: 25.,
        }
    }
}

struct Flight {
    pose: Transform,
    yaw: f32,
    pitch: f32,
    fov: f32,
    velocity: Vec3,
    target_yaw: f32,
    target_pitch: f32,
}

impl Flight {
    fn new(pose: Transform, projection: &Projection) -> Self {
        let forward = *pose.forward();
        // The right vector retains the heading even when looking straight down/up.
        let right = *pose.right();
        let yaw = (-right.z).atan2(right.x);
        let pitch = forward.y.clamp(-1., 1.).asin();
        let fov = match projection {
            Projection::Perspective(p) => p.fov,
            _ => 60_f32.to_radians(),
        };
        Self {
            pose: Transform::from_translation(pose.translation).with_rotation(Quat::from_euler(
                EulerRot::YXZ,
                yaw,
                pitch,
                0.,
            )),
            yaw,
            pitch,
            fov,
            velocity: Vec3::ZERO,
            target_yaw: yaw,
            target_pitch: pitch,
        }
    }

    fn input(&mut self, keys: &ButtonInput<KeyCode>, mouse: Vec2, dt: f32, speed: f32) {
        let dt = dt.clamp(0., 0.1);
        if mouse.x != 0. {
            self.target_yaw = (self.target_yaw - mouse.x * 0.003).rem_euclid(std::f32::consts::TAU);
        }
        if mouse.y != 0. {
            self.target_pitch = (self.target_pitch - mouse.y * 0.003)
                .clamp(-89_f32.to_radians(), 89_f32.to_radians());
        }
        let blend = -(-dt / 0.12).exp_m1();
        let difference = self.target_yaw - self.yaw;
        self.yaw += difference.sin().atan2(difference.cos()) * blend;
        self.pitch += (self.target_pitch - self.pitch) * blend;
        self.pose.rotation = Quat::from_euler(EulerRot::YXZ, self.yaw, self.pitch, 0.);
        let axis = |positive, negative, forward, backward| {
            f32::from(keys.pressed(positive) || keys.pressed(forward))
                - f32::from(keys.pressed(negative) || keys.pressed(backward))
        };
        let heading = Quat::from_rotation_y(self.yaw);
        let movement = heading
            * Vec3::NEG_Z
            * axis(
                KeyCode::KeyW,
                KeyCode::KeyS,
                KeyCode::ArrowUp,
                KeyCode::ArrowDown,
            )
            + heading
                * Vec3::X
                * axis(
                    KeyCode::KeyD,
                    KeyCode::KeyA,
                    KeyCode::ArrowRight,
                    KeyCode::ArrowLeft,
                )
            + Vec3::Y * axis(KeyCode::KeyE, KeyCode::KeyQ, KeyCode::KeyE, KeyCode::KeyQ);
        let speed = if shifted(keys) { speed * 4. } else { speed };
        let target = movement.normalize_or_zero() * speed;
        // Integrate exponential acceleration exactly for this frame's target.
        // Releasing a key eases to a hover, independent of the render rate.
        let blend = -(-dt / 0.25).exp_m1();
        self.pose.translation += target * dt + (self.velocity - target) * (0.25 * blend);
        self.velocity += (target - self.velocity) * blend;
    }

    /// Narrows (positive) or widens the lens by scroll-wheel steps, scaling the
    /// view's half-width tangent by the race camera's per-step zoom factor.
    fn zoom(&mut self, steps: f32) {
        if steps == 0. || !steps.is_finite() {
            return;
        }
        let factor = (-steps.clamp(-50., 50.) * 0.12).exp();
        let fov = 2. * ((self.fov * 0.5).tan() * factor).atan();
        // A pasted or stored lens outside the range never jumps the wrong way.
        self.fov = if steps > 0. {
            fov.max(MIN_FOV.min(self.fov))
        } else {
            fov.min(MAX_FOV.max(self.fov))
        };
    }

    fn quarter_turn(&mut self, turn: i8, track_size: f32) {
        use std::f32::consts::{FRAC_PI_2, TAU};
        let sign = f32::from(turn);
        let rotate = |v: Vec3| Vec3::new(sign * v.z, v.y, -sign * v.x);
        // Render space mirrors track Z. Rotate about the middle of the track square.
        let center = Vec3::new(track_size * 0.5, 0., -track_size * 0.5);
        self.pose.translation = center + rotate(self.pose.translation - center);
        self.velocity = rotate(self.velocity);
        self.yaw = (self.yaw + sign * FRAC_PI_2).rem_euclid(TAU);
        self.target_yaw = self.yaw;
    }

    fn suspend(&mut self) {
        self.velocity = Vec3::ZERO;
        self.target_yaw = self.yaw;
        self.target_pitch = self.pitch;
    }
}

const MIN_FOV: f32 = 5. * std::f32::consts::PI / 180.;
const MAX_FOV: f32 = 120. * std::f32::consts::PI / 180.;

fn shifted(keys: &ButtonInput<KeyCode>) -> bool {
    keys.pressed(KeyCode::ShiftLeft) || keys.pressed(KeyCode::ShiftRight)
}

impl FreeCamera {
    pub fn set_pose(&mut self, pose: Pose) {
        self.set_moving_pose(pose, Vec3::ZERO);
    }

    /// A sampled flight supplies the microphone's velocity in world units per second.
    pub fn set_moving_pose(&mut self, pose: Pose, velocity: Vec3) {
        self.flight = Some(Flight {
            pose: frame(pose, 1.).0,
            yaw: pose.yaw,
            pitch: pose.pitch,
            fov: pose.fov,
            velocity,
            target_yaw: pose.yaw,
            target_pitch: pose.pitch,
        });
    }

    pub fn begin(&mut self, pose: Transform, projection: &Projection) {
        self.flight = Some(Flight::new(pose, projection));
    }

    pub fn stop(&mut self) {
        self.flight = None;
    }

    pub fn pose(&self) -> Option<Pose> {
        self.flight.as_ref().map(|flight| Pose {
            position: flight.pose.translation.to_array(),
            yaw: flight.yaw,
            pitch: flight.pitch,
            fov: flight.fov,
        })
    }
    pub fn enabled(&self) -> bool {
        self.flight.is_some()
    }

    /// How fast the camera flies, in metres per second, while it flies.
    pub fn velocity(&self) -> Option<Vec3> {
        self.flight.as_ref().map(|flight| flight.velocity)
    }

    pub fn drone_speed(&self) -> f32 {
        self.drone_speed
    }

    fn toggle(&mut self, pose: Transform, projection: &Projection) {
        if self.enabled() {
            self.stop();
        } else {
            self.begin(pose, projection);
        }
    }

    pub fn frame(&self, aspect: f32) -> Option<(Transform, Projection)> {
        self.pose().map(|pose| frame(pose, aspect))
    }

    fn cursor(&mut self, cursor: &mut CursorOptions, capture: bool) {
        if capture {
            if self.saved_cursor.is_none() {
                self.saved_cursor = Some(cursor.clone());
            }
            cursor.grab_mode = CursorGrabMode::Locked;
            cursor.visible = false;
        } else if let Some(saved) = self.saved_cursor.take() {
            *cursor = saved;
        }
    }
}

/// The same comma-separated value is accepted by the replay CLI.
pub fn cli_value(pose: Pose) -> String {
    format!(
        "{:.2}, {:.2}, {:.2}, {:.2}, {:.2}, {:.2}",
        pose.position[0],
        pose.position[1],
        pose.position[2],
        pose.yaw.to_degrees(),
        pose.pitch.to_degrees(),
        pose.fov.to_degrees(),
    )
}

pub fn reset(world: &mut World) {
    if !world.contains_resource::<FreeCamera>() {
        return;
    }
    world.resource_scope(|world, mut free: Mut<FreeCamera>| {
        for mut cursor in world.query::<&mut CursorOptions>().iter_mut(world) {
            free.cursor(&mut cursor, false);
            cursor.visible = true;
        }
        free.flight = None;
    });
}

/// Runs after transport, including the frame that returns to the race or menu.
type FlightInput<'w> = (
    Res<'w, ButtonInput<KeyCode>>,
    Res<'w, ButtonInput<MouseButton>>,
    Res<'w, AccumulatedMouseMotion>,
    Res<'w, Time<Real>>,
);
type SessionContext<'w> = (
    Option<NonSend<'w, crate::simulation::Simulation>>,
    Option<Res<'w, crate::race_flow::Flow>>,
    Option<Res<'w, crate::options_state::Editor>>,
    Option<Res<'w, crate::menu_shared::ReturnToMenu>>,
    Option<Res<'w, crate::custom_camera::CustomCamera>>,
    Option<Res<'w, crate::loading::Screen>>,
    Option<Res<'w, crate::quit::Prompt>>,
);

pub fn update(
    mut free: ResMut<FreeCamera>,
    mut controls: ResMut<crate::replay_shared::Controls>,
    input: FlightInput<'_>,
    mut wheels: MessageReader<MouseWheel>,
    mut window: Single<(Entity, &Window, &mut CursorOptions)>,
    camera: Query<(&Transform, &Projection), With<crate::render_shared::FollowCamera>>,
    session: SessionContext<'_>,
) {
    let (keys, mouse, motion, time) = input;
    let wheel: f32 = wheels
        .read()
        .filter(|e| e.window == window.0)
        .map(|e| {
            e.y / match e.unit {
                MouseScrollUnit::Line => 1.,
                MouseScrollUnit::Pixel => 50.,
            }
        })
        .sum();
    let (sim, flow, options, leaving, custom, loading, quit) = session;
    let hotkeys = crate::input::shortcuts(options.as_deref());
    let resolved = hotkeys.flight_keys(&keys);
    let replay = sim.as_ref().is_some_and(|s| s.playback.is_some()) && leaving.is_none();
    let adjusting = custom.as_ref().is_some_and(|c| c.editing());
    let unobstructed = custom.as_ref().is_none_or(|c| !c.saving())
        && leaving.is_none()
        && loading.is_none()
        && quit.as_ref().is_none_or(|q| !q.blocking())
        && window.1.focused
        && flow
            .as_ref()
            .is_none_or(|f| f.save_dialog.is_none() && f.confirmation.is_none())
        && options.as_ref().is_none_or(|e| !e.open);
    let allowed = (replay || adjusting) && unobstructed;
    let flight_allowed = allowed && options.as_ref().is_none_or(|e| !e.controller_navigation);
    let toggle = std::mem::take(&mut controls.free_camera_toggle)
        || hotkeys.just_pressed(&keys, "free_camera");
    if !replay && !adjusting {
        free.flight = None;
    } else if replay
        && allowed
        && toggle
        && let Ok((pose, projection)) = camera.single()
    {
        free.toggle(*pose, projection);
    }
    let capture = flight_allowed && free.enabled() && mouse.pressed(MouseButton::Right);
    // Ignore the click's initial motion; locking the cursor can warp its position.
    let mut look = if capture && free.saved_cursor.is_some() {
        motion.delta
    } else {
        Vec2::ZERO
    };
    if flight_allowed && free.enabled() {
        look += Vec2::new(
            f32::from(hotkeys.pressed(&keys, "rotate_right"))
                - f32::from(hotkeys.pressed(&keys, "rotate_left")),
            f32::from(hotkeys.pressed(&keys, "tilt_down"))
                - f32::from(hotkeys.pressed(&keys, "tilt_up")),
        ) * time.delta_secs()
            * 600.;
    }
    free.cursor(&mut window.2, capture);
    let racing = sim.as_ref().is_some_and(|s| s.playback.is_none())
        && !adjusting
        && flow.as_ref().is_some_and(|f| {
            matches!(
                f.phase,
                crate::race_flow::Phase::Countdown | crate::race_flow::Phase::Racing
            )
        });
    let visible = !(capture || racing && unobstructed);
    if window.2.visible != visible {
        window.2.visible = visible;
    }
    if allowed && free.enabled() {
        let direction = i8::from(hotkeys.just_pressed(&keys, "flight_faster"))
            - i8::from(hotkeys.just_pressed(&keys, "flight_slower"));
        free.drone_speed = (free.drone_speed * 1.25_f32.powi(direction.into())).clamp(1., 200.);
    }
    let speed = free.drone_speed;
    if let Some(flight) = &mut free.flight {
        if flight_allowed {
            let turn = i8::from(hotkeys.just_pressed(&keys, "flight_turn_left"))
                - i8::from(hotkeys.just_pressed(&keys, "flight_turn_right"));
            if turn != 0
                && let Some(sim) = &sim
            {
                flight.quarter_turn(turn, f32::from(sim.log.launch.track.world_size));
                look.x = 0.;
            }
            // Holding a key supplies four wheel steps per second, as in the race camera.
            let keys_zoom = f32::from(hotkeys.pressed(&keys, "zoom_in"))
                - f32::from(hotkeys.pressed(&keys, "zoom_out"));
            let wheel = if wheel.is_finite() { wheel } else { 0. };
            flight.zoom(wheel + keys_zoom * 4. * time.delta_secs().clamp(0., 0.1));
            flight.input(&resolved, look, time.delta_secs(), speed);
        } else {
            flight.suspend();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::Parser;

    #[test]
    fn toggling_drone_restores_normal_camera_and_retains_speed_on_reentry() {
        let mut free = FreeCamera::default();
        free.toggle(Transform::from_xyz(1., 2., 3.), &Projection::default());
        free.drone_speed = 10.;
        free.toggle(Transform::default(), &Projection::default());
        assert!(!free.enabled());
        free.toggle(Transform::from_xyz(4., 5., 6.), &Projection::default());
        assert_eq!(free.pose().unwrap().position, [4., 5., 6.]);
        assert_eq!(free.drone_speed(), 10.);
        assert_eq!(free.flight.as_ref().unwrap().velocity, Vec3::ZERO);
    }

    #[test]
    fn displayed_replay_camera_restores_pose_and_stays_fixed_without_input() {
        for pitch in [-0.4, std::f32::consts::FRAC_PI_2] {
            let pose = Pose {
                position: [-12.345678, 50.12345, -98.76543],
                yaw: -0.7,
                pitch,
                fov: 1.234567,
            };
            let args = crate::Args::try_parse_from([
                "game",
                "--watch",
                "test.rrr",
                "--replay-camera",
                &cli_value(pose),
            ])
            .unwrap();
            let restored = args.replay_camera.unwrap();
            assert!(
                Vec3::from_array(restored.position)
                    .abs_diff_eq(Vec3::from_array(pose.position), 0.0051)
            );
            assert!((restored.yaw - pose.yaw).abs() <= 0.0051_f32.to_radians());
            assert!((restored.pitch - pose.pitch).abs() <= 0.0051_f32.to_radians());
            assert!((restored.fov - pose.fov).abs() <= 0.0051_f32.to_radians());
            let mut free = FreeCamera::default();
            free.set_pose(restored);
            let before = free.frame(1.6).unwrap();
            free.flight
                .as_mut()
                .unwrap()
                .input(&ButtonInput::default(), Vec2::ZERO, 0.02, 25.);
            assert_eq!(free.frame(1.6).unwrap().0, before.0);
            let Projection::Perspective(projection) = before.1 else {
                panic!()
            };
            assert_eq!(projection.fov, restored.fov);
            assert_eq!(projection.aspect_ratio, 1.6);
        }
    }

    #[test]
    fn flight_keeps_wasd_horizontal_and_qe_vertical_at_every_pitch() {
        for yaw in [0., 0.7, -2.] {
            for pitch in [-90_f32, -89., -45., 0., 45., 89., 90.] {
                let pose = Transform::from_xyz(10., 50., -20.).with_rotation(Quat::from_euler(
                    EulerRot::YXZ,
                    yaw,
                    pitch.to_radians(),
                    0.,
                ));
                let heading = Quat::from_rotation_y(yaw);
                for (key, direction) in [
                    (KeyCode::KeyW, heading * Vec3::NEG_Z),
                    (KeyCode::KeyS, heading * Vec3::Z),
                    (KeyCode::KeyA, heading * Vec3::NEG_X),
                    (KeyCode::KeyD, heading * Vec3::X),
                    (KeyCode::KeyQ, Vec3::NEG_Y),
                    (KeyCode::KeyE, Vec3::Y),
                ] {
                    let mut keys = ButtonInput::default();
                    keys.press(key);
                    let mut flight = Flight::new(pose, &Projection::default());
                    flight.input(&keys, Vec2::ZERO, 0.1, 25.);
                    let movement = flight.pose.translation - pose.translation;
                    let distance = 25. * (0.1 - 0.25 * (1. - (-0.4_f32).exp()));
                    assert!(movement.abs_diff_eq(direction * distance, 1e-5));
                }
            }
        }
    }
}
