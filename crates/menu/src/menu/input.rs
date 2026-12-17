//! Menu actions, keyboard, pointer and modal input routing.
use super::*;
use bevy::ecs::system::SystemParam;

pub fn act(
    action: Action,
    menu: &mut Menu,
    _window: &mut Window,
    _exit: &mut MessageWriter<AppExit>,
) {
    if !matches!(action, Action::RaceSettingHelp(_)) {
        tooltips::dismiss(menu);
    }
    if !capabilities::allows(menu.android_app(), action) {
        return;
    }
    if menu.quit_requested || menu.after_save.is_some() || menu.saves.explicit.is_some() {
        return;
    }
    if menu.assets_busy() && !matches!(action, Action::Exit | Action::CloseNotice) {
        return;
    }
    if matches!(action, Action::CloseNotice) {
        if menu
            .modals
            .notices
            .front()
            .is_some_and(|notice| notice.pending)
        {
            return;
        }
        menu.modals.notices.pop_front();
        menu.dirty = true;
        return;
    }
    // Either answer to the offer of laps alone closes it and carries on.
    if levels::answers(menu, action) {
        menu.modals.notices.pop_front();
        menu.dirty = true;
    }
    if !menu.modals.notices.is_empty() {
        return;
    }
    // The release notes dialog answers only its own buttons.
    #[cfg(not(target_os = "android"))]
    if menu.update_notes && !matches!(action, Action::InstallUpdate | Action::CloseUpdateNotes) {
        return;
    }
    if menu.modals.profile_editor.is_some() && !matches!(action, Action::EditProfile(_)) {
        return;
    }
    if menu.lobby_car_picker() {
        if matches!(action, Action::LobbyCars) || car_picker::handles(action) {
            if let Err(error) = lobby::cars::action(menu, action) {
                menu.modals.car_dropdown = false;
                menu.report_error(format!("{error:#}"));
            }
            return;
        }
        if menu.modals.car_dropdown {
            return;
        }
    }
    if menu.setup_mode == setup::Mode::Multiplayer
        && menu.multiplayer_profile.is_none()
        && matches!(
            action,
            Action::Navigate(setup::Screen::Race) | Action::BrowseRaces
        )
    {
        profile_editor::enter_multiplayer(menu);
        if menu.multiplayer_profile.is_none() {
            return;
        }
    }
    if menu.modals.lan_open
        && !matches!(
            action,
            Action::LanJoin | Action::LanPaste | Action::LanClose
        )
    {
        return;
    }
    if matches!(
        action,
        Action::BrowseRaces
            | Action::BrowseRefresh
            | Action::BrowseClose
            | Action::BrowsePage(_)
            | Action::BrowseSelect(_)
            | Action::BrowseJoin
    ) {
        if matches!(action, Action::BrowseRaces | Action::BrowseJoin) && menu.save_before(action) {
            return;
        }
        if let Err(error) = discovery::action(menu, action) {
            menu.report_error(format!("{error:#}"));
        }
        return;
    }
    if menu.discovery.is_some() && !menu.modals.lan_open && !matches!(action, Action::Lan) {
        return;
    }
    if matches!(
        action,
        Action::LobbyReady
            | Action::LobbyStart
            | Action::LobbyCopy
            | Action::LobbyEdit
            | Action::LobbyApply
            | Action::LobbyLeave
            | Action::LobbyVisibility
    ) {
        if menu.save_before(action) {
            return;
        }
        if let Err(error) = lobby::action(menu, action) {
            menu.report_error(format!("{error:#}"));
        }
        return;
    }
    if let Some(screen) = &menu.lobby {
        if !screen.editing {
            return;
        }
        if matches!(action, Action::Start | Action::LanEosHost) {
            if menu.save_before(action) {
                return;
            }
            if let Err(error) = lobby::action(menu, Action::LobbyApply) {
                menu.report_error(format!("{error:#}"));
            }
            return;
        }
        if matches!(
            action,
            Action::Exit | Action::Replays | Action::Season(_) | Action::OpenEditor(_)
        ) {
            return;
        }
    }
    if menu.modals.info_page.is_some() && !matches!(action, Action::CloseInfo) {
        return;
    }
    if menu.modals.random_tracks.open && !matches!(action, Action::RandomTracks(_)) {
        return;
    }
    if matches!(
        action,
        Action::Navigate(_)
            | Action::Back
            | Action::Start
            | Action::CalibrationLaps
            | Action::RecalibrateAi
            | Action::Options
            | Action::Exit
            | Action::AddAssets
            | Action::RefreshAssets
            | Action::OpenEditor(_)
            | Action::Replays
            | Action::Replay(_)
            | Action::Season(_)
            | Action::RaceSetups(_)
            | Action::OpenRandomTracks
            | Action::Lan
            | Action::LanEosHost
            | Action::LanJoin
            | Action::CloseCars
            | Action::DismissCars
            | Action::Car(_)
            | Action::OpenProfile(_)
            | Action::EditMultiplayerProfile
            | Action::RosterDriver(_)
            | Action::EditPickedProfile
            | Action::NewPickerProfile
            | Action::ConfirmStatsReset
    ) && menu.save_before(action)
    {
        return;
    }
    if menu.modals.race_setups.is_some() && !matches!(action, Action::RaceSetups(_)) {
        return;
    }
    if menu.modals.season_discard
        && !matches!(
            action,
            Action::EditSeason(season_editor::Edit::Discard | season_editor::Edit::KeepEditing)
        )
    {
        return;
    }
    if menu.modals.replay_files.is_some()
        && !matches!(
            action,
            Action::Replay(_) | Action::ReplayPage(_) | Action::CloseReplays
        )
    {
        return;
    }
    if menu.pending.is_some() {
        return;
    }
    if menu.modals.driver_stats.is_some()
        && !matches!(
            action,
            Action::CloseDriverStats
                | Action::OpenProfile(_)
                | Action::ResetDriverStats
                | Action::ConfirmStatsReset
                | Action::CancelStatsReset
        )
    {
        return;
    }
    if menu.modals.car_dropdown && !car_picker::handles(action) {
        return;
    }
    if menu.modals.options_open {
        return;
    }
    if menu.modals.driver_picker.is_some()
        && menu.modals.profile_editor.is_none()
        && menu.modals.driver_stats.is_none()
        && !driver_picker::handles(action)
    {
        return;
    }
    if menu.modals.folder_dropdown
        && !matches!(
            action,
            Action::SelectFolder(_)
                | Action::AddFolder(_)
                | Action::Folders(_)
                | Action::SearchFolders
                | Action::ClearFolderSearch
                | Action::CloseFolders
                | Action::DismissFolders
        )
    {
        return;
    }
    // Any other control leaves the search box; paging the grid does not.
    if !matches!(
        action,
        Action::SearchTracks | Action::ClearTrackSearch | Action::Tracks(_)
    ) {
        menu.track_list.typing = false;
    }
    match action {
        Action::AddAssets =>
        {
            #[cfg(feature = "android-spike")]
            if let Err(error) = asset_import::start(menu) {
                let message = format!("Cannot add assets: {error:#}");
                eprintln!("{message}");
                menu.asset_notice("Asset import", message);
            }
        }
        Action::RefreshAssets => {
            if let Err(error) = asset_refresh::start(menu, false) {
                let message = format!("Cannot refresh assets: {error:#}");
                eprintln!("{message}");
                menu.asset_notice("Refresh assets", message);
            }
        }
        Action::Navigate(screen) => {
            match screen {
                setup::Screen::Race if menu.screen == setup::Screen::Home => {
                    setup::switch_mode(menu, setup::Mode::Single)
                }
                setup::Screen::Seasons => setup::switch_mode(menu, setup::Mode::Season),
                setup::Screen::Multiplayer => setup::switch_mode(menu, setup::Mode::Multiplayer),
                _ => (),
            }
            setup::navigate(menu, screen);
            if screen == setup::Screen::Multiplayer {
                profile_editor::enter_multiplayer(menu);
                setup::update_multiplayer_host(menu);
            }
        }
        Action::Back => setup::back(menu),
        Action::RaceMode => setup::mode(menu),
        Action::RaceSlider(index) => menu.save_race_edit(RaceEdit::Setting(index, 1)),
        Action::RaceSetting(index, delta) => menu.save_race_edit(RaceEdit::Setting(index, delta)),
        Action::RaceSettingHelp(_) => {
            tooltips::toggle(menu);
        }
        Action::RaceTab(tab) => setup::select_tab(menu, tab),
        Action::LobbyReady
        | Action::LobbyStart
        | Action::LobbyCopy
        | Action::LobbyEdit
        | Action::LobbyApply
        | Action::LobbyLeave => unreachable!(),
        Action::EditMultiplayerProfile => profile_editor::open_multiplayer(menu),
        Action::AddMultiplayerSlot => setup::add_multiplayer_slot(menu),
        Action::LobbyCars => unreachable!(),
        Action::OpenProfile(i) => profile_editor::open(menu, Some(i)),
        Action::EditProfile(action) => profile_editor::act(menu, action),
        Action::Season(edit) => season_editor::hub::act(menu, edit),
        Action::EditSeason(edit) => season_editor::act(menu, edit),
        Action::RacePoints(field, delta) => menu.edit_points(field, delta),
        Action::RaceSetups(edit) => season_editor::race_setups::act(menu, edit),
        Action::DriverStats(i) => menu.show_driver_stats(i),
        Action::CloseDriverStats => {
            menu.modals.driver_stats = None;
            menu.modals.stats_reset_confirm = false;
        }
        Action::ResetDriverStats => menu.modals.stats_reset_confirm = true,
        Action::CancelStatsReset => menu.modals.stats_reset_confirm = false,
        Action::ConfirmStatsReset => {
            if menu.modals.stats_reset_confirm
                && let Some(i) = menu.modals.driver_stats
            {
                let directory = menu.driver_settings.clone();
                let id = menu.drivers[i].id.clone();
                menu.modals.stats_reset_confirm = false;
                if let Err(error) = menu.write_now(
                    move || reverserally_engine::profile_stats::reset(&directory, &id),
                    move |menu, result| match result {
                        Ok(driver) => {
                            menu.drivers[i] = driver;
                            menu.status = "Driver statistics reset.".into();
                            menu.modals.stats_notice = menu.status.clone();
                        }
                        Err(error) => menu.save_failed("driver statistics", error),
                    },
                ) {
                    menu.save_failed("driver statistics", error);
                }
            }
        }
        Action::Options => menu.modals.options_open = true,
        Action::OpenEditor(target) => {
            if let Err(error) = menu.open_editor(target) {
                menu.report_error(format!("Cannot open the editor: {error:#}"));
            }
        }
        Action::OpenHelp => menu.modals.info_page = Some(InfoPage::Help),
        Action::OpenCredits => menu.modals.info_page = Some(InfoPage::Credits),
        Action::OpenDiscord | Action::OpenGitHub => {
            #[cfg(not(any(target_os = "android", target_arch = "wasm32")))]
            if menu.screen == setup::Screen::Home
                && menu
                    .preferences
                    .as_ref()
                    .is_some_and(|args| !args.automated())
            {
                let url = if matches!(action, Action::OpenDiscord) {
                    "https://discord.gg/8QF97FZmk3"
                } else {
                    "https://github.com/reverserally/reverserally"
                };
                if let Err(error) = reverserally_core::browser::open(url) {
                    menu.report_error(format!("Could not open {url} in your browser.\n{error}"));
                }
            }
        }
        Action::CloseInfo => menu.modals.info_page = None,
        Action::CloseNotice => unreachable!(),
        Action::CalibrationLaps => {
            if let Err(error) = menu.before_driving(|menu| menu.start_calibration(None)) {
                menu.report_error(format!("Cannot start driving: {error:#}"));
            }
        }
        Action::RecalibrateAi => {
            if let Some(track) = menu.saves.calibration_track.take()
                && let Err(error) =
                    menu.before_driving(move |menu| menu.start_calibration(Some(track)))
            {
                menu.report_error(format!("Cannot start calibration: {error:#}"));
            }
        }
        Action::Replays => {
            let directory = menu
                .preferences
                .as_ref()
                .and_then(|a| {
                    reverserally_engine::paths::data_directory(a.data_dir.as_deref())
                        .inspect_err(|error| {
                            eprintln!("Cannot locate the replay folder: {error:#}");
                        })
                        .ok()
                })
                .unwrap_or_else(|| PathBuf::from("."));
            let replays = directory.join("replays");
            let mut files = fs::read_dir(&replays)
                .inspect_err(|error| {
                    // No replay has been recorded yet.
                    if error.kind() != std::io::ErrorKind::NotFound {
                        eprintln!("Cannot list replays in {}: {error}", replays.display());
                    }
                })
                .into_iter()
                .flatten()
                // An entry that cannot be read cannot be offered for playback.
                .filter_map(|e| e.ok())
                .map(|e| e.path())
                .filter(|p| {
                    p.is_file() && p.extension().is_some_and(|e| e == "rrr" || e == "partial")
                })
                .collect::<Vec<_>>();
            files.sort_by(|a, b| b.cmp(a));
            menu.modals.replay_files = Some(files);
            menu.modals.replay_page = 0;
        }
        Action::CloseReplays => menu.modals.replay_files = None,
        Action::ReplayPage(delta) => {
            menu.modals.replay_page = page(
                menu.modals.replay_page,
                delta,
                menu.modals.replay_files.as_ref().map_or(0, Vec::len),
                10,
            );
        }
        Action::Replay(i) => {
            if let (Some(files), Some(args)) = (&menu.modals.replay_files, &menu.preferences)
                && let Some(path) = files.get(i)
            {
                let mut args = args.clone();
                args.watch = Some(path.clone());
                args.resume_at = None;
                args.car = None;
                args.track = None;
                args.roster = None;
                args.scenario = None;
                args.resume_checkpoint = None;
                args.menu = false;
                args.no_menu = true;
                args.mode = reverserally_core::Mode::Interactive;
                args.camera = Some(reverserally_engine::settings::CameraMode::Track);
                menu.pending = Some(args);
                menu.modals.replay_files = None;
            }
        }
        Action::OpenDriverPicker(mode) => driver_picker::open(menu, mode),
        Action::QuickAddDriver(kind) => driver_picker::quick_add(menu, kind),
        Action::ChooseDriver(kind) => driver_picker::choose(menu, kind),
        Action::DriverPickerKind(_)
        | Action::DriverPickerFolder(_)
        | Action::AddListedDrivers
        | Action::PickDriver(_)
        | Action::BrowseDrivers(_)
        | Action::DriverPickerPage(_)
        | Action::AddDriverProfile(_)
        | Action::AddPickedDriver
        | Action::NewPickerProfile
        | Action::EditPickedProfile
        | Action::ShowPickedDriverInfo
        | Action::CloseDriverPicker
        | Action::DismissDriverPicker => driver_picker::act(menu, action),
        Action::RosterDriver(i) => {
            menu.focus = MenuFocus::Roster;
            menu.roster_row = menu
                .roster
                .iter()
                .position(|profile| *profile == i)
                .unwrap_or(0);
            {
                if menu.setup_mode == setup::Mode::Multiplayer {
                    if menu.roster_row == 0 {
                        profile_editor::open_multiplayer(menu);
                    }
                } else if menu.roster.contains(&i) {
                    profile_editor::open(menu, Some(i));
                }
            }
        }
        Action::RemoveRaceDriver(i) => {
            if menu.roster.contains(&i) {
                menu.toggle_driver(i);
                if setup::integrated(menu) {
                    menu.setup_roster_focus = menu.roster.get(menu.roster_row).map(|&profile| {
                        if menu.setup_mode == setup::Mode::Multiplayer && menu.roster_row == 0 {
                            Action::RosterDriver(profile)
                        } else {
                            Action::RemoveRaceDriver(profile)
                        }
                    });
                    if menu.roster.is_empty() {
                        menu.setup_component_cursors[setup::ComponentFocus::Drivers as usize] = 0;
                    }
                }
            }
        }
        Action::DriverSkill(i, delta) => menu.adjust_driver_skill(i, delta),
        Action::DriverAggression(i, delta) => menu.adjust_driver_aggression(i, delta),
        Action::DriverConsistency(i, delta) => menu.adjust_driver_consistency(i, delta),
        Action::RosterPage(delta) => menu.page_roster(delta),
        Action::MatchRosterCars | Action::MatchRosterPack => {
            menu.match_roster_cars(matches!(action, Action::MatchRosterPack));
        }
        Action::OpenCars(i) => {
            menu.focus = MenuFocus::Roster;
            menu.roster_row = menu
                .roster
                .iter()
                .position(|profile| *profile == i)
                .unwrap_or(0);
            let driver = menu.drivers[i].clone();
            menu.open_cars(i, &driver);
        }
        Action::CarFile(_)
        | Action::ChooseCarPack
        | Action::CarOverview(_)
        | Action::CarPanel(_)
        | Action::CarStyle(_)
        | Action::CloseCars
        | Action::DismissCars => menu.navigate_cars(action),
        Action::Laps(delta) => menu.change_laps(delta),
        Action::Distance => menu.change_distance(),
        Action::ReverseTrack => {
            let reverse = menu
                .preferences
                .as_ref()
                .is_some_and(|args| args.preferences.game.reverse_track);
            menu.save_race_edit(RaceEdit::ReverseTrack(!reverse));
        }
        Action::QualifyingLength(delta) => menu.change_qualifying_length(delta),
        Action::QualifyingDistance => menu.change_qualifying_distance(),
        Action::Car(i) => {
            if !menu.modals.car_dropdown || !menu.modals.car_tier || !menu.file_cars().contains(&i)
            {
                return;
            }
            if menu.profiles_need_reload {
                menu.report_error("Cannot save profiles while selected profile files are missing or unreadable. Restore the files or remove the affected drivers, then press Start to reload profiles.");
                return;
            }
            let slot = menu.modals.car_driver;
            let car = menu.catalog.cars[i].clone();
            let mut draft = menu.drivers[slot].clone();
            draft.car = car.path.clone();
            draft.car_index = car.index;
            menu.edit_driver(slot, draft);
            if menu.setup_mode == setup::Mode::Multiplayer {
                for &slot in &menu.roster {
                    if menu.drivers[slot].car != car.path {
                        menu.drivers[slot].car = car.path.clone();
                        menu.drivers[slot].car_index = car.index;
                    }
                }
                // A larger pack can leave the lobby too little room.
                if menu.roster.len() > menu.driver_limit() {
                    menu.update_track_status();
                }
            }
            menu.car = Some(i);
            if !menu.save_before(Action::CloseCars) {
                menu.modals.car_dropdown = false;
            }
        }
        Action::Track(i) => {
            menu.select_track(Some(i));
            menu.toggle_track(i);
            menu.focus = MenuFocus::Tracks;
        }
        Action::OnlyTrack(i) => {
            menu.select_track(Some(i));
            menu.selected_tracks.clear();
            if let Some(races) = &mut menu.modals.season_races {
                races.clear();
            }
            menu.toggle_track(i);
            menu.focus = MenuFocus::Tracks;
        }
        Action::ClearTracks => menu.clear_tracks(),
        Action::OpenRandomTracks => track_picker::open(menu),
        Action::RandomTracks(edit) => track_picker::act(menu, edit),
        Action::Cars(delta) => {
            menu.navigate_cars(Action::Cars(delta));
        }
        Action::Tracks(delta) => {
            track_grid::page(menu, delta);
            menu.focus = MenuFocus::Tracks;
        }
        Action::SearchTracks => track_grid::start_typing(menu),
        Action::ClearTrackSearch => track_grid::clear_search(menu),
        Action::Folder(delta) => track_grid::step_folder(menu, delta),
        Action::OpenFolders => {
            menu.focus = MenuFocus::Tracks;
            menu.modals.folder_cursor = match menu.track_list.folders.first() {
                Some(folder) => menu
                    .groups
                    .iter()
                    .position(|g| g == folder)
                    .map_or(0, |i| i + 1),
                None => 0,
            };
            menu.modals.folder_query.clear();
            menu.modals.folder_scroll = 0;
            track_grid::reveal_folder(menu);
            menu.modals.folder_dropdown = true;
        }
        Action::SelectFolder(row) => {
            if row < track_grid::folder_rows(menu) {
                track_grid::select_folder(menu, row);
                menu.modals.folder_dropdown = false;
            }
        }
        Action::AddFolder(row) => {
            if row < track_grid::folder_rows(menu) {
                menu.modals.folder_cursor = row;
                track_grid::add_folder(menu, row);
            }
        }
        Action::Folders(delta) => {
            track_grid::move_folder_cursor(menu, delta * FOLDER_ROWS as i32, false);
        }
        Action::SearchFolders => menu.modals.folder_typing = true,
        Action::ClearFolderSearch => track_grid::set_folder_search(menu, String::new()),
        Action::CloseFolders | Action::DismissFolders => menu.modals.folder_dropdown = false,
        Action::Exit => {
            menu.quit_requested = true;
        }
        #[cfg(not(target_os = "android"))]
        Action::InstallUpdate
        | Action::CancelUpdate
        | Action::OpenUpdateNotes
        | Action::CloseUpdateNotes => update::act(menu, action),
        #[cfg(target_os = "android")]
        Action::InstallUpdate
        | Action::CancelUpdate
        | Action::OpenUpdateNotes
        | Action::CloseUpdateNotes => (),
        Action::ClosePreview
        | Action::OpenTrackDescription
        | Action::CloseTrackDescription
        | Action::ResetRecords => {}
        Action::Start if !menu.can_start() => (),
        Action::Lan => {
            discovery::suspend(menu);
            menu.modals.lan_open = true;
            menu.modals.lan_replace_address = true;
            menu.status.clear();
        }
        Action::BrowseRaces
        | Action::BrowseRefresh
        | Action::BrowseClose
        | Action::BrowsePage(_)
        | Action::BrowseSelect(_)
        | Action::BrowseJoin => unreachable!(),
        Action::LobbyVisibility => unreachable!(),
        Action::LanClose => menu.modals.lan_open = false,
        Action::LanPaste => {
            let result = (|| -> Result<String> {
                let text = reverserally_core::clipboard::get_text()?;
                if text.trim().starts_with("rreos1://") || text.trim().starts_with("rreos2://") {
                    return Ok(text.parse::<reverserally_net::eos::Invitation>()?.encode());
                }
                let endpoint: reverserally_net::lan::private::Endpoint = text.parse()?;
                ensure!(
                    endpoint.secret.is_some(),
                    "Ask the host for a private rr1:// invitation"
                );
                endpoint.invite()
            })();
            match result {
                Ok(invitation) => {
                    menu.modals.lan_address = invitation;
                    menu.modals.lan_replace_address = true;
                    menu.status = "Invitation pasted.".into();
                }
                Err(_) => {
                    menu.status =
                        "Cannot paste invitation. Copy the complete invitation first.".into()
                }
            }
        }
        Action::LanEosHost => {
            if let Err(error) = lobby::host(menu) {
                menu.report_error(format!("Cannot host race: {error:#}"));
            }
        }
        Action::LanJoin => {
            let result = (|| -> Result<()> {
                let text = menu.modals.lan_address.trim();
                let (address, eos) =
                    if text.starts_with("rreos1://") || text.starts_with("rreos2://") {
                        (
                            None,
                            Some(text.parse::<reverserally_net::eos::Invitation>()?),
                        )
                    } else {
                        let address: reverserally_net::lan::private::Endpoint = text
                            .parse()
                            .context("Paste the private invitation from your host")?;
                        ensure!(
                            address.secret.is_some(),
                            "Use a private invitation to join from this menu"
                        );
                        (Some(address), None)
                    };
                let mut args = menu
                    .preferences
                    .clone()
                    .context("Menu preferences not loaded")?;
                args.lan_join = address;
                args.eos_join = eos;
                args.eos_host = false;
                args.eos_invite_out = None;
                args.lan_host = None;
                args.lan_private = false;
                args.lan_advertise = None;
                args.lan_invite_out = None;
                args.no_menu = true;
                args.menu = false;
                args.watch = None;
                args.scenario = None;
                args.resume_checkpoint = None;
                if args.eos_join.as_ref().is_some_and(|i| i.lobby.is_some()) {
                    let browser = menu.discovery.take();
                    if let Err(error) = lobby::join(menu, args) {
                        menu.discovery = browser;
                        return Err(error);
                    }
                } else {
                    menu.discovery = None;
                    menu.pending = Some(args);
                }
                menu.pending_season = None;
                Ok(())
            })();
            match result {
                Ok(()) => {
                    menu.modals.lan_open = false;
                    menu.modals.lan_address.clear();
                }
                Err(error) => menu.status = format!("{error:#}"),
            }
        }
        Action::Start if menu.offer_calibration() => (),
        Action::Start => match menu.before_driving(Menu::start) {
            Ok(()) => (),
            Err(error) => menu.report_error(format!(
                "Cannot start driving: {error:#}\n\nCorrect the problem and press Start again."
            )),
        },
    }
    menu.dirty = true;
}

