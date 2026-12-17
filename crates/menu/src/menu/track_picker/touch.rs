//! Mobile presentation of the shared editor state and actions.
use super::*;

/// The count to edit while the dialog's count is being typed.
#[cfg(feature = "android-spike")]
pub fn touch_text(menu: &Menu) -> Option<String> {
    let state = &menu.modals.random_tracks;
    (state.open && state.typing).then(|| state.count.to_string())
}

/// Android's text dialog closed on the count: keep its digits, or the old
/// count when it was cancelled or held none.
#[cfg(feature = "android-spike")]
pub fn finish_touch_count(menu: &mut Menu, value: Option<String>) {
    let state = &mut menu.modals.random_tracks;
    state.typing = false;
    if let Some(count) = value.and_then(|value| value.trim().parse::<usize>().ok()) {
        state.count = count.min(999_999);
        state.notice.clear();
    }
    menu.dirty = true;
}

pub fn draw(ui: &mut reverserally_core::touch_ui::Ui, root: Entity, menu: &Menu) {
    use reverserally_core::touch_ui::{self as skin, Tone};
    let state = &menu.modals.random_tracks;
    let summary = summary(menu);
    let (body, footer) = ui.screen(
        root,
        "Random tracks",
        "",
        Some(Action::RandomTracks(Edit::Cancel)),
    );
    crate::menu::touch::scroll(ui.commands, body, "random-tracks");
    let card = ui.card(body);
    ui.title(card, "How many tracks?");
    let row = ui.row(card, 10.);
    let series = menu.multi_track();
    ui.stepper(
        row,
        &state.count.to_string(),
        series.then_some(Action::RandomTracks(Edit::Count(-1))),
        series.then_some(Action::RandomTracks(Edit::Count(1))),
    );
    ui.button(
        row,
        "Type a number",
        series.then_some(Action::RandomTracks(Edit::TypeCount)),
        Tone::Secondary,
    );
    ui.button(
        card,
        if state.folder_only {
            "Shown tracks only"
        } else {
            "All folders"
        },
        Some(Action::RandomTracks(Edit::Folder)),
        Tone::Secondary,
    );
    ui.text(
        card,
        format!("{} available", track_grid::tracks_label(summary.available)),
        18.,
        skin::TEXT,
    );
    ui.text(
        body,
        &summary.notice,
        17.,
        if summary.problem {
            skin::DANGER
        } else {
            skin::MUTED
        },
    );
    // Back cancels.
    ui.button(
        footer,
        "Choose tracks",
        summary
            .can_choose
            .then_some(Action::RandomTracks(Edit::Choose)),
        Tone::Primary,
    );
}
