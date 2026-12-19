//! Mode navigation and the race setup overview. Detailed editors return here.
use super::*;
pub mod touch;
use crate::options::{Field, Kind, RACE};
use serde_json::{Value, json};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mode {
    #[default]
    Single,
    Season,
    Multiplayer,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RaceTab {
    /// Season setup's rounds and their rules.
    Calendar,
    CarsTracks,
    Settings,
}

pub fn select_tab(menu: &mut Menu, tab: RaceTab) {
    if menu.setup_component.tab() == tab {
        return;
    }
    menu.setup_component = match tab {
        RaceTab::Calendar => ComponentFocus::Calendar,
        RaceTab::CarsTracks if menu.setup_mode == Mode::Season => ComponentFocus::Track,
        RaceTab::CarsTracks => ComponentFocus::Format,
        RaceTab::Settings => ComponentFocus::Settings,
    };
    menu.setup_roster_focus = None;
    menu.dirty = true;
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ComponentFocus {
    #[default]
    Format,
    Track,
    Drivers,
    Ai,
    Settings,
    Rules,
    Conditions,
    Season,
    Display,
    /// Season setup's name, format and rounds.
    Calendar,
    /// The selected round's rules.
    Round,
}

impl ComponentFocus {
    pub fn tab(self) -> RaceTab {
        match self {
            Self::Calendar | Self::Round => RaceTab::Calendar,
            Self::Track | Self::Drivers | Self::Format | Self::Ai => RaceTab::CarsTracks,
            Self::Settings | Self::Rules | Self::Conditions | Self::Season | Self::Display => {
                RaceTab::Settings
            }
        }
    }

    /// Touch layouts show each pair of desktop columns as one section.
    pub fn touch_section(self) -> Self {
        match self {
            Self::Season | Self::Display => Self::Rules,
            Self::Round => Self::Calendar,
            section => section,
        }
    }

    pub const COUNT: usize = 11;
    const ALL: [Self; Self::COUNT] = [
        Self::Format,
        Self::Track,
        Self::Drivers,
        Self::Ai,
        Self::Settings,
        Self::Rules,
        Self::Conditions,
        Self::Season,
        Self::Display,
        Self::Calendar,
        Self::Round,
    ];

    /// Only season setup has a calendar; its rounds hold the conditions and
    /// race setup keeps track display.
    fn shown(self, menu: &Menu) -> bool {
        let season = menu.setup_mode == Mode::Season;
        match self {
            Self::Calendar | Self::Round => season,
            Self::Format | Self::Conditions | Self::Display => !season,
            _ => true,
        }
    }

    /// Season setup's Rules tab moves Season to the top of the right column.
    fn bounds_in(self, menu: &Menu) -> [f32; 4] {
        match self {
            Self::Season if menu.setup_mode == Mode::Season => [SETTINGS_X + 530., 75., 480., 625.],
            Self::Track => {
                let [x, y, width, height] = self.bounds();
                let shift = track_shift(menu);
                [x, y - shift, width, height + shift]
            }
            component => component.bounds(),
        }
    }

    fn bounds(self) -> [f32; 4] {
        match self {
            Self::Track => [25., 230., 610., 480.],
            Self::Drivers => [RIGHT_X - 10., 75., RIGHT_WIDTH + 20., 450.],
            Self::Ai => [RIGHT_X - 10., 530., RIGHT_WIDTH + 20., 170.],
            Self::Format => [25., 75., 610., 145.],
            Self::Settings => [
                SETTINGS_X + 25.,
                75.,
                475.,
                85. + (RACE_SETTINGS.len() - 1) as f32 * RACE_SETTINGS_STEP,
            ],
            Self::Rules => [SETTINGS_X + 25., 350., 475., 330.],
            // Scenario with a Random forecast shows the most conditions: eight rows.
            Self::Conditions => [SETTINGS_X + 530., 75., 480., 85. + 7. * 35.],
            Self::Season => [SETTINGS_X + 530., 410., 480., 120.],
            Self::Display => [SETTINGS_X + 530., 540., 480., 160.],
            Self::Calendar => [25., 70., 635., 635.],
            Self::Round => [670., 70., 405., 635.],
        }
    }
}

/// Integrated race setup draws on a canvas wider than the shared 1040-wide menu.
/// The window always fits 1100 logical pixels across (see `window_state::scale_ui`),
/// so the canvas overhangs the menu equally on both sides and stays centered.
pub const RACE_WIDTH: f32 = 1100.;
pub const RACE_X: f32 = (1040. - RACE_WIDTH) / 2.;
/// The Settings tab keeps its 1040-wide layout, centered on the wider canvas.
const SETTINGS_X: f32 = -RACE_X;
/// The Drivers and AI panels take the extra width on the right of Cars & tracks.
const RIGHT_X: f32 = 650.;
const RIGHT_WIDTH: f32 = RACE_WIDTH - 35. - RIGHT_X;
/// A driver rating's `- value +`, drawn as one segmented control.
const RATING_WIDTH: f32 = 52.;
/// Fixed profile skills reach three digits.
const SKILL_RATING_WIDTH: f32 = 60.;
const RATING_BUTTON: f32 = 16.;
const RATING_GAP: f32 = 5.;
const REMOVE_WIDTH: f32 = 26.;
/// The roster's car name, beside its thumbnail.
const CAR_PICKER_WIDTH: f32 = 109.;
/// Fira Mono's advance at the roster's 15px: 0.6 em.
const GLYPH: f32 = 9.;

#[derive(Component)]
pub struct ComponentBox;

#[derive(Component)]
pub struct ControlIndex(pub usize);

/// Keeps keyboard focus visible when pointer hover ends.
#[derive(Component)]
pub struct KeyboardSelected;

#[derive(Clone, Copy)]
pub struct Control {
    pub action: Action,
    component: Option<ComponentFocus>,
    pub rect: [f32; 4],
}

impl Control {
    /// The race setup component the control belongs to; none in dialogs.
    pub fn component(&self) -> Option<ComponentFocus> {
        self.component
    }
}

pub const TRACK_FOLDER_RECT: [f32; 4] = [70., 270., 225., 30.];
const TRACK_SEARCH_RECT: [f32; 4] = [340., 270., 285., 30.];
pub const TRACK_RANDOM_RECT: [f32; 4] = [465., 235., 160., 30.];
const TRACK_CLEAR_RECT: [f32; 4] = [365., 235., 90., 30.];

pub fn integrated(menu: &Menu) -> bool {
    menu.screen == Screen::Race
}

pub fn focus_control(menu: &mut Menu, index: usize) {
    let Some(control) = menu.setup_actions.get(index) else {
        return;
    };
    menu.setup_cursor = index;
    if let Some(component) = control.component {
        menu.setup_component = component;
        menu.setup_component_cursors[component as usize] = menu.setup_actions[..index]
            .iter()
            .filter(|c| c.component == Some(component))
            .count();
    }
    if let Action::RosterDriver(i) | Action::OpenCars(i) | Action::RemoveRaceDriver(i) =
        control.action
    {
        menu.focus = MenuFocus::Roster;
        menu.roster_row = menu.roster.iter().position(|&d| d == i).unwrap_or(0);
    }
    menu.dirty = true;
}

fn normalize_focus(menu: &mut Menu) {
    if !integrated(menu) || menu.setup_actions.is_empty() || menu.modals.driver_picker.is_some() {
        return;
    }
    let component = menu.setup_component;
    let controls: Vec<_> = menu
        .setup_actions
        .iter()
        .enumerate()
        .filter(|(_, c)| c.component == Some(component))
        .map(|(i, _)| i)
        .collect();
    let restore_roster = menu
        .setup_roster_focus
        .filter(|_| component == ComponentFocus::Drivers);
    let target = if let Some(action) = restore_roster {
        menu.setup_actions
            .iter()
            .position(|c| match (action, c.action) {
                (Action::RosterDriver(i), Action::RosterDriver(j))
                | (Action::OpenCars(i), Action::OpenCars(j))
                | (Action::RemoveRaceDriver(i), Action::RemoveRaceDriver(j)) => i == j,
                _ => false,
            })
    } else if component == ComponentFocus::Track {
        menu.setup_actions
            .iter()
            .position(|c| matches!(c.action, Action::Track(i) if Some(i) == menu.track))
            .or_else(|| {
                menu.setup_actions
                    .iter()
                    .position(|c| matches!(c.action, Action::Track(_)))
            })
            // Typing a search that lists nothing keeps focus in the box.
            .or_else(|| (!menu.track_list.typing).then(|| controls.first().copied())?)
    } else {
        controls
            .get(
                menu.setup_component_cursors[component as usize]
                    .min(controls.len().saturating_sub(1)),
            )
            .copied()
    };
    if let Some(index) = target {
        if let Action::Track(i) = menu.setup_actions[index].action {
            menu.track = Some(i);
        }
        if menu.setup_cursor != index || restore_roster.is_some() {
            menu.setup_roster_focus = None;
            focus_control(menu, index);
        }
    }
}

pub fn cycle_component(menu: &mut Menu, backwards: bool) {
    let delta = if backwards { -1 } else { 1 };
    loop {
        menu.setup_component = ComponentFocus::ALL[(menu.setup_component as i32 + delta)
            .rem_euclid(ComponentFocus::ALL.len() as i32)
            as usize];
        if menu.setup_component.shown(menu) {
            break;
        }
    }
    normalize_focus(menu);
    menu.dirty = true;
}

pub fn move_focus(menu: &mut Menu, dx: i32, dy: i32) {
    if menu.setup_component == ComponentFocus::Track {
        track_grid::move_focus(menu, dx, dy);
        return;
    }
    let Some(current) = menu.setup_actions.get(menu.setup_cursor) else {
        return;
    };
    // Up and Down walk the calendar and the saved seasons a row at a time,
    // scrolling past the rows drawn.
    if dy != 0 {
        match current.action {
            Action::EditSeason(season_editor::Edit::Select(_)) => {
                season_editor::step(menu, dy);
                return;
            }
            Action::Season(season_editor::hub::Edit::Select(_)) => {
                season_editor::hub::step(menu, dy);
                return;
            }
            _ => {}
        }
    }
    // Up/Down past a page's first or last driver turns the page, keeping the
    // column, so every roster row is reachable with the arrows alone.
    if menu.setup_component == ComponentFocus::Drivers
        && dy != 0
        && let Action::RosterDriver(profile)
        | Action::OpenCars(profile)
        | Action::RemoveRaceDriver(profile) = current.action
        && let Some(row) = menu.roster.iter().position(|&i| i == profile)
        && let Some(next) = row.checked_add_signed(dy as isize)
        && next < menu.roster.len()
        && next / ROSTER_ROWS != row / ROSTER_ROWS
    {
        let profile = menu.roster[next];
        menu.setup_roster_focus = Some(match current.action {
            Action::RosterDriver(_) => Action::RosterDriver(profile),
            Action::OpenCars(_) => Action::OpenCars(profile),
            _ => Action::RemoveRaceDriver(profile),
        });
        menu.roster_row = next;
        menu.focus = MenuFocus::Roster;
        menu.dirty = true;
        return;
    }
    if menu.setup_component == ComponentFocus::Format && dy != 0 {
        // Up/Down follows the format fields even when the two distances share a row.
        // Left/Right remains available for adjusting the selected distance.
        let row = match current.action {
            Action::RaceMode | Action::ReverseTrack => 0,
            Action::Distance => 1,
            Action::QualifyingDistance => 2,
            _ => return,
        };
        let next = match row + dy {
            0 => Action::RaceMode,
            1 => Action::Distance,
            2 => Action::QualifyingDistance,
            _ => return,
        };
        if let Some(index) = menu
            .setup_actions
            .iter()
            .position(|c| std::mem::discriminant(&c.action) == std::mem::discriminant(&next))
        {
            focus_control(menu, index);
        }
        return;
    }
    if menu.setup_component == ComponentFocus::Ai && dy != 0 {
        // Up/Down runs down the left column and on into the right one; Left/Right
        // stay free to adjust the focused value.
        let order: Vec<&str> = ai_cells(menu)
            .iter()
            .flatten()
            .map(|(pointer, _)| *pointer)
            .collect();
        let row = |control: &Control| match control.action {
            Action::RaceSetting(i, _) | Action::RaceSlider(i) | Action::RaceSettingHelp(i) => {
                order.iter().position(|pointer| *pointer == RACE[i].pointer)
            }
            _ => None,
        };
        let target = row(current)
            .and_then(|row| row.checked_add_signed(dy as isize))
            .and_then(|next| {
                // Land on the row's value control, its widest.
                menu.setup_actions
                    .iter()
                    .enumerate()
                    .filter(|(_, c)| {
                        c.component == Some(ComponentFocus::Ai) && row(c) == Some(next)
                    })
                    .max_by(|(_, a), (_, b)| a.rect[2].total_cmp(&b.rect[2]))
                    .map(|(i, _)| i)
            });
        if let Some(index) = target {
            focus_control(menu, index);
        }
        return;
    }
    let center = |rect: [f32; 4]| [rect[0] + rect[2] * 0.5, rect[1] + rect[3] * 0.5];
    let [x, y] = center(current.rect);
    let next = menu
        .setup_actions
        .iter()
        .enumerate()
        .filter_map(|(i, control)| {
            if control.component != Some(menu.setup_component) || i == menu.setup_cursor {
                return None;
            }
            let [cx, cy] = center(control.rect);
            let along = (cx - x) * dx as f32 + (cy - y) * dy as f32;
            let across = if dx == 0 {
                (cx - x).abs()
            } else {
                (cy - y).abs()
            };
            // Prefer controls in the same visual row/column over diagonal shortcuts.
            let axis = usize::from(dx != 0);
            let aligned = current.rect[axis] < control.rect[axis] + control.rect[axis + 2]
                && control.rect[axis] < current.rect[axis] + current.rect[axis + 2];
            (along > 1.).then_some((i, !aligned, along + across * 3.))
        })
        .min_by(|a, b| a.1.cmp(&b.1).then_with(|| a.2.total_cmp(&b.2)))
        .map(|(i, _, _)| i);
    if let Some(next) = next {
        focus_control(menu, next);
    }
}

pub fn move_driver(menu: &mut Menu, delta: i32) {
    let Some(control) = menu.setup_actions.get(menu.setup_cursor) else {
        return;
    };
    let profile = match control.action {
        Action::RosterDriver(i) | Action::OpenCars(i) | Action::RemoveRaceDriver(i) => i,
        _ => return,
    };
    let Some(row) = menu.roster.iter().position(|&i| i == profile) else {
        return;
    };
    let next = row as i32 + delta;
    if !(0..menu.roster.len() as i32).contains(&next) {
        return;
    }
    menu.roster.swap(row, next as usize);
    menu.roster_row = next as usize;
    menu.setup_roster_focus = Some(control.action);
    menu.dirty = true;
}

pub fn start_action(menu: &Menu) -> Option<Action> {
    (menu.screen == Screen::Race && menu.can_start()).then_some(if menu.lobby.is_some() {
        Action::LobbyApply
    } else if menu.setup_mode == Mode::Multiplayer {
        Action::LanEosHost
    } else {
        Action::Start
    })
}

pub fn skill_action(menu: &Menu, delta: i32) -> Option<Action> {
    if menu.setup_mode == Mode::Multiplayer {
        return None;
    }
    let profile = match menu.setup_actions.get(menu.setup_cursor)?.action {
        Action::RosterDriver(i) | Action::OpenCars(i) | Action::RemoveRaceDriver(i) => i,
        _ => return None,
    };
    (menu.drivers[profile].controller == "ai").then_some(Action::DriverSkill(profile, delta))
}

pub fn adjustment_action(menu: &Menu, delta: i32) -> Option<Action> {
    match menu.setup_actions.get(menu.setup_cursor)?.action {
        Action::Distance => Some(Action::Laps(if delta < 0 && menu.race_length() <= 1 {
            0
        } else {
            delta
        })),
        Action::QualifyingDistance => Some(Action::QualifyingLength(delta)),
        Action::RaceSetting(index, _) | Action::RaceSlider(index) => {
            Some(Action::RaceSetting(index, delta))
        }
        Action::RacePoints(field, _) => Some(Action::RacePoints(field, delta)),
        Action::EditSeason(season_editor::Edit::RaceUnit(round)) => Some(Action::EditSeason(
            season_editor::Edit::RaceLength(round, delta),
        )),
        Action::EditSeason(season_editor::Edit::QualiUnit(round)) => Some(Action::EditSeason(
            season_editor::Edit::QualiLength(round, delta),
        )),
        Action::EditSeason(season_editor::Edit::Condition(round, pointer, _)) => Some(
            Action::EditSeason(season_editor::Edit::Condition(round, pointer, delta)),
        ),
        _ => None,
    }
}

pub fn page_action(menu: &Menu, delta: i32) -> Option<Action> {
    match menu.setup_component {
        ComponentFocus::Track => Some(Action::Tracks(delta)),
        ComponentFocus::Drivers => Some(Action::RosterPage(delta)),
        _ => None,
    }
}

fn driver_control_key(action: Action) -> Option<(u8, i32)> {
    match action {
        Action::RaceSetting(index, _) => Some((0, index as i32)),
        Action::MatchRosterCars => Some((1, 0)),
        Action::MatchRosterPack => Some((1, 1)),
        Action::OpenDriverPicker(mode) => Some((2, i32::from(mode == driver_picker::Mode::Manage))),
        Action::QuickAddDriver(kind) => Some((
            2,
            if kind == driver_picker::Kind::Human {
                2
            } else {
                3
            },
        )),
        Action::AddMultiplayerSlot => Some((2, 0)),
        Action::RosterPage(delta) => Some((3, delta)),
        _ => None,
    }
}

pub struct Draft {
    default_rules: Option<reverserally_core::seasons::RoundRules>,
    tracks: Vec<usize>,
    drivers: Vec<String>,
    rounds: Option<Vec<season_editor::Race>>,
    name: String,
    settings: reverserally_engine::settings::GameSettings,
    distance: RaceDistance,
    lengths: [u32; 3],
    hotlap: bool,
}

pub fn remap_tracks(menu: &mut Menu, mapping: &[Option<usize>]) -> usize {
    fn remap(
        tracks: &mut Vec<usize>,
        rounds: &mut Option<Vec<season_editor::Race>>,
        mapping: &[Option<usize>],
    ) -> usize {
        let before = tracks.len();
        *tracks = tracks.iter().filter_map(|&i| mapping[i]).collect();
        if let Some(rounds) = rounds {
            rounds.retain_mut(|round| {
                if let Some(track) = mapping[round.track] {
                    round.track = track;
                    true
                } else {
                    false
                }
            });
        }
        before - tracks.len()
    }
    let mut removed = remap(
        &mut menu.selected_tracks,
        &mut menu.modals.season_races,
        mapping,
    );
    for draft in menu.setup_drafts.iter_mut().flatten() {
        removed += remap(&mut draft.tracks, &mut draft.rounds, mapping);
    }
    removed
}

pub fn switch_mode(menu: &mut Menu, mode: Mode) {
    if menu.setup_mode == mode {
        return;
    }
    let draft = Draft {
        default_rules: menu.modals.season_defaults.take(),
        tracks: menu.selected_tracks.clone(),
        drivers: menu
            .roster
            .iter()
            .map(|i| menu.drivers[*i].id.clone())
            .collect(),
        rounds: menu.modals.season_races.take(),
        name: std::mem::take(&mut menu.modals.season_name),
        settings: settings(menu),
        distance: menu.distance,
        lengths: [menu.laps, menu.minutes, menu.kilometers],
        hotlap: menu.hotlap,
    };
    menu.setup_drafts[menu.setup_mode as usize] = Some(draft);
    if menu.setup_mode == Mode::Multiplayer {
        menu.multiplayer_drivers = std::mem::replace(
            &mut menu.drivers,
            menu.offline_drivers.take().unwrap_or_default(),
        );
    } else if mode == Mode::Multiplayer {
        menu.offline_drivers = Some(std::mem::replace(
            &mut menu.drivers,
            std::mem::take(&mut menu.multiplayer_drivers),
        ));
    }
    menu.setup_mode = mode;
    if mode == Mode::Multiplayer && menu.setup_drafts[mode as usize].is_none() {
        menu.roster.clear();
    }
    if let Some(draft) = menu.setup_drafts[mode as usize].take() {
        menu.selected_tracks = draft.tracks;
        menu.roster = draft
            .drivers
            .iter()
            .filter_map(|id| menu.drivers.iter().position(|d| &d.id == id))
            .collect();
        menu.modals.season_races = draft.rounds;
        menu.modals.season_defaults = draft.default_rules;
        menu.modals.season_name = draft.name;
        menu.distance = draft.distance;
        [menu.laps, menu.minutes, menu.kilometers] = draft.lengths;
        menu.hotlap = draft.hotlap;
        if let Some(args) = &mut menu.preferences {
            // Restore only race choices; global graphics, audio and controls stay current.
            args.preferences = race_preferences(&args.preferences, &draft.settings);
            args.reverse_track = args.preferences.game.reverse_track;
        }
    }
    if mode == Mode::Season {
        season_editor::ensure_draft(menu);
    } else {
        if !menu.allows_series() {
            menu.selected_tracks.truncate(1);
        }
        menu.modals.season_races = None;
    }
    if mode == Mode::Multiplayer {
        if let Some(args) = &mut menu.preferences {
            args.preferences.game.rally.enabled = false;
        }
        if menu.drivers.is_empty() {
            add_multiplayer_slot(menu);
        }
        if menu.roster.is_empty() {
            menu.roster.push(0);
        }
        update_multiplayer_host(menu);
    }
    menu.roster_row = 0;
}

pub fn update_multiplayer_host(menu: &mut Menu) {
    if let (Some(profile), Some(&slot)) = (&menu.multiplayer_profile, menu.roster.first()) {
        let host = &mut menu.drivers[slot];
        host.name.clone_from(&profile.name);
        host.short_name.clone_from(&profile.short_name);
        host.primary_color = profile.primary_color;
        host.secondary_color = profile.secondary_color;
        host.helmet_color = profile.helmet_color;
        host.controller = "human".into();
        host.skill = None;
    }
}

pub fn add_multiplayer_slot(menu: &mut Menu) {
    if menu.setup_mode != Mode::Multiplayer || menu.roster.len() >= menu.driver_limit() {
        return;
    }
    let Some(mut driver) = profiles::defaults()
        .expect("bundled default profiles decode")
        .into_iter()
        .skip(1)
        .find(|candidate| {
            !menu
                .roster
                .iter()
                .any(|&i| menu.drivers[i].name == candidate.name)
        })
    else {
        return;
    };
    driver.id = profiles::new_id();
    if let Some(first) = menu.roster.first().and_then(|i| menu.drivers.get(*i)) {
        driver.car = first.car.clone();
        driver.car_index = first.car_index;
    } else {
        assign_default_car(
            std::slice::from_mut(&mut driver),
            menu.catalog.cars.iter().find(|c| c.error.is_none()),
        );
    }
    menu.roster.push(menu.drivers.len());
    menu.drivers.push(driver);
    update_multiplayer_host(menu);
    menu.dirty = true;
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Screen {
    #[default]
    Home,
    Race,
    Seasons,
    Multiplayer,
}

pub fn navigate(menu: &mut Menu, screen: Screen) {
    if screen == Screen::Race {
        menu.setup_component = if menu.setup_mode == Mode::Season {
            season_editor::ensure_draft(menu);
            // Tracks come first: an empty calendar has nothing to edit.
            if menu.selected_tracks.is_empty() {
                ComponentFocus::Track
            } else {
                ComponentFocus::Calendar
            }
        } else if menu.android_app() {
            // A single race on Android starts at its first step.
            ComponentFocus::Track
        } else {
            ComponentFocus::Format
        };
    }
    if screen == Screen::Seasons {
        season_editor::hub::refresh(menu);
    }
    menu.screen = screen;
    menu.setup_roster_focus = None;
    menu.setup_cursor = 0;
    menu.setup_actions.clear();
    menu.track_list.typing = false;
    // The grid's height differs between screens.
    if let Some(track) = menu.track {
        track_grid::reveal(menu, track);
    }
    menu.dirty = true;
}

pub fn home_selected(menu: &Menu, action: &Action) -> bool {
    menu.screen == Screen::Home
        && menu
            .setup_actions
            .get(menu.setup_cursor)
            .is_some_and(|focused| match (&focused.action, action) {
                (Action::Navigate(a), Action::Navigate(b)) => a == b,
                _ => std::mem::discriminant(&focused.action) == std::mem::discriminant(action),
            })
}

pub fn back(menu: &mut Menu) {
    // Android steps a single race back through its setup before leaving it.
    if menu.android_app() && menu.screen == Screen::Race && menu.setup_mode == Mode::Single {
        use super::touch::Step;
        let previous = match Step::of(menu.setup_component) {
            Step::Tracks => None,
            Step::Drivers => Some(ComponentFocus::Track),
            Step::Options => Some(ComponentFocus::Drivers),
        };
        if let Some(section) = previous {
            menu.setup_component = section;
            menu.setup_cursor = 0;
            menu.dirty = true;
            return;
        }
    }
    if menu.screen == Screen::Race && menu.setup_mode == Mode::Season {
        season_editor::leave(menu);
        return;
    }
    let target = match menu.screen {
        Screen::Race if menu.lobby.is_some() => {
            // Apply through the lobby's validated path, never silently discard its edits.
            if let Err(error) = lobby::action(menu, Action::LobbyApply) {
                menu.report_error(format!("{error:#}"));
            }
            return;
        }
        Screen::Race if menu.setup_mode == Mode::Season => Screen::Seasons,
        Screen::Race if menu.setup_mode == Mode::Multiplayer => Screen::Multiplayer,
        _ => Screen::Home,
    };
    navigate(menu, target);
}

/// Settings that only apply to Dynamic AI skill.
pub fn dynamic_ai(pointer: &str) -> bool {
    pointer.starts_with("/game/ai_dynamic_")
        || matches!(pointer, "/game/ai_challenge" | "/game/ai_race_adjustment")
}

/// Challenge and in-race adjustment only steer an Auto baseline.
pub fn auto_only(menu: &Menu, pointer: &str) -> bool {
    matches!(pointer, "/game/ai_challenge" | "/game/ai_race_adjustment")
        && settings(menu).game.ai_dynamic_baseline_mode
            != reverserally_engine::ai_skills::BaselineMode::Auto
}

/// Whether the AI grid shows Dynamic mode: an Auto baseline chosen from lap
/// history. Profile skills and a Manual baseline are both Fixed.
pub fn dynamic_mode(game: &reverserally_engine::settings::Game) -> bool {
    use reverserally_engine::ai_skills::{BaselineMode, Mode};
    game.ai_skill_mode == Mode::Dynamic && game.ai_dynamic_baseline_mode == BaselineMode::Auto
}

/// The value the Skill edits encode for the current state: "fixed" for
/// profile skills, "auto" for an Auto baseline, or the Manual baseline.
fn skill_value(game: &reverserally_engine::settings::Game) -> Value {
    use reverserally_engine::ai_skills::{BaselineMode, Mode};
    match (game.ai_skill_mode, game.ai_dynamic_baseline_mode) {
        (Mode::Fixed, _) => json!("fixed"),
        (Mode::Dynamic, BaselineMode::Auto) => json!("auto"),
        (Mode::Dynamic, BaselineMode::Manual) => json!(game.ai_dynamic_baseline),
    }
}

/// The Fixed Skill row's value: profile skills or the Manual baseline.
fn fixed_skill_label(game: &reverserally_engine::settings::Game) -> String {
    match skill_value(game) {
        Value::Number(baseline) => baseline.to_string(),
        _ => "Profiles".into(),
    }
}

/// The value delta for a click or Space on the Mode and Skill rows, which
/// toggles instead of stepping like an arrow.
pub const SKILL_CYCLE: i32 = 2;

/// Toggles the Mode row, as arrows step any two-choice row. Fixed resumes
/// the last Manual baseline.
fn mode_step(game: &reverserally_engine::settings::Game) -> Value {
    if dynamic_mode(game) {
        json!(game.ai_dynamic_baseline)
    } else {
        json!("auto")
    }
}

/// Steps the Fixed Skill row: arrows walk Manual baselines and stop at 0 and
/// 200, and from Profiles resume the last baseline; [`SKILL_CYCLE`] toggles
/// Profiles and the baseline.
fn fixed_skill_step(game: &reverserally_engine::settings::Game, delta: i32) -> Value {
    match skill_value(game) {
        Value::Number(_) if delta == SKILL_CYCLE => json!("fixed"),
        Value::Number(_) => {
            json!((i64::from(game.ai_dynamic_baseline) + i64::from(delta)).clamp(0, 200))
        }
        _ => json!(game.ai_dynamic_baseline),
    }
}

/// Steps the touch layout's skill mode card, which walks Profiles, Auto and
/// Manual baselines beside its own baseline cards.
fn touch_skill_step(game: &reverserally_engine::settings::Game, delta: i32) -> Value {
    use reverserally_engine::ai_skills::{BaselineMode, Mode};
    match (game.ai_skill_mode, game.ai_dynamic_baseline_mode) {
        (Mode::Fixed, _) if delta > 0 => json!("auto"),
        (Mode::Fixed, _) => json!("fixed"),
        (Mode::Dynamic, BaselineMode::Auto) if delta > 0 => json!(game.ai_dynamic_baseline),
        (Mode::Dynamic, BaselineMode::Auto) if delta < 0 => json!("fixed"),
        (Mode::Dynamic, BaselineMode::Auto) => json!("auto"),
        (Mode::Dynamic, BaselineMode::Manual) if delta == SKILL_CYCLE => json!("fixed"),
        (Mode::Dynamic, BaselineMode::Manual) => {
            json!((i64::from(game.ai_dynamic_baseline) + i64::from(delta)).clamp(0, 200))
        }
    }
}

/// Expands one race setup edit into the settings fields it changes.
pub fn race_edits(pointer: &'static str, value: Value) -> Vec<(&'static str, Value)> {
    if pointer == SKILL {
        return match value.as_str() {
            Some("fixed") => vec![(SKILL, json!("fixed"))],
            Some("auto") => vec![
                (SKILL, json!("dynamic")),
                ("/game/ai_dynamic_baseline_mode", json!("auto")),
            ],
            _ => vec![
                (SKILL, json!("dynamic")),
                ("/game/ai_dynamic_baseline_mode", json!("manual")),
                ("/game/ai_dynamic_baseline", value),
            ],
        };
    }
    let mut edits = vec![(pointer, value)];
    if pointer == "/game/weather/mode" && edits[0].1 == "random" {
        edits.push(("/game/use_track_weather", json!(true)));
    }
    if let Some(source) = reverserally_engine::settings::condition_override(pointer) {
        edits.push((source, json!(false)));
    }
    edits
}

/// Starting order and driver form only apply once several tracks make a season.
pub fn seasons_only(menu: &Menu, pointer: &str) -> bool {
    matches!(pointer, "/game/starting_order" | "/game/driver_form")
        && menu.selected_tracks.len() < 2
        && menu.setup_mode != Mode::Season
}

/// Multiplayer races always fly blue flags, whatever race setup holds.
pub fn multiplayer_only(menu: &Menu, pointer: &str) -> bool {
    pointer == "/game/blue_flags" && (menu.lobby.is_some() || menu.setup_mode == Mode::Multiplayer)
}

/// Fixed skill mode leaves Dynamic AI settings on screen but locked.
pub fn dynamic_only(menu: &Menu, pointer: &str) -> bool {
    dynamic_ai(pointer)
        && settings(menu).game.ai_skill_mode == reverserally_engine::ai_skills::Mode::Fixed
}

pub fn settings(menu: &Menu) -> reverserally_engine::settings::GameSettings {
    menu.preferences
        .as_ref()
        .map(|a| a.preferences.clone())
        .unwrap_or_default()
}

pub fn race_preferences(
    current: &reverserally_engine::settings::GameSettings,
    race: &reverserally_engine::settings::GameSettings,
) -> reverserally_engine::settings::GameSettings {
    let mut current = serde_json::to_value(current).unwrap();
    let race = serde_json::to_value(race).unwrap();
    for pointer in RACE.iter().map(|field| field.pointer).chain([
        "/game/qualifying",
        "/game/reverse_track",
        "/game/rally",
    ]) {
        *current.pointer_mut(pointer).unwrap() = race.pointer(pointer).unwrap().clone();
    }
    serde_json::from_value(current).unwrap()
}

pub fn setting_edit(menu: &Menu, index: usize, delta: i32) -> (&'static str, Value) {
    let field = RACE[index];
    let game = settings(menu).game;
    match field.pointer {
        // Touch cards edit skill mode, baseline mode and baseline apart.
        SKILL if menu.android_app() => return (SKILL, touch_skill_step(&game, delta)),
        BASELINE if menu.android_app() => {}
        SKILL => return (SKILL, mode_step(&game)),
        BASELINE => return (SKILL, fixed_skill_step(&game, delta)),
        _ => {}
    }
    step_setting(field, &serde_json::to_value(settings(menu)).unwrap(), delta)
}

/// The edit one step of a race setting makes to a settings document: the
/// pointer and its new value, before `race_edits` adds what follows from it.
/// Season rounds step their conditions through it too.
pub fn step_setting(field: Field, document: &Value, delta: i32) -> (&'static str, Value) {
    let current = field.value(document);
    let presets: Option<Vec<Value>> = match field.pointer {
        "/game/lighting/start_time" => Some(
            reverserally_engine::lighting::StartTimeChoice::PRESETS
                .into_iter()
                .map(|time| json!(time))
                .collect(),
        ),
        _ => None,
    };
    if let Some(presets) = presets {
        let source = reverserally_engine::settings::condition_override(field.pointer).unwrap();
        let selected = if document.pointer(source).unwrap().as_bool().unwrap() {
            0
        } else {
            presets
                .iter()
                .position(|value| value == &current)
                .map_or(0, |index| index + 1)
        };
        let next = (selected as i32 + delta).rem_euclid(presets.len() as i32 + 1) as usize;
        return if next == 0 {
            (source, json!(true))
        } else {
            (field.pointer, presets[next - 1].clone())
        };
    }
    let value = match field.kind {
        Kind::Boolean => json!(!current.as_bool().unwrap()),
        Kind::Integer(min, max, step) => {
            json!((current.as_i64().unwrap() + i64::from(delta) * step).clamp(min, max))
        }
        Kind::OptionalInteger(min, max, initial) => match current.as_i64() {
            None => json!(initial),
            Some(value) if value + i64::from(delta) < min => Value::Null,
            Some(value) => json!((value + i64::from(delta)).min(max)),
        },
        Kind::Decimal(min, max, step) => {
            let value = (current.as_f64().unwrap() + f64::from(delta) * step).clamp(min, max);
            json!((value * 100.).round() / 100.)
        }
        Kind::AutoDecimal(min, max, step, initial) => {
            crate::options::auto_decimal_step((min, max, step, initial), &current, delta)
        }
        Kind::Choice(choices) => {
            let selected = choices
                .iter()
                .position(|c| Some(*c) == current.as_str())
                .unwrap_or(0);
            json!(choices[(selected as i32 + delta).rem_euclid(choices.len() as i32) as usize])
        }
        Kind::NumericChoice(choices) => json!(crate::options::numeric_choice_step(
            choices,
            current.as_u64().unwrap(),
            delta
        )),
        _ => unreachable!("Unsupported race control kind"),
    };
    (field.pointer, value)
}

/// A Conditions value as race setup shows it, read from a settings document.
/// Season rounds label their conditions with it too.
pub fn condition_label(pointer: &str, document: &Value) -> String {
    let field = RACE.iter().find(|field| field.pointer == pointer).unwrap();
    if reverserally_engine::settings::condition_override(pointer)
        .is_some_and(|source| document.pointer(source).and_then(Value::as_bool) == Some(true))
    {
        return "Default".into();
    }
    let value = field.value(document);
    match value {
        Value::Bool(on) => if on { "On" } else { "Off" }.into(),
        _ if pointer == "/game/lighting/start_time" => starting_time_label(&value),
        _ => crate::options::value_label(*field, &value),
    }
}

fn starting_time_label(value: &Value) -> String {
    use reverserally_engine::lighting::{StartTime, StartTimeChoice::Fixed};
    let time: reverserally_engine::lighting::StartTimeChoice =
        serde_json::from_value(value.clone()).unwrap();
    match time {
        Fixed(StartTime::MORNING) => "Morning".into(),
        Fixed(StartTime::NOON) => "Noon".into(),
        Fixed(StartTime::AFTERNOON) => "Afternoon".into(),
        Fixed(StartTime::EVENING) => "Evening".into(),
        Fixed(StartTime::NIGHT) => "Night".into(),
        _ => time.label(),
    }
}

#[derive(Component)]
pub struct SliderFill;

fn slider_fraction(menu: &Menu, index: usize) -> f32 {
    let Kind::Integer(min, max, _) = RACE[index].kind else {
        return 0.;
    };
    let doc = serde_json::to_value(settings(menu)).unwrap();
    let value = RACE[index].value(&doc).as_i64().unwrap();
    ((value - min) as f32 / (max - min) as f32).clamp(0., 1.)
}

fn uses_slider(index: usize) -> bool {
    matches!(RACE[index].kind, Kind::Integer(..))
        && !matches!(
            RACE[index].pointer,
            "/game/lighting/start_time" | "/game/lighting/cycle_minutes" | BASELINE
        )
}

pub fn apply_setting(menu: &mut Menu, index: usize, delta: i32) {
    let (pointer, value) = setting_edit(menu, index, delta);
    let mut document = serde_json::to_value(settings(menu)).unwrap();
    for (pointer, value) in race_edits(pointer, value) {
        *document.pointer_mut(pointer).unwrap() = value;
    }
    use clap::Parser;
    let args = menu
        .preferences
        .get_or_insert_with(|| Args::parse_from(["game"]));
    args.preferences = serde_json::from_value(document).unwrap();
    // Keep the roster intact when a limit is reduced; Start explains the conflict.
}

pub fn slider_delta(menu: &Menu, index: usize, fraction: f32) -> i32 {
    let field = RACE[index];
    let Kind::Integer(min, max, step) = field.kind else {
        return 0;
    };
    let document = serde_json::to_value(settings(menu)).unwrap();
    let current = document.pointer(field.pointer).unwrap().as_i64().unwrap();
    let target = (min
        + ((f64::from(fraction.clamp(0., 1.)) * (max - min) as f64) / step as f64).round() as i64
            * step)
        .clamp(min, max);
    let delta = (target - current) as f64 / step as f64;
    if fraction <= 0. {
        delta.floor() as i32
    } else if fraction >= 1. {
        ((max - current) as f64 / step as f64).ceil() as i32
    } else {
        delta.round() as i32
    }
}

pub fn mode(menu: &mut Menu) {
    let edit = if menu.race_length() > 0 && !menu.rally() && menu.setup_mode != Mode::Multiplayer {
        RaceEdit::Rally(true)
    } else if menu.race_length() > 0 {
        RaceEdit::Unrestricted(menu.distance, true)
    } else if menu.hotlap {
        RaceEdit::Unrestricted(menu.distance, false)
    } else {
        RaceEdit::Length(menu.distance, 3)
    };
    menu.save_race_edit(edit);
}

/// Column widths and sizes for one labelled `- value +` setting row.
#[derive(Clone, Copy)]
struct RowStyle {
    label: f32,
    value: f32,
    button: f32,
    height: f32,
    text: f32,
    gap: f32,
}

impl RowStyle {
    const WIDE: Self = Self::regular(220., 145., 14.);
    const CONDITIONS: Self = Self::regular(185., 180., 15.);
    const NARROW: Self = Self::regular(141., 146., 14.);
    /// Two of these sit side by side in the AI grid under the driver list.
    // Sized for Fira Mono, 12px labels and 13px values: "Consistency" with "Profiles".
    // Both columns match; the grid abbreviates Challenge's "challenging" to fit.
    const AI_LEFT: Self = Self::grid(80., 72.);
    const AI_RIGHT: Self = Self::grid(80., 72.);

    const fn regular(label: f32, value: f32, text: f32) -> Self {
        Self {
            label,
            value,
            button: 24.,
            height: 24.,
            text,
            gap: 4.,
        }
    }
    const fn grid(label: f32, value: f32) -> Self {
        Self {
            label,
            value,
            button: 20.,
            height: layout::COMPACT_ROW_HEIGHT,
            text: 12.,
            gap: 2.,
        }
    }
    fn width(self) -> f32 {
        self.label + self.value + 2. * (self.button + self.gap)
    }
}

pub struct View<'a, 'w, 's> {
    android: bool,
    pub commands: &'a mut Commands<'w, 's>,
    pub root: Entity,
    cursor: usize,
    actions: Vec<Control>,
    pub component: Option<ComponentFocus>,
}

impl View<'_, '_, '_> {
    /// A pointer and keyboard target the caller fills: an absolute node at
    /// `rect` and whether keyboard focus is on it.
    pub fn target(&mut self, rect: [f32; 4], action: Action) -> (Entity, bool) {
        let focused = self.cursor == self.actions.len();
        let [x, y, width, height] = rect;
        let entity = self
            .commands
            .spawn((
                Button,
                action,
                Node {
                    position_type: PositionType::Absolute,
                    left: px(x),
                    top: px(y),
                    width: px(width),
                    height: px(height),
                    overflow: Overflow::clip(),
                    ..default()
                },
                ControlIndex(self.actions.len()),
                ChildOf(self.root),
            ))
            .id();
        // An outline shows focus; the caller's fill shows selection.
        if focused {
            self.commands
                .entity(entity)
                .insert(Outline::new(px(2), px(0), INK));
        }
        self.actions.push(Control {
            action,
            component: self.component,
            rect,
        });
        (entity, focused)
    }
    pub fn text(&mut self, text: impl Into<String>, x: f32, y: f32, size: f32, color: Color) {
        label(self.commands, self.root, text, x, y, size, color);
    }
    pub fn control(
        &mut self,
        text: impl Into<String>,
        rect: [f32; 4],
        action: Option<Action>,
    ) -> Option<Entity> {
        self.control_sized(text, rect, action, None)
    }

    /// [`Self::control`] with its label at `font` px.
    pub fn control_sized(
        &mut self,
        text: impl Into<String>,
        rect: [f32; 4],
        action: Option<Action>,
        font: Option<f32>,
    ) -> Option<Entity> {
        if action.is_some_and(|action| !capabilities::allows(self.android, action)) {
            return None;
        }
        let selected = action.is_some() && self.cursor == self.actions.len();
        let help_only = matches!(action, Some(Action::RaceSettingHelp(_)));
        let slider = matches!(action, Some(Action::RaceSlider(_)));
        let entity = layout::button_sized(
            self.commands,
            self.root,
            text,
            rect,
            action,
            ButtonStyle {
                selected: selected && !slider,
                outlined: true,
                color: if help_only && !selected {
                    MUTED
                } else if selected && !slider {
                    PAPER
                } else {
                    BLUE
                },
            },
            font,
        );
        if slider && selected {
            // The fill keeps the slider background, so focus needs a ring of its own.
            self.commands
                .entity(entity)
                .insert((BorderColor::all(BLUE), Outline::new(px(2), px(2), BLUE)));
        }
        if selected {
            self.commands.entity(entity).insert(KeyboardSelected);
        }
        if let Some(action) = action {
            if let Some(topic @ (tooltips::Topic::Mode | tooltips::Topic::Reverse)) =
                tooltips::topic(action)
            {
                tooltips::region(self.commands, self.root, topic, rect);
            }
            self.commands
                .entity(entity)
                .insert(ControlIndex(self.actions.len()));
            self.actions.push(Control {
                action,
                component: self.component,
                rect,
            });
        }
        Some(entity)
    }
    fn choice(&mut self, text: impl Into<String>, rect: [f32; 4], action: Action, chosen: bool) {
        if !capabilities::allows(self.android, action) {
            return;
        }
        let toggle = matches!(action, Action::ReverseTrack)
            || matches!(action, Action::RaceSetting(i, _) if RACE[i].pointer == EXTENDED_GRID.0);
        let action = Some(action);
        let focused = action.is_some() && self.cursor == self.actions.len();
        let entity = button(
            self.commands,
            self.root,
            text,
            rect,
            action,
            chosen,
            focused || toggle,
        );
        if focused && toggle {
            self.commands.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left: px(rect[0] - 3.),
                    top: px(rect[1] - 3.),
                    width: px(rect[2] + 6.),
                    height: px(rect[3] + 6.),
                    border: UiRect::all(px(2)),
                    ..default()
                },
                BorderColor::all(BLUE),
                bevy::ui::FocusPolicy::Pass,
                ChildOf(self.root),
            ));
        }
        if let Some(action) = action {
            if let Some(topic) = tooltips::topic(action) {
                tooltips::region(self.commands, self.root, topic, rect);
            }
            self.commands
                .entity(entity)
                .insert(ControlIndex(self.actions.len()));
            self.actions.push(Control {
                action,
                component: self.component,
                rect,
            });
        }
    }
    /// Pointer +/- buttons share the value field's single keyboard stop.
    pub fn row(
        &mut self,
        title: impl Into<String>,
        rects: [[f32; 4]; 3],
        actions: [Option<Action>; 3],
        fraction: Option<f32>,
    ) {
        let index = self.actions.len();
        if let Some(topic @ (tooltips::Topic::Distance | tooltips::Topic::Qualifying)) =
            actions[1].and_then(tooltips::topic)
        {
            tooltips::region(
                self.commands,
                self.root,
                topic,
                [
                    rects[0][0],
                    rects[0][1],
                    rects[2][0] + rects[2][2] - rects[0][0],
                    rects[0][3],
                ],
            );
        }
        for side in [0, 2] {
            let action = actions[side];
            let entity = button(
                self.commands,
                self.root,
                if side == 0 { "-" } else { "+" },
                rects[side],
                action,
                false,
                true,
            );
            if action.is_some() {
                self.commands.entity(entity).insert(ControlIndex(index));
            }
        }
        if let Some(entity) = self.control(title, rects[1], actions[1])
            && let Some(fraction) = fraction
        {
            let fill = self
                .commands
                .spawn((
                    SliderFill,
                    Node {
                        position_type: PositionType::Absolute,
                        left: px(0),
                        top: px(0),
                        width: percent(fraction * 100.),
                        height: percent(100),
                        ..default()
                    },
                    BackgroundColor(Color::srgb_u8(160, 181, 200)),
                    bevy::ui::FocusPolicy::Pass,
                ))
                .id();
            self.commands.entity(entity).insert_children(0, &[fill]);
        }
    }

    fn driver_skill(&mut self, menu: &Menu, profile: usize, x: f32, y: f32, width: f32) {
        if menu.setup_mode == Mode::Multiplayer {
            return;
        }
        let driver = &menu.drivers[profile];
        if driver.controller != "ai" {
            if let Some(text) = human_level(menu, profile) {
                let width = text.chars().count() as f32 * GLYPH;
                self.text(text, x, y + 3., 15., BLUE);
                tooltips::region(
                    self.commands,
                    self.root,
                    tooltips::Topic::Level,
                    [x, y, width, layout::COMPACT_ROW_HEIGHT],
                );
            }
            return;
        }
        let Some((skill, actions)) = skill_stepper(menu, profile) else {
            return;
        };
        let dynamic =
            settings(menu).game.ai_skill_mode == reverserally_engine::ai_skills::Mode::Dynamic;
        let row = self.roster_row(profile);
        self.rating_stepper(row, skill.to_string(), [x, y, width], actions, BLUE);
        let topic = if dynamic {
            tooltips::Topic::Pace
        } else {
            tooltips::Topic::ProfileSkill
        };
        tooltips::region(
            self.commands,
            self.root,
            topic,
            [x, y, width, layout::COMPACT_ROW_HEIGHT],
        );
    }

    /// A GR2 driver rating, aggression 1 to 10 or consistency 0 to 10. A
    /// race-wide override replaces every driver's rating, so it shows the
    /// override, muted and locked.
    fn driver_rating(&mut self, menu: &Menu, profile: usize, consistency: bool, x: f32, y: f32) {
        if menu.setup_mode == Mode::Multiplayer {
            return;
        }
        let Some((value, actions, overridden)) = rating_stepper(menu, profile, consistency) else {
            return;
        };
        let color = if overridden { MUTED } else { BLUE };
        let row = self.roster_row(profile);
        self.rating_stepper(row, value.to_string(), [x, y, RATING_WIDTH], actions, color);
        tooltips::region(
            self.commands,
            self.root,
            if consistency {
                tooltips::Topic::Consistency
            } else {
                tooltips::Topic::Aggression
            },
            [x, y, RATING_WIDTH, layout::COMPACT_ROW_HEIGHT],
        );
    }

    /// The control index of the driver's row, which owns its rating buttons.
    fn roster_row(&self, profile: usize) -> Option<usize> {
        self.actions
            .iter()
            .position(|c| matches!(c.action, Action::RosterDriver(i) if i == profile))
    }

    /// `- value +` for a driver rating: read-only text between pointer buttons that
    /// belong to the driver's row for focus, never a keyboard stop of their own.
    /// The three share their borders, so a row has room for three ratings.
    fn rating_stepper(
        &mut self,
        row: Option<usize>,
        value: String,
        [x, y, width]: [f32; 3],
        actions: [Option<Action>; 2],
        color: Color,
    ) {
        let height = layout::COMPACT_ROW_HEIGHT;
        button_colored(
            self.commands,
            self.root,
            value,
            [
                x + RATING_BUTTON - 2.,
                y,
                width - 2. * RATING_BUTTON + 4.,
                height,
            ],
            None,
            ButtonStyle {
                selected: false,
                outlined: true,
                color,
            },
        );
        for (action, offset, label) in [
            (actions[0], 0., "-"),
            (actions[1], width - RATING_BUTTON, "+"),
        ] {
            let entity = button(
                self.commands,
                self.root,
                label,
                [x + offset, y, RATING_BUTTON, height],
                action,
                false,
                true,
            );
            if action.is_some()
                && let Some(row) = row
            {
                self.commands.entity(entity).insert(ControlIndex(row));
            }
        }
    }

    fn compact_setting(&mut self, menu: &Menu, pointer: &str, name: &str, x: f32, y: f32) {
        let style = match self.component {
            Some(ComponentFocus::Settings | ComponentFocus::Rules) => RowStyle::WIDE,
            Some(ComponentFocus::Conditions | ComponentFocus::Season | ComponentFocus::Display) => {
                RowStyle::CONDITIONS
            }
            _ => RowStyle::NARROW,
        };
        self.setting_row(menu, pointer, name, x, y, style);
    }
    fn setting_row(
        &mut self,
        menu: &Menu,
        pointer: &str,
        name: &str,
        x: f32,
        y: f32,
        style: RowStyle,
    ) {
        // The AI grid packs two columns into the driver panel's width, so it
        // abbreviates values that the full-width rows spell out.
        let grid = self.component == Some(ComponentFocus::Ai);
        let index = RACE.iter().position(|f| f.pointer == pointer).unwrap();
        if !capabilities::allows(self.android, Action::RaceSetting(index, 1)) {
            return;
        }
        let doc = serde_json::to_value(settings(menu)).unwrap();
        let value = &RACE[index].value(&doc);
        let forced = menu.race_length() == 0
            && menu.hotlap
            && (pointer.starts_with("/consumables/")
                || matches!(
                    pointer,
                    "/game/rolling_start" | "/game/slipstream" | "/game/blue_flags"
                ));
        // The grid's Fixed Skill row picks Profiles itself.
        let skill_row = grid && matches!(pointer, SKILL | BASELINE);
        let forced = forced
            || (dynamic_only(menu, pointer) && !skill_row)
            || seasons_only(menu, pointer)
            || auto_only(menu, pointer)
            || multiplayer_only(menu, pointer);
        let title = if forced && grid {
            // The help panel explains why; the grid has no room to.
            "-".into()
        } else if forced {
            if multiplayer_only(menu, pointer) {
                "On (multiplayer)".into()
            } else if dynamic_ai(pointer) {
                "Dynamic only".into()
            } else if matches!(pointer, "/game/starting_order" | "/game/driver_form") {
                "Seasons only".into()
            } else {
                "Off (Hotlap)".into()
            }
        } else if reverserally_engine::settings::condition_override(pointer)
            .is_some_and(|source| doc.pointer(source).and_then(Value::as_bool) == Some(true))
        {
            "Default".into()
        } else if skill_row && pointer == SKILL {
            if dynamic_mode(&settings(menu).game) {
                "Dynamic"
            } else {
                "Fixed"
            }
            .into()
        } else if skill_row {
            fixed_skill_label(&settings(menu).game)
        } else {
            match value {
                Value::Null if grid => "Profiles".into(),
                Value::String(v)
                    if grid && pointer == "/game/ai_challenge" && v == "challenging" =>
                {
                    "Hard".into()
                }
                Value::Null => "Use profiles".into(),
                Value::String(_) if pointer == "/game/qualifying/start" => {
                    crate::options::value_label(RACE[index], value)
                }
                Value::Bool(v) => if *v { "On" } else { "Off" }.into(),
                Value::String(_)
                    if pointer.starts_with("/game/weather/")
                        || matches!(
                            pointer,
                            "/game/force_object_style"
                                | "/game/starting_order"
                                | "/game/driver_form"
                                | "/game/qualifying/contact_penalty"
                                | "/game/missed_checkpoints"
                        ) =>
                {
                    crate::options::value_label(RACE[index], value)
                }
                Value::Number(v) if v.as_i64() == Some(-1) => "Use damage".into(),
                _ if pointer == "/game/lighting/start_time" => starting_time_label(value),
                _ if matches!(
                    pointer,
                    "/game/extended_grid_wave_time" | "/game/rally/start_interval"
                ) =>
                {
                    crate::options::value_label(RACE[index], value)
                }
                Value::String(v) => crate::options::choice_label(v),
                Value::Number(_)
                    if pointer == "/game/lighting/cycle_minutes"
                        || pointer.starts_with("/game/weather/")
                        || matches!(RACE[index].kind, Kind::NumericChoice(_)) =>
                {
                    crate::options::value_label(RACE[index], value)
                }
                Value::Number(v) if pointer == "/consumables/fuel_use" => {
                    fuel_use_label(menu, v.as_u64().unwrap_or(0))
                }
                _ => value.to_string(),
            }
        };
        let RowStyle {
            label: label_width,
            value: value_width,
            button,
            height,
            text,
            gap,
        } = style;
        self.text(name, x, y + 3. * height / 24., text, INK);
        let value_x = x + label_width + button + gap;
        self.row(
            title,
            [
                [x + label_width, y, button, height],
                [value_x, y, value_width, height],
                [value_x + value_width + gap, y, button, height],
            ],
            [
                (!forced).then_some(Action::RaceSetting(index, -1)),
                (!forced || !self.android).then_some(if forced {
                    Action::RaceSettingHelp(index)
                } else if skill_row {
                    Action::RaceSetting(index, SKILL_CYCLE)
                } else if uses_slider(index) {
                    Action::RaceSlider(index)
                } else if matches!(RACE[index].kind, Kind::OptionalInteger(..)) {
                    // Clicking/Space toggles the override; arrows still adjust by one.
                    Action::RaceSetting(index, value.as_i64().map_or(1, |v| -v as i32 - 1))
                } else if let Kind::AutoDecimal(_, _, step, _) = RACE[index].kind {
                    // Clicking/Space toggles Auto; arrows still adjust by one step.
                    Action::RaceSetting(index, crate::options::auto_decimal_toggle(step, value))
                } else {
                    Action::RaceSetting(index, 1)
                }),
                (!forced).then_some(Action::RaceSetting(index, 1)),
            ],
            (!forced && uses_slider(index)).then(|| slider_fraction(menu, index)),
        );
        tooltips::region(
            self.commands,
            self.root,
            tooltips::Topic::Setting(index),
            [x, y, style.width(), height],
        );
    }
    fn heading(&mut self, text: &str, x: f32, y: f32) {
        self.text(text, x, y, 22., BLUE);
        line(self.commands, self.root, x, y + 29., 460.);
    }
}