pub fn page(current: usize, delta: i32, count: usize, size: usize) -> usize {
    let pages = count.div_ceil(size).max(1);
    (current as i32 + delta).rem_euclid(pages as i32) as usize
}

/// Stable control identity survives the menu being repainted after a saved edit.
#[derive(Clone, Copy)]
pub struct HeldControl {
    action: Action,
    mode: setup::Mode,
    tab: setup::RaceTab,
    cursor: usize,
    next: Duration,
    interval: Duration,
}

/// The pause before a held control repeats, then the first repeat interval,
/// which shrinks by a fifth per repeat down to about one edit per frame.
const HOLD_DELAY: Duration = Duration::from_millis(350);
const FIRST_REPEAT: Duration = Duration::from_millis(75);
const FASTEST_REPEAT: Duration = Duration::from_millis(15);
/// A held list arrow keeps moving one row per interval after the hold delay.
const LIST_REPEAT: Duration = Duration::from_millis(50);

/// Up or Down held in a keyboard list. Bevy reports a held key as pressed
/// only once, so the repeat runs on the menu clock, at the same pace on every
/// platform.
#[derive(Clone, Copy)]
pub struct HeldArrow {
    delta: i32,
    next: Duration,
}

impl HeldArrow {
    /// The rows a list arrow moves this frame and whether the press is fresh:
    /// a fresh press moves at once, then a held one repeats.
    fn step(
        previous: Option<Self>,
        held: &mut Option<Self>,
        keys: &ButtonInput<Key>,
        physical: Option<&ButtonInput<KeyCode>>,
        now: Duration,
    ) -> Option<(i32, bool)> {
        let fresh = if keys.just_pressed(Key::ArrowUp) {
            Some(-1)
        } else if keys.just_pressed(Key::ArrowDown) {
            Some(1)
        } else {
            None
        };
        if let Some(delta) = fresh {
            *held = Some(Self {
                delta,
                next: now + HOLD_DELAY,
            });
            return Some((delta, true));
        }
        let mut hold = previous?;
        let code = if hold.delta < 0 {
            KeyCode::ArrowUp
        } else {
            KeyCode::ArrowDown
        };
        if !physical.is_some_and(|keys| keys.pressed(code)) {
            return None;
        }
        let due = now >= hold.next;
        if due {
            // Never catch up a stalled frame with a burst of rows.
            hold.next = now + LIST_REPEAT;
        }
        *held = Some(hold);
        due.then_some((hold.delta, false))
    }
}

