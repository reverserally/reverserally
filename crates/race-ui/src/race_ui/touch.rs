//! Touch layouts read the same captured race classification as the desktop overlay.
use super::*;
use reverserally_core::preview::TimeText as _;
use reverserally_core::touch_ui::{self as skin, Tone, Ui};

/// What the touch overlay reads.
#[derive(Clone, Copy)]
pub(super) struct View<'a> {
    pub sim: &'a Simulation,
    pub flow: &'a Flow,
    pub season: Option<&'a reverserally_core::menu_shared::Season>,
    pub cards: Option<&'a Cards>,
    pub skills: standings::Skills<'a>,
    pub positions: reverserally_engine::settings::HudPositions,
}

pub(super) fn draw(commands: &mut Commands, root: Entity, view: View<'_>, scale: f32, area: Rect) {
    let View {
        sim, flow, season, ..
    } = view;
    commands.entity(root).insert(Node {
        position_type: PositionType::Absolute,
        left: px(area.min.x / scale),
        top: px(area.min.y / scale),
        width: px(area.width() / scale),
        height: px(area.height() / scale),
        ..default()
    });
    let mut ui = Ui::new(commands, scale);
    let track = sim.log.launch.track.name.as_str();
    if let Some(action) = flow.confirmation {
        let (body, footer) = ui.screen(
            root,
            if action == Action::Restart {
                "Restart session?"
            } else if action == Action::EndSeason {
                "End season?"
            } else {
                "End session?"
            },
            track,
            None::<Action>,
        );
        ui.note(body, "Confirm to leave the current session.");
        ui.button(
            footer,
            "Go back",
            Some(Action::CancelDecision),
            Tone::Secondary,
        );
        ui.button(
            footer,
            "Confirm",
            Some(Action::ConfirmDecision),
            Tone::Danger,
        );
        return;
    }
    if let Some(dialog) = &flow.save_dialog {
        let (body, footer) = ui.screen(root, "Save replay", track, None::<Action>);
        ui.title(body, &dialog.name);
        ui.note(body, &dialog.status);
        ui.button(footer, "Back", Some(Action::CancelSave), Tone::Secondary);
        ui.button(
            footer,
            "Save replay",
            Some(Action::ConfirmSave),
            Tone::Primary,
        );
        return;
    }
    if flow.standings_open() {
        pause_standings::touch(
            &mut ui,
            root,
            &pause_standings::Screen {
                sim,
                flow,
                season,
                cards: view.cards,
                positions: view.positions,
                ai_skills: view.skills.ai,
            },
        );
        return;
    }
    if flow.phase == Phase::Paused {
        // A resuming rewind leaves only Resume and the ways out, as on desktop.
        let menu = super::PauseMenu::of(sim, flow);
        let (body, footer) = ui.screen(root, "Paused", track, None::<Action>);
        reverserally_core::touch_ui::scroll(ui.commands, body, "pause");
        for actions in [
            vec![
                ("Restart", Action::RequestRestart),
                ("Watch replay", Action::OpenReplay),
                ("Settings", Action::Options),
            ],
            vec![
                ("Standings", Action::OpenStandings),
                (
                    "End session",
                    if sim.race.as_ref().is_some_and(|r| r.qualifying) {
                        Action::RequestEndSession
                    } else {
                        Action::RequestLeave
                    },
                ),
                ("End season", Action::RequestEndSeason),
            ],
        ] {
            let row = ui.row(body, 10.);
            for (label, action) in actions {
                if (action == Action::RequestEndSeason && season.is_none()) || !menu.offers(action)
                {
                    continue;
                }
                let button = ui.button(row, label, Some(action), Tone::Secondary);
                ui.grow(button);
            }
        }
        if sim.rewind_range().is_some() && !menu.preparing && !sim.rewind_closed_by_finish() {
            ui.button(body, "Rewind", Some(Action::OpenRewind), Tone::Secondary);
        }
        ui.note(body, &flow.replay_status);
        let spacer = ui.column(footer, 0.);
        ui.grow(spacer);
        ui.button(footer, "Resume", Some(Action::Resume), Tone::Primary);
        return;
    }
    if flow.phase == Phase::Results && sim.race.is_some() {
        results(&mut ui, root, view);
        return;
    }
    briefing(&mut ui, root, view);
}

