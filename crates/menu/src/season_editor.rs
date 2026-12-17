//! Season setup's calendar: the rounds in order with their rules, the All
//! rounds rules they follow and the season name, plus configuration-only
//! templates that race setup's Save and Load share.
use super::*;
#[path = "season_editor/hub.rs"]
pub mod hub;
#[path = "season_editor/race_setups.rs"]
pub mod race_setups;
#[path = "season_editor/touch.rs"]
pub mod touch;
use crate::options::RACE;
use reverserally_core::seasons::RoundRules;
use reverserally_core::seasons::template::{RaceSetup, Template};
use reverserally_engine::{physics::scenery_penalty::SceneryPenalty, settings::StartingOrder};

/// Calendar rounds drawn below the All rounds row; the rest scroll.
pub const ROWS: usize = 15;
/// The most rounds a season holds.
pub const MAX_ROUNDS: usize = 1024;
const DEFAULT_NAME: &str = "My season";

#[derive(Clone, PartialEq)]
pub struct Race {
    pub track: usize,
    pub rules: RoundRules,
    /// Keeps its own rules instead of following All rounds.
    pub custom: bool,
}

/// The Calendar tab's selection, scroll and name typing. The rounds, the
/// All rounds rules and the name are the season draft in `Modals`.
#[derive(Default)]
pub struct Calendar {
    /// The round the rule editor shows; None shows All rounds.
    pub selected: Option<usize>,
    /// The first round drawn.
    pub scroll: usize,
    pub typing: bool,
}

/// The season setup as it was when setup opened, to tell whether leaving
/// discards anything.
#[derive(PartialEq)]
pub struct Snapshot {
    races: Vec<Race>,
    defaults: Option<RoundRules>,
    name: String,
    roster: Vec<usize>,
}

impl Snapshot {
    fn of(menu: &Menu) -> Self {
        Self {
            races: races(menu).to_vec(),
            defaults: menu.modals.season_defaults,
            name: menu.modals.season_name.clone(),
            roster: menu.roster.clone(),
        }
    }
}

