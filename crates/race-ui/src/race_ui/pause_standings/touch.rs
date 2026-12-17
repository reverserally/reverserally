//! The standings on the phone layout: the desktop screen's race, driver and
//! season views as cards. Tapping a driver opens their details; Back, on
//! screen or the Android key, goes back one level as Escape does.
use super::model::{self, Detail, Field, Kind, Lap, Row, SeasonRow, SeasonTable, Status, Tile};
use super::view;
use super::*;
use crate::race_ui::touch::{driver_card, value};
use reverserally_core::touch_ui::{self as skin, Tone, Ui};

fn rgb(rgb: [u8; 3]) -> Color {
    ui_theme::rgb(rgb)
}

pub(super) fn draw(ui: &mut Ui, root: Entity, screen: &Screen<'_>) {
    let Some(state) = screen.flow.standings.as_ref() else {
        return;
    };
    let field = model::field(screen.sim, screen.positions);
    let table = (state.view.season() && season_views(screen.season))
        .then(|| {
            screen
                .season
                .map(|season| view::season_table(screen.sim, screen.flow, season, field.as_ref()))
        })
        .flatten();
    let track = screen.sim.log.launch.track.name.as_str();
    let (body, footer) = ui.screen(root, "Standings", track, Some(Action::CloseStandings));
    reverserally_core::touch_ui::scroll(
        ui.commands,
        body,
        &format!("standings-{:?}-{}", state.view, state.detail),
    );
    header(ui, body, screen, state, field.as_ref(), table.as_ref());
    match (&table, &field) {
        (Some(table), _) if state.detail => season_detail(ui, body, screen, state, table),
        (Some(table), _) => match state.view {
            View::Points => points(ui, body, screen, state, table),
            View::Rounds => rounds(ui, body, screen, state, table),
            _ => championship(ui, body, screen, state, table),
        },
        (None, Some(field)) if state.detail => {
            match model::detail(screen.sim, field, state.selected) {
                Some(detail) => race_detail(ui, body, screen, state, field, &detail),
                None => race_table(ui, body, screen, state, field),
            }
        }
        (None, Some(field)) => race_table(ui, body, screen, state, field),
        (None, None) => ui.note(body, "No standings in this session"),
    }
    buttons(ui, footer, screen, state, table.is_some());
}

/// The views above the table, then what the open one covers and, for a
/// season, whether it adds the race in progress: kept short, so a phone
/// held sideways still shows drivers under them.
fn header(
    ui: &mut Ui,
    body: Entity,
    screen: &Screen<'_>,
    state: &State,
    field: Option<&Field>,
    table: Option<&SeasonTable>,
) {
    let session = match field.map(|field| field.kind) {
        Some(Kind::Qualifying) => "Qualifying",
        Some(Kind::Rally) => "Stage",
        _ => "Race",
    };
    let season = screen.season.filter(|season| season_views(Some(season)));
    if let Some(season) = season {
        let top = ui.row(body, 8.);
        for (view, label) in [
            (View::Race, session),
            (View::Championship, "Season"),
            (View::Points, "Points"),
            (View::Rounds, "Rounds"),
        ] {
            if view == View::Points && season.rally() {
                continue;
            }
            ui.button(
                top,
                label,
                Some(Action::StandingsView(view)),
                if state.view == view {
                    Tone::Selected
                } else {
                    Tone::Secondary
                },
            );
        }
    }
    let mut parts = Vec::new();
    match table {
        Some(table) => parts.push(view::season_subtitle(screen, table)),
        None => {
            if season.is_none() {
                parts.push(session.to_string());
            }
            parts.extend(field.map(|field| field.progress.clone()));
        }
    }
    if !state.detail {
        parts.push("Tap a driver for details".into());
    }
    let line = ui.wrap(body, 10.);
    let subtitle = ui.column(line, 0.);
    ui.grow(subtitle);
    ui.note(
        subtitle,
        parts
            .into_iter()
            .filter(|part| !part.is_empty())
            .collect::<Vec<_>>()
            .join("  ·  "),
    );
    if let Some(table) = table.filter(|table| table.addable) {
        // The season before the current race, or with it added.
        let after = if table.live {
            "As it stands"
        } else {
            "After race"
        };
        for (label, count) in [("Before race", false), (after, true)] {
            ui.button(
                line,
                label,
                Some(Action::StandingsCountRace(count)),
                if table.counted == count {
                    Tone::Selected
                } else {
                    Tone::Secondary
                },
            );
        }
    }
}

