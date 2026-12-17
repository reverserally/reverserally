//! Mobile presentation of season setup's Calendar: the same draft and edits
//! as the desktop tab, as cards.
use super::*;

#[cfg(feature = "android-spike")]
pub fn touch_text(menu: &Menu) -> Option<String> {
    menu.modals
        .season_calendar
        .typing
        .then(|| menu.modals.season_name.clone())
}
#[cfg(feature = "android-spike")]
pub fn finish_touch_text(menu: &mut Menu, value: Option<String>) {
    if !menu.modals.season_calendar.typing {
        return;
    }
    if let Some(value) = value {
        menu.modals.season_name = value
            .chars()
            .filter(|c| !c.is_control())
            .take(reverserally_core::seasons::NAME_LIMIT)
            .collect();
    }
    menu.modals.season_calendar.typing = false;
    menu.dirty = true;
}

/// The Calendar section: name and format, the rounds and the selected
/// round's rules.
pub fn calendar(ui: &mut reverserally_core::touch_ui::Ui, body: Entity, menu: &Menu) {
    use reverserally_core::touch_ui::Tone;
    let calendar = &menu.modals.season_calendar;
    let races = races(menu);
    let edit = |edit: Edit| Some(Action::EditSeason(edit));
    let name = ui.card(body);
    ui.note(name, "SEASON NAME");
    let row = ui.row(name, 8.);
    let button = ui.button(
        row,
        &menu.modals.season_name,
        edit(Edit::Name),
        Tone::Secondary,
    );
    ui.grow(button);
    ui.button(
        row,
        if menu.rally() { "Rally" } else { "Race" },
        edit(Edit::Format),
        Tone::Secondary,
    );
    ui.title(body, "Calendar");
    ui.choice(
        body,
        "All rounds",
        &summary_line(all_rounds(menu), menu.rally()),
        edit(Edit::Select(None)),
        calendar.selected.is_none(),
    );
    if calendar.selected.is_none() {
        rules(ui, body, menu, None);
    }
    // The section scrolls, so every round is listed.
    for (i, race) in races.iter().enumerate() {
        let selected = calendar.selected == Some(i);
        let track = menu
            .catalog
            .tracks
            .get(race.track)
            .map_or("Missing track", |t| t.name.as_str());
        ui.choice(
            body,
            &format!("{:02}  {track}", i + 1),
            &format!(
                "{}{}",
                summary_line(race.rules, menu.rally()),
                if race.custom { ", own rules" } else { "" }
            ),
            edit(Edit::Select(Some(i))),
            selected,
        );
        if selected {
            let actions = ui.row(body, 8.);
            ui.button(
                actions,
                "Up",
                (i > 0).then_some(Action::EditSeason(Edit::Move(i, -1))),
                Tone::Secondary,
            );
            ui.button(
                actions,
                "Down",
                (i + 1 < races.len()).then_some(Action::EditSeason(Edit::Move(i, 1))),
                Tone::Secondary,
            );
            ui.button(
                actions,
                "Duplicate",
                (races.len() < MAX_ROUNDS).then_some(Action::EditSeason(Edit::Duplicate(i))),
                Tone::Secondary,
            );
            ui.button(actions, "Remove", edit(Edit::Remove(i)), Tone::Danger);
            rules(ui, body, menu, Some(i));
        }
    }
    if races.is_empty() {
        ui.note(body, "Choose tracks in the Tracks section to add rounds.");
    }
}

fn rules(ui: &mut reverserally_core::touch_ui::Ui, body: Entity, menu: &Menu, round: Round) {
    use reverserally_core::touch_ui::{self as skin, Tone};
    let r = round.map_or_else(|| all_rounds(menu), |i| races(menu)[i].rules);
    let rally = menu.rally();
    let edit = |edit: Edit| Some(Action::EditSeason(edit));
    let card = ui.card(body);
    let controls = ui.row(card, 8.);
    let label = ui.text(controls, "Race distance", 19., skin::TEXT);
    ui.grow(label);
    ui.stepper(
        controls,
        &r.laps
            .max(r.minutes.unwrap_or(0))
            .max(r.kilometers.unwrap_or(0))
            .to_string(),
        edit(Edit::RaceLength(round, -1)),
        edit(Edit::RaceLength(round, 1)),
    );
    ui.button(
        controls,
        if r.laps > 0 {
            "laps"
        } else if r.minutes.is_some() {
            "minutes"
        } else {
            "km"
        },
        (!rally).then_some(Action::EditSeason(Edit::RaceUnit(round))),
        Tone::Secondary,
    );
    if !rally {
        ui.choice(
            card,
            "Race start",
            &race_start_text(r),
            edit(Edit::RaceStart(round)),
            false,
        );
        let controls = ui.row(card, 8.);
        let label = ui.text(controls, "Qualifying", 19., skin::TEXT);
        ui.grow(label);
        ui.stepper(
            controls,
            &r.qualifying.length().length.to_string(),
            edit(Edit::QualiLength(round, -1)),
            edit(Edit::QualiLength(round, 1)),
        );
        ui.button(
            controls,
            if r.qualifying.distance == QualifyingDistance::Laps {
                "laps"
            } else {
                "minutes"
            },
            edit(Edit::QualiUnit(round)),
            Tone::Secondary,
        );
        ui.choice(
            card,
            "Qualifying start",
            r.qualifying.start.label(),
            edit(Edit::QualiStart(round)),
            false,
        );
        ui.choice(
            card,
            "Collision penalty",
            r.qualifying.contact_penalty.label(),
            edit(Edit::QualiPenalty(round)),
            false,
        );
    }
    let controls = ui.row(card, 8.);
    ui.button(
        controls,
        if r.reverse_track {
            "Reverse"
        } else {
            "Forward"
        },
        edit(Edit::Reverse(round)),
        Tone::Secondary,
    );
    for &(pointer, name) in &CONDITIONS {
        if !condition_shown(r, pointer) {
            continue;
        }
        let step = |delta| {
            condition_step(r, pointer, delta)
                .map(|_| Action::EditSeason(Edit::Condition(round, pointer, delta)))
        };
        let controls = ui.row(card, 8.);
        let label = ui.text(controls, condition_name(r, pointer, name), 19., skin::TEXT);
        ui.grow(label);
        ui.stepper(controls, &condition_label(r, pointer), step(-1), step(1));
    }
    if let Some(i) = round
        && races(menu)[i].custom
    {
        ui.button(
            card,
            "Reset to All rounds",
            edit(Edit::Reset(i)),
            Tone::Secondary,
        );
    }
}
