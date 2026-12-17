//! Bounded, credential-free connection timeline. No raw SDK text or identities.
use serde::Serialize;
use serde_json::{Value, json};
use std::{
    collections::VecDeque,
    fs::File,
    io::Write,
    sync::Arc,
    time::{Instant, SystemTime, UNIX_EPOCH},
};

const MEMORY_EVENTS: usize = 128;
const FILE_EVENTS: u64 = 4096;

pub(crate) fn utc_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

#[derive(Clone, Default, Serialize)]
pub struct Timing {
    pub utc_anchor_ms: u64,
    pub observed_elapsed_us: u64,
    pub ticks: u64,
    pub last_tick_start_us: Option<u64>,
    pub last_tick_end_us: Option<u64>,
    pub max_tick_gap_us: u64,
    pub max_tick_duration_us: u64,
    pub gaps_over_250ms: u64,
    pub accept_attempts: u64,
    pub accept_returns: u64,
    pub last_accept_result: Option<i32>,
    pub evicted_events: u64,
    pub file_events_suppressed: u64,
    pub file_write_failed: bool,
    #[serde(serialize_with = "serialize_events")]
    pub events: Arc<VecDeque<Event>>,
}

fn serialize_events<S: serde::Serializer>(
    events: &VecDeque<Event>,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    events.serialize(serializer)
}

#[derive(Clone, Serialize)]
pub struct Event {
    pub elapsed_us: u64,
    pub tick: u64,
    pub kind: &'static str,
    pub detail: Value,
}

pub(super) struct Timeline {
    origin: Instant,
    summary: Timing,
    file: Option<File>,
    written: u64,
    heartbeat_us: u64,
}
impl Default for Timeline {
    fn default() -> Self {
        Self {
            origin: Instant::now(),
            summary: Timing {
                utc_anchor_ms: utc_ms(),
                ..Default::default()
            },
            file: None,
            written: 0,
            heartbeat_us: 0,
        }
    }
}
impl Timeline {
    pub fn elapsed(&self) -> u64 {
        self.origin.elapsed().as_micros() as u64
    }
    pub fn snapshot(&self) -> Timing {
        let mut result = self.summary.clone();
        result.observed_elapsed_us = self.elapsed();
        result
    }
    pub fn attach(&mut self, file: File) {
        self.file = Some(file);
        self.record(
            "timeline_anchor",
            json!({"utc_anchor_ms": self.summary.utc_anchor_ms}),
        );
    }
    pub fn record(&mut self, kind: &'static str, detail: Value) {
        self.record_at(self.elapsed(), kind, detail);
    }
    fn record_at(&mut self, elapsed_us: u64, kind: &'static str, detail: Value) {
        let event = Event {
            elapsed_us,
            tick: self.summary.ticks,
            kind,
            detail,
        };
        if let Some(file) = &mut self.file {
            if self.written < FILE_EVENTS {
                // Each event is one bounded write; no buffered tail is lost on a later stall.
                let mut bytes = serde_json::to_vec(&event).expect("diagnostic event JSON");
                bytes.push(b'\n');
                if file.write_all(&bytes).is_err() {
                    self.summary.file_write_failed = true;
                }
                self.written += 1;
            } else {
                self.summary.file_events_suppressed += 1;
            }
        }
        // Frequent status snapshots share history; copy only when an event changes it.
        let events = Arc::make_mut(&mut self.summary.events);
        if events.len() == MEMORY_EVENTS {
            events.pop_front();
            self.summary.evicted_events += 1;
        }
        events.push_back(event);
    }
    pub fn tick_start(&mut self) {
        self.tick_start_at(self.elapsed());
    }
    fn tick_start_at(&mut self, now: u64) {
        self.summary.ticks += 1;
        if let Some(previous) = self.summary.last_tick_start_us {
            let gap = now.saturating_sub(previous);
            self.summary.max_tick_gap_us = self.summary.max_tick_gap_us.max(gap);
            if gap >= 250_000 {
                self.summary.gaps_over_250ms += 1;
                self.record_at(
                    now,
                    "tick_gap",
                    json!({"previous_start_us":previous,"previous_end_us":self.summary.last_tick_end_us,"gap_us":gap}),
                );
            }
        }
        self.summary.last_tick_start_us = Some(now);
    }
    pub fn tick_end(&mut self) {
        self.tick_end_at(self.elapsed());
    }
    fn tick_end_at(&mut self, now: u64) {
        let duration = now.saturating_sub(self.summary.last_tick_start_us.unwrap_or(now));
        self.summary.last_tick_end_us = Some(now);
        self.summary.max_tick_duration_us = self.summary.max_tick_duration_us.max(duration);
        if duration >= 250_000 {
            self.record_at(now, "slow_sdk_tick", json!({"duration_us":duration}));
        }
        if now.saturating_sub(self.heartbeat_us) >= 5_000_000 {
            self.heartbeat_us = now;
            self.record_at(
                now,
                "tick_heartbeat",
                json!({
                    "max_gap_us":self.summary.max_tick_gap_us,
                    "max_duration_us":self.summary.max_tick_duration_us,
                    "gaps_over_250ms":self.summary.gaps_over_250ms
                }),
            );
        }
    }
    pub fn accept_attempt(&mut self) {
        self.summary.accept_attempts += 1;
        self.record("accept_call", json!({}));
    }
    pub fn accept_return(&mut self, result: i32) {
        self.summary.accept_returns += 1;
        self.summary.last_accept_result = Some(result);
        self.record("accept_return", json!({"result_code":result}));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cadence_separates_idle_gaps_from_sdk_call_duration_and_bounds_history() {
        let mut timeline = Timeline::default();
        timeline.tick_start_at(10);
        timeline.tick_end_at(20);
        timeline.tick_start_at(2_000_010);
        timeline.record_at(2_000_011, "request_callback", json!({"matched":true}));
        timeline.tick_end_at(2_500_010);
        assert_eq!(timeline.summary.max_tick_gap_us, 2_000_000);
        assert_eq!(timeline.summary.max_tick_duration_us, 500_000);
        assert_eq!(timeline.summary.gaps_over_250ms, 1);
        assert_eq!(timeline.summary.events[1].tick, 2);
        for i in 0..200 {
            timeline.record_at(3_000_000 + i, "test", json!({}));
        }
        assert_eq!(timeline.summary.events.len(), MEMORY_EVENTS);
        assert_eq!(timeline.summary.evicted_events, 75);
    }
    #[test]
    fn retained_journal_survives_memory_eviction_and_caps_disk_growth() {
        let directory =
            std::env::temp_dir().join(format!("eos-timing-{}", crate::profiles::new_id()));
        std::fs::create_dir(&directory).unwrap();
        let path = directory.join("connection.jsonl");
        let mut timeline = Timeline::default();
        timeline.attach(File::create(&path).unwrap());
        timeline.accept_attempt();
        timeline.accept_return(0);
        for _ in 0..FILE_EVENTS {
            timeline.record("test", json!({}));
        }
        let text = std::fs::read_to_string(path).unwrap();
        assert_eq!(text.lines().count() as u64, FILE_EVENTS);
        assert!(text.contains("accept_call"));
        assert!(text.contains("accept_return"));
        assert_eq!(timeline.summary.file_events_suppressed, 3);
        assert_eq!(timeline.summary.accept_attempts, 1);
        assert_eq!(timeline.summary.accept_returns, 1);
        drop(timeline);
        std::fs::remove_dir_all(directory).unwrap();
    }
}
