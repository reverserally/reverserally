//! Desktop track/car editor mode and scenery object gallery. Only desktop
//! graphics builds depend on this crate.
pub mod car_editor_ui;
pub mod editor;
pub mod editor_preview;
pub mod editor_ui;
pub mod object_gallery;

#[cfg(test)]
extern crate reverserally_test_identity as _;
