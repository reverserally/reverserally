//! Menu state and shared widgets for the main window.
//! Launch preparation, session transitions, input, layout and modals are scoped below.
#[cfg(feature = "android-spike")]
pub mod asset_import;
pub mod asset_refresh;
pub mod capabilities;
pub mod credits;
pub mod discovery;
pub mod driver_picker;
pub mod editing;
pub use editing::{show, start_test_drive};
pub mod launch;
pub mod levels;
pub mod lobby;
pub mod model;
pub mod persistence;
pub mod request;
pub mod script_view;
pub use script_view::{pending_track, script_app, script_view};
pub mod track_grid;
pub mod track_picker;
pub use launch::{
    apply_starting_grid, configure_round_args, driver_roster, forwarded_args, run, skill_roster,
};
pub mod session;
pub use session::{
    DrivingError, MenuCamera, NextMultiplayerRace, NextRace, ReturnToHome, ReturnToMenu, Season,
    Session, idle_updates, menu_active, menu_updates, poll_menu_saves, sync_options, transition,
};
pub mod input;
pub use input::{act, buttons, hover_car, keyboard, page, right_click};
pub mod layout;
pub mod setup;
pub mod tooltips;
pub mod touch;
#[cfg(not(target_os = "android"))]
pub mod update;
pub use layout::{ButtonStyle, button, button_colored, label, line, paint};
pub use reverserally_core::window_state::scale_ui as resize;
pub mod modals;
pub use modals::{InfoPage, modal_panel};
#[cfg(test)]
mod multiplayer_ui_tests;
#[cfg(test)]
mod tests;
use reverserally_core::Args;
#[path = "car_picker.rs"]
pub mod car_picker;
#[path = "profile_car_preview.rs"]
pub mod profile_car_preview;
#[path = "profile_editor.rs"]
pub mod profile_editor;
#[path = "season_editor.rs"]
pub mod season_editor;
use anyhow::{Context, Result, ensure};
use bevy::{
    input::keyboard::Key,
    prelude::*,
    window::{ExitCondition, PresentMode},
};
pub use profile_editor::EditAction;
#[cfg(test)]
use reverserally_core::test_fixture;
use reverserally_engine::physics::world::MAX_DRIVERS;
use reverserally_engine::physics::world::driver_limit;
pub use reverserally_engine::profiles::read as load_drivers;
use reverserally_engine::profiles::{self, Driver};
use reverserally_engine::settings::{QualifyingDistance, QualifyingSettings, RaceDistance};
use serde::Deserialize;
use std::{ffi::OsString, fs, path::PathBuf, time::Duration};

pub const PAPER: Color = Color::srgb_u8(220, 230, 238);
pub const INK: Color = Color::srgb_u8(0, 55, 76);
pub const BLUE: Color = Color::srgb_u8(0, 108, 150);
pub const MUTED: Color = Color::srgb_u8(151, 174, 192);
pub const RED: Color = Color::srgb_u8(197, 28, 30);
pub const CAR_ROWS: usize = 7;
pub const FOLDER_ROWS: usize = 7;
pub const PROFILE_ROWS: usize = 7;
pub const ROSTER_ROWS: usize = 12;

/// Uses system randomness so menu choices do not consume race RNG.
fn random_index(count: usize) -> Result<usize> {
    if count == 1 {
        return Ok(0);
    }
    let count = count as u64;
    // Reject the incomplete interval to give each index the same probability.
    let threshold = count.wrapping_neg() % count;
    loop {
        let mut bytes = [0; 8];
        getrandom::fill(&mut bytes).map_err(|error| anyhow::anyhow!("{error}"))?;
        let value = u64::from_le_bytes(bytes);
        if value >= threshold {
            return Ok((value % count) as usize);
        }
    }
}

