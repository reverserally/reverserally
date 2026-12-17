//! Uniform weather driven only by the native 100 Hz clock.
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Atmosphere {
    #[default]
    Clear,
    PartlyCloudy,
    Overcast,
    Foggy,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Rain {
    #[default]
    None,
    Light,
    Moderate,
    Heavy,
}
impl Rain {
    pub fn initial_wetness(self) -> f32 {
        match self {
            Self::None => 0.,
            Self::Light => 0.2,
            Self::Moderate => 0.5,
            Self::Heavy => 0.8,
        }
    }
    pub fn intensity(self) -> f32 {
        match self {
            Self::None => 0.,
            Self::Light => 0.2,
            Self::Moderate => 0.55,
            Self::Heavy => 1.,
        }
    }
}
/// The seven explicit choices in Fixed mode. Track defaults are a separate source.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, clap::ValueEnum)]
#[serde(rename_all = "snake_case")]
pub enum Preset {
    #[default]
    Clear,
    PartlyCloudy,
    Overcast,
    Foggy,
    LightRain,
    ModerateRain,
    HeavyRain,
}
impl Preset {
    pub const ALL: [Self; 7] = [
        Self::Clear,
        Self::PartlyCloudy,
        Self::Overcast,
        Self::Foggy,
        Self::LightRain,
        Self::ModerateRain,
        Self::HeavyRain,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Self::Clear => "Clear",
            Self::PartlyCloudy => "Partly cloudy",
            Self::Overcast => "Overcast",
            Self::Foggy => "Foggy",
            Self::LightRain => "Light rain",
            Self::ModerateRain => "Moderate rain",
            Self::HeavyRain => "Heavy rain",
        }
    }
    pub fn conditions(self) -> (Atmosphere, Rain) {
        match self {
            Self::Clear => (Atmosphere::Clear, Rain::None),
            Self::PartlyCloudy => (Atmosphere::PartlyCloudy, Rain::None),
            Self::Overcast => (Atmosphere::Overcast, Rain::None),
            Self::Foggy => (Atmosphere::Foggy, Rain::None),
            Self::LightRain => (Atmosphere::Overcast, Rain::Light),
            Self::ModerateRain => (Atmosphere::Overcast, Rain::Moderate),
            Self::HeavyRain => (Atmosphere::Overcast, Rain::Heavy),
        }
    }
}

