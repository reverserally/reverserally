//! The standings screen over the pause menu or the results: the race as it
//! stands, each driver's laps and the season around the race. Presentation
//! only; it never changes race state, results or the season.
use super::*;
mod model;
mod touch;
mod view;

pub(super) use model::Summary;

/// Drivers per page of a table, as the results page them.
pub(super) const DRIVERS_PER_PAGE: usize = 12;

pub use reverserally_core::race_flow::{StandingsState as State, StandingsView as View};

/// Row buttons, which select a driver and open their details.
#[derive(Component)]
pub struct DriverRow {
    pub driver: usize,
    pub zebra: bool,
}

/// Tab buttons; the active one stays highlighted in `on`.
#[derive(Component)]
pub struct Tab {
    pub active: bool,
    pub on: Color,
}

const SELECTED: Color = Color::srgba(1., 1., 1., 0.1);
const HOVERED: Color = Color::srgba(1., 1., 1., 0.07);
const TAB: Color = Color::srgba(1., 1., 1., 0.08);
const TAB_HOVERED: Color = Color::srgba(1., 1., 1., 0.16);

/// The session has a field to show: races, qualifying and rally stages.
pub(super) fn available(sim: &Simulation, flow: &Flow) -> bool {
    sim.race.is_some() && !flow.network_pause
}

/// The season views exist for a championship of more than one round.
pub(super) fn season_views(season: Option<&reverserally_core::menu_shared::Season>) -> bool {
    season.is_some_and(|season| season.championship())
}

/// Places, poles and fastest laps for the results' season page, with this
/// round counted; None for a rally, a single race or a season never saved,
/// which has no earlier rounds to count.
pub(super) fn summary(
    sim: &Simulation,
    flow: &Flow,
    season: &reverserally_core::menu_shared::Season,
) -> Option<Summary> {
    (!season.rally() && season_views(Some(season)) && season.saved_config().is_some())
        .then(|| model::summary(&view::counted_table(sim, flow, season, None, true)))
}

fn views(season: bool) -> &'static [View] {
    if season {
        &[View::Race, View::Championship, View::Points, View::Rounds]
    } else {
        &[View::Race]
    }
}

/// The local driver the camera follows starts selected.
fn first_selection(sim: &Simulation, follow: Option<usize>) -> usize {
    follow
        .filter(|&i| i < sim.current.count)
        .or_else(|| (0..sim.current.count).find(|&i| !sim.bridge.ai[i]))
        .unwrap_or(0)
}

/// The rows of the current view in their order, for moving the selection.
fn order(
    sim: &Simulation,
    flow: &Flow,
    season: Option<&reverserally_core::menu_shared::Season>,
    positions: reverserally_engine::settings::HudPositions,
    view: View,
) -> Vec<usize> {
    let field = model::field(sim, positions);
    if view == View::Race {
        return field.map_or_else(|| (0..sim.current.count).collect(), |f| f.order());
    }
    season
        .map(|season| view::season_table(sim, flow, season, field.as_ref()))
        .map_or_else(
            || (0..sim.current.count).collect(),
            |table| table.rows.iter().map(|row| row.driver).collect(),
        )
}

/// Applies a standings action. Returns false for any other action.
fn act(
    flow: &mut Flow,
    action: Action,
    rows: &[usize],
    season: bool,
    follow: impl FnOnce() -> usize,
) -> bool {
    if action == Action::OpenStandings {
        flow.standings = Some(State::new(follow()));
        return true;
    }
    if let Action::StandingsCountRace(count) = action {
        if flow.standings.is_some() && season {
            flow.standings_count_race = count;
        }
        return true;
    }
    let Some(state) = flow.standings.as_mut() else {
        return false;
    };
    let step = |state: &mut State, delta: isize| {
        if let Some(index) = rows.iter().position(|&i| i == state.selected) {
            let next = (index as isize + delta).clamp(0, rows.len() as isize - 1);
            state.selected = rows[next as usize];
        } else if let Some(&first) = rows.first() {
            state.selected = first;
        }
    };
    match action {
        Action::CloseStandings => {
            if state.detail {
                state.detail = false;
                state.back = 0;
            } else {
                flow.standings = None;
            }
        }
        Action::StandingsView(view) if views(season).contains(&view) => {
            if state.view != view {
                state.back = 0;
            }
            state.view = view;
            state.detail = false;
        }
        Action::StandingsDriver(driver) => {
            state.selected = driver;
            state.detail = true;
            state.back = 0;
        }
        Action::StandingsDrivers(next) => {
            step(state, if next { 1 } else { -1 } * DRIVERS_PER_PAGE as isize);
        }
        Action::StandingsStep(next) => {
            step(state, if next { 1 } else { -1 });
            state.back = 0;
        }
        Action::StandingsShift(later) => {
            state.back = if later {
                state.back.saturating_sub(1)
            } else {
                state.back + 1
            };
        }
        _ => return false,
    }
    true
}

