//! Reliable-message fragmentation for EOS races and the standalone probe.
//! One in-flight message per direction; the caller owns backpressure and deadlines.
//! Both transports retain the same bounded application codec and role checks.
use super::{Packet, transport};
use anyhow::{Result, ensure};

pub const DATAGRAM_BYTES: usize = 1170;
const HEADER: usize = 32;
const PAYLOAD: usize = DATAGRAM_BYTES - HEADER;
pub const MAX_MESSAGE: usize = 32 * 1024 * 1024 + 12;
pub const ASSEMBLY_TIMEOUT_MS: u64 = 30_000;
const MAGIC: &[u8; 4] = b"RRE2";

/// Owns one compressed game packet. It creates fragments on demand rather than
/// allocating a second queue containing every datagram of a large snapshot.
pub struct Transfer {
    id: u64,
    generation: u64,
    wire: Vec<u8>,
}
impl Transfer {
    pub fn packet(id: u64, packet: Packet) -> Result<Self> {
        let generation = packet.generation;
        let mut transfer = Self::bytes(id, transport::encode(packet)?)?;
        transfer.generation = generation;
        Ok(transfer)
    }
    fn bytes(id: u64, wire: Vec<u8>) -> Result<Self> {
        ensure!(id > 0, "Zero transfer ID");
        ensure!(
            !wire.is_empty() && wire.len() <= MAX_MESSAGE,
            "Transfer size exceeds limit"
        );
        Ok(Self {
            id,
            generation: 0,
            wire,
        })
    }
    pub fn fragment_count(&self) -> usize {
        self.wire.len().div_ceil(PAYLOAD)
    }
    pub fn wire_bytes(&self) -> usize {
        self.wire.len()
    }
    pub fn fragment(&self, index: usize) -> Result<Vec<u8>> {
        ensure!(index < self.fragment_count(), "Fragment index out of range");
        let start = index * PAYLOAD;
        let end = (start + PAYLOAD).min(self.wire.len());
        let mut bytes = Vec::with_capacity(HEADER + end - start);
        bytes.extend_from_slice(MAGIC);
        bytes.extend_from_slice(&self.id.to_le_bytes());
        bytes.extend_from_slice(&(self.wire.len() as u32).to_le_bytes());
        bytes.extend_from_slice(&(index as u32).to_le_bytes());
        bytes.extend_from_slice(&(self.fragment_count() as u32).to_le_bytes());
        bytes.extend_from_slice(&self.generation.to_le_bytes());
        bytes.extend_from_slice(&self.wire[start..end]);
        Ok(bytes)
    }
}

struct Assembly {
    id: u64,
    started_ms: u64,
    wire: Vec<u8>,
    seen: Vec<bool>,
    remaining: usize,
}

