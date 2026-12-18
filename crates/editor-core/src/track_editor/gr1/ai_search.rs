//! Simulated choice of the converted racing corridor. Up to three cars the
//! player chooses drive GR2 AI flying laps on candidate corridors in
//! disposable worlds; the candidate with the best lap times, after penalties
//! for leaving the road and touching scenery, is kept. See TRACK_EDITOR.md.
use super::ai_line::{self, Params, Survey};
use super::{Gr2, Layer};
use crate::{
    assets::{
        car::{self, Car},
        records::read_bounded,
        track::Track,
    },
    physics::{
        ai_module::{self, AiModule},
        gr2_ai,
        rolling_start::RollingStart,
        step,
        world::{IDS, Participant, Settings, World},
    },
    terrain_materials::Control,
};
use anyhow::{Context, Result, ensure};
use std::{
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

/// Wall-clock cap on fitting the AI routes. The pit fit and the search share
/// nine tenths; the rest is for checking pit routes on the result, which
/// builds every GR2 route on the course.
pub const BUDGET: Duration = Duration::from_secs(180);
/// Candidate corridors simulated at most, so fast machines stop at the same
/// result every time.
const MAX_CANDIDATES: usize = 120;
/// Cars driving each candidate at most.
pub const MAX_CARS: usize = 3;

/// Penalties in seconds added to the lap times.
const WHEEL_OFF: f64 = 1.;
const CAR_OFF: f64 = 2.;
const CONTACT: f64 = 5.;
/// Contacts closer together than this are one incident.
const INCIDENT_TICKS: u64 = 50;

/// A car the corridor can be calibrated with, as the asset catalog lists it.
#[derive(Clone, Debug, PartialEq)]
pub struct CalibrationCar {
    pub path: PathBuf,
    pub index: usize,
    pub name: String,
    /// The pack file's stem.
    pub pack: String,
    /// Estimated top speed, for choosing a spread of cars.
    pub top_speed: f64,
}

/// Every drivable car in `dirs`, reusing the menu's catalog summaries in
/// `cache` for unchanged files.
pub fn calibration_cars(dirs: &[&Path], cache: Option<&Path>) -> Vec<CalibrationCar> {
    let catalog = crate::assets::catalog::catalog_directories_cached(dirs, &[], None, None, cache);
    catalog["cars"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|c| c.get("error").is_none())
        .filter_map(|c| {
            Some(CalibrationCar {
                path: PathBuf::from(c["path"].as_str()?),
                index: usize::try_from(c["index"].as_u64()?).ok()?,
                name: c["name"].as_str()?.to_owned(),
                pack: c["group"].as_str()?.to_owned(),
                top_speed: c["stats"]["top_speed"].as_f64()?,
            })
        })
        .collect()
}

/// The slowest, a middling and the fastest car of one pack: RR's own pack,
/// else GR1's, else the pack with the most cars.
pub fn default_calibration(cars: &[CalibrationCar]) -> Vec<usize> {
    let mut packs: Vec<&str> = cars.iter().map(|c| c.pack.as_str()).collect();
    packs.sort_unstable();
    packs.dedup();
    let size = |pack: &str| cars.iter().filter(|c| c.pack == pack).count();
    let Some(pack) = ["ReverseRally", "Cars"]
        .into_iter()
        .find_map(|name| packs.iter().find(|p| p.eq_ignore_ascii_case(name)).copied())
        .or_else(|| packs.iter().copied().max_by_key(|p| size(p)))
    else {
        return Vec::new();
    };
    let mut members: Vec<usize> = (0..cars.len()).filter(|&i| cars[i].pack == pack).collect();
    members.sort_by(|&a, &b| cars[a].top_speed.total_cmp(&cars[b].top_speed));
    let mut chosen = vec![
        members[0],
        members[members.len() / 2],
        members[members.len() - 1],
    ];
    chosen.dedup();
    chosen
}

/// Read the chosen cars from their packs, refusing a pack that changed since
/// it was listed.
pub fn load_calibration(chosen: &[CalibrationCar]) -> Result<Vec<Car>> {
    chosen
        .iter()
        .map(|c| {
            let pack = car::decode_pack(&read_bounded(&c.path, car::MAX_PACK_BYTES)?)?;
            let found = pack
                .into_iter()
                .nth(c.index)
                .filter(|found| found.name == c.name)
                .with_context(|| format!("{} changed; choose its cars again", c.path.display()))?;
            found.validate_handling()?;
            Ok(found)
        })
        .collect()
}

/// One car's measured flying lap.
#[derive(Clone, Copy, Debug, Default)]
pub struct Lap {
    pub seconds: f64,
    /// Seconds weighted by the share of body corners off driveable ground.
    pub wheels_off: f64,
    /// Seconds with the body centre off driveable ground.
    pub off: f64,
    pub contacts: u32,
}
impl Lap {
    pub fn score(&self) -> f64 {
        self.seconds
            + WHEEL_OFF * self.wheels_off
            + CAR_OFF * self.off
            + CONTACT * f64::from(self.contacts)
    }
}

pub fn score(laps: &[Lap]) -> f64 {
    laps.iter().map(Lap::score).sum()
}

/// Whether the step from `a` to `b` crosses the gate segment `g`.
fn crossed(g: &[f64; 4], a: [f64; 2], b: [f64; 2]) -> bool {
    let edge = [g[2] - g[0], g[3] - g[1]];
    let side = |p: [f64; 2]| edge[0] * (p[1] - g[1]) - edge[1] * (p[0] - g[0]);
    let (sa, sb) = (side(a), side(b));
    if !((sa < 0. && sb >= 0.) || (sa > 0. && sb <= 0.)) {
        return false;
    }
    let t = sa / (sa - sb);
    let hit = [
        a[0] + (b[0] - a[0]) * t - g[0],
        a[1] + (b[1] - a[1]) * t - g[1],
    ];
    let u = (hit[0] * edge[0] + hit[1] * edge[1]) / (edge[0] * edge[0] + edge[1] * edge[1]);
    (0. ..=1.).contains(&u)
}

/// Drive one ghost-free GR2 AI car through one flying lap, or a second lap
/// from the grid where the course has no run-up. Gives up past `limit` ticks
/// of the measured lap, or soon after `control` is cancelled.
pub fn drive(
    track: &Track,
    ground: &ai_line::Ground,
    car: &Car,
    limit: u64,
    control: Option<&Control>,
) -> Result<Lap> {
    let participant = Participant {
        id: IDS[0].into(),
        car: car.clone(),
        skill: Some(100),
    };
    let mut world = World::construct_hotlap(
        track,
        &[participant],
        0,
        Settings::default(),
        None,
        false,
        &[0],
    )?;
    let flying = RollingStart::configure_flying(&mut world, track, &[0]).is_ok();
    ai_module::select(&mut world, track, AiModule::Gr2)?;
    gr2_ai::consistency::configure(&mut world, &[10], 0)?;
    world.observe_scenery = true;
    let gates = track.checkpoints_world();
    ensure!(
        gates.len() >= 2,
        "Lap simulation requires checkpoints and a finish line"
    );
    let mut next = if flying { gates.len() - 1 } else { 0 };
    let mut laps_to_open = if flying { 1 } else { 2 };
    let mut start: Option<u64> = None;
    let mut lap = Lap::default();
    let mut last_contact = None::<u64>;
    loop {
        let tick = world.tick;
        ensure!(
            start.map_or(tick < 30_000, |s| tick - s < limit),
            "No lap within the simulation limit"
        );
        if tick % 500 == 0
            && let Some(control) = control
        {
            control.check()?;
        }
        let before = world.cars[0].state.vec(0x58);
        step::advance(&mut world, &[[false; 4]])?;
        let after = world.cars[0].state.vec(0x58);
        if start.is_some() {
            if !world.scenery_contacts.is_empty() {
                if last_contact.is_none_or(|t| world.tick > t + INCIDENT_TICKS) {
                    lap.contacts += 1;
                }
                last_contact = Some(world.tick);
            }
            let body = gr2_ai::corridor::footprint(&world.cars[0]);
            let off = body.iter().filter(|p| !ground.driveable_at(**p)).count();
            lap.wheels_off += off as f64 / body.len().max(1) as f64 / 100.;
            if !ground.driveable_at([after[0], after[2]]) {
                lap.off += 0.01;
            }
        }
        let (a, b) = (
            [f64::from(before[0]), f64::from(before[2])],
            [f64::from(after[0]), f64::from(after[2])],
        );
        if crossed(&gates[next], a, b) {
            next = (next + 1) % gates.len();
            if next == 0 {
                if let Some(s) = start {
                    lap.seconds = (world.tick - s) as f64 / 100.;
                    return Ok(lap);
                }
                laps_to_open -= 1;
                if laps_to_open == 0 {
                    start = Some(world.tick);
                }
            }
        }
    }
}

/// Build GR2 AI pit routes on `document` for every car, as races with fuel
/// use, damage, tyre wear or rain do. Scenery clearance counts the body's
/// length as well as its width, so the widest car is not always the hardest.
pub fn admit_pits(document: &Gr2, cars: &[Car]) -> Result<()> {
    let track = document.game_track()?;
    if track.gr2.as_ref().is_none_or(|g| g.pit_line.len() < 2) {
        return Ok(());
    }
    let participants: Vec<_> = cars
        .iter()
        .zip(IDS)
        .map(|(car, id)| Participant {
            id: id.into(),
            car: car.clone(),
            skill: Some(100),
        })
        .collect();
    let settings = Settings {
        fuel_use: 1,
        ..Settings::default()
    };
    let mut world = World::construct(&track, &participants, 0, settings, 0, None, false)?;
    ai_module::select(&mut world, &track, AiModule::Gr2)?;
    Ok(())
}

/// A converted corridor and its simulated laps.
#[derive(Clone)]
pub struct Candidate {
    pub params: Params,
    pub nodes: usize,
    /// One lap per car; empty when the corridor could not be built or a car
    /// did not finish.
    pub laps: Vec<Lap>,
    pub score: f64,
}

/// Build the racing layer for `params` into a copy of `document`.
fn build(document: &Gr2, survey: &Survey, params: &Params) -> Result<(Gr2, usize)> {
    let dense = survey.corridor(params);
    let records = ai_line::nodes(&dense, Layer::Racing.limit());
    let mut document = document.clone();
    ai_line::write(&mut document, Layer::Racing, &records)?;
    Ok((document, records.len()))
}

pub struct Search<'a> {
    document: &'a Gr2,
    survey: Survey,
    cars: Vec<Car>,
    /// Fastest lap so far per car; slower candidates stop early.
    best: Vec<f64>,
    pub evaluated: Vec<Candidate>,
    /// Candidates simulated at most.
    pub limit: usize,
    deadline: Option<Instant>,
    /// Wall-clock time of the latest batch and per candidate in it. Cars
    /// drive in parallel, so a smaller batch is no quicker than one wave.
    last_batch: Duration,
    per_candidate: Duration,
    control: Option<&'a Control>,
}

