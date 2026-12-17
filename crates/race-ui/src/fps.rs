//! Desktop session inputs for the FPS display.
use bevy::prelude::*;
pub use panel::Overlay;
pub use panel::{History, spawn};
use reverserally_core::fps_panel as panel;
pub fn update(
    presentation: (
        Res<reverserally_core::render_shared::ViewState>,
        Res<reverserally_core::particle_debug::DebugControls>,
        Option<Res<crate::hud::modern::Preferences>>,
    ),
    mut panel: panel::Panel,
) {
    let (view, controls, preferences) = presentation;
    panel.draw(
        &view.fps_history,
        controls.fps,
        view.fps_target,
        preferences.as_ref().is_some_and(|p| p.occupies_top_right()),
    );
}
