//! Presentation-only camera state; never modifies simulation state or inputs.
use crate::CameraMode;
use bevy::camera::ScalingMode;
use bevy::prelude::*;
use serde::Serialize;

pub use reverserally_visual::track_camera::TrackCamera;
use reverserally_visual::track_camera::TrackCameraFrame as _;

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Settings {
    pub match_track_camera: bool,
    pub tilt: f32,
    pub rotation: f32,
    pub span: f32,
    pub dynamic: bool,
    pub dynamic_pan: bool,
    pub mode: CameraMode,
    pub default_preset: u32,
}

/// Chase framing as Camera settings store it: view height and whole degrees.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Chase {
    pub view_height: u32,
    pub tilt: u32,
    pub rotation: u32,
    pub dynamic_zoom: bool,
    pub dynamic_pan: bool,
}

impl Settings {
    pub fn from_args(args: &crate::Args) -> Self {
        Self {
            match_track_camera: args.match_track_camera,
            tilt: args.camera_tilt as f32,
            span: args.view_height as f32,
            dynamic: args.dynamic_zoom,
            dynamic_pan: args.dynamic_pan,
            rotation: args.camera_rotation as f32,
            mode: args.camera_mode(),
            default_preset: args.preferences.camera.default_preset,
        }
    }

    pub fn follow_angles(&self, track: Option<TrackCamera>) -> (f32, f32) {
        if self.match_track_camera
            && let Some(track) = track
        {
            (
                track.angle.rem_euclid(360.),
                track.rotation.rem_euclid(360.),
            )
        } else {
            (self.tilt, self.rotation)
        }
    }

    pub fn chase(&self) -> Chase {
        Chase {
            view_height: (self.span.round() as u32).clamp(6, 200),
            tilt: (self.tilt.round() as u32).clamp(15, 90),
            rotation: self.rotation.round() as u32 % 360,
            dynamic_zoom: self.dynamic,
            dynamic_pan: self.dynamic_pan,
        }
    }
}

/// Horizontal motion in renderer coordinates (physics Z reflected).
#[derive(Clone, Copy, Default)]
pub struct Motion {
    pub velocity: Vec2,
    pub player: usize,
    pub generation: u64,
}

/// A bounded, uniformly spaced copy of the authored racing line. Used only to
/// guide presentation towards the next section, never to steer the car.
struct TrackRoute {
    points: Vec<Vec2>,
    spacing: f32,
}

impl TrackRoute {
    fn new(line: &[[u16; 2]], size: f32) -> Option<Self> {
        if line.len() < 3 || !size.is_finite() || size <= 0. {
            return None;
        }
        let points: Vec<_> = line
            .iter()
            .map(|p| Vec2::new(p[0] as f32, -(p[1] as f32)) * (size / 1024.))
            .collect();
        let mut lengths = vec![0.];
        for i in 0..points.len() {
            lengths.push(lengths[i] + points[i].distance(points[(i + 1) % points.len()]));
        }
        let total = *lengths.last()?;
        if total < 1. {
            return None;
        }
        let spacing = total / 256.;
        let mut segment = 0;
        let samples = (0..256)
            .map(|i| {
                let distance = i as f32 * spacing;
                while segment + 1 < points.len() && lengths[segment + 1] <= distance {
                    segment += 1;
                }
                let t = (distance - lengths[segment])
                    / (lengths[segment + 1] - lengths[segment]).max(1e-6);
                points[segment].lerp(points[(segment + 1) % points.len()], t)
            })
            .collect();
        Some(Self {
            points: samples,
            spacing,
        })
    }

    fn at(&self, distance: f32) -> Vec2 {
        let index = (distance / self.spacing).rem_euclid(self.points.len() as f32);
        // Floating-point remainder can round up to the divisor at the seam.
        let i = index.floor() as usize % self.points.len();
        self.points[i].lerp(self.points[(i + 1) % self.points.len()], index.fract())
    }

