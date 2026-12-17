//! Round-owned AI difficulty. Allocation never touches the physical world's RNG.
use crate::session::metadata::Driver;
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    Fixed,
    Dynamic,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Range {
    None,
    Low,
    Medium,
    High,
}
impl Range {
    pub fn radius(self) -> u8 {
        match self {
            Self::None => 0,
            Self::Low => 5,
            Self::Medium => 10,
            Self::High => 20,
        }
    }
}

/// Who chooses the Dynamic baseline: lap evidence or the configured value.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BaselineMode {
    Auto,
    Manual,
}

/// Where a mid-pace AI in clear air should lap relative to the player.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Challenge {
    Relaxed,
    Balanced,
    Challenging,
}
impl Challenge {
    /// Intended AI lap-time deficit in 1/10000 of the player pace.
    pub fn deficit(self) -> i64 {
        match self {
            Self::Relaxed => 200,
            // Level would leave the player no room: an AI makes no mistakes.
            Self::Balanced => 75,
            Self::Challenging => -100,
        }
    }
}

/// A round whose estimate is unsure by this many skill points starts by
/// finding the target's pace even on a course driven in this car before.
pub const UNSURE: u8 = 12;
/// Starting standard deviation for the player-wide wet difference.
pub(crate) const fn wet_prior() -> u8 {
    10
}
const WET_UNSURE: u8 = 7;

/// Authority of the in-race correction.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Adjustment {
    None,
    Low,
    Medium,
    High,
}

