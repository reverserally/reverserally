//! Headless track and car editor document models, importers and optimizers.
#[cfg(test)]
extern crate reverserally_test_identity as _;

#[cfg(test)]
pub(crate) use reverserally_engine::{
    ai_skills, assert_same_fields, lighting, recording, session, settings, weather,
};
pub(crate) use reverserally_engine::{
    assets, file_publish, gr1_objects, gr2_objects, parallel, physics, pit_limits, profiles,
    scenery_native, terrain_data, terrain_materials, track_camera_data as track_camera,
};

#[cfg(not(target_arch = "wasm32"))]
pub mod car_editor;
#[cfg(not(target_arch = "wasm32"))]
pub mod track_editor;

#[cfg(all(test, not(target_arch = "wasm32")))]
mod engine_editor_tests;
#[cfg(all(test, not(target_arch = "wasm32")))]
mod gr2_tests;
