//! Optional frame-thread diagnostics. Integrity hashes are independent of this.
use anyhow::Result;
use serde_json::{Value, json};
use std::time::Instant;

#[derive(Clone, Copy)]
pub(super) enum Stage {
    Verify,
    Expand,
    Display,
    Reconcile,
    DiagnosticHash,
}

pub(super) struct Profile {
    enabled: bool,
    hashes: bool,
    samples: [Vec<u64>; 5],
}

impl Profile {
    pub fn new(enabled: bool, hashes: bool) -> Self {
        Self {
            enabled,
            hashes,
            samples: Default::default(),
        }
    }
    pub fn start(&self) -> Option<Instant> {
        self.enabled.then(Instant::now)
    }
    pub fn finish(&mut self, stage: Stage, start: Option<Instant>) -> Option<u64> {
        start.map(|start| {
            let micros = start.elapsed().as_micros() as u64;
            super::sample(&mut self.samples[stage as usize], micros);
            micros
        })
    }
    /// `capture` returns the network image hash of the guest's predicted
    /// world after reconciliation, without race state. It compares guest
    /// predictions with each other; it never equals a host snapshot hash,
    /// which covers race state at the authority tick.
    pub fn diagnostic_hash(
        &mut self,
        capture: impl FnOnce() -> Result<String>,
    ) -> Result<Option<String>> {
        if !self.hashes {
            return Ok(None);
        }
        let start = self.start();
        let hash = capture()?;
        self.finish(Stage::DiagnosticHash, start);
        Ok(Some(hash))
    }
    pub fn report(&self) -> Value {
        let mut report = json!({
            "enabled": self.enabled,
            "diagnostic_hashes": self.hashes,
            "method": "Opt-in monotonic wall times in microseconds; stage samples are separate, not inclusive of one another. Frame intervals describe the preceding update. Instrumentation changes cost; not a performance acceptance benchmark."
        });
        for (name, samples) in [
            "snapshot_delta_hash_us",
            "expansion_us",
            "authoritative_display_us",
            "restore_and_replay_us",
            "diagnostic_capture_hash_us",
        ]
        .into_iter()
        .zip(&self.samples)
        {
            report[name] = super::quantiles(samples);
        }
        report
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ordinary_play_and_stage_profiling_never_capture_diagnostic_worlds() {
        for enabled in [false, true] {
            let mut profile = Profile::new(enabled, false);
            assert!(
                profile
                    .diagnostic_hash(|| panic!(
                        "Full-world diagnostic capture during ordinary play"
                    ))
                    .unwrap()
                    .is_none()
            );
            assert_eq!(profile.start().is_some(), enabled);
            assert!(profile.report()["diagnostic_capture_hash_us"].is_null());
        }
        let mut profile = Profile::new(true, true);
        assert_eq!(
            profile
                .diagnostic_hash(|| Ok("world".into()))
                .unwrap()
                .unwrap(),
            "world"
        );
        assert_eq!(profile.report()["diagnostic_capture_hash_us"]["samples"], 1);
    }
}
