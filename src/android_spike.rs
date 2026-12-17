//! A NativeActivity APK using the production AI, physics and renderer.
// Keep these exceptions on this wrapper, not the game binary.
#![expect(
    dead_code,
    reason = "host cdylib checks have no exported entry point; Android leaves desktop paths unreachable"
)]
#![cfg_attr(
    target_os = "android",
    expect(unused_imports, reason = "Android leaves desktop paths unreachable")
)]
#![cfg_attr(
    not(target_os = "android"),
    allow(
        unfulfilled_lint_expectations,
        reason = "with no entry point, whole items are dead on the host, so nested expectations never fire"
    )
)]

include!("main.rs");

#[cfg(target_os = "android")]
#[bevy::prelude::bevy_main]
fn main() {
    if let Err(error) = android::launch() {
        // Pre-window failures are presented by android::launch. The normal
        // loading screen presents errors after the graphical loop has started.
        eprintln!("ReverseRally Android: {error:#}");
    }
}
