//! Authoritative host and optional isolated client prediction in the ordinary game.
mod bot;
#[cfg(feature = "graphics")]
pub use bot::Driver as TestBot;
mod diagnostics;
mod host;
mod measure;
mod prediction;
#[cfg(feature = "graphics")]
mod presentation;
mod private;

#[derive(Default)]
pub struct LobbyTransfer {
    pub generation: u64,
    #[cfg(feature = "graphics")]
    pub returned: bool,
    /// Why the host cancelled the start the race returned from, if it did.
    #[cfg(feature = "graphics")]
    pub cancelled: Option<String>,
    pub host: Option<reverserally_net::eos::lobby::Host>,
    pub guest: Option<Connection>,
    pub assignments: std::collections::BTreeMap<String, String>,
    pub peers: Vec<Connection>,
    pub lobby_assets: Arc<lan::sharing::Catalog>,
    pub assets: Vec<Asset>,
    pub setup: Option<reverserally_net::eos::roster::Setup>,
    #[cfg(feature = "graphics")]
    pub local_profile: Option<reverserally_engine::profiles::Driver>,
}
impl std::fmt::Debug for LobbyTransfer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LobbyTransfer").finish_non_exhaustive()
    }
}
use crate::{
    Args,
    bridge::{Bridge, MAX_PLAYERS},
    race::recording::NetworkSnapshot,
    simulation::{DT, Simulation},
};
use anyhow::{Context, Result, ensure};
use diagnostics::Stage;
use reverserally_engine::{assets, recording::Schema, session::observation::Controls};
use reverserally_net::lan::{self, Asset, Inputs, Message, Packet, Phase, transport::Connection};
use serde_json::{Value, json};
use std::{
    collections::VecDeque,
    fs,
    net::{TcpListener, TcpStream},
    path::{Path, PathBuf},
    sync::Arc,
    time::{Duration, Instant},
};

#[cfg(feature = "graphics")]
#[derive(bevy::prelude::Component)]
pub struct StatusText;

#[cfg(feature = "graphics")]
pub fn status_ui(
    mut commands: bevy::prelude::Commands,
    mut sim: bevy::prelude::NonSendMut<Simulation>,
    keys: bevy::prelude::Res<bevy::prelude::ButtonInput<bevy::prelude::KeyCode>>,
    mut labels: bevy::prelude::Query<
        (bevy::prelude::Entity, &mut bevy::prelude::Text),
        bevy::prelude::With<StatusText>,
    >,
) {
    use bevy::prelude::*;
    let Some(network) = &mut sim.network else {
        for (entity, _) in &mut labels {
            commands.entity(entity).despawn();
        }
        return;
    };
    if keys.just_pressed(KeyCode::KeyC)
        && let Some(hosting) = &mut network.private_host
    {
        hosting.notice = match crate::clipboard::set_text(&hosting.invitation) {
            Ok(()) => "Invitation copied. Share privately with your guest.".into(),
            Err(_) => "Clipboard unavailable; copy the invitation from the display.".into(),
        };
    }
    if keys.just_pressed(KeyCode::KeyC)
        && let Some(invitation) = network.eos_invitation()
    {
        let _ = crate::clipboard::set_text(&invitation);
    }
    if let Ok((_, mut text)) = labels.single_mut() {
        text.0.clone_from(&network.status);
    } else {
        commands.spawn((
            StatusText,
            Node {
                position_type: PositionType::Absolute,
                left: px(12),
                top: px(12),
                padding: UiRect::all(px(8)),
                max_width: percent(70),
                ..default()
            },
            Text::new(&network.status),
            TextFont {
                font_size: bevy::text::FontSize::Px(17.),
                ..default()
            },
            TextColor(Color::WHITE),
            BackgroundColor(Color::srgba(0., 0., 0., 0.9)),
            GlobalZIndex(100),
        ));
    }
}

/// A decoded image ready to display or restore: its expanded state, whose
/// raster fields are empty, and the image holding its raster pages.
#[derive(Clone)]
struct Shown {
    tick: u64,
    expanded: Arc<Vec<u8>>,
    image: Arc<lan::state::Image>,
}

struct ReceivedSnapshot {
    sequence: u64,
    authority: lan::prediction::Authority,
    verify_us: Option<u64>,
}

pub struct Network {
    lobby_transfer: Option<std::sync::Arc<std::sync::Mutex<LobbyTransfer>>>,
    retained_clients: Option<(Value, bool)>,
    lobby_assignments: std::collections::BTreeMap<String, String>,
    eos_lobby: Option<reverserally_net::eos::lobby::Host>,
    server: Option<host::Server>,
    local_slot: usize,
    #[cfg(feature = "graphics")]
    local_bindings: Option<[String; 4]>,
    spectating: bool,
    eos: bool,
    local_test_clients: bool,
    eos_status: Option<std::sync::Arc<std::sync::Mutex<reverserally_net::eos::Status>>>,
    private_host: Option<private::Hosting>,
    secured: bool,
    listener: Option<TcpListener>,
    connection: Option<Connection>,
    welcome: Option<Packet>,
    shared_assets: Arc<lan::sharing::Catalog>,
    schema: Schema,
    roster: reverserally_engine::recording::Roster,
    host: bool,
    started: Instant,
    last_received: u64,
    /// The guest has run a race update, so it reads the host from now on.
    listening: bool,
    last_sent: u64,
    sequence: u64,
    pub phase: Phase,
    pub countdown_ms: u64,
    pub paused: bool,
    resume_blocked: [bool; 4],
    was_paused: bool,
    countdown_started: u64,
    countdown_samples: u64,
    holds: [u8; MAX_PLAYERS],
    hz: u64,
    pub status: String,
    pub error: Option<String>,
    pub alpha: f32,
    buffered: VecDeque<Shown>,
    accepted_sequence: u64,
    accepted_tick: u64,
    display_tick: f64,
    last_display: u64,
    script: Option<Vec<Controls>>,
    script_tick: u64,
    bot: bool,
    bot_driver: Option<bot::Driver>,
    bot_skill: u8,
    trace: lan::report::Trace,
    rtt: Vec<u64>,
    gaps: Vec<u64>,
    underflows: u64,
    snapshot_skips: u64,
    pending_keys: Controls,
    sent_keys: Controls,
    presses: [lan::Press; 4],
    dynamic_state: Option<lan::state::State>,
    snapshots: lan::replication::History,
    replication_reply: Option<Message>,
    resync_started: Option<u64>,
    keyframes: u64,
    deltas: u64,
    resyncs: u64,
    phase_revision: u64,
    announced_phase: Phase,
    impairment: lan::impairment::Config,
    peer_finished: bool,
    result_sent: bool,
    /// Why a retained lobby's host stopped this race before its countdown,
    /// and when.
    cancelled: Option<(String, u64)>,
    returned_to_lobby: bool,
    final_counts: Option<Value>,
    buffering: bool,
    prediction: Option<lan::prediction::Prediction>,
    prediction_restore: Option<(lan::prediction::Authority, Shown)>,
    /// The host's newest capture, whose page hashes the next capture reuses.
    last_capture: Option<Arc<lan::state::Image>>,
    /// Page-wise mirror of the predicted surface the terrain renderer shows.
    #[cfg(feature = "graphics")]
    cosmetic: Option<crate::terrain::Terrain>,
    input_accumulator: f64,
    input_batches: u64,
    input_queue_full: u64,
    #[cfg(feature = "graphics")]
    correction: [presentation::Correction; MAX_PLAYERS],
    #[cfg(feature = "graphics")]
    scene_correction: presentation::SceneCorrection,
    profile: diagnostics::Profile,
    corrections: u64,
    /// Displayed corrections per car while racing.
    measured: measure::Corrections,
    /// Racing frame intervals in milliseconds.
    #[cfg(feature = "graphics")]
    frames: Vec<f64>,
    #[cfg(feature = "graphics")]
    frame_target: u32,
    #[cfg(feature = "graphics")]
    resolution: Option<[u32; 2]>,
    /// Racing wall time the bounded tick catch-up dropped.
    discarded_seconds: f64,
    /// This machine's frame cap and graphics settings, for the report.
    display: Value,
    prediction_stalls: u64,
    max_pending: usize,
}

/// Peers admit the same sources and compiler on any platform.
pub fn build() -> String {
    reverserally_engine::release::SOURCES.to_string()
}

fn impairment(args: &Args, host: bool) -> Result<lan::impairment::Config> {
    let mut config: lan::impairment::Config = args
        .lan_impairment
        .as_ref()
        .map(|path| -> Result<_> {
            Ok(serde_json::from_slice(&assets::records::read_bounded(
                path, 4096,
            )?)?)
        })
        .transpose()?
        .unwrap_or_default();
    if !host {
        config.seed ^= 0x9e3779b97f4a7c15;
    }
    config.validate()
}

impl Network {
    /// Only the local lobby profile supplies editable input. The admitted
    /// roster may contain other machines' drivers, including the host's.
    #[cfg(feature = "graphics")]
    pub fn local_bindings(&self) -> Option<&[String; 4]> {
        self.local_bindings
            .as_ref()
            .filter(|_| !self.spectating && !self.bot && self.script.is_none())
    }

    #[cfg(feature = "graphics")]
    pub fn set_local_bindings(&mut self, bindings: [String; 4]) {
        if self.local_bindings().is_some() {
            self.local_bindings = Some(bindings);
            self.clear_live_input();
        }
    }

