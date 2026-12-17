//! Read-only standings and briefing layouts. Never changes race classification.
use super::*;
use crate::skill_estimate::Summary;
use reverserally_core::preview::TimeText as _;

/// What the briefing and results show about AI skill: the player's
/// estimate and, by preference, each AI's captured skill.
#[derive(Clone, Copy)]
pub(super) struct Skills<'a> {
    pub estimate: Option<&'a Summary>,
    pub ai: bool,
}

#[derive(Component)]
pub struct YellowButton;

fn button(commands: &mut Commands, parent: Entity, label: &str, action: Action) {
    let button = commands
        .spawn((
            Button,
            YellowButton,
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
    if action == Action::Continue {
        commands
            .entity(button)
            .insert(crate::controller_ui::DefaultFocus);
    }
    text(commands, button, label, 18., Color::BLACK);
}

/// The results footer. The season standings add a way back to the race
/// results; Standings opens the standings screen over either page.
fn actions(
    commands: &mut Commands,
    panel: Entity,
    sim: &Simulation,
    flow: &Flow,
    season_page: bool,
) {
    if !flow.replay_status.is_empty() {
        text(commands, panel, &flow.replay_status, 20., YELLOW);
    }
    let actions = row(commands, panel, 48.);
    if season_page {
        button(commands, actions, "Race results", Action::RaceResults);
    }
    if pause_standings::available(sim, flow) {
        button(commands, actions, "Standings", Action::OpenStandings);
    }
    button(commands, actions, "Restart", Action::Restart);
    button(commands, actions, "Replay", Action::OpenReplay);
    commands.spawn((
        Node {
            flex_grow: 1.,
            ..default()
        },
        ChildOf(actions),
    ));
    button(commands, actions, "Continue", Action::Continue);
}

use finish_text::short;
fn row(commands: &mut Commands, parent: Entity, height: f32) -> Entity {
    commands
        .spawn((
            Node {
                width: percent(100),
                min_height: px(height),
                align_items: AlignItems::Center,
                column_gap: px(14),
                ..default()
            },
            ChildOf(parent),
        ))
        .id()
}
fn cell(commands: &mut Commands, parent: Entity, width: f32) -> Entity {
    commands
        .spawn((
            Node {
                width: px(width),
                flex_shrink: 0.,
                flex_direction: FlexDirection::Column,
                ..default()
            },
            ChildOf(parent),
        ))
        .id()
}
fn badge(commands: &mut Commands, parent: Entity, value: impl Into<String>, compact: bool) {
    let badge = commands
        .spawn((
            Node {
                width: px(34),
                height: px(if compact { 26 } else { 34 }),
                flex_shrink: 0.,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                ..default()
            },
            BackgroundColor(YELLOW),
            ChildOf(parent),
        ))
        .id();
    text(
        commands,
        badge,
        value,
        if compact { 18. } else { 24. },
        Color::BLACK,
    );
}
fn car(commands: &mut Commands, parent: Entity, image: Option<&Handle<Image>>, size: f32) {
    let node = Node {
        width: px(size),
        height: px(size),
        flex_shrink: 0.,
        ..default()
    };
    if let Some(image) = image {
        commands.spawn((ImageNode::new(image.clone()), node, ChildOf(parent)));
    } else {
        commands.spawn((node, ChildOf(parent)));
    }
}
fn driver(sim: &Simulation, i: usize) -> Option<&reverserally_engine::session::Driver> {
    sim.log.launch.metadata.roster.get(i)
}
fn label(sim: &Simulation, i: usize) -> &str {
    driver(sim, i).map_or("Driver", |driver| driver.label.as_str())
}
/// The driver's captured skill and season driver form for this session.
fn captured(sim: &Simulation, i: usize) -> Option<&reverserally_engine::ai_skills::DriverSkill> {
    let id = reverserally_engine::ai_skills::identity(driver(sim, i)?, i).ok()?;
    sim.log
        .launch
        .metadata
        .ai_skill_assignment
        .drivers
        .iter()
        .find(|d| d.id == id)
}

/// The AI's skill for this session as `base + form`, the skill points its
/// season driver form adds after the plus or minus. In-race changes are not
/// included.
pub(super) fn ai_skill(sim: &Simulation, i: usize) -> Option<String> {
    let skill = driver(sim, i)?.skill?;
    let form = captured(sim, i).map_or(0, |d| d.form_skill);
    Some(skill_text(skill, form))
}

/// The season driver form this session races with, as a lap-time share;
/// zero outside seasons, for humans and with form off.
pub(super) fn session_form(sim: &Simulation, i: usize) -> i16 {
    captured(sim, i).map_or(0, |d| d.form)
}

/// The colour of a form mark: green for a gain, red for a loss.
pub(super) fn form_color(form: i16) -> Color {
    if form > 0 {
        ui_theme::rgb(crate::hud::GREEN)
    } else {
        ui_theme::rgb(crate::hud::RED)
    }
}

/// `84 + 2` for a captured skill of 86 that form raised by two; clamping at
/// the scale's ends shows as the base it could not leave.
fn skill_text(skill: u8, form: i16) -> String {
    let base = i16::from(skill) - form;
    match form.signum() {
        0 => skill.to_string(),
        1 => format!("{base} + {form}"),
        _ => format!("{base} - {}", -form),
    }
}

/// The car line under a driver's name, `chars` wide: the car, then the AI's
/// skill when shown. Rows keep the car only where every row's could keep
/// five letters beside a long skill, so a table never mixes the two.
pub(super) fn car_line(car: &str, skill: Option<String>, chars: usize) -> String {
    const SKILL: usize = "100 + 10".len() + 2;
    match skill {
        None => short(car, chars.min(22)),
        Some(skill) if chars >= SKILL + 8 => {
            format!("{}, {skill}", short(car, chars - SKILL))
        }
        Some(skill) => skill,
    }
}

/// A season driver form as standings mark it: one plus or minus from a third
/// place's worth, two from a win's; None for less.
pub(super) fn form_symbol(form: i16) -> Option<&'static str> {
    let [third, win] = [
        reverserally_engine::ai_skills::form::PODIUM[2],
        reverserally_engine::ai_skills::form::PODIUM[0],
    ];
    match form {
        f if f >= win => Some("++"),
        f if f >= third => Some("+"),
        f if f <= -win => Some("--"),
        f if f <= -third => Some("-"),
        _ => None,
    }
}

fn names(
    commands: &mut Commands,
    parent: Entity,
    sim: &Simulation,
    i: usize,
    width: f32,
    ai_skills: bool,
) {
    let compact = sim.current.count > 6;
    let name = cell(commands, parent, width);
    text(
        commands,
        name,
        short(label(sim, i), 19),
        if compact { 16. } else { 22. },
        LIGHT,
    );
    let size = if compact { 11. } else { 15. };
    let car = driver(sim, i).map_or("Car", |driver| driver.car_name.as_str());
    // The menu font is monospaced, about 0.6 em per character.
    let chars = ((width / (size * 0.6)) as usize).saturating_sub(1);
    let line = car_line(car, ai_skill(sim, i).filter(|_| ai_skills), chars);
    text(commands, name, line, size, LIGHT.with_alpha(0.72));
}
/// The season page's count columns, packed closer than the row's cells.
fn tally_row(commands: &mut Commands, parent: Entity) -> Entity {
    commands
        .spawn((
            Node {
                flex_shrink: 0.,
                align_items: AlignItems::Center,
                column_gap: px(4),
                ..default()
            },
            ChildOf(parent),
        ))
        .id()
}
fn tally_cell(commands: &mut Commands, parent: Entity) -> Entity {
    commands
        .spawn((
            Node {
                width: px(44),
                flex_shrink: 0.,
                justify_content: JustifyContent::Center,
                ..default()
            },
            ChildOf(parent),
        ))
        .id()
}

pub(super) fn image(cards: Option<&Cards>, i: usize) -> Option<&Handle<Image>> {
    cards
        .and_then(|c| c.drivers.get(i))
        .and_then(Option::as_ref)
}

/// A single line of text that never wraps.
fn line(
    commands: &mut Commands,
    parent: Entity,
    value: impl Into<String>,
    size: f32,
    color: Color,
) {
    commands.spawn((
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
    ));
}

/// The level and its spread on one baseline: the expected clean lap, or the
/// skill on a course never probed in this car.
fn skill_value(commands: &mut Commands, parent: Entity, summary: &Summary, size: f32) {
    let value = commands
        .spawn((
            Node {
                align_items: AlignItems::Baseline,
                column_gap: px(8),
                ..default()
            },
            ChildOf(parent),
        ))
        .id();
    line(commands, value, summary.value_text(), size, LIGHT);
    line(
        commands,
        value,
        summary.spread_text(),
        size * 0.65,
        LIGHT.with_alpha(0.7),
    );
    if let Some(change) = summary.change_text() {
        line(commands, value, change, size * 0.65, YELLOW);
    }
}

/// The adaptive AI's estimate of the player beside the track record.
fn skill_column(commands: &mut Commands, parent: Entity, summary: &Summary) {
    let section = commands
        .spawn((
            Node {
                flex_direction: FlexDirection::Column,
                row_gap: px(4),
                margin: UiRect::top(px(14)),
                ..default()
            },
            ChildOf(parent),
        ))
        .id();
    text(commands, section, "AI pace", 22., YELLOW);
    skill_value(commands, section, summary, 26.);
    line(
        commands,
        section,
        summary.parts_text(),
        15.,
        LIGHT.with_alpha(0.7),
    );
}

/// The estimate on one line under the results, as this race left it.
fn skill_block(commands: &mut Commands, parent: Entity, summary: &Summary) {
    let top = row(commands, parent, 30.);
    commands.entity(top).insert(Node {
        width: percent(100),
        align_items: AlignItems::Baseline,
        column_gap: px(14),
        margin: UiRect::top(px(8)),
        ..default()
    });
    line(commands, top, "AI pace", 20., YELLOW);
    skill_value(commands, top, summary, 24.);
    for (part, change) in summary.part_texts() {
        line(
            commands,
            top,
            format!("{part} {change}"),
            15.,
            LIGHT.with_alpha(0.7),
        );
    }
}

pub fn distance(sim: &Simulation) -> String {
    let Some(race) = sim.race.as_ref() else {
        return "Unlimited laps".into();
    };
    finish_text::distance(race, &sim.log.launch.track)
}

pub(super) fn briefing(
    commands: &mut Commands,
    panel: Entity,
    sim: &Simulation,
    flow: &Flow,
    cards: Option<&Cards>,
    skills: Skills<'_>,
) {
    let (skill, ai_skills) = (skills.estimate, skills.ai);
    let compact = sim.current.count > 6;
    text(commands, panel, &sim.log.launch.track.name, 34., LIGHT);
    text(
        commands,
        panel,
        if sim.race.as_ref().is_some_and(|r| r.qualifying) {
            "Qualifying / Hotlap"
        } else if sim.race.is_none() {
            "Hotlap"
        } else {
            "Race distance"
        },
        20.,
        YELLOW,
    );
    text(commands, panel, distance(sim), 23., LIGHT);
    let columns = row(commands, panel, 0.);
    commands.entity(columns).insert(Node {
        width: percent(100),
        align_items: AlignItems::FlexStart,
        column_gap: px(14),
        ..default()
    });
    let grid = column(commands, columns, 60., compact);
    let hotlap = sim.log.launch.metadata.launch_options.hotlap;
    text(
        commands,
        grid,
        if hotlap {
            "Drivers / grid spot 1"
        } else {
            "Starting grid"
        },
        22.,
        YELLOW,
    );
    let mut order: Vec<_> = (0..sim.current.count).collect();
    order.sort_by_key(|&i| driver(sim, i).map_or(i, |driver| driver.grid_slot_or(i)));
    for (slot, i) in order
        .into_iter()
        .enumerate()
        .skip(flow.driver_page * 12)
        .take(12)
    {
        let row = row(commands, grid, if compact { 30. } else { 46. });
        badge(
            commands,
            row,
            if hotlap {
                "1".into()
            } else {
                (slot + 1).to_string()
            },
            compact,
        );
        car(
            commands,
            row,
            image(cards, i),
            if compact { 30. } else { 52. },
        );
        names(commands, row, sim, i, 240., ai_skills);
        // The form this driver races with, whether or not skills show.
        let form = session_form(sim, i);
        if let Some(symbol) = form_symbol(form) {
            line(
                commands,
                row,
                symbol,
                if compact { 18. } else { 25. },
                form_color(form),
            );
        }
    }
    let records = column(commands, columns, 38., compact);
    text(commands, records, "Track record", 22., YELLOW);
    let legacy = &sim.log.launch.track.records;
    let reverse = sim.log.launch.metadata.launch_options.reverse_track;
    if let Some(record) = &legacy.slots[0] {
        let details = record_details(
            commands,
            records,
            cards.and_then(|c| c.record.as_ref()),
            if reverse {
                "Reverse record car"
            } else {
                "TRK record car"
            },
        );
        text(commands, details, record.time_text(), 26., LIGHT);
        text(commands, details, short(&record.driver, 16), 20., LIGHT);
        text(
            commands,
            details,
            format!(
                "{}\n{}",
                record.date.as_deref().unwrap_or("Date unknown"),
                short(record.car_name.as_deref().unwrap_or("Car unknown"), 18)
            ),
            18.,
            LIGHT.with_alpha(0.7),
        );
        if reverse {
            text(
                commands,
                records,
                "Reverse laps",
                15.,
                LIGHT.with_alpha(0.7),
            );
        }
    } else {
        text(
            commands,
            records,
            if legacy.available {
                "No record yet"
            } else {
                "Records unavailable"
            },
            20.,
            LIGHT,
        );
    }
    if let Some(error) = sim.log.manifest["track_record_error"].as_str() {
        text(commands, records, error, 15., YELLOW);
    }
    if let Some(summary) = skill {
        skill_column(commands, records, summary);
    }
    driver_pages(commands, panel, sim.current.count, flow.driver_page);
}

fn record_details(
    commands: &mut Commands,
    parent: Entity,
    image: Option<&Handle<Image>>,
    name: &'static str,
) -> Entity {
    let block = row(commands, parent, 0.);
    let details = cell(commands, block, 200.);
    commands.entity(details).insert(Node {
        width: px(200),
        flex_shrink: 0.,
        flex_direction: FlexDirection::Column,
        row_gap: px(6),
        ..default()
    });
    if let Some(image) = image {
        commands.spawn((
            ImageNode::new(image.clone()),
            Name::new(name),
            Node {
                width: px(72),
                height: px(72),
                flex_shrink: 0.,
                ..default()
            },
            ChildOf(block),
        ));
    }
    details
}

fn driver_pages(commands: &mut Commands, panel: Entity, count: usize, page: usize) {
    if count <= 12 {
        return;
    }
    let actions = row(commands, panel, 42.);
    if page > 0 {
        button(commands, actions, "Previous", Action::PreviousDrivers);
    }
    text(
        commands,
        actions,
        format!(
            "Drivers {}-{} of {count}",
            page * 12 + 1,
            ((page + 1) * 12).min(count)
        ),
        18.,
        LIGHT,
    );
    if (page + 1) * 12 < count {
        button(commands, actions, "Next", Action::NextDrivers);
    }
}

/// Full laps behind at the winner's finish; the ordinary unfinished final lap isn't a lap deficit.
pub fn performance(sim: &Simulation, i: usize) -> String {
    let race = sim.race.as_ref().unwrap();
    finish_text::performance(race, &sim.log.launch.track, i)
}

pub(super) fn results(
    commands: &mut Commands,
    panel: Entity,
    sim: &Simulation,
    season: Option<&reverserally_core::menu_shared::Season>,
    flow: &Flow,
    cards: Option<&Cards>,
    skills: Skills<'_>,
) {
    let (skill, ai_skills) = (skills.estimate, skills.ai);
    let compact = sim.current.count > 6;
    let race = sim.race.as_ref().unwrap();
    let lap_colors = crate::hud::best_lap_colors(sim);
    if race.qualifying {
        text(commands, panel, "Qualifying results", 34., LIGHT);
        text(
            commands,
            panel,
            "Fastest completed lap decides the race grid",
            20.,
            YELLOW,
        );
        for (slot, i) in race
            .qualifying_order()
            .into_iter()
            .enumerate()
            .skip(flow.driver_page * 12)
            .take(12)
        {
            let row = row(commands, panel, if compact { 34. } else { 56. });
            badge(commands, row, (slot + 1).to_string(), compact);
            car(
                commands,
                row,
                image(cards, i),
                if compact { 30. } else { 48. },
            );
            names(commands, row, sim, i, 260., ai_skills);
            text(
                commands,
                row,
                race.racers[i]
                    .best_lap()
                    .map_or_else(|| "No time".into(), reverserally_core::race::format_ticks),
                24.,
                lap_colors[i].unwrap_or(LIGHT),
            );
            if race.racers[i].dnf {
                text(commands, row, "DNF", 20., YELLOW);
            }
        }
        driver_pages(commands, panel, sim.current.count, flow.driver_page);
        if let Some(summary) = skill {
            skill_block(commands, panel, summary);
        }
        actions(commands, panel, sim, flow, false);
        return;
    }
    let classification = race.classification(&flow.points, flow.pole);
    let season_page = flow.results_page == ResultsPage::Season && season.is_some();
    let header = row(commands, panel, 42.);
    let track = cell(commands, header, 470.);
    text(
        commands,
        track,
        short(&sim.log.launch.track.name, 26),
        32.,
        LIGHT,
    );
    text(commands, panel, distance(sim), 19., LIGHT);
    if season_page {
        let season = season.unwrap();
        text(
            commands,
            panel,
            if race.rally {
                "Rally standings"
            } else if season.has_next_race() {
                "Championship points"
            } else {
                "Final championship standings"
            },
            27.,
            YELLOW,
        );
        if !race.rally {
            text(
                commands,
                panel,
                format!(
                    "After race {} / {}",
                    season.race_number(),
                    season.total_races()
                ),
                19.,
                LIGHT,
            );
        }
        let champions = season.champions();
        if !champions.is_empty() {
            let names = champions
                .iter()
                .take(2)
                .map(|&i| short(label(sim, i), if champions.len() > 2 { 12 } else { 19 }))
                .collect::<Vec<_>>()
                .join(" & ");
            let names = if champions.len() > 2 {
                format!("{names} & {} others", champions.len() - 2)
            } else {
                names
            };
            text(
                commands,
                panel,
                format!(
                    "{}: {names}",
                    if champions.len() == 1 {
                        "Season champion"
                    } else {
                        "Season champions"
                    }
                ),
                22.,
                YELLOW,
            );
        }
        if race.rally {
            let heading = row(commands, panel, 30.);
            let progress = cell(
                commands,
                heading,
                34. + 28. + if compact { 26. } else { 48. } + 260.,
            );
            text(
                commands,
                progress,
                format!(
                    "After stage {} / {}",
                    season.race_number(),
                    season.total_races()
                ),
                19.,
                LIGHT,
            );
            for (width, label) in [(190., "Stage"), (220., "Total")] {
                let column = cell(commands, heading, width);
                text(commands, column, label, 19., LIGHT);
            }
        }
        let summary = (!race.rally)
            .then(|| pause_standings::summary(sim, flow, season))
            .flatten();
        // Names make room for the season's places, poles and fastest laps.
        let (names_width, points_width) = if race.rally {
            (260., 0.)
        } else if summary.is_some() {
            (250., 140.)
        } else {
            (400., 170.)
        };
        if let Some(summary) = &summary {
            let heading = row(commands, panel, 20.);
            for width in [34., if compact { 26. } else { 48. }, names_width] {
                cell(commands, heading, width);
            }
            let points = cell(commands, heading, points_width);
            text(commands, points, "Points", 15., LIGHT.with_alpha(0.7));
            let counts = tally_row(commands, heading);
            for label in summary.headings() {
                let column = tally_cell(commands, counts);
                text(commands, column, label, 15., LIGHT.with_alpha(0.7));
            }
        }
        let next_form = season.next_form();
        let mut order: Vec<_> = (0..sim.current.count).collect();
        order.sort_by_key(|&i| season.standing_key(i));
        for i in order.into_iter().skip(flow.driver_page * 12).take(12) {
            let row = row(commands, panel, if compact { 28. } else { 48. });
            let position = 1
                + (0..sim.current.count)
                    .filter(|&j| season.standing_key(j) < season.standing_key(i))
                    .count();
            badge(commands, row, position.to_string(), compact);
            car(
                commands,
                row,
                image(cards, i),
                if compact { 26. } else { 48. },
            );
            names(commands, row, sim, i, names_width, ai_skills);
            if race.rally {
                let (dnfs, total) = season.stage_total(i);
                for (width, ticks, dnf) in [
                    (
                        190.,
                        race.racers[i].stage_ticks() + race.racers[i].penalty_ticks(),
                        race.racers[i].dnf,
                    ),
                    (220., total, dnfs > 0),
                ] {
                    let column = cell(commands, row, width);
                    text(
                        commands,
                        column,
                        format!(
                            "{}{}",
                            reverserally_core::race::format_ticks(ticks),
                            if dnf { " DNF" } else { "" }
                        ),
                        25.,
                        YELLOW,
                    );
                }
            } else {
                // A fixed width keeps the form marks after it in one column.
                let points = cell(commands, row, points_width);
                line(
                    commands,
                    points,
                    format!("{} (+{})", season.total_points(i), classification[i].points),
                    25.,
                    YELLOW,
                );
                if let Some(summary) = &summary {
                    let counts = tally_row(commands, row);
                    for value in summary.values(i) {
                        let column = tally_cell(commands, counts);
                        line(
                            commands,
                            column,
                            value.to_string(),
                            if compact { 16. } else { 22. },
                            if value == 0 {
                                LIGHT.with_alpha(0.4)
                            } else {
                                LIGHT
                            },
                        );
                    }
                }
            }
            // The form this driver takes into the next round.
            if let Some(&form) = next_form.as_ref().and_then(|form| form.get(i))
                && let Some(symbol) = form_symbol(form)
            {
                line(commands, row, symbol, 25., form_color(form));
            }
        }
    } else {
        text(
            commands,
            panel,
            if race.complete() {
                "Official standings"
            } else {
                "Race stopped"
            },
            27.,
            YELLOW,
        );
        let mut order = race.finish_order.clone();
        order.extend((0..race.racers.len()).filter(|i| !race.finish_order.contains(i)));
        let heading = row(commands, panel, 20.);
        cell(commands, heading, 34.);
        cell(commands, heading, 48.);
        let columns = if race.rally {
            vec![(400., "Driver / car"), (190., "Stage time")]
        } else {
            vec![
                (215., "Driver / car"),
                (145., "Finish"),
                (160., "Best lap"),
                (70., "Points"),
            ]
        };
        for (width, label) in columns {
            let cell = cell(commands, heading, width);
            text(commands, cell, label, 15., LIGHT.with_alpha(0.7));
        }
        for i in order.into_iter().skip(flow.driver_page * 12).take(12) {
            let outcome = &classification[i];
            let row = row(commands, panel, if compact { 28. } else { 48. });
            badge(
                commands,
                row,
                race.finish_order
                    .iter()
                    .position(|&j| j == i)
                    .map_or_else(|| "-".into(), |p| (p + 1).to_string()),
                compact,
            );
            car(
                commands,
                row,
                image(cards, i),
                if compact { 26. } else { 48. },
            );
            names(
                commands,
                row,
                sim,
                i,
                if race.rally { 400. } else { 215. },
                ai_skills,
            );
            let speed = cell(commands, row, if race.rally { 190. } else { 145. });
            text(commands, speed, performance(sim, i), 22., YELLOW);
            if let Some(penalty) = finish_text::penalty(race, i) {
                text(
                    commands,
                    speed,
                    penalty,
                    if compact { 11. } else { 15. },
                    YELLOW,
                );
            }
            if race.rally {
                continue;
            }
            let best = cell(commands, row, 160.);
            let best_lap = outcome.best_lap_number.zip(outcome.best_lap_ticks);
            text(
                commands,
                best,
                best_lap.map_or_else(
                    || "-".into(),
                    |(_, t)| reverserally_core::race::format_ticks(t),
                ),
                if compact { 16. } else { 20. },
                lap_colors[i].unwrap_or(LIGHT),
            );
            if let Some((lap, _)) = best_lap {
                let bonus = outcome.fastest_lap_points;
                text(
                    commands,
                    best,
                    format!(
                        "L{}{}",
                        lap,
                        if bonus > 0 {
                            format!(" (+{bonus})")
                        } else {
                            String::new()
                        }
                    ),
                    if compact { 11. } else { 15. },
                    YELLOW,
                );
            }
            text(commands, row, format!("{} p", outcome.points), 20., YELLOW);
        }
    }
    driver_pages(commands, panel, sim.current.count, flow.driver_page);
    if let Some(summary) = skill {
        skill_block(commands, panel, summary);
    }
    if let Some(error) = &sim.result_database_error {
        text(commands, panel, error, 16., YELLOW);
    }
    if sim.profile_statistics_error.is_some() {
        text(
            commands,
            panel,
            "Driver statistics could not be saved. Stored results will be retried.",
            16.,
            YELLOW,
        );
    }
    if let Some(error) = sim.log.manifest["track_record_error"].as_str() {
        text(commands, panel, error, 16., YELLOW);
    }
    actions(commands, panel, sim, flow, season_page);
}