/// A human's level as the roster shows it: base skill, then the course's
/// and the car's factors, as in `97 + 5T - 3C`.
fn level_text([base, track, car]: [i32; 3]) -> String {
    let part = |value: i32, unit: char| {
        format!(
            "{} {}{unit}",
            if value < 0 { '-' } else { '+' },
            value.abs()
        )
    };
    format!("{base} {} {}", part(track, 'T'), part(car, 'C'))
}

/// The level lap history gives this human on the first selected track in
/// their car; the AI's pace levels are spread around the baseline chosen
/// from it. Only adaptive AI shows it.
pub fn human_level(menu: &Menu, profile: usize) -> Option<String> {
    let driver = &menu.drivers[profile];
    let parts = menu.pair(driver).and_then(|pair| menu.levels.parts(&pair));
    let text = match (parts, menu.levels.base(&driver.id)) {
        (Some(parts), _) => Some(level_text(parts)),
        (None, Some(base)) => Some(base.to_string()),
        (None, None) => None,
    };
    text.filter(|_| menu.adaptive())
}

/// An AI driver's pace (Dynamic) or profile skill (Fixed) and the steps
/// within its range.
pub fn skill_stepper(menu: &Menu, profile: usize) -> Option<(u8, [Option<Action>; 2])> {
    let driver = &menu.drivers[profile];
    let skill = driver.skill.filter(|_| driver.controller == "ai")?;
    let dynamic =
        settings(menu).game.ai_skill_mode == reverserally_engine::ai_skills::Mode::Dynamic;
    let skill = if dynamic { driver.pace } else { skill };
    Some((
        skill,
        [
            (skill > if dynamic { 1 } else { 0 }).then_some(Action::DriverSkill(profile, -1)),
            (skill < if dynamic { 10 } else { 200 }).then_some(Action::DriverSkill(profile, 1)),
        ],
    ))
}

