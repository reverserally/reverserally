//! Overlay render pass and interactive camera controls.
use super::*;

pub fn configure_overlay(app: &mut App) {
    super::lens_drops::configure(app);
    super::cloud_shadows::configure(app);
    if let Some(render_app) = app.get_sub_app_mut(RenderApp) {
        let mut schedule = Schedule::new(OverlayPass);
        schedule.add_systems(
            (
                bevy::ui_render::render_pass::ui_pass,
                bevy::core_pipeline::upscaling::upscaling,
            )
                .chain(),
        );
        render_app.add_schedule(schedule);
    }
}

pub fn configure_camera(app: &mut App) {
    app.init_resource::<reverserally_core::free_camera::FreeCamera>();
    app.init_resource::<reverserally_race_ui::replay_ui::Controls>();
    app.init_resource::<ButtonInput<MouseButton>>();
    app.init_resource::<bevy::input::mouse::AccumulatedMouseMotion>();
    app.add_systems(
        Update,
        reverserally_core::custom_camera::update
            .run_if(reverserally_core::quit::inactive)
            .after(camera_input)
            .before(drive)
            .run_if(active)
            .run_if(reverserally_core::custom_camera::active)
            .run_if(reverserally_core::loading::idle),
    );
    app.add_systems(
        Update,
        reverserally_core::custom_camera::paint
            .after(drive)
            .after(reverserally_core::free_camera::update)
            .run_if(active)
            .run_if(reverserally_core::custom_camera::active),
    );
    app.add_systems(
        Update,
        camera_input
            .run_if(reverserally_core::quit::inactive)
            .after(reverserally_core::options_state::Input)
            .before(reverserally_core::particle_debug::keyboard)
            .run_if(active)
            .run_if(reverserally_core::loading::idle),
    );
    app.add_systems(
        Update,
        reverserally_core::free_camera::update
            .after(drive)
            .before(reverserally_race_ui::replay_ui::paint),
    );
}

pub type CameraSession<'w> = (
    NonSendMut<'w, Simulation>,
    Res<'w, reverserally_race_ui::race_ui::Flow>,
    Option<Res<'w, ViewState>>,
    Res<'w, reverserally_core::free_camera::FreeCamera>,
    Option<ResMut<'w, reverserally_core::options_state::Editor>>,
);

pub fn camera_input(
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut wheels: MessageReader<MouseWheel>,
    window: Single<(Entity, &Window)>,
    mut rig: ResMut<Rig>,
    track: Res<reverserally_core::track::View>,
    time: Res<Time<Real>>,
    session: CameraSession<'_>,
) {
    let (mut sim, flow, view, free, mut options) = session;
    let hotkeys = reverserally_core::input::shortcuts(options.as_deref());
    // Chase zoom, tilt, rotation and dynamic toggles carry over to the next
    // offline race once they settle, even if a dialog or the settings opened
    // since. Replay, multiplayer and test drives keep them local.
    if let Some(chase) = rig.settled_chase_change()
        && remembers_camera(&sim)
        && let Some(editor) = options.as_mut()
    {
        editor.remember_chase_camera(chase);
    }
    // Run conditions can execute on scheduler workers. Inspect the non-send
    // simulation here, where NonSendMut keeps the system on its owning thread.
    if options.as_ref().is_some_and(|e| e.open)
        || sim.log.settings.benchmark.is_some()
        || flow.save_dialog.is_some()
        || flow.confirmation.is_some()
        || sim.debug_control_active()
        || (view.as_ref().is_some_and(|v| v.debug_controls)
            && keys.pressed(KeyCode::F12)
            && sim.playback.is_none()
            && sim.script.is_none()
            && !sim.rewinding()
            && !sim.rewind_resume_pending()
            && flow.phase == reverserally_race_ui::race_ui::Phase::Racing)
    {
        return;
    }
    let (entity, window) = *window;
    let wheel = wheels
        .read()
        .filter(|e| e.window == entity)
        .map(|e| {
            e.y / match e.unit {
                MouseScrollUnit::Line => 1.,
                MouseScrollUnit::Pixel => 50.,
            }
        })
        .sum();
    if !window.focused {
        keys.reset_all();
        return;
    }
    if free.enabled() {
        return;
    }
    let input = rig.input_with_bindings(
        &keys,
        wheel,
        time.delta_secs(),
        track.asset.is_some(),
        &hotkeys,
    );
    if let Some(mode) = input.cycled_to
        && remembers_camera(&sim)
        && let Some(mut editor) = options
        && editor.remember_camera_mode(mode)
    {
        rig.update_preferences(|settings| settings.mode = mode);
    }
    if input.changed {
        sim.log.manifest["camera_current"] = rig.metadata();
    }
}

/// Offline interactive races remember camera changes for the next race.
fn remembers_camera(sim: &Simulation) -> bool {
    sim.playback.is_none()
        && sim.network.is_none()
        && sim.script.is_none()
        && !sim.log.settings.test_drive
        && sim.log.settings.mode == reverserally_core::simulation::RunMode::Interactive
}