    fn nearest(&self, position: Vec2) -> Option<(f32, f32)> {
        if !position.is_finite() {
            return None;
        }
        let mut nearest = (f32::INFINITY, 0.);
        for i in 0..self.points.len() {
            let a = self.points[i];
            let delta = self.points[(i + 1) % self.points.len()] - a;
            let t = ((position - a).dot(delta) / delta.length_squared().max(1e-6)).clamp(0., 1.);
            let distance = position.distance_squared(a + delta * t);
            let along = (i as f32 + t) * self.spacing;
            if distance < nearest.0 {
                nearest = (distance, along);
            }
        }
        Some(nearest)
    }

    fn scale(&self, position: Vec2, span: f32) -> f32 {
        let Some(nearest) = self.nearest(position) else {
            return 1.;
        };
        // A fixed spatial horizon avoids braking/acceleration changing framing.
        // Bias the neighborhood ahead so bends affect zoom before their apex.
        let horizon = span.min(self.spacing * self.points.len() as f32 * 0.35);
        let behind = self.at(nearest.1 - horizon * 0.2);
        let ahead = self.at(nearest.1 + horizon * 0.8);
        let straightness = (behind.distance(ahead) / horizon).clamp(0., 1.);
        let t = ((straightness - 0.55) / 0.45).clamp(0., 1.);
        // Far off the line, return gradually to the user's ordinary chase view.
        let proximity = (1. - nearest.0.sqrt() / horizon.max(1.)).clamp(0., 1.);
        1. + 0.45 * t * t * (3. - 2. * t) * proximity
    }
}

#[derive(Resource)]
pub struct Rig {
    pub custom: Option<reverserally_engine::lap_database::cameras::Pose>,
    pub presets: [Option<reverserally_engine::lap_database::cameras::Pose>; 9],
    launch: Settings,
    pub settings: Settings,
    /// Chase framing last saved or applied from settings.
    remembered: Settings,
    /// Settings seen by the previous settled-change check.
    observed: Settings,
    follow_available: bool,
    track: Option<TrackCamera>,
    track_zoom: f32,
    track_zoom_display: f32,
    span: f32,
    route: Option<TrackRoute>,
    dynamic_scale: f32,
    tilt: f32,
    rotation: f32,
    pan: Vec2,
    pan_velocity: Vec2,
    pan_target: Option<(u64, usize)>,
    snap: bool,
}

pub struct CameraInput {
    pub changed: bool,
    pub cycled_to: Option<CameraMode>,
}

impl Rig {
    pub fn update_preferences(&mut self, update: impl Fn(&mut Settings)) {
        let previous = self.launch;
        update(&mut self.launch);
        update(&mut self.settings);
        update(&mut self.remembered);
        if previous.match_track_camera != self.launch.match_track_camera
            || (previous.tilt, previous.rotation) != (self.launch.tilt, self.launch.rotation)
        {
            (self.settings.tilt, self.settings.rotation) =
                self.remembered.follow_angles(self.track);
        }
        self.set_follow_available(self.follow_available);
    }

    pub fn set_follow_available(&mut self, available: bool) {
        self.follow_available = available;
        if !available {
            for settings in [&mut self.launch, &mut self.settings] {
                if settings.mode == CameraMode::Follow {
                    settings.mode = CameraMode::Track;
                }
            }
        }
        self.snap = true;
    }

    pub fn new(settings: Settings, track: Option<TrackCamera>) -> Self {
        let (tilt, rotation) = settings.follow_angles(track);
        Self {
            custom: None,
            presets: [None; 9],
            launch: settings,
            settings: Settings {
                tilt,
                rotation,
                ..settings
            },
            remembered: settings,
            observed: settings,
            follow_available: true,
            track,
            track_zoom: 1.,
            track_zoom_display: 1.,
            span: settings.span,
            route: None,
            dynamic_scale: 1.,
            tilt,
            rotation,
            pan: Vec2::ZERO,
            pan_velocity: Vec2::ZERO,
            pan_target: None,
            snap: true,
        }
    }

