//! Browser game and its opt-in host packager.
#[cfg(all(target_arch = "wasm32", not(feature = "wasm-spike")))]
compile_error!("Use cargo xtask wasm to build the browser game");
// The shared desktop files below name core's modules as `reverserally_core::`
// or `crate::`; this crate mirrors the ones they use at its root.
#[cfg(target_arch = "wasm32")]
extern crate self as reverserally_core;
#[expect(
    dead_code,
    reason = "the browser uses part of this shared desktop module"
)]
#[path = "../../crates/core/src/race.rs"]
mod race;
mod bridge {
    #[cfg(target_arch = "wasm32")]
    pub use reverserally_game::session::observation::State;
    pub use reverserally_game::session::observation::{Frame, MAX_PLAYERS};
}
#[cfg(target_arch = "wasm32")]
mod app;
#[cfg(all(target_arch = "wasm32", target_feature = "atomics"))]
mod forecast_pool;
#[cfg(target_arch = "wasm32")]
mod laps;
#[path = "session.rs"]
mod spike;
// The in-race look the shared FPS panel takes its glass and text sizes from.
#[cfg(target_arch = "wasm32")]
#[expect(
    dead_code,
    reason = "the browser uses part of this shared desktop module"
)]
#[path = "../../crates/core/src/ui_theme.rs"]
mod ui_theme;

// Shared desktop effect code, with platform adapters kept outside the session.
#[cfg(target_arch = "wasm32")]
mod render_shared {
    pub(crate) use crate::app::Car;
}
#[cfg(target_arch = "wasm32")]
#[path = "../../crates/core/src/cloud_material.rs"]
mod cloud_material;
#[cfg(target_arch = "wasm32")]
#[path = "../../crates/core/src/particle_debug.rs"]
#[expect(
    dead_code,
    reason = "the browser uses part of this shared desktop module"
)]
mod particle_debug;
#[cfg(target_arch = "wasm32")]
#[path = "../../crates/core/src/particle_render.rs"]
#[expect(
    dead_code,
    reason = "the browser uses part of this shared desktop module"
)]
mod particle_render;
#[cfg(target_arch = "wasm32")]
#[path = "../../crates/core/src/particles.rs"]
#[expect(
    dead_code,
    reason = "the browser uses part of this shared desktop module"
)]
mod particles;
#[cfg(target_arch = "wasm32")]
#[path = "../../crates/core/src/terrain_upload.rs"]
mod terrain_upload;
#[cfg(target_arch = "wasm32")]
#[path = "../../crates/core/src/tyre_trails.rs"]
#[expect(
    dead_code,
    reason = "the browser uses part of this shared desktop module"
)]
mod tyre_trails;
#[cfg(target_arch = "wasm32")]
#[path = "../../crates/core/src/water_effects.rs"]
#[expect(
    dead_code,
    reason = "the browser uses part of this shared desktop module"
)]
mod water_effects;
#[cfg(target_arch = "wasm32")]
fn main() {}

#[cfg(not(target_arch = "wasm32"))]
mod package;
#[cfg(not(target_arch = "wasm32"))]
fn main() -> anyhow::Result<()> {
    package::build()
}