/// A rule edit's target: a round, or All rounds when None.
pub type Round = Option<usize>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Edit {
    Select(Round),
    Reset(usize),
    Duplicate(usize),
    Remove(usize),
    Move(usize, i32),
    Name,
    /// Race or rally season.
    Format,
    RaceUnit(Round),
    RaceLength(Round, i32),
    QualiUnit(Round),
    QualiLength(Round, i32),
    QualiPenalty(Round),
    QualiStart(Round),
    /// One step of a starting time or weather setting, named by its race
    /// setup pointer as in `CONDITIONS`.
    Condition(Round, &'static str, i32),
    Reverse(Round),
    /// Standing or rolling race start.
    RaceStart(Round),
    /// Leave season setup after all, losing the calendar.
    Discard,
    KeepEditing,
}

/// The season-wide rules a template or a saved season carries: all but
/// the rounds and the drivers.
struct SeasonRules {
    points: reverserally_engine::settings::Points,
    starting_order: StartingOrder,
    consumables: reverserally_engine::physics::world::Settings,
    extended_starting_grid: bool,
    /// None keeps race setup's choice, for files saved before the rule.
    missed_checkpoints: Option<reverserally_engine::settings::MissedCheckpoints>,
    /// None keeps race setup's choice, for templates saved before the rule.
    driver_form: Option<reverserally_engine::settings::DriverForm>,
    /// None keeps race setup's choice, for templates saved before the rule.
    blue_flags: Option<bool>,
    rally: reverserally_engine::settings::RallySettings,
    extended_grid_wave_time: reverserally_engine::physics::start_grid::WaveChoice,
    /// Race setup's AI, rewind and recovery choices; None keeps race
    /// setup's, for files saved before they were kept.
    choices: Option<reverserally_core::seasons::RaceChoices>,
    palette: Option<PathBuf>,
    seed: Option<u32>,
    no_scenery: bool,
}

impl SeasonRules {
    fn of_template(template: &Template) -> Self {
        Self {
            points: template.points,
            starting_order: template.starting_order,
            consumables: template.consumables,
            extended_starting_grid: template.extended_starting_grid,
            missed_checkpoints: template.missed_checkpoints,
            driver_form: template.driver_form,
            blue_flags: template.blue_flags,
            rally: template.rally,
            extended_grid_wave_time: template.extended_grid_wave_time,
            choices: template.race_setup.map(RaceSetup::choices),
            palette: template.palette.clone(),
            seed: template.seed,
            no_scenery: template.no_scenery,
        }
    }

    fn of_season(season: &reverserally_core::seasons::SavedSeason) -> Self {
        Self {
            points: season.points,
            starting_order: season.starting_order,
            consumables: season.consumables,
            extended_starting_grid: season.extended_starting_grid,
            missed_checkpoints: season.missed_checkpoints,
            driver_form: Some(season.driver_form),
            blue_flags: Some(season.blue_flags),
            rally: season.rally,
            extended_grid_wave_time: season.extended_grid_wave_time,
            choices: season.race_setup,
            palette: season.palette.clone(),
            seed: season.seed,
            no_scenery: season.no_scenery,
        }
    }

    /// The race rules, as race setup's own Load restores them.
    fn apply_rules(&self, args: &mut Args) {
        let preferences = &mut args.preferences;
        preferences.points = self.points;
        preferences.consumables = self.consumables;
        let game = &mut preferences.game;
        game.starting_order = self.starting_order;
        game.extended_starting_grid = self.extended_starting_grid;
        if let Some(rule) = self.missed_checkpoints {
            game.missed_checkpoints = rule;
        }
        if let Some(form) = self.driver_form {
            game.driver_form = form;
        }
        if let Some(blue_flags) = self.blue_flags {
            game.blue_flags = blue_flags;
        }
        game.rally = self.rally;
        game.extended_grid_wave_time = self.extended_grid_wave_time;
        if let Some(choices) = self.choices {
            choices.apply(game);
        }
    }

    /// The race rules with the palette, seed and scenery a season launches
    /// with.
    fn apply(&self, args: &mut Args) {
        self.apply_rules(args);
        args.palette = self.palette.clone();
        args.seed = self.seed;
        args.no_scenery = self.no_scenery;
    }
}

/// The draft's rounds as a season or template keeps them: each track, with
/// its own rules where it has them.
pub fn saved_races(menu: &Menu) -> Result<Vec<reverserally_core::seasons::Race>> {
    races(menu)
        .iter()
        .map(|race| {
            Ok(reverserally_core::seasons::Race {
                track: std::path::absolute(&menu.catalog.tracks[race.track].path)?,
                rules: race.custom.then_some(race.rules),
            })
        })
        .collect()
}

/// A season's or template's rounds as draft rounds, or an error naming the
/// first track the catalog lacks.
fn draft_races(
    menu: &Menu,
    defaults: RoundRules,
    races: &[reverserally_core::seasons::Race],
) -> Result<Vec<Race>> {
    races
        .iter()
        .map(|race| {
            Ok(Race {
                track: catalog_track(menu, &race.track)?,
                rules: race.rules.unwrap_or(defaults),
                custom: race.rules.is_some(),
            })
        })
        .collect()
}

/// The supported catalog track at a template's or saved season's path.
fn catalog_track(menu: &Menu, path: &std::path::Path) -> Result<usize> {
    menu.catalog
        .tracks
        .iter()
        .position(|track| {
            track.error.is_none()
                && (track.path == path
                    || std::path::absolute(&track.path).is_ok_and(|track| track == path))
        })
        .with_context(|| format!("Missing or unsupported track {}", path.display()))
}

/// The rule fields of race setup settings, to save as race setup edits.
fn rule_fields(args: &Args) -> Result<Vec<(&'static str, serde_json::Value)>> {
    let document = serde_json::to_value(&args.preferences)?;
    crate::options::RACE
        .iter()
        .map(|field| field.pointer)
        .chain([
            "/game/qualifying",
            "/game/reverse_track",
            "/game/rally",
            "/points",
        ])
        .map(|pointer| {
            document
                .pointer(pointer)
                .map(|value| (pointer, value.clone()))
                .with_context(|| format!("Unknown settings field {pointer}"))
        })
        .collect()
}

/// A whole season setup from a template or a saved season.
struct Setup {
    races: Vec<Race>,
    defaults: RoundRules,
    roster: Vec<usize>,
    /// Profile edits a template brings with its drivers.
    drivers: Vec<(usize, Driver)>,
    name: String,
    rules: SeasonRules,
}

/// Replaces the season draft with `setup` and saves its rules as race
/// setup edits, or changes nothing on error. Every round races All rounds'
/// slipstream and object style.
fn install(menu: &mut Menu, setup: Setup) -> Result<()> {
    if let Some(palette) = &setup.rules.palette {
        ensure!(palette.is_file(), "Missing palette {}", palette.display());
    }
    let mut args = menu
        .preferences
        .clone()
        .context("Season setup requires preferences")?;
    setup.rules.apply(&mut args);
    args.preferences.game.slipstream = setup.defaults.slipstream;
    args.preferences.game.force_object_style = setup.defaults.force_object_style;
    let fields = rule_fields(&args)?;
    if let Some(file) = args.settings_file.clone() {
        menu.queue_race_edit(file, fields);
    }
    for (i, driver) in setup.drivers {
        menu.edit_driver(i, driver);
    }
    menu.preferences = Some(args);
    menu.roster = setup.roster;
    menu.roster_row = 0;
    menu.modals.season_races = Some(setup.races);
    menu.modals.season_defaults = Some(setup.defaults);
    menu.modals.season_name = setup.name;
    menu.modals.season_calendar = Calendar::default();
    follow_preferences(menu);
    sync_tracks(menu);
    Ok(())
}

/// Round rules as race setup choices. GR2 AI planning stays with the caller:
/// race setup keeps it as a machine preference.
fn apply_round_rules(args: &mut Args, r: RoundRules) {
    let game = &mut args.preferences.game;
    game.force_object_style = r.force_object_style;
    game.slipstream = r.slipstream;
    game.use_track_time = r.use_track_time;
    game.use_track_weather = r.use_track_weather;
    game.weather = r.weather;
    game.lighting = r.lighting;
    game.qualifying = r.qualifying;
    game.reverse_track = r.reverse_track;
    game.rolling_start = r.rolling_start;
    args.reverse_track = r.reverse_track;
}

fn rule_distance(r: RoundRules) -> RaceDistance {
    if r.laps > 0 {
        RaceDistance::Laps
    } else if r.minutes.is_some() {
        RaceDistance::Minutes
    } else {
        RaceDistance::Kilometers
    }
}

/// The season draft: All rounds, each round with its own rules where it
/// has them, the roster and the season-wide race setup rules.
pub(crate) fn capture_template(menu: &Menu, name: &str) -> Result<Template> {
    validate_roster(menu)?;
    let args = menu
        .preferences
        .as_ref()
        .context("Season setup requires preferences")?;
    Template::new(
        name,
        all_rounds(menu),
        saved_races(menu)?,
        menu.roster.iter().map(|&i| &menu.drivers[i]),
        args,
        RaceSetup::capture(&args.preferences.game, false, false),
    )
}

fn resolved_drivers(menu: &Menu, template: &Template) -> Result<(Vec<Driver>, Vec<usize>)> {
    let mut drivers = menu.drivers.clone();
    let mut roster = Vec::new();
    for saved in &template.drivers {
        let i = drivers
            .iter()
            .position(|d| d.id == saved.id)
            .with_context(|| format!("Missing driver profile {} ({})", saved.name, saved.id))?;
        drivers[i] = saved.apply(&drivers[i]);
        drivers[i].validate()?;
        ensure!(
            saved.car.is_file()
                && menu.catalog.cars.iter().any(|car| car.path == saved.car
                    && car.index == saved.car_index
                    && car.error.is_none()),
            "Missing or unsupported car for {}",
            saved.name
        );
        roster.push(i);
    }
    let mut names = std::collections::HashSet::new();
    ensure!(
        drivers
            .iter()
            .all(|driver| names.insert(driver.name.to_lowercase())),
        "Template names conflict with existing profiles"
    );
    profiles::validate_human_keys(
        roster.iter().map(|&i| &drivers[i]),
        menu.preferences
            .as_ref()
            .is_some_and(|a| a.preferences.game.recovery),
    )?;
    Ok((drivers, roster))
}

pub fn defaults(menu: &Menu) -> RoundRules {
    let length = menu.race_length().max(1);
    RoundRules {
        slipstream: menu
            .preferences
            .as_ref()
            .map_or_default(|a| a.preferences.game.slipstream),
        force_object_style: menu
            .preferences
            .as_ref()
            .map_or_default(|a| a.preferences.game.force_object_style),
        gr2_ai_planning: menu
            .preferences
            .as_ref()
            .map_or_default(|a| a.preferences.game.gr2_ai_planning),
        use_track_time: menu
            .preferences
            .as_ref()
            .is_none_or(|a| a.preferences.game.use_track_time),
        use_track_weather: menu
            .preferences
            .as_ref()
            .is_none_or(|a| a.preferences.game.use_track_weather),
        weather: menu
            .preferences
            .as_ref()
            .map_or_default(|a| a.preferences.game.weather),
        laps: if menu.distance == RaceDistance::Laps {
            length
        } else {
            0
        },
        minutes: (menu.distance == RaceDistance::Minutes).then_some(length),
        kilometers: (menu.distance == RaceDistance::Kilometers).then_some(length),
        qualifying: menu.qualifying(),
        lighting: menu
            .preferences
            .as_ref()
            .map_or_default(|a| a.preferences.game.lighting),
        reverse_track: menu
            .preferences
            .as_ref()
            .is_some_and(|a| a.preferences.game.reverse_track),
        rolling_start: menu
            .preferences
            .as_ref()
            .is_some_and(|a| a.preferences.game.rolling_start),
    }
}

/// Gives season mode a draft: the selected tracks become rounds following
/// All rounds, which start from the race setup choices.
pub fn ensure_draft(menu: &mut Menu) {
    let rules = match menu.modals.season_defaults {
        Some(rules) => rules,
        None => *menu.modals.season_defaults.insert(defaults(menu)),
    };
    let tracks = &menu.selected_tracks;
    let races = menu.modals.season_races.get_or_insert_with(|| {
        tracks
            .iter()
            .map(|&track| Race {
                track,
                rules,
                custom: false,
            })
            .collect()
    });
    let len = races.len();
    if menu.modals.season_name.trim().is_empty() {
        menu.modals.season_name = DEFAULT_NAME.into();
    }
    let calendar = &mut menu.modals.season_calendar;
    calendar.selected = calendar.selected.filter(|&i| i < len);
    calendar.scroll = calendar.scroll.min(len.saturating_sub(ROWS));
}

/// Opens season setup with the draft as it stands; leaving asks before
/// discarding changes made from here.
pub fn begin(menu: &mut Menu) {
    ensure_draft(menu);
    menu.modals.season_snapshot = Some(Snapshot::of(menu));
    setup::navigate(menu, setup::Screen::Race);
}

/// Back from season setup: straight to Seasons when nothing changed,
/// otherwise after confirming the discard.
pub fn leave(menu: &mut Menu) {
    menu.modals.season_calendar.typing = false;
    if menu
        .modals
        .season_snapshot
        .as_ref()
        .is_some_and(|snapshot| *snapshot == Snapshot::of(menu))
    {
        discard(menu);
    } else {
        menu.modals.season_discard = true;
        menu.dirty = true;
    }
}

/// Drops the season setup and returns to Seasons. The roster stays.
fn discard(menu: &mut Menu) {
    menu.modals.season_discard = false;
    menu.modals.season_snapshot = None;
    new_draft(menu);
    setup::navigate(menu, setup::Screen::Seasons);
}

/// A started season is saved, so its setup has nothing left to lose: the
/// round returns to Seasons and leaving setup later asks nothing.
pub fn started(menu: &mut Menu) {
    menu.modals.season_snapshot = Some(Snapshot::of(menu));
    menu.screen = setup::Screen::Seasons;
    menu.dirty = true;
}

/// Scrolls the least that draws `round`.
fn reveal(menu: &mut Menu, round: usize) {
    let len = races(menu).len();
    let calendar = &mut menu.modals.season_calendar;
    if round < calendar.scroll {
        calendar.scroll = round;
    } else if round >= calendar.scroll + ROWS {
        calendar.scroll = round + 1 - ROWS;
    }
    calendar.scroll = calendar.scroll.min(len.saturating_sub(ROWS));
}

pub fn scroll_by(menu: &mut Menu, delta: i32) {
    let last = races(menu).len().saturating_sub(ROWS);
    let calendar = &mut menu.modals.season_calendar;
    calendar.scroll = (calendar.scroll as i64 + i64::from(delta)).clamp(0, last as i64) as usize;
    menu.dirty = true;
}

/// Scrolls so the round at `fraction` of the list sits in view, for the
/// scrollbar.
pub fn scroll_to(menu: &mut Menu, fraction: f32) {
    let last = races(menu).len().saturating_sub(ROWS);
    let next = (fraction * last as f32).round() as usize;
    if next != menu.modals.season_calendar.scroll {
        menu.modals.season_calendar.scroll = next;
        menu.dirty = true;
    }
}

/// Up and Down move the selection from All rounds through the rounds and
/// keep keyboard focus on it.
pub fn step(menu: &mut Menu, dy: i32) {
    let len = races(menu).len() as i64;
    let current = menu
        .modals
        .season_calendar
        .selected
        .map_or(-1, |i| i as i64);
    let next = (current + i64::from(dy)).clamp(-1, len - 1);
    let round = usize::try_from(next).ok();
    act(menu, Edit::Select(round));
    menu.modals.row_focus = Some(RowFocus::Calendar(round));
}

/// Keyboard focus to restore on a list row after it scrolls.
#[derive(Clone, Copy)]
pub enum RowFocus {
    Calendar(Round),
    Season(usize),
}

impl RowFocus {
    pub fn matches(self, action: Action) -> bool {
        match (self, action) {
            (Self::Calendar(round), Action::EditSeason(Edit::Select(other))) => round == other,
            (Self::Season(i), Action::Season(hub::Edit::Select(j))) => i == j,
            _ => false,
        }
    }
}

/// An empty calendar whose All rounds follow the current race setup
/// choices. The roster stays: seasons usually keep their drivers.
pub fn new_draft(menu: &mut Menu) {
    menu.selected_tracks.clear();
    menu.modals.season_races = None;
    menu.modals.season_defaults = None;
    menu.modals.season_name.clear();
    menu.modals.season_calendar = Calendar::default();
    menu.modals.season_discard = false;
    ensure_draft(menu);
}

fn races(menu: &Menu) -> &[Race] {
    menu.modals.season_races.as_deref().unwrap_or_default()
}

fn all_rounds(menu: &Menu) -> RoundRules {
    menu.modals
        .season_defaults
        .unwrap_or_else(|| defaults(menu))
}

/// The selected tracks follow the calendar, repeats included.
fn sync_tracks(menu: &mut Menu) {
    menu.selected_tracks = races(menu).iter().map(|race| race.track).collect();
}

/// The season name to store, or None to show the start date instead.
pub fn chosen_name(menu: &Menu) -> Option<String> {
    let name = menu.modals.season_name.trim();
    reverserally_core::seasons::valid_name(name).then(|| name.to_owned())
}

fn validate_roster(menu: &Menu) -> Result<()> {
    ensure!(
        (1..=menu.driver_limit()).contains(&menu.roster.len()),
        "Choose at least one driver within the season roster limit"
    );
    profiles::validate_collection(&menu.drivers)?;
    profiles::validate_human_keys(
        menu.roster.iter().map(|&i| &menu.drivers[i]),
        menu.preferences
            .as_ref()
            .is_some_and(|a| a.preferences.game.recovery),
    )
}

/// Applies a rule edit to one round, or to All rounds and every round that
/// follows them. A round whose rules come back to All rounds follows them
/// again.
fn change(menu: &mut Menu, round: Round, edit: impl FnOnce(&mut RoundRules)) {
    let mut defaults = all_rounds(menu);
    let races = menu.modals.season_races.get_or_insert_with(Vec::new);
    match round {
        None => {
            edit(&mut defaults);
            for race in races.iter_mut().filter(|race| !race.custom) {
                race.rules = defaults;
            }
            menu.modals.season_defaults = Some(defaults);
        }
        Some(i) => {
            if let Some(race) = races.get_mut(i) {
                edit(&mut race.rules);
                race.custom = race.rules != defaults;
            }
        }
    }
}

/// Rally stages race laps without qualifying.
fn rally_rules(rules: &mut RoundRules) {
    if rules.laps == 0 {
        rules.laps = rules
            .minutes
            .take()
            .or(rules.kilometers.take())
            .unwrap_or(1)
            .max(1);
    }
    rules.minutes = None;
    rules.kilometers = None;
    rules.rolling_start = false;
    match rules.qualifying.distance {
        QualifyingDistance::Laps => rules.qualifying.laps = 0,
        QualifyingDistance::Minutes => rules.qualifying.minutes = 0,
    }
}

/// Checks the calendar before Start and gives race setup the first round's
/// distance; each round's own rules apply when it loads.
pub fn prepare_start(menu: &mut Menu) -> Result<()> {
    ensure_draft(menu);
    follow_preferences(menu);
    sync_tracks(menu);
    let races = races(menu);
    ensure!(
        (2..=MAX_ROUNDS).contains(&races.len()),
        "A season needs at least two rounds"
    );
    let rally = menu.rally();
    for (i, race) in races.iter().enumerate() {
        race.rules
            .validate()
            .with_context(|| format!("Round {}", i + 1))?;
        ensure!(
            !rally
                || (race.rules.laps > 0
                    && race.rules.minutes.is_none()
                    && race.rules.kilometers.is_none()
                    && !race.rules.qualifying.enabled()),
            "Round {}: rally stages race laps without qualifying",
            i + 1
        );
    }
    let first = races[0].rules;
    menu.distance = rule_distance(first);
    match menu.distance {
        RaceDistance::Laps => menu.laps = first.laps,
        RaceDistance::Minutes => menu.minutes = first.minutes.unwrap_or(1),
        RaceDistance::Kilometers => menu.kilometers = first.kilometers.unwrap_or(1),
    }
    menu.hotlap = false;
    Ok(())
}

/// Slipstream and object style are season-wide race setup choices that
/// every round captures.
pub fn follow_preferences(menu: &mut Menu) {
    let Some(game) = menu.preferences.as_ref().map(|args| &args.preferences.game) else {
        return;
    };
    let (slipstream, style) = (game.slipstream, game.force_object_style);
    let rounds = menu.modals.season_defaults.iter_mut().chain(
        menu.modals
            .season_races
            .iter_mut()
            .flatten()
            .map(|race| &mut race.rules),
    );
    for rules in rounds {
        rules.slipstream = slipstream;
        rules.force_object_style = style;
    }
}

fn template_directory(menu: &Menu) -> Result<PathBuf> {
    Ok(reverserally_engine::paths::data_directory(
        menu.preferences
            .as_ref()
            .and_then(|a| a.data_dir.as_deref()),
    )?
    .join("seasons/templates"))
}

/// Template files, newest name first. Race setup and the season editor share them.
fn template_files(directory: &std::path::Path) -> Result<Vec<PathBuf>> {
    let mut files = if directory.exists() {
        fs::read_dir(directory)?
            .map(|entry| entry.map(|e| e.path()))
            .collect::<std::io::Result<Vec<_>>>()?
    } else {
        Vec::new()
    };
    files.retain(|p| p.is_file() && p.extension().is_some_and(|e| e == "json"));
    files.sort();
    files.reverse();
    Ok(files)
}

/// Publishes a template over the readable one with the same name, ignoring
/// case, or as a new file. Returns whether it replaced one.
fn publish_template(directory: &std::path::Path, template: &Template) -> Result<bool> {
    let existing = template_files(directory)?.into_iter().find(|path| {
        Template::read(path)
            .is_ok_and(|saved| saved.name.to_lowercase() == template.name.to_lowercase())
    });
    let replaced = existing.is_some();
    let path = existing
        .unwrap_or_else(|| directory.join(format!("season-template-{}.json", profiles::new_id())));
    profiles::publish(&path, &serde_json::to_vec_pretty(template)?, !replaced)?;
    Ok(replaced)
}

fn delete_label(confirming: bool) -> &'static str {
    if confirming { "Confirm" } else { "Delete" }
}