    #[cfg(feature = "graphics")]
    pub fn local_controls(
        &self,
        keys: &bevy::prelude::ButtonInput<bevy::input::keyboard::KeyCode>,
        pads: Option<&reverserally_visual::gamepad::Gamepads>,
    ) -> Controls {
        if let Some(bindings) = &self.local_bindings {
            std::array::from_fn(|i| {
                if let Some(key) = crate::input::physical_key(&bindings[i]) {
                    u8::from(keys.pressed(key) || keys.just_pressed(key))
                } else {
                    pads.map_or(0, |p| p.driving_now(&bindings[i]))
                }
            })
        } else {
            crate::input::sample_network(keys, pads)
        }
    }
    #[cfg(feature = "graphics")]
    pub fn clear_live_input(&mut self) {
        if self.script.is_none() && !self.bot && !self.spectating {
            self.pending_keys = [0; 4];
            self.resume_blocked = [true; 4];
        }
    }
    fn new(
        args: &Args,
        host: bool,
        schema: Schema,
        roster: &[reverserally_engine::session::Driver],
        reports: lan::report::Directory,
    ) -> Result<Self> {
        let trace = reports.start()?;
        let script: Option<Vec<Controls>> = args
            .lan_script
            .as_ref()
            .map(|path| -> Result<_> {
                let script: Vec<Controls> =
                    serde_json::from_slice(&assets::records::read_bounded(path, 8 * 1024 * 1024)?)?;
                ensure!(
                    script.iter().flatten().all(|&k| k <= 1),
                    "Nonbinary scripted controls"
                );
                Ok(script)
            })
            .transpose()?;
        let mut net = Self {
            lobby_transfer: args.lobby_transfer.clone(),
            retained_clients: None,
            lobby_assignments: Default::default(),
            eos_lobby: None,
            server: None,
            local_slot: 0,
            #[cfg(feature = "graphics")]
            local_bindings: args.lobby_transfer.as_ref().and_then(|t| {
                t.lock()
                    .unwrap()
                    .local_profile
                    .as_ref()
                    .map(|p| p.bindings.clone())
            }),
            spectating: false,
            eos: args.eos_host || args.eos_join.is_some(),
            local_test_clients: args.eos_local_host.is_some(),
            eos_status: None,
            private_host: None,
            secured: args.eos_host
                || args.eos_join.is_some()
                || args.lan_private
                || args.lan_join.as_ref().is_some_and(|e| e.secret.is_some()),
            listener: None,
            connection: None,
            welcome: None,
            shared_assets: Arc::default(),
            schema,
            roster: reverserally_engine::recording::Roster::from_drivers(roster)?,
            host,
            started: Instant::now(),
            last_received: 0,
            listening: false,
            last_sent: 0,
            sequence: 0,
            phase: Phase::Waiting,
            countdown_ms: 2100,
            paused: false,
            resume_blocked: [false; 4],
            was_paused: false,
            countdown_started: 0,
            countdown_samples: 0,
            holds: [0; MAX_PLAYERS],
            hz: u64::from(args.lan_hz),
            status: String::new(),
            error: None,
            alpha: 1.,
            buffered: VecDeque::new(),
            accepted_sequence: 0,
            accepted_tick: 0,
            display_tick: 0.,
            last_display: 0,
            script,
            script_tick: 0,
            bot: args.lan_bot,
            bot_driver: None,
            bot_skill: args.lan_bot_skill,
            trace,
            rtt: Vec::new(),
            gaps: Vec::new(),
            underflows: 0,
            snapshot_skips: 0,
            pending_keys: [0; 4],
            sent_keys: [0; 4],
            presses: [lan::Press::default(); 4],
            dynamic_state: None,
            snapshots: lan::replication::History::default(),
            replication_reply: None,
            resync_started: None,
            keyframes: 0,
            deltas: 0,
            resyncs: 0,
            phase_revision: 0,
            announced_phase: Phase::Ready,
            impairment: impairment(args, host)?,
            peer_finished: false,
            result_sent: false,
            cancelled: None,
            returned_to_lobby: false,
            final_counts: None,
            buffering: true,
            prediction: None,
            prediction_restore: None,
            last_capture: None,
            #[cfg(feature = "graphics")]
            cosmetic: None,
            input_accumulator: 0.,
            input_batches: 0,
            input_queue_full: 0,
            #[cfg(feature = "graphics")]
            correction: Default::default(),
            #[cfg(feature = "graphics")]
            scene_correction: Default::default(),
            profile: diagnostics::Profile::new(args.mp_profile, args.mp_diagnostic_hashes),
            corrections: 0,
            measured: Default::default(),
            #[cfg(feature = "graphics")]
            frames: Vec::new(),
            #[cfg(feature = "graphics")]
            frame_target: 0,
            #[cfg(feature = "graphics")]
            resolution: None,
            discarded_seconds: 0.,
            display: json!({"render_fps":args.render_fps,"vsync":args.vsync,"graphics":args.preferences.graphics}),
            prediction_stalls: 0,
            max_pending: 0,
        };
        net.event(json!({"event":"start","build":build(),"host":host,"target":*reverserally_engine::release::TARGET,"os":std::env::consts::OS,"update_hz":net.hz,"render_fps":args.render_fps,"vsync":args.vsync,"profile":args.mp_profile,"diagnostic_hashes":args.mp_diagnostic_hashes,"controller":if net.bot {"native-ai-input-bot"} else if net.script.is_some() {"script"} else {"human"},"bot_skill":net.bot.then_some(net.bot_skill),"display":net.display}))?;
        Ok(net)
    }
    #[cfg(feature = "graphics")]
    pub fn is_host(&self) -> bool {
        self.host
    }
    #[cfg(feature = "graphics")]
    fn eos_invitation(&self) -> Option<String> {
        if !self.host || self.phase >= Phase::Countdown {
            return None;
        }
        self.eos_status.as_ref()?.lock().ok()?.invitation.clone()
    }
    pub fn results_delivered(&self) -> bool {
        self.phase == Phase::Results && self.peer_finished
    }
    pub fn has_retained_lobby(&self) -> bool {
        self.lobby_transfer.is_some()
    }
    /// The host stopped this race before its countdown and every guest has
    /// been told, so the race can go back to its lobby.
    pub fn start_cancelled(&self) -> bool {
        let Some((_, at)) = &self.cancelled else {
            return false;
        };
        // A guest that never takes the notice is still released after a second.
        self.error.is_none()
            && !self.returned_to_lobby
            && self.phase <= Phase::Ready
            && (self.server.as_ref().is_none_or(|s| s.events_delivered())
                || self.now() >= at + 1000)
    }
    #[cfg(feature = "graphics")]
    pub fn continue_series(&mut self, points: Vec<u32>) -> Result<()> {
        let transfer = self
            .lobby_transfer
            .as_ref()
            .context("No retained lobby")?
            .clone();
        {
            let transfer = transfer.lock().unwrap();
            let series = transfer
                .setup
                .as_ref()
                .and_then(|s| s.series.as_ref())
                .context("Missing multiplayer series")?;
            let max_gain = series.max_round_points();
            ensure!(
                series.round < series.total
                    && series.points.len() == points.len()
                    && points.iter().zip(&series.points).all(|(next, old)| next
                        .checked_sub(*old)
                        .is_some_and(|gain| gain <= max_gain)),
                "Invalid next multiplayer round"
            );
        }
        self.return_to_lobby()?;
        transfer
            .lock()
            .unwrap()
            .setup
            .as_mut()
            .unwrap()
            .series
            .as_mut()
            .unwrap()
            .points = points;
        Ok(())
    }
    pub fn results_status(&self) -> String {
        if self.has_retained_lobby() {
            if self.results_delivered() {
                "Race finished".into()
            } else {
                "Race finished · Waiting for results acknowledgement".into()
            }
        } else {
            "Race finished".into()
        }
    }
    /// Move transport ownership back to the parked menu before the race drops.
    /// Only completed, acknowledged races and starts the host cancelled use
    /// this path; Escape still leaves.
    #[cfg(feature = "graphics")]
    pub fn return_to_lobby(&mut self) -> Result<()> {
        let cancelled = self.start_cancelled();
        ensure!(
            self.error.is_none() && (self.results_delivered() || cancelled),
            "Wait for race results acknowledgement"
        );
        let transfer = self
            .lobby_transfer
            .as_ref()
            .context("No retained lobby")?
            .clone();
        let mut transfer = transfer.lock().unwrap();
        ensure!(!transfer.returned, "Already returned to the lobby");
        self.event(json!({"event":"return_to_lobby","generation":transfer.generation,"cancelled":cancelled}))?;
        self.final_counts = self.counts();
        if self.host {
            let lobby = self.eos_lobby.as_ref().context("Missing retained lobby")?;
            lobby.reopen(transfer.generation, !cancelled)?;
            if let Some(server) = &mut self.server {
                self.retained_clients = Some((
                    server.report(self.started.elapsed().as_millis() as u64),
                    server.acknowledged(),
                ));
                transfer.peers = server.take_connections(cancelled);
            }
            transfer.host = self.eos_lobby.take();
        } else {
            transfer.guest = self.connection.take();
        }
        if let Some(status) = &self.eos_status {
            status.lock().unwrap().lobby_control.member = None;
        }
        transfer.returned = true;
        transfer.cancelled = self
            .cancelled
            .as_ref()
            .filter(|_| cancelled)
            .map(|(reason, _)| reason.clone());
        self.returned_to_lobby = true;
        Ok(())
    }
    #[cfg(feature = "graphics")]
    pub fn slot(&self) -> Option<usize> {
        (!self.spectating).then_some(self.local_slot)
    }
    fn now(&self) -> u64 {
        self.started.elapsed().as_millis() as u64
    }
    fn event(&mut self, value: Value) -> Result<()> {
        self.trace.event(&value)
    }
    pub fn host(sim: &Simulation, args: &Args, directory: &Path) -> Result<Self> {
        let launch = &sim.log.launch;
        lan::state::validate_surface_dimensions(sim.bridge.world()?.material.len())?;
        reverserally_engine::physics::takeover::validate_routes(sim.bridge.world()?)?;
        ensure!(
            sim.bridge.world()?.extended_starting_grid,
            "Multiplayer requires extended starting grid"
        );
        ensure!(
            (1..=lan::CAR_LIMIT).contains(&sim.current.count),
            "Multiplayer requires one to {} drivers",
            lan::CAR_LIMIT
        );
        ensure!(
            sim.log.launch.metadata.launch_options.network_controllers
                && sim.bridge.ai.iter().all(|ai| !ai),
            "Multiplayer requires network driver identities"
        );
        ensure!(
            sim.race.is_some() && !sim.race.as_ref().unwrap().qualifying && sim.script.is_none(),
            "LAN requires a single race"
        );
        let ownership = lan::ownership::Ownership::new(&sim.bridge.ids)?;
        ensure!(
            args.eos_local_host.is_none()
                || (sim.current.count == 4 && ownership.remote_capacity() == 3),
            "The local/EOS test requires four configured drivers"
        );
        ensure!(
            !args.eos_host
                || args.eos_lobby
                || (sim.current.count == 2 && ownership.remote_capacity() == 1)
                || (args.eos_local_host.is_some()
                    && sim.current.count == 4
                    && ownership.remote_capacity() == 3),
            "EOS supports one guest; the four-car test requires --eos-local-host and four configured drivers"
        );
        let schema = Schema::new(sim.bridge.world()?);
        let assets = host_assets(launch)?;
        if let Some(transfer) = &args.lobby_transfer {
            ensure!(
                reverserally_net::eos::roster::same_assets(
                    &transfer.lock().unwrap().assets,
                    &assets
                ),
                "Race assets changed after lobby readiness"
            );
        }
        let reports = lan::report::Directory::create(args.mp_report.as_deref(), directory, true)?;
        let report_root = reports.path().to_path_buf();
        let mut net = Self::new(args, true, schema, &launch.metadata.roster, reports)?;
        let mut files = vec![PathBuf::from(&launch.track.source)];
        files.extend(
            launch
                .metadata
                .roster
                .iter()
                .map(|row| PathBuf::from(&row.car)),
        );
        net.shared_assets = load_shared_assets(
            &files,
            &assets,
            &args.join_progress.clone().unwrap_or_default(),
        )?;
        net.event(json!({"event":"assets","assets":assets}))?;
        net.welcome = Some(Packet::new(Message::Welcome {
            phase: Phase::Ready,
            revision: 1,
            driver: None,
            checkpoint: Some(Box::new(sim.bridge.prediction_checkpoint()?)),
            launch: Some(Box::new(lan::Presentation {
                launch: launch.clone(),
                payload: (*sim.bridge.payload).clone(),
            })),
            metadata: sim.log.run()?,
            schema: net.schema.value(),
            assets,
            hz: args.lan_hz,
        }));
        // Each peer's Welcome carries its own admission image, captured at Hello.
        net.dynamic_state = Some(lan::state::State::new(sim.bridge.world()?)?);
        if let Some(address) = args.eos_local_host {
            ensure!(
                address.ip().is_loopback(),
                "Local test clients must bind a loopback address"
            );
            let listener =
                TcpListener::bind(address).context("Cannot listen for local test clients")?;
            listener.set_nonblocking(true)?;
            eprintln!("Local test clients listening on {}", listener.local_addr()?);
            net.listener = Some(listener);
        }
        if args.eos_host {
            if args.eos_lobby {
                let retained = args.lobby_transfer.as_ref().and_then(|t| {
                    let mut t = t.lock().unwrap();
                    net.lobby_assignments = t.assignments.clone();
                    t.host.take()
                });
                let lobby = if let Some(lobby) = retained {
                    lobby
                } else {
                    reverserally_net::eos::lobby::Host::open(
                        args.eos_options(&report_root)?,
                        (ownership.remote_capacity() + 1) as u32,
                    )?
                };
                net.eos_status = Some(lobby.status.clone());
                lobby.status.lock().unwrap().race_completed = false;
                net.eos_lobby = Some(lobby);
            } else {
                let connection = Connection::eos(args.eos_options(&report_root)?)?;
                net.eos_status = connection.eos_status.clone();
                net.connection = Some(connection);
            }
            net.status = "Signing in to EOS… Esc: leave".into();
        } else {
            let listener = TcpListener::bind(args.lan_host.context("Missing host address")?)
                .context("Cannot listen for LAN clients")?;
            listener.set_nonblocking(true)?;
            net.status = format!(
                "Hosting {} — waiting for one player (30 s)",
                listener.local_addr()?
            );
            net.listener = Some(listener);
        }
        if args.lan_private {
            net.private_host = Some(private::Hosting::new(args)?);
            net.status = "Private host ready. Waiting for your invited guest.".into();
        }
        let mut server = host::Server::new(ownership);
        if let Some(transfer) = &args.lobby_transfer {
            // Reclaim is possible during loading, but never extend the original
            // group deadline when peers disconnect or retry admission.
            server.start_loading(0, lan::private::INVITE_LIFETIME_MS);
            let peers = std::mem::take(&mut transfer.lock().unwrap().peers);
            for peer in peers {
                net.add_peer(&mut server, peer, 0)?;
            }
        }
        net.server = Some(server);
        eprintln!("{}", net.status);
        Ok(net)
    }