impl<'a> Search<'a> {
    pub fn new(
        document: &'a Gr2,
        survey: Survey,
        cars: &[Car],
        budget: Option<Duration>,
        control: Option<&'a Control>,
    ) -> Result<Self> {
        ensure!(
            (1..=MAX_CARS).contains(&cars.len()),
            "Choose one to {MAX_CARS} calibration cars"
        );
        let deadline = budget.map(|budget| Instant::now() + budget);
        Ok(Self {
            document,
            survey,
            cars: cars.to_vec(),
            best: vec![f64::INFINITY; cars.len()],
            evaluated: Vec::new(),
            limit: MAX_CANDIDATES,
            deadline,
            last_batch: Duration::ZERO,
            per_candidate: Duration::ZERO,
            control,
        })
    }

    fn exhausted(&self) -> bool {
        self.evaluated.len() >= self.limit
            || self
                .deadline
                .is_some_and(|deadline| Instant::now() + self.last_batch >= deadline)
    }

    /// Simulate a batch side by side.
    fn evaluate(&mut self, batch: &[Params]) -> Result<()> {
        let started = Instant::now();
        let room = match self.deadline {
            Some(deadline) if !self.per_candidate.is_zero() => {
                (deadline.saturating_duration_since(started).as_secs_f64()
                    / self.per_candidate.as_secs_f64()) as usize
            }
            _ => batch.len(),
        };
        let batch = &batch[..batch
            .len()
            .min(room)
            .min(self.limit.saturating_sub(self.evaluated.len()))];
        if batch.is_empty() {
            return Ok(());
        }
        if let Some(control) = self.control {
            control.phase(format!(
                "Fitting the racing corridor: {} corridors driven…",
                self.evaluated.len()
            ))?;
        }
        let built: Vec<_> = batch
            .iter()
            .map(|p| {
                build(self.document, &self.survey, p).and_then(|(d, n)| Ok((d.game_track()?, n)))
            })
            .collect();
        let cars = self.cars.len();
        // A car more than 30% slower than its best lap so far cannot win.
        let limits: Vec<u64> = self
            .best
            .iter()
            .map(|b| {
                if b.is_finite() {
                    (b * 130.) as u64
                } else {
                    60_000
                }
            })
            .collect();
        let ground = &self.survey.ground;
        let runs = crate::parallel::indexed(batch.len() * cars, |task| {
            let (candidate, car) = (task / cars, task % cars);
            let (track, _) = built[candidate].as_ref().ok()?;
            drive(track, ground, &self.cars[car], limits[car], self.control).ok()
        });
        if let Some(control) = self.control {
            control.check()?;
        }
        for (i, params) in batch.iter().enumerate() {
            let laps: Option<Vec<Lap>> = runs[i * cars..(i + 1) * cars].iter().copied().collect();
            let (nodes, laps) = match (&built[i], laps) {
                (Ok((_, nodes)), Some(laps)) => (*nodes, laps),
                _ => (0, Vec::new()),
            };
            for (best, lap) in self.best.iter_mut().zip(&laps) {
                *best = best.min(lap.seconds);
            }
            self.evaluated.push(Candidate {
                params: *params,
                nodes,
                score: if laps.is_empty() {
                    f64::INFINITY
                } else {
                    score(&laps)
                },
                laps,
            });
        }
        self.last_batch = started.elapsed();
        self.per_candidate = self.last_batch / batch.len() as u32;
        Ok(())
    }

