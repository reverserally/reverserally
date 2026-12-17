//! Core simulation runtime, CLI arguments, shared Bevy resources/hooks, and 3D world/materials.
//! Independent presentation crates (`menu`, `race-ui`, `render`, `audio`, `editor`) compile in
//! parallel above this crate.

#[cfg(all(test, feature = "graphics"))]
pub mod addon_schemas;
#[cfg(feature = "android-spike")]
pub mod android;
pub mod args;
#[cfg(feature = "graphics")]
pub mod benchmark;
pub mod benchmark_setup;
pub mod bridge;
#[cfg(not(any(target_os = "android", target_arch = "wasm32")))]
pub mod browser;
#[cfg(feature = "graphics")]
pub mod camera;
#[cfg(feature = "graphics")]
pub mod car;
#[cfg(feature = "graphics")]
pub mod car_lighting;
pub mod catalog_export;
#[cfg(feature = "graphics")]
pub mod clipboard;
#[cfg(feature = "graphics")]
pub mod cloud_material;
#[cfg(feature = "graphics")]
pub mod cloud_shadows;
pub mod collision_scene;
#[cfg(feature = "graphics")]
pub mod custom_camera;
#[cfg(feature = "graphics")]
pub mod editor_handoff;
#[cfg(all(
    feature = "graphics",
    not(target_os = "android"),
    not(target_arch = "wasm32")
))]
pub mod file_dialog;
#[cfg(feature = "graphics")]
pub mod fps_panel;
#[cfg(feature = "graphics")]
pub mod free_camera;
#[cfg(feature = "graphics")]
pub mod fuel;
#[cfg(feature = "graphics")]
pub mod gpu_timing;
pub mod graphics;
#[cfg(feature = "graphics")]
pub mod ground_material;
#[cfg(feature = "graphics")]
pub mod ground_pattern;
#[cfg(feature = "graphics")]
pub mod ground_surface;
#[cfg(feature = "graphics")]
pub mod ground_upscale;
#[cfg(feature = "graphics")]
pub mod headlights;
#[cfg(feature = "graphics")]
pub mod hooks;
#[cfg(feature = "graphics")]
pub mod input;
#[cfg(feature = "graphics")]
pub mod lens_drops;
#[cfg(feature = "graphics")]
pub mod light_clusters;
#[cfg(feature = "graphics")]
pub mod light_fade;
#[cfg(feature = "graphics")]
pub mod lighting_bindings;
#[cfg(feature = "graphics")]
pub mod loading;
#[cfg(feature = "graphics")]
pub mod local_water;
#[cfg(feature = "graphics")]
pub mod menu_shared;
pub mod multiplayer;
#[cfg(feature = "graphics")]
pub mod options_state;
#[cfg(feature = "graphics")]
pub mod outside_material;
#[cfg(feature = "graphics")]
pub mod particle_debug;
#[cfg(feature = "graphics")]
pub mod particle_render;
pub mod particles;
#[cfg(feature = "graphics")]
pub mod precipitation_material;
#[cfg(feature = "graphics")]
pub mod preview;
#[cfg(feature = "graphics")]
pub mod quit;
pub mod race;
#[cfg(feature = "graphics")]
pub mod race_flow;
#[cfg(feature = "graphics")]
pub mod race_request;
#[cfg(feature = "graphics")]
pub mod rain_lights;
#[cfg(feature = "graphics")]
pub mod record_preview;
pub mod release_fixtures;
#[cfg(feature = "graphics")]
pub mod render_shared;
#[cfg(feature = "graphics")]
pub mod render_warmup;
pub mod replay;
#[cfg(feature = "graphics")]
pub mod replay_shared;
#[cfg(feature = "graphics")]
pub mod scenery;
#[cfg(feature = "graphics")]
pub mod seasons;
#[cfg(feature = "graphics")]
pub mod simple_shadows;
pub mod simulation;
#[cfg(feature = "graphics")]
pub mod skybox;
#[cfg(feature = "graphics")]
pub mod sound_pack;
#[cfg(feature = "graphics")]
pub mod surroundings;
pub mod terrain;
#[cfg(feature = "graphics")]
pub mod terrain_upload;
#[cfg(any(test, feature = "test-support"))]
pub mod test_fixture;
#[cfg(feature = "graphics")]
pub mod touch_ui;
#[cfg(feature = "graphics")]
pub mod track;
#[cfg(feature = "graphics")]
pub mod track_baseline;
#[cfg(feature = "graphics")]
pub mod tyre_trails;
#[cfg(feature = "graphics")]
pub mod ui_font;
#[cfg(feature = "graphics")]
pub mod ui_theme;
#[cfg(feature = "graphics")]
pub mod water_effects;
#[cfg(feature = "graphics")]
pub mod water_material;
#[cfg(feature = "graphics")]
pub mod wave_start;
#[cfg(feature = "graphics")]
pub mod weather;
#[cfg(feature = "graphics")]
pub mod window_state;

#[cfg(test)]
extern crate reverserally_test_identity as _;

#[cfg(feature = "graphics")]
pub use args::prepare_session;
pub use args::{
    Args, BUILD_VERSION, CameraMode, ExitStatus, GalleryCategory, GalleryLighting, Mode, absolute,
    asset_directory, data_folder, parse_camera_pose, run_session_with, session_options,
};

/// Readers that check stored seasons and templates during data upgrades.
/// Builds without graphics have no seasons.
pub const VALIDATORS: reverserally_engine::data_migration::Validators =
    reverserally_engine::data_migration::Validators {
        #[cfg(feature = "graphics")]
        season: Some(|document| seasons::SavedSeason::decode(document).map(drop)),
        #[cfg(not(feature = "graphics"))]
        season: None,
        #[cfg(feature = "graphics")]
        template: Some(seasons::template::validate),
        #[cfg(not(feature = "graphics"))]
        template: None,
    };
