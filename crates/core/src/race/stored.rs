//! The race state an ordinary (view-only) replay stores at the end of every
//! observation image, as types of its own. Recording converts the live race
//! into them and playback converts them back. Race logic may change without
//! changing what a replay writes; these change only on purpose: add a field
//! with `#[serde(default)]`, or see docs/REPLAY.md for any other change.
//! Diagnostic traces and live rewind keep `recording::Snapshot`, the live
//! race.
//!
//! Lap times and gate events are not repeated here: the recording journal
//! holds them, and the snapshot names how much of it this tick has reached.
use super::*;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Snapshot {
    pub session: Session,
    /// Each driver's completed laps and gate events in the journal.
    pub laps: Vec<usize>,
    pub gates: Vec<usize>,
    /// Session gate events in the journal.
    pub events: usize,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Session {
    pub ids: Vec<String>,
    pub rally: bool,
    pub staggered_qualifying: bool,
    pub qualifying: bool,
    pub qualifying_grid: Vec<usize>,
    pub minutes: Option<u32>,
    pub kilometer_distance: Option<KilometerDistance>,
    pub session_ended: bool,
    pub qualifying_finish_tick: Option<u64>,
    pub winner_finish_tick: Option<u64>,
    pub final_lap_target: Option<u32>,
    pub finish_order: Vec<usize>,
    pub elapsed_ticks: u64,
    pub racers: Vec<Racer>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct KilometerDistance {
    pub kilometers: u32,
    pub lap_meters: u32,
}

/// One driver's race.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Racer {
    #[serde(default, skip_serializing_if = "is_false")]
    pub prequalified: bool,
    pub started: bool,
    pub start_tick: u64,
    pub flagged: bool,
    pub dnf: bool,
    /// Terminal damage stopped the car.
    #[serde(default, skip_serializing_if = "is_false")]
    pub retired: bool,
    pub target_laps: u32,
    pub elapsed_ticks: u64,
    pub next_gate: usize,
    /// Timing lines as two world points each, the finish line last.
    pub gates: Vec<[[f64; 2]; 2]>,
    pub reversed: bool,
    pub lap_start: u64,
    pub full_laps_only: bool,
    pub fuel: Fuel,
    pub checkpoint_feedback: CheckpointFeedback,
    /// Missed checkpoints the time-penalty rule charged so far.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub penalties: Vec<Penalty>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Penalty {
    pub tick: u64,
    pub lap: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Fuel {
    pub initial: u16,
    pub available: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct CheckpointFeedback {
    pub start: [f64; 2],
    pub approach: [f64; 2],
    pub margin: f64,
    pub departed: bool,
    pub since: Option<u64>,
    pub count: u64,
    /// The checkpoint the cue shows; absent before it was recorded, when the
    /// cue showed the next checkpoint.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gate: Option<usize>,
    /// The cue flashes for `PENALTY_FLASH_TICKS` after a time penalty.
    #[serde(default, skip_serializing_if = "is_false")]
    pub brief: bool,
}

/// The stored form of the race at this tick.
pub fn snapshot(race: &Option<super::Session>) -> Option<Snapshot> {
    race.as_ref().map(|r| Snapshot {
        session: Session {
            ids: r.ids.clone(),
            rally: r.rally,
            staggered_qualifying: r.staggered_qualifying,
            qualifying: r.qualifying,
            qualifying_grid: r.qualifying_grid.clone(),
            minutes: r.minutes,
            kilometer_distance: r.kilometer_distance.as_ref().map(|d| KilometerDistance {
                kilometers: d.kilometers,
                lap_meters: d.lap_meters,
            }),
            session_ended: r.session_ended,
            qualifying_finish_tick: r.qualifying_finish_tick,
            winner_finish_tick: r.winner_finish_tick,
            final_lap_target: r.final_lap_target,
            finish_order: r.finish_order.clone(),
            elapsed_ticks: r.elapsed_ticks,
            racers: r.racers.iter().map(Racer::capture).collect(),
        },
        laps: r.racers.iter().map(|r| r.lap_ticks.len()).collect(),
        gates: r.racers.iter().map(|r| r.events.len()).collect(),
        events: r.events.len(),
    })
}

impl Racer {
    fn capture(r: &Race) -> Self {
        let f = &r.checkpoint_feedback;
        Self {
            prequalified: r.prequalified,
            started: r.started,
            start_tick: r.start_tick,
            flagged: r.flagged,
            dnf: r.dnf,
            retired: r.retired,
            target_laps: r.target_laps,
            elapsed_ticks: r.elapsed_ticks,
            next_gate: r.next_gate,
            gates: r.gates.iter().map(|g| [g.a, g.b]).collect(),
            reversed: r.reversed,
            lap_start: r.lap_start,
            full_laps_only: r.full_laps_only,
            fuel: Fuel {
                initial: r.fuel_sample.initial,
                available: r.fuel_sample.available,
            },
            checkpoint_feedback: CheckpointFeedback {
                start: f.start,
                approach: f.approach,
                margin: f.margin,
                departed: f.departed,
                since: f.since,
                count: f.count,
                gate: f.gate,
                brief: f.brief,
            },
            penalties: r
                .penalties
                .iter()
                .map(|p| Penalty {
                    tick: p.tick,
                    lap: p.lap,
                })
                .collect(),
        }
    }

    /// The live race without its history, which playback takes from the
    /// journal. Boosted laps are live evidence that replays never keep.
    fn restore(self) -> Race {
        let f = self.checkpoint_feedback;
        Race {
            prequalified: self.prequalified,
            started: self.started,
            start_tick: self.start_tick,
            flagged: self.flagged,
            dnf: self.dnf,
            retired: self.retired,
            target_laps: self.target_laps,
            lap_ticks: LapTimes::default(),
            events: Vec::new(),
            elapsed_ticks: self.elapsed_ticks,
            next_gate: self.next_gate,
            gates: self.gates.into_iter().map(|[a, b]| Gate { a, b }).collect(),
            reversed: self.reversed,
            lap_start: self.lap_start,
            full_laps_only: self.full_laps_only,
            fuel_sample: FuelSample {
                initial: self.fuel.initial,
                available: self.fuel.available,
            },
            checkpoint_feedback: super::CheckpointFeedback {
                start: f.start,
                approach: f.approach,
                margin: f.margin,
                departed: f.departed,
                since: f.since,
                count: f.count,
                gate: f.gate,
                brief: f.brief,
            },
            // Playback reads charged penalties and never applies the rule.
            penalise: false,
            penalties: self
                .penalties
                .into_iter()
                .map(|p| super::Penalty {
                    tick: p.tick,
                    lap: p.lap,
                })
                .collect(),
            // Playback reads recorded crossings and never starts a lap.
            rolling: false,
            // Only the rule reads them, and ordinary replays never resume.
            ordinary_lap: None,
            boosts: Vec::new(),
        }
    }
}

impl Snapshot {
    /// The live snapshot `recording::restore` validates and fills from the
    /// journal.
    pub(super) fn restore(self) -> recording::Snapshot {
        let s = self.session;
        recording::Snapshot {
            state: super::Session {
                rally: s.rally,
                staggered_qualifying: s.staggered_qualifying,
                session_ended: s.session_ended,
                qualifying_finish_tick: s.qualifying_finish_tick,
                winner_finish_tick: s.winner_finish_tick,
                qualifying: s.qualifying,
                qualifying_grid: s.qualifying_grid,
                ids: s.ids,
                racers: s.racers.into_iter().map(Racer::restore).collect(),
                finish_order: s.finish_order,
                events: Vec::new(),
                elapsed_ticks: s.elapsed_ticks,
                minutes: s.minutes,
                final_lap_target: s.final_lap_target,
                kilometer_distance: s.kilometer_distance.map(|d| super::KilometerDistance {
                    kilometers: d.kilometers,
                    lap_meters: d.lap_meters,
                }),
                // Playback reads recorded retirements and never applies the rule.
                terminal_damage: None,
            },
            laps: self.laps,
            gates: self.gates,
            events: self.events,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A snapshot with every optional field present and every list filled.
    fn snapshot() -> Snapshot {
        Snapshot {
            session: Session {
                ids: vec!["player-1".into()],
                rally: false,
                staggered_qualifying: false,
                qualifying: false,
                qualifying_grid: vec![0],
                minutes: Some(5),
                kilometer_distance: Some(KilometerDistance {
                    kilometers: 10,
                    lap_meters: 2500,
                }),
                session_ended: false,
                qualifying_finish_tick: Some(100),
                winner_finish_tick: Some(200),
                final_lap_target: Some(4),
                finish_order: vec![0],
                elapsed_ticks: 300,
                racers: vec![Racer {
                    prequalified: true,
                    started: true,
                    start_tick: 0,
                    flagged: false,
                    dnf: false,
                    retired: false,
                    target_laps: 4,
                    elapsed_ticks: 300,
                    next_gate: 1,
                    gates: vec![[[0., 1.], [2., 3.]]],
                    reversed: false,
                    lap_start: 10,
                    full_laps_only: false,
                    fuel: Fuel {
                        initial: 1000,
                        available: 900,
                    },
                    checkpoint_feedback: CheckpointFeedback {
                        start: [1., 2.],
                        approach: [3., 4.],
                        margin: 1.5,
                        departed: true,
                        since: Some(250),
                        count: 2,
                        gate: Some(0),
                        brief: true,
                    },
                    penalties: vec![Penalty { tick: 250, lap: 0 }],
                }],
            },
            laps: vec![1],
            gates: vec![3],
            events: 3,
        }
    }

    /// The race an ordinary replay stores every tick is the tracked list:
    /// changing race logic cannot change it.
    #[test]
    fn stored_race_snapshot_keeps_its_tracked_shape() {
        reverserally_engine::recording::stored::assert_tracked_shape(
            &serde_json::to_value(snapshot()).unwrap(),
            "race.txt",
        );
    }

    /// Every stored field reaches the live race and comes back unchanged.
    #[test]
    fn stored_race_snapshot_survives_the_live_race() {
        let stored = snapshot();
        let live = stored.clone().restore();
        assert_eq!(
            (live.laps.clone(), live.gates.clone(), live.events),
            (stored.laps.clone(), stored.gates.clone(), stored.events)
        );
        let again = super::snapshot(&Some(live.state)).unwrap();
        assert_eq!(again.session, stored.session);
    }
}
