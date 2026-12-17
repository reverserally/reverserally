//! Renderer-free, persistence-free core simulation, physics, scenery geometry
//! and binary track/car decoders.
#[cfg(test)]
extern crate reverserally_test_identity as _;

#[cfg(feature = "ai-profile")]
pub mod ai_profile;
pub mod assets;
pub mod car_performance;
pub mod gr1_objects;
pub mod gr2_objects;
pub mod lighting;
pub mod local_water;
pub mod parallel;
pub mod physics;
pub mod pit_limits;
pub mod reference;
pub mod scenery_native;
pub mod terrain_data;
pub mod test_mode;
pub mod track_records;
pub mod types;
pub mod weather;

pub mod settings {
    pub use crate::types::{ForceObjectStyle, RallySettings};
}
