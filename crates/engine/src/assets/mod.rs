//! Bounded legacy asset decoders and catalogs shared by simulation, menus and previews.
pub use reverserally_physics::assets::{
    Reader, bytes, car, cp1252, cp1252_byte, display_path, files, gr2, hex, hex_text, sha256, track,
};

pub mod car_hd;
pub mod car_tuning;
pub mod catalog;
pub mod defaults;
#[cfg(not(target_arch = "wasm32"))]
pub mod distribution;
pub mod launch;
pub mod palettes;
pub mod records;
pub mod sounds;
pub mod visual;

#[cfg(test)]
mod bytes_tests;
#[cfg(test)]
mod gr2_conditions_tests;
