//! Per-course custom views, global presets and adjustment independent of the native world.
use crate::input::ShortcutInput;
use crate::race_flow::Phase;
use crate::{CameraMode, camera::Rig, free_camera::FreeCamera, loading::Task};
use bevy::{input::keyboard::Key, prelude::*};
use reverserally_engine::lap_database::{
    FILE_NAME,
    cameras::{self, Pose},
};
use std::{path::PathBuf, time::Duration};

type SavedViews = (Option<Pose>, [Option<Pose>; 9]);

#[derive(Resource, Default)]
pub struct CustomCamera {
    storage: Option<(PathBuf, String)>,
    load: Option<Task<SavedViews>>,
    save: Option<Task<Pose>>,
    previous_mode: Option<(CameraMode, u32)>,
    /// The phase and view pause that adjustment started from.
    origin: Option<(Phase, bool)>,
    preset: Option<usize>,
    error: Option<String>,
    clipboard_notice: Option<String>,
    last_mode: Option<(CameraMode, Option<u32>)>,
    mode_label_until: Duration,
}

impl CustomCamera {
    pub fn new(directory: PathBuf, track: Option<&str>) -> Self {
        let mut camera = Self::default();
        let Some(track) = track else { return camera };
        let path = directory.join(FILE_NAME);
        let track = track.to_owned();
        camera.storage = Some((path.clone(), track.clone()));
        match Task::spawn(move || {
            let custom = cameras::load(&path, &track)?;
            Ok((custom, cameras::load_presets(&path)?))
        }) {
            Ok(task) => camera.load = Some(task),
            Err(error) => camera.error = Some(format!("Cannot load cameras: {error:#}")),
        }
        camera
    }

    fn edit_action(&self) -> &'static str {
        self.preset.map_or("custom_camera", |slot| {
            reverserally_engine::keybinds::CAMERA_PRESETS[slot].1
        })
    }

    pub fn editing(&self) -> bool {
        self.previous_mode.is_some()
    }
    pub fn saving(&self) -> bool {
        self.save.is_some()
    }

    fn finish(
        &mut self,
        free: &mut FreeCamera,
        view: &mut crate::render_shared::ViewState,
        flow: &mut crate::race_flow::Flow,
    ) {
        self.previous_mode = None;
        self.clipboard_notice = None;
        free.stop();
        view.input.clear();
        match self.origin.take() {
            Some((phase, paused)) if !resumes_through_lights(phase) => view.paused = paused,
            _ => {
                view.paused = true;
                flow.begin_resume();
            }
        }
    }
}

/// Whether leaving adjustment restarts the start lights. Moving cars and a
/// running countdown resume through fresh lights; the briefing, pause menu and
/// results return as they were.
fn resumes_through_lights(phase: Phase) -> bool {
    !matches!(phase, Phase::Briefing | Phase::Paused | Phase::Results)
}

/// The camera notice: shown or hidden as a whole.
#[derive(Component)]
pub struct Hint;

/// The camera notice's yellow title, shown while adjusting a camera.
#[derive(Component)]
pub struct HintTitle;

/// The camera notice's text below its title.
#[derive(Component)]
pub struct HintBody;

#[derive(Component)]
pub struct PoseReadout;

#[cfg(not(target_os = "android"))]
fn clipboard_shortcut(keys: &ButtonInput<KeyCode>) -> Option<KeyCode> {
    let modifiers = if cfg!(target_os = "macos") {
        [KeyCode::SuperLeft, KeyCode::SuperRight]
    } else {
        [KeyCode::ControlLeft, KeyCode::ControlRight]
    };
    if !keys.any_pressed(modifiers) {
        return None;
    }
    [KeyCode::KeyC, KeyCode::KeyV]
        .into_iter()
        .find(|key| keys.just_pressed(*key))
}

pub fn active(world: &World) -> bool {
    world.contains_resource::<CustomCamera>()
        && world.contains_resource::<crate::render_shared::ViewState>()
}