    fn latch_keys(&mut self, keys: Controls, focused: bool) {
        if focused && !self.paused {
            self.pending_keys =
                reverserally_engine::physics::controls::with_taps(keys, self.pending_keys);
        } else {
            self.pending_keys = [0; 4];
        }
    }

    pub fn update(
        &mut self,
        sim: &mut Simulation,
        elapsed: f64,
        keys: Controls,
        focused: bool,
    ) -> Result<()> {
        reverserally_net::eos::tick_main_thread();
        if self.peer_finished {
            return Ok(());
        }
        if !focused && self.script.is_none() && !self.bot && !self.spectating {
            self.paused = true;
        }
        if self.was_paused != self.paused {
            self.pending_keys = [0; 4];
            self.resume_blocked = [true; 4];
            self.was_paused = self.paused;
        }
        let keys = std::array::from_fn(|i| {
            if keys[i] == 0 {
                self.resume_blocked[i] = false;
            }
            if self.paused || self.resume_blocked[i] {
                0
            } else {
                keys[i]
            }
        });
        let now = self.now();
        if self.host {
            return self.update_host(sim, elapsed, keys, focused, now);
        }
        ensure!(
            self.resync_started
                .is_none_or(|start| now.saturating_sub(start) < 2000),
            "LAN snapshot resynchronization timed out after two seconds"
        );
        // Nothing reads the host while the race scene loads, so the host's
        // silence counts from the guest's first race update.
        if !self.listening {
            self.listening = true;
            self.last_received = now;
        }
        let mut latest = None;
        for _ in 0..16 {
            let Some(packet) = self
                .connection
                .as_ref()
                .map(Connection::receive)
                .transpose()?
                .flatten()
            else {
                break;
            };
            self.last_received = now;
            self.receive(sim, packet, now, &mut latest)?;
            if self.peer_finished {
                break;
            }
        }
        // Packets that waited out a long frame still count as the host's.
        ensure!(
            now.saturating_sub(self.last_received) < lan::TIMEOUT_MS,
            "Host timed out"
        );
        if let Some(snapshot) = latest {
            self.finish_snapshot(snapshot, true)?;
        }
        if self.peer_finished {
            return Ok(());
        }
        let controlled = self.script.is_some() || self.bot;
        {
            // A restored terminal image is acknowledged on every update until
            // queued, even if no further snapshot arrives. Driving commands must
            // not keep refilling the bounded queue ahead of this control message.
            let terminal_tick = (self.phase == Phase::Results
                && sim.finished
                && sim.bridge.tick == self.accepted_tick)
                .then_some(self.accepted_tick);
            flush_client_control(
                terminal_tick,
                &mut self.result_sent,
                &mut self.replication_reply,
                |packet| self.connection.as_ref().unwrap().send(packet),
            )?;
            if !controlled && !self.spectating {
                self.latch_keys(keys, focused);
            }
            let due = self.input_ticks(elapsed);
            if self.spectating
                && self.phase != Phase::Results
                && (self.last_sent == 0 || now.saturating_sub(self.last_sent) >= 1000)
                && self
                    .connection
                    .as_ref()
                    .unwrap()
                    .send(Packet::new(Message::SpectatorReady))?
            {
                self.last_sent = now;
            }
            if due > 0 {
                self.send_inputs(sim, keys, focused || controlled, now, due)?;
            }
            self.display(sim, elapsed)?;
            self.display_prediction(sim, elapsed)?;
        }
        self.status = match self.phase {
            Phase::Waiting => self.status.clone(),
            Phase::Ready => if self.host {
                "Guest joined; waiting for loading to finish"
            } else {
                "Joined; waiting for host countdown"
            }
            .into(),
            Phase::Countdown => format!("Starting in {:.1} s", self.countdown_ms as f64 / 1000.),
            Phase::Racing if self.spectating => "Spectating · No driving controls".into(),
            Phase::Racing => format!(
                "Multiplayer {} · {} Hz",
                if self.host { "host" } else { "client" },
                self.hz
            ),
            Phase::Results => self.results_status(),
        };
        self.controller_status(sim);
        if !self.host
            && self.phase != Phase::Waiting
            && let Some(status) = &self.eos_status
        {
            self.status.push_str(" · ");
            self.status
                .push_str(&status.lock().unwrap().host_ping.label());
        }
        Ok(())
    }

    // The guest owes a command until it can queue the whole frame. Keep the
    // same rounding tolerance as the host's fixed-step clock.
    fn input_ticks(&mut self, elapsed: f64) -> usize {
        if self.phase == Phase::Results || self.spectating {
            self.input_accumulator = 0.;
            self.pending_keys = [0; 4];
            return 0;
        }
        let owed = self.input_accumulator + elapsed.max(0.);
        self.input_accumulator = owed.min(lan::MAX_INPUTS as f64 * DT);
        if self.phase == Phase::Racing {
            self.discarded_seconds += owed - self.input_accumulator;
        }
        (self.input_accumulator / DT + 1e-9) as usize
    }

