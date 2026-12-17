//! What the standings screen shows: the paused session's field, one driver's
//! laps and the season around the race. Read-only: nothing here changes race
//! state, results or the season.
use reverserally_core::race::{Score, Session};
use reverserally_core::seasons::SavedSeason;
use reverserally_core::simulation::{LapNote, Simulation};
use reverserally_engine::settings::{HudPositions, Points};

const TEXT: [u8; 3] = reverserally_core::ui_theme::TEXT;
const MUTED: [u8; 3] = reverserally_core::ui_theme::MUTED;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Kind {
    Race,
    Qualifying,
    Rally,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Status {
    Running,
    Pit,
    Finished,
    Dnf,
    Retired,
}

/// A consumable reading: whole percent and meter colour.
pub(super) type Meter = (u32, [u8; 3]);

/// One driver's line in the race table.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Row {
    pub driver: usize,
    pub position: Option<usize>,
    pub status: Status,
    pub laps: usize,
    /// Gap to the leader, a finisher's result, or a rally stage time.
    pub gap: String,
    pub last: Option<(u64, [u8; 3])>,
    /// Best lap, its one-based number and colour.
    pub best: Option<(u64, usize, [u8; 3])>,
    /// Service stops so far; None without lap observations.
    pub pits: Option<u32>,
    pub meters: [Meter; 3],
    pub penalty: Option<String>,
    pub accent: Option<[u8; 3]>,
}

pub(super) struct Field {
    pub kind: Kind,
    /// Rows in running order.
    pub rows: Vec<Row>,
    /// Tyres, damage and fuel meters this session uses.
    pub meters: [bool; 3],
    pub progress: String,
}

impl Field {
    pub fn row(&self, driver: usize) -> Option<&Row> {
        self.rows.iter().find(|row| row.driver == driver)
    }

    /// Roster indices in running order.
    pub fn order(&self) -> Vec<usize> {
        self.rows.iter().map(|row| row.driver).collect()
    }
}

fn percentage(raw: u16) -> u32 {
    (u32::from(raw) * 100 + 32767) / 65535
}

fn meters(consumables: &reverserally_engine::session::observation::Consumables) -> [Meter; 3] {
    use crate::hud::modern::{METERS, WET};
    [
        (
            percentage(consumables.tyre_condition_raw),
            if consumables.wet_tyres {
                WET
            } else {
                METERS[0]
            },
        ),
        (percentage(consumables.damage_raw), METERS[1]),
        (percentage(consumables.fuel_raw), METERS[2]),
    ]
}

/// `+1 lap`, `+3 laps`.
fn laps_text(laps: u64) -> String {
    format!("+{laps} {}", if laps == 1 { "lap" } else { "laps" })
}

/// A gap in seconds the way the leaderboard writes it.
fn gap_between(race: &Session, driver: usize, reference: usize) -> String {
    crate::hud::modern::gap(race, driver, reference)
        .map_or_else(|| "--.--".into(), crate::hud::modern::gap_label)
}

fn gap(sim: &Simulation, race: &Session, order: &[usize], i: usize) -> String {
    let racer = &race.racers[i];
    if racer.dnf {
        return if racer.retired { "Retired" } else { "DNF" }.into();
    }
    if race.qualifying {
        return match order.first() {
            _ if racer.best_lap().is_none() => "No time".into(),
            Some(&pole) if pole == i => "Pole".into(),
            Some(&pole) => gap_between(race, i, pole),
            None => String::new(),
        };
    }
    if race.finish_order.contains(&i) {
        if !race.rally && race.finish_order.first() == Some(&i) {
            return "Winner".into();
        }
        return super::super::finish_text::performance(race, &sim.log.launch.track, i);
    }
    if race.rally {
        return if racer.started {
            reverserally_core::race::format_ticks(racer.stage_ticks())
        } else {
            "Waiting".into()
        };
    }
    let Some(&leader) = order.first() else {
        return String::new();
    };
    if racer.events.is_empty() {
        return String::new();
    }
    if leader == i {
        return "Leader".into();
    }
    let progress = |r: &reverserally_core::race::Race| {
        r.events
            .last()
            .map_or(0, |e| crate::hud::event_progress(e, r.gate_count()))
    };
    // A car a whole lap down reads in laps, as results write it.
    let behind = progress(&race.racers[leader]).saturating_sub(progress(racer))
        / racer.gate_count().max(1) as u64;
    if behind > 0 {
        laps_text(behind)
    } else {
        gap_between(race, i, leader)
    }
}