impl HeldControl {
    fn new(menu: &Menu, action: Action, now: Duration) -> Self {
        Self {
            action,
            mode: menu.setup_mode,
            tab: menu.setup_component.tab(),
            cursor: menu.setup_cursor,
            next: now + HOLD_DELAY,
            interval: FIRST_REPEAT,
        }
    }
    fn matches(&self, menu: &Menu) -> bool {
        setup::integrated(menu)
            && self.mode == menu.setup_mode
            && self.tab == menu.setup_component.tab()
            && self.cursor == menu.setup_cursor
    }
    fn due(&mut self, now: Duration) -> bool {
        if now < self.next {
            return false;
        }
        // Never catch up a stalled frame with a burst of edits.
        self.next = now + self.interval;
        self.interval = (self.interval * 4 / 5).max(FASTEST_REPEAT);
        true
    }
}

pub fn control_key(action: Action) -> Option<(u8, usize, i32)> {
    match action {
        Action::RaceSetting(index, delta) => Some((0, index, delta)),
        Action::RaceSlider(index) => Some((1, index, 0)),
        Action::Laps(delta) => Some((2, 0, delta)),
        Action::QualifyingLength(delta) => Some((3, 0, delta)),
        Action::DriverSkill(index, delta) => Some((4, index, delta)),
        Action::DriverAggression(index, delta) => Some((5, index, delta)),
        Action::DriverConsistency(index, delta) => Some((6, index, delta)),
        _ => None,
    }
}