    fn send_inputs(
        &mut self,
        sim: &mut Simulation,
        keys: Controls,
        active: bool,
        now: u64,
        due: usize,
    ) -> Result<()> {
        // This is the only producer. Check after any ACK and before a bot
        // advances prediction to decide its next command in the same frame.
        if !self.connection.as_ref().unwrap().ordered_ready() {
            self.input_queue_full += 1;
            return Ok(());
        }
        let mut frame = [[0; 4]; lan::MAX_INPUTS];
        let commands = &mut frame[..due];
        for (index, command) in commands.iter_mut().enumerate() {
            *command = if let Some(script) = &self.script {
                let offset = if self.phase == Phase::Racing {
                    index
                } else {
                    0
                };
                script
                    .get(self.script_tick as usize + offset)
                    .copied()
                    .unwrap_or_default()
            } else if self.bot {
                self.bot_controls(sim)?
            } else if index == 0 {
                self.pending_keys
            } else {
                keys
            };
            if self.bot && self.script.is_none() {
                self.predict_input(sim, self.sequence + 1 + index as u64, *command)?;
            }
        }
        let first = lan::Input {
            sequence: self.sequence,
            observed_tick: self.accepted_tick,
            keys: self.sent_keys,
            presses: self.presses,
            active,
            paused: self.paused,
            ready: true,
            sent_ms: now,
        }
        .next_command(commands[0]);
        let packet = Packet::new(Message::Input {
            first,
            following: commands[1..].to_vec(),
        });
        ensure!(
            self.connection.as_ref().unwrap().send(packet)?,
            "Guest input slot taken during batch construction"
        );
        self.input_batches += 1;
        self.input_accumulator = (self.input_accumulator - due as f64 * DT).max(0.);
        self.pending_keys = [0; 4];
        self.last_sent = now;
        if self.script.is_some() && self.phase == Phase::Racing {
            self.script_tick += due as u64;
        }
        for command in first.commands(&commands[1..])? {
            self.sequence = command.sequence;
            self.sent_keys = command.keys;
            self.presses = command.presses;
            if !self.bot || self.script.is_some() {
                self.predict_input(sim, command.sequence, command.keys)?;
            }
            self.event(json!({"event":"sent_input","ms":now,"sequence":command.sequence,"keys":command.keys}))?;
        }
        Ok(())
    }

    fn predict_input(
        &mut self,
        _sim: &mut Simulation,
        sequence: u64,
        keys: Controls,
    ) -> Result<()> {
        if let Some(prediction) = &mut self.prediction {
            let advanced = prediction.predict(sequence, keys)?;
            #[cfg(feature = "graphics")]
            if advanced {
                let frame = prediction.frame();
                let material = &prediction.world().material;
                for (slot, trail) in _sim.trails.iter_mut().enumerate() {
                    // Sample the pages; a flat copy of a GR2
                    // surface would cost 4 MiB per tick.
                    trail.observe_surface(
                        frame.source_tick,
                        &frame.cars[slot],
                        (material, material.len().isqrt()),
                        frame.weather.wetness,
                        frame.wheel_water[slot],
                    );
                }
            }
            if prediction.active() && !advanced {
                self.prediction_stalls += 1;
            }
            self.max_pending = self.max_pending.max(prediction.pending());
        }

        Ok(())
    }

    fn controller_status(&mut self, sim: &Simulation) {
        let paused: Vec<_> = (0..sim.current.count)
            .filter(|&i| sim.current.controllers[i] == 2)
            .map(|i| sim.bridge.ids[i].as_str())
            .collect();
        if !paused.is_empty() {
            self.status
                .push_str(&format!(" · Paused (AI): {}", paused.join(", ")));
        }
        if self.paused {
            self.status.push_str(" · Pause menu open");
        }
    }

    fn receive(
        &mut self,
        sim: &Simulation,
        packet: Packet,
        now: u64,
        latest: &mut Option<ReceivedSnapshot>,
    ) -> Result<()> {
        match packet.message {
            Message::Snapshot {
                sequence,
                baseline,
                image_sha256,
                tick,
                phase,
                countdown_ms,
                acknowledged,
                controls,
                echo_ms,
            } if !self.host => {
                ensure!(
                    controls.len() == sim.current.count
                        && controls
                            .iter()
                            .flatten()
                            .copied()
                            .all(reverserally_engine::physics::controls::valid),
                    "Invalid authoritative controls"
                );
                if sequence <= self.accepted_sequence {
                    return Ok(());
                }
                let started = self.profile.start();
                let decoded =
                    self.snapshots
                        .decode(baseline, sequence, &image_sha256, &packet.image)?;
                let verify_us = self.profile.finish(Stage::Verify, started);
                let Some(image) = decoded else {
                    if self.resync_started.is_none() {
                        self.resync_started = Some(now);
                        self.resyncs += 1;
                        self.event(json!({"event":"resync","ms":now,"sequence":sequence,"missing_baseline":baseline}))?;
                    }
                    self.replication_reply = Some(Message::Resync { sequence });
                    return Ok(());
                };
                if let Some(previous) = latest.take() {
                    self.finish_snapshot(previous, false)?;
                }
                ensure!(
                    tick >= self.accepted_tick,
                    "Authoritative LAN tick regressed"
                );
                ensure!(
                    acknowledged <= self.sequence,
                    "Host acknowledged unsent input"
                );
                if self.accepted_sequence > 0 {
                    sample(&mut self.gaps, now - self.last_display);
                }
                self.last_display = now;
                if echo_ms > 0 && echo_ms <= now {
                    sample(&mut self.rtt, now - echo_ms);
                }
                self.accepted_sequence = sequence;
                self.replication_reply = Some(Message::SnapshotAck { sequence });
                self.resync_started = None;
                self.keyframes += u64::from(baseline.is_none());
                self.deltas += u64::from(baseline.is_some());
                self.accepted_tick = tick;
                self.phase = phase;
                self.countdown_ms = countdown_ms;
                self.event(json!({"event":"snapshot","ms":now,"tick":tick,"sequence":sequence,"baseline":baseline,"acknowledged":acknowledged,"sha256":image_sha256}))?;
                self.snapshots.insert(sequence, Arc::new(image))?;
                let snapshot = ReceivedSnapshot {
                    sequence,
                    authority: lan::prediction::Authority {
                        tick,
                        acknowledged,
                        controls,
                        racing: phase == Phase::Racing,
                        start_lead: now.saturating_sub(echo_ms).div_ceil(10).min(50) as usize,
                    },
                    verify_us,
                };
                if self.prediction.is_some() {
                    *latest = Some(snapshot);
                } else {
                    self.finish_snapshot(snapshot, true)?;
                }
            }
            Message::SessionState { revision, phase } if !self.host => {
                ensure!(
                    revision == self.phase_revision + 1 && phase >= self.announced_phase,
                    "Invalid LAN session event order"
                );
                self.phase_revision = revision;
                self.announced_phase = phase;
                self.event(
                    json!({"event":"session_state","revision":revision,"phase":phase,"ms":now}),
                )?;
            }
            Message::ResultsSeen { tick }
                if self.phase == Phase::Results && tick == sim.bridge.tick =>
            {
                self.peer_finished = true;
                self.connection.as_ref().unwrap().mark_race_completed();
            }
            Message::StartCancelled { reason }
                if !self.host
                    && self.has_retained_lobby()
                    && self.announced_phase <= Phase::Ready =>
            {
                self.event(json!({"event":"start_cancelled","ms":now,"reason":reason}))?;
                self.status = format!("Start cancelled: {reason}\nReturning to the race lobby…");
                self.cancelled.get_or_insert((reason, now));
            }
            Message::Bye { reason } => anyhow::bail!("Other player left: {reason}"),
            _ => anyhow::bail!("Unexpected LAN message for this endpoint"),
        }
        Ok(())
    }
    fn finish_snapshot(&mut self, snapshot: ReceivedSnapshot, present: bool) -> Result<()> {
        let ReceivedSnapshot {
            sequence,
            authority,
            verify_us,
        } = snapshot;
        let tick = authority.tick;
        let image = self
            .snapshots
            .get(sequence)
            .context("Missing received snapshot")?
            .clone();
        let state = self
            .dynamic_state
            .as_ref()
            .context("Missing network context")?;
        let expand_us = if present {
            let started = self.profile.start();
            let shown = Shown {
                tick,
                expanded: Arc::new(state.expand(&image)?),
                image,
            };
            let cost = self.profile.finish(Stage::Expand, started);
            if !authority.racing || self.prediction.is_some() {
                self.display_tick = tick as f64;
            }
            if self.prediction.is_some() {
                self.prediction_restore = Some((authority, shown.clone()));
                self.buffered.clear();
            }
            if self.buffered.len() == 8 {
                self.buffered.pop_front();
            }
            self.buffered.push_back(shown);
            cost
        } else {
            state.validate(&image)?;
            None
        };
        if verify_us.is_some() {
            self.event(json!({"event":"snapshot_cost","ms":self.now(),"sequence":sequence,"tick":tick,"delta_hash_us":verify_us,"expansion_us":expand_us,"expanded":present}))?;
        }
        Ok(())
    }