/// A driver's card in the team colour, opening their details when tapped
/// from a table. Returns the card and the row its values go in.
fn driver(
    ui: &mut Ui,
    body: Entity,
    screen: &Screen<'_>,
    driver: usize,
    position: Option<usize>,
    accent: Option<[u8; 3]>,
    tappable: bool,
) -> (Entity, Entity) {
    let position = position.map_or_else(|| "-".into(), |position| position.to_string());
    let (card, row) = driver_card(
        ui,
        body,
        position,
        screen.sim,
        driver,
        screen.cards,
        screen.ai_skills,
    );
    if tappable {
        ui.tappable(card, Action::StandingsDriver(driver));
    }
    if let Some(accent) = accent {
        let width = ui.p(6.);
        ui.commands
            .entity(card)
            .insert(BorderColor {
                left: rgb(accent),
                ..BorderColor::all(skin::BORDER)
            })
            .entry::<Node>()
            .and_modify(move |mut node| node.border.left = width);
    }
    (card, row)
}

/// Small coloured readings, such as consumables, on one wrapping line.
fn readings(ui: &mut Ui, parent: Entity, items: Vec<(String, Color)>) {
    if items.is_empty() {
        return;
    }
    let line = ui.wrap(parent, 16.);
    for (text, color) in items {
        ui.text(line, text, 16., color);
    }
}

fn gap_color(row: &Row) -> Color {
    match row.status {
        Status::Finished => skin::ACCENT,
        Status::Dnf | Status::Retired => skin::MUTED,
        _ => skin::TEXT,
    }
}

/// The car as it stands: pit stops and consumables.
fn car_readings(field: &Field, row: &Row) -> Vec<(String, Color)> {
    let mut items = Vec::new();
    if row.status == Status::Pit {
        items.push(("PIT".into(), rgb(view::PIT)));
    } else if let Some(stops) = row.pits {
        items.push((
            match stops {
                1 => "1 pit stop".into(),
                stops => format!("{stops} pit stops"),
            },
            if stops > 0 { skin::TEXT } else { skin::MUTED },
        ));
    }
    for (index, reading) in row.meters.iter().enumerate() {
        if field.meters[index] {
            items.push((
                format!("{} {}%", view::meter_name(index, *reading), reading.0),
                rgb(reading.1),
            ));
        }
    }
    items
}

fn race_table(ui: &mut Ui, body: Entity, screen: &Screen<'_>, state: &State, field: &Field) {
    let shown = view::page(field.rows.iter().map(|row| row.driver), state.selected);
    for row in &field.rows[shown] {
        let (card, line) = driver(ui, body, screen, row.driver, row.position, row.accent, true);
        let laps = match row.laps {
            1 => "1 lap".to_string(),
            laps => format!("{laps} laps"),
        };
        value(
            ui,
            line,
            row.gap.clone(),
            gap_color(row),
            Some(
                row.penalty
                    .as_ref()
                    .map_or(laps, |penalty| format!("{penalty} s penalty")),
            ),
        );
        match row.last {
            Some((ticks, color)) => value(
                ui,
                line,
                reverserally_core::race::format_ticks(ticks),
                rgb(color),
                Some("Last lap".into()),
            ),
            None => value(ui, line, "-".into(), skin::MUTED, Some("Last lap".into())),
        }
        match row.best {
            Some((ticks, lap, color)) => value(
                ui,
                line,
                reverserally_core::race::format_ticks(ticks),
                rgb(color),
                Some(format!("Best, lap {lap}")),
            ),
            None => value(ui, line, "-".into(), skin::MUTED, Some("Best lap".into())),
        }
        readings(ui, card, car_readings(field, row));
    }
}