/// A GR2 driver rating, aggression 1 to 10 or consistency 0 to 10, its steps
/// and whether a race-wide override replaces it, locking the steps.
pub fn rating_stepper(
    menu: &Menu,
    profile: usize,
    consistency: bool,
) -> Option<(u8, [Option<Action>; 2], bool)> {
    let driver = &menu.drivers[profile];
    if driver.controller != "ai" {
        return None;
    }
    let game = settings(menu).game;
    let (value, overridden, lowest, step): (_, _, _, fn(usize, i32) -> Action) = if consistency {
        (
            driver.consistency,
            game.ai_consistency_override,
            0,
            Action::DriverConsistency,
        )
    } else {
        (
            driver.aggression,
            game.ai_aggression_override,
            1,
            Action::DriverAggression,
        )
    };
    Some(match overridden {
        Some(rating) => (rating, [None, None], true),
        None => (
            value,
            [
                (value > lowest).then_some(step(profile, -1)),
                (value < 10).then_some(step(profile, 1)),
            ],
            false,
        ),
    })
}

/// The race settings index of the Extended grid switch.
pub fn extended_grid_setting() -> usize {
    RACE.iter()
        .position(|f| f.pointer == EXTENDED_GRID.0)
        .unwrap()
}

/// Fuel use with the laps a full tank lasts on the next race's track.
fn fuel_use_label(menu: &Menu, fuel_use: u64) -> String {
    let laps = u8::try_from(fuel_use).ok().and_then(|fuel_use| {
        reverserally_engine::physics::ai::laps_per_tank(fuel_use, menu.race_track()?.lap_length)
    });
    match laps {
        Some(laps) => format!("{fuel_use} ({laps:.1} laps)"),
        None => fuel_use.to_string(),
    }
}

