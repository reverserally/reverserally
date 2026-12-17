//! Cross-crate integration and visual-QA suites testing `menu`, `options`, `render`,
//! `race_ui`, `hud`, `audio`, `editor` and `core` together inside `reverserally-game`.

#![allow(
    unused_imports,
    reason = "shared test prelude mirroring menu.rs and render.rs"
)]

pub(crate) use anyhow::{Context, Result};
pub(crate) use bevy::{
    input::keyboard::Key,
    prelude::*,
    window::{ExitCondition, PresentMode, WindowCloseRequested},
    winit::WinitSettings,
};
pub(crate) use reverserally_engine::physics::world::driver_limit;
pub(crate) use reverserally_engine::profiles::{self, Driver};
pub(crate) use reverserally_engine::settings::{
    QualifyingDistance, QualifyingSettings, RaceDistance,
};
pub(crate) use std::{ffi::OsString, fs, path::PathBuf, time::Duration};

pub(crate) use crate::Args;
pub(crate) use crate::menu::*;
pub(crate) use crate::options::EditorUi as _;
pub(crate) use menu_session as session_tests;

#[path = "menu_session_tests.rs"]
pub(crate) mod menu_session;

mod cross_crate_tests;

#[cfg(feature = "android-spike")]
mod android_tests;
#[cfg(editor)]
mod editing_tests;
mod gamepad_tests;
mod pre_race_tests;
mod scaling_tests;
