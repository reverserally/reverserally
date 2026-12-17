//! The standings screen's layout, in the results' look: dark glass, Fira
//! Mono, yellow badges, titles and buttons. Built once per change of view.
use super::model::{
    self, AWARD_NAMES, AWARDS, Cell, Detail, Field, Kind, Lap, Row, SeasonRow, SeasonTable, Status,
    Tile,
};
use super::*;
use finish_text::short;

const WIDTH: f32 = 1040.;
const PAD: f32 = 22.;
const INNER: f32 = WIDTH - 2. * PAD;
const GAP: f32 = 8.;
const ROW: f32 = 40.;
/// Laps or rounds per page of a driver's details.
pub(super) const DETAIL_ROWS: usize = 8;
/// The round table's name and total columns.
const ROUND_NAME: f32 = 170.;
const ROUND_TOTAL: f32 = 64.;
/// Width the round table leaves for its rounds: the row's stripe, badge,
/// name and total and the gaps between them.
const ROUND_SPACE: f32 = INNER - (4. + 32. + ROUND_NAME + ROUND_TOTAL + 4. * GAP);
/// Rounds per page of the round table, at least 50 px each.
pub(super) const ROUNDS_PER_PAGE: usize = (ROUND_SPACE / 50.) as usize;
const CHART: f32 = 92.;
const DIM: Color = Color::srgba(245. / 255., 245. / 255., 238. / 255., 0.62);
const FAINT: Color = Color::srgba(245. / 255., 245. / 255., 238. / 255., 0.32);
/// Each award's colour in the season breakdown: finishes, fastest lap (the
/// timing purple), led a lap, most laps led, pole; then unexplained points.
pub(super) const AWARD_COLORS: [[u8; 3]; AWARDS] = [
    [214, 218, 220],
    crate::hud::PURPLE,
    [82, 217, 138],
    [255, 201, 74],
    [95, 178, 255],
];
pub(super) const OTHER: [u8; 3] = [136, 145, 151];
pub(super) const PIT: [u8; 3] = crate::hud::modern::WET;

fn rgb(rgb: [u8; 3]) -> Color {
    ui_theme::rgb(rgb)
}

/// A node under `parent`.
fn node(commands: &mut Commands, parent: Entity, node: Node) -> Entity {
    commands.spawn((node, ChildOf(parent))).id()
}

/// A single line of text that never wraps.
fn span(
    commands: &mut Commands,
    parent: Entity,
    value: impl Into<String>,
    size: f32,
    color: Color,
) -> Entity {
    commands
        .spawn((
            Text::new(value),
            TextFont {
                font_size: FontSize::Px(size),
                ..default()
            },
            TextColor(color),
            TextLayout::no_wrap(),
            Node {
                flex_shrink: 0.,
                ..default()
            },
            ChildOf(parent),
        ))
        .id()
}

fn line(commands: &mut Commands, parent: Entity, height: f32) -> Entity {
    node(
        commands,
        parent,
        Node {
            width: percent(100),
            min_height: px(height),
            flex_shrink: 0.,
            align_items: AlignItems::Center,
            column_gap: px(GAP),
            ..default()
        },
    )
}

/// A fixed-width column cell; `end` aligns its lines right.
fn cell(commands: &mut Commands, parent: Entity, width: f32, end: bool) -> Entity {
    node(
        commands,
        parent,
        Node {
            width: px(width),
            flex_shrink: 0.,
            flex_direction: FlexDirection::Column,
            justify_content: JustifyContent::Center,
            align_items: if end {
                AlignItems::FlexEnd
            } else {
                AlignItems::FlexStart
            },
            overflow: Overflow::clip(),
            ..default()
        },
    )
}

fn grow(commands: &mut Commands, parent: Entity) {
    node(
        commands,
        parent,
        Node {
            flex_grow: 1.,
            ..default()
        },
    );
}

fn rule(commands: &mut Commands, parent: Entity) {
    commands.spawn((
        Node {
            width: percent(100),
            height: px(1),
            flex_shrink: 0.,
            margin: UiRect::vertical(px(2)),
            ..default()
        },
        BackgroundColor(Color::srgba(1., 1., 1., 0.12)),
        ChildOf(parent),
    ));
}

fn badge(commands: &mut Commands, parent: Entity, value: Option<usize>, size: f32) {
    let badge = commands
        .spawn((
            Node {
                width: px(size + 2.),
                height: px(size - 4.),
                flex_shrink: 0.,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                ..default()
            },
            BackgroundColor(if value.is_some() {
                YELLOW
            } else {
                Color::srgba(1., 1., 1., 0.12)
            }),
            ChildOf(parent),
        ))
        .id();
    span(
        commands,
        badge,
        value.map_or_else(|| "-".into(), |p| p.to_string()),
        size * 0.6,
        if value.is_some() { Color::BLACK } else { LIGHT },
    );
}

/// A local driver's car colour at the row's edge; other rows keep the gap.
fn stripe(commands: &mut Commands, parent: Entity, accent: Option<[u8; 3]>, height: f32) {
    commands.spawn((
        Node {
            width: px(4),
            height: px(height),
            flex_shrink: 0.,
            ..default()
        },
        BackgroundColor(accent.map_or(Color::NONE, rgb)),
        ChildOf(parent),
    ));
}

fn car(commands: &mut Commands, parent: Entity, cards: Option<&Cards>, driver: usize, size: f32) {
    let node = Node {
        width: px(size),
        height: px(size),
        flex_shrink: 0.,
        ..default()
    };
    match cards
        .and_then(|cards| cards.drivers.get(driver))
        .and_then(Option::as_ref)
    {
        Some(image) => commands.spawn((ImageNode::new(image.clone()), node, ChildOf(parent))),
        None => commands.spawn((node, ChildOf(parent))),
    };
}

pub(super) fn driver_name(sim: &Simulation, driver: usize) -> &str {
    sim.log
        .launch
        .metadata
        .roster
        .get(driver)
        .map_or("Driver", |d| d.label.as_str())
}

/// Name over car, `width` wide.
fn names(
    commands: &mut Commands,
    parent: Entity,
    screen: &Screen<'_>,
    driver: usize,
    width: f32,
    size: f32,
) {
    let column = cell(commands, parent, width, false);
    let chars = ((width / (size * 0.6)) as usize).saturating_sub(1).max(4);
    span(
        commands,
        column,
        short(driver_name(screen.sim, driver), chars),
        size,
        LIGHT,
    );
    let small = (size * 0.65).round();
    let chars = ((width / (small * 0.6)) as usize).saturating_sub(1).max(4);
    let car = screen
        .sim
        .log
        .launch
        .metadata
        .roster
        .get(driver)
        .map_or("Car", |d| d.car_name.as_str());
    let skill = standings::ai_skill(screen.sim, driver).filter(|_| screen.ai_skills);
    span(
        commands,
        column,
        standings::car_line(car, skill, chars),
        small,
        DIM,
    );
}

/// A percentage over a bar filled in its meter colour, as car cards show
/// consumables.
fn meter(commands: &mut Commands, parent: Entity, width: f32, height: f32, reading: model::Meter) {
    let (value, color) = reading;
    let slot = commands
        .spawn((
            Node {
                width: px(width),
                height: px(height),
                flex_shrink: 0.,
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                overflow: Overflow::clip(),
                ..default()
            },
            BackgroundColor(Color::srgb(40. / 255., 46. / 255., 51. / 255.)),
            ChildOf(parent),
        ))
        .id();
    commands.spawn((
        Node {
            position_type: PositionType::Absolute,
            left: px(0),
            top: px(0),
            bottom: px(0),
            width: percent(value.min(100) as f32),
            ..default()
        },
        BackgroundColor(ui_theme::SOLID.mix(&rgb(color), 0.6)),
        ChildOf(slot),
    ));
    span(
        commands,
        slot,
        format!("{value}%"),
        (height * 0.66).round(),
        LIGHT,
    );
}