    pub fn best(&self) -> Option<&Candidate> {
        self.best_index().map(|i| &self.evaluated[i])
    }

    fn best_index(&self) -> Option<usize> {
        (0..self.evaluated.len())
            .filter(|&i| self.evaluated[i].score.is_finite())
            .min_by(|&a, &b| self.evaluated[a].score.total_cmp(&self.evaluated[b].score))
    }

    /// Presets, then coordinate search from the best until the steps are
    /// fine or the budget ends.
    pub fn run(&mut self) -> Result<()> {
        self.search(false, |search| Ok(!search.exhausted()))
    }

    /// Presets, then coordinate search from the best until the steps are
    /// fine; with `endless`, then random steps around the best. `more`
    /// decides before each batch whether to go on.
    pub fn search(
        &mut self,
        endless: bool,
        mut more: impl FnMut(&mut Self) -> Result<bool>,
    ) -> Result<()> {
        let presets: Vec<Params> = [
            (2.5, 1., 0.15),
            (2., 2., 0.15),
            (3., 0., 0.15),
            (2., 1., 0.1),
            (3., 1., 0.1),
            (2.5, 2., 0.1),
            (2., 0., 0.2),
            (3., 2., 0.2),
        ]
        .into_iter()
        .map(|(center_margin, extension, slope)| Params {
            center_margin,
            extension,
            slope,
            ..Params::default()
        })
        .collect();
        for chunk in presets.chunks(4) {
            if !more(self)? {
                return Ok(());
            }
            self.evaluate(chunk)?;
        }
        let mut steps = [0.5f32, 0.75, 0.05];
        while steps[0] >= 0.12 {
            if !more(self)? {
                return Ok(());
            }
            let Some(incumbent) = self.best().cloned() else {
                return Ok(());
            };
            let p = incumbent.params;
            let mut batch = Vec::new();
            for (axis, step) in steps.iter().enumerate() {
                for sign in [-1f32, 1.] {
                    let mut q = p;
                    match axis {
                        0 => q.center_margin = (q.center_margin + sign * step).clamp(1.5, 4.),
                        1 => q.extension = (q.extension + sign * step).clamp(-1., 3.),
                        _ => q.slope = (q.slope + sign * step).clamp(0.05, 0.4),
                    }
                    if q != p && !self.evaluated.iter().any(|c| c.params == q) {
                        batch.push(q);
                    }
                }
            }
            if !batch.is_empty() {
                self.evaluate(&batch)?;
            }
            let improved = self
                .best()
                .is_some_and(|b| b.score < incumbent.score - 1e-3);
            if !improved {
                steps = steps.map(|s| s * 0.5);
            }
        }
        if !endless {
            return Ok(());
        }
        let mut seed = 0x2545_f491_4f6c_dd1d;
        while more(self)? {
            let around = self.best().map_or_else(Params::default, |b| b.params);
            let mut batch = Vec::new();
            for _ in 0..64 {
                let q = perturb(around, &mut seed);
                if !batch.contains(&q) && !self.evaluated.iter().any(|c| c.params == q) {
                    batch.push(q);
                }
                if batch.len() == 4 {
                    break;
                }
            }
            if batch.is_empty() {
                return Ok(());
            }
            self.evaluate(&batch)?;
        }
        Ok(())
    }

