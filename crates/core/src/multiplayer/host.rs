//! One authoritative world, independently bounded peer input and replication state.
use super::*;
use lan::ownership::{Assignment, Ownership};
use reverserally_net::eos::reconnect;

struct Peer {
    member: Option<String>,
    nonce: u64,
    reclaiming: bool,
    baseline_tick: u64,
    assignment: Assignment,
    connection: Connection,
    admitted: bool,
    spectator_ready: bool,
    transport_ready: bool,
    failed: Option<String>,
    received: u64,
    input: Inputs,
    applied: u64,
    echo: u64,
    sequence: u64,
    sent: u64,
    sender: lan::replication::Sender,
    events: VecDeque<Message>,
    results_seen: bool,
    finished: bool,
    waits: u64,
    /// Inputs accepted, and rejected by reason.
    accepted_inputs: u64,
    rejected_inputs: std::collections::BTreeMap<&'static str, u64>,
    /// Each input's delay beyond the fastest delivery seen, in milliseconds.
    input_delays: Vec<u64>,
}
impl Peer {
    fn loaded(&self) -> bool {
        if self.assignment.driver.is_none() {
            self.spectator_ready
        } else {
            self.input.ready
        }
    }
}
pub(super) struct Server {
    ownership: Ownership,
    peers: Vec<Peer>,
    waiting: Vec<Connection>,
    // Failed pre-race peers are summarized, never kept as live connections.
    rejected: u64,
    /// Reports of the peers the host removed, kept for the race report.
    departed: Vec<Value>,
    next_accept: u64,
    applied_controls: Vec<Controls>,
    results_started: Option<u64>,
    loaded_deadline: Option<u64>,
}
impl Server {
    pub fn new(ownership: Ownership) -> Self {
        Self {
            ownership,
            peers: Vec::new(),
            waiting: Vec::new(),
            rejected: 0,
            departed: Vec::new(),
            next_accept: 0,
            applied_controls: Vec::new(),
            results_started: None,
            loaded_deadline: None,
        }
    }
    pub fn leave(&mut self) {
        for peer in &mut self.peers {
            let _ = peer.connection.send(Packet::new(Message::Bye {
                reason: "host left".into(),
            }));
        }
    }
    pub fn close(&mut self) {
        for connection in &mut self.waiting {
            connection.close();
        }
        for peer in &mut self.peers {
            peer.connection.close();
        }
    }
    /// Connections that go back to the lobby: those that acknowledged results,
    /// or every healthy one when the start was cancelled.
    #[cfg(feature = "graphics")]
    pub fn take_connections(&mut self, cancelled: bool) -> Vec<Connection> {
        std::mem::take(&mut self.peers)
            .into_iter()
            .filter(|p| p.failed.is_none() && (p.finished || cancelled))
            .map(|p| p.connection)
            .chain(std::mem::take(&mut self.waiting))
            .collect()
    }
    pub fn acknowledged(&self) -> bool {
        self.peers.iter().all(|p| p.finished)
    }
    /// Every healthy admitted peer has been sent its queued session events.
    pub fn events_delivered(&self) -> bool {
        self.peers
            .iter()
            .all(|p| p.failed.is_some() || !p.admitted || p.events.is_empty())
    }
    pub fn start_loading(&mut self, now: u64, timeout: u64) {
        self.loaded_deadline.get_or_insert(now + timeout);
    }
    fn check_loading(&self, now: u64) -> Result<()> {
        ensure!(
            self.loaded_deadline.is_none_or(|deadline| now < deadline),
            "Not all remote drivers loaded before the admission deadline"
        );
        Ok(())
    }
    pub fn report(&self, _now: u64) -> Value {
        json!({"rejected_admissions":self.rejected,"peers":self.peers.iter().map(peer_report).collect::<Vec<_>>(),
            "departed":self.departed})
    }
}
/// One peer's connection, input and replication counters for the race report.
fn peer_report(p: &Peer) -> Value {
    use std::sync::atomic::Ordering::Relaxed;
    json!({
        "connection":p.assignment.connection,"driver":p.assignment.driver,"error":p.failed,
        "transport":if p.connection.eos_status.is_some() {"eos"} else {"tcp"},
        "eos":p.connection.eos_status.as_ref().map(|s| s.lock().unwrap().diagnostics.clone()),
        "admitted":p.admitted,"results_acknowledged":p.finished,"applied_sequence":p.applied,
        "snapshots":p.sequence,"flow_control_waits":p.waits,"in_flight":p.sender.in_flight(),
        "retained_bytes":p.sender.retained_bytes(),
        "counter_scope":"connection_lifetime","connection_duration_ms":p.connection.age_ms(),"sent_bytes":p.connection.counters.sent_bytes.load(Relaxed),
        "received_bytes":p.connection.counters.received_bytes.load(Relaxed),
        "sent_packets":p.connection.counters.sent_packets.load(Relaxed),
        "received_packets":p.connection.counters.received_packets.load(Relaxed),
        "peak_queue_bytes":p.connection.counters.peak_scheduled_bytes.load(Relaxed),
        "peak_queue_age_ms":p.connection.counters.peak_queue_age_ms.load(Relaxed),
        "average_upload_bytes_per_second":p.connection.counters.sent_bytes.load(Relaxed) as f64 * 1000. / p.connection.age_ms().max(1) as f64,
        "input":{"accepted":p.accepted_inputs,"rejected":p.rejected_inputs,"expired_holds":p.input.expired,"queue_delay_ms":super::quantiles(&p.input_delays),
            "method":"Delay beyond the fastest delivery seen from this guest. Inputs 250 ms late are rejected, and a held input expires 250 ms after it arrived."},
    })
}

impl Network {
    fn capture_snapshot(&self, sim: &Simulation) -> Result<Arc<lan::state::Image>> {
        let state = self
            .dynamic_state
            .as_ref()
            .context("Missing network context")?;
        let race = sim
            .race
            .as_ref()
            .map(NetworkSnapshot::capture)
            .transpose()?;
        Ok(Arc::new(state.capture(
            sim.bridge.world()?,
            &race,
            self.last_capture.as_deref(),
        )?))
    }

