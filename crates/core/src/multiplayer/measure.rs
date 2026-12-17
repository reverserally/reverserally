//! The corrections a predicting guest makes to the cars it shows, summarised
//! per race for comparing peers and connections.
//!
//! A reconciliation replaces the predicted world with the host's authority.
//! Each car's correction is how far its displayed pose (interpolated between
//! the last two predicted ticks, as the renderer draws it) moves at that
//! instant, before presentation smooths the jump away. The guest's own car is
//! what its player feels; the other cars are what it sees.
use reverserally_engine::physics::takeover::{HUMAN, Takeover};
use reverserally_engine::session::observation::State;
use serde_json::{Value, json};

/// Shorter corrections are numerical noise, in world units.
const NOISE: f64 = 0.01;
/// Correction distances the summary counts, in world units.
const DISTANCES: [f64; 3] = [0.1, 0.5, 2.];
/// Heading corrections count from this many degrees.
const TURN_DEGREES: f64 = 5.;
/// Distances retained per car for percentiles.
const SAMPLES: usize = 100_000;

/// A car's displayed position and forward direction.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Pose {
    position: [f64; 3],
    forward: [f64; 3],
}

impl Pose {
    /// The pose drawn between the previous and current ticks at `alpha`.
    pub fn displayed(previous: &State, current: &State, alpha: f32) -> Self {
        let alpha = f64::from(alpha);
        let at = |i: usize| previous.values[i] + (current.values[i] - previous.values[i]) * alpha;
        Self {
            position: [at(0), at(1), at(2)],
            forward: [at(15), at(16), at(17)],
        }
    }
    fn distance(&self, other: &Self) -> f64 {
        (0..3)
            .map(|i| (self.position[i] - other.position[i]).powi(2))
            .sum::<f64>()
            .sqrt()
    }
    fn turn_degrees(&self, other: &Self) -> f64 {
        let dot = (0..3)
            .map(|i| self.forward[i] * other.forward[i])
            .sum::<f64>();
        let length = |v: &[f64; 3]| v.iter().map(|x| x * x).sum::<f64>().sqrt();
        let lengths = length(&self.forward) * length(&other.forward);
        if lengths == 0. {
            return 0.;
        }
        (dot / lengths).clamp(-1., 1.).acos().to_degrees()
    }
}

#[derive(Clone, Debug, Default)]
struct Car {
    occurrences: u64,
    over: [u64; DISTANCES.len()],
    total: f64,
    max: f64,
    distances: Vec<f64>,
    max_turn: f64,
    turns: u64,
}

impl Car {
    fn add(&mut self, distance: f64, turn: f64) {
        self.max_turn = self.max_turn.max(turn);
        self.turns += u64::from(turn >= TURN_DEGREES);
        if distance < NOISE {
            return;
        }
        self.occurrences += 1;
        for (count, limit) in self.over.iter_mut().zip(DISTANCES) {
            *count += u64::from(distance >= limit);
        }
        self.total += distance;
        self.max = self.max.max(distance);
        if self.distances.len() < SAMPLES {
            self.distances.push(distance);
        }
    }
    fn merge(&mut self, other: &Self) {
        self.occurrences += other.occurrences;
        for (count, other) in self.over.iter_mut().zip(other.over) {
            *count += other;
        }
        self.total += other.total;
        self.max = self.max.max(other.max);
        let room = SAMPLES.saturating_sub(self.distances.len());
        self.distances
            .extend(other.distances.iter().take(room).copied());
        self.max_turn = self.max_turn.max(other.max_turn);
        self.turns += other.turns;
    }
    fn report(&self) -> Value {
        let mut sorted = self.distances.clone();
        sorted.sort_unstable_by(f64::total_cmp);
        // Nearest rank, as the frame statistics use.
        let percentile = |p: usize| {
            sorted
                .get((sorted.len() * p).div_ceil(100).saturating_sub(1))
                .copied()
        };
        json!({
            "occurrences": self.occurrences,
            "over_0_1": self.over[0],
            "over_0_5": self.over[1],
            "over_2": self.over[2],
            "total_distance": self.total,
            "max_distance": self.max,
            "median_distance": percentile(50),
            "p95_distance": percentile(95),
            "p99_distance": percentile(99),
            "max_heading_degrees": self.max_turn,
            "heading_over_5_degrees": self.turns,
        })
    }
}

/// Which of the first `count` slots a human drives now. Multiplayer gives
/// every car a network driver identity, so AI places and paused drivers show
/// only in the world's takeover modes.
pub(super) fn humans(takeover: &Takeover, count: usize) -> Vec<bool> {
    (0..count)
        .map(|slot| {
            takeover
                .0
                .get(slot)
                .is_some_and(|driver| driver.mode == HUMAN)
        })
        .collect()
}

/// Every car's corrections over the racing part of one race.
#[derive(Debug, Default)]
pub(super) struct Corrections {
    cars: Vec<Car>,
    humans: Vec<bool>,
    reconciliations: u64,
}