fn tab(
    commands: &mut Commands,
    parent: Entity,
    label: &str,
    action: Action,
    active: bool,
    size: f32,
) {
    toggle(commands, parent, label, action, active, size, YELLOW);
}

/// A tab-like button filled with `on` while active.
fn toggle(
    commands: &mut Commands,
    parent: Entity,
    label: &str,
    action: Action,
    active: bool,
    size: f32,
    on: Color,
) {
    let tab = commands
        .spawn((
            Button,
            action,
            super::Tab { active, on },
            Node {
                padding: UiRect::axes(px(size * 0.85), px(size * 0.35)),
                flex_shrink: 0.,
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            BackgroundColor(if active { on } else { super::TAB }),
            ChildOf(parent),
        ))
        .id();
    span(
        commands,
        tab,
        label,
        size,
        if active { Color::BLACK } else { LIGHT },
    );
}

/// The season before the current race, or with it added. White rather
/// than yellow: a choice of numbers, not another place to go.
fn count_switch(commands: &mut Commands, parent: Entity, table: &SeasonTable) {
    let switch = commands
        .spawn((
            Node {
                margin: UiRect::left(px(16)),
                flex_shrink: 0.,
                ..default()
            },
            ChildOf(parent),
        ))
        .id();
    let after = if table.live {
        "As it stands"
    } else {
        "After race"
    };
    for (label, count) in [("Before race", false), (after, true)] {
        toggle(
            commands,
            switch,
            label,
            Action::StandingsCountRace(count),
            table.counted == count,
            14.,
            LIGHT,
        );
    }
}

fn button(commands: &mut Commands, parent: Entity, label: &str, action: Action, focus: bool) {
    let button = commands
        .spawn((
            Button,
            standings::YellowButton,
            action,
            Node {
                padding: UiRect::axes(px(14), px(7)),
                flex_shrink: 0.,
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            BackgroundColor(YELLOW),
            ChildOf(parent),
        ))
        .id();
    if focus {
        commands
            .entity(button)
            .insert(crate::controller_ui::DefaultFocus);
    }
    span(commands, button, label, 17., Color::BLACK);
}

fn heading(commands: &mut Commands, parent: Entity, width: f32, label: &str, end: bool) {
    let column = cell(commands, parent, width, end);
    span(commands, column, label, 12., DIM);
}

pub(super) fn paint(commands: &mut Commands, root: Entity, screen: &Screen<'_>) {
    let Some(state) = screen.flow.standings.as_ref() else {
        return;
    };
    let panel = commands
        .spawn((
            Node {
                width: px(WIDTH),
                padding: UiRect::all(px(PAD)),
                flex_direction: FlexDirection::Column,
                row_gap: px(5),
                ..default()
            },
            BackgroundColor(ui_theme::GLASS),
            ChildOf(root),
        ))
        .id();
    let field = model::field(screen.sim, screen.positions);
    let table = (state.view.season() && season_views(screen.season))
        .then(|| {
            screen
                .season
                .map(|season| season_table(screen.sim, screen.flow, season, field.as_ref()))
        })
        .flatten();
    header(
        commands,
        panel,
        screen,
        state,
        field.as_ref(),
        table.as_ref(),
    );
    match (&table, &field) {
        (Some(table), _) if state.detail => season_detail(commands, panel, screen, state, table),
        (Some(table), _) => match state.view {
            View::Points => points(commands, panel, screen, state, table),
            View::Rounds => rounds(commands, panel, screen, state, table),
            _ => championship(commands, panel, screen, state, table),
        },
        (None, Some(field)) if state.detail => {
            match model::detail(screen.sim, field, state.selected) {
                Some(detail) => race_detail(commands, panel, screen, state, field, &detail),
                None => race_table(commands, panel, screen, state, field),
            }
        }
        (None, Some(field)) => race_table(commands, panel, screen, state, field),
        (None, None) => {
            span(commands, panel, "No standings in this session", 18., LIGHT);
        }
    }
    footer(commands, panel, screen, state, table.as_ref());
}

/// The season table for the paused session.
pub(super) fn season_table(
    sim: &Simulation,
    flow: &Flow,
    season: &reverserally_core::menu_shared::Season,
    field: Option<&Field>,
) -> SeasonTable {
    counted_table(sim, flow, season, field, flow.standings_count_race)
}

/// The season table, adding the current round's points or leaving them out.
pub(super) fn counted_table(
    sim: &Simulation,
    flow: &Flow,
    season: &reverserally_core::menu_shared::Season,
    field: Option<&Field>,
    count_current: bool,
) -> SeasonTable {
    let round = season.race_number().saturating_sub(1);
    let current = model::current(sim, season, field, &flow.points, flow.pole);
    let config = season.saved_config();
    model::season(model::SeasonInput {
        config,
        round,
        rounds: season.total_races(),
        before: season.points_before(),
        current,
        count_current,
        rally: season.rally(),
        points: config.map_or(flow.points, |config| config.points),
        current_track: &sim.log.launch.track.name,
    })
}

fn header(
    commands: &mut Commands,
    panel: Entity,
    screen: &Screen<'_>,
    state: &State,
    field: Option<&Field>,
    table: Option<&SeasonTable>,
) {
    let top = line(commands, panel, 40.);
    span(
        commands,
        top,
        short(&screen.sim.log.launch.track.name, 30),
        28.,
        LIGHT,
    );
    grow(commands, top);
    let season = season_views(screen.season);
    tab(
        commands,
        top,
        match field.map(|f| f.kind) {
            Some(Kind::Qualifying) => "Qualifying",
            Some(Kind::Rally) => "Stage",
            _ => "Race",
        },
        Action::StandingsView(View::Race),
        state.view == View::Race,
        17.,
    );
    if season {
        tab(
            commands,
            top,
            "Season",
            Action::StandingsView(View::Championship),
            state.view.season(),
            17.,
        );
    }
    let sub = line(commands, panel, 30.);
    let subtitle = match table {
        Some(table) => season_subtitle(screen, table),
        None => field.map_or_else(String::new, |field| field.progress.clone()),
    };
    span(commands, sub, subtitle, 15., DIM);
    if let Some(table) = table.filter(|table| table.addable) {
        count_switch(commands, sub, table);
    }
    grow(commands, sub);
    if table.is_some() {
        let points = table.is_some_and(|t| !t.rally);
        for (view, label) in [
            (View::Championship, "Standings"),
            (View::Points, "Points"),
            (View::Rounds, "Rounds"),
        ] {
            if view == View::Points && !points {
                continue;
            }
            tab(
                commands,
                sub,
                label,
                Action::StandingsView(view),
                state.view == view,
                14.,
            );
        }
    }
    rule(commands, panel);
}

pub(super) fn season_subtitle(screen: &Screen<'_>, table: &SeasonTable) -> String {
    let name = screen
        .season
        .and_then(|season| season.saved_config())
        .and_then(|config| config.name.clone())
        .map_or_else(String::new, |name| format!("{}  /  ", short(&name, 28)));
    let round = table.round + 1;
    let rounds = table.tracks.len();
    // The switch beside it says whether this round counts.
    let when = if table.addable {
        format!("Round {round} of {rounds}")
    } else {
        format!("Before round {round} of {rounds}")
    };
    format!("{name}{when}")
}

/// The rows on the selected driver's page of a table in `order`.
pub(super) fn page(
    order: impl ExactSizeIterator<Item = usize>,
    selected: usize,
) -> std::ops::Range<usize> {
    let count = order.len();
    let mut order = order;
    let start = order.position(|driver| driver == selected).unwrap_or(0) / DRIVERS_PER_PAGE
        * DRIVERS_PER_PAGE;
    start..(start + DRIVERS_PER_PAGE).min(count)
}

/// A table's rows, flush so their stripes read as one table.
fn body(commands: &mut Commands, panel: Entity) -> Entity {
    node(
        commands,
        panel,
        Node {
            width: percent(100),
            flex_shrink: 0.,
            flex_direction: FlexDirection::Column,
            ..default()
        },
    )
}

fn row_button(commands: &mut Commands, panel: Entity, driver: usize, zebra: bool) -> Entity {
    commands
        .spawn((
            Button,
            Action::StandingsDriver(driver),
            super::DriverRow { driver, zebra },
            Node {
                width: percent(100),
                height: px(ROW),
                flex_shrink: 0.,
                align_items: AlignItems::Center,
                column_gap: px(GAP),
                ..default()
            },
            BackgroundColor(if zebra { ui_theme::ZEBRA } else { Color::NONE }),
            ChildOf(panel),
        ))
        .id()
}

const METER_WIDTH: f32 = 66.;
pub(super) const METER_NAMES: [&str; 3] = ["Tyres", "Damage", "Fuel"];

fn race_table(
    commands: &mut Commands,
    panel: Entity,
    screen: &Screen<'_>,
    state: &State,
    field: &Field,
) {
    let heading_row = line(commands, panel, 18.);
    node(
        commands,
        heading_row,
        Node {
            width: px(4. + 32. + 34. + 2. * GAP),
            flex_shrink: 0.,
            ..default()
        },
    );
    heading(commands, heading_row, 206., "Driver / car", false);
    heading(commands, heading_row, 44., "Laps", true);
    heading(
        commands,
        heading_row,
        104.,
        match field.kind {
            Kind::Rally => "Stage",
            _ => "Gap",
        },
        true,
    );
    heading(commands, heading_row, 96., "Last lap", true);
    heading(commands, heading_row, 116., "Best lap", true);
    heading(commands, heading_row, 42., "Pits", true);
    for (index, name) in METER_NAMES.iter().enumerate() {
        if field.meters[index] {
            heading(commands, heading_row, METER_WIDTH, name, false);
        }
    }
    let body = body(commands, panel);
    let shown = page(field.rows.iter().map(|row| row.driver), state.selected);
    for (n, row) in field.rows[shown].iter().enumerate() {
        race_row(commands, body, screen, field, row, n % 2 == 1);
    }
}

fn gap_color(row: &Row) -> Color {
    match row.status {
        Status::Finished => YELLOW,
        Status::Dnf | Status::Retired => DIM,
        _ => LIGHT,
    }
}

fn race_row(
    commands: &mut Commands,
    panel: Entity,
    screen: &Screen<'_>,
    field: &Field,
    row: &Row,
    zebra: bool,
) {
    let line = row_button(commands, panel, row.driver, zebra);
    stripe(commands, line, row.accent, ROW);
    badge(commands, line, row.position, 30.);
    car(commands, line, screen.cards, row.driver, 34.);
    names(commands, line, screen, row.driver, 206., 17.);
    let laps = cell(commands, line, 44., true);
    span(commands, laps, row.laps.to_string(), 17., LIGHT);
    let gap = cell(commands, line, 104., true);
    span(commands, gap, &row.gap, 17., gap_color(row));
    if let Some(penalty) = &row.penalty {
        span(
            commands,
            gap,
            format!("{penalty} s penalty"),
            11.,
            rgb(crate::hud::PENALTY),
        );
    }
    let last = cell(commands, line, 96., true);
    match row.last {
        Some((ticks, color)) => span(
            commands,
            last,
            reverserally_core::race::format_ticks(ticks),
            17.,
            rgb(color),
        ),
        None => span(commands, last, "-", 17., DIM),
    };
    let best = cell(commands, line, 116., true);
    match row.best {
        Some((ticks, lap, color)) => {
            span(
                commands,
                best,
                reverserally_core::race::format_ticks(ticks),
                17.,
                rgb(color),
            );
            span(commands, best, format!("Lap {lap}"), 11., DIM);
        }
        None => {
            span(commands, best, "-", 17., DIM);
        }
    }
    let pits = cell(commands, line, 42., true);
    if row.status == Status::Pit {
        span(commands, pits, "PIT", 15., rgb(PIT));
    } else {
        span(
            commands,
            pits,
            row.pits
                .map_or_else(|| "-".into(), |stops| stops.to_string()),
            17.,
            if row.pits.unwrap_or(0) > 0 {
                LIGHT
            } else {
                DIM
            },
        );
    }
    for (index, reading) in row.meters.iter().enumerate() {
        if field.meters[index] {
            meter(commands, line, METER_WIDTH, 18., *reading);
        }
    }
}

fn tile(commands: &mut Commands, parent: Entity, tile: &Tile) {
    let column = commands
        .spawn((
            Node {
                flex_grow: 1.,
                flex_basis: px(0),
                flex_direction: FlexDirection::Column,
                padding: UiRect::axes(px(10), px(6)),
                row_gap: px(1),
                overflow: Overflow::clip(),
                ..default()
            },
            BackgroundColor(Color::srgba(1., 1., 1., 0.05)),
            ChildOf(parent),
        ))
        .id();
    span(commands, column, tile.label, 11., DIM);
    span(commands, column, &tile.value, 20., rgb(tile.color));
    span(commands, column, short(&tile.note, 18), 11., DIM);
}

fn legend(commands: &mut Commands, parent: Entity, entries: &[([u8; 3], &str)]) {
    for (color, label) in entries {
        let entry = node(
            commands,
            parent,
            Node {
                align_items: AlignItems::Center,
                column_gap: px(5),
                flex_shrink: 0.,
                ..default()
            },
        );
        commands.spawn((
            Node {
                width: px(9),
                height: px(9),
                flex_shrink: 0.,
                ..default()
            },
            BackgroundColor(rgb(*color)),
            ChildOf(entry),
        ));
        span(commands, entry, *label, 11., DIM);
    }
}

/// The driver header shared by race and season details.
fn driver_header(
    commands: &mut Commands,
    panel: Entity,
    screen: &Screen<'_>,
    driver: usize,
    position: Option<usize>,
    accent: Option<[u8; 3]>,
    status: &str,
) -> Entity {
    let top = line(commands, panel, 64.);
    stripe(commands, top, accent, 60.);
    badge(commands, top, position, 40.);
    car(commands, top, screen.cards, driver, 60.);
    let column = cell(commands, top, 470., false);
    span(
        commands,
        column,
        short(driver_name(screen.sim, driver), 28),
        24.,
        LIGHT,
    );
    let car = screen
        .sim
        .log
        .launch
        .metadata
        .roster
        .get(driver)
        .map_or("Car", |d| d.car_name.as_str());
    let skill = standings::ai_skill(screen.sim, driver).filter(|_| screen.ai_skills);
    span(
        commands,
        column,
        standings::car_line(car, skill, 40),
        13.,
        DIM,
    );
    span(commands, column, short(status, 56), 15., YELLOW);
    grow(commands, top);
    top
}

fn race_detail(
    commands: &mut Commands,
    panel: Entity,
    screen: &Screen<'_>,
    state: &State,
    field: &Field,
    detail: &Detail,
) {
    let row = &detail.row;
    let top = driver_header(
        commands,
        panel,
        screen,
        row.driver,
        row.position,
        row.accent,
        &detail.status,
    );
    // The car as it stands now.
    let now = node(
        commands,
        top,
        Node {
            column_gap: px(GAP),
            flex_shrink: 0.,
            ..default()
        },
    );
    for (index, reading) in row.meters.iter().enumerate() {
        if !field.meters[index] {
            continue;
        }
        let column = node(
            commands,
            now,
            Node {
                flex_direction: FlexDirection::Column,
                row_gap: px(3),
                ..default()
            },
        );
        span(commands, column, meter_name(index, *reading), 11., DIM);
        meter(commands, column, 92., 22., *reading);
    }
    let tiles = line(commands, panel, 60.);
    commands.entity(tiles).insert(Node {
        width: percent(100),
        column_gap: px(6),
        flex_shrink: 0.,
        ..default()
    });
    for value in &detail.tiles {
        tile(commands, tiles, value);
    }
    let laps = &detail.laps;
    // The newest laps first; earlier pages go back from there.
    let back = state.back.min(laps_back(laps.len()));
    let end = laps.len() - back * DETAIL_ROWS;
    let start = end.saturating_sub(DETAIL_ROWS);
    let titles = line(commands, panel, 24.);
    span(commands, titles, "Lap times", 16., YELLOW);
    grow(commands, titles);
    legend(
        commands,
        titles,
        &[
            (crate::hud::PURPLE, "Session best"),
            (crate::hud::GREEN, "Personal best"),
            (PIT, "Pit stop"),
            (crate::hud::PENALTY, "Penalty"),
        ],
    );
    lap_chart(commands, panel, laps, start..end);
    if laps.is_empty() {
        span(commands, panel, "No completed lap yet", 15., DIM);
        return;
    }
    let heading_row = line(commands, panel, 18.);
    heading(commands, heading_row, 48., "Lap", true);
    heading(commands, heading_row, 100., "Time", true);
    heading(commands, heading_row, 84., "To best", true);
    for (index, name) in METER_NAMES.iter().enumerate() {
        if field.meters[index] {
            heading(commands, heading_row, 104., name, false);
        }
    }
    heading(commands, heading_row, 200., "Notes", false);
    for (n, lap) in laps[start..end].iter().rev().enumerate() {
        lap_row(commands, panel, field, detail.observed, lap, n % 2 == 1);
    }
}

/// The lap against the driver's best: `Best`, `+0.84` or `-` for a lap
/// that does not count.
pub(super) fn to_best(lap: &Lap) -> String {
    lap.delta.map_or_else(
        || "-".into(),
        |ticks| {
            if ticks == 0 {
                "Best".into()
            } else {
                format!("+{}.{:02}", ticks / 100, ticks % 100)
            }
        },
    )
}

/// A consumable at the end of the lap, where lap collection ran.
pub(super) fn lap_meter(lap: &Lap, index: usize) -> Option<model::Meter> {
    let note = lap.note?;
    let raw = [note.end.tyre_condition, note.end.damage, note.end.fuel][index];
    let color = if index == 0 && note.wet_tyres {
        crate::hud::modern::WET
    } else {
        crate::hud::modern::METERS[index]
    };
    Some(((u32::from(raw) * 100 + 32767) / 65535, color))
}

/// A lap's pit, penalty and timing notes in their colours.
pub(super) fn lap_notes(lap: &Lap, observed: bool) -> Vec<(String, [u8; 3])> {
    let mut parts = Vec::new();
    if let Some(note) = lap.note.filter(|note| note.pit_stops > 0) {
        parts.push((
            format!(
                "Pit stop {}.{} s",
                note.service_ticks / 100,
                note.service_ticks % 100 / 10
            ),
            PIT,
        ));
    } else if lap.note.is_some_and(|note| note.in_lap) {
        parts.push(("In lap".into(), PIT));
    }
    if lap.note.is_some_and(|note| note.out_lap) {
        parts.push(("Out lap".into(), PIT));
    }
    if lap.penalised {
        parts.push(("Missed checkpoint".into(), crate::hud::PENALTY));
    } else if !lap.counted {
        parts.push((
            "Opening lap, not timed".into(),
            reverserally_core::ui_theme::MUTED,
        ));
    }
    if parts.is_empty() && !observed {
        parts.push(("Not recorded".into(), reverserally_core::ui_theme::MUTED));
    }
    parts
}

/// A consumable's name; wet tyres say so.
pub(super) fn meter_name(index: usize, reading: model::Meter) -> &'static str {
    if index == 0 && reading.1 == crate::hud::modern::WET {
        "Wet tyres"
    } else {
        METER_NAMES[index]
    }
}

fn lap_row(
    commands: &mut Commands,
    panel: Entity,
    field: &Field,
    observed: bool,
    lap: &Lap,
    zebra: bool,
) {
    let row = line(commands, panel, 25.);
    commands.entity(row).insert(BackgroundColor(if zebra {
        ui_theme::ZEBRA
    } else {
        Color::NONE
    }));
    let number = cell(commands, row, 48., true);
    span(commands, number, lap.number.to_string(), 15., DIM);
    let time = cell(commands, row, 100., true);
    span(
        commands,
        time,
        reverserally_core::race::format_ticks(lap.ticks),
        15.,
        rgb(lap.color),
    );
    let delta = cell(commands, row, 84., true);
    span(commands, delta, to_best(lap), 14., DIM);
    for (index, enabled) in field.meters.iter().enumerate() {
        if !enabled {
            continue;
        }
        let slot = cell(commands, row, 104., false);
        match lap_meter(lap, index) {
            Some(reading) => meter(commands, slot, 92., 15., reading),
            None => {
                span(commands, slot, "-", 14., FAINT);
            }
        }
    }
    let notes = cell(commands, row, 260., false);
    let parts = lap_notes(lap, observed);
    let text = commands
        .spawn((
            Text::default(),
            TextFont {
                font_size: FontSize::Px(13.),
                ..default()
            },
            TextLayout::no_wrap(),
            ChildOf(notes),
        ))
        .id();
    for (index, (part, color)) in parts.into_iter().enumerate() {
        let value = if index == 0 {
            part
        } else {
            format!("  {part}")
        };
        commands.spawn((
            TextSpan::new(value),
            TextFont {
                font_size: FontSize::Px(13.),
                ..default()
            },
            TextColor(rgb(color)),
            ChildOf(text),
        ));
    }
}

/// The lap chart's fastest and slowest times: the racing laps', since the
/// standing start, pit stops and out laps would squash them.
pub(super) fn lap_scale(laps: &[Lap]) -> (u64, u64) {
    let clean: Vec<_> = laps
        .iter()
        .filter(|lap| lap.counted && lap.number > 1 && !lap.pitted())
        .filter(|lap| !lap.note.is_some_and(|note| note.out_lap))
        .map(|lap| lap.ticks)
        .collect();
    let scale = if clean.is_empty() {
        laps.iter().map(|lap| lap.ticks).collect::<Vec<_>>()
    } else {
        clean
    };
    let low = scale.iter().copied().min().unwrap_or(0);
    let high = scale.iter().copied().max().unwrap_or(0).max(low + 100);
    (low, high)
}

/// Every lap as a bar, taller for slower, scaled to the driver's racing laps
/// so the start and pit laps run off the top. The table's laps are brighter.
fn lap_chart(commands: &mut Commands, panel: Entity, laps: &[Lap], shown: std::ops::Range<usize>) {
    let chart = line(commands, panel, CHART + 16.);
    commands.entity(chart).insert(Node {
        width: percent(100),
        height: px(CHART + 16.),
        flex_shrink: 0.,
        column_gap: px(GAP),
        ..default()
    });
    let (low, high) = lap_scale(laps);
    let axis = cell(commands, chart, 64., true);
    commands.entity(axis).insert(Node {
        width: px(64),
        height: px(CHART),
        flex_shrink: 0.,
        flex_direction: FlexDirection::Column,
        justify_content: JustifyContent::SpaceBetween,
        align_items: AlignItems::FlexEnd,
        ..default()
    });
    if !laps.is_empty() {
        span(
            commands,
            axis,
            reverserally_core::race::format_ticks(high),
            11.,
            DIM,
        );
        span(
            commands,
            axis,
            reverserally_core::race::format_ticks(low),
            11.,
            DIM,
        );
    }
    let area = node(
        commands,
        chart,
        Node {
            flex_grow: 1.,
            height: px(CHART + 16.),
            flex_direction: FlexDirection::Column,
            ..default()
        },
    );
    let bars = commands
        .spawn((
            Node {
                width: percent(100),
                height: px(CHART),
                align_items: AlignItems::FlexEnd,
                column_gap: px(2),
                overflow: Overflow::clip(),
                ..default()
            },
            BackgroundColor(Color::srgba(0., 0., 0., 0.18)),
            ChildOf(area),
        ))
        .id();
    let width = INNER - 64. - GAP;
    // At most one bar per three pixels: the newest laps when there are more.
    let fit = (width / 3.) as usize;
    let first = laps.len().saturating_sub(fit);
    let count = (laps.len() - first).max(1);
    let bar = ((width - 2. * count as f32) / count as f32).clamp(1., 28.);
    for (index, lap) in laps.iter().enumerate().skip(first) {
        let share = (lap.ticks.saturating_sub(low)) as f32 / (high - low) as f32;
        let height = 6. + (CHART - 8.) * share.clamp(0., 1.);
        let color = if lap.pitted() { PIT } else { lap.color };
        let alpha = if shown.contains(&index) { 1. } else { 0.45 };
        commands.spawn((
            Node {
                width: px(bar),
                height: px(height),
                flex_shrink: 0.,
                ..default()
            },
            BackgroundColor(rgb(color).with_alpha(alpha)),
            ChildOf(bars),
        ));
    }
    let numbers = node(
        commands,
        area,
        Node {
            width: percent(100),
            height: px(16),
            column_gap: px(2),
            overflow: Overflow::clip(),
            ..default()
        },
    );
    // Lap numbers under every fifth bar, or as often as they fit.
    let every = [1, 2, 5, 10, 20, 50, 100]
        .into_iter()
        .find(|&n| (bar + 2.) * n as f32 >= 26.)
        .unwrap_or(200);
    for (index, lap) in laps.iter().enumerate().skip(first) {
        let label = node(
            commands,
            numbers,
            Node {
                width: px(bar),
                flex_shrink: 0.,
                overflow: Overflow::visible(),
                ..default()
            },
        );
        if lap.number % every == 0 || (every > 1 && index == first) {
            span(commands, label, lap.number.to_string(), 10., DIM);
        }
    }
}

/// Championship order with this round counted, against the order before it.
fn championship(
    commands: &mut Commands,
    panel: Entity,
    screen: &Screen<'_>,
    state: &State,
    table: &SeasonTable,
) {
    let accents = crate::hud::modern::session_accents(screen.sim);
    let heading_row = line(commands, panel, 18.);
    let spacer = |commands: &mut Commands, width: f32| {
        node(
            commands,
            heading_row,
            Node {
                width: px(width),
                flex_shrink: 0.,
                ..default()
            },
        );
    };
    spacer(commands, 4. + 32. + GAP);
    if table.counted && !table.rally {
        heading(commands, heading_row, 46., "Move", false);
    } else {
        spacer(commands, 46.);
    }
    spacer(commands, 34.);
    heading(commands, heading_row, 236., "Driver / car", false);
    if table.rally {
        heading(commands, heading_row, 90., "Stages", true);
        heading(commands, heading_row, 70., "DNF", true);
        heading(commands, heading_row, 150., "Total time", true);
        heading(commands, heading_row, 130., "Gap", true);
    } else if table.counted {
        heading(commands, heading_row, 90., "Before", true);
        heading(
            commands,
            heading_row,
            250.,
            if table.live {
                "This race, as it stands"
            } else {
                "This race"
            },
            true,
        );
        heading(commands, heading_row, 90., "Total", true);
        heading(commands, heading_row, 90., "Gap", true);
    } else {
        heading(commands, heading_row, 90., "Points", true);
        heading(commands, heading_row, 90., "Gap", true);
        heading(commands, heading_row, 70., "Wins", true);
        heading(commands, heading_row, 90., "Podiums", true);
        if table.round > 0 {
            heading(commands, heading_row, 130., "Last round", true);
        }
    }
    let body = body(commands, panel);
    let shown = page(table.rows.iter().map(|row| row.driver), state.selected);
    for (n, row) in table.rows[shown].iter().enumerate() {
        let line = row_button(commands, body, row.driver, n % 2 == 1);
        stripe(
            commands,
            line,
            accents.get(row.driver).copied().flatten(),
            ROW,
        );
        badge(commands, line, Some(row.position), 30.);
        let movement = cell(commands, line, 46., false);
        let change = row.previous as i64 - row.position as i64;
        if table.counted && change != 0 {
            span(
                commands,
                movement,
                format!("{change:+}"),
                14.,
                rgb(if change > 0 {
                    crate::hud::GREEN
                } else {
                    crate::hud::RED
                }),
            );
        }
        car(commands, line, screen.cards, row.driver, 34.);
        names(commands, line, screen, row.driver, 236., 17.);
        if table.rally {
            let counted = row.cells.iter().flatten().count();
            let stages = cell(commands, line, 90., true);
            span(
                commands,
                stages,
                format!("{}/{counted}", counted - row.dnfs),
                17.,
                LIGHT,
            );
            let dnfs = cell(commands, line, 70., true);
            span(commands, dnfs, row.dnfs.to_string(), 17., DIM);
            let total = cell(commands, line, 150., true);
            span(
                commands,
                total,
                reverserally_core::race::format_ticks(row.ticks),
                18.,
                YELLOW,
            );
            let gap = cell(commands, line, 130., true);
            span(commands, gap, season_gap(table, row), 15., DIM);
            continue;
        }
        let gap_text = season_gap(table, row);
        if table.counted {
            let before = cell(commands, line, 90., true);
            span(commands, before, row.before.to_string(), 17., DIM);
            let race = cell(commands, line, 250., true);
            let current = row.cells.get(table.round).copied().flatten();
            span(
                commands,
                race,
                format!("+{}", current.map_or(0, |cell| cell.points)),
                18.,
                YELLOW,
            );
            if let Some(cell) = current {
                span(commands, race, round_summary(&cell), 11., DIM);
            }
            let total = cell(commands, line, 90., true);
            span(commands, total, row.total.to_string(), 20., YELLOW);
            let gap = cell(commands, line, 90., true);
            span(commands, gap, gap_text, 15., DIM);
        } else {
            let total = cell(commands, line, 90., true);
            span(commands, total, row.total.to_string(), 20., YELLOW);
            let gap = cell(commands, line, 90., true);
            span(commands, gap, gap_text, 15., DIM);
            let wins = cell(commands, line, 70., true);
            span(commands, wins, row.counts[0].to_string(), 17., LIGHT);
            let podiums = cell(commands, line, 90., true);
            span(commands, podiums, row.podiums.to_string(), 17., LIGHT);
            if table.round > 0 {
                let last = cell(commands, line, 130., true);
                match row.cells.get(table.round - 1).copied().flatten() {
                    Some(round) => {
                        span(commands, last, format!("+{}", round.points), 17., LIGHT);
                        let place = round
                            .position
                            .map_or_else(|| "DNF".into(), |p| format!("P{p}"));
                        span(commands, last, place, 11., DIM);
                    }
                    None => {
                        span(commands, last, "-", 15., FAINT);
                    }
                }
            }
        }
    }
}

/// `P3 / fastest lap / led` for one round.
pub(super) fn round_summary(cell: &Cell) -> String {
    let mut parts = vec![
        cell.position
            .map_or_else(|| "DNF".into(), |p| format!("P{p}")),
    ];
    if let Some(score) = cell.score {
        if score.fastest_lap_points > 0 {
            parts.push("fastest lap".into());
        }
        if score.lead_lap_points > 0 {
            parts.push("led".into());
        }
        if score.most_laps_led_points > 0 {
            parts.push("most led".into());
        }
        if score.pole_points > 0 {
            parts.push("pole".into());
        }
    }
    parts.join(" / ")
}

/// The awards shown: those the rule pays, then unexplained points if any.
pub(super) fn award_columns(table: &SeasonTable) -> Vec<usize> {
    (0..AWARDS).filter(|&i| table.awards[i]).collect()
}

pub(super) fn count_note(award: usize, count: u32) -> String {
    match (award, count) {
        (_, 0) => String::new(),
        (0, 1) => "1 win".into(),
        (0, n) => format!("{n} wins"),
        (_, n) => format!("{n}x"),
    }
}

/// Where each driver's points came from, with a bar of the same split.
fn points(
    commands: &mut Commands,
    panel: Entity,
    screen: &Screen<'_>,
    state: &State,
    table: &SeasonTable,
) {
    let accents = crate::hud::modern::session_accents(screen.sim);
    let columns = award_columns(table);
    let column = 84.;
    let heading_row = line(commands, panel, 18.);
    node(
        commands,
        heading_row,
        Node {
            width: px(4. + 32. + 34. + 2. * GAP),
            flex_shrink: 0.,
            ..default()
        },
    );
    heading(commands, heading_row, 190., "Driver / car", false);
    for &award in &columns {
        let head = cell(commands, heading_row, column, true);
        span(
            commands,
            head,
            AWARD_NAMES[award],
            12.,
            rgb(AWARD_COLORS[award]),
        );
    }
    if table.other {
        let head = cell(commands, heading_row, 64., true);
        span(commands, head, "Other", 12., rgb(OTHER));
    }
    heading(commands, heading_row, 64., "Total", true);
    let most = table
        .rows
        .iter()
        .map(|row| row.total)
        .max()
        .unwrap_or(0)
        .max(1);
    let body = body(commands, panel);
    let shown = page(table.rows.iter().map(|row| row.driver), state.selected);
    for (n, row) in table.rows[shown].iter().enumerate() {
        let line = row_button(commands, body, row.driver, n % 2 == 1);
        stripe(
            commands,
            line,
            accents.get(row.driver).copied().flatten(),
            ROW,
        );
        badge(commands, line, Some(row.position), 30.);
        car(commands, line, screen.cards, row.driver, 34.);
        names(commands, line, screen, row.driver, 190., 17.);
        for &award in &columns {
            let value = cell(commands, line, column, true);
            let points = row.awards[award];
            span(
                commands,
                value,
                if points > 0 {
                    points.to_string()
                } else {
                    "-".into()
                },
                17.,
                if points > 0 { LIGHT } else { FAINT },
            );
            let note = count_note(award, row.counts[award]);
            if !note.is_empty() {
                span(commands, value, note, 11., DIM);
            }
        }
        if table.other {
            let value = cell(commands, line, 64., true);
            span(
                commands,
                value,
                if row.other != 0 {
                    row.other.to_string()
                } else {
                    "-".into()
                },
                17.,
                if row.other != 0 { LIGHT } else { FAINT },
            );
        }
        let total = cell(commands, line, 64., true);
        span(commands, total, row.total.to_string(), 20., YELLOW);
        // The split as a bar, as long as the points against the leader's.
        let bar = node(
            commands,
            line,
            Node {
                flex_grow: 1.,
                height: px(12),
                ..default()
            },
        );
        let length = row.total as f32 / most as f32 * 100.;
        let mut parts: Vec<(f32, [u8; 3])> = (0..AWARDS)
            .map(|award| (row.awards[award] as f32, AWARD_COLORS[award]))
            .collect();
        parts.push((row.other.max(0) as f32, OTHER));
        let sum: f32 = parts.iter().map(|(points, _)| points).sum();
        for (points, color) in parts {
            if points <= 0. || sum <= 0. {
                continue;
            }
            commands.spawn((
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

/// Pages back from the newest laps to the first.
pub(super) fn laps_back(laps: usize) -> usize {
    laps.div_ceil(DETAIL_ROWS).max(1) - 1
}

/// Pages back from the window ending at the current round to the first.
fn rounds_back(rounds: usize, current: usize, per_page: usize) -> usize {
    if rounds <= per_page {
        return 0;
    }
    let latest = (current + 1).max(per_page).min(rounds);
    (latest - per_page).div_ceil(per_page)
}

/// How many pages back the open view can go, so shifting stops at its
/// first lap or round.
pub(super) fn max_back(
    sim: &Simulation,
    flow: &Flow,
    season: Option<&reverserally_core::menu_shared::Season>,
    positions: reverserally_engine::settings::HudPositions,
) -> usize {
    let Some(state) = flow.standings.as_ref() else {
        return 0;
    };
    let field = model::field(sim, positions);
    if state.view.season() {
        let Some(season) = season.filter(|_| season_views(season)) else {
            return 0;
        };
        let table = season_table(sim, flow, season, field.as_ref());
        let per_page = match (state.detail, state.view) {
            (true, _) => DETAIL_ROWS,
            (false, View::Rounds) => ROUNDS_PER_PAGE,
            (false, _) => return 0,
        };
        return rounds_back(table.tracks.len(), table.round, per_page);
    }
    if !state.detail {
        return 0;
    }
    field
        .and_then(|field| model::detail(sim, &field, state.selected))
        .map_or(0, |detail| laps_back(detail.laps.len()))
}

/// The rounds the round table shows: a page that ends at the current round
/// unless `back` pages earlier, or the first page when all fit.
pub(super) fn round_window(
    rounds: usize,
    current: usize,
    back: usize,
    per_page: usize,
) -> (usize, usize) {
    if rounds <= per_page {
        return (0, rounds);
    }
    let latest = (current + 1).max(per_page).min(rounds);
    let end = latest
        .saturating_sub(back * per_page)
        .max(per_page.min(rounds));
    (end - per_page.min(end), end)
}

/// Every round's points per driver: how each total was built.
fn rounds(
    commands: &mut Commands,
    panel: Entity,
    screen: &Screen<'_>,
    state: &State,
    table: &SeasonTable,
) {
    let accents = crate::hud::modern::session_accents(screen.sim);
    let name_width = ROUND_NAME;
    let total_width = ROUND_TOTAL;
    let (start, end) = round_window(table.tracks.len(), table.round, state.back, ROUNDS_PER_PAGE);
    let width = (ROUND_SPACE / (end - start).max(1) as f32 - 2.).min(64.);
    let heading_row = line(commands, panel, 30.);
    node(
        commands,
        heading_row,
        Node {
            width: px(4. + 32. + GAP),
            flex_shrink: 0.,
            ..default()
        },
    );
    heading(commands, heading_row, name_width, "Driver", false);
    let rounds = node(
        commands,
        heading_row,
        Node {
            column_gap: px(2),
            flex_shrink: 0.,
            ..default()
        },
    );
    for round in start..end {
        let head = cell(commands, rounds, width, false);
        commands.entity(head).insert(Node {
            width: px(width),
            flex_shrink: 0.,
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            overflow: Overflow::clip(),
            ..default()
        });
        let current = round == table.round;
        span(
            commands,
            head,
            format!("R{}", round + 1),
            12.,
            if current { YELLOW } else { DIM },
        );
        let name = short(&table.tracks[round], ((width / 5.4) as usize).max(4));
        span(
            commands,
            head,
            name,
            9.,
            if current { YELLOW } else { FAINT },
        );
    }
    heading(commands, heading_row, total_width, "Total", true);
    let body = body(commands, panel);
    let shown = page(table.rows.iter().map(|row| row.driver), state.selected);
    for (n, row) in table.rows[shown].iter().enumerate() {
        let line = row_button(commands, body, row.driver, n % 2 == 1);
        stripe(
            commands,
            line,
            accents.get(row.driver).copied().flatten(),
            ROW,
        );
        badge(commands, line, Some(row.position), 30.);
        let name = cell(commands, line, name_width, false);
        span(
            commands,
            name,
            short(driver_name(screen.sim, row.driver), 16),
            16.,
            LIGHT,
        );
        let cells = node(
            commands,
            line,
            Node {
                column_gap: px(2),
                height: percent(100),
                flex_shrink: 0.,
                ..default()
            },
        );
        for round in start..end {
            round_cell(commands, cells, table, row, round, width);
        }
        let total = cell(commands, line, total_width, true);
        span(
            commands,
            total,
            if table.rally {
                reverserally_core::race::format_ticks(row.ticks)
            } else {
                row.total.to_string()
            },
            if table.rally { 14. } else { 18. },
            YELLOW,
        );
    }
}

fn round_cell(
    commands: &mut Commands,
    parent: Entity,
    table: &SeasonTable,
    row: &SeasonRow,
    round: usize,
    width: f32,
) {
    let current = round == table.round;
    let slot = commands
        .spawn((
            Node {
                width: px(width),
                height: percent(100),
                flex_shrink: 0.,
                flex_direction: FlexDirection::Column,
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            BackgroundColor(if current {
                YELLOW.with_alpha(0.035)
            } else {
                Color::NONE
            }),
            ChildOf(parent),
        ))
        .id();
    let Some(cell) = row.cells.get(round).copied().flatten() else {
        span(
            commands,
            slot,
            if round < table.round { "-" } else { "" },
            14.,
            FAINT,
        );
        return;
    };
    let color = if cell.provisional { YELLOW } else { LIGHT };
    if table.rally {
        span(
            commands,
            slot,
            cell.position
                .map_or_else(|| "DNF".into(), |p| format!("P{p}")),
            14.,
            color,
        );
        return;
    }
    span(
        commands,
        slot,
        cell.points.to_string(),
        16.,
        if cell.points == 0 && !cell.provisional {
            DIM
        } else {
            color
        },
    );
    span(
        commands,
        slot,
        cell.position
            .map_or_else(|| "DNF".into(), |p| format!("P{p}")),
        10.,
        DIM,
    );
}

/// One driver's season: points after every round and how each round scored.
fn season_detail(
    commands: &mut Commands,
    panel: Entity,
    screen: &Screen<'_>,
    state: &State,
    table: &SeasonTable,
) {
    let Some(row) = table.rows.iter().find(|row| row.driver == state.selected) else {
        return;
    };
    let accents = crate::hud::modern::session_accents(screen.sim);
    driver_header(
        commands,
        panel,
        screen,
        row.driver,
        Some(row.position),
        accents.get(row.driver).copied().flatten(),
        &season_status(table, row),
    );
    let tiles = line(commands, panel, 60.);
    commands.entity(tiles).insert(Node {
        width: percent(100),
        column_gap: px(6),
        flex_shrink: 0.,
        ..default()
    });
    for value in season_tiles(table, row) {
        tile(commands, tiles, &value);
    }
    let (start, end) = round_window(table.tracks.len(), table.round, state.back, DETAIL_ROWS);
    let titles = line(commands, panel, 24.);
    span(
        commands,
        titles,
        if table.rally {
            "Stage by stage"
        } else {
            "Points after each round"
        },
        16.,
        YELLOW,
    );
    grow(commands, titles);
    if !table.rally {
        legend(
            commands,
            titles,
            &[
                (ui_theme::MUTED, "Before the round"),
                (ui_theme::YELLOW, "Scored in the round"),
            ],
        );
        accumulation_chart(commands, panel, table, row, start..end);
    }
    round_table(commands, panel, table, row, start..end);
}

/// Where the driver stands: their place and the gap to the leader.
pub(super) fn season_status(table: &SeasonTable, row: &SeasonRow) -> String {
    if table.rally {
        return format!("P{} in the rally standings", row.position);
    }
    let leader = table
        .rows
        .first()
        .filter(|first| first.driver != row.driver);
    let suffix = if !table.counted && table.addable {
        " before this race"
    } else if table.live {
        " as it stands"
    } else {
        ""
    };
    match leader.map(|first| first.total - row.total) {
        None => format!("Championship leader{suffix}"),
        Some(1) => format!("P{}, 1 point behind the leader{suffix}", row.position),
        Some(gap) => format!("P{}, {gap} points behind the leader{suffix}", row.position),
    }
}

/// The headline values of a driver's season.
pub(super) fn season_tiles(table: &SeasonTable, row: &SeasonRow) -> Vec<Tile> {
    let best = row
        .cells
        .iter()
        .flatten()
        .filter_map(|c| c.position)
        .min()
        .map_or_else(|| "-".into(), |p| format!("P{p}"));
    if table.rally {
        return vec![
            tile_value(
                "Total time",
                reverserally_core::race::format_ticks(row.ticks),
                "",
            ),
            tile_value(
                "Stages",
                row.cells.iter().flatten().count().to_string(),
                format!("{} not finished", row.dnfs),
            ),
            tile_value("Best stage", best, ""),
        ];
    }
    let mut tiles = vec![
        tile_value(
            "Points",
            row.total.to_string(),
            if table.counted {
                format!("+{} this round", row.total - row.before)
            } else if table.addable {
                "before this round".into()
            } else {
                String::new()
            },
        ),
        tile_value(
            "Wins",
            row.counts[0].to_string(),
            format!("Best finish {best}"),
        ),
        tile_value("Podiums", row.podiums.to_string(), ""),
    ];
    for (award, name) in AWARD_NAMES.iter().enumerate().skip(1) {
        if table.awards[award] {
            tiles.push(tile_value(
                name,
                row.awards[award].to_string(),
                count_note(award, row.counts[award]),
            ));
        }
    }
    tiles
}

/// A row's gap to the championship leader: points, or stage time and
/// unfinished stages in a rally.
pub(super) fn season_gap(table: &SeasonTable, row: &SeasonRow) -> String {
    match table.rows.first() {
        Some(first) if first.driver == row.driver => "Leader".into(),
        Some(first) if table.rally && row.dnfs > first.dnfs => {
            format!("+{} DNF", row.dnfs - first.dnfs)
        }
        Some(first) if table.rally => format!(
            "+{}",
            reverserally_core::race::format_ticks(row.ticks.saturating_sub(first.ticks))
        ),
        Some(first) => format!("-{}", first.total - row.total),
        None => String::new(),
    }
}

fn tile_value(label: &'static str, value: impl Into<String>, note: impl Into<String>) -> Tile {
    Tile {
        label,
        value: value.into(),
        note: note.into(),
        color: ui_theme::TEXT,
    }
}

/// The points chart's top: the leader's total, so drivers compare at a
/// glance.
pub(super) fn points_scale(table: &SeasonTable) -> u32 {
    table
        .rows
        .iter()
        .map(|row| row.cells.iter().flatten().map(|c| c.points).sum::<u32>())
        .max()
        .unwrap_or(0)
        .max(1)
}

/// Points after each round as bars: the total before it, then what the
/// round added. Unrun rounds stay empty; a provisional round is paler.
fn accumulation_chart(
    commands: &mut Commands,
    panel: Entity,
    table: &SeasonTable,
    row: &SeasonRow,
    shown: std::ops::Range<usize>,
) {
    let rounds = table.tracks.len();
    let mut totals = Vec::with_capacity(rounds);
    let mut sum = 0;
    for cell in &row.cells {
        sum += cell.map_or(0, |cell| cell.points);
        totals.push(sum);
    }
    let most = points_scale(table);
    let chart = line(commands, panel, CHART);
    commands.entity(chart).insert(Node {
        width: percent(100),
        height: px(CHART),
        flex_shrink: 0.,
        column_gap: px(GAP),
        ..default()
    });
    let axis = cell(commands, chart, 64., true);
    commands.entity(axis).insert(Node {
        width: px(64),
        height: px(CHART - 14.),
        flex_shrink: 0.,
        flex_direction: FlexDirection::Column,
        justify_content: JustifyContent::SpaceBetween,
        align_items: AlignItems::FlexEnd,
        ..default()
    });
    span(commands, axis, format!("{most} pts"), 11., DIM);
    span(commands, axis, "0", 11., DIM);
    let area = node(
        commands,
        chart,
        Node {
            flex_grow: 1.,
            height: px(CHART),
            column_gap: px(3),
            align_items: AlignItems::FlexEnd,
            ..default()
        },
    );
    let width = INNER - 64. - GAP;
    let fit = (width / 6.) as usize;
    let first = rounds
        .saturating_sub(fit)
        .min(table.round.saturating_sub(fit / 2));
    let count = rounds.saturating_sub(first).min(fit).max(1);
    let bar = ((width - 3. * count as f32) / count as f32).clamp(3., 40.);
    let rounds = totals.iter().zip(&row.cells).enumerate();
    for (round, (&total, cell)) in rounds.skip(first).take(count) {
        let column = node(
            commands,
            area,
            Node {
                width: px(bar),
                height: percent(100),
                flex_shrink: 0.,
                flex_direction: FlexDirection::Column,
                justify_content: JustifyContent::FlexEnd,
                align_items: AlignItems::Center,
                ..default()
            },
        );
        let bars = node(
            commands,
            column,
            Node {
                width: percent(100),
                height: px(CHART - 14.),
                flex_direction: FlexDirection::Column,
                justify_content: JustifyContent::FlexEnd,
                ..default()
            },
        );
        let alpha = if shown.contains(&round) { 1. } else { 0.5 };
        if let Some(cell) = cell {
            let before = total - cell.points;
            let height = |points: u32| (CHART - 14.) * points as f32 / most as f32;
            commands.spawn((
                Node {
                    width: percent(100),
                    height: px(height(cell.points)),
                    flex_shrink: 0.,
                    ..default()
                },
                BackgroundColor(
                    YELLOW.with_alpha(if cell.provisional { 0.55 } else { 1. } * alpha),
                ),
                ChildOf(bars),
            ));
            commands.spawn((
                Node {
                    width: percent(100),
                    height: px(height(before)),
                    flex_shrink: 0.,
                    ..default()
                },
                BackgroundColor(rgb(ui_theme::MUTED).with_alpha(0.55 * alpha)),
                ChildOf(bars),
            ));
        }
        span(
            commands,
            column,
            (round + 1).to_string(),
            10.,
            if round == table.round { YELLOW } else { DIM },
        );
    }
}

/// How each round scored for one driver, with the running total and place.
fn round_table(
    commands: &mut Commands,
    panel: Entity,
    table: &SeasonTable,
    row: &SeasonRow,
    shown: std::ops::Range<usize>,
) {
    let columns = award_columns(table);
    let heading_row = line(commands, panel, 18.);
    heading(commands, heading_row, 50., "Round", true);
    heading(commands, heading_row, 170., "Track", false);
    heading(commands, heading_row, 64., "Finish", true);
    if table.rally {
        heading(commands, heading_row, 130., "Stage time", true);
        heading(commands, heading_row, 130., "Total", true);
    } else {
        for &award in &columns {
            let head = cell(commands, heading_row, 88., true);
            span(
                commands,
                head,
                AWARD_NAMES[award],
                12.,
                rgb(AWARD_COLORS[award]),
            );
        }
        heading(commands, heading_row, 64., "Points", true);
        heading(commands, heading_row, 64., "Total", true);
        heading(commands, heading_row, 64., "Place", true);
    }
    let mut total = 0;
    let mut ticks = 0;
    let places = round_places(table);
    for round in 0..shown.end {
        let cell_value = row.cells.get(round).copied().flatten();
        total += cell_value.map_or(0, |c| c.points);
        ticks += cell_value.map_or(0, |c| c.ticks);
        if round < shown.start {
            continue;
        }
        let line = line(commands, panel, 25.);
        if (round - shown.start) % 2 == 1 {
            commands
                .entity(line)
                .insert(BackgroundColor(ui_theme::ZEBRA));
        }
        let current = round == table.round;
        let number = cell(commands, line, 50., true);
        span(
            commands,
            number,
            (round + 1).to_string(),
            15.,
            if current { YELLOW } else { DIM },
        );
        let track = cell(commands, line, 170., false);
        span(
            commands,
            track,
            short(&table.tracks[round], 18),
            15.,
            if current { YELLOW } else { LIGHT },
        );
        let Some(value) = cell_value else {
            let finish = cell(commands, line, 64., true);
            let (text, size) = if round < table.round {
                ("-", 14.)
            } else if current && table.addable {
                // The switch leaves this round out.
                ("Left out", 13.)
            } else {
                ("Not run", 14.)
            };
            span(commands, finish, text, size, FAINT);
            continue;
        };
        let finish = cell(commands, line, 64., true);
        span(
            commands,
            finish,
            value
                .position
                .map_or_else(|| "DNF".into(), |p| format!("P{p}")),
            15.,
            LIGHT,
        );
        if table.rally {
            let stage = cell(commands, line, 130., true);
            span(
                commands,
                stage,
                reverserally_core::race::format_ticks(value.ticks),
                15.,
                LIGHT,
            );
            let sum = cell(commands, line, 130., true);
            span(
                commands,
                sum,
                reverserally_core::race::format_ticks(ticks),
                15.,
                YELLOW,
            );
            continue;
        }
        let awards = value.score.map(|score| {
            [
                score.position_points,
                score.fastest_lap_points,
                score.lead_lap_points,
                score.most_laps_led_points,
                score.pole_points,
            ]
        });
        for &award in &columns {
            let slot = cell(commands, line, 88., true);
            let points = awards.map(|awards| awards[award]);
            span(
                commands,
                slot,
                points
                    .filter(|&p| p > 0)
                    .map_or_else(|| "-".into(), |p| p.to_string()),
                15.,
                if points.unwrap_or(0) > 0 {
                    LIGHT
                } else {
                    FAINT
                },
            );
        }
        let color = if value.provisional { YELLOW } else { LIGHT };
        let points = cell(commands, line, 64., true);
        span(commands, points, format!("+{}", value.points), 15., color);
        let sum = cell(commands, line, 64., true);
        span(commands, sum, total.to_string(), 15., YELLOW);
        let place = cell(commands, line, 64., true);
        span(
            commands,
            place,
            places
                .get(round)
                .and_then(|places| places.get(row.driver))
                .map_or_else(|| "-".into(), |p| format!("P{p}")),
            15.,
            DIM,
        );
    }
}

/// Each driver's championship place after each round, from points alone.
pub(super) fn round_places(table: &SeasonTable) -> Vec<Vec<usize>> {
    let drivers = table
        .rows
        .iter()
        .map(|row| row.driver)
        .max()
        .map_or(0, |d| d + 1);
    let mut totals = vec![0u32; drivers];
    let mut places = Vec::with_capacity(table.tracks.len());
    for round in 0..table.tracks.len() {
        for row in &table.rows {
            totals[row.driver] += row.cells[round].map_or(0, |cell| cell.points);
        }
        places.push(
            (0..drivers)
                .map(|driver| 1 + totals.iter().filter(|&&t| t > totals[driver]).count())
                .collect(),
        );
    }
    places
}

fn footer(
    commands: &mut Commands,
    panel: Entity,
    screen: &Screen<'_>,
    state: &State,
    table: Option<&SeasonTable>,
) {
    rule(commands, panel);
    let actions = line(commands, panel, 44.);
    if state.detail {
        button(
            commands,
            actions,
            "Previous driver",
            Action::StandingsStep(false),
            false,
        );
        button(
            commands,
            actions,
            "Next driver",
            Action::StandingsStep(true),
            false,
        );
    } else {
        // Only the directions that lead somewhere, as the results page them.
        let order = super::order(
            screen.sim,
            screen.flow,
            screen.season,
            screen.positions,
            state.view,
        );
        let page = order
            .iter()
            .position(|&driver| driver == state.selected)
            .unwrap_or(0)
            / DRIVERS_PER_PAGE;
        if page > 0 {
            button(
                commands,
                actions,
                "Previous",
                Action::StandingsDrivers(false),
                false,
            );
        }
        if (page + 1) * DRIVERS_PER_PAGE < order.len() {
            button(
                commands,
                actions,
                "Next",
                Action::StandingsDrivers(true),
                false,
            );
        }
    }
    let limit = max_back(screen.sim, screen.flow, screen.season, screen.positions);
    let what = if table.is_some() { "rounds" } else { "laps" };
    if state.back < limit {
        button(
            commands,
            actions,
            &format!("Earlier {what}"),
            Action::StandingsShift(false),
            false,
        );
    }
    if state.back > 0 {
        button(
            commands,
            actions,
            &format!("Later {what}"),
            Action::StandingsShift(true),
            false,
        );
    }
    grow(commands, actions);
    if !state.detail {
        span(commands, actions, "Select a driver for details", 13., FAINT);
    }
    button(commands, actions, "Back", Action::CloseStandings, true);
}
