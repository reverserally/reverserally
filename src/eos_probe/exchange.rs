//! The same bounded exchange state machine is used by the live SDK and offline tests.
use anyhow::{Result, ensure};
use reverserally_game::{
    assets::sha256,
    lan::{
        Message, Packet, Phase,
        datagram::{self, Receiver, Transfer},
        transport::Peer,
    },
};
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;

const CONTROL: u8 = 0;
const SNAPSHOT: u8 = 1;
const BUILD: &str = concat!(env!("GAME_SOURCE_ID"), "/", env!("GAME_RUSTC"));
const PROTOCOL: &str = "reverserally-eos-probe-v1";
const MAX_WIRE: usize = reverserally_game::lan::replication::MAX_IMAGE + 5120;

#[derive(Serialize, Deserialize)]
#[serde(tag = "type", deny_unknown_fields)]
enum Control {
    Hello {
        protocol: String,
        build: String,
        nonce: String,
        bytes: usize,
        sha256: String,
    },
    Ready {
        nonce: String,
    },
    Ack {
        nonce: String,
        sha256: String,
    },
    Done {
        nonce: String,
    },
}
struct Remote {
    nonce: String,
    bytes: usize,
    hash: String,
}
pub struct Exchange {
    nonce: String,
    hash: String,
    bytes: usize,
    tx: Transfer,
    next: usize,
    rx: Receiver,
    remote: Option<Remote>,
    ready: bool,
    received: bool,
    acknowledged: bool,
    done: bool,
    controls: VecDeque<Vec<u8>>,
    sent_datagrams: u64,
    received_datagrams: u64,
}
#[derive(Debug, Serialize)]
pub struct Report {
    pub mode: &'static str,
    pub status: &'static str,
    pub sdk_version: Option<String>,
    pub network: Option<String>,
    pub force_relay: bool,
    pub sent_image_bytes: usize,
    pub sent_image_sha256: String,
    pub received_image_bytes: usize,
    pub received_image_sha256: String,
    pub compressed_message_bytes: usize,
    pub sent_datagrams: u64,
    pub received_datagrams: u64,
    pub remote_acknowledged: bool,
}
impl Exchange {
    pub fn new(image: Vec<u8>) -> Result<Self> {
        ensure!(
            !image.is_empty() && image.len() <= reverserally_game::lan::replication::MAX_IMAGE,
            "Probe payload must be 1 byte to 8 MiB"
        );
        let mut nonce = [0; 16];
        getrandom::fill(&mut nonce).map_err(|_| anyhow::anyhow!("Cannot generate probe nonce"))?;
        let nonce = reverserally_game::assets::hex(&nonce);
        let hash = sha256(&image);
        let bytes = image.len();
        let tx = Transfer::packet(
            1,
            Packet {
                generation: 0,
                message: Message::Snapshot {
                    sequence: 1,
                    baseline: None,
                    image_sha256: hash.clone(),
                    tick: 0,
                    phase: Phase::Waiting,
                    countdown_ms: 0,
                    acknowledged: 0,
                    controls: vec![[0; 4], [0; 4]],
                    echo_ms: 0,
                },
                image,
            },
        )?;
        let mut exchange = Self {
            nonce: nonce.clone(),
            hash: hash.clone(),
            bytes,
            tx,
            next: 0,
            rx: Receiver::new(MAX_WIRE)?,
            remote: None,
            ready: false,
            received: false,
            acknowledged: false,
            done: false,
            controls: VecDeque::new(),
            sent_datagrams: 0,
            received_datagrams: 0,
        };
        exchange.control(Control::Hello {
            protocol: PROTOCOL.into(),
            build: BUILD.into(),
            nonce,
            bytes,
            sha256: hash,
        })?;
        Ok(exchange)
    }
    fn control(&mut self, control: Control) -> Result<()> {
        ensure!(self.controls.len() < 4, "Probe control queue full");
        let bytes = serde_json::to_vec(&control)?;
        ensure!(
            bytes.len() <= datagram::DATAGRAM_BYTES,
            "Probe control exceeds packet limit"
        );
        self.controls.push_back(bytes);
        Ok(())
    }
    /// The packet is retained until sent() is called after SDK acceptance.
    pub fn outgoing(&self) -> Result<Option<(u8, Vec<u8>)>> {
        if let Some(control) = self.controls.front() {
            return Ok(Some((CONTROL, control.clone())));
        }
        if self.ready && self.next < self.tx.fragment_count() {
            return Ok(Some((SNAPSHOT, self.tx.fragment(self.next)?)));
        }
        Ok(None)
    }
    pub fn sent(&mut self) {
        if self.controls.pop_front().is_none() {
            self.next += 1;
        }
        self.sent_datagrams += 1;
    }
    pub fn receive(&mut self, channel: u8, bytes: &[u8], now_ms: u64) -> Result<()> {
        ensure!(
            bytes.len() <= datagram::DATAGRAM_BYTES,
            "Probe packet exceeds limit"
        );
        self.received_datagrams += 1;
        match channel {
            CONTROL => match serde_json::from_slice::<Control>(bytes)? {
                Control::Hello {
                    protocol,
                    build,
                    nonce,
                    bytes,
                    sha256: hash,
                } => {
                    ensure!(self.remote.is_none(), "Repeated probe hello");
                    ensure!(
                        protocol == PROTOCOL && build == BUILD,
                        "Incompatible probe sources/toolchain"
                    );
                    ensure!(
                        nonce.len() == 32 && nonce.bytes().all(|b| b.is_ascii_hexdigit()),
                        "Invalid probe nonce"
                    );
                    ensure!(
                        hash.len() == 64 && hash.bytes().all(|b| b.is_ascii_hexdigit()),
                        "Invalid probe hash"
                    );
                    ensure!(
                        (1..=reverserally_game::lan::replication::MAX_IMAGE).contains(&bytes),
                        "Probe payload exceeds limit"
                    );
                    self.control(Control::Ready {
                        nonce: nonce.clone(),
                    })?;
                    self.remote = Some(Remote { nonce, bytes, hash });
                }
                Control::Ready { nonce } => {
                    ensure!(
                        self.remote.is_some() && nonce == self.nonce && !self.ready,
                        "Unexpected probe ready"
                    );
                    self.ready = true;
                }
                Control::Ack { nonce, sha256 } => {
                    ensure!(
                        self.ready
                            && self.next == self.tx.fragment_count()
                            && !self.acknowledged
                            && nonce == self.nonce
                            && sha256 == self.hash,
                        "Invalid snapshot acknowledgement"
                    );
                    self.acknowledged = true;
                    self.control(Control::Done {
                        nonce: self.nonce.clone(),
                    })?;
                }
                Control::Done { nonce } => {
                    ensure!(
                        self.received
                            && !self.done
                            && self.remote.as_ref().is_some_and(|r| r.nonce == nonce),
                        "Unexpected completion acknowledgement"
                    );
                    self.done = true;
                }
            },
            SNAPSHOT => {
                ensure!(self.remote.is_some(), "Snapshot before peer hello");
                if let Some(wire) = self.rx.receive(bytes, now_ms)? {
                    ensure!(!self.received, "Unexpected second snapshot");
                    let packet = datagram::decode_packet(&wire, Peer::Host, true)?;
                    let remote = self.remote.as_ref().unwrap();
                    ensure!(
                        matches!(packet.message, Message::Snapshot { sequence: 1, baseline: None, ref image_sha256, .. } if *image_sha256 == remote.hash),
                        "Invalid probe snapshot header"
                    );
                    ensure!(
                        packet.image.len() == remote.bytes && sha256(&packet.image) == remote.hash,
                        "Snapshot bytes differ from peer offer"
                    );
                    self.control(Control::Ack {
                        nonce: remote.nonce.clone(),
                        sha256: remote.hash.clone(),
                    })?;
                    self.received = true;
                }
            }
            _ => anyhow::bail!("Unexpected probe channel"),
        }
        Ok(())
    }
    pub fn check_timeout(&mut self, now_ms: u64) -> Result<()> {
        self.rx.check_timeout(now_ms)
    }
    pub fn complete(&self) -> bool {
        self.received && self.acknowledged && self.done && self.controls.is_empty()
    }
    pub fn report(&self) -> Result<Report> {
        ensure!(self.complete(), "Probe exchange is incomplete");
        let remote = self.remote.as_ref().unwrap();
        Ok(Report {
            mode: "offline",
            status: "passed",
            sdk_version: None,
            network: None,
            force_relay: false,
            sent_image_bytes: self.bytes,
            sent_image_sha256: self.hash.clone(),
            received_image_bytes: remote.bytes,
            received_image_sha256: remote.hash.clone(),
            compressed_message_bytes: self.tx.wire_bytes(),
            sent_datagrams: self.sent_datagrams,
            received_datagrams: self.received_datagrams,
            remote_acknowledged: self.acknowledged,
        })
    }
}

