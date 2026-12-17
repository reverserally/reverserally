//! Presentation state and ordered systems for the native race window.
//! Session lifetime, frame driving and scene/display responsibilities are scoped below.
pub mod lifecycle;
pub use lifecycle::{
    Config, initialize, launch, reset_loading_clock, run, start, start_prepared, stop,
};
use lifecycle::{enable_live_rewind, finish_on_exit};
pub use reverserally_core::track::prepare_track;
mod options;
mod palette;
pub use options::apply_options;
use options::apply_saved_options;
pub mod scene;
pub use scene::setup;
mod atmosphere;
pub use atmosphere::configure as configure_atmosphere;
pub mod camera;
pub use camera::{configure_camera, configure_overlay};
pub mod frame;
use frame::drive;
pub use frame::{check_drive, check_drive_after};
pub use reverserally_core::cloud_shadows;
pub use reverserally_core::lens_drops;
pub mod lighting;
pub use lighting::{RaceSun, check_lighting, light_transform, update_lighting, update_shadows};
pub use reverserally_core::local_water;
pub use reverserally_core::weather;
pub use weather::fog;
pub mod blue_flags;
pub mod cars;
pub use cars::display_cars;
pub use reverserally_core::render_shared::{
    Car, FollowCamera, Hud, ViewState, active, car_opacity, interpolated_pose, pose,
};
pub mod gr2_debug;
pub mod presentation;
#[cfg(feature = "ai-profile")]
mod profile;
use anyhow::{Result, bail};
use bevy::{
    app::AppExit,
    camera::ScalingMode,
    core_pipeline::tonemapping::Tonemapping,
    ecs::schedule::{Schedule, ScheduleLabel},
    input::keyboard::Key,
    input::mouse::{MouseScrollUnit, MouseWheel},
    light::{CascadeShadowConfig, DirectionalLightShadowMap, ShadowFilteringMethod},
    prelude::*,
    render::view::screenshot::{Screenshot, save_to_disk},
    render::{RenderApp, camera::CameraRenderGraph, renderer::RenderAdapterInfo},
    window::{ExitCondition, PresentMode, WindowCloseRequested},
    winit::WinitSettings,
};
pub use presentation::{display, toggle_hud};
use reverserally_core::{
    camera::{Rig, Settings},
    graphics::{FrameTimes, Settings as Graphics, scene::Bounds},
    input::PlayersInput,
    simulation::Simulation,
};
use std::{
    path::PathBuf,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};
pub mod ghosts;

#[derive(ScheduleLabel, Clone, Debug, PartialEq, Eq, Hash)]
struct OverlayPass;
type CameraOnly = (With<FollowCamera>, Without<Car>);
#[derive(Component)]
pub struct Readout;
#[derive(Component)]
pub struct DebugFont(pub f32);
#[derive(Component)]
pub struct DebugPanel;
#[derive(Component)]
pub struct DrivingHints;
#[derive(Resource)]
pub struct ShadowScene(pub Option<Bounds>);

#[doc(hidden)]
pub mod qa_tools {
    use super::*;

    pub fn renderer(fallback: bool) -> bevy::render::RenderPlugin {
        use bevy::render::settings::{RenderCreation, WgpuFeatures, WgpuSettings};
        bevy::render::RenderPlugin {
            render_creation: RenderCreation::Automatic(Box::new(WgpuSettings {
                dx12_shader_compiler: reverserally_visual::shader_compiler::compiler().unwrap(),
                disabled_features: fallback.then_some(WgpuFeatures::TEXTURE_BINDING_ARRAY),
                ..default()
            })),
            // Frozen-pose captures must wait for shaders, including cold DX12 ones.
            synchronous_pipeline_compilation: true,
            ..default()
        }
    }

    pub fn assert_valid_pipelines(app: &App) {
        use bevy::render::render_resource::{CachedPipelineState, PipelineCache};
        for pipeline in app
            .sub_app(bevy::render::RenderApp)
            .world()
            .resource::<PipelineCache>()
            .pipelines()
        {
            if let CachedPipelineState::Err(error) = &pipeline.state {
                panic!("Lighting shader failed: {error}");
            }
        }
    }
}

/// What the menu and core loading call in this crate.
pub const HOOKS: reverserally_core::hooks::RenderHooks = reverserally_core::hooks::RenderHooks {
    start_prepared,
    stop,
    reset_loading_clock,
    apply_options,
};

