//! Evidence-based Dynamic baseline: the AI skill that laps like the player.
//!
//! The AI probe measures the clean lap each skill reaches on a course in a
//! car, and what tyre and water grip cost a lap there. Each of the player's
//! laps is corrected by its own grip and traffic to the clean lap it stands
//! for, so laps on worn tyres, in the rain or among other cars count like
//! laps on fresh tyres alone in the dry, those in traffic less surely. A
//! session is one observation: the skill whose probed lap matches the lap the
//! player's typical sectors add up to, and how sure that is. Few laps, laps
//! far apart and a course that hardly responds to skill there all make it
//! less sure, and a pace beyond the probed skills only shows the direction.
//! AI laps driven in a race are never evidence, so the in-race adjustment and
//! catch-up cannot distort it, and a car faster or slower than the field's
//! says nothing about the player.
//!
//! The player's level is a base skill plus a factor for each course and each
//! car, and a wet factor: how much more or less than the AI the player loses
//! in water. Sessions are replayed oldest first, and each moves the factors it
//! observed towards what it showed, in proportion to how uncertain each still
//! is: the first session moves mostly the base, a surprise on a new course
//! mostly that course's factor, and a wet session mostly the wet factor once
//! the base is known. One session moves what carries to other courses, the
//! base and the car's factor, by at most a standard deviation each; the rest
//! of a surprise stays with its course. The estimate is recomputed from
//! stored laps for every new round; nothing here changes simulation state.
//!
//! A calibration session drives ghosted, mistake-free AI at skills around
//! the player's level beside them. Their laps are probe laps too: they join
//! the newest dry probe of their course and car that started before them.
use crate::ai_probe::CLEAN_GRIP;
use crate::ai_skills::{Challenge, Resolution, Source};
use crate::physics::skill_trim::{Curve, GENERIC, interpolate, response, valid};
use crate::physics::tyres::LapGrip;
use std::collections::BTreeMap;

/// Laps slower than this multiple of the session's best contain an incident
/// or another unexplained loss of time.
pub(crate) const INCIDENT: f64 = 1.07;
/// A lap spent near another car for more than this share of its samples was
/// in traffic: held up, fought over or towed. Corrected, it still stands for
/// a clean lap, less surely, so a session's laps in clear air are preferred.
const CLEAR_AIR: f64 = 0.5;
/// Share of lap time a lap spent wholly within three car lengths of another
/// car loses against the probe's clean lap, in proportion to its share of
/// samples there: AI race laps at a known skill lose about this much.
const TRAFFIC: f64 = 0.02;
/// Weight of a session's laps in traffic against laps in clear air: AI race
/// laps in traffic, corrected, spread about twice as widely around the
/// probe's clean lap.
const TRAFFIC_WEIGHT: f64 = 0.5;
/// Laps the player needs in a race, the opening lap's flying sectors among
/// them, at least one full. The fastest time through a sector is never an
/// incident, so one may remain once incidents are set aside. A qualifying or
/// Hotlap lap is driven alone on fresh tyres, so one full lap is enough
/// there, read as unsure as any lone time.
const MIN_LAPS: usize = 2;
/// A lap whose water left less than this share of its compound's dry grip
/// shows the player in the wet.
const WET_GRIP: f64 = crate::physics::skill_trim::WET_GRIP as f64 / 1_000_000.;
/// Damage from this raw level misfires the engine, on top of steering noise
/// that grows with damage (`physics::vehicle::feedback`): a lap that starts or
/// ends with it is slower for a reason grip does not explain. Every damaging
/// impact adds more than this.
pub const DAMAGE: u16 = 5_000;
/// One session's standard deviation in lap time at full weight: `FULL_LAPS`
/// laps in clear air that agree. It is six skill points on the generic
/// response between skills 75 and 100.
const PACE_SIGMA: f64 = 0.0125;
/// Times through a sector, or laps, that give a session full weight.
const FULL_LAPS: f64 = 4.;
/// How far a sector's pace may be from its only time, as a share of it: half
/// the incident band.
const LONE: f64 = (INCIDENT - 1.) / 2.;
/// A session's standard deviation in skill points is held between these. The
/// lap-time one becomes skill points through the response's slope, so a
/// course that hardly responds to skill there says little about the player.
const SESSION_SIGMA: (f64, f64) = (4., 60.);
/// Skill points either side of a reading over which that slope is taken.
const SLOPE: f64 = 10.;
/// Skills that lap within this share of a pace fit it alike.
const ALIKE: f64 = 0.001;
/// A pace this many of its own standard deviations past the last probed
/// skill is surely beyond the probe, however little the course responds to
/// skill there.
const BEYOND: f64 = 2.;
/// Trust in the configured baseline as the base skill before any evidence.
/// Far wider than a course's or a car's factor, so a new player's first
/// sessions move mostly the base.
const BASE_SIGMA: f64 = 30.;
/// How far a player's level on one course differs from their base: the AI's
/// competence for its skill differs a lot between courses, so a surprise on
/// a new course in a new car is mostly the course's.
const TRACK_SIGMA: f64 = 16.;
/// How far a player's level in one car differs from their base.
const CAR_SIGMA: f64 = 6.;
/// How far a player in the wet differs from what the AI's grip penalty
/// predicts. Wider than a car's: players differ more in the rain than the
/// AI's loss of grip says.
const WET_SIGMA: f64 = crate::ai_skills::wet_prior() as f64;
/// The player changes between sessions: generally, on the course driven and,
/// in the wet, in the rain.
const DRIFT: f64 = 1.5;
/// A session this many standard deviations from what was expected of it is a
/// surprise.
const SURPRISE: f64 = 2.;
/// An estimate this sure, in skill points, places the field where it reads.
const KNOWN_SIGMA: f64 = 4.;
/// The most lap time a field gives away for an estimate it is unsure of.
const CAUTION: f64 = 0.01;

/// What a calibration session measured.
#[derive(Clone, Copy, Debug, PartialEq, serde::Deserialize)]
pub struct Probe {
    /// The wet probe, in held water; otherwise the dry one.
    pub wet: bool,
    /// The dry probe's tyre exponent or the wet probe's water exponent.
    pub exponent: Option<f64>,
}

/// One eligible full lap: the target human's, a probe AI's, or an AI's from
/// a calibration session's field.
#[derive(Clone, Debug, PartialEq, serde::Deserialize)]
pub struct Lap {
    /// Driven by the load-time AI probe. None with a skill: a calibration
    /// session's AI, which supports the newest dry probe before it.
    pub probe: Option<Probe>,
    /// A race: fuel, wear, traffic and contact apply.
    pub race: bool,
    pub session: String,
    pub track: String,
    pub started_ms: i64,
    /// None for the target human; the skill an AI drove with.
    pub skill: Option<f64>,
    pub car: String,
    /// Mean tyre grip over the lap; None where it took no sample.
    pub grip: Option<LapGrip>,
    /// Started or ended with damage from `DAMAGE`.
    pub damaged: bool,
    pub ticks: u32,
    /// Ticks between the lap's timing lines, the finish line's sector last;
    /// empty where the lap timed none.
    pub sectors: Vec<u32>,
    /// The opening lap from the grid: only its sectors after the first are
    /// flying, so it is evidence only with them.
    pub opening: bool,
    /// Share of the lap's samples near another car; None where unsampled.
    pub traffic: Option<f64>,
    /// The target's lap with a pit stop, and the lap after it: the sectors
    /// they spent in the pit lane are no pace.
    #[serde(default)]
    pub in_lap: bool,
    #[serde(default)]
    pub out_lap: bool,
}

pub struct Query<'a> {
    pub track: &'a str,
    pub car: &'a str,
    pub configured_baseline: u8,
    pub challenge: Challenge,
}

/// Whether a few laps driven alone would help before the next round.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Advice {
    /// The estimate has been following the player, or has nothing to go by
    /// yet.
    None,
    /// The player's newest sessions were both far from what was expected, the
    /// same way, and the newest was a race.
    Unexpected,
}

/// How many consistent laps a calibration session needs, and how far apart
/// they may be: the slowest of them at most this multiple of the fastest.
pub const CALIBRATION_LAPS: usize = 3;
pub const CONSISTENT: f64 = 1.03;

/// The most of a calibration session's laps, in ticks, within `CONSISTENT`
/// of each other. `CALIBRATION_LAPS` of them are enough to go by.
pub fn consistent_laps(laps: &[u32]) -> usize {
    let mut sorted = laps.to_vec();
    sorted.sort_unstable();
    (0..sorted.len())
        .map(|first| {
            let limit = f64::from(sorted[first]) * CONSISTENT;
            sorted[first..].partition_point(|lap| f64::from(*lap) <= limit)
        })
        .max()
        .unwrap_or(0)
}

/// The skills a calibration session's AI drive at: spread around the
/// player's expected level, so the field shows what each skill laps like
/// and supports the probe where the player is read.
pub fn calibration_skills(player_skill: u8) -> Vec<u8> {
    let mut skills: Vec<u8> = [-20, -10, 0, 10, 20]
        .map(|offset: i16| (i16::from(player_skill) + offset).clamp(0, 200) as u8)
        .to_vec();
    skills.dedup();
    skills
}

/// The player's level for a course and car, in its parts: the base skill and
/// the course's and the car's factors add up to `skill`. `sigma` is its
/// standard deviation in skill points.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Breakdown {
    pub base: f64,
    pub track: f64,
    pub car: f64,
    pub skill: f64,
    pub sigma: f64,
    /// Sessions the estimate has read, on any course.
    pub sessions: u32,
    /// The same level as lap times; None on a course never probed in this
    /// car.
    pub times: Option<Times>,
}

/// A level as lap times on its course in its car, in ticks. Skill points
/// say little of what they are worth on a course: thirty of them are a few
/// tenths where the AI laps much alike and seconds where it does not.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Times {
    /// The clean lap the level stands for: what a field is matched to.
    pub lap: f64,
    /// The lap of the base skill alone; the course's and the car's factors
    /// add `track` and `car` to it, negative where they make the lap
    /// faster. The three add up to `lap`.
    pub base: f64,
    pub track: f64,
    pub car: f64,
    /// One standard deviation of the lap.
    pub sigma: f64,
}

/// A lap time as the HUD shows one, to a hundredth: `24.61`, `1:24.61`.
pub fn lap_text(ticks: f64) -> String {
    let hundredths = ticks.round().max(0.) as u64;
    if hundredths < 6_000 {
        format!("{}.{:02}", hundredths / 100, hundredths % 100)
    } else {
        format!(
            "{}:{:02}.{:02}",
            hundredths / 6_000,
            hundredths / 100 % 60,
            hundredths % 100
        )
    }
}

/// A difference in lap time with its sign, to a hundredth: `-0.32`.
pub fn delta_text(ticks: f64) -> String {
    let hundredths = ticks.round() as i64;
    format!(
        "{}{}.{:02}",
        if hundredths < 0 { '-' } else { '+' },
        hundredths.abs() / 100,
        hundredths.abs() % 100
    )
}

impl Breakdown {
    /// The parts rounded so they add up to the rounded skill: each is within
    /// one point of its own value.
    pub fn rounded(&self) -> [i32; 4] {
        let round = |value: f64| value.round() as i32;
        let base = round(self.base);
        let track = round(self.base + self.track) - base;
        let skill = round(self.skill);
        [base, track, skill - base - track, skill]
    }

    /// How sure the estimate is, 0 to 100: none at the trust given the
    /// configured baseline before any evidence, all at no uncertainty.
    pub fn certainty(&self) -> u8 {
        ((1. - self.sigma / BASE_SIGMA).clamp(0., 1.) * 100.).round() as u8
    }
}

/// The player's level as the menu shows it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Standing {
    /// Base skill across courses and cars.
    pub base: u8,
    /// The queried course's factor in skill points and its standard
    /// deviation.
    pub track: i16,
    pub track_uncertainty: u8,
    /// The same as lap time in the queried car, in ticks; None on a course
    /// never probed in that car.
    pub track_time: Option<(i32, i32)>,
    /// The wet factor in skill points and its standard deviation.
    pub wet: i16,
    pub wet_uncertainty: u8,
    pub advice: Advice,
}

/// Lap time by skill on a course in a car, and what grip costs a lap there.
struct Response {
    /// Relative lap time; 1 at skill 100.
    pace: [f64; 201],
    curve: Curve,
    /// The lowest and highest skill the probe measured, and its clean lap at
    /// skill 100 in ticks.
    probe: Option<((u8, u8), f64)>,
    /// The tyre and water exponents of `lap = clean lap × grip^-k`.
    exponents: [Option<f64>; 2],
    /// Each sector's share of a clean lap, the finish line's last; empty
    /// where the probe timed no sectors.
    splits: Vec<f64>,
}

impl Response {
    fn new(curve: Curve, probe: Option<((u8, u8), f64)>) -> Self {
        Self {
            pace: std::array::from_fn(|skill| {
                1. + interpolate(&curve, skill as u8) as f64 / 10_000.
            }),
            curve,
            probe,
            exponents: [None; 2],
            splits: Vec::new(),
        }
    }

