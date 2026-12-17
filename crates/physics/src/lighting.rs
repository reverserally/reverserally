//! Captured time of day. The clock reads simulation ticks without altering the world.
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};

// Presentation defaults also remain available to renderer-free settings snapshots.
pub const SHADOW_DEPTH_BIAS: f32 = 0.05;
pub const SHADOW_NORMAL_BIAS: f32 = 1.8;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "u16", into = "u16")]
pub struct StartTime(u16);

impl Default for StartTime {
    fn default() -> Self {
        Self::NOON
    }
}
impl StartTime {
    pub const MORNING: Self = Self(480);
    pub const NOON: Self = Self(720);
    pub const AFTERNOON: Self = Self(960);
    pub const EVENING: Self = Self(1080);
    pub const NIGHT: Self = Self(0);

    pub fn from_minutes(minutes: u16) -> Result<Self> {
        ensure!(
            minutes < 1440,
            "Time of day requires minutes from midnight in 0..1439"
        );
        Ok(Self(minutes))
    }
    pub fn minutes(self) -> u16 {
        self.0
    }
    pub fn label(self) -> String {
        format!("{:02}:{:02}", self.0 / 60, self.0 % 60)
    }
    pub fn parse(text: &str) -> Result<Self> {
        let text = text.trim();
        let minutes = if let Some((hours, minutes)) = text.split_once(':') {
            let hours: u16 = hours.trim().parse()?;
            let minutes: u16 = minutes.trim().parse()?;
            ensure!(
                hours < 24 && minutes < 60,
                "Enter a time from 00:00 to 23:59"
            );
            hours * 60 + minutes
        } else {
            text.parse()?
        };
        Self::from_minutes(minutes)
    }
    pub fn hour(self) -> f64 {
        f64::from(self.0) / 60.
    }
}
impl TryFrom<u16> for StartTime {
    type Error = anyhow::Error;
    fn try_from(minutes: u16) -> Result<Self> {
        Self::from_minutes(minutes)
    }
}
impl From<StartTime> for u16 {
    fn from(time: StartTime) -> Self {
        time.minutes()
    }
}

/// Configured choice. Captured lighting always contains a concrete `StartTime`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum StartTimeChoice {
    Fixed(StartTime),
    Random(RandomTime),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RandomTime {
    Random,
    RandomDay,
}

impl Default for StartTimeChoice {
    fn default() -> Self {
        StartTime::NOON.into()
    }
}
impl From<StartTime> for StartTimeChoice {
    fn from(time: StartTime) -> Self {
        Self::Fixed(time)
    }
}
impl StartTimeChoice {
    pub const PRESETS: [Self; 7] = [
        Self::Fixed(StartTime::MORNING),
        Self::Fixed(StartTime::NOON),
        Self::Fixed(StartTime::AFTERNOON),
        Self::Fixed(StartTime::EVENING),
        Self::Fixed(StartTime::NIGHT),
        Self::Random(RandomTime::Random),
        Self::Random(RandomTime::RandomDay),
    ];

    pub fn label(self) -> String {
        match self {
            Self::Fixed(time) => time.label(),
            Self::Random(RandomTime::Random) => "Random".into(),
            Self::Random(RandomTime::RandomDay) => "Random day".into(),
        }
    }
    pub fn parse(text: &str) -> Result<Self> {
        match text.trim().to_ascii_lowercase().as_str() {
            "random" => Ok(Self::Random(RandomTime::Random)),
            "random day" | "random_day" => Ok(Self::Random(RandomTime::RandomDay)),
            _ => Ok(StartTime::parse(text)?.into()),
        }
    }
    /// Exact entry keeps minute steps, with the two random choices after 23:59.
    pub fn step(self, delta: i32) -> Self {
        let index = match self {
            Self::Fixed(time) => i64::from(time.minutes()),
            Self::Random(RandomTime::Random) => 1440,
            Self::Random(RandomTime::RandomDay) => 1441,
        };
        match (index + i64::from(delta)).clamp(0, 1441) {
            1440 => Self::Random(RandomTime::Random),
            1441 => Self::Random(RandomTime::RandomDay),
            minutes => StartTime(minutes as u16).into(),
        }
    }
}