fn status(race: &Session, sim: &Simulation, i: usize) -> Status {
    let racer = &race.racers[i];
    if racer.retired {
        Status::Retired
    } else if racer.dnf {
        Status::Dnf
    } else if racer.complete() {
        Status::Finished
    } else if sim.current.servicing[i] {
        Status::Pit
    } else {
        Status::Running
    }
}

/// Service stops a driver began, including on the lap in progress.
fn pit_stops(sim: &Simulation, i: usize) -> Option<u32> {
    let laps: u32 = sim.lap_notes(i)?.iter().map(|lap| lap.pit_stops).sum();
    Some(laps + sim.lap_service(i).map_or(0, |(stops, _)| stops))
}

pub(super) fn field(sim: &Simulation, positions: HudPositions) -> Option<Field> {
    let race = sim.race.as_ref()?;
    let roster = &sim.log.launch.metadata.roster;
    let order = crate::hud::running_order(race, roster, positions);
    let kind = if race.rally {
        Kind::Rally
    } else if race.qualifying {
        Kind::Qualifying
    } else {
        Kind::Race
    };
    let last_colors = crate::hud::last_lap_colors(sim);
    let best_colors = crate::hud::best_lap_colors(sim);
    let accents = crate::hud::modern::session_accents(sim);
    let rows = order
        .iter()
        .enumerate()
        .map(|(rank, &i)| {
            let racer = &race.racers[i];
            let position = match kind {
                Kind::Race => (!racer.dnf).then_some(rank + 1),
                Kind::Qualifying => racer.best_lap().map(|_| rank + 1),
                Kind::Rally => race
                    .finish_order
                    .iter()
                    .position(|&j| j == i)
                    .map(|p| p + 1),
            };
            let best = racer
                .best_lap()
                .zip(racer.best_lap_index())
                .map(|(ticks, index)| {
                    let color = best_colors[i].map_or(TEXT, |color| {
                        let color = color.to_srgba();
                        [color.red, color.green, color.blue].map(|c| (c * 255.).round() as u8)
                    });
                    (ticks, index + 1, color)
                });
            let penalty = (!race.qualifying)
                .then(|| crate::hud::penalty_tag(racer.penalty_ticks()))
                .filter(|tag| !tag.is_empty());
            Row {
                driver: i,
                position,
                status: status(race, sim, i),
                laps: racer.lap_ticks.len(),
                gap: gap(sim, race, &order, i),
                last: racer.lap_ticks.last().map(|&ticks| (ticks, last_colors[i])),
                best,
                pits: pit_stops(sim, i),
                meters: meters(&sim.current.consumables[i]),
                penalty,
                accent: accents.get(i).copied().flatten(),
            }
        })
        .collect();
    Some(Field {
        kind,
        rows,
        meters: crate::hud::modern::session_meters(sim),
        progress: progress(race),
    })
}

fn progress(race: &Session) -> String {
    if race.rally {
        return format!(
            "Rally stage / {}/{} finished",
            race.finish_order.len(),
            race.racers.len()
        );
    }
    let laps = crate::hud::progress(race);
    let lap = if race.qualifying {
        laps
    } else if race.complete() {
        "Race complete".into()
    } else {
        format!("Lap {laps}")
    };
    match crate::hud::session_countdown(race) {
        Some(clock) if !race.complete() => format!("{lap} / {clock} left"),
        _ => lap,
    }
}

/// One completed lap in a driver's details.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Lap {
    pub number: usize,
    pub ticks: u64,
    pub color: [u8; 3],
    /// Against the driver's best, for laps that count toward it.
    pub delta: Option<i64>,
    pub penalised: bool,
    /// Counts toward best laps: not an excluded opening lap or penalised.
    pub counted: bool,
    /// Pit stop and consumable observations, where lap collection ran.
    pub note: Option<LapNote>,
}

impl Lap {
    /// The car spent time in the pits during this lap.
    pub fn pitted(&self) -> bool {
        self.note
            .is_some_and(|note| note.pit_stops > 0 || note.in_lap)
    }
}

/// A headline value of a driver's details.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Tile {
    pub label: &'static str,
    pub value: String,
    pub note: String,
    pub color: [u8; 3],
}

impl Tile {
    fn new(label: &'static str, value: impl Into<String>, note: impl Into<String>) -> Self {
        Self {
            label,
            value: value.into(),
            note: note.into(),
            color: TEXT,
        }
    }

    fn color(mut self, color: [u8; 3]) -> Self {
        self.color = color;
        self
    }
}