    /// The probe's laps inside the probed skills, continued outside them
    /// along the generic response. A skill's pace is the median of its laps
    /// without incidents. None unless at least three skills on both sides of
    /// 100 were lapped. Calibration sessions' `support` laps join the
    /// probe's.
    fn probed(probe: &BTreeMap<u8, Vec<u32>>, support: &BTreeMap<u8, Vec<u32>>) -> Option<Self> {
        let paces = |points: &BTreeMap<u8, Vec<u32>>| -> Vec<(u8, f64)> {
            points
                .iter()
                .map(|(skill, laps)| {
                    let mut laps: Vec<f64> = laps.iter().copied().map(f64::from).collect();
                    (*skill, pace(&mut laps))
                })
                .collect()
        };
        let own = paces(probe);
        let (first, last) = (own.first()?.0, own.last()?.0);
        if own.len() < 3 || first > 100 || last < 100 {
            return None;
        }
        let mut merged = probe.clone();
        for (skill, laps) in support {
            merged.entry(*skill).or_default().extend(laps);
        }
        let mut points = paces(&merged);
        let (first, last) = (points[0].0, points[points.len() - 1].0);
        // A slower lap at a higher skill is noise: flatten it. A reading on
        // the flat stretch that leaves is unsure of its skill.
        for i in 1..points.len() {
            points[i].1 = points[i].1.min(points[i - 1].1);
        }
        let above = points.partition_point(|point| point.0 < 100);
        if points[above].0 != 100 {
            let (low, high) = (points[above - 1], points[above]);
            let ticks =
                low.1 + (high.1 - low.1) * f64::from(100 - low.0) / f64::from(high.0 - low.0);
            points.insert(above, (100, ticks));
        }
        let unit = points[above].1;
        let generic = |skill: u8| response(skill) as f64 / 10_000.;
        let relative = |ticks: f64| ticks / unit - 1.;
        let (slowest, fastest) = (relative(points[0].1), relative(points[points.len() - 1].1));
        let mut knots: Vec<(u8, f64)> = GENERIC
            .iter()
            .filter(|knot| knot.0 < first)
            .map(|(skill, _)| (*skill, slowest + generic(*skill) - generic(first)))
            .collect();
        knots.extend(
            points
                .iter()
                .map(|(skill, ticks)| (*skill, relative(*ticks))),
        );
        knots.extend(
            GENERIC
                .iter()
                .filter(|knot| knot.0 > last)
                .map(|(skill, _)| (*skill, fastest + generic(*skill) - generic(last))),
        );
        let mut curve: Curve = knots
            .into_iter()
            .map(|(skill, value)| {
                (
                    skill,
                    (value * 10_000.).round().clamp(-9_000., 30_000.) as i32,
                )
            })
            .collect();
        for i in 1..curve.len() {
            curve[i].1 = curve[i].1.min(curve[i - 1].1);
        }
        valid(&curve).then(|| Self::new(curve, Some(((first, last), unit))))
    }

    /// Lap time lost per skill point around a stretch of skills, as a share
    /// of the lap at skill 100.
    fn slope(&self, (low, high): (f64, f64)) -> f64 {
        let (low, high) = ((low - SLOPE).max(0.), (high + SLOPE).min(200.));
        ((self.pace_at(low) - self.pace_at(high)) / (high - low)).max(f64::MIN_POSITIVE)
    }

    /// The highest skill whose relative lap time is `target` or slower; the
    /// lowest skill where none is.
    fn last_at(&self, target: f64) -> f64 {
        (0..=200u8)
            .rev()
            .find(|&skill| self.pace(skill) >= target)
            .map_or(0., f64::from)
    }

    fn pace(&self, skill: u8) -> f64 {
        self.pace[usize::from(skill.min(200))]
    }

    /// Relative lap time at a fractional skill.
    fn pace_at(&self, skill: f64) -> f64 {
        let low = skill.floor().clamp(0., 200.);
        let high = (low + 1.).min(200.);
        let (slow, fast) = (self.pace(low as u8), self.pace(high as u8));
        slow + (fast - slow) * (skill - low).clamp(0., 1.)
    }

    /// Skill whose relative lap time is `target`, held to 0..=200. A pace no
    /// skill reaches gives the lowest skill with the fastest pace.
    fn skill_at(&self, target: f64) -> f64 {
        if target >= self.pace(0) {
            return 0.;
        }
        let mut fastest = (0u8, self.pace(0));
        for skill in 1..=200u8 {
            let (slow, fast) = (self.pace(skill - 1), self.pace(skill));
            if target >= fast {
                return f64::from(skill - 1)
                    + (slow - target) / (slow - fast).max(f64::MIN_POSITIVE);
            }
            if fast < fastest.1 {
                fastest = (skill, fast);
            }
        }
        f64::from(fastest.0)
    }

    /// The skill nearest `near` whose relative lap time is `target`. Every
    /// skill of a flat stretch laps alike, and `skill_at` gives its lowest.
    fn skill_near(&self, target: f64, near: f64) -> f64 {
        let lowest = self.skill_at(target);
        near.clamp(lowest, self.last_at(target).max(lowest))
    }

    /// The clean lap a lap stands for, in ticks: the lap corrected by its
    /// grip and by the traffic it was in. None where it lost grip the probe
    /// measured no cost for.
    fn clean(&self, lap: &Lap) -> Option<f64> {
        let grip = lap.grip?;
        let mut ticks = f64::from(lap.ticks) * (1. - TRAFFIC * lap.traffic.unwrap_or(0.));
        for (part, exponent) in [grip.tyre, grip.water].into_iter().zip(self.exponents) {
            match exponent {
                Some(exponent) => ticks *= part.powf(exponent),
                None if part < CLEAN_GRIP => return None,
                None => {}
            }
        }
        Some(ticks)
    }
}

/// The newest probes of every course and car: the dry probe's clean laps
/// and tyre exponent, and the wet probe's water exponent. Calibration
/// sessions' AI laps after the newest dry probe support its clean laps.
fn responses(laps: &[Lap]) -> BTreeMap<(&str, &str), Response> {
    type Run<'a> = (i64, &'a str);
    type Points = BTreeMap<u8, Vec<u32>>;
    /// A dry probe's run, tyre exponent, fresh laps by skill and their
    /// sector times.
    struct Dry<'a> {
        run: Run<'a>,
        exponent: Option<f64>,
        points: Points,
        sectors: Vec<&'a [u32]>,
    }
    #[derive(Default)]
    struct Newest<'a> {
        dry: Option<Dry<'a>>,
        wet: Option<(Run<'a>, Option<f64>)>,
        /// Calibration sessions' clean AI laps, with their runs.
        support: Vec<(Run<'a>, u8, u32)>,
    }
    let mut probes: BTreeMap<(&str, &str), Newest> = BTreeMap::new();
    for lap in laps {
        let Some(skill) = lap.skill else {
            continue;
        };
        let run = (lap.started_ms, lap.session.as_str());
        let newest = probes
            .entry((lap.track.as_str(), lap.car.as_str()))
            .or_default();
        // Only fresh tyres on dry ground measure a skill's clean lap; the
        // worn cars beside them measured the tyre exponent.
        let clean = lap
            .grip
            .is_some_and(|grip| grip.tyre >= CLEAN_GRIP && grip.water >= CLEAN_GRIP);
        let skill = skill.round().clamp(0., 200.) as u8;
        let Some(probe) = lap.probe else {
            if clean {
                newest.support.push((run, skill, lap.ticks));
            }
            continue;
        };
        if probe.wet {
            if newest.wet.is_none_or(|(old, _)| run > old) {
                newest.wet = Some((run, probe.exponent));
            }
            continue;
        }
        let fresh = || Dry {
            run,
            exponent: probe.exponent,
            points: BTreeMap::new(),
            sectors: Vec::new(),
        };
        let dry = newest.dry.get_or_insert_with(fresh);
        if run > dry.run {
            *dry = fresh();
        }
        if run == dry.run && clean {
            dry.points.entry(skill).or_default().push(lap.ticks);
            if lap.sectors.len() > 1
                && lap
                    .sectors
                    .iter()
                    .map(|ticks| u64::from(*ticks))
                    .sum::<u64>()
                    == u64::from(lap.ticks)
            {
                dry.sectors.push(&lap.sectors);
            }
        }
    }
    probes
        .into_iter()
        .filter_map(|(key, newest)| {
            let dry = newest.dry?;
            let mut support = Points::new();
            for (_, skill, ticks) in newest.support.iter().filter(|lap| lap.0 > dry.run) {
                support.entry(*skill).or_default().push(*ticks);
            }
            let mut response = Response::probed(&dry.points, &support)?;
            response.exponents = [dry.exponent, newest.wet.and_then(|wet| wet.1)];
            response.splits = splits(&dry.sectors);
            Some((key, response))
        })
        .collect()
}

/// Each sector's share of a clean lap: the median over the probe's laps,
/// which drive at different skills, scaled to add up to one. Empty unless
/// every lap timed the same lines.
fn splits(laps: &[&[u32]]) -> Vec<f64> {
    let lines = laps.first().map_or(0, |lap| lap.len());
    if lines < 2 || laps.iter().any(|lap| lap.len() != lines) {
        return Vec::new();
    }
    let mut shares: Vec<f64> = (0..lines)
        .map(|line| {
            let mut shares: Vec<f64> = laps
                .iter()
                .map(|lap| {
                    f64::from(lap[line]) / lap.iter().map(|ticks| f64::from(*ticks)).sum::<f64>()
                })
                .collect();
            shares.sort_by(f64::total_cmp);
            median(&shares)
        })
        .collect();
    let total: f64 = shares.iter().sum();
    for share in &mut shares {
        *share /= total;
    }
    shares
}

/// Shares in 1/10000 that add up to exactly that, the rounding taken by the
/// largest. Empty where a sector would have none.
fn permyriad(shares: &[f64]) -> Vec<u16> {
    let mut parts: Vec<i32> = shares
        .iter()
        .map(|share| (share * 10_000.).round() as i32)
        .collect();
    let Some(largest) = (0..parts.len()).max_by_key(|index| parts[*index]) else {
        return Vec::new();
    };
    parts[largest] += 10_000 - parts.iter().sum::<i32>();
    if parts.iter().any(|part| !(1..=10_000).contains(part)) {
        return Vec::new();
    }
    parts.into_iter().map(|part| part as u16).collect()
}

/// The skills that lap like the player did in one session, dry or wet.
#[derive(Debug)]
struct Observation<'a> {
    order: (i64, &'a str),
    track: &'a str,
    car: &'a str,
    race: bool,
    wet: bool,
    /// The lowest and highest skill the pace fits. Where the AI laps alike
    /// over a stretch of skills they are its ends, and a pace beyond the
    /// probed skills fits every skill from the last probed one on: the
    /// session says nothing to a level expected inside them.
    skills: (f64, f64),
    /// Its standard deviation in skill points.
    sigma: f64,
    /// Surely faster than the fastest probed skill: no skill the probe
    /// measured laps like the player here.
    beyond: bool,
}

/// One of a session's laps: its sector times corrected to clean ticks, or
/// the corrected lap alone where it timed no lines.
struct Driven {
    sectors: Vec<f64>,
    /// Near another car for at most `CLEAR_AIR` of its samples.
    clear: bool,
    opening: bool,
    in_lap: bool,
    out_lap: bool,
}

