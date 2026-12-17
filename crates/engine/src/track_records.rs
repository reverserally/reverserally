//! Track-file record updates; SQLite retains lap and ghost history.
pub use reverserally_physics::track_records::*;
mod writing;
pub use writing::{Lap, Saved, save};
