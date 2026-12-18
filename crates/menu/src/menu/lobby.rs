//! Private pre-race setup. The EOS connection survives the transition into driving.
use super::*;
use reverserally_core::{loading::Task, multiplayer::LobbyTransfer};
use reverserally_engine::assets;
use reverserally_net::{
    eos::{
        self,
        roster::{Member, Setup, View},
    },
    lan::{self, transport::Connection},
};
use std::{
    sync::{Arc, Mutex},
    time::Instant,
};
pub mod cars;

pub struct PreparedSetup {
    setup: Setup,
    assets: Arc<lan::sharing::Catalog>,
}

pub struct Screen {
    connection: u64,
    hello_at: Instant,
    pub racing: bool,
    after_generation: u64,
    pub editing: bool,
    host: bool,
    profile: Option<Driver>,
    pub args: Args,
    transfer: Arc<Mutex<LobbyTransfer>>,
    status: Arc<Mutex<eos::Status>>,
    setup_task: Option<Task<PreparedSetup>>,
    check_task: Option<Task<()>>,
    progress: lan::private::Progress,
    check_started: Instant,
    checked: u64,
    connected: bool,
    ready_latched: bool,
    checking: u64,
    view: View,
    invitation: Option<String>,
    message: String,
    ping_label: String,
    car_catalog: Vec<Entry>,
    car_drivers: Vec<Driver>,
    car_previews: Vec<Option<Handle<Image>>>,
    car_picker_revision: u64,
    car_error: Option<String>,
    rounds: std::collections::VecDeque<PathBuf>,
    continuing: bool,
}
impl Drop for Screen {
    fn drop(&mut self) {
        self.progress.cancel();
    }
}

fn selected_rounds(menu: &Menu) -> std::collections::VecDeque<PathBuf> {
    menu.selected_tracks
        .iter()
        .skip(1)
        .map(|&i| menu.catalog.tracks[i].path.clone())
        .collect()
}

fn new_series(menu: &Menu, args: &Args) -> Option<eos::roster::Series> {
    (menu.selected_tracks.len() > 1).then(|| eos::roster::Series {
        id: profiles::new_id(),
        round: 1,
        total: menu.selected_tracks.len(),
        points: vec![0; menu.roster.len()],
        awards: args.preferences.points,
        starting_order: args.preferences.game.starting_order,
    })
}

fn host_args(menu: &mut Menu) -> Result<Args> {
    ensure!(
        menu.multiplayer_profile.is_some(),
        "Save your multiplayer profile before hosting"
    );
    ensure!(
        (1..=lan::CAR_LIMIT).contains(&menu.roster.len())
            && (1..=1024).contains(&menu.selected_tracks.len())
            && menu.race_length() > 0
            && !menu.qualifying_enabled(),
        "Choose one to {} drivers, GR1 tracks, a positive race length and qualifying off",
        lan::CAR_LIMIT
    );
    let modal = menu.modals.lan_open;
    menu.modals.lan_open = true;
    let result = menu.start();
    menu.modals.lan_open = modal;
    result?;
    let mut args = menu.pending.take().unwrap();
    menu.pending_season = None;
    args.eos_host = true;
    args.eos_lobby = true;
    args.eos_public = menu.lobby.as_ref().is_some_and(|s| s.args.eos_public);
    args.eos_discovery = None;
    args.eos_join = None;
    args.lan_host = None;
    args.lan_join = None;
    args.lan_private = false;
    args.eos_invite_out = None;
    args.eos_local_host = None;
    args.preferences.game.extended_starting_grid = true;
    Ok(args)
}
fn setup_task(
    args: &Args,
    revision: u64,
    series: Option<eos::roster::Series>,
    rounds: Vec<PathBuf>,
) -> Result<Task<PreparedSetup>> {
    let args = args.clone();
    Task::spawn(move || {
        // Reject a broken later round before admitting the initial series.
        let total = rounds.len() + 1;
        for (round, path) in std::iter::once(args.track.clone().context("Missing track")?)
            .chain(rounds)
            .enumerate()
        {
            let mut round_args = args.clone();
            round_args.track = Some(path.clone());
            (|| -> Result<()> {
                let track = assets::track::Track::decode(&assets::records::read_bounded(
                    &path,
                    assets::track::MAX_SIZE,
                )?)?;
                lan::state::validate_surface_dimensions(track.land.len())?;
                launch::validate_track_launch(&round_args, true)
            })()
            .with_context(|| format!("Round {} of {total}, {}", round + 1, path.display()))?;
        }
        let mut setup = manifest(&args, revision)?;
        setup.series = series;
        setup.validate()?;
        let assets = reverserally_core::multiplayer::shared_assets(&args, &setup.assets)?;
        Ok(PreparedSetup { setup, assets })
    })
}
fn manifest(args: &Args, revision: u64) -> Result<Setup> {
    let path = args.track.as_ref().context("Missing track")?;
    let mut track = assets::track::Track::decode(&assets::records::read_bounded(
        path,
        assets::track::MAX_SIZE,
    )?)?;
    lan::state::validate_surface_dimensions(track.land.len())?;
    if args.reverse_track {
        track.reverse()?;
    }
    let track_name = path
        .file_stem()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned();
    let mut assets = vec![lan::Asset {
        kind: "tracks".into(),
        name: track_name.clone(),
        sha256: track.course_sha256(),
        reversed: args.reverse_track,
    }];
    let path = args.roster.as_ref().context("Missing roster")?;
    let bytes = fs::read(path).with_context(|| format!("Read roster {}", path.display()))?;
    let entries: Vec<assets::launch::Entry> = serde_json::from_slice(&bytes)
        .with_context(|| format!("Parse roster {}", path.display()))?;
    let (_, rows) = assets::launch::roster(
        &entries,
        path.parent().context("Roster path has no folder")?,
        args.asset_root.as_deref(),
        true,
        0,
    )?;
    let mut drivers = Vec::new();
    let pack_path = rows
        .first()
        .map(|r| r.car.as_str())
        .context("Missing car pack")?;
    ensure!(
        rows.iter().all(|r| r.car == pack_path),
        "All multiplayer slots must use cars from the same .car file"
    );
    let pack = assets::records::read_bounded(
        std::path::Path::new(pack_path),
        assets::car::MAX_PACK_BYTES,
    )?;
    let cars = pack_cars(&pack)?;
    assets.push(lan::Asset {
        kind: "car-packs".into(),
        name: std::path::Path::new(pack_path)
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned(),
        sha256: assets::sha256(&pack),
        reversed: false,
    });
    for row in &rows {
        let hash = row.definition_sha256.clone();
        let car = row.car_name.clone();
        ensure!(
            cars.iter().any(|c| c.sha256 == hash),
            "Selected car is not drivable"
        );
        drivers.push(eos::roster::Driver {
            id: row.id.clone(),
            name: row.label.clone(),
            car,
            member: None,
            profile: None,
            car_index: row.car_index as u32,
            primary_color: row.primary_color.context("Missing primary color")?,
            secondary_color: row.secondary_color.context("Missing secondary color")?,
            helmet_color: row.helmet_color,
        });
    }
    let distance = if let Some(minutes) = args.minutes {
        format!("{minutes} minutes")
    } else if let Some(km) = args.kilometers {
        format!("{km} km")
    } else {
        let laps = args.laps.unwrap_or(0);
        format!("{laps} {}", if laps == 1 { "lap" } else { "laps" })
    };
    let c = &args.preferences.consumables;
    let setup = Setup {
        version: 4,
        revision,
        build: reverserally_core::multiplayer::build(),
        track: track_name,
        rules: format!(
            "{distance}  |  Fuel {}%  |  Tyres {}%  |  Damage {}%{}",
            c.fuel_use,
            c.tyre_wear,
            c.damage,
            if args.reverse_track {
                "  |  Reverse"
            } else {
                ""
            }
        ),
        assets,
        drivers,
        cars,
        starting: false,
        editing: false,
        reconnecting: Vec::new(),
        series: None,
    };
    setup.validate()?;
    Ok(setup)
}

fn pack_cars(bytes: &[u8]) -> Result<Vec<eos::roster::Car>> {
    let pack = assets::car::decode_pack(bytes)?;
    let mut cars = Vec::new();
    for (index, car) in pack.iter().enumerate() {
        car.validate_visual()?;
        ensure!(car.hd_warning.is_none(), "Invalid shared car HD extension");
        if car.validate_handling().is_ok() {
            cars.push(eos::roster::Car {
                name: car.name.clone(),
                index: index as u32,
                sha256: assets::sha256(&car.definition.raw),
            });
        }
    }
    ensure!(
        !cars.is_empty() && cars.len() <= 128,
        "Car packs in multiplayer require 1..128 drivable cars"
    );
    Ok(cars)
}

fn json_len(value: &impl serde::Serialize) -> usize {
    serde_json::to_vec(value).map_or(usize::MAX, |bytes| bytes.len())
}

/// A lobby place at its largest: member places carry an identity, the widest
/// profile and the pack's longest car name, as a guest could make them.
fn widest_place(slot: usize, driver: &Driver, cars: &[eos::roster::Car]) -> eos::roster::Driver {
    let seated = slot < lan::MEMBER_LIMIT;
    let car = cars
        .iter()
        .filter(|_| seated)
        .max_by_key(|c| c.name.len())
        .or_else(|| cars.iter().find(|c| c.index == driver.car_index))
        .or(cars.first());
    // Names count characters; the widest take four bytes each.
    let profile = eos::roster::Profile {
        name: "\u{1d54f}".repeat(40),
        short_name: "\u{1d54f}".repeat(3),
        primary_color: [255; 3],
        secondary_color: [255; 3],
        helmet_color: Some([255; 3]),
    };
    eos::roster::Driver {
        id: reverserally_engine::physics::world::IDS
            .get(slot)
            .copied()
            .unwrap_or_default()
            .into(),
        name: driver.name.clone(),
        car: car.map(|c| c.name.clone()).unwrap_or_default(),
        member: seated.then(|| "0".repeat(32)),
        profile: seated.then_some(profile),
        car_index: car.map_or(driver.car_index, |c| c.index),
        primary_color: driver.primary_color,
        secondary_color: driver.secondary_color,
        helmet_color: driver.helmet_color,
    }
}

