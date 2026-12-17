use super::*;
use std::{
    net::TcpListener,
    process::{Child, Command, Stdio},
    time::{Duration, Instant},
};

struct Process(Child);
impl Drop for Process {
    fn drop(&mut self) {
        if self.0.try_wait().ok().flatten().is_none() {
            let _ = self.0.kill();
        }
        let _ = self.0.wait();
    }
}

/// Drop this guest's inputs only between host-confirmed application and
/// host-confirmed stale neutralization. Scheduling cannot consume the outage
/// before the assertion's preconditions or release it before neutralization.
struct RacingOutage {
    address: std::net::SocketAddr,
    stop: std::sync::Arc<std::sync::atomic::AtomicBool>,
    worker: Option<std::thread::JoinHandle<anyhow::Result<usize>>>,
}

#[derive(Default)]
struct Outage {
    slot: Option<usize>,
    started: Option<u64>,
    neutralized: bool,
}
impl Outage {
    fn observe(&mut self, message: &reverserally_game::lan::Message) -> anyhow::Result<()> {
        use anyhow::Context;
        use reverserally_game::lan::{Message, Phase, ownership};
        match message {
            Message::Welcome {
                driver: Some(driver),
                launch,
                ..
            } => {
                let ids = &launch
                    .as_ref()
                    .context("Missing launch")?
                    .launch
                    .metadata
                    .participant_ids;
                self.slot = Some(ownership::slot(ids, driver)?);
            }
            Message::Snapshot {
                tick,
                acknowledged,
                controls,
                phase: Phase::Racing,
                ..
            } => {
                let slot = self
                    .slot
                    .context("Outage snapshot arrived before assignment")?;
                let keys = controls
                    .get(slot)
                    .context("Outage snapshot omitted assigned driver")?;
                if let Some(start) = self.started {
                    self.neutralized |= *tick > start
                        && *keys == [0; 4]
                        && controls.iter().any(|keys| *keys != [0; 4]);
                } else if *tick >= 30 && *acknowledged > 0 && *keys == [0, 0, 1, 0] {
                    self.started = Some(*tick);
                }
            }
            _ => {}
        }
        Ok(())
    }
    fn dropping(&self) -> bool {
        self.started.is_some() && !self.neutralized
    }
}

#[test]
fn outage_waits_for_applied_controls_and_observed_independent_neutralization() {
    use reverserally_game::lan::{Message, Phase};
    let mut outage = Outage::default();
    let mut metadata = Fixture::new().session().metadata;
    metadata.participant_ids = vec!["host".into(), "other".into(), "guest".into()];
    outage
        .observe(&Message::Welcome {
            phase: Phase::Ready,
            revision: 1,
            driver: Some("guest".into()),
            checkpoint: None,
            launch: Some(Box::new(reverserally_game::lan::Presentation {
                launch: reverserally_game::session::Launch {
                    metadata,
                    visuals: Default::default(),
                    track: Default::default(),
                    controls: None,
                },
                payload: Default::default(),
            })),
            metadata: Value::Null,
            schema: Value::Null,
            assets: vec![],
            hz: 30,
        })
        .unwrap();
    let snapshot = |tick, acknowledged, controls| Message::Snapshot {
        sequence: tick,
        baseline: None,
        image_sha256: String::new(),
        tick,
        phase: Phase::Racing,
        countdown_ms: 0,
        acknowledged,
        controls,
        echo_ms: 0,
    };
    let active = vec![[1, 0, 0, 0], [0, 1, 0, 0], [0, 0, 1, 0]];
    outage.observe(&snapshot(29, 5, active.clone())).unwrap();
    assert!(!outage.dropping());
    outage.observe(&snapshot(30, 0, active.clone())).unwrap();
    assert!(!outage.dropping());
    outage.observe(&snapshot(31, 5, active)).unwrap();
    assert!(outage.dropping());
    outage.observe(&snapshot(32, 5, vec![[0; 4]; 3])).unwrap();
    assert!(outage.dropping(), "Other drivers must remain active");
    outage
        .observe(&snapshot(33, 5, vec![[1, 0, 0, 0], [0; 4], [0; 4]]))
        .unwrap();
    assert!(!outage.dropping());
    assert!(outage.neutralized);
}

