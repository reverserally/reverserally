//! Whether this executable runs tests: they get the HD car textures, horn
//! seed and results timing a single game crate gave them under `cfg!(test)`,
//! whichever crate the code under test now lives in.
//!
//! Each crate's unit-test executable links `reverserally-test-identity`,
//! which sets the flag; shipped executables and integration tests link
//! `src/linked.rs`, which clears it. Unit tests of the game executable link
//! the game too, so its harness calls [`enable`] before `main`.
use std::sync::atomic::{AtomicBool, Ordering};

unsafe extern "Rust" {
    #[link_name = "reverserally_unit_test"]
    safe static UNIT_TEST: bool;
}

static ENABLED: AtomicBool = AtomicBool::new(false);

/// Only for the game executable's test harness, before any test runs.
pub fn enable() {
    ENABLED.store(true, Ordering::Relaxed);
}

pub fn enabled() -> bool {
    UNIT_TEST || ENABLED.load(Ordering::Relaxed)
}