fn cycle(flow: &mut Flow, delta: isize, season: bool) {
    let Some(state) = flow.standings.as_mut() else {
        return;
    };
    let views = views(season);
    let index = views.iter().position(|&v| v == state.view).unwrap_or(0) as isize;
    let next = views[(index + delta).rem_euclid(views.len() as isize) as usize];
    if next != state.view {
        state.back = 0;
    }
    state.view = next;
    state.detail = false;
}

type Context<'w> = (
    Option<Res<'w, reverserally_core::menu_shared::Season>>,
    Option<Res<'w, crate::hud::modern::Preferences>>,
    Option<Res<'w, reverserally_core::render_shared::ViewState>>,
    Option<Res<'w, reverserally_core::options_state::Editor>>,
);

/// Keyboard, button and hover input while the standings are open. Runs
/// before the race frame, which must see neither the keys nor the action:
/// Escape here goes back, never resumes the race or leaves the results.
pub fn input(
    mut flow: ResMut<Flow>,
    mut keys: ResMut<ButtonInput<Key>>,
    mut physical: ResMut<ButtonInput<KeyCode>>,
    window: Single<&Window>,
    sim: NonSend<Simulation>,
    context: Context<'_>,
    rows: Query<(&Interaction, &DriverRow), Changed<Interaction>>,
) {
    let (season, hud, view, options) = context;
    if !matches!(flow.phase, Phase::Paused | Phase::Results)
        || flow.confirmation.is_some()
        || flow.save_dialog.is_some()
        || sim.playback.is_some()
        || options.is_some_and(|editor| editor.open)
    {
        return;
    }
    let positions = hud.map(|hud| hud.positions()).unwrap_or_default();
    let season_views = season_views(season.as_deref());
    let current_view = flow.standings.as_ref().map(|state| state.view);
    let rows_for = |flow: &Flow, view: View| order(&sim, flow, season.as_deref(), positions, view);
    if let Some(action) = flow.action {
        let standings_action = matches!(
            action,
            Action::OpenStandings
                | Action::CloseStandings
                | Action::StandingsView(_)
                | Action::StandingsDriver(_)
                | Action::StandingsDrivers(_)
                | Action::StandingsStep(_)
                | Action::StandingsShift(_)
                | Action::StandingsCountRace(_)
        );
        if standings_action {
            flow.action = None;
            if action == Action::OpenStandings && !available(&sim, &flow) {
                return;
            }
            let rows = current_view.map_or_else(Vec::new, |view| rows_for(&flow, view));
            let follow = view.as_ref().map(|view| view.follow_player);
            act(&mut flow, action, &rows, season_views, || {
                first_selection(&sim, follow)
            });
            // From the results' season page they open on the season.
            if action == Action::OpenStandings
                && flow.phase == Phase::Results
                && flow.results_page == ResultsPage::Season
                && season_views
                && let Some(state) = flow.standings.as_mut()
            {
                state.view = View::Championship;
            }
            limit_back(&mut flow, &sim, season.as_deref(), positions);
            keys.clear();
            physical.clear();
            return;
        }
    }
    let Some(state) = flow.standings.clone() else {
        return;
    };
    if window.focused {
        for (interaction, row) in &rows {
            if matches!(interaction, Interaction::Hovered | Interaction::Pressed)
                && let Some(state) = flow.standings.as_mut()
                && !state.detail
            {
                state.selected = row.driver;
            }
        }
    }
    if !window.focused {
        return;
    }
    let pressed = |key: Key| keys.just_pressed(key);
    let action = if pressed(Key::Escape) || pressed(Key::Backspace) {
        Some(Action::CloseStandings)
    } else if pressed(Key::Tab) {
        let back = keys.pressed(Key::Shift);
        cycle(&mut flow, if back { -1 } else { 1 }, season_views);
        None
    } else if pressed(Key::ArrowUp) || pressed(Key::ArrowDown) {
        Some(Action::StandingsStep(pressed(Key::ArrowDown)))
    } else if pressed(Key::ArrowLeft) || pressed(Key::ArrowRight) {
        Some(Action::StandingsShift(pressed(Key::ArrowRight)))
    } else if (pressed(Key::Character("b".into())) || pressed(Key::Character("B".into())))
        && state.view.season()
    {
        Some(Action::StandingsCountRace(!flow.standings_count_race))
    } else if let Some(delta) = reverserally_core::input::menu_page_delta(&keys) {
        Some(Action::StandingsDrivers(delta > 0))
    } else if reverserally_core::input::confirm_pressed(&keys) {
        Some(if state.detail {
            Action::CloseStandings
        } else {
            Action::StandingsDriver(state.selected)
        })
    } else {
        None
    };
    if let Some(action) = action {
        let rows = rows_for(&flow, state.view);
        act(&mut flow, action, &rows, season_views, || state.selected);
        limit_back(&mut flow, &sim, season.as_deref(), positions);
    }
    // Every press belongs to the standings while they are open, hotkeys
    // too; held keys stay held so Shift+Tab works.
    keys.clear();
    physical.clear();
}