/// A headline value: its label, the value and a note under it.
fn tiles(ui: &mut Ui, body: Entity, tiles: &[Tile]) {
    let line = ui.wrap(body, 8.);
    ui.commands
        .entity(line)
        .entry::<Node>()
        .and_modify(|mut node| node.align_items = AlignItems::Stretch);
    for tile in tiles {
        let card = ui.card(line);
        let (padding, gap, min) = (UiRect::axes(ui.p(14.), ui.p(8.)), ui.p(2.), ui.p(130.));
        ui.commands
            .entity(card)
            .entry::<Node>()
            .and_modify(move |mut node| {
                node.width = Val::Auto;
                node.min_width = min;
                node.flex_grow = 1.;
                node.padding = padding;
                node.row_gap = gap;
            });
        ui.note(card, tile.label);
        ui.text(card, &tile.value, 22., rgb(tile.color));
        if !tile.note.is_empty() {
            ui.note(card, &tile.note);
        }
    }
}

/// What each colour means in a chart or list.
fn legend(ui: &mut Ui, body: Entity, entries: &[([u8; 3], &str)]) {
    let line = ui.wrap(body, 16.);
    let size = ui.p(12.);
    for (color, label) in entries {
        let entry = ui.row(line, 6.);
        ui.commands.spawn((
            Node {
                width: size,
                height: size,
                flex_shrink: 0.,
                ..default()
            },
            BackgroundColor(rgb(*color)),
            ChildOf(entry),
        ));
        ui.note(entry, *label);
    }
}

/// One bar of a chart: shares of its height stacked from the bottom, over
/// a label.
struct Bar {
    parts: Vec<(f32, Color)>,
    label: String,
    color: Color,
}

/// A bar chart as wide as the screen.
fn chart(ui: &mut Ui, body: Entity, columns: Vec<Bar>) {
    let chart = ui.row(body, 2.);
    let (height, bar, gap) = (ui.p(96.), ui.p(28.), ui.p(2.));
    ui.commands.entity(chart).insert((
        BackgroundColor(Color::srgba(0., 0., 0., 0.18)),
        Node {
            width: percent(100),
            height,
            align_items: AlignItems::FlexEnd,
            column_gap: gap,
            flex_shrink: 0.,
            overflow: Overflow::clip(),
            ..default()
        },
    ));
    for Bar {
        parts,
        label,
        color,
    } in columns
    {
        let column = ui.column(chart, 0.);
        ui.commands.entity(column).insert(Node {
            flex_grow: 1.,
            flex_basis: px(0),
            max_width: bar,
            height: percent(100),
            flex_direction: FlexDirection::Column,
            justify_content: JustifyContent::FlexEnd,
            align_items: AlignItems::Center,
            ..default()
        });
        let bars = ui.column(column, 0.);
        ui.commands.entity(bars).insert(Node {
            width: percent(100),
            flex_grow: 1.,
            flex_direction: FlexDirection::ColumnReverse,
            ..default()
        });
        for (share, color) in parts {
            ui.commands.spawn((
                Node {
                    width: percent(100),
                    height: percent(share.clamp(0., 1.) * 100.),
                    flex_shrink: 0.,
                    ..default()
                },
                BackgroundColor(color),
                ChildOf(bars),
            ));
        }
        let text = ui.text(column, label, 11., color);
        ui.commands.entity(text).insert(TextLayout::no_wrap());
    }
}

fn race_detail(
    ui: &mut Ui,
    body: Entity,
    screen: &Screen<'_>,
    state: &State,
    field: &Field,
    detail: &Detail,
) {
    let row = &detail.row;
    let (card, line) = driver(
        ui,
        body,
        screen,
        row.driver,
        row.position,
        row.accent,
        false,
    );
    ui.text(card, &detail.status, 18., skin::ACCENT);
    // The car as it stands now.
    for (index, reading) in row.meters.iter().enumerate() {
        if field.meters[index] {
            value(
                ui,
                line,
                format!("{}%", reading.0),
                rgb(reading.1),
                Some(view::meter_name(index, *reading).into()),
            );
        }
    }
    tiles(ui, body, &detail.tiles);
    ui.text(body, "Lap times", 20., skin::ACCENT);
    let laps = &detail.laps;
    if laps.is_empty() {
        ui.note(body, "No completed lap yet");
        return;
    }
    legend(
        ui,
        body,
        &[
            (crate::hud::PURPLE, "Session best"),
            (crate::hud::GREEN, "Personal best"),
            (view::PIT, "Pit stop"),
            (crate::hud::PENALTY, "Penalty"),
        ],
    );
    // The newest laps first; earlier pages go back from there.
    let back = state.back.min(view::laps_back(laps.len()));
    let end = laps.len() - back * view::DETAIL_ROWS;
    let start = end.saturating_sub(view::DETAIL_ROWS);
    // Every lap as a bar, taller for slower; the listed laps are brighter.
    let (low, high) = view::lap_scale(laps);
    let first = laps.len().saturating_sub(60);
    let every = if laps.len() - first > 20 { 5 } else { 1 };
    chart(
        ui,
        body,
        laps.iter()
            .enumerate()
            .skip(first)
            .map(|(index, lap)| {
                let share = lap.ticks.saturating_sub(low) as f32 / (high - low) as f32;
                let color = if lap.pitted() { view::PIT } else { lap.color };
                let alpha = if (start..end).contains(&index) {
                    1.
                } else {
                    0.45
                };
                let label = if lap.number % every == 0 {
                    lap.number.to_string()
                } else {
                    String::new()
                };
                Bar {
                    parts: vec![(
                        0.08 + 0.92 * share.clamp(0., 1.),
                        rgb(color).with_alpha(alpha),
                    )],
                    label,
                    color: skin::MUTED,
                }
            })
            .collect(),
    );
    let list = ui.card(body);
    for lap in laps[start..end].iter().rev() {
        lap_row(ui, list, field, detail.observed, lap);
    }
}