impl RacingOutage {
    fn start(target: std::net::SocketAddr) -> Self {
        use reverserally_game::lan::{
            Message,
            transport::{Connection, Peer},
        };
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let address = listener.local_addr().unwrap();
        let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let halted = stop.clone();
        let worker = std::thread::spawn(move || {
            let guest = loop {
                if halted.load(Ordering::Relaxed) {
                    return Ok(0);
                }
                match listener.accept() {
                    Ok((stream, _)) => break Connection::new(stream, Peer::Client)?,
                    Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                        std::thread::sleep(Duration::from_millis(1))
                    }
                    Err(e) => return Err(e.into()),
                }
            };
            let host = Connection::new(std::net::TcpStream::connect(target)?, Peer::Host)?;
            let mut outage = Outage::default();
            let mut to_host: Option<reverserally_game::lan::Packet> = None;
            let mut to_guest: Option<reverserally_game::lan::Packet> = None;
            let mut finished = false;
            let mut dropped = 0;
            while !halted.load(Ordering::Relaxed) {
                // Retain at most one unsent packet in each direction. A full
                // connection queue applies backpressure instead of losing a packet.
                if let Some(packet) = &to_host
                    && host.send(packet.clone())?
                {
                    to_host = None;
                }
                if let Some(packet) = &to_guest
                    && guest.send(packet.clone())?
                {
                    to_guest = None;
                }
                if finished && to_guest.is_none() {
                    break;
                }
                if to_guest.is_none()
                    && let Some(packet) = host.receive()?
                {
                    outage.observe(&packet.message)?;
                    finished = matches!(packet.message, Message::ResultsSeen { .. });
                    to_guest = Some(packet);
                }
                if !finished
                    && to_host.is_none()
                    && let Some(packet) = guest.receive()?
                {
                    if matches!(&packet.message, Message::Input { .. }) && outage.dropping() {
                        dropped += 1;
                    } else {
                        to_host = Some(packet);
                    }
                }
                std::thread::sleep(Duration::from_millis(1));
            }
            anyhow::ensure!(
                outage.neutralized,
                "Outage did not reach host-confirmed neutralization"
            );
            Ok(dropped)
        });
        Self {
            address,
            stop,
            worker: Some(worker),
        }
    }
    fn finish(mut self) -> usize {
        self.stop.store(true, Ordering::Relaxed);
        self.worker.take().unwrap().join().unwrap().unwrap()
    }
}
impl Drop for RacingOutage {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}
fn trace(path: &std::path::Path) -> Vec<Value> {
    fs::read_to_string(path)
        .unwrap_or_default()
        .lines()
        .filter_map(|s| serde_json::from_str(s).ok())
        .collect()
}

#[test]
fn mixed_ai_remote_processes_share_full_authoritative_world() {
    group(None, true, false, false);
}
#[test]
fn disconnected_client_does_not_stop_other_processes_or_transfer_control() {
    group(None, false, true, false);
}

/// GR2's 2048x2048 rasters travel by page: three delayed guests with
/// differing acknowledgements and one that fails mid-race.
#[test]
fn gr2_clients_with_differing_links_share_the_full_world_past_a_failed_client() {
    group(Some("assets/tracks/RR/Aragon.track"), false, true, false);
}

#[test]
fn interrupted_client_inputs_neutralize_and_recover_without_stalling_other_drivers() {
    group(None, false, false, true);
}

