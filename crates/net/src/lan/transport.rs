//! Socket IO and compression stay off the presentation/physics thread.
use super::{Message, Packet};
mod eos;
use anyhow::{Context, Result, ensure};
use crossbeam_channel as ordered;
use std::{
    io::{Read, Write},
    net::{Shutdown, TcpStream},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicU64, Ordering},
        mpsc::{self, Receiver, SyncSender, TryRecvError, TrySendError},
    },
    thread,
    time::{Duration, Instant},
};

const MAX_WIRE: usize = 32 * 1024 * 1024;
const MAX_RAW: usize = 64 * 1024 * 1024;
const MAX_CONTROL: usize = 4096;
const ORDERED_SLOTS: usize = 2;
/// A snapshot's header and payload: compact state and raster page patches.
const MAX_STATE: usize = super::state::MAX_PAYLOAD + MAX_CONTROL;
const _: () = assert!(MAX_STATE <= MAX_RAW && MAX_WIRE + 12 <= super::datagram::MAX_MESSAGE);
const BYTE_BUDGET: u64 = 64 * 1024 * 1024;

#[derive(Clone, Copy)]
pub enum Peer {
    Host,
    Client,
}

#[derive(Default)]
struct Budget {
    epoch: u64,
    messages: u64,
    bytes: u64,
}
impl Budget {
    // The packet itself costs one message. Charge any remaining commands
    // individually so batching cannot multiply the host's input work limit.
    fn charge_following(&mut self, now: u64, message: &Message) -> Result<()> {
        if let Message::Input { following, .. } = message {
            self.charge(now, following.len() as u64, 0)?;
        }
        Ok(())
    }

    fn charge(&mut self, now: u64, messages: u64, bytes: usize) -> Result<()> {
        if now / 1000 != self.epoch {
            *self = Self {
                epoch: now / 1000,
                ..Self::default()
            };
        }
        self.messages += messages;
        self.bytes += bytes as u64;
        ensure!(
            self.messages <= 500 && self.bytes <= BYTE_BUDGET,
            "LAN peer exceeded per-second message or byte budget"
        );
        Ok(())
    }
}

struct Outgoing {
    assets: super::sharing::Endpoint,
    generation: Arc<AtomicU64>,
    ordered: ordered::Receiver<Packet>,
    snapshot: Arc<Mutex<Option<Packet>>>,
}
struct Scheduled {
    wire: Vec<u8>,
    snapshot: bool,
    queued_ms: u64,
}