    fn display(&mut self, sim: &mut Simulation, elapsed: f64) -> Result<()> {
        let delay = 200. / self.hz as f64; // Two host updates, in 100 Hz ticks.
        if self.phase == Phase::Racing && self.prediction.is_none() {
            // Loading or stalled delivery can leave the presentation clock far
            // behind the host. Running both clocks at 100 Hz never closes that
            // gap, while the bounded queue keeps discarding the missing path.
            // Resume near the newest snapshots instead of stretching old poses.
            if self.accepted_tick as f64 - self.display_tick > 2. * delay {
                self.display_tick = self.accepted_tick as f64 - delay;
                self.buffering = false;
                self.event(json!({"event":"presentation_catch_up","tick":self.accepted_tick,"display_tick":self.display_tick}))?;
            }
            if self.buffering && self.accepted_tick as f64 - self.display_tick >= delay {
                self.buffering = false;
            }
            if !self.buffering {
                self.display_tick =
                    (self.display_tick + elapsed.min(0.08) * 100.).min(self.accepted_tick as f64);
            }
        }
        while !self.buffered.is_empty()
            && (self.prediction.is_some()
                || self.phase != Phase::Racing
                || sim.current.source_tick as f64 <= self.display_tick)
        {
            let Shown {
                tick,
                expanded,
                image,
                ..
            } = self.buffered.pop_front().unwrap();
            if tick < sim.bridge.tick {
                continue;
            }
            let started = self.profile.start();
            let mut observation = self.schema.observe_paged::<Option<NetworkSnapshot>>(
                &expanded,
                image.rasters(),
                &self.roster,
                tick,
                sim.bridge.generation,
            )?;
            ensure!(
                observation.frame.source_tick == tick,
                "LAN image/source tick mismatch"
            );
            let race = observation
                .race
                .take()
                .map(|s| s.restore(&sim.bridge.ids))
                .transpose()?;
            sim.previous = sim.current;
            sim.current = sim.bridge.show_recorded(observation, tick)?;
            if self.prediction.is_none()
                && self.phase == Phase::Racing
                && tick.saturating_sub(sim.previous.source_tick) as f64 > delay
            {
                // There is no sampled trajectory across this gap. Start at the
                // received pose, then refill the ordinary interpolation buffer;
                // interpolating here invents a straight path through obstacles.
                let previous_tick = sim.previous.source_tick;
                sim.previous = sim.current;
                sim.bridge.scene_previous = None;
                self.display_tick = self.display_tick.max(tick as f64);
                self.event(
                    json!({"event":"presentation_gap","previous_tick":previous_tick,"tick":tick}),
                )?;
            }
            #[cfg(feature = "graphics")]
            if self.prediction.is_none()
                && let Some(terrain) = &sim.bridge.terrain
            {
                for (slot, trail) in sim.trails.iter_mut().enumerate() {
                    trail.observe_weather(
                        tick,
                        &sim.current.cars[slot],
                        &terrain.cells,
                        sim.current.weather.wetness,
                        sim.current.wheel_water[slot],
                    );
                }
            }
            sim.race = race;
            let display_us = self.profile.finish(Stage::Display, started);
            self.event(json!({"event":"display_state","ms":self.now(),"tick":tick,"display_tick":self.display_tick,"latest_host_tick":self.accepted_tick,"cost_us":display_us}))?;
            if self.phase == Phase::Results && tick == self.accepted_tick {
                sim.finished = true;
                self.event(json!({"event":"results","tick":tick,"race":sim.race}))?;
            }
        }
        let before = sim.previous.source_tick as f64;
        let after = sim.current.source_tick as f64;
        self.alpha = if after > before {
            ((self.display_tick - before) / (after - before)).clamp(0., 1.) as f32
        } else {
            1.
        };
        if self.prediction.is_none()
            && self.phase == Phase::Racing
            && self.display_tick >= self.accepted_tick as f64
        {
            self.underflows += 1;
            self.buffering = true;
        }
        Ok(())
    }
    fn display_prediction(&mut self, sim: &mut Simulation, elapsed: f64) -> Result<()> {
        let Some(prediction) = &mut self.prediction else {
            return Ok(());
        };
        let mut trace = None;
        let alpha = (self.input_accumulator / DT).clamp(0., 1.) as f32;
        #[cfg(feature = "graphics")]
        for correction in &mut self.correction {
            correction.decay(elapsed);
        }
        #[cfg(feature = "graphics")]
        self.scene_correction.decay(elapsed);
        #[cfg(not(feature = "graphics"))]
        let _ = elapsed;
        if let Some((authority, shown)) = self.prediction_restore.take() {
            let tick = authority.tick;
            let acknowledged = authority.acknowledged;
            let before = prediction.frame();
            let previous_before = prediction.previous_frame();
            let alpha_before = prediction.interpolation_alpha(alpha);
            #[cfg(feature = "graphics")]
            let scenes_before = {
                let (current, previous) = prediction.scenes();
                (current.clone(), previous.clone())
            };
            let was_active = prediction.active();
            let started = self.profile.start();
            let replayed = prediction.reconcile(
                &self.schema,
                &shown.expanded,
                Some(shown.image.rasters()),
                authority,
            )?;
            let micros = self.profile.finish(Stage::Reconcile, started);
            let after = prediction.frame();
            let local = self.local_slot;
            let distance = (0..3)
                .map(|axis| {
                    (before.cars[local].values[axis] - after.cars[local].values[axis]).powi(2)
                })
                .sum::<f64>()
                .sqrt();
            let mut displayed = None;
            if was_active && prediction.active() && self.phase == Phase::Racing {
                let count = before.count.min(after.count);
                let poses = |previous: &reverserally_engine::session::observation::Frame,
                             current: &reverserally_engine::session::observation::Frame,
                             alpha: f32| {
                    (0..count)
                        .map(|slot| {
                            measure::Pose::displayed(
                                &previous.cars[slot],
                                &current.cars[slot],
                                alpha,
                            )
                        })
                        .collect::<Vec<_>>()
                };
                let humans = measure::humans(&prediction.world().takeover, count);
                let distances = self.measured.record(
                    &poses(&previous_before, &before, alpha_before),
                    &poses(
                        &prediction.previous_frame(),
                        &after,
                        prediction.interpolation_alpha(alpha),
                    ),
                    &humans,
                );
                displayed = Some(json!({
                    "own": distances.get(local),
                    "max": distances.iter().copied().fold(0f64, f64::max),
                }));
            }
            if was_active && prediction.active() {
                #[cfg(feature = "graphics")]
                self.scene_correction.reconcile(
                    (&scenes_before.0, &scenes_before.1, alpha_before),
                    (
                        prediction.scenes().0,
                        prediction.scenes().1,
                        prediction.interpolation_alpha(alpha),
                    ),
                );
                self.corrections += u64::from(distance > 0.000001);
                #[cfg(feature = "graphics")]
                for (slot, correction) in self.correction.iter_mut().take(after.count).enumerate() {
                    correction.reconcile(
                        crate::render_shared::interpolated_pose(
                            &previous_before.cars[slot],
                            &before.cars[slot],
                            alpha_before,
                        ),
                        crate::render_shared::interpolated_pose(
                            &prediction.previous_frame().cars[slot],
                            &after.cars[slot],
                            prediction.interpolation_alpha(alpha),
                        ),
                    );
                }
            } else {
                #[cfg(feature = "graphics")]
                {
                    self.correction = Default::default();
                    self.scene_correction = Default::default();
                }
            }
            let mut event = json!({"event":"reconcile","tick":tick,"acknowledged":acknowledged,"replayed":replayed,"cost_us":micros,"local_correction":distance,"displayed_correction":displayed,"before_predicted_tick":before.source_tick,"predicted_tick":after.source_tick});
            if let Some(hash) = self.profile.diagnostic_hash(|| {
                Ok(self
                    .dynamic_state
                    .as_ref()
                    .context("Missing network context")?
                    .capture(prediction.world(), &(), Some(&shown.image))?
                    .hash()
                    .to_owned())
            })? {
                event["dynamic_world_sha256"] = json!(hash);
            }
            trace = Some(event);
        }
        if prediction.active() {
            // Native predicted observations drive cosmetic presentation only.
            // Race state, authoritative material and recorded images stay intact.
            #[cfg(feature = "graphics")]
            {
                let material = prediction.surface().clone();
                let tick = prediction.world().tick;
                match &mut self.cosmetic {
                    Some(terrain) => terrain.recorded(
                        reverserally_engine::recording::Material::Pages(material),
                        tick,
                    )?,
                    None => {
                        let mut terrain =
                            crate::terrain::Terrain::from_cells(material.to_vec(), 0)?;
                        terrain.recorded(
                            reverserally_engine::recording::Material::Pages(material),
                            tick,
                        )?;
                        self.cosmetic = Some(terrain);
                    }
                }
            }
            let predicted = prediction.frame();
            sim.previous.cars = prediction.previous_frame().cars;
            sim.current.cars = predicted.cars;
            self.alpha = prediction.interpolation_alpha(alpha);
        }
        if let Some(mut trace) = trace {
            trace["ms"] = json!(self.now());
            self.event(trace)?;
        }
        Ok(())
    }
    #[cfg(feature = "graphics")]
    pub fn visual_pose(
        &self,
        slot: usize,
        pose: bevy::prelude::Transform,
    ) -> bevy::prelude::Transform {
        self.correction.get(slot).map_or(pose, |c| c.apply(pose))
    }
    #[cfg(feature = "graphics")]
    pub fn predicted_scenes(
        &self,
    ) -> Option<(
        &crate::collision_scene::Scene,
        &crate::collision_scene::Scene,
    )> {
        self.prediction
            .as_ref()
            .filter(|p| p.active())
            .map(|p| p.scenes())
    }
    #[cfg(feature = "graphics")]
    pub fn predicted_particles(&self) -> Option<&crate::particles::Frame> {
        self.prediction
            .as_ref()
            .filter(|p| p.active())
            .map(|p| p.particles())
    }
    /// The predicted surface, mirrored page by page, while prediction shows.
    #[cfg(feature = "graphics")]
    pub fn displayed_surface(&self) -> Option<&crate::terrain::Terrain> {
        self.prediction
            .as_ref()
            .filter(|p| p.active())
            .and(self.cosmetic.as_ref())
    }
    #[cfg(feature = "graphics")]
    pub fn presentation_tick(&self) -> Option<u64> {
        self.prediction
            .as_ref()
            .filter(|p| p.active())
            .map(|p| p.world().tick)
    }
    #[cfg(feature = "graphics")]
    pub fn visual_scene_position(
        &self,
        entity: &crate::collision_scene::render::Moving,
        position: bevy::prelude::Vec3,
    ) -> bevy::prelude::Vec3 {
        self.scene_correction.apply(entity, position)
    }
    /// Diagnostic frame correlation, including frame cap/render time in the
    /// interval and only network/simulation work in update_us. Not a benchmark.
    #[cfg(feature = "graphics")]
    pub fn profile_start(&self) -> Option<Instant> {
        self.profile.start()
    }
    #[cfg(feature = "graphics")]
    pub fn trace_frame(
        &mut self,
        sim: &Simulation,
        elapsed: f64,
        started: Option<Instant>,
        render_fps: u32,
        resolution: [u32; 2],
    ) -> Result<()> {
        if self.phase == Phase::Racing {
            if self.frames.len() < 1_000_000 {
                self.frames.push(elapsed * 1000.);
            }
            self.frame_target = render_fps;
            self.resolution = Some(resolution);
        }
        let Some(started) = started else {
            return Ok(());
        };
        let update_us = started.elapsed().as_micros() as u64;
        if self.phase != Phase::Racing {
            return Ok(());
        }
        let predicted = self.predicted_scenes();
        let scene = predicted.map(|p| p.0).or(sim.bridge.scene.as_ref());
        let previous = predicted
            .map(|p| p.1)
            .or(sim.bridge.scene_previous.as_ref());
        let Some(slot) = self.slot() else {
            return Ok(());
        };
        let car = &sim.current.cars[slot].values;
        let mut closest = f64::INFINITY;
        let mut movement = 0f64;
        if let Some(scene) = scene {
            for pit in &scene.pits {
                for (member, position) in pit.members.iter().enumerate() {
                    let distance = (0..3)
                        .map(|i| (position[i] - car[i]).powi(2))
                        .sum::<f64>()
                        .sqrt();
                    closest = closest.min(distance);
                    if distance < 5.
                        && let Some(old) =
                            previous.and_then(|p| p.pits.iter().find(|p| p.id == pit.id))
                    {
                        movement = movement.max(
                            (0..3)
                                .map(|i| (position[i] - old.members[member][i]).powi(2))
                                .sum::<f64>()
                                .sqrt(),
                        );
                    }
                }
            }
        }
        self.event(json!({"event":"frame","ms":self.now(),"frame_interval_ms":elapsed*1000.,"update_us":update_us,"render_fps":render_fps,"authority_tick":sim.bridge.tick,"presentation_tick":self.presentation_tick().unwrap_or(sim.bridge.tick),"snapshot_age_ms":if self.host {None} else {Some(self.now().saturating_sub(self.last_display))},"nearest_crew":closest.is_finite().then_some(closest),"nearby_crew_step":movement}))
    }
    #[cfg(feature = "graphics")]
    pub fn leave(&mut self) {
        if let Some(lobby) = &self.eos_lobby {
            lobby.close();
        }
        if let Some(server) = &mut self.server {
            server.leave();
        }
        if let Some(connection) = &self.connection {
            let _ = connection.send(Packet::new(Message::Bye {
                reason: "returned to menu".into(),
            }));
        }
    }
    pub fn fail(&mut self, error: anyhow::Error) {
        if let Some(lobby) = &self.eos_lobby {
            lobby.close();
        }
        self.final_counts = self.counts();
        self.error = Some(format!("{error:#}"));
        self.status = format!("Multiplayer: {error:#} · Esc: return to menu");
        if !self.host && self.has_retained_lobby() && self.phase < Phase::Results {
            self.status.push_str("\nIf the host is still racing, rejoin with the same invitation within two minutes.");
        }
        self.connection = None;
        self.listener = None;
        self.private_host = None;
        if let Some(server) = &mut self.server {
            server.leave();
        }
        self.pending_keys = [0; 4];
        self.sent_keys = [0; 4];
        // The report exists from the failure on, even if the game is stopped
        // before the race ends; dropping the session writes it again.
        eprintln!("Multiplayer failed: {error:#}");
        let _ = self.event(json!({"event":"failed","ms":self.now(),"error":self.error}));
        self.write_report(false);
    }
    fn counts(&self) -> Option<Value> {
        use std::sync::atomic::Ordering::Relaxed;
        self.connection.as_ref().map(|c| json!({
            "counter_scope":"connection_lifetime","connection_duration_ms":c.age_ms(),"sent_bytes":c.counters.sent_bytes.load(Relaxed),
            "received_bytes":c.counters.received_bytes.load(Relaxed),
            "sent_packets":c.counters.sent_packets.load(Relaxed),
            "received_packets":c.counters.received_packets.load(Relaxed),
            "dropped_outbound_messages":c.counters.dropped_packets.load(Relaxed),
            "coalesced_snapshots":c.counters.coalesced_snapshots.load(Relaxed),
            "peak_scheduled_bytes":c.counters.peak_scheduled_bytes.load(Relaxed),
            "peak_queue_age_ms":c.counters.peak_queue_age_ms.load(Relaxed),
            "compression_us":c.counters.encode_us.load(Relaxed),
            "decompression_us":c.counters.decode_us.load(Relaxed),
            "raw_image_bytes_encoded":c.counters.raw_sent_bytes.load(Relaxed),
            "average_sent_bytes_per_second":c.counters.sent_bytes.load(Relaxed) as f64 * 1000. / c.age_ms().max(1) as f64,
            "average_received_messages_per_second":c.counters.received_packets.load(Relaxed) as f64 * 1000. / c.age_ms().max(1) as f64,
        }))
    }
}
fn sample(samples: &mut Vec<u64>, value: u64) {
    if samples.len() < 100_000 {
        samples.push(value);
    }
}
fn flush_client_control(
    terminal_tick: Option<u64>,
    result_sent: &mut bool,
    replication_reply: &mut Option<Message>,
    mut send: impl FnMut(Packet) -> Result<bool>,
) -> Result<()> {
    if let Some(tick) = terminal_tick
        && !*result_sent
    {
        *result_sent = send(Packet::new(Message::ResultsSeen { tick }))?;
        if !*result_sent {
            return Ok(());
        }
    }
    if let Some(reply) = replication_reply
        && send(Packet::new(reply.clone()))?
    {
        *replication_reply = None;
    }
    Ok(())
}