#[derive(Clone, Deserialize)]
pub struct Entry {
    pub path: PathBuf,
    pub name: String,
    pub group: String,
    #[serde(default)]
    pub index: u32,
    #[serde(default)]
    pub error: Option<String>,
    #[serde(default)]
    pub stats: Option<reverserally_engine::car_performance::Measurements>,
    #[serde(default)]
    pub grid_slots: usize,
    #[serde(default)]
    pub hd: bool,
    /// The HD model brings its own wheel style, head or texture; see the car picker's options.
    #[serde(default)]
    pub hd_wheels: bool,
    #[serde(default)]
    pub hd_head: bool,
    #[serde(default)]
    pub hd_texture: bool,
    /// Track facts the list marks. An entry without them, such as a track that
    /// failed to decode, is not marked as lacking a route or crews.
    #[serde(default)]
    pub gr2: bool,
    #[serde(default = "yes")]
    pub ai_route: bool,
    #[serde(default = "yes")]
    pub pit_crews: bool,
    /// The track's AI lap length, or 0 when unknown.
    #[serde(default)]
    pub lap_length: u32,
}

fn yes() -> bool {
    true
}

#[derive(Default, Deserialize)]
pub struct Catalog {
    pub cars: Vec<Entry>,
    pub tracks: Vec<Entry>,
    pub warnings: Vec<String>,
    pub groups: Vec<String>,
}

pub fn drivers_for_menu(path: &std::path::Path, car: Option<&Entry>) -> Result<Vec<Driver>> {
    let loaded = profiles::load(path)?;
    for warning in &loaded.warnings {
        eprintln!("Profile warning: {warning}");
    }
    let mut drivers = loaded.drivers;
    assign_default_car(&mut drivers, car);
    Ok(drivers)
}

pub fn assign_default_car(drivers: &mut [Driver], car: Option<&Entry>) {
    if let Some(car) = car {
        for driver in drivers.iter_mut().filter(|d| d.car.as_os_str().is_empty()) {
            driver.car = car.path.clone();
            driver.car_index = car.index;
        }
    }
}

pub fn default_drivers(car: Option<&Entry>) -> Vec<Driver> {
    let mut drivers = reverserally_engine::profiles::defaults().unwrap();
    assign_default_car(&mut drivers, car);
    drivers
}

#[derive(Default, Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuFocus {
    Profiles,
    Roster,
    #[default]
    Tracks,
}

#[derive(Resource, Default)]
pub struct Menu {
    pub tooltips: tooltips::State,
    pub screen: setup::Screen,
    pub setup_cursor: usize,
    pub setup_actions: Vec<setup::Control>,
    pub setup_component: setup::ComponentFocus,
    pub setup_component_cursors: [usize; setup::ComponentFocus::COUNT],
    pub setup_roster_focus: Option<Action>,
    /// The racing driver whose rating steppers the touch roster shows.
    pub touch_ratings: Option<usize>,
    pub setup_mode: setup::Mode,
    pub setup_drafts: [Option<setup::Draft>; 3],
    pub lobby: Option<lobby::Screen>,
    pub discovery: Option<discovery::Screen>,
    pub modals: modals::State,
    pub catalog: Catalog,
    pub catalog_revision: u64,
    pub roster_car_images: Vec<(usize, Handle<Image>)>,
    pub asset_refresh: Option<reverserally_core::loading::Task<Catalog>>,
    /// The refresh lists files the editor saved; success needs no notice.
    pub quiet_refresh: bool,
    #[cfg(feature = "android-spike")]
    pub asset_import: Option<asset_import::State>,
    pub groups: Vec<String>,
    pub car: Option<usize>,
    pub track: Option<usize>,
    pub selected_tracks: Vec<usize>,
    pub car_page: usize,
    pub track_list: track_grid::State,
    pub focus: MenuFocus,
    pub status: String,
    pub pending: Option<Args>,
    pub quit_requested: bool,
    pub pending_season: Option<Season>,
    pub log: PathBuf,
    pub launch_args: Vec<OsString>,
    pub dirty: bool,
    pub laps: u32,
    pub hotlap: bool,
    pub distance: RaceDistance,
    pub minutes: u32,
    pub kilometers: u32,
    pub drivers: Vec<Driver>,
    pub offline_drivers: Option<Vec<Driver>>,
    pub multiplayer_drivers: Vec<Driver>,
    pub multiplayer_profile: Option<Driver>,
    pub multiplayer_join: Option<Args>,
    pub roster: Vec<usize>,
    pub driver_slot: usize,
    pub roster_row: usize,
    pub driver_settings: PathBuf,
    /// One look per car, shared by every driver; saved beside the profiles.
    pub car_setups: reverserally_engine::car_setups::CarSetups,
    pub profiles_need_reload: bool,
    pub profile_page: usize,
    pub preferences: Option<Args>,
    pub option_revision: u64,
    pub levels: levels::Levels,
    pub saves: persistence::Saves,
    /// A screen change or session start waiting for pending edits.
    pub after_save: Option<Action>,
    /// Open the editor in the next menu transition.
    pub editor_request: Option<reverserally_core::editor_handoff::Request>,
    #[cfg(not(target_os = "android"))]
    pub update: update::State,
    /// The full release notes are open over Home.
    #[cfg(not(target_os = "android"))]
    pub update_notes: bool,
}