#[derive(Default)]
pub struct Counters {
    pub dropped_packets: AtomicU64,
    pub sent_bytes: AtomicU64,
    pub received_bytes: AtomicU64,
    pub sent_packets: AtomicU64,
    pub received_packets: AtomicU64,
    pub coalesced_snapshots: AtomicU64,
    pub peak_scheduled_bytes: AtomicU64,
    pub peak_queue_age_ms: AtomicU64,
    pub encode_us: AtomicU64,
    pub decode_us: AtomicU64,
    pub raw_sent_bytes: AtomicU64,
}
pub struct Connection {
    pub assets: super::sharing::Endpoint,
    opened: Instant,
    generation: Arc<AtomicU64>,
    pub eos_status: Option<Arc<Mutex<crate::eos::Status>>>,
    outgoing: ordered::Sender<Packet>,
    snapshot: Arc<Mutex<Option<Packet>>>,
    incoming: Receiver<Result<Packet>>,
    stop: Arc<AtomicBool>,
    failure: Arc<Mutex<Option<String>>>,
    worker: Option<thread::JoinHandle<()>>,
    pub counters: Arc<Counters>,
}
impl Connection {
    pub fn new(stream: TcpStream, peer: Peer) -> Result<Self> {
        Self::impaired(stream, super::impairment::Config::default(), peer)
    }
    pub fn impaired(
        stream: TcpStream,
        config: super::impairment::Config,
        peer: Peer,
    ) -> Result<Self> {
        Self::secured(stream, config, peer, None)
    }
    pub fn secured(
        stream: TcpStream,
        config: super::impairment::Config,
        peer: Peer,
        security: Option<snow::TransportState>,
    ) -> Result<Self> {
        config.validate()?;
        stream.set_nodelay(true)?;
        stream.set_nonblocking(true)?;
        let (outgoing, rx) = ordered::bounded(ORDERED_SLOTS);
        let (tx, incoming) = mpsc::sync_channel(2);
        let snapshot = Arc::new(Mutex::new(None));
        let worker_snapshot = snapshot.clone();
        let stop = Arc::new(AtomicBool::new(false));
        let worker_stop = stop.clone();
        let failure = Arc::new(Mutex::new(None));
        let worker_failure = failure.clone();
        let counters = Arc::new(Counters::default());
        let generation = Arc::new(AtomicU64::new(0));
        let worker_generation = generation.clone();
        let worker_counters = counters.clone();
        let assets = super::sharing::Endpoint::default();
        let worker_assets = assets.clone();
        let worker = thread::Builder::new()
            .name("lan-transport".into())
            .spawn(move || {
                let outgoing = Outgoing {
                    assets: worker_assets,
                    generation: worker_generation,
                    ordered: rx,
                    snapshot: worker_snapshot,
                };
                let result = pump(
                    &stream,
                    outgoing,
                    &tx,
                    &worker_stop,
                    &worker_counters,
                    config,
                    (peer, security),
                );
                if let Err(error) = result {
                    *worker_failure.lock().unwrap() = Some(format!("{error:#}"));
                    let _ = tx.try_send(Err(error));
                } else if worker_stop.load(Ordering::Relaxed) {
                    // An immediate full close with unread input can send TCP RST
                    // on Windows and discard the acknowledgement just written.
                    let _ = stream.shutdown(Shutdown::Write);
                    let deadline = Instant::now();
                    let mut scratch = [0; 4096];
                    let mut reader = &stream;
                    while deadline.elapsed() < Duration::from_millis(500) {
                        match reader.read(&mut scratch) {
                            Ok(0) => break,
                            Ok(_) => {}
                            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                                thread::sleep(Duration::from_millis(1));
                            }
                            Err(_) => break,
                        }
                    }
                }
                let _ = stream.shutdown(Shutdown::Both);
                worker_stop.store(true, Ordering::Relaxed);
            })?;
        Ok(Self {
            assets,
            opened: Instant::now(),
            generation,
            eos_status: None,
            outgoing,
            snapshot,
            incoming,
            stop,
            failure,
            worker: Some(worker),
            counters,
        })
    }
    /// Counters span the retained connection, including time between races.
    pub fn age_ms(&self) -> u64 {
        self.opened.elapsed().as_millis() as u64
    }
    /// Only this connection produces ordered messages. Until its next send the
    /// worker can free slots, but nothing else can take an available slot.
    pub fn ordered_ready(&self) -> bool {
        !self.outgoing.is_full()
    }

    /// Drive both sides of the actual queues without a concurrent socket worker.
    #[cfg(any(test, feature = "test-support"))]
    pub fn test_queue() -> (Self, SyncSender<Result<Packet>>, ordered::Receiver<Packet>) {
        let (outgoing, rx) = ordered::bounded(ORDERED_SLOTS);
        let (tx, incoming) = mpsc::sync_channel(2);
        let connection = Self {
            assets: crate::lan::sharing::Endpoint::default(),
            opened: Instant::now(),
            generation: Arc::new(AtomicU64::new(0)),
            eos_status: None,
            outgoing,
            incoming,
            snapshot: Arc::new(Mutex::new(None)),
            stop: Arc::new(AtomicBool::new(false)),
            failure: Arc::new(Mutex::new(None)),
            worker: None,
            counters: Arc::new(Counters::default()),
        };
        (connection, tx, rx)
    }

    /// False means bounded backpressure: the caller retains/replaces its latest state.
    pub fn send(&self, mut packet: Packet) -> Result<bool> {
        packet.generation = self.generation.load(Ordering::Relaxed);
        ensure!(!self.stop.load(Ordering::Relaxed), "LAN connection closed");
        ensure!(
            packet.image.len() <= image_limit(&packet.message),
            "LAN world image exceeds its limit"
        );
        if matches!(packet.message, Message::Snapshot { .. }) {
            if self.snapshot.lock().unwrap().replace(packet).is_some() {
                self.counters
                    .coalesced_snapshots
                    .fetch_add(1, Ordering::Relaxed);
            }
            return Ok(true);
        }
        match self.outgoing.try_send(packet) {
            Ok(()) => Ok(true),
            Err(ordered::TrySendError::Full(_)) => Ok(false),
            Err(ordered::TrySendError::Disconnected(_)) => anyhow::bail!("LAN connection closed"),
        }
    }
    /// Check a pending lobby connection without consuming race admission packets.
    pub fn check(&self) -> Result<()> {
        if let Some(error) = self.failure.lock().unwrap().as_ref() {
            anyhow::bail!("{error}");
        }
        ensure!(!self.stop.load(Ordering::Relaxed), "LAN connection closed");
        Ok(())
    }
    pub fn receive(&self) -> Result<Option<Packet>> {
        // Bound work even when a previous race left queued traffic behind.
        for _ in 0..16 {
            match self.incoming.try_recv() {
                Ok(packet) => {
                    let packet = packet?;
                    if packet.generation == self.generation.load(Ordering::Relaxed) {
                        return Ok(Some(packet));
                    }
                }
                Err(TryRecvError::Empty) => return Ok(None),
                Err(TryRecvError::Disconnected) => anyhow::bail!(
                    "{}",
                    self.failure
                        .lock()
                        .unwrap()
                        .as_deref()
                        .unwrap_or("LAN peer disconnected")
                ),
            }
        }
        Ok(None)
    }
    /// Begin a fresh admission on this retained connection. Old queued packets
    /// keep their original generation and cannot supply next-race controls.
    pub fn generation(&self) -> u64 {
        self.generation.load(Ordering::Relaxed)
    }
    pub fn begin_race(&self, generation: u64) -> Result<()> {
        ensure!(
            generation > self.generation.load(Ordering::Relaxed),
            "Race generation must advance"
        );
        self.snapshot.lock().unwrap().take();
        self.assets.reset(generation);
        self.generation.store(generation, Ordering::Relaxed);
        Ok(())
    }
    pub fn mark_race_completed(&self) {
        if let Some(status) = &self.eos_status {
            status.lock().unwrap().race_completed = true;
        }
    }
    pub fn close(&mut self) {
        self.assets.stop();
        self.stop.store(true, Ordering::Relaxed);
        if let Some(worker) = self.worker.take() {
            while !worker.is_finished() {
                crate::eos::tick_main_thread();
                thread::sleep(Duration::from_millis(1));
            }
            let _ = worker.join();
        }
    }
    /// Stop a failed peer without waiting for its worker on the race thread.
    /// The worker owns its socket and releases it after bounded shutdown.
    pub fn disconnect(&mut self) {
        self.assets.stop();
        self.stop.store(true, Ordering::Relaxed);
        self.worker.take();
    }
}
impl Drop for Connection {
    fn drop(&mut self) {
        self.close();
    }
}

