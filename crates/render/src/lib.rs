//! Native race window presentation, cameras, lighting, ghosts, debug visuals and frame loop.
pub mod checkpoint_visual;
pub mod finish_visual;
pub mod grid_visual;
pub mod render;

#[cfg(test)]
extern crate reverserally_test_identity as _;
#[cfg(test)]
mod test_support;