fn qualifying_label(menu: &Menu) -> String {
    let q = menu.qualifying();
    let unit = match q.distance {
        QualifyingDistance::Laps => "laps",
        QualifyingDistance::Minutes => "min",
    };
    if q.enabled() {
        format!("Qualifying: {} {unit}", q.length().length)
    } else {
        format!("Qualifying: Off ({unit})")
    }
}

pub fn draw(commands: &mut Commands, root: Entity, menu: &mut Menu) {
    let retained_driver_control = (integrated(menu)
        && menu.setup_component == ComponentFocus::Drivers)
        .then(|| menu.setup_actions.get(menu.setup_cursor))
        .flatten()
        .filter(|control| control.component == Some(ComponentFocus::Drivers))
        .and_then(|control| driver_control_key(control.action));
    let title = match menu.screen {
        Screen::Home => "ReverseRally",
        Screen::Race if menu.lobby.is_some() || menu.setup_mode == Mode::Multiplayer => {
            "Multiplayer race setup"
        }
        Screen::Race if menu.setup_mode == Mode::Season => "Season setup",
        Screen::Race => "Race",
        Screen::Seasons => "Seasons",
        Screen::Multiplayer => "Multiplayer",
    };
    let wide = integrated(menu);
    let root = if wide {
        commands
            .spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left: px(RACE_X),
                    top: px(0),
                    width: px(RACE_WIDTH),
                    height: px(770),
                    ..default()
                },
                ChildOf(root),
            ))
            .id()
    } else {
        root
    };
    // Right-aligned controls follow the right edge of the wider race canvas.
    let right_shift = if wide { RACE_WIDTH - 1040. } else { 0. };
    let mut v = View {
        android: menu.android_app(),
        commands,
        root,
        // While typing a search, the box shows focus and no control does.
        cursor: if wide && menu.track_list.typing {
            usize::MAX
        } else {
            menu.setup_cursor
        },
        actions: Vec::new(),
        component: None,
    };
    v.text(title, 35., 18., 28., RED);
    line(v.commands, root, 25., 65., 990. + right_shift);
    match menu.screen {
        Screen::Home => {
            let refreshing = menu.assets_busy();
            for (i, (name, action)) in [
                ("Race", Action::Navigate(Screen::Race)),
                ("Multiplayer", Action::Navigate(Screen::Multiplayer)),
                ("Seasons", Action::Navigate(Screen::Seasons)),
                ("Editor", Action::OpenEditor(super::editing::Target::Blank)),
                ("Settings", Action::Options),
                ("Add assets", Action::AddAssets),
                ("Exit", Action::Exit),
            ]
            .into_iter()
            .filter(|(_, action)| capabilities::allows(menu.android_app(), *action))
            .enumerate()
            {
                let rect = if v.android {
                    [250., 105. + i as f32 * 120., 540., 110.]
                } else {
                    [320., 105. + i as f32 * 80., 400., 52.]
                };
                v.control(
                    name,
                    rect,
                    (!refreshing || matches!(action, Action::Exit)).then_some(action),
                );
            }
            if !v.android {
                for (i, (name, action)) in [
                    ("Replays", Action::Replays),
                    (
                        if refreshing {
                            "Refreshing..."
                        } else {
                            "Refresh assets"
                        },
                        Action::RefreshAssets,
                    ),
                    ("Help", Action::OpenHelp),
                    ("Credits", Action::OpenCredits),
                ]
                .into_iter()
                .filter(|(_, action)| capabilities::allows(false, *action))
                .enumerate()
                {
                    v.control(
                        name,
                        [
                            320. + (i % 2) as f32 * 210.,
                            570. + (i / 2) as f32 * 48.,
                            190.,
                            36.,
                        ],
                        (!refreshing).then_some(action),
                    );
                }
            }
            v.text(
                format!("Build {}", reverserally_core::BUILD_VERSION),
                35.,
                735.,
                14.,
                BLUE,
            );
            if !v.android && capabilities::DESKTOP {
                for (name, x, action) in [
                    ("Discord", 755., Action::OpenDiscord),
                    ("GitHub", 885., Action::OpenGitHub),
                ] {
                    v.control(name, [x, 722., 120., 36.], (!refreshing).then_some(action));
                }
            }
            #[cfg(not(target_os = "android"))]
            if let Some(panel) = super::update::panel(&menu.update) {
                super::update::details(v.commands, root, &panel);
                if panel.notes_button {
                    v.control(
                        "Release notes",
                        super::update::NOTES_BUTTON,
                        Some(Action::OpenUpdateNotes),
                    );
                }
                v.control(panel.button, super::update::BUTTON, panel.action);
            }
            #[cfg(not(target_os = "android"))]
            if menu.update_notes {
                super::update::notes_dialog(v.commands, root, &menu.update);
            }
        }
        Screen::Seasons => season_editor::hub::draw(&mut v, menu),
        Screen::Multiplayer => {
            v.control(
                "Host race",
                [280., 170., 480., 52.],
                Some(Action::Navigate(Screen::Race)),
            );
            v.control(
                "Join race",
                [280., 245., 480., 52.],
                Some(Action::BrowseRaces),
            );
            v.control(
                "Edit multiplayer profile",
                [280., 320., 480., 52.],
                Some(Action::EditMultiplayerProfile),
            );
        }
        Screen::Race => race_picker(&mut v, menu),
    }
    v.component = None;
    if menu.screen != Screen::Home {
        v.control("Back", [35., 715., 140., 38.], Some(Action::Back));
    }
    if menu.screen == Screen::Race {
        let start_width = if season_editor::race_setups::available(menu) {
            use season_editor::race_setups::Edit;
            // Keep the left column free for both lines of track details.
            // Leave room for "Start series · 1024" on the right.
            let width = 72.;
            let step = width + 10.;
            v.control(
                "Save",
                [RIGHT_X, 715., width, 38.],
                Some(Action::RaceSetups(Edit::Open(true))),
            );
            v.control(
                "Load",
                [RIGHT_X + step, 715., width, 38.],
                Some(Action::RaceSetups(Edit::Open(false))),
            );
            RIGHT_WIDTH - 2. * step
        } else {
            290.
        };
        let season = menu.modals.season_races.is_some();
        let start_label = if !season && menu.allows_series() && menu.selected_tracks.len() > 1 {
            format!("Start series · {}", menu.selected_tracks.len())
        } else {
            "Start".into()
        };
        v.control(
            if menu.lobby.is_some() {
                "Apply setup"
            } else if menu.setup_mode == Mode::Multiplayer {
                if menu.selected_tracks.len() > 1 {
                    "Host series"
                } else {
                    "Host race"
                }
            } else if season {
                "Start season"
            } else {
                &start_label
            },
            [RIGHT_X + RIGHT_WIDTH - start_width, 715., start_width, 38.],
            menu.valid_setup().then_some(if menu.lobby.is_some() {
                Action::LobbyApply
            } else if menu.setup_mode == Mode::Multiplayer {
                Action::LanEosHost
            } else {
                Action::Start
            }),
        );
    }
    if integrated(menu)
        && !menu.modals.folder_dropdown
        && !menu.modals.car_dropdown
        && menu.modals.driver_picker.is_none()
        && menu.modals.profile_editor.is_none()
        && menu.modals.driver_stats.is_none()
        && menu.modals.info_page.is_none()
        && menu.modals.notices.is_empty()
        && !menu.modals.lan_open
        && !menu.modals.random_tracks.open
    {
        let [x, y, width, height] = menu.setup_component.bounds_in(menu);
        v.commands.spawn((
            ComponentBox,
            Node {
                position_type: PositionType::Absolute,
                left: px(x),
                top: px(y),
                width: px(width),
                height: px(height),
                border: UiRect::all(px(2)),
                ..default()
            },
            BorderColor::all(BLUE),
            bevy::ui::FocusPolicy::Pass,
            ChildOf(root),
        ));
    }
    // A shorter final page changes list indices; retain auxiliary focus by action.
    if let Some(key) = retained_driver_control
        && let Some(index) = v.actions.iter().position(|control| {
            control.component == Some(ComponentFocus::Drivers)
                && driver_control_key(control.action) == Some(key)
        })
    {
        menu.setup_component_cursors[ComponentFocus::Drivers as usize] = v.actions[..index]
            .iter()
            .filter(|control| control.component == Some(ComponentFocus::Drivers))
            .count();
    }
    menu.setup_actions = v.actions;
    // A list row stepped into view takes keyboard focus once drawn.
    if let Some(target) = menu.modals.row_focus.take()
        && let Some(index) = menu
            .setup_actions
            .iter()
            .position(|control| target.matches(control.action))
    {
        focus_control(menu, index);
        menu.dirty = true;
    }
    if !menu.setup_actions.is_empty() {
        menu.setup_cursor = menu.setup_cursor.min(menu.setup_actions.len() - 1);
    }
    normalize_focus(menu);
    tooltips::draw(commands, root, menu);
}