/// The briefing before the start: the session, the grid with each driver's
/// car and, when chosen, AI skill, the track record and the AI's estimate
/// of the player, as the desktop briefing shows them.
fn briefing(ui: &mut Ui, root: Entity, view: View<'_>) {
    let View {
        sim,
        flow,
        cards,
        skills,
        ..
    } = view;
    let track = sim.log.launch.track.name.as_str();
    let hotlap = sim.log.launch.metadata.launch_options.hotlap;
    let (body, footer) = ui.screen(
        root,
        if hotlap {
            "Drivers / grid spot 1"
        } else {
            "Starting grid"
        },
        track,
        None::<Action>,
    );
    reverserally_core::touch_ui::scroll(ui.commands, body, "race-standings");
    ui.text(
        body,
        if sim.race.as_ref().is_some_and(|r| r.qualifying) {
            "Qualifying / Hotlap"
        } else if sim.race.is_none() {
            "Hotlap"
        } else {
            "Race distance"
        },
        18.,
        skin::ACCENT,
    );
    ui.note(body, standings::distance(sim));
    let mut order: Vec<_> = (0..sim.current.count).collect();
    order.sort_by_key(|&i| {
        sim.log
            .launch
            .metadata
            .roster
            .get(i)
            .map_or(i, |driver| driver.grid_slot_or(i))
    });
    for (slot, i) in order
        .into_iter()
        .enumerate()
        .skip(flow.driver_page * 12)
        .take(12)
    {
        // A hotlap starts every driver from the first grid spot.
        let position = if hotlap { 1 } else { slot + 1 };
        let row = driver_row(ui, body, position.to_string(), sim, i, cards, skills.ai);
        // The form this driver races with, whether or not skills show.
        let form = standings::session_form(sim, i);
        if let Some(symbol) = standings::form_symbol(form) {
            ui.text(row, symbol, 22., standings::form_color(form));
        }
    }
    let record = ui.card(body);
    ui.title(record, "Track record");
    let legacy = &sim.log.launch.track.records;
    let reverse = sim.log.launch.metadata.launch_options.reverse_track;
    if let Some(best) = &legacy.slots[0] {
        let line = ui.row(record, 12.);
        if let Some(handle) = cards.and_then(|cards| cards.record.as_ref()) {
            reverserally_core::touch_ui::image(ui, line, handle, 56.);
        }
        let details = ui.column(line, 2.);
        ui.grow(details);
        ui.text(
            details,
            format!("{}  {}", best.time_text(), best.driver),
            20.,
            skin::TEXT,
        );
        ui.note(
            details,
            format!(
                "{} / {}",
                best.date.as_deref().unwrap_or("Date unknown"),
                best.car_name.as_deref().unwrap_or("Car unknown")
            ),
        );
        if reverse {
            ui.note(details, "Reverse laps");
        }
    } else {
        ui.note(
            record,
            if legacy.available {
                "No record yet"
            } else {
                "Records unavailable"
            },
        );
    }
    if let Some(error) = sim.log.manifest["track_record_error"].as_str() {
        ui.note(record, error);
    }
    if let Some(summary) = skills.estimate {
        let card = ui.card(body);
        ui.title(card, "AI pace");
        ui.text(
            card,
            format!(
                "{}  {}{}",
                summary.value_text(),
                summary.spread_text(),
                summary
                    .change_text()
                    .map_or_else(String::new, |change| format!("  {change}"))
            ),
            20.,
            skin::TEXT,
        );
        ui.note(card, summary.parts_text());
    }
    driver_pages(ui, footer, sim.current.count, flow.driver_page);
    let spacer = ui.column(footer, 0.);
    ui.grow(spacer);
    ui.button(footer, "Start session", Some(Action::Start), Tone::Primary);
}