/// A listed template's name, or its file name when it cannot be read.
fn template_title(path: &std::path::Path) -> String {
    Template::read(path).map(|t| t.name).unwrap_or_else(|_| {
        path.file_stem()
            .unwrap_or_default()
            .to_string_lossy()
            .into()
    })
}

/// A listed template: its name, races and drivers.
fn template_summary(template: &Template) -> String {
    let count =
        |n: usize, one: &str, many: &str| format!("{n} {}", if n == 1 { one } else { many });
    format!(
        "{}   {}   {}",
        template.name,
        count(template.races.len(), "race", "races"),
        count(template.drivers.len(), "driver", "drivers")
    )
}

fn saved_notice(name: &str, replaced: bool) -> String {
    format!(
        "{} '{name}' in seasons/templates",
        if replaced { "Replaced" } else { "Saved" }
    )
}

pub fn act(menu: &mut Menu, edit: Edit) {
    ensure_draft(menu);
    if !matches!(edit, Edit::Name) {
        menu.modals.season_calendar.typing = false;
    }
    let len = races(menu).len();
    let rally = menu.rally();
    match edit {
        Edit::Select(round) => {
            let round = round.filter(|&i| i < len);
            menu.modals.season_calendar.selected = round;
            if let Some(i) = round {
                reveal(menu, i);
            }
        }
        Edit::Name => menu.modals.season_calendar.typing = true,
        Edit::Discard => discard(menu),
        Edit::KeepEditing => menu.modals.season_discard = false,
        Edit::Format => {
            menu.save_race_edit(RaceEdit::Rally(!rally));
            if !rally {
                change(menu, None, rally_rules);
                for i in 0..len {
                    change(menu, Some(i), rally_rules);
                }
            }
        }
        Edit::Reset(i) if i < len => {
            let rules = all_rounds(menu);
            let race = &mut menu.modals.season_races.as_mut().unwrap()[i];
            race.rules = rules;
            race.custom = false;
        }
        Edit::Duplicate(i) if i < len && len < MAX_ROUNDS => {
            let races = menu.modals.season_races.as_mut().unwrap();
            races.insert(i + 1, races[i].clone());
            menu.modals.season_calendar.selected = Some(i + 1);
            reveal(menu, i + 1);
            sync_tracks(menu);
        }
        Edit::Remove(i) if i < len => {
            menu.modals.season_races.as_mut().unwrap().remove(i);
            let calendar = &mut menu.modals.season_calendar;
            calendar.selected = calendar
                .selected
                .and_then(|selected| match selected.cmp(&i) {
                    std::cmp::Ordering::Less => Some(selected),
                    // The next round takes the removed one's place.
                    std::cmp::Ordering::Equal => (i + 1 < len).then_some(i).or(i.checked_sub(1)),
                    std::cmp::Ordering::Greater => Some(selected - 1),
                });
            calendar.scroll = calendar.scroll.min((len - 1).saturating_sub(ROWS));
            sync_tracks(menu);
        }
        Edit::Move(i, delta) if i < len => {
            let next = (i as i32 + delta).clamp(0, len as i32 - 1) as usize;
            menu.modals.season_races.as_mut().unwrap().swap(i, next);
            let calendar = &mut menu.modals.season_calendar;
            calendar.selected = calendar.selected.map(|selected| {
                if selected == i {
                    next
                } else if selected == next {
                    i
                } else {
                    selected
                }
            });
            reveal(menu, next);
            sync_tracks(menu);
        }
        Edit::RaceUnit(round) if !rally => change(menu, round, |r| {
            if r.laps > 0 {
                r.minutes = Some(r.laps);
                r.laps = 0;
            } else if let Some(value) = r.minutes.take() {
                r.kilometers = Some(value);
            } else {
                r.laps = r.kilometers.take().unwrap_or(1);
            }
        }),
        Edit::RaceLength(round, delta) => change(menu, round, |r| {
            let value = if r.laps > 0 {
                &mut r.laps
            } else if let Some(value) = &mut r.minutes {
                value
            } else {
                r.kilometers.get_or_insert(1)
            };
            *value = (*value as i32 + delta).clamp(1, 999) as u32;
        }),
        Edit::QualiUnit(round) if !rally => change(menu, round, |r| {
            let q = &mut r.qualifying;
            q.distance = if q.distance == QualifyingDistance::Laps {
                QualifyingDistance::Minutes
            } else {
                QualifyingDistance::Laps
            };
        }),
        Edit::QualiLength(round, delta) if !rally => change(menu, round, |r| {
            let q = &mut r.qualifying;
            let value = if q.distance == QualifyingDistance::Laps {
                &mut q.laps
            } else {
                &mut q.minutes
            };
            *value = (*value as i32 + delta).clamp(0, 999) as u32;
        }),
        Edit::QualiStart(round) if !rally => change(menu, round, |r| {
            use reverserally_engine::settings::QualifyingStart::*;
            let start = &mut r.qualifying.start;
            *start = match *start {
                Flying => Staggered,
                Staggered => Solo,
                Solo => Flying,
            };
        }),
        Edit::QualiPenalty(round) if !rally => change(menu, round, |r| {
            let penalty = &mut r.qualifying.contact_penalty;
            *penalty = match *penalty {
                SceneryPenalty::Off => SceneryPenalty::HumanOnly,
                SceneryPenalty::HumanOnly => SceneryPenalty::On,
                SceneryPenalty::On => SceneryPenalty::Off,
            };
        }),
        Edit::Condition(round, pointer, delta) => {
            change(menu, round, |rules| step_condition(rules, pointer, delta))
        }
        Edit::Reverse(round) => change(menu, round, |r| r.reverse_track = !r.reverse_track),
        Edit::RaceStart(round) if !rally => {
            change(menu, round, |r| r.rolling_start = !r.rolling_start)
        }
        _ => {}
    }
    menu.dirty = true;
}

