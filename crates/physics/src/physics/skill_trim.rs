//! Field-wide race skill correction driven by pace, never by position.
//!
//! Every AI receives the same trim. The target human's time between two
//! timing lines is a sector, corrected by its grip to the clean sector it
//! stands for. The target's pace is the lap its recent sectors add up to, read
//! against the probe's clean laps in the target's car to find the skill that
//! laps like the human right now. Where the probe timed its own sectors, the
//! part of a lap the target has driven is read against the same part of the
//! probe's, so the first reading does not wait for a whole lap. The field
//! first finds that pace, closing part of the difference at each of the
//! target's lines, then holds it with small moves. It slows down sooner and further than it speeds up. AI laps
//! are never evidence, so nothing the trim or catch-up does to the field
//! feeds back into it. It follows pace, not gaps: a lead earned by faster
//! sectors is kept, and sectors slowed by an incident, pit service or recovery
//! are ignored. Worn tyres and a wet track are corrected for, not ignored.
//! Pace arithmetic is integer after sampling road water and grip.
use super::world::World;
use anyhow::{Result, ensure};

/// Largest lap-time authority either way, in 1/10000 of the lap time.
pub const MAX_LIMIT: u16 = 2_400;
/// Largest trim in skill points, whatever the authority.
pub const MAX_TRIM: i8 = 100;
/// Recent usable times kept for each of the target's sectors.
pub const WINDOW: usize = 3;
/// A sector this much slower than the fastest recent one, in 1/10000, contains
/// an incident and says nothing about pace.
pub const INCIDENT: i64 = 700;
/// A sector spent near another car for more than this share of its ticks, in
/// 1/10000, was in traffic: a time in clear air is preferred to it.
pub const TRAFFIC: u64 = 5_000;
/// Share of its time a sector wholly near another car loses to it, in
/// 1/10000, as the baseline corrects a lap: the target would have been that
/// much faster alone, in proportion to the ticks spent there.
pub const TRAFFIC_LOSS: u64 = 200;
/// Car lengths within which another car is near, as lap history samples it.
pub const NEARBY_LENGTHS: f32 = 3.;
/// The field slows once the target is this much slower than it, in 1/10000
/// of the lap time, and stops finding the pace within it.
pub const SLOWER: i64 = 50;
/// The field speeds up only while the target is this much faster than it:
/// the room a player has to lap faster than the field without it following.
pub const FASTER: i64 = 100;
/// A trim holding the pace stops changing once the target has this many laps
/// left. One still finding it goes on: races are short, and the last lap is
/// often the first to follow a clean one.
pub const FREEZE_LAPS: u16 = 1;
/// Grip at or above this, in 1/10000 of fresh dry tyres on dry ground, needs
/// no correction where the probe measured no exponent for it.
pub const CLEAN_GRIP: u32 = 9_990;
/// The least of a lap, in 1/10000 of the probe's clean lap, a reading may
/// stand on: a sector or two say too little of the target's pace.
pub const COVER: i64 = 2_000;
/// The lap time the field is asked for is kept in this many parts of 1/10000
/// of the lap at skill 100, so a move too small for one skill point adds up.
const FINE: i64 = 1_000;
/// The estimator counts a lap as wet below 98% of the compound's dry grip.
/// The live observation uses the same compound-relative grip.
pub const WET_GRIP: u32 = 980_000;
const DRY_GRIP: u32 = 990_000;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Road {
    wet: u32,
    dry: u32,
    ticks: u32,
}

impl Road {
    fn sample(&mut self, water_grip: f32) {
        if self.ticks == u32::MAX {
            return;
        }
        let grip = (water_grip * 1_000_000.).round() as u32;
        self.wet += u32::from(grip < WET_GRIP);
        self.dry += u32::from(grip >= DRY_GRIP);
        self.ticks += 1;
    }

    fn write(self, out: &mut super::state_bytes::Writer) {
        for n in [self.wet, self.dry, self.ticks] {
            out.0.extend(n.to_le_bytes());
        }
    }

    fn read(input: &mut super::state_bytes::Reader, tick: u64) -> Result<Self> {
        let wet = u32::from_le_bytes(input.bytes()?);
        let dry = u32::from_le_bytes(input.bytes()?);
        let ticks = u32::from_le_bytes(input.bytes()?);
        ensure!(
            u64::from(wet) + u64::from(dry) <= u64::from(ticks) && u64::from(ticks) <= tick,
            "Invalid saved road observation"
        );
        Ok(Self { wet, dry, ticks })
    }
}

/// A lap-time response: (skill, 1/10000 slower than skill 100) knots joined by
/// straight lines, from skill 0 to 200.
pub type Curve = Vec<(u8, i32)>;

/// Generic response: mean slowdown of solo GR1 and GR2 AI at skills 0, 10, 20,
/// 50 and 75 against skill 100, measured with General and Formula on Mondega,
/// Sewring and Snoogy (native v46 skill assessment). Above 100 is an unmeasured
/// prior for the vehicle authority boost; a course's probe replaces it.
pub const GENERIC: [(u8, i32); 7] = [
    (0, 2475),
    (10, 2105),
    (20, 1885),
    (50, 1370),
    (75, 520),
    (100, 0),
    (200, -1000),
];

/// One in Q32 fixed point. The lap correction is integer only, so every
/// machine corrects a lap alike.
const ONE: i64 = 1 << 32;
/// ln 2 in Q32.
const LN2: i64 = 2_977_044_472;

/// ln(permyriad / 10000) in Q32, for 1..=10000.
fn ln(permyriad: u32) -> i64 {
    // Double into (0.5, 1] before scaling, so every input keeps full
    // precision.
    let mut value = i64::from(permyriad.clamp(1, 10_000));
    let mut halvings = 0;
    while value * 2 <= 10_000 {
        value *= 2;
        halvings += 1;
    }
    let x = (value << 32) / 10_000;
    // ln x = 2 atanh z with z = (x - 1) / (x + 1), and |z| <= 1/3 here.
    let z = (i128::from(x - ONE) << 32) / i128::from(x + ONE);
    let square = (z * z) >> 32;
    let (mut term, mut sum) = (z, 0);
    for n in 0..24 {
        sum += term / (2 * n + 1);
        term = (term * square) >> 32;
    }
    2 * sum as i64 - halvings * LN2
}

/// e^y in Q32, for y <= 0.
fn exp(y: i64) -> i64 {
    let y = y.clamp(-32 * LN2, 0);
    let halvings = -y / LN2;
    if halvings >= 32 {
        return 0;
    }
    let rest = i128::from(y + halvings * LN2);
    let (mut term, mut sum) = (i128::from(ONE), i128::from(ONE));
    for n in 1..24 {
        term = ((term * rest) >> 32) / n;
        sum += term;
    }
    (sum >> halvings) as i64
}

/// Response at a skill along a curve, held at its ends.
pub fn interpolate(curve: &[(u8, i32)], skill: u8) -> i64 {
    let skill = i64::from(skill);
    let mut value = curve.first().map_or(0, |knot| i64::from(knot.1));
    for pair in curve.windows(2) {
        let (start, low) = (i64::from(pair[0].0), i64::from(pair[0].1));
        let (end, high) = (i64::from(pair[1].0), i64::from(pair[1].1));
        if skill <= start {
            return low;
        }
        if skill <= end {
            return low + (high - low) * (skill - start) / (end - start);
        }
        value = high;
    }
    value
}

/// A usable curve spans 0..=200 with rising skills and never slows down as
/// skill rises.
pub fn valid(curve: &[(u8, i32)]) -> bool {
    (2..=32).contains(&curve.len())
        && curve[0].0 == 0
        && curve[curve.len() - 1].0 == 200
        && curve
            .windows(2)
            .all(|pair| pair[0].0 < pair[1].0 && pair[0].1 >= pair[1].1)
        && curve.iter().all(|knot| (-9_000..=30_000).contains(&knot.1))
}

/// Skill whose response is nearest `pace`; where the curve is flat, the one
/// nearest `from`.
pub fn nearest(curve: &[(u8, i32)], pace: i64, from: u8) -> u8 {
    (0..=200u8)
        .min_by_key(|skill| {
            (
                (interpolate(curve, *skill) - pace).abs(),
                skill.abs_diff(from),
            )
        })
        .unwrap_or(from)
}

pub fn response(skill: u8) -> i64 {
    interpolate(&GENERIC, skill.min(200))
}