fn same_control(a: Option<Action>, b: Option<Action>) -> bool {
    a.and_then(control_key)
        .zip(b.and_then(control_key))
        .is_some_and(|(a, b)| a == b)
}

fn repeatable(action: Action) -> bool {
    use season_editor::Edit;
    matches!(
        action,
        Action::RaceSetting(_, -1 | 1)
            | Action::RacePoints(_, -1 | 1)
            | Action::EditSeason(
                Edit::RaceLength(_, -1 | 1)
                    | Edit::QualiLength(_, -1 | 1)
                    | Edit::Condition(_, _, -1 | 1)
            )
            | Action::Laps(-1 | 1)
            | Action::QualifyingLength(-1 | 1)
            | Action::DriverSkill(_, -1 | 1)
            | Action::DriverAggression(_, -1 | 1)
            | Action::DriverConsistency(_, -1 | 1)
    )
}

/// The menu state and everything a menu action can change outside it: the
/// window, the app exit and the track preview.
#[derive(SystemParam)]
pub struct MenuContext<'w, 's> {
    menu: ResMut<'w, Menu>,
    window: Single<'w, 's, &'static mut Window>,
    exit: MessageWriter<'w, AppExit>,
    preview: ResMut<'w, reverserally_core::preview::State>,
}

pub fn keyboard(
    mut keys: ResMut<ButtonInput<Key>>,
    context: MenuContext,
    physical: Option<Res<ButtonInput<KeyCode>>>,
    gamepads: Option<Res<reverserally_visual::gamepad::Gamepads>>,
    time: Option<Res<Time<Real>>>,
    mut held: Local<Option<HeldControl>>,
    mut held_arrow: Local<Option<HeldArrow>>,
) {
    let MenuContext {
        mut menu,
        mut window,
        mut exit,
        mut preview,
    } = context;
    let previous_hold = held.take();
    let previous_arrow = held_arrow.take();
    let now = time.as_ref().map_or(Duration::ZERO, |time| time.elapsed());
    if !window.focused
        || menu.pending.is_some()
        || menu.quit_requested
        || menu.after_save.is_some()
        || menu.saves.explicit.is_some()
    {
        keys.reset_all();
        return;
    }
    let shift = keys.pressed(Key::Shift);
    let info = reverserally_core::input::key_just_pressed(&keys, "KeyI");
    if keys.just_pressed(Key::Escape) && tooltips::dismiss(&mut menu) {
        keys.reset_all();
        return;
    }
    if !info && keys.get_just_pressed().next().is_some() {
        tooltips::dismiss(&mut menu);
    }
    if menu.android_app() && reverserally_core::input::key_just_pressed(&keys, "KeyI") {
        keys.reset_all();
        return;
    }
    if !menu.modals.notices.is_empty() {
        // An offer is a yes/no prompt: either confirmation key takes its
        // suggestion. Escape only ever closes.
        let offer = menu.modals.notices[0].calibration;
        if keys.just_pressed(Key::Escape)
            || (!offer && reverserally_core::input::menu_select(&keys))
        {
            menu.modals.notice_closed_by_key = true;
            act(Action::CloseNotice, &mut menu, &mut window, &mut exit);
        } else if offer && reverserally_core::input::confirm_pressed(&keys) {
            menu.modals.notice_closed_by_key = true;
            let suggested = modals::CALIBRATION_CHOICES[0].1;
            act(suggested, &mut menu, &mut window, &mut exit);
        }
        keys.reset_all();
        return;
    }
    #[cfg(not(target_os = "android"))]
    if menu.update_notes {
        // Escape closes; confirming takes the dialog's update. Arrows scroll.
        if keys.just_pressed(Key::Escape) {
            act(Action::CloseUpdateNotes, &mut menu, &mut window, &mut exit);
        } else if reverserally_core::input::confirm_pressed(&keys) {
            act(Action::InstallUpdate, &mut menu, &mut window, &mut exit);
        }
        keys.reset_all();
        return;
    }
    if menu.discovery.is_some() && !menu.modals.lan_open {
        if keys.just_pressed(Key::Escape) {
            act(Action::BrowseClose, &mut menu, &mut window, &mut exit);
        } else if keys.just_pressed(Key::Enter) || reverserally_core::input::menu_select(&keys) {
            act(Action::BrowseJoin, &mut menu, &mut window, &mut exit);
        }
        keys.reset_all();
        return;
    }
    if menu.lobby.as_ref().is_some_and(|s| !s.editing) {
        let car_open = menu.modals.car_dropdown;
        let action = if menu.modals.car_dropdown {
            car_picker::keyboard_action(&mut menu, &keys, shift)
        } else if keys.just_pressed(Key::Escape) {
            Some(Action::LobbyLeave)
        } else if reverserally_core::input::menu_select(&keys) {
            Some(Action::LobbyReady)
        } else if reverserally_core::input::key_just_pressed(&keys, "KeyC") {
            Some(Action::LobbyCars)
        } else if keys.just_pressed(Key::Enter) {
            // Ignored unless this is the host and every driver is ready.
            Some(Action::LobbyStart)
        } else if reverserally_core::input::key_just_pressed(&keys, "KeyE")
            && menu.lobby.as_ref().is_some_and(lobby::Screen::can_edit)
        {
            Some(Action::LobbyEdit)
        } else {
            None
        };
        if let Some(action) = action {
            act(action, &mut menu, &mut window, &mut exit);
            menu.modals.car_picker_closed_by_key = car_open && !menu.modals.car_dropdown;
        }
        keys.reset_all();
        return;
    }
    if menu.modals.lan_open {
        if keys.just_pressed(Key::Escape) {
            act(Action::LanClose, &mut menu, &mut window, &mut exit);
        } else if physical.as_ref().is_some_and(|keys| {
            keys.any_pressed([
                KeyCode::ControlLeft,
                KeyCode::ControlRight,
                KeyCode::SuperLeft,
                KeyCode::SuperRight,
            ])
        }) && reverserally_core::input::key_just_pressed(&keys, "KeyV")
        {
            act(Action::LanPaste, &mut menu, &mut window, &mut exit);
        } else if keys.just_pressed(Key::Enter) || reverserally_core::input::menu_select(&keys) {
            act(Action::LanJoin, &mut menu, &mut window, &mut exit);
        } else {
            if keys.just_pressed(Key::Backspace) {
                if menu.modals.lan_replace_address {
                    menu.modals.lan_address.clear();
                } else {
                    menu.modals.lan_address.pop();
                }
                menu.modals.lan_replace_address = false;
            }
            for key in keys.get_just_pressed() {
                if let Key::Character(text) = key {
                    if menu.modals.lan_replace_address {
                        menu.modals.lan_address.clear();
                        menu.modals.lan_replace_address = false;
                    }
                    for c in text
                        .chars()
                        .filter(|c| c.is_ascii_alphanumeric() || ".:[]/#".contains(*c))
                    {
                        if menu.modals.lan_address.len() < 160 {
                            menu.modals.lan_address.push(c);
                        }
                    }
                }
            }
            menu.dirty = true;
        }
        keys.reset_all();
        return;
    }
    if menu.modals.info_page.is_some() {
        if reverserally_core::input::menu_select(&keys) || keys.just_pressed(Key::Escape) {
            menu.modals.info_closed_by_key = true;
            act(Action::CloseInfo, &mut menu, &mut window, &mut exit);
        }
        keys.reset_all();
        return;
    }
    if menu.modals.random_tracks.open {
        track_picker::keyboard(&mut menu, &keys, shift);
        keys.reset_all();
        return;
    }
    if menu.modals.profile_editor.is_some() {
        if menu
            .modals
            .profile_editor
            .as_ref()
            .is_some_and(|e| e.capturing.is_some())
        {
            profile_editor::capture_input(
                &mut menu,
                &keys,
                physical.as_deref(),
                gamepads.as_deref(),
            );
        } else {
            profile_editor::keyboard(&mut menu, &keys);
        }
        if menu.modals.driver_picker.is_some() && menu.modals.profile_editor.is_none() {
            menu.modals.driver_picker_closed_by_key = true;
        }
        keys.reset_all();
        return;
    }
    if menu.modals.season_calendar.typing {
        season_editor::keyboard(&mut menu, &keys);
        keys.reset_all();
        return;
    }
    if menu.modals.season_discard {
        use season_editor::Edit;
        let edit = if keys.just_pressed(Key::Escape) {
            Some(Edit::KeepEditing)
        } else if reverserally_core::input::confirm_pressed(&keys) {
            Some(Edit::Discard)
        } else {
            None
        };
        if let Some(edit) = edit {
            act(Action::EditSeason(edit), &mut menu, &mut window, &mut exit);
        }
        keys.reset_all();
        return;
    }
    if menu.modals.race_setups.is_some() {
        season_editor::race_setups::keyboard(&mut menu, &keys);
        keys.reset_all();
        return;
    }
    if menu.modals.replay_files.is_some() {
        let action = if keys.just_pressed(Key::Escape) {
            Some(Action::CloseReplays)
        } else {
            reverserally_core::input::menu_page_delta(&keys).map(Action::ReplayPage)
        };
        if let Some(action) = action {
            act(action, &mut menu, &mut window, &mut exit);
        }
        keys.reset_all();
        return;
    }
    if preview.info.is_some() {
        if keys.just_pressed(Key::Escape) || reverserally_core::input::menu_select(&keys) {
            if preview.info.as_ref().unwrap().description_open {
                preview.info.as_mut().unwrap().description_open = false;
                preview.closed_by_key = true;
                preview.revision += 1;
            } else {
                preview.close();
                preview.closed_by_key = true;
            }
        }
        keys.reset_all();
        return;
    }
    if menu.modals.driver_stats.is_some() {
        let action = if menu.modals.stats_reset_confirm {
            if keys.just_pressed(Key::Escape) {
                Some(Action::CancelStatsReset)
            } else if reverserally_core::input::confirm_pressed(&keys) {
                Some(Action::ConfirmStatsReset)
            } else {
                None
            }
        } else {
            (keys.just_pressed(Key::Escape) || reverserally_core::input::menu_select(&keys))
                .then_some(Action::CloseDriverStats)
        };
        if let Some(action) = action {
            act(action, &mut menu, &mut window, &mut exit);
            if menu.modals.driver_stats.is_none() && menu.modals.driver_picker.is_some() {
                menu.modals.driver_picker_closed_by_key = true;
            }
        }
        keys.reset_all();
        return;
    }
    if menu.modals.options_open {
        keys.reset_all();
        return;
    }
    if menu.screen == setup::Screen::Seasons
        && let Some(delta) = reverserally_core::input::menu_page_delta(&keys)
    {
        let page = Action::Season(season_editor::hub::Edit::Page(delta));
        act(page, &mut menu, &mut window, &mut exit);
        keys.reset_all();
        return;
    }
    if menu.modals.folder_dropdown {
        // Typing goes to the folder search, so only Page Up and Page Down page.
        let control = physical
            .as_ref()
            .is_some_and(|keys| keys.any_pressed([KeyCode::ControlLeft, KeyCode::ControlRight]));
        let searching = !menu.modals.folder_query.is_empty();
        let arrow = HeldArrow::step(
            previous_arrow,
            &mut held_arrow,
            &keys,
            physical.as_deref(),
            now,
        );
        let action = if keys.just_pressed(Key::Escape) {
            Some(Action::CloseFolders)
        } else if (searching && keys.just_pressed(Key::Enter))
            || (!searching && reverserally_core::input::menu_select(&keys))
        {
            // Space selects until a search is typed; then it types and Enter selects.
            let row = menu.modals.folder_cursor;
            track_grid::folder_matches(&menu)
                .contains(&row)
                .then_some(if shift {
                    Action::AddFolder(row)
                } else {
                    Action::SelectFolder(row)
                })
        } else if keys.just_pressed(Key::PageUp) || keys.just_pressed(Key::PageDown) {
            Some(Action::Folders(if keys.just_pressed(Key::PageUp) {
                -1
            } else {
                1
            }))
        } else if let Some((delta, fresh)) = arrow {
            // A tap wraps round the list; a held arrow stops at its ends.
            track_grid::move_folder_cursor(&mut menu, delta, fresh);
            None
        } else if keys.just_pressed(Key::Home) || keys.just_pressed(Key::End) {
            track_grid::folder_cursor_to_end(&mut menu, keys.just_pressed(Key::End));
            None
        } else {
            // Android draws no search field; its list stays unfiltered.
            if !menu.android_app() {
                track_grid::type_folder_search(&mut menu, &keys, control);
            }
            None
        };
        if let Some(action) = action {
            act(action, &mut menu, &mut window, &mut exit);
        }
        keys.reset_all();
        return;
    }
    if menu.modals.driver_picker.is_some() {
        if let Some(action) = driver_picker::keyboard_action(&menu, &keys, shift) {
            if matches!(action, Action::CloseDriverPicker) {
                menu.modals.driver_picker_closed_by_key = true;
            }
            act(action, &mut menu, &mut window, &mut exit);
        }
        keys.reset_all();
        return;
    }
    if menu.modals.car_dropdown {
        let action = car_picker::keyboard_action(&mut menu, &keys, shift);
        if let Some(action) = action {
            act(action, &mut menu, &mut window, &mut exit);
            menu.modals.car_picker_closed_by_key = !menu.modals.car_dropdown;
        }
        keys.reset_all();
        return;
    }
    let tracks_shown = setup::integrated(&menu);
    let control = physical.as_ref().is_some_and(|keys| {
        keys.any_pressed([
            KeyCode::ControlLeft,
            KeyCode::ControlRight,
            KeyCode::SuperLeft,
            KeyCode::SuperRight,
        ])
    });
    if menu.track_list.typing && tracks_shown {
        track_grid::type_keys(&mut menu, &keys, control);
        // Tab leaves the search box and still moves to the next section.
        if !keys.just_pressed(Key::Tab) {
            keys.reset_all();
            return;
        }
    } else if tracks_shown
        && control
        && physical
            .as_ref()
            .is_some_and(|keys| keys.just_pressed(KeyCode::KeyF))
    {
        if setup::integrated(&menu) {
            setup::select_tab(&mut menu, setup::RaceTab::CarsTracks);
        }
        track_grid::start_typing(&mut menu);
        keys.reset_all();
        return;
    }
    if setup::integrated(&menu) {
        let mut action = if keys.just_pressed(Key::Escape) {
            Some(Action::Back)
        } else if keys.just_pressed(Key::Tab) {
            setup::cycle_component(&mut menu, shift);
            None
        } else if reverserally_core::input::key_just_pressed(&keys, "KeyF") {
            menu.setup_component = setup::ComponentFocus::Track;
            Some(Action::OpenFolders)
        } else if reverserally_core::input::key_just_pressed(&keys, "KeyR")
            && menu.setup_component.tab() == setup::RaceTab::CarsTracks
        {
            Some(Action::OpenRandomTracks)
        } else if reverserally_core::input::key_just_pressed(&keys, "KeyO") {
            Some(Action::Options)
        } else if reverserally_core::input::key_just_pressed(&keys, "KeyI") {
            if tooltips::toggle(&mut menu) {
                None
            } else if menu.setup_component == setup::ComponentFocus::Track {
                if let Some(track) = menu.track.and_then(|i| menu.catalog.tracks.get(i)) {
                    preview.pace = menu.pace();
                    preview.show(
                        track.path.clone(),
                        track.name.clone(),
                        track.error.clone(),
                        menu.preferences
                            .as_ref()
                            .is_some_and(|a| a.preferences.game.reverse_track),
                    );
                }
                None
            } else {
                menu.setup_actions
                    .get(menu.setup_cursor)
                    .and_then(|c| match c.action {
                        Action::RosterDriver(i)
                        | Action::OpenCars(i)
                        | Action::RemoveRaceDriver(i) => Some(Action::DriverStats(i)),
                        _ => None,
                    })
            }
        } else if keys.just_pressed(Key::Enter) {
            setup::start_action(&menu)
        } else if reverserally_core::input::menu_select(&keys) {
            let action = menu.setup_actions.get(menu.setup_cursor).map(|c| c.action);
            if shift && matches!(action, Some(Action::OpenCars(_))) {
                Some(Action::MatchRosterCars)
            } else if shift && let Some(Action::QuickAddDriver(kind)) = action {
                Some(Action::ChooseDriver(kind))
            } else if shift && let Some(Action::Track(i)) = action {
                Some(Action::OnlyTrack(i))
            } else {
                action
            }
        } else if reverserally_core::input::key_just_pressed(&keys, "KeyD") {
            Some(Action::Distance)
        } else if reverserally_core::input::key_just_pressed(&keys, "Minus") {
            if menu.setup_component == setup::ComponentFocus::Drivers {
                setup::skill_action(&menu, -1)
            } else {
                Some(Action::Laps(-1))
            }
        } else if reverserally_core::input::key_just_pressed(&keys, "Equal") {
            if menu.setup_component == setup::ComponentFocus::Drivers {
                setup::skill_action(&menu, 1)
            } else {
                Some(Action::Laps(1))
            }
        } else if let Some(delta) = reverserally_core::input::menu_page_delta(&keys) {
            setup::page_action(&menu, delta)
        } else if menu.setup_component == setup::ComponentFocus::Track
            && (keys.just_pressed(Key::Home) || keys.just_pressed(Key::End))
        {
            track_grid::first_or_last(&mut menu, keys.just_pressed(Key::End));
            None
        } else {
            let adjusting = setup::adjustment_action(&menu, 1).is_some();
            let fresh_arrow = |logical, code| {
                keys.just_pressed(logical)
                    && (!adjusting
                        || physical
                            .as_ref()
                            .is_none_or(|keys| !keys.pressed(code) || keys.just_pressed(code)))
            };
            let dx = i32::from(fresh_arrow(Key::ArrowRight, KeyCode::ArrowRight))
                - i32::from(fresh_arrow(Key::ArrowLeft, KeyCode::ArrowLeft));
            let dy = i32::from(keys.just_pressed(Key::ArrowDown))
                - i32::from(keys.just_pressed(Key::ArrowUp));
            if shift && dy != 0 && menu.setup_component == setup::ComponentFocus::Drivers {
                setup::move_driver(&mut menu, dy);
                None
            } else if shift && dx != 0 && menu.setup_component == setup::ComponentFocus::Drivers {
                setup::skill_action(&menu, dx)
            } else if dx != 0
                && let Some(action) = setup::adjustment_action(&menu, dx)
            {
                Some(action)
            } else {
                if dx != 0 || dy != 0 {
                    setup::move_focus(&mut menu, dx, dy);
                }
                None
            }
        };
        let direction = physical.as_ref().map_or(0, |keys| {
            i32::from(keys.pressed(KeyCode::ArrowRight))
                - i32::from(keys.pressed(KeyCode::ArrowLeft))
        });
        if direction != 0 && !shift {
            let target = setup::adjustment_action(&menu, direction);
            if let Some(mut hold) = previous_hold
                .filter(|hold| hold.matches(&menu) && same_control(Some(hold.action), target))
            {
                // Ignore operating-system key repeat; use the same cadence on every platform.
                if same_control(action, target) {
                    action = None;
                }
                if action.is_none() && hold.due(now) {
                    action = target;
                }
                *held = Some(hold);
            } else if let Some(target) = target.filter(|a| repeatable(*a))
                && same_control(action, Some(target))
            {
                *held = Some(HeldControl::new(&menu, target, now));
            }
        }
        if let Some(action) = action {
            act(action, &mut menu, &mut window, &mut exit);
        }
        keys.reset_all();
        return;
    }
    let action = if keys.just_pressed(Key::Escape) {
        Some(if menu.screen == setup::Screen::Home {
            Action::Exit
        } else {
            Action::Back
        })
    } else if info && menu.screen == setup::Screen::Race {
        tooltips::toggle(&mut menu);
        None
    } else if reverserally_core::input::key_just_pressed(&keys, "KeyO") {
        Some(Action::Options)
    } else if reverserally_core::input::menu_select(&keys)
        || (menu.screen == setup::Screen::Home && keys.just_pressed(Key::Enter))
    {
        menu.setup_actions.get(menu.setup_cursor).map(|c| c.action)
    } else if keys.just_pressed(Key::Enter) {
        setup::start_action(&menu)
    } else if (keys.just_pressed(Key::ArrowLeft) || keys.just_pressed(Key::ArrowRight))
        && let Some(action) = setup::adjustment_action(
            &menu,
            if keys.just_pressed(Key::ArrowLeft) {
                -1
            } else {
                1
            },
        )
    {
        Some(action)
    } else {
        let previous = keys.just_pressed(Key::ArrowUp)
            || keys.just_pressed(Key::ArrowLeft)
            || (keys.just_pressed(Key::Tab) && keys.pressed(Key::Shift));
        let next = keys.just_pressed(Key::ArrowDown)
            || keys.just_pressed(Key::ArrowRight)
            || keys.just_pressed(Key::Tab);
        if (previous || next) && !menu.setup_actions.is_empty() {
            menu.setup_cursor = (menu.setup_cursor as i32 + if previous { -1 } else { 1 })
                .rem_euclid(menu.setup_actions.len() as i32)
                as usize;
            menu.dirty = true;
        }
        None
    };
    if let Some(action) = action {
        act(action, &mut menu, &mut window, &mut exit);
    }
    keys.reset_all();
}