impl Menu {
    pub fn preview_palette(&self) -> Option<PathBuf> {
        self.preferences.as_ref().and_then(Args::preview_palette)
    }
    pub fn assets_busy(&self) -> bool {
        #[cfg(feature = "android-spike")]
        if self.asset_import.is_some() {
            return true;
        }
        self.asset_refresh.is_some()
    }

    pub fn android_app(&self) -> bool {
        self.preferences
            .as_ref()
            .is_some_and(|args| args.android_app)
    }
}

/// What the editor, quit prompt and controller prompts call in this crate.
pub const HOOKS: reverserally_core::hooks::MenuHooks = reverserally_core::hooks::MenuHooks {
    show,
    start_test_drive,
    take_quit_request,
    poll_quit_save,
    report_error,
    controller_context,
};

fn poll_quit_save(world: &mut World, begin: bool) -> Option<bool> {
    world
        .get_resource_mut::<Menu>()
        .map_or(Some(true), |mut menu| menu.poll_quit_save(begin))
}

fn report_error(world: &mut World, error: &str) {
    if let Some(mut menu) = world.get_resource_mut::<Menu>() {
        menu.report_error(error);
    }
}

pub fn take_quit_request(world: &mut World) -> bool {
    world
        .get_resource_mut::<Menu>()
        .is_some_and(|mut menu| std::mem::take(&mut menu.quit_requested))
}

pub fn controller_context(world: &World) -> (bool, bool, bool, bool) {
    let Some(menu) = world.get_resource::<Menu>() else {
        return (false, false, false, false);
    };
    let capturing = menu
        .modals
        .profile_editor
        .as_ref()
        .is_some_and(|e| e.capturing.is_some());
    let typing = menu.modals.lan_open
        || menu.track_list.typing
        || menu
            .modals
            .profile_editor
            .as_ref()
            .is_some_and(|e| e.typing)
        || menu.modals.season_calendar.typing
        || menu.modals.race_setups.as_ref().is_some_and(|d| d.typing);
    (
        menu_active(world),
        capturing,
        typing,
        menu.modals.car_dropdown,
    )
}

pub fn notices_inactive(world: &World) -> bool {
    world
        .get_resource::<Menu>()
        .is_none_or(|menu| menu.modals.notices.is_empty())
}

#[derive(Clone, Copy)]
pub enum RaceEdit {
    Rally(bool),
    Setting(usize, i32),
    ReverseTrack(bool),
    Length(RaceDistance, u32),
    Unrestricted(RaceDistance, bool),
    Distance(RaceDistance),
    QualifyingLength(QualifyingDistance, u32),
    QualifyingDistance(QualifyingDistance),
}

#[derive(Component)]
pub struct Page;

#[derive(Component)]
pub struct FocusBox;

#[derive(Component)]
pub struct DriverStatsModal;