/// Race settings rows sit as close as the Rules rows below them.
const RACE_SETTINGS_STEP: f32 = 31.;

const RACE_SETTINGS: &[(&str, &str)] = &[
    ("/consumables/fuel_use", "Fuel use"),
    ("/consumables/tyre_wear", "Tyre wear"),
    ("/consumables/damage", "Damage"),
    ("/consumables/terminal_damage", "Terminal damage"),
    ("/consumables/car_collision_damage", "Car damage"),
    ("/consumables/scenery_collision_damage", "Scenery damage"),
    ("/consumables/fuel_mass", "Fuel mass (kg)"),
];

const RULES: &[(&str, &str)] = &[
    ("/game/rewind", "Rewind"),
    ("/game/missed_checkpoints", "Missed checkpoints"),
    ("/game/blue_flags", "Blue flags"),
    ("/game/recovery", "Recovery"),
    ("/game/rolling_start", "Rolling start"),
    ("/game/slipstream", "Slipstream"),
    ("/game/extended_grid_wave_time", "Grid wave time"),
    ("/game/qualifying/start", "Qualifying start"),
    ("/game/qualifying/contact_penalty", "Collision penalty"),
    ("/game/rally/start_interval", "Start gap (s)"),
];

/// Race setup's Mode row edits skill mode, baseline mode and baseline together:
/// Dynamic is an Auto baseline; Fixed is a Manual baseline or profile skills.
pub const SKILL: &str = "/game/ai_skill_mode";
/// Fixed mode's Skill row, in Challenge's place: a Manual baseline or
/// Profiles, edited through [`SKILL`].
pub const BASELINE: &str = "/game/ai_dynamic_baseline";
const FIXED_SKILL: (&str, &str) = (BASELINE, "Skill");

