//! Recorder backpressure accounts for allocated compact buffers, not world copies.
use anyhow::{Result, ensure};
use std::sync::{Arc, Condvar, Mutex};
#[derive(Default)]
struct State {
    used: usize,
    peak: usize,
    stopped: bool,
}
pub(super) struct Budget {
    limit: usize,
    state: Mutex<State>,
    ready: Condvar,
}
pub(super) struct Permit {
    budget: Arc<Budget>,
    bytes: usize,
}
pub(super) struct Frame {
    pub tick: u64,
    pub patch: Arc<Vec<u8>>,
    pub event: super::PendingEvent,
    pub _permit: Permit,
}
/// Conservative bound for owned JSON allocations while diagnostics wait for the
/// encoder. BTreeMap node overhead is charged per entry; arrays use capacity.
pub(super) fn diagnostic_bytes(value: &serde_json::Value, depth: usize) -> Result<usize> {
    use serde_json::Value;
    ensure!(depth < 64, "Replay metadata limit");
    let mut bytes = match value {
        Value::String(s) => s.capacity(),
        Value::Array(a) => a.capacity() * std::mem::size_of::<Value>(),
        Value::Object(m) => m
            .len()
            .checked_mul(256)
            .ok_or_else(|| anyhow::anyhow!("Replay metadata limit"))?,
        _ => 0,
    };
    match value {
        Value::Array(a) => {
            for item in a {
                bytes = bytes
                    .checked_add(diagnostic_bytes(item, depth + 1)?)
                    .ok_or_else(|| anyhow::anyhow!("Replay metadata limit"))?;
            }
        }
        Value::Object(m) => {
            for (key, item) in m {
                let child = diagnostic_bytes(item, depth + 1)?;
                bytes = bytes
                    .checked_add(key.capacity())
                    .and_then(|n| n.checked_add(child))
                    .ok_or_else(|| anyhow::anyhow!("Replay metadata limit"))?;
            }
        }
        _ => (),
    }
    Ok(bytes)
}
pub(super) struct Stop(pub Arc<Budget>);
impl Budget {
    pub fn new(limit: usize) -> Self {
        Self {
            limit,
            state: Mutex::new(State::default()),
            ready: Condvar::new(),
        }
    }
    pub fn memory(&self) -> (usize, usize) {
        let state = self.state.lock().unwrap();
        (state.used, state.peak)
    }
    pub fn reserve(self: &Arc<Self>, bytes: usize, blocking: bool) -> Result<Permit> {
        ensure!(
            bytes <= self.limit,
            "Replay transition exceeds queue memory limit"
        );
        let mut state = self.state.lock().unwrap();
        while !state.stopped && bytes > self.limit - state.used {
            ensure!(
                blocking,
                "Replay recording queue full: writer could not keep up"
            );
            state = self.ready.wait(state).unwrap();
        }
        ensure!(!state.stopped, "Replay writer stopped");
        state.used += bytes;
        state.peak = state.peak.max(state.used);
        Ok(Permit {
            budget: self.clone(),
            bytes,
        })
    }
}
impl Drop for Permit {
    fn drop(&mut self) {
        let mut state = self.budget.state.lock().unwrap();
        state.used -= self.bytes;
        self.budget.ready.notify_all();
    }
}
impl Drop for Stop {
    fn drop(&mut self) {
        self.0.state.lock().unwrap().stopped = true;
        self.0.ready.notify_all();
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn saturation_release_and_worker_failure_are_bounded() {
        let budget = Arc::new(Budget::new(8));
        let permit = budget.reserve(8, false).unwrap();
        assert!(budget.reserve(1, false).is_err());
        let worker = budget.clone();
        let join = std::thread::spawn(move || worker.reserve(1, true).unwrap());
        drop(permit);
        drop(join.join().unwrap());
        assert_eq!(budget.memory(), (0, 8));
        let permit = budget.reserve(8, false).unwrap();
        let worker = budget.clone();
        let join = std::thread::spawn(move || worker.reserve(1, true).is_err());
        drop(Stop(budget.clone()));
        assert!(join.join().unwrap());
        assert!(budget.reserve(1, false).is_err());
        drop(permit);
        assert_eq!(budget.memory().0, 0);
    }
}