#[derive(Component, Clone, Copy, Debug)]
pub enum Action {
    AddAssets,
    RefreshAssets,
    Navigate(setup::Screen),
    Back,
    RaceMode,
    RaceSetting(usize, i32),
    RaceSettingHelp(usize),
    RaceTab(setup::RaceTab),
    RaceSlider(usize),
    LobbyReady,
    LobbyStart,
    LobbyCopy,
    LobbyEdit,
    LobbyApply,
    LobbyLeave,
    BrowseRaces,
    BrowseRefresh,
    BrowseClose,
    BrowsePage(i32),
    BrowseSelect(usize),
    BrowseJoin,
    LobbyVisibility,
    LobbyCars,
    EditMultiplayerProfile,
    AddMultiplayerSlot,
    OpenDriverPicker(driver_picker::Mode),
    QuickAddDriver(driver_picker::Kind),
    ChooseDriver(driver_picker::Kind),
    DriverPickerKind(Option<driver_picker::Kind>),
    /// Step the picker's folder filter through All folders and each folder.
    DriverPickerFolder(i32),
    PickDriver(usize),
    BrowseDrivers(i32),
    DriverPickerPage(i32),
    AddDriverProfile(usize),
    AddPickedDriver,
    /// Add every profile the picker lists, in order, until the race is full.
    AddListedDrivers,
    NewPickerProfile,
    EditPickedProfile,
    ShowPickedDriverInfo,
    RemoveRaceDriver(usize),
    CloseDriverPicker,
    DismissDriverPicker,
    RosterDriver(usize),
    DriverSkill(usize, i32),
    DriverAggression(usize, i32),
    DriverConsistency(usize, i32),
    RosterPage(i32),
    MatchRosterCars,
    MatchRosterPack,
    OpenCars(usize),
    CloseCars,
    DismissCars,
    OpenProfile(usize),
    EditProfile(EditAction),
    DriverStats(usize),
    CloseDriverStats,
    ResetDriverStats,
    ConfirmStatsReset,
    CancelStatsReset,
    Laps(i32),
    Distance,
    ReverseTrack,
    QualifyingLength(i32),
    QualifyingDistance,
    Car(usize),
    Track(usize),
    OnlyTrack(usize),
    /// Clear every selected track, or every round of a season.
    ClearTracks,
    OpenRandomTracks,
    RandomTracks(track_picker::Edit),
    Cars(i32),
    CarFile(usize),
    ChooseCarPack,
    CarOverview(i32),
    /// Show the car's statistics (true) or its saved look.
    CarPanel(bool),
    CarStyle(car_picker::StyleRow),
    /// Page the track grid.
    Tracks(i32),
    Folder(i32),
    OpenFolders,
    /// Show only the folder at this folder list row; row 0 is All folders.
    SelectFolder(usize),
    /// Shift: add or remove the folder at this row.
    AddFolder(usize),
    SearchTracks,
    /// Empty the track search and keep typing in its box.
    ClearTrackSearch,
    /// Touch: edit the folder list's search in a text dialog.
    SearchFolders,
    ClearFolderSearch,
    Folders(i32),
    CloseFolders,
    DismissFolders,
    Start,
    Lan,
    LanEosHost,
    LanJoin,
    LanPaste,
    LanClose,
    Exit,
    /// Download the offered release, then close and install it.
    InstallUpdate,
    CancelUpdate,
    OpenUpdateNotes,
    CloseUpdateNotes,
    ClosePreview,
    OpenTrackDescription,
    CloseTrackDescription,
    ResetRecords,
    RecalibrateAi,
    Options,
    OpenEditor(editing::Target),
    OpenHelp,
    OpenCredits,
    OpenDiscord,
    OpenGitHub,
    CloseInfo,
    CloseNotice,
    /// Drive laps alone on the chosen track so the AI can be placed.
    CalibrationLaps,
    Replays,
    Replay(usize),
    ReplayPage(i32),
    CloseReplays,
    /// The Seasons screen.
    Season(season_editor::hub::Edit),
    /// Season setup's Calendar tab and its discard prompt.
    EditSeason(season_editor::Edit),
    /// Steps a position's points (0-23) or a bonus (24-27: fastest lap, led
    /// a lap, most laps led, pole) by the delta.
    RacePoints(usize, i32),
    RaceSetups(season_editor::race_setups::Edit),
}

pub use reverserally_core::menu_shared::stamp;