fn quantiles(values: &[u64]) -> Value {
    let mut sorted = values.to_vec();
    sorted.sort_unstable();
    if sorted.is_empty() {
        return Value::Null;
    }
    json!({"samples":sorted.len(),"median":sorted[sorted.len()/2],"p95":sorted[((sorted.len()-1) as f64 * 0.95) as usize],"p99":sorted[((sorted.len()-1) as f64 * 0.99) as usize]})
}
impl Drop for Network {
    fn drop(&mut self) {
        if let Some(lobby) = &self.eos_lobby {
            lobby.close();
        }
        if let Some(server) = &mut self.server {
            server.close();
        }
        if let Some(connection) = &mut self.connection {
            connection.close();
        }
        self.write_report(true);
    }
}

impl Network {
    /// Write the race report and flush the trace.
    fn write_report(&mut self, final_report: bool) {
        let counts = self.counts().or(self.final_counts.clone());
        let mut report = json!({"schema":3,"build":build(),"target":*reverserally_engine::release::TARGET,"host":self.host,"phase":self.phase,"results_acknowledged":self.peer_finished,"error":self.error,"duration_ms":self.now(),"configured_hz":self.hz,"outbound_impairment":self.impairment,"network":counts,"input_echo_ms":quantiles(&self.rtt),"input_echo_method":"Client send to receipt of a snapshot acknowledging that input; includes processing and snapshot scheduling, excludes display interpolation. Not physical input-to-photon latency or isolated network RTT.","update_gap_ms":quantiles(&self.gaps),"interpolation_delay_ms":2000./self.hz as f64,"underflow_frames":self.underflows,"manual_acceptance":"not assessed"});
        if let Some((clients, acknowledged)) = &self.retained_clients {
            report["clients"] = clients.clone();
            report["results_acknowledged"] = json!(acknowledged);
        } else if let Some(server) = &self.server {
            report["clients"] = server.report(self.now());
            report["results_acknowledged"] =
                json!(self.results_delivered() && server.acknowledged());
        }
        if self.host {
            // Only the host sends snapshots, so guests have nothing to skip.
            report["skipped_snapshot_sends"] = json!(self.snapshot_skips);
        } else if !self.spectating {
            report["input"] = json!({
                "commands": self.sequence, "batches": self.input_batches,
                "queue_full_frames": self.input_queue_full,
            });
        }
        report["schema"] = json!(4);
        report["race_generation"] = self
            .lobby_transfer
            .as_ref()
            .map(|t| json!(t.lock().unwrap().generation))
            .unwrap_or(json!(0));
        report["driver_slot"] = json!((!self.spectating).then_some(self.local_slot));
        report["spectating"] = json!(self.spectating);
        report["profile"] = self.profile.report();
        report["prediction"] = json!({"enabled":self.prediction.is_some(),"max_pending_ticks":self.max_pending,"history_limit_ticks":lan::prediction::MAX_PENDING,"stalled_commands":self.prediction_stalls,"corrections":self.corrections});
        report["display"] = self.display.clone();
        #[cfg(feature = "graphics")]
        {
            let mut frames = crate::benchmark::statistics(&self.frames, self.frame_target);
            frames["resolution"] = json!(self.resolution);
            frames["method"] = json!(
                "Racing frame intervals of the window, including rendering and the frame cap."
            );
            report["frames"] = frames;
        }
        report["discarded_seconds"] = json!(self.discarded_seconds);
        report["start_cancelled"] = json!(self.cancelled.as_ref().map(|(reason, _)| reason));
        report["corrections"] = if self.prediction.is_some() {
            self.measured
                .report((!self.spectating).then_some(self.local_slot))
        } else {
            json!({"method": if self.host {"The host shows the authoritative world: nothing to correct."} else {"Interpolated playback without prediction; see underflow_frames."}})
        };
        report["private_connection"] = json!(self.secured);
        report["transport"] = json!(
            "TCP baseline; acknowledged sparse XOR deltas, initial/recovery full images, latest pending snapshot"
        );
        report["replication"] = json!({"keyframes":self.keyframes,"deltas":self.deltas,"resync_requests":self.resyncs,"history_images":lan::replication::HISTORY,"history_max_bytes":lan::replication::HISTORY_BYTES,"sender_regular_max_bytes":lan::replication::RETAINED_BYTES,"max_image_bytes":lan::replication::MAX_IMAGE,"keyframe_policy":"initial_or_recovery","resync_timeout_ms":2000,"snapshot_window":lan::replication::WINDOW,"recovery_slots":1,"ack_timeout_ms":lan::replication::ACK_TIMEOUT_MS});
        if self.eos {
            report["transport"] = json!(
                "EOS direct with relay fallback; reliable ordered fragments; acknowledged sparse XOR deltas and latest pending snapshot"
            );
            report["eos"] = self
                .eos_status
                .as_ref()
                .map(|s| json!(s.lock().unwrap().diagnostics))
                .unwrap_or(Value::Null);
        }
        if self.local_test_clients {
            report["transport"] =
                json!("Mixed test: one EOS guest and two loopback TCP guests; see clients.peers");
        }
        if self.prediction.is_some() {
            report["interpolation_delay_ms"] = json!(0);
        }
        if let Err(error) = self.trace.write_report(&mut report, final_report) {
            eprintln!("Cannot retain multiplayer report: {error:#}");
        }
    }
}

fn host_assets(launch: &reverserally_engine::session::Launch) -> Result<Vec<Asset>> {
    let mut result = vec![Asset {
        kind: "tracks".into(),
        name: launch.track.name.clone(),
        sha256: launch.metadata.source.track_sha256.clone(),
        reversed: launch.metadata.launch_options.reverse_track,
    }];
    for row in &launch.metadata.roster {
        let hash = assets::sha256(&row.definition);
        if !result.iter().any(|a| a.sha256 == hash) {
            result.push(Asset {
                kind: "cars".into(),
                name: row.car_name.clone(),
                sha256: hash,
                reversed: false,
            });
        }
    }
    Ok(result)
}
pub fn find_asset(
    paths: &[PathBuf],
    expected: &Asset,
    progress: &lan::private::Progress,
) -> Result<PathBuf> {
    locate_asset(paths, expected, progress)?.with_context(|| {
        format!(
            "Missing or incompatible {} asset: {} ({})",
            expected.kind, expected.name, expected.sha256
        )
    })
}