/// Column-major, so Down from the bottom of the left column continues on the
/// right. Dynamic mode's cells; [`ai_cells`] gives the ones shown.
pub const AI_GRID: [[(&str, &str); 4]; 2] = [
    [
        (SKILL, "Mode"),
        ("/game/ai_challenge", "Challenge"),
        ("/game/ai_race_adjustment", "In-race"),
        ("/game/ai_dynamic_range", "Range"),
    ],
    [
        ("/game/ai_catch_up", "Catch-up"),
        ("/game/ai_consistency_override", "Consistency"),
        ("/game/ai_aggression_override", "Aggression"),
        ("/game/ai_skill_randomisation", "Randomness"),
    ],
];
const AI_GRID_Y: f32 = 572.;

/// The AI grid's cells for the current mode: Fixed shows Skill where
/// Dynamic shows Challenge, which only steers an Auto baseline.
pub fn ai_cells(menu: &Menu) -> [[(&'static str, &'static str); 4]; 2] {
    let mut cells = AI_GRID;
    if !dynamic_mode(&settings(menu).game) {
        cells[0][1] = FIXED_SKILL;
    }
    cells
}

const SEASON: &[(&str, &str)] = &[
    ("/game/starting_order", "Starting order"),
    ("/game/driver_form", "Driver form"),
];

const TRACK_DISPLAY: &[(&str, &str)] = &[
    ("/game/force_object_style", "Object style"),
    ("/game/start_finish_line", "Start / finish line"),
    ("/game/draw_starting_grid", "Starting grid"),
];

const EXTENDED_GRID: (&str, &str) = ("/game/extended_starting_grid", "Extended grid");
fn rule_fields(menu: &Menu) -> impl Iterator<Item = &'static (&'static str, &'static str)> + '_ {
    RULES.iter().filter(|(pointer, _)| match *pointer {
        // Each season round keeps its own.
        "/game/qualifying/start" | "/game/qualifying/contact_penalty" | "/game/rolling_start"
            if menu.setup_mode == Mode::Season =>
        {
            false
        }
        "/game/extended_grid_wave_time" | "/game/rolling_start" | "/game/blue_flags" => {
            !menu.rally()
        }
        "/game/rally/start_interval" => {
            menu.rally()
                || menu.qualifying().start
                    == reverserally_engine::settings::QualifyingStart::Staggered
        }
        "/game/qualifying/start" => !menu.rally(),
        "/game/qualifying/contact_penalty" => {
            !menu.rally() && (menu.race_length() > 0 || menu.hotlap)
        }
        _ => true,
    })
}

fn race_picker(v: &mut View<'_, '_, '_>, menu: &Menu) {
    let tabs: &[(RaceTab, &str, f32)] = if menu.setup_mode == Mode::Season {
        &[
            (RaceTab::CarsTracks, "Tracks & drivers", 390.),
            (RaceTab::Calendar, "Calendar", 620.),
            (RaceTab::Settings, "Rules", 850.),
        ]
    } else {
        &[
            (RaceTab::CarsTracks, "Cars & tracks", 620.),
            (RaceTab::Settings, "Settings", 850.),
        ]
    };
    for &(tab, name, x) in tabs {
        v.choice(
            name,
            [x, 20., 215., 34.],
            Action::RaceTab(tab),
            menu.setup_component.tab() == tab,
        );
    }
    match menu.setup_component.tab() {
        RaceTab::Calendar => season_editor::draw(v, menu),
        RaceTab::CarsTracks => cars_tracks(v, menu),
        RaceTab::Settings => race_settings(v, menu),
    }
    if menu.setup_component.tab() != RaceTab::CarsTracks && menu.roster.len() > menu.driver_limit()
    {
        v.text(
            if menu.setup_mode == Mode::Multiplayer {
                "Remove drivers to fit the lobby."
            } else {
                "Reduce drivers or enable extended grid."
            },
            190.,
            728.,
            14.,
            RED,
        );
    }
}

fn cars_tracks(v: &mut View<'_, '_, '_>, menu: &Menu) {
    // Season rounds set their own format on the Calendar tab.
    if menu.setup_mode != Mode::Season {
        race_format(v, menu);
    }
    tracks_and_drivers(v, menu);
}

/// Season setup has no race format block, so its track picker starts higher
/// and runs taller.
pub fn track_shift(menu: &Menu) -> f32 {
    if menu.setup_mode == Mode::Season {
        155.
    } else {
        0.
    }
}

pub fn track_folder_rect(menu: &Menu) -> [f32; 4] {
    let [x, y, width, height] = TRACK_FOLDER_RECT;
    [x, y - track_shift(menu), width, height]
}

pub fn track_random_rect(menu: &Menu) -> [f32; 4] {
    let [x, y, width, height] = TRACK_RANDOM_RECT;
    [x, y - track_shift(menu), width, height]
}