/// The round editor's starting time and weather rows: race setup's
/// Conditions fields, labelled and stepped as race setup does. The names are
/// shorter because the weather rows sit under a Weather heading.
pub const CONDITIONS: [(&str, &str); 9] = [
    ("/game/lighting/start_time", "Starting time"),
    ("/game/lighting/cycle_minutes", "Day/night cycle"),
    ("/game/weather/mode", "Mode"),
    ("/game/weather/preset", "Weather"),
    ("/game/weather/scenario", "Forecast"),
    ("/game/weather/cycle_minutes", "Cycle"),
    ("/game/weather/variability", "Variability"),
    ("/game/use_track_weather", "Track weather"),
    ("/game/weather/rain_chance", "Rain chance"),
];

/// A round's rules as the settings document race setup's condition fields
/// read and write.
fn conditions_document(rules: RoundRules) -> serde_json::Value {
    serde_json::json!({ "game": rules })
}

/// Whether a round shows a condition, as race setup decides for its own.
pub fn condition_shown(rules: RoundRules, pointer: &str) -> bool {
    if pointer == "/game/use_track_weather" {
        return rules.weather.mode == reverserally_engine::weather::Mode::Random;
    }
    pointer
        .strip_prefix("/game/weather/")
        .is_none_or(|field| rules.weather.shows(field))
}