/// A session's pace in clean ticks and its standard deviation as a share of
/// it. The pace is the lap the player's typical sectors add up to: each
/// sector's median time without incidents, so a mistake costs the sector it
/// happened in and not the lap. Laps that timed no lines are one sector.
///
/// Incidents are judged against a sector's second-fastest time, because one
/// fast time alone is no pace: it joins the others instead of setting them
/// aside. Correcting first keeps times that slow as the tyres wear from
/// looking like incidents. A session's laps in clear air are its pace;
/// without enough of them, as in a short race run in a pack from start to
/// finish, every lap counts at `TRAFFIC_WEIGHT`. A race needs `MIN_LAPS`
/// laps, outside races one full lap is enough.
///
/// A pit stop's in-lap and out-lap count only where they timed their lines,
/// without the sectors `pit_lane` finds them spending in the pit lane. A
/// sector left without a time takes the probe's share, `splits`, of the lap
/// the other sectors add up to, as unsure as a lone time.
fn read(driven: &[Driven], race: bool, splits: &[f64]) -> Option<(f64, f64)> {
    let lines = driven.iter().find(|lap| !lap.opening)?.sectors.len();
    let timed = lines > 1 && driven.iter().all(|lap| lap.sectors.len() == lines);
    // Read whole, a pit stop's lap would hold the stop.
    let driven: Vec<&Driven> = driven
        .iter()
        .filter(|lap| timed || !(lap.in_lap || lap.out_lap))
        .collect();
    let driven: Vec<(&Driven, Vec<bool>)> = driven
        .iter()
        .copied()
        .zip(pit_lane(&driven, splits))
        .filter_map(|(lap, aside)| Some((lap, aside?)))
        .collect();
    let enough = |laps: &[(&Driven, Vec<bool>)]| {
        laps.iter().any(|(lap, _)| !lap.opening) && (!race || laps.len() >= MIN_LAPS)
    };
    if !enough(&driven) {
        return None;
    }
    let in_clear_air: Vec<_> = driven
        .iter()
        .filter(|(lap, _)| lap.clear)
        .cloned()
        .collect();
    let clear = enough(&in_clear_air);
    let laps = if clear { in_clear_air } else { driven };
    let mut sectors: Vec<Option<(f64, f64, usize)>> = Vec::new();
    for line in 0..if timed { lines } else { 1 } {
        // The opening lap's first sector starts on the grid.
        let mut times: Vec<f64> = laps
            .iter()
            .filter(|(lap, aside)| !(lap.opening && (line == 0 || !timed)) && !aside[line])
            .map(|(lap, _)| {
                if timed {
                    lap.sectors[line]
                } else {
                    lap.sectors.iter().sum()
                }
            })
            .collect();
        if times.is_empty() {
            sectors.push(None);
            continue;
        }
        times.sort_by(f64::total_cmp);
        let limit = times[1.min(times.len() - 1)] * INCIDENT;
        let kept = &times[..times.partition_point(|time| *time <= limit)];
        let pace = median(kept);
        let count = kept.len() as f64;
        let spread = if kept.len() > 1 {
            let mean = kept.iter().sum::<f64>() / count;
            kept.iter().map(|time| (time - mean).powi(2)).sum::<f64>() / (count - 1.)
        } else {
            (pace * LONE).powi(2)
        };
        sectors.push(Some((pace, spread, kept.len())));
    }
    if sectors.iter().any(Option::is_none) {
        if splits.len() != sectors.len() {
            return None;
        }
        // The lap the timed sectors add up to, by the probe's shares.
        let (timed_ticks, timed_share) = sectors
            .iter()
            .zip(splits)
            .filter_map(|(sector, share)| sector.map(|(pace, ..)| (pace, *share)))
            .fold((0., 0.), |sum, (pace, share)| (sum.0 + pace, sum.1 + share));
        if timed_share <= 0. {
            return None;
        }
        for (sector, share) in sectors.iter_mut().zip(splits) {
            if sector.is_none() {
                let pace = timed_ticks / timed_share * share;
                *sector = Some((pace, (pace * LONE).powi(2), 1));
            }
        }
    }
    let (mut ticks, mut variance, mut fewest) = (0., 0., usize::MAX);
    for (pace, spread, count) in sectors.into_iter().flatten() {
        ticks += pace;
        variance += spread / count as f64;
        fewest = fewest.min(count);
    }
    let weight = (fewest as f64 / FULL_LAPS).min(1.) * if clear { 1. } else { TRAFFIC_WEIGHT };
    let sigma = (PACE_SIGMA.powi(2) / weight + variance / (ticks * ticks)).sqrt();
    Some((ticks, sigma))
}

/// Each lap's sectors spent in the pit lane, None for an in-lap whose stop
/// cannot be found. The stop is the in-lap's sector slowest against the
/// probe's share of a lap, `splits`: a service lasts seconds. The pit lane
/// runs on from it either way, and from the out-lap's first sector, through
/// sectors more than `INCIDENT` slower than another lap's time through them
/// or timed by no other lap. Read whole, a lap holds none.
fn pit_lane(laps: &[&Driven], splits: &[f64]) -> Vec<Option<Vec<bool>>> {
    let fastest_other = |index: usize, line: usize| {
        laps.iter()
            .enumerate()
            .filter(|(other, lap)| *other != index && !(lap.opening && line == 0))
            .map(|(_, lap)| lap.sectors[line])
            .min_by(f64::total_cmp)
    };
    laps.iter()
        .enumerate()
        .map(|(index, lap)| {
            let lines = lap.sectors.len();
            let mut aside = vec![false; lines];
            let slow = |line: usize| {
                fastest_other(index, line)
                    .is_none_or(|fastest| lap.sectors[line] > fastest * INCIDENT)
            };
            if lap.out_lap {
                for line in (0..lines).take_while(|line| slow(*line)) {
                    aside[line] = true;
                }
            }
            if lap.in_lap {
                if splits.len() != lines {
                    return None;
                }
                // The opening lap's first sector starts on the grid.
                let stop = (usize::from(lap.opening)..lines).max_by(|a, b| {
                    (lap.sectors[*a] / splits[*a]).total_cmp(&(lap.sectors[*b] / splits[*b]))
                })?;
                aside[stop] = true;
                for line in (0..stop).rev().take_while(|line| slow(*line)) {
                    aside[line] = true;
                }
                for line in (stop + 1..lines).take_while(|line| slow(*line)) {
                    aside[line] = true;
                }
            }
            Some(aside)
        })
        .collect()
}

/// Up to two observations per session where the player has a pace in a car
/// that was probed on that course: one from its dry laps and one from its wet
/// ones, oldest first.
fn observations<'a>(
    laps: &'a [Lap],
    responses: &BTreeMap<(&str, &str), Response>,
) -> Vec<Observation<'a>> {
    type Group<'a> = (&'a Lap, Vec<Driven>);
    let mut groups: BTreeMap<(&str, &str, bool), Group> = BTreeMap::new();
    for lap in laps {
        if lap.probe.is_some() || lap.skill.is_some() || lap.damaged || lap.ticks == 0 {
            continue;
        }
        let Some(ticks) = responses
            .get(&(lap.track.as_str(), lap.car.as_str()))
            .and_then(|response| response.clean(lap))
        else {
            continue;
        };
        let timed = lap.sectors.len() > 1
            && lap
                .sectors
                .iter()
                .map(|ticks| u64::from(*ticks))
                .sum::<u64>()
                == u64::from(lap.ticks);
        if (lap.opening || lap.in_lap || lap.out_lap) && !timed {
            continue;
        }
        let scale = ticks / f64::from(lap.ticks);
        let wet = lap.grip.is_some_and(|grip| grip.water < WET_GRIP);
        groups
            .entry((lap.session.as_str(), lap.car.as_str(), wet))
            .or_insert_with(|| (lap, Vec::new()))
            .1
            .push(Driven {
                sectors: if timed {
                    lap.sectors
                        .iter()
                        .map(|ticks| f64::from(*ticks) * scale)
                        .collect()
                } else {
                    vec![ticks]
                },
                clear: lap.traffic.is_none_or(|share| share <= CLEAR_AIR),
                opening: lap.opening,
                in_lap: lap.in_lap,
                out_lap: lap.out_lap,
            });
    }
    let mut observations = Vec::new();
    for ((_, _, wet), (first, driven)) in groups {
        let response = &responses[&(first.track.as_str(), first.car.as_str())];
        let Some(((low, high), unit)) = response.probe else {
            continue;
        };
        let Some((ticks, sigma)) = read(&driven, first.race, &response.splits) else {
            continue;
        };
        let (low, high) = (f64::from(low), f64::from(high));
        let pace = ticks / unit;
        let reached = response.skill_at(pace);
        // Inside the probed skills: every skill that laps within `ALIKE` of
        // the pace. Beyond them only the direction is known, and that surely
        // where the pace is far past the last of them.
        let sure = |end: f64| (response.pace_at(end) - pace).abs() > BEYOND * sigma * pace;
        let beyond = reached > high && sure(high);
        let surely = beyond || (reached < low && sure(low));
        let (skills, read) = if reached > high {
            ((high, 200.), (high, high))
        } else if reached < low {
            ((0., low), (low, low))
        } else {
            let lowest = response.skill_at(pace * (1. + ALIKE)).max(low);
            let highest = response.last_at(pace * (1. - ALIKE)).min(high);
            let fits = (lowest.min(reached), highest.max(reached));
            (fits, fits)
        };
        observations.push(Observation {
            order: (first.started_ms, &first.session),
            track: &first.track,
            car: &first.car,
            race: first.race,
            wet,
            skills,
            sigma: if surely {
                SESSION_SIGMA.0
            } else {
                (sigma / response.slope(read)).clamp(SESSION_SIGMA.0, SESSION_SIGMA.1)
            },
            beyond,
        });
    }
    // Stable: a session's dry laps come before its wet ones.
    observations.sort_by(|a, b| a.order.cmp(&b.order));
    observations
}

/// The pace of a run of laps: the median of those within 7% of the fastest.
fn pace(laps: &mut [f64]) -> f64 {
    laps.sort_by(f64::total_cmp);
    let limit = laps[0] * INCIDENT;
    median(&laps[..laps.partition_point(|lap| *lap <= limit)])
}

fn median(sorted: &[f64]) -> f64 {
    let middle = sorted.len() / 2;
    (sorted[(sorted.len() - 1) / 2] + sorted[middle]) / 2.
}

/// The player's level for the query's course and car.
struct Level {
    skill: f64,
    sigma: f64,
    base: f64,
    /// The queried course's factor and its standard deviation.
    track: (f64, f64),
    /// The queried car's factor.
    car: f64,
    /// The wet factor and its standard deviation.
    wet: (f64, f64),
    wet_sessions: u32,
    sessions: u32,
    track_sessions: u32,
    /// Sessions on the queried course in the queried car.
    pair_sessions: u32,
    other_tracks: u32,
    /// How far the newest sessions were from what was expected of them, in
    /// standard deviations, newest first, with whether each was a race.
    surprises: Vec<(f64, bool)>,
    /// The newest dry session on the queried course in the queried car was
    /// surely faster than every probed skill.
    beyond: bool,
}

/// Replay the sessions oldest first. The state is the base skill, one factor
/// per course and car, and the wet factor; each observation is the sum of
/// the base and the factors of its course and car, and of the wet factor in
/// the wet.
fn level(observations: &[Observation], query: &Query, base: f64) -> Level {
    let mut tracks: Vec<&str> = observations.iter().map(|o| o.track).collect();
    tracks.push(query.track);
    tracks.sort_unstable();
    tracks.dedup();
    let mut cars: Vec<&str> = observations.iter().map(|o| o.car).collect();
    cars.push(query.car);
    cars.sort_unstable();
    cars.dedup();
    let track = |name: &str| 1 + tracks.binary_search(&name).unwrap();
    let car = |name: &str| 1 + tracks.len() + cars.binary_search(&name).unwrap();
    let wet = 1 + tracks.len() + cars.len();
    let size = wet + 1;
    let mut mean = vec![0.; size];
    mean[0] = base;
    let mut covariance = vec![vec![0.; size]; size];
    for (i, row) in covariance.iter_mut().enumerate() {
        row[i] = match i {
            0 => BASE_SIGMA.powi(2),
            i if i <= tracks.len() => TRACK_SIGMA.powi(2),
            i if i < wet => CAR_SIGMA.powi(2),
            _ => WET_SIGMA.powi(2),
        };
    }
    let mut level = Level {
        skill: 0.,
        sigma: 0.,
        base,
        track: (0., TRACK_SIGMA),
        car: 0.,
        wet: (0., WET_SIGMA),
        wet_sessions: 0,
        sessions: 0,
        track_sessions: 0,
        pair_sessions: 0,
        other_tracks: 0,
        surprises: Vec::new(),
        beyond: false,
    };
    let mut seen = std::collections::BTreeSet::new();
    for observation in observations {
        let mut parts = vec![0, track(observation.track), car(observation.car)];
        if observation.wet {
            parts.push(wet);
            level.wet_sessions += 1;
        }
        let expected: f64 = parts.iter().map(|&i| mean[i]).sum();
        covariance[0][0] += DRIFT.powi(2);
        covariance[parts[1]][parts[1]] += DRIFT.powi(2);
        if observation.wet {
            covariance[wet][wet] += DRIFT.powi(2);
        }
        // Covariance of every state with this session's sum.
        let shared: Vec<f64> = covariance
            .iter()
            .map(|row| parts.iter().map(|&i| row[i]).sum())
            .collect();
        let variance = parts.iter().map(|&i| shared[i]).sum::<f64>() + observation.sigma.powi(2);
        // The nearest skill the pace fits: a level expected among them is
        // told nothing.
        let (lowest, highest) = observation.skills;
        let error = expected.clamp(lowest, highest) - expected;
        if error != 0. || lowest == highest {
            let mut moves: Vec<f64> = shared.iter().map(|part| part / variance * error).collect();
            // What carries to other courses moves by at most a standard
            // deviation; the rest of the surprise is this course's.
            for carried in [0, parts[2]] {
                let limit = covariance[carried][carried].max(0.).sqrt();
                let excess = moves[carried] - moves[carried].clamp(-limit, limit);
                moves[carried] -= excess;
                moves[parts[1]] += excess;
            }
            for i in 0..size {
                mean[i] += moves[i];
                let gain = shared[i] / variance;
                for j in 0..size {
                    covariance[i][j] -= gain * shared[j];
                }
            }
        }
        level.sessions += 1;
        if observation.track == query.track && observation.car == query.car && !observation.wet {
            level.beyond = observation.beyond;
        }
        if observation.track == query.track && observation.car == query.car {
            level.pair_sessions += 1;
        }
        if observation.track == query.track {
            level.track_sessions += 1;
        } else if seen.insert(observation.track) {
            level.other_tracks += 1;
        }
        level
            .surprises
            .insert(0, (error / variance.sqrt(), observation.race));
    }
    // The round's baseline is dry: its weather is not known yet.
    let parts = [0, track(query.track), car(query.car)];
    level.base = mean[0];
    level.track = (
        mean[parts[1]],
        covariance[parts[1]][parts[1]].max(0.).sqrt(),
    );
    level.car = mean[parts[2]];
    level.wet = (mean[wet], covariance[wet][wet].max(0.).sqrt());
    level.skill = parts.iter().map(|&i| mean[i]).sum();
    level.sigma = parts
        .iter()
        .flat_map(|&i| parts.iter().map(move |&j| (i, j)))
        .map(|(i, j)| covariance[i][j])
        .sum::<f64>()
        .max(0.)
        .sqrt();
    level
}