/// Single-peer assembler with a caller-selected role limit, fixed deadline and
/// duplicate suppression. A new ID cannot evict an unfinished reliable message.
pub struct Receiver {
    generation: u64,
    limit: usize,
    completed: u64,
    assembly: Option<Assembly>,
}
impl Receiver {
    /// Filter stale fragments before their IDs, sizes or partial assemblies can
    /// affect a new connection/race. A generation never shares assembly state.
    pub fn set_generation(&mut self, generation: u64) {
        if self.generation != generation {
            self.generation = generation;
            self.assembly = None;
            self.completed = 0;
        }
    }
    /// Change admission bounds without forgetting reliable transfer IDs or
    /// discarding an in-flight message from the preceding race.
    pub fn set_limit(&mut self, limit: usize) -> Result<()> {
        ensure!((1..=MAX_MESSAGE).contains(&limit), "Invalid assembly limit");
        self.limit = limit;
        Ok(())
    }
    pub fn new(limit: usize) -> Result<Self> {
        ensure!((1..=MAX_MESSAGE).contains(&limit), "Invalid assembly limit");
        Ok(Self {
            generation: 0,
            limit,
            completed: 0,
            assembly: None,
        })
    }
    pub fn check_timeout(&mut self, now_ms: u64) -> Result<()> {
        if self
            .assembly
            .as_ref()
            .is_some_and(|a| now_ms.saturating_sub(a.started_ms) >= ASSEMBLY_TIMEOUT_MS)
        {
            self.assembly = None;
            anyhow::bail!("Incomplete EOS message expired");
        }
        Ok(())
    }
    pub fn receive(&mut self, packet: &[u8], now_ms: u64) -> Result<Option<Vec<u8>>> {
        self.check_timeout(now_ms)?;
        ensure!(
            (HEADER + 1..=DATAGRAM_BYTES).contains(&packet.len()),
            "Invalid datagram size"
        );
        ensure!(&packet[..4] == MAGIC, "Incompatible EOS fragment protocol");
        if u64::from_le_bytes(packet[24..32].try_into()?) != self.generation {
            return Ok(None);
        }
        let id = u64::from_le_bytes(packet[4..12].try_into()?);
        let size = u32::from_le_bytes(packet[12..16].try_into()?) as usize;
        let index = u32::from_le_bytes(packet[16..20].try_into()?) as usize;
        let count = u32::from_le_bytes(packet[20..24].try_into()?) as usize;
        ensure!(
            id > 0 && size > 0 && size <= self.limit,
            "Invalid transfer ID or size"
        );
        ensure!(
            count == size.div_ceil(PAYLOAD) && index < count,
            "Invalid fragment count or index"
        );
        let start = index * PAYLOAD;
        let end = (start + PAYLOAD).min(size);
        ensure!(
            packet.len() == HEADER + end - start,
            "Invalid fragment payload length"
        );
        if id <= self.completed {
            return Ok(None);
        }
        let a = self.assembly.get_or_insert_with(|| Assembly {
            id,
            started_ms: now_ms,
            wire: vec![0; size],
            seen: vec![false; count],
            remaining: count,
        });
        ensure!(
            a.id == id && a.wire.len() == size,
            "Interleaved or inconsistent reliable message: assembling ID {} ({} bytes, {} of {} fragments missing); received ID {id} ({size} bytes), fragment {index}/{count}",
            a.id,
            a.wire.len(),
            a.remaining,
            a.seen.len()
        );
        if a.seen[index] {
            ensure!(
                a.wire[start..end] == packet[HEADER..],
                "Conflicting duplicate fragment"
            );
            return Ok(None);
        }
        a.wire[start..end].copy_from_slice(&packet[HEADER..]);
        a.seen[index] = true;
        a.remaining -= 1;
        if a.remaining != 0 {
            return Ok(None);
        }
        self.completed = id;
        Ok(Some(self.assembly.take().unwrap().wire))
    }
}

