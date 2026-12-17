//! The Seasons screen: seasons in progress and finished with their standings
//! and calendar, continuing, duplicating or deleting one, and the way into
//! season setup.
use super::*;
use reverserally_core::seasons::SavedSeason;

const LIST_X: f32 = 35.;
const LIST_WIDTH: f32 = 380.;
const LIST_Y: f32 = 82.;
/// List lines, headings included, drawn above the buttons; the rest scroll.
const LIST_LINES: usize = 14;
const LINE_PITCH: f32 = 36.;
const SCROLLBAR: f32 = 8.;
const DETAIL_X: f32 = 450.;
const CALENDAR_X: f32 = 770.;
/// Standings and calendar lines that fit above the buttons.
const LINES: usize = 14;

pub struct Entry {
    pub path: PathBuf,
    /// The season, or why it cannot be read.
    pub season: std::result::Result<SavedSeason, String>,
}

impl Entry {
    fn title(&self) -> String {
        match &self.season {
            Ok(season) => season.title(&self.path),
            Err(_) => self
                .path
                .file_stem()
                .unwrap_or_default()
                .to_string_lossy()
                .into(),
        }
    }
    fn finished(&self) -> bool {
        self.season
            .as_ref()
            .is_ok_and(|season| season.next_race().is_none())
    }
}