/// A condition's name in a round: the starting weather of a Scenario is
/// named as race setup names it.
pub fn condition_name(rules: RoundRules, pointer: &str, name: &'static str) -> &'static str {
    if pointer == "/game/weather/preset"
        && rules.weather.mode == reverserally_engine::weather::Mode::Scenario
    {
        "Starting weather"
    } else {
        name
    }
}

pub fn condition_label(rules: RoundRules, pointer: &str) -> String {
    setup::condition_label(pointer, &conditions_document(rules))
}

/// The round's condition one step on, with whatever race setup changes
/// along with it, or None when the step changes nothing.
pub fn condition_step(rules: RoundRules, pointer: &str, delta: i32) -> Option<RoundRules> {
    let field = *RACE.iter().find(|field| field.pointer == pointer)?;
    let mut document = conditions_document(rules);
    let (pointer, value) = setup::step_setting(field, &document, delta);
    for (pointer, value) in setup::race_edits(pointer, value) {
        *document.pointer_mut(pointer)? = value;
    }
    serde_json::from_value(document["game"].take())
        .ok()
        .filter(|next| *next != rules)
}

fn step_condition(rules: &mut RoundRules, pointer: &str, delta: i32) {
    if let Some(next) = condition_step(*rules, pointer, delta) {
        *rules = next;
    }
}

/// Typing the season name; Enter, Escape and Tab finish.
pub fn keyboard(menu: &mut Menu, keys: &ButtonInput<Key>) {
    if keys.get_just_pressed().next().is_none() {
        return;
    }
    let calendar = &mut menu.modals.season_calendar;
    let name = &mut menu.modals.season_name;
    for key in keys.get_just_pressed() {
        match key {
            Key::Enter | Key::Escape | Key::Tab => calendar.typing = false,
            Key::Backspace => {
                name.pop();
            }
            Key::Character(text) => {
                for c in text.chars().filter(|c| !c.is_control()) {
                    if name.chars().count() < reverserally_core::seasons::NAME_LIMIT {
                        name.push(c);
                    }
                }
            }
            Key::Space if name.chars().count() < reverserally_core::seasons::NAME_LIMIT => {
                name.push(' ')
            }
            _ => {}
        }
    }
    menu.dirty = true;
}

fn laps(count: u32) -> String {
    format!("{count} lap{}", if count == 1 { "" } else { "s" })
}

fn distance_text(r: RoundRules) -> String {
    if r.laps > 0 {
        laps(r.laps)
    } else if let Some(minutes) = r.minutes {
        format!("{minutes} min")
    } else {
        format!("{} km", r.kilometers.unwrap_or(0))
    }
}

fn qualifying_text(r: RoundRules) -> String {
    let q = r.qualifying.length();
    if q.length == 0 {
        "Off".into()
    } else if q.distance == QualifyingDistance::Laps {
        laps(q.length)
    } else {
        format!("{} min", q.length)
    }
}

/// The starting time as race setup names it; Default is the track's own.
fn start_text(r: RoundRules) -> String {
    condition_label(r, "/game/lighting/start_time")
}

fn scenario_label(scenario: reverserally_engine::weather::Scenario) -> &'static str {
    use reverserally_engine::weather::Scenario;
    match scenario {
        Scenario::PassingRain => "Passing rain",
        Scenario::Clearing => "Clearing",
        Scenario::Rain => "Rain",
        Scenario::Showers => "Showers",
        Scenario::Cloudy => "Cloudy",
        Scenario::Random => "Random",
    }
}