/// Deterministic, poorly compressible bytes exercise multi-packet snapshots.
pub fn payload(size: usize, seed: u64) -> Vec<u8> {
    let mut state = seed;
    (0..size)
        .map(|_| {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            state as u8
        })
        .collect()
}
pub fn offline(size: usize) -> Result<Report> {
    let mut a = Exchange::new(payload(size, 173))?;
    let mut b = Exchange::new(payload(size, 175))?;
    for step in 0..100_000u64 {
        for direction in 0..2 {
            let (sender, receiver) = if direction == 0 {
                (&mut a, &mut b)
            } else {
                (&mut b, &mut a)
            };
            if let Some((channel, bytes)) = sender.outgoing()? {
                // Skip one out of seven sends to exercise retained backpressure.
                if step % 7 == 0 {
                    continue;
                }
                sender.sent();
                receiver.receive(channel, &bytes, step / 10)?;
                if channel == SNAPSHOT && step % 11 == 0 {
                    receiver.receive(channel, &bytes, step / 10)?;
                }
            }
        }
        if a.complete() && b.complete() {
            return a.report();
        }
    }
    anyhow::bail!("Offline exchange failed to complete")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn large_bidirectional_snapshots_acknowledged_under_backpressure() -> Result<()> {
        let report = offline(1024 * 1024)?;
        assert!(report.remote_acknowledged && report.sent_datagrams > 800);
        assert_ne!(report.sent_image_sha256, report.received_image_sha256);
        assert!(report.network.is_none());
        Ok(())
    }
    #[test]
    fn wrong_build_early_ack_and_unknown_channel_fail() -> Result<()> {
        let mut a = Exchange::new(vec![1; 2000])?;
        assert!(a.report().is_err());
        let bad = serde_json::to_vec(&Control::Hello {
            protocol: PROTOCOL.into(),
            build: "wrong".into(),
            nonce: "a".repeat(32),
            bytes: 1,
            sha256: "b".repeat(64),
        })?;
        assert!(a.receive(CONTROL, &bad, 0).is_err());
        let early_ack = serde_json::to_vec(&Control::Ack {
            nonce: a.nonce.clone(),
            sha256: a.hash.clone(),
        })?;
        assert!(a.receive(CONTROL, &early_ack, 0).is_err());
        assert!(a.receive(99, &[1], 0).is_err());
        assert!(!a.complete());
        Ok(())
    }
    #[test]
    fn missing_data_or_ack_cannot_report_success() -> Result<()> {
        let mut a = Exchange::new(payload(8000, 9))?;
        let mut b = Exchange::new(payload(9000, 10))?;
        for step in 0..100 {
            for direction in 0..2 {
                let (sender, receiver) = if direction == 0 {
                    (&mut a, &mut b)
                } else {
                    (&mut b, &mut a)
                };
                if let Some((channel, bytes)) = sender.outgoing()? {
                    sender.sent();
                    if channel == CONTROL {
                        receiver.receive(channel, &bytes, step)?;
                    }
                }
            }
        }
        assert!(a.report().is_err() && b.report().is_err());
        Ok(())
    }
}