    /// Returns a chase framing change to remember once zoom, tilt and rotation
    /// have stopped moving, so a held key is saved once rather than every frame.
    /// Home's reset is a change like any other.
    pub fn settled_chase_change(&mut self) -> Option<Chase> {
        let mut current = self.settings;
        // Track-relative adjustments stay local, even when saving a zoom change.
        if current.match_track_camera && self.track.is_some() {
            current.tilt = self.remembered.tilt;
            current.rotation = self.remembered.rotation;
        }
        let moving = (current.span, current.tilt, current.rotation)
            != (
                self.observed.span,
                self.observed.tilt,
                self.observed.rotation,
            );
        self.observed = current;
        let chase = current.chase();
        if moving || chase == self.remembered.chase() {
            return None;
        }
        self.remembered = current;
        Some(chase)
    }

    pub fn with_route(mut self, line: &[[u16; 2]], size: f32) -> Self {
        self.route = TrackRoute::new(line, size);
        self
    }

    pub fn input(
        &mut self,
        keys: &ButtonInput<KeyCode>,
        wheel: f32,
        dt: f32,
        has_track: bool,
    ) -> bool {
        self.input_with_bindings(
            keys,
            wheel,
            dt,
            has_track,
            &crate::input::Keybinds::default(),
        )
        .changed
    }
    pub fn input_with_bindings(
        &mut self,
        keys: &ButtonInput<KeyCode>,
        wheel: f32,
        dt: f32,
        has_track: bool,
        hotkeys: &impl crate::input::ShortcutInput,
    ) -> CameraInput {
        let mut cycled_to = None;
        let before = (self.settings, self.track_zoom);
        if hotkeys.just_pressed(keys, "camera_reset") {
            self.settings = self.launch;
            (self.settings.tilt, self.settings.rotation) = self.launch.follow_angles(self.track);
            self.track_zoom = 1.;
            self.reset_pan();
            self.snap = true;
        } else {
            if has_track && hotkeys.just_pressed(keys, "camera_mode") {
                self.settings.mode = match self.settings.mode {
                    CameraMode::Track if self.follow_available => CameraMode::Follow,
                    CameraMode::Track => CameraMode::Custom,
                    CameraMode::Follow => CameraMode::Custom,
                    CameraMode::Custom => CameraMode::Preset,
                    CameraMode::Preset => CameraMode::Track,
                };
                cycled_to = Some(self.settings.mode);
                self.snap = true;
            }
            for (slot, (select, _)) in reverserally_engine::keybinds::CAMERA_PRESETS
                .iter()
                .enumerate()
            {
                if hotkeys.just_pressed(keys, select) {
                    self.settings.mode = CameraMode::Preset;
                    self.settings.default_preset = slot as u32 + 1;
                    cycled_to = None;
                    self.snap = true;
                }
            }
            if hotkeys.just_pressed(keys, "dynamic_zoom") {
                self.settings.dynamic = !self.settings.dynamic;
            }
            if hotkeys.just_pressed(keys, "dynamic_pan") {
                self.settings.dynamic_pan = !self.settings.dynamic_pan;
            }
            if self.settings.mode == CameraMode::Follow {
                let direction = i32::from(hotkeys.pressed(keys, "tilt_up"))
                    - i32::from(hotkeys.pressed(keys, "tilt_down"));
                if direction != 0 {
                    self.settings.tilt = (self.settings.tilt
                        + direction as f32 * 35. * dt.clamp(0., 0.1))
                    .clamp(15., 90.);
                }
                let turn = i32::from(hotkeys.pressed(keys, "rotate_right"))
                    - i32::from(hotkeys.pressed(keys, "rotate_left"));
                let quarter_turn = i32::from(hotkeys.just_pressed(keys, "flight_turn_right"))
                    - i32::from(hotkeys.just_pressed(keys, "flight_turn_left"));
                let snap_degrees = quarter_turn as f32 * 90.;
                self.settings.rotation =
                    (self.settings.rotation + turn as f32 * 60. * dt.clamp(0., 0.1) + snap_degrees)
                        .rem_euclid(360.);
                if quarter_turn != 0 {
                    self.rotation = (self.rotation + snap_degrees).rem_euclid(360.);
                }
            }
            let wheel = if wheel.is_finite() {
                wheel.clamp(-50., 50.)
            } else {
                0.
            };
            let zoom_direction = i32::from(hotkeys.pressed(keys, "zoom_in"))
                - i32::from(hotkeys.pressed(keys, "zoom_out"));
            // Holding a key supplies four wheel steps per second, through the
            // same zoom limits and smoothing as the scroll wheel.
            let zoom = wheel + zoom_direction as f32 * 4. * dt.clamp(0., 0.1);
            if matches!(self.settings.mode, CameraMode::Track | CameraMode::Follow) && zoom != 0. {
                let factor = (-zoom.clamp(-50., 50.) * 0.12).exp();
                if self.settings.mode == CameraMode::Track {
                    self.track_zoom = (self.track_zoom * factor).clamp(0.25, 4.);
                } else {
                    self.settings.span = (self.settings.span * factor).clamp(6., 200.);
                }
            }
        }
        CameraInput {
            changed: before != (self.settings, self.track_zoom),
            cycled_to,
        }
    }