#[derive(Default)]
pub struct Hub {
    pub entries: Vec<Entry>,
    pub cursor: usize,
    /// The first list line drawn.
    scroll: usize,
    /// Delete waits for a second press.
    confirm_delete: bool,
    notice: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Edit {
    Select(usize),
    /// Page Up and Page Down.
    Page(i32),
    /// Start the selected season's next round.
    Continue,
    Delete,
    /// Season setup with an empty calendar.
    New,
    /// Season setup with the selected season's calendar, drivers and rules.
    Duplicate,
}

/// One line of the list: a group heading, a note or a season.
#[derive(Clone, Copy, PartialEq)]
enum Line {
    Heading(&'static str),
    Note(&'static str),
    Entry(usize),
}

/// Seasons in progress, then finished ones under their own heading.
fn lines(hub: &Hub) -> Vec<Line> {
    let split = hub
        .entries
        .iter()
        .position(Entry::finished)
        .unwrap_or(hub.entries.len());
    let mut lines = vec![Line::Heading("In progress")];
    if split == 0 {
        lines.push(Line::Note(if hub.entries.is_empty() {
            "No seasons yet. New sets one up."
        } else {
            "No seasons in progress."
        }));
    }
    lines.extend((0..split).map(Line::Entry));
    if split < hub.entries.len() {
        lines.push(Line::Heading("Finished"));
        lines.extend((split..hub.entries.len()).map(Line::Entry));
    }
    lines
}

fn last_scroll(hub: &Hub) -> usize {
    lines(hub).len().saturating_sub(LIST_LINES)
}

/// Scrolls the least that draws the selected season.
fn reveal(hub: &mut Hub) {
    let lines = lines(hub);
    if let Some(line) = lines.iter().position(|&l| l == Line::Entry(hub.cursor)) {
        // Keep a group heading above its first season in view.
        let top = if line > 0 && matches!(lines[line - 1], Line::Heading(_)) {
            line - 1
        } else {
            line
        };
        if top < hub.scroll {
            hub.scroll = top;
        } else if line >= hub.scroll + LIST_LINES {
            hub.scroll = line + 1 - LIST_LINES;
        }
    }
    hub.scroll = hub.scroll.min(last_scroll(hub));
}

pub fn scroll_by(menu: &mut Menu, delta: i32) {
    let hub = &mut menu.modals.seasons;
    let last = last_scroll(hub) as i64;
    hub.scroll = (hub.scroll as i64 + i64::from(delta)).clamp(0, last) as usize;
    menu.dirty = true;
}

pub fn scroll_to(menu: &mut Menu, fraction: f32) {
    let hub = &mut menu.modals.seasons;
    let next = (fraction * last_scroll(hub) as f32).round() as usize;
    if next != hub.scroll {
        hub.scroll = next;
        menu.dirty = true;
    }
}

/// Up and Down move the selection through the seasons and keep keyboard
/// focus on it.
pub fn step(menu: &mut Menu, dy: i32) {
    let len = menu.modals.seasons.entries.len();
    if len == 0 {
        return;
    }
    let next = (menu.modals.seasons.cursor as i64 + i64::from(dy)).clamp(0, len as i64 - 1);
    act(menu, Edit::Select(next as usize));
    menu.modals.row_focus = Some(RowFocus::Season(next as usize));
}

fn directory(menu: &Menu) -> Result<PathBuf> {
    Ok(reverserally_engine::paths::data_directory(
        menu.preferences
            .as_ref()
            .and_then(|a| a.data_dir.as_deref()),
    )?
    .join("seasons"))
}

fn files(directory: &std::path::Path) -> Result<Vec<PathBuf>> {
    if !directory.is_dir() {
        return Ok(Vec::new());
    }
    let mut files = fs::read_dir(directory)?
        .map(|e| e.map(|e| e.path()))
        .collect::<std::io::Result<Vec<_>>>()?;
    files.retain(|p| p.is_file() && p.extension().is_some_and(|e| e == "json"));
    // Season files are named by their start time: newest first.
    files.sort_by(|a, b| b.cmp(a));
    Ok(files)
}

/// Reads the saved seasons: unfinished ones first, then finished ones from
/// `seasons/finished`, each newest first. Keeps the selection by file.
pub fn refresh(menu: &mut Menu) {
    let selected = menu
        .modals
        .seasons
        .entries
        .get(menu.modals.seasons.cursor)
        .map(|entry| entry.path.clone());
    let listed = directory(menu).and_then(|directory| {
        let mut paths = files(&directory)?;
        paths.extend(files(&directory.join("finished"))?);
        Ok(paths)
    });
    let hub = &mut menu.modals.seasons;
    hub.confirm_delete = false;
    match listed {
        Ok(paths) => {
            hub.entries = paths
                .into_iter()
                .map(|path| Entry {
                    season: SavedSeason::read(&path).map_err(|error| format!("{error:#}")),
                    path,
                })
                .collect();
            hub.notice.clear();
        }
        Err(error) => {
            hub.entries.clear();
            hub.notice = format!("Cannot list seasons: {error:#}");
        }
    }
    // Unfinished seasons first; the sort is stable, so each group stays newest first.
    hub.entries.sort_by_key(Entry::finished);
    hub.cursor = selected
        .and_then(|path| hub.entries.iter().position(|entry| entry.path == path))
        .unwrap_or(0);
    reveal(hub);
    menu.dirty = true;
}

/// Season setup holding a saved season's calendar, drivers and rules under a
/// new name, or nothing changed on error.
fn duplicate(menu: &mut Menu, season: &SavedSeason, title: &str) -> Result<()> {
    let races = draft_races(menu, season.default_rules, &season.races)?;
    let roster = season
        .driver_ids
        .iter()
        .map(|id| {
            menu.drivers
                .iter()
                .position(|driver| driver.id == *id)
                .with_context(|| format!("Missing driver profile {id}"))
        })
        .collect::<Result<Vec<_>>>()?;
    let name = format!("{title} (copy)")
        .chars()
        .take(reverserally_core::seasons::NAME_LIMIT)
        .collect::<String>()
        .trim()
        .to_owned();
    // The season's cars, colours and ratings go back to the profiles, as a
    // template's do.
    let drivers = roster
        .iter()
        .zip(season.entries.iter().flatten())
        .map(|(&i, entry)| {
            let mut driver = menu.drivers[i].clone();
            entry.apply(&mut driver);
            (i, driver)
        })
        .collect();
    install(
        menu,
        Setup {
            races,
            defaults: season.default_rules,
            roster,
            drivers,
            name,
            rules: SeasonRules::of_season(season),
        },
    )
}

pub fn act(menu: &mut Menu, edit: Edit) {
    let hub = &mut menu.modals.seasons;
    if !matches!(edit, Edit::Delete) {
        hub.confirm_delete = false;
    }
    let len = hub.entries.len();
    match edit {
        Edit::Select(i) if i < len => {
            hub.cursor = i;
            reveal(hub);
        }
        Edit::Page(delta) if len > 0 => {
            let next = (hub.cursor as i64 + i64::from(delta) * (LIST_LINES as i64 - 2))
                .clamp(0, len as i64 - 1);
            hub.cursor = next as usize;
            reveal(hub);
        }
        Edit::Continue => {
            let Some(entry) = hub.entries.get(hub.cursor).filter(|e| !e.finished()) else {
                return;
            };
            let path = entry.path.clone();
            if let Err(error) = menu.load_season(&path) {
                menu.report_error(format!(
                    "Cannot continue season: {error:#}\n\nThe season file and current setup have been kept. Correct the problem and continue again."
                ));
            }
        }
        Edit::Delete => {
            let Some(entry) = hub.entries.get(hub.cursor) else {
                return;
            };
            let (path, title) = (entry.path.clone(), entry.title());
            if !hub.confirm_delete {
                hub.confirm_delete = true;
            } else {
                hub.confirm_delete = false;
                match fs::remove_file(&path) {
                    Ok(()) => {
                        hub.entries.remove(hub.cursor);
                        hub.cursor = hub.cursor.min(hub.entries.len().saturating_sub(1));
                        reveal(hub);
                        hub.notice = format!("Deleted '{title}'");
                    }
                    Err(error) => {
                        hub.notice = format!("Cannot delete {}: {error}", path.display());
                    }
                }
            }
        }
        Edit::New => {
            new_draft(menu);
            begin(menu);
        }
        Edit::Duplicate => {
            let Some(Entry {
                season: Ok(season),
                path,
            }) = hub.entries.get(hub.cursor)
            else {
                return;
            };
            let (season, title) = (season.clone(), season.title(path));
            match duplicate(menu, &season, &title) {
                Ok(()) => begin(menu),
                Err(error) => {
                    menu.modals.seasons.notice = format!("Cannot duplicate: {error:#}");
                }
            }
        }
        _ => {}
    }
    menu.dirty = true;
}

/// A driver's name by permanent profile ID.
fn driver_name<'a>(menu: &'a Menu, id: &str) -> &'a str {
    menu.drivers
        .iter()
        .find(|driver| driver.id == id)
        .map_or("Missing driver", |driver| driver.name.as_str())
}

fn human(menu: &Menu, id: &str) -> bool {
    menu.drivers
        .iter()
        .any(|driver| driver.id == id && driver.controller == "human")
}

/// Season standings after its completed rounds, best first.
pub fn standings(season: &SavedSeason) -> Vec<usize> {
    let rounds = season.next_race().unwrap_or(season.round_count());
    let mut order: Vec<usize> = (0..season.driver_ids.len()).collect();
    order.sort_by_key(|&driver| (season.standing_key(driver, rounds), driver));
    order
}

/// A standings line's score: points, or a rally's stage time.
fn score(season: &SavedSeason, driver: usize) -> String {
    let rounds = season.next_race().unwrap_or(season.round_count());
    if season.rally.enabled {
        let (dnfs, ticks) = season.stage_total(driver, rounds);
        match dnfs {
            0 => reverserally_core::race::format_ticks(ticks),
            n => format!("{} +{n} DNF", reverserally_core::race::format_ticks(ticks)),
        }
    } else {
        let (.., points) = season.standing_key(driver, rounds);
        format!("{} pts", -points)
    }
}

/// The best placed human's position, as "P2".
fn position(menu: &Menu, season: &SavedSeason) -> Option<String> {
    standings(season)
        .iter()
        .position(|&driver| human(menu, &season.driver_ids[driver]))
        .map(|place| format!("P{}", place + 1))
}

fn track_name(path: &std::path::Path) -> String {
    path.file_stem()
        .unwrap_or_default()
        .to_string_lossy()
        .into()
}

/// The catalog's name for a saved track, or its file name.
fn round_track(menu: &Menu, path: &std::path::Path) -> String {
    menu.catalog
        .tracks
        .iter()
        .find(|track| track.path == path)
        .map_or_else(|| track_name(path), |track| track.name.clone())
}

pub fn draw(v: &mut setup::View<'_, '_, '_>, menu: &Menu) {
    let hub = &menu.modals.seasons;
    let lines = lines(hub);
    let first = hub.scroll.min(last_scroll(hub));
    let list = [
        LIST_X,
        LIST_Y,
        LIST_WIDTH + 12.,
        LIST_LINES as f32 * LINE_PITCH,
    ];
    track_grid::scroll_area(v.commands, v.root, list, track_grid::Scroll::Seasons);
    track_grid::scrollbar(
        v.commands,
        v.root,
        [LIST_X + LIST_WIDTH + 4., LIST_Y, SCROLLBAR, list[3]],
        first as f32,
        LIST_LINES as f32,
        lines.len() as f32,
        track_grid::Scroll::Seasons,
    );
    for (row, line) in lines.iter().skip(first).take(LIST_LINES).enumerate() {
        let y = LIST_Y + row as f32 * LINE_PITCH;
        let i = match *line {
            Line::Heading(title) => {
                v.text(title, LIST_X, y + 4., 22., BLUE);
                continue;
            }
            Line::Note(text) => {
                v.text(text, LIST_X, y + 8., 15., MUTED);
                continue;
            }
            Line::Entry(i) => i,
        };
        let entry = &hub.entries[i];
        let (row, _) = v.target(
            [LIST_X, y, LIST_WIDTH, 34.],
            Action::Season(Edit::Select(i)),
        );
        let selected = i == hub.cursor;
        v.commands
            .entity(row)
            .insert(BackgroundColor(if selected { BLUE } else { PAPER }));
        let (progress, place) = match &entry.season {
            Ok(season) => (
                match season.next_race() {
                    Some(next) => format!("Rd {}/{}", next + 1, season.round_count()),
                    None => "Done".into(),
                },
                position(menu, season).unwrap_or_default(),
            ),
            Err(_) => ("Unreadable".into(), String::new()),
        };
        let ink = if selected {
            PAPER
        } else if entry.season.is_err() {
            RED
        } else {
            INK
        };
        label(
            v.commands,
            row,
            entry.title().chars().take(24).collect::<String>(),
            10.,
            8.,
            15.,
            ink,
        );
        label(v.commands, row, progress, 236., 9., 13., ink);
        label(v.commands, row, place, 332., 9., 13., ink);
    }
    v.control(
        "New",
        [LIST_X, 620., 185., 38.],
        Some(Action::Season(Edit::New)),
    );
    if let Some(entry) = hub.entries.get(hub.cursor) {
        details(v, menu, entry);
        v.control(
            if hub.confirm_delete {
                "Confirm delete"
            } else {
                "Delete"
            },
            [DETAIL_X, 620., 195., 38.],
            Some(Action::Season(Edit::Delete)),
        );
        v.control(
            "Duplicate",
            [DETAIL_X + 205., 620., 160., 38.],
            entry
                .season
                .is_ok()
                .then_some(Action::Season(Edit::Duplicate)),
        );
        v.control(
            "Continue",
            [DETAIL_X + 375., 620., 180., 38.],
            (entry.season.is_ok() && !entry.finished()).then_some(Action::Season(Edit::Continue)),
        );
    }
    if !hub.notice.is_empty() {
        v.text(
            hub.notice.chars().take(70).collect::<String>(),
            DETAIL_X,
            668.,
            13.,
            RED,
        );
    }
}

fn details(v: &mut setup::View<'_, '_, '_>, menu: &Menu, entry: &Entry) {
    v.text(
        entry.title().chars().take(40).collect::<String>(),
        DETAIL_X,
        80.,
        24.,
        INK,
    );
    let season = match &entry.season {
        Ok(season) => season,
        Err(error) => {
            v.text("This season cannot be read:", DETAIL_X, 122., 15., RED);
            let error: Vec<char> = error.chars().collect();
            for (row, line) in error.chunks(64).take(8).enumerate() {
                v.text(
                    line.iter().collect::<String>(),
                    DETAIL_X,
                    148. + row as f32 * 22.,
                    14.,
                    INK,
                );
            }
            return;
        }
    };
    let mut facts = Vec::new();
    if let Some(date) = reverserally_core::seasons::started(&entry.path) {
        facts.push(format!("Started {date}"));
    }
    facts.push(format!("{} drivers", season.driver_ids.len()));
    facts.push(if season.rally.enabled {
        format!("{} stages", season.round_count())
    } else {
        format!("{} rounds", season.round_count())
    });
    v.text(facts.join(" | "), DETAIL_X, 114., 14., MUTED);
    let order = standings(season);
    match season.next_race() {
        Some(next) => {
            v.text("NEXT ROUND", DETAIL_X, 144., 13., MUTED);
            v.text(
                format!("{}. {}", next + 1, round_track(menu, season.track(next)))
                    .chars()
                    .take(52)
                    .collect::<String>(),
                DETAIL_X,
                162.,
                16.,
                INK,
            );
            v.text(
                summary_line(season.rules(next), season.rally.enabled),
                DETAIL_X,
                186.,
                14.,
                INK,
            );
        }
        None => {
            v.text("COMPLETE", DETAIL_X, 144., 13., MUTED);
            if let Some(&champion) = order.first() {
                v.text(
                    format!(
                        "Champion: {}",
                        driver_name(menu, &season.driver_ids[champion])
                    ),
                    DETAIL_X,
                    162.,
                    16.,
                    INK,
                );
            }
        }
    }
    let done = season.next_race().unwrap_or(season.round_count());
    v.text(
        if done == 0 {
            "STANDINGS".into()
        } else if season.next_race().is_none() {
            "FINAL STANDINGS".into()
        } else {
            format!("STANDINGS AFTER ROUND {done}")
        },
        DETAIL_X,
        222.,
        13.,
        MUTED,
    );
    for (place, &driver) in order.iter().take(LINES).enumerate() {
        let y = 244. + place as f32 * 24.;
        let id = &season.driver_ids[driver];
        let color = if human(menu, id) { BLUE } else { INK };
        v.text(format!("{}", place + 1), DETAIL_X, y, 14., color);
        v.text(
            driver_name(menu, id).chars().take(18).collect::<String>(),
            DETAIL_X + 30.,
            y,
            14.,
            color,
        );
        if done > 0 {
            v.text(score(season, driver), DETAIL_X + 196., y, 14., color);
        }
    }
    v.text("CALENDAR", CALENDAR_X, 222., 13., MUTED);
    // Keep the next round in view on long calendars.
    let first = season
        .next_race()
        .unwrap_or(season.round_count())
        .saturating_sub(LINES / 2)
        .min(season.round_count().saturating_sub(LINES));
    for (round, race) in season.races.iter().enumerate().skip(first).take(LINES) {
        let y = 244. + (round - first) as f32 * 24.;
        let next = season.next_race() == Some(round);
        let winner = season.results[round]
            .as_ref()
            .and_then(|result| result.classified().first().copied())
            .map(|driver| {
                let id = &season.driver_ids[driver];
                menu.drivers
                    .iter()
                    .find(|d| &d.id == id)
                    .map_or("?".to_owned(), |d| d.short_name.clone())
            });
        let color = if next {
            BLUE
        } else if winner.is_some() {
            MUTED
        } else {
            INK
        };
        v.text(format!("{}", round + 1), CALENDAR_X, y, 14., color);
        v.text(
            round_track(menu, &race.track)
                .chars()
                .take(15)
                .collect::<String>(),
            CALENDAR_X + 30.,
            y,
            14.,
            color,
        );
        v.text(
            winner.unwrap_or_else(|| if next { "Next".into() } else { String::new() }),
            CALENDAR_X + 168.,
            y,
            14.,
            color,
        );
    }
}

/// The Seasons screen as cards: New, then the seasons in progress and the
/// finished ones, with the selected season's standings and actions.
pub fn draw_touch(ui: &mut reverserally_core::touch_ui::Ui, root: Entity, menu: &Menu) {
    use reverserally_core::touch_ui::{self as skin, Tone};
    let hub = &menu.modals.seasons;
    let (body, footer) = ui.screen(root, "Seasons", "", Some(Action::Back));
    crate::menu::touch::scroll(ui.commands, body, "seasons");
    ui.choice(
        body,
        "New",
        "Choose your tracks, drivers and race rules.",
        Some(Action::Season(Edit::New)),
        false,
    );
    for line in lines(hub) {
        let i = match line {
            Line::Heading(title) => {
                ui.title(body, title);
                continue;
            }
            Line::Note(text) => {
                ui.note(body, text);
                continue;
            }
            Line::Entry(i) => i,
        };
        let entry = &hub.entries[i];
        let detail = match &entry.season {
            Ok(season) => {
                let progress = match season.next_race() {
                    Some(next) => format!("Round {} of {}", next + 1, season.round_count()),
                    None => "Complete".into(),
                };
                match position(menu, season) {
                    Some(place) => format!("{progress}, {place}"),
                    None => progress,
                }
            }
            Err(_) => "Cannot be read".into(),
        };
        ui.choice(
            body,
            &entry.title(),
            &detail,
            Some(Action::Season(Edit::Select(i))),
            i == hub.cursor,
        );
        if i != hub.cursor {
            continue;
        }
        let card = ui.card(body);
        match &entry.season {
            Ok(season) => touch_details(ui, card, menu, entry, season),
            Err(error) => {
                ui.text(card, "This season cannot be read:", 17., skin::DANGER);
                ui.note(card, error.as_str());
            }
        }
    }
    if !hub.notice.is_empty() {
        ui.text(body, &hub.notice, 17., skin::MUTED);
    }
    let selected = hub.entries.get(hub.cursor);
    ui.button(
        footer,
        if hub.confirm_delete {
            "Confirm delete"
        } else {
            "Delete"
        },
        selected.map(|_| Action::Season(Edit::Delete)),
        Tone::Danger,
    );
    let spacer = ui.column(footer, 0.);
    ui.grow(spacer);
    ui.button(
        footer,
        "Duplicate",
        selected
            .filter(|entry| entry.season.is_ok())
            .map(|_| Action::Season(Edit::Duplicate)),
        Tone::Secondary,
    );
    ui.button(
        footer,
        "Continue",
        selected
            .filter(|entry| entry.season.is_ok() && !entry.finished())
            .map(|_| Action::Season(Edit::Continue)),
        Tone::Primary,
    );
}

/// The selected season's facts, next round or champion, standings and
/// calendar, as the desktop detail panel shows them.
fn touch_details(
    ui: &mut reverserally_core::touch_ui::Ui,
    card: Entity,
    menu: &Menu,
    entry: &Entry,
    season: &SavedSeason,
) {
    use reverserally_core::touch_ui as skin;
    let mut facts = Vec::new();
    if let Some(date) = reverserally_core::seasons::started(&entry.path) {
        facts.push(format!("Started {date}"));
    }
    facts.push(format!("{} drivers", season.driver_ids.len()));
    facts.push(if season.rally.enabled {
        format!("{} stages", season.round_count())
    } else {
        format!("{} rounds", season.round_count())
    });
    ui.note(card, facts.join(" · "));
    let order = standings(season);
    match season.next_race() {
        Some(next) => {
            ui.text(
                card,
                format!(
                    "Next: {}. {}",
                    next + 1,
                    round_track(menu, season.track(next))
                ),
                18.,
                skin::TEXT,
            );
            ui.note(card, summary_line(season.rules(next), season.rally.enabled));
        }
        None => {
            if let Some(&champion) = order.first() {
                ui.text(
                    card,
                    format!(
                        "Champion: {}",
                        driver_name(menu, &season.driver_ids[champion])
                    ),
                    18.,
                    skin::ACCENT,
                );
            }
        }
    }
    let done = season.next_race().unwrap_or(season.round_count());
    ui.title(
        card,
        if done == 0 {
            "Standings".into()
        } else if season.next_race().is_none() {
            "Final standings".into()
        } else {
            format!("Standings after round {done}")
        },
    );
    for (place, &driver) in order.iter().take(LINES).enumerate() {
        let id = &season.driver_ids[driver];
        let row = ui.row(card, 12.);
        let color = if human(menu, id) {
            skin::ACCENT
        } else {
            skin::TEXT
        };
        let name = ui.text(
            row,
            format!("{}. {}", place + 1, driver_name(menu, id)),
            17.,
            color,
        );
        ui.grow(name);
        // Before the first round every score is zero.
        if done > 0 {
            ui.text(row, score(season, driver), 17., color);
        }
    }
    ui.title(card, "Calendar");
    // Keep the next round in view on long calendars.
    let first = done
        .saturating_sub(LINES / 2)
        .min(season.round_count().saturating_sub(LINES));
    for (round, race) in season.races.iter().enumerate().skip(first).take(LINES) {
        let next = season.next_race() == Some(round);
        let winner = season.results[round]
            .as_ref()
            .and_then(|result| result.classified().first().copied())
            .map(|driver| driver_name(menu, &season.driver_ids[driver]).to_owned());
        let row = ui.row(card, 12.);
        let color = if next {
            skin::ACCENT
        } else if winner.is_some() {
            skin::MUTED
        } else {
            skin::TEXT
        };
        let track = ui.text(
            row,
            format!("{}. {}", round + 1, round_track(menu, &race.track)),
            17.,
            color,
        );
        ui.grow(track);
        ui.text(
            row,
            winner.unwrap_or_else(|| if next { "Next".into() } else { String::new() }),
            17.,
            color,
        );
    }
}
