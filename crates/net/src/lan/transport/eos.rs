//! Bounded EOS worker using the same application packets and role checks as TCP.
use super::*;
use crate::{
    eos::{Options, Status},
    lan::datagram,
};

impl Connection {
    pub fn eos(options: Options) -> Result<Self> {
        if options
            .invitation
            .as_ref()
            .is_some_and(|i| i.lobby.is_some())
        {
            return crate::eos::lobby::join(options);
        }
        let (outgoing, rx) = ordered::bounded(ORDERED_SLOTS);
        let (tx, incoming) = mpsc::sync_channel(2);
        let snapshot = Arc::new(Mutex::new(None));
        let stop = Arc::new(AtomicBool::new(false));
        let failure = Arc::new(Mutex::new(None));
        let counters = Arc::new(Counters::default());
        let generation = Arc::new(AtomicU64::new(0));
        let status = Arc::new(Mutex::new(Status::default()));
        let assets = super::super::sharing::Endpoint::default();
        let worker_outgoing = Outgoing {
            assets: assets.clone(),
            generation: generation.clone(),
            ordered: rx,
            snapshot: snapshot.clone(),
        };
        let (worker_stop, worker_failure, worker_counters, worker_status) = (
            stop.clone(),
            failure.clone(),
            counters.clone(),
            status.clone(),
        );
        let worker = thread::Builder::new()
            .name("eos-transport".into())
            .spawn(move || {
                let result = run(
                    options,
                    worker_outgoing,
                    &tx,
                    &worker_stop,
                    &worker_counters,
                    &worker_status,
                    &worker_failure,
                );
                if let Err(error) = result {
                    *worker_failure.lock().unwrap() = Some(format!("{error:#}"));
                    let _ = tx.try_send(Err(error));
                }
                worker_stop.store(true, Ordering::Relaxed);
            })?;
        Ok(Self {
            assets,
            opened: Instant::now(),
            generation,
            outgoing,
            snapshot,
            incoming,
            stop,
            failure,
            worker: Some(worker),
            counters,
            eos_status: Some(status),
        })
    }
    pub(crate) fn eos_member(peer: Peer) -> Result<(Self, crate::eos::lobby::Endpoint)> {
        let (outgoing, rx) = ordered::bounded(ORDERED_SLOTS);
        let (tx, incoming) = mpsc::sync_channel(2);
        let snapshot = Arc::new(Mutex::new(None));
        let stop = Arc::new(AtomicBool::new(false));
        let failure = Arc::new(Mutex::new(None));
        let counters = Arc::new(Counters::default());
        let generation = Arc::new(AtomicU64::new(0));
        let status = Arc::new(Mutex::new(Status::default()));
        let assets = super::super::sharing::Endpoint::default();
        let (raw_tx, raw_rx) = mpsc::sync_channel(64);
        let (reply, received) = mpsc::sync_channel(64);
        let endpoint = crate::eos::lobby::Endpoint::new(
            raw_rx,
            reply,
            stop.clone(),
            failure.clone(),
            status.clone(),
        );
        let worker_outgoing = Outgoing {
            assets: assets.clone(),
            generation: generation.clone(),
            ordered: rx,
            snapshot: snapshot.clone(),
        };
        let (worker_stop, worker_failure, worker_counters) =
            (stop.clone(), failure.clone(), counters.clone());
        let worker = thread::Builder::new()
            .name("eos-member".into())
            .spawn(move || {
                let _asset_lifetime = worker_outgoing.assets.lifetime();
                let result = (|| -> Result<()> {
                    let mut wire = Gateway {
                        outgoing: raw_tx,
                        incoming: received,
                    };
                    let mut pump = Framed::new(peer)?;
                    let started = Instant::now();
                    let mut draining = None;
                    loop {
                        if let Some(error) = worker_failure.lock().unwrap().as_ref() {
                            anyhow::bail!("{error}");
                        }
                        if worker_stop.load(Ordering::Relaxed)
                            && draining.get_or_insert_with(Instant::now).elapsed()
                                >= Duration::from_millis(500)
                        {
                            break;
                        }
                        // Queue Hello before an established notification. The
                        // lobby service sends only to authenticated, explicitly
                        // accepted members; EOS delays delivery while connecting.
                        pump.step(
                            &mut wire,
                            &worker_outgoing,
                            &tx,
                            &worker_counters,
                            started.elapsed().as_millis() as u64,
                        )?;
                        thread::sleep(Duration::from_millis(1));
                    }
                    Ok(())
                })();
                if let Err(error) = result {
                    *worker_failure.lock().unwrap() = Some(format!("{error:#}"));
                    let _ = tx.try_send(Err(error));
                }
                worker_stop.store(true, Ordering::Relaxed);
            })?;
        Ok((
            Self {
                assets,
                opened: Instant::now(),
                generation,
                outgoing,
                snapshot,
                incoming,
                stop,
                failure,
                worker: Some(worker),
                counters,
                eos_status: Some(status),
            },
            endpoint,
        ))
    }
}

