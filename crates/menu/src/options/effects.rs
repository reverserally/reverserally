//! Effects page preset buttons; the presets themselves are shared model.
use super::*;

pub(super) fn buttons(commands: &mut Commands, footer: Entity, editor: &Editor) {
    for (name, preset) in [
        ("Classic", Preset::Classic),
        ("Enhanced", Preset::Enhanced),
        ("Cinematic", Preset::Cinematic),
        ("Diorama", Preset::Diorama),
    ] {
        button(
            commands,
            footer,
            name,
            150.,
            Action::Preset(preset),
            editor.draft.graphics.looks == preset.looks(),
        );
    }
}