fn locate_asset(
    paths: &[PathBuf],
    expected: &Asset,
    progress: &lan::private::Progress,
) -> Result<Option<PathBuf>> {
    let max = lan::sharing::limit(expected)?;
    let extension = if expected.kind == "tracks" {
        "trk"
    } else {
        "car"
    };
    let mut pending = paths.to_vec();
    let mut visited = 0;
    while let Some(path) = pending.pop() {
        progress.check()?;
        visited += 1;
        ensure!(visited <= 100_000, "LAN asset inventory limit exceeded");
        let Ok(metadata) = fs::symlink_metadata(&path) else {
            continue;
        };
        if metadata.file_type().is_symlink() {
            continue;
        }
        if metadata.is_dir() {
            for item in fs::read_dir(path)? {
                progress.check()?;
                ensure!(
                    pending.len() + visited < 100_000,
                    "LAN asset inventory limit exceeded"
                );
                pending.push(item?.path());
            }
        } else if path.extension().is_some_and(|e| {
            e.to_string_lossy().eq_ignore_ascii_case(extension)
                || (extension == "trk" && e.to_string_lossy().eq_ignore_ascii_case("track"))
        }) && metadata.len() <= max as u64
            && lan::matches_asset(&assets::records::read_bounded(&path, max)?, expected)
                .unwrap_or(false)
        {
            return Ok(Some(path));
        }
    }
    Ok(None)
}

pub fn asset_roots(args: &Args) -> Result<Vec<PathBuf>> {
    let mut roots = vec![
        reverserally_engine::paths::data_directory(args.data_dir.as_deref())?.join("assets"),
        args.cars_dir.clone(),
        args.tracks_dir.clone(),
    ];
    roots.extend(args.asset_root.clone());
    roots.extend(args.car.clone());
    roots.extend(args.track.clone());
    roots.extend(args.additional_cars_dirs.clone());
    roots.extend(args.additional_tracks_dirs.clone());
    Ok(roots)
}

#[cfg(feature = "graphics")]
pub fn shared_assets(args: &Args, expected: &[Asset]) -> Result<Arc<lan::sharing::Catalog>> {
    let mut roots = asset_roots(args)?;
    if let Some(path) = &args.roster {
        let (_, rows) = assets::launch::roster_file(path, args.asset_root.as_deref(), 0)?;
        roots.extend(rows.iter().map(|r| PathBuf::from(&r.car)));
    }
    let progress = args.join_progress.clone().unwrap_or_default();
    load_shared_assets(&roots, expected, &progress)
}

fn load_shared_assets(
    roots: &[PathBuf],
    expected: &[Asset],
    progress: &lan::private::Progress,
) -> Result<Arc<lan::sharing::Catalog>> {
    let files = expected
        .iter()
        .map(|asset| Ok((asset.clone(), find_asset(roots, asset, progress)?)))
        .collect::<Result<Vec<_>>>()?;
    lan::sharing::Catalog::load(files)
}

pub fn acquire_asset(
    roots: &[PathBuf],
    asset: &Asset,
    client: &lan::sharing::Client,
    directory: &Path,
    progress: &lan::private::Progress,
) -> Result<PathBuf> {
    match locate_asset(roots, asset, progress)? {
        Some(path) => Ok(path),
        None => {
            eprintln!("Downloading {} from host: {}", asset.kind, asset.name);
            client.download(asset, directory, progress)
        }
    }
}

pub fn join(args: &Args) -> Result<Simulation> {
    args.prepare_screenshots()?;
    let progress = args.join_progress.clone().unwrap_or_default();
    let directory = reverserally_engine::paths::data_directory(args.data_dir.as_deref())?;
    let reports = lan::report::Directory::create(args.mp_report.as_deref(), &directory, false)?;
    let retained = args
        .lobby_transfer
        .as_ref()
        .and_then(|t| t.lock().unwrap().guest.take());
    let connection = if let Some(connection) = retained {
        connection
    } else if args.eos_join.is_some() {
        eprintln!("Joining EOS race…");
        Connection::eos(args.eos_options(reports.path())?)?
    } else {
        let endpoint = args.lan_join.as_ref().context("Missing host address")?;
        eprintln!("Joining {}…", endpoint.address);
        private::connect(endpoint, &progress, impairment(args, false)?)?
    };
    {
        ensure!(
            connection.send(Packet::new(Message::Hello {
                protocol: lan::PROTOCOL.into(),
                build: build()
            }))?,
            "Cannot send hello"
        );
    }
    let started = Instant::now();
    let mut hello_at = Instant::now();
    let (
        presentation,
        mut metadata,
        schema,
        expected,
        hz,
        initial_image,
        checkpoint,
        driver,
        phase,
        revision,
    ) = loop {
        reverserally_net::eos::tick_main_thread();
        progress.check()?;
        if hello_at.elapsed() >= Duration::from_millis(500)
            && connection.send(Packet::new(Message::Hello {
                protocol: lan::PROTOCOL.into(),
                build: build(),
            }))?
        {
            hello_at = Instant::now();
        }
        ensure!(
            started.elapsed() < Duration::from_secs(if args.eos_join.is_some() { 90 } else { 15 }),
            "Timed out waiting for LAN admission"
        );
        if let Some(packet) = connection.receive()? {
            match packet.message {
                Message::Welcome {
                    phase,
                    revision,
                    driver,
                    checkpoint,
                    launch,
                    metadata,
                    schema,
                    assets,
                    hz,
                } => {
                    break (
                        launch,
                        metadata,
                        schema,
                        assets,
                        hz,
                        packet.image,
                        checkpoint,
                        driver,
                        phase,
                        revision,
                    );
                }
                Message::Bye { reason } => anyhow::bail!("Host rejected connection: {reason}"),
                _ => anyhow::bail!("Expected LAN welcome"),
            }
        }
        std::thread::sleep(Duration::from_millis(5));
    };
    let mut presentation = presentation.context("Missing host launch")?;
    let mut roots = asset_roots(args)?;
    if let Some(transfer) = &args.lobby_transfer {
        ensure!(
            reverserally_net::eos::roster::same_assets(&transfer.lock().unwrap().assets, &expected),
            "Host changed assets after lobby readiness"
        );
    }
    lan::sharing::validate_manifest(&expected)?;
    progress.set(3);
    for asset in &expected {
        let local = acquire_asset(
            &roots,
            asset,
            &connection.assets.client(connection.generation()),
            &directory,
            &progress,
        )?;
        if asset.kind == "tracks" {
            presentation.launch.track.source = local.to_string_lossy().into_owned();
        }
        // Cars usually share a pack. The search takes the last root first,
        // so later cars try this file before walking every collection again.
        if !roots.contains(&local) {
            roots.push(local);
        }
    }
    let roster = presentation.launch.metadata.roster.clone();
    ensure!(
        (1..=lan::CAR_LIMIT).contains(&roster.len()),
        "Invalid multiplayer roster"
    );
    metadata["recording"] = json!("off");
    metadata["mode"] = json!("lan-client");
    // The host supplies race metadata, never this machine's presentation cap.
    metadata["render_fps"] = json!(args.render_fps);
    metadata["vsync"] = json!(args.vsync);
    metadata["statistics_untracked"] = json!(true);
    for key in ["lap_database_path", "profile_directory", "settings_file"] {
        metadata
            .as_object_mut()
            .context("Invalid metadata")?
            .remove(key);
    }
    metadata["replay_directory"] = json!(directory.join("replays"));
    let mut net = Network::new(args, false, Schema::parse(&schema)?, &roster, reports)?;
    // A start that fails after this point still writes its reason to the report.
    let admit = |net: &mut Network| -> Result<Simulation> {
        ensure!(
            (10..=50).contains(&hz) && !initial_image.is_empty(),
            "Invalid LAN snapshot configuration"
        );
        let session = reverserally_engine::session::Session::from_peer_checkpoint(
            *checkpoint.context("Missing admission checkpoint")?,
        )?;
        let initial = session.initial_state()?;
        ensure!(
            session.world.extended_starting_grid,
            "Multiplayer requires extended starting grid"
        );
        let (state, admission) = lan::state::State::admit(&session.world, &initial_image)?;
        let admission = Arc::new(admission);
        let race = state.race(admission.state())?.to_vec();
        let has_race =
            reverserally_engine::recording::decode_typed::<Option<NetworkSnapshot>>(&race)?
                .is_some();
        net.spectating = driver.is_none();
        if let Some(driver) = &driver {
            net.local_slot = lan::ownership::slot(&session.world.ids, driver)?;
            ensure!(
                session.world.skills[net.local_slot].is_none(),
                "Assigned driver is AI-owned"
            );
        } else {
            ensure!(
                args.lobby_transfer.is_some(),
                "Spectating requires a retained lobby"
            );
        }
        net.event(json!({"event":"assignment","driver":driver,"slot":(!net.spectating).then_some(net.local_slot)}))?;
        net.paused = !net.spectating && session.world.takeover.0[net.local_slot].mode == 2;
        net.was_paused = net.paused;
        let initial_shown = Shown {
            tick: session.world.tick,
            expanded: Arc::new(state.expand(&admission)?),
            image: admission.clone(),
        };
        net.snapshots.admit(admission);
        net.dynamic_state = Some(state);
        let baseline_tick = session.world.tick;
        ensure!(
            phase >= Phase::Ready && revision > 0,
            "Invalid admission phase"
        );
        if !net.spectating
            && (args.lan_predict
                || args.lan_bot
                || args.eos_join.is_some()
                || args.lan_join.as_ref().is_some_and(|e| e.secret.is_some()))
        {
            net.prediction = Some(if has_race {
                lan::prediction::Prediction::with_race(
                    session,
                    net.local_slot,
                    &race,
                    prediction::restore,
                )?
            } else {
                lan::prediction::Prediction::new(session, net.local_slot)?
            });
        }
        net.hz = u64::from(hz);
        net.eos_status = connection.eos_status.clone();
        if let Some(status) = &net.eos_status {
            status.lock().unwrap().race_completed = false;
        }
        net.connection = Some(connection);
        net.phase = phase;
        net.announced_phase = phase;
        // The ordered event following Welcome confirms this admission revision.
        net.phase_revision = revision - 1;
        net.accepted_tick = baseline_tick;
        net.script_tick = baseline_tick;
        net.display_tick = baseline_tick as f64;
        net.buffered.push_back(initial_shown);
        net.event(json!({"event":"assets","assets":expected}))?;
        let lan::Presentation { launch, payload } = *presentation;
        let (bridge, launch) = Bridge::recorded(launch, payload, initial)?;
        let mut sim = Simulation::new(
            bridge,
            launch,
            &directory.join("lan/client"),
            metadata,
            None,
            None,
        )?;
        net.display(&mut sim, 0.)?;
        sim.previous = sim.current;
        Ok(sim)
    };
    let mut sim = match admit(&mut net) {
        Ok(sim) => sim,
        Err(error) => {
            net.error = Some(format!("{error:#}"));
            return Err(error);
        }
    };
    sim.network = Some(Box::new(net));
    progress.check()?;
    eprintln!("LAN assets verified; driver loaded");
    Ok(sim)
}