pub(super) struct Detail {
    pub row: Row,
    pub status: String,
    pub tiles: Vec<Tile>,
    pub laps: Vec<Lap>,
    /// Lap observations exist, so pit stops and consumables per lap show.
    pub observed: bool,
}

/// `+0.84`, `-1.20`.
fn delta_text(ticks: i64) -> String {
    format!(
        "{}{}.{:02}",
        if ticks < 0 { "-" } else { "+" },
        ticks.unsigned_abs() / 100,
        ticks.unsigned_abs() % 100
    )
}

fn laps(sim: &Simulation, race: &Session, driver: usize, best_color: Option<[u8; 3]>) -> Vec<Lap> {
    let racer = &race.racers[driver];
    let first = racer.first_timed_lap();
    let best = racer.best_lap_index();
    let notes = sim.lap_notes(driver).unwrap_or_default();
    racer
        .lap_ticks
        .iter()
        .enumerate()
        .map(|(index, &ticks)| {
            let penalised = racer.penalised(index);
            let counted = first.is_some_and(|first| index >= first) && !penalised;
            let color = if penalised {
                crate::hud::PENALTY
            } else if !counted {
                MUTED
            } else if best == Some(index) {
                best_color.unwrap_or(crate::hud::GREEN)
            } else {
                TEXT
            };
            Lap {
                number: index + 1,
                ticks,
                color,
                delta: racer
                    .best_lap()
                    .filter(|_| counted)
                    .map(|best| ticks as i64 - best as i64),
                penalised,
                counted,
                note: notes.iter().find(|note| note.number == index + 1).copied(),
            }
        })
        .collect()
}

/// The mean of a driver's clean laps: counted, past the opening lap and
/// clear of the pits. None until there is one.
fn average(laps: &[Lap]) -> Option<(u64, usize)> {
    let clean: Vec<_> = laps
        .iter()
        .filter(|lap| lap.counted && lap.number > 1 && !lap.pitted())
        .filter(|lap| !lap.note.is_some_and(|note| note.out_lap))
        .map(|lap| lap.ticks)
        .collect();
    (!clean.is_empty()).then(|| (clean.iter().sum::<u64>() / clean.len() as u64, clean.len()))
}

/// `Laps 8, 15` for the laps a driver pitted on.
fn pit_laps(laps: &[Lap]) -> String {
    let pitted: Vec<_> = laps
        .iter()
        .filter(|lap| lap.note.is_some_and(|note| note.pit_stops > 0))
        .map(|lap| lap.number.to_string())
        .collect();
    match pitted.len() {
        0 => String::new(),
        1 => format!("Lap {}", pitted[0]),
        2..=4 => format!("Laps {}", pitted.join(", ")),
        n => format!("Laps {} and {} more", pitted[..3].join(", "), n - 3),
    }
}

/// The driver a place ahead or behind in running order, and the gap.
fn neighbour(
    race: &Session,
    field: &Field,
    roster: &[reverserally_engine::session::Driver],
    driver: usize,
    ahead: bool,
) -> Tile {
    let order = field.order();
    let label = if ahead { "Ahead" } else { "Behind" };
    let Some(rank) = order.iter().position(|&i| i == driver) else {
        return Tile::new(label, "-", "");
    };
    let other = if ahead {
        rank.checked_sub(1).map(|r| order[r])
    } else {
        order.get(rank + 1).copied()
    };
    let Some(other) = other.filter(|&o| !race.racers[o].dnf && !race.racers[driver].dnf) else {
        return Tile::new(label, "-", if ahead && rank == 0 { "Leading" } else { "" });
    };
    let (front, back) = if ahead {
        (other, driver)
    } else {
        (driver, other)
    };
    let name = roster.get(other).map_or("", |d| d.label.as_str());
    let note = format!(
        "P{} {}",
        rank + if ahead { 0 } else { 2 },
        super::super::finish_text::short(name, 12)
    );
    let behind = |r: &reverserally_core::race::Race| {
        r.events
            .last()
            .map_or(0, |e| crate::hud::event_progress(e, r.gate_count()))
    };
    let laps = behind(&race.racers[front]).saturating_sub(behind(&race.racers[back]))
        / race.racers[back].gate_count().max(1) as u64;
    let value = if laps > 0 {
        laps_text(laps)
    } else {
        crate::hud::modern::gap(race, back, front)
            .map_or_else(|| "--.--".into(), crate::hud::modern::gap_label)
    };
    Tile::new(label, value, note)
}

