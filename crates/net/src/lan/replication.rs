//! Lossless acknowledged baselines. A missing baseline never becomes world state.
//! Images share raster pages, so a retained image is charged for its state,
//! its page hashes and the raster pages it does not share with the image
//! retained before it.
use super::state::Image;
use anyhow::{Context, Result, ensure};
use std::{collections::VecDeque, sync::Arc};

/// Bound on an image's state: every changing field except the rasters.
pub const MAX_IMAGE: usize = 8 * 1024 * 1024;
pub const WINDOW: usize = 32;
// An acknowledged baseline, the regular window, and one recovery image.
pub const HISTORY: usize = WINDOW + 2;
pub const RETAINED_BYTES: usize = 32 * 1024 * 1024;
pub const HISTORY_BYTES: usize = RETAINED_BYTES + MAX_IMAGE;
pub const RECOVERY_MS: u64 = 1000;
pub const ACK_TIMEOUT_MS: u64 = 5000;

struct Retained {
    sequence: u64,
    image: Arc<Image>,
    bytes: usize,
}

/// How the next image is sent, with the bytes it is charged.
enum Slot {
    /// Patched against the acknowledged baseline.
    Delta(usize),
    /// Patched against the admission: nothing has been acknowledged.
    Keyframe(usize),
    /// The one extra keyframe after a second without credit.
    Recovery(usize),
    /// A keyframe that releases the baseline, for a sender with nothing in
    /// flight whose baseline leaves too little credit.
    Fresh(usize),
}