    fn zoom_scale(&self, target: Vec3) -> f32 {
        if self.settings.dynamic {
            self.route.as_ref().map_or(1., |route| {
                route.scale(Vec2::new(target.x, target.z), self.settings.span)
            })
        } else {
            1.
        }
    }

    fn reset_pan(&mut self) {
        self.pan = Vec2::ZERO;
        self.pan_velocity = Vec2::ZERO;
        self.pan_target = None;
    }

    fn pan_offset(&mut self, motion: Motion, span: f32, aspect: f32, dt: Option<f32>) -> Vec3 {
        let target = Some((motion.generation, motion.player));
        if self.pan_target != target {
            self.reset_pan();
            self.pan_target = target;
            if dt.is_some() {
                return Vec3::ZERO;
            }
        }
        let speed = motion.velocity.length();
        let desired = if self.settings.dynamic_pan && speed.is_finite() && speed > 0.5 {
            // At most 8% of the smaller viewport dimension, capped at six
            // world units. Velocity also handles sliding and reversing.
            let limit = (span * aspect.min(1.) * 0.08).min(6.);
            motion.velocity / speed * limit * ((speed - 0.5) / 44.5).clamp(0., 1.)
        } else {
            Vec2::ZERO
        };
        let Some(dt) = dt else {
            self.pan = desired;
            self.pan_velocity = Vec2::ZERO;
            return Vec3::new(desired.x, 0., desired.y);
        };
        // Exact critically damped spring (3 rad/s). Smooth both direction and
        // distance, including stopping and disabling, without a frame-rate bias.
        let dt = dt.clamp(0., 0.1);
        let error = self.pan - desired;
        let step = (self.pan_velocity + 3. * error) * dt;
        let decay = (-3. * dt).exp();
        self.pan = desired + (error + step) * decay;
        self.pan_velocity = (self.pan_velocity - 3. * step) * decay;
        Vec3::new(self.pan.x, 0., self.pan.y)
    }

    pub fn sample(
        &mut self,
        target: Vec3,
        motion: Motion,
        aspect: f32,
        dt: f32,
    ) -> (Transform, Projection) {
        self.sample_pose(target, motion, aspect, Some(dt))
    }

    /// A replay still has no preceding camera motion to ease from.
    pub fn still(&mut self, target: Vec3, motion: Motion, aspect: f32) -> (Transform, Projection) {
        self.snap = true;
        self.sample_pose(target, motion, aspect, None)
    }