/// Usable sector shares: none, or one for every line of a course with two
/// to 255 of them, each with a share and all adding up to 10000.
pub fn splits(shares: &[u16]) -> bool {
    shares.is_empty()
        || ((2..=255).contains(&shares.len())
            && shares.iter().all(|share| *share > 0)
            && shares.iter().map(|share| u32::from(*share)).sum::<u32>() == 10_000)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Config {
    /// Largest lap-time change towards a faster field and towards a slower
    /// one, in 1/10000 of the reference skill's lap time: 1..=MAX_LIMIT.
    /// Lap time, not skill, bounds the trim, because a course may not respond
    /// to skill over a wide range.
    pub limits: [u16; 2],
    /// While finding the pace, how often a lap of the target's lines halves
    /// the difference to the field, either way: 1..=4. 0 where the round's
    /// estimate is sure: the pace is taken for found and held from the start.
    pub find: u8,
    /// Finding rate for an uncertain wet stint, independent of dry history.
    pub wet_find: u8,
    /// While holding the pace, the largest lap-time change towards a slower
    /// field per lap, in 1/10000; half of it towards a faster one.
    pub hold: u16,
    /// Human slot whose pace the field follows.
    pub target: usize,
    /// AI skill meant to match the target's lap pace in this field.
    pub reference: u8,
    /// Learned wet difference shared across this player's courses and cars.
    pub wet_skill: i8,
    /// The probe's clean lap at skill 100 in the target's car, in ticks.
    pub lap: u32,
    /// Each sector's share of that lap in 1/10000, the finish line's last.
    /// Empty where the probe timed none, or not the lines this race times:
    /// only a whole lap is then read.
    pub splits: Vec<u16>,
    /// Lap time by skill on this course in the target's car, as probed.
    pub curve: Curve,
    /// What a lap's tyre and water parts of grip cost, as the probe measured
    /// them: `lap = clean lap × grip^-k`, with `k` in 1/1000. None where the
    /// probe measured none: sectors that lost that part of grip are then no
    /// evidence.
    pub exponents: [Option<u16>; 2],
}

impl Config {
    /// Lap time of the reference skill moved by a trim, in 1/10000 of the
    /// lap time at skill 100.
    fn pace(&self, trim: i8) -> i64 {
        let skill = (i16::from(self.reference) + i16::from(trim)).clamp(0, 200);
        10_000 + interpolate(&self.curve, skill as u8)
    }

    /// The fastest and slowest lap the field may be asked for, in `FINE`
    /// parts.
    fn range(&self) -> (i64, i64) {
        let base = self.pace(0) * FINE;
        (
            base - base * i64::from(self.limits[0]) / 10_000,
            base + base * i64::from(self.limits[1]) / 10_000,
        )
    }

    /// The live correction has its full budget around the learned target.
    /// The absolute safety limit still applies to their combined lap time.
    fn closest(&self, aim: i64, wet: i64, current: i8) -> i8 {
        let base = self.pace(0) * FINE;
        let hard = base * i64::from(MAX_LIMIT) / 10_000;
        let factor = 10_000 + wet;
        let (low, high) = self.range();
        let fastest = (low * factor / 10_000).clamp(base - hard, base + hard);
        let slowest = (high * factor / 10_000).clamp(base - hard, base + hard);
        let asked = (aim * factor / 10_000).clamp(fastest, slowest);
        // On steep curves a single skill point can span the whole window.
        // Prefer points inside it, then the closest available point.
        let rank = |pace: i64| {
            let fine = pace * FINE;
            (
                fine.abs_diff(fine.clamp(fastest, slowest)),
                fine.abs_diff(asked),
            )
        };
        let mut pace = self.pace(current);
        let direction = (pace * FINE - asked).signum() as i8;
        let mut best = current;
        let mut score = rank(pace);
        let mut candidate = current;
        while pace * FINE != asked && (pace * FINE - asked).signum() == i64::from(direction) {
            candidate += direction;
            if candidate.unsigned_abs() > MAX_TRIM as u8 {
                break;
            }
            pace = self.pace(candidate);
            if (pace * FINE - base).abs() > hard {
                break;
            }
            let next = rank(pace);
            if next < score {
                best = candidate;
                score = next;
            }
        }
        best
    }

    /// The clean time a time of `ticks` stands for, given its mean grip parts
    /// in 1/10000. None where it lost grip the probe measured no cost for.
    fn clean(&self, ticks: u32, grip: [u32; 2]) -> Option<u32> {
        let mut log = 0;
        for (part, exponent) in grip.into_iter().zip(self.exponents) {
            match exponent {
                Some(exponent) => log += i64::from(exponent) * ln(part) / 1_000,
                None if part < CLEAN_GRIP => return None,
                None => {}
            }
        }
        u32::try_from((u128::from(ticks) * exp(log) as u128 + (1 << 31)) >> 32)
            .ok()
            .filter(|ticks| *ticks > 0)
    }
}

/// One usable time through a sector, corrected to clean ticks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Sample {
    ticks: u32,
    traffic: bool,
}

/// The target's recent usable times through one sector, oldest first.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Sector {
    samples: [Sample; WINDOW],
    count: u8,
}

impl Sector {
    fn push(&mut self, sample: Sample) {
        if usize::from(self.count) == WINDOW {
            self.samples.rotate_left(1);
            self.count -= 1;
        }
        self.samples[usize::from(self.count)] = sample;
        self.count += 1;
    }

