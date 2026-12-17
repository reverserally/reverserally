//! Main-thread private lobby service; each member has an independent bounded codec.
use super::{Invitation, InvitationFile, Options, Status};
use crate::{
    eos_sdk::lobby::Lobby,
    lan::transport::{Connection, Peer},
};
use anyhow::{Result, ensure};
use std::{
    cell::RefCell,
    collections::{BTreeMap, BTreeSet},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, SyncSender, TrySendError},
    },
    time::{Duration, Instant},
};

pub(crate) struct Endpoint {
    outgoing: Receiver<Vec<u8>>,
    incoming: SyncSender<(u8, Vec<u8>)>,
    stop: Arc<AtomicBool>,
    failure: Arc<Mutex<Option<String>>>,
    status: Arc<Mutex<Status>>,
    sending: Option<Vec<u8>>,
    received: std::collections::VecDeque<(u8, Vec<u8>)>,
    connecting: Option<Instant>,
    draining: Option<Instant>,
    ping: super::ping::Ping,
    pong_at: Option<Instant>,
}
impl Endpoint {
    pub(crate) fn new(
        outgoing: Receiver<Vec<u8>>,
        incoming: SyncSender<(u8, Vec<u8>)>,
        stop: Arc<AtomicBool>,
        failure: Arc<Mutex<Option<String>>>,
        status: Arc<Mutex<Status>>,
    ) -> Self {
        Self {
            outgoing,
            incoming,
            stop,
            failure,
            status,
            sending: None,
            received: Default::default(),
            connecting: Some(Instant::now()),
            draining: None,
            ping: Default::default(),
            pong_at: None,
        }
    }
    fn fail(&self, message: &str) {
        *self.failure.lock().unwrap() = Some(message.into());
        self.stop.store(true, Ordering::Relaxed);
    }
}
impl Drop for Endpoint {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}
struct Request {
    options: Options,
    capacity: u32,
    accepted: Option<SyncSender<Connection>>,
    guest: Option<Endpoint>,
    stop: Arc<AtomicBool>,
    sealed: Arc<AtomicBool>,
    failure: Arc<Mutex<Option<String>>>,
    status: Arc<Mutex<Status>>,
}
static REQUEST: Mutex<Option<Request>> = Mutex::new(None);
thread_local! { static ACTIVE: RefCell<Option<Active>> = const { RefCell::new(None) }; }