fn lap_row(ui: &mut Ui, list: Entity, field: &Field, observed: bool, lap: &Lap) {
    let line = ui.row(list, 16.);
    // The time over its lap and gap to the best.
    let head = ui.column(line, 2.);
    let width = ui.p(150.);
    ui.commands
        .entity(head)
        .entry::<Node>()
        .and_modify(move |mut node| {
            node.width = width;
            node.flex_shrink = 0.;
        });
    ui.text(
        head,
        reverserally_core::race::format_ticks(lap.ticks),
        20.,
        rgb(lap.color),
    );
    ui.note(
        head,
        match view::to_best(lap).as_str() {
            "-" => format!("Lap {}", lap.number),
            best => format!("Lap {}  ·  {best}", lap.number),
        },
    );
    let notes = ui.column(line, 2.);
    ui.grow(notes);
    let mut items: Vec<_> = view::lap_notes(lap, observed)
        .into_iter()
        .map(|(text, color)| (text, rgb(color)))
        .collect();
    for (index, enabled) in field.meters.iter().enumerate() {
        if *enabled && let Some(reading) = view::lap_meter(lap, index) {
            items.push((
                format!("{} {}%", view::meter_name(index, reading), reading.0),
                rgb(reading.1),
            ));
        }
    }
    readings(ui, notes, items);
}

fn championship(
    ui: &mut Ui,
    body: Entity,
    screen: &Screen<'_>,
    state: &State,
    table: &SeasonTable,
) {
    let accents = crate::hud::modern::session_accents(screen.sim);
    let shown = view::page(table.rows.iter().map(|row| row.driver), state.selected);
    for row in &table.rows[shown] {
        let accent = accents.get(row.driver).copied().flatten();
        let (_, line) = driver(
            ui,
            body,
            screen,
            row.driver,
            Some(row.position),
            accent,
            true,
        );
        let gap = view::season_gap(table, row);
        if table.rally {
            let counted = row.cells.iter().flatten().count();
            value(
                ui,
                line,
                reverserally_core::race::format_ticks(row.ticks),
                skin::ACCENT,
                Some(format!(
                    "{}/{counted} stages, {} DNF",
                    counted - row.dnfs,
                    row.dnfs
                )),
            );
            value(ui, line, gap, skin::MUTED, Some("Gap".into()));
            continue;
        }
        let change = row.previous as i64 - row.position as i64;
        if table.counted && change != 0 {
            ui.text(
                line,
                format!("{change:+}"),
                18.,
                rgb(if change > 0 {
                    crate::hud::GREEN
                } else {
                    crate::hud::RED
                }),
            );
        }
        if table.counted {
            let current = row.cells.get(table.round).copied().flatten();
            value(
                ui,
                line,
                format!("+{}", current.map_or(0, |cell| cell.points)),
                skin::ACCENT,
                Some(current.map_or_else(
                    || {
                        if table.live {
                            "As it stands".into()
                        } else {
                            "This race".into()
                        }
                    },
                    |cell| view::round_summary(&cell),
                )),
            );
            value(
                ui,
                line,
                row.total.to_string(),
                skin::ACCENT,
                Some(format!("{} before, {gap}", row.before)),
            );
        } else {
            value(ui, line, row.total.to_string(), skin::ACCENT, Some(gap));
            value(
                ui,
                line,
                row.counts[0].to_string(),
                skin::TEXT,
                Some(format!("Wins, {} podiums", row.podiums)),
            );
            if table.round > 0 {
                match row.cells.get(table.round - 1).copied().flatten() {
                    Some(round) => value(
                        ui,
                        line,
                        format!("+{}", round.points),
                        skin::TEXT,
                        Some(format!(
                            "Last round, {}",
                            round
                                .position
                                .map_or_else(|| "DNF".into(), |p| format!("P{p}"))
                        )),
                    ),
                    None => value(ui, line, "-".into(), skin::MUTED, Some("Last round".into())),
                }
            }
        }
    }
}