/// Preserve the TCP codec's decompression, role and image bounds after assembly.
pub fn decode_packet(wire: &[u8], peer: transport::Peer, welcomed: bool) -> Result<Packet> {
    ensure!(
        wire.len() >= 4 && wire.len() <= MAX_MESSAGE,
        "Invalid message size"
    );
    ensure!(
        u32::from_le_bytes(wire[..4].try_into()?) as usize == wire.len() - 4,
        "Invalid message framing"
    );
    transport::decode(&wire[4..], peer, welcomed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lan::{Message, Phase};

    #[test]
    fn receive_queue_loss_is_detected_when_the_next_ordered_message_arrives() -> Result<()> {
        // Match the failed join's compressed Welcome size. Model a stalled
        // consumer behind the 256 KiB SDK receive queue, then a later control.
        // Reliable ordering does not recover packets discarded by that queue.
        let welcome = Transfer::bytes(1, vec![5; 672_916])?;
        let phase = Transfer::bytes(2, vec![9; 69])?;
        let mut rx = Receiver::new(MAX_MESSAGE)?;
        let mut queued_bytes = 0;
        let mut kept = 0;
        for index in 0..welcome.fragment_count() {
            let fragment = welcome.fragment(index)?;
            if queued_bytes + fragment.len() > 256 * 1024 {
                break;
            }
            queued_bytes += fragment.len();
            kept += 1;
            assert!(rx.receive(&fragment, 0)?.is_none());
        }
        assert!(kept < welcome.fragment_count());
        let error = rx.receive(&phase.fragment(0)?, 1).unwrap_err().to_string();
        assert!(error.contains("assembling ID 1 (672916 bytes"), "{error}");
        assert!(
            error.contains("fragments missing); received ID 2"),
            "{error}"
        );
        // A lossless delivery of the same burst completes both messages.
        let mut rx = Receiver::new(MAX_MESSAGE)?;
        let mut restored = None;
        for index in 0..welcome.fragment_count() {
            restored = rx.receive(&welcome.fragment(index)?, 0)?;
        }
        assert_eq!(restored.unwrap(), welcome.wire);
        assert_eq!(rx.receive(&phase.fragment(0)?, 1)?.unwrap(), phase.wire);
        Ok(())
    }

    #[test]
    fn reversed_and_duplicate_fragments_restore_exact_packet() -> Result<()> {
        let image: Vec<u8> = (0..80_000u32)
            .flat_map(|i| i.wrapping_mul(2654435761).to_le_bytes())
            .collect();
        let hash = crate::assets::sha256(&image);
        let tx = Transfer::packet(
            7,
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
                image: image.clone(),
            },
        )?;
        let mut rx = Receiver::new(MAX_MESSAGE)?;
        assert!(tx.fragment_count() > 1);
        for i in (1..tx.fragment_count()).rev() {
            let part = tx.fragment(i)?;
            assert!(part.len() <= DATAGRAM_BYTES);
            assert!(rx.receive(&part, 0)?.is_none());
            assert!(rx.receive(&part, 1)?.is_none());
        }
        let wire = rx.receive(&tx.fragment(0)?, 2)?.unwrap();
        let decoded = decode_packet(&wire, transport::Peer::Host, true)?;
        assert_eq!(decoded.image, image);
        assert_eq!(crate::assets::sha256(&decoded.image), hash);
        assert!(rx.receive(&tx.fragment(0)?, 3)?.is_none());
        assert!(decode_packet(&wire, transport::Peer::Client, true).is_err());
        Ok(())
    }

    #[test]
    fn malformed_sizes_duplicates_and_interleaving_are_rejected() -> Result<()> {
        let tx = Transfer::bytes(1, vec![5; 3000])?;
        let first = tx.fragment(0)?;
        for n in 0..HEADER + 1 {
            assert!(Receiver::new(3000)?.receive(&first[..n], 0).is_err());
        }
        assert!(Receiver::new(2999)?.receive(&first, 0).is_err());
        let mut rx = Receiver::new(3000)?;
        rx.receive(&first, 0)?;
        let mut changed = first.clone();
        changed[HEADER] ^= 1;
        assert!(rx.receive(&changed, 0).is_err());
        changed = first.clone();
        changed[4] = 2;
        assert!(rx.receive(&changed, 0).is_err());
        changed = first.clone();
        changed[20] = 255;
        assert!(rx.receive(&changed, 0).is_err());
        assert!(rx.check_timeout(ASSEMBLY_TIMEOUT_MS).is_err());
        assert!(rx.assembly.is_none());
        Ok(())
    }
    #[test]
    fn missing_fragments_never_complete_or_extend_deadline() -> Result<()> {
        let tx = Transfer::bytes(1, vec![9; 4000])?;
        let mut rx = Receiver::new(4000)?;
        rx.receive(&tx.fragment(0)?, 100)?;
        assert!(rx.receive(&tx.fragment(1)?, 30_099)?.is_none());
        assert!(rx.receive(&tx.fragment(2)?, 30_100).is_err());
        assert!(Transfer::bytes(0, vec![1]).is_err());
        assert!(Transfer::bytes(1, vec![]).is_err());
        assert!(tx.fragment(tx.fragment_count()).is_err());
        Ok(())
    }
    #[test]
    fn reconnect_discards_old_partial_and_high_id_fragments_before_assembly() -> Result<()> {
        let mut old = Transfer::bytes(999, vec![5; 4000])?;
        old.generation = 107;
        let mut fresh = Transfer::bytes(1, vec![9; 4000])?;
        fresh.generation = 207;
        let mut rx = Receiver::new(4000)?;
        rx.set_generation(old.generation);
        assert!(rx.receive(&old.fragment(0)?, 0)?.is_none());
        rx.set_generation(fresh.generation);
        for i in 0..fresh.fragment_count() {
            assert!(rx.receive(&old.fragment(i)?, 1)?.is_none());
            let restored = rx.receive(&fresh.fragment(i)?, 2)?;
            if i + 1 == fresh.fragment_count() {
                assert_eq!(restored.unwrap(), fresh.wire);
            } else {
                assert!(restored.is_none());
            }
        }
        assert!(rx.receive(&old.fragment(0)?, 3)?.is_none());
        assert!(rx.assembly.is_none());
        assert_eq!(rx.completed, 1);
        Ok(())
    }
}
