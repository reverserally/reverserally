//! The read-only view of the menu that UI scripts wait for and check.
use super::*;

/// The menu as a UI script reads it: the screen, the front notice's title and
/// message, the open car picker's highlighted pack and car, the selected
/// tracks in order, the race roster as (name, human, car name), race setup's
/// focus and the race lobby.
pub struct ScriptView {
    pub screen: &'static str,
    pub notice: Option<String>,
    pub notice_message: Option<String>,
    pub car_picker: Option<(String, Option<String>)>,
    pub tracks: Vec<String>,
    pub drivers: Vec<(String, bool, String)>,
    pub focus: Option<ScriptFocus>,
    pub lobby: Option<ScriptLobby>,
}

/// The race lobby: this machine's role, the shared setup's state, this
/// member's vote and what it can do now, and every member's place.
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct ScriptLobby {
    pub role: &'static str,
    /// Every race connection is up: the host's to each guest, a guest's to
    /// the host.
    pub connected: bool,
    /// This machine has checked the build and assets of the current setup.
    pub verified: bool,
    pub editing: bool,
    pub starting: bool,
    pub can_ready: bool,
    /// This member's Ready vote for the current setup.
    pub ready: bool,
    pub can_start: bool,
    pub can_choose_car: bool,
    /// The host's invitation is ready to share.
    pub invitation: bool,
    pub track: Option<String>,
    pub message: String,
    pub members: Vec<ScriptMember>,
}

/// A driver place held by a lobby member.
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct ScriptMember {
    pub name: String,
    pub car: String,
    pub ready: bool,
    /// `ready`, `not_ready`, `reserved` (left during a race) or `incompatible`.
    pub state: &'static str,
    pub you: bool,
    pub host: bool,
    /// The member's profile has reached the setup. Until it has, the host
    /// changes the setup again, which clears every Ready vote.
    pub profile: bool,
    /// The member has seen the current setup, so it is in the lobby rather
    /// than still in the last race.
    pub current: bool,
}

/// Race setup's keyboard focus: its component, the focused control, the
/// settings path and value it edits, and the 1-based roster row of a focused
/// driver.
pub struct ScriptFocus {
    pub component: &'static str,
    pub setting: Option<&'static str>,
    pub value: Option<serde_json::Value>,
    pub control: String,
    pub roster_row: Option<usize>,
}

fn script_focus(menu: &Menu) -> Option<ScriptFocus> {
    use setup::ComponentFocus as C;
    if !setup::integrated(menu) {
        return None;
    }
    let control = menu.setup_actions.get(menu.setup_cursor)?;
    let component = match control.component()? {
        C::Format => "format",
        C::Track => "track",
        C::Drivers => "drivers",
        C::Ai => "ai",
        C::Settings => "settings",
        C::Rules => "rules",
        C::Conditions => "conditions",
        C::Season => "season",
        C::Display => "display",
        C::Calendar => "calendar",
        C::Round => "round",
    };
    let (setting, value) = match control.action {
        Action::RaceSetting(i, _) | Action::RaceSlider(i) | Action::RaceSettingHelp(i) => {
            let field = crate::options::RACE[i];
            let document = serde_json::to_value(setup::settings(menu)).unwrap_or_default();
            (
                Some(field.pointer),
                document.pointer(field.pointer).cloned(),
            )
        }
        // A round's conditions; the calendar draws their values per round.
        Action::EditSeason(season_editor::Edit::Condition(_, pointer, _)) => (Some(pointer), None),
        _ => (None, None),
    };
    let roster_row = match control.action {
        Action::RosterDriver(i) | Action::OpenCars(i) | Action::RemoveRaceDriver(i) => {
            menu.roster.iter().position(|&d| d == i).map(|row| row + 1)
        }
        _ => None,
    };
    Some(ScriptFocus {
        component,
        setting,
        value,
        control: format!("{:?}", control.action),
        roster_row,
    })
}

pub fn script_view(world: &World) -> Option<ScriptView> {
    let menu = world.get_resource::<Menu>()?;
    // The lobby draws over the screen beneath it, except while the host edits.
    let screen = if menu.lobby.as_ref().is_some_and(|s| !s.editing) {
        "lobby"
    } else {
        match menu.screen {
            setup::Screen::Home => "home",
            setup::Screen::Race => "race_setup",
            setup::Screen::Seasons => "seasons",
            setup::Screen::Multiplayer => "multiplayer",
        }
    };
    let car_name = |driver: &Driver| {
        menu.catalog
            .cars
            .iter()
            .find(|car| car.path == driver.car && car.index == driver.car_index)
            .map_or_else(
                || {
                    driver
                        .car
                        .file_stem()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .into_owned()
                },
                |car| car.name.clone(),
            )
    };
    Some(ScriptView {
        screen,
        notice: menu
            .modals
            .notices
            .front()
            .map(|notice| notice.title.clone()),
        notice_message: menu
            .modals
            .notices
            .front()
            .map(|notice| notice.message.clone()),
        car_picker: menu.modals.car_dropdown.then(|| {
            let cars = menu.picker_cars();
            let pack = menu
                .car_files()
                .get(menu.modals.car_file)
                .and_then(|&i| cars[i].path.file_stem())
                .map_or_else(String::new, |stem| stem.to_string_lossy().into_owned());
            let car = menu
                .modals
                .car_tier
                .then(|| {
                    menu.car
                        .and_then(|i| cars.get(i))
                        .map(|car| car.name.clone())
                })
                .flatten();
            (pack, car)
        }),
        tracks: menu
            .selected_tracks
            .iter()
            .filter_map(|&i| menu.catalog.tracks.get(i))
            .map(|track| track.name.clone())
            .collect(),
        drivers: menu
            .roster
            .iter()
            .filter_map(|&i| menu.drivers.get(i))
            .map(|driver| {
                (
                    driver.name.clone(),
                    driver.skill.is_none(),
                    car_name(driver),
                )
            })
            .collect(),
        focus: script_focus(menu),
        lobby: menu.lobby.as_ref().map(lobby::Screen::script_view),
    })
}

/// The real menu for a UI script test, from `args`' catalog and data folder,
/// with the keyboard, track grid, paint and save systems the window runs. Its
/// window starts unfocused, behind other windows.
pub fn script_app(args: &Args) -> Result<App> {
    let mut app = App::new();
    // Saves wait for a pause in edits, measured in real time.
    app.add_plugins((bevy::time::TimePlugin, bevy::input::InputPlugin))
        .insert_resource(launch::prepare_menu(args)?)
        .init_resource::<reverserally_core::preview::State>()
        .add_message::<AppExit>()
        .add_systems(
            Update,
            (
                poll_menu_saves,
                keyboard,
                (track_grid::place_caret, buttons).chain(),
                paint,
            )
                .chain(),
        );
    {
        let mut menu = app.world_mut().resource_mut::<Menu>();
        // The race would get the test runner's own arguments.
        menu.launch_args = launch::forwarded_args(Vec::new());
        menu.dirty = true;
    }
    app.world_mut().spawn(Window {
        focused: false,
        ..default()
    });
    // The game shows Home only once boot has painted it.
    app.update();
    Ok(app)
}

/// The track of the race the menu is about to start once Start went through,
/// or the notice that stopped it.
pub fn pending_track(world: &World) -> std::result::Result<Option<PathBuf>, String> {
    let Some(menu) = world.get_resource::<Menu>() else {
        return Ok(None);
    };
    if let Some(notice) = menu.modals.notices.front() {
        return Err(format!("{}: {}", notice.title, notice.message));
    }
    Ok(menu.pending.as_ref().and_then(|args| args.track.clone()))
}