/// Where each driver's points came from, with a bar of the same split.
fn points(ui: &mut Ui, body: Entity, screen: &Screen<'_>, state: &State, table: &SeasonTable) {
    let accents = crate::hud::modern::session_accents(screen.sim);
    let columns = view::award_columns(table);
    let mut entries: Vec<_> = columns
        .iter()
        .map(|&award| (view::AWARD_COLORS[award], model::AWARD_NAMES[award]))
        .collect();
    if table.other {
        entries.push((view::OTHER, "Other"));
    }
    legend(ui, body, &entries);
    let most = table
        .rows
        .iter()
        .map(|row| row.total)
        .max()
        .unwrap_or(0)
        .max(1);
    let shown = view::page(table.rows.iter().map(|row| row.driver), state.selected);
    for row in &table.rows[shown] {
        let accent = accents.get(row.driver).copied().flatten();
        let (card, line) = driver(
            ui,
            body,
            screen,
            row.driver,
            Some(row.position),
            accent,
            true,
        );
        value(ui, line, row.total.to_string(), skin::ACCENT, None);
        let mut items = Vec::new();
        for &award in &columns {
            let points = row.awards[award];
            if points > 0 {
                let note = view::count_note(award, row.counts[award]);
                items.push((
                    format!(
                        "{} {points}{}",
                        model::AWARD_NAMES[award],
                        if note.is_empty() {
                            String::new()
                        } else {
                            format!(" ({note})")
                        }
                    ),
                    rgb(view::AWARD_COLORS[award]),
                ));
            }
        }
        if table.other && row.other != 0 {
            items.push((format!("Other {}", row.other), rgb(view::OTHER)));
        }
        readings(ui, card, items);
        // The split as a bar, as long as the points against the leader's.
        let bar = ui.row(card, 0.);
        let height = ui.p(10.);
        ui.commands.entity(bar).insert(Node {
            width: percent(100),
            height,
            flex_shrink: 0.,
            ..default()
        });
        let length = row.total as f32 / most as f32 * 100.;
        let mut parts: Vec<(f32, [u8; 3])> = (0..model::AWARDS)
            .map(|award| (row.awards[award] as f32, view::AWARD_COLORS[award]))
            .collect();
        parts.push((row.other.max(0) as f32, view::OTHER));
        let sum: f32 = parts.iter().map(|(points, _)| points).sum();
        for (points, color) in parts {
            if points <= 0. || sum <= 0. {
                continue;
            }
            ui.commands.spawn((
                Node {
                    width: percent(length * points / sum),
                    height: percent(100),
                    flex_shrink: 0.,
                    ..default()
                },
                BackgroundColor(rgb(color)),
                ChildOf(bar),
            ));
        }
    }
}