/// Strength of the gap-based catch-up: how much lap time an AI ahead of the
/// player gives up. Unlike the in-race correction it follows position.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CatchUp {
    None,
    Low,
    Medium,
    High,
}
impl CatchUp {
    /// Largest share of lap time an AI ahead slows down by, in 1/10000.
    pub fn limit(self) -> u16 {
        match self {
            Self::None => 0,
            Self::Low => 300,
            Self::Medium => 600,
            Self::High => 1_200,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Source {
    /// Sessions on this course.
    Track,
    /// The player's level on other courses.
    OtherTracks,
    /// No usable evidence: the configured baseline.
    Configured,
}

/// Evidence lookup result captured with the round.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Resolution {
    /// Identity of the human the field follows; None without a human.
    pub target: Option<String>,
    pub source: Source,
    /// AI skill expected to match the target's lap pace.
    pub player_skill: u8,
    /// Player-wide skill difference in the wet. Older saved rounds start neutral.
    #[serde(default)]
    pub wet_skill: i8,
    #[serde(default = "wet_prior")]
    pub wet_uncertainty: u8,
    #[serde(default)]
    pub wet_sessions: u32,
    /// One standard deviation of that estimate, in skill points.
    pub uncertainty: u8,
    pub track_sessions: u32,
    /// Sessions on this course in the target's car.
    pub pair_sessions: u32,
    pub other_tracks: u32,
    /// The probe's clean lap at skill 100 on this course in the target's car,
    /// in ticks. None where the pair was never probed: `response` is then the
    /// generic one and the race has nothing to read the target's laps on.
    pub reference: Option<u32>,
    /// Each sector's share of that clean lap in 1/10000, the finish line's
    /// last, adding up to 10000. Empty where the probe timed no sectors: the
    /// race then reads the target by the whole lap only.
    pub splits: Vec<u16>,
    /// Lap time by skill on this course in the target's car: (skill, 1/10000
    /// slower than skill 100) knots joined by straight lines.
    pub response: crate::physics::skill_trim::Curve,
    /// What tyre and water grip cost a lap on this course in the target's
    /// car, as probed: `lap = clean lap × grip^-k` with `k` in 1/1000. None
    /// where the probe measured none.
    pub exponents: [Option<u16>; 2],
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Adaptive {
    pub estimator: u32,
    pub configured_baseline: u8,
    pub challenge: Challenge,
    pub adjustment: Adjustment,
    /// None until the session has consulted lap evidence.
    pub resolution: Option<Resolution>,
    /// Resolved by the round's qualifying, before its laps: the race after
    /// it resolves again, reading them, and captures that instead. Replays
    /// recorded before it have none.
    #[serde(default)]
    pub qualifying: bool,
}
impl Adjustment {
    fn halvings(self) -> u8 {
        match self {
            Self::None => 0,
            Self::Low => 1,
            Self::Medium => 3,
            Self::High => 4,
        }
    }
}

impl Adaptive {
    fn wet_finding(&self) -> bool {
        self.resolution.as_ref().is_some_and(|r| {
            r.exponents[1].is_some()
                && (self.finding() || r.wet_sessions == 0 || r.wet_uncertainty >= WET_UNSURE)
        })
    }

    /// In-race authority: the largest lap-time change towards a faster field
    /// and towards a slower one, in 1/10000 of the lap time, how often a lap
    /// halves the difference while the field finds the target's pace, and
    /// the largest change per lap towards a slower field while it holds it.
    /// A slower field has twice the authority of a faster one, and both
    /// double from a well-known course to one without history. A round that
    /// is not `finding` halves nothing: it holds from the start.
    pub fn trim_authority(&self) -> Option<([u16; 2], u8, u16)> {
        let uncertainty = self.resolution.as_ref().map_or(0, |r| r.uncertainty);
        let limits = |known: u16| {
            let faster = known + known * u16::from(uncertainty.clamp(4, 12) - 4) / 8;
            [faster, 2 * faster]
        };
        let find = if self.finding() {
            self.adjustment.halvings()
        } else {
            0
        };
        match self.adjustment {
            Adjustment::None => None,
            Adjustment::Low => Some((limits(150), find, 150)),
            Adjustment::Medium => Some((limits(300), find, 300)),
            Adjustment::High => Some((limits(500), find, 450)),
        }
    }

    /// Whether the race starts by finding the target's pace: on a course
    /// they have not driven in this car, or where the estimate is still
    /// unsure by `UNSURE` skill points. Otherwise the estimate is taken for
    /// their pace and held with small moves from the start.
    pub fn finding(&self) -> bool {
        self.resolution
            .as_ref()
            .is_some_and(|r| r.pair_sessions == 0 || r.uncertainty >= UNSURE)
    }

    /// Catch-up while the in-race adjustment is still finding the target's
    /// pace, as the largest share of lap time in 1/10000: all of it on a
    /// course without history, less on one better known, and none where the
    /// round has no adjustment or starts by holding the pace.
    pub fn assist(&self) -> u16 {
        let Some(resolution) = &self.resolution else {
            return 0;
        };
        if resolution.target.is_none() || resolution.reference.is_none() || !self.finding() {
            return 0;
        }
        self.max_assist() * u16::from(resolution.uncertainty.clamp(4, 12) - 4) / 8
    }

    fn wet_assist(&self) -> u16 {
        let Some(r) = self.resolution.as_ref() else {
            return 0;
        };
        if !self.wet_finding() || r.target.is_none() || r.reference.is_none() {
            return 0;
        }
        self.assist().max(
            self.max_assist() * u16::from(r.wet_uncertainty.saturating_sub(4))
                / u16::from(wet_prior() - 4),
        )
    }

    fn max_assist(&self) -> u16 {
        match self.adjustment {
            Adjustment::None => 0,
            Adjustment::Low => CatchUp::Low.limit(),
            Adjustment::Medium => CatchUp::Medium.limit(),
            Adjustment::High => CatchUp::High.limit(),
        }
    }
}

/// Pace levels either side for the 0..20 skill randomness setting.
pub fn pace_radius(randomisation: u8) -> u8 {
    match randomisation {
        0 => 0,
        1..=5 => 1,
        6..=10 => 2,
        _ => 3,
    }
}

/// Season driver form: what an AI's recent finishes are worth, as a share of
/// lap time in 1/10000, positive faster. Seasons derive it from their saved
/// results, so it is never state of its own.
pub mod form {
    /// The share the best three AI finishers of a round gain, best first;
    /// the worst three lose the same in mirror image. Unvalidated starting
    /// values: a win is worth about five skill points on most courses.
    pub const PODIUM: [i16; 3] = [100, 40, 20];
    /// Form halves every round, so adding at most a win settles below twice
    /// a win's share either way.
    pub const MAX: i16 = 2 * PODIUM[0];

    /// The change for the AI classified `rank` (0 is best) among `count`
    /// AI. A round's changes add up to zero.
    pub fn delta(rank: usize, count: usize) -> i16 {
        let top = |rank: usize| PODIUM.get(rank).copied().unwrap_or(0);
        top(rank) - top(count - 1 - rank)
    }

    /// Form after a round: half the form before it plus the round's change.
    /// `classified` lists the round's AI by roster index, best first; the
    /// other drivers only fade.
    pub fn next(previous: &[i16], classified: &[usize]) -> Vec<i16> {
        let mut form: Vec<i16> = previous.iter().map(|form| form / 2).collect();
        for (rank, &driver) in classified.iter().enumerate() {
            form[driver] += delta(rank, classified.len());
        }
        form
    }

    /// Random form for one session. The AI (`ai`, in roster order) pair off
    /// at random; each pair draws a share uniformly within the range results
    /// can reach, one gaining it and the other losing it, so the field keeps
    /// its pace. With an odd count one AI keeps none. `seed` and the session
    /// choose the draw, so repeats and reloads give the same form; it never
    /// uses world or grid randomness.
    pub fn random(seed: u64, qualifying: bool, ai: &[bool]) -> Vec<i16> {
        // Distinct streams for the round's two sessions and its skill curve.
        let mut state = seed
            ^ if qualifying {
                0x7175_616c_6966_7921
            } else {
                0x7261_6365_666f_726d
            };
        let mut order: Vec<usize> = (0..ai.len()).filter(|&driver| ai[driver]).collect();
        for last in (1..order.len()).rev() {
            let pick = super::sample(&mut state, last as u64 + 1) as usize;
            order.swap(last, pick);
        }
        let mut form = vec![0; ai.len()];
        for &[gains, loses] in order.as_chunks::<2>().0 {
            let share = super::sample(&mut state, MAX as u64 + 1) as i16;
            form[gains] = share;
            form[loses] = -share;
        }
        form
    }
}

/// Skill points that make a lap at `skill` the `form` share faster along
/// `curve`. Where the course does not respond to skill it moves as far as it
/// must, as catch-up does.
fn form_skill(curve: &[(u8, i32)], skill: u8, form: i16) -> i16 {
    use crate::physics::skill_trim::{interpolate, nearest};
    if form == 0 {
        return 0;
    }
    let pace = (10_000 + interpolate(curve, skill)) * (10_000 - i64::from(form)) / 10_000 - 10_000;
    i16::from(nearest(curve, pace, skill)) - i16::from(skill)
}

fn is_zero(value: &i16) -> bool {
    *value == 0
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DriverSkill {
    pub id: String,
    pub pace: u8,
    pub profile_skill: Option<u8>,
    pub resolved_skill: Option<u8>,
    /// Season driver form, a lap-time share in 1/10000 (see [`form`]).
    /// Zero for humans, outside seasons and with the rule off.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub form: i16,
    /// Skill points the form moved this driver by, already in
    /// `resolved_skill`.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub form_skill: i16,
}

impl DriverSkill {
    /// Captured skill before driver form.
    fn base(&self, mode: Mode, levels: &[u8; 10]) -> Option<u8> {
        self.profile_skill.map(|skill| match mode {
            Mode::Fixed => skill,
            Mode::Dynamic => levels[usize::from(self.pace - 1)],
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Assignment {
    pub algorithm: u32,
    pub mode: Mode,
    pub baseline: u8,
    pub range: Range,
    pub seed: u64,
    pub drivers: Vec<DriverSkill>,
    /// Present when the baseline follows lap evidence. `baseline` is the
    /// configured value until resolved and the chosen value afterwards.
    pub adaptive: Option<Adaptive>,
    pub catch_up: CatchUp,
}

fn sample(state: &mut u64, bound: u64) -> u64 {
    loop {
        *state = state.wrapping_add(0x9e3779b97f4a7c15);
        let mut value = *state;
        value = (value ^ (value >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
        value = (value ^ (value >> 27)).wrapping_mul(0x94d049bb133111eb);
        value ^= value >> 31;
        if value >= bound.wrapping_neg() % bound {
            return value % bound;
        }
    }
}

/// Uniform endpoint draws in the outer 40% of each half-range, followed by
/// alternating outward expansion if necessary to represent ten distinct integer levels.
/// Interpolation rounds to nearest (no half-integer ties with denominator nine).
pub fn curve(baseline: u8, range: Range, seed: u64) -> Result<[u8; 10]> {
    ensure!(baseline <= 200, "AI baseline must be 0..200");
    let radius = range.radius();
    if radius == 0 {
        return Ok([baseline; 10]);
    }
    let outer = (u16::from(radius) * 3).div_ceil(5) as u8;
    let min = baseline.saturating_sub(radius);
    let max = baseline.saturating_add(radius).min(200);
    let low_max = baseline.saturating_sub(outer);
    let high_min = baseline.saturating_add(outer).min(200);
    let mut state = seed;
    let mut low = min + sample(&mut state, u64::from(low_max - min) + 1) as u8;
    let mut high = high_min + sample(&mut state, u64::from(max - high_min) + 1) as u8;
    let span = 9.min(max - min);
    while high - low < span {
        if low > min {
            low -= 1;
        }
        if high - low < span && high < max {
            high += 1;
        }
    }
    Ok(std::array::from_fn(|p| {
        low + ((u16::from(high - low) * p as u16 + 4) / 9) as u8
    }))
}

pub fn identity(entry: &Driver, slot: usize) -> Result<String> {
    Ok(match &entry.profile_id {
        Some(id) => id.clone(),
        None => (*crate::physics::world::IDS
            .get(slot)
            .context("Invalid skill roster")?)
        .to_owned(),
    })
}

impl Assignment {
    pub fn new(roster: &[Driver], game: &crate::settings::Game, seed: u64) -> Result<Self> {
        let levels = curve(game.ai_dynamic_baseline, game.ai_dynamic_range, seed)?;
        let drivers = roster
            .iter()
            .enumerate()
            .map(|(slot, entry)| {
                let profile_skill = if entry.is_ai() {
                    Some(entry.skill.context("Missing AI skill")?)
                } else {
                    None
                };
                let pace = entry.pace;
                ensure!((1..=10).contains(&pace), "AI pace must be 1..10");
                Ok(DriverSkill {
                    id: identity(entry, slot)?,
                    pace,
                    profile_skill,
                    resolved_skill: profile_skill.map(|skill| match game.ai_skill_mode {
                        Mode::Fixed => skill,
                        Mode::Dynamic => levels[usize::from(pace - 1)],
                    }),
                    form: 0,
                    form_skill: 0,
                })
            })
            .collect::<Result<Vec<_>>>()?;
        let assignment = Self {
            algorithm: 2,
            mode: game.ai_skill_mode,
            baseline: game.ai_dynamic_baseline,
            range: game.ai_dynamic_range,
            seed,
            drivers,
            adaptive: (game.ai_skill_mode == Mode::Dynamic
                && game.ai_dynamic_baseline_mode == BaselineMode::Auto)
                .then_some(Adaptive {
                    estimator: 6,
                    configured_baseline: game.ai_dynamic_baseline,
                    challenge: game.ai_challenge,
                    adjustment: game.ai_race_adjustment,
                    resolution: None,
                    qualifying: false,
                }),
            catch_up: game.ai_catch_up,
        };
        assignment.validate()?;
        Ok(assignment)
    }

    pub fn fresh(roster: &[Driver], game: &crate::settings::Game) -> Result<Self> {
        let mut bytes = [0; 8];
        getrandom::fill(&mut bytes)
            .map_err(|e| anyhow::anyhow!("Cannot choose AI allocation seed: {e}"))?;
        Self::new(roster, game, u64::from_le_bytes(bytes))
    }

    pub fn validate(&self) -> Result<()> {
        ensure!(
            self.algorithm == 2,
            "Unsupported AI skill assignment algorithm"
        );
        if let Some(adaptive) = &self.adaptive {
            ensure!(
                self.mode == Mode::Dynamic
                    && adaptive.estimator == 6
                    && adaptive.configured_baseline <= 200
                    && (adaptive.resolution.is_some()
                        || adaptive.configured_baseline == self.baseline && !adaptive.qualifying),
                "Invalid adaptive AI baseline"
            );
            if let Some(resolution) = &adaptive.resolution {
                ensure!(
                    resolution.player_skill <= 200
                        && (1..=wet_prior()).contains(&resolution.wet_uncertainty)
                        && resolution.wet_skill.unsigned_abs()
                            <= crate::physics::skill_trim::MAX_TRIM as u8
                        && resolution.reference != Some(0)
                        && crate::physics::skill_trim::splits(&resolution.splits)
                        && crate::physics::skill_trim::valid(&resolution.response)
                        && resolution.exponents.iter().flatten().all(|k| *k <= 1_000)
                        && resolution.target.as_ref().is_none_or(|target| self
                            .drivers
                            .iter()
                            .any(|d| d.id == *target && d.resolved_skill.is_none())),
                    "Invalid adaptive AI resolution"
                );
            }
        }
        ensure!(
            (1..=24).contains(&self.drivers.len()),
            "Invalid AI skill roster"
        );
        let levels = curve(self.baseline, self.range, self.seed)?;
        let mut ids = std::collections::HashSet::new();
        for driver in &self.drivers {
            ensure!(
                !driver.id.is_empty() && ids.insert(&driver.id),
                "Invalid AI skill identity"
            );
            ensure!(
                (1..=10).contains(&driver.pace) && driver.profile_skill.is_none_or(|s| s <= 200),
                "Invalid captured skill or pace"
            );
            let base = driver.base(self.mode, &levels);
            ensure!(
                driver.form.abs() <= form::MAX
                    && (driver.form != 0 || driver.form_skill == 0)
                    && (base.is_some() || driver.form == 0)
                    && i32::from(driver.form_skill.signum()) * i32::from(driver.form.signum()) >= 0
                    && driver.form_skill.abs() <= 200,
                "Invalid captured driver form"
            );
            let expected =
                base.map(|skill| (i16::from(skill) + driver.form_skill).clamp(0, 200) as u8);
            ensure!(
                driver.resolved_skill == expected,
                "AI skill assignment differs from its provenance"
            );
        }
        Ok(())
    }

    /// True while an evidence-based baseline still has to be chosen.
    pub fn pending(&self) -> bool {
        self.adaptive
            .as_ref()
            .is_some_and(|adaptive| adaptive.resolution.is_none())
    }

    /// True while the race after qualifying still has to resolve its
    /// baseline again from qualifying's laps.
    pub fn after_qualifying(&self) -> bool {
        self.adaptive
            .as_ref()
            .is_some_and(|adaptive| adaptive.qualifying)
    }

    /// First human in roster order: the driver the adaptive field follows.
    pub fn target(&self) -> Option<&str> {
        self.drivers
            .iter()
            .find(|driver| driver.resolved_skill.is_none())
            .map(|driver| driver.id.as_str())
    }

    /// Capture the evidence lookup and reallocate the same seeded curve
    /// around the chosen baseline. Driver form is converted again through
    /// the course's response. `qualifying` marks a lookup made before the
    /// round's qualifying, which the race after it makes again.
    pub fn resolve(
        &mut self,
        baseline: u8,
        resolution: Resolution,
        qualifying: bool,
    ) -> Result<()> {
        ensure!(
            self.pending() || self.after_qualifying(),
            "AI baseline is already resolved"
        );
        self.baseline = baseline;
        let adaptive = self.adaptive.as_mut().unwrap();
        adaptive.resolution = Some(resolution);
        adaptive.qualifying = qualifying;
        self.allocate()
    }

    /// Each AI's random season driver form for the round's qualifying or
    /// race, drawn from this allocation's seed (see [`form::random`]).
    pub fn random_form(&self, qualifying: bool) -> Vec<i16> {
        let ai: Vec<_> = self
            .drivers
            .iter()
            .map(|driver| driver.profile_skill.is_some())
            .collect();
        form::random(self.seed, qualifying, &ai)
    }

    /// Give each AI its season driver form, one share per driver in roster
    /// order. Humans must have none. Until an evidence lookup chooses the
    /// course's response, the generic one converts it to skill.
    pub fn set_form(&mut self, form: &[i16]) -> Result<()> {
        ensure!(
            form.len() == self.drivers.len(),
            "Driver form roster size differs"
        );
        for (driver, &form) in self.drivers.iter_mut().zip(form) {
            ensure!(form.abs() <= form::MAX, "Invalid driver form");
            driver.form = if driver.profile_skill.is_some() {
                form
            } else {
                0
            };
        }
        self.allocate()
    }

    /// Resolved skills from the captured curve or profile skills plus each
    /// AI's driver form.
    fn allocate(&mut self) -> Result<()> {
        let levels = curve(self.baseline, self.range, self.seed)?;
        let response = self
            .adaptive
            .as_ref()
            .and_then(|adaptive| adaptive.resolution.as_ref())
            .map_or(&crate::physics::skill_trim::GENERIC[..], |resolution| {
                &resolution.response[..]
            })
            .to_vec();
        for driver in &mut self.drivers {
            let base = driver.base(self.mode, &levels);
            driver.form_skill = base.map_or(0, |skill| form_skill(&response, skill, driver.form));
            driver.resolved_skill =
                base.map(|skill| (i16::from(skill) + driver.form_skill).clamp(0, 200) as u8);
        }
        self.validate()
    }

    /// In-race randomness: pace levels along the captured Dynamic curve, raw
    /// skill in Fixed mode and when range None leaves no pace spread.
    pub fn variation(
        &self,
        roster: &[Driver],
        randomisation: u8,
    ) -> Result<crate::physics::skill_randomisation::Variation> {
        use crate::physics::skill_randomisation::Variation;
        if self.mode == Mode::Fixed || self.range == Range::None {
            return Ok(Variation::Skill(randomisation));
        }
        let drivers = roster
            .iter()
            .enumerate()
            .map(|(slot, entry)| {
                let id = identity(entry, slot)?;
                self.drivers
                    .iter()
                    .find(|driver| driver.id == id)
                    .context("AI assignment profile is missing")
            })
            .collect::<Result<Vec<_>>>()?;
        Ok(Variation::Pace {
            radius: pace_radius(randomisation),
            levels: curve(self.baseline, self.range, self.seed)?,
            paces: drivers.iter().map(|driver| driver.pace).collect(),
            forms: drivers.iter().map(|driver| driver.form_skill).collect(),
        })
    }

    /// In-race correction settings when a resolved human target exists and
    /// the course was probed in its car.
    pub fn trim(&self, roster: &[Driver]) -> Result<Option<crate::physics::skill_trim::Config>> {
        use crate::physics::skill_trim::{Config, interpolate, nearest};
        let Some(adaptive) = &self.adaptive else {
            return Ok(None);
        };
        let (Some((limits, find, hold)), Some(resolution)) =
            (adaptive.trim_authority(), &adaptive.resolution)
        else {
            return Ok(None);
        };
        let (Some(target), Some(lap)) = (&resolution.target, resolution.reference) else {
            return Ok(None);
        };
        // The skill this field was placed for: the challenge's lap-time
        // deficit away from the baseline. A baseline held back between rounds
        // differs from the estimate, and the race follows what it sees.
        let curve = &resolution.response;
        let pace = (10_000 + interpolate(curve, self.baseline)) * 10_000
            / (10_000 + adaptive.challenge.deficit())
            - 10_000;
        for (slot, entry) in roster.iter().enumerate() {
            if identity(entry, slot)? == *target {
                return Ok(Some(Config {
                    limits,
                    find,
                    hold,
                    target: slot,
                    reference: nearest(curve, pace, self.baseline),
                    lap,
                    wet_skill: resolution.wet_skill,
                    wet_find: if adaptive.wet_finding() {
                        adaptive.adjustment.halvings()
                    } else {
                        0
                    },
                    splits: resolution.splits.clone(),
                    curve: curve.clone(),
                    exponents: resolution.exponents,
                }));
            }
        }
        anyhow::bail!("AI assignment target is missing")
    }

    /// Gap-based catch-up towards the first human, in either skill mode, and
    /// the assist of a round whose adjustment has yet to find them. It uses
    /// the course's captured response where the round has one.
    pub fn catch_up(
        &self,
        roster: &[Driver],
    ) -> Result<Option<crate::physics::skill_catch_up::Config>> {
        let (limit, Some(target)) = (self.catch_up.limit(), self.target()) else {
            return Ok(None);
        };
        let assist = self
            .adaptive
            .as_ref()
            .map_or([0; 2], |a| [a.assist(), a.wet_assist()]);
        if limit == 0 && assist == [0; 2] {
            return Ok(None);
        }
        let curve = self
            .adaptive
            .as_ref()
            .and_then(|adaptive| adaptive.resolution.as_ref())
            .map_or_else(
                || crate::physics::skill_trim::GENERIC.to_vec(),
                |resolution| resolution.response.clone(),
            );
        for (slot, entry) in roster.iter().enumerate() {
            if identity(entry, slot)? == target {
                return Ok(Some(crate::physics::skill_catch_up::Config {
                    limit,
                    assist,
                    target: slot,
                    curve,
                }));
            }
        }
        anyhow::bail!("AI assignment target is missing")
    }

    /// Identity lookup deliberately ignores grid order and current profile values.
    pub fn apply(&self, roster: &mut [Driver]) -> Result<()> {
        self.validate()?;
        ensure!(
            self.drivers.len() == roster.len(),
            "AI assignment roster size differs"
        );
        let mut ids = std::collections::HashSet::new();
        for (slot, entry) in roster.iter_mut().enumerate() {
            let id = identity(entry, slot)?;
            ensure!(ids.insert(id.clone()), "Duplicate AI assignment identity");
            let driver = self
                .drivers
                .iter()
                .find(|d| d.id == id)
                .context("AI assignment profile is missing")?;
            ensure!(
                entry.is_ai() == driver.resolved_skill.is_some(),
                "Captured AI controller differs"
            );
            entry.skill = driver.resolved_skill;
            entry.pace = driver.pace;
            entry.profile_skill = driver.profile_skill;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::metadata::Controller;

    #[test]
    fn dynamic_curve_orders_all_levels_and_covers_the_discussion_example() {
        let mut middle_below = false;
        let mut middle_above = false;
        let mut curves = std::collections::HashSet::new();
        for seed in 0..4096 {
            let levels = curve(80, Range::High, seed).unwrap();
            assert!(levels.windows(2).all(|p| p[0] < p[1]));
            assert!(levels[0] < 80 && levels[9] > 80);
            assert!(levels.iter().all(|s| (60..=100).contains(s)));
            assert!(levels[9] - levels[8] < levels[9] - levels[0]);
            middle_below |= levels[4] < 80;
            middle_above |= levels[4] > 80;
            curves.insert(levels);
        }
        assert!(middle_below && middle_above && curves.len() > 20);
    }

    #[test]
    fn dynamic_curve_boundaries_rounding_and_representable_order() {
        for baseline in 0..=200 {
            for range in [Range::None, Range::Low, Range::Medium, Range::High] {
                for seed in 0..64 {
                    let levels = curve(baseline, range, seed).unwrap();
                    let min = baseline.saturating_sub(range.radius());
                    let max = baseline.saturating_add(range.radius()).min(200);
                    assert!(levels.iter().all(|&s| s >= min && s <= max));
                    assert!(levels.windows(2).all(|p| p[0] <= p[1]));
                    if range == Range::None {
                        assert_eq!(levels, [baseline; 10]);
                    } else {
                        if max - min >= 9 {
                            assert!(levels.windows(2).all(|p| p[0] < p[1]));
                        }
                        if baseline > 0 {
                            assert!(levels[0] < baseline);
                        }
                        if baseline < 200 {
                            assert!(levels[9] > baseline);
                        }
                    }
                }
            }
        }
        assert!(curve(201, Range::High, 0).is_err());
    }

    fn roster() -> Vec<Driver> {
        (0..24u8)
            .map(|i| Driver {
                profile_id: Some(format!("driver-{i}")),
                controller: if i == 0 {
                    Controller::Human
                } else {
                    Controller::Ai
                },
                skill: if i == 0 { None } else { Some(50 + i) },
                pace: i % 10 + 1,
                ..Default::default()
            })
            .collect()
    }

    #[test]
    fn dynamic_allocation_is_roster_independent_equal_pace_ties_and_fixed_is_direct() {
        let mut game = crate::settings::Game {
            ai_dynamic_baseline: 80,
            ai_dynamic_range: Range::High,
            ..Default::default()
        };
        let roster = roster();
        let assignment = Assignment::new(&roster, &game, 42).unwrap();
        assert_eq!(assignment.drivers[0].resolved_skill, None);
        for i in 1..24 {
            let solo = Assignment::new(&roster[i..=i], &game, 42).unwrap();
            assert_eq!(solo.drivers[0], assignment.drivers[i]);
        }
        assert_eq!(
            assignment.drivers[1].resolved_skill,
            assignment.drivers[11].resolved_skill
        );
        let equal = vec![roster[1].clone(), {
            let mut r = roster[11].clone();
            r.pace = 2;
            r
        }];
        let equal = Assignment::new(&equal, &game, 42).unwrap();
        assert_eq!(
            equal.drivers[0].resolved_skill,
            equal.drivers[1].resolved_skill
        );
        game.ai_skill_mode = Mode::Fixed;
        let fixed = Assignment::new(&roster, &game, 42).unwrap();
        assert!(
            fixed
                .drivers
                .iter()
                .all(|d| d.profile_skill == d.resolved_skill)
        );
        game.ai_skill_mode = Mode::Dynamic;
        game.ai_dynamic_range = Range::None;
        assert!(
            Assignment::new(&roster, &game, 42)
                .unwrap()
                .drivers
                .iter()
                .skip(1)
                .all(|d| d.resolved_skill == Some(80))
        );
    }

    #[test]
    fn driver_form_changes_add_up_to_zero_fade_and_stay_bounded() {
        for count in 1..=24 {
            let changes: Vec<_> = (0..count).map(|rank| form::delta(rank, count)).collect();
            assert_eq!(changes.iter().map(|&c| i32::from(c)).sum::<i32>(), 0);
            assert!(changes.windows(2).all(|pair| pair[0] >= pair[1]));
        }
        // The thread's table for six drivers: win, two podiums, mirrored.
        assert_eq!(
            (0..6).map(|rank| form::delta(rank, 6)).collect::<Vec<_>>(),
            [100, 40, 20, -20, -40, -100]
        );
        assert_eq!(form::delta(3, 8), 0);
        // A driver who always wins settles below the bound, and one bad round
        // undoes a run.
        let mut streak = vec![0i16; 6];
        for _ in 0..64 {
            streak = form::next(&streak, &[0, 1, 2, 3, 4, 5]);
            assert!(streak.iter().all(|f| f.abs() <= form::MAX));
        }
        assert_eq!(streak, [199, 79, 39, -39, -79, -199]);
        assert_eq!(
            form::next(&streak, &[5, 4, 3, 2, 1, 0]),
            [-1, -1, -1, 1, 1, 1]
        );
        // Drivers outside the classification (humans) only fade.
        assert_eq!(form::next(&[50, -50, 7], &[1, 0]), [-35, 35, 3]);
    }

    #[test]
    fn random_driver_form_is_bounded_centred_and_drawn_per_session() {
        let ai: Vec<_> = (0..12).map(|i| i % 4 != 0).collect();
        let mut marks = std::collections::BTreeSet::new();
        for seed in 0..200u64 {
            let qualifying = form::random(seed, true, &ai);
            let race = form::random(seed, false, &ai);
            assert_eq!(
                qualifying,
                form::random(seed, true, &ai),
                "same seed, same form"
            );
            assert_ne!(qualifying, race, "qualifying and race draw apart");
            for draw in [&qualifying, &race] {
                assert!(draw.iter().all(|form| form.abs() <= form::MAX));
                assert!(draw.iter().zip(&ai).all(|(&form, &ai)| ai || form == 0));
                let sum: i32 = draw.iter().map(|&form| i32::from(form)).sum();
                assert_eq!(sum, 0, "the field keeps its pace");
                marks.extend(draw.iter().zip(&ai).filter(|(_, ai)| **ai).map(
                    |(&form, _)| match form {
                        f if f >= form::PODIUM[0] => 2,
                        f if f >= form::PODIUM[2] => 1,
                        f if f <= -form::PODIUM[0] => -2,
                        f if f <= -form::PODIUM[2] => -1,
                        _ => 0,
                    },
                ));
            }
            assert_ne!(
                form::random(seed, true, &ai),
                form::random(seed + 1, true, &ai),
                "rounds draw anew"
            );
        }
        assert_eq!(marks.len(), 5, "every mark from -- to ++ occurs");
        assert_eq!(form::random(7, true, &[false; 3]), [0; 3]);
        // The allocation draws for its AI only and keeps humans at zero.
        let roster = roster();
        let game = crate::settings::Game::default();
        let mut assignment = Assignment::new(&roster, &game, 9).unwrap();
        let drawn = assignment.random_form(false);
        assert_eq!(drawn[0], 0);
        assignment.set_form(&drawn).unwrap();
        assert_eq!(
            assignment
                .drivers
                .iter()
                .map(|d| d.form)
                .collect::<Vec<_>>(),
            drawn
        );
    }

    #[test]
    fn driver_form_moves_ai_skill_by_lap_time_and_survives_resolution() {
        let roster = roster();
        for mode in [Mode::Fixed, Mode::Dynamic] {
            let game = crate::settings::Game {
                ai_skill_mode: mode,
                ai_dynamic_baseline: 80,
                ai_dynamic_baseline_mode: BaselineMode::Manual,
                ..Default::default()
            };
            let plain = Assignment::new(&roster, &game, 7).unwrap();
            let mut form = vec![0; roster.len()];
            form[0] = form::MAX; // The human ignores form.
            form[1] = 100;
            form[2] = -100;
            let mut formed = plain.clone();
            formed.set_form(&form).unwrap();
            assert_eq!(formed.drivers[0].form, 0);
            assert_eq!(formed.drivers[0].resolved_skill, None);
            let skill = |a: &Assignment, i: usize| i16::from(a.drivers[i].resolved_skill.unwrap());
            // Around skill 75-100 the generic response gives about 21 permyriad
            // a point, so 1% is about five points.
            assert!((3..=7).contains(&(skill(&formed, 1) - skill(&plain, 1))));
            assert!((-7..=-3).contains(&(skill(&formed, 2) - skill(&plain, 2))));
            assert_eq!(skill(&formed, 3), skill(&plain, 3));
            assert_eq!(
                skill(&formed, 1) - skill(&plain, 1),
                formed.drivers[1].form_skill
            );
            let roundtrip: Assignment =
                serde_json::from_value(serde_json::to_value(&formed).unwrap()).unwrap();
            assert_eq!(roundtrip, formed);
            // Form is part of the provenance.
            let mut bad = formed.clone();
            bad.drivers[1].form_skill += 1;
            assert!(bad.validate().is_err());
            bad = formed.clone();
            bad.drivers[1].form_skill = -bad.drivers[1].form_skill;
            bad.drivers[1].resolved_skill =
                Some((skill(&plain, 1) + bad.drivers[1].form_skill) as u8);
            assert!(bad.validate().is_err(), "form and offset disagree");
            bad = formed.clone();
            bad.drivers[0].form = 10;
            assert!(bad.validate().is_err(), "humans have no form");
            assert!(formed.clone().set_form(&form[1..]).is_err());
            assert!(formed.clone().set_form(&[form::MAX + 1; 24]).is_err());
            // Pace randomness keeps the form on top of the pace levels.
            if mode == Mode::Dynamic {
                game_variation_keeps_form(&formed, &roster);
            }
            // Without form an assignment serializes as before.
            assert!(!serde_json::to_string(&plain).unwrap().contains("form"));
        }
        // Auto converts again through the course's own response.
        let game = crate::settings::Game {
            ai_dynamic_baseline: 80,
            ..Default::default()
        };
        let mut auto = Assignment::new(&roster, &game, 7).unwrap();
        let mut form = vec![0; roster.len()];
        form[1] = 100;
        auto.set_form(&form).unwrap();
        let steep: crate::physics::skill_trim::Curve = vec![(0, 9_000), (200, -9_000)];
        let resolution = |player_skill| Resolution {
            target: Some("driver-0".into()),
            source: Source::Configured,
            player_skill,
            wet_skill: 0,
            wet_uncertainty: wet_prior(),
            wet_sessions: 0,
            uncertainty: 10,
            track_sessions: 0,
            pair_sessions: 0,
            other_tracks: 0,
            reference: None,
            splits: Vec::new(),
            response: steep.clone(),
            exponents: [None; 2],
        };
        // Qualifying resolves first; the race after it resolves once more.
        let mut qualifying = auto.clone();
        qualifying.resolve(80, resolution(80), true).unwrap();
        assert!(!qualifying.pending() && qualifying.after_qualifying());
        let mut race = qualifying.clone();
        race.resolve(90, resolution(90), false).unwrap();
        assert!(!race.after_qualifying());
        assert!(race.clone().resolve(95, resolution(95), false).is_err());
        // Saved before qualifying resolved again, an assignment reads as
        // resolved for good.
        let mut saved = serde_json::to_value(&qualifying).unwrap();
        saved["adaptive"]
            .as_object_mut()
            .unwrap()
            .remove("qualifying");
        let saved: Assignment = serde_json::from_value(saved).unwrap();
        assert!(!saved.after_qualifying());
        // Nothing to resolve again before a first lookup.
        let mut unresolved = auto.clone();
        unresolved.adaptive.as_mut().unwrap().qualifying = true;
        assert!(unresolved.validate().is_err());
        auto.resolve(90, resolution(90), false).unwrap();
        assert_eq!(auto, race);
        // 90 permyriad a point: 1% is a point.
        assert_eq!(auto.drivers[1].form_skill, 1);
        let levels = curve(90, auto.range, auto.seed).unwrap();
        assert_eq!(
            auto.drivers[1].resolved_skill,
            Some(levels[usize::from(auto.drivers[1].pace - 1)] + 1)
        );
    }

    fn game_variation_keeps_form(assignment: &Assignment, roster: &[Driver]) {
        let mut applied = roster.to_vec();
        assignment.apply(&mut applied).unwrap();
        let skills: Vec<_> = applied.iter().map(|d| d.skill).collect();
        let crate::physics::skill_randomisation::Variation::Pace { forms, .. } =
            assignment.variation(&applied, 10).unwrap()
        else {
            panic!("Dynamic rounds vary pace levels");
        };
        assert_eq!(forms[1], assignment.drivers[1].form_skill);
        assert!(skills[1].is_some());
    }

    #[test]
    fn dynamic_assignment_roundtrips_binds_identities_and_rejects_changed_provenance() {
        let roster = roster();
        let assignment = Assignment::new(&roster, &Default::default(), 77).unwrap();
        let assignment: Assignment =
            serde_json::from_value(serde_json::to_value(&assignment).unwrap()).unwrap();
        let mut shuffled = roster.clone();
        shuffled.reverse();
        for entry in &mut shuffled {
            entry.grid_slot = Some(0);
            entry.pace = 10;
        }
        assignment.apply(&mut shuffled).unwrap();
        for entry in &shuffled {
            let d = assignment
                .drivers
                .iter()
                .find(|d| Some(&d.id) == entry.profile_id.as_ref())
                .unwrap();
            assert_eq!(entry.skill, d.resolved_skill);
        }
        let mut bad = assignment.clone();
        bad.drivers[1].resolved_skill = Some(200);
        assert!(bad.validate().is_err());
        shuffled[0].profile_id = Some("missing".into());
        assert!(assignment.apply(&mut shuffled).is_err());
    }
}