pub fn host_options(args: &Args, options: &mut Value, directory: &Path) -> Result<()> {
    // Host admission replaces profile identities/controllers with network slots.
    // Allocate once against that final roster, rather than the offline menu draft.
    options["ai_skill_assignment"] = Value::Null;
    // Multiplayer always uses independent pit services. Do not change the
    // player's saved offline preference when preparing this race.
    options["extended_starting_grid"] = json!(true);
    options["network_controllers"] = json!(true);
    // Lapped cars never block or wreck a multiplayer race.
    options["blue_flags"] = json!(true);
    ensure!(
        args.scenario.is_none()
            && args.resume_checkpoint.is_none()
            && args.qualifying.is_none()
            && !args.hotlap
            && args.benchmark.is_none(),
        "LAN supports a fresh single race only"
    );
    let mut roster = if let Some(path) = &args.roster {
        serde_json::from_slice::<Value>(&assets::records::read_bounded(path, 1024 * 1024)?)?
    } else {
        json!([{"car":args.car,"car_index":args.car_index,"car_name":args.car_name,"name":"Host","primary_color":"FF6E1A"},{"car":args.car,"car_index":args.car_index,"car_name":args.car_name,"name":"Guest","primary_color":"37B5FF"}])
    };
    let rows = roster
        .as_array_mut()
        .context("LAN roster must be an array")?;
    ensure!(
        (1..=lan::CAR_LIMIT).contains(&rows.len()),
        "Multiplayer requires one to {} selected drivers",
        lan::CAR_LIMIT
    );
    let base = args
        .roster
        .as_ref()
        .and_then(|p| p.parent())
        .unwrap_or(Path::new("."));
    for (i, row) in rows.iter_mut().enumerate() {
        if let Some(transfer) = &args.lobby_transfer {
            let transfer = transfer.lock().unwrap();
            let setup = transfer
                .setup
                .as_ref()
                .context("Missing approved lobby setup")?;
            let driver = setup
                .drivers
                .get(i)
                .context("Lobby roster changed after readiness")?;
            ensure!(
                driver.member.is_none() || driver.profile.is_some(),
                "Missing multiplayer driver profile"
            );
            row.as_object_mut()
                .context("Invalid LAN driver")?
                .remove("car_name");
            row["car_index"] = json!(driver.car_index);
            if let Some(profile) = &driver.profile {
                row["name"] = json!(profile.name);
                row["short_name"] = json!(profile.short_name);
                row["primary_color"] = json!(profile.primary_color);
                row["secondary_color"] = json!(profile.secondary_color);
                let map = row.as_object_mut().context("Invalid LAN driver")?;
                match profile.helmet_color {
                    Some(helmet) => map.insert("helmet_color".into(), json!(helmet)),
                    None => map.remove("helmet_color"),
                };
            }
        }
        if let Some(car) = row["car"].as_str()
            && !car.starts_with("${")
        {
            row["car"] = json!(std::path::absolute(base.join(car))?);
        }
        row["controller"] = json!("human");
        row["input_slot"] = json!(i);
        let map = row.as_object_mut().context("Invalid LAN driver")?;
        map.remove("skill");
        // Car looks are a local choice; network rosters keep the viewer's options.
        for key in [
            "profile_id",
            "statistics_epoch",
            "recovery_binding",
            "car_style",
        ] {
            map.remove(key);
        }
        map.retain(|_, v| !v.is_null());
    }
    if let Some(transfer) = &args.lobby_transfer {
        let transfer = transfer.lock().unwrap();
        let setup = transfer
            .setup
            .as_ref()
            .context("Missing approved lobby setup")?;
        setup.validate()?;
        ensure!(
            setup.starting
                && setup.revision == transfer.generation
                && rows.len() == setup.drivers.len(),
            "Lobby roster changed after readiness"
        );
        if let Some(series) = &setup.series {
            for (slot, driver) in series.starting_grid(&setup.drivers).into_iter().enumerate() {
                rows[driver]["grid_slot"] = json!(slot);
            }
        }
        let path = rows[0]["car"].as_str().context("Missing car pack")?;
        ensure!(
            rows.iter().all(|r| r["car"].as_str() == Some(path)),
            "All multiplayer slots must use cars from the same .car file"
        );
        let pack = setup
            .assets
            .iter()
            .find(|a| a.kind == "car-packs")
            .context("Missing approved car pack")?;
        ensure!(
            lan::matches_asset(
                &assets::records::read_bounded(Path::new(path), assets::car::MAX_PACK_BYTES)?,
                pack
            )?,
            "Car pack changed after lobby readiness"
        );
    }
    let path = directory.join("lan").join(format!(
        "roster-{}.json",
        reverserally_engine::profiles::new_id()
    ));
    fs::create_dir_all(path.parent().unwrap())?;
    fs::write(&path, serde_json::to_vec(&roster)?)?;
    options["roster"] = json!(path);
    Ok(())
}

impl Network {
    fn bot_controls(&mut self, sim: &Simulation) -> Result<Controls> {
        // Bots represent human drivers: throttle held before lights-out incurs
        // the normal start penalty. Begin deciding only once racing starts.
        if self.phase != Phase::Racing {
            return Ok([0; 4]);
        }
        let world = if let Some(prediction) = self.prediction.as_ref().filter(|p| p.active()) {
            prediction.world()
        } else if self.host {
            sim.bridge.world()?
        } else {
            // A guest never drives from the parked admission world.
            return Ok([0; 4]);
        };
        let race = sim.race.as_ref().context("Test bot requires a race")?;
        if self.bot_driver.is_none() {
            self.bot_driver = Some(bot::Driver::new(
                world,
                self.local_slot,
                self.bot_skill,
                race.racers[self.local_slot].target_laps,
            )?);
        }
        self.bot_driver
            .as_mut()
            .unwrap()
            .controls(world, &race.ai_context_typed(world.tick))
    }
}

pub fn headless(mut sim: Simulation) -> Result<()> {
    let mut previous = Instant::now();
    let result = (|| -> Result<()> {
        loop {
            let now = Instant::now();
            let elapsed = now.duration_since(previous).as_secs_f64();
            previous = now;
            let mut net = sim.network.take().context("Missing LAN endpoint")?;
            let step = net.update(&mut sim, elapsed, [0; 4], true);
            let done = net.phase == Phase::Results && net.peer_finished;
            if let Err(error) = step {
                net.fail(error);
                let message = net.error.clone().unwrap();
                sim.network = Some(net);
                anyhow::bail!("{message}");
            }
            sim.network = Some(net);
            if done {
                break;
            }
            std::thread::sleep(Duration::from_millis(2));
        }
        Ok(())
    })();
    if !sim.finished {
        sim.finish(
            if result.is_ok() {
                "completed"
            } else {
                "failed"
            },
            result.as_ref().err().map(|e| format!("{e:#}")),
        )?;
    }
    result
}

#[cfg(test)]
mod result_tests {
    use super::*;

    #[test]
    fn terminal_receipt_retries_after_backpressure_without_another_snapshot() -> Result<()> {
        use std::sync::mpsc::{TryRecvError, TrySendError, sync_channel};
        let (queue, wire) = sync_channel(1);
        let send = |packet| match queue.try_send(packet) {
            Ok(()) => Ok(true),
            Err(TrySendError::Full(_)) => Ok(false),
            Err(TrySendError::Disconnected(_)) => anyhow::bail!("Test receiver disappeared"),
        };
        let mut sent = false;
        let mut reply = None;
        // Entering Results alone cannot acknowledge an unrestored terminal image.
        flush_client_control(None, &mut sent, &mut reply, send)?;
        assert!(matches!(wire.try_recv(), Err(TryRecvError::Empty)));
        queue.send(Packet::new(Message::Input {
            first: lan::Input {
                sequence: 1,
                observed_tick: 79,
                keys: [1, 0, 0, 0],
                presses: [lan::Press::default(); 4],
                active: true,
                paused: false,
                ready: true,
                sent_ms: 10,
            },
            following: vec![],
        }))?;
        reply = Some(Message::SnapshotAck { sequence: 9 });
        flush_client_control(Some(80), &mut sent, &mut reply, send)?;
        assert!(!sent);
        assert!(reply.is_some());
        assert!(matches!(wire.try_recv()?.message, Message::Input { .. }));
        // No new snapshot or changed reply is supplied when the queue frees up.
        flush_client_control(Some(80), &mut sent, &mut reply, send)?;
        assert!(sent);
        assert!(
            reply.is_some(),
            "Terminal receipt must take the first free slot"
        );
        assert!(matches!(
            wire.try_recv()?.message,
            Message::ResultsSeen { tick: 80 }
        ));
        flush_client_control(Some(80), &mut sent, &mut reply, send)?;
        assert!(reply.is_none());
        assert!(matches!(
            wire.try_recv()?.message,
            Message::SnapshotAck { sequence: 9 }
        ));
        flush_client_control(Some(80), &mut sent, &mut reply, send)?;
        assert!(
            matches!(wire.try_recv(), Err(TryRecvError::Empty)),
            "Receipt was sent twice"
        );
        Ok(())
    }
}