/// Every round's result per driver: how each total was built.
fn rounds(ui: &mut Ui, body: Entity, screen: &Screen<'_>, state: &State, table: &SeasonTable) {
    let accents = crate::hud::modern::session_accents(screen.sim);
    let (start, end) = view::round_window(
        table.tracks.len(),
        table.round,
        state.back,
        view::ROUNDS_PER_PAGE,
    );
    ui.note(
        body,
        format!(
            "Rounds {}-{}: {}",
            start + 1,
            end,
            table.tracks[start..end].join(", ")
        ),
    );
    let shown = view::page(table.rows.iter().map(|row| row.driver), state.selected);
    for row in &table.rows[shown] {
        let accent = accents.get(row.driver).copied().flatten();
        let (card, line) = driver(
            ui,
            body,
            screen,
            row.driver,
            Some(row.position),
            accent,
            true,
        );
        value(
            ui,
            line,
            if table.rally {
                reverserally_core::race::format_ticks(row.ticks)
            } else {
                row.total.to_string()
            },
            skin::ACCENT,
            None,
        );
        let items = (start..end)
            .filter_map(|round| {
                let current = round == table.round;
                let cell = row.cells.get(round).copied().flatten();
                let place = |cell: &model::Cell| {
                    cell.position
                        .map_or_else(|| "DNF".into(), |p| format!("P{p}"))
                };
                let text = match cell {
                    None if round < table.round => format!("R{} -", round + 1),
                    None => return None,
                    Some(cell) if table.rally => format!("R{} {}", round + 1, place(&cell)),
                    Some(cell) => format!("R{} {} {}", round + 1, cell.points, place(&cell)),
                };
                let color = if cell.is_some_and(|cell| cell.provisional) || current {
                    skin::ACCENT
                } else if cell.is_some_and(|cell| cell.points > 0 || table.rally) {
                    skin::TEXT
                } else {
                    skin::MUTED
                };
                Some((text, color))
            })
            .collect();
        readings(ui, card, items);
    }
}

/// One driver's season: points after every round and how each round scored.
fn season_detail(
    ui: &mut Ui,
    body: Entity,
    screen: &Screen<'_>,
    state: &State,
    table: &SeasonTable,
) {
    let Some(row) = table.rows.iter().find(|row| row.driver == state.selected) else {
        return;
    };
    let accents = crate::hud::modern::session_accents(screen.sim);
    let (card, _) = driver(
        ui,
        body,
        screen,
        row.driver,
        Some(row.position),
        accents.get(row.driver).copied().flatten(),
        false,
    );
    ui.text(card, view::season_status(table, row), 18., skin::ACCENT);
    tiles(ui, body, &view::season_tiles(table, row));
    let (start, end) = view::round_window(
        table.tracks.len(),
        table.round,
        state.back,
        view::DETAIL_ROWS,
    );
    ui.text(
        body,
        if table.rally {
            "Stage by stage"
        } else {
            "Points after each round"
        },
        20.,
        skin::ACCENT,
    );
    if !table.rally {
        legend(
            ui,
            body,
            &[
                (ui_theme::MUTED, "Before the round"),
                (ui_theme::YELLOW, "Scored in the round"),
            ],
        );
        accumulation(ui, body, table, row, start..end);
    }
    round_list(ui, body, table, row, start..end);
}

/// Points after each round as bars: the total before it, then what the
/// round added. A provisional round is paler.
fn accumulation(
    ui: &mut Ui,
    body: Entity,
    table: &SeasonTable,
    row: &SeasonRow,
    shown: std::ops::Range<usize>,
) {
    let most = view::points_scale(table) as f32;
    let rounds = table.tracks.len();
    let first = rounds
        .saturating_sub(40)
        .min(table.round.saturating_sub(20));
    let mut total = 0;
    let mut columns = Vec::new();
    for (round, cell) in row.cells.iter().enumerate() {
        let before = total;
        total += cell.map_or(0, |cell| cell.points);
        if round < first || columns.len() == 40 {
            continue;
        }
        let alpha = if shown.contains(&round) { 1. } else { 0.5 };
        let parts = cell.map_or_else(Vec::new, |cell| {
            vec![
                (
                    before as f32 / most,
                    rgb(ui_theme::MUTED).with_alpha(0.55 * alpha),
                ),
                (
                    cell.points as f32 / most,
                    rgb(ui_theme::YELLOW)
                        .with_alpha(if cell.provisional { 0.55 } else { 1. } * alpha),
                ),
            ]
        });
        columns.push(Bar {
            parts,
            label: (round + 1).to_string(),
            color: if round == table.round {
                skin::ACCENT
            } else {
                skin::MUTED
            },
        });
    }
    chart(ui, body, columns);
}

