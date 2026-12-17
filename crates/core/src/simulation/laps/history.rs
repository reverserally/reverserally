//! Sparse lap accumulator checkpoints aligned with the retained native rewind window.
use super::Progress;
use crate::race::LapCursor;
use anyhow::{Context, Result};
use std::collections::VecDeque;

#[derive(Clone)]
pub(super) struct State {
    pub tick: u64,
    pub progress: Vec<Progress>,
    pub practice: Vec<LapCursor>,
}
impl State {
    fn bytes(&self) -> usize {
        self.progress.capacity() * std::mem::size_of::<Progress>()
            + self.practice.capacity() * std::mem::size_of::<LapCursor>()
    }
}

pub(super) struct History {
    entries: VecDeque<State>,
    bytes: usize,
    oldest: u64,
    newest: u64,
}
impl History {
    pub fn new(state: State) -> Self {
        Self {
            bytes: state.bytes(),
            oldest: state.tick,
            newest: state.tick,
            entries: VecDeque::from([state]),
        }
    }
    pub fn push(&mut self, state: State) {
        self.bytes += state.bytes();
        self.newest = state.tick;
        self.entries.push_back(state);
    }
    pub fn advanced(&mut self, tick: u64) {
        self.newest = tick;
    }
    pub fn bytes(&self) -> usize {
        self.bytes + self.entries.capacity() * std::mem::size_of::<State>()
    }
    pub fn starts(&self) -> impl Iterator<Item = u64> + '_ {
        self.entries
            .front()
            .unwrap()
            .progress
            .iter()
            .map(|p| p.start_tick)
    }
    pub fn retain_from(&mut self, oldest: u64) {
        self.oldest = oldest;
        // Keep one checkpoint at/before the oldest native tick. Intermediate
        // ticks have no traffic or grip sample, service/outside transition or
        // checkpoint crossing.
        while self.entries.get(1).is_some_and(|s| s.tick <= oldest) {
            self.bytes -= self.entries.pop_front().unwrap().bytes();
        }
    }
    pub fn next_after(&self, tick: u64) -> u64 {
        self.entries
            .iter()
            .find(|s| s.tick > tick)
            .map_or(self.newest, |s| s.tick)
    }
    pub fn at(&self, tick: u64) -> Result<State> {
        anyhow::ensure!(
            (self.oldest..=self.newest).contains(&tick),
            "Lap data outside rewind history"
        );
        self.entries
            .iter()
            .rev()
            .find(|s| s.tick <= tick)
            .cloned()
            .context("Missing lap rewind checkpoint")
    }
    pub fn branch(&mut self, state: State) {
        while self.entries.back().is_some_and(|s| s.tick >= state.tick) {
            self.bytes -= self.entries.pop_back().unwrap().bytes();
        }
        self.push(state);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn state(tick: u64) -> State {
        State {
            tick,
            progress: vec![],
            practice: vec![],
        }
    }

    #[test]
    fn sparse_history_keeps_an_anchor_and_discards_only_the_chosen_future() {
        let mut history = History::new(state(0));
        for tick in 1..=1000 {
            if tick % 10 == 0 {
                history.push(state(tick));
            } else {
                history.advanced(tick);
            }
            history.retain_from(tick.saturating_sub(100));
            assert!(history.entries.len() <= 12);
        }
        assert!(history.at(899).is_err());
        assert_eq!(history.at(905).unwrap().tick, 900);
        history.branch(state(905));
        assert!(history.at(906).is_err());
        assert_eq!(history.at(905).unwrap().tick, 905);
        assert_eq!(history.at(900).unwrap().tick, 900);
        history.advanced(906);
        assert_eq!(history.at(906).unwrap().tick, 905);
        history.push(state(907));
        assert_eq!(history.next_after(900), 905);
        assert_eq!(history.next_after(905), 907);
        assert_eq!(history.next_after(907), 907);
    }
}