pub fn right_click(
    mouse: Res<ButtonInput<MouseButton>>,
    interactions: Query<(&Interaction, &Action)>,
    mut menu: ResMut<Menu>,
    window: Single<&Window>,
    mut preview: ResMut<reverserally_core::preview::State>,
) {
    if menu.android_app()
        || !window.focused
        || menu.pending.is_some()
        || preview.info.is_some()
        || menu.modals.lan_open
        || !menu.modals.notices.is_empty()
        || menu.modals.notice_closed_by_key
        || menu.modals.info_page.is_some()
        || menu.modals.info_closed_by_key
        || menu.modals.driver_stats.is_some()
        || menu.modals.season_calendar.typing
        || menu.modals.season_discard
        || menu.modals.race_setups.is_some()
        || menu.modals.replay_files.is_some()
        || menu.modals.options_open
        || menu.modals.car_dropdown
        || menu.modals.driver_picker.is_some()
        || menu.modals.driver_picker_closed_by_key
        || menu.modals.folder_dropdown
        || menu.modals.random_tracks.open
        || menu.modals.profile_editor.is_some()
        || !mouse.just_pressed(MouseButton::Right)
    {
        return;
    }
    for (interaction, action) in &interactions {
        if *interaction == Interaction::None {
            continue;
        }
        match action {
            Action::QuickAddDriver(kind) => driver_picker::choose(&mut menu, *kind),
            Action::RosterDriver(i) => menu.show_driver_stats(*i),
            Action::Track(i) => {
                let track = &menu.catalog.tracks[*i];
                preview.pace = menu.pace();
                preview.show(
                    track.path.clone(),
                    track.name.clone(),
                    track.error.clone(),
                    menu.preferences
                        .as_ref()
                        .is_some_and(|a| a.preferences.game.reverse_track),
                );
            }
            _ => continue,
        }
        break;
    }
}