fn run(
    options: Options,
    outgoing: Outgoing,
    incoming: &SyncSender<Result<Packet>>,
    stop: &Arc<AtomicBool>,
    counters: &Counters,
    status: &Arc<Mutex<Status>>,
    failure: &Arc<Mutex<Option<String>>>,
) -> Result<()> {
    let _asset_lifetime = outgoing.assets.lifetime();
    let peer = if options.invitation.is_none() {
        Peer::Client
    } else {
        Peer::Host
    };
    let (tx, rx) = mpsc::sync_channel(64);
    let (reply, received) = mpsc::sync_channel(64);
    crate::eos::service::request(crate::eos::service::Request {
        options,
        outgoing: rx,
        incoming: reply,
        stop: stop.clone(),
        status: status.clone(),
        failure: failure.clone(),
    })?;
    let mut wire = Gateway {
        outgoing: tx,
        incoming: received,
    };
    let mut pump = Framed::new(peer)?;
    let started = Instant::now();
    let mut draining = None;
    loop {
        if let Some(error) = failure.lock().unwrap().as_ref() {
            anyhow::bail!("{error}");
        }
        if stop.load(Ordering::Relaxed) {
            let since = draining.get_or_insert_with(Instant::now);
            if status.lock().unwrap().diagnostics.network.is_none()
                || since.elapsed() >= Duration::from_secs(2)
            {
                return Ok(());
            }
        }
        if status.lock().unwrap().diagnostics.network.is_some() {
            pump.step(
                &mut wire,
                &outgoing,
                incoming,
                counters,
                started.elapsed().as_millis() as u64,
            )?;
        }
        thread::sleep(Duration::from_millis(1));
    }
}