/// The lobby setup the multiplayer roster becomes once the lobby fills, at its
/// largest: every place as wide as it can grow, the longest selected track
/// name and the widest series points. `None` until the roster names a car
/// pack the catalog lists.
fn widest_setup(menu: &Menu) -> Option<Setup> {
    let pack = menu.drivers[*menu.roster.first()?].car.clone();
    let cars: Vec<_> = menu
        .catalog
        .cars
        .iter()
        .filter(|c| c.path == pack && c.error.is_none())
        .map(|c| eos::roster::Car {
            name: c.name.clone(),
            index: c.index,
            sha256: "0".repeat(64),
        })
        .collect();
    if cars.is_empty() {
        return None;
    }
    let track = menu
        .selected_tracks
        .iter()
        .filter_map(|&i| menu.catalog.tracks.get(i))
        .map(|t| {
            t.path
                .file_stem()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned()
        })
        .max_by_key(String::len)
        .unwrap_or_default();
    let asset = |kind: &str, name: String| lan::Asset {
        kind: kind.into(),
        name,
        sha256: "0".repeat(64),
        reversed: false,
    };
    let preferences = menu.preferences.as_ref().map(|args| &args.preferences);
    Some(Setup {
        version: 4,
        revision: u64::MAX,
        build: reverserally_core::multiplayer::build(),
        track: track.clone(),
        rules: format!(
            "{} minutes  |  Fuel 999%  |  Tyres 999%  |  Damage 999%  |  Reverse",
            u32::MAX
        ),
        assets: vec![
            asset("tracks", track),
            asset(
                "car-packs",
                pack.file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .into_owned(),
            ),
        ],
        drivers: menu
            .roster
            .iter()
            .enumerate()
            .map(|(slot, &i)| widest_place(slot, &menu.drivers[i], &cars))
            .collect(),
        cars,
        starting: false,
        editing: false,
        reconnecting: vec!["0".repeat(32); lan::GUEST_LIMIT],
        series: (menu.selected_tracks.len() > 1).then(|| eos::roster::Series {
            id: profiles::new_id(),
            round: menu.selected_tracks.len(),
            total: menu.selected_tracks.len(),
            points: vec![u32::MAX; menu.roster.len()],
            awards: preferences.map(|p| p.points).unwrap_or_default(),
            starting_order: preferences
                .map(|p| p.game.starting_order)
                .unwrap_or_default(),
        }),
    })
}