/// A stationary mouse must not reclaim the cursor after keyboard navigation or
/// a preview repaint recreates the dropdown rows.
pub fn hover_car(
    interactions: Query<(&Interaction, &Action)>,
    window: Single<&Window>,
    mut previous_position: Local<Option<Vec2>>,
    mut menu: ResMut<Menu>,
) {
    let position = window.cursor_position();
    if *previous_position == position {
        return;
    }
    *previous_position = position;
    if position.is_none()
        || !menu.modals.car_dropdown
        || menu.modals.profile_editor.is_some()
        || !menu.modals.notices.is_empty()
        || menu.modals.random_tracks.open
        || menu.modals.notice_closed_by_key
    {
        return;
    }
    for (interaction, action) in &interactions {
        if *interaction == Interaction::Hovered {
            match action {
                Action::Car(i) if menu.modals.car_tier && menu.car != Some(*i) => {
                    menu.car = Some(*i);
                    menu.car_page =
                        menu.file_cars().iter().position(|c| c == i).unwrap_or(0) / CAR_ROWS;
                }
                Action::CarFile(i) if !menu.modals.car_tier && menu.modals.car_file != *i => {
                    menu.modals.car_overview_focus = false;
                    menu.modals.car_file = *i;
                    menu.car_page = *i / CAR_ROWS;
                    menu.modals.car_overview_page = 0;
                }
                _ => continue,
            }
            menu.dirty = true;
            break;
        }
    }
}