pub type Lighting = Clock<StartTime>;
pub type LightingChoice = Clock<StartTimeChoice>;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Clock<T> {
    pub start_time: T,
    pub cycle_minutes: u32,
}
impl<T: Default> Default for Clock<T> {
    fn default() -> Self {
        Self {
            start_time: T::default(),
            cycle_minutes: 0,
        }
    }
}
impl<T> Clock<T> {
    pub fn validate(self) -> Result<()> {
        ensure!(
            self.cycle_minutes <= 60,
            "cycle_minutes = {}: Day/night cycle must take 0..60 minutes",
            self.cycle_minutes
        );
        Ok(())
    }
}
impl From<Lighting> for LightingChoice {
    fn from(lighting: Lighting) -> Self {
        Self {
            start_time: lighting.start_time.into(),
            cycle_minutes: lighting.cycle_minutes,
        }
    }
}
impl LightingChoice {
    pub fn resolve(self) -> Result<Lighting> {
        let start_time = match self.start_time {
            StartTimeChoice::Fixed(time) => time,
            StartTimeChoice::Random(mode) => {
                let (first, last) = match mode {
                    RandomTime::Random => (0, 1439),
                    RandomTime::RandomDay => (StartTime::MORNING.0, StartTime::EVENING.0),
                };
                let count = u32::from(last - first + 1);
                // Reject the short tail so every minute has the same probability.
                let limit = 65536 - 65536 % count;
                let offset = loop {
                    let mut bytes = [0; 2];
                    getrandom::fill(&mut bytes)
                        .map_err(|e| anyhow::anyhow!("Cannot choose starting time: {e}"))?;
                    let draw = u32::from(u16::from_le_bytes(bytes));
                    if draw < limit {
                        break (draw % count) as u16;
                    }
                };
                StartTime(first + offset)
            }
        };
        Ok(Lighting {
            start_time,
            cycle_minutes: self.cycle_minutes,
        })
    }
}
impl Lighting {
    pub fn hour(self, source_tick: u64, fraction: f64) -> f64 {
        let progress = if self.cycle_minutes > 0 {
            let ticks = u64::from(self.cycle_minutes) * 60 * 100;
            ((source_tick % ticks) as f64 + fraction.clamp(0., 1.)) / ticks as f64
        } else {
            0.
        };
        (self.start_time.hour() + progress * 24.).rem_euclid(24.)
    }
    /// Unit direction toward the sun, including below the horizon.
    pub fn sun(self, source_tick: u64, fraction: f64) -> [f32; 3] {
        orbit(self.hour(source_tick, fraction)).map(|v| v as f32)
    }
    pub fn sample(self, source_tick: u64, fraction: f64) -> Sample {
        let sun = orbit(self.hour(source_tick, fraction));
        let day = smooth((0.2 + sun[1]) / 0.55);
        let strength = smooth(sun[1].abs() / 0.25);
        let twilight = 1. - smooth(sun[1].abs() / 0.35);
        let shadow_fill = 1. - smooth(sun[1] / 0.8);
        let warm = 1. - smooth(sun[1] / 0.6);
        let moon = sun[1] < 0.;
        Sample {
            // Lights fade in as the sun nears the horizon, and out after dawn.
            headlights: (1. - smooth(sun[1] / 0.35)) as f32,
            direction: sun.map(|v| (if moon { -v } else { v }) as f32),
            color: if moon {
                [0.65, 0.76, 1.]
            } else {
                [1., (1. - 0.35 * warm) as f32, (1. - 0.5 * warm) as f32]
            },
            illuminance: (if moon { 3500. } else { 10000. }) * strength as f32,
            // Neutral daylight fill softens foliage and full-shadow contrast.
            // Add fill as the sun lowers; the existing night fill stays intact.
            ambient: (450.
                + 1350. * day
                + 1750. * shadow_fill
                + 700. * (1. - day)
                + 1250. * twilight) as f32,
            ambient_color: mix(
                mix64([0.55, 0.65, 0.9], [1., 1., 1.], day),
                [1., 0.72, 0.52],
                twilight,
            ),
            sky: mix(
                mix64([0.025, 0.035, 0.075], [64. / 255., 160. / 255., 1.], day),
                [0.32, 0.17, 0.18],
                twilight,
            ),
        }
    }
}
/// Unit direction toward the noon sun: the original (30,60,20) light.
pub fn noon_sun() -> [f32; 3] {
    orbit(12.).map(|v| v as f32)
}
// Tilted orbit: noon retains the original (30,60,20) lighting direction.
fn orbit(hour: f64) -> [f64; 3] {
    let phase = (hour - 12.) * std::f64::consts::TAU / 24.;
    let (sin, cos) = phase.sin_cos();
    [
        3. / 7. * cos + 2. / 13_f64.sqrt() * sin,
        6. / 7. * cos,
        2. / 7. * cos - 3. / 13_f64.sqrt() * sin,
    ]
}
fn smooth(v: f64) -> f64 {
    let v = v.clamp(0., 1.);
    v * v * (3. - 2. * v)
}
fn mix(a: [f64; 3], b: [f64; 3], t: f64) -> [f32; 3] {
    mix64(a, b, t).map(|v| v as f32)
}
fn mix64(a: [f64; 3], b: [f64; 3], t: f64) -> [f64; 3] {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t)
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sample {
    pub headlights: f32,
    pub direction: [f32; 3],
    pub color: [f32; 3],
    pub illuminance: f32,
    pub ambient: f32,
    pub ambient_color: [f32; 3],
    pub sky: [f32; 3],
}
impl Sample {
    pub fn weather(mut self, weather: crate::weather::Sample) -> Self {
        if weather.cloud == 0. && weather.fog == 0. {
            return self;
        }
        self.illuminance *= 1. - weather.cloud * 0.78;
        self.ambient *= 1. + weather.cloud * 0.18;
        for i in 0..3 {
            self.sky[i] += ([0.42, 0.47, 0.52][i] * (0.25 + 0.75 * (1. - self.headlights))
                - self.sky[i])
                * weather.cloud
                * 0.85;
        }
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn random_choices_roundtrip_and_resolve_within_their_bounds() {
        for (name, mode, first, last) in [
            ("random", RandomTime::Random, 0, 1439),
            (
                "random_day",
                RandomTime::RandomDay,
                StartTime::MORNING.minutes(),
                StartTime::EVENING.minutes(),
            ),
        ] {
            let choice = LightingChoice {
                start_time: StartTimeChoice::Random(mode),
                cycle_minutes: 17,
            };
            let value = serde_json::json!({"start_time":name,"cycle_minutes":17});
            assert_eq!(serde_json::to_value(choice).unwrap(), value);
            assert_eq!(
                serde_json::from_value::<LightingChoice>(value.clone()).unwrap(),
                choice
            );
            // Recordings and checkpoints still require a resolved numeric time.
            assert!(serde_json::from_value::<Lighting>(value).is_err());
            assert_eq!(
                StartTimeChoice::parse(&choice.start_time.label()).unwrap(),
                choice.start_time
            );
            let mut minutes = std::collections::BTreeSet::new();
            for _ in 0..256 {
                let captured = choice.resolve().unwrap();
                assert!((first..=last).contains(&captured.start_time.minutes()));
                assert_eq!(captured.cycle_minutes, 17);
                assert!(serde_json::to_value(captured).unwrap()["start_time"].is_number());
                minutes.insert(captured.start_time.minutes());
            }
            assert!(minutes.len() > 1);
        }
        for time in [StartTime::NIGHT, StartTime::MORNING, StartTime::EVENING] {
            let fixed = Lighting {
                start_time: time,
                cycle_minutes: 2,
            };
            assert_eq!(LightingChoice::from(fixed).resolve().unwrap(), fixed);
        }
        for input in ["1440", "-1", "\"day\"", "null"] {
            assert!(serde_json::from_str::<StartTimeChoice>(input).is_err());
        }
    }

    #[test]
    fn custom_minutes_validate_serialize_and_drive_fixed_and_cycling_lighting() {
        for minute in [0, 1, 570, 1127, 1439] {
            let time = StartTime::from_minutes(minute).unwrap();
            assert_eq!(
                serde_json::to_value(time).unwrap(),
                serde_json::json!(minute)
            );
            assert_eq!(
                serde_json::from_value::<StartTime>(serde_json::json!(minute)).unwrap(),
                time
            );
            assert_eq!(StartTime::parse(&time.label()).unwrap(), time);
            let lighting = Lighting {
                start_time: time,
                ..Default::default()
            };
            assert_eq!(lighting.hour(0, 0.), f64::from(minute) / 60.);
            assert_eq!(lighting.sample(0, 0.), lighting.sample(98765, 0.));
            let cycling = Lighting {
                cycle_minutes: 1,
                ..lighting
            };
            assert!(
                (cycling.hour(1500, 0.) - (f64::from(minute) / 60. + 6.).rem_euclid(24.)).abs()
                    < 1e-12
            );
        }
        assert_eq!(StartTime::parse("09:30").unwrap().minutes(), 570);
        assert_eq!(StartTime::parse("570").unwrap().label(), "09:30");
        for input in ["24:00", "23:60", "-1", "1440", "evening"] {
            assert!(StartTime::parse(input).is_err());
        }
        for input in ["-1", "1440", "65536", "12.5", "\"noon\"", "null"] {
            assert!(serde_json::from_str::<StartTime>(input).is_err());
        }
    }
    #[test]
    fn cycle_uses_recorded_time_and_wraps() {
        let light = Lighting {
            cycle_minutes: 10,
            ..Lighting::default()
        };
        for (tick, hour) in [
            (0, 12.),
            (15000, 18.),
            (30000, 0.),
            (45000, 6.),
            (60000, 12.),
        ] {
            assert_eq!(light.hour(tick, 0.), hour);
            assert_eq!(light.sample(tick, 0.), light.sample(tick + 60000, 0.));
        }
        assert_eq!(light.hour(0, 0.5), 12.0002);
    }
}