/// How each round scored for one driver, with the running total and place.
fn round_list(
    ui: &mut Ui,
    body: Entity,
    table: &SeasonTable,
    row: &SeasonRow,
    shown: std::ops::Range<usize>,
) {
    let columns = view::award_columns(table);
    let places = view::round_places(table);
    let list = ui.card(body);
    let mut total = 0;
    let mut ticks = 0;
    for round in 0..shown.end {
        let cell = row.cells.get(round).copied().flatten();
        total += cell.map_or(0, |c| c.points);
        ticks += cell.map_or(0, |c| c.ticks);
        if round < shown.start {
            continue;
        }
        let current = round == table.round;
        let line = ui.row(list, 12.);
        let titles = ui.column(line, 2.);
        ui.grow(titles);
        ui.text(
            titles,
            format!("{}. {}", round + 1, table.tracks[round]),
            18.,
            if current { skin::ACCENT } else { skin::TEXT },
        );
        let Some(cell) = cell else {
            ui.note(
                titles,
                if round < table.round {
                    "-"
                } else if current && table.addable {
                    // The switch leaves this round out.
                    "Left out"
                } else {
                    "Not run"
                },
            );
            continue;
        };
        let finish = cell
            .position
            .map_or_else(|| "DNF".into(), |p| format!("P{p}"));
        if table.rally {
            ui.note(titles, finish);
            value(
                ui,
                line,
                reverserally_core::race::format_ticks(cell.ticks),
                skin::TEXT,
                Some("Stage".into()),
            );
            value(
                ui,
                line,
                reverserally_core::race::format_ticks(ticks),
                skin::ACCENT,
                Some("Total".into()),
            );
            continue;
        }
        let awards = cell.score.map(|score| {
            [
                score.position_points,
                score.fastest_lap_points,
                score.lead_lap_points,
                score.most_laps_led_points,
                score.pole_points,
            ]
        });
        let breakdown = columns
            .iter()
            .filter_map(|&award| {
                let points = awards?[award];
                (points > 0).then(|| format!("{} {points}", model::AWARD_NAMES[award]))
            })
            .collect::<Vec<_>>();
        ui.note(
            titles,
            if breakdown.is_empty() {
                finish
            } else {
                format!("{finish}  ·  {}", breakdown.join(", "))
            },
        );
        value(
            ui,
            line,
            format!("+{}", cell.points),
            if cell.provisional {
                skin::ACCENT
            } else {
                skin::TEXT
            },
            None,
        );
        value(
            ui,
            line,
            total.to_string(),
            skin::ACCENT,
            Some(
                places
                    .get(round)
                    .and_then(|places| places.get(row.driver))
                    .map_or_else(|| "-".into(), |p| format!("P{p}")),
            ),
        );
    }
}

/// Paging through drivers, or a driver's earlier laps or rounds, each pair
/// side by side in the rail.
fn buttons(ui: &mut Ui, footer: Entity, screen: &Screen<'_>, state: &State, season: bool) {
    let pair = |ui: &mut Ui, back: (&str, Option<Action>), next: (&str, Option<Action>)| {
        let back = ui.button(footer, back.0, back.1, Tone::Secondary);
        let next = ui.button(footer, next.0, next.1, Tone::Secondary);
        ui.split(footer, vec![back, next]);
    };
    if state.detail {
        ui.note(footer, "Driver");
        pair(
            ui,
            ("Previous", Some(Action::StandingsStep(false))),
            ("Next", Some(Action::StandingsStep(true))),
        );
    } else {
        let order = super::order(
            screen.sim,
            screen.flow,
            screen.season,
            screen.positions,
            state.view,
        );
        if order.len() > DRIVERS_PER_PAGE {
            let page = order
                .iter()
                .position(|&driver| driver == state.selected)
                .unwrap_or(0)
                / DRIVERS_PER_PAGE;
            pair(
                ui,
                (
                    "Previous",
                    (page > 0).then_some(Action::StandingsDrivers(false)),
                ),
                (
                    "Next",
                    ((page + 1) * DRIVERS_PER_PAGE < order.len())
                        .then_some(Action::StandingsDrivers(true)),
                ),
            );
        }
    }
    let limit = view::max_back(screen.sim, screen.flow, screen.season, screen.positions);
    if limit > 0 {
        ui.note(footer, if season { "Rounds" } else { "Laps" });
        pair(
            ui,
            (
                "Earlier",
                (state.back < limit).then_some(Action::StandingsShift(false)),
            ),
            (
                "Later",
                (state.back > 0).then_some(Action::StandingsShift(true)),
            ),
        );
    }
}