/// A menu button's interaction, action, fill and the state that marks it
/// selected or adjustable.
type MenuButton = (
    Ref<'static, Interaction>,
    &'static Action,
    &'static mut BackgroundColor,
    Option<&'static bevy::ui::RelativeCursorPosition>,
    Option<&'static setup::ControlIndex>,
    Option<&'static setup::KeyboardSelected>,
    Option<&'static layout::Selected>,
    Option<&'static modals::Backdrop>,
);

/// The mouse and touch screen, either of which can press a menu button.
#[derive(SystemParam)]
pub struct Pointers<'w> {
    mouse: Option<Res<'w, ButtonInput<MouseButton>>>,
    touches: Option<Res<'w, Touches>>,
}

pub fn buttons(
    mut interactions: Query<MenuButton>,
    context: MenuContext,
    keys: Option<Res<ButtonInput<Key>>>,
    physical: Option<Res<ButtonInput<KeyCode>>>,
    pointers: Pointers,
    time: Option<Res<Time<Real>>>,
    mut held: Local<Option<HeldControl>>,
) {
    let MenuContext {
        mut menu,
        mut window,
        mut exit,
        mut preview,
    } = context;
    let Pointers { mouse, touches } = pointers;
    let shift = keys.as_ref().is_some_and(|k| k.pressed(Key::Shift))
        || physical
            .as_ref()
            .is_some_and(|k| k.pressed(KeyCode::ShiftLeft) || k.pressed(KeyCode::ShiftRight));
    let random_closed = std::mem::take(&mut menu.modals.random_tracks.closed_by_key);
    let random_open = menu.modals.random_tracks.open || random_closed;
    let mut notice_dismissed = std::mem::take(&mut menu.modals.notice_closed_by_key);
    let notice_open = !menu.modals.notices.is_empty() || notice_dismissed;
    let info_closed_by_key = std::mem::take(&mut menu.modals.info_closed_by_key);
    let info_open = menu.modals.info_page.is_some() || info_closed_by_key;
    let driver_stats_open = menu.modals.driver_stats.is_some();
    let picker_closed_by_key = std::mem::take(&mut menu.modals.driver_picker_closed_by_key);
    let picker_open = menu.modals.driver_picker.is_some() || picker_closed_by_key;
    let folder_dropdown_open = menu.modals.folder_dropdown;
    let car_closed_by_key = std::mem::take(&mut menu.modals.car_picker_closed_by_key);
    let car_dropdown_open = menu.modals.car_dropdown || car_closed_by_key;
    let editor_open = menu.modals.profile_editor.is_some();
    let race_setups_open = menu.modals.race_setups.is_some();
    // Keep the active layer fixed for this batch, including the frame it closes.
    let preview_closed_by_key = std::mem::take(&mut preview.closed_by_key);
    let preview_open = preview.info.is_some() || preview_closed_by_key;
    let description_open = preview
        .info
        .as_ref()
        .is_some_and(|info| info.description_open);
    let touch = touches
        .as_ref()
        .and_then(|touches| (touches.iter().count() == 1).then(|| touches.iter().next().unwrap()));
    let pointer_down =
        mouse.as_ref().is_some_and(|m| m.pressed(MouseButton::Left)) || touch.is_some();
    let pointer_started = mouse
        .as_ref()
        .is_some_and(|m| m.just_pressed(MouseButton::Left))
        || touch.is_some_and(|touch| touches.as_ref().unwrap().just_pressed(touch.id()));
    let now = time.as_ref().map_or(Duration::ZERO, |time| time.elapsed());
    let controls_active = window.focused
        && setup::integrated(&menu)
        && !notice_open
        && !info_open
        && !random_open
        && !editor_open
        && !picker_open
        && !car_dropdown_open
        && !folder_dropdown_open
        && !driver_stats_open
        && !race_setups_open
        && !preview_open
        && !menu.modals.options_open
        && !menu.modals.lan_open
        && !menu.assets_busy()
        && menu.pending.is_none()
        && !menu.quit_requested;
    if !controls_active || !pointer_down || pointer_started {
        *held = None;
    }
    if let Some(mut hold) = held.take().filter(|hold| hold.matches(&menu)) {
        // Each edit repaints the menu, and Bevy marks a respawned button only Hovered
        // while the pointer stays down, so a held button repeats while hovered.
        if let Some((_, _, _, cursor, _, _, _, _)) =
            interactions
                .iter_mut()
                .find(|(interaction, action, _, _, _, _, _, _)| {
                    same_control(Some(**action), Some(hold.action))
                        && (matches!(hold.action, Action::RaceSlider(_))
                            || **interaction != Interaction::None)
                })
        {
            let edit = if let Action::RaceSlider(index) = hold.action {
                cursor.and_then(|c| c.normalized).and_then(|position| {
                    let delta = setup::slider_delta(&menu, index, position.x + 0.5);
                    (delta != 0).then_some(Action::RaceSetting(index, delta))
                })
            } else if hold.due(now) {
                Some(hold.action)
            } else {
                None
            };
            if let Some(edit) = edit {
                act(edit, &mut menu, &mut window, &mut exit);
            }
        }
        *held = Some(hold);
    }
    for (
        interaction,
        action,
        mut background,
        cursor,
        control_index,
        keyboard_selected,
        selected,
        backdrop,
    ) in &mut interactions
    {
        if !interaction.is_changed() {
            continue;
        }
        if !capabilities::allows(menu.android_app(), *action) {
            continue;
        }
        if notice_open {
            if !notice_dismissed
                && (matches!(action, Action::CloseNotice) || levels::answers(&menu, *action))
                && *interaction == Interaction::Pressed
            {
                act(*action, &mut menu, &mut window, &mut exit);
                notice_dismissed = true;
            }
            continue;
        }
        if info_open {
            if matches!(action, Action::CloseInfo) && *interaction == Interaction::Pressed {
                act(*action, &mut menu, &mut window, &mut exit);
            }
            continue;
        }
        if race_setups_open {
            if matches!(action, Action::RaceSetups(_)) && *interaction == Interaction::Pressed {
                act(*action, &mut menu, &mut window, &mut exit);
            }
            continue;
        }
        if random_open {
            if !random_closed
                && matches!(action, Action::RandomTracks(_))
                && *interaction == Interaction::Pressed
            {
                act(*action, &mut menu, &mut window, &mut exit);
            }
            continue;
        }
        if editor_open {
            if menu
                .modals
                .profile_editor
                .as_ref()
                .is_some_and(|e| e.capturing.is_some())
                && !menu.android_app()
                && !matches!(action, Action::EditProfile(EditAction::Cancel))
            {
                continue;
            }
            if matches!(action, Action::EditProfile(_)) && *interaction == Interaction::Pressed {
                act(*action, &mut menu, &mut window, &mut exit);
            } else if let Action::EditProfile(EditAction::Binding(row)) = action
                && !menu.android_app()
                && let Some(editor) = &menu.modals.profile_editor
                && editor.control_row != Some(*row)
            {
                background.0 = if *interaction == Interaction::Hovered {
                    crate::options::BINDING_HOVER
                } else {
                    PAPER
                };
            }
            continue;
        }
        if picker_open && !driver_stats_open {
            if !picker_closed_by_key && driver_picker::handles(*action) {
                if *interaction == Interaction::Pressed {
                    act(*action, &mut menu, &mut window, &mut exit);
                } else if let Action::PickDriver(i) = action {
                    background.0 = if menu
                        .modals
                        .driver_picker
                        .as_ref()
                        .is_some_and(|p| p.profile == Some(*i))
                    {
                        BLUE
                    } else {
                        PAPER
                    };
                }
            }
            continue;
        }
        if car_dropdown_open && (car_closed_by_key || !car_picker::handles(*action)) {
            continue;
        }
        if folder_dropdown_open
            && !matches!(
                action,
                Action::SelectFolder(_)
                    | Action::AddFolder(_)
                    | Action::Folders(_)
                    | Action::CloseFolders
                    | Action::DismissFolders
            )
        {
            continue;
        }
        if driver_stats_open {
            if matches!(
                action,
                Action::CloseDriverStats
                    | Action::OpenProfile(_)
                    | Action::ResetDriverStats
                    | Action::ConfirmStatsReset
                    | Action::CancelStatsReset
            ) && *interaction == Interaction::Pressed
            {
                act(*action, &mut menu, &mut window, &mut exit);
            }
            continue;
        }
        if matches!(action, Action::DismissCars | Action::DismissFolders) {
            if *interaction == Interaction::Pressed {
                act(*action, &mut menu, &mut window, &mut exit);
            }
            continue;
        }
        if preview_open {
            if preview_closed_by_key {
                continue;
            }
            if description_open || preview.info.as_ref().is_some_and(|i| i.description_open) {
                if matches!(action, Action::CloseTrackDescription)
                    && *interaction == Interaction::Pressed
                    && let Some(info) = &mut preview.info
                {
                    info.description_open = false;
                    preview.revision += 1;
                }
                continue;
            }
            if matches!(action, Action::OpenTrackDescription)
                && *interaction == Interaction::Pressed
                && let Some(info) = &mut preview.info
                && info.description.is_some()
            {
                info.description_open = true;
                preview.revision += 1;
            }
            if matches!(action, Action::ClosePreview) && *interaction == Interaction::Pressed {
                preview.close();
            }
            if matches!(action, Action::ResetRecords) && *interaction == Interaction::Pressed {
                preview.reset_records();
            }
            if matches!(action, Action::RecalibrateAi)
                && *interaction == Interaction::Pressed
                && let Some(info) = preview.info.as_ref().filter(|info| info.can_recalibrate())
            {
                let track = info.course();
                preview.close();
                menu.saves.calibration_track = Some(track);
                act(Action::RecalibrateAi, &mut menu, &mut window, &mut exit);
            }
            if matches!(action, Action::OpenEditor(_))
                && *interaction == Interaction::Pressed
                && capabilities::allows(menu.android_app(), *action)
                && let Some(info) = preview.info.as_ref()
            {
                menu.editor_request = Some(reverserally_core::editor_handoff::Request {
                    file: Some(info.course().0),
                    car: None,
                });
            }
            continue;
        }
        if *interaction == Interaction::Pressed
            && !menu.android_app()
            && (repeatable(*action) || matches!(action, Action::RaceSlider(_)))
            && (mouse.is_some() || touches.is_some())
            && !pointer_started
        {
            continue;
        }
        if *interaction == Interaction::Pressed
            && let Some(index) = control_index
        {
            setup::focus_control(&mut menu, index.0);
        }
        if matches!(action, Action::RosterDriver(_)) {
            background.0 = if keyboard_selected.is_some() {
                BLUE
            } else {
                PAPER
            };
            if *interaction == Interaction::Pressed {
                act(*action, &mut menu, &mut window, &mut exit);
            }
            continue;
        }
        // A dialog's backdrop keeps its tint: only a click on it counts.
        if backdrop.is_some() && *interaction != Interaction::Pressed {
            continue;
        }
        match *interaction {
            Interaction::Pressed => {
                if repeatable(*action) || matches!(action, Action::RaceSlider(_)) {
                    // Repainting a held button must not turn it into a fresh click.
                    if controls_active && !menu.android_app() {
                        *held = Some(HeldControl::new(&menu, *action, now));
                    }
                }
                let action = if let (Action::RaceSlider(index), Some(position)) =
                    (action, cursor.and_then(|c| c.normalized))
                {
                    Action::RaceSetting(
                        *index,
                        setup::slider_delta(&menu, *index, position.x + 0.5),
                    )
                } else if shift && let Action::Track(i) = action {
                    Action::OnlyTrack(*i)
                } else if shift && let Action::SelectFolder(row) = action {
                    Action::AddFolder(*row)
                } else {
                    *action
                };
                act(action, &mut menu, &mut window, &mut exit);
            }
            Interaction::Hovered => {
                let selected = selected.is_some()
                    || keyboard_selected.is_some()
                    || match action {
                        Action::Car(i) => menu.car == Some(*i),
                        Action::CarFile(i) => menu.modals.car_file == *i,
                        Action::SelectFolder(i) => track_grid::folder_shown(&menu, *i),
                        Action::Track(i) => menu.selected_tracks.contains(i),
                        Action::RaceTab(tab) => menu.setup_component.tab() == *tab,
                        Action::Season(season_editor::hub::Edit::Select(i)) => {
                            menu.modals.seasons.cursor == *i
                        }
                        Action::EditSeason(season_editor::Edit::Select(round)) => {
                            menu.modals.season_calendar.selected == *round
                        }
                        Action::ReverseTrack => menu
                            .preferences
                            .as_ref()
                            .is_some_and(|args| args.preferences.game.reverse_track),
                        Action::RaceSetting(i, _)
                            if setup::integrated(&menu)
                                && crate::options::RACE[*i].pointer
                                    == "/game/extended_starting_grid" =>
                        {
                            menu.preferences
                                .as_ref()
                                .is_some_and(|args| args.preferences.game.extended_starting_grid)
                        }
                        _ => setup::home_selected(&menu, action),
                    };
                background.0 = if let Action::Track(i) = action {
                    track_grid::fill(&menu, *i, true)
                } else if matches!(action, Action::RaceSlider(_)) {
                    PAPER
                } else if selected {
                    BLUE
                } else {
                    Color::srgb_u8(190, 210, 224)
                };
            }
            Interaction::None => {
                let selected = selected.is_some()
                    || keyboard_selected.is_some()
                    || match action {
                        Action::Car(i) => menu.car == Some(*i),
                        Action::CarFile(i) => menu.modals.car_file == *i,
                        Action::SelectFolder(i) => track_grid::folder_shown(&menu, *i),
                        Action::Track(i) => menu.selected_tracks.contains(i),
                        Action::RaceTab(tab) => menu.setup_component.tab() == *tab,
                        Action::Season(season_editor::hub::Edit::Select(i)) => {
                            menu.modals.seasons.cursor == *i
                        }
                        Action::EditSeason(season_editor::Edit::Select(round)) => {
                            menu.modals.season_calendar.selected == *round
                        }
                        Action::ReverseTrack => menu
                            .preferences
                            .as_ref()
                            .is_some_and(|args| args.preferences.game.reverse_track),
                        Action::RaceSetting(i, _)
                            if setup::integrated(&menu)
                                && crate::options::RACE[*i].pointer
                                    == "/game/extended_starting_grid" =>
                        {
                            menu.preferences
                                .as_ref()
                                .is_some_and(|args| args.preferences.game.extended_starting_grid)
                        }
                        _ => setup::home_selected(&menu, action),
                    };
                background.0 = if let Action::Track(i) = action {
                    track_grid::fill(&menu, *i, false)
                } else if matches!(action, Action::RaceSlider(_)) {
                    PAPER
                } else if selected {
                    BLUE
                } else {
                    PAPER
                };
            }
        }
    }
}