/// Retain through the race: dropping this owner destroys the private lobby.
pub struct Host {
    accepted: Receiver<Connection>,
    stop: Arc<AtomicBool>,
    sealed: Arc<AtomicBool>,
    failure: Arc<Mutex<Option<String>>>,
    pub status: Arc<Mutex<Status>>,
}
impl Host {
    pub fn open(options: Options, capacity: u32) -> Result<Self> {
        ensure!(
            options.invitation.is_none(),
            "Host cannot join another lobby"
        );
        let (tx, accepted) = mpsc::sync_channel(crate::lan::GUEST_LIMIT);
        let stop = Arc::new(AtomicBool::new(false));
        let sealed = Arc::new(AtomicBool::new(false));
        let failure = Arc::new(Mutex::new(None));
        let status = Arc::new(Mutex::new(Status::default()));
        request(Request {
            options,
            capacity,
            accepted: Some(tx),
            guest: None,
            stop: stop.clone(),
            sealed: sealed.clone(),
            failure: failure.clone(),
            status: status.clone(),
        })?;
        Ok(Self {
            accepted,
            stop,
            sealed,
            failure,
            status,
        })
    }
    pub fn check(&self) -> Result<()> {
        if let Some(error) = self.failure.lock().unwrap().as_ref() {
            anyhow::bail!("{error}");
        }
        Ok(())
    }
    pub fn accept(&self) -> Result<Option<Connection>> {
        self.check()?;
        Ok(self.accepted.try_recv().ok())
    }
    pub fn seal(&self) {
        self.sealed.store(true, Ordering::Relaxed);
    }
    /// Reopen the lobby after race `generation`: `finished` after its results,
    /// otherwise after a start the host cancelled.
    pub fn reopen(&self, generation: u64, finished: bool) -> Result<()> {
        self.check()?;
        let mut status = self.status.lock().unwrap();
        let setup = status
            .lobby_control
            .setup
            .as_mut()
            .ok_or_else(|| anyhow::anyhow!("Missing lobby setup"))?;
        if finished {
            setup.finish_race(generation)?;
        } else {
            setup.cancel_start(generation)?;
        }
        drop(status);
        self.sealed.store(false, Ordering::Relaxed);
        Ok(())
    }
    pub fn close(&self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}
impl Drop for Host {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}
pub(crate) fn join(options: Options) -> Result<Connection> {
    let (connection, endpoint) = Connection::eos_member(Peer::Host)?;
    request(Request {
        options,
        capacity: crate::lan::MEMBER_LIMIT as u32,
        accepted: None,
        stop: endpoint.stop.clone(),
        sealed: Arc::new(AtomicBool::new(false)),
        failure: endpoint.failure.clone(),
        status: endpoint.status.clone(),
        guest: Some(endpoint),
    })?;
    Ok(connection)
}
fn request(request: Request) -> Result<()> {
    let mut pending = REQUEST.lock().unwrap();
    ensure!(pending.is_none(), "Another private lobby is starting");
    *pending = Some(request);
    Ok(())
}
pub(crate) fn active() -> bool {
    ACTIVE.with(|a| a.borrow().is_some())
        || REQUEST
            .lock()
            .unwrap()
            .as_ref()
            .is_some_and(|r| !r.stop.load(Ordering::Relaxed))
}
pub(crate) fn tick() {
    ACTIVE.with(|slot| {
        let mut slot = slot.borrow_mut();
        if slot.is_none()
            && let Some(request) = REQUEST.lock().unwrap().take()
        {
            let failure = request.failure.clone();
            match Active::open(request) {
                Ok(active) => *slot = Some(active),
                Err(error) => {
                    *failure.lock().unwrap() = Some(format!("{error:#}"));
                }
            }
        }
        if let Some(active) = slot.as_mut() {
            match active.tick() {
                Ok(true) => {
                    slot.take();
                }
                Ok(false) => {}
                Err(error) => {
                    let message = format!("{error:#}");
                    *active.request.failure.lock().unwrap() = Some(message.clone());
                    for endpoint in active.peers.values() {
                        endpoint.fail(&message);
                    }
                    active.attempt.outcome = if active.request.status.lock().unwrap().race_completed
                        && active.lobby.peer_departed()
                    {
                        "completed"
                    } else {
                        "failed"
                    };
                    active.request.stop.store(true, Ordering::Relaxed);
                    active.lobby.begin_close();
                    // Continue ticking asynchronous leave/destroy before releasing the SDK.
                    active.draining.get_or_insert_with(Instant::now);
                }
            }
        }
    });
}
pub(crate) fn shutdown() {
    REQUEST.lock().unwrap().take();
    ACTIVE.with(|a| {
        if let Some(a) = a.borrow().as_ref() {
            a.request.stop.store(true, Ordering::Relaxed);
        }
    });
    let started = Instant::now();
    while active() && started.elapsed() < Duration::from_secs(5) {
        tick();
        super::service::pump_native_events_if_needed(crate::eos_sdk::pump_events);
        std::thread::sleep(Duration::from_millis(5));
    }
    ACTIVE.with(|a| {
        a.borrow_mut().take();
    });
}
struct Active {
    lobby: Lobby,
    request: Request,
    peers: BTreeMap<usize, Endpoint>,
    known: BTreeSet<usize>,
    incarnations: BTreeMap<usize, u64>,
    started: Instant,
    draining: Option<Instant>,
    socket: String,
    invitation: Option<InvitationFile>,
    announced: bool,
    cursor: usize,
    attempt: super::attempt::Attempt,
}
impl Active {
    fn open(request: Request) -> Result<Self> {
        let socket = request
            .options
            .invitation
            .as_ref()
            .map(|i| Ok(i.socket.clone()))
            .unwrap_or_else(Invitation::socket)?;
        let (mut attempt, events) = super::attempt::Attempt::create(
            &request.options.diagnostics_root,
            request.accepted.is_some(),
        )?;
        let mut lobby = Lobby::open(&request.options, &socket, request.capacity)?;
        lobby.client.retain_timeline(events);
        attempt.enable_p2p_log(&mut lobby.client, request.options.p2p_log)?;
        attempt.outcome = "stopped";
        Ok(Self {
            lobby,
            request,
            peers: BTreeMap::new(),
            known: BTreeSet::new(),
            incarnations: BTreeMap::new(),
            started: Instant::now(),
            draining: None,
            socket,
            invitation: None,
            announced: false,
            cursor: 0,
            attempt,
        })
    }
    fn tick(&mut self) -> Result<bool> {
        {
            let mut status = self.request.status.lock().unwrap();
            if let Err(error) = self.lobby.metadata_tick(&mut status.lobby_control) {
                status.lobby_control.error = Some(format!("{error:#}"));
            }
        }
        if self.request.stop.load(Ordering::Relaxed) {
            let since = *self.draining.get_or_insert_with(Instant::now);
            if since.elapsed() >= Duration::from_millis(750) || self.peers.is_empty() {
                self.invitation.take();
                self.request.status.lock().unwrap().invitation = None;
                self.lobby.begin_close();
                // Tick pending create/join too, then close its eventual result.
                let _ = self.lobby.tick();
                self.lobby.begin_close();
                return Ok(self.lobby.closed() || since.elapsed() >= Duration::from_secs(4));
            }
        }
        self.lobby.tick()?;
        if !self.announced {
            ensure!(
                self.started.elapsed() < Duration::from_secs(60),
                "Private lobby login/create/join timed out"
            );
            if let Some(id) = self.lobby.id() {
                self.announced = true;
                if self.request.accepted.is_some() {
                    let invitation = Invitation {
                        host: self.lobby.client.local_id()?.unwrap(),
                        socket: self.socket.clone(),
                        lobby: Some(id.into()),
                    }
                    .encode();
                    if let Some(path) = &self.request.options.invite_out {
                        self.invitation =
                            Some(InvitationFile::create(path.clone(), invitation.clone())?);
                    }
                    eprintln!("Private EOS lobby ready. Invitation: {invitation}");
                    self.request.status.lock().unwrap().invitation = Some(invitation);
                }
            }
        }
        if !self.announced {
            self.request.status.lock().unwrap().diagnostics = self.lobby.summary();
            return Ok(false);
        }
        let persistent = self.request.status.lock().unwrap().lobby_control.enabled;
        if self.request.sealed.load(Ordering::Relaxed) && !persistent {
            self.invitation.take();
            self.request.status.lock().unwrap().invitation = None;
        } else {
            ensure!(
                self.started.elapsed().as_millis()
                    < crate::lan::private::INVITE_LIFETIME_MS as u128
                    || self.request.accepted.is_none()
                    || persistent,
                "Private lobby invitation expired; host again"
            );
        }
        let view = self
            .request
            .status
            .lock()
            .unwrap()
            .lobby_control
            .view
            .clone();
        // Metadata is signed by EOS membership, never supplied by a Hello. Keep
        // the previous nonce after a transport fails, allowing exactly one retry
        // for each fresh authenticated connection identity.
        for (&id, previous) in &mut self.incarnations {
            let member = self.lobby.user_text(id)?;
            if view.members.contains(&member)
                && let Some(state) = view.states.get(&member)
                && state.connection != *previous
                && state.connection > 0
            {
                if *previous == 0 {
                    *previous = state.connection;
                } else if self.lobby.recover_retired(id) {
                    *previous = state.connection;
                    self.known.remove(&id);
                }
            }
        }
        for id in self.lobby.take_rejoined() {
            if let Some(endpoint) = self.peers.remove(&id) {
                endpoint.fail("EOS member opened a new connection");
            }
            self.known.remove(&id);
        }
        for id in self.lobby.peer_ids() {
            self.incarnations.entry(id).or_insert_with(|| {
                self.lobby
                    .user_text(id)
                    .ok()
                    .and_then(|id| view.states.get(&id))
                    .map_or(0, |state| state.connection)
            });
            if !self.known.insert(id) {
                continue;
            }
            if self.request.sealed.load(Ordering::Relaxed) && !persistent {
                self.lobby.close_peer(id)?;
                continue;
            }
            let endpoint = if let Some(accepted) = &self.request.accepted {
                let (connection, endpoint) = Connection::eos_member(Peer::Client)?;
                connection
                    .eos_status
                    .as_ref()
                    .unwrap()
                    .lock()
                    .unwrap()
                    .member_id = Some(self.lobby.user_text(id)?);
                if let Err(error) = accepted.try_send(connection) {
                    // Do not join a codec worker (which ticks the service) while
                    // holding the service's main-thread borrow.
                    let (TrySendError::Full(mut connection)
                    | TrySendError::Disconnected(mut connection)) = error;
                    connection.disconnect();
                    self.lobby.close_peer(id)?;
                    continue;
                }
                endpoint
            } else {
                self.request
                    .guest
                    .take()
                    .ok_or_else(|| anyhow::anyhow!("Duplicate EOS lobby host connection"))?
            };
            self.peers.insert(id, endpoint);
        }
        let mut ids: Vec<_> = self.peers.keys().copied().collect();
        if !ids.is_empty() {
            let len = ids.len();
            ids.rotate_left(self.cursor % len);
            self.cursor = self.cursor.wrapping_add(1);
        }
        let mut removed = Vec::new();
        for id in ids {
            let endpoint = self.peers.get_mut(&id).unwrap();
            let Some(diagnostics) = self.lobby.diagnostics(id) else {
                endpoint.fail("EOS lobby member departed");
                removed.push(id);
                continue;
            };
            endpoint.status.lock().unwrap().diagnostics = diagnostics.clone();
            if diagnostics.network.is_some() && self.request.accepted.is_none() {
                if let Some(bytes) = endpoint.ping.request(Instant::now()) {
                    let _ = self.lobby.send_channel(id, super::ping::CHANNEL, &bytes);
                }
                endpoint.status.lock().unwrap().host_ping = endpoint.ping.clone();
            }
            while let Some(packet) = endpoint.received.pop_front() {
                match endpoint.incoming.try_send(packet) {
                    Ok(()) => {}
                    Err(TrySendError::Full(packet)) => {
                        endpoint.received.push_front(packet);
                        break;
                    }
                    Err(TrySendError::Disconnected(_)) => {
                        removed.push(id);
                        break;
                    }
                }
            }
            if let Some(reason) = diagnostics.close_reason {
                endpoint.fail(&format!("EOS member connection closed: {reason}"));
                removed.push(id);
                continue;
            }
            if endpoint.stop.load(Ordering::Relaxed)
                && endpoint.draining.get_or_insert_with(Instant::now).elapsed()
                    > Duration::from_secs(1)
            {
                removed.push(id);
                continue;
            }
            if diagnostics.network.is_some() {
                endpoint.connecting = None;
            } else if endpoint
                .connecting
                .get_or_insert_with(Instant::now)
                .elapsed()
                > Duration::from_secs(60)
            {
                endpoint.fail("EOS member connection timed out");
                removed.push(id);
                continue;
            }
            // One small batch per member per round. A backpressured member never
            // prevents attempts to send to other members.
            for _ in 0..16 {
                if endpoint.sending.is_none() {
                    endpoint.sending = endpoint.outgoing.try_recv().ok();
                }
                let Some(bytes) = &endpoint.sending else {
                    break;
                };
                match self.lobby.send(id, bytes) {
                    Ok(true) => endpoint.sending = None,
                    Ok(false) => break,
                    Err(error) => {
                        endpoint.fail(&format!("{error:#}"));
                        removed.push(id);
                        break;
                    }
                }
            }
        }
        for _ in 0..256 {
            let Some((id, channel, bytes)) = self.lobby.receive()? else {
                break;
            };
            if let Some(endpoint) = self.peers.get_mut(&id) {
                if channel == super::ping::CHANNEL {
                    let now = Instant::now();
                    if self.request.accepted.is_some() {
                        // Bound echo work independently of a peer's game traffic.
                        if bytes.first() == Some(&0)
                            && endpoint
                                .pong_at
                                .is_none_or(|at| now.duration_since(at) >= Duration::from_secs(1))
                            && let Some(reply) = endpoint.ping.receive(&bytes, now)
                        {
                            endpoint.pong_at = Some(now);
                            let _ = self.lobby.send_channel(id, super::ping::CHANNEL, &reply);
                        }
                    } else if bytes.first() == Some(&1) {
                        endpoint.ping.receive(&bytes, now);
                        endpoint.status.lock().unwrap().host_ping = endpoint.ping.clone();
                    }
                    continue;
                }
                if endpoint.received.len() == 2048 {
                    endpoint.fail("EOS member receive queue exceeded its bound");
                    removed.push(id);
                } else {
                    endpoint.received.push_back((channel, bytes));
                }
            }
        }
        removed.sort_unstable();
        removed.dedup();
        for id in removed {
            self.peers.remove(&id);
            self.known.remove(&id);
            self.lobby.close_peer(id)?;
        }
        self.incarnations.retain(|id, _| {
            self.peers.contains_key(id)
                || self
                    .lobby
                    .user_text(*id)
                    .is_ok_and(|id| view.members.contains(&id))
        });
        self.known.retain(|id| self.incarnations.contains_key(id));
        if self.request.accepted.is_some() {
            self.request.status.lock().unwrap().diagnostics = self.lobby.summary();
        }
        Ok(false)
    }
}
impl Drop for Active {
    fn drop(&mut self) {
        let diagnostics = self.lobby.summary();
        self.attempt.diagnostics = Some(diagnostics.clone());
        if self.request.accepted.is_some() {
            self.request.status.lock().unwrap().diagnostics = diagnostics;
        }
        if self.attempt.outcome == "stopped" && self.request.status.lock().unwrap().race_completed {
            self.attempt.outcome = "completed";
        }
        for peer in self.peers.values() {
            peer.stop.store(true, Ordering::Relaxed);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lan::{Message, Packet};
    #[test]
    fn lobby_hello_is_queued_before_connection_established() -> Result<()> {
        let (guest, endpoint) = Connection::eos_member(Peer::Host)?;
        guest.send(Packet::new(Message::Hello {
            protocol: crate::lan::PROTOCOL.into(),
            build: "connecting-guest".into(),
        }))?;
        // No established callback: the service must still receive the initial
        // handshake so it can queue it for the authenticated lobby owner.
        let bytes = endpoint.outgoing.recv_timeout(Duration::from_secs(2))?;
        assert!(!bytes.is_empty());
        assert!(
            endpoint
                .status
                .lock()
                .unwrap()
                .diagnostics
                .network
                .is_none()
        );
        assert!(endpoint.outgoing.try_recv().is_err());
        Ok(())
    }
    #[test]
    fn three_eos_codecs_keep_identity_routes_independent_when_one_peer_fails() -> Result<()> {
        let mut pairs = Vec::new();
        for index in 0..3 {
            let (host, host_wire) = Connection::eos_member(Peer::Client)?;
            let (guest, guest_wire) = Connection::eos_member(Peer::Host)?;
            host_wire.status.lock().unwrap().diagnostics.network = Some("direct");
            guest_wire.status.lock().unwrap().diagnostics.network = Some("direct");
            guest.send(Packet::new(Message::Hello {
                protocol: crate::lan::PROTOCOL.into(),
                build: format!("member-{index}"),
            }))?;
            pairs.push((host, host_wire, guest, guest_wire));
        }
        let mut seen = [false; 3];
        let started = Instant::now();
        while !seen.iter().all(|s| *s) {
            ensure!(
                started.elapsed() < Duration::from_secs(3),
                "Independent codecs did not deliver"
            );
            for (index, (host, host_wire, _, guest_wire)) in pairs.iter_mut().enumerate() {
                while let Ok(bytes) = guest_wire.outgoing.try_recv() {
                    host_wire.incoming.try_send((0, bytes))?;
                }
                if let Some(packet) = host.receive()? {
                    let Message::Hello { build, .. } = packet.message else {
                        panic!("Wrong packet route");
                    };
                    assert_eq!(build, format!("member-{index}"));
                    seen[index] = true;
                }
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        pairs[0].1.fail("member left");
        for (_, _, guest, _) in pairs.iter().skip(1) {
            guest.send(Packet::new(Message::SnapshotAck { sequence: 17 }))?;
        }
        let mut remaining = [false; 2];
        while !remaining.iter().all(|s| *s) {
            ensure!(
                started.elapsed() < Duration::from_secs(3),
                "A failed peer stalled healthy peers"
            );
            for (index, (host, host_wire, _, guest_wire)) in pairs.iter_mut().skip(1).enumerate() {
                while let Ok(bytes) = guest_wire.outgoing.try_recv() {
                    host_wire.incoming.try_send((0, bytes))?;
                }
                if let Some(packet) = host.receive()? {
                    assert!(matches!(
                        packet.message,
                        Message::SnapshotAck { sequence: 17 }
                    ));
                    remaining[index] = true;
                }
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        assert!(pairs[1].1.failure.lock().unwrap().is_none());
        assert!(pairs[2].1.failure.lock().unwrap().is_none());
        // Close each wire before its connection: a closed wire stops the worker
        // at once, while an open one would hold each close for its 500 ms drain.
        for (host, host_wire, guest, guest_wire) in pairs {
            drop((host_wire, guest_wire));
            drop((host, guest));
        }
        Ok(())
    }
}
