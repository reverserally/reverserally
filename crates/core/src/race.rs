//! Race rules observe fixed-step positions; they never advance or modify physics.
use anyhow::{Result, ensure};
use reverserally_engine::assets::visual::TrackView;
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[path = "race/lap_times.rs"]
mod lap_times;
pub use lap_times::LapTimes;
#[path = "race/recording.rs"]
pub mod recording;
#[path = "race/sectors.rs"]
pub mod sectors;
#[path = "race/stored.rs"]
pub mod stored;

type Point = [f64; 2];

pub const FINISH_TIMEOUT_TICKS: u64 = 6000;
/// Generous per-driver limit, independent of other drivers' starts and finishes.
pub const RALLY_LAP_LIMIT_TICKS: u64 = 180_000;
/// Each of a driver's first three missed checkpoints costs five seconds under
/// the time-penalty rule; every later one costs fifteen.
pub const PENALTY_TICKS: u64 = 500;
pub const REPEAT_PENALTY_TICKS: u64 = 1500;
pub const PENALTIES_BEFORE_REPEAT: usize = 3;
/// A penalised checkpoint flashes three times, at the warning pulse's 1.5 Hz,
/// and is gone before a fourth.
#[cfg(any(feature = "graphics", test))]
pub const PENALTY_FLASH_TICKS: u64 = 167;

/// Time added to a result for this many missed checkpoints.
pub fn penalty_ticks(count: usize) -> u64 {
    let count = count as u64;
    let first = count.min(PENALTIES_BEFORE_REPEAT as u64);
    first * PENALTY_TICKS + (count - first) * REPEAT_PENALTY_TICKS
}

/// The official outcome for one roster entry; shared by storage and presentation.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Classification {
    pub position: Option<usize>,
    pub status: String,
    pub display_order: usize,
    pub completed_laps: usize,
    pub elapsed_ticks: u64,
    /// The one-based lap of each missed checkpoint the time-penalty rule
    /// charged, and the time they add to `elapsed_ticks` for ranking.
    pub penalty_laps: Vec<usize>,
    pub penalty_ticks: u64,
    pub best_lap_ticks: Option<u64>,
    pub best_lap_number: Option<usize>,
    pub fastest_lap: bool,
    pub position_points: u32,
    pub fastest_lap_points: u32,
    pub laps_led: u32,
    pub most_laps_led: bool,
    pub most_laps_led_points: u32,
    pub lead_lap_points: u32,
    /// The driver started this race from a qualifying pole.
    pub pole: bool,
    pub pole_points: u32,
    pub points: u32,
    pub lap_ticks: Vec<u64>,
}

/// What scoring needs to know of one driver.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Entrant {
    pub dnf: bool,
    pub best_lap: Option<u64>,
    pub laps_led: u32,
}

/// One driver's points from one race, by award.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Score {
    pub position_points: u32,
    pub fastest_lap: bool,
    pub fastest_lap_points: u32,
    pub lead_lap_points: u32,
    pub most_laps_led: bool,
    pub most_laps_led_points: u32,
    pub pole_points: u32,
}

impl Score {
    pub fn total(&self) -> u32 {
        self.position_points
            + self.fastest_lap_points
            + self.lead_lap_points
            + self.most_laps_led_points
            + self.pole_points
    }
}

/// The points rule applied to a classified field. `finish_order` holds
/// roster indices in finishing order; `scored` is false for rally stages and
/// qualifying, which award nothing. Bonuses go only to finishers of a
/// complete race, and most laps led to the first finisher holding the
/// field's highest count.
pub fn score(
    points: &reverserally_engine::settings::Points,
    pole: Option<usize>,
    finish_order: &[usize],
    entrants: &[Entrant],
    complete: bool,
    scored: bool,
) -> Vec<Score> {
    let pole = pole.filter(|_| scored);
    let fastest = entrants
        .iter()
        .filter(|e| !e.dnf)
        .filter_map(|e| e.best_lap)
        .min();
    let most_led = (scored && complete)
        .then(|| entrants.iter().map(|e| e.laps_led).max())
        .flatten()
        .filter(|&laps| laps > 0)
        .and_then(|maximum| {
            finish_order
                .iter()
                .copied()
                .find(|&i| !entrants[i].dnf && entrants[i].laps_led == maximum)
        });
    entrants
        .iter()
        .enumerate()
        .map(|(i, e)| {
            let position = finish_order.iter().position(|&j| j == i).map(|p| p + 1);
            let finisher = complete && !e.dnf && position.is_some();
            let fastest_lap =
                scored && complete && !e.dnf && fastest.is_some() && e.best_lap == fastest;
            Score {
                position_points: if scored {
                    position
                        .and_then(|p| points.positions.get(p - 1))
                        .copied()
                        .unwrap_or(0)
                } else {
                    0
                },
                fastest_lap,
                fastest_lap_points: points.fastest_lap * u32::from(fastest_lap),
                lead_lap_points: points.lead_lap * u32::from(e.laps_led > 0 && finisher),
                most_laps_led: most_led == Some(i),
                most_laps_led_points: points.most_laps_led * u32::from(most_led == Some(i)),
                pole_points: points.pole * u32::from(pole == Some(i) && finisher),
            }
        })
        .collect()
}

impl Session {
    /// The first driver to complete each numbered lap led that lap. Use tick,
    /// crossing fraction and roster order exactly as official classification does.
    pub fn laps_led(&self) -> Vec<u32> {
        let mut led = vec![0; self.racers.len()];
        if self.rally || self.qualifying {
            return led;
        }
        let mut first: Vec<Option<(u64, f64, usize)>> = vec![None; self.leader_laps() as usize];
        for (driver, race) in self.racers.iter().enumerate() {
            for event in race
                .events
                .iter()
                .filter(|e| e.gate == race.gates.len() && e.completed_laps > 0)
            {
                let Some(slot) = first.get_mut(event.completed_laps as usize - 1) else {
                    continue;
                };
                let crossing = (event.tick, event.crossing_fraction, driver);
                if slot.is_none_or(|old| {
                    crossing
                        .0
                        .cmp(&old.0)
                        .then_with(|| crossing.1.total_cmp(&old.1))
                        .then(crossing.2.cmp(&old.2))
                        .is_lt()
                }) {
                    *slot = Some(crossing);
                }
            }
        }
        for (_, _, driver) in first.into_iter().flatten() {
            led[driver] += 1;
        }
        led
    }

    fn entrants(&self, laps_led: &[u32]) -> Vec<Entrant> {
        self.racers
            .iter()
            .zip(laps_led)
            .map(|(r, &laps_led)| Entrant {
                dnf: r.dnf,
                best_lap: r.best_lap(),
                laps_led,
            })
            .collect()
    }

    /// Points as they would stand if the race ended now with the field in
    /// `running_order`: every driver still running finishes where they are,
    /// and the awards go as they would to a complete race. A complete race
    /// scores as its classification does.
    #[cfg(feature = "graphics")]
    pub fn projection(
        &self,
        points: &reverserally_engine::settings::Points,
        pole: Option<usize>,
        running_order: &[usize],
    ) -> Vec<Score> {
        let laps_led = self.laps_led();
        let entrants = self.entrants(&laps_led);
        let order: Vec<_> = if self.complete() {
            self.finish_order.clone()
        } else {
            running_order
                .iter()
                .copied()
                .filter(|&i| !self.racers[i].dnf)
                .collect()
        };
        score(
            points,
            pole,
            &order,
            &entrants,
            true,
            !self.rally && !self.qualifying,
        )
    }

    /// `pole` is the roster index that qualifying put on pole, captured with
    /// the points at launch; rally stages and qualifying itself have none.
    pub fn classification(
        &self,
        points: &reverserally_engine::settings::Points,
        pole: Option<usize>,
    ) -> Vec<Classification> {
        let laps_led = self.laps_led();
        let scores = score(
            points,
            pole,
            &self.finish_order,
            &self.entrants(&laps_led),
            self.complete(),
            !self.rally && !self.qualifying,
        );
        let mut order = self.finish_order.clone();
        order.extend((0..self.racers.len()).filter(|i| !self.finish_order.contains(i)));
        self.racers
            .iter()
            .enumerate()
            .zip(scores)
            .map(|((i, r), score)| {
                let position = self
                    .finish_order
                    .iter()
                    .position(|&j| j == i)
                    .map(|p| p + 1);
                Classification {
                    position,
                    status: if r.dnf {
                        "dnf"
                    } else if r.complete() {
                        "finished"
                    } else {
                        "racing"
                    }
                    .into(),
                    display_order: order.iter().position(|&j| j == i).unwrap() + 1,
                    completed_laps: r.lap_ticks.len(),
                    elapsed_ticks: if self.rally {
                        r.stage_ticks()
                    } else {
                        r.elapsed_ticks
                    },
                    penalty_laps: r.penalties.iter().map(|p| p.lap as usize + 1).collect(),
                    penalty_ticks: r.penalty_ticks(),
                    best_lap_ticks: r.best_lap(),
                    best_lap_number: r.best_lap_index().map(|i| i + 1),
                    fastest_lap: score.fastest_lap,
                    position_points: score.position_points,
                    fastest_lap_points: score.fastest_lap_points,
                    laps_led: laps_led[i],
                    most_laps_led: score.most_laps_led,
                    most_laps_led_points: score.most_laps_led_points,
                    lead_lap_points: score.lead_lap_points,
                    pole: pole.filter(|_| !self.rally && !self.qualifying) == Some(i),
                    pole_points: score.pole_points,
                    points: score.total(),
                    lap_ticks: r.lap_ticks.to_vec(),
                }
            })
            .collect()
    }
}

fn is_false(value: &bool) -> bool {
    !value
}

pub fn earned_points(
    race: &Session,
    driver: usize,
    points: &reverserally_engine::settings::Points,
) -> u32 {
    race.classification(points, None)[driver].points
}

#[cfg(test)]
pub fn fastest_lap_bonus(
    race: &Session,
    driver: usize,
    points: &reverserally_engine::settings::Points,
) -> u32 {
    race.classification(points, None)[driver].fastest_lap_points
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
struct Gate {
    a: Point,
    b: Point,
}

fn cross(a: Point, b: Point) -> f64 {
    a[0] * b[1] - a[1] * b[0]
}

fn sub(a: Point, b: Point) -> Point {
    [a[0] - b[0], a[1] - b[1]]
}

impl Gate {
    fn on(&self, p: Point) -> bool {
        reverserally_engine::assets::track::on_checkpoint(
            [self.a[0], self.a[1], self.b[0], self.b[1]],
            p,
        )
    }

    fn side(&self, p: Point) -> f64 {
        cross(sub(self.b, self.a), sub(p, self.a))
    }

    // Half-open movement interval: arriving on a gate counts; leaving it does
    // not. Sweep the whole tick so fast cars cannot tunnel through thin gates.
    fn sweep(&self, before: Point, after: Point) -> Option<(f64, f64)> {
        let a = self.side(before);
        let b = self.side(after);
        if !((a < 0. && b >= 0.) || (a > 0. && b <= 0.)) {
            return None;
        }
        let t = a / (a - b);
        let hit = [
            before[0] + (after[0] - before[0]) * t,
            before[1] + (after[1] - before[1]) * t,
        ];
        let edge = sub(self.b, self.a);
        let offset = sub(hit, self.a);
        let u =
            (offset[0] * edge[0] + offset[1] * edge[1]) / (edge[0] * edge[0] + edge[1] * edge[1]);
        Some((t, u))
    }

    #[cfg(test)]
    fn crossing(&self, before: Point, after: Point) -> Option<f64> {
        self.sweep(before, after)
            .and_then(|(t, u)| (0. ..=1.).contains(&u).then_some(t))
    }
}

/// Gates `before` to `after` crosses within their ends, in crossing order,
/// with the fraction of the movement where each crossing happens.
fn gate_hits(gates: &[Gate], before: Point, after: Point) -> Vec<(usize, f64)> {
    let mut hits: Vec<_> = gates
        .iter()
        .enumerate()
        .filter_map(|(i, gate)| {
            let (t, u) = gate.sweep(before, after)?;
            (0. ..=1.).contains(&u).then_some((i, t))
        })
        .collect();
    hits.sort_by(|a, b| a.1.total_cmp(&b.1));
    hits
}

/// A crossing an ordinary lap makes over timing line `gate`, from its
/// positive side or not, while it still awaits checkpoint `awaited`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct PassOver {
    gate: usize,
    awaited: usize,
    positive: bool,
}

/// What the track's AI line shows of an ordinary lap.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct OrdinaryLap {
    /// Whether the line collects each checkpoint from its positive side.
    forward: Vec<bool>,
    /// Crossings over other timing lines, which reveal no miss.
    pass_overs: Vec<PassOver>,
}

impl OrdinaryLap {
    /// Walk the AI line collecting checkpoints in order, as the classic rule
    /// does. A course may run over a later checkpoint's line, or the finish
    /// line, before it gets there. None unless the line laps the course on
    /// every loop.
    fn learn(gates: &[Gate], line: &[Point]) -> Option<Self> {
        const LOOPS: usize = 3;
        if line.len() < 2 {
            return None;
        }
        let mut forward = vec![None; gates.len()];
        let mut pass_overs = Vec::new();
        let (mut next, mut laps) = (0, 0);
        // The line may start anywhere: only collecting the finish in order
        // aligns the walk with the course.
        for k in 0..line.len() * LOOPS {
            let (before, after) = (line[k % line.len()], line[(k + 1) % line.len()]);
            for (i, t) in gate_hits(gates, before, after) {
                let positive = gates[i].side(before) > 0.;
                if i != next {
                    let pass = PassOver {
                        gate: i,
                        awaited: next,
                        positive,
                    };
                    if laps > 0 && !pass_overs.contains(&pass) {
                        pass_overs.push(pass);
                    }
                    continue;
                }
                forward[i] = Some(positive);
                let point = [
                    before[0] + (after[0] - before[0]) * t,
                    before[1] + (after[1] - before[1]) * t,
                ];
                // Collect as `Race::observe` does, with the lines the line
                // is on at that point.
                for _ in 0..gates.len() {
                    next = (next + 1) % gates.len();
                    laps += usize::from(next == 0);
                    if !gates[next].on(point) {
                        break;
                    }
                    forward[next] = Some(gates[next].side(before) > 0.);
                }
            }
        }
        if laps < LOOPS - 1 {
            return None;
        }
        Some(Self {
            forward: forward.into_iter().collect::<Option<_>>()?,
            pass_overs,
        })
    }
}

/// Required read-only presentation history, restored with recorded race state.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CheckpointFeedback {
    start: Point,
    approach: Point,
    /// Replays store it; scoring no longer reads it.
    margin: f64,
    departed: bool,
    pub since: Option<u64>,
    pub count: u64,
    /// The missed checkpoint the cue shows; replays recorded before it
    /// existed show the next checkpoint.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    gate: Option<usize>,
    /// A penalised checkpoint flashes briefly instead of waiting for the car.
    #[serde(default, skip_serializing_if = "is_false")]
    brief: bool,
}

impl CheckpointFeedback {
    /// The car must come back through `gate`; the cue stays until it does.
    fn warn(&mut self, tick: u64, gate: usize) {
        if self.since.is_none() || self.brief {
            self.since = Some(tick);
            self.gate = Some(gate);
            self.brief = false;
            self.count = self.count.saturating_add(1);
        }
    }

    /// The time-penalty rule passed `gate` for the car.
    fn flash(&mut self, tick: u64, gate: usize) {
        self.since = Some(tick);
        self.gate = Some(gate);
        self.brief = true;
        self.count = self.count.saturating_add(1);
    }

    fn collected(&mut self) {
        if !self.brief {
            self.since = None;
            self.gate = None;
        }
    }

    #[cfg(any(feature = "graphics", test))]
    fn reset(&mut self) {
        self.approach = self.start;
        self.departed = false;
        self.since = None;
        self.count = 0;
        self.gate = None;
        self.brief = false;
    }
}

/// A missed checkpoint the time-penalty rule charged: when, and the index of
/// the lap it happened on, which then sets no best time or record.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Penalty {
    pub tick: u64,
    pub lap: u32,
}

pub use reverserally_engine::recording::history::{GateEvent, PlayerGateEvent};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Race {
    /// Solo AI results use the scratch world's clock and stay fixed in live play.
    #[serde(default, skip_serializing_if = "is_false")]
    pub prequalified: bool,
    pub started: bool,
    pub start_tick: u64,
    #[serde(default, skip_serializing_if = "is_false")]
    pub flagged: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub dnf: bool,
    /// Terminal damage stopped the car: a DNF however the race ends.
    #[serde(default, skip_serializing_if = "is_false")]
    pub retired: bool,
    /// Zero means the timed phase has no lap finish target yet.
    pub target_laps: u32,
    pub lap_ticks: LapTimes,
    pub events: Vec<GateEvent>,
    pub elapsed_ticks: u64,
    pub next_gate: usize,
    gates: Vec<Gate>,
    reversed: bool,
    lap_start: u64,
    /// Qualifying and Reverse best times require a finish-to-finish lap.
    full_laps_only: bool,
    /// Display-only fuel observation captured at lap crossings and refuelling.
    pub fuel_sample: FuelSample,
    pub checkpoint_feedback: CheckpointFeedback,
    /// The time-penalty rule: a skipped checkpoint costs time instead of a
    /// trip back.
    #[serde(default, skip_serializing_if = "is_false")]
    penalise: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub penalties: Vec<Penalty>,
    /// The car joined a rolling queue: no timing line counts before its
    /// first finish crossing.
    #[serde(default, skip_serializing_if = "is_false")]
    rolling: bool,
    /// How the track's AI line crosses the timing lines on an ordinary lap,
    /// for telling a missed checkpoint from the course's own crossings.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    ordinary_lap: Option<OrdinaryLap>,
    /// First tick of each lap an AI drove above skill 100: that lap sets no
    /// record. Live evidence only, never stored or replayed.
    #[serde(skip)]
    boosts: Vec<u64>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct FuelSample {
    initial: u16,
    /// Fuel at the most recent lap crossing, or after subsequent refuelling.
    pub available: u16,
}

/// Compact observation cursor for lap collection's optional rewind history.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LapCursor {
    next_gate: usize,
    lap_start: u64,
}

impl Race {
    pub fn schedule_stage_start(&mut self, tick: u64) {
        self.start_tick = tick;
        self.lap_start = tick;
        self.started = tick == 0;
    }
    pub fn stage_ticks(&self) -> u64 {
        if self.started {
            self.elapsed_ticks.saturating_sub(self.start_tick)
        } else {
            0
        }
    }
    /// Retain only observations on the selected unrestricted-driving timeline.
    pub fn truncate_observations(&mut self, tick: u64) {
        let origin = self
            .events
            .iter()
            .find(|e| e.gate == self.gates.len())
            .zip(self.lap_ticks.first())
            .map_or(self.lap_start, |(e, ticks)| e.tick - ticks);
        self.events.retain(|e| e.tick <= tick);
        let laps = self
            .events
            .iter()
            .filter(|e| e.gate == self.gates.len())
            .count();
        self.lap_ticks.truncate(laps);
        self.boosts.retain(|boost| *boost <= tick);
        self.penalties.retain(|p| p.tick <= tick);
        self.lap_start = self
            .events
            .iter()
            .rev()
            .find(|e| e.gate == self.gates.len())
            .map_or(origin, |e| e.tick);
        self.next_gate = self.events.last().map_or(0, |e| e.gate % self.gates.len());
        self.elapsed_ticks = tick;
    }

    /// A flying start's run-up ends at its first finish crossing: that
    /// crossing completes the excluded opening lap.
    pub fn fly(&mut self) {
        self.next_gate = self.gates.len() - 1;
        self.full_laps_only = true;
    }

    pub fn start_observations_at(&mut self, tick: u64) {
        self.lap_start = tick;
        self.elapsed_ticks = tick;
    }