pub(super) fn detail(sim: &Simulation, field: &Field, driver: usize) -> Option<Detail> {
    let race = sim.race.as_ref()?;
    let row = field.row(driver)?.clone();
    let racer = &race.racers[driver];
    let roster = &sim.log.launch.metadata.roster;
    let best_color = row.best.map(|(_, _, color)| color).filter(|&c| c != TEXT);
    let laps = laps(sim, race, driver, best_color);
    let observed = sim.lap_notes(driver).is_some();
    let best = match row.best {
        Some((ticks, lap, color)) => Tile::new(
            "Best lap",
            reverserally_core::race::format_ticks(ticks),
            format!("Lap {lap}"),
        )
        .color(color),
        None => Tile::new("Best lap", "-", "No timed lap"),
    };
    let last = match laps.last() {
        Some(lap) => Tile::new(
            "Last lap",
            reverserally_core::race::format_ticks(lap.ticks),
            lap.delta
                .filter(|&delta| delta != 0)
                .map_or_else(String::new, |delta| {
                    format!("{} to best", delta_text(delta))
                }),
        )
        .color(lap.color),
        None => Tile::new("Last lap", "-", ""),
    };
    let average = match average(&laps) {
        Some((ticks, count)) => Tile::new(
            "Average",
            reverserally_core::race::format_ticks(ticks),
            format!("{count} clean {}", if count == 1 { "lap" } else { "laps" }),
        ),
        None => Tile::new("Average", "-", "No clean lap"),
    };
    let pits = match row.pits {
        Some(stops) => Tile::new("Pit stops", stops.to_string(), pit_laps(&laps)),
        None => Tile::new("Pit stops", "-", "Not recorded"),
    };
    let tiles = match field.kind {
        Kind::Race => vec![
            best,
            last,
            average,
            pits,
            Tile::new(
                "Laps led",
                race.laps_led()
                    .get(driver)
                    .copied()
                    .unwrap_or(0)
                    .to_string(),
                "",
            ),
            neighbour(race, field, roster, driver, true),
            neighbour(race, field, roster, driver, false),
        ],
        Kind::Qualifying => vec![
            best,
            Tile::new("Gap to pole", row.gap.clone(), ""),
            last,
            average,
            Tile::new("Laps", racer.lap_ticks.len().to_string(), ""),
            pits,
        ],
        Kind::Rally => vec![
            Tile::new("Stage time", row.gap.clone(), ""),
            best,
            last,
            average,
            pits,
            Tile::new(
                "Penalties",
                racer.penalties.len().to_string(),
                row.penalty
                    .as_ref()
                    .map_or_else(String::new, |tag| format!("{tag} s")),
            ),
        ],
    };
    Some(Detail {
        status: status_line(race, field.kind, &row),
        row,
        tiles,
        laps,
        observed,
    })
}

fn status_line(race: &Session, kind: Kind, row: &Row) -> String {
    let racer = &race.racers[row.driver];
    let place = row
        .position
        .map_or_else(String::new, |position| format!("P{position}"));
    let target = racer.target_laps as usize;
    let lap = if target > 0 && kind != Kind::Qualifying {
        format!("lap {} of {target}", (row.laps + 1).min(target))
    } else {
        format!("lap {}", row.laps + 1)
    };
    match row.status {
        Status::Retired => format!("Retired after {} completed laps", row.laps),
        Status::Dnf => "Did not finish".into(),
        Status::Finished if kind == Kind::Qualifying => format!("Qualifying done / {place}"),
        Status::Finished => format!("Finished {place}"),
        Status::Pit => format!("In the pits / {place} / {lap}"),
        Status::Running if kind == Kind::Rally && !racer.started => "Waiting to start".into(),
        Status::Running if place.is_empty() => format!("On track / {lap}"),
        Status::Running => format!("{place} / {lap}"),
    }
}

/// Award columns of the season breakdown, in order.
pub(super) const AWARDS: usize = 5;
pub(super) const AWARD_NAMES: [&str; AWARDS] =
    ["Finishes", "Fastest lap", "Led a lap", "Most led", "Pole"];

fn award_points(score: &Score) -> [u32; AWARDS] {
    [
        score.position_points,
        score.fastest_lap_points,
        score.lead_lap_points,
        score.most_laps_led_points,
        score.pole_points,
    ]
}

