//! Lazily summarized lap prefixes. Cache state never enters a checkpoint/replay.
use serde::{Deserialize, Serialize};
use std::{
    ops::{Deref, DerefMut},
    sync::RwLock,
};

#[derive(Clone, Copy, Debug, Default)]
struct Summary {
    best: Option<(usize, u64)>,
    full: Option<(usize, u64)>,
    record: Option<u64>,
}
impl Summary {
    fn append(mut self, index: usize, ticks: u64) -> Self {
        // Keep the first index on equal times, matching Iterator::min_by_key.
        if self.best.is_none_or(|(_, best)| ticks < best) {
            self.best = Some((index, ticks));
        }
        if index > 0 {
            if self.full.is_none_or(|(_, best)| ticks < best) {
                self.full = Some((index, ticks));
            }
            if ticks > 0 && self.record.is_none_or(|best| ticks < best) {
                self.record = Some(ticks);
            }
        }
        self
    }
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(transparent)]
pub struct LapTimes {
    values: Vec<u64>,
    #[serde(skip)]
    summaries: RwLock<Vec<Summary>>,
}
impl Clone for LapTimes {
    fn clone(&self) -> Self {
        Self {
            values: self.values.clone(),
            summaries: RwLock::new(self.summaries.read().unwrap().clone()),
        }
    }
}
impl From<Vec<u64>> for LapTimes {
    fn from(values: Vec<u64>) -> Self {
        Self {
            values,
            ..Self::default()
        }
    }
}
impl PartialEq for LapTimes {
    fn eq(&self, other: &Self) -> bool {
        self.values == other.values
    }
}
impl PartialEq<Vec<u64>> for LapTimes {
    fn eq(&self, other: &Vec<u64>) -> bool {
        self.values == *other
    }
}
impl<const N: usize> PartialEq<[u64; N]> for LapTimes {
    fn eq(&self, other: &[u64; N]) -> bool {
        self.values.as_slice() == other
    }
}
impl Deref for LapTimes {
    type Target = Vec<u64>;
    fn deref(&self) -> &Self::Target {
        &self.values
    }
}
impl DerefMut for LapTimes {
    fn deref_mut(&mut self) -> &mut Self::Target {
        // Arbitrary edits (including same-length replacement) invalidate all
        // prefixes. Normal append/truncate use the methods below instead.
        self.summaries.get_mut().unwrap().clear();
        &mut self.values
    }
}
impl LapTimes {
    pub fn push(&mut self, ticks: u64) {
        self.values.push(ticks);
    }
    pub fn truncate(&mut self, len: usize) {
        self.values.truncate(len);
        self.summaries.get_mut().unwrap().truncate(len);
    }
    pub fn clear(&mut self) {
        self.truncate(0);
    }
    pub fn extend_from_slice(&mut self, ticks: &[u64]) {
        self.values.extend_from_slice(ticks);
    }
    pub(super) fn resize_prefix(&mut self, source: &[u64], len: usize) {
        self.truncate(len);
        self.extend_from_slice(&source[self.len()..len]);
    }
    fn summary(&self, count: usize) -> Summary {
        if count == 0 {
            return Summary::default();
        }
        {
            let cache = self.summaries.read().unwrap();
            if let Some(summary) = cache.get(count - 1) {
                return *summary;
            }
        }
        let mut cache = self.summaries.write().unwrap();
        for index in cache.len()..count {
            let summary = cache
                .last()
                .copied()
                .unwrap_or_default()
                .append(index, self.values[index]);
            cache.push(summary);
        }
        cache[count - 1]
    }
    #[cfg(test)]
    pub(super) fn best(&self, full_only: bool) -> Option<(usize, u64)> {
        self.best_through(full_only, self.len())
    }
    pub(super) fn best_through(&self, full_only: bool, count: usize) -> Option<(usize, u64)> {
        let summary = self.summary(count);
        if full_only {
            summary.full
        } else {
            summary.best
        }
    }
    #[cfg(any(feature = "graphics", feature = "wasm-spike"))]
    pub(super) fn best_record(&self) -> Option<u64> {
        self.summary(self.len()).record
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn summaries_follow_append_rewind_branch_edits_and_deserialization() {
        let mut laps: LapTimes = vec![0, 300, 200, 200].into();
        assert_eq!(laps.best(false), Some((0, 0)));
        assert_eq!(laps.best(true), Some((2, 200)));
        assert_eq!(laps.summaries.read().unwrap().len(), 4);
        let address = laps.summaries.read().unwrap().as_ptr();
        for _ in 0..100 {
            assert_eq!(laps.best(true), Some((2, 200)));
        }
        assert_eq!(laps.summaries.read().unwrap().as_ptr(), address);
        laps.truncate(2);
        assert_eq!(laps.summaries.read().unwrap().len(), 2);
        assert_eq!(laps.best(true), Some((1, 300)));
        laps.extend_from_slice(&[100, 100]);
        assert_eq!(laps.best(true), Some((2, 100)));
        laps[2] = 400;
        assert_eq!(laps.best(true), Some((3, 100)));
        let saved = serde_json::to_value(&laps).unwrap();
        assert_eq!(saved, serde_json::json!([0, 300, 400, 100]));
        let restored: LapTimes = serde_json::from_value(saved).unwrap();
        assert!(restored.summaries.read().unwrap().is_empty());
        assert_eq!(restored.best(true), laps.best(true));
        laps.clear();
        assert_eq!(laps.best(false), None);
        laps.push(50);
        assert_eq!(laps.best(false), Some((0, 50)));
        assert_eq!(laps.best(true), None);
    }
}