#[test]
fn weather_and_incremental_world_capture_restore_identical_network_state() {
    use reverserally_game::{
        lan::{replication, state::State},
        recording::{Schema, rewind},
    };
    use std::sync::Arc;
    let f = Fixture::new();
    let roster: Vec<_> = (0..4)
        .map(|i| json!({"car":"test.car","car_index":0,"controller":"human","input_slot":i}))
        .collect();
    fs::write(
        f.0.join("roster.json"),
        serde_json::to_vec(&roster).unwrap(),
    )
    .unwrap();
    let mut session = f.session();
    session.world.weather.mode = reverserally_game::weather::Mode::Scenario;
    session.world.weather.scenario = reverserally_game::weather::Scenario::Showers;
    session.world.weather_seed = 9182;
    session.world.weather_cycle_ticks = 4321;
    let schema = Schema::new(&session.world);
    let codec = State::new(&session.world).unwrap();
    let mut recording = rewind::History::new(
        rewind::Config {
            ticks: 30,
            max_bytes: 32 * 1024 * 1024,
        },
        0,
        schema.capture(&session.world, &Value::Null).unwrap(),
    )
    .unwrap();
    let mut senders: [replication::Sender; 3] = std::array::from_fn(|_| Default::default());
    let mut receivers: [replication::History; 3] = std::array::from_fn(|_| Default::default());
    let admission = Arc::new(codec.capture(&session.world, &Value::Null, None).unwrap());
    for (sender, receiver) in senders.iter_mut().zip(&mut receivers) {
        sender.admit(admission.clone());
        receiver.admit(admission.clone());
    }
    let mut last = admission;
    for tick in 1..=12u64 {
        // Successful transactions replace only touched pages. Dropped scratch
        // work must not leak into recording or any client's acknowledged image.
        let previous = session.world.clone();
        let mut scratch = previous.clone();
        scratch.material[8192] = 47;
        drop(scratch);
        let mut next = previous.clone();
        for index in [0, 4095, 4096, next.material.len() - 1] {
            next.material[index] = tick as u8;
            next.drawing.base[index] = tick as u8 + 10;
            next.drawing.pixels[index] = tick as u8 + 20;
            next.drawing.depth[index] = 0x1234 + tick as u16;
        }
        next.tick = tick * 100;
        next.wetness = tick as f32 / 20.;
        next.cars[3].state.set(0x64, tick as f32);
        reverserally_game::assert_same_fields!(previous, session.world);
        session.world = next;
        let race = json!({"tick":tick,"events":"x".repeat((tick % 3) as usize * 50)});
        let full = schema.capture(&session.world, &race).unwrap();
        recording
            .push_world(tick, &schema, &session.world, &race)
            .unwrap();
        assert_eq!(recording.image(), full);
        let network = Arc::new(codec.capture(&session.world, &race, Some(&last)).unwrap());
        // The first, second and last page of four rasters were written;
        // every other page stays shared with the image before.
        assert_eq!(network.rasters().changed_pages(last.rasters()).len(), 4 * 3);
        for (index, (sender, receiver)) in senders.iter_mut().zip(&mut receivers).enumerate() {
            let (base, patch) = sender.encode(&network, tick * 34).unwrap().unwrap();
            sender.sent(tick, network.clone(), tick * 34).unwrap();
            let received = receiver
                .decode(base, tick, network.hash(), &patch)
                .unwrap()
                .unwrap();
            let complete = codec.complete(&received).unwrap();
            assert_eq!(complete, full, "client {index}, tick {tick}");
            assert_eq!(
                schema.decode_binary(&complete).unwrap().0,
                session.world.fields()
            );
            receiver.insert(tick, Arc::new(received)).unwrap();
            if tick % (index as u64 + 1) == 0 {
                sender.acknowledge(tick).unwrap();
            }
        }
        last = network;
    }
}