impl From<Atmosphere> for Preset {
    fn from(atmosphere: Atmosphere) -> Self {
        match atmosphere {
            Atmosphere::Clear => Self::Clear,
            Atmosphere::PartlyCloudy => Self::PartlyCloudy,
            Atmosphere::Overcast => Self::Overcast,
            Atmosphere::Foggy => Self::Foggy,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StartingWeather {
    #[default]
    Default,
    Random,
    #[serde(untagged)]
    Fixed(Preset),
}

impl StartingWeather {
    pub const ALL: [Self; 9] = [
        Self::Default,
        Self::Fixed(Preset::Clear),
        Self::Fixed(Preset::PartlyCloudy),
        Self::Fixed(Preset::Overcast),
        Self::Fixed(Preset::Foggy),
        Self::Fixed(Preset::LightRain),
        Self::Fixed(Preset::ModerateRain),
        Self::Fixed(Preset::HeavyRain),
        Self::Random,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Default => "Default",
            Self::Random => "Random",
            Self::Fixed(preset) => preset.label(),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    #[default]
    Fixed,
    Scenario,
    Random,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Scenario {
    #[default]
    PassingRain,
    Clearing,
    Rain,
    Showers,
    Cloudy,
    Random,
}
/// How far Random targets can move along the sky/rain ladder in one cycle.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Variability {
    Low,
    #[default]
    Medium,
    High,
}
impl Variability {
    /// Ladder rungs per cycle. High draws every target independently.
    fn max_step(self) -> Option<u8> {
        match self {
            Self::Low => Some(1),
            Self::Medium => Some(2),
            Self::High => None,
        }
    }
}
/// Natural drying at base rate, in percentage points per second, by sky.
const CLEAR_DRYING: f32 = 0.26;
const PARTLY_CLOUDY_DRYING: f32 = 0.22;
const OVERCAST_DRYING: f32 = 0.15;
/// Auto cycle length whose water rates are the base rates: 90 seconds.
pub const WATER_RATE_CYCLE_TICKS: u64 = 9000;
/// Captured once per session. Rain chance covers the first `race_cycles` cycles.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Schedule {
    pub seed: u32,
    pub cycle_ticks: u64,
    pub race_cycles: u32,
}
impl Schedule {
    pub fn new(seed: u32, cycle_ticks: u64, race_cycles: u32) -> Self {
        Self {
            seed,
            cycle_ticks,
            race_cycles,
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Weather {
    #[serde(deserialize_with = "required_atmosphere")]
    pub atmosphere: Option<Atmosphere>,
    pub rain: Rain,
    pub mode: Mode,
    pub scenario: Scenario,
    /// Whole minutes per cycle; zero selects Auto from the estimated race length.
    pub cycle_minutes: u8,
    pub variability: Variability,
    pub rain_chance: u8,
}
impl Default for Weather {
    fn default() -> Self {
        Self {
            atmosphere: None,
            rain: Rain::None,
            mode: Mode::Fixed,
            scenario: Scenario::PassingRain,
            cycle_minutes: 0,
            variability: Variability::Medium,
            rain_chance: 30,
        }
    }
}
fn required_atmosphere<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> std::result::Result<Option<Atmosphere>, D::Error> {
    Option::deserialize(deserializer)
}

/// Settings and season rules select a starting preset. Sessions capture its conditions.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WeatherChoice {
    pub preset: StartingWeather,
    pub mode: Mode,
    pub scenario: Scenario,
    pub cycle_minutes: u8,
    pub variability: Variability,
    pub rain_chance: u8,
}

impl Default for WeatherChoice {
    fn default() -> Self {
        Weather::default().into()
    }
}

impl From<Weather> for WeatherChoice {
    fn from(weather: Weather) -> Self {
        let preset = if weather.atmosphere.is_none() && weather.rain == Rain::None {
            StartingWeather::Default
        } else {
            StartingWeather::Fixed(weather.preset())
        };
        Self {
            preset,
            mode: weather.mode,
            scenario: weather.scenario,
            cycle_minutes: weather.cycle_minutes,
            variability: weather.variability,
            rain_chance: weather.rain_chance,
        }
    }
}

impl WeatherChoice {
    pub fn set_preset(&mut self, preset: Preset) {
        self.preset = StartingWeather::Fixed(preset);
    }

    pub fn random_start(self) -> bool {
        self.mode != Mode::Random && self.preset == StartingWeather::Random
    }

    pub fn uses_seed(self) -> bool {
        self.mode == Mode::Random
            || (self.mode == Mode::Scenario && self.scenario != Scenario::Clearing)
    }

    pub fn resolve(self, seed: u32) -> Weather {
        let mut weather = Weather {
            atmosphere: None,
            rain: Rain::None,
            mode: self.mode,
            scenario: self.scenario,
            cycle_minutes: self.cycle_minutes,
            variability: self.variability,
            rain_chance: self.rain_chance,
        };
        if self.mode != Mode::Random {
            match self.preset {
                StartingWeather::Default => {}
                StartingWeather::Fixed(preset) => weather.set_preset(preset),
                StartingWeather::Random => {
                    weather.set_preset(Preset::ALL[seed as usize % Preset::ALL.len()]);
                }
            }
        }
        weather
    }

    /// Shared by the race and season editors.
    pub fn shows(self, field: &str) -> bool {
        match field {
            "preset" => self.mode != Mode::Random,
            "scenario" => self.mode == Mode::Scenario,
            "cycle_minutes" => self.mode != Mode::Fixed,
            "variability" | "rain_chance" => {
                self.mode == Mode::Random
                    || (self.mode == Mode::Scenario && self.scenario == Scenario::Random)
            }
            _ => true,
        }
    }

    pub fn validate(self) -> Result<()> {
        validate_schedule(self.cycle_minutes, self.rain_chance)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Sample {
    pub cloud: f32,
    pub fog: f32,
    pub rain: f32,
    pub wetness: f32,
}
impl Sample {
    /// Instantaneous global change in percentage points per simulation second
    /// at the session's `Weather::water_rate`. Dry and saturated limits apply;
    /// local traffic drying is separate.
    pub fn wetness_change_per_second(self, rate: f32) -> f32 {
        let change = self
            .wetness_step(rate)
            .clamp(-self.wetness, 1. - self.wetness);
        if change == 0. { 0. } else { change * 10000. }
    }

    fn wetness_step(self, rate: f32) -> f32 {
        let step = if self.rain > 0. {
            self.rain / 12000.
        } else {
            // Percentage points per second, interpolated through current skies.
            // Overcast and foggy both have full cloud cover.
            let drying = if self.cloud <= 0.45 {
                CLEAR_DRYING + (PARTLY_CLOUDY_DRYING - CLEAR_DRYING) * self.cloud / 0.45
            } else {
                PARTLY_CLOUDY_DRYING
                    + (OVERCAST_DRYING - PARTLY_CLOUDY_DRYING) * (self.cloud - 0.45) / 0.55
            };
            -drying / 10000.
        };
        step * rate
    }

    pub fn validate(self) -> Result<()> {
        ensure!(
            [self.cloud, self.fog, self.rain, self.wetness]
                .into_iter()
                .all(|v| v.is_finite() && (0. ..=1.).contains(&v)),
            "Invalid weather observation"
        );
        Ok(())
    }
}
impl Weather {
    /// Whether a session in this weather can put water on the track, whatever
    /// its seed and length.
    pub fn can_wet(self) -> bool {
        match self.mode {
            Mode::Random => self.rain_chance > 0,
            Mode::Fixed => self.rain != Rain::None,
            Mode::Scenario => match self.scenario {
                Scenario::Clearing => self.rain != Rain::None,
                Scenario::Random => self.rain != Rain::None || self.rain_chance > 0,
                Scenario::PassingRain | Scenario::Rain | Scenario::Showers | Scenario::Cloudy => {
                    true
                }
            },
        }
    }
    pub fn preset(self) -> Preset {
        match self.rain {
            Rain::Light => Preset::LightRain,
            Rain::Moderate => Preset::ModerateRain,
            Rain::Heavy => Preset::HeavyRain,
            Rain::None => self.atmosphere.unwrap_or_default().into(),
        }
    }
    pub fn set_preset(&mut self, preset: Preset) {
        let (atmosphere, rain) = preset.conditions();
        self.atmosphere = Some(atmosphere);
        self.rain = rain;
    }
    /// Random derives starting water from its scheduled starting rain.
    pub fn initial_wetness(self, schedule: Schedule) -> f32 {
        let rain = if self.mode == Mode::Random {
            match self.sample(0, 0., schedule).rain {
                0.2 => Rain::Light,
                0.55 => Rain::Moderate,
                1. => Rain::Heavy,
                _ => Rain::None,
            }
        } else {
            self.rain
        };
        rain.initial_wetness()
    }
    pub fn validate(self) -> Result<()> {
        validate_schedule(self.cycle_minutes, self.rain_chance)
    }
    /// Auto fits ten cycles to the estimated race, each at least 30 seconds.
    pub fn cycle_ticks(self, race_seconds: f64) -> u64 {
        if self.cycle_minutes > 0 {
            u64::from(self.cycle_minutes) * 6000
        } else {
            ((race_seconds / 10.).max(30.) * 100.).round() as u64
        }
    }
    /// Multiplier for every water rate: rain wetting, natural drying and rain
    /// washing out the traffic line. Auto cycles carry it with them, so a race
    /// of any length gets as wet or dry per cycle as one with 90-second cycles,
    /// where it is exactly one. Fixed weather and fixed minutes keep one.
    pub fn water_rate(self, cycle_ticks: u64) -> f32 {
        if self.mode == Mode::Fixed || self.cycle_minutes > 0 {
            1.
        } else {
            WATER_RATE_CYCLE_TICKS as f32 / cycle_ticks.max(3000) as f32
        }
    }
    /// Cycles whose targets fall at least a quarter cycle before the estimated
    /// finish, at least one: the span Rain chance covers. Rain reaching any of
    /// these targets is at full strength while the race is still running.
    pub fn race_cycles(self, race_seconds: f64) -> u32 {
        let cycle = self.cycle_ticks(race_seconds).max(3000) as f64;
        ((race_seconds * 100. / cycle - 0.25).ceil() as u32).max(1)
    }
    /// Tick zero is the native session's initial state, including its countdown.
    /// Each qualifying/race/restart starts a new clock and initial wetness.
    pub fn sample(self, tick: u64, wetness: f32, schedule: Schedule) -> Sample {
        let atmosphere = if self.mode != Mode::Random && self.rain != Rain::None {
            Atmosphere::Overcast
        } else {
            self.atmosphere.unwrap_or_default()
        };
        let (cloud, fog) = sky(atmosphere);
        let initial = [cloud, fog, self.rain.intensity()];
        let duration = schedule.cycle_ticks.max(3000);
        let stage = tick / duration;
        let fraction = (tick % duration) as f32 / duration as f32;
        let smooth = |fraction: f32| {
            let f = fraction.clamp(0., 1.);
            f * f * (3. - 2. * f)
        };
        let t = smooth(fraction);
        let target = |stage| match self.mode {
            Mode::Fixed => initial,
            Mode::Scenario if stage == 0 => initial,
            Mode::Scenario if self.scenario != Scenario::Random => {
                self.scenario_target(schedule.seed, stage)
            }
            _ => self.random_target(schedule.seed, stage, schedule.race_cycles, initial),
        };
        let (a, b) = (target(stage), target(stage + 1));
        // Build overcast before rain begins, and stop rain before the sky clears.
        // This keeps cloud cover continuous without rain under a partly cloudy sky.
        let (cloud_t, rain_t) = if a[2] == 0. && b[2] > 0. && a[0] < 1. {
            (smooth(fraction * 2.), smooth(fraction * 2. - 1.))
        } else if a[2] > 0. && b[2] == 0. && b[0] < 1. {
            (smooth(fraction * 2. - 1.), smooth(fraction * 2.))
        } else {
            (t, t)
        };
        let values: [f32; 3] = std::array::from_fn(|i| {
            let t = match i {
                0 => cloud_t,
                2 => rain_t,
                _ => t,
            };
            a[i] + (b[i] - a[i]) * t
        });
        Sample {
            cloud: values[0],
            fog: values[1],
            rain: values[2],
            wetness,
        }
    }
    // The captured seed fixes the entire schedule at session start. No draws
    // consume live RNG or depend on driving, wetness, seeking or render cadence.
    fn scenario_target(self, seed: u32, stage: u64) -> [f32; 3] {
        let clear = [0., 0., 0.];
        let partly = [0.45, 0., 0.];
        let overcast = [1., 0.08, 0.];
        let light = [1., 0.08, 0.2];
        let moderate = [1., 0.08, 0.55];
        let heavy = [1., 0.08, 1.];
        match self.scenario {
            Scenario::Clearing => clear,
            Scenario::PassingRain => {
                let light_end = 1 + u64::from(weather_draw(seed, 0, 10) % 2);
                let peak_end = light_end + 2 + u64::from(weather_draw(seed, 0, 11) % 2);
                if stage <= light_end {
                    light
                } else if stage <= peak_end {
                    moderate
                } else if stage == peak_end + 1 {
                    light
                } else if stage == peak_end + 2 {
                    overcast
                } else if stage == peak_end + 3 {
                    partly
                } else {
                    clear
                }
            }
            Scenario::Rain => match stage {
                1 => overcast,
                2 => light,
                _ => match weather_draw(seed, (stage - 3) / 2, 12) % 10 {
                    0..3 => light,
                    3..8 => moderate,
                    _ => heavy,
                },
            },
            Scenario::Showers => {
                let draw = weather_draw(seed, (stage - 1) / 8, 13);
                match (stage - 1) % 8 {
                    0 | 3 | 6 => partly,
                    1 => {
                        if draw & 1 == 0 {
                            heavy
                        } else {
                            moderate
                        }
                    }
                    2 => {
                        if draw & 2 == 0 {
                            heavy
                        } else {
                            partly
                        }
                    }
                    5 => {
                        if draw & 4 == 0 {
                            moderate
                        } else {
                            light
                        }
                    }
                    _ => clear,
                }
            }
            Scenario::Cloudy => {
                let draw = weather_draw(seed, (stage - 1) / 6, 14);
                match (stage - 1) % 6 {
                    0 | 5 => partly,
                    2 if draw & 1 == 0 => light,
                    3 if draw & 2 == 0 => light,
                    _ => overcast,
                }
            }
            Scenario::Random => unreachable!("Scenario Random uses random targets"),
        }
    }
    /// The session's precomputed Random targets; see `Plan`.
    fn random_target(self, seed: u32, stage: u64, race_cycles: u32, initial: [f32; 3]) -> [f32; 3] {
        let key = (self, seed, race_cycles);
        let stage = stage.min(PLAN_STAGES) as usize;
        let index = PLANS.with_borrow_mut(|plans| {
            let slot = plans
                .iter()
                .position(|(k, _)| *k == key)
                .unwrap_or_else(|| {
                    if plans.len() == 4 {
                        plans.remove(0);
                    }
                    plans.push((key, Plan::new(self, seed, race_cycles, initial)));
                    plans.len() - 1
                });
            plans[slot]
                .1
                .target(self.variability.max_step(), seed, stage)
        });
        LADDER[usize::from(index)]
    }
    pub fn advance_wetness(self, tick: u64, wetness: f32, schedule: Schedule) -> f32 {
        let weather = self.sample(tick, wetness, schedule);
        let rate = self.water_rate(schedule.cycle_ticks);
        (wetness + weather.wetness_step(rate)).clamp(0., 1.)
    }
}

fn validate_schedule(cycle_minutes: u8, rain_chance: u8) -> Result<()> {
    ensure!(
        rain_chance <= 100,
        "rain_chance = {rain_chance}: expected 0..100 percent"
    );
    ensure!(
        cycle_minutes <= 60,
        "cycle_minutes = {cycle_minutes}: expected 0..60 minutes, with 0 for Auto"
    );
    Ok(())
}

fn sky(atmosphere: Atmosphere) -> (f32, f32) {
    match atmosphere {
        Atmosphere::Clear => (0., 0.),
        Atmosphere::PartlyCloudy => (0.45, 0.),
        Atmosphere::Overcast => (1., 0.08),
        Atmosphere::Foggy => (1., 1.),
    }
}

/// Walk targets. Overcast and Foggy share the middle rung of the six-rung ladder.
const LADDER: [[f32; 3]; 7] = [
    [0., 0., 0.],
    [0.45, 0., 0.],
    [1., 0.08, 0.],
    [1., 1., 0.],
    [1., 0.25, 0.2],
    [1., 0.25, 0.55],
    [1., 0.25, 1.],
];
const RUNG: [usize; 7] = [0, 1, 2, 2, 3, 4, 5];
const RUNG_TARGET: [u8; 6] = [0, 1, 2, 4, 5, 6];
/// Later cycles hold the last planned target: 22 days at the 30-second minimum.
const PLAN_STAGES: u64 = 1 << 16;
/// Target weights for dry races. Overcast and Foggy share 25% as one rung.
const DRY: [u64; 7] = [40, 35, 20, 5, 0, 0, 0];
/// Once rain has arrived, half of a wet race's cycles rain on average.
const WET: [u64; 7] = [120, 105, 60, 15, 100, 100, 100];

fn ladder_index([cloud, fog, rain]: [f32; 3]) -> u8 {
    if rain >= 1. {
        6
    } else if rain >= 0.55 {
        5
    } else if rain > 0. {
        4
    } else if fog >= 0.5 {
        3
    } else if cloud >= 1. {
        2
    } else if cloud > 0. {
        1
    } else {
        0
    }
}

type PlanKey = (Weather, u32, u32);

thread_local! {
    // Derived from captured settings and schedule only, so plans are never
    // saved or restored. A few entries cover concurrent worlds on one thread.
    static PLANS: std::cell::RefCell<Vec<(PlanKey, Plan)>> =
        const { std::cell::RefCell::new(Vec::new()) };
}

/// One session's Random targets as `LADDER` indices. A single seeded draw
/// against Rain chance decides whether rain falls during the estimated race.
/// Dry races keep dry weights for the whole session. Random wet races start in
/// rain with Rain chance capped at half; other wet races place their first rain
/// at a seeded cycle inside the race, reachable within the variability step.
/// Both then walk with `WET` weights. Later cycles extend lazily.
struct Plan {
    wet: bool,
    targets: Vec<u8>,
}
impl Plan {
    fn new(weather: Weather, seed: u32, race_cycles: u32, initial: [f32; 3]) -> Self {
        let draw = |channel| weather_draw(seed, 0, channel);
        let step = weather.variability.max_step();
        // Rungs one cycle can climb; High reaches any rung.
        let reach = u64::from(step.unwrap_or(5));
        let first_rain = |from: u8| ((3 - RUNG[usize::from(from)].min(3)) as u64).div_ceil(reach);
        // Scenario Random starts from its selected weather; Random draws its start.
        let fixed = (weather.mode == Mode::Scenario).then(|| ladder_index(initial));
        let raining = fixed.is_some_and(|start| start >= 4);
        let wet = raining || u64::from(draw(40)) * 100 < u64::from(weather.rain_chance) << 32;
        let cycles = u64::from(race_cycles).clamp(1, PLAN_STAGES);
        if !wet || raining {
            let start = fixed.unwrap_or_else(|| weighted(draw(42), &DRY, |_| true));
            return Self {
                wet,
                targets: vec![start],
            };
        }
        let (start, onset) = if let Some(start) = fixed {
            // Rain arrives as soon as possible when the race is too short to reach it.
            let earliest = first_rain(start);
            let latest = earliest.max(cycles - 1);
            (
                start,
                earliest + u64::from(draw(41)) % (latest - earliest + 1),
            )
        } else {
            // A wet race starts in rain with Rain chance again, at most half
            // the time. The rest place their first rain in a later race cycle;
            // a one-cycle race brings it in from an Overcast or Foggy start, so
            // rain builds from the first tick.
            let wet_start =
                u64::from(draw(44)) * 100 < u64::from(weather.rain_chance.min(50)) << 32;
            let onset = if wet_start {
                0
            } else {
                1 + u64::from(draw(41)) % (cycles - 1).max(1)
            };
            let start = if onset == 0 {
                4 + (draw(43) % 3) as u8
            } else if cycles == 1 {
                weighted(draw(42), &DRY, |i| RUNG[i] == 2)
            } else {
                weighted(draw(42), &DRY, |i| first_rain(i as u8) <= onset)
            };
            (start, onset)
        };
        let mut targets = vec![start];
        for stage in 1..onset {
            let from = targets[targets.len() - 1];
            let mut next = walk_step(seed, stage, from, step, &DRY);
            // Climb early enough to reach rain at the onset.
            let lowest = 3usize.saturating_sub((reach.saturating_mul(onset - stage)) as usize);
            if RUNG[usize::from(next)] < lowest {
                next = if RUNG[usize::from(from)] == lowest {
                    from
                } else {
                    enter(lowest, weather_draw(seed, stage, 22))
                };
            }
            targets.push(next);
        }
        if onset > 0 {
            let from = RUNG[usize::from(targets[targets.len() - 1])] as u64;
            let rains: Vec<u8> = (4..7)
                .filter(|&i| RUNG[usize::from(i)] as u64 - from <= reach)
                .collect();
            targets.push(rains[draw(43) as usize % rains.len()]);
        }
        Self { wet, targets }
    }

    fn target(&mut self, step: Option<u8>, seed: u32, stage: usize) -> u8 {
        let weights = if self.wet { &WET } else { &DRY };
        while self.targets.len() <= stage {
            let from = self.targets[self.targets.len() - 1];
            let next = walk_step(seed, self.targets.len() as u64, from, step, weights);
            self.targets.push(next);
        }
        self.targets[stage]
    }
}

/// An index drawn in proportion to `weights` among allowed entries.
fn weighted(draw: u32, weights: &[u64; 7], allowed: impl Fn(usize) -> bool) -> u8 {
    let total: u64 = (0..7).filter(|&i| allowed(i)).map(|i| weights[i]).sum();
    let mut pick = (u64::from(draw) * total) >> 32;
    for (i, &weight) in weights.iter().enumerate() {
        if allowed(i) {
            if pick < weight {
                return i as u8;
            }
            pick -= weight;
        }
    }
    unreachable!("weighted weather draw needs an allowed positive weight")
}

/// Entering the Overcast rung draws Foggy one time in five, as both weight sets do.
fn enter(rung: usize, draw: u32) -> u8 {
    if rung == 2 && draw.is_multiple_of(5) {
        3
    } else {
        RUNG_TARGET[rung]
    }
}

// High draws each target independently. Low/Medium take a Metropolis step:
// symmetric proposals within `step` rungs keep the long-run shares in `weights`.
// Leaving the ladder or rejecting holds the current target, so Foggy lasts the
// whole Overcast spell it was drawn for.
fn walk_step(seed: u32, stage: u64, from: u8, step: Option<u8>, weights: &[u64; 7]) -> u8 {
    let draw = |channel| weather_draw(seed, stage, channel);
    let Some(step) = step else {
        return weighted(draw(23), weights, |_| true);
    };
    let rung_weight = |rung: usize| -> u64 {
        (0..7)
            .filter(|&i| RUNG[i] == rung)
            .map(|i| weights[i])
            .sum()
    };
    let rung = RUNG[usize::from(from)];
    let span = u32::from(step);
    let pick = draw(20) % (2 * span);
    let to = if pick < span {
        rung.checked_sub(pick as usize + 1)
    } else {
        Some(rung + (pick - span) as usize + 1).filter(|&to| to < RUNG_TARGET.len())
    };
    let Some(to) = to else {
        return from;
    };
    let current = rung_weight(rung);
    if current != 0 && u64::from(draw(21)) * current >= rung_weight(to) << 32 {
        return from;
    }
    enter(to, draw(22))
}

fn weather_draw(seed: u32, stage: u64, channel: u64) -> u32 {
    let mut x = stage.wrapping_mul(0x9e3779b97f4a7c15)
        ^ u64::from(seed)
        ^ channel.wrapping_mul(0xd1b54a32d192ed03);
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d049bb133111eb);
    (x ^ (x >> 31)) as u32
}

/// A planning estimate only; never integrates physics or predicts driving.
/// Unknown/open-ended sessions use a ten-minute horizon. Missing routes remain
/// usable by offline humans. Half the median dry top speed allows for corners.
pub fn estimate_race_seconds(
    lap_meters: u32,
    laps: Option<u16>,
    minutes: Option<u32>,
    top_speeds: impl Iterator<Item = f64>,
) -> f64 {
    if let Some(minutes) = minutes {
        return f64::from(minutes) * 60.;
    }
    let Some(laps) = laps.filter(|_| lap_meters > 0) else {
        return 600.;
    };
    let mut speeds: Vec<_> = top_speeds.filter(|s| s.is_finite() && *s > 0.).collect();
    speeds.sort_by(f64::total_cmp);
    let speed = if speeds.is_empty() {
        20.
    } else {
        (speeds[(speeds.len() - 1) / 2] + speeds[speeds.len() / 2]) * 0.25
    }
    .max(1.);
    f64::from(lap_meters) * f64::from(laps) / speed
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct LapWeather {
    pub start: Sample,
    pub end: Sample,
    pub max_wetness: f32,
    pub max_rain: f32,
}
impl LapWeather {
    pub fn new(sample: Sample) -> Self {
        Self {
            start: sample,
            end: sample,
            max_wetness: sample.wetness,
            max_rain: sample.rain,
        }
    }
    pub fn observe(&mut self, sample: Sample) {
        self.end = sample;
        self.max_wetness = self.max_wetness.max(sample.wetness);
        self.max_rain = self.max_rain.max(sample.rain);
    }
    pub fn wet(self) -> bool {
        self.max_wetness > 0. || self.max_rain > 0.
    }
}

/// Remaining tyre-smoke and rubber-deposit strength at the contact's wetness.
/// Damp pavement still smokes; a water-covered surface suppresses dry effects.
pub fn dry_tyre_strength(wetness: f32) -> f32 {
    (1. - wetness.clamp(0., 1.)).powi(3)
}

/// Retained grip at full wetness. Material bands include native worn variants,
/// painted asphalt and snow-covered surfaces. Special deck contacts override land.
pub fn grip_factor(material: u8, contact: u8, wetness: f32) -> f32 {
    let retained = match contact {
        2 => 0.65, // bridge/wood
        3 => 0.70, // special hard contact
        _ => match material {
            0 => 0.80,
            1..=7 => 0.68,
            8..=15 => 0.58,
            16..=19 => 0.72,
            20..=23 => 0.65,
            24..=27 => 0.85,
            28..=39 => 0.52,
            _ => 0.75,
        },
    };
    1. - wetness * (1. - retained)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn sched(seed: u32, cycle_ticks: u64) -> Schedule {
        Schedule::new(seed, cycle_ticks, 10)
    }
    #[test]
    fn only_weather_that_can_rain_or_starts_wet_can_wet_the_track() {
        let weather = |mode, scenario, rain, rain_chance| Weather {
            mode,
            scenario,
            rain,
            rain_chance,
            ..Weather::default()
        };
        assert!(!Weather::default().can_wet());
        for (mode, scenario, rain, chance, expected) in [
            (Mode::Fixed, Scenario::Random, Rain::None, 100, false),
            (Mode::Fixed, Scenario::Random, Rain::Light, 0, true),
            (Mode::Random, Scenario::Random, Rain::Heavy, 0, false),
            (Mode::Random, Scenario::Random, Rain::None, 1, true),
            (Mode::Scenario, Scenario::Clearing, Rain::None, 100, false),
            (Mode::Scenario, Scenario::Clearing, Rain::Moderate, 0, true),
            (Mode::Scenario, Scenario::Random, Rain::None, 0, false),
            (Mode::Scenario, Scenario::Random, Rain::None, 5, true),
            (Mode::Scenario, Scenario::PassingRain, Rain::None, 0, true),
            (Mode::Scenario, Scenario::Cloudy, Rain::None, 0, true),
        ] {
            assert_eq!(
                weather(mode, scenario, rain, chance).can_wet(),
                expected,
                "{mode:?} {scenario:?} {rain:?} {chance}"
            );
        }
        // Weather that cannot wet the track starts dry and stays dry.
        for (mode, scenario, rain, chance) in [
            (Mode::Fixed, Scenario::Random, Rain::None, 100),
            (Mode::Random, Scenario::Random, Rain::Heavy, 0),
            (Mode::Scenario, Scenario::Clearing, Rain::None, 100),
            (Mode::Scenario, Scenario::Random, Rain::None, 0),
        ] {
            let weather = weather(mode, scenario, rain, chance);
            for seed in 0..20 {
                let schedule = sched(seed, 3000);
                assert_eq!(weather.initial_wetness(schedule), 0.);
                assert!((0..40).all(|stage| weather.sample(stage * 1500, 0., schedule).rain == 0.));
            }
        }
    }

    #[test]
    fn scenario_patterns_are_seeded_bounded_and_keep_the_selected_start() {
        for scenario in [
            Scenario::Clearing,
            Scenario::PassingRain,
            Scenario::Rain,
            Scenario::Showers,
            Scenario::Cloudy,
            Scenario::Random,
        ] {
            let w = Weather {
                mode: Mode::Scenario,
                scenario,
                ..Default::default()
            };
            for preset in Preset::ALL {
                let mut w = w;
                w.set_preset(preset);
                assert_eq!(
                    w.sample(0, 0., sched(17, 3000)).rain,
                    preset.conditions().1.intensity()
                );
            }
            for seed in 0..100 {
                let samples: Vec<_> = (1..100)
                    .map(|n| w.sample(n * 3000, 0., sched(seed, 3000)))
                    .collect();
                for sample in &samples {
                    sample.validate().unwrap();
                }
                match scenario {
                    Scenario::Clearing => assert!(samples.iter().all(|s| *s == Sample::default())),
                    Scenario::PassingRain => {
                        assert_eq!(samples[0].rain, 0.2);
                        assert!(samples[..5].iter().any(|s| s.rain == 0.55));
                        assert!(!samples.iter().any(|s| s.rain == 1.));
                        assert!(samples[9..].iter().all(|s| *s == Sample::default()));
                        // One contiguous shower, then lasting clearing.
                        let last_rain = samples.iter().rposition(|s| s.rain > 0.).unwrap();
                        assert!(samples[..=last_rain].iter().all(|s| s.rain > 0.));
                    }
                    Scenario::Rain => {
                        assert_eq!(samples[0].rain, 0.);
                        assert_eq!(samples[0].cloud, 1.);
                        assert_eq!(samples[1].rain, 0.2);
                        assert!(samples[1..].iter().all(|s| s.rain > 0.));
                        for rain in [0.2, 0.55, 1.] {
                            assert!(samples.iter().any(|s| s.rain == rain));
                        }
                    }
                    Scenario::Showers => {
                        assert!(
                            samples
                                .windows(2)
                                .any(|s| s[0].rain == 0. && s[1].rain > 0.)
                        );
                        assert!(
                            samples
                                .windows(2)
                                .any(|s| s[0].rain > 0. && s[1].rain == 0.)
                        );
                        assert!(samples.iter().any(|s| s.cloud == 0.));
                        assert!(samples.iter().any(|s| s.rain == 1.));
                    }
                    Scenario::Cloudy => {
                        assert!(samples.iter().all(|s| s.cloud >= 0.45 && s.rain <= 0.2));
                        assert!(samples.iter().any(|s| s.rain == 0.2));
                        assert!(samples.iter().any(|s| s.rain == 0.));
                    }
                    Scenario::Random => {}
                }
            }
            // Seeking directly and traversing boundaries use the same schedule.
            for tick in [
                1,
                1499,
                1500,
                2999,
                3000,
                3001,
                5999,
                6000,
                12000,
                u64::MAX - 1,
            ] {
                let a = w.sample(tick, 0.3, sched(17, 3000));
                let b = w.sample(tick + 1, 0.3, sched(17, 3000));
                assert!((a.rain - b.rain).abs() < 0.002);
                assert!((a.cloud - b.cloud).abs() < 0.002);
                assert!((a.fog - b.fog).abs() < 0.002);
                assert_eq!(a, w.sample(tick, 0.3, sched(17, 3000)));
            }
            if scenario != Scenario::Clearing {
                assert!((1..100).any(|n| w.sample(n * 3000, 0., sched(17, 3000))
                    != w.sample(n * 3000, 0., sched(18, 3000))));
            }
        }
    }

    #[test]
    fn automatic_skies_include_occasional_fog_and_rain_always_has_overcast_or_foggy_skies() {
        let w = Weather {
            mode: Mode::Random,
            rain_chance: 0,
            ..Default::default()
        };
        let samples: Vec<_> = (0..1000)
            .map(|seed| w.sample(0, 0., sched(seed, 6000)))
            .collect();
        for (cloud, fog, percent) in [
            (0., 0., 40.),
            (0.45, 0., 35.),
            (1., 0.08, 20.),
            (1., 1., 5.),
        ] {
            let count = samples
                .iter()
                .filter(|s| s.cloud == cloud && s.fog == fog)
                .count();
            assert!((count as f64 / 10. - percent).abs() < 5.);
        }
        let mut starts = [0; 2];
        for seed in 0..300 {
            // A one-cycle wet race starts in rain or under Overcast or Foggy
            // skies, and rain falls from the first tick either way.
            let w = Weather {
                rain_chance: 100,
                ..w
            };
            let schedule = Schedule::new(seed, 6000, 1);
            let start = w.sample(0, 0., schedule);
            assert_eq!(start.cloud, 1.);
            assert_eq!(start.rain > 0., start.fog == 0.25, "seed {seed}: {start:?}");
            starts[usize::from(start.rain > 0.)] += 1;
            assert!(w.sample(1, 0., schedule).rain > 0., "seed {seed}");
        }
        assert!(starts.iter().all(|&n| n > 100), "{starts:?}");
        let mut value = serde_json::to_value(w).unwrap();
        let mut obsolete = value.clone();
        obsolete["cloud_chance"] = serde_json::json!(50);
        assert!(serde_json::from_value::<Weather>(obsolete).is_err());
        value.as_object_mut().unwrap().remove("atmosphere");
        assert!(serde_json::from_value::<Weather>(value).is_err());
        for scenario in [
            Scenario::Clearing,
            Scenario::PassingRain,
            Scenario::Rain,
            Scenario::Random,
        ] {
            let mut forecast = Weather {
                mode: Mode::Scenario,
                scenario,
                variability: Variability::High,
                ..Default::default()
            };
            if scenario == Scenario::Clearing {
                forecast.set_preset(Preset::HeavyRain);
            }
            for tick in 0..12000 {
                let sample = forecast.sample(tick, 0., sched(17, 6000));
                if sample.rain > 0. {
                    assert_eq!(sample.cloud, 1., "{scenario:?} tick {tick}");
                }
            }
        }
        let rain = Weather {
            mode: Mode::Scenario,
            scenario: Scenario::Rain,
            variability: Variability::High,
            ..Default::default()
        };
        assert_eq!(rain.sample(6000, 0., sched(17, 6000)).rain, 0.);
        assert_eq!(rain.sample(6000, 0., sched(17, 6000)).cloud, 1.);
        assert!(rain.sample(9000, 0., sched(17, 6000)).rain > 0.);
    }
    #[test]
    fn fixed_presets_cover_all_skies_and_rain_always_uses_overcast() {
        for preset in Preset::ALL {
            let mut w = Weather::default();
            w.set_preset(preset);
            assert_eq!(w.preset(), preset);
            let (sky, rain) = preset.conditions();
            assert_eq!(w.atmosphere, Some(sky));
            assert_eq!(
                w.sample(0, w.initial_wetness(sched(17, 6000)), sched(17, 6000))
                    .rain,
                rain.intensity()
            );
            for atmosphere in [
                Atmosphere::Clear,
                Atmosphere::PartlyCloudy,
                Atmosphere::Overcast,
                Atmosphere::Foggy,
            ] {
                if rain != Rain::None {
                    w.atmosphere = Some(atmosphere);
                    let sample = w.sample(0, w.initial_wetness(sched(17, 6000)), sched(17, 6000));
                    assert_eq!((sample.cloud, sample.fog), (1., 0.08));
                }
            }
        }
        let w = Weather {
            mode: Mode::Scenario,
            atmosphere: Some(Atmosphere::Foggy),
            rain: Rain::Heavy,
            ..Default::default()
        };
        assert_eq!(w.sample(0, 0.8, sched(17, 6000)).fog, 0.08);
    }
    #[test]
    fn starting_water_follows_rain_including_seeded_random_starts() {
        for (rain, wetness) in [
            (Rain::None, 0.),
            (Rain::Light, 0.2),
            (Rain::Moderate, 0.5),
            (Rain::Heavy, 0.8),
        ] {
            for mode in [Mode::Fixed, Mode::Scenario] {
                let w = Weather {
                    mode,
                    rain,
                    ..Default::default()
                };
                assert_eq!(w.initial_wetness(sched(17, 6000)), wetness);
            }
        }
        let w = Weather {
            mode: Mode::Random,
            rain_chance: 100,
            ..Default::default()
        };
        // Starting water follows the drawn starting rain.
        let mut seen = [false; 4];
        for seed in 0..100 {
            let schedule = Schedule::new(seed, 6000, 1);
            let (index, wetness) = match w.sample(0, 0., schedule).rain {
                0. => (0, 0.),
                0.2 => (1, 0.2),
                0.55 => (2, 0.5),
                1. => (3, 0.8),
                rain => panic!("Unexpected starting rain {rain}"),
            };
            seen[index] = true;
            assert_eq!(w.initial_wetness(schedule), wetness);
            assert_eq!(
                Weather {
                    rain: Rain::Heavy,
                    ..w
                }
                .initial_wetness(schedule),
                wetness
            );
        }
        assert!(seen.into_iter().all(|s| s));
        assert_eq!(
            Weather {
                rain_chance: 0,
                ..w
            }
            .initial_wetness(sched(17, 6000)),
            0.
        );
    }

    #[test]
    fn auto_cycles_scale_to_race_length_and_fixed_minutes_ignore_it() {
        let auto = Weather::default();
        assert_eq!(auto.cycle_ticks(60.), 3000);
        assert_eq!(auto.cycle_ticks(600.), 6000);
        assert_eq!(auto.cycle_ticks(1800.), 18000);
        // Auto keeps ten race cycles above the 30-second floor, despite tick rounding.
        for race_seconds in [60f64, 250., 333.33, 600., 1800.] {
            let expected = if race_seconds < 300. {
                (race_seconds / 30. - 0.25).ceil()
            } else {
                10.
            };
            assert_eq!(f64::from(auto.race_cycles(race_seconds)), expected);
        }
        let three = Weather {
            cycle_minutes: 3,
            ..auto
        };
        // A 250-second race can get rain at the three-minute target.
        assert_eq!(three.race_cycles(250.), 2);
        assert_eq!(three.race_cycles(200.), 1);
        assert_eq!(
            Weather {
                cycle_minutes: 10,
                ..auto
            }
            .race_cycles(250.),
            1
        );
        for minutes in [1, 2, 10, 60] {
            let fixed = Weather {
                cycle_minutes: minutes,
                ..auto
            };
            fixed.validate().unwrap();
            for race_seconds in [60., 600., 7200.] {
                assert_eq!(fixed.cycle_ticks(race_seconds), u64::from(minutes) * 6000);
            }
        }
        assert!(
            Weather {
                cycle_minutes: 61,
                ..auto
            }
            .validate()
            .is_err()
        );
        let w = Weather {
            mode: Mode::Scenario,
            ..auto
        };
        for n in 0..30 {
            assert_eq!(
                w.sample(n * 6000, 0.5, sched(17, auto.cycle_ticks(600.))),
                w.sample(n * 18000, 0.5, sched(17, auto.cycle_ticks(1800.)))
            );
        }
        let fixed = Weather {
            rain: Rain::Heavy,
            ..auto
        };
        assert_eq!(
            fixed.sample(u64::MAX, 0.8, sched(17, 6000)),
            fixed.sample(0, 0.8, sched(17, 3000))
        );
    }

    #[test]
    fn auto_cycles_scale_water_rates_while_fixed_weather_and_minutes_keep_them() {
        let auto = Weather {
            mode: Mode::Scenario,
            scenario: Scenario::Rain,
            ..Weather::default()
        };
        assert_eq!(auto.water_rate(WATER_RATE_CYCLE_TICKS), 1.);
        assert_eq!(auto.water_rate(3000), 3.);
        assert_eq!(auto.water_rate(36000), 0.25);
        assert_eq!(auto.water_rate(0), 3., "Below the 30-second floor");
        let random = Weather {
            mode: Mode::Random,
            ..auto
        };
        assert_eq!(random.water_rate(3000), 3.);
        for kept in [
            Weather {
                mode: Mode::Fixed,
                ..auto
            },
            Weather {
                cycle_minutes: 1,
                ..auto
            },
        ] {
            assert_eq!(kept.water_rate(3000), 1.);
        }
        // Rate one is bit-identical to the unscaled step.
        let heavy = Weather {
            rain: Rain::Heavy,
            ..Weather::default()
        };
        assert_eq!(heavy.advance_wetness(0, 0., sched(0, 3000)), 1. / 12000.);
        let rain = Weather {
            rain: Rain::Heavy,
            ..auto
        };
        assert_eq!(
            rain.advance_wetness(0, 0., sched(0, 3000)),
            (1. / 12000_f32) * 3.
        );

        // Any Auto length gets as wet, then as dry, at the same point of its
        // cycles: Rain builds from a dry start, Clearing dries a wet one.
        for (weather, start) in [
            (auto, 0.),
            (
                Weather {
                    scenario: Scenario::Clearing,
                    rain: Rain::Moderate,
                    ..auto
                },
                0.5,
            ),
        ] {
            let run = |cycle: u64| {
                let schedule = sched(17, cycle);
                let mut wet = start;
                let mut marks = Vec::new();
                for tick in 0..cycle * 6 {
                    if tick % (cycle / 2) == 0 {
                        marks.push(wet);
                    }
                    wet = weather.advance_wetness(tick, wet, schedule);
                }
                marks
            };
            let (short, long) = (run(3000), run(WATER_RATE_CYCLE_TICKS));
            assert!(short.iter().any(|&w| w != start));
            for (s, l) in short.into_iter().zip(long) {
                assert!((s - l).abs() < 1e-3, "{weather:?}: {s} {l}");
            }
        }
    }

    fn rung(s: Sample) -> i32 {
        RUNG[usize::from(ladder_index([s.cloud, s.fog, s.rain]))] as i32
    }

    fn targets(w: Weather, seed: u32, race_cycles: u32, stages: u64) -> Vec<Sample> {
        let schedule = Schedule::new(seed, 3000, race_cycles);
        (0..stages)
            .map(|stage| w.sample(stage * 3000, 0., schedule))
            .collect()
    }

    #[test]
    fn rain_chance_is_the_chance_of_rain_during_the_estimated_race() {
        let mut wet_spells = Vec::new();
        for (variability, step) in [
            (Variability::Low, 1),
            (Variability::Medium, 2),
            (Variability::High, 5),
        ] {
            for race_cycles in [1, 4, 10] {
                for rain_chance in [0, 30, 100] {
                    let w = Weather {
                        mode: Mode::Random,
                        variability,
                        rain_chance,
                        ..Default::default()
                    };
                    let (mut wet_races, mut onsets) = (0, std::collections::BTreeSet::new());
                    let mut wet_starts = 0;
                    let (mut rainy, mut spells) = (0, 0);
                    for seed in 0..400 {
                        let t = targets(w, seed, race_cycles, 60);
                        for pair in t.windows(2) {
                            assert!(
                                (rung(pair[0]) - rung(pair[1])).abs() <= step,
                                "{variability:?} seed {seed}: {pair:?}"
                            );
                            // Fog is drawn on entering the Overcast rung and lasts the spell.
                            if variability != Variability::High && rung(pair[0]) == rung(pair[1]) {
                                assert_eq!(pair[0], pair[1]);
                            }
                            spells += usize::from(pair[0].rain == 0. && pair[1].rain > 0.);
                        }
                        rainy += t.iter().filter(|s| s.rain > 0.).count();
                        // Dry races never rain; wet races rain inside the race.
                        // A one-cycle race reaches its first rain target at the
                        // next cycle, building rain from the start.
                        if let Some(onset) = t.iter().position(|s| s.rain > 0.) {
                            assert!(
                                onset < race_cycles.max(2) as usize,
                                "seed {seed} onset {onset}"
                            );
                            if race_cycles == 1 {
                                let schedule = Schedule::new(seed, 3000, 1);
                                assert!(w.sample(1, 0., schedule).rain > 0., "seed {seed}");
                            }
                            spells += usize::from(onset == 0);
                            wet_starts += usize::from(onset == 0);
                            wet_races += 1;
                            onsets.insert(onset);
                        }
                    }
                    let share = f64::from(wet_races) / 400.;
                    assert!(
                        (share - f64::from(rain_chance) / 100.).abs() < 0.06,
                        "{variability:?} {race_cycles} cycles {rain_chance}%: {share}"
                    );
                    if rain_chance == 100 {
                        // Rain can arrive in any cycle of the race.
                        assert_eq!(onsets.len(), race_cycles.max(2) as usize);
                        // Wet starts are capped at half of wet races.
                        let starts = wet_starts as f64 / f64::from(wet_races);
                        assert!(
                            (starts - 0.5).abs() < 0.06,
                            "{variability:?} {race_cycles} cycles: {starts} wet starts"
                        );
                        if race_cycles == 10 {
                            wet_spells.push(rainy as f64 / spells as f64);
                        }
                    }
                }
            }
        }
        // Lower variability holds rain longer once it arrives.
        assert!(
            wet_spells[0] > wet_spells[1] && wet_spells[1] > wet_spells[2] * 1.5,
            "{wet_spells:?}"
        );
    }

    #[test]
    fn wet_races_start_in_rain_with_rain_chance_capped_at_half() {
        let w = |rain_chance| Weather {
            mode: Mode::Random,
            variability: Variability::High,
            rain_chance,
            ..Default::default()
        };
        for (rain_chance, expected) in [(10, 0.1), (30, 0.3), (50, 0.5), (80, 0.5), (100, 0.5)] {
            let (mut wet, mut wet_starts) = (0, 0);
            for seed in 0..8000 {
                let plan = Plan::new(w(rain_chance), seed, 10, [0.; 3]);
                wet += u32::from(plan.wet);
                wet_starts += u32::from(plan.wet && plan.targets[0] >= 4);
            }
            let share = f64::from(wet_starts) / f64::from(wet);
            assert!(
                (share - expected).abs() < 0.035,
                "{rain_chance}%: {share} of wet races start in rain"
            );
        }
    }

    #[test]
    fn random_walks_are_seeded_independent_of_cache_order_and_hold_after_their_bound() {
        let w = Weather {
            mode: Mode::Random,
            variability: Variability::Low,
            ..Default::default()
        };
        let sequence = |seed| -> Vec<_> {
            (0..300)
                .map(|n| w.sample(n * 1500, 0., sched(seed, 3000)))
                .collect()
        };
        let expected: Vec<_> = (0..6).map(sequence).collect();
        // Fresh threads start empty caches; interleaved seeds evict entries.
        let fresh = std::thread::spawn(move || {
            (0..6)
                .rev()
                .map(|seed| (seed, w.sample(299 * 1500, 0., sched(seed, 3000))))
                .collect::<Vec<_>>()
        })
        .join()
        .unwrap();
        for (seed, sample) in fresh {
            assert_eq!(sample, expected[seed as usize][299]);
        }
        for seed in (0..6).rev() {
            assert_eq!(sequence(seed), expected[seed as usize]);
        }
        assert!(expected.windows(2).any(|pair| pair[0] != pair[1]));
        let held = w.sample(PLAN_STAGES * 3000, 0., sched(17, 3000));
        assert_eq!(w.sample(u64::MAX, 0., sched(17, 3000)), held);
        held.validate().unwrap();
    }

    #[test]
    fn scenario_random_reaches_rain_from_its_fixed_start_and_random_ignores_skies() {
        let mut w = Weather {
            mode: Mode::Scenario,
            scenario: Scenario::Random,
            variability: Variability::Low,
            rain_chance: 0,
            ..Default::default()
        };
        // A rainy start already brings rain, whatever the chance.
        w.set_preset(Preset::HeavyRain);
        for seed in 0..50 {
            let t = targets(w, seed, 10, 200);
            assert_eq!(t[0].rain, 1.);
            assert!(t.windows(2).all(|p| (rung(p[0]) - rung(p[1])).abs() <= 1));
            assert!(t.iter().any(|s| s.rain == 0.));
        }
        w.set_preset(Preset::Clear);
        for seed in 0..50 {
            assert!(targets(w, seed, 10, 200).iter().all(|s| s.rain == 0.));
        }
        w.rain_chance = 100;
        for seed in 0..100 {
            let t = targets(w, seed, 10, 200);
            assert_eq!(t[0], Sample::default());
            assert!(t.windows(2).all(|p| (rung(p[0]) - rung(p[1])).abs() <= 1));
            // Clear needs three Low steps to reach Light rain.
            let onset = |t: &[Sample]| t.iter().position(|s| s.rain > 0.).unwrap();
            assert!((3..10).contains(&onset(&t)), "seed {seed}");
            // A race too short to reach rain gets it as soon as possible.
            assert_eq!(onset(&targets(w, seed, 2, 10)), 3);
        }
        // Random draws its own start, whatever sky the settings or track hold.
        let random = Weather {
            mode: Mode::Random,
            atmosphere: None,
            rain_chance: 30,
            ..w
        };
        for atmosphere in [Atmosphere::Clear, Atmosphere::Foggy] {
            let skied = Weather {
                atmosphere: Some(atmosphere),
                ..random
            };
            for seed in 0..50 {
                assert_eq!(targets(skied, seed, 10, 40), targets(random, seed, 10, 40));
            }
        }
    }

    #[test]
    fn race_estimates_cover_laps_time_distance_and_unfinished_tracks() {
        let estimate = |meters, laps, minutes| {
            estimate_race_seconds(meters, laps, minutes, [30., 50., 40.].into_iter())
        };
        assert_eq!(estimate(1000, Some(3), None), 150.);
        assert_eq!(estimate(1000, Some(10), None), 500.);
        assert_eq!(estimate(2000, Some(10), None), 1000.);
        assert_eq!(estimate(1000, None, Some(15)), 900.);
        assert_eq!(estimate(0, Some(10), None), 600.);
        assert_eq!(estimate(1000, None, None), 600.);
        assert_eq!(
            estimate_race_seconds(1000, Some(3), None, [f64::NAN, 0., -1.].into_iter()),
            150.
        );
        assert_eq!(
            estimate_race_seconds(1000, Some(3), None, [20., 60.].into_iter()),
            150.
        );
    }

    #[test]
    fn removed_weather_fields_and_unknown_presets_are_rejected() {
        let current = serde_json::to_value(Weather::default()).unwrap();
        for (field, value) in [
            ("fog_chance", serde_json::json!(10)),
            ("initial_wetness", serde_json::json!(20)),
            ("stage_seconds", serde_json::json!(60)),
            ("schedule", serde_json::json!("fixed")),
            ("variability", serde_json::json!("custom")),
            ("rain", serde_json::json!("drizzle")),
        ] {
            let mut invalid = current.clone();
            invalid[field] = value;
            assert!(serde_json::from_value::<Weather>(invalid).is_err());
        }
    }
    #[test]
    fn weather_dry_tyre_effects_fade_continuously() {
        assert_eq!(dry_tyre_strength(0.), 1.);
        assert!(dry_tyre_strength(0.01) > 0.97);
        assert_eq!(dry_tyre_strength(0.5), 0.125);
        assert_eq!(dry_tyre_strength(1.), 0.);
        for step in 1..=100 {
            assert!(
                dry_tyre_strength(step as f32 / 100.) < dry_tyre_strength((step - 1) as f32 / 100.)
            );
        }
    }
    #[test]
    fn random_weather_chance_limits_and_seeded_transitions() {
        let mut w = Weather {
            mode: Mode::Random,
            variability: Variability::High,
            rain_chance: 0,
            ..Weather::default()
        };
        for seed in 0..64 {
            for tick in [0, 49, 100, 12345, u64::MAX] {
                assert_eq!(w.sample(tick, 0., sched(seed, 6000)).rain, 0.);
            }
        }
        w.rain_chance = 100;
        for seed in 0..64 {
            let rains: Vec<_> = (0..100)
                .map(|stage| w.sample(stage * 6000, 0., sched(seed, 6000)))
                .filter(|s| s.rain > 0.)
                .collect();
            assert!(!rains.is_empty());
            for s in rains {
                assert!(matches!(s.rain, 0.2 | 0.55 | 1.));
                assert_eq!(s.cloud, 1.);
            }
        }
        // Some seed shows every kind of change across a wet race.
        let stages = |seed| -> Vec<_> {
            (0..50)
                .map(|stage| w.sample(stage * 6000, 0.3, sched(seed, 6000)))
                .collect()
        };
        let seed = (0..100)
            .find(|&seed| {
                let samples = stages(seed);
                samples.iter().any(|s| s.cloud == 0.)
                    && samples
                        .windows(2)
                        .any(|s| s[0].rain == 0. && s[1].rain > 0.)
                    && samples.windows(2).any(|s| s[0].fog == 1. && s[1].fog < 1.)
            })
            .unwrap();
        let samples = stages(seed);
        for tick in 0..300000 {
            let s = w.sample(tick, 0.3, sched(seed, 6000));
            s.validate().unwrap();
            assert_eq!(s, w.sample(tick, 0.3, sched(seed, 6000)));
            if tick > 0 {
                let previous = w.sample(tick - 1, 0.3, sched(seed, 6000));
                assert!((s.rain - previous.rain).abs() < 0.02);
                assert!((s.fog - previous.fog).abs() < 0.02);
                assert!((s.cloud - previous.cloud).abs() < 0.02);
            }
        }
        assert!(
            (0..100).any(|i| w.sample(i * 6000, 0., sched(17, 6000))
                != w.sample(i * 6000, 0., sched(18, 6000)))
        );
        // Random keeps progressing beyond the four stages of Passing rain.
        assert!(samples[10..].windows(2).any(|s| s[0] != s[1]));
    }

    #[test]
    fn random_weather_validates_probabilities_and_rain_possibility() {
        let mut w = Weather {
            mode: Mode::Random,
            ..Weather::default()
        };
        assert!(w.can_wet());
        w.rain_chance = 0;
        w.rain = Rain::Heavy; // Manual preset is ignored in Random mode.
        assert!(!w.can_wet());
        let mut invalid = w;
        invalid.rain_chance = 101;
        assert!(invalid.validate().is_err());
        for mode in [Mode::Fixed, Mode::Scenario] {
            w.mode = mode;
            w.scenario = Scenario::Clearing;
            for tick in [0, 4000, 8000, 16000, 40000] {
                assert_eq!(
                    w.sample(tick, 0.5, sched(17, 6000)),
                    w.sample(tick, 0.5, sched(18, 6000))
                );
            }
        }
    }
    #[test]
    fn observed_wetness_rate_is_signed_and_clips_at_dry_and_saturated_limits() {
        for (cloud, rain, wetness, expected) in [
            (0., 0., 0.5, -0.26),
            (0.45, 0., 0.5, -0.22),
            (1., 0., 0.5, -0.15),
            (1., 0.2, 0.5, 1. / 6.),
            (1., 0.55, 0.5, 0.55 / 1.2),
            (1., 1., 0.5, 1. / 1.2),
            (0., 0., 0., 0.),
            (1., 1., 1., 0.),
            (0., 0., 0.00001, -0.1),
        ] {
            let sample = Sample {
                cloud,
                rain,
                wetness,
                ..Sample::default()
            };
            let rate = sample.wetness_change_per_second(1.);
            assert!((rate - expected).abs() < 1e-6, "{sample:?}: {rate}");
            if expected == 0. {
                assert!(rate.is_sign_positive());
            }
        }
    }

    #[test]
    fn natural_drying_uses_current_atmosphere_and_stays_bounded() {
        for (atmosphere, expected) in [
            (Atmosphere::Clear, 0.844),
            (Atmosphere::PartlyCloudy, 0.868),
            (Atmosphere::Overcast, 0.91),
            (Atmosphere::Foggy, 0.91),
        ] {
            let dry = Weather {
                atmosphere: Some(atmosphere),
                ..Weather::default()
            };
            let mut wet = 1.;
            for tick in 0..6000 {
                wet = dry.advance_wetness(tick, wet, sched(0, 6000));
            }
            assert!((wet - expected).abs() < 0.0002, "{atmosphere:?}: {wet}");
            // Overcast dries a soaked track in 667 seconds.
            for tick in 6000..67000 {
                wet = dry.advance_wetness(tick, wet, sched(0, 6000));
            }
            assert_eq!(wet, 0.);
            assert_eq!(dry.advance_wetness(67000, wet, sched(0, 6000)), 0.);
        }
        let rain = Weather {
            rain: Rain::Heavy,
            ..Weather::default()
        };
        assert_eq!(rain.advance_wetness(0, 0., sched(0, 6000)), 1. / 12000.);
        assert_eq!(rain.advance_wetness(0, 1., sched(0, 6000)), 1.);
    }

    #[test]
    fn clearing_drying_blends_current_skies_and_reaches_the_clear_rate() {
        let clearing = Weather {
            mode: Mode::Scenario,
            scenario: Scenario::Clearing,
            rain: Rain::Heavy,
            atmosphere: Some(Atmosphere::Overcast),
            // Fixed minutes keep the base rates.
            cycle_minutes: 1,
            ..Weather::default()
        };
        let loss = |tick| 0.5 - clearing.advance_wetness(tick, 0.5, sched(0, 6000));
        assert!(loss(2999) <= 0., "Rain still wets the track");
        for (tick, expected) in [(3000, 0.15), (4500, 0.2136), (6000, 0.26), (9000, 0.26)] {
            assert!((loss(tick) * 10000. - expected).abs() < 0.0003);
        }
        for boundary in [3000, 6000] {
            assert!((loss(boundary) - loss(boundary + 1)).abs() < 1e-7);
        }
    }

    #[test]
    fn weather_dry_baseline_and_all_surface_contacts() {
        for material in 0..48 {
            for contact in 0..4 {
                assert_eq!(grip_factor(material, contact, 0.), 1.);
                assert!((0.5..1.).contains(&grip_factor(material, contact, 1.)));
            }
        }
        let w = Weather::default();
        assert_eq!(w.sample(u64::MAX, 0., sched(0, 6000)), Sample::default());
        assert_eq!(w.advance_wetness(0, 0., sched(0, 6000)), 0.);
    }
    #[test]
    fn weather_transitions_wet_then_dry_without_reset() {
        let w = Weather {
            mode: Mode::Scenario,
            scenario: Scenario::PassingRain,
            ..Default::default()
        };
        let mut wet = 0.;
        let mut rain_end = 0;
        for tick in 0..60000 {
            if tick > 6000 && w.sample(tick, wet, sched(0, 6000)).rain == 0. {
                rain_end = tick;
                break;
            }
            wet = w.advance_wetness(tick, wet, sched(0, 6000));
        }
        assert!(rain_end > 0);
        assert!(wet > 0.05);
        let after_rain = wet;
        for tick in rain_end..rain_end + 1000 {
            wet = w.advance_wetness(tick, wet, sched(0, 6000));
        }
        assert!(wet > 0. && wet < after_rain);
        for tick in rain_end + 1000..200000 {
            wet = w.advance_wetness(tick, wet, sched(0, 6000));
        }
        assert_eq!(wet, 0.);
    }
}
