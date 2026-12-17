//! Mobile quit confirmation.
use super::*;
use crate::touch_ui::{Tone, Ui};

pub(super) fn draw(commands: &mut Commands, overlay: Entity, factor: f32) {
    let mut ui = Ui::new(commands, 1. / factor);
    let (body, footer) = ui.screen(overlay, "Quit ReverseRally?", "", None::<Answer>);
    ui.note(
        body,
        "Your profiles, seasons and completed recordings stay on this device.",
    );
    ui.button(footer, "Keep playing", Some(Answer(false)), Tone::Primary);
    ui.button(footer, "Quit game", Some(Answer(true)), Tone::Danger);
}