/// The most drivers the lobby setup holds within its metadata limit for the
/// selected tracks and car pack, counted at the size [`widest_setup`] gives
/// them, so a roster within this room still fits once the lobby fills. A
/// further driver is counted like the last one in the roster.
pub fn metadata_room(menu: &Menu) -> usize {
    let Some(setup) = widest_setup(menu) else {
        return lan::CAR_LIMIT;
    };
    // A place costs its entry, a comma and its series points.
    let points = if setup.series.is_some() {
        ",4294967295".len()
    } else {
        0
    };
    let cost = |place: &eos::roster::Driver| json_len(place) + 1 + points;
    let mut total = json_len(&setup);
    let mut room = setup.drivers.len();
    while total > eos::roster::MAX_SETUP_BYTES && room > 0 {
        room -= 1;
        total = total.saturating_sub(cost(&setup.drivers[room]));
    }
    if room == setup.drivers.len() {
        let last = &menu.drivers[*menu.roster.last().unwrap()];
        while room < lan::CAR_LIMIT {
            total += cost(&widest_place(room, last, &setup.cars));
            if total > eos::roster::MAX_SETUP_BYTES {
                break;
            }
            room += 1;
        }
    }
    room.min(lan::CAR_LIMIT)
}
pub fn host(menu: &mut Menu) -> Result<()> {
    let args = host_args(menu)?;
    let rounds = selected_rounds(menu);
    let series = new_series(menu, &args);
    let task = setup_task(&args, 1, series, rounds.iter().cloned().collect())?;
    let report = reverserally_engine::paths::data_directory(args.data_dir.as_deref())?
        .join("lobby")
        .join(stamp().to_string());
    let mut options = args.eos_options(&report)?;
    // The startup --eos-invite-out names the lobby's file; its races reuse the lobby.
    options.invite_out = menu
        .preferences
        .as_ref()
        .and_then(|startup| startup.eos_invite_out.clone());
    let host = eos::lobby::Host::open(options, lan::MEMBER_LIMIT as u32)?;
    let status = host.status.clone();
    {
        let mut status = status.lock().unwrap();
        status.lobby_control.enabled = true;
        status.lobby_control.public_lobby = Some(args.eos_public);
    }
    let transfer = Arc::new(Mutex::new(LobbyTransfer {
        host: Some(host),
        ..Default::default()
    }));
    let mut screen = Screen::new(args, true, transfer, status, Some(task))?;
    screen.rounds = rounds;
    screen.profile = menu.multiplayer_profile.clone();
    menu.lobby = Some(screen);
    menu.modals.lan_open = false;
    menu.dirty = true;
    Ok(())
}
pub fn join(menu: &mut Menu, args: Args) -> Result<()> {
    if menu.multiplayer_profile.is_none() {
        menu.multiplayer_profile = profiles::multiplayer::read(&menu.driver_settings)?;
        if menu.multiplayer_profile.is_none() {
            setup::switch_mode(menu, setup::Mode::Multiplayer);
            setup::navigate(menu, setup::Screen::Multiplayer);
            profile_editor::open_multiplayer(menu);
            menu.multiplayer_join = Some(args);
            return Ok(());
        }
    }
    let report = reverserally_engine::paths::data_directory(args.data_dir.as_deref())?
        .join("lobby")
        .join(stamp().to_string());
    let guest = Connection::eos(args.eos_options(&report)?)?;
    // This packet initiates P2P. The host retains it until the Ready/Start gate
    // opens; sending no traffic here would leave both ends waiting forever.
    ensure!(
        guest.send(lan::Packet::new(lan::Message::Hello {
            protocol: lan::PROTOCOL.into(),
            build: reverserally_core::multiplayer::build(),
        }))?,
        "Cannot initiate lobby connection"
    );
    let status = guest.eos_status.clone().context("Missing lobby status")?;
    status.lock().unwrap().lobby_control.enabled = true;
    let transfer = Arc::new(Mutex::new(LobbyTransfer {
        guest: Some(guest),
        ..Default::default()
    }));
    let mut screen = Screen::new(args, false, transfer, status, None)?;
    screen.profile = menu.multiplayer_profile.clone();
    menu.lobby = Some(screen);
    menu.modals.lan_open = false;
    menu.dirty = true;
    Ok(())
}
impl Screen {
    fn season(&self, args: &Args) -> Option<Season> {
        let transfer = self.transfer.lock().unwrap();
        let series = transfer.setup.as_ref()?.series.as_ref()?;
        let mut args = args.clone();
        args.preferences.points = series.awards;
        Some(Season {
            args,
            // Network rounds use this deque only for the remaining count. The
            // host's parked screen owns the actual track queue and advancement.
            tracks: std::iter::repeat_n(PathBuf::new(), series.total - series.round).collect(),
            race: series.round,
            points: series.points.clone(),
            round_points: None,
            saved: None,
            request: None,
        })
    }
    pub fn launch_args(&self, local: Option<&Args>) -> Args {
        let mut args = self.args.clone();
        // A retained lobby captures race setup, but the rendering cap belongs
        // to this machine and may have changed since entering the lobby.
        if let Some(local) = local {
            args.render_fps = local.render_fps;
            args.vsync = local.vsync;
            args.preferences.graphics.render_fps = local.preferences.graphics.render_fps;
            args.preferences.graphics.vsync = local.preferences.graphics.vsync;
        }
        args.menu = false;
        args.no_menu = true;
        args.lobby_transfer = Some(self.transfer.clone());
        // Explicit diagnostic/recording paths belong to a race, not the
        // retained group. Never overwrite the preceding race's evidence.
        let generation = self.transfer.lock().unwrap().generation;
        if let Some(path) = &mut args.mp_report {
            *path = path.join(format!("race-{generation}"));
        }
        if let Some(path) = &mut args.out {
            *path = path.join(format!("race-{generation}"));
        }
        if let Some(path) = &mut args.record {
            let stem = path.file_stem().unwrap_or_default().to_string_lossy();
            *path = path.with_file_name(format!("{stem}-race-{generation}.rrr"));
        }
        args
    }
    pub fn new(
        args: Args,
        host: bool,
        transfer: Arc<Mutex<LobbyTransfer>>,
        status: Arc<Mutex<eos::Status>>,
        setup_task: Option<Task<PreparedSetup>>,
    ) -> Result<Self> {
        Ok(Self {
            connection: eos::reconnect::nonce()?,
            hello_at: Instant::now(),
            racing: false,
            after_generation: 0,
            editing: false,
            host,
            profile: None,
            args,
            transfer,
            status,
            setup_task,
            check_task: None,
            progress: Default::default(),
            check_started: Instant::now(),
            checked: 0,
            connected: false,
            ready_latched: false,
            checking: 0,
            view: Default::default(),
            invitation: None,
            message: "Connecting to race lobby…".into(),
            ping_label: String::new(),
            car_catalog: Vec::new(),
            car_drivers: Vec::new(),
            car_previews: Vec::new(),
            car_picker_revision: 0,
            car_error: None,
            rounds: Default::default(),
            continuing: false,
        })
    }
    pub fn picker_cars(&self) -> &[Entry] {
        &self.car_catalog
    }
    pub fn picker_driver(&self) -> Option<&Driver> {
        let slot = self
            .view
            .setup
            .as_ref()?
            .drivers
            .iter()
            .position(|d| d.member.as_ref() == Some(&self.view.local))?;
        self.car_drivers.get(slot)
    }
    fn can_choose_car(&self) -> bool {
        !self.editing
            && self.ready()
            && self.view.setup.as_ref().is_some_and(|s| !s.starting)
            && !self.car_catalog.is_empty()
            && self.picker_driver().is_some()
    }
    fn ready(&self) -> bool {
        self.connected
            && self.view.setup.as_ref().is_some_and(|s| {
                self.checked == s.revision
                    && !s.editing
                    && (s.starting
                        || self.host
                        || s.drivers
                            .iter()
                            .any(|d| d.member.as_ref() == Some(&self.view.local)))
            })
    }
    /// The host can reopen race setup until the race starts.
    pub fn can_edit(&self) -> bool {
        self.host && self.view.setup.as_ref().is_some_and(|s| !s.starting)
    }
    fn can_start(&self) -> bool {
        self.host
            && self.connected
            && !self.editing
            && self.view.setup.as_ref().is_some_and(|s| {
                s.can_start(&self.view.owner, &self.view.members, &self.view.states)
                    && (self.profile.is_none()
                        || s.drivers
                            .iter()
                            .all(|d| d.member.is_none() || d.profile.is_some()))
            })
    }
    /// A member's place as the lobby shows it, or None for an AI place.
    fn member_state(&self, setup: &Setup, driver: &eos::roster::Driver) -> Option<&'static str> {
        let id = driver.member.as_ref()?;
        let state = self.view.states.get(id);
        Some(if !self.view.members.contains(id) {
            "Reserved"
        } else if state.is_some_and(|s| !s.error.is_empty()) {
            "Incompatible"
        } else if state.is_some_and(|s| s.ready && s.revision == setup.revision) {
            "Ready"
        } else {
            "Not ready"
        })
    }
    /// The status line under the roster.
    fn shown_message(&self) -> &str {
        let unassigned = self.view.setup.as_ref().is_some_and(|s| {
            !s.starting
                && self.view.members.iter().any(|id| {
                    id != &self.view.owner
                        && !s.drivers.iter().any(|d| d.member.as_ref() == Some(id))
                })
        });
        if let Some(message) = self.connection_message() {
            message
        } else if unassigned {
            "A guest has no driver place. The host must add a human driver or that guest must leave."
        } else {
            &self.message
        }
    }
    /// The lobby as a UI script reads it.
    pub fn script_view(&self) -> super::script_view::ScriptLobby {
        use super::script_view::{ScriptLobby, ScriptMember};
        let setup = self.view.setup.as_ref();
        let own = self.status.lock().unwrap().lobby_control.member.clone();
        ScriptLobby {
            role: if self.host { "host" } else { "guest" },
            connected: self.connected,
            verified: setup.is_some_and(|s| self.checked == s.revision),
            editing: setup.is_some_and(|s| s.editing) || self.editing,
            starting: setup.is_some_and(|s| s.starting),
            can_ready: self.ready(),
            ready: own.is_some_and(|m| m.ready && setup.is_some_and(|s| m.revision == s.revision)),
            can_start: self.can_start(),
            can_choose_car: self.can_choose_car(),
            invitation: self.invitation.is_some(),
            track: setup.map(|s| s.track.clone()),
            message: self.shown_message().into(),
            members: setup
                .into_iter()
                .flat_map(|s| s.drivers.iter().map(move |d| (s, d)))
                .filter_map(|(s, driver)| {
                    let state = self.member_state(s, driver)?;
                    let id = driver.member.as_ref()?;
                    Some(ScriptMember {
                        name: driver
                            .profile
                            .as_ref()
                            .map_or(driver.name.clone(), |p| p.name.clone()),
                        car: driver.car.clone(),
                        ready: state == "Ready",
                        state: match state {
                            "Ready" => "ready",
                            "Reserved" => "reserved",
                            "Incompatible" => "incompatible",
                            _ => "not_ready",
                        },
                        you: *id == self.view.local,
                        host: *id == self.view.owner,
                        profile: driver.profile.is_some(),
                        current: self
                            .view
                            .states
                            .get(id)
                            .is_some_and(|m| m.revision == s.revision),
                    })
                })
                .collect(),
        }
    }
    fn connection_message(&self) -> Option<&'static str> {
        (!self.connected && self.view.setup.as_ref().is_some_and(|s| self.checked == s.revision && !s.editing))
            .then_some(if self.host {
                "Setup verified. Waiting for the race connection to every guest before Ready is available…"
            } else {
                "Setup verified. Waiting for the race connection to the host before Ready / Rejoin is available…"
            })
    }
    fn update(&mut self) -> Result<bool> {
        let mut transfer = self.transfer.lock().unwrap();
        if let Some(host) = &transfer.host {
            host.check()?;
        }
        if let Some(guest) = &transfer.guest {
            if self.after_generation == 0
                && !self.connected
                && self.hello_at.elapsed() >= Duration::from_millis(500)
                && guest.send(lan::Packet::new(lan::Message::Hello {
                    protocol: lan::PROTOCOL.into(),
                    build: reverserally_core::multiplayer::build(),
                }))?
            {
                self.hello_at = Instant::now();
            }
            // No new race can send Welcome until this guest sends its fresh,
            // generation-bound Hello after observing the agreed Start.
            guest.check()?;
            for _ in 0..16 {
                if guest.receive()?.is_none() {
                    break;
                }
            }
        }
        if self.host {
            while let Some(peer) = transfer.host.as_ref().unwrap().accept()? {
                transfer.peers.push(peer);
            }
            // Clear old race traffic and the initial connectivity Hello. Each
            // race sends a new Hello after its agreed generation is installed.
            transfer.peers.retain_mut(|peer| {
                let healthy = (|| -> Result<()> {
                    peer.check()?;
                    for _ in 0..16 {
                        if peer.receive()?.is_none() {
                            break;
                        }
                    }
                    Ok(())
                })()
                .is_ok();
                if !healthy {
                    peer.disconnect();
                }
                healthy
            });
        }
        let mut status = self.status.lock().unwrap();
        self.invitation = status.invitation.clone();
        let guest_connected = status.diagnostics.network.is_some();
        self.ping_label = if self.host {
            String::new()
        } else {
            status.host_ping.label()
        };
        let control = &mut status.lobby_control;
        if let Some(error) = &control.error {
            anyhow::bail!("{error}");
        }
        let previous_members = self.view.members.clone();
        let membership_changed = previous_members != control.view.members;
        self.view = control.view.clone();
        let departed = self.view.departed_since(&previous_members);
        self.connected = if self.host {
            self.view
                .members
                .iter()
                .filter(|id| *id != &self.view.owner)
                .all(|id| {
                    transfer.peers.iter().any(|p| {
                        p.eos_status.as_ref().is_some_and(|s| {
                            let s = s.lock().unwrap();
                            s.member_id.as_ref() == Some(id) && s.diagnostics.network.is_some()
                        })
                    })
                })
        } else {
            guest_connected
        };
        if self.host {
            if let Some(result) = self.setup_task.as_ref().and_then(Task::poll) {
                let PreparedSetup { mut setup, assets } = result?;
                transfer.lobby_assets = assets;
                if let Some(previous) = &control.setup {
                    setup.supersede(previous);
                    if self.continuing {
                        setup.drivers.clone_from(&previous.drivers);
                    }
                }
                control.setup = Some(setup);
                self.setup_task = None;
            }
            for peer in &transfer.peers {
                peer.assets.serve(transfer.lobby_assets.clone());
            }
            if !self.view.owner.is_empty()
                && let Some(setup) = control.setup.as_mut()
            {
                let changed = setup.reconcile_members(&mut control.claims, &self.view);
                let profiles_changed = setup.apply_members(&self.view.states);
                if changed || profiles_changed || membership_changed {
                    setup.revision += 1;
                    setup.starting = false;
                }
                transfer.peers.retain_mut(|p| {
                    let keep = p
                        .eos_status
                        .as_ref()
                        .and_then(|s| s.lock().unwrap().member_id.clone())
                        .is_some_and(|id| !departed.contains(&id));
                    if !keep {
                        // Drop must not pump EOS while its status lock is held.
                        p.disconnect();
                    }
                    keep
                });
            }
        }
        if let Some(setup) = &self.view.setup {
            if !self.host
                && setup.starting
                && !setup
                    .drivers
                    .iter()
                    .any(|d| d.member.as_ref() == Some(&self.view.local))
            {
                let reserved_missing = setup
                    .reconnecting
                    .iter()
                    .filter(|id| !self.view.members.contains(id))
                    .count();
                ensure!(
                    self.view.members.len() + reserved_missing <= lan::MEMBER_LIMIT,
                    "Lobby places are reserved for returning drivers. Join with the same invitation after the race."
                );
            }
            if setup.revision <= self.after_generation {
                self.message = "Waiting for the host to return to the lobby…".into();
                return Ok(false);
            }
            if self.checking != setup.revision {
                eprintln!(
                    "Lobby setup revision {}: checking build and assets",
                    setup.revision
                );
                self.progress.cancel();
                self.progress = Default::default();
                self.checked = 0;
                self.checking = setup.revision;
                self.check_started = Instant::now();
                control.member = Some(Member {
                    connection: self.connection,
                    revision: setup.revision,
                    build: reverserally_core::multiplayer::build(),
                    profile: self.profile.as_ref().map(Into::into),
                    ..Default::default()
                });
                let args = self.args.clone();
                let setup = setup.clone();
                let progress = self.progress.clone();
                let client = transfer
                    .guest
                    .as_ref()
                    .map(|guest| guest.assets.client(guest.generation()));
                self.check_task = Some(Task::spawn(move || {
                    if let Some(client) = client {
                        check_and_download_assets(&args, &setup, &progress, &client)?;
                    } else {
                        check_assets(&args, &setup, &progress)?;
                    }
                    Ok(())
                })?);
                self.message = if self.host {
                    "Checking build, track and cars…"
                } else {
                    "Checking track and cars, downloading missing files from host…"
                }
                .into();
            }
            if let Some(result) = self.check_task.as_ref().and_then(Task::poll) {
                self.check_task = None;
                match result {
                    Ok(()) => {
                        self.checked = setup.revision;
                        self.message = "Setup verified. Mark ready when you want to race.".into();
                    }
                    Err(error) => {
                        if self.continuing {
                            return Err(error);
                        }
                        self.message = format!("{error:#}");
                        control.member.as_mut().unwrap().error =
                            self.message.chars().take(240).collect();
                    }
                }
            }
            if self.check_task.is_some() && self.check_started.elapsed() > Duration::from_secs(90) {
                anyhow::bail!("Checking race assets timed out");
            }
            if setup.editing {
                self.message =
                    "Host is editing the race. Everyone will need to ready again.".into();
            }
            let next_round = setup
                .series
                .as_ref()
                .zip(transfer.setup.as_ref().and_then(|s| s.series.as_ref()))
                .is_some_and(|(next, previous)| {
                    next.id == previous.id
                        && next.round == previous.round + 1
                        && next.total == previous.total
                        && next.points == previous.points
                        && next.awards == previous.awards
                        && next.starting_order == previous.starting_order
                });
            if self.continuing
                && next_round
                && self.checked == setup.revision
                && self.connected
                && !setup.editing
            {
                // This vote is only for the agreed next series round, after its
                // asset/build checks. The host still waits for every member.
                if let Some(member) = &mut control.member {
                    member.ready = true;
                }
                if self.host
                    && setup.can_start(&self.view.owner, &self.view.members, &self.view.states)
                    && control.setup.as_ref() == Some(setup)
                {
                    control.setup.as_mut().unwrap().starting = true;
                }
            }
            if setup.starting {
                if self.host && control.setup.as_ref() != Some(setup) {
                    return Ok(false);
                }
                if !(self.checked == setup.revision
                    && control
                        .member
                        .as_ref()
                        .is_some_and(|m| m.ready && m.revision == setup.revision))
                {
                    // A newly joined member can briefly see the last race's
                    // Start while EOS publishes the host's return revision.
                    self.message = if setup.reconnecting.contains(&self.view.local) {
                        "Choose Rejoin race before your two-minute reservation expires.".into()
                    } else {
                        "Race in progress. Choose Spectate race to watch until the next race."
                            .into()
                    };
                    return Ok(false);
                }
                transfer.assignments = setup
                    .drivers
                    .iter()
                    .skip(1)
                    .filter_map(|d| d.member.as_ref().map(|id| (id.clone(), d.id.clone())))
                    .collect();
                let assigned = transfer
                    .assignments
                    .keys()
                    .cloned()
                    .collect::<std::collections::BTreeSet<_>>();
                transfer.peers.retain_mut(|p| {
                    let keep = p
                        .eos_status
                        .as_ref()
                        .and_then(|s| s.lock().unwrap().member_id.clone())
                        .is_some_and(|id| self.view.members.contains(&id));
                    if !keep {
                        p.disconnect();
                    }
                    keep
                });
                if let Some(host) = &transfer.host {
                    host.seal();
                }
                // Keep the exact approved assets for the existing load-time admission check.
                transfer.assets = setup.race_assets();
                transfer.setup = Some(setup.clone());
                transfer.local_profile = self.profile.clone();
                transfer.generation = setup.revision;
                transfer.returned = false;
                for peer in &transfer.peers {
                    let id = peer
                        .eos_status
                        .as_ref()
                        .and_then(|s| s.lock().unwrap().member_id.clone())
                        .context("Missing lobby identity")?;
                    // Unassigned members keep their lobby connection and can
                    // explicitly start spectating after the race starts.
                    if !assigned.contains(&id) {
                        continue;
                    }
                    let member = self.view.states.get(&id).context("Missing ready vote")?;
                    peer.begin_race(eos::reconnect::generation(
                        setup.revision,
                        member.connection,
                    )?)?;
                }
                if let Some(guest) = &transfer.guest {
                    guest
                        .begin_race(eos::reconnect::generation(setup.revision, self.connection)?)?;
                }
                return Ok(true);
            }
        }
        Ok(false)
    }
}
pub fn tick(
    mut menu: ResMut<Menu>,
    mouse: Res<ButtonInput<MouseButton>>,
    keys: Res<ButtonInput<KeyCode>>,
) {
    let Some(mut screen) = menu.lobby.take() else {
        return;
    };
    if !mouse.pressed(MouseButton::Left)
        && !keys.pressed(KeyCode::Enter)
        && !keys.pressed(KeyCode::NumpadEnter)
    {
        screen.ready_latched = false;
    }
    let before = (
        screen.view.clone(),
        screen.message.clone(),
        screen.invitation.clone(),
        screen.connected,
        screen.checked,
        screen.ping_label.clone(),
    );
    let result = screen.update();
    if menu.modals.car_dropdown
        && !screen.editing
        && screen
            .view
            .setup
            .as_ref()
            .is_none_or(|s| s.revision != screen.car_picker_revision || s.starting || s.editing)
    {
        menu.modals.car_dropdown = false;
    }
    match result {
        Ok(true) => {
            let args = screen.launch_args(menu.preferences.as_ref());
            menu.pending_season = screen.season(&args);
            menu.pending = Some(args);
            screen.racing = true;
            menu.lobby = Some(screen);
        }
        Ok(false) => {
            menu.dirty |= before
                != (
                    screen.view.clone(),
                    screen.message.clone(),
                    screen.invitation.clone(),
                    screen.connected,
                    screen.checked,
                    screen.ping_label.clone(),
                );
            menu.lobby = Some(screen);
        }
        Err(error) => {
            menu.report_error(format!("Race lobby closed: {error:#}"));
        }
    }
    if menu.lobby.is_none() {
        menu.modals.car_dropdown = false;
        menu.dirty = true;
    }
}