/// Session presentation. `presentation` supplies the Options plugin for the
/// pause menu.
pub fn configure(app: &mut App, presentation: &reverserally_core::hooks::Presentation) {
    app.insert_resource(HOOKS);
    #[cfg(feature = "android-spike")]
    {
        reverserally_race_ui::android::configure_navigation(app);
        app.init_resource::<reverserally_race_ui::android::touch::Controls>()
            .init_resource::<reverserally_race_ui::android::view_controls::ViewControls>()
            .init_resource::<reverserally_race_ui::controller_ui::TouchActions>();
        // The tray clears itself outside races, so neither system waits for one.
        app.add_systems(
            PreUpdate,
            reverserally_race_ui::android::view_controls::input
                .after(bevy::input::InputSystems)
                .before(reverserally_race_ui::controller_ui::resolve),
        );
        app.add_systems(Update, reverserally_race_ui::android::view_controls::paint);
        app.add_systems(
            Update,
            (
                reverserally_race_ui::android::touch::menu_controls,
                reverserally_race_ui::android::touch::skip_control,
            )
                .before(reverserally_race_ui::android::touch::update)
                .run_if(active)
                .run_if(reverserally_core::loading::idle),
        );
        app.add_systems(
            Update,
            (
                reverserally_race_ui::android::touch::update,
                reverserally_race_ui::android::touch::update_captions,
            )
                .chain()
                .after(reverserally_race_ui::android::update_race_flow)
                .before(drive)
                .run_if(active)
                .run_if(reverserally_core::loading::idle),
        );
        app.add_systems(
            Update,
            lifecycle::spike_lifecycle
                .before(reverserally_race_ui::android::update_race_flow)
                .run_if(active),
        );
        app.add_systems(
            Update,
            reverserally_race_ui::android::update_race_flow
                .before(drive)
                .after(reverserally_race_ui::replay_ui::input)
                .run_if(active)
                .run_if(reverserally_core::loading::idle),
        );
    }
    let launch = app
        .world()
        .get_resource::<reverserally_core::options_state::Editor>()
        .and_then(|editor| editor.effective.as_ref());
    let android = launch.is_some_and(|args| args.android_app);
    if let Some(mode) = launch.and_then(|args| args.atmosphere) {
        app.insert_resource(mode);
    }
    if !android {
        atmosphere::configure(app);
        app.insert_non_send(reverserally_net::eos::enter_external_event_loop());
    }
    app.add_systems(
        First,
        |events: Option<NonSend<reverserally_net::eos::ExternalEventLoop>>,
         windows: Query<(Entity, &Window)>,
         native: Option<NonSend<bevy::winit::WinitWindows>>,
         simulation: Option<NonSend<Simulation>>| {
            if events.is_none() {
                return;
            }
            let window = windows.iter().next();
            reverserally_net::eos::set_window_context(reverserally_net::eos::WindowContext {
                focused: window.map(|(_, window)| window.focused),
                minimized: window
                    .and_then(|(entity, _)| native.as_ref()?.get_window(entity)?.is_minimized()),
                racing: simulation.is_some(),
            });
            reverserally_net::eos::tick_main_thread()
        },
    );
    reverserally_core::ui_font::configure(app);
    // Menu transitions, preview completion and loading can change WinitSettings.
    // Apply this after them, including while a modal suppresses menu systems.
    // Hosts with no joined guests must still answer discovery promptly.
    app.add_systems(
        Last,
        |events: Option<NonSend<reverserally_net::eos::ExternalEventLoop>>,
         mut settings: ResMut<WinitSettings>| {
            if events.is_none() {
                return;
            }
            if reverserally_net::eos::needs_updates()
                && (settings.focused_mode != bevy::winit::UpdateMode::Continuous
                    || settings.unfocused_mode != bevy::winit::UpdateMode::Continuous)
            {
                *settings = WinitSettings::continuous();
            }
        },
    );
    app.add_plugins(reverserally_core::loading::Plugin);
    app.init_resource::<ghosts::Scene>();
    configure_overlay(app);
    lighting::configure_shadows(app);
    app.init_resource::<reverserally_race_ui::replay_ui::Controls>();
    app.init_resource::<reverserally_race_ui::race_ui::Cards>();
    reverserally_audio::audio::configure(app);
    reverserally_core::quit::configure(app);
    (presentation.options)(app);
    reverserally_race_ui::controller_ui::configure(app);
    configure_camera(app);
    reverserally_core::light_clusters::configure(app);
    reverserally_race_ui::hud::floating::configure(app);
    reverserally_core::ui_theme::configure(app);
    gr2_debug::configure(app);
    app.init_resource::<reverserally_race_ui::skill_estimate::Estimate>();
    app.add_systems(
        Update,
        (
            reverserally_core::particle_debug::keyboard
                .run_if(reverserally_race_ui::race_ui::allows_input)
                .run_if(reverserally_core::quit::inactive),
            reverserally_race_ui::race_ui::buttons
                .after(reverserally_race_ui::race_ui::TouchScrollSet)
                .run_if(reverserally_core::quit::inactive),
            reverserally_race_ui::race_ui::save_keyboard.run_if(reverserally_core::quit::inactive),
            reverserally_race_ui::race_ui::pause_keyboard.run_if(reverserally_core::quit::inactive),
            reverserally_race_ui::race_ui::pause_standings::input
                .run_if(reverserally_core::quit::inactive),
            reverserally_race_ui::replay_ui::input
                .after(reverserally_race_ui::race_ui::TouchScrollSet)
                .run_if(reverserally_core::quit::inactive),
            reverserally_core::particle_render::fireworks::keyboard
                .run_if(reverserally_core::quit::inactive),
            drive,
            (
                reverserally_audio::audio::update,
                crate::checkpoint_visual::update,
                crate::finish_visual::update,
            )
                .chain(),
            reverserally_race_ui::race_ui::cards,
            reverserally_race_ui::race_ui::paint,
            (
                reverserally_race_ui::skill_estimate::update,
                reverserally_race_ui::skill_estimate::paint,
            )
                .chain(),
            (
                reverserally_race_ui::race_ui::pause_selection,
                reverserally_race_ui::race_ui::pause_standings::highlight,
            ),
            (
                reverserally_race_ui::hud::modern::keyboard
                    .run_if(reverserally_core::quit::inactive),
                presentation::layout_debug,
                reverserally_race_ui::hud::update,
                reverserally_race_ui::hud::modern::update,
            )
                .chain(),
            toggle_hud.run_if(reverserally_core::quit::inactive),
            reverserally_race_ui::replay_ui::paint,
            reverserally_core::track::update_surface,
        )
            .chain()
            .after(reverserally_core::options_state::Input)
            .run_if(active)
            .run_if(reverserally_core::loading::idle),
    );
    // Render the actual camera, weather and material variants under the loading
    // overlay. Input, countdown and physics stay gated above until they are ready.
    app.add_systems(
        Update,
        (
            reverserally_core::collision_scene::render::update,
            (
                (
                    display_cars,
                    cars::spin_wheels,
                    cars::update_polygon_lights,
                    reverserally_core::simple_shadows::update,
                )
                    .chain(),
                gr2_debug::refresh_replay,
                display,
                // The dot keeps its screen size for this frame's camera.
                blue_flags::update,
                gr2_debug::update,
                ghosts::update,
            )
                .chain(),
            (
                reverserally_core::rain_lights::update,
                reverserally_core::tyre_trails::update,
            )
                .chain(),
            (
                reverserally_core::particle_render::update,
                reverserally_core::particle_render::update_debris,
                reverserally_core::particle_render::update_impacts,
                reverserally_core::particle_render::fireworks::celebrate,
                reverserally_core::particle_render::fireworks::update,
                reverserally_core::water_effects::update,
            )
                .chain(),
            update_shadows,
            (
                update_lighting,
                weather::update,
                local_water::update,
                reverserally_core::water_material::update,
                reverserally_core::headlights::update,
                reverserally_core::light_fade::update,
                reverserally_core::loading::prepare_weather,
            )
                .chain(),
        )
            .chain()
            .after(reverserally_core::track::update_surface)
            .run_if(active),
    )
    .add_systems(Last, finish_on_exit.run_if(active))
    .add_systems(
        PostUpdate,
        cars::ground_tyres
            .before(reverserally_visual::car_visual::place_standard_parts)
            .run_if(active),
    )
    .add_systems(
        Update,
        reverserally_race_ui::fps::update
            .after(display)
            .run_if(active)
            .run_if(reverserally_core::loading::idle),
    );
    app.add_systems(
        Update,
        reverserally_core::benchmark::progress
            .after(drive)
            .run_if(active)
            .run_if(reverserally_core::loading::idle),
    );
    app.add_systems(
        Update,
        reverserally_core::multiplayer::status_ui
            .after(drive)
            .run_if(active)
            .run_if(reverserally_core::loading::idle),
    );
    app.add_systems(Update, scene::sync_scene_target.run_if(active));
    app.add_plugins(reverserally_core::cloud_material::CloudPlugin);
    #[cfg(feature = "ai-profile")]
    app.add_systems(
        Last,
        profile::collect
            .before(finish_on_exit)
            .run_if(active)
            .run_if(reverserally_core::loading::idle),
    );
    app.init_resource::<reverserally_core::particle_render::CloudHistory>();
    app.init_resource::<reverserally_core::particle_render::CloudTextures>();
    app.init_resource::<reverserally_core::particle_render::fireworks::Show>();
    app.init_resource::<reverserally_core::particle_render::fireworks::Mode>();
    app.init_resource::<reverserally_core::particle_debug::DebugControls>();
    app.init_resource::<reverserally_core::render_shared::CheckpointVisualEnabled>();
    app.init_resource::<crate::finish_visual::Enabled>();
    app.init_resource::<crate::grid_visual::Enabled>();
}