#[test]
fn every_remote_slot_predicts_the_complete_four_car_world() {
    use reverserally_game::{
        lan::{
            prediction::{Authority, Prediction},
            state::State,
        },
        recording::Schema,
        session::{observation::MAX_PLAYERS, transport::StepRequest},
    };
    let f = Fixture::new();
    fs::write(
        f.0.join("roster.json"),
        serde_json::to_vec(
            &(0..4)
                .map(
                    |i| json!({"car":"test.car","car_index":0,"controller":"human","input_slot":i}),
                )
                .collect::<Vec<_>>(),
        )
        .unwrap(),
    )
    .unwrap();
    let mut config = reverserally_game::settings::GameSettings::default();
    config.game.weather.mode = reverserally_game::weather::Mode::Random;
    reverserally_game::settings::save(&f.0.join("settings.json"), &config).unwrap();
    for local in 1..4 {
        let mut host = f.session();
        host.world.tick = 1;
        let schema = Schema::new(&host.world);
        let codec = State::new(&host.world).unwrap();
        let mut prediction = Prediction::new(
            Session::from_checkpoint(host.checkpoint().unwrap(), &json!({})).unwrap(),
            local,
        )
        .unwrap();
        let controls = vec![[1, 0, 0, 0], [1, 0, 1, 0], [0, 1, 0, 0], [1, 0, 0, 1]];
        let image = schema.capture(&host.world, &Value::Null).unwrap();
        prediction
            .reconcile(
                &schema,
                &image,
                None,
                Authority {
                    tick: 1,
                    acknowledged: 0,
                    controls: controls.clone(),
                    racing: true,
                    start_lead: 0,
                },
            )
            .unwrap();
        for sequence in 1..=20 {
            let mut inputs = [[0; 4]; MAX_PLAYERS];
            inputs[..4].copy_from_slice(&controls);
            host.step_native(StepRequest {
                id: host.tick + 1,
                tick: host.tick,
                generation: host.generation,
                controls: &[inputs],
                race_context: None,
                recover: &[],
            })
            .unwrap();
            prediction.predict(sequence, controls[local]).unwrap();
            let expected = schema.capture(&host.world, &Value::Null).unwrap();
            assert_eq!(
                codec
                    .complete(&codec.capture(&host.world, &Value::Null, None).unwrap())
                    .unwrap(),
                expected
            );
            assert_eq!(
                schema.capture(prediction.world(), &Value::Null).unwrap(),
                expected,
                "Prediction changed another driver's controls at local slot {local}, step {sequence}"
            );
        }
    }
}