type Session<'w> = (
    NonSendMut<'w, crate::simulation::Simulation>,
    ResMut<'w, crate::render_shared::ViewState>,
    ResMut<'w, crate::race_flow::Flow>,
    Option<Res<'w, crate::options_state::Editor>>,
    Option<Res<'w, crate::menu_shared::ReturnToMenu>>,
);
type Input<'w> = (
    ResMut<'w, ButtonInput<KeyCode>>,
    ResMut<'w, ButtonInput<Key>>,
);

pub fn update(
    mut custom: ResMut<CustomCamera>,
    mut rig: ResMut<Rig>,
    mut free: ResMut<FreeCamera>,
    input: Input<'_>,
    window: Single<&Window>,
    camera: Query<(&Transform, &Projection), With<crate::render_shared::FollowCamera>>,
    session: Session<'_>,
) {
    let (mut keys, mut logical) = input;
    let (mut sim, mut view, mut flow, options, leaving) = session;
    let hotkeys = crate::input::shortcuts(options.as_deref());
    let resolved = hotkeys.physical(&keys);
    let edit_preset = reverserally_engine::keybinds::CAMERA_PRESETS
        .iter()
        .position(|(_, edit)| hotkeys.just_pressed(&keys, edit));
    if let Some(result) = custom.load.as_ref().and_then(Task::poll) {
        custom.load = None;
        match result {
            Ok((pose, presets)) => {
                rig.custom = pose;
                rig.presets = presets;
            }
            Err(error) => custom.error = Some(format!("Cannot load cameras: {error:#}")),
        }
    }
    if let Some(result) = custom.save.as_ref().and_then(Task::poll) {
        custom.save = None;
        match result {
            Ok(pose) => {
                if let Some(slot) = custom.preset {
                    rig.presets[slot] = Some(pose);
                } else {
                    rig.custom = Some(pose);
                }
                custom.error = None;
                custom.finish(&mut free, &mut view, &mut flow);
                sim.clock.clear();
                sim.log.manifest["camera_current"] = rig.metadata();
                logical.reset_all();
                return;
            }
            Err(error) => {
                custom.error = Some(format!(
                    "Camera not saved: {error:#}. Press {} to retry or Esc to cancel",
                    hotkeys.label(custom.edit_action())
                ))
            }
        }
    }
    if !window.focused || leaving.is_some() || options.as_ref().is_some_and(|e| e.open) {
        return;
    }
    if custom.editing() {
        if custom.saving() {
            return;
        }
        if resolved.just_pressed(KeyCode::Escape) {
            let (mode, preset) = custom.previous_mode.unwrap();
            rig.settings.mode = mode;
            rig.settings.default_preset = preset;
            custom.finish(&mut free, &mut view, &mut flow);
            keys.reset_all();
            logical.reset_all();
            sim.clock.clear();
            sim.log.manifest["camera_current"] = rig.metadata();
        } else if hotkeys.just_pressed(&keys, custom.edit_action()) {
            let (path, track) = custom.storage.clone().unwrap();
            let pose = free.pose().unwrap();
            let preset = custom.preset;
            match Task::spawn(move || {
                if let Some(slot) = preset {
                    cameras::save_preset(&path, slot + 1, pose)?;
                } else {
                    cameras::save(&path, &track, pose)?;
                }
                Ok(pose)
            }) {
                Ok(task) => custom.save = Some(task),
                Err(error) => custom.error = Some(format!("Camera not saved: {error:#}")),
            }
        } else {
            #[cfg(not(target_os = "android"))]
            if let Some(key) = clipboard_shortcut(&keys) {
                keys.reset(key);
                logical.reset_all();
                let result = if key == KeyCode::KeyC {
                    crate::clipboard::set_text(&clipboard_value(free.pose().unwrap()))
                        .map(|()| "Camera pose copied")
                } else {
                    crate::clipboard::get_text().and_then(|value| {
                        let pose = crate::parse_camera_pose(&value).map_err(anyhow::Error::msg)?;
                        free.set_pose(pose);
                        Ok("Camera pose pasted")
                    })
                };
                custom.clipboard_notice = Some(match result {
                    Ok(message) => message.into(),
                    Err(error) => format!("Camera clipboard: {error}"),
                });
            }
        }
    } else if (hotkeys.just_pressed(&keys, "custom_camera") || edit_preset.is_some())
        && sim.network.is_none()
        && custom.storage.is_some()
        && custom.load.is_none()
        && sim.playback.is_none()
        && sim.script.is_none()
        && !sim.rewinding()
        && !sim.rewind_resume_pending()
        && !sim.debug_control_active()
        && !sim.failed
        && !(sim.finished && resumes_through_lights(flow.phase))
        && !view.debug_paused
        && flow.save_dialog.is_none()
        && flow.confirmation.is_none()
        && let Ok((pose, projection)) = camera.single()
    {
        custom.previous_mode = Some((rig.settings.mode, rig.settings.default_preset));
        custom.origin = Some((flow.phase, view.paused));
        custom.preset = edit_preset;
        rig.settings.mode = if let Some(slot) = custom.preset {
            rig.settings.default_preset = slot as u32 + 1;
            CameraMode::Preset
        } else {
            CameraMode::Custom
        };
        if let Some(saved) = rig.saved_pose() {
            free.set_pose(saved);
        } else {
            free.begin(*pose, projection);
        }
        view.paused = true;
        view.input.clear();
        sim.clock.clear();
        logical.reset_all();
        sim.log.manifest["camera_current"] = rig.metadata();
    }
}