impl Corrections {
    /// One reconciliation's displayed poses before and after, by slot, and
    /// which slots humans drive. Returns each car's correction distance.
    pub fn record(&mut self, before: &[Pose], after: &[Pose], humans: &[bool]) -> Vec<f64> {
        self.reconciliations += 1;
        let count = before.len().min(after.len());
        if self.cars.len() < count {
            self.cars.resize_with(count, Car::default);
        }
        self.humans = humans.iter().copied().take(count).collect();
        let mut distances = Vec::with_capacity(count);
        for (slot, car) in self.cars.iter_mut().enumerate().take(count) {
            let distance = before[slot].distance(&after[slot]);
            distances.push(distance);
            car.add(distance, before[slot].turn_degrees(&after[slot]));
        }
        distances
    }

    /// `own` is the guest's car, none for the host or a spectator.
    pub fn report(&self, own: Option<usize>) -> Value {
        let mut humans = Car::default();
        let mut ai = Car::default();
        for (slot, car) in self.cars.iter().enumerate() {
            if Some(slot) == own {
                continue;
            }
            if self.humans.get(slot).copied().unwrap_or(false) {
                humans.merge(car);
            } else {
                ai.merge(car);
            }
        }
        json!({
            "method": "Displayed pose change of each car at a reconciliation, before presentation smoothing, over the racing phase. World units and degrees.",
            "noise_floor": NOISE,
            "distances": DISTANCES,
            "heading_degrees": TURN_DEGREES,
            "reconciliations": self.reconciliations,
            "own": own.and_then(|slot| self.cars.get(slot)).map(Car::report),
            "other_humans": humans.report(),
            "ai": ai.report(),
            "cars": self.cars.iter().enumerate().map(|(slot, car)| {
                let mut report = car.report();
                report["slot"] = json!(slot);
                report["own"] = json!(Some(slot) == own);
                report["human"] = json!(self.humans.get(slot).copied().unwrap_or(false));
                report
            }).collect::<Vec<_>>(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pose(x: f64, heading: f64) -> Pose {
        let radians = heading.to_radians();
        Pose {
            position: [x, 0., 0.],
            forward: [radians.cos(), 0., radians.sin()],
        }
    }

    #[test]
    fn displayed_pose_interpolates_position_and_direction() {
        let mut previous = State { values: [0.; 25] };
        let mut current = previous;
        previous.values[15] = 1.;
        current.values[0] = 2.;
        current.values[17] = 1.;
        let pose = Pose::displayed(&previous, &current, 0.5);
        assert_eq!(pose.position, [1., 0., 0.]);
        assert!((pose.turn_degrees(&Pose::displayed(&previous, &current, 0.)) - 45.).abs() < 1e-9);
    }

    #[test]
    fn corrections_split_own_car_humans_and_ai_and_ignore_noise() {
        let mut corrections = Corrections::default();
        let before = [pose(0., 0.), pose(0., 0.), pose(0., 0.)];
        let distances = corrections.record(
            &before,
            &[pose(0.3, 0.), pose(0.005, 6.), pose(3., 0.)],
            &[true, true, false],
        );
        assert_eq!(distances, [0.3, 0.005, 3.]);
        corrections.record(
            &before,
            &[pose(0.05, 0.), pose(0., 0.), pose(0., 0.)],
            &[true, true, false],
        );
        let report = corrections.report(Some(0));
        assert_eq!(report["reconciliations"], 2);
        assert_eq!(report["own"]["occurrences"], 2);
        assert_eq!(report["own"]["over_0_1"], 1);
        assert_eq!(report["own"]["over_0_5"], 0);
        assert!((report["own"]["total_distance"].as_f64().unwrap() - 0.35).abs() < 1e-12);
        assert_eq!(report["own"]["median_distance"], 0.05);
        // Below the noise floor the other human counts only its turn.
        assert_eq!(report["other_humans"]["occurrences"], 0);
        assert_eq!(report["other_humans"]["heading_over_5_degrees"], 1);
        assert_eq!(report["ai"]["over_2"], 1);
        assert_eq!(report["ai"]["max_distance"], 3.);
        assert_eq!(report["cars"][2]["human"], false);
        assert_eq!(report["cars"][0]["own"], true);
        // A host has no own car: every human counts as another.
        assert_eq!(corrections.report(None)["other_humans"]["occurrences"], 2);
    }

    #[test]
    fn ai_places_and_paused_drivers_count_as_ai() {
        use reverserally_engine::physics::takeover::{AI, PAUSED};
        let mut takeover = Takeover::new(4);
        takeover.apply(&[HUMAN, AI, PAUSED, HUMAN], 0).unwrap();
        assert_eq!(humans(&takeover, 4), [true, false, false, true]);
        assert_eq!(humans(&takeover, 5), [true, false, false, true, false]);
    }
}