fn weather_text(r: RoundRules) -> String {
    use reverserally_engine::weather::Mode;
    match r.weather.mode {
        Mode::Random => "Random".into(),
        Mode::Scenario => scenario_label(r.weather.scenario).into(),
        // Default uses the track's sky, as in race setup.
        Mode::Fixed => r.weather.preset.label().into(),
    }
}

fn race_start_text(r: RoundRules) -> String {
    if r.rolling_start {
        "Flying".into()
    } else {
        "Normal".into()
    }
}

/// One round's line in the calendar: distance, race start, qualifying,
/// time of day and weather. Shared by the Seasons screen.
pub fn summary(r: RoundRules) -> [String; 5] {
    [
        distance_text(r),
        race_start_text(r),
        qualifying_text(r),
        start_text(r),
        weather_text(r),
    ]
}

/// A round's rules as one labelled line, as "3 laps | Qualifying: Off |
/// Time: Default | Weather: Default". Rally stages have no qualifying or
/// flying start.
pub fn summary_line(r: RoundRules, rally: bool) -> String {
    let [distance, _, qualifying, time, weather] = summary(r);
    let mut line = vec![distance];
    if !rally {
        if r.rolling_start {
            line.push("Flying start".into());
        }
        line.push(format!("Qualifying: {qualifying}"));
    }
    line.push(format!("Time: {time}"));
    line.push(format!("Weather: {weather}"));
    line.join(" | ")
}