fn resolve(laps: &[Lap], query: &Query) -> (Response, Level, f64) {
    let mut responses = responses(laps);
    let observations = observations(laps, &responses);
    let here = responses
        .remove(&(query.track, query.car))
        .unwrap_or_else(|| Response::new(GENERIC.to_vec(), None));
    // A relaxed field is slower than the player, so it sits at a lower skill.
    let deficit = 1. + query.challenge.deficit() as f64 / 10_000.;
    // Before any evidence the player is taken for the configured baseline.
    let level = level(&observations, query, f64::from(query.configured_baseline));
    (here, level, deficit)
}

/// Choose the round baseline and describe the evidence behind it.
pub fn estimate(laps: &[Lap], target: Option<String>, query: &Query) -> (u8, Resolution) {
    let (here, level, deficit) = resolve(laps, query);
    let source = if level.track_sessions > 0 {
        Source::Track
    } else if level.sessions > 0 {
        Source::OtherTracks
    } else {
        Source::Configured
    };
    let fastest = here.probe.filter(|_| level.beyond).map(|probe| probe.0.1);
    let baseline = if source == Source::Configured {
        query.configured_baseline
    } else if let Some(fastest) = fastest {
        // No probed skill laps like this player here: the field starts at
        // the fastest of them, whatever the challenge.
        fastest
    } else {
        // A field too fast loses the player the race before it is corrected;
        // one too slow only makes an easy start. So an estimate still unsure
        // starts the field lower by half of what it is unsure of, at most
        // `CAUTION` of lap time, and the race finds the player from there.
        let unsure = (level.sigma - KNOWN_SIGMA).max(0.) / 2.;
        let caution = (here.pace_at((level.skill - unsure).max(0.)) / here.pace_at(level.skill))
            .clamp(1., 1. + CAUTION);
        here.skill_near(
            here.pace(0)
                .min(here.pace_at(level.skill) * deficit * caution),
            level.skill,
        )
        .round()
        .clamp(0., 200.) as u8
    };
    (
        baseline,
        Resolution {
            target,
            source,
            player_skill: level.skill.round().clamp(0., 200.) as u8,
            wet_sessions: level.wet_sessions,
            wet_uncertainty: level.wet.1.ceil().clamp(1., WET_SIGMA) as u8,
            wet_skill: level.wet.0.round().clamp(
                -f64::from(crate::physics::skill_trim::MAX_TRIM),
                f64::from(crate::physics::skill_trim::MAX_TRIM),
            ) as i8,
            uncertainty: level.sigma.ceil().clamp(1., BASE_SIGMA) as u8,
            track_sessions: level.track_sessions,
            pair_sessions: level.pair_sessions,
            other_tracks: level.other_tracks,
            reference: here.probe.map(|probe| probe.1.round() as u32),
            splits: permyriad(&here.splits),
            response: here.curve,
            exponents: here
                .exponents
                .map(|exponent| exponent.map(|k| (k * 1_000.).round().clamp(0., 1_000.) as u16)),
        },
    )
}

/// The player's base skill, the queried course's factor, the wet factor and
/// whether to offer a few laps alone before this round. Hotlap laps are the
/// cleanest evidence, so a round after them is never offered more.
pub fn standing(laps: &[Lap], query: &Query) -> Standing {
    let (here, level, _) = resolve(laps, query);
    let track_time = here.probe.map(|(_, unit)| {
        let lap = |skill: f64| unit * here.pace_at(skill.clamp(0., 200.));
        let on_track = level.base + level.track.0;
        (
            (lap(on_track) - lap(level.base)).round() as i32,
            ((lap(on_track - level.track.1) - lap(on_track + level.track.1)) / 2.).round() as i32,
        )
    });
    Standing {
        base: if level.sessions == 0 {
            query.configured_baseline
        } else {
            level.base.round().clamp(0., 200.) as u8
        },
        track: level.track.0.round() as i16,
        track_uncertainty: level.track.1.ceil().clamp(1., TRACK_SIGMA) as u8,
        track_time,
        wet: level.wet.0.round() as i16,
        wet_uncertainty: level.wet.1.ceil().clamp(1., WET_SIGMA) as u8,
        advice: match level.surprises.as_slice() {
            // Twice in a row, in the same direction.
            [(newest, true), (older, _), ..]
                if newest.abs() > SURPRISE && older.abs() > SURPRISE && newest * older > 0. =>
            {
                Advice::Unexpected
            }
            _ => Advice::None,
        },
    }
}

/// The player's dry level on the queried course in the queried car, in its
/// parts. Before any evidence it is the configured baseline on this course.
pub fn breakdown(laps: &[Lap], query: &Query) -> Breakdown {
    let (here, level, _) = resolve(laps, query);
    let times = here.probe.map(|(_, unit)| {
        let lap = |skill: f64| unit * here.pace_at(skill.clamp(0., 200.));
        let (base, on_track) = (lap(level.base), lap(level.base + level.track.0));
        Times {
            lap: lap(level.skill),
            base,
            track: on_track - base,
            car: lap(level.skill) - on_track,
            sigma: (lap(level.skill - level.sigma) - lap(level.skill + level.sigma)) / 2.,
        }
    });
    Breakdown {
        base: level.base,
        track: level.track.0,
        car: level.car,
        skill: level.skill,
        sigma: level.sigma,
        sessions: level.sessions,
        times,
    }
}

/// Without a human, or on targets without lap storage, keep the configured value.
pub fn configured(target: Option<String>, baseline: u8) -> (u8, Resolution) {
    (
        baseline,
        Resolution {
            target,
            source: Source::Configured,
            player_skill: baseline,
            wet_skill: 0,
            wet_sessions: 0,
            wet_uncertainty: crate::ai_skills::wet_prior(),
            uncertainty: BASE_SIGMA as u8,
            track_sessions: 0,
            pair_sessions: 0,
            other_tracks: 0,
            reference: None,
            splits: Vec::new(),
            response: GENERIC.to_vec(),
            exponents: [None; 2],
        },
    )
}