    pub fn lap_cursor(&self) -> LapCursor {
        LapCursor {
            next_gate: self.next_gate,
            lap_start: self.lap_start,
        }
    }

    pub fn restore_lap_cursor(&mut self, cursor: LapCursor, tick: u64) {
        self.next_gate = cursor.next_gate;
        self.lap_start = cursor.lap_start;
        self.elapsed_ticks = tick;
        self.lap_ticks.clear();
        self.events.clear();
        self.boosts.clear();
        self.penalties.clear();
    }

    pub fn new(track: &TrackView, target_laps: u32, start: Point, fuel: u16) -> Result<Self> {
        ensure!(
            (1..=u32::from(u16::MAX)).contains(&target_laps),
            "Race lap target must be 1..65535"
        );
        let size = f64::from(track.world_size);
        ensure!(size > 0., "Race requires a track world size");
        let raw = track.checkpoints.clone();
        ensure!(
            (2..=255).contains(&raw.len()),
            "Racing requires at least two track checkpoints (including the finish line); use driving mode for this track"
        );
        let scale = size / 1024.;
        let mut gates = Vec::with_capacity(raw.len());
        for [x1, z1, x2, z2] in raw {
            ensure!(
                [x1, z1] != [x2, z2],
                "Track has a zero-length race checkpoint"
            );
            gates.push(Gate {
                a: [x1 * scale, z1 * scale],
                b: [x2 * scale, z2 * scale],
            });
        }
        let line: Vec<Point> = track
            .ai_line
            .iter()
            .map(|&[x, z]| [f64::from(x) * scale, f64::from(z) * scale])
            .collect();
        let ordinary_lap = OrdinaryLap::learn(&gates, &line);
        Ok(Self {
            prequalified: false,
            started: true,
            start_tick: 0,
            flagged: false,
            dnf: false,
            retired: false,
            target_laps,
            lap_ticks: LapTimes::default(),
            events: Vec::new(),
            elapsed_ticks: 0,
            next_gate: 0,
            gates,
            reversed: track.reversed,
            lap_start: 0,
            full_laps_only: track.reversed,
            fuel_sample: FuelSample {
                initial: fuel,
                available: fuel,
            },
            checkpoint_feedback: CheckpointFeedback {
                start,
                approach: start,
                // Local endpoint vicinity, capped at three world units.
                margin: (size * 0.025).clamp(0.05, 3.),
                departed: false,
                since: None,
                count: 0,
                gate: None,
                brief: false,
            },
            penalise: false,
            penalties: Vec::new(),
            rolling: false,
            ordinary_lap,
            boosts: Vec::new(),
        })
    }

    pub fn complete(&self) -> bool {
        !self.dnf
            && (self.flagged
                || (self.target_laps > 0 && self.lap_ticks.len() == self.target_laps as usize))
    }

    pub fn ended(&self) -> bool {
        self.complete() || self.dnf
    }

    /// Terminal damage stopped the car for the rest of the race.
    fn retire(&mut self) {
        self.dnf = true;
        self.retired = true;
    }

    pub fn gate_count(&self) -> usize {
        self.gates.len()
    }

    /// How far `at` is round the lap, in world units, along the line through
    /// the checkpoints' centres from the finish line, measured along the
    /// segment from the checkpoint it passed last to its next one. Returns
    /// the position, which can fall outside the lap, and the line's length.
    #[cfg(any(feature = "graphics", test))]
    pub fn lap_position(&self, at: Point) -> (f64, f64) {
        let count = self.gates.len();
        let centre = |i: usize| {
            let gate = &self.gates[i % count];
            [(gate.a[0] + gate.b[0]) * 0.5, (gate.a[1] + gate.b[1]) * 0.5]
        };
        // Segment `i` runs from the checkpoint before `i` to checkpoint `i`;
        // the lap starts at the finish line, the last checkpoint.
        let segment = |i: usize| (centre(i + count - 1), centre(i));
        let length = |(from, to): (Point, Point)| (to[0] - from[0]).hypot(to[1] - from[1]);
        let lap = (0..count).map(|i| length(segment(i))).sum();
        let before: f64 = (0..self.next_gate).map(|i| length(segment(i))).sum();
        let (from, to) = segment(self.next_gate);
        let along = sub(to, from);
        let offset = sub(at, from);
        // Unclamped: a car short of its segment's start, such as on the grid
        // behind the finish line, or past its end, keeps its distance from
        // the cars around it rather than meeting them at the segment's end.
        let span = along[0] * along[0] + along[1] * along[1];
        let share = if span > 0. {
            (offset[0] * along[0] + offset[1] * along[1]) / span
        } else {
            0.
        };
        (before + share * span.sqrt(), lap)
    }

    /// The missed checkpoint to show, from when, and whether it only
    /// flashes for `PENALTY_FLASH_TICKS`.
    #[cfg(any(feature = "graphics", test))]
    pub fn checkpoint_warning(&self) -> Option<(Point, Point, u64, bool)> {
        let feedback = &self.checkpoint_feedback;
        let since = feedback.since?;
        if feedback.brief {
            if self.elapsed_ticks.saturating_sub(since) >= PENALTY_FLASH_TICKS {
                return None;
            }
        } else if self.ended() {
            return None;
        }
        let gate = self.gates.get(feedback.gate.unwrap_or(self.next_gate))?;
        Some((gate.a, gate.b, since, feedback.brief))
    }

    pub fn penalty_ticks(&self) -> u64 {
        penalty_ticks(self.penalties.len())
    }

    /// Apply the time-penalty rule to missed checkpoints.
    pub fn penalise(&mut self) {
        self.penalise = true;
    }

    /// Start from a rolling queue. Its back may sit behind any checkpoint,
    /// so the run to the finish collects nothing and misses nothing.
    pub fn roll(&mut self) {
        self.rolling = true;
    }

    #[cfg(all(test, feature = "graphics"))]
    pub fn penalises(&self) -> bool {
        self.penalise
    }

    /// Whether a missed checkpoint was penalised on this lap. The lap in
    /// progress has index `lap_ticks.len()`.
    pub fn penalised(&self, lap: usize) -> bool {
        self.penalties.iter().any(|p| p.lap as usize == lap)
    }

    /// The fastest lap that counts, first on equal times. A lap with a
    /// penalised checkpoint never counts.
    fn best_eligible(&self, count: usize) -> Option<(usize, u64)> {
        if self.penalties.is_empty() {
            return self.lap_ticks.best_through(self.full_laps_only, count);
        }
        self.lap_ticks[..count]
            .iter()
            .copied()
            .enumerate()
            .skip(usize::from(self.full_laps_only))
            .filter(|(i, _)| !self.penalised(*i))
            .min_by_key(|(_, ticks)| *ticks)
    }

    pub fn best_lap(&self) -> Option<u64> {
        self.best_eligible(self.lap_ticks.len())
            .map(|(_, ticks)| ticks)
    }

    #[cfg(feature = "graphics")]
    pub fn best_lap_through(&self, completed: usize) -> Option<u64> {
        self.best_eligible(completed.min(self.lap_ticks.len()))
            .map(|(_, ticks)| ticks)
    }

    pub fn best_lap_index(&self) -> Option<usize> {
        self.best_eligible(self.lap_ticks.len()).map(|(i, _)| i)
    }

    #[cfg(any(feature = "graphics", feature = "wasm-spike"))]
    pub fn first_timed_lap(&self) -> Option<usize> {
        let skip = usize::from(self.full_laps_only);
        (self.lap_ticks.len() > skip).then_some(skip)
    }

    #[cfg(any(feature = "graphics", feature = "wasm-spike"))]
    pub fn best_record_lap(&self) -> Option<u64> {
        if self.prequalified {
            return None;
        }
        if self.boosts.is_empty() && self.penalties.is_empty() {
            return self.lap_ticks.best_record();
        }
        self.record_laps()
            .map(|(_, ticks)| ticks)
            .filter(|ticks| *ticks > 0)
            .min()
    }