/// One driver's card: the position, car picture, name and car line, with a
/// row to add the values after.
fn driver_row(
    ui: &mut Ui,
    parent: Entity,
    position: String,
    sim: &Simulation,
    i: usize,
    cards: Option<&Cards>,
    ai_skills: bool,
) -> Entity {
    driver_card(ui, parent, position, sim, i, cards, ai_skills).1
}

/// A driver's card and the row inside it that holds the values.
pub(super) fn driver_card(
    ui: &mut Ui,
    parent: Entity,
    position: String,
    sim: &Simulation,
    i: usize,
    cards: Option<&Cards>,
    ai_skills: bool,
) -> (Entity, Entity) {
    let card = ui.card(parent);
    let padding = UiRect::axes(ui.p(16.), ui.p(8.));
    ui.commands
        .entity(card)
        .entry::<Node>()
        .and_modify(move |mut node| node.padding = padding);
    let row = ui.row(card, 12.);
    let badge = ui.text(row, position, 24., skin::ACCENT);
    let width = ui.p(40.);
    ui.commands
        .entity(badge)
        .entry::<Node>()
        .and_modify(move |mut node| {
            node.width = width;
            node.flex_shrink = 0.;
        });
    if let Some(handle) = standings::image(cards, i) {
        reverserally_core::touch_ui::image(ui, row, handle, 44.);
    }
    let name = ui.column(row, 2.);
    ui.grow(name);
    let driver = sim.log.launch.metadata.roster.get(i);
    ui.text(
        name,
        driver.map_or("Driver", |driver| driver.label.as_str()),
        21.,
        skin::TEXT,
    );
    let car = driver.map_or("Car", |driver| driver.car_name.as_str());
    ui.note(
        name,
        standings::car_line(car, standings::ai_skill(sim, i).filter(|_| ai_skills), 40),
    );
    (card, row)
}

/// A value column: the value over an optional detail.
pub(super) fn value(ui: &mut Ui, row: Entity, value: String, color: Color, detail: Option<String>) {
    let column = ui.column(row, 2.);
    ui.commands
        .entity(column)
        .entry::<Node>()
        .and_modify(|mut node| node.align_items = AlignItems::End);
    ui.text(column, value, 20., color);
    if let Some(detail) = detail {
        ui.note(column, detail);
    }
}

fn driver_pages(ui: &mut Ui, footer: Entity, count: usize, page: usize) {
    if count <= 12 {
        return;
    }
    ui.button(
        footer,
        "Previous",
        (page > 0).then_some(Action::PreviousDrivers),
        Tone::Secondary,
    );
    ui.button(
        footer,
        "Next",
        ((page + 1) * 12 < count).then_some(Action::NextDrivers),
        Tone::Secondary,
    );
}