/// Prepare the next round while the loading overlay owns the window. The lobby
/// screen remains parked; no menu or additional Ready/Start action is exposed.
pub fn continue_series(menu: &mut Menu) -> Result<()> {
    returned(menu);
    let screen = menu.lobby.as_mut().context("Series lobby closed")?;
    let mut series = screen
        .transfer
        .lock()
        .unwrap()
        .setup
        .as_ref()
        .and_then(|s| s.series.clone())
        .context("Missing multiplayer series")?;
    ensure!(
        series.round < series.total,
        "Multiplayer series is complete"
    );
    series.round += 1;
    screen.continuing = true;
    if screen.host {
        screen.args.track = Some(
            screen
                .rounds
                .pop_front()
                .context("Missing next series track")?,
        );
        screen.setup_task = Some(setup_task(
            &screen.args,
            screen.after_generation + 1,
            Some(series),
            Vec::new(),
        )?);
    }
    Ok(())
}

pub fn poll_series(menu: &mut Menu) -> Result<Option<(Args, Option<Season>)>> {
    let screen = menu.lobby.as_mut().context("Series lobby closed")?;
    if !screen.update()? {
        return Ok(None);
    }
    let args = screen.launch_args(menu.preferences.as_ref());
    let season = screen.season(&args);
    screen.continuing = false;
    screen.racing = true;
    Ok(Some((args, season)))
}
/// The race has either handed connections back or explicitly left. Keep the
/// original screen/host selections only for an acknowledged return.
pub fn returned(menu: &mut Menu) {
    let Some(mut screen) = menu.lobby.take() else {
        return;
    };
    if !screen.racing {
        menu.lobby = Some(screen);
        return;
    }
    let mut transfer = screen.transfer.lock().unwrap();
    if !transfer.returned {
        return;
    }
    screen.after_generation = transfer.generation;
    // The local driver may have rebound controls in the previous race.
    screen.profile.clone_from(&menu.multiplayer_profile);
    let cancelled = transfer.cancelled.take();
    drop(transfer);
    screen.racing = false;
    screen.checked = 0;
    screen.checking = 0;
    screen.check_task = None;
    screen.ready_latched = true;
    screen.connected = false;
    screen.progress.cancel();
    screen.progress = Default::default();
    screen.message = "Returning to race lobby…".into();
    menu.lobby = Some(screen);
    if let Some(reason) = cancelled {
        let mut reason = reason.chars();
        let reason: String = reason
            .next()
            .map(|first| first.to_uppercase().chain(reason).collect())
            .unwrap_or_default();
        menu.notify(
            "Race start cancelled",
            format!("{reason} before the countdown. Everyone needs to ready again."),
        );
    }
}
pub fn action(menu: &mut Menu, action: Action) -> Result<()> {
    if matches!(action, Action::LobbyLeave) {
        menu.lobby = None;
        menu.dirty = true;
        return Ok(());
    }
    if matches!(action, Action::LobbyApply) {
        ensure!(
            menu.lobby.as_ref().is_some_and(|s| s.host),
            "Only the host can edit setup"
        );
        let args = host_args(menu)?;
        let screen = menu.lobby.as_mut().context("Lobby closed")?;
        ensure!(screen.host, "Only the host can edit setup");
        let revision = screen
            .status
            .lock()
            .unwrap()
            .lobby_control
            .setup
            .as_ref()
            .map_or(1, |s| s.revision + 1);
        let rounds = selected_rounds(menu);
        let series = new_series(menu, &args);
        let screen = menu.lobby.as_mut().context("Lobby closed")?;
        screen.setup_task = Some(setup_task(
            &args,
            revision,
            series,
            rounds.iter().cloned().collect(),
        )?);
        screen.rounds = rounds;
        screen.args = args;
        screen.editing = false;
        menu.dirty = true;
        return Ok(());
    }
    let screen = menu.lobby.as_mut().context("Lobby closed")?;
    let mut status = screen.status.lock().unwrap();
    let control = &mut status.lobby_control;
    match action {
        Action::LobbyVisibility if screen.host => {
            ensure!(
                screen.view.setup.as_ref().is_some_and(|s| !s.starting),
                "Wait for lobby setup"
            );
            screen.args.eos_public = !screen.args.eos_public;
            control.public_lobby = Some(screen.args.eos_public);
        }
        Action::LobbyReady if screen.ready() && !screen.ready_latched => {
            let state = control
                .member
                .as_mut()
                .context("Setup is still being checked")?;
            state.ready = !state.ready;
            screen.ready_latched = true;
            eprintln!(
                "Lobby ready: revision={} ready={}",
                state.revision, state.ready
            );
        }
        Action::LobbyStart if screen.can_start() => {
            ensure!(
                control.setup == screen.view.setup,
                "Wait for the setup to finish updating"
            );
            control.setup.as_mut().unwrap().starting = true;
        }
        Action::LobbyCopy => {
            reverserally_core::clipboard::set_text(
                screen
                    .invitation
                    .as_ref()
                    .context("Invitation is not ready yet")?,
            )?;
            screen.message = "Invitation copied. Send it privately to your guests.".into();
        }
        Action::LobbyEdit if screen.host => {
            let setup = control.setup.as_mut().context("Wait for setup to finish")?;
            ensure!(!setup.starting, "The race is already starting");
            // Start editing from the current member choices, including choices
            // made after the host first opened this lobby.
            for (&profile, driver) in menu.roster.iter().zip(&setup.drivers) {
                menu.drivers[profile].car_index = driver.car_index;
            }
            setup.editing = true;
            setup.revision += 1;
            screen.editing = true;
            menu.screen = setup::Screen::Race;
        }
        _ => {}
    }
    menu.dirty = true;
    Ok(())
}