pub(crate) fn encode(packet: Packet) -> Result<Vec<u8>> {
    let header = crate::recording::encode_typed(&packet.message)?;
    let raw_limit = match packet.message {
        Message::Welcome { .. } => MAX_RAW,
        Message::Snapshot { .. } => MAX_STATE,
        Message::AssetChunk { .. } => super::sharing::CHUNK_BYTES + MAX_CONTROL,
        _ => MAX_CONTROL,
    };
    ensure!(
        header.len() + packet.image.len() + 4 <= raw_limit,
        "LAN packet exceeds limit"
    );
    let mut raw = Vec::with_capacity(4 + header.len() + packet.image.len());
    raw.extend_from_slice(&(header.len() as u32).to_le_bytes());
    raw.extend_from_slice(&header);
    raw.extend_from_slice(&packet.image);
    let compressed = zstd::bulk::compress(&raw, 1)?;
    ensure!(
        compressed.len() <= MAX_WIRE,
        "Compressed LAN packet exceeds limit"
    );
    let mut wire = Vec::with_capacity(12 + compressed.len());
    wire.extend_from_slice(&((compressed.len() + 8) as u32).to_le_bytes());
    wire.extend_from_slice(&packet.generation.to_le_bytes());
    wire.extend_from_slice(&compressed);
    Ok(wire)
}
fn limits(peer: Peer, welcomed: bool) -> (usize, usize) {
    match peer {
        Peer::Client => (MAX_CONTROL, MAX_CONTROL),
        // zstd's worst case for a full snapshot stays below the wire bound.
        Peer::Host if welcomed => (MAX_WIRE, MAX_STATE),
        Peer::Host => (MAX_WIRE, MAX_RAW),
    }
}
pub(crate) fn decode(wire: &[u8], peer: Peer, welcomed: bool) -> Result<Packet> {
    let generation = wire_generation(wire)?;
    let wire = &wire[8..];
    let (wire_limit, raw_limit) = limits(peer, welcomed);
    ensure!(wire.len() <= wire_limit, "LAN packet exceeds limit");
    let raw = zstd::bulk::decompress(wire, raw_limit)?;
    ensure!(raw.len() >= 4, "Truncated LAN header");
    let length = u32::from_le_bytes(raw[..4].try_into()?) as usize;
    ensure!(length <= raw.len() - 4, "Truncated LAN message");
    let header_limit = if matches!(peer, Peer::Host) && !welcomed {
        MAX_RAW
    } else {
        MAX_CONTROL
    };
    ensure!(length <= header_limit, "LAN header exceeds limit");
    let message: Message = crate::recording::decode_typed(&raw[4..4 + length])?;
    let allowed = match peer {
        Peer::Client => matches!(
            message,
            Message::Hello { .. }
                | Message::AssetRequest { .. }
                | Message::SpectatorReady
                | Message::Input { .. }
                | Message::SnapshotAck { .. }
                | Message::Resync { .. }
                | Message::ResultsSeen { .. }
                | Message::Bye { .. }
        ),
        Peer::Host if welcomed => matches!(
            message,
            Message::Snapshot { .. }
                | Message::AssetChunk { .. }
                | Message::AssetUnavailable { .. }
                | Message::SessionState { .. }
                | Message::ResultsSeen { .. }
                | Message::StartCancelled { .. }
                | Message::Bye { .. }
        ),
        Peer::Host => matches!(
            message,
            Message::Welcome { .. }
                | Message::Bye { .. }
                | Message::AssetChunk { .. }
                | Message::AssetUnavailable { .. }
        ),
    };
    ensure!(allowed, "Unauthorized LAN message for peer role");
    if let Message::Input { first, following } = &message {
        first.validate_batch(following)?;
    }
    ensure!(
        matches!(message, Message::Welcome { .. }) || length <= MAX_CONTROL,
        "LAN header exceeds limit"
    );
    let image = raw[4 + length..].to_vec();
    ensure!(
        image.len() <= image_limit(&message),
        "LAN image exceeds limit"
    );
    ensure!(
        image.is_empty()
            || matches!(
                message,
                Message::Snapshot { .. } | Message::Welcome { .. } | Message::AssetChunk { .. }
            ),
        "Unexpected LAN payload"
    );
    ensure!(
        !matches!(message, Message::AssetChunk { .. })
            || image.len() <= super::sharing::CHUNK_BYTES,
        "Asset chunk exceeds limit"
    );
    Ok(Packet {
        generation,
        message,
        image,
    })
}
/// Snapshots carry page patches; every other image is compact state.
fn image_limit(message: &Message) -> usize {
    if matches!(message, Message::Snapshot { .. }) {
        super::state::MAX_PAYLOAD
    } else {
        super::replication::MAX_IMAGE
    }
}
fn wire_generation(wire: &[u8]) -> Result<u64> {
    Ok(u64::from_le_bytes(
        wire.get(..8)
            .context("Truncated race generation")?
            .try_into()?,
    ))
}
fn pump(
    mut stream: &TcpStream,
    outgoing: Outgoing,
    incoming: &SyncSender<Result<Packet>>,
    stop: &AtomicBool,
    counters: &Counters,
    config: super::impairment::Config,
    (peer, mut security): (Peer, Option<snow::TransportState>),
) -> Result<()> {
    let _asset_lifetime = outgoing.assets.lifetime();
    let mut scheduler = super::impairment::Scheduler::new(config)?;
    let started = Instant::now();
    let mut scheduled_bytes = 0usize;
    let mut reading = Vec::new();
    let mut deferred = None;
    let mut writing = Vec::new();
    let mut offset = 0;
    let mut last_write_progress = Instant::now();
    let mut scratch = [0; 64 * 1024];
    let mut draining = None;
    let mut welcomed = false;
    let mut generation = outgoing.generation.load(Ordering::Relaxed);
    let mut receive_budget = Budget::default();
    let mut send_budget = Budget::default();
    loop {
        let current = outgoing.generation.load(Ordering::Relaxed);
        if current != generation {
            generation = current;
            welcomed = false;
        }
        if stop.load(Ordering::Relaxed) {
            let since = draining.get_or_insert_with(Instant::now);
            if since.elapsed() >= Duration::from_millis(500) {
                return Ok(());
            }
        }
        let now = started.elapsed().as_millis() as u64;
        for lane in 0..4 {
            let packet = if lane == 3 {
                outgoing
                    .snapshot
                    .lock()
                    .unwrap()
                    .take()
                    .ok_or(ordered::TryRecvError::Empty)
            } else if lane == 2 {
                outgoing
                    .assets
                    .outgoing(generation)?
                    .ok_or(ordered::TryRecvError::Empty)
            } else {
                outgoing.ordered.try_recv()
            };
            match packet {
                Ok(packet) => {
                    let snapshot = matches!(packet.message, Message::Snapshot { .. });
                    let impaired = matches!(
                        packet.message,
                        Message::Input { .. } | Message::Snapshot { .. }
                    );
                    counters
                        .raw_sent_bytes
                        .fetch_add(packet.image.len() as u64, Ordering::Relaxed);
                    let encode_started = Instant::now();
                    send_budget.charge_following(now, &packet.message)?;
                    let wire = encode(packet)?;
                    counters.encode_us.fetch_add(
                        encode_started.elapsed().as_micros() as u64,
                        Ordering::Relaxed,
                    );
                    let size = wire.len();
                    send_budget.charge(now, 1, size)?;
                    if snapshot {
                        for old in scheduler.remove_due(now, |p: &Scheduled| p.snapshot) {
                            scheduled_bytes -= old.wire.len();
                            counters.coalesced_snapshots.fetch_add(1, Ordering::Relaxed);
                        }
                    }
                    ensure!(
                        scheduled_bytes + size <= MAX_RAW,
                        "LAN delayed bytes exceed limit"
                    );
                    if scheduler.schedule(
                        now,
                        Scheduled {
                            wire,
                            snapshot,
                            queued_ms: now,
                        },
                        impaired,
                    )? {
                        scheduled_bytes += size;
                    }
                    counters
                        .peak_scheduled_bytes
                        .fetch_max(scheduled_bytes as u64, Ordering::Relaxed);
                    counters
                        .dropped_packets
                        .store(scheduler.dropped, Ordering::Relaxed);
                }
                Err(ordered::TryRecvError::Empty) => continue,
                Err(ordered::TryRecvError::Disconnected) => return Ok(()),
            }
        }
        if offset == writing.len()
            && let Some(packet) = scheduler.pop(now)
        {
            scheduled_bytes -= packet.wire.len();
            counters
                .peak_queue_age_ms
                .fetch_max(now.saturating_sub(packet.queued_ms), Ordering::Relaxed);
            writing = match &mut security {
                Some(state) => super::private::seal(state, &packet.wire[4..])?,
                None => packet.wire,
            };
            offset = 0;
            last_write_progress = Instant::now();
        }
        if offset < writing.len() {
            ensure!(
                last_write_progress.elapsed() < Duration::from_secs(5),
                "LAN send stalled for five seconds"
            );
            match stream.write(&writing[offset..writing.len().min(offset + 64 * 1024)]) {
                Ok(0) => anyhow::bail!("LAN peer closed while sending"),
                Ok(n) => {
                    last_write_progress = Instant::now();
                    offset += n;
                    counters.sent_bytes.fetch_add(n as u64, Ordering::Relaxed);
                    if offset == writing.len() {
                        counters.sent_packets.fetch_add(1, Ordering::Relaxed);
                    }
                }
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {}
                Err(e) => return Err(e.into()),
            }
        }
        // Flush accepted terminal messages before closing the socket. Drop waits
        // for this worker, so process exit cannot discard the final acknowledgement.
        if draining.is_some() {
            if scheduled_bytes == 0 && offset == writing.len() {
                return Ok(());
            }
            thread::sleep(Duration::from_millis(1));
            continue;
        }
        // Apply TCP backpressure while the main thread is busy (for example
        // finalizing a replay). Retain one decoded packet instead of dropping
        // control edges or disconnecting a healthy peer on a short UI stall.
        if let Some(packet) = deferred.take() {
            match incoming.try_send(Ok(packet)) {
                Ok(()) => {
                    counters.received_packets.fetch_add(1, Ordering::Relaxed);
                }
                Err(TrySendError::Full(Ok(packet))) => {
                    deferred = Some(packet);
                    thread::sleep(Duration::from_millis(1));
                    continue;
                }
                Err(_) => anyhow::bail!("LAN endpoint stopped receiving"),
            }
        }
        // Drain complete buffered frames before reading again: EOF must not
        // overtake messages already received while the consumer was stalled.
        let complete_frame = reading.len() >= 4
            && reading.len() >= 4 + u32::from_le_bytes(reading[..4].try_into()?) as usize;
        if !complete_frame {
            match stream.read(&mut scratch) {
                Ok(0) => anyhow::bail!("LAN peer disconnected"),
                Ok(n) => {
                    receive_budget.charge(now, 0, n)?;
                    counters
                        .received_bytes
                        .fetch_add(n as u64, Ordering::Relaxed);
                    reading.extend_from_slice(&scratch[..n]);
                    ensure!(
                        reading.len()
                            <= encrypted_limit(peer, welcomed, security.is_some())
                                + scratch.len()
                                + 4,
                        "LAN receive buffer limit"
                    );
                }
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {}
                Err(e) => return Err(e.into()),
            }
        }
        for _ in 0..16 {
            if reading.len() < 4 {
                break;
            }
            let length = u32::from_le_bytes(reading[..4].try_into()?) as usize;
            ensure!(
                length > 0 && length <= encrypted_limit(peer, welcomed, security.is_some()),
                "Invalid LAN packet length"
            );
            if reading.len() < length + 4 {
                break;
            }
            receive_budget.charge(now, 1, 0)?;
            let decode_started = Instant::now();
            let wire = &reading[4..4 + length];
            let decrypted;
            let wire = if let Some(state) = &mut security {
                decrypted = super::private::open(state, wire, limits(peer, welcomed).0 + 8)?;
                &decrypted
            } else {
                wire
            };
            if wire_generation(wire)? != generation {
                reading.drain(..length + 4);
                continue;
            }
            let packet = decode(wire, peer, welcomed).context("Invalid LAN packet")?;
            receive_budget.charge_following(now, &packet.message)?;
            counters.decode_us.fetch_add(
                decode_started.elapsed().as_micros() as u64,
                Ordering::Relaxed,
            );
            welcomed |= matches!(packet.message, Message::Welcome { .. });
            reading.drain(..length + 4);
            let Some(packet) = outgoing.assets.receive(packet)? else {
                counters.received_packets.fetch_add(1, Ordering::Relaxed);
                continue;
            };
            match incoming.try_send(Ok(packet)) {
                Ok(()) => {
                    counters.received_packets.fetch_add(1, Ordering::Relaxed);
                }
                Err(TrySendError::Full(Ok(packet))) => {
                    deferred = Some(packet);
                    break;
                }
                Err(_) => anyhow::bail!("LAN endpoint stopped receiving"),
            }
        }
        thread::sleep(Duration::from_millis(1));
    }
}

