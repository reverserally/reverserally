//! Executable boundary shared by the game, tools, browser, Android and tests.
#[cfg(not(target_arch = "wasm32"))]
pub use reverserally_editor_core::{car_editor, track_editor};
pub use reverserally_engine::*;
#[cfg(not(target_arch = "wasm32"))]
pub mod preview_inputs;
#[cfg(not(target_arch = "wasm32"))]
pub use reverserally_net::{eos, eos_sdk, lan};
#[cfg(all(
    feature = "graphics",
    not(target_os = "android"),
    not(target_arch = "wasm32")
))]
pub use reverserally_visual::updater;
#[cfg(any(feature = "graphics", feature = "wasm-spike"))]
pub use reverserally_visual::{
    car_raster, car_visual, track_camera, visual_lighting, visual_mesh, visual_shadows,
};
#[cfg(feature = "graphics")]
pub use reverserally_visual::{gamepad, graphics_plugins, late_present, shader_compiler};

// SAFETY: these unique symbols match the immutable imports in release.rs.
// Only the final package sees the changing fingerprint and distribution data.
#[unsafe(export_name = "reverserally_sources")]
static SOURCES: &str = concat!(env!("GAME_SOURCE_ID"), "/", env!("GAME_RUSTC"));
#[unsafe(export_name = "reverserally_identity")]
static IDENTITY: &str = concat!(
    env!("GAME_SOURCE_ID"),
    "/",
    env!("GAME_RUSTC"),
    "/",
    env!("GAME_TARGET")
);
#[unsafe(export_name = "reverserally_build_version")]
static BUILD_VERSION: &str = concat!(env!("CARGO_PKG_VERSION"), "+", env!("GAME_GIT_REVISION"));
#[unsafe(export_name = "reverserally_git_sha")]
static GIT_SHA: &str = env!("GAME_GIT_SHA");
#[unsafe(export_name = "reverserally_rustc")]
static RUSTC: &str = env!("GAME_RUSTC");
#[unsafe(export_name = "reverserally_target")]
static TARGET: &str = env!("GAME_TARGET");
#[unsafe(export_name = "reverserally_eos_config")]
static EOS_CONFIG: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/eos-player.json"));
#[unsafe(export_name = "reverserally_update_feed")]
static UPDATE_FEED: Option<&str> = option_env!("GAME_UPDATE_FEED");
// The game's own unit tests enable test mode at startup (src/main.rs).
#[unsafe(export_name = "reverserally_unit_test")]
static UNIT_TEST: bool = false;