/// Keep sending fresh state through short ACK delays, retaining the acknowledged
/// baseline and outstanding images until a cumulative ACK retires them. Both
/// image count and bytes are bounded. One extra recovery image is allowed after
/// a second without credit; a stalled peer still times out after five seconds.
/// Keyframes patch against the admitted image, which both ends keep. A sender
/// with nothing in flight whose baseline leaves too little credit releases it
/// and sends a keyframe, so it never waits for an acknowledgement that cannot
/// come.
#[derive(Default)]
pub struct Sender {
    admission: Option<Arc<Image>>,
    baseline: Option<Retained>,
    pending: VecDeque<(Retained, u64)>,
    retired: u64,
    recovery: Option<u64>,
}
impl Sender {
    /// Start a peer's admission from the image its Welcome carried.
    pub fn admit(&mut self, admission: Arc<Image>) {
        *self = Self {
            admission: Some(admission),
            ..Self::default()
        };
    }
    pub fn in_flight(&self) -> usize {
        self.pending.len()
    }
    pub fn oldest_age_ms(&self, now: u64) -> u64 {
        self.pending
            .front()
            .map_or(0, |(_, sent)| now.saturating_sub(*sent))
    }
    pub fn retained_bytes(&self) -> usize {
        self.baseline.as_ref().map_or(0, |b| b.bytes)
            + self.pending.iter().map(|(p, _)| p.bytes).sum::<usize>()
    }
    fn cost(&self, image: &Image) -> Result<usize> {
        let previous = self
            .pending
            .back()
            .map(|(p, _)| &p.image)
            .or(self.baseline.as_ref().map(|b| &b.image))
            .or(self.admission.as_ref())
            .context("Snapshot before admission")?;
        Ok(image.retained_since(previous))
    }
    fn normal(&self, bytes: usize) -> bool {
        self.pending.len() < WINDOW && self.retained_bytes() + bytes <= RETAINED_BYTES
    }
    fn recovery_open(&self, now: u64) -> bool {
        self.recovery.is_none()
            && !self.pending.is_empty()
            && self.oldest_age_ms(now) >= RECOVERY_MS
    }
    fn recovery_fits(&self, bytes: usize, now: u64) -> bool {
        self.recovery_open(now) && self.retained_bytes() + bytes <= HISTORY_BYTES
    }
    /// Whether a new image may be captured for this peer. Images capture
    /// cheaply, so the exact byte check waits for [`Sender::encode`].
    pub fn ready(&self, now: u64) -> Result<bool> {
        let age = self.oldest_age_ms(now);
        ensure!(
            age < ACK_TIMEOUT_MS,
            "Snapshot acknowledgement stalled for five seconds"
        );
        Ok(self.normal(0) || self.recovery_open(now))
    }
    /// How `image` would be sent, or `None` when it does not fit.
    fn slot(&self, image: &Image, now: u64) -> Result<Option<Slot>> {
        let admission = self
            .admission
            .as_ref()
            .context("Snapshot before admission")?;
        let bytes = self.cost(image)?;
        if self.normal(bytes) {
            return Ok(Some(if self.baseline.is_some() {
                Slot::Delta(bytes)
            } else {
                Slot::Keyframe(bytes)
            }));
        }
        if self.recovery_fits(bytes, now) {
            return Ok(Some(Slot::Recovery(bytes)));
        }
        // With nothing in flight no acknowledgement or timeout frees credit.
        // Let the baseline go: a keyframe is charged against the admission,
        // which both ends keep, and every image bound fits that credit.
        if self.pending.is_empty() && self.baseline.is_some() {
            let bytes = image.retained_since(admission);
            if bytes <= RETAINED_BYTES {
                return Ok(Some(Slot::Fresh(bytes)));
            }
        }
        Ok(None)
    }
    /// The patch for `image` and the sequence it applies to; `None` is the
    /// admission. A recovery image is always a keyframe. Returns `None` when
    /// the image does not fit the retained bytes; skip this update.
    pub fn encode(&self, image: &Image, now: u64) -> Result<Option<(Option<u64>, Vec<u8>)>> {
        let admission = self
            .admission
            .as_ref()
            .context("Snapshot before admission")?;
        Ok(match self.slot(image, now)? {
            None => None,
            Some(Slot::Delta(_)) => {
                let base = self
                    .baseline
                    .as_ref()
                    .context("Missing snapshot baseline")?;
                Some((Some(base.sequence), image.encode(&base.image)?))
            }
            Some(_) => Some((None, image.encode(admission)?)),
        })
    }
    pub fn sent(&mut self, sequence: u64, image: Arc<Image>, now: u64) -> Result<()> {
        ensure!(self.ready(now)?, "Snapshot window full");
        ensure!(
            sequence
                > self
                    .pending
                    .back()
                    .map_or(self.retired, |(p, _)| p.sequence),
            "Snapshot sequence regressed"
        );
        let bytes = match self.slot(&image, now)?.context("Snapshot window full")? {
            Slot::Delta(bytes) | Slot::Keyframe(bytes) => bytes,
            Slot::Recovery(bytes) => {
                self.recovery = Some(sequence);
                bytes
            }
            Slot::Fresh(bytes) => {
                self.baseline = None;
                bytes
            }
        };
        self.pending.push_back((
            Retained {
                sequence,
                image,
                bytes,
            },
            now,
        ));
        Ok(())
    }
    pub fn acknowledge(&mut self, sequence: u64) -> Result<bool> {
        self.retire(sequence, true)
    }
    pub fn resync(&mut self, sequence: u64) -> Result<bool> {
        // The peer received this image but could not decode it. This returns
        // its credit without claiming it as a usable baseline.
        self.retire(sequence, false)
    }
    fn retire(&mut self, sequence: u64, decoded: bool) -> Result<bool> {
        if sequence <= self.retired {
            return Ok(false);
        }
        ensure!(
            self.pending.iter().any(|(p, _)| p.sequence == sequence),
            "Unknown snapshot acknowledgement"
        );
        while let Some((retained, _)) = self.pending.pop_front() {
            if retained.sequence == sequence {
                self.baseline = decoded.then_some(retained);
                break;
            }
        }
        self.retired = sequence;
        if self.recovery.is_some_and(|s| s <= sequence) {
            self.recovery = None;
        }
        Ok(true)
    }
}

