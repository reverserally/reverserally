//! Shared bounded multiplayer protocol and endpoint-independent input policy.
//! The host owns results; optional client prediction uses the same native physics.
pub mod datagram;
pub mod impairment;
pub mod ownership;
pub mod prediction;
pub mod private;
pub mod replication;
pub mod report;
pub mod sharing;
pub mod state;
pub mod test_link;
pub mod transport;

use crate::physics::controls::{valid, with_taps};
use crate::session::observation::Controls;
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
use serde_json::Value;

pub const PROTOCOL: &str = "reverserally-lan-v33";
/// Cars in one network race, people and host AI together: the native grid.
pub const CAR_LIMIT: usize = crate::physics::world::MAX_DRIVERS;
/// People connected to one race, host included. More members are a separate
/// capacity milestone; host AI drives every other car.
pub const MEMBER_LIMIT: usize = 4;
pub const GUEST_LIMIT: usize = MEMBER_LIMIT - 1;
pub const STALE_MS: u64 = 250;
/// One frame of bounded 100 Hz guest catch-up, including the first command.
pub const MAX_INPUTS: usize = 8;
pub const TIMEOUT_MS: u64 = 5_000;
pub const JOIN_TIMEOUT_MS: u64 = 30_000;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Press {
    pub value: u8,
    pub sequence: u64,
    pub observed_tick: u64,
    pub sent_ms: u64,
}