/// Read the target profile's race, qualifying and Hotlap laps, plus every
/// probe and every calibration session's AI. The player's opening laps come
/// with them where they timed their sectors. A missing database or lap
/// tables are an empty history, not an error.
#[cfg(not(target_arch = "wasm32"))]
pub fn load(database: &std::path::Path, profile: &str) -> anyhow::Result<Vec<Lap>> {
    use rusqlite::{Connection, OpenFlags};
    if !database.try_exists()? {
        return Ok(Vec::new());
    }
    let connection = Connection::open_with_flags(database, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    connection.busy_timeout(std::time::Duration::from_secs(1))?;
    let table = |name: &str| {
        connection.query_row(
            "SELECT EXISTS(SELECT 1 FROM sqlite_schema WHERE type='table' AND name=?1)",
            [name],
            |row| row.get::<_, bool>(0),
        )
    };
    if !table("sessions")? || !table("laps")? {
        return Ok(Vec::new());
    }
    // Bound the work to the profile's most recent sessions.
    let mut statement = connection.prepare(include_str!("lap_database/pace.sql"))?;
    let laps = statement
        .query_map(rusqlite::params![profile, DAMAGE], |row| {
            let kind: Option<String> = row.get(0)?;
            let (tyre, water): (Option<f64>, Option<f64>) = (row.get(8)?, row.get(9)?);
            let sectors: Option<String> = row.get(13)?;
            Ok(Lap {
                probe: kind
                    .map(|kind| -> rusqlite::Result<_> {
                        Ok(Probe {
                            wet: kind == "wet",
                            exponent: row.get(1)?,
                        })
                    })
                    .transpose()?,
                race: row.get(2)?,
                session: row.get(3)?,
                track: row.get(4)?,
                started_ms: row.get(5)?,
                skill: row.get(6)?,
                car: row.get(7)?,
                grip: tyre.zip(water).map(|(tyre, water)| LapGrip { tyre, water }),
                damaged: row.get(10)?,
                ticks: row.get(11)?,
                // Times that are no list of ticks are as good as none.
                sectors: sectors
                    .and_then(|ticks| serde_json::from_str(&ticks).ok())
                    .unwrap_or_default(),
                opening: row.get(14)?,
                traffic: row.get(12)?,
                in_lap: row.get(15)?,
                out_lap: row.get(16)?,
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(laps)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The probe's clean lap at skill 100, in ticks.
    const LAP: f64 = 2_000.;
    const PROBED: [u8; 10] = [20, 40, 55, 70, 80, 90, 100, 110, 120, 130];
    /// The probe's tyre and water exponents.
    const TYRE: f64 = 0.45;
    const WATER: f64 = 0.55;
    const FRESH: LapGrip = LapGrip {
        tyre: 1.,
        water: 1.,
    };

    fn query<'a>(track: &'a str, car: &'a str) -> Query<'a> {
        Query {
            track,
            car,
            configured_baseline: 100,
            challenge: Challenge::Balanced,
        }
    }

    /// Lap ticks of a skill on a course whose response is the generic one
    /// scaled by `gain`, on tyres with `grip`.
    fn lap_at(skill: u8, gain: f64, grip: LapGrip) -> u32 {
        (LAP * (1. + gain * response(skill) as f64 / 10_000.)
            * grip.tyre.powf(-TYRE)
            * grip.water.powf(-WATER))
        .round() as u32
    }

    fn lap(skill: u8, gain: f64) -> u32 {
        lap_at(skill, gain, FRESH)
    }

    /// The probes of a course and car: one fresh lap per skill and a worn
    /// skill 100, then the wet probe.
    fn probe(laps: &mut Vec<Lap>, track: &str, car: &str, gain: f64) {
        let dry = Lap {
            probe: Some(Probe {
                wet: false,
                exponent: Some(TYRE),
            }),
            race: false,
            session: format!("probe-{track}-{car}"),
            track: track.into(),
            started_ms: 0,
            skill: None,
            car: car.into(),
            grip: Some(FRESH),
            damaged: false,
            ticks: 0,
            sectors: Vec::new(),
            opening: false,
            in_lap: false,
            out_lap: false,
            traffic: Some(0.),
        };
        laps.extend(PROBED.map(|skill| Lap {
            skill: Some(f64::from(skill)),
            ticks: lap(skill, gain),
            ..dry.clone()
        }));
        let worn = LapGrip {
            tyre: 0.82,
            water: 1.,
        };
        let wet = LapGrip {
            tyre: 0.88,
            water: 0.8,
        };
        laps.push(Lap {
            skill: Some(100.),
            grip: Some(worn),
            ticks: lap_at(100, gain, worn),
            ..dry.clone()
        });
        laps.push(Lap {
            probe: Some(Probe {
                wet: true,
                exponent: Some(WATER),
            }),
            session: format!("wet-{track}-{car}"),
            skill: Some(100.),
            grip: Some(wet),
            ticks: lap_at(100, gain, wet),
            ..dry
        });
    }

    /// Replace the fresh dry probe laps of a course and car by skill.
    fn reprobe(laps: &mut [Lap], track: &str, car: &str, ticks: impl Fn(u8) -> u32) {
        for lap in laps.iter_mut().filter(|lap| {
            lap.track == track
                && lap.car == car
                && lap.grip == Some(FRESH)
                && lap.probe.is_some_and(|probe| !probe.wet)
        }) {
            lap.ticks = ticks(lap.skill.unwrap() as u8);
        }
    }

    /// A session where the player laps like `skill` six times on tyres with
    /// `grip`, one lap with a spin.
    fn session(
        laps: &mut Vec<Lap>,
        (track, car): (&str, &str),
        started_ms: i64,
        skill: u8,
        grip: impl Fn(usize) -> LapGrip,
    ) {
        laps.extend((0..6).map(|number| Lap {
            probe: None,
            race: true,
            session: format!("{track}-{started_ms}"),
            track: track.into(),
            started_ms,
            skill: None,
            car: car.into(),
            grip: Some(grip(number)),
            damaged: false,
            ticks: lap_at(skill, 1., grip(number)) * if number == 3 { 13 } else { 10 } / 10,
            sectors: Vec::new(),
            opening: false,
            traffic: None,
            in_lap: false,
            out_lap: false,
        }));
    }

    /// A race on fresh tyres in the dry.
    fn race(laps: &mut Vec<Lap>, track: &str, car: &str, started_ms: i64, skill: u8) {
        session(laps, (track, car), started_ms, skill, |_| FRESH);
    }

    fn advice(laps: &[Lap], query: &Query) -> Advice {
        standing(laps, query).advice
    }

    fn skill(laps: &[Lap], track: &str, car: &str) -> u8 {
        estimate(laps, None, &query(track, car)).1.player_skill
    }

    #[test]
    fn response_inverse_roundtrips_across_the_scale() {
        let generic = Response::new(GENERIC.to_vec(), None);
        for skill in 0..=200u8 {
            assert!((generic.skill_at(generic.pace(skill)) - f64::from(skill)).abs() < 1e-6);
        }
        assert_eq!((generic.skill_at(9.), generic.skill_at(0.)), (0., 200.));
        assert!((generic.pace_at(87.5) - (generic.pace(87) + generic.pace(88)) / 2.).abs() < 1e-12);
    }

    #[test]
    fn the_probe_is_the_response_between_its_skills_and_generic_beyond_them() {
        let mut laps = Vec::new();
        probe(&mut laps, "monza", "car", 2.);
        let (baseline, found) = estimate(&laps, None, &query("monza", "car"));
        // No player laps: the configured baseline, on the measured course.
        assert_eq!((baseline, found.source), (100, Source::Configured));
        assert_eq!(found.reference, Some(LAP as u32));
        // The worn car measured the tyre exponent, not skill 100's clean lap.
        assert_eq!(found.exponents, [Some(450), Some(550)]);
        for skill in PROBED {
            assert!(
                (interpolate(&found.response, skill) - 2 * response(skill)).abs() <= 3,
                "{skill}"
            );
        }
        // Outside the probed skills the generic response continues the ends.
        let step = |from, to| interpolate(&found.response, from) - interpolate(&found.response, to);
        assert!((step(0, 20) - (response(0) - response(20))).abs() <= 1);
        assert!((step(200, 130) - (response(200) - response(130))).abs() <= 1);
        // The newest probe replaces an older one; a slower lap at a higher
        // skill is flattened.
        for lap in &mut laps {
            lap.started_ms = 5;
            lap.session = "newer".into();
            if lap.skill == Some(110.) {
                lap.ticks = 2 * LAP as u32;
            }
            if lap.probe.is_some_and(|probe| !probe.wet) {
                lap.probe = Some(Probe {
                    wet: false,
                    exponent: Some(0.3),
                });
            }
        }
        // More laps of a skill in the same probe: one that ran wide is set
        // aside and the rest give the median.
        for ticks in [3 * LAP as u32, laps[0].ticks + 20, laps[0].ticks + 40] {
            laps.push(Lap {
                ticks,
                ..laps[0].clone()
            });
        }
        probe(&mut laps, "monza", "car", 1.);
        let newer = estimate(&laps, None, &query("monza", "car")).1;
        // Skill 20 lapped in its time, 20 and 40 ticks more, and far wide.
        let slowest = 2 * response(20) + 20 * 10_000 / LAP as i64;
        assert!((interpolate(&newer.response, 20) - slowest).abs() <= 3);
        assert!((interpolate(&newer.response, 80) - 2 * response(80)).abs() <= 3);
        assert_eq!(interpolate(&newer.response, 110), 0);
        // Each kind's newest probe gives its exponent.
        assert_eq!(newer.exponents, [Some(300), Some(550)]);
        // A probe that lapped at too few skills, or on one side of 100, is none.
        for kept in [&[90., 100.][..], &[55., 70., 80., 90.], &[110., 120., 130.]] {
            let mut few = Vec::new();
            probe(&mut few, "monza", "car", 1.);
            few.retain(|lap| kept.contains(&lap.skill.unwrap()));
            let found = estimate(&few, None, &query("monza", "car")).1;
            assert_eq!(
                (found.reference, found.response, found.exponents),
                (None, GENERIC.to_vec(), [None; 2])
            );
        }
        // Without a wet probe the water exponent is unknown; the newest dry
        // probe still gives the tyre exponent.
        laps.retain(|lap| lap.probe.is_some_and(|probe| !probe.wet));
        let dry = estimate(&laps, None, &query("monza", "car")).1;
        assert_eq!(dry.exponents, [Some(300), None]);
    }

    #[test]
    fn the_probes_sector_times_give_each_sectors_share_of_a_lap() {
        let mut laps = Vec::new();
        probe(&mut laps, "monza", "car", 1.);
        let splits = |laps: &[Lap]| estimate(laps, None, &query("monza", "car")).1.splits;
        assert!(splits(&laps).is_empty(), "a probe without sector times");
        // Every fresh lap spent a quarter, 35% and 40% in its sectors, but
        // skill 20 lingered in the first.
        let fresh =
            |lap: &Lap| lap.probe.is_some_and(|probe| !probe.wet) && lap.grip == Some(FRESH);
        for lap in laps.iter_mut().filter(|lap| fresh(lap)) {
            let (first, second) = if lap.skill == Some(20.) {
                (lap.ticks / 2, lap.ticks / 4)
            } else {
                (lap.ticks / 4, lap.ticks * 35 / 100)
            };
            lap.sectors = vec![first, second, lap.ticks - first - second];
        }
        let found = splits(&laps);
        assert_eq!(
            found.iter().map(|share| u32::from(*share)).sum::<u32>(),
            10_000
        );
        for (share, expected) in found.iter().zip([2_500u16, 3_500, 4_000]) {
            assert!(share.abs_diff(expected) <= 5, "{found:?}");
        }
        // Times that do not add up to their lap are left out.
        let odd = laps.iter().position(fresh).unwrap();
        laps[odd].sectors = vec![1, 2, 3];
        assert_eq!(splits(&laps), found);
        // Laps that timed different lines give no shares.
        laps[odd].sectors = vec![laps[odd].ticks / 2, laps[odd].ticks - laps[odd].ticks / 2];
        assert!(splits(&laps).is_empty());
    }

    #[test]
    fn the_first_session_sets_the_level_and_later_ones_refine_it() {
        let mut laps = Vec::new();
        probe(&mut laps, "monza", "car", 1.);
        assert_eq!(advice(&laps, &query("monza", "car")), Advice::None);
        assert_eq!(standing(&laps, &query("monza", "car")).base, 100);
        // Nothing known: the first race is driven at the configured baseline.
        // The player lapped like skill 85 in it.
        race(&mut laps, "monza", "car", 1, 85);
        let (baseline, found) = estimate(&laps, None, &query("monza", "car"));
        assert_eq!((found.source, found.track_sessions), (Source::Track, 1));
        assert!((85..=86).contains(&found.player_skill), "{found:?}");
        // Balanced places the field 0.75% slower than that, and one session
        // leaves the estimate unsure enough to start a little lower still.
        assert!(
            (found.player_skill - 8..found.player_skill - 3).contains(&baseline),
            "{baseline} {found:?}"
        );
        assert_eq!(advice(&laps, &query("monza", "car")), Advice::None);
        // The retry goes far better: the level follows, with weight left for
        // the first race.
        race(&mut laps, "monza", "car", 2, 95);
        let again = estimate(&laps, None, &query("monza", "car")).1;
        assert!((89..=92).contains(&again.player_skill), "{again:?}");
        assert!(again.uncertainty < found.uncertainty);
        // Steady sessions converge on the pace driven.
        for round in 3..12 {
            race(&mut laps, "monza", "car", round, 95);
        }
        assert!((94..=95).contains(&skill(&laps, "monza", "car")));
    }

    #[test]
    fn a_new_course_or_car_starts_from_the_base_and_keeps_its_own_factor() {
        let mut laps = Vec::new();
        for (track, car) in [("monza", "car"), ("spa", "car"), ("monza", "kart")] {
            probe(&mut laps, track, car, 1.);
        }
        for round in 1..=4 {
            race(&mut laps, "monza", "car", round, 85);
        }
        // An unknown course in the same car, and an unknown car on the same
        // course, start near the level shown so far.
        let found = estimate(&laps, None, &query("spa", "car")).1;
        assert_eq!((found.source, found.other_tracks), (Source::OtherTracks, 1));
        // Sessions on this course in this car are counted apart: the course
        // is new in the kart, and the car is new on spa.
        let pairs = |track, car| estimate(&laps, None, &query(track, car)).1.pair_sessions;
        assert_eq!(
            [
                pairs("monza", "car"),
                pairs("monza", "kart"),
                pairs("spa", "car")
            ],
            [4, 0, 0]
        );
        // The course may be why the player lapped like 85, so the level
        // carried to another course keeps a little of the configured 100.
        assert!((85..=90).contains(&found.player_skill), "{found:?}");
        assert!((85..=88).contains(&skill(&laps, "monza", "kart")));
        // The player cannot keep up on the new course: they lap like 70 there.
        race(&mut laps, "spa", "car", 5, 70);
        let spa = skill(&laps, "spa", "car");
        let monza = skill(&laps, "monza", "car");
        // Most of the surprise is the course's; the base gives a little.
        let (at_spa, at_monza) = (
            standing(&laps, &query("spa", "car")),
            standing(&laps, &query("monza", "car")),
        );
        assert_eq!(at_spa.base, at_monza.base);
        assert!(
            at_spa.track <= -6 && at_monza.track > at_spa.track + 6,
            "{at_spa:?} {at_monza:?}"
        );
        assert!(at_spa.track_uncertainty < 16);
        assert_eq!(
            standing(&laps, &query("unseen", "car")),
            Standing {
                track: 0,
                track_uncertainty: 16,
                track_time: None,
                ..at_spa
            }
        );
        assert!((71..=75).contains(&spa), "{spa}");
        assert!((81..=85).contains(&monza), "{monza}");
        assert!(monza < 86);
        // The same holds for a car: quicker than expected in the kart.
        race(&mut laps, "monza", "kart", 6, 100);
        let kart = skill(&laps, "monza", "kart");
        assert!((93..=99).contains(&kart), "{kart}");
        assert!(skill(&laps, "monza", "car") < kart - 6);
        // The kart factor travels to another course, the course factor to
        // another car.
        probe(&mut laps, "spa", "kart", 1.);
        let both = skill(&laps, "spa", "kart");
        assert!(both > spa + 3 && both < kart - 6, "{both}");
    }

    #[test]
    fn a_quicker_car_than_the_field_says_nothing_about_the_player() {
        // The kart laps 20% faster than the car at every skill. The player
        // drives both like skill 85.
        let mut laps = Vec::new();
        probe(&mut laps, "monza", "car", 1.);
        probe(&mut laps, "monza", "kart", 1.);
        for lap in &mut laps {
            if lap.car == "kart" {
                lap.ticks = lap.ticks * 8 / 10;
            }
        }
        for round in 1..=3 {
            race(&mut laps, "monza", "kart", round, 85);
        }
        for lap in &mut laps {
            if lap.car == "kart" && lap.probe.is_none() {
                lap.ticks = lap.ticks * 8 / 10;
            }
        }
        assert!((84..=86).contains(&skill(&laps, "monza", "kart")));
        assert!((84..=87).contains(&skill(&laps, "monza", "car")));
    }

    #[test]
    fn only_clean_laps_in_a_probed_car_are_evidence() {
        let mut laps = Vec::new();
        probe(&mut laps, "monza", "car", 1.);
        race(&mut laps, "monza", "car", 1, 85);
        let found = skill(&laps, "monza", "car");
        let changed = |change: &dyn Fn(&mut Lap)| {
            let mut laps = laps.clone();
            laps.iter_mut()
                .filter(|lap| lap.probe.is_none())
                .for_each(change);
            estimate(&laps, None, &query("monza", "car")).1
        };
        // The spin is set aside, however slow.
        assert_eq!(
            changed(&|lap| if lap.ticks > 2_300 {
                lap.ticks *= 3
            })
            .player_skill,
            found
        );
        for unusable in [
            // Damage that misfires the engine, or a lap without grip.
            &(|lap: &mut Lap| lap.damaged = true) as &dyn Fn(&mut Lap),
            &|lap| lap.grip = None,
            // Never probed here in that car, or on that course.
            &|lap| lap.car = "kart".into(),
            &|lap| lap.track = "spa".into(),
        ] {
            assert_eq!(changed(unusable).source, Source::Configured);
        }
        // Damaged laps of a session are left out; its others count.
        let mixed = changed(&|lap| lap.damaged = lap.ticks > 2_300);
        assert_eq!((mixed.source, mixed.player_skill), (Source::Track, found));
        // One lap is not a pace.
        let mut single = laps.clone();
        let mut seen = 0;
        single.retain(|lap| {
            lap.probe.is_some() || {
                seen += 1;
                seen == 1
            }
        });
        let single = estimate(&single, None, &query("monza", "car")).1;
        assert_eq!(single.source, Source::Configured);
        // Grip the probe measured no cost for makes a lap no evidence; grip
        // it measured is corrected for.
        let mut unmeasured = laps.clone();
        for lap in &mut unmeasured {
            match &mut lap.probe {
                Some(probe) => probe.exponent = None,
                None => {
                    lap.grip = Some(LapGrip {
                        tyre: 0.9,
                        water: 1.,
                    })
                }
            }
        }
        assert_eq!(
            estimate(&unmeasured, None, &query("monza", "car")).1.source,
            Source::Configured
        );
    }

    #[test]
    fn races_on_wearing_tyres_read_the_player_hotlap_reads() {
        // Hotlap: fresh tyres every lap. Races: tyres wear from fresh to 64%
        // grip over the six laps, so the last lap is 22% slower than the
        // first and would be an incident uncorrected.
        let worn = |number: usize| LapGrip {
            tyre: 1. - 0.36 * number as f64 / 5.,
            water: 1.,
        };
        let history = |grip: &dyn Fn(usize) -> LapGrip, race: bool| {
            let mut laps = Vec::new();
            probe(&mut laps, "monza", "car", 1.);
            for round in 1..=5 {
                session(&mut laps, ("monza", "car"), round, 85, grip);
            }
            for lap in laps.iter_mut().filter(|lap| lap.probe.is_none()) {
                lap.race = race;
            }
            estimate(&laps, None, &query("monza", "car"))
        };
        let (hotlap_baseline, hotlap) = history(&|_| FRESH, false);
        let (race_baseline, races) = history(&worn, true);
        assert!(
            race_baseline.abs_diff(hotlap_baseline) <= 1
                && races.player_skill.abs_diff(hotlap.player_skill) <= 1,
            "{races:?} {hotlap:?}"
        );
        assert!(races.player_skill.abs_diff(hotlap.player_skill) < races.uncertainty);
        assert!((84..=86).contains(&races.player_skill), "{races:?}");
        // Every corrected lap counts at full weight: the uncertainty matches.
        assert_eq!(races.uncertainty, hotlap.uncertainty);
    }

    #[test]
    fn a_player_slower_in_the_rain_gets_a_wet_factor_and_keeps_their_dry_level() {
        let rain = |_| LapGrip {
            tyre: 0.88,
            water: 0.8,
        };
        let mut laps = Vec::new();
        probe(&mut laps, "monza", "car", 1.);
        for round in 1..=8 {
            race(&mut laps, "monza", "car", round, 85);
        }
        let dry = standing(&laps, &query("monza", "car"));
        let dry_skill = skill(&laps, "monza", "car");
        assert_eq!(dry.wet, 0);
        // Losing as much as the AI does in the rain moves nothing.
        let mut level = laps.clone();
        for round in 9..=14 {
            session(&mut level, ("monza", "car"), round, 85, rain);
        }
        let matched = standing(&level, &query("monza", "car"));
        assert_eq!(matched.wet, 0);
        assert!(matched.wet_uncertainty < dry.wet_uncertainty);
        // A player who loses more than the AI in the rain laps like 70 there.
        // The wet factor takes it; the dry base and course stay.
        for round in 9..=14 {
            session(&mut laps, ("monza", "car"), round, 70, rain);
        }
        let wet = standing(&laps, &query("monza", "car"));
        let captured = estimate(&laps, None, &query("another track", "another car")).1;
        assert_eq!(i16::from(captured.wet_skill), wet.wet);
        assert_eq!(captured.wet_sessions, 6);
        assert_eq!(captured.wet_uncertainty, wet.wet_uncertainty);
        assert!(wet.wet <= -10, "{wet:?}");
        assert!(wet.base.abs_diff(dry.base) <= 2, "{wet:?} {dry:?}");
        assert!(
            skill(&laps, "monza", "car").abs_diff(dry_skill) <= 2,
            "{wet:?} {dry:?}"
        );
        // A session's dry and wet laps are two observations: its dry laps
        // still read the dry level.
        let mut mixed = laps.clone();
        session(&mut mixed, ("monza", "car"), 15, 85, |number| {
            if number < 3 { FRESH } else { rain(number) }
        });
        let both = standing(&mixed, &query("monza", "car"));
        assert!(both.base.abs_diff(wet.base) <= 2, "{both:?} {wet:?}");
        assert_eq!(
            estimate(&mixed, None, &query("monza", "car"))
                .1
                .track_sessions,
            estimate(&laps, None, &query("monza", "car"))
                .1
                .track_sessions
                + 2
        );
    }

    #[test]
    fn laps_in_traffic_count_corrected_at_half_weight() {
        let mut laps = Vec::new();
        probe(&mut laps, "monza", "car", 1.);
        for round in 1..=3 {
            race(&mut laps, "monza", "car", round, 85);
        }
        let settled = skill(&laps, "monza", "car");
        // A race lapping like `skill` with every lap near other cars for
        // `share` of it and `slower` per cent slower for that.
        let raced = |skill: u8, share: f64, slower: u32| {
            let mut laps = laps.clone();
            race(&mut laps, "monza", "car", 9, skill);
            for lap in laps.iter_mut().filter(|lap| lap.started_ms == 9) {
                lap.ticks = lap.ticks * (100 + slower) / 100;
                lap.traffic = Some(share);
            }
            estimate(&laps, None, &query("monza", "car")).1
        };
        // A race wholly in traffic, 2% slower for it, reads the same player.
        let held = raced(85, 1., 2);
        assert_eq!(held.track_sessions, 4);
        assert!(held.player_skill.abs_diff(settled) <= 1, "{held:?}");
        // Slower or faster than that counts both ways, and less than the same
        // pace in clear air.
        let (slower, alone) = (raced(70, 1., 2).player_skill, raced(70, 0., 0).player_skill);
        assert!(alone < slower && slower < settled - 2, "{alone} {slower}");
        let (faster, alone) = (
            raced(100, 1., 2).player_skill,
            raced(100, 0., 0).player_skill,
        );
        assert!(settled < faster && faster < alone, "{faster} {alone}");
        // Clear laps of a session are preferred to its laps in traffic.
        let mut mixed = laps.clone();
        race(&mut mixed, "monza", "car", 9, 85);
        let mut held = mixed.clone();
        for (number, lap) in held
            .iter_mut()
            .filter(|lap| lap.started_ms == 9)
            .enumerate()
        {
            if number < 2 {
                lap.ticks = lap.ticks * 104 / 100;
                lap.traffic = Some(0.9);
            }
        }
        assert_eq!(skill(&held, "monza", "car"), skill(&mixed, "monza", "car"));
    }

    #[test]
    fn the_challenge_places_the_field_and_a_player_beyond_the_probe_is_held() {
        let mut laps = Vec::new();
        probe(&mut laps, "monza", "car", 1.);
        race(&mut laps, "monza", "car", 1, 85);
        let baseline = |laps: &[Lap], challenge| {
            estimate(
                laps,
                None,
                &Query {
                    challenge,
                    ..query("monza", "car")
                },
            )
            .0
        };
        let (relaxed, balanced, challenging) = (
            baseline(&laps, Challenge::Relaxed),
            baseline(&laps, Challenge::Balanced),
            baseline(&laps, Challenge::Challenging),
        );
        assert!(relaxed < balanced && balanced < challenging);
        // Without evidence every challenge starts at the configured baseline.
        laps.retain(|lap| lap.probe.is_some());
        assert_eq!(baseline(&laps, Challenge::Relaxed), 100);
        // Far slower than the slowest probed skill: the direction, not the
        // distance.
        race(&mut laps, "monza", "car", 1, 20);
        for lap in laps.iter_mut().filter(|lap| lap.probe.is_none()) {
            lap.ticks *= 2;
        }
        let slow = estimate(&laps, None, &query("monza", "car")).1;
        assert!(slow.player_skill < 40, "{slow:?}");
        // Faster than any probed skill: held near the end of the probe.
        let mut flat = Vec::new();
        probe(&mut flat, "monza", "car", 1.);
        for lap in &mut flat {
            if lap.skill.unwrap() > 100. {
                lap.ticks = LAP as u32;
            }
        }
        race(&mut flat, "monza", "car", 1, 100);
        for lap in flat.iter_mut().filter(|lap| lap.probe.is_none()) {
            lap.ticks = lap.ticks * 97 / 100;
        }
        // That far past the last probed skill the player is surely beyond
        // the probe: at least that skill, and no slower field than its
        // fastest whatever the challenge.
        let (baseline, fast) = estimate(
            &flat,
            None,
            &Query {
                challenge: Challenge::Relaxed,
                ..query("monza", "car")
            },
        );
        assert!((126..=130).contains(&fast.player_skill), "{fast:?}");
        assert_eq!(baseline, 130);
        // A later session inside the probed skills ends that.
        race(&mut flat, "monza", "car", 2, 90);
        let (baseline, slower) = estimate(&flat, None, &query("monza", "car"));
        assert!(
            baseline < slower.player_skill && slower.player_skill < 126,
            "{slower:?}"
        );
    }

    #[test]
    fn a_flat_response_keeps_the_skill_nearest_the_level() {
        // On imola the AI laps alike from skill 55 to 110.
        let mut laps = Vec::new();
        probe(&mut laps, "monza", "car", 1.);
        probe(&mut laps, "imola", "car", 1.);
        reprobe(&mut laps, "imola", "car", |skill| match skill {
            55..=110 => lap(55, 1.),
            _ => lap(skill, 1.),
        });
        for round in 1..=3 {
            race(&mut laps, "monza", "car", round, 92);
        }
        // The configured baseline and the player's level lie in the stretch,
        // so neither becomes its lowest skill.
        let (monza, imola) = (query("monza", "car"), query("imola", "car"));
        assert_eq!(standing(&laps, &imola).base, standing(&laps, &monza).base);
        let (baseline, found) = estimate(&laps, None, &imola);
        assert_eq!(found.source, Source::OtherTracks);
        assert!((88..=95).contains(&found.player_skill), "{found:?}");
        // No skill of the stretch laps slower than the player: a field that
        // does starts below it.
        assert!(baseline < 55, "{baseline}");
    }

    /// A dry race in clear air on fresh tyres: each row is a lap's sector
    /// ticks, or its lap time alone where it timed no lines.
    fn timed(laps: &mut Vec<Lap>, (track, car): (&str, &str), started_ms: i64, rows: &[&[u32]]) {
        laps.extend(rows.iter().map(|sectors| Lap {
            probe: None,
            race: true,
            session: format!("{track}-{started_ms}"),
            track: track.into(),
            started_ms,
            skill: None,
            car: car.into(),
            grip: Some(FRESH),
            damaged: false,
            ticks: sectors.iter().sum(),
            sectors: sectors.to_vec(),
            opening: false,
            traffic: Some(0.),
            in_lap: false,
            out_lap: false,
        }));
    }

    #[test]
    fn a_session_is_the_lap_its_typical_sectors_add_up_to() {
        let lap = |sectors: &[f64], opening| Driven {
            sectors: sectors.to_vec(),
            clear: true,
            opening,
            in_lap: false,
            out_lap: false,
        };
        let whole = |ticks: &[f64]| -> Vec<Driven> {
            ticks.iter().map(|ticks| lap(&[*ticks], false)).collect()
        };
        // Each sector's median: a mistake costs the sector it happened in.
        let (ticks, steady) = read(
            &[
                lap(&[100., 100., 130.], false),
                lap(&[100., 120., 100.], false),
                lap(&[125., 100., 100.], false),
                lap(&[100., 100., 100.], false),
            ],
            true,
            &[],
        )
        .unwrap();
        assert_eq!(ticks, 300.);
        // Three agreeing times a sector are a little short of full weight.
        assert!(
            (steady - PACE_SIGMA / 0.75f64.sqrt()).abs() < 1e-9,
            "{steady}"
        );
        // The opening lap's first sector starts on the grid; its others
        // count, and it is no lap of its own.
        let opened = [
            lap(&[103., 100., 100.], true),
            lap(&[100., 100., 100.], false),
            lap(&[104., 100., 100.], false),
        ];
        assert_eq!(read(&opened, true, &[]).unwrap().0, 302.);
        // Beside the opening lap's flying sectors one full lap is a race
        // pace, as unsure as its lone first sector and a quarter of full
        // weight make it.
        let expected = (PACE_SIGMA.powi(2) * 4. + (100. * LONE).powi(2) / 300f64.powi(2)).sqrt();
        for race in [true, false] {
            let (ticks, lone) = read(&opened[..2], race, &[]).unwrap();
            assert_eq!(ticks, 300.);
            assert!((lone - expected).abs() < 1e-9, "{lone}");
        }
        // Alone it is no race pace; outside races, as in qualifying, it is.
        assert!(read(&opened[1..2], true, &[]).is_none());
        assert_eq!(read(&opened[1..2], false, &[]).unwrap().0, 300.);
        assert!(
            read(&opened[..1], false, &[]).is_none(),
            "an opening lap is no lap"
        );
        // One fast lap alone sets none of the others aside, and laps far
        // apart are a pace less sure of itself.
        let (ticks, apart) = read(&whole(&[900., 1_000., 1_010., 1_020.]), true, &[]).unwrap();
        assert_eq!(ticks, 1_005.);
        assert!(apart > 2. * PACE_SIGMA, "{apart}");
        // A lap 7% slower than the second fastest is an incident.
        let (ticks, sure) =
            read(&whole(&[1_000., 1_000., 1_000., 1_000., 1_080.]), true, &[]).unwrap();
        assert_eq!((ticks, sure), (1_000., PACE_SIGMA));
        // Laps that timed different lines are read whole.
        let mixed = [lap(&[500., 500.], false), lap(&[400., 300., 300.], false)];
        assert_eq!(read(&mixed, true, &[]).unwrap().0, 1_000.);
        // Without two laps in clear air every lap counts, at half weight.
        let mut held = whole(&[1_000.; 4]);
        for lap in &mut held[1..] {
            lap.clear = false;
        }
        let (ticks, unsure) = read(&held, true, &[]).unwrap();
        assert_eq!(ticks, 1_000.);
        assert!((unsure - PACE_SIGMA * 2f64.sqrt()).abs() < 1e-9, "{unsure}");
    }

    #[test]
    fn a_pit_stop_costs_only_the_sectors_it_spent_in_the_pit_lane() {
        let lap = |sectors: &[f64], opening, (in_lap, out_lap)| Driven {
            sectors: sectors.to_vec(),
            clear: true,
            opening,
            in_lap,
            out_lap,
        };
        let (none, stop, exit) = ((false, false), (true, false), (false, true));
        // A short race: the stop ends the second lap in the last sector, and
        // the third leaves the pit lane in the first.
        let pitted = [
            lap(&[300., 100., 100., 100.], true, none),
            lap(&[100., 110., 100., 450.], false, stop),
            lap(&[160., 106., 100., 100.], false, exit),
        ];
        // The stop and the pit exit are set aside: the first sector keeps
        // only the in-lap's time. Away from the pit lane their times count
        // as any lap's.
        let even = [0.25; 4];
        let (ticks, sigma) = read(&pitted, true, &even).unwrap();
        assert_eq!(ticks, 100. + 106. + 100. + 100.);
        let variance = (100. * LONE).powi(2) + 76. / 9.;
        let expected = (PACE_SIGMA.powi(2) * 4. + variance / ticks.powi(2)).sqrt();
        assert!((sigma - expected).abs() < 1e-9, "{sigma} {expected}");
        // Without the probe's shares the stop cannot be found, and the
        // out-lap alone leaves the first sector without a time.
        assert!(read(&pitted, true, &[]).is_none());
        // With no lap beside it, the out-lap leaves the pit lane through its
        // first two sectors, and the first takes the probe's share.
        let exit_only = [
            lap(&[300., 100., 100., 100.], true, none),
            lap(&[160., 112., 100., 100.], false, exit),
        ];
        assert_eq!(read(&exit_only, true, &even).unwrap().0, 400.);
        // A stop in the first sector, which no other lap timed, leaves it
        // the probe's share of the lap the others add up to.
        let early = [
            lap(&[300., 100., 100., 100.], true, none),
            lap(&[450., 100., 100., 100.], false, stop),
        ];
        let splits = [0.2, 0.3, 0.3, 0.2];
        let (ticks, _) = read(&early, true, &splits).unwrap();
        assert!((ticks - 300. / 0.8).abs() < 1e-9, "{ticks}");
        // Read whole, a pit stop's lap would hold the stop.
        let whole = [
            lap(&[1_000.], false, none),
            lap(&[1_000.], false, none),
            lap(&[1_350.], false, stop),
        ];
        assert_eq!(read(&whole, true, &even).unwrap().0, 1_000.);
        assert!(read(&whole[1..], true, &even).is_none());
    }

    #[test]
    fn a_short_race_with_a_pit_stop_reads_the_player() {
        let mut laps = Vec::new();
        probe(&mut laps, "monza", "car", 1.);
        let unknown = skill(&laps, "monza", "car");
        // Three laps like skill 80: the opening lap, an in-lap that stops in
        // its last sector and an out-lap that leaves the pit lane in its
        // first.
        let third = lap(80, 1.) / 3;
        let mut race = laps.clone();
        timed(
            &mut race,
            ("monza", "car"),
            1,
            &[
                &[third * 3, third, third],
                &[third, third, third * 4],
                &[third * 2, third, third],
            ],
        );
        let session = race.len() - 3;
        race[session].opening = true;
        race[session + 1].in_lap = true;
        race[session + 2].out_lap = true;
        // Without the probe's sector times the stop cannot be found.
        assert_eq!(skill(&race, "monza", "car"), unknown);
        for lap in race.iter_mut().filter(|lap| lap.probe.is_some()) {
            let third = lap.ticks / 3;
            lap.sectors = vec![third, third, lap.ticks - 2 * third];
        }
        let found = skill(&race, "monza", "car");
        assert!((80..unknown).contains(&found), "{found} {unknown}");
        // Read as ordinary laps, the pit exit would count.
        let mut whole = race.clone();
        for lap in &mut whole[session..] {
            (lap.in_lap, lap.out_lap) = (false, false);
        }
        assert!(skill(&whole, "monza", "car") < found);
    }

    #[test]
    fn one_qualifying_lap_reads_the_player_and_one_race_lap_does_not() {
        let mut laps = Vec::new();
        probe(&mut laps, "monza", "car", 1.);
        let unknown = skill(&laps, "monza", "car");
        // One flying lap like skill 80, its run-up never stored.
        let third = lap(80, 1.) / 3;
        let mut race = laps.clone();
        timed(&mut race, ("monza", "car"), 1, &[&[third; 3]]);
        assert_eq!(skill(&race, "monza", "car"), unknown);
        let mut qualifying = race.clone();
        for lap in &mut qualifying {
            lap.race = false;
        }
        let found = skill(&qualifying, "monza", "car");
        assert!((80..unknown).contains(&found), "{found} {unknown}");
        // Unsure as it is, four laps say more.
        let mut steady = laps.clone();
        timed(
            &mut steady,
            ("monza", "car"),
            1,
            &[&[third; 3] as &[u32]; 4],
        );
        assert!(skill(&steady, "monza", "car") <= found);
    }

    #[test]
    fn sector_times_read_the_player_behind_their_mistakes() {
        let mut laps = Vec::new();
        probe(&mut laps, "monza", "car", 1.);
        // Four laps like skill 85, each losing 15% of one sector: every lap
        // is 5% slow and none an incident beside the others.
        let clean = lap(85, 1.) / 3;
        let rows: Vec<Vec<u32>> = (0..4)
            .map(|number| {
                (0..3)
                    .map(|sector| clean * if sector == number % 3 { 115 } else { 100 } / 100)
                    .collect()
            })
            .collect();
        let rows: Vec<&[u32]> = rows.iter().map(Vec::as_slice).collect();
        let mut by_sector = laps.clone();
        timed(&mut by_sector, ("monza", "car"), 1, &rows);
        let found = skill(&by_sector, "monza", "car");
        assert!((84..=88).contains(&found), "{found}");
        // Stored without sector times, the same laps read 5% slower.
        let mut whole = by_sector.clone();
        for lap in whole.iter_mut().filter(|lap| lap.probe.is_none()) {
            lap.sectors.clear();
        }
        assert!(skill(&whole, "monza", "car") < found - 8);
        // An opening lap is evidence only with its sector times, and never a
        // lap of its own: in a race it makes one full lap enough.
        let full: &[u32] = &[clean, clean, clean];
        let mut opened = laps.clone();
        timed(
            &mut opened,
            ("monza", "car"),
            1,
            &[&[clean * 2, clean, clean], full],
        );
        let first = opened.len() - 2;
        opened[first].opening = true;
        let source = |laps: &[Lap]| estimate(laps, None, &query("monza", "car")).1.source;
        assert_eq!(source(&opened), Source::Track);
        let mut untimed = opened.clone();
        untimed[first].sectors.clear();
        assert_eq!(source(&untimed), Source::Configured);
        timed(&mut opened, ("monza", "car"), 1, &[full]);
        assert_eq!(source(&opened), Source::Track);
        let with_opening = skill(&opened, "monza", "car");
        assert!((84..=88).contains(&with_opening), "{with_opening}");
        opened[first].sectors.clear();
        assert_eq!(skill(&opened, "monza", "car"), with_opening);
    }

    #[test]
    fn one_fast_lap_alone_is_no_pace_and_one_race_cannot_swing_what_carries() {
        // The player knows the car on monza and spa, and has driven neither
        // imola nor the kart.
        let mut laps = Vec::new();
        for track in ["monza", "spa", "imola"] {
            probe(&mut laps, track, "car", 1.);
            probe(&mut laps, track, "kart", 1.);
        }
        for round in 1..=3 {
            race(&mut laps, "monza", "car", round, 85);
            race(&mut laps, "spa", "car", round, 85);
        }
        let level = |laps: &[Lap], track, car| i32::from(skill(laps, track, car));
        let settled = level(&laps, "imola", "kart");
        assert!((84..=90).contains(&settled), "{settled}");
        // On imola in the kart: three laps like skill 70 and one 10% faster
        // than the AI's best. Read against that lap alone the player would
        // be beyond every probed skill.
        let (slow, fast) = (lap(70, 1.), lap(130, 1.) * 9 / 10);
        let mut odd = laps.clone();
        timed(
            &mut odd,
            ("imola", "kart"),
            9,
            &[&[slow], &[slow], &[fast], &[slow]],
        );
        let read = level(&odd, "imola", "kart");
        assert!((70..settled).contains(&read), "{read}");
        // Four such laps are a pace: the player is at least the fastest
        // probed skill there. The course takes most of it; the base and the
        // kart, which carry to other courses, move a standard deviation at
        // most.
        let mut quick = laps.clone();
        timed(&mut quick, ("imola", "kart"), 9, &[&[fast] as &[u32]; 4]);
        assert!(level(&quick, "imola", "kart") > settled + 20);
        assert!(level(&quick, "imola", "car") > settled + 15);
        assert!(level(&quick, "monza", "car") <= settled + 3);
        assert!(level(&quick, "monza", "kart") <= settled + 8);
        // On a course the player knows the surprise would be the kart's: it
        // still moves by no more than the standard deviation it was unsure
        // by, and the course keeps the rest.
        let mut known = laps.clone();
        race(&mut known, "monza", "kart", 9, 50);
        let parts = |laps: &[Lap]| breakdown(laps, &query("monza", "kart"));
        let (before, after) = (parts(&laps), parts(&known));
        assert!(after.skill < before.skill - 20., "{after:?}");
        assert!((after.car + CAR_SIGMA).abs() < 1e-9, "{after:?}");
        assert!(after.track < before.track - 10., "{before:?} {after:?}");
        assert!(level(&known, "monza", "car") < level(&known, "spa", "car"));
    }

    #[test]
    fn a_pace_many_skills_fit_tells_a_level_among_them_nothing() {
        // On imola the AI laps alike from skill 55 to 110.
        let mut laps = Vec::new();
        probe(&mut laps, "monza", "car", 1.);
        probe(&mut laps, "imola", "car", 1.);
        reprobe(&mut laps, "imola", "car", |skill| match skill {
            55..=110 => lap(55, 1.),
            _ => lap(skill, 1.),
        });
        for round in 1..=3 {
            race(&mut laps, "monza", "car", round, 85);
        }
        let before = estimate(&laps, None, &query("imola", "car")).1;
        // The player laps imola at that pace, as every skill of the stretch
        // would.
        let mut flat = laps.clone();
        timed(
            &mut flat,
            ("imola", "car"),
            9,
            &[&[lap(55, 1.)] as &[u32]; 4],
        );
        let after = estimate(&flat, None, &query("imola", "car")).1;
        assert_eq!(
            (after.source, after.track_sessions, after.player_skill),
            (Source::Track, 1, before.player_skill)
        );
        // A little slower than the stretch is below it, and counts.
        let mut slower = laps.clone();
        timed(
            &mut slower,
            ("imola", "car"),
            9,
            &[&[lap(55, 1.) * 102 / 100] as &[u32]; 4],
        );
        let below = estimate(&slower, None, &query("imola", "car")).1;
        assert!(below.player_skill + 10 < before.player_skill, "{below:?}");
    }

    #[test]
    fn two_races_far_from_the_estimate_ask_for_laps_alone() {
        let mut laps = Vec::new();
        probe(&mut laps, "monza", "car", 1.);
        for round in 1..=8 {
            race(&mut laps, "monza", "car", round, 90);
        }
        let ask = |laps: &[Lap]| advice(laps, &query("monza", "car"));
        assert_eq!(ask(&laps), Advice::None);
        // One odd race is an odd race.
        race(&mut laps, "monza", "car", 9, 60);
        assert_eq!(ask(&laps), Advice::None);
        // A second one the same way is not.
        race(&mut laps, "monza", "car", 10, 55);
        assert_eq!(ask(&laps), Advice::Unexpected);
        // Laps alone answer it, whatever they show.
        let mut alone = laps.clone();
        race(&mut alone, "monza", "car", 11, 55);
        for lap in alone.iter_mut().filter(|lap| lap.started_ms == 11) {
            lap.race = false;
        }
        assert_eq!(ask(&alone), Advice::None);
        // One far above after one far below is noise, not a trend.
        let mut swing = laps.clone();
        swing.retain(|lap| lap.started_ms != 10);
        race(&mut swing, "monza", "car", 10, 120);
        assert_eq!(ask(&swing), Advice::None);
    }

    #[cfg(not(target_arch = "wasm32"))]
    /// A calibration session's AI lap at `skill` taking `ticks`.
    fn support(track: &str, car: &str, started_ms: i64, skill: u8, ticks: u32) -> Lap {
        Lap {
            probe: None,
            race: false,
            session: format!("calibration-{started_ms}"),
            track: track.into(),
            started_ms,
            skill: Some(f64::from(skill)),
            car: car.into(),
            grip: Some(FRESH),
            damaged: false,
            ticks,
            sectors: Vec::new(),
            opening: false,
            traffic: Some(0.),
            in_lap: false,
            out_lap: false,
        }
    }

    #[test]
    fn calibration_ai_supports_the_newest_probe_before_them() {
        let mut laps = Vec::new();
        probe(&mut laps, "monza", "car", 1.);
        let curve = |laps: &[Lap]| estimate(laps, None, &query("monza", "car")).1.response;
        let probed = curve(&laps);
        assert!(interpolate(&probed, 85) > interpolate(&probed, 90));
        // Skill 85 lapped like the probe's 90 in a session after the probe.
        let mut supported = laps.clone();
        supported.push(support("monza", "car", 10, 85, lap(90, 1.)));
        let curve85 = curve(&supported);
        assert!((interpolate(&curve85, 85) - interpolate(&probed, 90)).abs() <= 3);
        assert!((interpolate(&curve85, 70) - interpolate(&probed, 70)).abs() <= 1);
        // A session before the newest probe, another course, another car or
        // worn tyres support nothing.
        let mut ignored = laps.clone();
        ignored.push(support("monza", "car", -1, 85, lap(90, 1.)));
        ignored.push(support("imola", "car", 10, 85, lap(90, 1.)));
        ignored.push(support("monza", "other", 10, 85, lap(90, 1.)));
        ignored.push(Lap {
            grip: Some(LapGrip {
                tyre: 0.8,
                water: 1.,
            }),
            ..support("monza", "car", 10, 85, lap(90, 1.))
        });
        assert_eq!(curve(&ignored), probed);
        // A slow calibration lap high up is flattened like a probe's.
        let mut slow = laps.clone();
        slow.push(support("monza", "car", 10, 120, lap(80, 1.)));
        let flattened = curve(&slow);
        assert_eq!(interpolate(&flattened, 120), interpolate(&flattened, 110));
    }

    #[test]
    fn the_breakdown_adds_the_base_and_the_factors_up_to_the_estimate() {
        let mut laps = Vec::new();
        probe(&mut laps, "monza", "car", 1.);
        let before = breakdown(&laps, &query("monza", "car"));
        assert_eq!(before.rounded(), [100, 0, 0, 100]);
        assert_eq!((before.sessions, before.certainty()), (0, 0));
        race(&mut laps, "monza", "car", 1, 85);
        race(&mut laps, "monza", "car", 2, 88);
        let after = breakdown(&laps, &query("monza", "car"));
        let [base, track, car, skill] = after.rounded();
        assert_eq!(base + track + car, skill);
        assert!((after.base + after.track + after.car - after.skill).abs() < 1e-9);
        assert_eq!(
            skill,
            i32::from(estimate(&laps, None, &query("monza", "car")).1.player_skill)
        );
        assert_eq!(after.sessions, 2);
        assert!(after.certainty() > before.certainty() && after.sigma < before.sigma);
        // The same level as lap times on the probed course: the probe's lap
        // at that skill, in parts that add up, with a narrower spread.
        let (was, now) = (before.times.unwrap(), after.times.unwrap());
        assert_eq!((was.lap, was.track, was.car), (LAP, 0., 0.));
        assert!(
            (now.lap - f64::from(lap(skill as u8, 1.))).abs() < 15.,
            "{now:?}"
        );
        assert!(now.lap > was.lap && now.sigma < was.sigma && now.sigma > 0.);
        assert!((now.base + now.track + now.car - now.lap).abs() < 1e-9);
        // A course never probed in this car has no lap times to give.
        assert_eq!(breakdown(&laps, &query("spa", "car")).times, None);
        assert_eq!(standing(&laps, &query("spa", "car")).track_time, None);
        let here = standing(&laps, &query("monza", "car"));
        assert_eq!(
            here.track_time.map(|time| time.0),
            Some(now.track.round() as i32)
        );
        assert_eq!(lap_text(2_461.4), "24.61");
        assert_eq!(lap_text(8_461.), "1:24.61");
        assert_eq!(
            [-32.4, 9.6, 0.2, -120.].map(delta_text),
            ["-0.32", "+0.10", "+0.00", "-1.20"]
        );
    }

    #[test]
    fn calibration_wants_three_consistent_laps_around_the_player() {
        assert_eq!(consistent_laps(&[]), 0);
        assert_eq!(consistent_laps(&[1_000, 1_050, 1_100]), 1);
        assert_eq!(consistent_laps(&[1_000, 1_020, 1_100, 1_029, 990]), 3);
        assert_eq!(calibration_skills(100), [80, 90, 100, 110, 120]);
        assert_eq!(calibration_skills(5), [0, 5, 15, 25]);
        assert_eq!(calibration_skills(195), [175, 185, 195, 200]);
    }

    /// A stored lap's driver of car "car".
    fn participant_driver(
        id: &str,
        profile: Option<&str>,
        controller: &str,
    ) -> crate::session::Driver {
        crate::session::Driver {
            id: id.into(),
            profile_id: profile.map(str::to_owned),
            label: id.into(),
            controller: if controller == "ai" {
                crate::session::metadata::Controller::Ai
            } else {
                crate::session::metadata::Controller::Human
            },
            definition_sha256: "car".into(),
            ..Default::default()
        }
    }

    #[test]
    fn calibration_sessions_store_their_ai_as_probe_support() {
        let directory = std::env::temp_dir().join(crate::profiles::new_id());
        let path = directory.join(crate::lap_database::FILE_NAME);
        for (session, calibration) in [("plain", false), ("calibration", true)] {
            let mut metadata = crate::session::metadata::test_metadata();
            metadata.physics = crate::release::stamp(crate::session::PHYSICS);
            metadata.launch_options.hotlap = true;
            metadata.launch_options.calibration = calibration;
            let writer = crate::lap_database::Writer::open(
                &path,
                crate::lap_database::Context {
                    session_id: Some(session.into()),
                    track_sha256: "course".into(),
                    track_name: "Course".into(),
                    mode: "hotlap".into(),
                    run_source: "interactive".into(),
                    physics: crate::lap_database::Physics::session(&metadata),
                    ..crate::lap_database::test_context()
                },
            )
            .unwrap();
            for (participant, profile, controller, skill) in [
                ("driver0", Some("p"), "human", None),
                ("driver1", None, "ai", Some(95.)),
            ] {
                for number in 2..=3 {
                    writer
                        .record(crate::lap_database::Lap {
                            weather: Default::default(),
                            participant: participant_driver(participant, profile, controller),
                            effective_skill: skill,
                            peak_skill: None,
                            number,
                            start_tick: number as u64 * 2_000,
                            end_tick: (number as u64 + 1) * 2_000,
                            start_sample_tick: number as u64 * 2_000,
                            start: Default::default(),
                            end: Default::default(),
                            grip: Some(FRESH),
                            in_lap: false,
                            out_lap: false,
                            service_ticks: 0,
                            pit_stops: 0,
                            partial: false,
                            traffic_samples: 0,
                            traffic_fraction: Some(0.),
                            excursion_ticks: None,
                            sectors: Vec::new(),
                            trajectory: None,
                        })
                        .unwrap();
                }
            }
            writer.flush().unwrap();
        }
        let mut laps: Vec<_> = load(&path, "p")
            .unwrap()
            .into_iter()
            .map(|lap| (lap.session, lap.probe, lap.skill))
            .collect();
        laps.sort_by(|a, b| a.0.cmp(&b.0).then(a.2.partial_cmp(&b.2).unwrap()));
        laps.dedup();
        // The player's laps of both; AI only from the calibration session.
        assert_eq!(
            laps,
            [
                ("calibration".into(), None, None),
                ("calibration".into(), None, Some(95.)),
                ("plain".into(), None, None),
            ]
        );
        std::fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn stored_sessions_load_the_profiles_laps_and_every_probe() {
        let directory = std::env::temp_dir().join(crate::profiles::new_id());
        let path = directory.join(crate::lap_database::FILE_NAME);
        assert_eq!(load(&path, "p").unwrap(), Vec::new());
        crate::lap_database::cameras::load(&path, "course").unwrap();
        assert_eq!(load(&path, "p").unwrap(), Vec::new());
        for (session, mode, source, probe) in [
            ("race", "race", "interactive", None),
            ("quali", "qualifying", "interactive", None),
            ("hot", "hotlap", "interactive", None),
            (
                "probe",
                "calibration",
                "headless",
                Some(("dry", Some(0.45))),
            ),
            ("wet", "calibration", "headless", Some(("wet", None))),
            ("practice", "practice", "interactive", None),
            ("script", "race", "scripted", None),
        ] {
            let writer = crate::lap_database::Writer::open(
                &path,
                crate::lap_database::Context {
                    session_id: Some(session.into()),
                    track_sha256: "course".into(),
                    track_name: "Course".into(),
                    mode: mode.into(),
                    run_source: source.into(),
                    physics: crate::lap_database::Physics::Probe {
                        physics: crate::release::stamp(crate::session::PHYSICS),
                    },
                    probe: probe.map(
                        |(kind, exponent)| serde_json::json!({"kind":kind,"exponent":exponent}),
                    ),
                    ..crate::lap_database::test_context()
                },
            )
            .unwrap();
            for (participant, profile, controller, skill) in [
                ("driver0", "p", "human", None),
                ("driver1", "ai-1", "ai", Some(90.5)),
                ("driver2", "q", "human", None),
            ] {
                for number in 1..=5 {
                    let damage = crate::lap_database::Snapshot {
                        damage: if number == 5 { DAMAGE } else { DAMAGE - 1 },
                        ..Default::default()
                    };
                    writer
                        .record(crate::lap_database::Lap {
                            weather: Default::default(),
                            participant: participant_driver(participant, Some(profile), controller),
                            effective_skill: skill,
                            peak_skill: None,
                            number,
                            start_tick: (number as u64 - 1) * 2_000,
                            end_tick: number as u64 * 2_000,
                            start_sample_tick: (number as u64 - 1) * 2_000,
                            start: Default::default(),
                            end: damage,
                            grip: (number != 4).then_some(LapGrip {
                                tyre: 0.9,
                                water: 0.7,
                            }),
                            in_lap: number == 3,
                            out_lap: false,
                            service_ticks: 0,
                            pit_stops: 0,
                            partial: false,
                            traffic_samples: 0,
                            traffic_fraction: None,
                            excursion_ticks: None,
                            sectors: if number <= 2 {
                                vec![500, 1_500]
                            } else {
                                Vec::new()
                            },
                            trajectory: None,
                        })
                        .unwrap();
                }
            }
            writer.flush().unwrap();
            std::thread::sleep(std::time::Duration::from_millis(3));
        }
        let mut laps = load(&path, "p").unwrap();
        // The player's laps of every timed interactive session, and the
        // probes' AI: race AI are not evidence.
        let mut sessions: Vec<_> = laps
            .iter()
            .map(|lap| {
                (
                    lap.session.as_str(),
                    lap.race,
                    lap.probe.map(|probe| (probe.wet, probe.exponent)),
                    lap.skill.map(|skill| (skill * 10.) as u32),
                )
            })
            .collect();
        sessions.sort_by_key(|lap| lap.0);
        sessions.dedup();
        assert_eq!(
            sessions,
            [
                ("hot", false, None, None),
                ("probe", false, Some((false, Some(0.45))), Some(905)),
                ("quali", false, None, None),
                ("race", true, None, None),
                ("wet", false, Some((true, None)), Some(905)),
            ]
        );
        // The player's opening laps come with their sector times; an AI's
        // opening lap is no clean lap of its skill.
        let opening: Vec<_> = laps.iter().filter(|lap| lap.opening).collect();
        assert_eq!(opening.len(), 3);
        assert!(
            opening
                .iter()
                .all(|lap| lap.skill.is_none() && lap.sectors == [500, 1_500])
        );
        laps.retain(|lap| !lap.opening);
        assert_eq!(
            laps.len(),
            18,
            "the player's laps 2 to 5 per session, a probe's 2, 4 and 5"
        );
        // The player's in-lap comes marked; an AI's in-lap is never a clean
        // lap of its skill.
        assert!(
            laps.iter()
                .filter(|lap| lap.in_lap)
                .all(|lap| lap.skill.is_none() && lap.probe.is_none())
        );
        assert_eq!(laps.iter().filter(|lap| lap.in_lap).count(), 3);
        assert!(laps.iter().all(|lap| !lap.out_lap));
        assert_eq!(
            laps.iter()
                .filter(|lap| lap.sectors == [500, 1_500])
                .count(),
            5,
            "lap 2 of each"
        );
        assert!(laps.iter().all(|lap| lap.sectors.len() != 1));
        assert!(
            laps.iter()
                .all(|lap| lap.ticks == 2_000 && lap.car == "car")
        );
        // Lap 4 took no grip sample; lap 5 ended damaged.
        let mut shown: Vec<_> = laps
            .iter()
            .filter(|lap| lap.session == "race")
            .map(|lap| (lap.grip, lap.damaged))
            .collect();
        shown.sort_by_key(|(grip, damaged)| (grip.is_none(), *damaged));
        let grip = Some(LapGrip {
            tyre: 0.9,
            water: 0.7,
        });
        assert_eq!(
            shown,
            [(grip, false), (grip, false), (grip, true), (None, false)]
        );
        // Probes belong to no profile.
        let probes = load(&path, "nobody").unwrap();
        assert_eq!(probes.len(), 6);
        assert!(probes.iter().all(|lap| lap.probe.is_some()));
        std::fs::remove_dir_all(directory).unwrap();
    }
}