/// "1 round", "3 rounds".
pub fn round_count(count: usize) -> String {
    format!("{count} round{}", if count == 1 { "" } else { "s" })
}

/// Calendar columns: x and width inside a row.
const COLUMNS: [(f32, f32); 7] = [
    (4., 32.),
    (36., 150.),
    (186., 78.),
    (264., 62.),
    (326., 86.),
    (412., 86.),
    (498., 105.),
];
const TABLE_X: f32 = 35.;
const TABLE_WIDTH: f32 = 615.;
const ROW_HEIGHT: f32 = 28.;
const ROW_PITCH: f32 = 30.;
const FIRST_ROW: f32 = 208.;
/// The round buttons and Reset sit below the last row.
const BUTTONS_Y: f32 = 672.;
const SCROLLBAR: f32 = 8.;
/// Race setup's compact control height, with its 15 px text.
const CONTROL_HEIGHT: f32 = 24.;
const RULES_X: f32 = 680.;
const CONTROL_X: f32 = 830.;
const CONTROL_WIDTH: f32 = 235.;

fn table_row(
    v: &mut setup::View<'_, '_, '_>,
    y: f32,
    round: Round,
    cells: [String; 7],
    changed: [bool; 7],
    selected: bool,
) {
    let (row, _) = v.target(
        [TABLE_X, y, TABLE_WIDTH - SCROLLBAR - 4., ROW_HEIGHT],
        Action::EditSeason(Edit::Select(round)),
    );
    v.commands
        .entity(row)
        .insert(BackgroundColor(if selected { BLUE } else { PAPER }));
    for (column, (((x, width), text), changed)) in
        COLUMNS.into_iter().zip(cells).zip(changed).enumerate()
    {
        // Blue marks a round's own rules; red is for problems.
        let color = match (selected, changed) {
            (true, true) => Color::srgb_u8(165, 222, 250),
            (true, false) => PAPER,
            (false, true) => BLUE,
            (false, false) => INK,
        };
        // A character of space keeps each column off the next.
        let chars = (width / 7.8) as usize - usize::from(column + 1 < COLUMNS.len());
        label(
            v.commands,
            row,
            text.chars().take(chars).collect::<String>(),
            x,
            6.,
            13.,
            color,
        );
    }
}

/// A track name with its direction, cut to fit the Track column.
fn track_cell(name: &str, reverse: bool) -> String {
    let chars = (COLUMNS[1].1 / 7.8) as usize - 1;
    if reverse {
        format!("{} (R)", name.chars().take(chars - 4).collect::<String>())
    } else {
        name.into()
    }
}

/// The Calendar tab of season setup: the name and format, the rounds with
/// what each one races, and the rules of the selected round.
pub fn draw(v: &mut setup::View<'_, '_, '_>, menu: &Menu) {
    let calendar = &menu.modals.season_calendar;
    let races = races(menu);
    let defaults = all_rounds(menu);
    let rally = menu.rally();
    v.component = Some(setup::ComponentFocus::Calendar);
    v.text("Name", TABLE_X, 82., 15., BLUE);
    let name = &menu.modals.season_name;
    v.control(
        format!("{name}{}", if calendar.typing { "_" } else { "" }),
        [85., 76., 365., 30.],
        Some(Action::EditSeason(Edit::Name)),
    );
    v.control(
        if rally { "Rally season" } else { "Race season" },
        [460., 76., 190., 30.],
        Some(Action::EditSeason(Edit::Format)),
    );
    v.text("Calendar", TABLE_X, 120., 22., BLUE);
    v.text(round_count(races.len()), 150., 125., 15., MUTED);
    for ((x, _), title) in COLUMNS.into_iter().zip([
        "#",
        "Track",
        if rally { "Stage" } else { "Race" },
        "Start",
        "Qualifying",
        "Time",
        "Weather",
    ]) {
        v.text(title, TABLE_X + x, 156., 13., MUTED);
    }
    let base = summary(defaults);
    let [distance, start, qualifying, time, weather] = base.clone();
    table_row(
        v,
        176.,
        None,
        [
            "*".into(),
            "All rounds".into(),
            distance,
            start,
            qualifying,
            time,
            weather,
        ],
        [false; 7],
        calendar.selected.is_none(),
    );
    let first = calendar.scroll.min(races.len().saturating_sub(ROWS));
    let list = [
        TABLE_X,
        FIRST_ROW,
        TABLE_WIDTH,
        ROWS as f32 * ROW_PITCH - 2.,
    ];
    track_grid::scroll_area(v.commands, v.root, list, track_grid::Scroll::Calendar);
    track_grid::scrollbar(
        v.commands,
        v.root,
        [
            TABLE_X + TABLE_WIDTH - SCROLLBAR,
            list[1],
            SCROLLBAR,
            list[3],
        ],
        first as f32,
        ROWS as f32,
        races.len() as f32,
        track_grid::Scroll::Calendar,
    );
    for (i, race) in races.iter().enumerate().skip(first).take(ROWS) {
        let track = menu
            .catalog
            .tracks
            .get(race.track)
            .map_or("Missing track", |t| t.name.as_str());
        let values = summary(race.rules);
        let changed: Vec<bool> = values.iter().zip(&base).map(|(a, b)| a != b).collect();
        let [distance, start, qualifying, time, weather] = values;
        table_row(
            v,
            FIRST_ROW + (i - first) as f32 * ROW_PITCH,
            Some(i),
            [
                (i + 1).to_string(),
                track_cell(track, race.rules.reverse_track),
                distance,
                start,
                qualifying,
                time,
                weather,
            ],
            [
                race.custom,
                race.custom,
                changed[0],
                changed[1],
                changed[2],
                changed[3],
                changed[4],
            ],
            calendar.selected == Some(i),
        );
    }
    if races.is_empty() {
        v.text(
            "Choose tracks on Tracks & drivers to add rounds.",
            TABLE_X + 6.,
            216.,
            15.,
            MUTED,
        );
    }
    let selected = calendar.selected.filter(|&i| i < races.len());
    for (title, x, width, edit, enabled) in [
        (
            "Duplicate",
            TABLE_X,
            100.,
            selected.map(Edit::Duplicate),
            races.len() < MAX_ROUNDS,
        ),
        (
            "Move up",
            TABLE_X + 105.,
            100.,
            selected.map(|i| Edit::Move(i, -1)),
            selected.is_some_and(|i| i > 0),
        ),
        (
            "Move down",
            TABLE_X + 210.,
            110.,
            selected.map(|i| Edit::Move(i, 1)),
            selected.is_some_and(|i| i + 1 < races.len()),
        ),
        (
            "Remove",
            TABLE_X + 325.,
            90.,
            selected.map(Edit::Remove),
            true,
        ),
    ] {
        v.control(
            title,
            [x, BUTTONS_Y, width, CONTROL_HEIGHT],
            edit.filter(|_| enabled).map(Action::EditSeason),
        );
    }
    rules(v, menu, selected);
}