trait Wire {
    fn send_fragment(&mut self, bytes: &[u8]) -> Result<bool>;
    fn receive_fragment(&mut self) -> Result<Option<(u8, Vec<u8>)>>;
}
struct Gateway {
    outgoing: SyncSender<Vec<u8>>,
    incoming: Receiver<(u8, Vec<u8>)>,
}
impl Wire for Gateway {
    fn send_fragment(&mut self, bytes: &[u8]) -> Result<bool> {
        match self.outgoing.try_send(bytes.to_vec()) {
            Ok(()) => Ok(true),
            Err(TrySendError::Full(_)) => Ok(false),
            Err(_) => anyhow::bail!("EOS main-thread transport closed"),
        }
    }
    fn receive_fragment(&mut self) -> Result<Option<(u8, Vec<u8>)>> {
        match self.incoming.try_recv() {
            Ok(packet) => Ok(Some(packet)),
            Err(TryRecvError::Empty) => Ok(None),
            Err(_) => anyhow::bail!("EOS main-thread transport closed"),
        }
    }
}
struct Sending {
    transfer: datagram::Transfer,
    index: usize,
    started: u64,
    last_progress: u64,
}
struct Framed {
    generation: u64,
    peer: Peer,
    welcomed: bool,
    receiver: datagram::Receiver,
    sending: Option<Sending>,
    deferred: Option<Packet>,
    next_id: u64,
    send_budget: Budget,
    receive_budget: Budget,
}
impl Framed {
    fn new(peer: Peer) -> Result<Self> {
        Ok(Self {
            generation: 0,
            peer,
            welcomed: false,
            receiver: datagram::Receiver::new(limits(peer, false).0 + 12)?,
            sending: None,
            deferred: None,
            next_id: 1,
            send_budget: Budget::default(),
            receive_budget: Budget::default(),
        })
    }
    fn step(
        &mut self,
        io: &mut impl Wire,
        outgoing: &Outgoing,
        incoming: &SyncSender<Result<Packet>>,
        counters: &Counters,
        now: u64,
    ) -> Result<()> {
        let generation = outgoing.generation.load(Ordering::Relaxed);
        if generation != self.generation {
            self.generation = generation;
            self.welcomed = false;
            self.receiver.set_generation(generation);
            self.receiver.set_limit(limits(self.peer, false).0 + 12)?;
        }
        if self.sending.is_none() {
            let packet = match outgoing.ordered.try_recv() {
                Ok(packet) => Some(packet),
                Err(ordered::TryRecvError::Empty) => outgoing
                    .assets
                    .outgoing(generation)?
                    .or_else(|| outgoing.snapshot.lock().unwrap().take()),
                Err(ordered::TryRecvError::Disconnected) => None,
            };
            if let Some(packet) = packet {
                counters
                    .raw_sent_bytes
                    .fetch_add(packet.image.len() as u64, Ordering::Relaxed);
                let since = Instant::now();
                self.send_budget.charge_following(now, &packet.message)?;
                let transfer = datagram::Transfer::packet(self.next_id, packet)?;
                counters
                    .encode_us
                    .fetch_add(since.elapsed().as_micros() as u64, Ordering::Relaxed);
                self.next_id = self
                    .next_id
                    .checked_add(1)
                    .context("EOS message counter exhausted")?;
                self.send_budget.charge(now, 1, transfer.wire_bytes())?;
                counters
                    .peak_scheduled_bytes
                    .fetch_max(transfer.wire_bytes() as u64, Ordering::Relaxed);
                self.sending = Some(Sending {
                    transfer,
                    index: 0,
                    started: now,
                    last_progress: now,
                });
            }
        }
        if let Some(sending) = &mut self.sending {
            ensure!(
                now.saturating_sub(sending.last_progress) < 5000,
                "EOS send stalled for five seconds"
            );
            for _ in 0..64 {
                let bytes = sending.transfer.fragment(sending.index)?;
                if !io.send_fragment(&bytes)? {
                    break;
                }
                counters
                    .sent_bytes
                    .fetch_add(bytes.len() as u64, Ordering::Relaxed);
                sending.last_progress = now;
                sending.index += 1;
                if sending.index == sending.transfer.fragment_count() {
                    counters.sent_packets.fetch_add(1, Ordering::Relaxed);
                    counters
                        .peak_queue_age_ms
                        .fetch_max(now.saturating_sub(sending.started), Ordering::Relaxed);
                    self.sending = None;
                    break;
                }
            }
        }
        self.receiver.check_timeout(now)?;
        for _ in 0..128 {
            if let Some(packet) = self.deferred.take() {
                match incoming.try_send(Ok(packet)) {
                    Ok(()) => {
                        counters.received_packets.fetch_add(1, Ordering::Relaxed);
                    }
                    Err(TrySendError::Full(Ok(packet))) => {
                        self.deferred = Some(packet);
                        break;
                    }
                    Err(_) => anyhow::bail!("EOS endpoint stopped receiving"),
                }
            }
            let Some((channel, bytes)) = io.receive_fragment()? else {
                break;
            };
            ensure!(channel == 0, "Unexpected EOS race channel");
            self.receive_budget.charge(now, 0, bytes.len())?;
            counters
                .received_bytes
                .fetch_add(bytes.len() as u64, Ordering::Relaxed);
            if let Some(wire) = self.receiver.receive(&bytes, now)? {
                self.receive_budget.charge(now, 1, 0)?;
                if wire_generation(wire.get(4..).context("Truncated EOS frame")?)?
                    != self.generation
                {
                    continue;
                }
                let since = Instant::now();
                let packet = datagram::decode_packet(&wire, self.peer, self.welcomed)?;
                self.receive_budget.charge_following(now, &packet.message)?;
                counters
                    .decode_us
                    .fetch_add(since.elapsed().as_micros() as u64, Ordering::Relaxed);
                if matches!(packet.message, Message::Welcome { .. }) {
                    self.welcomed = true;
                    self.receiver.set_limit(limits(self.peer, true).0 + 12)?;
                }
                if let Some(packet) = outgoing.assets.receive(packet)? {
                    self.deferred = Some(packet);
                } else {
                    counters.received_packets.fetch_add(1, Ordering::Relaxed);
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{cell::RefCell, collections::VecDeque, rc::Rc};
    type Queue = Rc<RefCell<VecDeque<(u8, Vec<u8>)>>>;

    #[test]
    fn eos_downloads_missing_track_in_bounded_chunks_before_welcome() {
        use crate::lan::sharing::Catalog;
        let root = std::path::Path::new(env!("GAME_ROOT"));
        let mut bytes = std::fs::read(root.join("assets/tracks/RR/kaward.trk")).unwrap();
        // Preserve the course and add an opaque trailer on a disposable copy.
        // Incompressible bytes exercise fragmentation and several chunk requests.
        let mut seed = 129u64;
        while bytes.len() < 2 * crate::lan::sharing::CHUNK_BYTES + 123 {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
            bytes.push((seed >> 32) as u8);
        }
        let directory = std::env::temp_dir().join(crate::profiles::new_id());
        std::fs::create_dir(&directory).unwrap();
        let source = directory.join("host-track.trk");
        std::fs::write(&source, &bytes).unwrap();
        let asset = crate::lan::Asset {
            kind: "tracks".into(),
            name: "Kutford".into(),
            sha256: crate::assets::track::Track::decode(&bytes)
                .unwrap()
                .course_sha256(),
            reversed: false,
        };
        let a = Queue::default();
        let b = Queue::default();
        let mut host = Endpoint::new(Peer::Client, a.clone(), b.clone());
        let mut guest = Endpoint::new(Peer::Host, b, a);
        host.outgoing
            .assets
            .serve(Catalog::load(vec![(asset.clone(), source)]).unwrap());
        let client = guest.outgoing.assets.client(0);
        let output = directory.join("guest");
        let download = thread::spawn(move || {
            client.download(&asset, &output, &crate::lan::private::Progress::default())
        });
        let started = Instant::now();
        let mut now = 0;
        while !download.is_finished() {
            assert!(started.elapsed() < Duration::from_secs(10));
            host.step(now).unwrap();
            guest.step(now).unwrap();
            now += 1;
            thread::yield_now();
        }
        let path = download.join().unwrap().unwrap();
        assert_eq!(std::fs::read(path).unwrap(), bytes);
        assert!(host.receiver.try_recv().is_err());
        assert!(guest.receiver.try_recv().is_err());
        std::fs::remove_dir_all(directory).unwrap();
    }
    struct Memory {
        incoming: Queue,
        outgoing: Queue,
        blocked: bool,
    }
    impl Wire for Memory {
        fn send_fragment(&mut self, bytes: &[u8]) -> Result<bool> {
            let mut queue = self.outgoing.borrow_mut();
            if self.blocked || queue.len() == 4 {
                return Ok(false);
            }
            queue.push_back((0, bytes.to_vec()));
            Ok(true)
        }
        fn receive_fragment(&mut self) -> Result<Option<(u8, Vec<u8>)>> {
            Ok(self.incoming.borrow_mut().pop_front())
        }
    }
    struct Endpoint {
        pump: Framed,
        io: Memory,
        outgoing: Outgoing,
        sender: ordered::Sender<Packet>,
        incoming: SyncSender<Result<Packet>>,
        receiver: Receiver<Result<Packet>>,
        counters: Counters,
    }
    impl Endpoint {
        fn new(peer: Peer, incoming: Queue, outgoing: Queue) -> Self {
            let (sender, ordered) = ordered::bounded(ORDERED_SLOTS);
            let (tx, receiver) = mpsc::sync_channel(1);
            Self {
                pump: Framed::new(peer).unwrap(),
                io: Memory {
                    incoming,
                    outgoing,
                    blocked: false,
                },
                outgoing: Outgoing {
                    assets: super::super::super::sharing::Endpoint::default(),
                    generation: Arc::new(AtomicU64::new(0)),
                    ordered,
                    snapshot: Arc::new(Mutex::new(None)),
                },
                sender,
                incoming: tx,
                receiver,
                counters: Counters::default(),
            }
        }
        fn step(&mut self, now: u64) -> Result<()> {
            self.pump.step(
                &mut self.io,
                &self.outgoing,
                &self.incoming,
                &self.counters,
                now,
            )
        }
    }
    fn pair() -> (Endpoint, Endpoint) {
        let a = Rc::new(RefCell::new(VecDeque::new()));
        let b = Rc::new(RefCell::new(VecDeque::new()));
        (
            Endpoint::new(Peer::Client, a.clone(), b.clone()),
            Endpoint::new(Peer::Host, b, a),
        )
    }
    #[test]
    fn eos_codec_isolates_reconnect_and_retained_races_from_old_input_and_results() -> Result<()> {
        let (mut host, mut guest) = pair();
        let mut now = 0;
        let mut previous = 0;
        for (revision, nonce) in [(2, 100), (5, 100), (5, 300), (9, 300)] {
            let generation = crate::eos::reconnect::generation(revision, nonce)?;
            host.outgoing
                .generation
                .store(generation, Ordering::Relaxed);
            guest
                .outgoing
                .generation
                .store(generation, Ordering::Relaxed);
            // Inject an old packet on the actual framed wire, ahead of admission.
            host.sender.send(Packet {
                generation: previous,
                message: Message::ResultsSeen { tick: 999 },
                image: vec![],
            })?;
            let image = vec![generation as u8; 32_000];
            host.sender.send(Packet {
                generation,
                image: image.clone(),
                message: Message::Welcome {
                    phase: crate::lan::Phase::Ready,
                    revision: 1,
                    driver: Some("guest".into()),
                    checkpoint: None,
                    launch: None,
                    metadata: serde_json::Value::Null,
                    schema: serde_json::Value::Null,
                    assets: vec![],
                    hz: 30,
                },
            })?;
            let mut welcome = false;
            for _ in 0..1000 {
                now += 1;
                host.step(now)?;
                guest.step(now)?;
                if let Ok(packet) = guest.receiver.try_recv() {
                    let packet = packet?;
                    assert_eq!(packet.generation, generation);
                    assert_eq!(packet.image, image);
                    assert!(matches!(packet.message, Message::Welcome { .. }));
                    welcome = true;
                    break;
                }
            }
            assert!(welcome);
            guest.sender.send(Packet {
                generation: previous,
                image: vec![],
                message: Message::Input {
                    first: crate::lan::Input {
                        sequence: 999,
                        observed_tick: 999,
                        keys: [1; 4],
                        presses: [crate::lan::Press::default(); 4],
                        active: true,
                        paused: false,
                        ready: true,
                        sent_ms: 999,
                    },
                    following: vec![[0; 4]],
                },
            })?;
            guest.sender.send(Packet {
                generation,
                image: vec![],
                message: Message::ResultsSeen { tick: 10 },
            })?;
            let mut acknowledged = false;
            for _ in 0..1000 {
                now += 1;
                host.step(now)?;
                guest.step(now)?;
                if let Ok(packet) = host.receiver.try_recv() {
                    let packet = packet?;
                    assert_eq!(packet.generation, generation);
                    assert!(matches!(packet.message, Message::ResultsSeen { tick: 10 }));
                    acknowledged = true;
                    break;
                }
            }
            assert!(acknowledged);
            previous = generation;
        }
        Ok(())
    }
    #[test]
    fn receiver_stall_bounds_snapshot_traffic_and_resumes_with_current_deltas() -> Result<()> {
        use crate::lan::replication::{
            HISTORY_BYTES, History, Sender, WINDOW,
            tests::{image as network_image, world},
        };
        let (mut host, mut guest) = pair();
        // Start after admission; the large Welcome path is exercised separately.
        guest.pump.welcomed = true;
        guest.pump.receiver = datagram::Receiver::new(limits(Peer::Host, true).0 + 4)?;
        let mut sender = Sender::default();
        let mut history = History::default();
        let mut sequence = 0;
        let mut accepted = 0;
        let mut latest_tick = 0;
        let mut deltas = 0;
        let mut seed = 173u64;
        let original: Vec<u8> = (0..8192)
            .map(|_| {
                seed ^= seed << 13;
                seed ^= seed >> 7;
                seed ^= seed << 17;
                seed as u8
            })
            .collect();
        let world = world();
        let admission = network_image(&world, &original, None);
        sender.admit(admission.clone());
        history.admit(admission);
        for now in 0u64..2400 {
            while let Ok(packet) = host.receiver.try_recv() {
                let Message::SnapshotAck { sequence } = packet?.message else {
                    panic!("Expected snapshot acknowledgement");
                };
                sender.acknowledge(sequence)?;
            }
            if now % 34 == 0 && sender.ready(now)? {
                sequence += 1;
                let mut state = original.clone();
                state[..8].copy_from_slice(&now.to_le_bytes());
                let image = network_image(&world, &state, None);
                let (baseline, payload) = sender.encode(&image, now)?.expect("credit");
                *host.outgoing.snapshot.lock().unwrap() = Some(Packet {
                    generation: 0,
                    message: Message::Snapshot {
                        sequence,
                        baseline,
                        image_sha256: image.hash().to_owned(),
                        tick: now,
                        phase: crate::lan::Phase::Racing,
                        countdown_ms: 0,
                        acknowledged: 0,
                        controls: vec![[0; 4], [0; 4]],
                        echo_ms: 0,
                    },
                    image: payload,
                });
                sender.sent(sequence, image, now)?;
            }
            host.step(now)?;
            guest.step(now)?;
            // Leave the application consumer blocked for longer than both the
            // old baseline history and the recovery delay, including EOS queues.
            if now >= 1200
                && now % 10 == 0
                && let Ok(packet) = guest.receiver.try_recv()
            {
                let packet = packet?;
                let Message::Snapshot {
                    sequence,
                    baseline,
                    image_sha256,
                    tick,
                    ..
                } = packet.message
                else {
                    panic!("Expected snapshot");
                };
                assert!(sequence > accepted);
                let image = history
                    .decode(baseline, sequence, &image_sha256, &packet.image)?
                    .unwrap();
                let state = &image.state()[4..];
                assert_eq!(u64::from_le_bytes(state[..8].try_into()?), tick);
                assert_eq!(state[8..], original[8..]);
                history.insert(sequence, std::sync::Arc::new(image))?;
                guest
                    .sender
                    .send(Packet::new(Message::SnapshotAck { sequence }))?;
                accepted = sequence;
                latest_tick = tick;
                deltas += usize::from(baseline.is_some());
            }
            assert!(sender.in_flight() <= WINDOW + 1);
            assert!(sender.retained_bytes() <= HISTORY_BYTES);
            if now < 1200 {
                assert!(sequence <= WINDOW as u64 + 1);
            }
            if now == 1199 {
                assert_eq!(sequence, WINDOW as u64 + 1, "one recovery, then stop");
            }
        }
        assert!(
            latest_tick > 2300,
            "must capture current state when credit returns"
        );
        assert!(deltas > 20, "baseline must survive the consumer stall");
        Ok(())
    }
    #[test]
    fn welcome_snapshot_and_result_ack_survive_fragment_and_consumer_backpressure() -> Result<()> {
        let (mut host, mut guest) = pair();
        guest.sender.send(Packet::new(Message::Hello {
            protocol: crate::lan::PROTOCOL.into(),
            build: "test".into(),
        }))?;
        guest.io.blocked = true;
        guest.step(0)?;
        assert_eq!(guest.pump.sending.as_ref().unwrap().index, 0);
        guest.io.blocked = false;
        guest.step(1)?;
        host.step(1)?;
        assert!(matches!(
            host.receiver.try_recv()??.message,
            Message::Hello { .. }
        ));
        let mut seed = 173u64;
        let image: Vec<u8> = (0..8 * 1024 * 1024)
            .map(|_| {
                seed ^= seed << 13;
                seed ^= seed >> 7;
                seed ^= seed << 17;
                seed as u8
            })
            .collect();
        let welcome = Packet {
            generation: 0,
            message: Message::Welcome {
                phase: crate::lan::Phase::Ready,
                revision: 1,
                driver: Some("guest".into()),
                checkpoint: None,
                launch: None,
                metadata: serde_json::json!({}),
                schema: serde_json::json!({}),
                assets: vec![],
                hz: 30,
            },
            image: image.clone(),
        };
        host.sender.send(welcome)?;
        let mut received_welcome = false;
        for now in (2..16_000).step_by(4) {
            host.step(now)?;
            guest.step(now)?;
            if now % 7 == 0
                && let Ok(packet) = guest.receiver.try_recv()
            {
                let packet = packet?;
                assert!(matches!(packet.message, Message::Welcome { .. }));
                assert_eq!(packet.image, image);
                assert!(
                    now > 5002,
                    "Progressing Welcome must outlive the stall timeout"
                );
                received_welcome = true;
                break;
            }
        }
        assert!(received_welcome);
        // The host's ordinary coalesced snapshot lane carries exact image bytes.
        *host.outgoing.snapshot.lock().unwrap() = Some(Packet {
            generation: 0,
            message: Message::Snapshot {
                sequence: 3,
                baseline: None,
                image_sha256: crate::assets::sha256(&image),
                tick: 9,
                phase: crate::lan::Phase::Results,
                countdown_ms: 0,
                acknowledged: 1,
                controls: vec![[0; 4], [0; 4]],
                echo_ms: 0,
            },
            image: image.clone(),
        });
        let mut received_snapshot = false;
        for now in 16_000..20_000 {
            host.step(now)?;
            guest.step(now)?;
            if now % 7 == 0
                && let Ok(packet) = guest.receiver.try_recv()
            {
                let packet = packet?;
                assert!(matches!(
                    packet.message,
                    Message::Snapshot { sequence: 3, .. }
                ));
                assert_eq!(packet.image, image);
                received_snapshot = true;
                break;
            }
        }
        assert!(received_snapshot);
        guest
            .sender
            .send(Packet::new(Message::ResultsSeen { tick: 9 }))?;
        guest.step(20_000)?;
        host.step(20_000)?;
        assert!(matches!(
            host.receiver.try_recv()??.message,
            Message::ResultsSeen { tick: 9 }
        ));
        // Preserve ordered controls when the consumer stops draining its one-slot queue.
        host.sender
            .send(Packet::new(Message::ResultsSeen { tick: 9 }))?;
        host.sender.send(Packet::new(Message::Bye {
            reason: "finished".into(),
        }))?;
        for now in 20_001..20_010 {
            host.step(now)?;
            guest.step(now)?;
        }
        assert!(guest.pump.deferred.is_some());
        assert!(matches!(
            guest.receiver.try_recv()??.message,
            Message::ResultsSeen { .. }
        ));
        guest.step(20_010)?;
        assert!(matches!(
            guest.receiver.try_recv()??.message,
            Message::Bye { .. }
        ));
        Ok(())
    }
    #[test]
    fn wrong_channel_role_and_stalled_send_fail_boundedly() -> Result<()> {
        let (mut host, mut guest) = pair();
        host.io.incoming.borrow_mut().push_back((1, vec![0]));
        assert!(host.step(0).unwrap_err().to_string().contains("channel"));
        guest.sender.send(Packet::new(Message::SessionState {
            revision: 1,
            phase: crate::lan::Phase::Racing,
        }))?;
        guest.step(1)?;
        assert!(
            host.step(1)
                .unwrap_err()
                .to_string()
                .contains("Unauthorized")
        );
        let (mut host, _) = pair();
        host.io.blocked = true;
        host.sender.send(Packet::new(Message::Bye {
            reason: "test".into(),
        }))?;
        host.step(0)?;
        assert!(host.step(5000).unwrap_err().to_string().contains("stalled"));
        Ok(())
    }
}
