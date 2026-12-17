//! Renderer-independent engine: sessions, persistence, settings, recordings,
//! lap database, AI calibration and asset catalogs.
#![cfg_attr(
    target_arch = "wasm32",
    expect(
        clippy::drop_non_drop,
        reason = "shared host writers close files explicitly; File is a non-Drop stub on WASM"
    )
)]
#[cfg(test)]
extern crate reverserally_test_identity as _;

#[cfg(feature = "ai-profile")]
pub use reverserally_physics::ai_profile;
pub use reverserally_physics::{
    assert_same_fields, car_performance, gr1_objects, gr2_objects, lighting, local_water, parallel,
    physics, pit_limits, reference, scenery_native, terrain_data, test_mode, types, weather,
};

pub mod ai_pace;
pub mod ai_probe;
pub mod ai_skills;
#[cfg(feature = "android-spike")]
pub mod android_bundle;
#[cfg(feature = "android-spike")]
pub mod asset_import;
pub mod assets;
#[cfg(target_arch = "wasm32")]
pub mod browser_history;
pub mod car_setups;
pub mod data_migration;
pub mod file_publish;
#[cfg(not(target_arch = "wasm32"))]
pub mod ghost;
pub mod keybinds;
pub mod lap_context;
#[cfg(not(target_arch = "wasm32"))]
pub mod lap_database;
#[cfg(all(not(target_os = "android"), not(target_arch = "wasm32")))]
pub mod logging;
pub mod paths;
pub mod profile_stats;
pub mod profiles;
pub mod recording;
pub mod release;
pub mod save_task;
pub mod session;
pub mod settings;
#[cfg(not(target_arch = "wasm32"))]
pub mod terrain_materials;
#[cfg(not(target_arch = "wasm32"))]
mod terrain_model;
pub mod track_records;

pub mod track_camera_data {
    pub use reverserally_physics::types::{
        TrackCamera, TrackCameraFraming as Framing, track_camera_height_offset as height_offset,
    };
}

#[cfg(test)]
mod physics_tests;