    /// Stored records omit the opening grid-to-finish lap, every lap an AI
    /// drove above skill 100 and every lap with a penalised checkpoint.
    pub fn record_laps(&self) -> impl Iterator<Item = (u32, u64)> + '_ {
        self.lap_ticks
            .iter()
            .zip(self.boosted_laps())
            .enumerate()
            .skip(1)
            .filter(|(i, (_, boosted))| !self.prequalified && !boosted && !self.penalised(*i))
            .map(|(i, (ticks, _))| ((i + 1) as u32, *ticks))
    }

    /// The driver is above skill 100 on a tick about to be observed.
    pub fn boost(&mut self, tick: u64) {
        if self
            .boosts
            .last()
            .is_none_or(|last| *last <= self.lap_start)
        {
            self.boosts.push(tick);
        }
    }

    /// Whether each completed lap was driven above skill 100 at any tick.
    fn boosted_laps(&self) -> impl Iterator<Item = bool> + '_ {
        // Laps follow each other from the first start to the latest crossing.
        let mut end = self
            .lap_start
            .saturating_sub(self.lap_ticks.iter().sum::<u64>());
        let mut boosts = self.boosts.iter().peekable();
        self.lap_ticks.iter().map(move |ticks| {
            end += ticks;
            let mut boosted = false;
            while boosts.next_if(|boost| **boost <= end).is_some() {
                boosted = true;
            }
            boosted
        })
    }

    pub fn set_boosts(&mut self, boosts: Vec<u64>) {
        self.boosts = boosts;
    }

    #[cfg(any(feature = "graphics", feature = "wasm-spike"))]
    pub fn boosted(&self, lap: usize) -> bool {
        !self.boosts.is_empty() && self.boosted_laps().nth(lap).unwrap_or(false)
    }

    pub fn current_lap_ticks(&self) -> u64 {
        self.elapsed_ticks.saturating_sub(self.lap_start)
    }

    #[cfg(any(feature = "graphics", test))]
    pub fn reset(&mut self) {
        self.start_tick = 0;
        self.flagged = false;
        self.dnf = false;
        self.retired = false;
        self.lap_ticks.clear();
        self.events.clear();
        self.boosts.clear();
        self.penalties.clear();
        self.elapsed_ticks = 0;
        self.next_gate = 0;
        self.lap_start = 0;
        self.fuel_sample.available = self.fuel_sample.initial;
        self.checkpoint_feedback.reset();
    }

    pub fn observe(&mut self, tick: u64, before: Point, after: Point) {
        self.observe_until(tick, before, after, None);
    }

    /// Observe one tick of motion. Once the winner has taken the flag,
    /// `chequer` is the crossing fraction from which reaching the finish line
    /// ends this driver's race: with the lap when it collected every
    /// checkpoint, or the penalised one under the time-penalty rule, and a
    /// lap down otherwise. Only the course's own pass over the line mid-lap
    /// does not end it. Returns where the car reached the finish line this
    /// tick, whether or not the race was over.
    fn observe_until(
        &mut self,
        tick: u64,
        before: Point,
        after: Point,
        chequer: Option<f64>,
    ) -> Option<f64> {
        if self.ended() {
            return None;
        }
        self.elapsed_ticks = tick;
        let chequered = |fraction: f64| chequer.is_some_and(|from| fraction >= from);
        let mut arrival = None;
        for (i, crossing_fraction) in gate_hits(&self.gates, before, after) {
            let finish_crossing = i + 1 == self.gate_count();
            let point = [
                before[0] + (after[0] - before[0]) * crossing_fraction,
                before[1] + (after[1] - before[1]) * crossing_fraction,
            ];
            if self.rolling && !self.checkpoint_feedback.departed && self.events.is_empty() {
                if finish_crossing && chequered(crossing_fraction) {
                    self.flagged = true;
                    return Some(crossing_fraction);
                }
                if finish_crossing {
                    // The finish takes the place of the checkpoint collected
                    // last, and a first checkpoint on its line counts here,
                    // as it does on every lap.
                    self.checkpoint_feedback.departed = true;
                    self.checkpoint_feedback.approach = point;
                    for _ in 1..self.gate_count() {
                        if !self.gates[self.next_gate].on(point) {
                            break;
                        }
                        self.collect(tick, crossing_fraction, point);
                    }
                }
                continue;
            }
            let gate = &self.gates[i];
            if i != self.next_gate {
                let feedback = &mut self.checkpoint_feedback;
                // The first finish crossing can be ordinary grid departure.
                let departure = finish_crossing && !feedback.departed && self.events.is_empty();
                feedback.departed |= finish_crossing;
                // A line drawn over the one the car collected last, such as
                // a finish over the first checkpoint, reveals nothing.
                let last = (self.next_gate + self.gates.len() - 1) % self.gates.len();
                let collected_here = i != last && gate.on(feedback.approach);
                let positive = gate.side(before) > 0.;
                // Where the track has an AI line, an ordinary lap shows the
                // direction of each checkpoint and the course's own crossings
                // over other lines. Otherwise the car should come from the
                // side of the line it collected last.
                let (forward, pass_over) = match &self.ordinary_lap {
                    Some(lap) => (
                        lap.forward[i] == positive,
                        lap.pass_overs.contains(&PassOver {
                            gate: i,
                            awaited: self.next_gate,
                            positive,
                        }),
                    ),
                    None => (gate.side(before) * gate.side(feedback.approach) > 0., false),
                };
                let forward = finish_crossing || forward;
                // Only the checkpoint after the missed one, or the finish
                // line, reveals a miss: courses may cross other timing lines.
                let next = i == self.next_gate + 1 && forward;
                if finish_crossing && !pass_over && !(self.penalise && next) {
                    arrival.get_or_insert(crossing_fraction);
                    if chequered(crossing_fraction) {
                        self.flagged = true;
                        return arrival;
                    }
                }
                if departure
                    || collected_here
                    || pass_over
                    || !(next || (finish_crossing && i > self.next_gate))
                {
                    continue;
                }
                if !(self.penalise && next) {
                    feedback.warn(tick, self.next_gate);
                    continue;
                }
                feedback.flash(tick, self.next_gate);
                self.penalties.push(Penalty {
                    tick,
                    lap: self.lap_ticks.len() as u32,
                });
                self.next_gate = i;
            }
            let mut collect = |race: &mut Self| {
                race.collect(tick, crossing_fraction, point);
                if race.next_gate == 0 {
                    // A lap after the winner's flag ends the race here,
                    // before a checkpoint on the finish line can count.
                    arrival.get_or_insert(crossing_fraction);
                    race.flagged |= chequered(crossing_fraction) && !race.complete();
                }
            };
            collect(self);
            // As in GR1, the next checkpoint counts wherever the car is on
            // its line, even if the car crossed it just before this one.
            for _ in 1..self.gate_count() {
                if self.complete() || !self.gates[self.next_gate].on(point) {
                    break;
                }
                collect(self);
            }
            if self.complete() {
                break;
            }
        }
        arrival
    }

    /// Collect the next checkpoint, completing a lap at the finish.
    fn collect(&mut self, tick: u64, crossing_fraction: f64, point: Point) {
        let gate = self.next_gate;
        if gate + 1 == self.gate_count() {
            self.checkpoint_feedback.departed = true;
            self.lap_ticks.push(tick - self.lap_start);
            self.lap_start = tick;
            self.next_gate = 0;
        } else {
            self.next_gate += 1;
        }
        self.checkpoint_feedback.collected();
        self.checkpoint_feedback.approach = point;
        self.events.push(GateEvent {
            tick,
            gate: gate + 1,
            completed_laps: self.lap_ticks.len() as u32,
            crossing_fraction,
        });
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Session {
    pub rally: bool,
    pub staggered_qualifying: bool,
    /// Final classification requested from the session pause/briefing menu.
    pub session_ended: bool,
    /// Timed qualifying expiry, or the first completed lap qualifying target.
    pub qualifying_finish_tick: Option<u64>,
    pub winner_finish_tick: Option<u64>,
    pub qualifying: bool,
    pub qualifying_grid: Vec<usize>,
    pub ids: Vec<String>,
    pub racers: Vec<Race>,
    pub finish_order: Vec<usize>,
    pub events: Vec<PlayerGateEvent>,
    pub elapsed_ticks: u64,
    pub minutes: Option<u32>,
    /// Shared leader lap target, fixed when the timed phase expires.
    pub final_lap_target: Option<u32>,
    pub kilometer_distance: Option<KilometerDistance>,
    /// The consumable settings when terminal damage retires cars.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub terminal_damage: Option<reverserally_engine::physics::world::Settings>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct KilometerDistance {
    pub kilometers: u32,
    pub lap_meters: u32,
}

impl std::ops::Deref for Session {
    type Target = Race;
    fn deref(&self) -> &Race {
        &self.racers[0]
    }
}

impl Session {
    pub fn individual_starts(&self) -> bool {
        self.rally || self.staggered_qualifying
    }
    #[cfg(any(feature = "graphics", feature = "wasm-spike", test))]
    pub fn distance_label(&self) -> String {
        if let Some(minutes) = self.minutes {
            if self.qualifying {
                format!("{minutes} min")
            } else {
                format!("{minutes} min + 2 laps")
            }
        } else if let Some(distance) = &self.kilometer_distance {
            format!(
                "{} km / {} {}",
                distance.kilometers,
                self.target_laps,
                if self.target_laps == 1 { "lap" } else { "laps" }
            )
        } else if self.qualifying {
            let laps = self.target_laps - 1;
            format!(
                "{laps} {} + opening lap",
                if laps == 1 { "lap" } else { "laps" }
            )
        } else {
            format!(
                "{} {}",
                self.target_laps,
                if self.target_laps == 1 { "lap" } else { "laps" }
            )
        }
    }

    #[cfg(any(feature = "graphics", feature = "wasm-spike", test))]
    pub fn time_remaining(&self) -> Option<u64> {
        self.minutes
            .map(|minutes| (u64::from(minutes) * 6000).saturating_sub(self.elapsed_ticks))
    }

    fn finish_window_start(&self) -> Option<u64> {
        if self.individual_starts() {
            return None;
        }
        self.qualifying_finish_tick.or(self.winner_finish_tick)
    }

    pub fn finish_time_remaining(&self) -> Option<u64> {
        self.finish_window_start().map(|start| {
            FINISH_TIMEOUT_TICKS.saturating_sub(self.elapsed_ticks.saturating_sub(start))
        })
    }

    pub fn leader_laps(&self) -> u32 {
        self.racers
            .iter()
            .filter(|r| !r.prequalified)
            .map(|r| r.lap_ticks.len() as u32)
            .max()
            .unwrap_or(0)
    }

    pub fn ai_context(&self, tick: u64) -> Value {
        serde_json::to_value(self.ai_context_typed(tick)).expect("Finite race context")
    }
    pub fn ai_context_typed(
        &self,
        tick: u64,
    ) -> reverserally_engine::session::transport::RaceContext {
        let laps = if self.minutes.is_some() {
            self.final_lap_target
                .unwrap_or_else(|| self.leader_laps().saturating_add(999))
                .min(u16::MAX as u32)
        } else {
            self.target_laps
        };
        reverserally_engine::session::transport::RaceContext {
            tick,
            laps: laps as u16,
            completed: self
                .racers
                .iter()
                .map(|r| {
                    if r.prequalified {
                        0
                    } else {
                        (r.lap_ticks.len() as u32).min(laps) as u16
                    }
                })
                .collect(),
            gates: self.racers.iter().map(|r| r.next_gate as u16).collect(),
            timed: self.minutes.is_some(),
            finished: self.racers.iter().map(Race::ended).collect(),
            dnf: if self.racers.iter().any(|r| r.dnf) {
                self.racers.iter().map(|r| r.dnf).collect()
            } else {
                Vec::new()
            },
            start_hold: None,
            controllers: Vec::new(),
            progress_only: false,
        }
    }

    pub fn validate(&self, ids: &[String]) -> Result<()> {
        self.validate_recorded(ids, None)
    }
    fn validate_recorded(
        &self,
        ids: &[String],
        previous: Option<&recording::Validation>,
    ) -> Result<()> {
        ensure!(
            !self.session_ended || self.qualifying || self.racers.iter().all(Race::ended),
            "Ended sessions must classify every driver"
        );
        ensure!(
            !self.staggered_qualifying || (self.qualifying && !self.rally),
            "Invalid staggered qualifying rules"
        );
        let mut grid = self.qualifying_grid.clone();
        ensure!(
            !self.rally
                || (!self.qualifying
                    && self.minutes.is_none()
                    && self.kilometer_distance.is_none()
                    && self.winner_finish_tick.is_none()),
            "Invalid rally race rules"
        );
        if self.rally {
            ensure!(
                self.finish_order.iter().all(|&i| i < self.racers.len()),
                "Invalid rally finishing driver"
            );
            let mut order = self.finish_order.clone();
            order.sort_by(|&a, &b| self.stage_order(a, b));
            ensure!(order == self.finish_order, "Invalid rally classification");
        }
        grid.sort_unstable();
        ensure!(
            self.qualifying_grid.is_empty()
                || (self.qualifying && grid == (0..ids.len()).collect::<Vec<_>>()),
            "Invalid qualifying grid"
        );
        ensure!(
            !self.qualifying || self.kilometer_distance.is_none(),
            "Qualifying cannot use kilometers"
        );
        ensure!(
            self.ids == ids
                && (1..=crate::bridge::MAX_PLAYERS).contains(&ids.len())
                && self.racers.len() == ids.len(),
            "Recorded race roster mismatch"
        );
        let fixed_lap_limit = if let Some(distance) = &self.kilometer_distance {
            ensure!(
                self.minutes.is_none()
                    && self.target_laps
                        == reverserally_engine::assets::track::kilometer_laps(
                            distance.kilometers,
                            distance.lap_meters
                        )?,
                "Invalid recorded kilometer distance"
            );
            u32::from(u16::MAX)
        } else {
            999 + u32::from(self.qualifying)
        };
        if self.qualifying && self.minutes.is_some() {
            ensure!(
                self.final_lap_target.is_none()
                    && self.minutes.is_some_and(|m| (1..=999).contains(&m)),
                "Invalid timed qualifying clock"
            );
        } else if let Some(minutes) = self.minutes {
            ensure!(
                (1..=999).contains(&minutes),
                "Invalid recorded race minutes"
            );
            ensure!(
                self.final_lap_target.is_some()
                    == (self.elapsed_ticks >= u64::from(minutes) * 6000),
                "Invalid recorded timed race phase"
            );
            if let Some(target) = self.final_lap_target {
                let expiry = u64::from(minutes) * 6000;
                let laps_at_expiry = if previous.is_some_and(|p| p.final_lap_target == Some(target))
                {
                    target - 2
                } else {
                    self.racers
                        .iter()
                        .map(|r| {
                            r.events
                                .iter()
                                .filter(|e| e.gate == r.gates.len() && e.tick < expiry)
                                .count() as u32
                        })
                        .max()
                        .unwrap_or(0)
                };
                ensure!(
                    target == laps_at_expiry + 2 && self.leader_laps() <= target,
                    "Invalid timed finish target"
                );
                if let Some(&winner) = self.finish_order.first() {
                    ensure!(
                        winner < self.racers.len()
                            && self.racers[winner].lap_ticks.len() == target as usize,
                        "Timed winner did not reach the leader lap target"
                    );
                }
            }
        } else {
            ensure!(
                self.final_lap_target.is_none(),
                "Unexpected timed finish target"
            );
        }
        if self.qualifying
            && self.complete()
            && !previous.is_some_and(|p| p.finish_order == self.finish_order)
        {
            ensure!(
                self.finish_order == self.qualifying_order(),
                "Invalid qualifying classification"
            );
        }
        let mut seen = std::collections::BTreeSet::new();
        ensure!(
            self.qualifying_finish_tick.is_none_or(|tick| {
                self.qualifying
                    && tick <= self.elapsed_ticks
                    && self.minutes.map_or_else(
                        || {
                            self.racers
                                .iter()
                                .filter(|r| !r.prequalified && r.complete())
                                .map(|r| r.elapsed_ticks)
                                .min()
                                == Some(tick)
                        },
                        |minutes| tick == u64::from(minutes) * 6000,
                    )
            }),
            "Invalid qualifying finish clock"
        );
        // Time penalties can classify the first car to take the flag lower.
        ensure!(
            self.winner_finish_tick.is_none_or(|tick| {
                !self.qualifying
                    && tick <= self.elapsed_ticks
                    && self
                        .finish_order
                        .iter()
                        .filter_map(|&i| self.racers.get(i))
                        .filter(|r| r.complete() && r.lap_ticks.len() == r.target_laps as usize)
                        .map(|r| r.elapsed_ticks)
                        .min()
                        == Some(tick)
            }),
            "Invalid winner finish clock"
        );
        for &i in &self.finish_order {
            ensure!(
                i < ids.len()
                    && seen.insert(i)
                    && (if self.qualifying && self.complete() {
                        self.session_ended || self.racers[i].ended()
                    } else {
                        self.racers[i].complete()
                    }),
                "Invalid recorded finish order"
            );
        }
        for (i, r) in self.racers.iter().enumerate() {
            ensure!(
                !r.prequalified
                    || (self.qualifying
                        && !self.individual_starts()
                        && r.ended()
                        && (self.complete() || !seen.contains(&i))),
                "Invalid recorded Solo qualifying result"
            );
            ensure!(
                (!r.flagged
                    || (!self.qualifying
                        && !r.dnf
                        && self
                            .winner_finish_tick
                            .is_some_and(|tick| r.elapsed_ticks >= tick)))
                    && (!r.dnf
                        || (!r.flagged
                            && (!seen.contains(&i) || (self.qualifying && self.complete()))
                            && (r.prequalified
                                || self.session_ended
                                || r.retired
                                || (self.individual_starts()
                                    && r.stage_ticks()
                                        >= self.minutes.map_or(
                                            u64::from(r.target_laps) * RALLY_LAP_LIMIT_TICKS,
                                            |m| u64::from(m) * 6000 + FINISH_TIMEOUT_TICKS
                                        ))
                                || self.finish_window_start().is_some_and(|tick| {
                                    self.elapsed_ticks.saturating_sub(tick) >= FINISH_TIMEOUT_TICKS
                                }))
                            && (r.target_laps == 0 || r.lap_ticks.len() < r.target_laps as usize))),
                "Invalid recorded finish status"
            );
            ensure!(
                !r.retired || (r.dnf && !r.prequalified),
                "Invalid recorded retirement"
            );
            ensure!(
                if self.qualifying
                    && let Some(minutes) = self.minutes
                {
                    let expiry = u64::from(minutes) * 6000
                        + if self.staggered_qualifying {
                            r.start_tick
                        } else {
                            0
                        };
                    let target = if (if r.prequalified {
                        r.elapsed_ticks
                    } else {
                        self.elapsed_ticks
                    }) < expiry
                    {
                        0
                    } else if previous.is_some_and(|p| p.targets[i] == r.target_laps) {
                        r.target_laps
                    } else {
                        r.events
                            .iter()
                            .filter(|e| e.gate == r.gates.len() && e.tick < expiry)
                            .count() as u32
                            + 1
                    };
                    r.target_laps == target && (target == 0 || r.lap_ticks.len() <= target as usize)
                } else if self.minutes.is_some() {
                    match self.final_lap_target {
                        None => r.target_laps == 0,
                        Some(target) => {
                            r.target_laps >= 1
                                && r.target_laps <= target
                                && r.lap_ticks.len() <= r.target_laps as usize
                                && (self.finish_order.is_empty()
                                    || r.complete()
                                    || r.target_laps == r.lap_ticks.len() as u32 + 1)
                                && (!self.finish_order.is_empty() || r.target_laps == target)
                        }
                    }
                } else {
                    (1 + u32::from(self.qualifying)..=fixed_lap_limit).contains(&r.target_laps)
                        && r.target_laps == self.racers[0].target_laps
                        && r.lap_ticks.len() <= r.target_laps as usize
                },
                "Invalid recorded laps"
            );
            ensure!(
                (2..=255).contains(&r.gates.len()) && r.next_gate < r.gates.len(),
                "Invalid recorded gates"
            );
            ensure!(
                r.gates
                    .iter()
                    .all(|g| g.a != g.b && g.a.iter().chain(&g.b).all(|x| x.is_finite())),
                "Invalid recorded gate geometry"
            );
            {
                let feedback = &r.checkpoint_feedback;
                ensure!(
                    feedback
                        .start
                        .iter()
                        .chain(&feedback.approach)
                        .all(|x| x.is_finite())
                        && feedback.margin.is_finite()
                        && feedback.margin > 0.
                        && feedback.margin <= 3.
                        && feedback.since.is_none_or(|tick| tick <= r.elapsed_ticks)
                        && feedback.gate.is_none_or(|gate| gate < r.gates.len())
                        && (!feedback.brief || feedback.since.is_some()),
                    "Invalid recorded checkpoint feedback"
                );
                ensure!(
                    r.penalties.is_sorted_by_key(|p| p.tick)
                        && r.penalties.iter().all(|p| {
                            p.tick >= r.start_tick
                                && p.tick <= r.elapsed_ticks
                                && p.lap as usize <= r.lap_ticks.len()
                        }),
                    "Invalid recorded missed-checkpoint penalties"
                );
                ensure!(
                    r.full_laps_only == (self.qualifying || r.reversed),
                    "Recorded lap eligibility differs from session rules"
                );
                ensure!(
                    !r.rolling || !(self.qualifying || self.individual_starts()),
                    "Recorded rolling start differs from session rules"
                );
            }
            ensure!(
                (self.individual_starts() || (r.started && r.start_tick == 0))
                    && (r.started
                        || (r.events.is_empty()
                            && r.lap_ticks.is_empty()
                            && r.lap_start == r.start_tick))
                    && (!r.started
                        || (r.start_tick <= r.elapsed_ticks && r.lap_start <= r.elapsed_ticks))
                    && (if r.prequalified {
                        r.elapsed_ticks
                            <= self
                                .minutes
                                .map_or(u64::from(r.target_laps) * RALLY_LAP_LIMIT_TICKS, |m| {
                                    u64::from(m) * 6000 + FINISH_TIMEOUT_TICKS
                                })
                    } else {
                        r.elapsed_ticks <= self.elapsed_ticks
                    })
                    && previous
                        .map_or_else(
                            || r.lap_ticks.iter().try_fold(0u64, |a, &b| a.checked_add(b)),
                            |p| Some(p.lap_sums[i])
                        )
                        .and_then(|sum| sum.checked_add(r.start_tick))
                        == Some(r.lap_start),
                "Invalid recorded race clock"
            );
            ensure!(
                (if self.qualifying && (r.prequalified || self.minutes.is_some() || self.complete())
                {
                    self.complete()
                } else {
                    r.complete()
                }) == seen.contains(&i),
                "Incomplete recorded finish order"
            );
            ensure!(
                r.events[previous.map_or(0, |p| p.gate_counts[i].min(r.events.len()))..]
                    .iter()
                    .all(|e| e.tick >= r.start_tick
                        && e.tick <= r.elapsed_ticks
                        && (1..=r.gates.len()).contains(&e.gate)
                        && e.completed_laps <= r.lap_ticks.len() as u32
                        && (0. ..=1.).contains(&e.crossing_fraction)),
                "Invalid recorded gate events"
            );
        }
        ensure!(
            self.events[previous.map_or(0, |p| p.events.min(self.events.len()))..]
                .iter()
                .all(|e| ids.contains(&e.player) && e.event.tick <= self.elapsed_ticks),
            "Invalid recorded race events"
        );
        Ok(())
    }
    pub fn new(
        track: &TrackView,
        laps: u32,
        initial: &crate::bridge::Frame,
        ids: Vec<String>,
    ) -> Result<Self> {
        ensure!(
            initial.count == ids.len() && (1..=crate::bridge::MAX_PLAYERS).contains(&ids.len()),
            "Race roster mismatch"
        );
        let racers = initial.cars[..initial.count]
            .iter()
            .enumerate()
            .map(|(i, s)| {
                Race::new(
                    track,
                    laps,
                    [s.values[0], s.values[2]],
                    initial.consumables[i].fuel_raw,
                )
            })
            .collect::<Result<Vec<_>>>()?;
        Ok(Self {
            rally: false,
            staggered_qualifying: false,
            session_ended: false,
            qualifying_finish_tick: None,
            winner_finish_tick: None,
            qualifying: false,
            qualifying_grid: Vec::new(),
            ids,
            racers,
            finish_order: Vec::new(),
            events: Vec::new(),
            elapsed_ticks: 0,
            minutes: None,
            final_lap_target: None,
            kilometer_distance: None,
            terminal_damage: None,
        })
    }
    pub fn new_kilometers(
        track: &TrackView,
        kilometers: u32,
        initial: &crate::bridge::Frame,
        ids: Vec<String>,
    ) -> Result<Self> {
        let lap_meters = track.lap_length_meters;
        let laps = reverserally_engine::assets::track::kilometer_laps(kilometers, lap_meters)?;
        let mut session = Self::new(track, laps, initial, ids)?;
        session.kilometer_distance = Some(KilometerDistance {
            kilometers,
            lap_meters,
        });
        Ok(session)
    }
    pub fn new_timed(
        track: &TrackView,
        minutes: u32,
        initial: &crate::bridge::Frame,
        ids: Vec<String>,
    ) -> Result<Self> {
        ensure!((1..=999).contains(&minutes), "Race minutes must be 1..999");
        let mut session = Self::new(track, 1, initial, ids)?;
        session.minutes = Some(minutes);
        for racer in &mut session.racers {
            racer.target_laps = 0;
        }
        Ok(session)
    }
    pub fn complete(&self) -> bool {
        self.session_ended || self.racers.iter().all(Race::ended)
    }
    #[cfg(any(feature = "graphics", feature = "wasm-spike", test))]
    pub fn end_qualifying(&mut self) -> Result<()> {
        ensure!(self.qualifying, "No qualifying session to end");
        self.session_ended |= !self.complete();
        self.finish_order = self.qualifying_order();
        Ok(())
    }
    #[cfg(any(feature = "graphics", feature = "wasm-spike", test))]
    pub fn end_session(&mut self) -> Result<()> {
        if self.qualifying {
            return self.end_qualifying();
        }
        self.session_ended |= !self.complete();
        for racer in &mut self.racers {
            if !racer.ended() {
                racer.dnf = true;
            }
        }
        Ok(())
    }
    pub fn new_qualifying(
        track: &TrackView,
        length: reverserally_engine::settings::QualifyingLength,
        staggered: bool,
        initial: &crate::bridge::Frame,
        ids: Vec<String>,
    ) -> Result<Self> {
        length.validate()?;
        let mut race = match length.distance {
            reverserally_engine::settings::QualifyingDistance::Laps => {
                Self::new(track, length.length + 1, initial, ids)?
            }
            reverserally_engine::settings::QualifyingDistance::Minutes => {
                Self::new_timed(track, length.length, initial, ids)?
            }
        };
        race.enable_qualifying();
        race.staggered_qualifying = staggered;
        if !staggered {
            for racer in &mut race.racers {
                // Flying starts have only a run-up before the first timed lap.
                // Record that finish crossing as the excluded opening lap.
                racer.next_gate = racer.gates.len() - 1;
            }
        }
        Ok(race)
    }
    /// Retire a car that reaches full damage or runs out of fuel.
    pub fn retire_on_terminal_damage(
        &mut self,
        settings: reverserally_engine::physics::world::Settings,
    ) {
        self.terminal_damage = settings.terminal_damage.then_some(settings);
    }
    /// Whether terminal damage retires a car with these consumables.
    fn retires(
        terminal_damage: Option<reverserally_engine::physics::world::Settings>,
        consumables: &reverserally_engine::session::observation::Consumables,
    ) -> bool {
        terminal_damage.is_some_and(|s| s.retires(consumables.fuel_raw, consumables.damage_raw))
    }
    /// Charge missed checkpoints with time instead of a trip back.
    pub fn penalise_missed_checkpoints(&mut self) {
        for racer in &mut self.racers {
            racer.penalise();
        }
    }
    /// The field starts from a rolling queue.
    pub fn roll(&mut self) {
        for racer in &mut self.racers {
            racer.roll();
        }
    }
    pub fn enable_qualifying(&mut self) {
        self.qualifying = true;
        for racer in &mut self.racers {
            racer.full_laps_only = true;
        }
    }
    pub fn qualifying_order(&self) -> Vec<usize> {
        let mut order: Vec<_> = if self.qualifying_grid.is_empty() {
            (0..self.racers.len()).collect()
        } else {
            self.qualifying_grid.clone()
        };
        order.sort_by_key(|&i| self.racers[i].best_lap().unwrap_or(u64::MAX));
        order
    }
    #[cfg(any(feature = "graphics", test))]
    pub fn reset(&mut self) {
        self.session_ended = false;
        let individual_starts = self.individual_starts();
        for race in &mut self.racers {
            if race.prequalified {
                continue;
            }
            let start = race.start_tick;
            race.reset();
            if self.qualifying && !self.staggered_qualifying {
                race.next_gate = race.gates.len() - 1;
            }
            if individual_starts {
                race.schedule_stage_start(start);
            }
        }
        self.finish_order.clear();
        self.qualifying_finish_tick = None;
        self.winner_finish_tick = None;
        self.events.clear();
        self.elapsed_ticks = 0;
        self.final_lap_target = None;
        if self.minutes.is_some() {
            for racer in self.racers.iter_mut().filter(|r| !r.prequalified) {
                racer.target_laps = 0;
            }
        }
        if self.qualifying && self.complete() {
            self.finish_order = self.qualifying_order();
        }
    }
    fn stage_order(&self, a: usize, b: usize) -> std::cmp::Ordering {
        let a_race = &self.racers[a];
        let b_race = &self.racers[b];
        (a_race.stage_ticks() + a_race.penalty_ticks())
            .cmp(&(b_race.stage_ticks() + b_race.penalty_ticks()))
            .then_with(|| {
                a_race
                    .events
                    .last()
                    .map_or(0., |e| e.crossing_fraction)
                    .total_cmp(&b_race.events.last().map_or(0., |e| e.crossing_fraction))
            })
            .then(a.cmp(&b))
    }

    fn observe_rally(
        &mut self,
        tick: u64,
        before: &crate::bridge::Frame,
        after: &crate::bridge::Frame,
    ) {
        let mut events = Vec::new();
        for (i, race) in self.racers.iter_mut().enumerate() {
            if race.ended() {
                continue;
            }
            let Some(released) = before.released_at[i] else {
                race.elapsed_ticks = tick;
                continue;
            };
            race.started = true;
            if race.events.is_empty() && race.lap_ticks.is_empty() {
                race.start_tick = released;
                race.lap_start = released;
            }
            if self.staggered_qualifying
                && let Some(minutes) = self.minutes
                && tick >= race.start_tick + u64::from(minutes) * 6000
                && race.target_laps == 0
            {
                race.target_laps = race.lap_ticks.len() as u32 + 1;
            }
            let count = race.events.len();
            let laps = race.lap_ticks.len();
            let a = before.cars[i].values;
            let b = after.cars[i].values;
            if after.ai_skills[i].is_some_and(|skill| skill > 100) {
                race.boost(tick);
            }
            race.observe(tick, [a[0], a[2]], [b[0], b[2]]);
            if race.lap_ticks.len() != laps
                || after.consumables[i].fuel_raw > before.consumables[i].fuel_raw
            {
                race.fuel_sample.available = after.consumables[i].fuel_raw;
            }
            events.extend(race.events[count..].iter().cloned().map(|event| (i, event)));
            if race.complete() {
                if !self.qualifying || self.minutes.is_none() {
                    self.finish_order.push(i);
                }
            } else if Self::retires(self.terminal_damage, &after.consumables[i]) {
                race.retire();
            } else if race.stage_ticks()
                >= self
                    .minutes
                    .map_or(u64::from(race.target_laps) * RALLY_LAP_LIMIT_TICKS, |m| {
                        u64::from(m) * 6000 + FINISH_TIMEOUT_TICKS
                    })
            {
                race.dnf = true;
            }
        }
        events.sort_by(|a, b| {
            a.1.crossing_fraction
                .total_cmp(&b.1.crossing_fraction)
                .then(a.0.cmp(&b.0))
        });
        self.events
            .extend(events.into_iter().map(|(i, event)| PlayerGateEvent {
                player: self.ids[i].clone(),
                event,
            }));
        let mut order = std::mem::take(&mut self.finish_order);
        if self.qualifying {
            if self.complete() {
                order = self.qualifying_order();
            }
        } else {
            order.sort_by(|&a, &b| self.stage_order(a, b));
        }
        self.finish_order = order;
    }

    pub fn observe(
        &mut self,
        tick: u64,
        before: &crate::bridge::Frame,
        after: &crate::bridge::Frame,
    ) {
        if self.complete() {
            return;
        }
        self.elapsed_ticks = tick;
        if self.individual_starts() {
            self.observe_rally(tick, before, after);
            return;
        }
        if self
            .minutes
            .is_some_and(|minutes| !self.qualifying && tick >= u64::from(minutes) * 6000)
            && self.final_lap_target.is_none()
        {
            let target = self.leader_laps() + 2;
            self.final_lap_target = Some(target);
            for racer in &mut self.racers {
                racer.target_laps = target;
            }
        }
        if self.qualifying
            && self.minutes.is_some_and(|m| tick >= u64::from(m) * 6000)
            && self.qualifying_finish_tick.is_none()
        {
            // Freeze each driver's current lap before observing this tick's crossings.
            self.qualifying_finish_tick = self.minutes.map(|m| u64::from(m) * 6000);
            for racer in self.racers.iter_mut().filter(|r| !r.prequalified) {
                racer.target_laps = racer.lap_ticks.len() as u32 + 1;
            }
        }
        let mut finished = Vec::new();
        let mut events = Vec::new();
        let mut arrivals = vec![None; self.racers.len()];
        if !self.qualifying && self.winner_finish_tick.is_none() {
            // Only cars on their final lap can win this tick. Observe them
            // first, so the rest know from which crossing the race is over.
            let contender =
                |r: &Race| r.target_laps > 0 && r.lap_ticks.len() + 1 >= r.target_laps as usize;
            let (contenders, others): (Vec<_>, Vec<_>) =
                (0..self.racers.len()).partition(|&i| contender(&self.racers[i]));
            for &i in &contenders {
                arrivals[i] =
                    self.observe_racer(i, tick, [before, after], None, &mut finished, &mut events);
            }
            let chequer = finished
                .iter()
                .filter_map(|&i| arrivals[i])
                .min_by(f64::total_cmp);
            for &i in &others {
                arrivals[i] = self.observe_racer(
                    i,
                    tick,
                    [before, after],
                    chequer,
                    &mut finished,
                    &mut events,
                );
            }
            // A contender that missed a checkpoint and reached the line
            // after the winner finishes there, a lap down.
            if let Some(chequer) = chequer {
                for i in contenders {
                    let racer = &mut self.racers[i];
                    if !racer.ended() && arrivals[i].is_some_and(|at| at >= chequer) {
                        racer.flagged = true;
                        finished.push(i);
                    }
                }
            }
        } else {
            // After the winner, reaching the finish line always ends a race.
            let chequer = (!self.qualifying).then_some(f64::NEG_INFINITY);
            arrivals = (0..self.racers.len())
                .map(|i| {
                    self.observe_racer(
                        i,
                        tick,
                        [before, after],
                        chequer,
                        &mut finished,
                        &mut events,
                    )
                })
                .collect();
        }
        events.sort_by(|a, b| {
            a.1.crossing_fraction
                .total_cmp(&b.1.crossing_fraction)
                .then(a.0.cmp(&b.0))
        });
        self.events
            .extend(events.into_iter().map(|(i, event)| PlayerGateEvent {
                player: self.ids[i].clone(),
                event,
            }));
        let arrival = |i: usize| arrivals[i].unwrap_or(0.);
        finished.sort_by(|&a, &b| arrival(a).total_cmp(&arrival(b)).then(a.cmp(&b)));
        if !self.qualifying && self.finish_order.is_empty() && !finished.is_empty() {
            self.winner_finish_tick = Some(tick);
            if self.minutes.is_some() {
                // The others finish at their next crossing.
                for racer in &mut self.racers {
                    if racer.flagged || !racer.complete() {
                        racer.target_laps =
                            (racer.lap_ticks.len() as u32 + u32::from(!racer.complete())).max(1);
                    }
                }
            }
        }
        if !self.qualifying || self.minutes.is_none() {
            self.finish_order.extend(finished);
        }
        if self.qualifying
            && self.minutes.is_none()
            && self.qualifying_finish_tick.is_none()
            && !self.finish_order.is_empty()
        {
            self.qualifying_finish_tick = Some(tick);
        }
        if self.finish_time_remaining() == Some(0) {
            for racer in &mut self.racers {
                if !racer.ended() {
                    racer.dnf = true;
                }
            }
        }
        if self.qualifying {
            if self.complete() {
                self.finish_order = self.qualifying_order();
            }
            return;
        }
        if self.winner_finish_tick.is_some() {
            // Stable: ties keep the order the drivers reached the line, by
            // crossing fraction and then roster order within a tick. A
            // driver finishing a lap down has no finish event of that lap.
            self.finish_order.sort_by(|&a, &b| {
                self.racers[b]
                    .lap_ticks
                    .len()
                    .cmp(&self.racers[a].lap_ticks.len())
                    .then(
                        (self.racers[a].elapsed_ticks + self.racers[a].penalty_ticks())
                            .cmp(&(self.racers[b].elapsed_ticks + self.racers[b].penalty_ticks())),
                    )
            });
        }
    }

    /// Observe one driver's tick, noting a newly ended race in `finished`.
    /// Returns where the car reached the finish line; see
    /// [`Race::observe_until`] for `chequer`.
    fn observe_racer(
        &mut self,
        i: usize,
        tick: u64,
        [before, after]: [&crate::bridge::Frame; 2],
        chequer: Option<f64>,
        finished: &mut Vec<usize>,
        events: &mut Vec<(usize, GateEvent)>,
    ) -> Option<f64> {
        let race = &mut self.racers[i];
        if race.prequalified {
            return None;
        }
        if before.consumables[i].waiting {
            race.elapsed_ticks = tick;
            return None;
        }
        let was_complete = race.ended();
        let laps = race.lap_ticks.len();
        let count = race.events.len();
        let a = before.cars[i].values;
        let b = after.cars[i].values;
        if after.ai_skills[i].is_some_and(|skill| skill > 100) {
            race.boost(tick);
        }
        let arrival = race.observe_until(tick, [a[0], a[2]], [b[0], b[2]], chequer);
        if !was_complete
            && (race.lap_ticks.len() != laps
                || after.consumables[i].fuel_raw > before.consumables[i].fuel_raw)
        {
            race.fuel_sample.available = after.consumables[i].fuel_raw;
        }
        events.extend(race.events[count..].iter().cloned().map(|event| (i, event)));
        if !was_complete && race.complete() {
            finished.push(i);
        } else if !race.ended() && Self::retires(self.terminal_damage, &after.consumables[i]) {
            race.retire();
        }
        arrival
    }
}

#[cfg(any(feature = "graphics", feature = "wasm-spike", test))]
pub fn format_ticks(ticks: u64) -> String {
    format!(
        "{}:{:02}.{:02}",
        ticks / 6000,
        ticks / 100 % 60,
        ticks % 100
    )
}

/// A track view with these JSON fields over the defaults.
pub fn test_view(value: &Value) -> TrackView {
    let mut track = serde_json::to_value(TrackView::default()).unwrap();
    for (key, field) in value.as_object().unwrap() {
        track[key] = field.clone();
    }
    serde_json::from_value(track).unwrap()
}

#[cfg(test)]
mod tests {
    use super::test_view as view;
    use super::*;
    include!("race/rally_tests.rs");
    use serde_json::json;

    fn frame(count: usize) -> crate::bridge::Frame {
        use crate::bridge::{Consumables, Frame, State};
        let mut frame = Frame {
            weather: Default::default(),
            wheel_water: Default::default(),
            ai_skills: Default::default(),
            controllers: Default::default(),
            controller_ghosts: Default::default(),
            lapping: Default::default(),
            braking: Default::default(),
            cars: [State { values: [0.; 25] }; crate::bridge::MAX_PLAYERS],
            consumables: [Consumables::default(); crate::bridge::MAX_PLAYERS],
            servicing: [false; crate::bridge::MAX_PLAYERS],
            released_at: [Some(0); crate::bridge::MAX_PLAYERS],
            wave_countdown: None,
            source_tick: 0,
            count,
        };
        for car in &mut frame.cars {
            car.values[0] = 5.;
            car.values[2] = 1.;
        }
        frame
    }

    fn timed(count: usize) -> Session {
        Session::new_timed(
            &view(&json!({"world_size":1024,
            "checkpoints":[[0,10,10,10],[10,0,10,10],[0,2,10,2]]})),
            1,
            &frame(count),
            (0..count).map(|i| format!("driver{i}")).collect(),
        )
        .unwrap()
    }

    fn fixed(count: usize, laps: u32, kilometers: bool) -> Session {
        let track = json!({"world_size":1024, "lap_length_meters": 1000,
            "checkpoints":[[0,10,10,10],[10,0,10,10],[0,2,10,2]]});
        let ids = (0..count).map(|i| format!("driver{i}")).collect();
        if kilometers {
            Session::new_kilometers(&view(&track), 1, &frame(count), ids).unwrap()
        } else {
            Session::new(&view(&track), laps, &frame(count), ids).unwrap()
        }
    }

    #[test]
    fn lap_and_kilometer_races_flag_lapped_cars_once_and_freeze_results() {
        for kilometers in [false, true] {
            let mut session = fixed(2, 2, kilometers);
            session_lap(&mut session, 0, 100);
            session_lap(&mut session, 0, 200);
            assert_eq!(session.winner_finish_tick, Some(200));
            assert!(!session.complete());
            session_lap(&mut session, 1, 300);
            assert!(session.complete());
            assert!(session.racers[1].flagged);
            assert_eq!(session.racers[1].lap_ticks.len(), 1);
            session.validate(&session.ids).unwrap();
            let result = serde_json::to_value(&session).unwrap();
            session_lap(&mut session, 1, 400);
            assert_eq!(serde_json::to_value(&session).unwrap(), result);
            assert_eq!(session.ai_context(400)["finished"], json!([true, true]));
            session.reset();
            assert_eq!(session.winner_finish_tick, None);
            assert!(session.racers.iter().all(|r| !r.flagged && !r.dnf));
            session.validate(&session.ids).unwrap();
        }
    }

    #[test]
    fn finish_deadline_marks_dnf_but_accepts_a_crossing_on_the_last_tick() {
        for mode in 0..3 {
            let mut session = match mode {
                0 => fixed(3, 2, false),
                1 => fixed(3, 2, true),
                _ => timed(3),
            };
            let start = if mode == 2 { 6000 } else { 100 };
            session_lap(&mut session, 0, start);
            session_lap(&mut session, 0, start + 100);
            let deadline = start + 100 + FINISH_TIMEOUT_TICKS;
            let stationary = frame(3);
            session.observe(deadline - 1, &stationary, &stationary);
            assert!(!session.complete());
            assert!(session.racers.iter().all(|r| !r.dnf));
            let mut restored: Session =
                serde_json::from_value(serde_json::to_value(&session).unwrap()).unwrap();
            session_lap(&mut session, 1, deadline);
            session_lap(&mut restored, 1, deadline);
            assert!(session.complete());
            assert_eq!(session.finish_order, [0, 1]);
            assert!(session.racers[2].dnf);
            assert!(!session.racers[2].complete());
            assert_eq!(session.racers[2].elapsed_ticks, deadline);
            session.validate(&session.ids).unwrap();
            assert_eq!(
                serde_json::to_value(&session).unwrap(),
                serde_json::to_value(&restored).unwrap()
            );
            let mut invalid = session.clone();
            invalid.winner_finish_tick = Some(start + 101);
            assert!(invalid.validate(&invalid.ids).is_err());
            session.reset();
            assert!(!session.complete());
            assert!(session.racers.iter().all(|r| !r.dnf));
        }
    }

    #[test]
    fn lap_position_runs_round_the_checkpoint_centres_from_the_finish_line() {
        // A square lap of 400 units; the finish line is the last checkpoint.
        let track = json!({"world_size":1024,
            "checkpoints":[[100,-5,100,5],[95,100,105,100],[0,95,0,105],[-5,0,5,0]]});
        let ids = vec!["driver0".to_string()];
        let mut race = Session::new(&view(&track), 3, &frame(1), ids)
            .unwrap()
            .racers
            .remove(0);
        for (next, at, expected) in [
            (0, [50., 3.], 50.),
            // Short of the finish line, and past the next checkpoint.
            (0, [-10., 0.], -10.),
            (1, [100., 120.], 220.),
            (2, [50., 100.], 250.),
            (3, [0., 25.], 375.),
        ] {
            race.next_gate = next;
            assert_eq!(race.lap_position(at), (expected, 400.), "{next} {at:?}");
        }
    }

    #[test]
    fn fixed_race_same_tick_lapped_crossings_respect_winner_fraction() {
        let mut session = fixed(3, 2, false);
        session_lap(&mut session, 0, 100);
        for slot in 0..3 {
            session_gate(
                &mut session,
                slot,
                110 + slot as u64 * 2,
                [5., 9.],
                [5., 11.],
            );
            session_gate(
                &mut session,
                slot,
                111 + slot as u64 * 2,
                [11., 5.],
                [9., 5.],
            );
        }
        let before = frame(3);
        let mut after = before;
        after.cars[0].values[2] = 3.;
        after.cars[1].values[2] = 5.; // Before winner: must take one more crossing.
        after.cars[2].values[2] = 2.; // After winner: finishes immediately.
        session.observe(200, &before, &after);
        assert_eq!(session.finish_order, [0, 2]);
        assert!(!session.racers[1].complete());
        session_lap(&mut session, 1, 300);
        assert_eq!(session.finish_order, [0, 1, 2]);
        session.validate(&session.ids).unwrap();
    }

    /// The first checkpoint, then the finish line, without the second checkpoint.
    fn session_short_cut(session: &mut Session, slot: usize, tick: u64) {
        session_gate(session, slot, tick - 1, [5., 9.], [5., 11.]);
        session_gate(session, slot, tick, [5., 1.], [5., 3.]);
    }

    #[test]
    fn missing_a_checkpoint_after_the_winner_finishes_a_lap_down() {
        for mode in 0..3 {
            let mut session = match mode {
                0 => fixed(3, 2, false),
                1 => fixed(3, 2, true),
                _ => timed(3),
            };
            let start = if mode == 2 { 6000 } else { 100 };
            session_lap(&mut session, 0, start);
            session_lap(&mut session, 0, start + 100);
            assert_eq!(session.winner_finish_tick, Some(start + 100));
            session_lap(&mut session, 2, start + 150);
            assert!(session.racers[2].complete());
            session_short_cut(&mut session, 1, start + 200);
            assert!(session.complete(), "mode {mode}");
            assert!(session.racers[1].flagged && !session.racers[1].dnf);
            assert!(session.racers[1].lap_ticks.is_empty());
            assert_eq!(session.racers[1].elapsed_ticks, start + 200);
            assert_eq!(session.finish_order, [0, 2, 1]);
            session.validate(&session.ids).unwrap();
        }
    }

    #[test]
    fn crossing_after_the_winner_in_its_tick_ends_the_race_without_a_missed_checkpoint() {
        let mut session = fixed(4, 2, false);
        session_lap(&mut session, 0, 100);
        session_lap(&mut session, 2, 105);
        session_lap(&mut session, 3, 108);
        session_gate(&mut session, 0, 110, [5., 9.], [5., 11.]);
        session_gate(&mut session, 0, 111, [11., 5.], [9., 5.]);
        // Driver 3 is on the lead lap and driver 1 a lap down; both missed
        // the second checkpoint. Driver 2 missed it and crosses first.
        for slot in 1..4 {
            session_gate(&mut session, slot, 120 + slot as u64, [5., 9.], [5., 11.]);
        }
        let before = frame(4);
        let mut after = before;
        after.cars[0].values[2] = 3.; // The winner, at a half.
        after.cars[1].values[2] = 2.; // After the winner.
        after.cars[2].values[2] = 5.; // Before the winner: still racing.
        after.cars[3].values[2] = 2.5; // After the winner.
        session.observe(200, &before, &after);
        session.validate(&session.ids).unwrap();
        assert_eq!(session.finish_order, [0, 3, 1]);
        assert!(session.racers[3].flagged && session.racers[3].lap_ticks.len() == 1);
        assert!(session.racers[1].flagged && session.racers[1].lap_ticks.is_empty());
        assert!(!session.racers[2].ended());
        session_short_cut(&mut session, 2, 300);
        assert!(session.complete());
        assert_eq!(session.finish_order, [0, 3, 2, 1]);
        assert_eq!(session.racers[2].lap_ticks.len(), 1);
    }

    #[test]
    fn time_penalty_counts_the_last_lap_after_the_winner() {
        let mut session = fixed(2, 2, false);
        session.penalise_missed_checkpoints();
        session_lap(&mut session, 0, 100);
        session_lap(&mut session, 0, 200);
        session_short_cut(&mut session, 1, 300);
        assert!(session.complete());
        assert!(session.racers[1].flagged);
        assert_eq!(session.racers[1].lap_ticks.len(), 1);
        assert_eq!(session.racers[1].penalties.len(), 1);
        session.validate(&session.ids).unwrap();
    }

    #[test]
    fn a_first_checkpoint_on_the_finish_line_cannot_keep_a_lapped_car_racing() {
        // The first checkpoint lies on the finish line.
        let track = json!({"world_size":1024, "checkpoints":
            [[3,2,7,2],[0,10,10,10],[10,0,10,10],[0,2,10,2]]});
        let ids = (0..2).map(|i| format!("driver{i}")).collect();
        let mut session = Session::new(&view(&track), 3, &frame(2), ids).unwrap();
        for slot in 0..2 {
            session_gate(&mut session, slot, 10 + slot as u64, [5., 1.], [5., 3.]);
            assert_eq!(session.racers[slot].next_gate, 1);
        }
        session_lap(&mut session, 0, 100);
        session_lap(&mut session, 1, 150);
        assert_eq!(session.racers[1].lap_ticks.len(), 1);
        assert_eq!(session.racers[1].next_gate, 1); // The finish collected it.
        session_lap(&mut session, 0, 200);
        session_lap(&mut session, 0, 300);
        session_lap(&mut session, 1, 400);
        assert!(session.complete());
        let lapped = &session.racers[1];
        assert!(lapped.flagged);
        assert_eq!(lapped.lap_ticks.len(), 2);
        assert_eq!(lapped.next_gate, 0);
        assert_eq!(lapped.events.last().unwrap().gate, lapped.gate_count());
        assert_eq!(session.finish_order, [0, 1]);
    }

    #[test]
    fn unknown_session_observation_fields_are_rejected() {
        let mut document = serde_json::to_value(timed(2)).unwrap();
        document["unknown_option"] = json!(false);
        assert!(serde_json::from_value::<Session>(document).is_err());
    }

    #[test]
    fn kilometer_finish_target_reset_and_recorded_distance_validation() {
        let track = json!({"world_size":1024, "lap_length_meters":250,
            "checkpoints":[[0,10,10,10],[10,0,10,10],[0,2,10,2]]});
        let mut session = Session::new_kilometers(
            &view(&track),
            1,
            &frame(2),
            vec!["one".into(), "two".into()],
        )
        .unwrap();
        assert_eq!(session.target_laps, 5); // Exact 1 km still needs the next lap.
        assert_eq!(session.distance_label(), "1 km / 5 laps");
        for lap in 1..=4 {
            session_lap(&mut session, 0, lap * 10);
        }
        assert!(session.finish_order.is_empty());
        session_lap(&mut session, 0, 50);
        assert_eq!(session.finish_order, [0]);
        assert!(!session.complete());
        let mut restored: Session =
            serde_json::from_value(serde_json::to_value(&session).unwrap()).unwrap();
        for lap in 1..=5 {
            session_lap(&mut restored, 1, 50 + lap * 10);
        }
        assert!(restored.complete());
        restored.reset();
        assert_eq!(restored.target_laps, 5);
        assert_eq!(restored.kilometer_distance.as_ref().unwrap().kilometers, 1);
        restored.validate(&restored.ids).unwrap();
        let mut bad = restored.clone();
        bad.kilometer_distance.as_mut().unwrap().lap_meters = 1000;
        assert!(bad.validate(&bad.ids).is_err());
        let mut bad = restored.clone();
        bad.minutes = Some(1);
        assert!(bad.validate(&bad.ids).is_err());
        let mut bad = restored.clone();
        bad.racers.clear();
        assert!(bad.validate(&bad.ids).is_err());
        let mut zero = track.clone();
        zero["lap_length_meters"] = json!(0);
        assert!(Session::new_kilometers(&view(&zero), 1, &frame(1), vec!["one".into()]).is_err());
        let long =
            Session::new_kilometers(&view(&track), 999, &frame(1), vec!["one".into()]).unwrap();
        assert_eq!(long.target_laps, 3997);
        long.validate(&long.ids).unwrap();
    }

    fn session_gate(session: &mut Session, slot: usize, tick: u64, before: Point, after: Point) {
        let mut a = frame(session.ids.len());
        let mut b = a;
        a.cars[slot].values[0] = before[0];
        a.cars[slot].values[2] = before[1];
        b.cars[slot].values[0] = after[0];
        b.cars[slot].values[2] = after[1];
        session.observe(tick, &a, &b);
        session.validate(&session.ids).unwrap();
    }

    fn session_lap(session: &mut Session, slot: usize, tick: u64) {
        session_gate(session, slot, tick - 2, [5., 9.], [5., 11.]);
        session_gate(session, slot, tick - 1, [11., 5.], [9., 5.]);
        session_gate(session, slot, tick, [5., 1.], [5., 3.]);
    }

    #[test]
    fn multiplayer_crossings_append_without_resending_the_full_grid_history() {
        use recording::NetworkSnapshot;
        use reverserally_engine::recording::{decode_typed, encode_typed, rewind::xor_patch};
        let mut race = fixed(24, 30, false);
        let capture = |race: &Session| {
            let bytes = encode_typed(&NetworkSnapshot::capture(race).unwrap()).unwrap();
            let decoded: NetworkSnapshot = decode_typed(&bytes).unwrap();
            let restored = decoded.restore(&race.ids).unwrap();
            assert_eq!(
                encode_typed(&restored).unwrap(),
                encode_typed(race).unwrap()
            );
            bytes
        };
        capture(&race);
        for lap in 0..29 {
            for slot in 0..24 {
                session_lap(&mut race, slot, lap * 100 + slot as u64 * 3 + 3);
            }
        }
        let before = capture(&race);
        assert_eq!(race.events.len(), 2088);
        session_gate(&mut race, 0, 2901, [5., 9.], [5., 11.]);
        let after = capture(&race);
        let patch = xor_patch(&before, &after).unwrap();
        assert!(
            patch.len() < 2048,
            "one crossing cost {} bytes",
            patch.len()
        );
        session_gate(&mut race, 0, 2902, [11., 5.], [9., 5.]);
        session_gate(&mut race, 0, 2903, [5., 1.], [5., 3.]);
        capture(&race);

        // A bad slot or a journal that disagrees with a driver's history
        // must never become guest authority.
        let mut invalid = serde_json::to_value(NetworkSnapshot::capture(&race).unwrap()).unwrap();
        invalid[1][0][0] = json!(24);
        let snapshot: NetworkSnapshot = serde_json::from_value(invalid).unwrap();
        assert!(snapshot.restore(&race.ids).is_err());
        race.racers[0].events.pop();
        assert!(
            NetworkSnapshot::capture(&race)
                .unwrap()
                .restore(&race.ids)
                .is_err()
        );
    }

    #[test]
    fn lead_a_lap_bonus_is_once_per_finisher_and_survives_recorded_history() {
        let mut race = fixed(3, 3, false);
        let mut points = reverserally_engine::settings::Points {
            lead_lap: 7,
            fastest_lap: 0,
            most_laps_led: 3,
            ..Default::default()
        };
        session_lap(&mut race, 0, 100);
        assert!(race.classification(&points, None)[0].laps_led > 0);
        assert_eq!(race.classification(&points, None)[0].lead_lap_points, 0);
        for (driver, tick) in [
            (1, 110),
            (2, 120),
            (1, 200),
            (0, 210),
            (2, 220),
            (0, 300),
            (1, 310),
            (2, 320),
        ] {
            session_lap(&mut race, driver, tick);
        }
        assert!(race.complete());
        assert_eq!(race.laps_led(), [2, 1, 0]);
        assert_eq!(
            race.classification(&points, None)[0].most_laps_led_points,
            3
        );
        assert!(race.classification(&points, None)[0].most_laps_led);

        let outcomes = race.classification(&points, None);
        assert_eq!(
            outcomes
                .iter()
                .map(|o| o.lead_lap_points)
                .collect::<Vec<_>>(),
            [7, 7, 0]
        );
        assert_eq!(
            outcomes.iter().map(|o| o.points).collect::<Vec<_>>(),
            [20, 13, 4]
        );
        let saved = Some(race.clone());
        let restored = recording::restore(
            recording::capture(&saved).unwrap(),
            None,
            &recording::history(&saved).unwrap(),
            &race.ids,
        )
        .unwrap()
        .unwrap();
        assert_eq!(json!(restored), json!(race));
        assert_eq!(restored.classification(&points, None), outcomes);
        points.positions.fill(100);
        points.fastest_lap = 100;
        points.lead_lap = 100;
        points.most_laps_led = 100;
        assert_eq!(race.classification(&points, None)[0].points, 400);
        points.most_laps_led = 0;
        assert_eq!(
            race.classification(&points, None)[0].most_laps_led_points,
            0
        );
        assert!(race.classification(&points, None)[0].most_laps_led);
        points.lead_lap = 0;
        assert_eq!(race.classification(&points, None)[0].lead_lap_points, 0);
        assert!(race.classification(&points, None)[0].laps_led > 0);
        points.lead_lap = 7;
        race.racers[0].dnf = true;
        race.finish_order.retain(|&driver| driver != 0);
        points.most_laps_led = 100;
        assert_eq!(race.classification(&points, None)[0].points, 0);
        assert!(
            race.classification(&points, None)
                .iter()
                .all(|o| !o.most_laps_led && o.most_laps_led_points == 0)
        );
        assert_eq!(race.classification(&points, None)[2].lead_lap_points, 0);
        race.qualifying = true;
        assert!(
            race.classification(&points, None)
                .iter()
                .all(|o| o.laps_led == 0 && o.points == 0)
        );
        race.qualifying = false;
        race.rally = true;
        assert!(
            race.classification(&points, None)
                .iter()
                .all(|o| o.laps_led == 0 && o.points == 0)
        );
        race.rally = false;
        race.reset();
        assert_eq!(race.laps_led(), [0; 3]);
    }

    #[test]
    fn pole_bonus_needs_a_finish_and_keeps_its_flag_when_disabled() {
        let mut race = fixed(3, 1, false);
        let mut points = reverserally_engine::settings::Points {
            positions: [0; 24],
            fastest_lap: 0,
            pole: 4,
            ..Default::default()
        };
        let pole = Some(2);
        session_lap(&mut race, 0, 100);
        session_lap(&mut race, 2, 110);
        // A finished pole-sitter waits for the race to complete.
        assert!(race.classification(&points, pole)[2].pole);
        assert_eq!(race.classification(&points, pole)[2].pole_points, 0);
        session_lap(&mut race, 1, 120);
        assert!(race.complete());
        let outcomes = race.classification(&points, pole);
        assert_eq!(
            outcomes
                .iter()
                .map(|o| (o.pole, o.pole_points, o.points))
                .collect::<Vec<_>>(),
            [(false, 0, 0), (false, 0, 0), (true, 4, 4)]
        );
        assert!(
            race.classification(&points, None)
                .iter()
                .all(|o| !o.pole && o.points == 0)
        );
        // Out-of-roster captures never match a driver.
        assert!(
            race.classification(&points, Some(3))
                .iter()
                .all(|o| !o.pole)
        );
        points.positions.fill(100);
        points.fastest_lap = 100;
        points.lead_lap = 100;
        points.most_laps_led = 100;
        points.pole = 100;
        assert_eq!(race.classification(&points, Some(0))[0].points, 500);
        points.pole = 0;
        let disabled = race.classification(&points, pole);
        assert!(disabled[2].pole);
        assert_eq!(disabled[2].pole_points, 0);
        points.pole = 4;
        race.racers[2].dnf = true;
        race.finish_order.retain(|&driver| driver != 2);
        let retired = race.classification(&points, pole);
        assert!(retired[2].pole);
        assert_eq!((retired[2].pole_points, retired[2].points), (0, 0));
        race.racers[2].dnf = false;
        race.finish_order.push(2);
        for (qualifying, rally) in [(true, false), (false, true)] {
            race.qualifying = qualifying;
            race.rally = rally;
            assert!(
                race.classification(&points, pole)
                    .iter()
                    .all(|o| !o.pole && o.pole_points == 0)
            );
        }
    }

    #[test]
    fn lead_a_lap_uses_crossing_fractions_and_roster_ties_instead_of_roster_iteration() {
        for tied in [false, true] {
            let mut race = fixed(3, 1, false);
            for driver in 0..3 {
                session_gate(&mut race, driver, 10, [5., 9.], [5., 11.]);
            }
            for driver in 0..3 {
                session_gate(&mut race, driver, 20, [11., 5.], [9., 5.]);
            }
            let before = frame(3);
            let mut after = before;
            for driver in 0..3 {
                after.cars[driver].values[2] = if !tied && driver == 2 { 5. } else { 3. };
            }
            race.observe(30, &before, &after);
            race.validate(&race.ids).unwrap();
            let winner = if tied { 0 } else { 2 };
            assert_eq!(race.finish_order[0], winner);
            assert_eq!(
                race.laps_led(),
                (0..3)
                    .map(|driver| u32::from(driver == winner))
                    .collect::<Vec<_>>()
            );
        }
    }

    #[test]
    fn most_laps_led_tie_uses_finishing_position_and_requires_a_led_lap() {
        let mut race = fixed(2, 4, false);
        let points = reverserally_engine::settings::Points {
            positions: [0; 24],
            fastest_lap: 0,
            lead_lap: 2,
            most_laps_led: 5,
            pole: 0,
        };
        assert!(
            race.classification(&points, None)
                .iter()
                .all(|o| !o.most_laps_led)
        );
        for (driver, tick) in [
            (0, 100),
            (1, 110),
            (1, 200),
            (0, 210),
            (0, 300),
            (1, 310),
            (1, 400),
            (0, 410),
        ] {
            session_lap(&mut race, driver, tick);
        }
        assert_eq!(race.finish_order, [1, 0]);
        assert_eq!(race.laps_led(), [2, 2]);
        let outcomes = race.classification(&points, None);
        assert_eq!(
            outcomes
                .iter()
                .map(|o| o.most_laps_led_points)
                .collect::<Vec<_>>(),
            [0, 5]
        );
        assert_eq!(
            outcomes.iter().map(|o| o.points).collect::<Vec<_>>(),
            [2, 7]
        );
        let saved = Some(race.clone());
        let restored = recording::restore(
            recording::capture(&saved).unwrap(),
            None,
            &recording::history(&saved).unwrap(),
            &race.ids,
        )
        .unwrap()
        .unwrap();
        assert_eq!(json!(restored), json!(race));
        assert_eq!(restored.classification(&points, None), outcomes);
        race.racers[1].dnf = true;
        race.finish_order.retain(|&driver| driver != 1);
        assert_eq!(
            race.classification(&points, None)[0].most_laps_led_points,
            5
        );
        assert_eq!(
            race.classification(&points, None)[1].most_laps_led_points,
            0
        );
        race.reset();
        race.end_session().unwrap();
        assert!(
            race.classification(&points, None)
                .iter()
                .all(|o| !o.most_laps_led && o.points == 0)
        );
    }

    #[test]
    fn long_twenty_four_car_recordings_keep_tick_snapshots_bounded_and_restore_history() {
        use reverserally_engine::recording::{encode_value, history::History};
        let mut race = Some(fixed(24, 999, false));
        let initial = recording::capture_stored(&race).unwrap();
        let size = encode_value(&initial).unwrap().len();
        let mut history =
            History::from_header(&json!({"race_history":recording::history(&race).unwrap()}))
                .unwrap();
        let mut viewed = recording::restore_stored(initial, None, &history, &history.ids).unwrap();
        let mut before_last = None;
        for lap in 0..16u64 {
            for slot in 0..24 {
                for (gate, (before, after)) in [
                    ([5., 9.], [5., 11.]),
                    ([11., 5.], [9., 5.]),
                    ([5., 1.], [5., 3.]),
                ]
                .into_iter()
                .enumerate()
                {
                    let tick = lap * 3200 + slot as u64 * 3 + gate as u64 + 1;
                    let mut a = frame(24);
                    let mut b = a;
                    a.cars[slot].values[0] = before[0];
                    a.cars[slot].values[2] = before[1];
                    b.cars[slot].values[0] = after[0];
                    b.cars[slot].values[2] = after[1];
                    if lap == 15 && slot == 23 && gate == 2 {
                        before_last = race.clone();
                    }
                    let live = race.as_mut().unwrap();
                    let count = live.events.len();
                    live.observe(tick, &a, &b);
                    history.append(&live.events[count..]).unwrap();
                    // A gap is a seek; the following idle tick exercises incremental validation.
                    let snapshot = recording::capture_stored(&race).unwrap();
                    assert_eq!(
                        reverserally_engine::recording::encode_typed(&stored::snapshot(&race))
                            .unwrap(),
                        encode_value(&snapshot).unwrap(),
                        "Typed race snapshots retain the canonical replay bytes"
                    );
                    assert_eq!(encode_value(&snapshot).unwrap().len(), size);
                    viewed = recording::restore_stored(snapshot, viewed, &history, &history.ids)
                        .unwrap();
                    if slot == 23 && gate == 2 {
                        assert_eq!(serde_json::to_value(&viewed).unwrap(), json!(&race));
                    }
                }
            }
        }
        assert_eq!(history.events.len(), 1152);
        let full = race;
        let last = vec![history.events.last().unwrap().clone()];
        history.undo(&last).unwrap();
        viewed = recording::restore_stored(
            recording::capture_stored(&before_last).unwrap(),
            viewed,
            &history,
            &history.ids,
        )
        .unwrap();
        assert_eq!(json!(&viewed), json!(&before_last));
        history.append(&last).unwrap();
        viewed = recording::restore_stored(
            recording::capture_stored(&full).unwrap(),
            viewed,
            &history,
            &history.ids,
        )
        .unwrap();
        assert_eq!(json!(&viewed), json!(&full));
        assert!(
            recording::restore_stored(
                recording::capture_stored(&full).unwrap(),
                None,
                &history,
                &["wrong".into()]
            )
            .is_err()
        );
        // Idle ticks reuse the existing vectors rather than copying historical evidence.
        let pointer = viewed.as_ref().unwrap().events.as_ptr();
        viewed = recording::restore_stored(
            recording::capture_stored(&full).unwrap(),
            viewed,
            &history,
            &history.ids,
        )
        .unwrap();
        assert_eq!(viewed.as_ref().unwrap().events.as_ptr(), pointer);
        // Missing evidence is rejected even when the compact world is intact.
        history.drivers[0].events.pop();
        assert!(
            recording::restore_stored(
                recording::capture_stored(&full).unwrap(),
                viewed,
                &history,
                &history.ids
            )
            .is_err()
        );
    }

    #[test]
    fn live_rewind_reuses_history_buffers_across_large_and_repeated_seeks() {
        let mut live = Some(fixed(24, 999, false));
        let mut snapshots = vec![live.clone()];
        for lap in 0..8 {
            for slot in 0..24 {
                session_lap(
                    live.as_mut().unwrap(),
                    slot,
                    lap * 1000 + slot as u64 * 3 + 100,
                );
            }
            snapshots.push(live.clone());
        }
        // The third driver was above skill 100 on two of its later laps.
        live.as_mut().unwrap().racers[2].boosts = vec![1200, 4200];
        let parked = live.clone();
        let mut selected = live;
        for racer in &selected.as_ref().unwrap().racers {
            racer.best_lap();
        }
        let pointers = |race: &Option<Session>| {
            let race = race.as_ref().unwrap();
            (
                race.events.as_ptr(),
                race.racers
                    .iter()
                    .map(|r| (r.lap_ticks.as_ptr(), r.events.as_ptr()))
                    .collect::<Vec<_>>(),
            )
        };
        let original = pointers(&selected);
        for index in [7, 1, 0, 8, 4, 4, 2, 7, 8] {
            let next = recording::restore_parked(
                recording::capture(&snapshots[index]).unwrap(),
                &mut selected,
                &parked,
            )
            .unwrap();
            selected = next;
            assert_eq!(json!(&selected), json!(&snapshots[index]));
            // Snapshots carry no boosts: the parked ones up to the seek remain.
            let racers = &selected.as_ref().unwrap().racers;
            let elapsed = selected.as_ref().unwrap().elapsed_ticks;
            assert_eq!(
                racers[2].boosts,
                [1200, 4200]
                    .into_iter()
                    .filter(|t| *t <= elapsed)
                    .collect::<Vec<_>>()
            );
            assert_eq!(
                racers[2].record_laps().count(),
                racers[2].lap_ticks.len().saturating_sub(1)
                    - racers[2]
                        .boosts
                        .iter()
                        .filter(|t| **t <= racers[2].lap_start)
                        .count()
            );
            assert!(racers[0].boosts.is_empty());
            for racer in &selected.as_ref().unwrap().racers {
                assert_eq!(racer.best_lap(), racer.lap_ticks.iter().copied().min());
                assert_eq!(
                    racer.best_lap_index(),
                    racer
                        .lap_ticks
                        .iter()
                        .enumerate()
                        .min_by_key(|(_, ticks)| *ticks)
                        .map(|(i, _)| i)
                );
            }
            assert_eq!(
                pointers(&selected),
                original,
                "Seek {index} must retain allocations"
            );
            selected
                .as_ref()
                .unwrap()
                .validate(&selected.as_ref().unwrap().ids)
                .unwrap();
        }
        let before = json!(&selected);
        let mut bad = recording::capture(&snapshots[2]).unwrap();
        bad["state"]["racers"][0]["lap_start"] = json!(1);
        assert!(recording::restore_parked(bad, &mut selected, &parked).is_err());
        assert_eq!(
            json!(&selected),
            before,
            "Rejected selections preserve the displayed race"
        );
        assert_eq!(pointers(&selected), original);
        for field in ["laps", "gates"] {
            let mut bad = recording::capture(&snapshots[2]).unwrap();
            bad[field][0] = json!(usize::MAX);
            assert!(recording::restore_parked(bad, &mut selected, &parked).is_err());
            assert_eq!(json!(&selected), before);
        }
        let mut bad = recording::capture(&snapshots[2]).unwrap();
        bad["state"]["racers"][0]["elapsed_ticks"] = json!(0);
        assert!(recording::restore_parked(bad, &mut selected, &parked).is_err());
        assert_eq!(json!(&selected), before);
        assert_eq!(json!(&parked), json!(&snapshots[8]));
    }

    #[test]
    fn flying_qualifying_counts_the_first_full_lap_after_the_run_up() {
        use reverserally_engine::settings::{QualifyingDistance, QualifyingLength};
        for reverse in [false, true] {
            for distance in [QualifyingDistance::Laps, QualifyingDistance::Minutes] {
                let track = json!({"world_size":1024,"reversed":reverse,
                    "checkpoints":[[0,10,10,10],[10,0,10,10],[0,2,10,2]]});
                let mut race = Session::new_qualifying(
                    &view(&track),
                    QualifyingLength {
                        distance,
                        length: 1,
                    },
                    false,
                    &frame(1),
                    vec!["a".into()],
                )
                .unwrap();
                for _ in 0..2 {
                    assert_eq!(race.next_gate, 2);
                    // Cross only the finish during the flying start's run-up.
                    let before = frame(1);
                    let mut after = before;
                    after.cars[0].values[2] = 3.;
                    race.observe(50, &before, &after);
                    assert_eq!(race.lap_ticks.to_vec(), vec![50]);
                    assert_eq!(race.best_lap(), None);
                    assert_eq!(race.next_gate, 0);
                    // Seeking/recording must retain the opening crossing.
                    let saved = Some(race);
                    let restored = recording::restore(
                        recording::capture(&saved).unwrap(),
                        None,
                        &recording::history(&saved).unwrap(),
                        &["a".into()],
                    )
                    .unwrap();
                    assert_eq!(json!(&restored), json!(&saved));
                    race = restored.unwrap();
                    session_lap(&mut race, 0, 150);
                    assert_eq!(race.best_lap(), Some(100));
                    assert_eq!(race.record_laps().collect::<Vec<_>>(), vec![(2, 100)]);
                    assert_eq!(race.complete(), distance == QualifyingDistance::Laps);
                    race.validate(&race.ids).unwrap();
                    race.reset();
                }
            }
        }
    }

    #[test]
    fn lap_qualifying_runs_an_opening_lap_plus_every_selected_full_lap() {
        use reverserally_engine::settings::{QualifyingDistance, QualifyingLength};
        for reverse in [false, true] {
            for selected in [1, 2, 999] {
                let mut grid = frame(1);
                if reverse {
                    grid.cars[0].values[2] = 3.;
                }
                let track = json!({"world_size":1024,"reversed":reverse,
                    "checkpoints":[[0,10,10,10],[10,0,10,10],[0,2,10,2]]});
                let mut qualifier = Session::new_qualifying(
                    &view(&track),
                    QualifyingLength {
                        distance: QualifyingDistance::Laps,
                        length: selected,
                    },
                    false,
                    &grid,
                    vec!["a".into()],
                )
                .unwrap();
                assert_eq!(qualifier.target_laps, selected + 1);
                qualifier.validate(&qualifier.ids).unwrap();
                session_lap(&mut qualifier, 0, 50);
                assert_eq!(qualifier.racers[0].best_lap(), None);
                assert!(!qualifier.complete());
                assert_eq!(qualifier.qualifying_finish_tick, None);
                let mut restored: Session = serde_json::from_value(json!(qualifier)).unwrap();
                for full_lap in 1..=selected {
                    session_lap(&mut restored, 0, 50 + u64::from(full_lap) * 100);
                    assert_eq!(restored.complete(), full_lap == selected);
                    if full_lap < selected {
                        assert_eq!(restored.qualifying_finish_tick, None);
                    }
                }
                assert_eq!(restored.racers[0].lap_ticks.len(), selected as usize + 1);
                assert_eq!(restored.racers[0].best_lap(), Some(100));
                assert_eq!(
                    restored.qualifying_finish_tick,
                    Some(50 + u64::from(selected) * 100)
                );
                restored.validate(&restored.ids).unwrap();
                restored.reset();
                assert_eq!(restored.target_laps, selected + 1);
                assert_eq!(restored.best_lap(), None);
                restored.validate(&restored.ids).unwrap();
            }
        }
    }

    #[test]
    fn qualifying_ranks_best_laps_instead_of_finish_order_and_awards_no_points() {
        let mut race = timed(2);
        race.enable_qualifying();
        race.minutes = None;
        for racer in &mut race.racers {
            racer.target_laps = 2;
        }
        session_lap(&mut race, 0, 100);
        session_lap(&mut race, 1, 150);
        session_lap(&mut race, 0, 200);
        assert_eq!(race.finish_order, [0]);
        assert!(!race.complete());
        session_lap(&mut race, 1, 210);
        assert!(race.complete());
        assert_eq!(race.finish_order, [1, 0]);
        assert_eq!(race.racers[1].best_lap(), Some(60));
        let points = reverserally_engine::settings::Points::default();
        assert_eq!(earned_points(&race, 1, &points), 0);
        assert_eq!(fastest_lap_bonus(&race, 1, &points), 0);
        let restored: Session =
            serde_json::from_value(serde_json::to_value(&race).unwrap()).unwrap();
        restored.validate(&restored.ids).unwrap();
        race.reset();
        race.validate(&race.ids).unwrap();
        assert!(race.qualifying);
        assert!(!race.complete());
    }

    #[test]
    fn ending_qualifying_preserves_times_and_fallback_order_without_advancing() {
        for minutes in [false, true] {
            let mut qualifier = if minutes {
                timed(4)
            } else {
                fixed(4, 3, false)
            };
            qualifier.enable_qualifying();
            qualifier.qualifying_grid = vec![3, 2, 1, 0];
            let mut no_times = qualifier.clone();
            no_times.end_qualifying().unwrap();
            no_times.validate(&no_times.ids).unwrap();
            assert!(no_times.complete());
            assert_eq!(no_times.finish_order, [3, 2, 1, 0]);
            assert_eq!(no_times.elapsed_ticks, 0);
            assert!(
                no_times
                    .racers
                    .iter()
                    .all(|r| !r.dnf && r.best_lap().is_none())
            );
            session_lap(&mut qualifier, 0, 100);
            session_lap(&mut qualifier, 2, 150);
            session_lap(&mut qualifier, 2, 250); // Equal best lap keeps fallback order.
            let before = serde_json::to_value(&qualifier.racers).unwrap();
            qualifier.end_qualifying().unwrap();
            qualifier.validate(&qualifier.ids).unwrap();
            assert!(qualifier.complete());
            assert_eq!(qualifier.elapsed_ticks, 250);
            assert_eq!(qualifier.finish_order, [2, 3, 1, 0]);
            assert_eq!(serde_json::to_value(&qualifier.racers).unwrap(), before);
            let value = serde_json::to_value(&qualifier).unwrap();
            let mut restored: Session = serde_json::from_value(value.clone()).unwrap();
            restored.validate(&restored.ids).unwrap();
            session_lap(&mut restored, 1, 300);
            assert_eq!(serde_json::to_value(&restored).unwrap(), value);
            restored.reset();
            restored.validate(&restored.ids).unwrap();
            assert!(!restored.session_ended);
            assert!(!restored.complete());
        }
        assert!(fixed(1, 3, false).end_qualifying().is_err());
    }

    #[test]
    fn ending_a_race_marks_only_unfinished_drivers_dnf_without_advancing() {
        for minutes in [false, true] {
            for finished in [false, true] {
                let mut race = if minutes {
                    timed(2)
                } else {
                    fixed(2, 1, false)
                };
                if finished {
                    // Timed races acquire their lap target after the time limit.
                    if minutes {
                        race.elapsed_ticks = 6000;
                        race.final_lap_target = Some(2);
                        for racer in &mut race.racers {
                            racer.target_laps = 2;
                        }
                        session_lap(&mut race, 0, 6100);
                        session_lap(&mut race, 0, 6200);
                    } else {
                        session_lap(&mut race, 0, 100);
                    }
                }
                let tick = race.elapsed_ticks;
                let finisher = serde_json::to_value(&race.racers[0]).unwrap();
                race.end_session().unwrap();
                race.validate(&race.ids).unwrap();
                assert!(race.complete());
                assert_eq!(race.elapsed_ticks, tick);
                assert!(race.racers[1].dnf);
                assert_eq!(race.racers[0].dnf, !finished);
                if finished {
                    assert_eq!(race.finish_order, [0]);
                    assert_eq!(serde_json::to_value(&race.racers[0]).unwrap(), finisher);
                } else {
                    assert!(race.finish_order.is_empty());
                }
                let mut restored: Session =
                    serde_json::from_value(serde_json::to_value(&race).unwrap()).unwrap();
                restored.validate(&restored.ids).unwrap();
                restored.reset();
                restored.validate(&restored.ids).unwrap();
                assert!(!restored.session_ended);
                assert!(!restored.complete());
            }
        }
    }

    #[test]
    fn lap_qualifying_deadline_starts_at_first_distance_finisher() {
        let mut session = fixed(4, 2, false);
        session.enable_qualifying();
        session_lap(&mut session, 0, 100);
        session_lap(&mut session, 1, 150);
        assert_eq!(session.finish_time_remaining(), None);
        session_lap(&mut session, 0, 200);
        assert_eq!(session.qualifying_finish_tick, Some(200));
        assert_eq!(session.finish_time_remaining(), Some(6000));
        // Qualifying still requires the configured distance, even for lapped cars.
        session_lap(&mut session, 2, 300);
        assert!(!session.racers[2].ended());
        assert_eq!(session.racers[2].target_laps, 2);
        let stationary = frame(4);
        session.observe(6197, &stationary, &stationary);
        assert!(!session.complete());
        let mut restored: Session =
            serde_json::from_value(serde_json::to_value(&session).unwrap()).unwrap();
        for qualifier in [&mut session, &mut restored] {
            // A finish crossing exactly at the deadline counts.
            session_lap(qualifier, 1, 6200);
            assert!(qualifier.complete());
            assert!(qualifier.racers[1].complete());
            assert!(qualifier.racers[2].dnf);
            assert!(qualifier.racers[3].dnf);
            assert_eq!(qualifier.finish_time_remaining(), Some(0));
            assert_eq!(qualifier.racers[2].best_lap(), None);
            assert_eq!(qualifier.finish_order, [0, 1, 2, 3]);
            let snapshot = serde_json::to_value(&qualifier).unwrap();
            session_lap(qualifier, 2, 6300);
            assert_eq!(serde_json::to_value(&qualifier).unwrap(), snapshot);
        }
        assert_eq!(
            serde_json::to_value(&session).unwrap(),
            serde_json::to_value(&restored).unwrap()
        );
        session.reset();
        session.validate(&session.ids).unwrap();
        assert_eq!(session.qualifying_finish_tick, None);
        assert!(session.racers.iter().all(|r| !r.ended()));
    }

    #[test]
    fn timed_qualifying_deadline_starts_at_expiry_without_waiting_for_a_finisher() {
        let mut session = timed(3);
        session.enable_qualifying();
        session_lap(&mut session, 0, 100);
        let stationary = frame(3);
        session.observe(6000, &stationary, &stationary);
        session.validate(&session.ids).unwrap();
        assert_eq!(session.qualifying_finish_tick, Some(6000));
        assert_eq!(session.finish_time_remaining(), Some(6000));
        session_lap(&mut session, 1, 9000);
        assert_eq!(session.finish_time_remaining(), Some(3000));
        session.observe(11999, &stationary, &stationary);
        session.validate(&session.ids).unwrap();
        assert!(!session.complete());
        session.observe(12000, &stationary, &stationary);
        session.validate(&session.ids).unwrap();
        assert!(session.complete());
        assert!(session.racers[0].dnf);
        assert!(session.racers[1].complete());
        assert!(session.racers[2].dnf);
        // Opening laps provide no qualifying time, even after classification.
        assert_eq!(session.finish_order, [0, 1, 2]);
        let mut invalid = session.clone();
        invalid.qualifying_finish_tick = Some(9000);
        assert!(invalid.validate(&invalid.ids).is_err());
        session.reset();
        session.validate(&session.ids).unwrap();
        assert_eq!(session.finish_time_remaining(), None);
    }

    #[test]
    fn timed_qualifying_finishes_each_current_lap_and_preserves_tied_grid() {
        let mut race = timed(4);
        race.enable_qualifying();
        race.qualifying_grid = vec![3, 2, 1, 0];
        session_lap(&mut race, 0, 100);
        session_lap(&mut race, 1, 150);
        session_lap(&mut race, 1, 250); // Equal best laps retain the fallback grid.
        let stationary = frame(4);
        race.observe(5999, &stationary, &stationary);
        race.validate(&race.ids).unwrap();
        assert!(!race.complete());
        assert!(race.finish_order.is_empty());
        assert_eq!(race.time_remaining(), Some(1));
        let mut restored: Session =
            serde_json::from_value(serde_json::to_value(&race).unwrap()).unwrap();
        for qualifier in [&mut race, &mut restored] {
            qualifier.observe(6000, &stationary, &stationary);
            qualifier.validate(&qualifier.ids).unwrap();
            assert!(!qualifier.complete());
            assert!(qualifier.finish_order.is_empty());
            assert_eq!(
                qualifier
                    .racers
                    .iter()
                    .map(|r| r.target_laps)
                    .collect::<Vec<_>>(),
                [2, 3, 1, 1]
            );
            session_lap(qualifier, 3, 6100);
            assert!(qualifier.racers[3].complete());
            assert!(!qualifier.complete());
            assert!(qualifier.finish_order.is_empty());
            session_lap(qualifier, 2, 6200);
            session_lap(qualifier, 0, 6300);
            session_lap(qualifier, 1, 6400);
            assert!(qualifier.complete());
            assert_eq!(qualifier.finish_order, [1, 0, 3, 2]);
            assert_eq!(qualifier.distance_label(), "1 min");
            assert_eq!(qualifier.final_lap_target, None);
            assert!(qualifier.racers.iter().all(Race::complete));
            let snapshot = serde_json::to_value(&qualifier).unwrap();
            qualifier.observe(6500, &stationary, &stationary);
            assert_eq!(serde_json::to_value(&qualifier).unwrap(), snapshot);
        }
        assert_eq!(
            serde_json::to_value(&race).unwrap(),
            serde_json::to_value(&restored).unwrap()
        );
        let mut bad = race.clone();
        bad.final_lap_target = Some(4);
        assert!(bad.validate(&bad.ids).is_err());
        let mut bad = race.clone();
        bad.finish_order.swap(0, 1);
        assert!(bad.validate(&bad.ids).is_err());
        race.reset();
        race.validate(&race.ids).unwrap();
        assert_eq!(race.time_remaining(), Some(6000));
        assert_eq!(race.qualifying_grid, [3, 2, 1, 0]);
    }

    #[test]
    fn timed_qualifying_expiry_crossing_finishes_current_lap_and_final_time_counts() {
        let mut session = timed(2);
        session.enable_qualifying();
        session_lap(&mut session, 0, 5000);
        session_lap(&mut session, 1, 5500);
        // Gates preceding the expiry crossing are still part of the current lap.
        session_lap(&mut session, 0, 6000);
        assert!(session.racers[0].complete());
        assert_eq!(session.racers[0].target_laps, 2);
        assert!(!session.complete());
        assert!(session.finish_order.is_empty());
        let mut restored: Session =
            serde_json::from_value(serde_json::to_value(&session).unwrap()).unwrap();
        restored.validate(&restored.ids).unwrap();
        // Driver 1's final lap is fastest, even though it finishes after expiry.
        for race in [&mut session, &mut restored] {
            session_lap(race, 1, 6100);
            assert!(race.complete());
            assert_eq!(race.finish_order, [1, 0]);
            assert_eq!(race.racers[1].best_lap(), Some(600));
        }
        assert_eq!(
            serde_json::to_value(&session).unwrap(),
            serde_json::to_value(&restored).unwrap()
        );
        let mut bad = restored;
        bad.racers[1].target_laps += 1;
        assert!(bad.validate(&bad.ids).is_err());
    }

    #[test]
    fn timed_race_uses_simulation_time_two_leader_laps_and_lapped_finish() {
        let mut session = timed(2);
        for tick in [100, 200, 300] {
            session_lap(&mut session, 0, tick);
        }
        for tick in [400, 500] {
            session_lap(&mut session, 1, tick);
        }
        assert!(!session.complete());
        assert_eq!(session.time_remaining(), Some(5500));
        let stationary = frame(2);
        session.observe(5999, &stationary, &stationary);
        assert_eq!(session.final_lap_target, None);
        // Repeated observation without a simulation tick cannot expire the timer.
        session.observe(5999, &stationary, &stationary);
        assert_eq!(session.time_remaining(), Some(1));
        session.observe(6000, &stationary, &stationary);
        assert_eq!(session.final_lap_target, Some(5));
        session.validate(&session.ids).unwrap();
        session_lap(&mut session, 0, 6100);
        assert!(session.finish_order.is_empty());
        // Save/restore during the extra laps preserves the shared target.
        let value = serde_json::to_value(&session).unwrap();
        let mut restored: Session = serde_json::from_value(value).unwrap();
        session_lap(&mut restored, 0, 6200);
        session_lap(&mut session, 0, 6200);
        assert_eq!(
            serde_json::to_value(&restored).unwrap(),
            serde_json::to_value(&session).unwrap()
        );
        assert_eq!(session.finish_order, [0]);
        assert_eq!(session.racers[1].target_laps, 3);
        session_lap(&mut session, 1, 6300);
        assert!(session.complete());
        assert_eq!(session.finish_order, [0, 1]);
        assert_eq!(session.racers[0].lap_ticks.len(), 5);
        assert_eq!(session.racers[1].lap_ticks.len(), 3);
        session.reset();
        assert_eq!(session.final_lap_target, None);
        assert_eq!(session.time_remaining(), Some(6000));
        assert!(
            session
                .racers
                .iter()
                .all(|r| r.target_laps == 0 && r.lap_ticks.is_empty())
        );
        session.validate(&session.ids).unwrap();
    }

    #[test]
    fn timed_target_follows_the_race_leader_after_an_overtake() {
        let mut session = timed(2);
        session_lap(&mut session, 0, 100);
        let stationary = frame(2);
        session.observe(6000, &stationary, &stationary);
        assert_eq!(session.final_lap_target, Some(3));
        session_lap(&mut session, 1, 6100);
        session_lap(&mut session, 1, 6200);
        assert!(session.finish_order.is_empty());
        session_lap(&mut session, 1, 6300);
        assert_eq!(session.finish_order, [1]);
        session_lap(&mut session, 0, 6400);
        assert!(session.complete());
        assert_eq!(session.finish_order, [1, 0]);
    }

    #[test]
    fn expiry_crossing_counts_as_first_extra_lap_and_same_tick_flag_respects_crossing_order() {
        let mut session = timed(3);
        session_lap(&mut session, 0, 6000);
        assert_eq!(session.final_lap_target, Some(2));
        assert_eq!(session.racers[0].lap_ticks.len(), 1);
        assert!(session.finish_order.is_empty());
        // Prepare all three drivers for the finish; the leader has one lap,
        // others zero. Driver 1 crosses before the winner; driver 2 after.
        for slot in 0..3 {
            session_gate(
                &mut session,
                slot,
                6010 + slot as u64 * 2,
                [5., 9.],
                [5., 11.],
            );
            session_gate(
                &mut session,
                slot,
                6011 + slot as u64 * 2,
                [11., 5.],
                [9., 5.],
            );
        }
        let before = frame(3);
        let mut after = before;
        after.cars[0].values[2] = 3.; // fraction .5
        after.cars[1].values[2] = 5.; // fraction .25
        after.cars[2].values[2] = 2.; // fraction 1
        session.observe(6100, &before, &after);
        assert_eq!(session.finish_order, [0, 2]);
        assert!(!session.racers[1].complete());
        assert_eq!(session.racers[1].target_laps, 2);
        session.validate(&session.ids).unwrap();
        session_lap(&mut session, 1, 6200);
        // More completed laps outrank a lapped driver who finished earlier.
        assert_eq!(session.finish_order, [0, 1, 2]);
        assert!(session.complete());
    }

    #[test]
    fn timed_replay_rejects_invalid_phase_target_and_roster_finish_state() {
        let session = timed(1);
        session.validate(&session.ids).unwrap();
        let mut bad = session.clone();
        bad.minutes = Some(0);
        assert!(bad.validate(&bad.ids).is_err());
        let mut bad = session.clone();
        bad.final_lap_target = Some(2);
        assert!(bad.validate(&bad.ids).is_err());
        let mut bad = session.clone();
        bad.racers[0].target_laps = 2;
        assert!(bad.validate(&bad.ids).is_err());
        let mut bad = session;
        bad.elapsed_ticks = 6000;
        assert!(bad.validate(&bad.ids).is_err());
    }

    #[test]
    fn roster_finish_order_keeps_other_cars_running_and_reset_clears_everyone() {
        use crate::bridge::{Consumables, Frame, State};
        let mut before = Frame {
            weather: Default::default(),
            wheel_water: Default::default(),
            ai_skills: Default::default(),
            controllers: Default::default(),
            controller_ghosts: Default::default(),
            lapping: Default::default(),
            braking: Default::default(),
            cars: [State { values: [0.; 25] }; crate::bridge::MAX_PLAYERS],
            consumables: [Consumables::default(); crate::bridge::MAX_PLAYERS],
            servicing: [false; crate::bridge::MAX_PLAYERS],
            released_at: [Some(0); crate::bridge::MAX_PLAYERS],
            wave_countdown: None,
            source_tick: 0,
            count: 3,
        };
        for car in &mut before.cars {
            car.values[0] = 5.;
            car.values[2] = 1.;
        }
        let mut after = before;
        after.cars[0].values[2] = 3.;
        after.cars[1].values[2] = 5.;
        let mut session = Session {
            rally: false,
            staggered_qualifying: false,
            session_ended: false,
            qualifying_finish_tick: None,
            winner_finish_tick: None,
            qualifying: false,
            qualifying_grid: Vec::new(),
            ids: vec!["one".into(), "two".into(), "three".into()],
            racers: vec![race(1); 3],
            finish_order: vec![],
            events: vec![],
            elapsed_ticks: 0,
            minutes: None,
            final_lap_target: None,
            kilometer_distance: None,
            terminal_damage: None,
        };
        for r in &mut session.racers {
            r.next_gate = 2;
        }
        session.observe(10, &before, &after);
        assert_eq!(session.finish_order, vec![1, 0]);
        assert!(!session.complete());
        let mut last = after;
        last.cars[2].values[2] = 3.;
        session.observe(20, &after, &last);
        assert!(session.complete());
        assert_eq!(session.finish_order, vec![1, 0, 2]);
        assert_eq!(session.racers[0].elapsed_ticks, 10);
        assert_eq!(session.racers[2].elapsed_ticks, 20);
        session.reset();
        assert!(
            !session.complete() && session.events.is_empty() && session.finish_order.is_empty()
        );
        assert!(session.racers.iter().all(|r| r.lap_ticks.is_empty()));
        // Exactly equal crossing fractions use stable roster order.
        for r in &mut session.racers {
            r.next_gate = 2;
        }
        let mut together = before;
        for c in &mut together.cars {
            c.values[2] = 3.;
        }
        session.observe(1, &before, &together);
        assert_eq!(session.finish_order, vec![0, 1, 2]);
    }

    #[test]
    fn terminal_damage_retires_a_car_as_a_pointless_dnf() {
        use crate::bridge::{Consumables, Frame, State};
        use reverserally_engine::physics::world::{Settings, TERMINAL_DAMAGE_RAW};
        let fresh = Consumables {
            fuel_raw: 1000,
            ..Default::default()
        };
        let mut before = Frame {
            weather: Default::default(),
            wheel_water: Default::default(),
            ai_skills: Default::default(),
            controllers: Default::default(),
            controller_ghosts: Default::default(),
            lapping: Default::default(),
            braking: Default::default(),
            cars: [State { values: [0.; 25] }; crate::bridge::MAX_PLAYERS],
            consumables: [fresh; crate::bridge::MAX_PLAYERS],
            servicing: [false; crate::bridge::MAX_PLAYERS],
            released_at: [Some(0); crate::bridge::MAX_PLAYERS],
            wave_countdown: None,
            source_tick: 0,
            count: 3,
        };
        for car in &mut before.cars {
            car.values[0] = 5.;
            car.values[2] = 1.;
        }
        let ids: Vec<String> = vec!["one".into(), "two".into(), "three".into()];
        let mut session = Session {
            rally: false,
            staggered_qualifying: false,
            session_ended: false,
            qualifying_finish_tick: None,
            winner_finish_tick: None,
            qualifying: false,
            qualifying_grid: Vec::new(),
            ids: ids.clone(),
            racers: vec![race(1); 3],
            finish_order: vec![],
            events: vec![],
            elapsed_ticks: 0,
            minutes: None,
            final_lap_target: None,
            kilometer_distance: None,
            terminal_damage: None,
        };
        for r in &mut session.racers {
            r.next_gate = 2;
        }
        let settings = Settings {
            fuel_use: 20,
            damage: 50,
            terminal_damage: true,
            ..Default::default()
        };
        // Off, full damage and an empty tank change nothing.
        let mut broken = session.clone();
        broken.retire_on_terminal_damage(Settings {
            terminal_damage: false,
            ..settings
        });
        assert!(broken.terminal_damage.is_none());
        session.retire_on_terminal_damage(settings);
        let mut after = before;
        // Driver one reaches full damage short of 100%, driver two's tank empties.
        after.consumables[0].damage_raw = TERMINAL_DAMAGE_RAW - 1;
        after.consumables[1].fuel_raw = 1;
        broken.observe(10, &before, &after);
        session.observe(10, &before, &after);
        assert!(session.racers.iter().all(|r| !r.ended()));
        before = after;
        after.consumables[0].damage_raw = TERMINAL_DAMAGE_RAW;
        after.consumables[1].fuel_raw = 0;
        let mut off = after;
        off.consumables[0].damage_raw = u16::MAX;
        broken.observe(20, &before, &off);
        assert!(broken.racers.iter().all(|r| !r.ended()));
        session.observe(20, &before, &after);
        assert!(session.racers[..2].iter().all(|r| r.retired && r.dnf));
        assert!(!session.racers[2].ended() && !session.complete());
        session.validate(&ids).unwrap();
        // A retired car stays retired, and the race ends with the last runner.
        before = after;
        after.consumables[0].damage_raw = 0;
        after.consumables[1].fuel_raw = 1000;
        after.cars[2].values[2] = 3.;
        session.observe(30, &before, &after);
        assert!(session.complete());
        assert_eq!(session.finish_order, [2]);
        assert!(session.racers[..2].iter().all(|r| r.retired && r.dnf));
        session.validate(&ids).unwrap();
        let points = reverserally_engine::settings::Points {
            fastest_lap: 1,
            lead_lap: 1,
            most_laps_led: 1,
            pole: 1,
            ..Default::default()
        };
        let classification = session.classification(&points, Some(0));
        for retired in &classification[..2] {
            assert_eq!(
                (retired.position, retired.status.as_str(), retired.points),
                (None, "dnf", 0)
            );
        }
        assert!(classification[2].points > 0);
        // Replays keep the retirement, which validates without the rule.
        let stored = stored::snapshot(&Some(session.clone())).unwrap();
        let json = serde_json::to_value(&stored).unwrap();
        assert_eq!(json["session"]["racers"][0]["retired"], true);
        assert!(json["session"]["racers"][2].get("retired").is_none());
        let restored: stored::Snapshot = serde_json::from_value(json).unwrap();
        let restored = restored.restore().state;
        assert!(restored.racers[..2].iter().all(|r| r.retired && r.dnf));
        assert!(restored.terminal_damage.is_none());
        // A retirement without a DNF, or a DNF without a reason, is refused.
        let mut bad = session.clone();
        bad.racers[0].dnf = false;
        assert!(bad.validate(&ids).is_err());
        let mut bad = session;
        bad.racers[0].retired = false;
        assert!(bad.validate(&ids).is_err());
    }

    fn race(laps: u32) -> Race {
        Race::new(
            &view(&json!({"world_size":1024,
            "checkpoints":[[0,10,10,10],[10,0,10,10],[0,2,10,2]]})),
            laps,
            [5., 1.],
            0,
        )
        .unwrap()
    }

    #[test]
    fn reverse_opening_lap_counts_but_only_full_laps_can_be_best() {
        for reverse in [false, true] {
            let mut r = Race::new(
                &view(&json!({"world_size":1024,"reversed":reverse,
                    "checkpoints":[[0,10,10,10],[10,0,10,10],[0,2,10,2]]})),
                2,
                [5., if reverse { 3. } else { 1. }],
                0,
            )
            .unwrap();
            lap(&mut r, 0);
            assert_eq!(r.lap_ticks, [300]);
            assert!(!r.complete());
            assert_eq!(r.best_lap(), if reverse { None } else { Some(300) });
            assert_eq!(r.record_laps().min_by_key(|&(_, ticks)| ticks), None);
            let mut restored: Race =
                serde_json::from_value(serde_json::to_value(&r).unwrap()).unwrap();
            lap(&mut restored, 500);
            assert_eq!(restored.lap_ticks, [300, 500]);
            assert!(restored.complete());
            assert_eq!(restored.elapsed_ticks, 800);
            assert_eq!(restored.best_lap(), Some(if reverse { 500 } else { 300 }));
            assert_eq!(
                restored.record_laps().min_by_key(|&(_, ticks)| ticks),
                Some((2, 500))
            );
            restored.reset();
            lap(&mut restored, 0);
            assert_eq!(restored.best_lap(), if reverse { None } else { Some(300) });
            assert_eq!(restored.record_laps().min_by_key(|&(_, ticks)| ticks), None);
        }
    }

    #[test]
    fn reverse_fastest_lap_points_and_qualifying_use_only_full_laps() {
        for qualifying in [false, true] {
            for reverse in [false, true] {
                let mut grid = frame(2);
                if reverse {
                    for car in &mut grid.cars {
                        car.values[2] = 3.;
                    }
                }
                let track = json!({"world_size":1024,"reversed":reverse,
                    "checkpoints":[[0,10,10,10],[10,0,10,10],[0,2,10,2]]});
                let mut s =
                    Session::new(&view(&track), 2, &grid, vec!["a".into(), "b".into()]).unwrap();
                if qualifying {
                    s.enable_qualifying();
                }
                session_lap(&mut s, 0, 100);
                session_lap(&mut s, 1, 150);
                if reverse || qualifying {
                    assert!(s.racers.iter().all(|r| r.best_lap().is_none()));
                }
                session_lap(&mut s, 1, 350);
                session_lap(&mut s, 0, 400);
                assert!(s.complete());
                assert_eq!(s.racers[0].lap_ticks, [100, 300]);
                assert_eq!(s.racers[1].lap_ticks, [150, 200]);
                let points = reverserally_engine::settings::Points::default();
                let fastest = usize::from(reverse || qualifying);
                if qualifying {
                    assert_eq!(s.qualifying_order()[0], fastest);
                } else {
                    assert_eq!(fastest_lap_bonus(&s, fastest, &points), points.fastest_lap);
                    assert_eq!(fastest_lap_bonus(&s, 1 - fastest, &points), 0);
                }
            }
        }
        let mut grid = frame(1);
        grid.cars[0].values[2] = 3.;
        let track = json!({"world_size":1024,"reversed":true,
            "checkpoints":[[0,10,10,10],[10,0,10,10],[0,2,10,2]]});
        let mut single = Session::new(&view(&track), 1, &grid, vec!["a".into()]).unwrap();
        session_lap(&mut single, 0, 100);
        assert!(single.complete());
        assert_eq!(single.racers[0].best_lap(), None);
        assert_eq!(fastest_lap_bonus(&single, 0, &Default::default()), 0);
    }

    #[test]
    fn waiting_wave_cannot_score_and_first_lap_includes_its_delay() {
        use crate::bridge::{Consumables, Frame, State};
        let mut before = Frame {
            weather: Default::default(),
            wheel_water: Default::default(),
            ai_skills: Default::default(),
            controllers: Default::default(),
            controller_ghosts: Default::default(),
            lapping: Default::default(),
            braking: Default::default(),
            cars: [State { values: [0.; 25] }; crate::bridge::MAX_PLAYERS],
            consumables: [Consumables::default(); crate::bridge::MAX_PLAYERS],
            servicing: [false; crate::bridge::MAX_PLAYERS],
            released_at: [Some(0); crate::bridge::MAX_PLAYERS],
            wave_countdown: None,
            source_tick: 0,
            count: 1,
        };
        before.cars[0].values[0] = 5.;
        before.cars[0].values[2] = 1.;
        before.consumables[0].waiting = true;
        let mut after = before;
        after.cars[0].values[2] = 3.;
        after.consumables[0].waiting = false;
        let mut session = Session {
            rally: false,
            staggered_qualifying: false,
            ids: vec!["Player".into()],
            racers: vec![race(1)],
            finish_order: vec![],
            events: vec![],
            elapsed_ticks: 0,
            minutes: None,
            final_lap_target: None,
            kilometer_distance: None,
            qualifying: false,
            qualifying_grid: Vec::new(),
            session_ended: false,
            qualifying_finish_tick: None,
            winner_finish_tick: None,
            terminal_damage: None,
        };
        session.racers[0].next_gate = 2;
        session.observe(300, &before, &after);
        assert!(session.events.is_empty() && session.finish_order.is_empty());
        assert_eq!(session.racers[0].elapsed_ticks, 300);
        before.consumables[0].waiting = false;
        session.observe(600, &before, &after);
        assert_eq!(session.racers[0].lap_ticks, [600]);
        assert_eq!(session.finish_order, [0]);
        session.validate(&session.ids).unwrap();
    }

    fn lap(race: &mut Race, start: u64) {
        race.observe(start + 10, [5., 1.], [5., 3.]); // grid/finish, ignored
        race.observe(start + 100, [5., 9.], [5., 11.]);
        race.observe(start + 200, [11., 5.], [9., 5.]);
        race.observe(start + 300, [5., 1.], [5., 3.]);
    }

    #[test]
    fn laps_driven_above_skill_100_set_no_record_and_follow_rewind() {
        let mut r = race(6);
        lap(&mut r, 0);
        lap(&mut r, 300);
        // Above 100 for part of the third lap: only its first tick is kept.
        r.boost(650);
        r.boost(700);
        lap(&mut r, 600);
        lap(&mut r, 900);
        // A boost on the crossing tick belongs to the lap that ends there.
        r.boost(1500);
        lap(&mut r, 1200);
        assert_eq!(r.boosts, [650, 1500]);
        let records = |r: &Race| r.record_laps().map(|(lap, _)| lap).collect::<Vec<_>>();
        assert_eq!(records(&r), [2, 4]);
        lap(&mut r, 1500);
        assert_eq!(records(&r), [2, 4, 6]);
        // Rewinding to before the boost and driving the lap again clears it;
        // rewinding to after it keeps the lap ineligible.
        let mut after = r.clone();
        after.truncate_observations(700);
        assert_eq!(after.boosts, [650]);
        lap(&mut after, 600);
        assert_eq!(records(&after), [2]);
        r.truncate_observations(640);
        assert!(r.boosts.is_empty());
        lap(&mut r, 600);
        assert_eq!(records(&r), [2, 3]);
        r.boost(950);
        r.reset();
        assert!(r.boosts.is_empty());
    }

    #[test]
    fn three_laps_finish_exactly_once_and_reset() {
        let mut r = race(3);
        for n in 0..3 {
            lap(&mut r, n * 300);
            assert_eq!(r.lap_ticks.len(), n as usize + 1);
            assert_eq!(r.complete(), n == 2);
        }
        assert_eq!(r.lap_ticks, [300, 300, 300]);
        assert_eq!(r.best_lap(), Some(300));
        assert_eq!(r.events.len(), 9);
        lap(&mut r, 900);
        assert_eq!(r.elapsed_ticks, 900);
        r.reset();
        assert!(!r.complete());
        assert_eq!(r.next_gate, 0);
        assert!(r.events.is_empty());
        assert_eq!(r.best_lap(), None);
    }

    #[test]
    fn skipped_gates_and_finish_bouncing_require_every_checkpoint_again() {
        let mut r = race(2);
        r.observe(1, [11., 5.], [9., 5.]);
        r.observe(2, [5., 1.], [5., 3.]);
        assert_eq!(r.next_gate, 0);
        r.observe(3, [5., 9.], [5., 11.]);
        r.observe(4, [5., 1.], [5., 3.]);
        assert!(r.lap_ticks.is_empty());
        r.observe(5, [11., 5.], [9., 5.]);
        r.observe(6, [5., 3.], [5., 1.]); // backwards finish
        assert_eq!(r.lap_ticks, [6]);
        r.observe(7, [5., 1.], [5., 3.]);
        assert_eq!(r.lap_ticks, [6]);
    }

    #[test]
    fn a_first_checkpoint_over_the_finish_line_counts_every_lap() {
        // The finish is at z=2 and the grid behind it. Checkpoint 1 lies on
        // it, or within GR1's one world unit before or after it, so the car
        // crosses them in the same tick or in either order.
        for first in [2., 1.5, 2.5] {
            for penalise in [false, true] {
                let mut r = Race::new(
                    &view(&json!({"world_size":1024,
                        "checkpoints":[[0,first,10,first],[0,10,10,10],[0,2,10,2]]})),
                    3,
                    [5., 1.],
                    0,
                )
                .unwrap();
                if penalise {
                    r.penalise();
                }
                let finish = |r: &mut Race, tick: u64| {
                    r.observe(tick, [5., 1.], [5., 1.75]);
                    r.observe(tick + 1, [5., 1.75], [5., 2.25]);
                    r.observe(tick + 2, [5., 2.25], [5., 3.]);
                };
                for n in 0..3 {
                    finish(&mut r, n * 300 + 10);
                    r.observe(n * 300 + 100, [5., 9.], [5., 11.]);
                }
                finish(&mut r, 910);
                let case = format!("checkpoint 1 at z={first}, penalise {penalise}");
                assert_eq!(r.lap_ticks, [311, 300, 300], "{case}");
                assert!(r.complete(), "{case}");
                assert_eq!(r.checkpoint_feedback.count, 0, "{case}");
                assert!(r.penalties.is_empty(), "{case}");
                assert_eq!(
                    r.events.iter().map(|e| e.gate).collect::<Vec<_>>(),
                    [1, 2, 3, 1, 2, 3, 1, 2, 3],
                    "{case}"
                );
            }
        }
    }

    #[test]
    fn a_first_checkpoint_beyond_reach_of_the_finish_line_is_still_required() {
        // Two world units after the finish: the car must drive through it.
        let mut r = Race::new(
            &view(&json!({"world_size":1024,
                "checkpoints":[[0,4,10,4],[0,10,10,10],[0,2,10,2]]})),
            2,
            [5., 1.],
            0,
        )
        .unwrap();
        r.observe(10, [5., 1.], [5., 3.]);
        r.observe(20, [5., 3.], [5., 5.]);
        r.observe(100, [5., 9.], [5., 11.]);
        r.observe(310, [5., 1.], [5., 3.]);
        assert_eq!(r.lap_ticks, [310]);
        assert_eq!(r.next_gate, 0);
        // Reversing over the finish after collecting the first checkpoint
        // still means a missed lap.
        r.observe(320, [5., 3.], [5., 5.]);
        r.observe(330, [5., 5.], [5., 1.]);
        assert_eq!(r.next_gate, 1);
        assert!(r.checkpoint_warning().is_some());
    }

    #[test]
    fn finish_direction_endpoint_order_and_grid_side_do_not_affect_scoring() {
        for reverse in [false, true] {
            for endpoints in [[0, 2, 10, 2], [10, 2, 0, 2]] {
                for grid_z in [1., 2., 3.] {
                    for (before, after) in [([5., 1.], [5., 3.]), ([5., 3.], [5., 1.])] {
                        let track = json!({"world_size":1024,"reversed":reverse,
                            "checkpoints":[[0,10,10,10],[10,0,10,10],endpoints]});
                        let mut r = Race::new(&view(&track), 2, [5., grid_z], 0).unwrap();
                        r.observe(1, [5., 9.], [5., 11.]);
                        r.observe(2, [11., 5.], [9., 5.]);
                        r.observe(3, before, after);
                        assert_eq!(r.lap_ticks, [3]);
                        assert_eq!(r.best_lap(), (!reverse).then_some(3));
                        r.observe(4, after, before);
                        assert_eq!(r.lap_ticks, [3]);
                        r.observe(5, [5., 11.], [5., 9.]);
                        r.observe(6, [9., 5.], [11., 5.]);
                        r.observe(7, after, before);
                        assert_eq!(r.lap_ticks, [3, 4]);
                        assert!(r.complete());
                    }
                }
            }
        }
    }

    fn feedback_race() -> Race {
        Race::new(
            &view(&json!({"world_size":1024,
            "checkpoints":[[0,10,10,10],[0,20,10,20],[0,5,10,5]]})),
            2,
            [5., 6.],
            0,
        )
        .unwrap()
    }

    #[test]
    fn a_miss_warns_only_at_the_next_checkpoint_until_the_car_goes_back() {
        let mut r = feedback_race();
        // Passing just beyond the end of a checkpoint no longer warns ahead.
        r.observe(1, [11., 9.], [11., 11.]);
        assert!(r.checkpoint_warning().is_none());
        r.observe(2, [5., 19.], [5., 21.]);
        assert_eq!(
            r.checkpoint_warning(),
            Some(([0., 10.], [10., 10.], 2, false))
        );
        assert_eq!(r.checkpoint_feedback.count, 1);
        assert_eq!(r.next_gate, 0);
        assert!(r.events.is_empty() && r.penalties.is_empty());
        // The cue stays however long the car takes to come back.
        r.observe(500, [5., 19.], [5., 19.]);
        assert!(r.checkpoint_warning().is_some());
        r.observe(501, [5., 9.], [5., 11.]);
        assert!(r.checkpoint_warning().is_none());
        assert_eq!(r.next_gate, 1);
        r.observe(502, [11., 19.], [11., 21.]);
        assert!(r.checkpoint_warning().is_none());
        r.observe(503, [5., 6.], [5., 4.]);
        assert!(r.checkpoint_warning().is_some());
        assert_eq!(r.checkpoint_feedback.count, 2);
        r.reset();
        assert!(r.checkpoint_warning().is_none());
        assert_eq!(r.checkpoint_feedback.count, 0);
    }

    #[test]
    fn time_penalties_flash_the_missed_checkpoint_and_continue_the_lap() {
        let mut r = feedback_race();
        r.penalise();
        r.observe(2, [5., 19.], [5., 21.]);
        assert_eq!(r.penalties, [Penalty { tick: 2, lap: 0 }]);
        assert_eq!(r.next_gate, 2);
        assert_eq!(r.events.iter().map(|e| e.gate).collect::<Vec<_>>(), [2]);
        assert_eq!(
            r.checkpoint_warning(),
            Some(([0., 10.], [10., 10.], 2, true))
        );
        assert_eq!(r.checkpoint_feedback.count, 1);
        r.observe(2 + PENALTY_FLASH_TICKS - 1, [5., 21.], [5., 21.]);
        assert!(r.checkpoint_warning().is_some());
        r.observe(2 + PENALTY_FLASH_TICKS, [5., 21.], [5., 21.]);
        assert!(r.checkpoint_warning().is_none());
        // The lap in progress is penalised before it completes.
        assert!(r.penalised(0));
        r.observe(200, [5., 6.], [5., 4.]);
        assert_eq!(r.lap_ticks, [200]);
        assert!(r.penalised(0));
        assert!(!r.penalised(1));
        // The penalised lap is no best lap and no record.
        assert_eq!(r.best_lap(), None);
        assert_eq!(r.penalty_ticks(), PENALTY_TICKS);
        r.observe(210, [5., 9.], [5., 11.]);
        r.observe(220, [5., 19.], [5., 21.]);
        r.observe(230, [5., 6.], [5., 4.]);
        assert!(r.complete());
        assert_eq!(r.lap_ticks, [200, 30]);
        assert_eq!(r.best_lap(), Some(30));
        assert_eq!(r.best_lap_index(), Some(1));
        assert_eq!(r.record_laps().collect::<Vec<_>>(), [(2, 30)]);
        let restored: Race = serde_json::from_value(serde_json::to_value(&r).unwrap()).unwrap();
        assert_eq!(restored.penalties, r.penalties);
        assert!(restored.penalise);
        r.truncate_observations(100);
        assert_eq!(r.penalties, [Penalty { tick: 2, lap: 0 }]);
        r.truncate_observations(1);
        assert!(r.penalties.is_empty());
    }

    #[test]
    fn time_penalties_cover_one_missed_checkpoint_and_otherwise_warn() {
        let mut r = feedback_race();
        r.penalise();
        // Reaching the finish with both checkpoints missed means going back.
        r.observe(1, [5., 6.], [5., 4.]);
        r.observe(2, [5., 6.], [5., 4.]);
        assert!(r.penalties.is_empty());
        assert_eq!(r.next_gate, 0);
        assert_eq!(
            r.checkpoint_warning(),
            Some(([0., 10.], [10., 10.], 2, false))
        );
        r.observe(3, [5., 9.], [5., 11.]);
        assert!(r.checkpoint_warning().is_none());
        // A miss right after a flash replaces it with a waiting cue.
        r.observe(4, [5., 6.], [5., 4.]);
        assert_eq!(r.penalties, [Penalty { tick: 4, lap: 0 }]);
        assert_eq!(r.lap_ticks, [4]);
        assert!(r.checkpoint_warning().unwrap().3);
        r.observe(5, [5., 6.], [5., 4.]);
        assert_eq!(r.penalties.len(), 1);
        assert_eq!(
            r.checkpoint_warning(),
            Some(([0., 10.], [10., 10.], 5, false))
        );
    }

    /// Kaward and its AI line as world-space movements from just after
    /// a finish crossing round to that crossing.
    fn kaward(penalise: bool) -> (Race, Vec<[Point; 2]>) {
        let path = concat!(env!("GAME_ROOT"), "/assets/tracks/RR/kaward.trk");
        let track =
            reverserally_engine::assets::track::Track::decode(&std::fs::read(path).unwrap())
                .unwrap();
        let view = TrackView::geometry(&track);
        let scale = f64::from(view.world_size) / 1024.;
        let line: Vec<Point> = view
            .ai_line
            .iter()
            .map(|&[x, z]| [f64::from(x) * scale, f64::from(z) * scale])
            .collect();
        // The finish and first checkpoint share one AI segment. Sample it
        // in shorter movements so the lap can start between the two gates.
        let mut steps = Vec::new();
        for (a, b) in line.iter().zip(line.iter().cycle().skip(1)) {
            let at = |i: usize| {
                let t = i as f64 / 8.;
                [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]
            };
            steps.extend((0..8).map(|i| [at(i), at(i + 1)]));
        }
        let mut r = Race::new(&view, 3, line[0], 0).unwrap();
        let finish = r.gates.last().unwrap().clone();
        let crossing = steps
            .iter()
            .position(|[a, b]| finish.crossing(*a, *b).is_some())
            .unwrap();
        steps.rotate_left(crossing + 1);
        r = Race::new(&view, 3, steps[0][0], 0).unwrap();
        if penalise {
            r.penalise();
        }
        (r, steps)
    }

    #[test]
    fn an_ordinary_kaward_lap_misses_no_checkpoint() {
        for penalise in [false, true] {
            let (mut r, steps) = kaward(penalise);
            let mut tick = 0;
            for [before, after] in steps.iter().cycle().take(steps.len() * 3) {
                tick += 1;
                r.observe(tick, *before, *after);
            }
            assert_eq!(r.lap_ticks.len(), 3, "penalise {penalise}");
            assert!(r.complete());
            assert_eq!(r.checkpoint_feedback.count, 0, "penalise {penalise}");
            assert!(r.penalties.is_empty());
        }
    }

    #[test]
    fn skipping_a_kaward_checkpoint_still_reveals_the_miss() {
        for penalise in [false, true] {
            let (mut r, steps) = kaward(penalise);
            let [first, second, third] = [0, 1, 2].map(|gate| {
                let gate = r.gates[gate].clone();
                steps
                    .iter()
                    .rposition(|[a, b]| gate.crossing(*a, *b).is_some())
                    .unwrap()
            });
            assert!(first < second && second < third);
            let mut tick = 0;
            for [before, after] in &steps[..second] {
                tick += 1;
                r.observe(tick, *before, *after);
            }
            assert!(r.checkpoint_warning().is_none());
            assert_eq!(r.next_gate, 1);
            let [before, after] = steps[third];
            r.observe(tick + 1, before, after);
            assert_eq!(r.checkpoint_feedback.count, 1, "penalise {penalise}");
            assert_eq!(r.checkpoint_feedback.gate, Some(1));
            assert_eq!(r.penalties.len(), usize::from(penalise));
        }
    }

    #[test]
    fn a_line_that_never_laps_the_course_teaches_nothing() {
        let gates = [
            Gate {
                a: [0., 10.],
                b: [10., 10.],
            },
            Gate {
                a: [0., 5.],
                b: [10., 5.],
            },
        ];
        // Back and forth over the finish only.
        assert!(OrdinaryLap::learn(&gates, &[[5., 4.], [5., 6.]]).is_none());
        assert!(OrdinaryLap::learn(&gates, &[[5., 4.]]).is_none());
        // Round both lines.
        let lap = OrdinaryLap::learn(&gates, &[[5., 4.], [5., 11.], [12., 11.], [12., 4.]]);
        assert_eq!(lap.unwrap().forward, [false, false]);
    }

    #[test]
    fn repeated_missed_checkpoints_cost_more_after_the_third() {
        assert_eq!(
            (0..=5).map(penalty_ticks).collect::<Vec<_>>(),
            [0, 500, 1000, 1500, 3000, 4500]
        );
    }

    #[test]
    fn rolling_queue_collects_and_misses_nothing_before_the_finish() {
        let track = json!({"world_size":1024, "lap_length_meters": 1000,
            "checkpoints":[[0,10,10,10],[0,20,10,20],[0,5,10,5]]});
        for rolling in [false, true] {
            let mut session = Session::new(
                &view(&track),
                2,
                &frame(2),
                vec!["driver0".into(), "driver1".into()],
            )
            .unwrap();
            session.penalise_missed_checkpoints();
            if rolling {
                session.roll();
            }
            // The back of the queue sits behind the first checkpoint, the
            // car ahead of it between the second and the finish.
            session_gate(&mut session, 0, 10, [5., 9.], [5., 11.]);
            session_gate(&mut session, 0, 20, [5., 19.], [5., 21.]);
            session_gate(&mut session, 1, 25, [5., 19.], [5., 21.]);
            session_gate(&mut session, 0, 30, [5., 6.], [5., 4.]);
            session_gate(&mut session, 1, 35, [5., 6.], [5., 4.]);
            let charged: Vec<_> = session.racers.iter().map(|r| r.penalties.len()).collect();
            if !rolling {
                assert_eq!(session.racers[0].lap_ticks.len(), 1);
                assert_eq!(charged, [0, 1]);
                continue;
            }
            assert_eq!(charged, [0, 0]);
            for racer in &session.racers {
                assert!(racer.events.is_empty() && racer.lap_ticks.is_empty());
                assert_eq!(racer.next_gate, 0);
                assert!(racer.checkpoint_warning().is_none());
            }
            // Laps count from the finish crossing that ends the lead-in.
            session_gate(&mut session, 0, 40, [5., 9.], [5., 11.]);
            session_gate(&mut session, 0, 50, [5., 19.], [5., 21.]);
            session_gate(&mut session, 0, 60, [5., 6.], [5., 4.]);
            assert_eq!(session.racers[0].lap_ticks.len(), 1);
            assert_eq!(session.racers[0].events.len(), 3);
            assert!(session.racers[0].penalties.is_empty());
            // A restart queues the field again.
            session.reset();
            session_gate(&mut session, 1, 10, [5., 19.], [5., 21.]);
            assert!(session.racers[1].events.is_empty());
        }
    }

    #[test]
    fn rolling_finish_collects_a_first_checkpoint_on_its_line() {
        let track = json!({"world_size":1024, "lap_length_meters": 1000,
            "checkpoints":[[0,5.5,10,5.5],[0,20,10,20],[0,5,10,5]]});
        let mut session =
            Session::new(&view(&track), 2, &frame(1), vec!["driver0".into()]).unwrap();
        session.penalise_missed_checkpoints();
        session.roll();
        session_gate(&mut session, 0, 10, [5., 6.], [5., 4.]);
        assert_eq!(session.racers[0].next_gate, 1);
        assert!(session.racers[0].lap_ticks.is_empty());
        session_gate(&mut session, 0, 20, [5., 19.], [5., 21.]);
        session_gate(&mut session, 0, 30, [5., 6.], [5., 4.]);
        assert_eq!(session.racers[0].lap_ticks.len(), 1);
        assert!(session.racers[0].penalties.is_empty());
    }

    #[test]
    fn time_penalties_reorder_finishers_and_lose_the_fastest_lap() {
        let track = json!({"world_size":1024, "lap_length_meters": 1000,
            "checkpoints":[[0,10,10,10],[0,20,10,20],[0,5,10,5]]});
        let mut session = Session::new(
            &view(&track),
            1,
            &frame(2),
            vec!["driver0".into(), "driver1".into()],
        )
        .unwrap();
        session.penalise_missed_checkpoints();
        session_gate(&mut session, 0, 10, [5., 19.], [5., 21.]);
        session_gate(&mut session, 0, 20, [5., 6.], [5., 4.]);
        assert_eq!(session.winner_finish_tick, Some(20));
        session_gate(&mut session, 1, 30, [5., 9.], [5., 11.]);
        session_gate(&mut session, 1, 40, [5., 19.], [5., 21.]);
        session_gate(&mut session, 1, 50, [5., 6.], [5., 4.]);
        assert!(session.complete());
        assert_eq!(session.finish_order, [1, 0]);
        let points = reverserally_engine::settings::Points::default();
        let outcomes = session.classification(&points, None);
        assert_eq!(outcomes[0].position, Some(2));
        assert_eq!(outcomes[0].elapsed_ticks, 20);
        assert_eq!(outcomes[0].penalty_laps, [1]);
        assert_eq!(outcomes[0].penalty_ticks, 500);
        assert_eq!(outcomes[0].best_lap_ticks, None);
        assert!(!outcomes[0].fastest_lap);
        assert_eq!(outcomes[1].position, Some(1));
        assert!(outcomes[1].penalty_laps.is_empty());
        assert!(outcomes[1].fastest_lap);
        // Recorded history keeps the penalties and their classification.
        let snapshot = recording::snapshot(&Some(session.clone())).unwrap();
        let mut restored = snapshot.state;
        for (racer, source) in restored.racers.iter_mut().zip(&session.racers) {
            racer.lap_ticks = source.lap_ticks.clone();
            racer.events = source.events.clone();
        }
        restored.validate(&session.ids).unwrap();
        assert_eq!(restored.classification(&points, None), outcomes);
    }

    #[test]
    fn remote_extensions_and_intermediate_reverse_crossings_do_not_warn() {
        let mut r = feedback_race();
        r.observe(1, [100., 9.], [100., 11.]);
        r.observe(2, [11., 11.], [11., 9.]);
        r.observe(3, [5., 21.], [5., 19.]);
        assert!(r.checkpoint_warning().is_none());
        r.observe(4, [5., 19.], [5., 21.]);
        assert!(r.checkpoint_warning().is_some());
        let mut r = race(2);
        r.observe(1, [5., 1.], [5., 3.]);
        assert!(r.checkpoint_warning().is_none());
        r.observe(2, [5., 3.], [5., 1.]);
        assert!(r.checkpoint_warning().is_some());
        r.observe(3, [5., 1.], [5., 3.]);
        assert!(r.checkpoint_warning().is_some());
        assert_eq!(r.checkpoint_feedback.count, 1);
        assert!(r.lap_ticks.is_empty());
    }

    #[test]
    fn feedback_preserves_scoring_and_survives_serialization() {
        let mut r = feedback_race();
        for (tick, before, after) in [
            (1, [11., 9.], [11., 11.]),
            (2, [5., 19.], [5., 21.]),
            (3, [5., 9.], [5., 11.]),
            (4, [5., 19.], [5., 21.]),
            (5, [5., 6.], [5., 4.]),
            (6, [5., 0.], [5., 25.]),
            (7, [5., 6.], [5., 4.]),
        ] {
            r.observe(tick, before, after);
            let mut value = serde_json::to_value(&r).unwrap();
            let restored: Race = serde_json::from_value(value.clone()).unwrap();
            assert_eq!(restored.checkpoint_warning(), r.checkpoint_warning());
            r = restored;
            value.as_object_mut().unwrap().remove("checkpoint_feedback");
            assert!(serde_json::from_value::<Race>(value).is_err());
        }
        assert!(r.complete());
        assert_eq!(r.lap_ticks, [5, 2]);
        assert_eq!(
            r.events.iter().map(|e| e.gate).collect::<Vec<_>>(),
            [1, 2, 3, 1, 2, 3]
        );
    }

    #[test]
    fn swept_gate_handles_endpoints_collinear_motion_and_stationary_car() {
        let gate = Gate {
            a: [0., 5.],
            b: [10., 5.],
        };
        assert_eq!(gate.crossing([0., 0.], [0., 10.]), Some(0.5));
        assert_eq!(gate.crossing([5., 0.], [5., 5.]), Some(1.));
        assert_eq!(gate.crossing([5., 5.], [5., 10.]), None);
        assert_eq!(gate.crossing([11., 0.], [11., 10.]), None);
        assert_eq!(gate.crossing([0., 5.], [10., 5.]), None);
        assert_eq!(gate.crossing([5., 5.], [5., 5.]), None);
    }

    #[test]
    fn crossings_within_a_tick_follow_travel_order() {
        let mut r = Race::new(
            &view(&json!({"world_size":1024,
            "checkpoints":[[0,2,10,2],[0,4,10,4],[0,6,10,6]]})),
            1,
            [5., 0.],
            0,
        )
        .unwrap();
        r.observe(1, [5., 0.], [5., 8.]);
        assert!(r.complete());
        let mut r = race(1);
        r.observe(1, [5., 0.], [5., 12.]); // finish before first checkpoint
        assert_eq!(r.next_gate, 1);
        assert!(r.lap_ticks.is_empty());
    }

    #[test]
    fn world_scale_and_finish_endpoint_order_are_respected() {
        let mut r = Race::new(
            &view(&json!({"world_size":100,
            "checkpoints":[[0,512,1024,512],[1024,256,0,256]]})),
            1,
            [50., 20.],
            0,
        )
        .unwrap();
        r.observe(100, [50., 49.], [50., 51.]);
        r.observe(250, [50., 24.], [50., 26.]);
        assert_eq!(r.lap_ticks, [250]);
        assert_eq!(format_ticks(6123), "1:01.23");
    }

    #[test]
    fn reject_unraceable_layouts_and_invalid_laps() {
        for checkpoints in [
            json!([]),
            json!([[0, 0, 1, 1]]),
            json!([[0, 0, 0, 0], [0, 1, 1, 1]]),
        ] {
            assert!(
                Race::new(
                    &view(&json!({"world_size":100,"checkpoints":checkpoints})),
                    3,
                    [0., 0.],
                    0
                )
                .is_err()
            );
        }
        assert!(Race::new(&view(&json!({})), 0, [0., 0.], 0).is_err());
    }
}