/// Rosters up to this size get a row each with a car preview.
pub const FULL_ROWS: usize = 4;
/// Larger rosters list their drivers in two columns of this many rows.
const COMPACT_ROWS: usize = 12;
/// A compact row's name column, and the characters it holds at 16px: Fira
/// Mono advances 0.6 em.
const COMPACT_NAME_WIDTH: f32 = 205.;
const COMPACT_NAME_CHARS: usize = (COMPACT_NAME_WIDTH / (16. * 0.6)) as usize;

/// `text` cut to `chars` characters, ending in an ellipsis when cut.
fn shortened(text: &str, chars: usize) -> String {
    if text.chars().count() <= chars {
        return text.into();
    }
    let mut kept: String = text.chars().take(chars.saturating_sub(1)).collect();
    kept.truncate(kept.trim_end().len());
    kept.push('…');
    kept
}

fn clipped_text(
    commands: &mut Commands,
    root: Entity,
    text: impl Into<String>,
    [x, y, width, height]: [f32; 4],
    size: f32,
    color: Color,
) {
    commands.spawn((
        Text::new(text),
        TextFont {
            font_size: FontSize::Px(size),
            ..default()
        },
        TextColor(color),
        Node {
            position_type: PositionType::Absolute,
            left: px(x),
            top: px(y),
            width: px(width),
            height: px(height),
            overflow: Overflow::clip(),
            ..default()
        },
        ChildOf(root),
    ));
}

pub fn draw(commands: &mut Commands, root: Entity, menu: &Menu) {
    let screen = menu.lobby.as_ref().unwrap();
    label(
        commands,
        root,
        if screen.view.public_lobby {
            "Public race lobby"
        } else {
            "Private race lobby"
        },
        35.,
        20.,
        28.,
        RED,
    );
    label(commands, root, &screen.ping_label, 750., 65., 18., BLUE);
    if screen.host {
        button(
            commands,
            root,
            if screen.args.eos_public {
                "Visibility: Public"
            } else {
                "Visibility: Private"
            },
            [700., 20., 295., 40.],
            screen
                .view
                .setup
                .as_ref()
                .is_some_and(|s| !s.starting)
                .then_some(Action::LobbyVisibility),
            false,
            true,
        );
    }
    label(
        commands,
        root,
        if screen.host {
            "You are hosting"
        } else {
            "You are a guest"
        },
        35.,
        65.,
        18.,
        BLUE,
    );
    if let Some(setup) = &screen.view.setup {
        label(
            commands,
            root,
            format!(
                "{}{}",
                setup.series.as_ref().map_or_else(
                    || "Track: ".into(),
                    |s| format!("Race {} / {}: ", s.round, s.total)
                ),
                setup.track.chars().take(70).collect::<String>()
            ),
            35.,
            112.,
            24.,
            INK,
        );
        label(commands, root, &setup.rules, 35., 153., 18., INK);
        line(commands, root, 20., 205., 1000.);
        let compact = setup.drivers.len() > FULL_ROWS;
        for (i, driver) in setup.drivers.iter().enumerate() {
            // Guests take the first free places; host AI keeps the rest.
            let ai = if i >= lan::MEMBER_LIMIT {
                "Host AI"
            } else if compact {
                "AI · Open"
            } else {
                "AI · Open slot"
            };
            let state_text = screen.member_state(setup, driver).unwrap_or(ai);
            let who = if driver.member.as_ref() == Some(&screen.view.local) {
                " (you)"
            } else if driver.member.as_ref() == Some(&screen.view.owner) {
                " (host)"
            } else {
                ""
            };
            let place = format!("{}. ", i + 1);
            let player = driver
                .profile
                .as_ref()
                .map_or(driver.name.as_str(), |p| p.name.as_str());
            // A compact row shortens the name so its marker stays in view.
            let player = if compact {
                shortened(
                    player,
                    COMPACT_NAME_CHARS.saturating_sub(place.len() + who.len()),
                )
            } else {
                player.into()
            };
            let name = format!("{place}{player}{who}");
            let own_car = driver.member.as_ref() == Some(&screen.view.local);
            let car_action = (own_car && screen.can_choose_car()).then_some(Action::LobbyCars);
            let state_color = if state_text == "Ready" { BLUE } else { MUTED };
            if compact {
                // Two columns of twelve fit a full grid above the message rows.
                let x = 35. + (i / COMPACT_ROWS) as f32 * 490.;
                let y = 220. + (i % COMPACT_ROWS) as f32 * 30.;
                clipped_text(
                    commands,
                    root,
                    name,
                    [x, y + 5., COMPACT_NAME_WIDTH, 22.],
                    16.,
                    INK,
                );
                if own_car {
                    layout::button_sized(
                        commands,
                        root,
                        &driver.car,
                        [x + 212., y + 1., 160., 26.],
                        car_action,
                        ButtonStyle {
                            selected: false,
                            outlined: true,
                            color: if car_action.is_some() { BLUE } else { MUTED },
                        },
                        Some(14.),
                    );
                } else {
                    clipped_text(
                        commands,
                        root,
                        &driver.car,
                        [x + 216., y + 6., 152., 20.],
                        14.,
                        MUTED,
                    );
                }
                label(
                    commands,
                    root,
                    state_text,
                    x + 382.,
                    y + 6.,
                    14.,
                    state_color,
                );
                continue;
            }
            let y = 232. + i as f32 * 88.;
            clipped_text(commands, root, name, [35., y + 12., 370., 54.], 20., INK);
            if let Some(image) = screen.car_previews.get(i).and_then(Option::as_ref) {
                car_picker::thumbnail(commands, root, image, [425., y - 8., 80., 80.]);
            } else {
                label(
                    commands,
                    root,
                    if screen.car_error.is_some() {
                        "No preview"
                    } else if screen.car_catalog.is_empty() {
                        "Loading…"
                    } else {
                        "No preview"
                    },
                    420.,
                    y + 26.,
                    12.,
                    MUTED,
                );
            }
            button(
                commands,
                root,
                &driver.car,
                [530., y + 12., 235., 40.],
                car_action,
                false,
                own_car,
            );
            label(commands, root, state_text, 790., y + 22., 18., state_color);
        }
    } else {
        label(
            commands,
            root,
            "Waiting for the host's setup…",
            35.,
            140.,
            22.,
            INK,
        );
    }
    let message = screen.shown_message().chars().take(180).collect::<String>();
    for (i, chunk) in message.chars().collect::<Vec<_>>().chunks(90).enumerate() {
        label(
            commands,
            root,
            chunk.iter().collect::<String>(),
            35.,
            600. + i as f32 * 23.,
            18.,
            INK,
        );
    }
    button(
        commands,
        root,
        "Leave",
        [35., 715., 120., 40.],
        Some(Action::LobbyLeave),
        false,
        false,
    );
    if screen.host {
        button(
            commands,
            root,
            "Copy invite",
            [185., 715., 165., 40.],
            screen.invitation.is_some().then_some(Action::LobbyCopy),
            false,
            false,
        );
        button(
            commands,
            root,
            "Edit setup",
            [380., 715., 165., 40.],
            screen.can_edit().then_some(Action::LobbyEdit),
            false,
            false,
        );
        button(
            commands,
            root,
            if screen
                .view
                .setup
                .as_ref()
                .is_some_and(|s| s.series.is_some())
            {
                "Start series"
            } else {
                "Start race"
            },
            [820., 715., 175., 40.],
            screen.can_start().then_some(Action::LobbyStart),
            false,
            false,
        );
    }
    let ready = screen
        .status
        .lock()
        .unwrap()
        .lobby_control
        .member
        .as_ref()
        .is_some_and(|m| m.ready);
    button(
        commands,
        root,
        if screen
            .view
            .setup
            .as_ref()
            .is_some_and(|s| s.starting && s.reconnecting.contains(&screen.view.local))
        {
            "Rejoin race"
        } else if screen.view.setup.as_ref().is_some_and(|s| s.starting) {
            "Spectate race"
        } else if ready {
            "Not ready"
        } else {
            "Ready"
        },
        [605., 715., 165., 40.],
        screen.ready().then_some(Action::LobbyReady),
        ready,
        false,
    );
}