fn encrypted_limit(peer: Peer, welcomed: bool, secured: bool) -> usize {
    let limit = limits(peer, welcomed).0 + 8;
    if secured {
        super::private::wire_limit(limit)
    } else {
        limit
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maximum_input_batch_fits_one_eos_fragment_and_obeys_client_bounds() -> Result<()> {
        use crate::lan::{Input, MAX_INPUTS, Press, datagram};
        let first = Input {
            sequence: 10,
            observed_tick: 700,
            keys: [1, 0, 0, 0],
            presses: [Press::default(); 4],
            active: true,
            paused: false,
            ready: true,
            sent_ms: 7100,
        };
        let packet = |first, following| Packet::new(Message::Input { first, following });
        let full = packet(
            first,
            vec![[75, 12, 35, 0].map(crate::physics::controls::encode); MAX_INPUTS - 1],
        );
        let wire = encode(full.clone())?;
        assert_eq!(
            decode(&wire[4..], Peer::Client, true)?.message,
            full.message
        );
        assert!(decode(&wire[4..], Peer::Host, true).is_err());
        assert_eq!(
            datagram::Transfer::packet(1, full.clone())?.fragment_count(),
            1
        );
        assert_eq!(
            datagram::decode_packet(&wire, Peer::Client, true)?.message,
            full.message
        );
        let mut budget = Budget::default();
        budget.charge(0, 500 - MAX_INPUTS as u64 + 1, 0)?;
        budget.charge_following(0, &full.message)?;
        assert!(budget.charge(0, 1, 0).is_err());
        for invalid in [
            packet(first, vec![[0; 4]; MAX_INPUTS]),
            packet(first, vec![[0; 4], [2; 4]]),
            packet(
                Input {
                    sequence: u64::MAX,
                    ..first
                },
                vec![[0; 4]],
            ),
            packet(
                Input {
                    sequence: 0,
                    ..first
                },
                vec![],
            ),
        ] {
            let wire = encode(invalid)?;
            assert!(decode(&wire[4..], Peer::Client, true).is_err());
        }
        Ok(())
    }

    #[test]
    fn asset_messages_enforce_peer_roles_and_chunk_payload_bounds() {
        let request = Packet::new(Message::AssetRequest {
            request: 1,
            asset: super::super::Asset {
                kind: "cars".into(),
                name: "Car".into(),
                sha256: "a".repeat(64),
                reversed: false,
            },
            offset: 0,
        });
        let wire = encode(request).unwrap();
        assert!(decode(&wire[4..], Peer::Client, false).is_ok());
        assert!(decode(&wire[4..], Peer::Host, false).is_err());
        let packet = Packet {
            generation: 0,
            message: Message::AssetChunk {
                request: 1,
                offset: 0,
                total: 1,
                sha256: "a".repeat(64),
            },
            image: vec![1],
        };
        let wire = encode(packet.clone()).unwrap();
        for welcomed in [false, true] {
            assert!(decode(&wire[4..], Peer::Host, welcomed).is_ok());
            assert!(decode(&wire[4..], Peer::Client, welcomed).is_err());
        }
        let oversized = Packet {
            image: vec![0; crate::lan::sharing::CHUNK_BYTES + 1],
            ..packet
        };
        if let Ok(wire) = encode(oversized) {
            assert!(decode(&wire[4..], Peer::Host, false).is_err());
        }
    }
    #[test]
    fn only_an_admitting_host_can_cancel_a_start() {
        let wire = encode(Packet::new(Message::StartCancelled {
            reason: "a driver left the lobby".into(),
        }))
        .unwrap();
        assert!(decode(&wire[4..], Peer::Host, true).is_ok());
        assert!(decode(&wire[4..], Peer::Host, false).is_err());
        assert!(decode(&wire[4..], Peer::Client, true).is_err());
    }
    #[test]
    fn disconnect_can_drop_a_peer_without_waiting_for_main_thread_service() {
        let (mut connection, _tx, _rx) = Connection::test_queue();
        let (release, wait) = mpsc::sync_channel(1);
        let (finished, done) = mpsc::sync_channel(1);
        let worker_stop = connection.stop.clone();
        let worker = thread::spawn(move || {
            // Model an EOS worker that needs a future main-thread service tick.
            let released = wait.recv_timeout(Duration::from_secs(5)).is_ok();
            finished
                .send(released && worker_stop.load(Ordering::Relaxed))
                .unwrap();
        });
        connection.worker = Some(worker);
        connection.disconnect();
        drop(connection);
        release.send(()).unwrap();
        assert!(done.recv_timeout(Duration::from_secs(5)).unwrap());
    }
    #[test]
    fn lobby_health_check_retains_early_admission_and_reports_failure() {
        let (connection, tx, _rx) = Connection::test_queue();
        tx.send(Ok(Packet::new(Message::Welcome {
            phase: crate::lan::Phase::Ready,
            revision: 1,
            driver: Some("guest".into()),
            checkpoint: None,
            launch: None,
            metadata: serde_json::Value::Null,
            schema: serde_json::Value::Null,
            assets: vec![],
            hz: 30,
        })))
        .unwrap();
        // The SDK's lobby attribute can lag behind the race transport.
        for _ in 0..3 {
            connection.check().unwrap();
        }
        assert!(matches!(
            connection.receive().unwrap().unwrap().message,
            Message::Welcome { .. }
        ));
        *connection.failure.lock().unwrap() = Some("Host left the lobby".into());
        assert_eq!(
            connection.check().unwrap_err().to_string(),
            "Host left the lobby"
        );
        *connection.failure.lock().unwrap() = None;
        connection.stop.store(true, Ordering::Relaxed);
        assert!(connection.check().is_err());
    }
    #[test]
    fn a_snapshot_of_every_raster_page_fits_the_wire_and_datagram_bounds() {
        assert!(zstd::zstd_safe::compress_bound(MAX_STATE) <= MAX_WIRE);
    }
    #[test]
    fn control_decompression_and_flood_budgets_fail_with_finite_limits() {
        let mut bomb = 0u64.to_le_bytes().to_vec();
        bomb.extend(zstd::bulk::compress(&vec![0; MAX_CONTROL + 1], 1).unwrap());
        assert!(bomb.len() < MAX_CONTROL);
        assert!(decode(&bomb, Peer::Client, false).is_err());
        let payload = Packet {
            generation: 0,
            message: Message::Resync { sequence: 1 },
            image: vec![1],
        };
        let encoded = encode(payload).unwrap();
        assert!(decode(&encoded[4..], Peer::Client, false).is_err());
        let mut budget = Budget::default();
        budget.charge(0, 500, 0).unwrap();
        assert!(budget.charge(999, 1, 0).is_err());
        budget.charge(1000, 1, 0).unwrap();
        assert!(budget.charge(1000, 0, BYTE_BUDGET as usize + 1).is_err());
    }
    #[test]
    fn a_pending_snapshot_is_replaced_without_discarding_control_events() {
        let (connection, _tx, rx) = Connection::test_queue();
        assert!(
            connection
                .send(Packet::new(Message::ResultsSeen { tick: 1 }))
                .unwrap()
        );
        assert!(
            connection
                .send(Packet::new(Message::ResultsSeen { tick: 2 }))
                .unwrap()
        );
        assert!(
            !connection
                .send(Packet::new(Message::ResultsSeen { tick: 3 }))
                .unwrap()
        );
        for sequence in 1..=100 {
            assert!(
                connection
                    .send(Packet {
                        generation: 0,
                        message: Message::Snapshot {
                            sequence,
                            baseline: None,
                            image_sha256: "fixture".into(),
                            tick: sequence,
                            phase: super::super::Phase::Racing,
                            countdown_ms: 0,
                            acknowledged: 0,
                            controls: vec![[0; 4], [0; 4]],
                            echo_ms: 0,
                        },
                        image: vec![sequence as u8; 1000]
                    })
                    .unwrap()
            );
        }
        assert_eq!(
            connection
                .counters
                .coalesced_snapshots
                .load(Ordering::Relaxed),
            99
        );
        assert!(matches!(
            connection.snapshot.lock().unwrap().take().unwrap().message,
            Message::Snapshot { sequence: 100, .. }
        ));
        for tick in [1, 2] {
            assert!(
                matches!(rx.try_recv().unwrap().message, Message::ResultsSeen { tick: got } if got == tick)
            );
        }
    }
    #[test]
    fn retained_sockets_readmit_three_races_and_discard_old_packets() -> Result<()> {
        let listener = std::net::TcpListener::bind("127.0.0.1:0")?;
        let client = TcpStream::connect(listener.local_addr()?)?;
        let (peer, _) = listener.accept()?;
        let guest = Connection::new(client, Peer::Host)?;
        let host = Connection::new(peer, Peer::Client)?;
        fn wait(connection: &Connection) -> Result<Packet> {
            let deadline = Instant::now();
            loop {
                if let Some(packet) = connection.receive()? {
                    return Ok(packet);
                }
                ensure!(
                    deadline.elapsed() < Duration::from_secs(5),
                    "Timed out in retained socket test"
                );
                thread::sleep(Duration::from_millis(1));
            }
        }
        for generation in [2, 5, 9] {
            // Both a worker-queued old acknowledgement and a caller-queued one
            // must remain old even when the sequence numbers restart at one.
            guest.send(Packet::new(Message::SnapshotAck { sequence: 999 }))?;
            host.begin_race(generation)?;
            guest.begin_race(generation)?;
            assert!(guest.begin_race(generation).is_err());
            let hello = Packet::new(Message::Hello {
                protocol: super::super::PROTOCOL.into(),
                build: "test".into(),
            });
            while !guest.send(hello.clone())? {
                thread::sleep(Duration::from_millis(1));
            }
            let received = wait(&host)?;
            assert_eq!(received.generation, generation);
            assert!(matches!(received.message, Message::Hello { .. }));
            host.send(Packet::new(Message::Welcome {
                phase: crate::lan::Phase::Ready,
                revision: 1,
                driver: Some("guest".into()),
                checkpoint: None,
                launch: None,
                metadata: serde_json::Value::Null,
                schema: serde_json::Value::Null,
                assets: vec![],
                hz: 30,
            }))?;
            let received = wait(&guest)?;
            assert_eq!(received.generation, generation);
            assert!(matches!(received.message, Message::Welcome { .. }));
            guest.send(Packet::new(Message::ResultsSeen { tick: 100 }))?;
            assert!(matches!(
                wait(&host)?.message,
                Message::ResultsSeen { tick: 100 }
            ));
            host.send(Packet::new(Message::ResultsSeen { tick: 100 }))?;
            assert!(matches!(
                wait(&guest)?.message,
                Message::ResultsSeen { tick: 100 }
            ));
        }
        Ok(())
    }
    #[test]
    fn a_stalled_consumer_preserves_ordered_control_edges() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let client = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
        let (peer, _) = listener.accept().unwrap();
        let sender = Connection::new(client, Peer::Host).unwrap();
        let receiver = Connection::new(peer, Peer::Client).unwrap();
        let deadline = Instant::now();
        for sequence in 1..=40 {
            let message = Message::Input {
                first: crate::lan::Input {
                    sequence,
                    observed_tick: 0,
                    keys: [(sequence % 2) as u8, 0, 0, 0],
                    presses: [super::super::Press::default(); 4],
                    active: true,
                    paused: false,
                    ready: true,
                    sent_ms: 0,
                },
                following: vec![],
            };
            while !sender.send(Packet::new(message.clone())).unwrap() {
                assert!(deadline.elapsed() < Duration::from_secs(3));
                thread::sleep(Duration::from_millis(1));
            }
        }
        thread::sleep(Duration::from_millis(50));
        drop(sender);
        for expected in 1..=40 {
            loop {
                if let Some(packet) = receiver.receive().unwrap() {
                    let Message::Input { first, following } = packet.message else {
                        panic!("Expected controls")
                    };
                    assert!(following.is_empty());
                    assert_eq!(first.sequence, expected);
                    assert_eq!(first.keys[0], (expected % 2) as u8);
                    break;
                }
                assert!(deadline.elapsed() < Duration::from_secs(3));
                thread::sleep(Duration::from_millis(1));
            }
        }
    }
    #[test]
    fn shutdown_flushes_an_accepted_terminal_message() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let client = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
        let (mut peer, _) = listener.accept().unwrap();
        peer.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
        let connection = Connection::new(client, Peer::Host).unwrap();
        assert!(
            connection
                .send(Packet::new(Message::ResultsSeen { tick: 129 }))
                .unwrap()
        );
        drop(connection);
        let mut size = [0; 4];
        peer.read_exact(&mut size).unwrap();
        let mut wire = vec![0; u32::from_le_bytes(size) as usize];
        peer.read_exact(&mut wire).unwrap();
        assert!(matches!(
            decode(&wire, Peer::Client, false).unwrap().message,
            Message::ResultsSeen { tick: 129 }
        ));
    }
    #[test]
    fn binary_snapshot_headers_preserve_fields_and_reject_json_or_malformed_values() {
        use super::super::Phase;
        let snapshot = Message::Snapshot {
            sequence: u64::MAX,
            baseline: Some(u64::MAX - 1),
            image_sha256: crate::assets::sha256(&[0, 255, 127]),
            tick: (1 << 53) + 1,
            phase: Phase::Results,
            countdown_ms: 2100,
            acknowledged: u64::MAX - 2,
            controls: vec![[1, 0, 1, 0], [0, 1, 0, 1], [0; 4], [1; 4]],
            echo_ms: 123,
        };
        let packet = Packet {
            generation: u64::MAX,
            message: snapshot.clone(),
            image: vec![0, 255, 127],
        };
        let wire = encode(packet).unwrap();
        let decoded = decode(&wire[4..], Peer::Host, true).unwrap();
        assert_eq!(decoded.generation, u64::MAX);
        assert_eq!(decoded.message, snapshot);
        assert_eq!(decoded.image, [0, 255, 127]);
        let raw = zstd::bulk::decompress(&wire[12..], MAX_STATE).unwrap();
        let length = u32::from_le_bytes(raw[..4].try_into().unwrap()) as usize;
        let header = &raw[4..4 + length];
        assert!(serde_json::from_slice::<Message>(header).is_err());

        let frame = |header: &[u8]| {
            let mut raw = (header.len() as u32).to_le_bytes().to_vec();
            raw.extend_from_slice(header);
            let mut wire = 0u64.to_le_bytes().to_vec();
            wire.extend(zstd::bulk::compress(&raw, 1).unwrap());
            wire
        };
        for end in 0..header.len() {
            assert!(decode(&frame(&header[..end]), Peer::Host, true).is_err());
        }
        let mut trailing = header.to_vec();
        trailing.push(0);
        assert!(decode(&frame(&trailing), Peer::Host, true).is_err());
        // Protocol v18 has no legacy JSON decoder or permissive fallback.
        assert!(
            decode(
                &frame(&serde_json::to_vec(&snapshot).unwrap()),
                Peer::Host,
                true
            )
            .is_err()
        );
        for bad in [
            serde_json::json!({"type":"Snapshot", "sequence":"invalid"}),
            serde_json::json!({"type":"SnapshotAck", "sequence":1, "unexpected":true}),
        ] {
            let wire = frame(&crate::recording::encode_typed(&bad).unwrap());
            assert!(decode(&wire, Peer::Client, false).is_err());
            assert!(decode(&wire, Peer::Host, true).is_err());
        }
    }

    #[test]
    fn lossless_snapshot_and_malformed_lengths() {
        let packet = Packet {
            generation: 0,
            message: Message::Snapshot {
                sequence: 1,
                baseline: None,
                image_sha256: "test".into(),
                tick: 3,
                phase: super::super::Phase::Racing,
                countdown_ms: 0,
                acknowledged: 4,
                controls: vec![[0; 4], [0; 4]],
                echo_ms: 5,
            },
            image: vec![0, 255, 127, 0],
        };
        let wire = encode(packet).unwrap();
        assert_eq!(
            decode(&wire[4..], Peer::Host, true).unwrap().image,
            [0, 255, 127, 0]
        );
        assert!(decode(&wire[4..], Peer::Client, false).is_err());
        assert!(decode(&wire[4..], Peer::Host, false).is_err());
        assert!(decode(&[0; 4], Peer::Client, false).is_err());
        let invalid = zstd::bulk::compress(&[255; 4], 1).unwrap();
        assert!(decode(&invalid, Peer::Client, false).is_err());
    }
}