    fn sample_pose(
        &mut self,
        target: Vec3,
        motion: Motion,
        aspect: f32,
        elapsed: Option<f32>,
    ) -> (Transform, Projection) {
        let dt = elapsed.unwrap_or_default();
        let aspect = aspect.max(0.1);
        if self.settings.mode != CameraMode::Follow {
            self.reset_pan();
        }
        if matches!(self.settings.mode, CameraMode::Custom | CameraMode::Preset) {
            if let Some(pose) = self.saved_pose() {
                return crate::free_camera::frame(pose, aspect);
            }
            if let Some(track) = self.track {
                return track.frame(aspect, 1.);
            }
        }
        let blend = if self.snap {
            1.
        } else {
            1. - (-dt.clamp(0., 0.1) / 0.25).exp()
        };
        if self.settings.mode == CameraMode::Track
            && let Some(track) = self.track
        {
            self.track_zoom_display += (self.track_zoom - self.track_zoom_display) * blend;
            self.snap = false;
            return track.frame(aspect, self.track_zoom_display);
        }
        let scale = self.zoom_scale(target);
        let zoom_blend = if self.snap {
            1.
        } else {
            1. - (-dt.clamp(0., 0.1) / 2.).exp()
        };
        self.dynamic_scale += (scale - self.dynamic_scale) * zoom_blend;
        // Smooth the user's base span independently, keeping wheel controls
        // responsive while automatic zoom takes two seconds to settle by 63%.
        self.span += (self.settings.span - self.span) * blend;
        self.tilt += (self.settings.tilt - self.tilt) * blend;
        // Follow the short arc across north instead of spinning around at 0/360.
        let turn = (self.settings.rotation - self.rotation + 180.).rem_euclid(360.) - 180.;
        self.rotation = (self.rotation + turn * blend).rem_euclid(360.);
        self.snap = false;
        let span = (self.span * self.dynamic_scale).clamp(6., 200.);
        let target = if self.settings.mode == CameraMode::Follow {
            target + self.pan_offset(motion, span, aspect, elapsed)
        } else {
            target
        };
        let projection = Projection::Orthographic(OrthographicProjection {
            scaling_mode: ScalingMode::FixedVertical {
                viewport_height: span,
            },
            ..OrthographicProjection::default_3d()
        });
        let angle = self.tilt.to_radians();
        // Orthographic size controls zoom. Keep the near plane in front of
        // the visible ground footprint, including at the lowest tilt.
        let distance = (span * 2.).max(100.);
        let forward = Quat::from_rotation_y(self.rotation.to_radians()) * Vec3::NEG_Z;
        let eye = target + (Vec3::Y * angle.sin() - forward * angle.cos()) * distance;
        (
            Transform::from_translation(eye)
                .looking_at(target, Vec3::Y * angle.cos() + forward * angle.sin()),
            projection,
        )
    }

    pub fn saved_pose(&self) -> Option<reverserally_engine::lap_database::cameras::Pose> {
        if self.settings.mode == CameraMode::Preset {
            self.presets[(self.settings.default_preset - 1) as usize]
        } else {
            self.custom
        }
    }

    pub fn label(&self) -> String {
        if self.settings.mode == CameraMode::Preset {
            return format!("PRESET {}", self.settings.default_preset);
        }
        if self.settings.mode == CameraMode::Custom {
            "CUSTOM".into()
        } else if self.settings.mode == CameraMode::Track {
            format!(
                "TRACK | authored view | zoom {:.2}x",
                1. / self.track_zoom_display
            )
        } else {
            format!(
                "FOLLOW | tilt {:.0} deg | rotation {:.0} deg | span {:.1} | {} | pan {}",
                self.tilt,
                self.rotation,
                (self.span * self.dynamic_scale).clamp(6., 200.),
                if self.settings.dynamic {
                    "AUTO"
                } else {
                    "MANUAL"
                },
                if self.settings.dynamic_pan {
                    "ON"
                } else {
                    "OFF"
                }
            )
        }
    }