/// A peer's decoded images, newest last, and the admitted image keyframes
/// patch against.
#[derive(Default)]
pub struct History {
    admission: Option<Arc<Image>>,
    images: VecDeque<Retained>,
    bytes: usize,
}
impl History {
    pub fn admit(&mut self, admission: Arc<Image>) {
        *self = Self {
            admission: Some(admission),
            ..Self::default()
        };
    }
    pub fn get(&self, sequence: u64) -> Option<&Arc<Image>> {
        self.images
            .iter()
            .rev()
            .find(|r| r.sequence == sequence)
            .map(|r| &r.image)
    }
    pub fn insert(&mut self, sequence: u64, image: Arc<Image>) -> Result<()> {
        ensure!(
            self.images.back().is_none_or(|r| r.sequence < sequence),
            "Snapshot history sequence regressed"
        );
        let previous = self
            .images
            .back()
            .map(|r| &r.image)
            .or(self.admission.as_ref())
            .context("Snapshot before admission")?;
        let bytes = image.retained_since(previous);
        ensure!(bytes <= HISTORY_BYTES, "Snapshot exceeds history bound");
        while self.images.len() >= HISTORY || self.bytes + bytes > HISTORY_BYTES {
            let oldest = self.images.pop_front().context("Snapshot history empty")?;
            self.bytes -= oldest.bytes;
        }
        self.bytes += bytes;
        self.images.push_back(Retained {
            sequence,
            image,
            bytes,
        });
        Ok(())
    }
    /// None requests a keyframe; malformed images fail the connection.
    pub fn decode(
        &self,
        baseline: Option<u64>,
        sequence: u64,
        hash: &str,
        payload: &[u8],
    ) -> Result<Option<Image>> {
        ensure!(
            sequence > 0 && baseline.is_none_or(|s| s > 0 && s < sequence),
            "Invalid snapshot baseline sequence"
        );
        let base = match baseline {
            None => self
                .admission
                .as_ref()
                .context("Snapshot before admission")?,
            Some(sequence) => match self.get(sequence) {
                Some(base) => base,
                None => return Ok(None),
            },
        };
        let mut image = Image::decode(base, payload, hash)?;
        // Share pages with the image this one will be charged against, as
        // the host's consecutive captures do.
        if let Some(newest) = self
            .images
            .back()
            .map(|r| &r.image)
            .or(self.admission.as_ref())
        {
            image.share_pages(newest)?;
        }
        Ok(Some(image))
    }
}
/// Check an image's state bytes against [`MAX_IMAGE`].
pub fn validate_size(state: &[u8]) -> Result<()> {
    ensure!(
        !state.is_empty() && state.len() <= MAX_IMAGE,
        "LAN world state exceeds 8 MiB limit or is empty"
    );
    Ok(())
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::physics::{rasters::Rasters, world::World};

    /// A small GR1 world for raster pages.
    pub(crate) fn world() -> World {
        constructed(include_bytes!("../../../../assets/tracks/RR/kaward.trk"))
    }
    /// A GR2 world, for rasters of the largest supported size.
    fn gr2_world() -> World {
        constructed(include_bytes!("../../../../assets/tracks/RR/Aragon.track"))
    }
    fn constructed(track: &[u8]) -> World {
        use crate::{assets, physics::world};
        let track = assets::track::Track::decode(track).unwrap();
        let car = assets::car::decode_pack(include_bytes!(
            "../../../../assets/cars/RR/ReverseRally.car"
        ))
        .unwrap()
        .remove(0);
        let human = world::Participant {
            id: world::IDS[0].into(),
            car,
            skill: None,
        };
        World::construct(
            &track,
            &[human],
            1,
            world::Settings::default(),
            0,
            Some(3),
            false,
        )
        .unwrap()
    }
    /// An image of `world`'s rasters with synthetic state bytes.
    pub(crate) fn image(world: &World, state: &[u8], previous: Option<&Image>) -> Arc<Image> {
        let mut bytes = b"NPS5".to_vec();
        bytes.extend_from_slice(state);
        Arc::new(Image::new(bytes, Rasters::of(world), previous).unwrap())
    }
    fn admitted(world: &World) -> (Sender, History, Arc<Image>) {
        let admission = image(world, &[0], None);
        let mut sender = Sender::default();
        sender.admit(admission.clone());
        let mut history = History::default();
        history.admit(admission.clone());
        (sender, history, admission)
    }
    /// Send `image` and return what the guest decodes, if it can.
    fn deliver(
        host: &mut Sender,
        guest: &History,
        sequence: u64,
        image: &Arc<Image>,
        now: u64,
    ) -> (Option<u64>, Option<Image>) {
        let (base, payload) = host.encode(image, now).unwrap().expect("credit");
        host.sent(sequence, image.clone(), now).unwrap();
        let decoded = guest
            .decode(base, sequence, image.hash(), &payload)
            .unwrap();
        if let Some(decoded) = &decoded {
            assert_eq!(decoded.hash(), image.hash());
            assert_eq!(decoded.state(), image.state());
            assert_eq!(decoded.rasters(), image.rasters());
        }
        (base, decoded)
    }

    #[test]
    fn peers_share_capture_bytes_and_retire_baselines_independently() {
        let w = world();
        let (mut first, _, admission) = admitted(&w);
        let mut second = Sender::default();
        second.admit(admission);
        let image = image(&w, &[3; 1024], None);
        first.sent(1, image.clone(), 0).unwrap();
        second.sent(1, image.clone(), 0).unwrap();
        first.acknowledge(1).unwrap();
        assert_eq!(first.in_flight(), 0);
        assert_eq!(second.in_flight(), 1);
        assert_eq!(Arc::strong_count(&image), 3);
        second.resync(1).unwrap();
        assert_eq!(Arc::strong_count(&image), 2);
        assert!(first.retained_bytes() > 1024);
        assert_eq!(second.retained_bytes(), 0);
    }

    #[test]
    fn delayed_acknowledgements_keep_baselines_and_bound_outstanding_snapshots() {
        let mut w = world();
        let (mut host, mut guest, _) = admitted(&w);
        type Delivery = (u64, u64, Option<u64>, Vec<u8>, Arc<Image>);
        let mut wire: VecDeque<Delivery> = VecDeque::new();
        let mut replies = VecDeque::new();
        let mut sequence = 0;
        let mut deltas = 0;
        let mut received = 0;
        let mut previous: Option<Arc<Image>> = None;
        // 700 ms round trips exceed the old eight-image / 267 ms retention.
        // Sample the current world only when credit opens; do not replay a FIFO
        // of obsolete captures after the receiver catches up.
        for now in (0u64..10_000).step_by(10) {
            while replies.front().is_some_and(|&(due, _)| due <= now) {
                let (_, seq) = replies.pop_front().unwrap();
                host.acknowledge(seq).unwrap();
            }
            while wire.front().is_some_and(|(due, ..)| *due <= now) {
                let (_, seq, baseline, payload, image) = wire.pop_front().unwrap();
                let decoded = guest
                    .decode(baseline, seq, image.hash(), &payload)
                    .unwrap()
                    .unwrap();
                assert_eq!(decoded.rasters(), image.rasters());
                guest.insert(seq, Arc::new(decoded)).unwrap();
                replies.push_back((now + 350, seq));
                received += 1;
            }
            // Mark a moving cell every tick, so delayed baselines miss
            // several cumulative page changes.
            let cell = (now as usize * 37) % w.material.len();
            w.material[cell] = (now % 47) as u8;
            if now % 30 == 0 && host.ready(now).unwrap() {
                sequence += 1;
                let image = image(
                    &w,
                    &now.to_le_bytes().repeat(128 + sequence as usize),
                    previous.as_deref(),
                );
                let (baseline, payload) = host.encode(&image, now).unwrap().unwrap();
                deltas += usize::from(baseline.is_some());
                wire.push_back((now + 350, sequence, baseline, payload, image.clone()));
                host.sent(sequence, image.clone(), now).unwrap();
                previous = Some(image);
            }
            assert!(host.in_flight() <= WINDOW);
            assert!(wire.len() + replies.len() <= WINDOW);
        }
        assert!(
            received > 290,
            "700 ms RTT must not throttle the 30 ms cadence"
        );
        assert!(
            deltas > 280,
            "delayed acknowledgements must not cause keyframe churn"
        );
    }

    #[test]
    fn lost_window_gets_one_recovery_keyframe_then_fails_boundedly_without_ack() {
        let w = world();
        let (mut host, guest, _) = admitted(&w);
        for sequence in 1..=WINDOW as u64 {
            host.sent(sequence, image(&w, &[sequence as u8], None), sequence - 1)
                .unwrap();
        }
        assert!(!host.ready(999).unwrap());
        assert!(host.ready(1000).unwrap());
        let recovery = WINDOW as u64 + 1;
        let three = image(&w, &[3], None);
        let (base, decoded) = deliver(&mut host, &guest, recovery, &three, 1000);
        assert_eq!(base, None, "recovery patches against the admission");
        assert!(decoded.is_some());
        assert_eq!(host.in_flight(), WINDOW + 1);
        assert!(!host.ready(4999).unwrap());
        assert!(host.ready(5000).is_err());
        assert!(host.acknowledge(recovery).unwrap());
        assert_eq!(host.in_flight(), 0);
        let four = image(&w, &[4], None);
        let (baseline, patch) = host.encode(&four, 5000).unwrap().unwrap();
        assert_eq!(baseline, Some(recovery));
        assert_eq!(
            Image::decode(&three, &patch, four.hash()).unwrap().state(),
            four.state()
        );
        assert!(!host.acknowledge(2).unwrap());
        assert_eq!(
            host.encode(&image(&w, &[5], None), 5000)
                .unwrap()
                .unwrap()
                .0,
            Some(recovery)
        );
        assert!(host.acknowledge(recovery + 1).is_err());
    }

    #[test]
    fn hotspot_ack_blackouts_keep_fresh_decodable_snapshots_without_bursts() {
        let w = world();
        let (mut host, mut guest, _) = admitted(&w);
        let mut replies = VecDeque::new();
        let mut sequence = 0;
        let mut keyframes = 0;
        let mut max_pending = 0;
        // Reproduce two early ACK blackouts spanning the measured 469/542 ms
        // waits, with a safety margin. Delivery itself remains healthy so this
        // isolates sender-induced starvation from an actual downstream outage.
        for now in (0u64..20_000).step_by(10) {
            let blackout = (4500..5100).contains(&now) || (13_300..13_900).contains(&now);
            if !blackout {
                while replies.front().is_some_and(|&(due, _)| due <= now) {
                    let (_, seq) = replies.pop_front().unwrap();
                    host.acknowledge(seq).unwrap();
                }
            }
            if now % 30 != 0 {
                continue;
            }
            assert!(host.ready(now).unwrap(), "fresh snapshot stalled at {now}");
            sequence += 1;
            let mut state = vec![0; 4096];
            state[..8].copy_from_slice(&now.to_le_bytes());
            let image = image(&w, &state, None);
            let (base, decoded) = deliver(&mut host, &guest, sequence, &image, now);
            keyframes += usize::from(base.is_none());
            guest
                .insert(
                    sequence,
                    Arc::new(decoded.expect("an ACK blackout must not evict the pinned baseline")),
                )
                .unwrap();
            replies.push_back((now + 70, sequence));
            max_pending = max_pending.max(host.in_flight());
            assert!(host.retained_bytes() <= RETAINED_BYTES);
            assert!(guest.bytes <= HISTORY_BYTES);
        }
        assert!(max_pending > 16 && max_pending <= WINDOW);
        assert_eq!(
            keyframes, 3,
            "only the initial unacknowledged images are keyframes"
        );
        assert_eq!(
            sequence, 667,
            "resume at the normal cadence, without catch-up bursts"
        );
    }

    #[test]
    fn large_images_bound_memory_and_allow_only_one_recovery_image() {
        let w = world();
        let (mut host, mut guest, _) = admitted(&w);
        // Four regular images fill the regular byte credit.
        let large = |fill: u8| image(&w, &vec![fill; MAX_IMAGE - 64 * 1024], None);
        for sequence in 1..=4 {
            let image = large(sequence as u8);
            host.sent(sequence, image.clone(), sequence * 10).unwrap();
            guest.insert(sequence, image).unwrap();
            if sequence == 1 {
                host.acknowledge(sequence).unwrap();
            }
        }
        assert!(host.retained_bytes() <= RETAINED_BYTES);
        let five = large(5);
        assert!(host.encode(&five, 500).unwrap().is_none());
        assert!(!host.ready(500).unwrap() || host.encode(&five, 500).unwrap().is_none());
        let (base, _) = host.encode(&five, 1020).unwrap().unwrap();
        assert_eq!(base, None);
        host.sent(5, five.clone(), 1020).unwrap();
        guest.insert(5, five).unwrap();
        assert!(host.retained_bytes() > RETAINED_BYTES);
        assert!(host.retained_bytes() <= HISTORY_BYTES);
        assert!(guest.bytes <= HISTORY_BYTES);
        assert!(
            guest.get(1).is_some(),
            "old baseline remains until recovery is decoded"
        );
        assert!(!host.ready(2000).unwrap());
        assert!(host.ready(5020).is_err());
        host.acknowledge(5).unwrap();
        assert!(host.ready(5020).unwrap());
        assert!(host.retained_bytes() < MAX_IMAGE);
        guest.insert(6, large(6)).unwrap();
        assert!(guest.bytes <= HISTORY_BYTES);
        assert!(guest.get(1).is_none());
        assert!(guest.get(5).is_some());
    }

    #[test]
    fn variable_large_images_keep_referenced_baselines_through_byte_pressure() {
        let w = world();
        let (mut host, mut guest, _) = admitted(&w);
        let mut replies = VecDeque::new();
        let mut sequence = 0;
        let mut waits = 0;
        for now in (0u64..4000).step_by(30) {
            while replies.front().is_some_and(|&(due, _)| due <= now) {
                let (_, seq) = replies.pop_front().unwrap();
                host.acknowledge(seq).unwrap();
            }
            let mut state = vec![0; ((sequence as usize + 1) % 8 + 1) * (MAX_IMAGE / 8 - 1024)];
            state[..8].copy_from_slice(&now.to_le_bytes());
            let image = image(&w, &state, None);
            if !host.ready(now).unwrap() || host.encode(&image, now).unwrap().is_none() {
                waits += 1;
                continue;
            }
            sequence += 1;
            let (_, decoded) = deliver(&mut host, &guest, sequence, &image, now);
            guest
                .insert(
                    sequence,
                    Arc::new(decoded.expect("byte eviction must preserve the sender's baseline")),
                )
                .unwrap();
            replies.push_back((now + 600, sequence));
            assert!(host.retained_bytes() <= RETAINED_BYTES);
            assert!(guest.bytes <= HISTORY_BYTES);
        }
        assert!(waits > 0, "large worlds must respect the byte limit");
        assert!(sequence > 20, "ACKs should reopen byte credit");
    }

    /// Write one cell of every raster page, so every page detaches.
    fn churn_every_page(w: &mut World) {
        use crate::physics::paged::PAGE;
        for cell in (0..w.material.len()).step_by(PAGE) {
            w.material[cell] = (w.material[cell] + 1) % 48;
            w.drawing.base[cell] ^= 1;
            w.drawing.pixels[cell] ^= 1;
            w.drawing.depth[cell] ^= 1;
        }
        for cell in (0..w.local_water.cells.len()).step_by(PAGE) {
            w.local_water.cells[cell] ^= 1;
        }
    }

    /// GR2 raster churn through a 900 ms acknowledgement delay. Guest images
    /// share the pages they have in common, as the host's captures do, so the
    /// guest is charged no more than the host and keeps the baseline the host
    /// patches against.
    #[test]
    fn gr2_raster_churn_through_delayed_acknowledgements_keeps_the_hosts_baseline() {
        let mut w = gr2_world();
        assert_eq!(w.material.len(), 2048 * 2048);
        let (mut host, mut guest, _) = admitted(&w);
        let mut replies = VecDeque::new();
        let mut previous: Option<Arc<Image>> = None;
        let mut sequence = 0;
        let mut deltas = 0;
        let mut written = 0;
        for now in (0u64..3000).step_by(30) {
            while replies.front().is_some_and(|&(due, _)| due <= now) {
                let (_, seq) = replies.pop_front().unwrap();
                host.acknowledge(seq).unwrap();
            }
            // Twenty drawing pages a capture, each a different page.
            for _ in 0..20 {
                w.drawing.pixels[(written * 4099) % w.material.len()] ^= 1;
                written += 1;
            }
            assert!(host.ready(now).unwrap(), "stalled at {now}");
            let image = image(&w, &now.to_le_bytes(), previous.as_deref());
            let (base, payload) = host.encode(&image, now).unwrap().expect("credit");
            sequence += 1;
            host.sent(sequence, image.clone(), now).unwrap();
            let decoded = guest
                .decode(base, sequence, image.hash(), &payload)
                .unwrap()
                .expect("guest history must keep the host's baseline");
            assert_eq!(decoded.rasters(), image.rasters());
            guest.insert(sequence, Arc::new(decoded)).unwrap();
            deltas += usize::from(base.is_some());
            replies.push_back((now + 900, sequence));
            previous = Some(image);
            assert!(guest.bytes <= host.retained_bytes() + RETAINED_BYTES / 8);
            assert!(host.retained_bytes() <= RETAINED_BYTES);
        }
        assert!(deltas > 60, "{deltas} deltas");
    }

    /// A baseline charged for a full GR2 raster set leaves too little credit
    /// for the next such image while nothing is in flight. The sender releases
    /// the baseline and sends a keyframe instead of skipping every update.
    #[test]
    fn an_idle_sender_releases_a_baseline_that_leaves_no_credit() {
        let mut w = gr2_world();
        let (mut host, mut guest, _) = admitted(&w);
        let state = |fill: u8| vec![fill; MAX_IMAGE - 64 * 1024];
        churn_every_page(&mut w);
        let first = image(&w, &state(1), None);
        let (_, decoded) = deliver(&mut host, &guest, 1, &first, 0);
        guest.insert(1, Arc::new(decoded.unwrap())).unwrap();
        host.acknowledge(1).unwrap();
        assert_eq!(host.in_flight(), 0);
        churn_every_page(&mut w);
        let second = image(&w, &state(2), Some(&first));
        assert!(host.retained_bytes() + second.retained_since(&first) > RETAINED_BYTES);
        assert!(host.ready(30).unwrap());
        let (base, decoded) = deliver(&mut host, &guest, 2, &second, 30);
        assert_eq!(base, None, "a keyframe against the admission");
        guest.insert(2, Arc::new(decoded.unwrap())).unwrap();
        assert!(host.retained_bytes() <= RETAINED_BYTES);
        host.acknowledge(2).unwrap();
        w.drawing.pixels[0] ^= 1;
        let third = image(&w, &[3], Some(&second));
        let (base, _) = deliver(&mut host, &guest, 3, &third, 60);
        assert_eq!(base, Some(2), "deltas resume from the keyframe");
    }

    #[test]
    fn missing_baseline_returns_only_received_credit_and_stale_resync_cannot_unpin() {
        let w = world();
        let (mut host, _, _) = admitted(&w);
        host.sent(1, image(&w, &[1], None), 0).unwrap();
        host.acknowledge(1).unwrap();
        host.sent(2, image(&w, &[2], None), 34).unwrap();
        host.sent(3, image(&w, &[3], None), 68).unwrap();
        assert!(host.resync(2).unwrap());
        assert_eq!(host.in_flight(), 1);
        let four = image(&w, &[4], None);
        assert_eq!(host.encode(&four, 102).unwrap().unwrap().0, None);
        host.sent(4, four, 102).unwrap();
        host.acknowledge(4).unwrap();
        assert!(!host.resync(3).unwrap());
        assert_eq!(
            host.encode(&image(&w, &[5], None), 102).unwrap().unwrap().0,
            Some(4)
        );
        assert!(host.resync(9).is_err());
    }

    #[test]
    fn dropped_reordered_and_evicted_baselines_recover_without_corruption() {
        let mut w = world();
        let (mut host, mut client, _) = admitted(&w);
        let mut previous: Option<Arc<Image>> = None;
        for sequence in 1..=100u64 {
            // Spread writes across pages and rasters, including both bytes
            // of a drawing depth cell and the last page of each raster.
            let cell = (sequence as usize * 4093) % w.material.len();
            w.material[cell] = (sequence % 48) as u8;
            let depth = w.drawing.depth.len() - 1 - cell;
            w.drawing.depth[depth] = sequence as u16 * 257;
            w.drawing.pixels[cell] ^= 1;
            let water = (sequence as usize * 8) % w.local_water.cells.len();
            w.local_water.cells[water] = 0;
            let image = image(
                &w,
                &vec![sequence as u8; 400 + sequence as usize],
                previous.as_deref(),
            );
            previous = Some(image.clone());
            let (base, payload) = host.encode(&image, sequence * 34).unwrap().unwrap();
            host.sent(sequence, image.clone(), sequence * 34).unwrap();
            if sequence % 3 == 0 {
                continue;
            }
            let decoded = client
                .decode(base, sequence, image.hash(), &payload)
                .unwrap()
                .unwrap();
            assert_eq!(decoded.rasters(), image.rasters());
            client.insert(sequence, Arc::new(decoded)).unwrap();
            host.acknowledge(sequence).unwrap();
        }
        // A deliberately evicted client baseline requests resynchronization.
        assert!(
            client
                .decode(Some(1), 101, "unused", &[1])
                .unwrap()
                .is_none()
        );
        let image = image(&w, &[2; 1000], previous.as_deref());
        host.sent(101, image.clone(), 3434).unwrap();
        host.resync(101).unwrap();
        let (baseline, payload) = host.encode(&image, 3434).unwrap().unwrap();
        assert_eq!(baseline, None);
        let decoded = client
            .decode(baseline, 102, image.hash(), &payload)
            .unwrap()
            .unwrap();
        assert_eq!(decoded.rasters(), image.rasters());
        assert!(client.decode(None, 102, "incorrect", &payload).is_err());
        assert!(client.decode(Some(102), 102, "incorrect", &[0]).is_err());
        assert!(client.decode(None, 102, image.hash(), &[0]).is_err());
    }

    #[test]
    fn keyframes_carry_every_page_changed_since_admission_within_bounds() {
        let mut w = world();
        let (mut host, guest, admission) = admitted(&w);
        // Every page of every raster changes.
        for cell in (0..w.material.len()).step_by(512) {
            w.material[cell] = 47;
            w.drawing.base[cell] ^= 0xff;
            w.drawing.pixels[cell] ^= 0xff;
            w.drawing.depth[cell] ^= 0xffff;
        }
        let water = w.local_water.cells.len();
        for cell in (0..water).step_by(512) {
            w.local_water.cells[cell] = 1;
        }
        let image = image(&w, &[9; 64], None);
        assert_eq!(
            image.rasters().changed_pages(admission.rasters()).len(),
            admission.rasters().page_count()
        );
        let (base, decoded) = deliver(&mut host, &guest, 1, &image, 0);
        assert_eq!(base, None);
        assert!(decoded.is_some());
        let payload = image.encode(&admission).unwrap();
        assert!(payload.len() <= super::super::state::MAX_PAYLOAD);
    }

    #[test]
    fn restored_pages_are_skipped_and_invalid_page_patches_fail() {
        let mut w = world();
        let (_, _, admission) = admitted(&w);
        // A write that restores the original byte detaches the page but
        // leaves it equal: no page needs to be sent.
        let original = w.material[100];
        w.material[100] = 3;
        w.material[100] = original;
        let same = image(&w, &[0], Some(&admission));
        assert_eq!(same.hash(), admission.hash());
        assert_eq!(same.rasters().changed_pages(admission.rasters()), [0]);
        let payload = same.encode(&admission).unwrap();
        assert_eq!(
            u32::from_le_bytes(payload[payload.len() - 4..].try_into().unwrap()),
            0
        );
        // One changed page; corrupt it in transit.
        w.material[5000] = 9;
        let changed = image(&w, &[0], Some(&admission));
        let payload = changed.encode(&admission).unwrap();
        let last = payload.len() - 1;
        let mut corrupt = payload.clone();
        corrupt[last] ^= 1;
        assert!(
            Image::decode(&admission, &corrupt, changed.hash())
                .unwrap_err()
                .to_string()
                .contains("hash mismatch")
        );
        // A patch that would write an invalid material code fails even with
        // a matching length and before the hash is checked.
        let mut invalid = payload.clone();
        invalid[last] ^= 9 ^ 48;
        assert!(
            Image::decode(&admission, &invalid, changed.hash())
                .unwrap_err()
                .to_string()
                .contains("Invalid surface material")
        );
        assert!(Image::decode(&admission, &payload[..payload.len() - 1], changed.hash()).is_err());
        assert_eq!(
            Image::decode(&admission, &payload, changed.hash())
                .unwrap()
                .rasters(),
            changed.rasters()
        );
    }

    #[test]
    fn recent_baselines_reduce_encoded_bytes_and_preserve_variable_length_images() {
        // Deterministic size comparison, not a CPU/network performance benchmark.
        let w = world();
        let (mut host, mut history, admission) = admitted(&w);
        let previous_state: Vec<_> = (0..65536u32)
            .map(|i| (i.wrapping_mul(2654435761) >> 24) as u8)
            .collect();
        let previous = image(&w, &previous_state, None);
        let mut current_state = previous_state.clone();
        current_state[100..110].fill(42);
        current_state.extend_from_slice(&[3; 50]);
        let current = image(&w, &current_state, None);
        history.insert(1, previous.clone()).unwrap();
        host.sent(1, previous, 0).unwrap();
        host.acknowledge(1).unwrap();
        let (base, patch) = host.encode(&current, 0).unwrap().unwrap();
        let old = zstd::bulk::compress(&current.encode(&admission).unwrap(), 1).unwrap();
        let new = zstd::bulk::compress(&patch, 1).unwrap();
        assert!(
            new.len() * 4 < old.len(),
            "recent={} initial={}",
            new.len(),
            old.len()
        );
        assert_eq!(
            history
                .decode(base, 2, current.hash(), &patch)
                .unwrap()
                .unwrap()
                .state(),
            current.state()
        );
        assert_eq!(
            host.encode(&image(&w, &[2], None), 0).unwrap().unwrap().0,
            Some(1)
        );
    }
}
