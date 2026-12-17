//! Development-only EOS connectivity and bounded snapshot-transfer probe.
#[path = "../eos_probe/discovery_smoke.rs"]
mod discovery_smoke;
#[path = "../eos_probe/exchange.rs"]
mod exchange;
use reverserally_game::eos_sdk as sdk;

use anyhow::{Context, Result, ensure};
use clap::{Parser, Subcommand};
use std::{
    io::{Read, Write},
    path::PathBuf,
    sync::mpsc,
    time::{Duration, Instant},
};

#[derive(Parser)]
#[command(about = "EOS connection prototype; does not launch a race")]
struct Args {
    #[command(subcommand)]
    command: Command,
    /// New JSON evidence file. Existing files are never overwritten.
    #[arg(long, global = true)]
    report: Option<PathBuf>,
}
#[derive(Subcommand)]
enum Command {
    /// Search real public lobbies without joining; report no invitations or user IDs.
    Discover(discovery_smoke::Args),
    /// Check the game's main-thread EOS service, invitation publication and cleanup.
    HostSmoke {
        /// Retain detailed SDK P2P text in the connection attempt directory.
        #[arg(long)]
        p2p_log: bool,
        /// Create/destroy a four-member private lobby instead of a one-peer socket.
        #[arg(long)]
        lobby: bool,
        /// Advertise the smoke lobby for a separate discovery process.
        #[arg(long, requires = "lobby")]
        public: bool,
        /// Keep the verified lobby alive while a separate process searches it.
        #[arg(long, default_value_t = 0, value_parser = clap::value_parser!(u64).range(0..=300))]
        hold_seconds: u64,
        /// Create and close fresh sessions in one process to check SDK reuse.
        #[arg(long, default_value_t = 1, value_parser = clap::value_parser!(u8).range(1..=10))]
        rounds: u8,
        #[arg(long)]
        sdk_library: PathBuf,
        #[arg(long)]
        config: PathBuf,
        #[arg(long, default_value = ".eos/cache")]
        cache: PathBuf,
    },
    /// Exercise the real framing/handshake in memory; no SDK or network is used.
    Offline {
        #[arg(long, default_value_t = 262144, value_parser = clap::value_parser!(u32).range(1..=8388608))]
        bytes: u32,
    },
    /// Log in with device identity and exchange a snapshot with another probe.
    Live {
        /// Absolute path to the trusted EOS SDK DLL/dylib/so downloaded from Epic.
        #[arg(long)]
        sdk_library: PathBuf,
        /// Local JSON configuration; see docs/eos-config.example.json. Never pass secrets as flags.
        #[arg(long)]
        config: PathBuf,
        #[arg(long, default_value = ".eos/cache")]
        cache: PathBuf,
        /// Force Epic relay and require a relay connection event for success.
        #[arg(long)]
        force_relay: bool,
        /// Fresh local SDK P2P log file; bounded and separate from shareable reports.
        #[arg(long)]
        p2p_log: Option<PathBuf>,
        /// Fresh JSONL callback timeline, including raw connection-type codes.
        #[arg(long)]
        connection_log: Option<PathBuf>,
        /// Fixed diagnostic UDP port, without fallback ports; no router changes.
        #[arg(long, value_parser = clap::value_parser!(u16).range(1024..))]
        local_port: Option<u16>,
        /// Remote Product User ID. If absent, paste it after login.
        #[arg(long)]
        peer: Option<String>,
        /// Optional binary payload, 1 byte to 8 MiB; otherwise synthetic 256 KiB.
        #[arg(long)]
        payload: Option<PathBuf>,
        /// Includes login, manual peer exchange, transfer and acknowledgement.
        #[arg(long, default_value_t = 180, value_parser = clap::value_parser!(u64).range(10..=600))]
        timeout_seconds: u64,
    },
}
fn host_smoke(
    library: PathBuf,
    config: PathBuf,
    cache: PathBuf,
    lobby: bool,
    p2p_log: bool,
    public: bool,
    hold_seconds: u64,
) -> Result<serde_json::Value> {
    use reverserally_game::{eos, lan::transport::Connection};
    let path = std::env::current_dir()?.join(".eos").join(format!(
        "smoke-{}.txt",
        reverserally_game::profiles::new_id()
    ));
    let options = eos::Options {
        public_lobby: public,
        discovery: None,
        diagnostics_root: std::env::current_dir()?.join(".eos"),
        library,
        config: Some(config),
        cache,
        p2p_log,
        invitation: None,
        invite_out: Some(path.clone()),
    };
    if lobby {
        let host = eos::lobby::Host::open(options, 4)?;
        let status = host.status.clone();
        {
            use eos::roster::{Driver, Setup};
            let mut status = status.lock().unwrap();
            status.lobby_control.enabled = true;
            status.lobby_control.setup = Some(Setup {
                version: 4,
                revision: 1,
                build: "metadata-smoke".into(),
                track: "Smoke track".into(),
                rules: "6 laps".into(),
                starting: false,
                editing: false,
                reconnecting: Vec::new(),
                series: None,
                assets: ["tracks", "car-packs"]
                    .map(|kind| reverserally_game::lan::Asset {
                        kind: kind.into(),
                        name: kind.into(),
                        sha256: "a".repeat(64),
                        reversed: false,
                    })
                    .into(),
                cars: vec![eos::roster::Car {
                    name: "Car".into(),
                    index: 0,
                    sha256: "b".repeat(64),
                }],
                drivers: (0..2)
                    .map(|i| Driver {
                        id: format!("driver-{i}"),
                        name: format!("Driver {i}"),
                        car: "Car".into(),
                        member: None,
                        profile: None,
                        car_index: 0,
                        primary_color: [255, 110, 26],
                        secondary_color: [230, 235, 240],
                        helmet_color: None,
                    })
                    .collect(),
            });
        }
        let started = Instant::now();
        loop {
            eos::tick_main_thread();
            host.check()?;
            let mut snapshot = status.lock().unwrap();
            if let Some(error) = &snapshot.lobby_control.error {
                anyhow::bail!("{error}");
            }
            if let Some(invite) = snapshot.invitation.as_ref() {
                ensure!(
                    invite.parse::<eos::Invitation>()?.lobby.is_some(),
                    "Missing lobby invitation"
                );
                let control = &mut snapshot.lobby_control;
                if let Some(setup) = &control.view.setup {
                    ensure!(
                        setup.build == "metadata-smoke",
                        "Lobby setup round trip changed content"
                    );
                    if setup.revision == 1 {
                        control.member = Some(eos::roster::Member {
                            connection: 1,
                            revision: 1,
                            build: setup.build.clone(),
                            ready: true,
                            error: String::new(),
                            profile: Some(
                                (&reverserally_game::profiles::multiplayer::draft()).into(),
                            ),
                            car: None,
                        });
                        if control
                            .view
                            .states
                            .get(&control.view.local)
                            .is_some_and(|m| m.ready)
                        {
                            control.setup.as_mut().unwrap().revision = 2;
                        }
                    } else if setup.revision == 2 {
                        ensure!(
                            control
                                .view
                                .states
                                .get(&control.view.local)
                                .is_some_and(|m| m.revision == 1),
                            "Readiness revision changed without member consent"
                        );
                        break;
                    }
                }
            }
            drop(snapshot);
            ensure!(
                started.elapsed() < Duration::from_secs(60),
                "Private lobby smoke test timed out"
            );
            std::thread::sleep(Duration::from_millis(5));
        }
        eprintln!("Smoke lobby published; holding for {hold_seconds} seconds");
        let hold = Instant::now();
        while hold.elapsed() < Duration::from_secs(hold_seconds) {
            eos::tick_main_thread();
            host.check()?;
            sdk::wait_for_events();
        }
        drop(host);
        let closing = Instant::now();
        loop {
            eos::tick_main_thread();
            if status
                .lock()
                .unwrap()
                .diagnostics
                .lobby
                .as_ref()
                .is_some_and(|l| l.cleanup_result.is_some())
            {
                break;
            }
            ensure!(
                closing.elapsed() < Duration::from_secs(5),
                "Private lobby cleanup timed out"
            );
            sdk::wait_for_events();
        }
        ensure!(!path.exists(), "Private lobby invitation was not removed");
        let diagnostics = status.lock().unwrap().diagnostics.clone();
        ensure!(
            diagnostics
                .lobby
                .as_ref()
                .is_some_and(|l| l.cleanup_result == Some(0)),
            "EOS lobby destruction was not confirmed"
        );
        return Ok(
            serde_json::json!({"mode":"eos-lobby-smoke","public":public,"status":"passed","diagnostics":diagnostics}),
        );
    }
    let mut connection = Connection::eos(options)?;
    let started = Instant::now();
    let diagnostics = loop {
        eos::tick_main_thread();
        ensure!(
            connection.receive()?.is_none(),
            "Unexpected smoke-test peer"
        );
        let status = connection
            .eos_status
            .as_ref()
            .unwrap()
            .lock()
            .unwrap()
            .clone();
        if let Some(invitation) = status.invitation {
            let _: eos::Invitation = invitation.parse()?;
            ensure!(
                std::fs::read_to_string(&path)? == invitation,
                "Invitation output differs"
            );
            ensure!(
                status.diagnostics.phase == "awaiting_peer" && status.diagnostics.established == 0,
                "Smoke test unexpectedly connected"
            );
            break status.diagnostics;
        }
        ensure!(
            started.elapsed() < Duration::from_secs(30),
            "EOS host smoke login timed out"
        );
        std::thread::sleep(Duration::from_millis(5));
    };
    connection.close();
    // Close may finish the codec worker before its queued SDK cleanup is ticked.
    eos::tick_main_thread();
    ensure!(!path.exists(), "EOS invitation was not cleaned up");
    Ok(serde_json::json!({"mode":"eos-host-smoke","status":"passed","diagnostics":diagnostics}))
}
fn live(command: Command, diagnostics: &mut Option<sdk::Diagnostics>) -> Result<exchange::Report> {
    let Command::Live {
        sdk_library,
        config,
        cache,
        force_relay,
        p2p_log,
        connection_log,
        local_port,
        peer,
        payload,
        timeout_seconds,
    } = command
    else {
        unreachable!()
    };
    let new_file =
        |path: PathBuf| std::fs::File::create_new(path).context("Create new probe diagnostic file");
    let p2p_log = p2p_log.map(new_file).transpose()?;
    let connection_log = connection_log.map(new_file).transpose()?;
    let image = if let Some(path) = payload {
        let mut bytes = Vec::new();
        std::fs::File::open(path)?
            .take(8 * 1024 * 1024 + 1)
            .read_to_end(&mut bytes)?;
        bytes
    } else {
        exchange::payload(256 * 1024, 173)
    };
    let mut exchange = exchange::Exchange::new(image)?;
    let config = sdk::Config::read(&config)?;
    let mut client = sdk::Client::open(&sdk_library, config, &cache, force_relay)?;
    if let Some(file) = connection_log {
        client.retain_timeline(file);
    }
    if let Some(file) = p2p_log {
        client.retain_p2p_log(file)?;
    }
    if let Some(port) = local_port {
        client.probe_port(port)?;
    }
    let sdk_version = client.version();
    eprintln!(
        "EOS SDK {sdk_version}; relay policy: {}",
        if force_relay { "force" } else { "allow" }
    );
    let started = Instant::now();
    let mut paired = false;
    let mut announced = false;
    let mut peer = peer;
    let mut input = None;
    let mut network = None;
    let mut finished = None;
    let mut last_progress = Instant::now();
    let result = (|| loop {
        ensure!(
            started.elapsed() < Duration::from_secs(timeout_seconds),
            "EOS probe timed out before verified completion"
        );
        client.tick()?;
        if last_progress.elapsed() >= Duration::from_secs(10) {
            eprintln!(
                "EOS progress: {}",
                serde_json::to_string(&client.diagnostics())?
            );
            last_progress = Instant::now();
        }
        if !announced && let Some(id) = client.local_id()? {
            eprintln!("Your Product User ID: {id}");
            announced = true;
            if peer.is_none() {
                eprintln!("Paste the other probe's Product User ID and press Enter:");
                let (tx, rx) = mpsc::sync_channel(1);
                // Reading the terminal must not block EOS ticking. On process exit
                // this optional blocked stdin thread is terminated by the OS.
                std::thread::spawn(move || {
                    let mut line = String::new();
                    let result = std::io::BufRead::read_line(
                        &mut std::io::stdin().lock().take(129),
                        &mut line,
                    );
                    let _ = tx.send(result.map(|_| line));
                });
                input = Some(rx);
            }
        }
        if let Some(rx) = &input
            && let Ok(result) = rx.try_recv()
        {
            peer = Some(result?.trim().to_owned());
            input = None;
        }
        if announced
            && !paired
            && let Some(id) = peer.take()
        {
            client.set_peer(id.trim())?;
            paired = true;
            eprintln!("Connecting to selected peer...");
        }
        if paired {
            if client.network() != network {
                network = client.network();
                eprintln!("Connection path: {}", network.unwrap_or("pending"));
            }
            // Bounded work per iteration and bounded EOS queues keep large
            // messages from starving Tick or filling an unbounded send queue.
            for _ in 0..32 {
                let Some((channel, bytes)) = exchange.outgoing()? else {
                    break;
                };
                if !client.send(channel, &bytes)? {
                    break;
                }
                exchange.sent();
            }
            for _ in 0..64 {
                let Some((channel, bytes)) = client.receive()? else {
                    break;
                };
                exchange.receive(channel, &bytes, started.elapsed().as_millis() as u64)?;
            }
            exchange.check_timeout(started.elapsed().as_millis() as u64)?;
            if exchange.complete() && client.network().is_some() && client.outgoing_empty()? {
                ensure!(
                    !force_relay || client.network() == Some("relay"),
                    "Forced-relay probe did not report a relay connection"
                );
                // Tick briefly after mutual application acknowledgements so the
                // final reliable control packet can drain before platform release.
                if finished.get_or_insert_with(Instant::now).elapsed() >= Duration::from_secs(2) {
                    let mut report = exchange.report()?;
                    report.mode = "live-eos";
                    report.sdk_version = Some(sdk_version);
                    report.network = client.network().map(str::to_owned);
                    report.force_relay = force_relay;
                    return Ok(report);
                }
            }
        }
        sdk::wait_for_events();
    })();
    // Capture evidence before Drop closes the connection and releases the SDK,
    // including every early error and timeout from the live loop.
    *diagnostics = Some(client.diagnostics());
    result
}
fn main() -> Result<()> {
    let args = Args::parse();
    let _main = reverserally_game::eos::initialize_main_thread();
    // Reserve the evidence filename before networking; refuse accidental overwrite.
    let mut report_file = args
        .report
        .map(|path| {
            std::fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(path)
        })
        .transpose()
        .context("Create new report file")?;
    let mut diagnostics = None;
    let result = match args.command {
        Command::Discover(args) => discovery_smoke::run(args),
        Command::Offline { bytes } => {
            exchange::offline(bytes as usize).and_then(|r| Ok(serde_json::to_value(r)?))
        }
        Command::HostSmoke {
            lobby,
            rounds,
            sdk_library,
            config,
            cache,
            p2p_log,
            public,
            hold_seconds,
        } => (|| -> Result<serde_json::Value> {
            let mut reports = Vec::new();
            for _ in 0..rounds {
                reports.push(host_smoke(
                    sdk_library.clone(),
                    config.clone(),
                    cache.clone(),
                    lobby,
                    p2p_log,
                    public,
                    hold_seconds,
                )?);
            }
            if rounds == 1 {
                Ok(reports.pop().unwrap())
            } else {
                Ok(serde_json::json!({"status":"passed", "rounds": reports}))
            }
        })(),
        command => live(command, &mut diagnostics).and_then(|r| Ok(serde_json::to_value(r)?)),
    };
    let mut value = match &result {
        Ok(report) => report.clone(),
        Err(error) => serde_json::json!({ "status": "failed", "error": format!("{error:#}") }),
    };
    if let Some(diagnostics) = diagnostics {
        value["diagnostics"] = serde_json::to_value(diagnostics)?;
    }
    let bytes = serde_json::to_vec_pretty(&value)?;
    if let Some(file) = &mut report_file {
        file.write_all(&bytes)?;
        file.write_all(b"\n")?;
        file.sync_all()?;
    }
    println!("{}", String::from_utf8(bytes)?);
    result.map(|_| ())
}