/// The results the desktop overlay shows, from the same classification:
/// qualifying times, race finish, penalties, best laps and points, or the
/// season standings with the points this race added and each driver's form.
fn results(ui: &mut Ui, root: Entity, view: View<'_>) {
    let View {
        sim,
        flow,
        season,
        cards,
        skills,
        ..
    } = view;
    let race = sim.race.as_ref().unwrap();
    let season_page = flow.results_page == ResultsPage::Season && season.is_some();
    let title = if season_page {
        "Season standings"
    } else if race.qualifying {
        "Qualifying results"
    } else {
        "Race results"
    };
    let track = sim.log.launch.track.name.as_str();
    let (body, footer) = ui.screen(root, title, track, None::<Action>);
    reverserally_core::touch_ui::scroll(ui.commands, body, "race-standings");
    ui.note(body, standings::distance(sim));
    let lap_colors = crate::hud::best_lap_colors(sim);
    let lap_color = |i: usize| lap_colors.get(i).copied().flatten().unwrap_or(skin::TEXT);
    let page = |order: Vec<usize>| {
        order
            .into_iter()
            .skip(flow.driver_page * 12)
            .take(12)
            .collect::<Vec<_>>()
    };
    if race.qualifying {
        ui.text(
            body,
            "Fastest completed lap decides the race grid",
            18.,
            skin::ACCENT,
        );
        let order = race.qualifying_order();
        for (slot, i) in order
            .into_iter()
            .enumerate()
            .skip(flow.driver_page * 12)
            .take(12)
        {
            let row = driver_row(ui, body, (slot + 1).to_string(), sim, i, cards, skills.ai);
            value(
                ui,
                row,
                race.racers[i]
                    .best_lap()
                    .map_or_else(|| "No time".into(), reverserally_core::race::format_ticks),
                lap_color(i),
                race.racers[i].dnf.then(|| "DNF".into()),
            );
        }
    } else if let Some(season) = season.filter(|_| season_page) {
        let classification = race.classification(&flow.points, flow.pole);
        ui.text(
            body,
            if race.rally {
                "Rally standings"
            } else if season.has_next_race() {
                "Championship points"
            } else {
                "Final championship standings"
            },
            20.,
            skin::ACCENT,
        );
        ui.note(
            body,
            format!(
                "After {} {} / {}",
                if race.rally { "stage" } else { "race" },
                season.race_number(),
                season.total_races()
            ),
        );
        let champions = season.champions();
        if !champions.is_empty() {
            let names = champions
                .iter()
                .map(|&i| {
                    sim.log
                        .launch
                        .metadata
                        .roster
                        .get(i)
                        .map_or("Driver", |driver| driver.label.as_str())
                })
                .collect::<Vec<_>>()
                .join(" & ");
            ui.text(
                body,
                format!(
                    "{}: {names}",
                    if champions.len() == 1 {
                        "Season champion"
                    } else {
                        "Season champions"
                    }
                ),
                20.,
                skin::ACCENT,
            );
        }
        let summary = (!race.rally)
            .then(|| pause_standings::summary(sim, flow, season))
            .flatten();
        let next_form = season.next_form();
        let mut order: Vec<_> = (0..sim.current.count).collect();
        order.sort_by_key(|&i| season.standing_key(i));
        for i in page(order) {
            // Drivers level on the standings share their place.
            let position = 1
                + (0..sim.current.count)
                    .filter(|&j| season.standing_key(j) < season.standing_key(i))
                    .count();
            let row = driver_row(ui, body, position.to_string(), sim, i, cards, skills.ai);
            if race.rally {
                let racer = &race.racers[i];
                let (dnfs, total) = season.stage_total(i);
                let dnf = |dnf: bool| if dnf { " DNF" } else { "" };
                value(
                    ui,
                    row,
                    format!(
                        "{}{}",
                        reverserally_core::race::format_ticks(total),
                        dnf(dnfs > 0)
                    ),
                    skin::ACCENT,
                    Some(format!(
                        "Stage {}{}",
                        reverserally_core::race::format_ticks(
                            racer.stage_ticks() + racer.penalty_ticks()
                        ),
                        dnf(racer.dnf)
                    )),
                );
            } else {
                // Places, poles and fastest laps as `1-0-1` over their names.
                if let Some(summary) = &summary {
                    let join = |parts: Vec<String>| parts.join("-");
                    value(
                        ui,
                        row,
                        join(summary.values(i).iter().map(u32::to_string).collect()),
                        skin::TEXT,
                        Some(join(
                            summary.headings().into_iter().map(String::from).collect(),
                        )),
                    );
                }
                value(
                    ui,
                    row,
                    format!("{} pts", season.total_points(i)),
                    skin::ACCENT,
                    Some(format!("+{} this race", classification[i].points)),
                );
            }
            // The form this driver takes into the next round.
            if let Some(&form) = next_form.as_ref().and_then(|form| form.get(i))
                && let Some(symbol) = standings::form_symbol(form)
            {
                ui.text(row, symbol, 22., standings::form_color(form));
            }
        }
    } else {
        let classification = race.classification(&flow.points, flow.pole);
        ui.text(
            body,
            if race.complete() {
                "Official standings"
            } else {
                "Race stopped"
            },
            20.,
            skin::ACCENT,
        );
        let mut order = race.finish_order.clone();
        order.extend((0..race.racers.len()).filter(|i| !race.finish_order.contains(i)));
        for i in page(order) {
            let outcome = &classification[i];
            // Unclassified drivers have no place.
            let position = race
                .finish_order
                .iter()
                .position(|&j| j == i)
                .map_or_else(|| "-".into(), |p| (p + 1).to_string());
            let row = driver_row(ui, body, position, sim, i, cards, skills.ai);
            value(
                ui,
                row,
                standings::performance(sim, i),
                skin::TEXT,
                finish_text::penalty(race, i),
            );
            if race.rally {
                continue;
            }
            let best_lap = outcome.best_lap_number.zip(outcome.best_lap_ticks);
            value(
                ui,
                row,
                best_lap.map_or_else(
                    || "No lap".into(),
                    |(_, t)| reverserally_core::race::format_ticks(t),
                ),
                lap_color(i),
                best_lap.map(|(lap, _)| match outcome.fastest_lap_points {
                    0 => format!("Best lap {lap}"),
                    bonus => format!("Best lap {lap} (+{bonus})"),
                }),
            );
            value(
                ui,
                row,
                format!("{} pts", outcome.points),
                skin::ACCENT,
                None,
            );
        }
    }
    if let Some(summary) = skills.estimate {
        let card = ui.card(body);
        ui.title(card, "AI pace");
        ui.text(
            card,
            format!(
                "{}  {}{}",
                summary.value_text(),
                summary.spread_text(),
                summary
                    .change_text()
                    .map_or_else(String::new, |change| format!("  {change}"))
            ),
            20.,
            skin::TEXT,
        );
        ui.note(
            card,
            summary
                .part_texts()
                .into_iter()
                .map(|(part, change)| format!("{part} {change}"))
                .collect::<Vec<_>>()
                .join(" · "),
        );
    }
    if !flow.replay_status.is_empty() {
        ui.note(body, &flow.replay_status);
    }
    if let Some(error) = &sim.result_database_error {
        ui.note(body, error);
    }
    if sim.profile_statistics_error.is_some() {
        ui.note(
            body,
            "Driver statistics could not be saved. Stored results will be retried.",
        );
    }
    if let Some(error) = sim.log.manifest["track_record_error"].as_str() {
        ui.note(body, error);
    }
    driver_pages(ui, footer, sim.current.count, flow.driver_page);
    if season_page {
        ui.button(
            footer,
            "Race results",
            Some(Action::RaceResults),
            Tone::Secondary,
        );
    }
    if pause_standings::available(sim, flow) {
        ui.button(
            footer,
            "Standings",
            Some(Action::OpenStandings),
            Tone::Secondary,
        );
    }
    ui.button(footer, "Restart", Some(Action::Restart), Tone::Secondary);
    ui.button(footer, "Replay", Some(Action::OpenReplay), Tone::Secondary);
    // A human who retired can still rewind while others race.
    if sim.rewind_range().is_some() && !sim.rewind_closed_by_finish() {
        ui.button(footer, "Rewind", Some(Action::OpenRewind), Tone::Secondary);
    }
    let spacer = ui.column(footer, 0.);
    ui.grow(spacer);
    ui.button(footer, "Continue", Some(Action::Continue), Tone::Primary);
}

#[cfg(target_os = "android")]
pub(super) fn save_keyboard(flow: &mut Flow, text_open: &mut bool) {
    let Some(dialog) = &mut flow.save_dialog else {
        *text_open = false;
        return;
    };
    if !*text_open && dialog.pending.is_none() {
        match crate::android::documents::begin_text("Replay name", &dialog.name, 120, false) {
            Ok(()) => *text_open = true,
            Err(error) => dialog.status = format!("Open replay name: {error:#}"),
        }
    } else if *text_open {
        match crate::android::documents::poll_text() {
            Ok(Some(Some(name))) => {
                dialog.name = name;
                flow.action = Some(Action::ConfirmSave);
            }
            Ok(Some(None)) => flow.action = Some(Action::CancelSave),
            Ok(None) => (),
            Err(error) => dialog.status = format!("Read replay name: {error:#}"),
        }
    }
}