/// Replay CLI syntax, with enough precision to paste back the saved pose.
#[cfg(not(target_os = "android"))]
fn clipboard_value(pose: Pose) -> String {
    let [x, y, z] = pose.position;
    let yaw = f64::from(pose.yaw).to_degrees();
    let pitch = f64::from(pose.pitch).to_degrees();
    let fov = f64::from(pose.fov).to_degrees();
    format!("{x}, {y}, {z}, {yaw}, {pitch}, {fov}")
}

type Hints<'w, 's> = (
    Query<'w, 's, (&'static mut Visibility, &'static mut Node), With<Hint>>,
    Query<
        'w,
        's,
        (&'static mut Node, &'static mut Text),
        (With<HintTitle>, Without<Hint>, Without<HintBody>),
    >,
    Query<'w, 's, &'static mut Text, With<HintBody>>,
    Query<'w, 's, &'static mut TextSpan, With<PoseReadout>>,
);

pub fn paint(
    camera: (ResMut<CustomCamera>, Res<FreeCamera>, Res<Time<Real>>),
    rig: Res<Rig>,
    hints: Hints<'_, '_>,
    flow: Res<crate::race_flow::Flow>,
    sim: NonSend<crate::simulation::Simulation>,
    view: Res<crate::render_shared::ViewState>,
    options: Option<Res<crate::options_state::Editor>>,
) {
    let (mut custom, free, time) = camera;
    let (mut hints, mut titles, mut bodies, mut readouts) = hints;
    let mode = (
        rig.settings.mode,
        (rig.settings.mode == CameraMode::Preset).then_some(rig.settings.default_preset),
    );
    let now = time.elapsed();
    if custom.last_mode != Some(mode) {
        if custom.last_mode.is_some() {
            custom.mode_label_until = now + Duration::from_secs(2);
        }
        custom.last_mode = Some(mode);
    }
    let show_mode = now < custom.mode_label_until
        && !view.hud_hidden
        && flow.save_dialog.is_none()
        && flow.confirmation.is_none()
        && options.as_ref().is_none_or(|editor| !editor.open);
    let hotkeys = crate::input::shortcuts(options.as_deref());
    let action = if custom.editing() {
        custom.edit_action()
    } else if rig.settings.mode == CameraMode::Preset {
        reverserally_engine::keybinds::CAMERA_PRESETS[(rig.settings.default_preset - 1) as usize].1
    } else {
        "custom_camera"
    };
    let adjust_key = hotkeys.label(action);
    let name = if rig.settings.mode == CameraMode::Preset {
        format!("CAMERA PRESET {}", rig.settings.default_preset)
    } else {
        "CUSTOM CAMERA".into()
    };
    let readout = if custom.editing() {
        free.pose().map(|pose| {
            let [x, y, z] = pose.position;
            let yaw = f64::from(pose.yaw).to_degrees();
            let pitch = f64::from(pose.pitch).to_degrees();
            let fov = f64::from(pose.fov).to_degrees();
            format!("\nX {x:.2} · Y {y:.2} · Z {z:.2}\nYaw {yaw:.2}° · Pitch {pitch:.2}° · FOV {fov:.2}°")
        })
    } else {
        None
    };
    for mut text in &mut readouts {
        let value = readout.as_deref().unwrap_or_default();
        if text.0 != value {
            text.0 = value.into();
        }
    }
    let (Ok((mut visibility, mut hint)), Ok(mut title), Ok(mut body)) =
        (hints.single_mut(), titles.single_mut(), bodies.single_mut())
    else {
        return;
    };
    let visible = show_mode
        || sim.playback.is_none()
            && (custom.editing()
                || (matches!(rig.settings.mode, CameraMode::Custom | CameraMode::Preset)
                    && rig.saved_pose().is_none()
                    && custom.load.is_none()
                    && !view.hud_hidden
                    && (flow.phase == Phase::Racing || flow.phase.pre_race())));
    let desired = if visible {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    };
    if *visibility != desired {
        *visibility = desired;
    }
    // Hidden notices leave the stack, so the next one moves up.
    let display = if visible {
        Display::Flex
    } else {
        Display::None
    };
    if hint.display != display {
        hint.display = display;
    }
    if !visible {
        return;
    }
    // Adjusting a camera titles the notice with its name, as other notices are titled.
    let heading = custom.editing() && !custom.saving();
    let shown = if heading {
        Display::Flex
    } else {
        Display::None
    };
    if title.0.display != shown {
        title.0.display = shown;
    }
    if heading && title.1.0 != name {
        title.1.0.clone_from(&name);
    }
    let mut label: String = if custom.saving() {
        format!("Saving {}…", name.to_lowercase())
    } else if custom.editing() {
        let turn_right = hotkeys.label("flight_turn_right");
        let turn_left = hotkeys.label("flight_turn_left");
        let zoom_in = hotkeys.label("zoom_in");
        let zoom_out = hotkeys.label("zoom_out");
        let save = if custom
            .origin
            .is_some_and(|(phase, _)| resumes_through_lights(phase))
        {
            "save and resume"
        } else {
            "save"
        };
        let mut help = format!(
            "WASD move · Q/E down/up · RMB look · {turn_right} / {turn_left} rotate 90°\n{zoom_in} / {zoom_out} / wheel zoom · {adjust_key}: {save} · Esc: cancel"
        );
        #[cfg(not(target_os = "android"))]
        {
            let modifier = if cfg!(target_os = "macos") {
                "Cmd"
            } else {
                "Ctrl"
            };
            help.push_str(&format!(
                "\n{modifier}+C copy pose · {modifier}+V paste pose"
            ));
        }
        if let Some(notice) = &custom.clipboard_notice {
            help.push_str(&format!("\n{notice}"));
        }
        help
    } else if show_mode {
        match mode.0 {
            CameraMode::Track => "TRACK".into(),
            CameraMode::Follow => "FOLLOW".into(),
            CameraMode::Custom => "CUSTOM".into(),
            CameraMode::Preset => format!("PRESET {}", rig.settings.default_preset),
        }
    } else if hotkeys.0[action].is_empty() {
        format!(
            "{name} | Bind {} in Settings → Keybinds",
            reverserally_engine::keybinds::SHORTCUTS
                .iter()
                .find(|s| s.id == action)
                .unwrap()
                .label
        )
    } else {
        format!("{name} | {adjust_key}: set camera")
    };
    if let Some(error) = &custom.error
        && (!show_mode || custom.editing())
    {
        label.push_str(&format!("\n{error}"));
    }
    if body.0 != label {
        body.0 = label;
    }
}

#[cfg(all(test, not(target_os = "android")))]
mod tests {
    use super::*;

    #[test]
    fn camera_clipboard_pose_round_trips_at_full_precision() {
        let pose = Pose {
            position: [-12.345678, 1.234567, -0.],
            yaw: 3.456789,
            pitch: -std::f32::consts::FRAC_PI_2,
            fov: 1.234567,
        };
        let pasted = crate::parse_camera_pose(&clipboard_value(pose)).unwrap();
        assert_eq!(pasted, pose);
        assert_eq!(pasted.position[2].to_bits(), (-0.0_f32).to_bits());
    }
}