/// One driver's round, as the season shows it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Cell {
    pub points: u32,
    /// Finishing position; None for a DNF.
    pub position: Option<usize>,
    /// Points by award, where scoring the stored result again gives the
    /// recorded total.
    pub score: Option<Score>,
    /// The race in progress as it stands, not a result.
    pub provisional: bool,
    /// A rally stage time with its penalties.
    pub ticks: u64,
    pub pole: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct SeasonRow {
    pub driver: usize,
    /// Championship place with the current round counted.
    pub position: usize,
    /// Championship place before the current round.
    pub previous: usize,
    pub before: u32,
    pub total: u32,
    /// Every round in order; None for rounds not run.
    pub cells: Vec<Option<Cell>>,
    /// Points by award over the counted rounds.
    pub awards: [u32; AWARDS],
    /// How often each award was won: wins, fastest laps, rounds led, most
    /// laps led, poles.
    pub counts: [u32; AWARDS],
    pub podiums: u32,
    /// Points scoring cannot explain, such as from an older rule.
    pub other: i64,
    /// Rally stages not finished and the stage time total.
    pub dnfs: usize,
    pub ticks: u64,
}

pub(super) struct SeasonTable {
    pub rally: bool,
    /// The current round, zero-based.
    pub round: usize,
    /// Round names.
    pub tracks: Vec<String>,
    /// The current round has points to add: a race under way or a result.
    pub addable: bool,
    /// Those points are the race as it stands, not a result.
    pub live: bool,
    /// The table adds them.
    pub counted: bool,
    /// Awards the season's rule pays.
    pub awards: [bool; AWARDS],
    pub other: bool,
    /// Rows in championship order, with the current round where counted.
    pub rows: Vec<SeasonRow>,
}

/// What the current round adds to the season.
pub(super) enum Current {
    /// Nothing yet: qualifying, a race before its first crossing, a stage.
    None,
    /// The race as it stands: each driver's projected score and place.
    Live(Vec<Score>, Vec<Option<usize>>),
    /// The recorded result's points.
    Recorded(Vec<u32>),
}

pub(super) struct SeasonInput<'a> {
    pub config: Option<&'a SavedSeason>,
    pub round: usize,
    pub rounds: usize,
    pub before: &'a [u32],
    pub current: Current,
    /// Add the current round, or show the standings before it.
    pub count_current: bool,
    pub rally: bool,
    pub points: Points,
    pub current_track: &'a str,
}

fn track_name(path: &std::path::Path) -> String {
    path.file_stem()
        .map_or_else(String::new, |stem| stem.to_string_lossy().into_owned())
}

/// A stored round's cells, scored again by award.
fn stored_cells(config: &SavedSeason, round: usize, rally: bool) -> Option<Vec<Cell>> {
    let result = config.results.get(round)?.as_ref()?;
    let pole = config.pole(round);
    let scores = result.scores(
        &config.points,
        pole,
        config.rules(round).reverse_track,
        rally,
    );
    Some(
        result
            .drivers
            .iter()
            .enumerate()
            .zip(scores)
            .map(|((i, driver), score)| Cell {
                points: driver.points,
                position: result
                    .finish_order
                    .iter()
                    .position(|&j| j == i)
                    .map(|p| p + 1),
                score: (score.total() == driver.points).then_some(score),
                provisional: false,
                ticks: driver.penalised_ticks(),
                pole: pole == Some(i),
            })
            .collect(),
    )
}