    /// The document with candidate `index`'s racing layer.
    pub fn document(&self, index: usize) -> Result<Gr2> {
        Ok(build(self.document, &self.survey, &self.evaluated[index].params)?.0)
    }

    /// The document with the best candidate's racing layer.
    pub fn result(&self) -> Result<Option<(Gr2, Candidate)>> {
        let Some(best) = self.best_index() else {
            return Ok(None);
        };
        Ok(Some((self.document(best)?, self.evaluated[best].clone())))
    }
}

/// A random step from `p` at one of three scales, rounded to hundredths so
/// near repeats are recognised.
fn perturb(p: Params, seed: &mut u64) -> Params {
    let mut next = || {
        // SplitMix64: fixed and portable, so a run repeats exactly.
        *seed = seed.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = *seed;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        ((z ^ (z >> 31)) >> 40) as f32 / (1u64 << 24) as f32 * 2. - 1.
    };
    let scale = [1., 0.5, 0.25][((next() + 1.) * 1.5).min(2.) as usize];
    let mut step = |value: f32, size: f32, range: std::ops::RangeInclusive<f32>| {
        ((value + next() * size * scale).clamp(*range.start(), *range.end()) * 100.).round() / 100.
    };
    Params {
        center_margin: step(p.center_margin, 1., 1.5..=4.),
        extension: step(p.extension, 1.5, -1. ..=3.),
        slope: step(p.slope, 0.1, 0.05..=0.4),
        prior: step(p.prior, 0.5, 0. ..=2.),
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{converted, rr_cars};
    use super::*;

    #[test]
    fn defaults_span_one_pack_and_chosen_cars_load_from_their_files() {
        let (chosen, cars) = rr_cars();
        assert_eq!(
            chosen.iter().map(|c| c.name.as_str()).collect::<Vec<_>>(),
            ["Dune", "Marshal", "Hammer"]
        );
        assert!(chosen.iter().all(|c| c.pack == "ReverseRally"));
        assert!(chosen.windows(2).all(|w| w[0].top_speed < w[1].top_speed));
        assert_eq!(
            cars.iter().map(|c| c.name.as_str()).collect::<Vec<_>>(),
            ["Dune", "Marshal", "Hammer"]
        );
        let mut moved = chosen[0].clone();
        moved.index += 1;
        assert!(load_calibration(&[moved]).is_err());
        assert!(default_calibration(&[]).is_empty());
    }

    #[test]
    fn search_keeps_the_best_scored_corridor_and_its_pit_routes_admit() {
        let (document, line, pit) = converted("DerryringOvl");
        let (_, cars) = rr_cars();
        let survey = Survey::new(&document, &line, &pit).unwrap();
        let mut search = Search::new(&document, survey, &cars, Some(BUDGET), None).unwrap();
        search.limit = 4;
        search.run().unwrap();
        assert_eq!(search.evaluated.len(), 4);
        let best = search.best().unwrap().clone();
        assert!(search.evaluated.iter().all(|c| c.score >= best.score));
        assert_eq!(best.laps.len(), cars.len());
        assert!(
            best.laps
                .iter()
                .all(|l| l.seconds > 0. && l.score() >= l.seconds)
        );
        let (fitted, kept) = search.result().unwrap().unwrap();
        assert_eq!(kept.params, best.params);
        assert_eq!(fitted.count(Layer::Racing), best.nodes);
        assert_eq!(fitted.sections[8], document.sections[8]);
        admit_pits(&fitted, &cars).unwrap();
        let survey = Survey::new(&document, &line, &pit).unwrap();
        assert!(Search::new(&document, survey, &[], Some(BUDGET), None).is_err());
    }

    #[test]
    fn cancellation_stops_the_search_and_the_import_before_driving() {
        let (document, line, pit) = converted("kaward");
        let (_, cars) = rr_cars();
        let control = Control::default();
        control.cancel();
        let survey = Survey::new(&document, &line, &pit).unwrap();
        let mut search =
            Search::new(&document, survey, &cars, Some(BUDGET), Some(&control)).unwrap();
        assert!(search.run().is_err());
        assert!(search.evaluated.is_empty());
        let bytes = std::fs::read(
            std::path::Path::new(env!("GAME_ROOT")).join("assets/tracks/RR/kaward.trk"),
        )
        .unwrap();
        assert!(super::super::import(&bytes, "kaward", &cars, &control).is_err());
    }
}
