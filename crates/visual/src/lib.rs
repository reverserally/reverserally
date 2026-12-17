//! Shared Bevy visual builders, graphics plugins, shader compiler, gamepad
//! input and desktop updater.
#[cfg(test)]
extern crate reverserally_test_identity as _;

#[cfg(any(feature = "graphics", feature = "wasm-spike"))]
pub(crate) use reverserally_engine::{
    assets, physics, profiles, scenery_native, session, settings, terrain_data, track_records,
};
#[cfg(all(
    feature = "graphics",
    not(target_os = "android"),
    not(target_arch = "wasm32")
))]
pub(crate) use reverserally_engine::{file_publish, paths, release};

#[cfg(any(feature = "graphics", feature = "wasm-spike"))]
pub mod car_raster;
#[cfg(any(feature = "graphics", feature = "wasm-spike"))]
pub mod car_visual;
#[cfg(feature = "graphics")]
pub mod gamepad;
#[cfg(feature = "graphics")]
pub mod graphics_plugins;
#[cfg(feature = "graphics")]
pub mod late_present;
#[cfg(all(test, feature = "graphics"))]
mod log_capture_tests;
#[cfg(feature = "graphics")]
pub mod shader_compiler;
#[cfg(any(feature = "graphics", feature = "wasm-spike"))]
pub mod track_camera;
#[cfg(all(
    feature = "graphics",
    not(target_os = "android"),
    not(target_arch = "wasm32")
))]
pub mod updater;
#[cfg(any(feature = "graphics", feature = "wasm-spike"))]
pub mod visual_lighting;
#[cfg(any(feature = "graphics", feature = "wasm-spike"))]
pub mod visual_mesh;
#[cfg(any(feature = "graphics", feature = "wasm-spike"))]
pub mod visual_shadows;