pub(super) fn season(input: SeasonInput<'_>) -> SeasonTable {
    let drivers = input.before.len();
    let config = input.config;
    let tracks = (0..input.rounds)
        .map(|round| {
            if round == input.round {
                input.current_track.to_string()
            } else {
                config
                    .filter(|config| round < config.round_count())
                    .map_or_else(
                        || format!("Round {}", round + 1),
                        |c| track_name(c.track(round)),
                    )
            }
        })
        .collect();
    let mut cells: Vec<Vec<Option<Cell>>> = vec![vec![None; input.rounds]; drivers];
    if let Some(config) = config {
        let stored = (0..input.round.min(input.rounds))
            .map(|round| stored_cells(config, round, input.rally))
            .enumerate();
        for (round, stored) in stored {
            for (driver, cell) in stored.into_iter().flatten().enumerate().take(drivers) {
                cells[driver][round] = Some(cell);
            }
        }
    }
    let addable = !matches!(input.current, Current::None);
    let live = matches!(input.current, Current::Live(..));
    let counted = addable && input.count_current;
    let current_round = if counted {
        input.current
    } else {
        Current::None
    };
    let pole = config.and_then(|config| config.pole(input.round));
    let current: Vec<Option<Cell>> = match &current_round {
        Current::None => vec![None; drivers],
        Current::Live(scores, positions) => scores
            .iter()
            .zip(positions)
            .enumerate()
            .map(|(i, (score, &position))| {
                Some(Cell {
                    points: score.total(),
                    position,
                    score: Some(*score),
                    provisional: true,
                    ticks: 0,
                    pole: pole == Some(i),
                })
            })
            .collect(),
        Current::Recorded(points) => {
            let stored = config.and_then(|config| stored_cells(config, input.round, input.rally));
            (0..drivers)
                .map(|i| {
                    stored
                        .as_ref()
                        .and_then(|cells| cells.get(i).copied())
                        .or(Some(Cell {
                            points: points.get(i).copied().unwrap_or(0),
                            position: None,
                            score: None,
                            provisional: false,
                            ticks: 0,
                            pole: false,
                        }))
                })
                .collect()
        }
    };
    if input.round < input.rounds {
        for (driver, cell) in current.into_iter().enumerate().take(drivers) {
            cells[driver][input.round] = cell;
        }
    }
    let mut rows: Vec<SeasonRow> = (0..drivers)
        .map(|driver| {
            let before = input.before[driver];
            let mut row = SeasonRow {
                driver,
                position: 0,
                previous: 0,
                before,
                total: before,
                cells: cells[driver].clone(),
                awards: [0; AWARDS],
                counts: [0; AWARDS],
                podiums: 0,
                other: 0,
                dnfs: 0,
                ticks: 0,
            };
            for (round, cell) in cells[driver].iter().enumerate() {
                let Some(cell) = cell else {
                    continue;
                };
                if round == input.round {
                    row.total = before + cell.points;
                }
                if input.rally {
                    row.dnfs += usize::from(cell.position.is_none());
                    row.ticks = row.ticks.saturating_add(cell.ticks);
                    continue;
                }
                row.podiums += u32::from(cell.position.is_some_and(|p| p <= 3));
                row.counts[0] += u32::from(cell.position == Some(1));
                row.counts[4] += u32::from(cell.pole);
                match &cell.score {
                    Some(score) => {
                        for (sum, points) in row.awards.iter_mut().zip(award_points(score)) {
                            *sum += points;
                        }
                        // Awards count where they scored, as their columns show.
                        row.counts[1] += u32::from(score.fastest_lap_points > 0);
                        row.counts[2] += u32::from(score.lead_lap_points > 0);
                        row.counts[3] += u32::from(score.most_laps_led_points > 0);
                    }
                    None => row.other += i64::from(cell.points),
                }
            }
            row
        })
        .collect();
    // Places share ties, as the results' season page ranks them.
    let place = |keys: &[(usize, u64, i64)], driver: usize| {
        1 + keys.iter().filter(|&&key| key < keys[driver]).count()
    };
    // Rally seasons rank fewer unfinished stages first, then total time.
    let key = |row: &SeasonRow, with_round: bool| -> (usize, u64, i64) {
        if input.rally {
            let current = row
                .cells
                .get(input.round)
                .copied()
                .flatten()
                .filter(|_| !with_round);
            current.map_or((row.dnfs, row.ticks, 0), |cell| {
                (
                    row.dnfs - usize::from(cell.position.is_none()),
                    row.ticks - cell.ticks,
                    0,
                )
            })
        } else {
            let points = if with_round { row.total } else { row.before };
            (0, 0, -i64::from(points))
        }
    };
    let with: Vec<_> = rows.iter().map(|row| key(row, true)).collect();
    let without: Vec<_> = rows.iter().map(|row| key(row, false)).collect();
    for (driver, row) in rows.iter_mut().enumerate() {
        row.position = place(&with, driver);
        row.previous = place(&without, driver);
    }
    rows.sort_by_key(|row| (with[row.driver], row.driver));
    let other = rows.iter().any(|row| row.other != 0);
    let points = &input.points;
    SeasonTable {
        rally: input.rally,
        round: input.round,
        tracks,
        addable,
        live,
        counted,
        awards: [
            true,
            points.fastest_lap > 0,
            points.lead_lap > 0,
            points.most_laps_led > 0,
            points.pole > 0,
        ],
        other,
        rows,
    }
}

/// One driver's season at a glance, as the results' season page shows it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(in crate::race_ui) struct Tally {
    /// Wins, second and third places.
    pub places: [u32; 3],
    pub poles: u32,
    /// Fastest laps that scored, as the Points view counts them.
    pub fastest_laps: u32,
}

/// Every driver's [Tally] by roster index, and which award columns the
/// season has: poles once a round has one or the rule pays them, fastest
/// laps where the rule pays them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::race_ui) struct Summary {
    pub poles: bool,
    pub fastest_laps: bool,
    pub drivers: Vec<Tally>,
}