/// The rule editor for All rounds or one round.
fn rules(v: &mut setup::View<'_, '_, '_>, menu: &Menu, round: Round) {
    let races = races(menu);
    let rally = menu.rally();
    let r = round.map_or_else(|| all_rounds(menu), |i| races[i].rules);
    v.component = Some(setup::ComponentFocus::Round);
    let title = match round {
        None => "All rounds".into(),
        Some(i) => format!(
            "Round {}: {}",
            i + 1,
            menu.catalog
                .tracks
                .get(races[i].track)
                .map_or("Missing track", |t| t.name.as_str())
        ),
    };
    v.text(
        title.chars().take(28).collect::<String>(),
        RULES_X,
        78.,
        22.,
        BLUE,
    );
    v.text(
        match round {
            None => "Rounds without their own rules race these.",
            Some(i) if races[i].custom => "This round has its own rules.",
            Some(_) => "Follows All rounds until you edit it.",
        },
        RULES_X,
        110.,
        13.,
        MUTED,
    );
    let edit = |edit: Edit| Some(Action::EditSeason(edit));
    let wide = |top: f32| [CONTROL_X, top, CONTROL_WIDTH, CONTROL_HEIGHT];
    let stepper = |top: f32| {
        [
            [CONTROL_X, top, 24., CONTROL_HEIGHT],
            [CONTROL_X + 28., top, CONTROL_WIDTH - 56., CONTROL_HEIGHT],
            [CONTROL_X + CONTROL_WIDTH - 24., top, 24., CONTROL_HEIGHT],
        ]
    };
    let mut y = 140.;
    let line = |v: &mut setup::View<'_, '_, '_>, y: &mut f32, name: &str| {
        v.text(name, RULES_X, *y + 4., 14., INK);
        let top = *y;
        *y += 32.;
        top
    };
    // A condition steps both ways from its arrows and forward from its value.
    let condition = |v: &mut setup::View<'_, '_, '_>, top: f32, pointer: &'static str| {
        let step = |delta| {
            condition_step(r, pointer, delta)
                .map(|_| Action::EditSeason(Edit::Condition(round, pointer, delta)))
        };
        v.row(
            condition_label(r, pointer),
            stepper(top),
            [
                step(-1),
                Some(Action::EditSeason(Edit::Condition(round, pointer, 1))),
                step(1),
            ],
            None,
        );
    };
    let top = line(
        v,
        &mut y,
        if rally {
            "Stage length"
        } else {
            "Race distance"
        },
    );
    let length = r
        .laps
        .max(r.minutes.unwrap_or(0))
        .max(r.kilometers.unwrap_or(0));
    v.row(
        r.distance_label(),
        stepper(top),
        [
            (length > 1).then_some(Action::EditSeason(Edit::RaceLength(round, -1))),
            (!rally).then_some(Action::EditSeason(Edit::RaceUnit(round))),
            (length < 999).then_some(Action::EditSeason(Edit::RaceLength(round, 1))),
        ],
        None,
    );
    if !rally {
        let top = line(v, &mut y, "Race start");
        v.control(race_start_text(r), wide(top), edit(Edit::RaceStart(round)));
        let top = line(v, &mut y, "Qualifying");
        let q = r.qualifying.length();
        v.row(
            // Off still names the unit the middle button switches.
            if q.length == 0 {
                format!(
                    "Off ({})",
                    if q.distance == QualifyingDistance::Laps {
                        "laps"
                    } else {
                        "min"
                    }
                )
            } else {
                qualifying_text(r)
            },
            stepper(top),
            [
                (q.length > 0).then_some(Action::EditSeason(Edit::QualiLength(round, -1))),
                edit(Edit::QualiUnit(round)),
                (q.length < 999).then_some(Action::EditSeason(Edit::QualiLength(round, 1))),
            ],
            None,
        );
        let top = line(v, &mut y, "Qualifying start");
        v.control(
            r.qualifying.start.label(),
            wide(top),
            edit(Edit::QualiStart(round)),
        );
        let top = line(v, &mut y, "Collision penalty");
        v.control(
            r.qualifying.contact_penalty.label(),
            wide(top),
            edit(Edit::QualiPenalty(round)),
        );
    }
    for &(pointer, name) in &CONDITIONS[..2] {
        let top = line(v, &mut y, name);
        condition(v, top, pointer);
    }
    let top = line(v, &mut y, "Direction");
    v.control(
        if r.reverse_track {
            "Reverse"
        } else {
            "Forward"
        },
        wide(top),
        edit(Edit::Reverse(round)),
    );
    let weather_y = y + 8.;
    v.text("Weather", RULES_X, weather_y, 18., BLUE);
    y = weather_y + 30.;
    for &(pointer, name) in &CONDITIONS[2..] {
        if condition_shown(r, pointer) {
            let top = line(v, &mut y, condition_name(r, pointer, name));
            condition(v, top, pointer);
        }
    }
    if let Some(i) = round {
        v.control(
            "Reset to All rounds",
            // In line with the calendar's round buttons.
            [
                RULES_X,
                BUTTONS_Y,
                CONTROL_X + CONTROL_WIDTH - RULES_X,
                CONTROL_HEIGHT,
            ],
            races[i]
                .custom
                .then_some(Action::EditSeason(Edit::Reset(i))),
        );
    }
}

#[cfg(test)]
#[path = "season_editor/tests.rs"]
mod tests;