/// Shifting to earlier laps or rounds stops at the first.
fn limit_back(
    flow: &mut Flow,
    sim: &Simulation,
    season: Option<&reverserally_core::menu_shared::Season>,
    positions: reverserally_engine::settings::HudPositions,
) {
    let limit = view::max_back(sim, flow, season, positions);
    if let Some(state) = flow.standings.as_mut() {
        state.back = state.back.min(limit);
    }
}

/// Row and tab highlights follow the selection and hover without
/// rebuilding the screen, so controller focus stays where it is.
pub fn highlight(
    flow: Res<Flow>,
    mut rows: Query<(&DriverRow, &Interaction, &mut BackgroundColor), Without<Tab>>,
    mut tabs: Query<(&Tab, &Interaction, &mut BackgroundColor), Without<DriverRow>>,
) {
    let selected = flow.standings.as_ref().map(|state| state.selected);
    for (row, interaction, mut background) in &mut rows {
        let color = if selected == Some(row.driver) {
            SELECTED
        } else if *interaction == Interaction::Hovered {
            HOVERED
        } else if row.zebra {
            ui_theme::ZEBRA
        } else {
            Color::NONE
        };
        if background.0 != color {
            background.0 = color;
        }
    }
    for (tab, interaction, mut background) in &mut tabs {
        let color = if tab.active {
            tab.on
        } else if *interaction == Interaction::Hovered {
            TAB_HOVERED
        } else {
            TAB
        };
        if background.0 != color {
            background.0 = color;
        }
    }
}

/// Everything the screen depends on, so it rebuilds only when that changes.
/// The selection is left out unless it changes the page: highlights follow
/// it in place.
pub(super) fn key(
    sim: &Simulation,
    flow: &Flow,
    season: Option<&reverserally_core::menu_shared::Season>,
    positions: reverserally_engine::settings::HudPositions,
) -> Option<String> {
    let state = flow.standings.as_ref()?;
    let page = if state.detail {
        state.selected
    } else {
        order(sim, flow, season, positions, state.view)
            .iter()
            .position(|&i| i == state.selected)
            .unwrap_or(0)
            / DRIVERS_PER_PAGE
    };
    Some(format!(
        "standings-{:?}-{}-{page}-{}-{}",
        state.view, state.detail, state.back, flow.standings_count_race
    ))
}

pub(super) struct Screen<'a> {
    pub sim: &'a Simulation,
    pub flow: &'a Flow,
    pub season: Option<&'a reverserally_core::menu_shared::Season>,
    pub cards: Option<&'a Cards>,
    pub positions: reverserally_engine::settings::HudPositions,
    pub ai_skills: bool,
}

pub(super) fn paint(commands: &mut Commands, root: Entity, screen: &Screen<'_>) {
    view::paint(commands, root, screen);
}

/// The phone layout of the same screen.
pub(super) fn touch(ui: &mut reverserally_core::touch_ui::Ui, root: Entity, screen: &Screen<'_>) {
    touch::draw(ui, root, screen);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn open(rows: &[usize]) -> Flow {
        let mut flow = Flow::new(true);
        flow.phase = Phase::Paused;
        assert!(act(&mut flow, Action::OpenStandings, rows, true, || 2));
        flow
    }

    #[test]
    fn standings_open_on_the_followed_driver_and_back_out_one_level_at_a_time() {
        let rows = [2, 0, 1];
        let mut flow = open(&rows);
        assert_eq!(flow.standings, Some(State::new(2)));
        act(&mut flow, Action::StandingsStep(true), &rows, true, || 0);
        assert_eq!(flow.standings.as_ref().unwrap().selected, 0);
        act(&mut flow, Action::StandingsStep(true), &rows, true, || 0);
        act(&mut flow, Action::StandingsStep(true), &rows, true, || 0);
        assert_eq!(
            flow.standings.as_ref().unwrap().selected,
            1,
            "stops at the end"
        );
        act(&mut flow, Action::StandingsDriver(0), &rows, true, || 0);
        act(&mut flow, Action::StandingsShift(false), &rows, true, || 0);
        let state = flow.standings.clone().unwrap();
        assert!(state.detail);
        assert_eq!((state.selected, state.back), (0, 1));
        act(&mut flow, Action::CloseStandings, &rows, true, || 0);
        let state = flow.standings.clone().unwrap();
        assert!(!state.detail);
        assert_eq!(state.back, 0);
        act(&mut flow, Action::CloseStandings, &rows, true, || 0);
        assert_eq!(flow.standings, None);
        assert_eq!(flow.phase, Phase::Paused, "back returns to the pause menu");
    }
}