/// `track` replaces the fixture's GR1 course with a checkout asset.
fn group(track: Option<&str>, ai: bool, disconnect: bool, outage: bool) {
    use reverserally_game::lan::{
        Message, Packet,
        transport::{Connection, Peer},
    };
    let f = Fixture::with_race_gates(true);
    let course = match track {
        Some(track) => {
            fs::copy(
                std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(track),
                f.0.join("course.track"),
            )
            .unwrap();
            "course.track"
        }
        None => "test.trk",
    };
    // Readiness and failure diagnostics use the captured process stderr files.
    let config = reverserally_game::settings::GameSettings {
        log_to_file: false,
        ..reverserally_game::settings::defaults().unwrap()
    };
    fs::write(
        f.0.join("process-settings.json"),
        serde_json::to_vec(&config).unwrap(),
    )
    .unwrap();
    let game = env!("CARGO_BIN_EXE_reverserally-game");
    let roster: Vec<_> = (0..4).map(|i| json!({"car":"test.car","car_index":0,"name":format!("driver-{i}"),"controller":if ai && i == 2 {"ai"} else {"human"},"skill":80})).collect();
    fs::write(f.0.join("group.json"), serde_json::to_vec(&roster).unwrap()).unwrap();
    let clients = if ai { 2 } else { 3 };
    let keys = [[1, 0, 0, 0], [0, 1, 0, 0], [0, 0, 1, 0]];
    for (i, keys) in keys.iter().enumerate().take(clients) {
        fs::write(
            f.0.join(format!("input-{i}.json")),
            serde_json::to_vec(&vec![*keys; 400]).unwrap(),
        )
        .unwrap();
        fs::write(
            f.0.join(format!("link-{i}.json")),
            serde_json::to_vec(&json!({"delay_ms":i * 20,"jitter_ms":i * 5,"seed":176 + i}))
                .unwrap(),
        )
        .unwrap();
    }
    let command = |role: &str| {
        let mut c = Command::new(game);
        if role != "host" {
            c.args(["--car", "test.car", "--car-index", "0"]);
        }
        c.current_dir(&f.0)
            .args([
                "--mode",
                "headless",
                "--settings",
                "process-settings.json",
                "--track",
                course,
                "--palette",
                "test.pal",
                "--no-scenery",
                "--data-dir",
                role,
                "--mp-report",
            ])
            .arg(format!("{role}-report"))
            .args(["--render-fps", if role == "host" { "144" } else { "120" }])
            .stdout(Stdio::from(
                fs::File::create(f.0.join(format!("{role}.stdout"))).unwrap(),
            ))
            .stderr(Stdio::from(
                fs::File::create(f.0.join(format!("{role}.stderr"))).unwrap(),
            ));
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            c.creation_flags(0x08000000);
        }
        c
    };
    let mut host = Process(
        command("host")
            .args([
                "--roster",
                "group.json",
                "--lan-host",
                "127.0.0.1:0",
                "--ticks",
                "250",
                "--out",
                "history",
            ])
            .spawn()
            .unwrap(),
    );
    let start = Instant::now();
    // The host listens on any free port and reports the one it bound.
    let address: std::net::SocketAddr = loop {
        if let Some(address) = fs::read_to_string(f.0.join("host.stderr"))
            .ok()
            .and_then(|log| hosting_address(&log))
        {
            break address.parse().unwrap();
        }
        assert!(
            start.elapsed() < Duration::from_secs(20) && host.0.try_wait().unwrap().is_none(),
            "Host admission failed: {}",
            fs::read_to_string(f.0.join("host.stderr")).unwrap_or_default()
        );
        std::thread::sleep(Duration::from_millis(10));
    };
    // An incompatible unauthenticated admission must not terminate the host or
    // retain a driver's ownership when real clients subsequently join.
    let admission = Instant::now();
    let stream = std::net::TcpStream::connect(address).unwrap();
    let mut invalid = Connection::new(stream, Peer::Host).unwrap();
    invalid
        .send(Packet::new(Message::Hello {
            protocol: "invalid".into(),
            build: "invalid".into(),
        }))
        .unwrap();
    // The trace is buffered. Coordinate admission on the reply/connection close instead
    // of waiting for unrelated later traffic to flush a client_left event.
    loop {
        match invalid.receive() {
            Ok(Some(packet)) => {
                assert!(
                    matches!(packet.message, Message::Bye { reason } if reason.contains("protocol"))
                );
                break;
            }
            // An invalid pre-admission peer may be closed without a Bye. The
            // completed trace below must still identify protocol rejection.
            Err(_) => break,
            Ok(None) => {}
        }
        assert!(
            admission.elapsed() < Duration::from_secs(2),
            "Invalid admission never completed"
        );
        std::thread::sleep(Duration::from_millis(10));
    }
    invalid.disconnect();
    let outage_link = outage.then(|| RacingOutage::start(address));
    let mut processes: Vec<_> = (0..clients)
        .map(|i| {
            let endpoint = outage_link
                .as_ref()
                .filter(|_| i == 2)
                .map_or(address, |link| link.address);
            let mut client = command(&format!("client-{i}"));
            if i == 0 {
                client.arg("--mp-profile");
            }
            if i == 1 {
                client.arg("--mp-diagnostic-hashes");
            }
            Process(
                client
                    .args([
                        "--lan-join",
                        &endpoint.to_string(),
                        "--lan-predict",
                        "--lan-script",
                        &format!("input-{i}.json"),
                        "--lan-impairment",
                        &format!("link-{i}.json"),
                    ])
                    .spawn()
                    .unwrap(),
            )
        })
        .collect();
    let mut killed = false;
    loop {
        let disrupted = disconnect.then(|| trace(&f.0.join("client-2-report/trace.jsonl")));
        let host_events = disconnect.then(|| trace(&f.0.join("host-report/trace.jsonl")));
        let slot = disrupted
            .as_ref()
            .and_then(|events| events.iter().find(|v| v["event"] == "assignment")?["slot"].as_u64())
            .map(|n| n as usize);
        if disconnect
            && !killed
            && slot.is_some_and(|slot| {
                host_events
                    .as_ref()
                    .unwrap()
                    .iter()
                    .any(|v| v["event"] == "applied" && v["inputs"][slot] == json!(keys[2]))
            })
            && disrupted
                .as_ref()
                .unwrap()
                .iter()
                .any(|v| v["event"] == "snapshot" && v["tick"].as_u64().unwrap_or(0) >= 40)
        {
            processes[2].0.kill().unwrap();
            killed = true;
        }
        if host.0.try_wait().unwrap().is_some()
            && processes
                .iter_mut()
                .all(|p| p.0.try_wait().unwrap().is_some())
        {
            break;
        }
        assert!(
            start.elapsed() < Duration::from_secs(30),
            "Group timed out: {}",
            fs::read_to_string(f.0.join("host.stderr")).unwrap_or_default()
        );
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(
        host.0.wait().unwrap().success(),
        "{}",
        fs::read_to_string(f.0.join("host.stderr")).unwrap()
    );
    assert_eq!(killed, disconnect);
    if let Some(link) = outage_link {
        assert!(link.finish() > 0, "Outage never intercepted racing input");
    }
    let host_trace = trace(&f.0.join("host-report/trace.jsonl"));
    assert_eq!(
        host_trace.iter().find(|v| v["event"] == "start").unwrap()["render_fps"],
        144
    );
    assert!(
        host_trace
            .iter()
            .any(|v| v["event"] == "client_left"
                && v["reason"].as_str().unwrap().contains("protocol"))
    );
    let applied: Vec<_> = host_trace
        .iter()
        .filter(|v| v["event"] == "applied")
        .collect();
    assert_eq!(applied.len(), 250);
    let host_results = &host_trace
        .iter()
        .rev()
        .find(|v| v["event"] == "results")
        .unwrap()["race"];
    let mut assignments = std::collections::BTreeSet::new();
    for (i, process) in processes.iter_mut().enumerate() {
        if disconnect && i == 2 {
            continue;
        }
        assert!(
            process.0.wait().unwrap().success(),
            "{}",
            fs::read_to_string(f.0.join(format!("client-{i}.stderr"))).unwrap()
        );
        let client = trace(&f.0.join(format!("client-{i}-report/trace.jsonl")));
        assert_eq!(
            client.iter().find(|v| v["event"] == "start").unwrap()["render_fps"],
            120
        );
        let reconciliations: Vec<_> = client
            .iter()
            .filter(|v| v["event"] == "reconcile")
            .collect();
        assert!(!reconciliations.is_empty());
        for event in reconciliations {
            assert_eq!(event.get("dynamic_world_sha256").is_some(), i == 1);
            assert_eq!(event["cost_us"].is_number(), i == 0);
        }
        let report: Value = serde_json::from_slice(
            &fs::read(f.0.join(format!("client-{i}-report/report.json"))).unwrap(),
        )
        .unwrap();
        for stage in [
            "snapshot_delta_hash_us",
            "expansion_us",
            "authoritative_display_us",
            "restore_and_replay_us",
        ] {
            assert_eq!(
                report["profile"][stage]["samples"]
                    .as_u64()
                    .is_some_and(|n| n > 0),
                i == 0
            );
        }
        let assigned = client.iter().find(|v| v["event"] == "assignment").unwrap();
        let driver = assigned["driver"].as_str().unwrap();
        let slot = assigned["slot"].as_u64().unwrap() as usize;
        assert!(
            assignments.insert(driver.to_owned()),
            "Driver assigned to two connections"
        );
        assert!(
            applied.iter().any(|v| v["inputs"][slot] == json!(keys[i])),
            "Controls never reached the assigned driver"
        );
        if outage && i == 2 {
            // The proxy starts dropping inputs after the guest observes tick 30.
            // Other drivers must keep racing, and this driver's input must recover.
            let active = applied
                .iter()
                .position(|v| v["inputs"][slot] == json!(keys[i]))
                .unwrap();
            let neutral = applied
                .iter()
                .enumerate()
                .skip(active + 1)
                .find(|(_, v)| {
                    v["inputs"][slot] == json!([0, 0, 0, 0])
                        && v["inputs"]
                            .as_array()
                            .unwrap()
                            .iter()
                            .any(|k| k != &json!([0, 0, 0, 0]))
                })
                .map(|(index, _)| index)
                .unwrap_or_else(|| {
                    let received: Vec<_> = host_trace.iter().filter(|v|
                        v["event"] == "input" && v["driver"] == driver
                    ).collect();
                    let gap = received.windows(2).max_by_key(|pair|
                        pair[1]["ms"].as_u64().unwrap() - pair[0]["ms"].as_u64().unwrap()
                    );
                    panic!("Impaired client's stale controls did not neutralize independently; first applied: {}; largest input gap: {:?}", applied[active], gap);
                });
            assert!(
                applied
                    .iter()
                    .skip(neutral + 1)
                    .any(|v| v["inputs"][slot] == json!(keys[i])),
                "Client controls did not recover"
            );
        }
        for snapshot in client.iter().filter(|v| v["event"] == "snapshot") {
            let source = host_trace
                .iter()
                .find(|v| {
                    v["event"] == "sent_snapshot"
                        && v["driver"] == driver
                        && v["sequence"] == snapshot["sequence"]
                })
                .unwrap();
            assert_eq!(snapshot["sha256"], source["sha256"]);
            assert_eq!(snapshot["tick"], source["tick"]);
            assert!(
                source["in_flight"].as_u64().unwrap()
                    <= reverserally_game::lan::replication::WINDOW as u64 + 1
            );
            let ack = snapshot["acknowledged"].as_u64().unwrap();
            if ack > 0 {
                assert!(applied.iter().any(|v| {
                    v["tick"].as_u64().unwrap() < snapshot["tick"].as_u64().unwrap()
                        && v["sequences"]
                            .as_array()
                            .unwrap()
                            .iter()
                            .any(|a| a["driver"] == driver && a["sequence"] == ack)
                }));
            }
        }
        assert_eq!(
            &client
                .iter()
                .rev()
                .find(|v| v["event"] == "results")
                .unwrap()["race"],
            host_results
        );
        let report: Value = serde_json::from_slice(
            &fs::read(f.0.join(format!("client-{i}-report/report.json"))).unwrap(),
        )
        .unwrap();
        assert_eq!(report["results_acknowledged"], true);
        assert!(report["prediction"]["max_pending_ticks"].as_u64().unwrap() <= 50);
    }
    if disconnect {
        let client = trace(&f.0.join("client-2-report/trace.jsonl"));
        let assigned = client.iter().find(|v| v["event"] == "assignment").unwrap();
        let slot = assigned["slot"].as_u64().unwrap() as usize;
        assert!(
            host_trace
                .iter()
                .any(|v| v["event"] == "client_left" && v["driver"] == assigned["driver"])
        );
        assert!(
            applied
                .iter()
                .rev()
                .take(20)
                .all(|v| v["inputs"][slot] == json!([0, 0, 0, 0]))
        );
    }
    let replay = Command::new(game)
        .current_dir(&f.0)
        .args(["--replay", "history"])
        .output()
        .unwrap();
    assert!(
        replay.status.success(),
        "{}",
        String::from_utf8_lossy(&replay.stderr)
    );
}
