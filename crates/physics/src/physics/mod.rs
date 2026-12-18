//! Deterministic native handling foundations. No Bevy, clocks, files or FFI.
pub mod ai;
pub mod ai_module;
pub mod blue_flags;
pub mod bollards;
pub mod collision;
#[expect(
    clippy::allow_attributes_without_reason,
    reason = "keep the original arithmetic and evaluation order in the geometry routines"
)]
pub mod cone_generated;
pub mod controls;
pub mod encoding;
pub mod fields;
#[expect(
    clippy::allow_attributes_without_reason,
    reason = "keep the original arithmetic and evaluation order in the geometry routines"
)]
pub mod geometry_generated;
pub mod gr2_ai;
pub mod gr2_cones;
mod gr2_objects;
pub mod land;
pub mod math;
pub mod objects;
pub mod paged;
#[expect(
    clippy::allow_attributes_without_reason,
    reason = "keep the original arithmetic and evaluation order in the geometry routines"
)]
pub mod pair_generated;
pub mod particles;
pub mod persistence;
pub mod pit_traffic;
pub mod pits;
pub mod rasters;
pub mod records;
pub mod recovery;
pub mod rng;
pub mod rolling_start;
pub mod scenery_penalty;
pub mod shared;
pub mod skill_catch_up;
pub mod skill_randomisation;
pub mod skill_trim;
pub mod slipstream;
pub mod spatial;
pub mod start_grid;
mod state_bytes;
pub mod step;
pub mod surfaces;
pub mod takeover;
pub mod terrain;
pub mod tyres;
pub mod vehicle;
pub mod wave_timing;
pub mod wheel;
pub mod world;