impl Press {
    fn valid(&self) -> bool {
        valid(self.value) && (self.sequence == 0) == (self.value == 0)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Input {
    pub sequence: u64,
    pub observed_tick: u64,
    pub keys: Controls,
    pub presses: [Press; 4],
    pub active: bool,
    pub paused: bool,
    pub ready: bool,
    pub sent_ms: u64,
}

impl Input {
    /// The sender and receiver derive the same press history for later commands.
    pub fn next_command(mut self, keys: Controls) -> Self {
        self.sequence += 1;
        for (i, &key) in keys.iter().enumerate() {
            if key != 0 && self.keys[i] == 0 {
                self.presses[i] = Press {
                    value: key,
                    sequence: self.sequence,
                    observed_tick: self.observed_tick,
                    sent_ms: self.sent_ms,
                };
            }
        }
        self.keys = keys;
        self
    }

    fn validate_batch(&self, following: &[Controls]) -> Result<()> {
        ensure!(following.len() < MAX_INPUTS, "Too many LAN input commands");
        ensure!(
            self.sequence > 0 && self.sequence.checked_add(following.len() as u64).is_some(),
            "Invalid LAN input sequence range"
        );
        ensure!(
            self.keys
                .iter()
                .chain(following.iter().flatten())
                .copied()
                .all(valid)
                && self.presses.iter().all(Press::valid),
            "Invalid LAN input"
        );
        Ok(())
    }

    /// Validate the whole batch before the host accepts any command.
    pub fn commands(self, following: &[Controls]) -> Result<impl Iterator<Item = Self>> {
        self.validate_batch(following)?;
        let mut last = self;
        Ok(
            std::iter::once(self).chain(following.iter().map(move |&keys| {
                last = last.next_command(keys);
                last
            })),
        )
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Phase {
    #[default]
    Waiting,
    Ready,
    Countdown,
    Racing,
    Results,
}

/// The host's launch and its payload, which a guest presents.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Presentation {
    pub launch: crate::session::Launch,
    pub payload: crate::assets::visual::Payload,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", deny_unknown_fields)]
pub enum Message {
    Hello {
        protocol: String,
        build: String,
    },
    AssetRequest {
        request: u64,
        asset: Asset,
        offset: u32,
    },
    AssetChunk {
        request: u64,
        offset: u32,
        total: u32,
        sha256: String,
    },
    AssetUnavailable {
        request: u64,
    },
    Welcome {
        phase: Phase,
        revision: u64,
        driver: Option<String>,
        /// The host's complete world for admission; absent only in
        /// transport tests.
        checkpoint: Option<Box<crate::session::Checkpoint>>,
        /// The host's launch and payload; absent only in transport tests.
        launch: Option<Box<Presentation>>,
        metadata: Value,
        schema: Value,
        assets: Vec<Asset>,
        hz: u16,
    },
    /// Loaded/read-only spectator heartbeat. Never conveys driving input.
    SpectatorReady,
    /// Commands due in a single guest update share timing, focus and pause state.
    Input {
        first: Input,
        following: Vec<Controls>,
    },
    Snapshot {
        sequence: u64,
        baseline: Option<u64>,
        image_sha256: String,
        tick: u64,
        phase: Phase,
        countdown_ms: u64,
        acknowledged: u64,
        controls: Vec<[u8; 4]>,
        echo_ms: u64,
    },
    SnapshotAck {
        sequence: u64,
    },
    SessionState {
        revision: u64,
        phase: Phase,
    },
    Resync {
        sequence: u64,
    },
    Bye {
        reason: String,
    },
    ResultsSeen {
        tick: u64,
    },
    /// A retained lobby's host stopped this race before its countdown, because
    /// a driver left the lobby. Guests return to the lobby with the host.
    StartCancelled {
        reason: String,
    },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Asset {
    pub kind: String,
    pub name: String,
    pub sha256: String,
    pub reversed: bool,
}

/// Validate all renderable data and the selected car's handling.
/// Identity ignores record trailers and unselected cars, which may be pack titles.
pub fn matches_asset(bytes: &[u8], expected: &Asset) -> Result<bool> {
    ensure!(
        bytes.len() <= sharing::limit(expected)?,
        "Shared asset exceeds file limit"
    );
    match expected.kind.as_str() {
        "car-packs" => {
            let cars = crate::assets::car::decode_pack(bytes)?;
            for car in &cars {
                car.validate_visual()?;
                ensure!(car.hd_warning.is_none(), "Invalid shared car HD extension");
                if let Some(hd) = &car.hd {
                    hd.validate()?;
                }
            }
            Ok(crate::assets::sha256(bytes) == expected.sha256)
        }
        "tracks" => {
            let mut track = crate::assets::track::Track::decode(bytes)?;
            track.validate_handling()?;
            if expected.reversed {
                track.reverse()?;
            }
            Ok(track.course_sha256() == expected.sha256)
        }
        "cars" => {
            let cars = crate::assets::car::decode_pack(bytes)?;
            for car in &cars {
                car.validate_visual()?;
                ensure!(
                    car.hd_warning.is_none(),
                    "Invalid shared car HD extension: {}",
                    car.hd_warning.as_deref().unwrap_or_default()
                );
                if let Some(hd) = &car.hd {
                    hd.validate()?;
                }
            }
            let selected = cars
                .iter()
                .find(|car| crate::assets::sha256(&car.definition.raw) == expected.sha256);
            if let Some(car) = selected {
                car.validate_handling()?;
            }
            Ok(selected.is_some())
        }
        _ => anyhow::bail!("Unknown LAN asset kind"),
    }
}

#[derive(Clone, Debug)]
pub struct Packet {
    /// Connection nonce plus race revision; zero is reserved for standalone connections.
    pub generation: u64,
    pub message: Message,
    pub image: Vec<u8>,
}
impl Packet {
    pub fn new(message: Message) -> Self {
        Self {
            generation: 0,
            message,
            image: Vec::new(),
        }
    }
}

/// Monotonic input sequences; repeat held controls for at most 250 ms.
/// Sender timestamps measure extra transit/queue delay relative to the fastest
/// observed delivery. Clock origins need not match. View age is diagnostic only.
/// A rising edge survives a press/release pair received before the next tick.
#[derive(Default, Debug)]
pub struct Inputs {
    pub sequence: u64,
    pub echo_ms: u64,
    keys: [u8; 4],
    pressed: [u8; 4],
    presses: [u64; 4],
    received_ms: u64,
    last_sequence: u64,
    last_sent_ms: u64,
    clock_offset: Option<i128>,
    pub queue_delay_ms: u64,
    pub rejection: Option<&'static str>,
    pub ready: bool,
    pub paused: bool,
    blocked: [u8; 4],
    /// Held inputs dropped because no newer input arrived in time.
    pub expired: u64,
}
impl Inputs {
    pub fn receive(&mut self, message: &Input, now_ms: u64, tick: u64) -> Result<bool> {
        let Input {
            sequence,
            observed_tick,
            keys,
            presses,
            active,
            paused,
            ready,
            sent_ms,
        } = message;
        ensure!(keys.iter().copied().all(valid), "Invalid LAN input");
        ensure!(
            *observed_tick <= tick,
            "Input references a future host tick"
        );
        self.rejection = None;
        if *sequence <= self.last_sequence {
            self.rejection = Some("old_sequence");
            return Ok(false);
        }
        ensure!(*sent_ms >= self.last_sent_ms, "Input send time regressed");
        for (i, press) in presses.iter().enumerate() {
            ensure!(
                press.valid()
                    && press.sequence <= *sequence
                    && press.sequence >= self.presses[i]
                    && press.observed_tick <= *observed_tick
                    && press.sent_ms <= *sent_ms,
                "Invalid LAN press history"
            );
        }
        let offset = i128::from(now_ms) - i128::from(*sent_ms);
        let fastest = self.clock_offset.map_or(offset, |old| old.min(offset));
        self.clock_offset = Some(fastest);
        self.queue_delay_ms = (offset - fastest).min(i128::from(u64::MAX)) as u64;
        self.last_sequence = *sequence;
        self.last_sent_ms = *sent_ms;
        if self.queue_delay_ms >= STALE_MS {
            self.rejection = Some("queued_input");
            return Ok(false);
        }
        for (i, &key) in keys.iter().enumerate() {
            if key != 0 && self.keys[i] == 0 {
                self.pressed[i] = key;
            }
            let press = presses[i];
            if press.sequence > self.presses[i]
                && (sent_ms - press.sent_ms).saturating_add(self.queue_delay_ms) < STALE_MS
            {
                self.pressed[i] = press.value;
            }
            self.presses[i] = press.sequence;
        }
        if self.paused != *paused {
            self.pressed = [0; 4];
            self.blocked = [1; 4];
        }
        self.paused = *paused;
        self.keys = *keys;
        for (i, &key) in keys.iter().enumerate() {
            if self.blocked[i] != 0 {
                self.pressed[i] = 0;
                self.keys[i] = 0;
                if key == 0 {
                    self.blocked[i] = 0;
                }
            }
        }
        if !active || *paused {
            self.keys = [0; 4];
            self.pressed = [0; 4];
        }
        self.sequence = *sequence;
        self.echo_ms = *sent_ms;
        self.received_ms = now_ms.saturating_sub(self.queue_delay_ms);
        self.ready |= *ready;
        Ok(true)
    }
    pub fn take(&mut self, now_ms: u64) -> [u8; 4] {
        if now_ms.saturating_sub(self.received_ms) >= STALE_MS {
            self.expired += u64::from(self.keys != [0; 4] || self.pressed != [0; 4]);
            self.keys = [0; 4];
            self.pressed = [0; 4];
        }
        let keys = with_taps(self.keys, self.pressed);
        self.pressed = [0; 4];
        keys
    }
}

pub fn admit(protocol: &str, build: &str, expected: &str) -> Result<()> {
    ensure!(protocol == PROTOCOL, "Incompatible LAN protocol");
    ensure!(
        build == expected,
        "Incompatible game build: host {expected}, client {build}"
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pause_desired_state_is_ordered_and_resume_requires_release_before_fresh_controls() {
        let mut inputs = Inputs::default();
        inputs.receive(&input(1, 0, [1; 4]), 0, 0).unwrap();
        let mut paused = input(2, 0, [1; 4]);
        paused.paused = true;
        inputs.receive(&paused, 1, 0).unwrap();
        assert!(inputs.paused);
        assert_eq!(inputs.take(1), [0; 4]);
        assert!(!inputs.receive(&input(1, 0, [1; 4]), 2, 0).unwrap());
        assert!(inputs.paused, "Old input must not resume the car");
        inputs.receive(&input(3, 0, [1; 4]), 3, 0).unwrap();
        assert!(!inputs.paused);
        assert_eq!(inputs.take(3), [0; 4], "Held keys cannot resume driving");
        inputs.receive(&input(4, 0, [0; 4]), 4, 0).unwrap();
        assert_eq!(inputs.take(4), [0; 4]);
        inputs.receive(&input(5, 0, [1; 4]), 5, 0).unwrap();
        assert_eq!(inputs.take(5), [1; 4]);
        let mut delayed = input(6, 0, [0; 4]);
        delayed.paused = true;
        assert!(!inputs.receive(&delayed, 400, 40).unwrap());
        assert!(!inputs.paused, "Expired requests cannot transfer control");
    }
    fn input(seq: u64, tick: u64, keys: [u8; 4]) -> Input {
        Input {
            sequence: seq,
            observed_tick: tick,
            keys,
            presses: [Press::default(); 4],
            active: true,
            paused: false,
            ready: true,
            sent_ms: 0,
        }
    }
    #[test]
    fn ordered_edges_expire_and_old_inputs_do_not_revive_controls() {
        let mut inputs = Inputs::default();
        inputs.receive(&input(1, 0, [1, 0, 0, 0]), 0, 0).unwrap();
        inputs.receive(&input(2, 0, [0; 4]), 1, 0).unwrap();
        assert_eq!(inputs.take(2), [1, 0, 0, 0]);
        assert_eq!(inputs.take(3), [0; 4]);
        assert!(!inputs.receive(&input(1, 0, [1; 4]), 4, 0).unwrap());
        inputs.receive(&input(3, 0, [1; 4]), 5, 0).unwrap();
        assert_eq!(inputs.take(255), [0; 4]);
        assert!(!inputs.receive(&input(4, 0, [1; 4]), 600, 60).unwrap());
        assert_eq!(inputs.take(600), [0; 4]);
        assert!(inputs.receive(&input(5, 61, [0; 4]), 600, 60).is_err());
    }
    #[test]
    fn a_tap_inside_a_batch_is_preserved_once_even_if_the_batch_is_lost() -> Result<()> {
        let mut first = input(7, 11, [0; 4]);
        first.sent_ms = 80;
        let tap = [0, 0, 1, 0];
        let following = [tap, [0; 4]];
        let commands = first.commands(&following)?.collect::<Vec<_>>();
        assert_eq!(commands[2].sequence, 9);
        assert_eq!(
            commands[2].presses[2],
            Press {
                value: 1,
                sequence: 8,
                observed_tick: 11,
                sent_ms: 80
            }
        );
        for lost in [false, true] {
            let mut receiver = Inputs::default();
            if !lost {
                for command in &commands {
                    assert!(receiver.receive(command, 100, 15)?);
                }
                assert_eq!(receiver.take(100), tap);
            }
            let mut next = commands[2].next_command([0; 4]);
            next.sent_ms = 110;
            assert!(receiver.receive(&next, 130, 18)?);
            assert_eq!(receiver.take(130), if lost { tap } else { [0; 4] });
            for command in &commands {
                assert!(!receiver.receive(command, 140, 19)?);
            }
            assert_eq!(receiver.take(140), [0; 4]);
            assert_eq!(receiver.sequence, 10);
        }
        Ok(())
    }
    #[test]
    fn analog_changes_are_held_and_lost_taps_recover_their_strength() -> Result<()> {
        use crate::physics::controls::encode;
        let light = [21, 0, 35, 0].map(encode);
        let deeper = [80, 0, 60, 0].map(encode);
        let first = input(1, 0, [0; 4]).next_command(light);
        let changed = first.next_command(deeper);
        assert_eq!(changed.presses, first.presses);
        let mut receiver = Inputs::default();
        receiver.receive(&first, 0, 0)?;
        receiver.receive(&changed, 1, 0)?;
        assert_eq!(receiver.take(1), deeper);
        assert_eq!(receiver.take(2), deeper);
        let released = first.next_command([0; 4]);
        let mut lost = Inputs::default();
        lost.receive(&released, 1, 0)?;
        assert_eq!(lost.take(1), light);
        assert_eq!(lost.take(2), [0; 4]);
        let mut invalid = released;
        invalid.presses[0].value = 0x80;
        assert!(invalid.commands(&[]).is_err());
        assert!(Inputs::default().receive(&invalid, 0, 0).is_err());
        Ok(())
    }

    #[test]
    fn incompatible_builds_and_protocols_are_rejected() {
        assert!(admit(PROTOCOL, "a", "a").is_ok());
        assert!(admit("other", "a", "a").is_err());
        assert!(admit(PROTOCOL, "a", "b").is_err());
    }
    #[test]
    fn fresh_controls_survive_an_old_view_and_clock_origins_in_either_direction() {
        for (host_start, guest_start) in [(100, 10_000), (10_000, 100)] {
            let mut inputs = Inputs::default();
            for seq in 1..=100 {
                let mut message = input(seq, 0, [1, 0, 0, 0]);
                message.sent_ms = guest_start + seq * 10;
                let now = host_start + seq * 10;
                assert!(inputs.receive(&message, now, 1000 + seq).unwrap());
                assert_eq!(inputs.queue_delay_ms, 0);
                assert_eq!(inputs.take(now), [1, 0, 0, 0]);
            }
            assert_eq!(inputs.take(host_start + 1249), [1, 0, 0, 0]);
            assert_eq!(inputs.take(host_start + 1250), [0; 4]);
        }
    }
    #[test]
    fn queued_commands_expire_without_refreshing_the_hold_and_fresh_input_recovers() {
        let mut inputs = Inputs::default();
        let message = |seq, sent_ms, keys| {
            let mut m = input(seq, 0, keys);
            m.sent_ms = sent_ms;
            m
        };
        inputs
            .receive(&message(1, 5000, [1; 4]), 100, 1000)
            .unwrap();
        // 249 ms of additional transit leaves only one millisecond of hold.
        assert!(
            inputs
                .receive(&message(2, 5010, [1; 4]), 359, 1025)
                .unwrap()
        );
        assert_eq!(inputs.take(359), [1; 4]);
        assert_eq!(inputs.take(360), [0; 4]);
        for seq in 3..=20 {
            assert!(
                !inputs
                    .receive(&message(seq, 5020 + seq, [1; 4]), 1000, 1090)
                    .unwrap()
            );
            assert_eq!(inputs.rejection, Some("queued_input"));
            assert_eq!(inputs.take(1000), [0; 4]);
        }
        assert!(
            !inputs
                .receive(&message(19, 5039, [1; 4]), 1001, 1090)
                .unwrap()
        );
        assert_eq!(inputs.rejection, Some("old_sequence"));
        assert!(
            inputs
                .receive(&message(21, 5910, [1, 0, 0, 0]), 1010, 1091)
                .unwrap()
        );
        assert_eq!(inputs.take(1010), [1, 0, 0, 0]);
        assert!(
            inputs
                .receive(&message(22, 5900, [0; 4]), 1020, 1092)
                .is_err()
        );
    }
    #[test]
    fn recovered_press_budget_includes_transit_delay_and_ignores_view_age() {
        for (sent_ms, expected) in [(210, [1, 0, 0, 0]), (220, [0; 4])] {
            let mut inputs = Inputs::default();
            inputs.receive(&input(1, 0, [0; 4]), 1000, 2000).unwrap();
            let mut release = input(3, 0, [0; 4]);
            release.sent_ms = sent_ms;
            release.presses[0] = Press {
                value: 1,
                sequence: 2,
                observed_tick: 0,
                sent_ms: 10,
            };
            assert!(inputs.receive(&release, 1000 + sent_ms + 40, 2025).unwrap());
            assert_eq!(inputs.take(1000 + sent_ms + 40), expected);
            assert_eq!(inputs.take(1000 + sent_ms + 41), [0; 4]);
        }
    }
    #[test]
    fn a_lost_short_press_is_recovered_once_and_old_history_expires() {
        let mut controls = Inputs::default();
        let mut released = input(3, 10, [0; 4]);
        released.sent_ms = 110;
        released.presses[0] = Press {
            value: 1,
            sequence: 2,
            observed_tick: 9,
            sent_ms: 100,
        };
        controls.receive(&released, 500, 12).unwrap();
        assert_eq!(controls.take(500), [1, 0, 0, 0]);
        assert_eq!(controls.take(501), [0; 4]);
        assert!(!controls.receive(&released, 502, 12).unwrap());
        released.sequence = 4;
        released.sent_ms = 400;
        let mut after_outage = Inputs::default();
        after_outage.receive(&released, 1000, 12).unwrap();
        assert_eq!(after_outage.take(1000), [0; 4]);
        controls.receive(&released, 1000, 12).unwrap();
        assert_eq!(controls.take(1000), [0; 4]);
    }
    #[test]
    fn asset_admission_ignores_records_and_unselected_pack_entries() {
        let root = std::path::Path::new(env!("GAME_ROOT"));
        let mut bytes = std::fs::read(root.join("assets/tracks/RR/kaward.trk")).unwrap();
        let track = crate::assets::track::Track::decode(&bytes).unwrap();
        let mut expected = Asset {
            kind: "tracks".into(),
            name: "track".into(),
            sha256: track.course_sha256(),
            reversed: false,
        };
        bytes[track.main_end..].fill(0);
        bytes.extend_from_slice(b"different saved record trailer");
        assert!(matches_asset(&bytes, &expected).unwrap());
        let mut reverse = track.clone();
        reverse.reverse().unwrap();
        expected.sha256 = reverse.course_sha256();
        expected.reversed = true;
        assert!(matches_asset(&bytes, &expected).unwrap());
        expected.reversed = false;
        assert!(!matches_asset(&bytes, &expected).unwrap());
        let mut pack = std::fs::read(root.join("assets/cars/RR/ReverseRally.car")).unwrap();
        let selected = crate::assets::car::decode_pack(&pack).unwrap().remove(0);
        let expected = Asset {
            kind: "cars".into(),
            name: selected.name,
            sha256: crate::assets::sha256(&selected.definition.raw),
            reversed: false,
        };
        // Preserve only the selected record, with arbitrary unused trailing data.
        pack.truncate(8 + 1344);
        pack[4..8].copy_from_slice(&1u32.to_le_bytes());
        pack.extend_from_slice(b"unused pack trailer");
        assert!(matches_asset(&pack, &expected).unwrap());
        pack[8] ^= 1;
        assert!(!matches_asset(&pack, &expected).unwrap());
    }
    #[test]
    fn focus_loss_clears_held_and_pending_controls_immediately() {
        let mut inputs = Inputs::default();
        inputs.receive(&input(1, 0, [1; 4]), 0, 0).unwrap();
        let mut inactive = input(2, 0, [1; 4]);
        inactive.active = false;
        inputs.receive(&inactive, 1, 0).unwrap();
        assert_eq!(inputs.take(2), [0; 4]);
    }
}