pub fn check_assets(args: &Args, setup: &Setup, progress: &lan::private::Progress) -> Result<()> {
    ensure!(
        setup.build == reverserally_core::multiplayer::build(),
        "Build mismatch. All players must rebuild the same commit."
    );
    let roots = reverserally_core::multiplayer::asset_roots(args)?;
    for asset in &setup.assets {
        let path = reverserally_core::multiplayer::find_asset(&roots, asset, progress)?;
        if asset.kind == "car-packs" {
            ensure!(
                pack_cars(&assets::records::read_bounded(
                    &path,
                    assets::car::MAX_PACK_BYTES
                )?)? == setup.cars,
                "Car choices differ from the host pack"
            );
        }
    }
    Ok(())
}

fn check_and_download_assets(
    args: &Args,
    setup: &Setup,
    progress: &lan::private::Progress,
    client: &lan::sharing::Client,
) -> Result<()> {
    setup.validate()?;
    ensure!(
        setup.build == reverserally_core::multiplayer::build(),
        "Build mismatch. All players must rebuild the same commit."
    );
    let roots = reverserally_core::multiplayer::asset_roots(args)?;
    let directory = reverserally_engine::paths::data_directory(args.data_dir.as_deref())?;
    for asset in &setup.assets {
        let path = reverserally_core::multiplayer::acquire_asset(
            &roots, asset, client, &directory, progress,
        )?;
        if asset.kind == "car-packs" {
            ensure!(
                pack_cars(&assets::records::read_bounded(
                    &path,
                    assets::car::MAX_PACK_BYTES
                )?)? == setup.cars,
                "Car choices differ from the host pack"
            );
        }
    }
    Ok(())
}

#[cfg(test)]
pub fn fixture() -> (Args, Setup) {
    fixture_with(2)
}

/// A host and `cars - 1` other slots, all from the bundled Cars.car pack.
#[cfg(test)]
pub fn fixture_with(cars: usize) -> (Args, Setup) {
    use clap::Parser;
    let temp = std::env::temp_dir().join(format!("rr-lobby-manifest-{}", stamp()));
    fs::create_dir(&temp).unwrap();
    let root = std::path::PathBuf::from(env!("GAME_ROOT"));
    let roster = temp.join("roster.json");
    let rows: Vec<_> = (0..cars)
        .map(|i| {
            let car = root.join("assets/cars/RR/ReverseRally.car");
            match i {
                0 => serde_json::json!({"car":car,"car_index":0,"controller":"human","name":"Host"}),
                1 => serde_json::json!({"car":car,"car_index":0,"controller":"human","name":"Guest"}),
                // Hosts add AI profiles for the other places.
                _ => serde_json::json!({"car":car,"car_index":0,"controller":"ai","skill":80,"name":format!("Driver {i}")}),
            }
        })
        .collect();
    fs::write(&roster, serde_json::to_vec(&rows).unwrap()).unwrap();
    let mut args = Args::parse_from(["game"]);
    args.roster = Some(roster);
    // The manifest uses bundled cars, so admission must search that same
    // fixture regardless of the developer's configured external asset root.
    args.cars_dir = root.join("assets/cars");
    args.track = Some(root.join("assets/tracks/RR/kaward.trk"));
    args.laps = Some(6);
    let setup = manifest(&args, 1).unwrap();
    fs::remove_file(args.roster.as_ref().unwrap()).unwrap();
    fs::remove_dir(temp).unwrap();
    (args, setup)
}