impl Summary {
    /// Column headings: places, then poles and fastest laps where shown.
    pub fn headings(&self) -> Vec<&'static str> {
        let mut headings = vec!["1st", "2nd", "3rd"];
        if self.poles {
            headings.push("Pole");
        }
        if self.fastest_laps {
            headings.push("FL");
        }
        headings
    }

    /// One driver's values under [Self::headings].
    pub fn values(&self, driver: usize) -> Vec<u32> {
        let tally = self.drivers.get(driver).copied().unwrap_or_default();
        let mut values = tally.places.to_vec();
        if self.poles {
            values.push(tally.poles);
        }
        if self.fastest_laps {
            values.push(tally.fastest_laps);
        }
        values
    }
}

pub(super) fn summary(table: &SeasonTable) -> Summary {
    let mut drivers = vec![Tally::default(); table.rows.len()];
    for row in &table.rows {
        let tally = &mut drivers[row.driver];
        for cell in row.cells.iter().flatten() {
            if let Some(place @ 1..=3) = cell.position {
                tally.places[place - 1] += 1;
            }
        }
        tally.poles = row.counts[4];
        tally.fastest_laps = row.counts[1];
    }
    Summary {
        poles: table.awards[4] || drivers.iter().any(|tally| tally.poles > 0),
        fastest_laps: table.awards[1],
        drivers,
    }
}

/// The current round's contribution for a paused session.
pub(super) fn current(
    sim: &Simulation,
    season: &reverserally_core::menu_shared::Season,
    field: Option<&Field>,
    points: &Points,
    pole: Option<usize>,
) -> Current {
    if let Some(recorded) = season.round_points() {
        return Current::Recorded(recorded.to_vec());
    }
    let (Some(race), Some(field)) = (sim.race.as_ref(), field) else {
        return Current::None;
    };
    let started = race.racers.iter().any(|racer| !racer.events.is_empty());
    if race.qualifying || race.rally || season.qualifying() || !started {
        return Current::None;
    }
    let order = field.order();
    let scores = race.projection(points, pole, &order);
    let finishing: Vec<_> = if race.complete() {
        race.finish_order.clone()
    } else {
        order.into_iter().filter(|&i| !race.racers[i].dnf).collect()
    };
    let positions = (0..race.racers.len())
        .map(|i| finishing.iter().position(|&j| j == i).map(|p| p + 1))
        .collect();
    Current::Live(scores, positions)
}

#[cfg(test)]
mod tests {
    use super::*;
    use reverserally_core::seasons::{DriverResult, RoundResult};

    fn driver(points: u32, laps: Vec<u64>, laps_led: u32) -> DriverResult {
        DriverResult {
            laps_led,
            points,
            elapsed_ticks: laps.iter().sum(),
            lap_ticks: laps,
            penalty_laps: Vec::new(),
            retired: false,
        }
    }

    fn rules() -> Points {
        let mut points = Points::default();
        points.positions[..3].copy_from_slice(&[10, 6, 4]);
        points.positions[3..].fill(0);
        points.fastest_lap = 1;
        points.lead_lap = 2;
        points.most_laps_led = 0;
        points.pole = 0;
        points
    }

    /// Three drivers, two of three rounds run.
    fn config() -> SavedSeason {
        let mut config = reverserally_core::seasons::stored_fixture();
        config.driver_ids = ["a", "b", "c"].map(String::from).to_vec();
        config.points = rules();
        config.qualifying_results = vec![None; config.races.len()];
        config.results = vec![None; config.races.len()];
        // Round one: 1st led every lap; 2nd set the fastest lap.
        config.results[0] = Some(RoundResult {
            session_ended: false,
            finish_order: vec![0, 1],
            lap_meters: None,
            drivers: vec![
                driver(12, vec![300, 290], 2),
                driver(7, vec![310, 280], 0),
                driver(0, vec![400], 0),
            ],
        });
        // Round two: 3rd wins and leads; 1st retires. A stored total the
        // rule cannot explain counts as other points.
        config.results[1] = Some(RoundResult {
            session_ended: false,
            finish_order: vec![2, 1],
            lap_meters: None,
            drivers: vec![
                driver(0, vec![300], 0),
                driver(9, vec![305, 300], 0),
                driver(13, vec![290, 295], 2),
            ],
        });
        config
    }

    fn input<'a>(config: &'a SavedSeason, before: &'a [u32], current: Current) -> SeasonInput<'a> {
        SeasonInput {
            config: Some(config),
            round: 2,
            rounds: config.round_count(),
            before,
            current,
            count_current: true,
            rally: false,
            points: rules(),
            current_track: "Live",
        }
    }

