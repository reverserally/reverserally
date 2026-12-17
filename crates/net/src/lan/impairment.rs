//! Seeded, virtual-clock message delivery. This is application-message impairment,
//! not an emulation of TCP segment loss or congestion control.
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub delay_ms: u64,
    pub jitter_ms: u64,
    pub loss_per_mille: u64,
    pub outage_at_ms: u64,
    pub outage_ms: u64,
    pub seed: u64,
}
impl Default for Config {
    fn default() -> Self {
        Self {
            delay_ms: 0,
            jitter_ms: 0,
            loss_per_mille: 0,
            outage_at_ms: 0,
            outage_ms: 0,
            seed: 129,
        }
    }
}
impl Config {
    pub fn validate(self) -> Result<Self> {
        ensure!(
            self.delay_ms <= 2000
                && self.jitter_ms <= self.delay_ms
                && self.loss_per_mille <= 1000
                && self.outage_ms <= 60_000
                && self.outage_at_ms <= 3_600_000,
            "Invalid LAN impairment settings"
        );
        Ok(self)
    }
}
pub struct Scheduler<T> {
    pub config: Config,
    random: u64,
    order: u64,
    pending: Vec<(u64, u64, T)>,
    pub dropped: u64,
}
impl<T> Scheduler<T> {
    pub fn new(config: Config) -> Result<Self> {
        Ok(Self {
            config: config.validate()?,
            random: config.seed.max(1),
            order: 0,
            pending: Vec::new(),
            dropped: 0,
        })
    }
    fn random(&mut self) -> u64 {
        self.random ^= self.random << 13;
        self.random ^= self.random >> 7;
        self.random ^= self.random << 17;
        self.random
    }
    pub fn schedule(&mut self, now: u64, value: T, impaired: bool) -> Result<bool> {
        ensure!(
            self.pending.len() < 256,
            "LAN delayed-message queue exhausted"
        );
        let mut due = now;
        if impaired {
            if (now >= self.config.outage_at_ms
                && now - self.config.outage_at_ms < self.config.outage_ms)
                || self.random() % 1000 < self.config.loss_per_mille
            {
                self.dropped += 1;
                return Ok(false);
            }
            let jitter = self.random() % (2 * self.config.jitter_ms + 1);
            due = now + self.config.delay_ms - self.config.jitter_ms + jitter;
        }
        self.order += 1;
        self.pending.push((due, self.order, value));
        Ok(true)
    }
    pub fn pop(&mut self, now: u64) -> Option<T> {
        let (index, entry) = self
            .pending
            .iter()
            .enumerate()
            .min_by_key(|(_, p)| (p.0, p.1))?;
        if entry.0 > now {
            return None;
        }
        Some(self.pending.remove(index).2)
    }
    /// Replace only overdue state; replacing future deadlines would starve delayed delivery.
    pub fn remove_due(&mut self, now: u64, predicate: impl Fn(&T) -> bool) -> Vec<T> {
        let mut removed = Vec::new();
        let mut index = 0;
        while index < self.pending.len() {
            if self.pending[index].0 <= now && predicate(&self.pending[index].2) {
                removed.push(self.pending.remove(index).2);
            } else {
                index += 1;
            }
        }
        removed
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lan::{Input, Inputs};
    #[test]
    fn virtual_delay_jitter_loss_outages_and_duplicates_cannot_leave_stuck_inputs() {
        for config in [
            Config::default(),
            Config {
                delay_ms: 125,
                ..Config::default()
            },
            Config {
                delay_ms: 50,
                jitter_ms: 30,
                ..Config::default()
            },
            Config {
                delay_ms: 50,
                loss_per_mille: 50,
                ..Config::default()
            },
            Config {
                delay_ms: 50,
                outage_at_ms: 400,
                outage_ms: 500,
                ..Config::default()
            },
            Config {
                delay_ms: 75,
                jitter_ms: 20,
                loss_per_mille: 30,
                ..Config::default()
            },
        ] {
            let run = || {
                let mut queue = Scheduler::new(config).unwrap();
                let mut inputs = Inputs::default();
                let mut trace = Vec::new();
                for now in (0..2000).step_by(10) {
                    let message = Input {
                        sequence: now / 10 + 1,
                        observed_tick: (now / 10).saturating_sub(15),
                        keys: [u8::from(now < 600), 0, 0, 0],
                        presses: [super::super::Press::default(); 4],
                        active: true,
                        paused: false,
                        ready: true,
                        sent_ms: now,
                    };
                    queue.schedule(now, message, true).unwrap();
                    if now % 50 == 0 {
                        queue.schedule(now, message, true).unwrap();
                    }
                    while let Some(message) = queue.pop(now) {
                        inputs.receive(&message, now, now / 10).unwrap();
                    }
                    let applied = inputs.take(now);
                    if now >= 1100 {
                        assert_eq!(applied, [0; 4], "stuck controls under {config:?}");
                    }
                    trace.push(applied);
                }
                trace
            };
            assert_eq!(run(), run(), "seeded virtual run must reproduce");
        }
    }
    #[test]
    fn equal_deadlines_keep_insertion_order_and_queues_are_bounded() {
        let mut scheduler = Scheduler::new(Config::default()).unwrap();
        for i in 0..256 {
            scheduler.schedule(10, i, false).unwrap();
        }
        assert!(scheduler.schedule(10, 257, false).is_err());
        assert_eq!(scheduler.pop(9), None);
        for i in 0..256 {
            assert_eq!(scheduler.pop(10), Some(i));
        }
    }
    #[test]
    fn replacing_overdue_state_preserves_future_delivery_deadlines() {
        let mut scheduler = Scheduler::new(Config {
            delay_ms: 50,
            ..Config::default()
        })
        .unwrap();
        scheduler.schedule(0, "state1", true).unwrap();
        scheduler.schedule(30, "state2", true).unwrap();
        scheduler.schedule(0, "event", false).unwrap();
        assert_eq!(
            scheduler.remove_due(60, |p| p.starts_with("state")),
            ["state1"]
        );
        assert_eq!(scheduler.pop(60), Some("event"));
        assert_eq!(scheduler.pop(79), None);
        assert_eq!(scheduler.pop(80), Some("state2"));
    }
}
