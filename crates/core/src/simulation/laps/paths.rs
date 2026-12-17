//! One pose journal per participant; checkpoints reference it instead of copying paths.
use reverserally_engine::ghost::{MAX_TICKS, SAMPLE_TICKS, Sample, Trajectory};
use std::collections::VecDeque;

#[derive(Default)]
pub(super) struct Paths(pub Vec<VecDeque<(u64, Sample)>>);
impl Paths {
    pub fn new(tick: u64, frame: &crate::bridge::Frame) -> Self {
        Self(
            (0..frame.count)
                .map(|i| VecDeque::from([(tick, Sample::telemetry(0, &frame.cars[i].values))]))
                .collect(),
        )
    }
    pub fn sample(&mut self, player: usize, tick: u64, values: &[f64; 25], boundary: bool) {
        let path = &mut self.0[player];
        if (boundary || tick.is_multiple_of(SAMPLE_TICKS))
            && path.back().is_none_or(|s| s.0 != tick)
        {
            path.push_back((tick, Sample::telemetry(0, values)));
        }
        while path
            .front()
            .is_some_and(|s| s.0 < tick.saturating_sub(MAX_TICKS))
        {
            path.pop_front();
        }
    }
    pub fn lap(&self, player: usize, start: u64, end: u64) -> Option<Trajectory> {
        if end - start > MAX_TICKS {
            return None;
        }
        let samples = self.0[player]
            .iter()
            .filter(|s| (start..=end).contains(&s.0))
            .map(|(tick, s)| Sample {
                tick: (tick - start) as u32,
                ..*s
            })
            .collect();
        let result = Trajectory(samples);
        result.validate(end - start).ok().map(|_| result)
    }
    pub fn branch(&mut self, tick: u64) {
        for path in &mut self.0 {
            while path.back().is_some_and(|s| s.0 > tick) {
                path.pop_back();
            }
        }
    }
    pub fn retain(&mut self, starts: impl Iterator<Item = u64>) {
        for (path, start) in self.0.iter_mut().zip(starts) {
            while path.front().is_some_and(|s| s.0 < start) {
                path.pop_front();
            }
            if path.capacity() > 256 && path.len() * 4 < path.capacity() {
                path.shrink_to_fit();
            }
        }
    }
    pub fn bytes(&self) -> usize {
        self.0
            .iter()
            .map(|p| p.capacity() * std::mem::size_of::<(u64, Sample)>())
            .sum()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn branching_preserves_the_lap_prefix_and_replaces_the_future() {
        let mut paths = Paths(vec![VecDeque::from([(0, Sample::telemetry(0, &[0.; 25]))])]);
        for tick in 1..=40 {
            let mut v = [0.; 25];
            v[0] = tick as f64;
            paths.sample(0, tick, &v, tick == 40);
        }
        let original = paths.lap(0, 0, 40).unwrap();
        paths.branch(17);
        for tick in 18..=40 {
            let mut v = [0.; 25];
            v[0] = tick as f64;
            paths.sample(0, tick, &v, tick == 40);
        }
        assert_eq!(paths.lap(0, 0, 40).unwrap(), original);
        assert_eq!(paths.lap(0, 0, 40).unwrap().0.len(), 9);
        paths.retain([40].into_iter());
        assert!(paths.lap(0, 0, 40).is_none());
    }
}