fn race_format(v: &mut View<'_, '_, '_>, menu: &Menu) {
    v.component = Some(ComponentFocus::Format);
    v.text("Race format", 35., 85., 22., BLUE);
    let mode = if menu.rally() {
        "Rally stage"
    } else if menu.race_length() > 0 {
        "Race"
    } else if menu.hotlap {
        "Hotlap"
    } else {
        "Practice"
    };
    v.control(
        format!("Mode: {mode}"),
        [35., 115., 430., 26.],
        Some(Action::RaceMode),
    );
    v.choice(
        "Reverse",
        [475., 115., 150., 26.],
        Action::ReverseTrack,
        settings(menu).game.reverse_track,
    );
    if menu.race_length() > 0 {
        let unit = match menu.distance {
            RaceDistance::Laps => "laps",
            RaceDistance::Minutes => "min + 2 laps",
            RaceDistance::Kilometers => "km",
        };
        v.text("Race distance", 35., 150., 15., BLUE);
        v.text("Qualifying distance", 350., 150., 15., BLUE);
        v.row(
            format!("{} {unit}", menu.race_length()),
            [
                [35., 174., 24., 26.],
                [64., 174., 242., 26.],
                [311., 174., 24., 26.],
            ],
            [
                (menu.race_length() > 1).then_some(Action::Laps(-1)),
                Some(Action::Distance),
                Some(Action::Laps(1)),
            ],
            None,
        );
        let q = menu.qualifying();
        v.row(
            qualifying_label(menu).trim_start_matches("Qualifying: "),
            [
                [350., 174., 24., 26.],
                [379., 174., 217., 26.],
                [601., 174., 24., 26.],
            ],
            [
                (q.enabled() && !menu.rally()).then_some(Action::QualifyingLength(-1)),
                (!menu.rally()).then_some(Action::QualifyingDistance),
                (!menu.rally()).then_some(Action::QualifyingLength(1)),
            ],
            None,
        );
    }
}

fn tracks_and_drivers(v: &mut View<'_, '_, '_>, menu: &Menu) {
    let shift = track_shift(menu);
    v.component = Some(ComponentFocus::Track);
    v.text("Track", 35., 240. - shift, 22., BLUE);
    v.text(
        format!("{} selected", menu.selected_tracks.len()),
        112.,
        244. - shift,
        16.,
        MUTED,
    );
    let [x, y, width, height] = TRACK_CLEAR_RECT;
    v.control(
        "Clear",
        [x, y - shift, width, height],
        (menu.multi_track() && !menu.selected_tracks.is_empty()).then_some(Action::ClearTracks),
    );
    v.control(
        "Random...",
        track_random_rect(menu),
        Some(Action::OpenRandomTracks),
    );
    v.control("<", [35., 270. - shift, 30., 30.], Some(Action::Folder(-1)));
    v.control(
        track_grid::folder_label(menu),
        track_folder_rect(menu),
        Some(Action::OpenFolders),
    );
    v.control(">", [300., 270. - shift, 30., 30.], Some(Action::Folder(1)));
    let [x, y, width, height] = TRACK_SEARCH_RECT;
    track_grid::search_box(v.commands, v.root, menu, [x, y - shift, width, height]);
    // The focused track is outlined only while keyboard focus is on the grid.
    let focused = (!menu.track_list.typing
        && menu.setup_component == ComponentFocus::Track
        && menu
            .setup_actions
            .get(menu.setup_cursor)
            .is_none_or(|c| matches!(c.action, Action::Track(_))))
    .then_some(menu.track)
    .flatten();
    for (track, rect, entity) in track_grid::draw(
        v.commands,
        v.root,
        menu,
        track_grid::setup_area(menu),
        focused,
    ) {
        v.commands
            .entity(entity)
            .insert(ControlIndex(v.actions.len()));
        v.actions.push(Control {
            action: Action::Track(track),
            component: v.component,
            rect,
        });
    }
    track_details(v, menu);
    v.component = Some(ComponentFocus::Drivers);
    let right = RIGHT_X + RIGHT_WIDTH;
    let profiles = settings(menu).game.ai_skill_mode == reverserally_engine::ai_skills::Mode::Fixed;
    let skill_width = if profiles {
        SKILL_RATING_WIDTH
    } else {
        RATING_WIDTH
    };
    let aggression_x = right - REMOVE_WIDTH - RATING_GAP - RATING_WIDTH;
    let consistency_x = aggression_x - RATING_GAP - RATING_WIDTH;
    let skill_x = consistency_x - RATING_GAP - skill_width;
    let car_x = RIGHT_X + 60.;
    let picker_x = car_x + 34.;
    let drivers = menu.roster.len();
    let limit = menu.driver_limit();
    let heading = format!("Drivers ({drivers}/{limit})");
    if drivers > limit {
        v.text(
            format!("{heading} · Remove {}", drivers - limit),
            RIGHT_X,
            85.,
            16.,
            RED,
        );
    } else {
        v.text(heading, RIGHT_X, 85., 20., BLUE);
    }
    v.text("Name", RIGHT_X, 115., 15., BLUE);
    v.text("Car", car_x, 115., 15., BLUE);
    // Headings centre over their columns and explain them on hover.
    let mut heading = |text: &str, x: f32, width: f32, topic: Option<tooltips::Topic>| {
        let glyphs = text.chars().count() as f32;
        v.text(text, x + (width - glyphs * GLYPH) / 2., 115., 15., BLUE);
        if let Some(topic) = topic {
            tooltips::region(v.commands, v.root, topic, [x, 112., width, 22.]);
        }
    };
    if menu.setup_mode == Mode::Multiplayer {
        heading("Role", skill_x, skill_width, None);
    } else {
        let (title, topic) = if profiles {
            ("Skill", tooltips::Topic::ProfileSkill)
        } else {
            ("Pace", tooltips::Topic::Pace)
        };
        heading(title, skill_x, skill_width, Some(topic));
        heading(
            "Con",
            consistency_x,
            RATING_WIDTH,
            Some(tooltips::Topic::Consistency),
        );
        heading(
            "Agg",
            aggression_x,
            RATING_WIDTH,
            Some(tooltips::Topic::Aggression),
        );
    }
    for (row, &profile) in menu
        .roster
        .iter()
        .enumerate()
        .skip(menu.roster_page() * ROSTER_ROWS)
        .take(ROSTER_ROWS)
    {
        let driver = &menu.drivers[profile];
        let name = menu
            .catalog
            .cars
            .iter()
            .find(|c| c.path == driver.car && c.index == driver.car_index)
            .map_or("Choose car", |c| c.name.as_str());
        let y = 135. + (row % ROSTER_ROWS) as f32 * 26.;
        v.control(
            if menu.setup_mode == Mode::Multiplayer && row > 0 {
                format!("#{}", row + 1)
            } else {
                driver.short_name.clone()
            },
            [RIGHT_X, y, 55., 26.],
            Some(Action::RosterDriver(profile)),
        );
        layout::roster_car_thumbnail(v.commands, v.root, menu, profile, [car_x, y + 1., 30., 24.]);
        v.control(
            name,
            [picker_x, y, CAR_PICKER_WIDTH, 26.],
            Some(Action::OpenCars(profile)),
        );
        if menu.setup_mode == Mode::Multiplayer {
            // Guests take the first free places; host AI keeps the rest.
            v.text(
                match row {
                    0 => "Host",
                    r if r < reverserally_net::lan::MEMBER_LIMIT => "Open",
                    _ => "Host AI",
                },
                skill_x,
                y + 5.,
                15.,
                BLUE,
            );
        }
        v.driver_skill(menu, profile, skill_x, y + 2., skill_width);
        v.driver_rating(menu, profile, true, consistency_x, y + 2.);
        v.driver_rating(menu, profile, false, aggression_x, y + 2.);
        // A capital sits on the box's centre line; a lowercase x sits low.
        v.control_sized(
            "X",
            [right - REMOVE_WIDTH, y, REMOVE_WIDTH, 26.],
            (menu.setup_mode != Mode::Multiplayer || row > 0)
                .then_some(Action::RemoveRaceDriver(profile)),
            Some(16.),
        );
    }
    let grid_setting = extended_grid_setting();
    // Hosting always races on the extended grid.
    if !menu.rally() && menu.setup_mode != Mode::Multiplayer {
        v.choice(
            "Extended grid",
            [right - 150., 82., 150., 24.],
            Action::RaceSetting(grid_setting, 1),
            settings(menu).game.extended_starting_grid,
        );
    }
    if menu.roster.is_empty() {
        v.text("Select drivers below.", RIGHT_X, 145., 16., INK);
    }
    if menu.setup_mode == Mode::Multiplayer {
        v.control(
            "Add driver",
            [RIGHT_X, 483., 185., 30.],
            (menu.roster.len() < menu.driver_limit()).then_some(Action::AddMultiplayerSlot),
        );
    } else {
        for (kind, title, x, width) in [
            (driver_picker::Kind::Human, "Add human", RIGHT_X, 150.),
            (driver_picker::Kind::Ai, "Add AI", RIGHT_X + 157.5, 120.),
        ] {
            v.control(
                title,
                [x, 483., width, 30.],
                driver_picker::can_add(menu, kind).then_some(Action::QuickAddDriver(kind)),
            );
        }
        if !menu.android_app() {
            v.control(
                "Add...",
                [right - 120., 483., 120., 30.],
                Some(Action::OpenDriverPicker(driver_picker::Mode::Manage)),
            );
        }
    }
    v.text("Match:", RIGHT_X, 457., 15., BLUE);
    let can_match = menu.roster_car_to_match().is_some();
    for (label, x, action) in [
        ("Cars", RIGHT_X + 55., Action::MatchRosterCars),
        ("Pack", RIGHT_X + 117., Action::MatchRosterPack),
    ] {
        v.control(label, [x, 453., 56., 24.], can_match.then_some(action));
    }
    let pages = menu.roster.len().div_ceil(ROSTER_ROWS);
    if pages > 1 {
        v.control(
            "<",
            [right - 96., 453., 30., 24.],
            Some(Action::RosterPage(-1)),
        );
        v.text(
            format!("{}/{pages}", menu.roster_page() + 1),
            right - 62.,
            458.,
            15.,
            BLUE,
        );
        v.control(
            ">",
            [right - 30., 453., 30., 24.],
            Some(Action::RosterPage(1)),
        );
    }
    ai_grid(v, menu);
}

/// The focused track's full name and marks, and why it cannot start, beside Back.
fn track_details(v: &mut View<'_, '_, '_>, menu: &Menu) {
    let Some(i) = menu.track else {
        return;
    };
    let Some(track) = menu.catalog.tracks.get(i) else {
        return;
    };
    let mut facts = vec![track.name.clone()];
    if track.error.is_none() {
        facts.push(if track.gr2 { "GR2" } else { "GR1" }.into());
        if !track.pit_crews && track_grid::needs_pit_crews(menu) {
            facts.push("no pit crews".into());
        }
        if !track.ai_route {
            facts.push("no AI route".into());
        }
    }
    // About fifty characters fit before the right column.
    let text: String = facts.join(" · ").chars().take(50).collect();
    v.text(text, 190., 717., 14., INK);
    if let Some(problem) = menu.track_problem(i) {
        v.text(
            problem.chars().take(50).collect::<String>(),
            190.,
            736.,
            14.,
            RED,
        );
    }
}

/// Ordinal labels for the points grid.
pub fn place(place: usize) -> String {
    let suffix = match (place % 10, place % 100) {
        (1, 11) | (2, 12) | (3, 13) => "th",
        (1, _) => "st",
        (2, _) => "nd",
        (3, _) => "rd",
        _ => "th",
    };
    format!("{place}{suffix}")
}

/// One points stepper: the value between - and +, at most 100.
fn points_row(v: &mut View<'_, '_, '_>, value: u32, field: usize, x: f32, y: f32) {
    v.row(
        value.to_string(),
        [
            [x, y, 22., 22.],
            [x + 26., y, 40., 22.],
            [x + 70., y, 22., 22.],
        ],
        [
            (value > 0).then_some(Action::RacePoints(field, -1)),
            Some(Action::RacePoints(field, 0)),
            (value < 100).then_some(Action::RacePoints(field, 1)),
        ],
        None,
    );
}