    pub(super) fn update_host(
        &mut self,
        sim: &mut Simulation,
        elapsed: f64,
        keys: Controls,
        focused: bool,
        now: u64,
    ) -> Result<()> {
        let mut server = self.server.take().context("Missing authoritative server")?;
        let result = self.host_step(&mut server, sim, elapsed, keys, focused, now);
        self.server = Some(server);
        result
    }
    fn host_step(
        &mut self,
        server: &mut Server,
        sim: &mut Simulation,
        elapsed: f64,
        keys: Controls,
        focused: bool,
        now: u64,
    ) -> Result<()> {
        // Reserve the first remote place for the authenticated EOS guest before
        // accepting local test clients. All peers share one authoritative world.
        if let Some(connection) = self.connection.take() {
            self.add_peer(server, connection, now)?;
        }
        let pre_race = self.phase <= Phase::Ready;
        server.peers.retain(|p| {
            if p.failed.is_some() && p.assignment.driver.is_none() {
                server.ownership.release(p.assignment.connection);
                server.departed.push(peer_report(p));
                false
            } else {
                true
            }
        });
        if let Some(lobby) = &self.eos_lobby {
            lobby.check()?;
        }
        if now >= server.next_accept
            && ((pre_race && server.peers.len() < server.ownership.remote_capacity())
                || self.has_retained_lobby())
        {
            let mut incoming = None;
            if let Some(lobby) = &self.eos_lobby {
                incoming = lobby.accept()?.map(|connection| (connection, None));
            } else if let (Some(hosting), Some(listener)) = (&mut self.private_host, &self.listener)
            {
                incoming = hosting
                    .poll(listener, self.impairment, now)?
                    .map(|(connection, hello)| (connection, Some(hello)));
            } else if let Some(listener) = &self.listener {
                match listener.accept() {
                    Ok((stream, _)) => {
                        incoming = Some((
                            Connection::impaired(
                                stream,
                                self.impairment,
                                lan::transport::Peer::Client,
                            )?,
                            None,
                        ))
                    }
                    Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {}
                    Err(e) => return Err(e.into()),
                }
            }
            if let Some((connection, hello)) = incoming {
                server.next_accept = now + 100;
                self.add_peer(server, connection, now)?;
                // Private admission has already consumed the authenticated hello.
                if let Some(hello) = hello {
                    let peer = server.peers.last_mut().unwrap();
                    if let Err(e) = self.receive_peer(peer, sim, hello, now) {
                        self.reject_peer(peer, e, now)?;
                    }
                }
            }
        }
        for peer in &mut server.peers {
            if peer.failed.is_some() || peer.finished {
                continue;
            }
            let received = (|| -> Result<()> {
                if peer.reclaiming
                    && let (Some(status), Some(id)) = (&self.eos_status, &peer.member)
                {
                    ensure!(
                        !status
                            .lock()
                            .unwrap()
                            .lobby_control
                            .claims
                            .expired(id, Instant::now()),
                        "Reconnect window expired; wait for the next race"
                    );
                }
                let timeout = if !peer.admitted || !peer.loaded() {
                    lan::JOIN_TIMEOUT_MS
                } else {
                    lan::TIMEOUT_MS
                };
                // Preserve EOS's service-owned login and invitation deadlines.
                // Admission time starts when its selected P2P path is ready.
                if !peer.transport_ready
                    && peer
                        .connection
                        .eos_status
                        .as_ref()
                        .is_some_and(|s| s.lock().unwrap().diagnostics.network.is_some())
                {
                    peer.transport_ready = true;
                    peer.received = now;
                }
                let login = peer.connection.eos_status.is_some() && !peer.transport_ready;
                ensure!(
                    login || now.saturating_sub(peer.received) < timeout,
                    "Client timed out"
                );
                for _ in 0..16 {
                    let Some(packet) = peer.connection.receive()? else {
                        break;
                    };
                    peer.received = now;
                    self.receive_peer(peer, sim, packet, now)?;
                }
                Ok(())
            })();
            if let Err(error) = received {
                self.reject_peer(peer, error, now)?;
            }
        }
        for mut connection in std::mem::take(&mut server.waiting) {
            if connection.check().is_err() {
                connection.disconnect();
            } else {
                self.add_peer(server, connection, now)?;
            }
        }
        if let Some(status) = &self.eos_status {
            let mut status = status.lock().unwrap();
            let control = &mut status.lobby_control;
            if let Some(setup) = &mut control.setup {
                setup.reconnecting = self
                    .lobby_assignments
                    .keys()
                    .filter(|id| {
                        self.phase < Phase::Results && control.claims.available(id, Instant::now())
                    })
                    .cloned()
                    .collect();
            }
        }
        if pre_race {
            server.peers.retain(|p| {
                if p.failed.is_some() {
                    server.ownership.release(p.assignment.connection);
                    server.rejected += 1;
                    server.departed.push(peer_report(p));
                    false
                } else {
                    true
                }
            });
            self.cancel_for_departures(server, now)?;
        }
        if pre_race && let Some((reason, _)) = &self.cancelled {
            self.status = format!("Start cancelled: {reason}\nReturning to the race lobby…");
        } else if pre_race {
            let ready = server
                .peers
                .iter()
                .filter(|p| p.assignment.driver.is_some() && p.admitted && p.loaded())
                .count();
            let required = if self.has_retained_lobby() {
                self.lobby_assignments.len()
            } else {
                server
                    .peers
                    .iter()
                    .filter(|p| p.assignment.driver.is_some())
                    .count()
            };
            let group_loaded = ready == required
                && (ready > 0
                    || self.has_retained_lobby()
                    || server.ownership.remote_capacity() == 0);
            if group_loaded
                && (self.has_retained_lobby()
                    || ready == server.ownership.remote_capacity()
                    || now >= server.next_accept + 1000)
            {
                self.broadcast_phase(server, Phase::Countdown)?;
                self.countdown_started = now;
                sim.clock.clear();
                self.listener = None;
                self.private_host = None;
                if let Some(lobby) = &self.eos_lobby {
                    lobby.seal();
                }
            } else {
                // An incomplete group never waits forever. Host may start again
                // with a smaller agreed roster; no silent membership changes.
                if self.eos {
                    if server
                        .peers
                        .iter()
                        .any(|p| p.connection.eos_status.is_some() && p.input.ready)
                    {
                        server.start_loading(
                            now,
                            if self.eos_lobby.is_some() {
                                lan::private::INVITE_LIFETIME_MS
                            } else {
                                lan::JOIN_TIMEOUT_MS
                            },
                        );
                    }
                    // Keep enforcing the deadline if the last loaded peer leaves.
                    server.check_loading(now)?;
                    ensure!(
                        self.eos_lobby.is_some()
                            || server
                                .peers
                                .iter()
                                .any(|p| p.connection.eos_status.is_some()),
                        "EOS guest admission failed; return to the menu and host again"
                    );
                } else {
                    ensure!(
                        now < lan::JOIN_TIMEOUT_MS,
                        "Not all remote drivers loaded before the admission deadline"
                    );
                }
                self.status = format!(
                    "Waiting for remote drivers: {ready}/{} ready",
                    server.ownership.remote_capacity()
                );
                if let Some(invitation) = self
                    .eos_status
                    .as_ref()
                    .and_then(|s| s.lock().ok()?.invitation.clone())
                {
                    self.status
                        .push_str(&format!("\nC: copy invitation\n{invitation}"));
                } else if let Some(hosting) = &self.private_host {
                    self.status
                        .push_str(&format!("\nC: copy invitation\n{}", hosting.invitation));
                }
            }
        }
        if self.phase == Phase::Countdown {
            let keys = if let Some(script) = &self.script {
                script
                    .get(sim.bridge.tick as usize)
                    .copied()
                    .unwrap_or([0; 4])
            } else if self.bot {
                self.bot_controls(sim)?
            } else if focused {
                keys
            } else {
                [0; 4]
            };
            self.countdown_ms = 2100u64.saturating_sub(now - self.countdown_started);
            let samples = ((now - self.countdown_started) / 10 + 1).min(211);
            let controls = self.host_controls(server, sim, keys, now)?;
            while self.countdown_samples < samples {
                for (i, input) in controls.iter().enumerate() {
                    self.holds[i] = if input[0] == 0 {
                        0
                    } else {
                        self.holds[i].wrapping_add(1)
                    };
                }
                self.countdown_samples += 1;
            }
            if self.countdown_ms == 0 {
                sim.arm_start(self.holds);
                self.event(json!({"event":"start_hold","holds":&self.holds[..sim.current.count]}))?;
                self.broadcast_phase(server, Phase::Racing)?;
                sim.clock.clear();
            }
        } else if self.phase == Phase::Racing {
            let live = self.script.is_none() && !self.bot;
            if live {
                self.latch_keys(keys, focused);
            }
            let count = sim.clock.add(elapsed, false);
            self.discarded_seconds = sim.clock.discarded_seconds;
            for step in 0..count {
                let local = if let Some(script) = &self.script {
                    script
                        .get(sim.bridge.tick as usize)
                        .copied()
                        .unwrap_or_default()
                } else if self.bot {
                    self.bot_controls(sim)?
                } else if step == 0 {
                    std::mem::take(&mut self.pending_keys)
                } else if focused {
                    keys
                } else {
                    [0; 4]
                };
                let controls = self.host_controls(server, sim, local, now)?;
                let mut inputs = [[0; 4]; MAX_PLAYERS];
                inputs[..controls.len()].copy_from_slice(&controls);
                self.event(json!({"event":"applied","tick":sim.bridge.tick,"ms":now,"inputs":controls,"sequences":server.peers.iter().map(|p| json!({"driver":p.assignment.driver,"sequence":p.applied})).collect::<Vec<_>>()}))?;
                sim.advance_realtime(1, inputs)?;
                server.applied_controls = controls;
                if sim.remaining() == 0 || sim.race.as_ref().is_some_and(|r| r.complete()) {
                    server.results_started = Some(now);
                    self.broadcast_phase(server, Phase::Results)?;
                    sim.finish("completed", None)?;
                    self.event(json!({"event":"results","tick":sim.bridge.tick,"race":sim.race}))?;
                    break;
                }
            }
        }
        let snapshot_due = now.saturating_sub(self.last_sent) * self.hz >= 1000;
        let mut snapshot = None;
        for peer in &mut server.peers {
            if peer.failed.is_some() || peer.finished || !peer.admitted {
                continue;
            }
            if snapshot_due {
                self.last_sent = now;
            }
            let eligible = (|| -> Result<bool> {
                ensure!(
                    server
                        .results_started
                        .is_none_or(|start| now.saturating_sub(start) < lan::TIMEOUT_MS),
                    "Client did not acknowledge results before the deadline"
                );
                if peer.results_seen {
                    if peer.connection.send(Packet::new(Message::ResultsSeen {
                        tick: sim.bridge.tick,
                    }))? {
                        peer.finished = true;
                        peer.connection.mark_race_completed();
                    }
                    return Ok(false);
                }
                while let Some(event) = peer.events.front() {
                    if !peer.connection.send(Packet::new(event.clone()))? {
                        return Ok(false);
                    }
                    peer.events.pop_front();
                }
                if !snapshot_due || !peer.loaded() {
                    return Ok(false);
                }
                if !peer.sender.ready(now)? {
                    peer.waits += 1;
                    self.snapshot_skips += 1;
                    return Ok(false);
                }
                Ok(true)
            })();
            match eligible {
                Ok(true) => {}
                Ok(false) => continue,
                Err(error) => {
                    self.reject_peer(peer, error, now)?;
                    continue;
                }
            }
            // Capture on the first eligible peer. A world/codec error belongs to the host.
            let image = match &snapshot {
                Some(image) => image,
                None => {
                    let image = self.capture_snapshot(sim)?;
                    self.last_capture = Some(image.clone());
                    snapshot.insert(image)
                }
            };
            let hash = image.hash();
            let result = (|| -> Result<bool> {
                // A peer whose retained pages would exceed its byte credit
                // waits for acknowledgements, like a full window.
                let Some((baseline, payload)) = peer.sender.encode(image, now)? else {
                    return Ok(false);
                };
                let payload_bytes = payload.len();
                let controls = if server.applied_controls.is_empty() {
                    vec![[0; 4]; sim.current.count]
                } else {
                    server.applied_controls.clone()
                };
                if peer.connection.send(Packet {
                    generation: 0,
                    message: Message::Snapshot {
                        sequence: peer.sequence + 1,
                        baseline,
                        image_sha256: hash.to_owned(),
                        tick: sim.bridge.tick,
                        phase: self.phase,
                        countdown_ms: self.countdown_ms,
                        acknowledged: peer.applied,
                        controls,
                        echo_ms: peer.echo,
                    },
                    image: payload,
                })? {
                    peer.sequence += 1;
                    peer.sender.sent(peer.sequence, image.clone(), now)?;
                    peer.sent = now;
                    self.keyframes += u64::from(baseline.is_none());
                    self.deltas += u64::from(baseline.is_some());
                    self.event(json!({"event":"sent_snapshot","connection":peer.assignment.connection,"driver":peer.assignment.driver,"ms":now,"tick":sim.bridge.tick,"sequence":peer.sequence,"baseline":baseline,"sha256":hash,"in_flight":peer.sender.in_flight(),"payload_bytes":payload_bytes}))?;
                }
                Ok(true)
            })();
            match result {
                Ok(true) => {}
                Ok(false) => {
                    peer.waits += 1;
                    self.snapshot_skips += 1;
                }
                Err(e) => self.reject_peer(peer, e, now)?,
            }
        }
        self.peer_finished = self.phase == Phase::Results
            && server
                .peers
                .iter()
                .all(|p| p.finished || p.failed.is_some());
        // The lobby owns a separate status from its per-peer connections.
        // Only a fully acknowledged result is a successful lobby completion.
        if self.phase == Phase::Results
            && server.acknowledged()
            && let Some(status) = &self.eos_status
        {
            status.lock().unwrap().race_completed = true;
        }
        if self.phase >= Phase::Countdown {
            self.status = match self.phase {
                Phase::Countdown => {
                    format!("Starting in {:.1} s", self.countdown_ms as f64 / 1000.)
                }
                Phase::Results => self.results_status(),
                _ => format!(
                    "Multiplayer host · {} connected",
                    server.peers.iter().filter(|p| p.failed.is_none()).count()
                ),
            };
        }
        self.controller_status(sim);
        Ok(())
    }
    pub(super) fn add_peer(
        &mut self,
        server: &mut Server,
        mut connection: Connection,
        now: u64,
    ) -> Result<()> {
        let member = connection
            .eos_status
            .as_ref()
            .and_then(|s| s.lock().unwrap().member_id.clone());
        let mut nonce = 0;
        let mut reclaiming = false;
        let mut spectating = false;
        if let Some(transfer) = &self.lobby_transfer {
            let lobby_assets = transfer.lock().unwrap().lobby_assets.clone();
            let mut status = self
                .eos_status
                .as_ref()
                .context("Missing lobby status")?
                .lock()
                .unwrap();
            let control = &mut status.lobby_control;
            // Rejoining drivers and new spectators prepare assets before voting
            // ready, while their race connection is still parked in the lobby.
            if member
                .as_ref()
                .is_some_and(|id| control.view.members.contains(id))
            {
                connection.assets.serve(lobby_assets);
            }
            let approved = member.as_ref().and_then(|id| {
                let driver = self.lobby_assignments.get(id).cloned();
                let setup = control.setup.as_ref()?;
                let state = control.view.states.get(id)?;
                (control.view.members.contains(id)
                    && state.ready
                    && state.revision == setup.revision
                    && state.build == setup.build
                    && state.error.is_empty()
                    && state.connection > 0)
                    .then(|| (id.clone(), driver, state.connection, setup.revision))
            });
            let mut admit = false;
            if let Some((id, driver, token, revision)) = approved {
                let previous = server
                    .peers
                    .iter()
                    .position(|p| driver.is_some() && p.assignment.driver == driver);
                let healthy = server
                    .peers
                    .iter()
                    .any(|p| p.member.as_ref() == Some(&id) && p.failed.is_none());
                if !healthy {
                    if let Some(driver) = &driver
                        && self.phase < Phase::Results
                    {
                        reclaiming = control.claims.available(&id, Instant::now());
                        admit = if reclaiming {
                            control.claims.reclaim(&id, driver, token, Instant::now())
                        } else {
                            self.phase <= Phase::Ready
                                && !control.claims.expired(&id, Instant::now())
                        };
                    }
                    if !admit && self.phase >= Phase::Countdown {
                        spectating = true;
                        reclaiming = false;
                        admit = true;
                    }
                    if admit {
                        nonce = token;
                        if !spectating && let Some(index) = previous {
                            let old = server.peers.remove(index);
                            server.ownership.release(old.assignment.connection);
                            server.departed.push(peer_report(&old));
                        }
                        let generation = reconnect::generation(revision, token)?;
                        if connection.generation() != generation {
                            connection.begin_race(generation)?;
                        }
                        if !spectating && let Some(driver) = &driver {
                            control.claims.bind(&id, driver, token);
                        }
                    }
                }
            }
            drop(status);
            if !admit {
                // Members without a current-race claim remain in the lobby. Drain
                // connectivity Hellos so waiting cannot grow a transport queue.
                for _ in 0..16 {
                    match connection.receive() {
                        Ok(Some(_)) => {}
                        Ok(None) => break,
                        Err(_) => {
                            connection.disconnect();
                            return Ok(());
                        }
                    }
                }
                if server.waiting.len() < lan::GUEST_LIMIT {
                    server.waiting.push(connection);
                } else {
                    connection.disconnect();
                }
                return Ok(());
            }
        }
        let assignment = if spectating {
            Some(server.ownership.spectate())
        } else if !self.has_retained_lobby() {
            server.ownership.assign()
        } else {
            let member = connection
                .eos_status
                .as_ref()
                .and_then(|s| s.lock().unwrap().member_id.clone());
            member
                .as_ref()
                .and_then(|id| self.lobby_assignments.get(id))
                .and_then(|driver| server.ownership.assign_driver(driver))
        };
        let Some(assignment) = assignment else {
            let _ = connection.send(Packet::new(Message::Bye {
                reason: "No approved lobby driver place".into(),
            }));
            connection.disconnect();
            self.event(json!({"event":"admission_rejected","reason":"no approved driver place"}))?;
            return Ok(());
        };
        self.event(json!({"event":"assignment","connection":assignment.connection,"driver":assignment.driver}))?;
        let transport_ready = connection.eos_status.is_none();
        if let Some(status) = &connection.eos_status {
            status.lock().unwrap().race_completed = false;
        }
        server.peers.push(Peer {
            member,
            nonce,
            reclaiming,
            baseline_tick: 0,
            assignment,
            connection,
            admitted: false,
            spectator_ready: false,
            transport_ready,
            failed: None,
            received: now,
            input: Inputs::default(),
            applied: 0,
            echo: 0,
            sequence: 0,
            sent: 0,
            sender: Default::default(),
            events: VecDeque::new(),
            results_seen: false,
            finished: false,
            waits: 0,
            accepted_inputs: 0,
            rejected_inputs: Default::default(),
            input_delays: Vec::new(),
        });
        Ok(())
    }
    fn reject_peer(&mut self, peer: &mut Peer, error: anyhow::Error, now: u64) -> Result<()> {
        let reason = format!("{error:#}");
        let _ = peer.connection.send(Packet::new(Message::Bye {
            reason: reason.clone(),
        }));
        peer.connection.disconnect();
        let paused = peer.input.paused;
        peer.input = Inputs::default();
        peer.input.paused = paused;
        peer.sender = Default::default();
        peer.failed = Some(reason.clone());
        if peer.assignment.driver.is_some()
            && let (Some(status), Some(id)) = (&self.eos_status, &peer.member)
        {
            status
                .lock()
                .unwrap()
                .lobby_control
                .claims
                .disconnect(id, Instant::now());
        }
        self.event(json!({"event":"client_left","connection":peer.assignment.connection,"driver":peer.assignment.driver,"ms":now,"reason":reason,"policy":if self.has_retained_lobby() { "neutral_controls_until_reclaim_or_race_end" } else { "neutral_controls_until_race_end" }}))
    }
    /// A retained lobby's race cannot start once a driver has left the lobby:
    /// nobody would claim the place. Tell every guest and go back to the lobby.
    fn cancel_for_departures(&mut self, server: &mut Server, now: u64) -> Result<()> {
        if self.cancelled.is_some() || !self.has_retained_lobby() {
            return Ok(());
        }
        let Some(status) = &self.eos_status else {
            return Ok(());
        };
        let members = status.lock().unwrap().lobby_control.view.members.clone();
        // The start required every assigned member, so an empty view is unread.
        let departed: Vec<String> = self
            .lobby_assignments
            .iter()
            .filter(|(id, _)| !members.is_empty() && !members.contains(id))
            .map(|(_, driver)| driver.clone())
            .collect();
        if departed.is_empty() {
            return Ok(());
        }
        let reason = if departed.len() == 1 {
            "a driver left the lobby".to_owned()
        } else {
            format!("{} drivers left the lobby", departed.len())
        };
        self.event(
            json!({"event":"start_cancelled","ms":now,"departed_drivers":departed,"reason":reason}),
        )?;
        for peer in &mut server.peers {
            if !peer.admitted || peer.failed.is_some() {
                continue;
            }
            if peer.events.len() < 4 {
                peer.events.push_back(Message::StartCancelled {
                    reason: reason.clone(),
                });
            } else {
                self.reject_peer(peer, anyhow::anyhow!("Session event queue exhausted"), now)?;
            }
        }
        self.cancelled = Some((reason, now));
        Ok(())
    }
    fn broadcast_phase(&mut self, server: &mut Server, phase: Phase) -> Result<()> {
        ensure!(phase > self.phase, "Session phase regressed");
        self.phase = phase;
        self.phase_revision += 1;
        if phase == Phase::Results
            && let Some(status) = &self.eos_status
            && let Some(setup) = &mut status.lock().unwrap().lobby_control.setup
        {
            setup.reconnecting.clear();
        }
        for peer in &mut server.peers {
            if peer.admitted && peer.failed.is_none() {
                ensure!(peer.events.len() < 4, "Session event queue exhausted");
                peer.events.push_back(Message::SessionState {
                    revision: self.phase_revision,
                    phase,
                });
            }
        }
        Ok(())
    }
    fn host_controls(
        &mut self,
        server: &mut Server,
        sim: &mut Simulation,
        local: Controls,
        now: u64,
    ) -> Result<Vec<Controls>> {
        let mut controls = vec![[0; 4]; sim.current.count];
        controls[self.local_slot] = if self.paused { [0; 4] } else { local };
        let mut modes = vec![1; sim.current.count];
        modes[self.local_slot] = if self.paused { 2 } else { 0 };
        for peer in &mut server.peers {
            let Some(driver) = &peer.assignment.driver else {
                continue;
            };
            let slot = lan::ownership::slot(&sim.bridge.ids, driver)?;
            let paused =
                peer.input.paused || (!peer.input.ready && sim.current.controllers[slot] == 2);
            modes[slot] = if paused { 2 } else { 0 };
            if peer.failed.is_none() && peer.admitted && peer.input.ready {
                controls[slot] = peer.input.take(now);
                if self.phase == Phase::Racing {
                    peer.applied = peer.input.sequence;
                    peer.echo = peer.input.echo_ms;
                }
            }
        }
        sim.multiplayer_controllers = Some(modes);
        Ok(controls)
    }
    fn receive_peer(
        &mut self,
        peer: &mut Peer,
        sim: &Simulation,
        packet: Packet,
        now: u64,
    ) -> Result<()> {
        match packet.message {
            Message::Hello {
                protocol,
                build: peer_build,
            } if peer.admitted => {
                // A retained peer retries admission if the host's loading task
                // has not yet advanced to this race generation.
                lan::admit(&protocol, &peer_build, &build())?;
            }
            Message::Hello {
                protocol,
                build: peer_build,
            } if !peer.admitted => {
                lan::admit(&protocol, &peer_build, &build())?;
                peer.connection.assets.serve(self.shared_assets.clone());
                let mut welcome = self.welcome.as_ref().context("Missing welcome")?.clone();
                if self.phase == Phase::Waiting {
                    self.phase = Phase::Ready;
                    self.phase_revision = 1;
                }
                if let Message::Welcome {
                    driver,
                    checkpoint,
                    phase,
                    revision,
                    ..
                } = &mut welcome.message
                {
                    driver.clone_from(&peer.assignment.driver);
                    *checkpoint = Some(Box::new(sim.bridge.prediction_checkpoint()?));
                    *phase = self.phase;
                    *revision = self.phase_revision;
                }
                let state = self
                    .dynamic_state
                    .as_ref()
                    .context("Missing network context")?;
                let admission = self.capture_snapshot(sim)?;
                welcome.image = state.welcome(&admission)?;
                peer.sender.admit(admission);
                peer.baseline_tick = sim.bridge.tick;
                ensure!(peer.connection.send(welcome)?, "Admission queue full");
                peer.admitted = true;
                peer.events.push_back(Message::SessionState {
                    revision: self.phase_revision,
                    phase: self.phase,
                });
            }
            Message::SpectatorReady if peer.admitted && peer.assignment.driver.is_none() => {
                peer.spectator_ready = true;
            }
            Message::Input { first, following }
                if peer.admitted && peer.assignment.driver.is_some() =>
            {
                ensure!(
                    first.observed_tick >= peer.baseline_tick,
                    "Input predates reconnect baseline"
                );
                for message in first.commands(&following)? {
                    let accepted = peer.input.receive(&message, now, sim.bridge.tick)?;
                    if accepted {
                        peer.accepted_inputs += 1;
                    } else if let Some(reason) = peer.input.rejection {
                        *peer.rejected_inputs.entry(reason).or_default() += 1;
                    }
                    super::sample(&mut peer.input_delays, peer.input.queue_delay_ms);
                    if accepted && peer.input.ready && peer.reclaiming {
                        if let (Some(status), Some(id)) = (&self.eos_status, &peer.member) {
                            ensure!(
                                status.lock().unwrap().lobby_control.claims.loaded(
                                    id,
                                    peer.nonce,
                                    Instant::now()
                                ),
                                "Reconnect window expired; wait for the next race"
                            );
                        }
                        peer.reclaiming = false;
                    }
                    let mut traced = json!(message);
                    traced["type"] = json!("Input");
                    self.event(json!({"event":"input","connection":peer.assignment.connection,"driver":peer.assignment.driver,"ms":now,"host_tick":sim.bridge.tick,"message":traced,"accepted":accepted,"rejection":peer.input.rejection,"queue_delay_ms":peer.input.queue_delay_ms}))?;
                }
            }
            Message::SnapshotAck { sequence } if peer.admitted => {
                ensure!(
                    sequence > 0 && sequence <= peer.sequence,
                    "Client acknowledged unsent snapshot"
                );
                let age = peer.sender.oldest_age_ms(now);
                let advanced = peer.sender.acknowledge(sequence)?;
                self.event(json!({"event":"snapshot_ack","connection":peer.assignment.connection,"driver":peer.assignment.driver,"ms":now,"sequence":sequence,"advanced":advanced,"oldest_age_ms":age,"in_flight":peer.sender.in_flight()}))?;
            }
            Message::Resync { sequence } if peer.admitted => {
                self.resyncs += u64::from(peer.sender.resync(sequence)?);
            }
            Message::ResultsSeen { tick }
                if self.phase == Phase::Results && tick == sim.bridge.tick =>
            {
                peer.results_seen = true;
            }
            Message::Bye { reason } => anyhow::bail!("Client left: {reason}"),
            _ => anyhow::bail!("Unexpected client message"),
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn pair(member: &str, generation: u64) -> Result<(Connection, Connection)> {
        let listener = TcpListener::bind("127.0.0.1:0")?;
        let guest = TcpStream::connect(listener.local_addr()?)?;
        let (host, _) = listener.accept()?;
        let mut host = Connection::new(host, lan::transport::Peer::Client)?;
        host.eos_status = Some(std::sync::Arc::new(std::sync::Mutex::new(
            reverserally_net::eos::Status {
                member_id: Some(member.into()),
                ..Default::default()
            },
        )));
        let guest = Connection::new(guest, lan::transport::Peer::Host)?;
        if generation > 0 {
            guest.begin_race(generation)?;
        }
        Ok((host, guest))
    }
    #[test]
    fn reconnect_restores_current_world_and_original_driver_without_resetting_other_players()
    -> Result<()> {
        reconnect_case(false)
    }

    #[test]
    fn reconnect_while_paused_preserves_ai_ghost_and_requires_explicit_owner_resume() -> Result<()>
    {
        reconnect_case(true)
    }

    #[cfg(feature = "graphics")]
    #[test]
    fn multiplayer_load_never_prepares_missing_gr1_upscaling() -> Result<()> {
        use clap::Parser;
        let (temp, mut sim, net) = test_host()?;
        sim.network = Some(Box::new(net));
        // A GR1 surface that no bundled or cached coverage matches.
        std::sync::Arc::make_mut(&mut sim.bridge.payload).landmap[0] ^= 1;
        let mut args = Args::parse_from(["game"]);
        args.terrain_reconstruction = true;
        args.data_dir = Some(temp.join("data"));
        let track = crate::track::prepare_track(&mut sim, &args)?.context("Track asset")?;
        assert_eq!(
            sim.log.manifest["terrain_reconstruction_asset"]["actual"],
            "off"
        );
        let notice = track.reconstruction_notice.unwrap_or_default();
        assert!(notice.contains("outside multiplayer"), "{notice}");
        assert!(reverserally_engine::terrain_materials::loading_progress().is_none());
        assert!(!temp.join("data/cache/terrain-work").exists());
        fs::remove_dir_all(temp)?;
        Ok(())
    }

    fn test_host() -> Result<(PathBuf, Simulation, Network)> {
        use clap::Parser;
        let root = std::path::PathBuf::from(env!("GAME_ROOT"));
        let temp = std::env::temp_dir().join(format!(
            "rr-multiplayer-{}",
            reverserally_engine::profiles::new_id()
        ));
        fs::create_dir(&temp)?;
        for (from, to) in [
            ("assets/cars/RR/ReverseRally.car", "car.car"),
            ("assets/tracks/RR/kaward.trk", "track.trk"),
            ("assets/palettes/RR/ReverseRally.pal", "palette.pal"),
        ] {
            fs::copy(root.join(from), temp.join(to))?;
        }
        fs::write(
            temp.join("roster.json"),
            serde_json::to_vec(&json!([
                {"car":"car.car","car_index":0,"controller":"human","name":"Host"},
                {"car":"car.car","car_index":0,"controller":"human","name":"Guest"},
                {"car":"car.car","car_index":0,"controller":"human","name":"Other"}
            ]))?,
        )?;
        let options = json!({"roster":temp.join("roster.json"), "track":temp.join("track.trk"),
            "palette":temp.join("palette.pal"), "laps":50, "network_controllers":true, "extended_starting_grid":true, "no_scenery":true});
        let (bridge, ready) = Bridge::start(&temp, options)?;
        let sim = Simulation::new(
            bridge,
            ready,
            &temp.join("host"),
            json!({"mode":"headless","recording":"off","points":reverserally_engine::settings::Points::default()}),
            None,
            Some(50),
        )?;
        let mut args = Args::parse_from(["game"]);
        args.lan_host = Some("127.0.0.1:0".parse()?);
        let net = Network::host(&sim, &args, &temp)?;
        Ok((temp, sim, net))
    }

    #[cfg(feature = "graphics")]
    #[test]
    fn driving_bindings_edit_only_local_human_network_input() -> Result<()> {
        use bevy::prelude::{ButtonInput, KeyCode};
        let (temp, sim, mut net) = test_host()?;
        let roster = sim.log.launch.metadata.roster.clone();
        assert!(net.local_bindings().is_none());
        net.local_bindings = Some(reverserally_engine::profiles::default_bindings());
        net.pending_keys = [1; 4];
        let new = ["KeyW", "KeyS", "KeyA", "KeyD"].map(str::to_owned);
        net.set_local_bindings(new.clone());
        assert_eq!(net.pending_keys, [0; 4]);
        assert_eq!(net.resume_blocked, [true; 4]);
        let mut keys = ButtonInput::default();
        keys.press(KeyCode::ArrowUp);
        assert_eq!(net.local_controls(&keys, None), [0; 4]);
        keys.press(KeyCode::KeyW);
        assert_eq!(net.local_controls(&keys, None), [1, 0, 0, 0]);
        net.spectating = true;
        assert!(net.local_bindings().is_none());
        net.set_local_bindings(reverserally_engine::profiles::default_bindings());
        assert_eq!(net.local_bindings, Some(new));
        net.spectating = false;
        net.script = Some(vec![]);
        assert!(net.local_bindings().is_none());
        assert_eq!(sim.log.launch.metadata.roster, roster);
        drop((net, sim));
        fs::remove_dir_all(temp)?;
        Ok(())
    }

    #[test]
    fn host_preserves_one_tick_taps_and_skips_capture_without_credit() -> Result<()> {
        let (temp, mut sim, mut net) = test_host()?;
        net.phase = Phase::Racing;
        net.update(&mut sim, 0.006, [1, 0, 0, 0], true)?;
        assert_eq!(sim.bridge.tick, 0);
        net.update(&mut sim, 0.006, [0; 4], true)?;
        assert_eq!(sim.bridge.tick, 1);
        assert_eq!(
            net.server.as_ref().unwrap().applied_controls[0],
            [1, 0, 0, 0]
        );
        net.update(&mut sim, 0.01, [0; 4], true)?;
        assert_eq!(net.server.as_ref().unwrap().applied_controls[0], [0; 4]);

        let mut server = net.server.take().unwrap();
        let (host, guest) = pair("guest", 0)?;
        net.add_peer(&mut server, host, 0)?;
        let image = net.capture_snapshot(&sim)?;
        let peer = &mut server.peers[0];
        peer.admitted = true;
        peer.input.ready = true;
        peer.sender.admit(image.clone());
        for seq in 1..=lan::replication::WINDOW as u64 {
            peer.sender.sent(seq, image.clone(), 0)?;
        }
        // A capture would fail without this context.
        let state = net.dynamic_state.take();
        net.host_step(&mut server, &mut sim, 0., [0; 4], true, 100)?;
        assert_eq!(net.snapshot_skips, 1);
        assert_eq!(server.peers[0].waits, 1);
        net.dynamic_state = state;
        server.peers.clear();
        net.server = Some(server);
        let report = net.trace.report_path();
        drop((net, sim, guest));
        let report: Value = serde_json::from_slice(&fs::read(report)?)?;
        assert_eq!(report["results_acknowledged"], false);
        assert_eq!(report["skipped_snapshot_sends"], 1);
        fs::remove_dir_all(temp)?;
        Ok(())
    }

    #[test]
    fn guest_keeps_100_hz_with_a_two_slot_queue_at_different_render_rates() -> Result<()> {
        use clap::Parser;
        let (temp, mut sim, host) = test_host()?;
        for fps in [30u64, 60, 144] {
            let mut guest = Network::new(
                &Args::parse_from(["game"]),
                false,
                Schema::new(sim.bridge.world()?),
                &sim.log.launch.metadata.roster,
                lan::report::Directory::create(None, &temp, false)?,
            )?;
            let (connection, _incoming, wire) = Connection::test_queue();
            guest.connection = Some(connection);
            guest.phase = Phase::Racing;
            let mut received = 0;
            let mut batches = 0;
            // A 30 Hz snapshot stream. The worker does not drain anything
            // until the frame has queued both the ACK and all due commands.
            for frame in 1..=fps * 10 {
                let snapshot = frame * 30 / fps;
                let ack = snapshot != (frame - 1) * 30 / fps;
                if ack {
                    guest.replication_reply = Some(Message::SnapshotAck { sequence: snapshot });
                }
                guest.update(&mut sim, 1. / fps as f64, [1, 0, 0, 0], true)?;
                if ack {
                    assert_eq!(
                        wire.try_recv()?.message,
                        Message::SnapshotAck { sequence: snapshot }
                    );
                }
                let expected = frame * 100 / fps;
                if expected > received {
                    let Message::Input { first, following } = wire.try_recv()?.message else {
                        anyhow::bail!("Expected one input batch");
                    };
                    batches += 1;
                    for command in first.commands(&following)? {
                        received += 1;
                        assert_eq!(command.sequence, received);
                        assert_eq!(command.keys, [1, 0, 0, 0]);
                    }
                }
                assert!(wire.is_empty());
                assert_eq!(received, expected, "frame {frame} at {fps} FPS");
            }
            assert_eq!(received, 1000);
            assert_eq!(batches, fps.min(100) * 10);
            assert_eq!(guest.input_batches, batches);
            assert_eq!(guest.input_queue_full, 0);
            assert_eq!(guest.discarded_seconds, 0.);
        }
        drop((host, sim));
        fs::remove_dir_all(temp)?;
        Ok(())
    }

    #[test]
    fn blocked_batch_retries_the_latched_tap_and_predicts_each_tick_once() -> Result<()> {
        use clap::Parser;
        use lan::prediction::{Authority, Prediction};
        let (temp, mut sim, host) = test_host()?;
        sim.arm_start([0; MAX_PLAYERS]);
        sim.advance_realtime(1, [[0; 4]; MAX_PLAYERS])?;
        let mut guest = Network::new(
            &Args::parse_from(["game"]),
            false,
            Schema::new(sim.bridge.world()?),
            &sim.log.launch.metadata.roster,
            lan::report::Directory::create(None, &temp, false)?,
        )?;
        let image = guest.schema.capture(sim.bridge.world()?, &Value::Null)?;
        let session = sim.bridge.take_session()?;
        let reference = reverserally_engine::session::Session::from_checkpoint(
            session.checkpoint()?,
            &json!({}),
        )?;
        let mut prediction = Prediction::new(session, 1)?;
        let mut expected = Prediction::new(reference, 1)?;
        for p in [&mut prediction, &mut expected] {
            p.reconcile(
                &guest.schema,
                &image,
                None,
                Authority {
                    tick: 1,
                    acknowledged: 0,
                    controls: vec![[0; 4]; 3],
                    racing: true,
                    start_lead: 0,
                },
            )?;
        }
        guest.prediction = Some(prediction);
        guest.local_slot = 1;
        let (connection, _incoming, wire) = Connection::test_queue();
        assert!(connection.send(Packet::new(Message::SnapshotAck { sequence: 1 }))?);
        guest.replication_reply = Some(Message::SnapshotAck { sequence: 2 });
        guest.connection = Some(connection);
        guest.phase = Phase::Racing;
        let tap = [0, 0, 1, 0];
        guest.update(&mut sim, 0.02, tap, true)?;
        assert_eq!(guest.sequence, 0);
        assert_eq!(guest.prediction.as_ref().unwrap().world().tick, 1);
        assert_eq!(guest.input_queue_full, 1);
        assert_eq!(
            wire.try_recv()?.message,
            Message::SnapshotAck { sequence: 1 }
        );
        guest.update(&mut sim, 0.06, [0; 4], true)?;
        assert_eq!(
            wire.try_recv()?.message,
            Message::SnapshotAck { sequence: 2 }
        );
        let Message::Input { first, following } = wire.try_recv()?.message else {
            anyhow::bail!("Expected one catch-up batch");
        };
        assert_eq!(following.len() + 1, lan::MAX_INPUTS);
        assert_eq!(first.keys, tap);
        assert_eq!(first.presses[2].sequence, 1);
        assert!(following.iter().all(|&keys| keys == [0; 4]));
        for sequence in 1..=8 {
            expected.predict(sequence, if sequence == 1 { tap } else { [0; 4] })?;
        }
        guest.update(&mut sim, 0., [0; 4], true)?;
        assert!(wire.is_empty());
        assert_eq!(guest.sequence, 8);
        assert_eq!(guest.prediction.as_ref().unwrap().world().tick, 9);
        assert_eq!(
            guest
                .schema
                .capture(guest.prediction.as_ref().unwrap().world(), &Value::Null)?,
            guest.schema.capture(expected.world(), &Value::Null)?,
        );
        let report = guest.trace.report_path();
        drop((guest, host, sim));
        let report: Value = serde_json::from_slice(&fs::read(report)?)?;
        assert_eq!(
            report["input"],
            json!({"commands":8,"batches":1,"queue_full_frames":1})
        );
        fs::remove_dir_all(temp)?;
        Ok(())
    }

    #[test]
    fn scripted_guest_steps_commands_between_authority_updates() -> Result<()> {
        use clap::Parser;
        let (temp, mut sim, host) = test_host()?;
        let script = [[1, 0, 0, 0], [0, 1, 0, 0], [0, 0, 1, 0], [0; 4]];
        fs::write(temp.join("input.json"), serde_json::to_vec(&script)?)?;
        let mut args = Args::parse_from(["game"]);
        args.lan_script = Some(temp.join("input.json"));
        let mut net = Network::new(
            &args,
            false,
            Schema::new(sim.bridge.world()?),
            &sim.log.launch.metadata.roster,
            lan::report::Directory::create(None, &temp, false)?,
        )?;
        let (peer, guest) = pair("guest", 0)?;
        net.connection = Some(guest);
        net.phase = Phase::Countdown;
        net.update(&mut sim, 0.021, [1; 4], false)?;
        assert_eq!(net.script_tick, 0);
        net.phase = Phase::Racing;
        net.update(&mut sim, 0.031, [1; 4], false)?;
        assert_eq!((net.sequence, net.input_batches), (5, 2));
        net.update(&mut sim, 0.01, [1; 4], false)?;
        assert_eq!(sim.bridge.tick, 0);
        let mut received = Vec::new();
        let deadline = Instant::now() + Duration::from_secs(3);
        while received.len() < 6 {
            ensure!(Instant::now() < deadline, "Missing scripted guest inputs");
            // Let the worker drain its two-packet queue, then retry pending
            // commands without adding another command tick.
            net.update(&mut sim, 0., [1; 4], false)?;
            assert_eq!(net.script_tick, net.sequence - 2);
            if let Some(packet) = peer.receive()? {
                let Message::Input { first, following } = packet.message else {
                    anyhow::bail!("Expected scripted input");
                };
                for input in first.commands(&following)? {
                    assert_eq!(input.sequence, received.len() as u64 + 1);
                    received.push(input.keys);
                }
            } else {
                std::thread::yield_now();
            }
        }
        assert_eq!(net.script_tick, 4);
        assert_eq!(net.input_batches, 3);
        assert_eq!(
            received,
            [
                script[0], script[0], script[0], script[1], script[2], script[3]
            ]
        );
        let report = net.trace.report_path();
        drop((net, host, sim, peer));
        let report: Value = serde_json::from_slice(&fs::read(report)?)?;
        assert!(report.get("skipped_snapshot_sends").is_none());
        fs::remove_dir_all(temp)?;
        Ok(())
    }

    #[test]
    fn a_guest_counts_host_silence_from_its_first_race_update() -> Result<()> {
        use clap::Parser;
        let (temp, mut sim, host) = test_host()?;
        let mut net = Network::new(
            &Args::parse_from(["game"]),
            false,
            Schema::new(sim.bridge.world()?),
            &sim.log.launch.metadata.roster,
            lan::report::Directory::create(None, &temp, false)?,
        )?;
        let (peer, guest) = pair("guest", 0)?;
        net.connection = Some(guest);
        net.phase = Phase::Ready;
        // The race scene took longer to load than the host may stay silent.
        net.started -= Duration::from_secs(10);
        net.update(&mut sim, 0.01, [0; 4], true)?;
        net.started -= Duration::from_secs(4);
        net.update(&mut sim, 0.01, [0; 4], true)?;
        net.started -= Duration::from_secs(2);
        let error = net.update(&mut sim, 0.01, [0; 4], true).unwrap_err();
        assert_eq!(format!("{error:#}"), "Host timed out");
        // A failure writes the report at once, before the race ends.
        net.fail(error);
        let report: Value = serde_json::from_slice(&fs::read(net.trace.report_path())?)?;
        assert_eq!(report["error"], "Host timed out");
        drop((net, host, sim, peer));
        fs::remove_dir_all(temp)?;
        Ok(())
    }

    fn reconnect_case(paused: bool) -> Result<()> {
        use clap::Parser;
        use reverserally_net::eos::{
            Status,
            roster::{Control, Driver, Member, Setup, View},
        };
        use std::sync::{Arc, Mutex};
        let (temp, mut sim, mut net) = test_host()?;
        let mut server = net.server.take().unwrap();
        let ids: Vec<_> = (1..=3).map(|n| format!("{n:032x}")).collect();
        let race_assets = host_assets(&match &net.welcome.as_ref().unwrap().message {
            Message::Welcome {
                launch: Some(presentation),
                ..
            } => presentation.launch.clone(),
            _ => unreachable!(),
        })?;
        let pack_hash = assets::sha256(&fs::read(temp.join("car.car"))?);
        let setup = Setup {
            version: 4,
            revision: 7,
            build: build(),
            track: "Track".into(),
            rules: "50 laps".into(),
            assets: race_assets
                .clone()
                .into_iter()
                .map(|mut asset| {
                    if asset.kind == "cars" {
                        asset.kind = "car-packs".into();
                        asset.sha256 = pack_hash.clone();
                    }
                    asset
                })
                .collect(),
            cars: vec![reverserally_net::eos::roster::Car {
                name: "Car".into(),
                index: 0,
                sha256: race_assets[1].sha256.clone(),
            }],
            drivers: sim
                .bridge
                .ids
                .iter()
                .enumerate()
                .map(|(i, id)| Driver {
                    id: id.clone(),
                    name: id.clone(),
                    car: "Car".into(),
                    car_index: 0,
                    primary_color: [255, 110, 26],
                    secondary_color: [230, 235, 240],
                    helmet_color: None,
                    profile: None,
                    member: Some(ids[i].clone()),
                })
                .collect(),
            starting: true,
            editing: false,
            reconnecting: vec![],
            series: None,
        };
        let status = Arc::new(Mutex::new(Status {
            lobby_control: Control {
                enabled: true,
                setup: Some(setup.clone()),
                view: View {
                    public_lobby: false,
                    owner: ids[0].clone(),
                    local: ids[0].clone(),
                    members: ids.clone(),
                    setup: Some(setup.clone()),
                    states: ids
                        .iter()
                        .map(|id| {
                            (
                                id.clone(),
                                Member {
                                    connection: 100,
                                    revision: 7,
                                    build: build(),
                                    ready: true,
                                    error: String::new(),
                                    ..Default::default()
                                },
                            )
                        })
                        .collect(),
                },
                ..Default::default()
            },
            ..Default::default()
        }));
        net.eos_status = Some(status.clone());
        net.lobby_transfer = Some(Arc::new(Mutex::new(LobbyTransfer {
            lobby_assets: load_shared_assets(
                &[temp.join("track.trk"), temp.join("car.car")],
                &setup.assets,
                &Default::default(),
            )?,
            ..Default::default()
        })));
        net.lobby_assignments = setup
            .drivers
            .iter()
            .skip(1)
            .map(|d| (d.member.clone().unwrap(), d.id.clone()))
            .collect();
        let (host, old_guest) = pair(&ids[1], reconnect::generation(7, 100)?)?;
        let (other, other_guest) = pair(&ids[2], reconnect::generation(7, 100)?)?;
        net.add_peer(&mut server, host, 0)?;
        net.add_peer(&mut server, other, 0)?;
        for peer in &mut server.peers {
            peer.admitted = true;
            peer.input.receive(
                &lan::Input {
                    sequence: 40,
                    observed_tick: 0,
                    keys: [1, 0, 0, 0],
                    presses: [lan::Press::default(); 4],
                    active: true,
                    paused: false,
                    ready: true,
                    sent_ms: 0,
                },
                0,
                0,
            )?;
        }
        net.phase = Phase::Racing;
        net.phase_revision = 3;
        sim.arm_start([0; MAX_PLAYERS]);
        sim.advance_realtime(80, [[1, 0, 0, 0]; MAX_PLAYERS])?;
        if paused {
            net.receive_peer(
                &mut server.peers[0],
                &sim,
                Packet::new(Message::Input {
                    first: lan::Input {
                        sequence: 41,
                        observed_tick: sim.bridge.tick,
                        keys: [1; 4],
                        presses: [lan::Press::default(); 4],
                        active: true,
                        paused: true,
                        ready: true,
                        sent_ms: 1,
                    },
                    following: vec![],
                }),
                1,
            )?;
            let inputs = net.host_controls(&mut server, &mut sim, [0; 4], 2)?;
            let mut frame = [[0; 4]; MAX_PLAYERS];
            frame[..inputs.len()].copy_from_slice(&inputs);
            sim.advance_realtime(1, frame)?;
            assert_eq!(sim.current.controllers[1], 2);
            assert!(sim.current.controller_ghosts[1]);
        }
        // A second connection cannot evict a live driver, even with the same identity.
        status
            .lock()
            .unwrap()
            .lobby_control
            .view
            .states
            .get_mut(&ids[1])
            .unwrap()
            .connection = 200;
        let (duplicate, duplicate_guest) = pair(&ids[1], 0)?;
        net.add_peer(&mut server, duplicate, 10)?;
        assert_eq!(server.peers.len(), 2);
        assert_eq!(server.waiting.len(), 1);
        let before_download = net.schema.capture(sim.bridge.world()?, &sim.race)?;
        for asset in &setup.assets {
            let cached = duplicate_guest
                .assets
                .client(duplicate_guest.generation())
                .download(asset, &temp.join("waiting-assets"), &Default::default())?;
            assert!(lan::matches_asset(&fs::read(cached)?, asset)?);
        }
        assert_eq!(
            net.schema.capture(sim.bridge.world()?, &sim.race)?,
            before_download
        );
        let mut duplicate = server.waiting.pop().unwrap();
        duplicate.disconnect();
        drop(duplicate_guest);
        net.reject_peer(&mut server.peers[0], anyhow::anyhow!("connection lost"), 20)?;
        let controls = net.host_controls(&mut server, &mut sim, [0; 4], 21)?;
        assert_eq!(controls[1], [0; 4]);
        assert_eq!(controls[2], [1, 0, 0, 0]);
        let (intruder, intruder_guest) = pair(&"4".repeat(32), reconnect::generation(7, 300)?)?;
        net.add_peer(&mut server, intruder, 21)?;
        assert_eq!(server.waiting.len(), 1);
        assert_eq!(server.peers[0].nonce, 100);
        let before = net.schema.capture(sim.bridge.world()?, &sim.race)?;
        let (host, guest) = pair(&ids[1], reconnect::generation(7, 200)?)?;
        net.add_peer(&mut server, host, 22)?;
        assert_eq!(server.peers.len(), 2);
        let peer = server.peers.last_mut().unwrap();
        assert_eq!(peer.assignment.driver.as_ref(), Some(&sim.bridge.ids[1]));
        assert_eq!(peer.input.sequence, 0);
        assert!(peer.reclaiming);
        net.receive_peer(
            peer,
            &sim,
            Packet::new(Message::Hello {
                protocol: lan::PROTOCOL.into(),
                build: build(),
            }),
            23,
        )?;
        assert_eq!(peer.baseline_tick, sim.bridge.tick);
        // Exercise the real guest admission/restore path against that current Welcome.
        let mut join_args = Args::parse_from(["game"]);
        join_args.data_dir = Some(temp.join("client"));
        join_args.cars_dir = temp.clone();
        join_args.tracks_dir = temp.clone();
        join_args.lan_predict = true;
        join_args.lobby_transfer = Some(Arc::new(Mutex::new(LobbyTransfer {
            guest: Some(guest),
            assets: setup.race_assets(),
            generation: 7,
            ..Default::default()
        })));
        let mut client = super::super::join(&join_args)?;
        #[cfg(feature = "graphics")]
        assert!(client.local_humans().eq([1]));
        let mut client_net = client.network.take().unwrap();
        assert_eq!(client_net.local_slot, 1);
        assert_eq!(client_net.paused, paused);
        assert_eq!(client_net.phase, Phase::Racing);
        assert_eq!(client.bridge.tick, sim.bridge.tick);
        assert_eq!(client_net.accepted_tick, sim.bridge.tick);
        assert_eq!(
            client_net.schema.capture(
                client_net.prediction.as_ref().unwrap().world(),
                &client.race
            )?,
            before
        );
        assert_eq!(net.schema.capture(sim.bridge.world()?, &sim.race)?, before);
        // Two snapshots in one poll can reference one another. Both become valid
        // baselines, while only the newest is expanded for prediction and display.
        let image = net.capture_snapshot(&sim)?;
        let hash = image.hash().to_owned();
        let mut latest = None;
        for sequence in 1..=2 {
            let baseline = (sequence == 2).then_some(1);
            let payload = if baseline.is_some() {
                image.encode(&image)?
            } else {
                // A keyframe patches the admission image from this Welcome.
                let (keyframe, payload) = peer.sender.encode(&image, 23)?.unwrap();
                assert_eq!(keyframe, None);
                payload
            };
            client_net.receive(
                &client,
                Packet {
                    generation: 0,
                    message: Message::Snapshot {
                        sequence,
                        baseline,
                        image_sha256: hash.clone(),
                        tick: sim.bridge.tick,
                        phase: Phase::Racing,
                        countdown_ms: 0,
                        acknowledged: 0,
                        controls: vec![[0; 4]; sim.current.count],
                        echo_ms: 0,
                    },
                    image: payload,
                },
                0,
                &mut latest,
            )?;
            assert_eq!(
                client_net.snapshots.get(sequence).map(|i| i.hash()),
                Some(image.hash())
            );
            assert!(client_net.buffered.is_empty());
        }
        client_net.finish_snapshot(latest.unwrap(), true)?;
        assert_eq!(client_net.buffered.len(), 1);
        let shown = client_net.buffered.front().unwrap();
        assert_eq!(shown.image.rasters(), image.rasters());
        assert_eq!(
            *shown.expanded,
            net.dynamic_state.as_ref().unwrap().expand(&image)?
        );
        assert!(matches!(
            client_net.replication_reply,
            Some(Message::SnapshotAck { sequence: 2 })
        ));

        let input = |tick| Message::Input {
            first: lan::Input {
                sequence: 1,
                observed_tick: tick,
                keys: [0, 1, 0, 0],
                presses: [lan::Press::default(); 4],
                active: true,
                paused,
                ready: true,
                sent_ms: 0,
            },
            following: vec![],
        };
        assert!(
            net.receive_peer(peer, &sim, Packet::new(input(0)), 24)
                .is_err()
        );
        net.receive_peer(peer, &sim, Packet::new(input(sim.bridge.tick)), 24)?;
        assert!(!peer.reclaiming);
        assert!(
            !status
                .lock()
                .unwrap()
                .lobby_control
                .claims
                .available(&ids[1], Instant::now())
        );
        let controls = net.host_controls(&mut server, &mut sim, [0; 4], 25)?;
        assert_eq!(controls[1], if paused { [0; 4] } else { [0, 1, 0, 0] });
        assert_eq!(controls[2], [1, 0, 0, 0]);

        // The same identity can still watch after its driver reservation expires.
        // The old car stays neutral; no spectator input can take ownership of it.
        {
            let mut status = status.lock().unwrap();
            status.lobby_control.claims.disconnect(
                &ids[1],
                Instant::now() - reconnect::WINDOW - Duration::from_secs(1),
            );
            status
                .lobby_control
                .view
                .states
                .get_mut(&ids[1])
                .unwrap()
                .connection = 300;
        }
        let old = server
            .peers
            .iter()
            .position(|p| p.assignment.driver.as_ref() == Some(&sim.bridge.ids[1]))
            .unwrap();
        net.reject_peer(&mut server.peers[old], anyhow::anyhow!("left again"), 26)?;
        let (spectator_host, spectator_guest) = pair(&ids[1], reconnect::generation(7, 300)?)?;
        net.add_peer(&mut server, spectator_host, 27)?;
        let spectator = server.peers.last_mut().unwrap();
        assert!(spectator.assignment.driver.is_none());
        assert!(!spectator.reclaiming);
        net.receive_peer(
            spectator,
            &sim,
            Packet::new(Message::Hello {
                protocol: lan::PROTOCOL.into(),
                build: build(),
            }),
            28,
        )?;
        assert!(
            net.receive_peer(spectator, &sim, Packet::new(input(sim.bridge.tick)), 29)
                .is_err()
        );
        net.receive_peer(spectator, &sim, Packet::new(Message::SpectatorReady), 30)?;
        join_args.data_dir = Some(temp.join("spectator"));
        let mut series_setup = setup.clone();
        let mut awards = reverserally_engine::settings::Points {
            fastest_lap: 100,
            lead_lap: 100,
            most_laps_led: 100,
            ..Default::default()
        };
        awards.positions[0] = 100;
        series_setup.series = Some(reverserally_net::eos::roster::Series {
            id: "championship".into(),
            round: 1,
            total: 2,
            points: vec![0; sim.current.count],
            awards,
            starting_order: Default::default(),
        });
        let spectator_transfer = Arc::new(Mutex::new(LobbyTransfer {
            setup: Some(series_setup),
            guest: Some(spectator_guest),
            assets: setup.race_assets(),
            generation: 7,
            ..Default::default()
        }));
        join_args.lobby_transfer = Some(spectator_transfer.clone());
        let mut watching = super::super::join(&join_args)?;
        #[cfg(feature = "graphics")]
        assert!(watching.local_humans().next().is_none());
        let mut watcher = watching.network.take().unwrap();
        assert!(watcher.spectating);
        assert!(
            watcher.prediction.is_none(),
            "Spectators never predict or drive a car"
        );
        assert_eq!(watching.bridge.tick, sim.bridge.tick);
        assert_eq!(net.schema.capture(sim.bridge.world()?, &sim.race)?, before);
        // The host keeps driving while the spectator loads the Welcome checkpoint.
        // A non-predicting viewer must not interpolate across that entire gap.
        sim.advance_realtime(400, [[1, 0, 1, 0]; MAX_PLAYERS])?;
        let deadline = Instant::now() + Duration::from_secs(3);
        let mut tick = 40;
        while watcher.accepted_sequence == 0 {
            ensure!(
                Instant::now() < deadline,
                "Spectator did not receive a live snapshot"
            );
            net.host_step(&mut server, &mut sim, 0., [0; 4], true, tick)?;
            watcher.update(&mut watching, 0.016, [1; 4], true)?;
            tick += 10;
            std::thread::sleep(Duration::from_millis(1));
        }
        assert_eq!(
            watcher.sequence, 0,
            "Spectating sends no driving commands even with keys held"
        );
        assert_eq!(
            net.host_controls(&mut server, &mut sim, [0; 4], 30)?[1],
            [0; 4]
        );
        assert_eq!(watching.previous.source_tick, watching.current.source_tick);
        assert_eq!(watcher.display_tick, sim.bridge.tick as f64);
        for slot in 0..sim.current.count {
            assert_eq!(
                watching.current.cars[slot].values,
                sim.current.cars[slot].values
            );
        }
        // Continue through turns, a burst delivered without elapsed display time,
        // then a second gap and normal delivery again. Every interpolation pair
        // must contain recent authoritative poses, with bounded clock lag.
        let mut frames = std::collections::BTreeMap::from([(sim.current.source_tick, sim.current)]);
        for (steps, elapsed) in std::iter::repeat_n((5, 0.05), 20)
            .chain(std::iter::repeat_n((5, 0.), 20))
            .chain([(400, 0.05)])
            .chain(std::iter::repeat_n((5, 0.05), 20))
        {
            sim.advance_realtime(steps, [[1, 0, 0, 1]; MAX_PLAYERS])?;
            frames.insert(sim.current.source_tick, sim.current);
            tick += 50;
            let deadline = Instant::now() + Duration::from_secs(3);
            while watcher.accepted_tick < sim.bridge.tick {
                ensure!(
                    Instant::now() < deadline,
                    "Spectator snapshot delivery stalled"
                );
                net.host_step(&mut server, &mut sim, 0., [0; 4], true, tick)?;
                watcher.update(&mut watching, 0., [1; 4], true)?;
                std::thread::sleep(Duration::from_millis(1));
            }
            watcher.display(&mut watching, elapsed)?;
            let delay = 200. / watcher.hz as f64;
            assert!(watcher.accepted_tick as f64 - watcher.display_tick <= 2. * delay);
            assert!(
                watching
                    .current
                    .source_tick
                    .saturating_sub(watching.previous.source_tick) as f64
                    <= delay
            );
            assert!(watcher.display_tick >= watching.previous.source_tick as f64);
            assert!(watcher.display_tick <= watching.current.source_tick as f64);
            for frame in [&watching.previous, &watching.current] {
                for slot in 0..frame.count {
                    assert_eq!(
                        frame.cars[slot].values,
                        frames[&frame.source_tick].cars[slot].values
                    );
                }
            }
            assert_eq!(watcher.sequence, 0);
        }
        net.broadcast_phase(&mut server, Phase::Results)?;
        let deadline = Instant::now() + Duration::from_secs(3);
        while !watcher.peer_finished {
            ensure!(
                Instant::now() < deadline,
                "Spectator did not acknowledge race results"
            );
            net.host_step(&mut server, &mut sim, 0., [0; 4], true, tick)?;
            watcher.update(&mut watching, 0.016, [0; 4], true)?;
            tick += 10;
            std::thread::sleep(Duration::from_millis(1));
        }
        #[cfg(feature = "graphics")]
        {
            assert!(watcher.continue_series(vec![401, 0, 0]).is_err());
            watcher.continue_series(vec![400, 0, 0])?;
            assert_eq!(
                spectator_transfer
                    .lock()
                    .unwrap()
                    .setup
                    .as_ref()
                    .unwrap()
                    .series
                    .as_ref()
                    .unwrap()
                    .points,
                vec![400, 0, 0]
            );
            assert!(spectator_transfer.lock().unwrap().guest.is_some());
        }
        drop((watcher, watching, spectator_transfer));
        drop((
            client_net,
            client,
            net,
            server,
            old_guest,
            other_guest,
            intruder_guest,
            sim,
        ));
        fs::remove_dir_all(temp)?;
        Ok(())
    }
    #[test]
    fn a_driver_leaving_the_lobby_cancels_the_start_for_every_guest() -> Result<()> {
        use clap::Parser;
        use reverserally_net::eos::{
            Status,
            roster::{Control, View},
        };
        use std::sync::{Arc, Mutex};
        let (temp, mut sim, mut net) = test_host()?;
        let mut server = net.server.take().unwrap();
        let ids: Vec<_> = (1..=3).map(|n| format!("{n:032x}")).collect();
        let (stays, _stays_guest) = pair(&ids[1], 0)?;
        let (leaves, _leaves_guest) = pair(&ids[2], 0)?;
        net.add_peer(&mut server, stays, 0)?;
        net.add_peer(&mut server, leaves, 0)?;
        for peer in &mut server.peers {
            peer.admitted = true;
        }
        let status = Arc::new(Mutex::new(Status {
            lobby_control: Control {
                view: View {
                    members: ids.clone(),
                    ..Default::default()
                },
                ..Default::default()
            },
            ..Default::default()
        }));
        net.eos_status = Some(status.clone());
        let transfer = Arc::new(Mutex::new(LobbyTransfer::default()));
        net.lobby_transfer = Some(transfer.clone());
        net.lobby_assignments = server
            .peers
            .iter()
            .zip(&ids[1..])
            .map(|(p, id)| (id.clone(), p.assignment.driver.clone().unwrap()))
            .collect();
        // Every assigned member is still in the lobby, or the view is unread.
        net.cancel_for_departures(&mut server, 0)?;
        status.lock().unwrap().lobby_control.view.members.clear();
        net.cancel_for_departures(&mut server, 0)?;
        assert!(net.cancelled.is_none());
        status.lock().unwrap().lobby_control.view.members = ids[..2].to_vec();
        let now = net.now();
        net.cancel_for_departures(&mut server, now)?;
        let reason = "a driver left the lobby".to_owned();
        assert_eq!(net.cancelled, Some((reason.clone(), now)));
        for peer in &server.peers {
            assert_eq!(
                peer.events.back(),
                Some(&Message::StartCancelled {
                    reason: reason.clone()
                })
            );
        }
        net.server = Some(server);
        assert!(!net.start_cancelled());
        // The next host step sends the notice instead of waiting for drivers.
        net.update_host(&mut sim, 0.01, [0; 4], false, now)?;
        assert!(
            net.status
                .starts_with("Start cancelled: a driver left the lobby")
        );
        assert_eq!(net.phase, Phase::Waiting);
        let server = net.server.as_mut().unwrap();
        assert!(server.events_delivered());
        assert!(net.start_cancelled());
        // Only the healthy connection goes back; the departed peer's closes.
        #[cfg(feature = "graphics")]
        {
            let server = net.server.as_mut().unwrap();
            server.peers[1].failed = Some("EOS lobby member departed".into());
            assert_eq!(server.take_connections(true).len(), 1);
        }

        // A guest of that lobby takes the notice before its countdown only.
        let mut args = Args::parse_from(["game"]);
        args.lobby_transfer = Some(transfer.clone());
        let reports = lan::report::Directory::create(None, &temp.join("guest"), false)?;
        let mut guest = Network::new(
            &args,
            false,
            Schema::new(sim.bridge.world()?),
            &sim.log.launch.metadata.roster,
            reports,
        )?;
        let notice = || {
            Packet::new(Message::StartCancelled {
                reason: reason.clone(),
            })
        };
        guest.announced_phase = Phase::Countdown;
        assert!(guest.receive(&sim, notice(), 5, &mut None).is_err());
        guest.announced_phase = Phase::Ready;
        guest.phase = Phase::Ready;
        guest.receive(&sim, notice(), 5, &mut None)?;
        assert!(guest.start_cancelled());
        guest.error = Some("lost".into());
        assert!(!guest.start_cancelled());
        drop((net, guest));
        fs::remove_dir_all(temp)?;
        Ok(())
    }
    #[cfg(feature = "graphics")]
    #[test]
    fn acknowledged_guest_returns_connection_without_race_drop_closing_it() -> Result<()> {
        use clap::Parser;
        use std::sync::{Arc, Mutex};
        let root = std::path::PathBuf::from(env!("GAME_ROOT"));
        let temp = std::env::temp_dir().join(format!(
            "rr-retained-guest-{}",
            reverserally_engine::profiles::new_id()
        ));
        fs::create_dir(&temp)?;
        let session = reverserally_engine::session::Session::new(
            &json!({
                "car":root.join("assets/cars/RR/ReverseRally.car"), "car_index":0,
                "track":root.join("assets/tracks/RR/kaward.trk"),
                "palette":root.join("assets/palettes/RR/ReverseRally.pal"), "no_scenery":true,
            }),
            &temp,
        )?;
        let transfer = Arc::new(Mutex::new(LobbyTransfer {
            generation: 7,
            ..Default::default()
        }));
        let mut args = Args::parse_from(["game"]);
        args.lobby_transfer = Some(transfer.clone());
        let reports = lan::report::Directory::create(None, &temp, false)?;
        let mut net = Network::new(
            &args,
            false,
            Schema::new(&session.world),
            &session.launch(&json!({}))?.0.metadata.roster,
            reports,
        )?;
        let listener = TcpListener::bind("127.0.0.1:0")?;
        let socket = TcpStream::connect(listener.local_addr()?)?;
        let (peer, _) = listener.accept()?;
        let host = Connection::new(peer, lan::transport::Peer::Client)?;
        let guest = Connection::new(socket, lan::transport::Peer::Host)?;
        guest.begin_race(7)?;
        host.begin_race(7)?;
        net.connection = Some(guest);
        net.phase = Phase::Results;
        assert!(net.return_to_lobby().is_err());
        assert!(net.connection.is_some());
        net.peer_finished = true;
        net.return_to_lobby()?;
        let counters = net.final_counts.clone();
        assert!(net.return_to_lobby().is_err());
        assert_eq!(net.final_counts, counters);
        drop(net);
        let guest = transfer.lock().unwrap().guest.take().unwrap();
        assert!(transfer.lock().unwrap().returned);
        // The race destructor must not send Bye or stop the retained worker.
        host.begin_race(8)?;
        guest.begin_race(8)?;
        guest.send(Packet::new(Message::Hello {
            protocol: lan::PROTOCOL.into(),
            build: build(),
        }))?;
        let started = Instant::now();
        loop {
            if let Some(packet) = host.receive()? {
                assert_eq!(packet.generation, 8);
                assert!(matches!(packet.message, Message::Hello { .. }));
                break;
            }
            ensure!(
                started.elapsed() < Duration::from_secs(5),
                "Retained connection did not survive race shutdown"
            );
            std::thread::sleep(Duration::from_millis(1));
        }
        drop((host, guest));
        fs::remove_dir_all(temp)?;
        Ok(())
    }
    #[test]
    fn loading_deadline_survives_all_peers_leaving_and_cannot_be_extended() {
        let ownership = Ownership::new(&["host".into(), "guest".into()]).unwrap();
        let mut server = Server::new(ownership);
        server.check_loading(100_000).unwrap(); // Unsealed lobby has its own invitation expiry.
        server.start_loading(100, 1000);
        server.start_loading(900, 1000);
        server.check_loading(1099).unwrap();
        assert!(server.peers.is_empty());
        assert!(server.check_loading(1100).is_err());
    }
}
