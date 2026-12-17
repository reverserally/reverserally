use bevy::{ecs::system::NonSendMarker, prelude::*, window::PrimaryWindow};
pub use reverserally_core::file_dialog::{FileDialog, Kind};

pub(super) fn poll(
    window: Single<Entity, With<PrimaryWindow>>,
    mode: Res<crate::car_editor_ui::Mode>,
    mut track: ResMut<crate::editor_ui::Editor>,
    mut car: ResMut<crate::car_editor_ui::CarEditor>,
    _main_thread: NonSendMarker,
) {
    match *mode {
        crate::car_editor_ui::Mode::Track => track.poll_file_dialog(*window),
        crate::car_editor_ui::Mode::Car => car.poll_file_dialog(*window),
    }
}