/// The points each position and bonus earns: three columns of positions
/// with the bonuses beneath. Edits apply to new races and seasons.
fn points(v: &mut View<'_, '_, '_>, menu: &Menu, x: f32, y: f32) {
    let points = settings(menu).points;
    v.heading("Points", x, y);
    let rows = points.positions.len().div_ceil(3);
    for (i, &value) in points.positions.iter().enumerate() {
        let left = x + (i / rows) as f32 * POINTS_COLUMN;
        let top = y + 45. + (i % rows) as f32 * 27.;
        v.text(place(i + 1), left, top + 4., 14., INK);
        points_row(v, value, i, left + 44., top);
    }
    let top = y + 55. + rows as f32 * 27.;
    for (i, (name, value)) in [
        ("Fastest lap", points.fastest_lap),
        ("Led a lap", points.lead_lap),
        ("Most laps led", points.most_laps_led),
        ("Pole", points.pole),
    ]
    .into_iter()
    .enumerate()
    {
        // The second bonus column lines up with the last points column.
        let (left, stepper) = if i % 2 == 0 {
            (x, x + 130.)
        } else {
            (x + 240., x + 2. * POINTS_COLUMN + 44.)
        };
        let top = top + (i / 2) as f32 * 27.;
        v.text(name, left, top + 4., 14., INK);
        points_row(v, value, points.positions.len() + i, stepper, top);
    }
}

/// The width of a points column: a place and its stepper.
const POINTS_COLUMN: f32 = 160.;

fn race_settings(v: &mut View<'_, '_, '_>, menu: &Menu) {
    let (left, right) = (SETTINGS_X + 35., SETTINGS_X + 540.);
    v.component = Some(ComponentFocus::Settings);
    v.heading("Race settings", left, 85.);
    for (row, (pointer, name)) in RACE_SETTINGS.iter().enumerate() {
        v.compact_setting(
            menu,
            pointer,
            name,
            left,
            130. + row as f32 * RACE_SETTINGS_STEP,
        );
    }
    v.component = Some(ComponentFocus::Rules);
    v.heading("Rules", left, 360.);
    for (row, (pointer, name)) in rule_fields(menu).enumerate() {
        v.compact_setting(menu, pointer, name, left, 405. + row as f32 * 31.);
    }
    // Season rounds set their own conditions; track display stays with race
    // setup and the in-race Display menu.
    if menu.setup_mode == Mode::Season {
        v.component = Some(ComponentFocus::Season);
        v.heading("Season", right, 85.);
        setting_rows(v, menu, SEASON, right, 130.);
        points(v, menu, right, 215.);
        return;
    }
    v.component = Some(ComponentFocus::Conditions);
    v.heading("Conditions", right, 85.);
    condition_rows(v, menu, right, 130., 35.);
    v.component = Some(ComponentFocus::Season);
    v.heading("Season", right, 420.);
    setting_rows(v, menu, SEASON, right, 465.);
    v.component = Some(ComponentFocus::Display);
    v.heading("Track display", right, 550.);
    setting_rows(v, menu, TRACK_DISPLAY, right, 595.);
}

/// Two columns of four AI settings beneath the driver list. Rows keep their
/// places when a setting does not apply; it shows locked instead of closing up.
fn ai_grid(v: &mut View<'_, '_, '_>, menu: &Menu) {
    v.component = Some(ComponentFocus::Ai);
    v.text("AI", RIGHT_X, 540., 20., BLUE);
    let right_x = RIGHT_X + RIGHT_WIDTH - RowStyle::AI_RIGHT.width();
    for (column, (x, style)) in [(RIGHT_X, RowStyle::AI_LEFT), (right_x, RowStyle::AI_RIGHT)]
        .into_iter()
        .enumerate()
    {
        for (row, (pointer, name)) in ai_cells(menu)[column].iter().enumerate() {
            v.setting_row(menu, pointer, name, x, AI_GRID_Y + row as f32 * 32., style);
        }
    }
}

/// Lays out the visible fields one row apart, closing gaps left by hidden ones.
fn setting_rows(v: &mut View<'_, '_, '_>, menu: &Menu, fields: &[(&str, &str)], x: f32, y: f32) {
    let config = settings(menu);
    for (row, (pointer, name)) in fields
        .iter()
        .filter(|(pointer, _)| {
            RACE.iter()
                .any(|f| f.pointer == *pointer && f.visible(&config))
        })
        .enumerate()
    {
        v.compact_setting(menu, pointer, name, x, y + row as f32 * 35.);
    }
}

fn condition_rows(v: &mut View<'_, '_, '_>, menu: &Menu, x: f32, y: f32, spacing: f32) {
    let config = settings(menu);
    let fields = [
        ("/game/lighting/start_time", "Starting time"),
        ("/game/lighting/cycle_minutes", "Day/night cycle"),
        ("/game/weather/mode", "Weather mode"),
        ("/game/weather/preset", "Weather"),
        ("/game/weather/scenario", "Forecast"),
        ("/game/weather/cycle_minutes", "Weather cycle"),
        ("/game/weather/variability", "Weather variability"),
        ("/game/use_track_weather", "Use track weather"),
        ("/game/weather/rain_chance", "Rain chance"),
    ];
    let mut rows = 0;
    for (pointer, name) in fields {
        let field = RACE.iter().find(|field| field.pointer == pointer).unwrap();
        if !field.visible(&config)
            || (pointer == "/game/use_track_weather"
                && config.game.weather.mode != reverserally_engine::weather::Mode::Random)
        {
            continue;
        }
        let name = if pointer == "/game/weather/preset"
            && config.game.weather.mode == reverserally_engine::weather::Mode::Scenario
        {
            "Starting weather"
        } else {
            name
        };
        v.compact_setting(menu, pointer, name, x, y + rows as f32 * spacing);
        rows += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::Parser;

    fn menu() -> Menu {
        Menu {
            preferences: Some(Args::parse_from(["game"])),
            laps: 5,
            ..default()
        }
    }

    fn field(pointer: &str) -> usize {
        RACE.iter().position(|f| f.pointer == pointer).unwrap()
    }

    #[test]
    fn explicit_conditions_override_and_persist_only_their_own_track_default() {
        let fixture = test_fixture::Fixture::new();
        let path = fixture.0.join("track-default-settings.json");
        reverserally_engine::settings::load(&path, true).unwrap();
        let mut menu = menu();
        menu.preferences.as_mut().unwrap().settings_file = Some(path.clone());
        menu.save_race_edit(RaceEdit::Setting(field("/game/lighting/start_time"), 1));
        menu.wait_for_save();
        let saved = reverserally_engine::settings::read(&path).unwrap();
        assert!(!saved.game.use_track_time);
        assert!(saved.game.use_track_weather);
        assert_eq!(saved.game.lighting, settings(&menu).game.lighting);
        menu.save_race_edit(RaceEdit::Setting(field("/game/weather/rain_chance"), 1));
        menu.wait_for_save();
        assert!(
            reverserally_engine::settings::read(&path)
                .unwrap()
                .game
                .use_track_weather
        );
        assert!(settings(&menu).game.use_track_weather);
        menu.save_race_edit(RaceEdit::Setting(field("/game/use_track_weather"), 1));
        menu.wait_for_save();
        assert!(
            !reverserally_engine::settings::read(&path)
                .unwrap()
                .game
                .use_track_weather
        );
        assert!(!settings(&menu).game.use_track_time);
    }

    #[test]
    fn modes_keep_independent_setup_without_reverting_global_preferences() {
        let mut menu = menu();
        menu.selected_tracks = vec![1];
        apply_setting(&mut menu, field("/consumables/fuel_use"), 25);
        switch_mode(&mut menu, Mode::Season);
        menu.selected_tracks = vec![2, 3];
        menu.laps = 20;
        apply_setting(&mut menu, field("/consumables/fuel_use"), 35);
        menu.preferences.as_mut().unwrap().preferences.sound.volume = 42;
        switch_mode(&mut menu, Mode::Single);
        assert_eq!(menu.selected_tracks, [1]);
        assert_eq!(menu.laps, 5);
        assert_eq!(settings(&menu).consumables.fuel_use, 25);
        assert_eq!(settings(&menu).sound.volume, 42);
        switch_mode(&mut menu, Mode::Season);
        assert_eq!(menu.selected_tracks, [2, 3]);
        assert_eq!(menu.laps, 20);
        assert_eq!(settings(&menu).consumables.fuel_use, 60);
    }

    #[test]
    fn race_controls_write_settled_values_and_restore_saved_ones_on_failure() {
        let fixture = test_fixture::Fixture::new();
        let path = fixture.0.join("setup.json");
        reverserally_engine::settings::load(&path, true).unwrap();
        let mut menu = menu();
        menu.preferences.as_mut().unwrap().settings_file = Some(path.clone());
        let fuel = field("/consumables/fuel_use");
        let saved_fuel = || {
            reverserally_engine::settings::read(&path)
                .unwrap()
                .consumables
                .fuel_use
        };
        let ms = Duration::from_millis;
        menu.save_race_edit(RaceEdit::Setting(fuel, 45));
        assert_eq!(settings(&menu).consumables.fuel_use, 45);
        menu.poll_saves(ms(1000), false);
        // Another change within half a second restarts the wait.
        menu.save_race_edit(RaceEdit::Setting(fuel, 5));
        menu.poll_saves(ms(1400), false);
        menu.poll_saves(ms(1899), false);
        assert!(!menu.save_in_progress());
        assert_eq!(saved_fuel(), 0);
        menu.poll_saves(ms(1900), false);
        assert!(menu.save_in_progress());
        menu.wait_for_save();
        assert_eq!(settings(&menu).consumables.fuel_use, 50);
        assert_eq!(saved_fuel(), 50);
        menu.save_race_edit(RaceEdit::Setting(fuel, -5));
        menu.wait_for_save();
        assert_eq!(saved_fuel(), 45);
        let original = fs::read(&path).unwrap();
        menu.preferences.as_mut().unwrap().settings_file = Some(fixture.0.clone());
        menu.save_race_edit(RaceEdit::Setting(fuel, 10));
        assert_eq!(settings(&menu).consumables.fuel_use, 55);
        menu.wait_for_save();
        assert_eq!(settings(&menu).consumables.fuel_use, 45);
        assert!(!menu.modals.notices.is_empty());
        assert_eq!(fs::read(path).unwrap(), original);
    }

    #[test]
    fn home_navigation_is_separate_and_hotlap_disables_consumables() {
        let mut app = App::new();
        app.insert_resource(menu())
            .init_resource::<reverserally_core::preview::State>()
            .add_systems(Update, paint);
        app.world_mut().resource_mut::<Menu>().dirty = true;
        app.update();
        let actions = &app.world().resource::<Menu>().setup_actions;
        assert_eq!(
            actions.len(),
            if super::capabilities::DESKTOP { 12 } else { 9 }
        );
        assert!(matches!(actions[0].action, Action::Navigate(Screen::Race)));
        assert!(matches!(
            actions[1].action,
            Action::Navigate(Screen::Multiplayer)
        ));
        assert!(matches!(
            actions[2].action,
            Action::Navigate(Screen::Seasons)
        ));
        let editor = usize::from(super::capabilities::DESKTOP);
        if super::capabilities::DESKTOP {
            assert!(matches!(
                actions[3].action,
                Action::OpenEditor(super::super::editing::Target::Blank)
            ));
            assert_eq!(actions[3].rect[2..], actions[2].rect[2..]);
            assert_eq!(actions[3].rect[2..], actions[4].rect[2..]);
            assert!(matches!(actions[10].action, Action::OpenDiscord));
            assert!(matches!(actions[11].action, Action::OpenGitHub));
        }
        assert!(matches!(actions[3 + editor].action, Action::Options));
        assert!(matches!(actions[4 + editor].action, Action::Exit));
        assert!(matches!(actions[5 + editor].action, Action::Replays));
        assert!(matches!(actions[6 + editor].action, Action::RefreshAssets));
        assert!(matches!(actions[7 + editor].action, Action::OpenHelp));
        assert!(matches!(actions[8 + editor].action, Action::OpenCredits));
        {
            let mut menu = app.world_mut().resource_mut::<Menu>();
            navigate(&mut menu, Screen::Race);
            select_tab(&mut menu, RaceTab::Settings);
            mode(&mut menu);
            assert!(menu.rally());
            mode(&mut menu);
            assert!(menu.hotlap && menu.race_length() == 0);
        }
        app.update();
        for action in &app.world().resource::<Menu>().setup_actions {
            if let Action::RaceSetting(index, _) | Action::RaceSlider(index) = &action.action {
                assert!(!RACE[*index].pointer.starts_with("/consumables/"));
            }
        }
        let mut menu = app.world_mut().resource_mut::<Menu>();
        mode(&mut menu);
        assert!(!menu.hotlap && menu.race_length() == 0);
        mode(&mut menu);
        assert!(menu.race_length() > 0);
        back(&mut menu);
        assert_eq!(menu.screen, Screen::Home);
    }
}

#[cfg(test)]
#[path = "setup_navigation_tests.rs"]
mod navigation_tests;