    pub fn metadata(&self) -> serde_json::Value {
        serde_json::json!({"settings": self.settings,
            "track_zoom": self.track_zoom, "track_camera": self.track, "custom_camera": self.custom, "camera_presets": self.presets})
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preset_keys_select_fixed_global_poses_and_home_restores_saved_default() {
        let mut r = rig(false);
        r.update_preferences(|settings| {
            settings.mode = CameraMode::Preset;
            settings.default_preset = 4;
        });
        let hotkeys = crate::input::Keybinds::default();
        for slot in 1..=9 {
            let pose = reverserally_engine::lap_database::cameras::Pose {
                position: [slot as f32, 80., -120.],
                yaw: 0.4,
                pitch: -0.8,
                fov: 1.,
            };
            r.presets[slot - 1] = Some(pose);
            let mut keys = ButtonInput::default();
            let key = crate::input::physical_key(&format!("Digit{slot}")).unwrap();
            keys.press(KeyCode::ControlLeft);
            keys.press(key);
            let before = r.settings;
            assert!(!r.input_with_bindings(&keys, 0., 0., true, &hotkeys).changed);
            assert_eq!(r.settings, before);
            keys.reset_all();
            keys.press(key);
            r.input_with_bindings(&keys, 0., 0., true, &hotkeys);
            assert_eq!(r.settings.mode, CameraMode::Preset);
            assert_eq!(r.settings.default_preset, slot as u32);
            assert_eq!(r.launch.default_preset, 4);
            for aspect in [0.5, 1.6, 3.] {
                let (transform, projection) =
                    r.sample(Vec3::splat(999.), Motion::default(), aspect, 0.1);
                assert_eq!(transform.translation.to_array(), pose.position);
                let Projection::Perspective(projection) = projection else {
                    panic!("expected perspective")
                };
                assert_eq!(projection.aspect_ratio, aspect);
                assert_eq!(projection.fov, pose.fov);
            }
        }
        let mut keys = ButtonInput::default();
        keys.press(KeyCode::Home);
        r.input(&keys, 0., 0., true);
        assert_eq!(r.settings.mode, CameraMode::Preset);
        assert_eq!(r.settings.default_preset, 4);
        // Empty slots use the authored view, including on tracks of another size.
        r.presets = [None; 9];
        let track = TrackCamera {
            angle: 58.,
            rotation: 20.,
            zoom: 0.9,
            height: 71,
            size: 100.,
            framing: reverserally_visual::track_camera::Framing::Gr2 { center_height: 6.4 },
        };
        r.track = Some(track);
        let expected = track.frame(1.6, 1.);
        assert_eq!(
            r.sample(Vec3::splat(999.), Motion::default(), 1.6, 0.1).0,
            expected.0
        );
    }

    #[test]
    fn shared_view_replaces_follow_at_launch_and_after_saved_preferences_and_home() {
        let mut r = rig(false);
        assert_eq!(r.settings.mode, CameraMode::Follow);
        r.set_follow_available(false);
        assert_eq!(r.settings.mode, CameraMode::Track);
        assert_eq!(r.launch.mode, CameraMode::Track);
        r.update_preferences(|settings| settings.mode = CameraMode::Follow);
        assert_eq!(r.settings.mode, CameraMode::Track);
        assert_eq!(r.launch.mode, CameraMode::Track);
        let mut keys = ButtonInput::default();
        keys.press(KeyCode::KeyC);
        r.input(&keys, 0., 0.1, true);
        assert_eq!(r.settings.mode, CameraMode::Custom);
        keys.reset_all();
        keys.press(KeyCode::Home);
        r.input(&keys, 0., 0.1, true);
        assert_eq!(r.settings.mode, CameraMode::Track);
    }

    #[test]
    fn custom_view_is_fixed_and_preserves_projection_across_window_sizes_and_reset() {
        let mut r = rig(false);
        let pose = reverserally_engine::lap_database::cameras::Pose {
            position: [50., 80., -120.],
            yaw: 0.4,
            pitch: -0.8,
            fov: 1.,
        };
        r.custom = Some(pose);
        r.settings.mode = CameraMode::Custom;
        for aspect in [0.5, 1., 1.6, 3.] {
            let (transform, projection) =
                r.sample(Vec3::splat(999.), Motion::default(), aspect, 0.1);
            assert_eq!(transform.translation.to_array(), pose.position);
            let Projection::Perspective(projection) = projection else {
                panic!("expected perspective");
            };
            assert_eq!(projection.fov, pose.fov);
            assert_eq!(projection.aspect_ratio, aspect);
        }
        let mut keys = ButtonInput::default();
        r.input(&keys, 10., 0.1, true);
        assert_eq!(r.custom, Some(pose));
        keys.press(KeyCode::Home);
        r.input(&keys, 0., 0.1, true);
        assert_eq!(r.settings.mode, CameraMode::Follow);
        assert_eq!(r.custom, Some(pose));
    }

    #[test]
    fn authored_view_ignores_car_motion_and_restores_after_mode_cycle() {
        let track = TrackCamera {
            angle: 58.,
            rotation: 20.,
            zoom: 0.9,
            height: 71,
            size: 100.,
            framing: reverserally_visual::track_camera::Framing::Gr2 { center_height: 6.4 },
        };
        let mut r = Rig::new(
            Settings {
                match_track_camera: true,
                tilt: 57.,
                span: 48.,
                dynamic: true,
                dynamic_pan: false,
                rotation: 0.,
                mode: CameraMode::Track,
                default_preset: 1,
            },
            Some(track),
        );
        let first = r.sample(Vec3::ZERO, Motion::default(), 1.6, 0.1).0;
        assert_eq!(first, track.frame(1.6, 1.).0);
        let second = r.sample(Vec3::splat(500.), Motion::default(), 1.6, 0.1).0;
        assert_eq!(first, second);
        let mut keys = ButtonInput::default();
        r.input(&keys, -5., 0.1, true);
        assert!(r.track_zoom > 1.);
        for mode in [
            CameraMode::Follow,
            CameraMode::Custom,
            CameraMode::Preset,
            CameraMode::Track,
        ] {
            keys.reset_all();
            keys.press(KeyCode::KeyC);
            r.input(&keys, 0., 0.1, true);
            assert_eq!(r.settings.mode, mode);
        }
        keys.reset_all();
        keys.press(KeyCode::Home);
        r.input(&keys, 0., 0.1, true);
        assert_eq!(
            r.sample(Vec3::splat(123.), Motion::default(), 1.6, 0.1).0,
            first
        );
    }
    #[test]
    fn follow_matches_each_track_on_launch_and_when_cycling_without_copying_zoom() {
        let settings = Settings {
            span: 70.,
            ..rig(false).settings
        };
        for (angle, rotation, framing) in [
            (
                52.,
                -95.,
                reverserally_visual::track_camera::Framing::Gr1 {
                    corner_heights: [6.; 4],
                },
            ),
            (
                90.,
                135.,
                reverserally_visual::track_camera::Framing::Gr2 { center_height: 6. },
            ),
        ] {
            let track = TrackCamera {
                angle,
                rotation,
                zoom: 0.8,
                height: 75,
                size: 180.,
                framing,
            };
            let target = Vec3::new(72., 8., -80.);
            for mode in [CameraMode::Follow, CameraMode::Track] {
                let mut r = Rig::new(Settings { mode, ..settings }, Some(track));
                if mode == CameraMode::Track {
                    let mut keys = ButtonInput::default();
                    keys.press(KeyCode::KeyC);
                    r.input(&keys, 0., 0.1, true);
                }
                let (pose, projection) = r.sample(target, Motion::default(), 1.6, 0.1);
                let authored = track.frame(1.6, 1.).0;
                assert!(pose.forward().distance(*authored.forward()) < 1e-5);
                assert!(pose.right().distance(*authored.right()) < 1e-5);
                assert!((pose.translation + pose.forward() * 140.).distance(target) < 1e-4);
                assert_eq!(visible_span(projection), 70.);
                assert_eq!(r.settled_chase_change(), None);
            }
        }
    }

    #[test]
    fn matched_adjustments_reset_and_leave_manual_angles_intact_when_saving_zoom() {
        let track = TrackCamera {
            angle: 62.,
            rotation: -30.,
            zoom: 1.,
            height: 100,
            size: 180.,
            framing: reverserally_visual::track_camera::Framing::Gr2 { center_height: 6. },
        };
        let manual = rig(false).settings;
        let mut r = Rig::new(manual, Some(track));
        let mut keys = ButtonInput::default();
        keys.press(KeyCode::KeyG);
        r.input(&keys, 0., 0.1, true);
        assert_eq!(r.settings.rotation, 60.);
        assert_eq!(r.rotation, 60.);
        keys.reset_all();
        keys.press(KeyCode::KeyH);
        keys.press(KeyCode::KeyK);
        r.input(&keys, 1., 0.1, true);
        assert_eq!((r.settings.tilt, r.settings.rotation), (65.5, 54.));
        assert_eq!(r.settled_chase_change(), None);
        let saved = r.settled_chase_change().unwrap();
        assert_eq!((saved.tilt, saved.rotation), (57, 0));
        assert!(saved.view_height < manual.span as u32);
        keys.reset_all();
        keys.press(KeyCode::Home);
        r.input(&keys, 0., 0.1, true);
        assert_eq!((r.settings.tilt, r.settings.rotation), (62., 330.));
        r.update_preferences(|s| s.match_track_camera = false);
        assert_eq!((r.settings.tilt, r.settings.rotation), (57., 0.));
        r.update_preferences(|s| s.match_track_camera = true);
        assert_eq!((r.settings.tilt, r.settings.rotation), (62., 330.));
    }

    fn rig(dynamic: bool) -> Rig {
        Rig::new(
            Settings {
                match_track_camera: true,
                tilt: 57.,
                span: 48.,
                dynamic,
                dynamic_pan: false,
                rotation: 0.,
                mode: CameraMode::Follow,
                default_preset: 1,
            },
            None,
        )
    }

    fn pan_rig() -> Rig {
        let mut r = rig(false);
        r.settings.dynamic_pan = true;
        r.launch = r.settings;
        r
    }

    #[test]
    fn replay_still_does_not_inherit_pan_from_another_tick() {
        let motion = Motion {
            velocity: Vec2::X * 40.,
            ..default()
        };
        let mut rig = pan_rig();
        let direct = rig.still(Vec3::ZERO, motion, 1.6);
        assert!(rig.pan.x > 0.);
        rig.still(
            Vec3::ONE,
            Motion {
                velocity: Vec2::NEG_Y * 35.,
                ..default()
            },
            1.6,
        );
        let batch = rig.still(Vec3::ZERO, motion, 1.6);
        assert_eq!(direct.0, batch.0);
        assert_eq!(visible_span(direct.1), visible_span(batch.1));
    }

    fn visible_span(projection: Projection) -> f32 {
        let Projection::Orthographic(projection) = projection else {
            panic!("expected orthographic projection");
        };
        let ScalingMode::FixedVertical { viewport_height } = projection.scaling_mode else {
            panic!("expected vertical span");
        };
        viewport_height
    }

    #[test]
    fn camera_basis_is_finite_at_top_down() {
        let mut r = rig(false);
        for tilt in [15., 57., 90.] {
            r.settings.tilt = tilt;
            r.snap = true;
            let (pose, _) = r.sample(Vec3::new(10., 6., -20.), Motion::default(), 1.6, 0.);
            assert!(pose.rotation.is_finite());
            assert!(pose.translation.y > 6.);
            assert!((pose.rotation * Vec3::X - Vec3::X).length() < 1e-5);
        }
    }
}