    /// The sector's pace: the median of its recent times without those an
    /// incident slowed, halfway between two. The faster of two would add up
    /// to a lap of best sectors, faster than any the target drove. Times in
    /// clear air are preferred; without any, those in traffic are the pace.
    /// A pace that stays slow becomes the pace once the faster times leave
    /// the window.
    fn pace(&self) -> Option<u32> {
        let recent = &self.samples[..usize::from(self.count)];
        let traffic = recent.iter().all(|sample| sample.traffic);
        let mut kept = [u32::MAX; WINDOW];
        let mut count = 0;
        for sample in recent.iter().filter(|sample| traffic || !sample.traffic) {
            kept[count] = sample.ticks;
            count += 1;
        }
        if count == 0 {
            return None;
        }
        kept.sort_unstable();
        let limit = u64::from(kept[0]) * (10_000 + INCIDENT as u64) / 10_000;
        let within = kept[..count].partition_point(|ticks| u64::from(*ticks) <= limit);
        Some(((u64::from(kept[(within - 1) / 2]) + u64::from(kept[within / 2])) / 2) as u32)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Trim {
    config: Option<Config>,
    /// Timing lines per lap: every checkpoint, the finish line last.
    gates: usize,
    value: i8,
    /// The lap time the reference skill is asked for, in `FINE` parts of
    /// 1/10000 of the lap at skill 100.
    aim: i64,
    /// Full and current wet changes in 1/10000 of the dry target lap.
    full_wet: i64,
    wet: i64,
    /// Sum of the wet change over the sector, including transitions.
    wet_sum: i64,
    wet_road: bool,
    road: Road,
    /// Most recent traversal per timing sector; repeated laps replace it.
    course: Vec<Road>,
    other_sectors: Vec<Sector>,
    finished: bool,
    /// Saved residual and confidence for the other conditions in this race.
    other_aim: Option<i64>,
    other_found: bool,
    other_readings: u16,
    /// Holding the pace; finding it until then.
    found: bool,
    /// Readings that could move the field while finding the pace.
    readings: u16,
    /// Consecutive readings that showed the target faster than the field by
    /// more than `FASTER`.
    faster: u16,
    /// Timing lines the target has crossed, the current sector's start and
    /// whether that sector is already unusable.
    passed: u32,
    sector_start: Option<u64>,
    spoiled: bool,
    /// The target's tyre and water grip over the current sector, summed per
    /// tick in 1/10000, the ticks summed and those near another car.
    grip: [u64; 2],
    grip_ticks: u32,
    near: u32,
    /// One row per sector, the one ending on the finish line last.
    sectors: Vec<Sector>,
}

impl Trim {
    pub fn disabled() -> Self {
        Self {
            config: None,
            gates: 0,
            value: 0,
            aim: 0,
            full_wet: 0,
            wet: 0,
            wet_sum: 0,
            wet_road: false,
            road: Road::default(),
            course: Vec::new(),
            other_sectors: Vec::new(),
            finished: false,
            other_aim: None,
            other_found: false,
            other_readings: 0,
            found: false,
            readings: 0,
            faster: 0,
            passed: 0,
            sector_start: None,
            spoiled: false,
            grip: [0; 2],
            grip_ticks: 0,
            near: 0,
            sectors: Vec::new(),
        }
    }

    /// `gates` are the course's timing lines. A course without checkpoints
    /// has one sector, the lap.
    pub fn new(config: Option<Config>, count: usize, gates: usize) -> Result<Self> {
        let Some(mut config) = config else {
            return Ok(Self::disabled());
        };
        let gates = gates.max(1);
        ensure!(
            splits(&config.splits),
            "Invalid AI skill trim sector shares"
        );
        if config.splits.len() != gates {
            config.splits.clear();
        }
        ensure!(
            config
                .limits
                .iter()
                .all(|limit| (1..=MAX_LIMIT).contains(limit))
                && config.find <= 4
                && config.wet_find <= 4
                && (1..=MAX_LIMIT).contains(&config.hold)
                && config.target < count
                && config.wet_skill.unsigned_abs() <= MAX_TRIM as u8
                && config.reference <= 200
                && config.lap > 0
                && gates <= 255
                && valid(&config.curve)
                && config.exponents.iter().flatten().all(|k| *k <= 1_000),
            "Invalid AI skill trim configuration"
        );
        Ok(Self {
            full_wet: ((config.pace(config.wet_skill) - config.pace(0)) * 10_000 / config.pace(0))
                .clamp(-i64::from(MAX_LIMIT), i64::from(MAX_LIMIT)),
            aim: config.pace(0) * FINE,
            found: config.find == 0,
            other_found: config.wet_find == 0,
            config: Some(config),
            gates,
            sectors: vec![Sector::default(); gates],
            other_sectors: vec![Sector::default(); gates],
            course: vec![Road::default(); if gates == 1 { 4 } else { gates }],
            ..Self::disabled()
        })
    }

    pub(super) fn wet_sectors(&self) -> bool {
        self.wet_road
            && self
                .config
                .as_ref()
                .is_some_and(|config| config.exponents[1].is_some())
    }

    pub(super) fn finished(&self) -> bool {
        self.finished
    }

    pub(super) fn seed_road(&mut self, grip: f32) {
        self.switch_stint(grip < WET_GRIP as f32 / 1_000_000.);
        self.wet = if self.wet_road { self.full_wet } else { 0 };
        self.update_value();
    }

    fn switch_stint(&mut self, wet: bool) -> bool {
        if self.wet_road == wet {
            return false;
        }
        self.wet_road = wet;
        // With no water calibration wet sectors cannot estimate pace. Keep
        // the current finding state and its assist until usable sectors return.
        if self.config.as_ref().unwrap().exponents[1].is_some() {
            self.aim = self.other_aim.replace(self.aim).unwrap_or(self.aim);
            std::mem::swap(&mut self.found, &mut self.other_found);
            std::mem::swap(&mut self.readings, &mut self.other_readings);
            std::mem::swap(&mut self.sectors, &mut self.other_sectors);
            self.faster = 0;
        }
        true
    }

    /// Count each part of the course once. A brief, deep grip loss cannot
    /// outweigh the rest of a sector or count a second time on the next lap.
    fn finish_road(&mut self, index: usize, usable: bool) -> bool {
        let road = std::mem::take(&mut self.road);
        if !usable || road.ticks == 0 {
            return false;
        }
        self.course[index] = road;
        let mut evidence = 0u64;
        let mut ticks = 0u64;
        for sector in &self.course {
            evidence += u64::from(if self.wet_road {
                sector.dry
            } else {
                sector.wet
            });
            ticks += u64::from(sector.ticks);
        }
        ticks >= 100 && evidence * 3 >= ticks * 2 && self.switch_stint(!self.wet_road)
    }

    fn observe_grip(&mut self, grip: f32) -> bool {
        let mut switched = false;
        if self.spoiled {
            self.road = Road::default();
        } else {
            self.road.sample(grip);
            // With no intermediate lines, sample four intervals per probed lap.
            // Weather can then change before the finish even in a one-lap race.
            if self.gates == 1
                && self.road.ticks >= (self.config.as_ref().unwrap().lap / 4).max(100)
            {
                self.course.rotate_left(1);
                switched = self.finish_road(self.course.len() - 1, true);
                if switched {
                    self.sector_start = None;
                }
            }
        }
        let target = if self.wet_road { self.full_wet } else { 0 };
        if self.wet == target {
            return switched && self.update_value();
        }
        // Ease the learned allowance in or out over at most one second.
        let step = (self.full_wet.abs() + 99) / 100;
        self.wet += (target - self.wet).clamp(-step, step);
        self.update_value()
    }

    /// Correction every AI drives with.
    pub fn value(&self) -> i8 {
        self.value
    }

    /// Whether this race has an in-race adjustment at all.
    pub fn enabled(&self) -> bool {
        self.config.is_some()
    }

    /// Still finding the target's pace, as every trim is until it holds it.
    pub fn finding(&self) -> bool {
        self.config.is_some() && !self.found
    }

    /// The skill an AI drives with: the trim may take it above 100, where
    /// its laps set no record.
    pub fn apply(&self, skill: u8) -> u8 {
        (i16::from(skill) + i16::from(self.value)).clamp(0, 200) as u8
    }

    pub fn spoil(&mut self, slot: usize) {
        if self.config.as_ref().is_some_and(|c| c.target == slot) {
            self.spoiled = true;
        }
    }

    /// The target crossed a line: the sector that ended and its time,
    /// corrected by its grip, unless it was no usable sector. The next one
    /// starts. The race's first sector starts on the grid and is never usable.
    fn finish_sector(
        &mut self,
        tick: u64,
        passed: u32,
        consecutive: bool,
    ) -> Option<(usize, Sample)> {
        let config = self.config.as_ref()?;
        let index = (passed as usize + self.gates - 1) % self.gates;
        let ticks = self
            .sector_start
            .filter(|_| consecutive && !self.spoiled)
            .and_then(|start| u32::try_from(tick - start).ok())
            .filter(|ticks| *ticks > 0);
        let summed = u64::from(self.grip_ticks);
        let grip = (summed > 0).then(|| self.grip.map(|sum| (sum / summed) as u32));
        let near = u64::from(self.near);
        let traffic = near * 10_000 > TRAFFIC * summed;
        let sample = ticks
            .zip(grip)
            .and_then(|(ticks, grip)| config.clean(ticks, grip))
            .and_then(|ticks| {
                // Alone the target would have been a little faster.
                let alone = u128::from(ticks) * u128::from(10_000 * summed - TRAFFIC_LOSS * near)
                    / u128::from(10_000 * summed);
                // Remove the wet allowance already applied to the field, so
                // the live reading measures only the remaining difference.
                let ticks = alone * 10_000 / (10_000 + self.wet_sum / summed as i64) as u128;
                u32::try_from(ticks).ok().map(|ticks| {
                    (
                        index,
                        Sample {
                            ticks: ticks.max(1),
                            traffic,
                        },
                    )
                })
            });
        self.passed = passed;
        self.sector_start = Some(tick);
        self.spoiled = false;
        self.grip = [0; 2];
        self.wet_sum = 0;
        self.grip_ticks = 0;
        self.near = 0;
        sample
    }

    /// The lap the target's sectors add up to, in `FINE` parts of 1/10000 of
    /// the lap at skill 100, and the share of the lap it stands on in
    /// 1/10000. Sectors without a time yet are left out with their share of
    /// the probe's lap, so the reading is the lap the driven part implies.
    /// A sector with one time has no earlier one to show an incident by: it
    /// is left out too where it is `INCIDENT` slower against the probe's
    /// sector than the target's median sector is, as a mistake on the
    /// opening lap is. None below `COVER` or with fewer than three sectors
    /// of a lap timed, and until every sector has a time where the probe
    /// timed none.
    fn reading(&self) -> Option<(i64, i64)> {
        let config = self.config.as_ref()?;
        let lap = i64::from(config.lap);
        if config.splits.is_empty() {
            let mut ticks = 0;
            for sector in &self.sectors {
                ticks += i64::from(sector.pace()?);
            }
            return Some((ticks * 10_000 * FINE / lap, 10_000));
        }
        // Each timed sector's pace, share of the probe's lap, pace against
        // that share and whether one time alone shows it.
        let timed: Vec<(i64, i64, i64, bool)> = self
            .sectors
            .iter()
            .zip(&config.splits)
            .filter_map(|(sector, share)| {
                let (pace, share) = (i64::from(sector.pace()?), i64::from(*share));
                Some((pace, share, pace * 1_000_000 / share, sector.count == 1))
            })
            .collect();
        // Two sectors cannot say which of them is the odd one, so part of a
        // lap is read from three.
        if timed.len() < 3 && timed.len() < self.sectors.len() {
            return None;
        }
        let mut against: Vec<i64> = timed.iter().map(|sector| sector.2).collect();
        against.sort_unstable();
        let limit = if against.len() < 3 {
            i64::MAX
        } else {
            against[(against.len() - 1) / 2] * (10_000 + INCIDENT) / 10_000
        };
        let (mut ticks, mut cover) = (0, 0);
        for (pace, share, against, lone) in timed {
            if !lone || against <= limit {
                ticks += pace;
                cover += share;
            }
        }
        (cover >= COVER).then(|| (ticks * 10_000 * 10_000 * FINE / (lap * cover), cover))
    }

    /// Move towards the trim that makes the reference skill lap like the
    /// target. The field slows to a slower target's pace, and speeds up to
    /// `FASTER` short of a faster one's.
    fn evaluate(&mut self) -> bool {
        let Some(config) = &self.config else {
            return false;
        };
        let Some((pace, cover)) = self.reading() else {
            return false;
        };
        let (fastest, slowest) = config.range();
        let gates = self.gates as i64;
        // 1/10000 of the reference skill's lap, in `FINE` parts.
        let unit = config.pace(0) * FINE / 10_000;
        // How far the field is asked to move: positive towards a slower one.
        let error = if pace - self.aim > SLOWER * unit {
            pace.min(slowest) - self.aim
        } else if pace - self.aim < -FASTER * unit {
            (pace + FASTER * unit).max(fastest) - self.aim
        } else {
            0
        };
        let mut aim = self.aim;
        if !self.found {
            // The same share of what remains at every line, either way: a
            // lap of lines halves it `find` times. A reading that stands on
            // part of a lap moves the field by that part of it.
            let rate = if self.wet_sectors() {
                config.wet_find
            } else {
                config.find
            };
            let keep = exp(-i64::from(rate) * LN2 / gates);
            let step = error - ((i128::from(error) * i128::from(keep)) >> 32) as i64;
            aim += step * cover / 10_000;
            if cover == 10_000 {
                self.readings = self.readings.saturating_add(1);
                // One reading near the field is no pace found: the opening
                // lap in the pack hides a faster player until a lap of lines
                // shows them.
                let readings = i64::from(self.readings);
                self.found = (readings >= gates
                    && (error - (aim - self.aim)).abs() <= SLOWER * unit)
                    || readings >= 2 * gates;
            }
        } else if error > 0 {
            self.faster = 0;
            aim += error.min(i64::from(config.hold) * unit / gates);
        } else if error < 0 {
            // Only a pace held for a whole lap of lines raises the field.
            self.faster = self.faster.saturating_add(1);
            if i64::from(self.faster) >= gates {
                aim += error.max(-i64::from(config.hold) * unit / (2 * gates));
            }
        } else {
            self.faster = 0;
        }
        self.aim = aim.clamp(fastest, slowest);
        self.update_value()
    }

    fn update_value(&mut self) -> bool {
        let config = self.config.as_ref().unwrap();
        let value = config.closest(self.aim, self.wet, self.value);
        let changed = value != self.value;
        self.value = value;
        changed
    }

    pub fn state_bytes(&self) -> Vec<u8> {
        let mut out = super::state_bytes::Writer::default();
        out.bool(self.config.is_some());
        if let Some(config) = &self.config {
            for limit in config.limits {
                out.0.extend(limit.to_le_bytes());
            }
            out.0.extend([config.find, config.wet_find]);
            out.0.extend(config.hold.to_le_bytes());
            out.usize(config.target);
            out.0.push(config.reference);
            out.0.extend(config.wet_skill.to_le_bytes());
            out.0.extend(config.lap.to_le_bytes());
            out.0.push(config.splits.len() as u8);
            for share in &config.splits {
                out.0.extend(share.to_le_bytes());
            }
            out.0.push(config.curve.len() as u8);
            for (skill, value) in &config.curve {
                out.0.push(*skill);
                out.0.extend(value.to_le_bytes());
            }
            for exponent in config.exponents {
                out.bool(exponent.is_some());
                out.0.extend(exponent.unwrap_or(0).to_le_bytes());
            }
            out.usize(self.gates);
            out.0.extend(self.value.to_le_bytes());
            out.0.extend(self.aim.to_le_bytes());
            out.0.extend(self.wet.to_le_bytes());
            out.0.extend(self.wet_sum.to_le_bytes());
            out.bool(self.wet_road);
            out.bool(self.finished);
            self.road.write(&mut out);
            for sector in &self.course {
                sector.write(&mut out);
            }
            out.optional_u64(self.other_aim.map(|aim| aim as u64));
            out.bool(self.other_found);
            out.0.extend(self.other_readings.to_le_bytes());
            out.bool(self.found);
            out.0.extend(self.readings.to_le_bytes());
            out.0.extend(self.faster.to_le_bytes());
            out.0.extend(self.passed.to_le_bytes());
            out.optional_u64(self.sector_start);
            out.bool(self.spoiled);
            for sum in self.grip {
                out.u64(sum);
            }
            out.0.extend(self.grip_ticks.to_le_bytes());
            out.0.extend(self.near.to_le_bytes());
            for sector in self.sectors.iter().chain(&self.other_sectors) {
                out.0.push(sector.count);
                for sample in sector.samples {
                    out.0.extend(sample.ticks.to_le_bytes());
                    out.bool(sample.traffic);
                }
            }
        }
        out.0
    }

    /// Restore mutable state into a trim configured from the captured round.
    pub(super) fn restore(
        &mut self,
        input: &mut super::state_bytes::Reader,
        tick: u64,
    ) -> Result<()> {
        ensure!(
            input.bool()? == self.config.is_some(),
            "Saved AI skill trim mode differs"
        );
        let Some(config) = self.config.clone() else {
            return Ok(());
        };
        let limits = [
            u16::from_le_bytes(input.bytes()?),
            u16::from_le_bytes(input.bytes()?),
        ];
        let [find, wet_find] = input.bytes()?;
        let hold = u16::from_le_bytes(input.bytes()?);
        let target = input.usize()?;
        let [reference] = input.bytes()?;
        let wet_skill = i8::from_le_bytes(input.bytes()?);
        let lap = u32::from_le_bytes(input.bytes()?);
        let [lines] = input.bytes()?;
        let mut splits = Vec::with_capacity(usize::from(lines));
        for _ in 0..lines {
            splits.push(u16::from_le_bytes(input.bytes()?));
        }
        let [knots] = input.bytes()?;
        let mut curve = Curve::with_capacity(usize::from(knots));
        for _ in 0..knots {
            let [skill] = input.bytes()?;
            curve.push((skill, i32::from_le_bytes(input.bytes()?)));
        }
        let mut exponents = [None; 2];
        for exponent in &mut exponents {
            let known = input.bool()?;
            let value = u16::from_le_bytes(input.bytes()?);
            *exponent = known.then_some(value);
        }
        ensure!(
            (Config {
                limits,
                find,
                wet_find,
                hold,
                target,
                reference,
                wet_skill,
                lap,
                splits,
                curve,
                exponents
            }) == config
                && input.usize()? == self.gates,
            "Saved AI skill trim configuration differs"
        );
        let value = i8::from_le_bytes(input.bytes()?);
        let aim = i64::from_le_bytes(input.bytes()?);
        let wet = i64::from_le_bytes(input.bytes()?);
        let wet_sum = i64::from_le_bytes(input.bytes()?);
        let wet_road = input.bool()?;
        let finished = input.bool()?;
        let road = Road::read(input, tick)?;
        let course = (0..self.course.len())
            .map(|_| Road::read(input, tick))
            .collect::<Result<Vec<_>>>()?;
        ensure!(
            course.iter().map(|s| u64::from(s.ticks)).sum::<u64>() + u64::from(road.ticks) <= tick,
            "Saved road observations exceed elapsed ticks"
        );
        let wet_feedback = wet_road && config.exponents[1].is_some();
        let other_aim = input.optional_u64()?.map(|aim| aim as i64);
        let other_found = input.bool()?;
        let other_readings = u16::from_le_bytes(input.bytes()?);
        let found = input.bool()?;
        let readings = u16::from_le_bytes(input.bytes()?);
        let faster = u16::from_le_bytes(input.bytes()?);
        let (fastest, slowest) = config.range();
        let base = config.pace(0) * FINE;
        ensure!(
            value.unsigned_abs() <= MAX_TRIM as u8
                && (config.pace(value) * FINE - base).abs() <= base * i64::from(MAX_LIMIT) / 10_000
                && (self.full_wet.min(0)..=self.full_wet.max(0)).contains(&wet)
                && other_aim.is_none_or(|aim| (fastest..=slowest).contains(&aim))
                && (!wet_feedback || other_aim.is_some())
                && (found
                    || (if wet_feedback {
                        config.wet_find
                    } else {
                        config.find
                    }) > 0)
                && (other_found
                    || (if wet_feedback {
                        config.find
                    } else {
                        config.wet_find
                    }) > 0)
                && (fastest..=slowest).contains(&aim)
                && config.closest(aim, wet, value) == value,
            "Invalid saved AI skill trim"
        );
        let passed = u32::from_le_bytes(input.bytes()?);
        let sector_start = input.optional_u64()?;
        let spoiled = input.bool()?;
        let grip = [input.u64()?, input.u64()?];
        let grip_ticks = u32::from_le_bytes(input.bytes()?);
        let near = u32::from_le_bytes(input.bytes()?);
        ensure!(
            sector_start.is_none_or(|start| start <= tick)
                && grip
                    .iter()
                    .all(|sum| *sum <= u64::from(grip_ticks) * 10_000)
                && (self.full_wet.min(0) * i64::from(grip_ticks)
                    ..=self.full_wet.max(0) * i64::from(grip_ticks))
                    .contains(&wet_sum)
                && near <= grip_ticks
                && u64::from(grip_ticks) <= tick,
            "Invalid saved AI skill trim sector"
        );
        let mut sectors = Vec::with_capacity(self.gates);
        for _ in 0..2 * self.gates {
            let [count] = input.bytes()?;
            let mut sector = Sector {
                count,
                ..Sector::default()
            };
            for sample in &mut sector.samples {
                sample.ticks = u32::from_le_bytes(input.bytes()?);
                sample.traffic = input.bool()?;
            }
            ensure!(
                usize::from(count) <= WINDOW
                    && sector.samples.iter().enumerate().all(|(i, sample)| {
                        if i < usize::from(count) {
                            sample.ticks > 0
                        } else {
                            *sample == Sample::default()
                        }
                    }),
                "Invalid saved AI skill trim times"
            );
            sectors.push(sector);
        }
        self.value = value;
        self.aim = aim;
        self.wet = wet;
        self.wet_sum = wet_sum;
        self.wet_road = wet_road;
        self.finished = finished;
        self.road = road;
        self.course = course;
        self.other_aim = other_aim;
        self.other_found = other_found;
        self.other_readings = other_readings;
        self.found = found;
        self.readings = readings;
        self.faster = faster;
        self.passed = passed;
        self.sector_start = sector_start;
        self.spoiled = spoiled;
        self.grip = grip;
        self.grip_ticks = grip_ticks;
        self.near = near;
        self.other_sectors = sectors.split_off(self.gates);
        self.sectors = sectors;
        Ok(())
    }
}

/// Whether another car is within `NEARBY_LENGTHS` of the slot, by the longer
/// car's length, as lap history samples traffic.
fn near(world: &World, slot: usize) -> bool {
    let own = world.cars[slot].state.vec(0x58);
    let length = world.cars[slot].param(0x18) * 2.;
    world.cars.iter().enumerate().any(|(other, car)| {
        if other == slot {
            return false;
        }
        let radius = NEARBY_LENGTHS * length.max(car.param(0x18) * 2.);
        let position = car.state.vec(0x58);
        let [x, y, z] = [0, 1, 2].map(|axis| own[axis] - position[axis]);
        x * x + y * y + z * z <= radius * radius
    })
}

/// Sectors containing pit service are not pace evidence. Every tick adds the
/// target's tyre grip to its sector's, and counts a tick near another car.
pub fn advance(world: &mut World) {
    let Some(target) = world
        .skill_randomisation
        .trim
        .config
        .as_ref()
        .map(|config| config.target)
    else {
        return;
    };
    if world.skill_randomisation.trim.finished || world.cars[target].state.raw[2] == 2 {
        return;
    }
    let grip = super::tyres::car_grip(world, target);
    let serviced = world
        .pit_traffic
        .as_ref()
        .is_some_and(|traffic| traffic.service(target).is_some())
        || world
            .pits
            .iter()
            .any(|pit| super::pits::owner(pit) == Some(target));
    // Ghosted cars cost each other nothing, as lap history has it.
    let near = !world.hotlap && near(world, target);
    let permyriad = |part: f32| (part.clamp(0., 1.) * 10_000.).round() as u64;
    let trim = &mut world.skill_randomisation.trim;
    trim.spoiled |= serviced;
    let changed = trim.observe_grip(grip.water);
    trim.wet_sum += trim.wet;
    trim.grip[0] += permyriad(grip.tyre);
    trim.grip[1] += permyriad(grip.water);
    trim.grip_ticks = trim.grip_ticks.saturating_add(1);
    trim.near += u32::from(near && trim.near < trim.grip_ticks);
    if changed {
        for slot in 0..world.cars.len() {
            super::skill_randomisation::refresh(world, slot);
        }
    }
}

/// Feed tick-aligned completed lap counts and gates passed on the current
/// lap from race scoring. Each of the target's lines times a sector and
/// evaluates the trim, which every AI adopts at once. A context without
/// gates is valid only before any car has completed a lap.
pub fn observe(
    world: &mut World,
    completed: &[u16],
    gates: &[u16],
    laps: u16,
    finished: &[bool],
) -> Result<()> {
    let tick = world.tick;
    let trim = &mut world.skill_randomisation.trim;
    let Some(target) = trim.config.as_ref().map(|config| config.target) else {
        return Ok(());
    };
    ensure!(
        trim.gates == 1 || !gates.is_empty() || completed.iter().all(|laps| *laps == 0),
        "AI skill trim requires checkpoint progress"
    );
    let done = completed[target];
    trim.finished |= finished.get(target).copied().unwrap_or(done >= laps)
        || world.cars[target].state.raw[2] == 2;
    if trim.finished {
        return Ok(());
    }
    let gate = gates.get(target).filter(|_| trim.gates > 1).copied();
    let passed = u32::from(done) * trim.gates as u32 + u32::from(gate.unwrap_or(0));
    if passed == trim.passed {
        return Ok(());
    }
    // A count that jumps is a continuation, not a crossing.
    let consecutive = passed == trim.passed + 1;
    let index = (passed as usize + trim.gates - 1) % trim.gates;
    let switched = trim.gates > 1 && trim.finish_road(index, consecutive && !trim.spoiled);
    let sample = trim.finish_sector(tick, passed, consecutive);
    let mut changed = false;
    if switched {
        // The sector that confirmed the change straddles the two targets.
        changed = trim.update_value();
    } else if let Some((index, sample)) = sample {
        trim.sectors[index].push(sample);
        if !trim.found || laps.saturating_sub(done) > FREEZE_LAPS {
            changed = trim.evaluate();
        }
    }
    if changed {
        for slot in 0..world.cars.len() {
            super::skill_randomisation::refresh(world, slot);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The probe's clean lap at skill 100, and the lines a lap is timed at.
    const LAP: u32 = 2_400;
    const GATES: usize = 3;

    /// Medium on a well-known course: 3% faster, 6% slower.
    fn config() -> Config {
        Config {
            limits: [300, 600],
            find: 3,
            hold: 200,
            target: 0,
            reference: 90,
            wet_find: 3,
            wet_skill: 0,
            lap: LAP,
            splits: Vec::new(),
            curve: GENERIC.to_vec(),
            exponents: [Some(450), Some(520)],
        }
    }

    /// Authority enough to follow any player of these tests.
    fn wide() -> Config {
        Config {
            limits: [2_000, 2_000],
            ..config()
        }
    }

    fn trim(config: Config) -> Trim {
        Trim::new(Some(config), 3, GATES).unwrap()
    }

    /// The target crosses its next line `ticks` after the last one, with the
    /// tyre and water grip given in 1/10000 and `near` of the ticks beside
    /// another car. Returns the tick.
    fn cross(trim: &mut Trim, ticks: u32, grip: [u32; 2], near: u32) -> u64 {
        let tick = trim.sector_start.unwrap_or(0) + u64::from(ticks);
        trim.grip = grip.map(|part| u64::from(part) * u64::from(ticks));
        trim.grip_ticks = ticks;
        trim.wet_sum = trim.wet * i64::from(ticks);
        trim.near = near;
        let passed = trim.passed + 1;
        if let Some((index, sample)) = trim.finish_sector(tick, passed, true) {
            trim.sectors[index].push(sample);
            trim.evaluate();
        }
        tick
    }

    /// Sector ticks of a lap like `skill`'s on `curve`.
    fn sector(curve: &[(u8, i32)], skill: u8) -> u32 {
        ((10_000 + interpolate(curve, skill)) as u64 * u64::from(LAP) / 10_000 / GATES as u64)
            as u32
    }

    /// The human laps like the skill in `player` on `curve` for each lap,
    /// the opening lap first. Returns the trim after each line.
    fn race(trim: &mut Trim, curve: &[(u8, i32)], player: &[u8]) -> Vec<i8> {
        player
            .iter()
            .flat_map(|skill| [*skill; GATES])
            .map(|skill| {
                cross(trim, sector(curve, skill), [10_000; 2], 0);
                trim.value
            })
            .collect()
    }

    /// Lap time of the field's reference against the player's, in 1/10000.
    fn gap(config: &Config, trim: i8, player: u8) -> i64 {
        config.pace(trim) - 10_000 - interpolate(&config.curve, player)
    }

    #[test]
    fn fixed_point_logarithm_and_exponential_match_floating_point() {
        let q = |value: i64| value as f64 / ONE as f64;
        for permyriad in (1..=10_000).step_by(7).chain([1, 5_000, 9_999, 10_000]) {
            let expected = (f64::from(permyriad) / 10_000.).ln();
            assert!(
                (q(ln(permyriad)) - expected).abs() < 1e-8,
                "{permyriad}: {} {expected}",
                q(ln(permyriad))
            );
        }
        assert_eq!((ln(10_000), ln(0), exp(0)), (0, ln(1), ONE));
        for step in 0..=2_000 {
            let y = -(step as f64) / 100.;
            let expected = y.exp();
            let found = q(exp((y * ONE as f64) as i64));
            assert!((found - expected).abs() < 1e-8, "{y}: {found} {expected}");
        }
        assert_eq!(exp(i64::MIN), 0);
    }

    #[test]
    fn response_is_monotonic_and_flat_stretches_resolve_to_the_nearest_skill() {
        for skill in 1..=200 {
            assert!(response(skill) <= response(skill - 1));
        }
        // A flat stretch resolves to the skill nearest the starting point.
        let flat = [(0, 500), (88, 0), (100, 0), (200, -900)];
        assert_eq!(
            [80, 94, 120].map(|from| nearest(&flat, 0, from)),
            [88, 94, 100]
        );
        assert_eq!(nearest(&flat, -450, 0), 150);
    }

    #[test]
    fn a_sector_is_corrected_by_its_grip_to_the_clean_sector_it_stands_for() {
        let config = config();
        // The issue's example: 30% worn tyres cost 5% where k is 0.43.
        let worn = Config {
            exponents: [Some(430), None],
            ..config.clone()
        };
        let lap = (10_000. * 0.892f64.powf(-0.43)).round() as u32;
        assert!((10_500..10_510).contains(&lap), "{lap}");
        assert!(worn.clean(lap, [8_920, 10_000]).unwrap().abs_diff(10_000) <= 1);
        // Both parts, each by its own exponent.
        let expected = 2_000. * 0.82f64.powf(0.45) * 0.8f64.powf(0.52);
        let found = config.clean(2_000, [8_200, 8_000]).unwrap();
        assert!(
            (f64::from(found) - expected).abs() <= 1.,
            "{found} {expected}"
        );
        // Fresh tyres on a dry track are their own clean sector.
        assert_eq!(config.clean(2_000, [10_000, 10_000]), Some(2_000));
        // Water the probe never measured makes a sector no evidence, unless
        // it cost no grip worth measuring.
        assert_eq!(worn.clean(2_000, [8_200, 8_000]), None);
        assert_eq!(worn.clean(2_000, [10_000, CLEAN_GRIP]), Some(2_000));
        assert_eq!(worn.clean(2_000, [10_000, CLEAN_GRIP - 1]), None);
        // The sector's grip is its mean over the ticks summed. The race's
        // first sector starts on the grid and is no evidence.
        let mut trim = trim(config);
        assert_eq!(cross(&mut trim, 1_000, [8_200, 8_000], 0), 1_000);
        assert_eq!(trim.sectors, [Sector::default(); GATES]);
        cross(&mut trim, 2_000, [8_200, 8_000], 0);
        assert_eq!(trim.sectors[1].pace(), Some(found), "the second sector");
        assert_eq!(
            (trim.grip, trim.grip_ticks, trim.near, trim.passed),
            ([0; 2], 0, 0, 2)
        );
        assert_eq!(trim.sector_start, Some(3_000));
        // A sector without a grip sample, a spoiled one and one after a jump
        // in the count are no evidence either.
        assert_eq!(trim.finish_sector(5_000, 3, true), None);
        trim.grip_ticks = 1;
        trim.spoiled = true;
        assert_eq!(trim.finish_sector(6_000, 4, true), None);
        trim.grip_ticks = 1;
        assert_eq!(trim.finish_sector(7_000, 9, false), None);
        assert_eq!((trim.passed, trim.spoiled), (9, false));
    }

    #[test]
    fn the_first_reading_needs_every_sector_and_finds_the_pace_in_shares() {
        // The field was placed at 90; the player laps like skill 74, 3.4%
        // slower.
        let config = wide();
        let mut trim = trim(config.clone());
        let values = race(&mut trim, &GENERIC, &[74; 4]);
        // The opening lap's first sector starts on the grid, so every sector
        // has a time at the first line of the second lap.
        assert_eq!(values[..GATES], [0; GATES], "{values:?}");
        // How much faster than the player the field still laps.
        let ahead = |line: usize| -gap(&config, values[line], 74);
        let start = -gap(&config, 0, 74);
        assert!(start > 300, "{start}");
        // A lap of lines halves what remains three times: half at the first,
        // a quarter left at the second.
        assert!((ahead(GATES) * 2 - start).abs() <= 45, "{start} {values:?}");
        assert!(
            (ahead(GATES + 1) * 4 - start).abs() <= 90,
            "{start} {values:?}"
        );
        // It never jumps past the player, and holds once within the band.
        assert!(values.windows(2).all(|pair| pair[1] <= pair[0]));
        let settled = values.len() - 1;
        assert!(
            trim.found && (0..=SLOWER + 25).contains(&ahead(settled)),
            "{values:?}"
        );
        // Speeding up is found as fast, and stops `FASTER` short of the
        // player: skill 106 laps 2.7% faster.
        let mut faster = self::trim(config.clone());
        let values = race(&mut faster, &GENERIC, &[106; 8]);
        let behind = |line: usize| gap(&config, values[line], 106);
        let (start, first) = (gap(&config, 0, 106), behind(GATES));
        assert!(
            start > 250 && (first - (start - (start - FASTER) / 2)).abs() <= 45,
            "{start} {values:?}"
        );
        assert!(values.windows(2).all(|pair| pair[1] >= pair[0]));
        let last = behind(values.len() - 1);
        assert!(
            faster.found && (FASTER - 25..=FASTER + 25).contains(&last),
            "{values:?}"
        );
    }

    #[test]
    fn a_pace_the_opening_lap_hid_is_found_once_a_lap_of_lines_shows_it() {
        // The player follows the pack through the opening lap, 2% slower
        // than the field as cars in traffic are, then laps like skill 104,
        // 2.5% faster. The first
        // reading still holds two of the opening lap's sectors and sits
        // within the room a faster player is left.
        let config = wide();
        let mut trim = trim(config.clone());
        let (pack, clear) = (sector(&GENERIC, 90) * 102 / 100, sector(&GENERIC, 104));
        for _ in 0..GATES {
            cross(&mut trim, pack, [10_000; 2], pack);
        }
        cross(&mut trim, clear, [10_000; 2], 0);
        assert_eq!((trim.value, trim.readings, trim.found), (0, 1, false));
        // It keeps finding: the next lines raise the field at once, not
        // after a whole lap of them.
        cross(&mut trim, clear, [10_000; 2], 0);
        assert!(trim.value > 0 && !trim.found);
        cross(&mut trim, clear, [10_000; 2], 0);
        assert!(trim.value >= 2, "{}", trim.value);
        // A lap of readings later it holds, `FASTER` short of the player.
        let values = race(&mut trim, &GENERIC, &[104; 6]);
        let behind = gap(&config, *values.last().unwrap(), 104);
        assert!(
            trim.found && (FASTER - 25..=FASTER + 25).contains(&behind),
            "{values:?}"
        );
    }

    #[test]
    fn the_last_lap_freezes_a_pace_held_but_not_one_still_being_found() {
        // The target's next line `ticks` after the last, in a race of `laps`.
        fn cross(world: &mut World, ticks: u32, laps: u16) -> i8 {
            world.tick += u64::from(ticks);
            let trim = &mut world.skill_randomisation.trim;
            trim.grip = [u64::from(ticks) * 10_000; 2];
            trim.grip_ticks = ticks;
            let passed = trim.passed + 1;
            let completed = [(passed / GATES as u32) as u16, 0];
            let gates = [(passed % GATES as u32) as u16, 0];
            observe(world, &completed, &gates, laps, &[]).unwrap();
            world.skill_randomisation.trim.value()
        }
        let config = wide();
        // Three laps against a player far faster than the field: the first
        // reading comes on lap 2 and a lap of lines does not close it.
        let mut world = super::super::tyres::tests::world(2);
        world.skill_randomisation.trim = trim(config.clone());
        let fast = sector(&GENERIC, 200);
        let values: Vec<i8> = (0..3 * GATES).map(|_| cross(&mut world, fast, 3)).collect();
        assert!(
            values[GATES] > 0 && values.windows(2).all(|pair| pair[1] >= pair[0]),
            "{values:?}"
        );
        // It keeps finding at the last lap's lines.
        assert!(
            values[3 * GATES - 1] > values[2 * GATES] && values[2 * GATES] > values[2 * GATES - 1],
            "{values:?}"
        );
        // Six laps: the pace is found and held at 90, then the player laps
        // like 78, 2.5% slower. The field follows on lap 5 and stops where
        // it is once the last lap starts, still short of the player.
        let mut world = super::super::tyres::tests::world(2);
        world.skill_randomisation.trim = trim(config.clone());
        let mut values = Vec::new();
        for skill in [90, 90, 90, 78, 78, 78] {
            for _ in 0..GATES {
                values.push(cross(&mut world, sector(&GENERIC, skill), 6));
            }
        }
        let held = values[5 * GATES - 2];
        assert!(
            world.skill_randomisation.trim.found && held < 0,
            "{values:?}"
        );
        assert!(
            values[5 * GATES - 1..].iter().all(|value| *value == held),
            "{values:?}"
        );
        assert!(gap(&config, held, 78) < -SLOWER, "{values:?}");
    }

    /// A trim on a course of five lines whose probe spent the shares given
    /// in its sectors.
    fn timed(splits: [u16; 5]) -> (Config, Trim) {
        let config = Config {
            splits: splits.to_vec(),
            ..wide()
        };
        (config.clone(), Trim::new(Some(config), 3, 5).unwrap())
    }

    /// Sector ticks of a lap like `skill`'s through those shares.
    fn through(splits: [u16; 5], skill: u8) -> [u32; 5] {
        let lap = u64::from(sector(&GENERIC, skill)) * GATES as u64;
        splits.map(|share| (lap * u64::from(share) / 10_000) as u32)
    }

    #[test]
    fn the_probes_sector_times_read_the_part_of_a_lap_driven() {
        const SHARES: [u16; 5] = [1_500, 2_500, 2_000, 1_500, 2_500];
        // A player like skill 74 from the start, 3.4% slower than the field.
        let slow = through(SHARES, 74);
        let (_, mut trim) = timed(SHARES);
        // The grid sector is no time, and two sectors are too few to tell a
        // mistake from a pace.
        for ticks in &slow[..3] {
            cross(&mut trim, *ticks, [10_000; 2], 0);
        }
        assert_eq!((trim.reading(), trim.value), (None, 0));
        // Three are read as the lap their pace implies, and the field moves
        // by the part of a lap they cover.
        cross(&mut trim, slow[3], [10_000; 2], 0);
        let (pace, cover) = trim.reading().unwrap();
        assert_eq!(cover, 6_000);
        assert!((pace / FINE - 10_000 - response(74)).abs() <= 15, "{pace}");
        let first = trim.value;
        assert!((-8..0).contains(&first), "{first}");
        cross(&mut trim, slow[4], [10_000; 2], 0);
        assert_eq!(trim.reading().unwrap().1, 8_500);
        assert!(trim.value < first);
        // Part of a lap finds nothing for good: only whole laps count there.
        assert_eq!((trim.readings, trim.found), (0, false));
        cross(&mut trim, slow[0], [10_000; 2], 0);
        assert_eq!((trim.reading().unwrap().1, trim.readings), (10_000, 1));
        // Without the probe's sector times the same lines wait for a lap.
        let mut waiting = Trim::new(Some(wide()), 3, 5).unwrap();
        for ticks in slow {
            cross(&mut waiting, ticks, [10_000; 2], 0);
        }
        assert_eq!((waiting.reading(), waiting.value), (None, 0));
        cross(&mut waiting, slow[0], [10_000; 2], 0);
        assert!(waiting.reading().is_some_and(|reading| reading.1 == 10_000) && waiting.value < 0);
        // Three short sectors say too little.
        const SHORT: [u16; 5] = [4_000, 500, 500, 500, 4_500];
        let (_, mut trim) = timed(SHORT);
        for ticks in &through(SHORT, 74)[..4] {
            cross(&mut trim, *ticks, [10_000; 2], 0);
        }
        assert_eq!((trim.reading(), trim.value), (None, 0));
        // Shares for other lines than the race times are not used, and
        // shares that are no shares of a lap are rejected.
        let other = Trim::new(Some(timed(SHARES).0), 3, 4).unwrap();
        assert!(other.config.unwrap().splits.is_empty());
        for invalid in [vec![5_000, 4_000], vec![10_000], vec![6_000, 4_000, 0]] {
            let config = Config {
                splits: invalid,
                ..wide()
            };
            assert!(Trim::new(Some(config), 3, GATES).is_err());
        }
    }

    #[test]
    fn a_mistake_on_the_opening_lap_is_set_aside_against_the_probes_sectors() {
        // Five equal sectors. The player laps like the field, but loses 40%
        // of the second sector to a mistake on the opening lap.
        const SHARES: [u16; 5] = [2_000; 5];
        let (config, mut trim) = timed(SHARES);
        let pace = through(SHARES, 90)[0];
        let mistake = pace * 14 / 10;
        for ticks in [pace, mistake, pace] {
            cross(&mut trim, ticks, [10_000; 2], 0);
        }
        assert_eq!((trim.reading(), trim.value), (None, 0));
        // Three sectors timed: the slow one is the odd one out, and what
        // remains reads the field's pace.
        cross(&mut trim, pace, [10_000; 2], 0);
        let (read, cover) = trim.reading().unwrap();
        assert_eq!(cover, 4_000);
        assert!((read / FINE - config.pace(0)).abs() <= 30, "{read}");
        assert_eq!(trim.value, 0);
        // Slow there again on the next lap, it is the player's pace.
        for ticks in [pace, pace, mistake] {
            cross(&mut trim, ticks, [10_000; 2], 0);
        }
        let (read, cover) = trim.reading().unwrap();
        assert_eq!(cover, 10_000);
        assert!(read / FINE > config.pace(0) * 107 / 100, "{read}");
        assert!(trim.value < 0);
    }

    #[test]
    fn a_sure_round_holds_the_pace_from_the_start() {
        let sure = Config { find: 0, ..wide() };
        let mut trim = trim(sure.clone());
        assert!(trim.found && !trim.finding());
        // A player 3.4% slower is followed at the holding rate, a third of
        // 2% of lap time a line, not found in shares of the difference.
        let values = race(&mut trim, &GENERIC, &[74; 3]);
        assert_eq!(values[..GATES], [0; GATES], "{values:?}");
        for pair in values.windows(2) {
            assert!(
                (sure.pace(pair[1]) - sure.pace(pair[0])) * 10_000
                    <= (200 / GATES as i64 + 25) * sure.pace(pair[0]),
                "{values:?}"
            );
        }
        assert!(
            values[GATES] < 0 && gap(&sure, values[GATES], 74) < -200,
            "{values:?}"
        );
        // A faster one waits for a whole lap of lines to show it.
        let mut trim = self::trim(sure);
        let values = race(&mut trim, &GENERIC, &[106; 3]);
        assert_eq!(values[..2 * GATES - 1], [0; 2 * GATES - 1], "{values:?}");
        assert!(values[2 * GATES - 1] > 0, "{values:?}");
    }

    #[test]
    fn matched_pace_and_small_errors_never_move_the_field() {
        // Skill 88 laps 0.4% slower than the reference 90 and 94 0.8% faster.
        for player in [90, 88, 94] {
            let mut trim = trim(config());
            let values = race(&mut trim, &GENERIC, &[player; 30]);
            assert!(values.iter().all(|v| *v == 0), "{player}: {values:?}");
        }
    }

    #[test]
    fn the_field_slows_sooner_and_faster_than_it_speeds_up() {
        let config = wide();
        // Settled on a player at 90, who then laps like 84: 1.25% slower.
        let mut player = vec![90; 4];
        player.extend([84; 6]);
        let mut slowing = trim(config.clone());
        let values = race(&mut slowing, &GENERIC, &player);
        assert!(slowing.found);
        // The median of a sector's last three times: two laps show it.
        let shown = 5 * GATES;
        assert!(values[..shown].iter().all(|v| *v == 0), "{values:?}");
        // Then at most 2% of lap time a lap, a third of it at each line.
        for pair in values[shown - 1..].windows(2) {
            assert!(
                (config.pace(pair[1]) - config.pace(pair[0])) * 10_000
                    <= (200 / GATES as i64 + 25) * config.pace(pair[0]),
                "{values:?}"
            );
        }
        assert!(gap(&config, *values.last().unwrap(), 84).abs() <= SLOWER + 25);
        // A player who then laps like 98, 1.9% faster, is followed only once
        // a whole lap of lines has shown it, at half the rate, and keeps
        // their room.
        let mut player = vec![90; 4];
        player.extend([98; 12]);
        let mut rising = trim(config.clone());
        let values = race(&mut rising, &GENERIC, &player);
        let shown = 6 * GATES;
        assert!(values[..shown - 1].iter().all(|v| *v == 0), "{values:?}");
        let last = *values.last().unwrap();
        assert!(last > 0, "{values:?}");
        assert!(
            (FASTER - 25..=FASTER + 25).contains(&gap(&config, last, 98)),
            "{values:?}"
        );
        for pair in values.windows(2) {
            assert!(
                (config.pace(pair[0]) - config.pace(pair[1])) * 10_000
                    <= (100 / GATES as i64 + 25) * config.pace(pair[0]),
                "{values:?}"
            );
        }
    }

    #[test]
    fn the_limits_bound_the_lap_time_either_way() {
        let config = config();
        let pace = |trim: i8| config.pace(trim);
        let mut slow = trim(config.clone());
        let last = *race(&mut slow, &GENERIC, &[50; 12]).last().unwrap();
        assert!(
            last < 0
                && (config.range().0..=config.range().1).contains(&(config.pace(last) * FINE))
                && !(config.range().0..=config.range().1).contains(&(config.pace(last - 1) * FINE)),
            "{last}"
        );
        assert!((pace(last) - pace(0)) * 10_000 <= 600 * pace(0));
        let mut fast = trim(config.clone());
        let last = *race(&mut fast, &GENERIC, &[130; 20]).last().unwrap();
        assert!(
            last > 0
                && (config.range().0..=config.range().1).contains(&(config.pace(last) * FINE))
                && !(config.range().0..=config.range().1).contains(&(config.pace(last + 1) * FINE)),
            "{last}"
        );
        assert!((pace(0) - pace(last)) * 10_000 <= 300 * pace(0));
    }

    #[test]
    fn a_wrong_baseline_on_a_new_course_is_corrected_within_two_laps() {
        // Laguna Seca's probed response: nothing between skills 88 and 100.
        let curve: Curve = vec![
            (0, 2034),
            (10, 1730),
            (20, 1549),
            (50, 1126),
            (60, 847),
            (75, 251),
            (88, 0),
            (100, 0),
            (115, -497),
            (130, -880),
            (200, -2704),
        ];
        // The field was placed at 113; the player laps like skill 101.
        let config = Config {
            reference: 113,
            curve: curve.clone(),
            ..wide()
        };
        let mut trim = Trim::new(Some(config), 4, GATES).unwrap();
        let values = race(&mut trim, &curve, &[101; 5]);
        // The opening lap, then most of the way within a lap of lines.
        assert_eq!(values[..GATES], [0; GATES], "{values:?}");
        assert!(values[2 * GATES - 1] <= -9, "{values:?}");
        // The flat response from 100 down to 88 costs no authority: every
        // skill of it laps like the player.
        assert!(
            values[2 * GATES..].iter().all(|v| (-25..=-11).contains(v)),
            "{values:?}"
        );
    }

    #[test]
    fn an_incident_never_slows_the_field_but_a_lasting_loss_of_pace_does() {
        // Skill 50 laps 11% slower than 90: far more than a tidy lap varies.
        // One such sector, then a whole such lap, are incidents.
        let mut held = trim(wide());
        race(&mut held, &GENERIC, &[90; 4]);
        cross(&mut held, sector(&GENERIC, 50), [10_000; 2], 0);
        let mut values = race(&mut held, &GENERIC, &[90, 90]);
        for skill in [50, 50, 50, 90, 90, 90, 90, 90, 90] {
            cross(&mut held, sector(&GENERIC, skill), [10_000; 2], 0);
            values.push(held.value);
        }
        assert!(values.iter().all(|v| *v == 0), "{values:?}");
        // Nothing but slow times left in the window: that is the pace now.
        let mut player = vec![90; 4];
        player.extend([50; 6]);
        let mut slow = trim(wide());
        let values = race(&mut slow, &GENERIC, &player);
        assert!(values[..6 * GATES].iter().all(|v| *v == 0), "{values:?}");
        assert!(*values.last().unwrap() < -10, "{values:?}");
        // The opening laps have no faster times to compare with: a player
        // slow from the start is followed at once.
        let mut slow = trim(wide());
        let values = race(&mut slow, &GENERIC, &[50; 3]);
        assert!(values[GATES] < -10, "{values:?}");
    }

    #[test]
    fn sectors_in_traffic_count_a_little_faster_and_clear_ones_are_preferred() {
        let config = wide();
        let laps = |near: u32, skill: u8, laps: usize| {
            let mut trim = trim(config.clone());
            let ticks = sector(&GENERIC, skill);
            let values: Vec<i8> = (0..laps * GATES)
                .map(|_| {
                    cross(&mut trim, ticks, [10_000; 2], ticks * near / 100);
                    trim.value
                })
                .collect();
            (trim, values)
        };
        // Beside other cars all race and 3.4% slower than the field: alone
        // the player would have been 2% faster, and the field slows for the
        // rest.
        let (held, values) = laps(100, 74, 6);
        let slowed = *values.last().unwrap();
        assert!(held.found && values[GATES] < 0, "{values:?}");
        let ahead = -gap(&config, slowed, 74);
        assert!(
            (TRAFFIC_LOSS as i64 - 25..=TRAFFIC_LOSS as i64 + SLOWER + 25).contains(&ahead),
            "{ahead} {values:?}"
        );
        // In clear air the same times slow it all the way.
        let clear = *laps(0, 74, 6).1.last().unwrap();
        assert!(clear < slowed && -gap(&config, clear, 74) <= SLOWER + 25);
        // Faster than the field in traffic shows the player too.
        assert!(*laps(100, 106, 6).1.last().unwrap() > 0);
        // Clear laps replace what traffic showed.
        let (mut trim, _) = laps(100, 74, 3);
        let before = trim.value;
        for _ in 0..2 * GATES {
            cross(&mut trim, sector(&GENERIC, 74), [10_000; 2], 0);
        }
        assert!(trim.value < before, "{before} {}", trim.value);
        // A clear time is the sector's pace beside those in traffic; without
        // one, they are.
        let mut sector = Sector::default();
        for (ticks, traffic) in [(1_000, false), (990, true), (1_050, true)] {
            sector.push(Sample { ticks, traffic });
        }
        assert_eq!(sector.pace(), Some(1_000));
        sector.push(Sample {
            ticks: 1_040,
            traffic: true,
        });
        assert_eq!(sector.pace(), Some(1_040));
        // The allowance follows the share of the sector spent near a car.
        let mut trim = self::trim(config.clone());
        cross(&mut trim, 1_000, [10_000; 2], 0);
        cross(&mut trim, 1_000, [10_000; 2], 500);
        cross(&mut trim, 1_000, [10_000; 2], 1_000);
        assert_eq!(
            [1, 2].map(|index| trim.sectors[index].samples[0]),
            [
                Sample {
                    ticks: 990,
                    traffic: false
                },
                Sample {
                    ticks: 980,
                    traffic: true
                }
            ]
        );
    }

    #[test]
    fn wet_history_moves_the_field_before_a_sector_and_only_unexpected_pace_moves_it_again() {
        for wet_skill in [-20, 20] {
            let config = Config {
                wet_skill,
                find: 0,
                ..wide()
            };
            let mut trim = trim(config.clone());
            let dry = sector(&GENERIC, config.reference);
            race(&mut trim, &GENERIC, &[config.reference; 4]);
            assert_eq!(trim.value(), 0);

            trim.observe_grip(0.985);
            assert_eq!(trim.value(), 0);
            trim.seed_road(0.97);
            assert_eq!(trim.value(), wet_skill);
            let wet = (f64::from(dry) * (10_000 + trim.wet) as f64 / 10_000. * 0.8_f64.powf(-0.52))
                .round() as u32;
            for _ in 0..4 * GATES {
                cross(&mut trim, wet, [10_000, 8_000], 0);
                assert_eq!(trim.value(), wet_skill);
            }
            let bytes = trim.state_bytes();
            let mut restored = Trim::new(Some(config.clone()), 3, GATES).unwrap();
            restored
                .restore(
                    &mut super::super::state_bytes::Reader::new(&bytes),
                    1_000_000,
                )
                .unwrap();
            assert_eq!(restored, trim);
            trim.seed_road(1.);
            assert_eq!(trim.value(), 0);

            // The player then loses more in the wet than history predicted.
            for _ in 0..5 * GATES {
                cross(&mut restored, wet * 105 / 100, [10_000, 8_000], 0);
            }
            assert!(restored.value() < wet_skill);
        }
    }

    #[test]
    fn a_first_wet_race_can_follow_new_sectors_without_waiting_for_dry_ones_to_expire() {
        let mut trim = trim(Config { find: 0, ..wide() });
        race(&mut trim, &GENERIC, &[90; 4]);
        trim.seed_road(0.97);
        assert_eq!(trim.value(), 0);
        let wet = (f64::from(sector(&GENERIC, 90)) * 1.12 * 0.8_f64.powf(-0.52)).round() as u32;
        for _ in 0..=GATES {
            cross(&mut trim, wet, [10_000, 8_000], 0);
        }
        assert!(trim.value() < 0);
    }

    #[test]
    fn corner_cuts_on_a_drying_line_and_a_mixed_sector_do_not_toggle_the_field() {
        let mut trim = trim(Config {
            find: 0,
            wet_skill: -12,
            ..wide()
        });
        race(&mut trim, &GENERIC, &[90; 3]);
        let dry_windows = trim.sectors.clone();
        // One sector is all dirt. The others have 0.16s and 0.83s cuts.
        // Start on the dry line; each new traversal replaces the old one.
        let sector = |trim: &mut Trim, index, wet_ticks| {
            for tick in 0..500 {
                trim.observe_grip(if tick < wet_ticks { 0.73 } else { 1. });
            }
            trim.finish_road(index, true)
        };
        for _ in 0..5 {
            for (index, cut) in [16, 83, 500].into_iter().enumerate() {
                assert!(!sector(&mut trim, index, cut));
                assert_eq!(trim.value(), 0);
            }
        }
        // Rain now persists on the tarmac as well. Only one switch occurs.
        assert!(sector(&mut trim, 0, 500));
        assert!(trim.finding());
        assert!(!sector(&mut trim, 1, 500));
        assert_eq!(trim.value(), -12);
        trim.sectors[0].push(Sample {
            ticks: 900,
            traffic: false,
        });
        let wet_windows = trim.sectors.clone();
        assert!(!sector(&mut trim, 0, 0));
        assert!(sector(&mut trim, 1, 0));
        assert_eq!(trim.sectors, dry_windows);
        assert!(!trim.finding());
        assert!(sector(&mut trim, 0, 500));
        assert_eq!(trim.sectors, wet_windows);
    }

    #[test]
    fn shower_on_the_last_lap_without_checkpoints_can_change_pace_before_the_finish() {
        let mut trim = Trim::new(
            Some(Config {
                find: 0,
                wet_skill: -12,
                ..config()
            }),
            2,
            1,
        )
        .unwrap();
        for _ in 0..LAP {
            trim.observe_grip(1.);
        }
        for _ in 0..LAP * 3 / 4 + 100 {
            trim.observe_grip(0.73);
        }
        assert!(trim.finding());
        assert_eq!(trim.value(), -12);
        assert_eq!(trim.passed, 0);
    }

    #[test]
    fn missing_water_probe_preserves_the_dry_finding_state_and_assist_phase() {
        let mut trim = trim(Config {
            wet_find: 0,
            exponents: [Some(450), None],
            ..wide()
        });
        for _ in 0..200 {
            trim.observe_grip(0.75);
        }
        assert!(trim.finish_road(0, true));
        assert!(trim.finding() && !trim.wet_sectors());
        let bytes = trim.state_bytes();
        let mut copy = trim.clone();
        copy.restore(&mut super::super::state_bytes::Reader::new(&bytes), 200)
            .unwrap();
        assert_eq!(copy, trim);
    }

    #[test]
    fn wet_estimate_has_its_own_residual_budget_and_dry_pace_returns() {
        let config = Config {
            limits: [150, 300],
            find: 0,
            wet_find: 1,
            wet_skill: -20,
            ..config()
        };
        let mut trim = trim(config.clone());
        assert!(!trim.finding());
        trim.seed_road(0.95);
        assert!(trim.finding());
        assert_eq!(trim.value(), -20);
        let wet_base = config.pace(-20);
        // Request a residual beyond Low's 3% authority.
        for _ in 0..12 * GATES {
            cross(&mut trim, sector(&GENERIC, 40), [10_000; 2], 0);
        }
        let wet_value = trim.value();
        assert!(wet_value < -20 && !trim.finding());
        let limit = wet_base * 103 / 100;
        assert!(config.pace(wet_value) <= limit && config.pace(wet_value - 1) > limit);
        // A brief better contact cannot erase the stint. Drying brings back
        // the held dry aim; a second shower resumes the held wet correction.
        trim.observe_grip(0.985);
        assert!(trim.wet_sectors());
        trim.seed_road(1.);
        assert!(!trim.wet_sectors() && !trim.finding());
        assert_eq!(trim.value(), 0);
        trim.seed_road(0.95);
        assert_eq!(trim.value(), wet_value);
        assert!(!trim.finding());
    }

    #[test]
    fn wearing_tyres_and_rain_never_lower_the_field() {
        // The player laps like the reference skill on fresh tyres, and their
        // tyres wear to grip 0.7 over the race; then it rains.
        let clean = f64::from(sector(&GENERIC, 90));
        let drive = |water: bool, exponents| {
            let mut trim = trim(Config {
                exponents,
                ..wide()
            });
            (0..20 * GATES as u32)
                .map(|line| {
                    let tyre = 1. - 0.3 * f64::from(line) / (20. * GATES as f64 - 1.);
                    let rain: f64 = if water && line >= 30 { 0.75 } else { 1. };
                    let ticks = (clean * tyre.powf(-0.45) * rain.powf(-0.52)).round() as u32;
                    let grip = [(tyre * 10_000.).round() as u32, (rain * 10_000.) as u32];
                    cross(&mut trim, ticks, grip, 0);
                    trim.value
                })
                .collect::<Vec<_>>()
        };
        for water in [false, true] {
            let values = drive(water, [Some(450), Some(520)]);
            assert!(values.iter().all(|v| *v == 0), "{water}: {values:?}");
        }
        // Read uncorrected, the same sectors would have slowed the field.
        let values = drive(false, [Some(0), Some(0)]);
        assert!(*values.last().unwrap() < -5, "{values:?}");
    }

    #[test]
    fn the_targets_grip_and_traffic_are_summed_every_tick_and_a_wet_track_spoils_nothing() {
        let mut world = super::super::tyres::tests::world(2);
        world.skill_randomisation.trim = trim(config());
        world.wetness = 0.6;
        world.tyres[0].wet = true;
        world.cars[0].state.set_u16(0xde, 32_768);
        let grip = super::super::tyres::car_grip(&world, 0);
        assert!(grip.tyre < 0.73 && grip.water < 1., "{grip:?}");
        // The other car starts beside the target, then stands far away.
        assert!(near(&world, 0));
        let before = world.clone();
        for _ in 0..4 {
            advance(&mut world);
        }
        let mut away = world.cars[0].state.vec(0x58);
        away[0] += 100. * world.cars[0].param(0x18);
        world.cars[1].state.set_vec(0x58, away);
        assert!(!near(&world, 0));
        let moved = world.clone();
        for _ in 0..6 {
            advance(&mut world);
        }
        // Only the trim's own sums changed.
        assert_eq!(
            moved.differing_fields(&before),
            ["/cars/1", "/world/skill_randomisation"]
        );
        assert_eq!(
            world.differing_fields(&moved),
            ["/world/skill_randomisation"]
        );
        let trim = &world.skill_randomisation.trim;
        assert!(!trim.spoiled);
        assert_eq!((trim.grip_ticks, trim.near), (10, 4));
        assert_eq!(
            trim.grip,
            [grip.tyre, grip.water].map(|part| 10 * (part * 10_000.).round() as u64)
        );
    }

    #[test]
    fn trim_moves_any_ai_past_skill_100_and_stays_on_the_scale() {
        let mut trim = trim(config());
        trim.value = 6;
        assert_eq!(
            [97, 103, 198].map(|skill| trim.apply(skill)),
            [103, 109, 200]
        );
        trim.value = -6;
        assert_eq!([97, 103, 3].map(|skill| trim.apply(skill)), [91, 97, 0]);
        // A field at 96 is raised towards a player lapping like skill 130.
        let config = Config {
            reference: 96,
            ..wide()
        };
        let mut trim = self::trim(config);
        let values = race(&mut trim, &GENERIC, &[130; 12]);
        let last = *values.last().unwrap();
        assert!(last >= 12 && trim.apply(96) > 100, "{values:?}");
    }

    #[test]
    fn spoiled_sectors_are_not_evidence_and_a_course_without_checkpoints_has_one() {
        let mut trim = trim(config());
        for _ in 0..6 * GATES {
            // The human pits every lap; another car's recovery is not theirs.
            trim.spoil(1);
            assert!(!trim.spoiled);
            trim.spoil(0);
            cross(&mut trim, sector(&GENERIC, 50), [10_000; 2], 0);
        }
        assert_eq!((trim.value, trim.reading()), (0, None));
        assert_eq!(trim.sectors, [Sector::default(); GATES]);
        assert_eq!(Trim::new(Some(config()), 3, 0).unwrap().sectors.len(), 1);
        assert_eq!(Trim::new(None, 3, GATES).unwrap(), Trim::disabled());
        // The window keeps a sector's last three times.
        let mut sector = Sector::default();
        assert_eq!(sector.pace(), None);
        for (ticks, pace) in [
            (2_000, 2_000),
            // An incident beside 2000, then halfway between two times.
            (2_500, 2_000),
            (2_100, 2_050),
            // The oldest left the window; 2500 is an incident beside 2050.
            (2_050, 2_075),
            (2_060, 2_060),
        ] {
            sector.push(Sample {
                ticks,
                traffic: false,
            });
            assert_eq!(sector.pace(), Some(pace), "{ticks}");
        }
        assert_eq!(
            sector.samples.map(|sample| sample.ticks),
            [2_100, 2_050, 2_060]
        );
    }

    #[test]
    fn state_roundtrips_and_rejects_invalid_or_foreign_records() {
        let mut current = trim(config());
        race(&mut current, &GENERIC, &[74; 9]);
        current.spoiled = true;
        current.grip = [70_000, 80_000];
        current.grip_ticks = 9;
        current.near = 4;
        assert_ne!(current.value, 0);
        let bytes = current.state_bytes();
        let mut restored = trim(config());
        let mut input = super::super::state_bytes::Reader::new(&bytes);
        restored.restore(&mut input, 200_000).unwrap();
        input.finish().unwrap();
        assert_eq!(restored, current);
        for end in 0..bytes.len() {
            let mut input = super::super::state_bytes::Reader::new(&bytes[..end]);
            assert!(trim(config()).restore(&mut input, 200_000).is_err());
        }
        let other = |change: &dyn Fn(&mut Config)| {
            let mut config = config();
            change(&mut config);
            trim(config)
        };
        for mut other in [
            other(&|config| config.limits = [300, 500]),
            other(&|config| config.limits = [200, 600]),
            other(&|config| config.exponents = [Some(450), None]),
            other(&|config| config.find = 2),
            other(&|config| config.splits = vec![5_000, 2_500, 2_500]),
            other(&|config| config.hold = 100),
            other(&|config| config.wet_skill = -8),
            other(&|config| config.lap = LAP + 1),
            Trim::new(Some(config()), 3, GATES + 1).unwrap(),
            Trim::disabled(),
        ] {
            let mut input = super::super::state_bytes::Reader::new(&bytes);
            assert!(other.restore(&mut input, 200_000).is_err());
        }
        let mut input = super::super::state_bytes::Reader::new(&bytes);
        assert!(trim(config()).restore(&mut input, 100).is_err());
        let rejected = |change: &dyn Fn(&mut Trim)| {
            let mut changed = current.clone();
            change(&mut changed);
            let bytes = changed.state_bytes();
            let mut input = super::super::state_bytes::Reader::new(&bytes);
            trim(config()).restore(&mut input, 200_000).is_err()
        };
        // A trim or a lap time beyond the limits was never commanded.
        assert!(rejected(&|trim| trim.value = -60));
        assert!(rejected(&|trim| trim.aim = config().range().1 + 1));
        // A sum beyond full grip, or more ticks in traffic than summed, was
        // never taken, and a window holds only the times it counts.
        assert!(rejected(&|trim| trim.grip = [10_001 * 9, 0]));
        assert!(rejected(&|trim| trim.near = 10));
        assert!(rejected(&|trim| trim.sectors[0].count = 4));
        assert!(rejected(&|trim| trim.sectors[0].samples[0].ticks = 0));
        assert_eq!(Trim::disabled().state_bytes(), [0]);
        for invalid in [
            Config {
                limits: [MAX_LIMIT + 1, 300],
                ..config()
            },
            Config {
                limits: [300, 0],
                ..config()
            },
            Config {
                find: 5,
                ..config()
            },
            Config {
                hold: 0,
                ..config()
            },
            Config {
                target: 3,
                ..config()
            },
            Config { lap: 0, ..config() },
            Config {
                exponents: [Some(1_001), None],
                ..config()
            },
        ] {
            assert!(Trim::new(Some(invalid), 3, GATES).is_err());
        }
    }
}