#[cfg(test)]
pub fn fixture_menu(host: bool, ready: bool) -> Menu {
    let (args, mut setup) = fixture();
    let owner = "1".repeat(32);
    let local = if host { owner.clone() } else { "2".repeat(32) };
    let members = if host {
        vec![owner.clone()]
    } else {
        vec![owner.clone(), local.clone()]
    };
    setup.assign_members(&owner, &members);
    let mut screen = Screen::new(args, host, Default::default(), Default::default(), None).unwrap();
    screen.connected = true;
    screen.checked = setup.revision;
    screen.invitation = Some("rreos2://example".into());
    let member = Member {
        connection: screen.connection,
        revision: setup.revision,
        build: setup.build.clone(),
        ready,
        error: String::new(),
        ..Default::default()
    };
    screen.view = View {
        local: local.clone(),
        owner,
        members,
        setup: Some(setup),
        states: [(local, member.clone())].into(),
        ..Default::default()
    };
    screen.status.lock().unwrap().lobby_control.member = Some(member);
    screen.message = "Setup verified. Mark ready when you want to race.".into();
    Menu {
        lobby: Some(screen),
        dirty: true,
        ..Default::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::Parser;

    #[test]
    fn multiplayer_series_validates_later_race_checkpoints_before_admission() {
        let f = test_fixture::Fixture::new();
        let mut args = Args::parse_from(["game", "--no-scenery"]);
        args.data_dir = Some(f.0.clone());
        args.track = Some(f.0.join("test.trk"));
        args.roster = Some(f.0.join("roster.json"));
        args.palette = Some(f.0.join("test.pal"));
        args.laps = Some(1);
        let later = f.0.join("later.trk");
        let mut bytes = fs::read(args.track.as_ref().unwrap()).unwrap();
        let finish: Vec<_> = [650u16, 450, 400, 450]
            .into_iter()
            .flat_map(u16::to_le_bytes)
            .collect();
        let offset = bytes
            .windows(finish.len())
            .position(|b| b == finish)
            .unwrap();
        bytes[offset + 4..offset + 6].copy_from_slice(&650u16.to_le_bytes());
        fs::write(&later, &bytes).unwrap();
        assets::track::Track::decode(&bytes)
            .unwrap()
            .validate_handling()
            .unwrap();
        let task = setup_task(&args, 1, None, vec![later.clone()]).unwrap();
        let deadline = Instant::now() + Duration::from_secs(20);
        let error = loop {
            if let Some(result) = task.poll() {
                break result
                    .err()
                    .expect("Broken later race must prevent admission");
            }
            assert!(Instant::now() < deadline);
            std::thread::yield_now();
        };
        let message = format!("{error:#}");
        assert!(message.contains("Round 2 of 2"), "{message}");
        assert!(message.contains(later.to_str().unwrap()), "{message}");
        assert!(message.contains("zero-length race checkpoint"), "{message}");
        assert!(!f.0.join("seasons").exists());
        assert!(!f.0.join("replays").exists());
    }

    #[test]
    fn multiplayer_series_launch_never_writes_an_offline_season() {
        let f = test_fixture::Fixture::new();
        let mut args = Args::parse_from(["game"]);
        args.data_dir = Some(f.0.clone());
        let car = f.0.join("test.car");
        let track = f.0.join("test.trk");
        let mut menu = Menu {
            preferences: Some(args),
            log: f.0.join("menu.log"),
            driver_settings: f.0.join("settings/profiles"),
            multiplayer_profile: Some(profiles::multiplayer::draft()),
            launch_args: vec!["--data-dir".into(), f.0.clone().into_os_string()],
            laps: 3,
            catalog: Catalog {
                cars: serde_json::from_value(
                    serde_json::json!([{"path":car,"name":"Car","group":"Cars"}]),
                )
                .unwrap(),
                tracks: serde_json::from_value(serde_json::json!([
                    {"path":track,"name":"One","group":"Tracks"},
                    {"path":track,"name":"Two","group":"Tracks"}
                ]))
                .unwrap(),
                ..Default::default()
            },
            ..Default::default()
        };
        setup::switch_mode(&mut menu, setup::Mode::Multiplayer);
        menu.selected_tracks = vec![1, 0];
        let args = host_args(&mut menu).unwrap();
        assert!(args.eos_host && args.eos_lobby);
        assert!(args.preferences.game.extended_starting_grid);
        assert_eq!(args.laps, Some(3));
        assert!(menu.pending_season.is_none());
        assert!(!f.0.join("seasons").exists());
        assert_eq!(
            selected_rounds(&menu),
            std::collections::VecDeque::from([track])
        );
        assert_eq!(new_series(&menu, &args).unwrap().total, 2);
    }

    #[test]
    fn series_guest_advances_without_lobby_actions_only_after_next_round_checks() {
        let (args, mut setup) = fixture();
        let owner = "1".repeat(32);
        let guest = "2".repeat(32);
        setup.assign_members(&owner, &[owner.clone(), guest.clone()]);
        setup.starting = true;
        setup.series = Some(eos::roster::Series {
            id: "series-test".into(),
            round: 1,
            total: 3,
            points: vec![0, 0],
            awards: Default::default(),
            starting_order: Default::default(),
        });
        let status = Arc::new(Mutex::new(eos::Status::default()));
        status.lock().unwrap().lobby_control.view = View {
            owner: owner.clone(),
            local: guest.clone(),
            members: vec![owner, guest],
            setup: Some(setup.clone()),
            ..Default::default()
        };
        let transfer = Arc::new(Mutex::new(LobbyTransfer {
            generation: setup.revision,
            setup: Some(setup.clone()),
            returned: true,
            ..Default::default()
        }));
        let mut screen = Screen::new(args, false, transfer.clone(), status.clone(), None).unwrap();
        screen.racing = true;
        let mut menu = Menu {
            lobby: Some(screen),
            ..Default::default()
        };
        for round in 2..=3 {
            let points = vec![(round as u32 - 1) * 10, (round as u32 - 1) * 6];
            transfer
                .lock()
                .unwrap()
                .setup
                .as_mut()
                .unwrap()
                .series
                .as_mut()
                .unwrap()
                .points = points.clone();
            continue_series(&mut menu).unwrap();
            let screen = menu.lobby.as_mut().unwrap();
            assert!(
                !screen.update().unwrap(),
                "The previous round's Start is stale"
            );

            let mut interim = setup.clone();
            interim.finish_race(setup.revision).unwrap();
            status.lock().unwrap().lobby_control.view.setup = Some(interim.clone());
            screen.checked = interim.revision;
            screen.checking = interim.revision;
            status.lock().unwrap().lobby_control.member = Some(Member {
                connection: screen.connection,
                revision: interim.revision,
                build: interim.build.clone(),
                ..Default::default()
            });
            status.lock().unwrap().diagnostics.network = Some("test");
            assert!(!screen.update().unwrap());
            assert!(
                !status
                    .lock()
                    .unwrap()
                    .lobby_control
                    .member
                    .as_ref()
                    .unwrap()
                    .ready,
                "The temporary lobby revision cannot start the previous track"
            );

            let mut next = setup.clone();
            next.revision = interim.revision + 1;
            next.starting = false;
            let series = next.series.as_mut().unwrap();
            series.round = round;
            series.points = points.clone();
            status.lock().unwrap().lobby_control.view.setup = Some(next.clone());
            status.lock().unwrap().diagnostics.network = None;
            let deadline = Instant::now() + Duration::from_secs(10);
            while screen.checked != next.revision {
                assert!(!screen.update().unwrap());
                assert!(
                    Instant::now() < deadline,
                    "Asset verification did not complete"
                );
                std::thread::sleep(Duration::from_millis(2));
            }
            assert!(
                !status
                    .lock()
                    .unwrap()
                    .lobby_control
                    .member
                    .as_ref()
                    .unwrap()
                    .ready,
                "Verified content alone cannot bypass connection readiness"
            );
            status.lock().unwrap().diagnostics.network = Some("test");
            assert!(!screen.update().unwrap());
            assert!(
                status
                    .lock()
                    .unwrap()
                    .lobby_control
                    .member
                    .as_ref()
                    .unwrap()
                    .ready
            );
            next.starting = true;
            status.lock().unwrap().lobby_control.view.setup = Some(next.clone());
            let (args, season) = poll_series(&mut menu).unwrap().unwrap();
            let season = season.unwrap();
            assert_eq!(season.race_number(), round);
            assert_eq!(season.total_races(), 3);
            assert_eq!(season.points, points);
            assert!(season.saved.is_none());
            assert!(Arc::ptr_eq(
                args.lobby_transfer.as_ref().unwrap(),
                &transfer
            ));
            assert_eq!(
                transfer.lock().unwrap().setup.as_ref().unwrap().drivers,
                setup.drivers
            );
            transfer.lock().unwrap().returned = true;
            setup = next;
        }
        assert!(continue_series(&mut menu).is_err());
    }
    #[test]
    fn invitation_launch_without_a_saved_profile_waits_for_editor_and_cancel() {
        let temp = test_fixture::Fixture::new();
        let mut menu = Menu {
            driver_settings: temp.0.join("settings/profiles"),
            ..Default::default()
        };
        join(&mut menu, Args::parse_from(["game"])).unwrap();
        assert!(menu.lobby.is_none());
        assert!(menu.multiplayer_join.is_some());
        assert!(menu.modals.profile_editor.is_some());
        profile_editor::act(&mut menu, EditAction::Cancel);
        assert!(menu.multiplayer_join.is_none());
        assert!(menu.multiplayer_profile.is_none());
    }

    #[test]
    fn approved_profiles_and_cars_reach_native_roster_without_offline_identity() {
        let temp = test_fixture::Fixture::new();
        let (mut args, mut setup) = fixture();
        let root = std::path::PathBuf::from(env!("GAME_ROOT"));
        let roster = temp.0.join("draft.json");
        fs::write(
            &roster,
            serde_json::to_vec(&serde_json::json!([
                {"car":root.join("assets/cars/RR/ReverseRally.car"),"car_index":0,"name":"Old host"},
                {"car":root.join("assets/cars/RR/ReverseRally.car"),"car_index":0,"name":"Old guest"}
            ]))
            .unwrap(),
        )
        .unwrap();
        args.roster = Some(roster);
        let mut profile = profiles::multiplayer::draft();
        profile.name = "Guest paints".into();
        profile.short_name = "NET".into();
        profile.primary_color = [12, 34, 56];
        profile.secondary_color = [78, 90, 123];
        setup.assign_members(&"1".repeat(32), &["1".repeat(32), "2".repeat(32)]);
        for driver in &mut setup.drivers {
            driver.profile = Some((&profile).into());
        }
        let car = setup.cars.last().unwrap();
        setup.drivers[1].car_index = car.index;
        setup.drivers[1].car = car.name.clone();
        setup.starting = true;
        setup.series = Some(eos::roster::Series {
            id: "grid-test".into(),
            round: 2,
            total: 3,
            points: vec![6, 10],
            awards: Default::default(),
            starting_order: Default::default(),
        });
        args.lobby_transfer = Some(Arc::new(Mutex::new(LobbyTransfer {
            generation: setup.revision,
            assets: setup.race_assets(),
            setup: Some(setup.clone()),
            ..Default::default()
        })));
        let mut options = serde_json::json!({});
        reverserally_core::multiplayer::host_options(&args, &mut options, &temp.0).unwrap();
        let (_, rows) = assets::launch::roster_file(
            std::path::Path::new(options["roster"].as_str().unwrap()),
            None,
            0,
        )
        .unwrap();
        assert_eq!(rows[1].label, profile.name);
        assert_eq!(rows[1].short_name, "NET");
        assert_eq!(rows[1].primary_color, Some(profile.primary_color));
        assert_eq!(rows[1].secondary_color, Some(profile.secondary_color));
        assert_eq!(rows[1].car_index, setup.drivers[1].car_index as usize);
        assert_eq!(rows[0].grid_slot, Some(1));
        assert_eq!(rows[1].grid_slot, Some(0));
        assert!(rows[1].profile_id.is_none());
        assert!(!rows[1].is_ai());
    }
    #[test]
    fn rejoin_and_spectate_both_require_verified_content_and_an_explicit_ready_vote() {
        let (args, mut setup) = fixture();
        let owner = "1".repeat(32);
        let guest = "2".repeat(32);
        setup.assign_members(&owner, &[owner.clone(), guest.clone()]);
        setup.starting = true;
        setup.reconnecting = vec![guest.clone()];
        let status = Arc::new(Mutex::new(eos::Status::default()));
        let mut screen =
            Screen::new(args, false, Default::default(), status.clone(), None).unwrap();
        screen.connected = true;
        screen.checked = 1;
        screen.checking = 1;
        screen.view = View {
            public_lobby: false,
            owner,
            local: guest.clone(),
            members: vec![guest],
            setup: Some(setup.clone()),
            ..Default::default()
        };
        assert!(screen.ready());
        screen.connected = false;
        assert!(!screen.ready());
        assert!(
            screen
                .connection_message()
                .unwrap()
                .contains("race connection")
        );
        screen.host = true;
        assert!(screen.connection_message().unwrap().contains("every guest"));
        screen.host = false;
        screen.connected = true;
        assert!(screen.connection_message().is_none());
        setup.reconnecting.clear();
        screen.view.setup = Some(setup.clone());
        assert!(screen.ready());
        {
            let mut status = status.lock().unwrap();
            status.lobby_control.view = screen.view.clone();
            status.lobby_control.member = Some(Member {
                connection: screen.connection,
                revision: 1,
                ready: false,
                build: setup.build.clone(),
                error: String::new(),
                ..Default::default()
            });
        }
        // Expiry permits spectating, but never launches without a ready vote.
        assert!(!screen.update().unwrap());
        assert!(screen.message.contains("Spectate race"));
        status
            .lock()
            .unwrap()
            .lobby_control
            .member
            .as_mut()
            .unwrap()
            .ready = true;
        assert!(screen.update().unwrap());
    }
    pub use super::fixture;
    #[test]
    fn returned_guest_waits_for_new_setup_and_explicit_leave_discards_parked_screen() {
        let (args, mut setup) = fixture();
        setup.revision = 7;
        setup.starting = true;
        let status = Arc::new(Mutex::new(eos::Status::default()));
        status.lock().unwrap().lobby_control.view.setup = Some(setup);
        let transfer = Arc::new(Mutex::new(LobbyTransfer {
            generation: 7,
            returned: true,
            cancelled: Some("a driver left the lobby".into()),
            ..Default::default()
        }));
        let mut screen = Screen::new(args, false, transfer.clone(), status, None).unwrap();
        screen.racing = true;
        screen.checked = 7;
        screen.checking = 7;
        screen.connected = true;
        let mut menu = Menu {
            lobby: Some(screen),
            ..Default::default()
        };
        returned(&mut menu);
        // A start the host cancelled says why everyone is back.
        let notice = menu.modals.notices.front().unwrap();
        assert_eq!(notice.title, "Race start cancelled");
        assert_eq!(
            notice.message,
            "A driver left the lobby before the countdown. Everyone needs to ready again."
        );
        assert!(transfer.lock().unwrap().cancelled.is_none());
        let screen = menu.lobby.as_mut().unwrap();
        assert!(!screen.racing);
        assert_eq!(screen.checked, 0);
        assert!(!screen.ready());
        // EOS metadata can still advertise the preceding race's Start.
        for _ in 0..3 {
            assert!(!screen.update().unwrap());
        }
        assert!(screen.message.contains("Waiting for the host"));
        assert!(screen.check_task.is_none());
        screen.racing = true;
        transfer.lock().unwrap().returned = false;
        returned(&mut menu);
        assert!(menu.lobby.is_none());
    }
    #[test]
    fn lobby_shares_gr2_tracks_that_guests_admit() {
        let temp = std::env::temp_dir().join(format!("rr-lobby-gr2-{}", stamp()));
        fs::create_dir(&temp).unwrap();
        let root = std::path::PathBuf::from(env!("GAME_ROOT"));
        let car = root.join("assets/cars/RR/ReverseRally.car");
        let roster = temp.join("roster.json");
        fs::write(
            &roster,
            serde_json::to_vec(&serde_json::json!([
                {"car":car,"car_index":0,"controller":"human","name":"Host"},
                {"car":car,"car_index":0,"controller":"human","name":"Guest"}
            ]))
            .unwrap(),
        )
        .unwrap();
        let mut args = Args::parse_from(["game"]);
        args.roster = Some(roster);
        args.cars_dir = root.join("assets/cars");
        args.laps = Some(6);
        let path = root.join("assets/tracks/RR/Aragon.track");
        args.track = Some(path.clone());
        let setup = manifest(&args, 1).unwrap();
        assert!(lan::matches_asset(&fs::read(&path).unwrap(), &setup.assets[0]).unwrap());
        args.reverse_track = true;
        let reversed = manifest(&args, 1).unwrap();
        assert!(reversed.assets[0].reversed);
        assert!(lan::matches_asset(&fs::read(&path).unwrap(), &reversed.assets[0]).unwrap());
        fs::remove_dir_all(temp).unwrap();
    }
    #[test]
    fn lobby_manifest_uses_native_driver_ids_and_asset_admission_hashes() {
        let (args, s) = fixture();
        assert_eq!(s.drivers[0].id, reverserally_engine::physics::world::IDS[0]);
        assert_eq!(s.drivers[1].id, reverserally_engine::physics::world::IDS[1]);
        assert!(lan::matches_asset(&fs::read(args.track.unwrap()).unwrap(), &s.assets[0]).unwrap());
        assert!(
            lan::matches_asset(
                &fs::read(
                    std::path::PathBuf::from(env!("GAME_ROOT"))
                        .join("assets/cars/RR/ReverseRally.car")
                )
                .unwrap(),
                &s.assets[1]
            )
            .unwrap()
        );
    }
    #[test]
    fn a_full_grid_lobby_fits_its_metadata_and_seats_only_the_member_limit() {
        let (_, mut setup) = fixture_with(lan::CAR_LIMIT);
        assert_eq!(setup.drivers.len(), lan::CAR_LIMIT);
        let members: Vec<_> = (1..=lan::MEMBER_LIMIT)
            .map(|n| n.to_string().repeat(32))
            .collect();
        setup.assign_members(&members[0], &members);
        let mut profile = eos::roster::Profile::from(&profiles::multiplayer::draft());
        profile.name = "N".repeat(40);
        for driver in setup.drivers.iter_mut().filter(|d| d.member.is_some()) {
            driver.profile = Some(profile.clone());
        }
        // Validation includes the lobby metadata byte limit.
        setup.validate().unwrap();
        let seated: Vec<_> = setup.drivers.iter().map(|d| d.member.is_some()).collect();
        assert_eq!(seated.iter().filter(|&&s| s).count(), lan::MEMBER_LIMIT);
        assert!(seated[..lan::MEMBER_LIMIT].iter().all(|&s| s));
    }
    #[test]
    fn lobby_content_checks_use_admission_hashes_and_reject_wrong_build() {
        let (mut args, mut setup) = fixture();
        // Search only the fixture's own files. An unknown hash decodes every
        // candidate the roots reach: all bundled tracks and car packs, and
        // whatever the developer's data folder holds.
        let folder = std::env::temp_dir().join(reverserally_engine::profiles::new_id());
        fs::create_dir_all(folder.join("cars")).unwrap();
        fs::copy(
            args.cars_dir.join("RR/ReverseRally.car"),
            folder.join("cars/ReverseRally.car"),
        )
        .unwrap();
        args.data_dir = Some(folder.clone());
        args.cars_dir = folder.join("cars");
        args.tracks_dir = folder.join("tracks");
        let progress = lan::private::Progress::default();
        check_assets(&args, &setup, &progress).unwrap();
        setup.assets[0].name = "A different filename".into();
        check_assets(&args, &setup, &progress).unwrap();
        setup.build = "incompatible".into();
        assert!(
            check_assets(&args, &setup, &progress)
                .unwrap_err()
                .to_string()
                .contains("Build mismatch")
        );
        setup.build = reverserally_core::multiplayer::build();
        setup.assets[0].sha256 = "b".repeat(64);
        assert!(check_assets(&args, &setup, &progress).is_err());
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn lobby_downloads_missing_assets_and_subsequent_checks_use_local_cache() {
        use std::net::{TcpListener, TcpStream};
        let (mut host_args, setup) = fixture();
        // The manifest helper removes its temporary roster after decoding it.
        host_args.roster = None;
        let directory = std::env::temp_dir().join(reverserally_engine::profiles::new_id());
        fs::create_dir(&directory).unwrap();
        let mut guest_args = Args::parse_from(["game"]);
        guest_args.data_dir = Some(directory.clone());
        guest_args.cars_dir = directory.join("absent-cars");
        guest_args.tracks_dir = directory.join("absent-tracks");
        guest_args.asset_root = None;
        let progress = lan::private::Progress::default();
        assert!(check_assets(&guest_args, &setup, &progress).is_err());
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let socket = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
        let host =
            Connection::new(listener.accept().unwrap().0, lan::transport::Peer::Client).unwrap();
        let guest = Connection::new(socket, lan::transport::Peer::Host).unwrap();
        host.assets.serve(
            reverserally_core::multiplayer::shared_assets(&host_args, &setup.assets).unwrap(),
        );
        let client = guest.assets.client(0);
        check_and_download_assets(&guest_args, &setup, &progress, &client).unwrap();
        check_assets(&guest_args, &setup, &progress).unwrap();
        let requests = host
            .counters
            .received_packets
            .load(std::sync::atomic::Ordering::Relaxed);
        check_and_download_assets(&guest_args, &setup, &progress, &client).unwrap();
        assert_eq!(
            requests,
            host.counters
                .received_packets
                .load(std::sync::atomic::Ordering::Relaxed)
        );
        assert!(!directory.join("assets/sounds").exists());
        assert!(!directory.join("assets/palettes").exists());
        drop(guest);
        drop(host);
        fs::remove_dir_all(directory).unwrap();
    }
    #[test]
    fn lobby_ui_requires_compatible_connected_ready_members_and_host_authority() {
        let (args, mut setup) = fixture();
        let owner = "1".repeat(32);
        let guest = "2".repeat(32);
        let members = vec![owner.clone(), guest.clone()];
        setup.assign_members(&owner, &members);
        let states = members
            .iter()
            .map(|id| {
                (
                    id.clone(),
                    Member {
                        connection: 1,
                        revision: 1,
                        build: setup.build.clone(),
                        ready: true,
                        error: String::new(),
                        ..Default::default()
                    },
                )
            })
            .collect();
        let status = Arc::new(Mutex::new(eos::Status::default()));
        status.lock().unwrap().lobby_control.setup = Some(setup.clone());
        status.lock().unwrap().lobby_control.member = Some(Member {
            connection: 1,
            revision: 1,
            build: setup.build.clone(),
            ready: true,
            error: String::new(),
            ..Default::default()
        });
        let mut screen = Screen::new(args, true, Default::default(), status, None).unwrap();
        screen.view = View {
            owner: owner.clone(),
            public_lobby: false,
            local: owner,
            members,
            setup: Some(setup),
            states,
        };
        screen.checked = 1;
        assert!(!screen.ready());
        assert!(!screen.can_start());
        screen.connected = true;
        assert!(screen.can_start());
        screen.host = false;
        assert!(!screen.can_start());
        screen.host = true;
        let mut menu = Menu {
            lobby: Some(screen),
            ..Default::default()
        };
        action(&mut menu, Action::LobbyReady).unwrap();
        action(&mut menu, Action::LobbyReady).unwrap();
        assert!(
            !menu
                .lobby
                .as_ref()
                .unwrap()
                .status
                .lock()
                .unwrap()
                .lobby_control
                .member
                .as_ref()
                .unwrap()
                .ready,
            "rebuilding a pressed Ready button must not toggle it twice"
        );
        menu.lobby.as_mut().unwrap().ready_latched = false;
        action(&mut menu, Action::LobbyReady).unwrap();
        assert!(
            menu.lobby
                .as_ref()
                .unwrap()
                .status
                .lock()
                .unwrap()
                .lobby_control
                .member
                .as_ref()
                .unwrap()
                .ready
        );
        action(&mut menu, Action::LobbyEdit).unwrap();
        let screen = menu.lobby.as_ref().unwrap();
        assert!(screen.editing);
        assert!(!screen.can_start());
        let status = screen.status.lock().unwrap();
        assert_eq!(status.lobby_control.setup.as_ref().unwrap().revision, 2);
        assert!(status.lobby_control.setup.as_ref().unwrap().editing);
    }
}