    #[test]
    fn stored_rounds_split_points_by_award_and_keep_unexplained_points_apart() {
        let config = config();
        assert!(config.round_count() >= 3, "the fixture has three rounds");
        let before = [12, 16, 13];
        let table = season(input(&config, &before, Current::None));
        assert!(!table.counted && !table.live);
        assert_eq!(table.awards, [true, true, true, false, false]);
        let row = |driver: usize| table.rows.iter().find(|r| r.driver == driver).unwrap();
        // 10 for the win and 2 for leading a lap.
        assert_eq!(row(0).awards, [10, 0, 2, 0, 0]);
        assert_eq!(row(0).counts, [1, 0, 1, 0, 0]);
        // 6 + 1 for the fastest lap; round two stored 9 for 2nd, which the
        // rule cannot explain, so those points stay apart.
        assert_eq!(row(1).awards, [6, 1, 0, 0, 0]);
        assert_eq!(row(1).other, 9);
        assert_eq!(row(2).awards, [10, 1, 2, 0, 0]);
        assert_eq!(row(2).counts[1], 1);
        assert!(table.other);
        // Ties share a place; order follows the totals.
        assert_eq!(
            table
                .rows
                .iter()
                .map(|r| (r.driver, r.position))
                .collect::<Vec<_>>(),
            [(1, 1), (2, 2), (0, 3)]
        );
        assert!(table.rows.iter().all(|r| r.position == r.previous));
        assert_eq!(row(2).cells[1].unwrap().position, Some(1));
        assert_eq!(row(0).cells[1].unwrap().position, None);
        assert!(row(0).cells[2].is_none());
    }

    #[test]
    fn the_race_as_it_stands_moves_drivers_and_counts_provisionally() {
        let config = config();
        let before = [12, 16, 13];
        let win = Score {
            position_points: 10,
            fastest_lap: true,
            fastest_lap_points: 1,
            ..Score::default()
        };
        let third = Score {
            position_points: 4,
            ..Score::default()
        };
        let table = season(input(
            &config,
            &before,
            Current::Live(
                vec![win, third, Score::default()],
                vec![Some(1), Some(3), None],
            ),
        ));
        assert!(table.live && table.counted);
        let row = |driver: usize| table.rows.iter().find(|r| r.driver == driver).unwrap();
        assert_eq!(row(0).total, 23);
        assert_eq!((row(0).previous, row(0).position), (3, 1));
        assert_eq!((row(1).previous, row(1).position), (1, 2));
        let cell = row(0).cells[2].unwrap();
        assert!(cell.provisional);
        assert_eq!(cell.points, 11);
        assert_eq!(row(0).awards, [20, 1, 2, 0, 0]);
        assert_eq!(row(0).counts, [2, 1, 1, 0, 0]);
    }

    #[test]
    fn the_results_summary_counts_places_poles_and_scoring_fastest_laps() {
        let mut config = config();
        config.results[2] = Some(RoundResult {
            session_ended: false,
            finish_order: vec![1, 0, 2],
            lap_meters: None,
            drivers: vec![
                driver(6, vec![300, 300], 0),
                driver(13, vec![290, 289], 2),
                driver(4, vec![310, 310], 0),
            ],
        });
        let before = [12, 16, 13];
        let table = season(input(&config, &before, Current::Recorded(vec![6, 13, 4])));
        let summary = summary(&table);
        // No round had qualifying and the rule pays no pole.
        assert!(!summary.poles && summary.fastest_laps);
        assert_eq!(
            summary.drivers,
            [
                // 1st, retired, 2nd.
                Tally {
                    places: [1, 1, 0],
                    poles: 0,
                    fastest_laps: 0,
                },
                // 2nd with the fastest lap, 2nd unexplained, then a win with
                // the fastest lap.
                Tally {
                    places: [1, 2, 0],
                    poles: 0,
                    fastest_laps: 2,
                },
                Tally {
                    places: [1, 0, 1],
                    poles: 0,
                    fastest_laps: 1,
                },
            ]
        );
        assert_eq!(summary.headings(), ["1st", "2nd", "3rd", "FL"]);
        assert_eq!(summary.values(1), [1, 2, 0, 2]);
        let mut poles = table;
        poles.rows[0].counts[4] = 1;
        let summary = super::summary(&poles);
        assert!(summary.poles, "a pole shows the column");
        assert_eq!(summary.headings(), ["1st", "2nd", "3rd", "Pole", "FL"]);
        assert_eq!(summary.values(poles.rows[0].driver)[3], 1);
    }
}
