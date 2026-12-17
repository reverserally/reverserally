//! Optional RR defaults after the original 14-byte GR2 properties tail.
use crate::{
    lighting::StartTime,
    weather::{Atmosphere, Mode, StartingWeather},
};
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};

pub const MAGIC: &[u8; 8] = b"RRTRKEXT";
pub const MAX_JSON: usize = 4096;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RainProbability {
    None,
    Low,
    Medium,
    High,
}
impl RainProbability {
    pub fn percent(self) -> u8 {
        match self {
            Self::None => 0,
            Self::Low => 10,
            Self::Medium => 30,
            Self::High => 60,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Defaults {
    #[serde(default, skip_serializing_if = "is_false")]
    pub use_gr1_objects: bool,
    pub default_time_of_day: Option<StartTime>,
    pub default_weather: Option<Atmosphere>,
    pub rain_probability: Option<RainProbability>,
}

fn is_false(value: &bool) -> bool {
    !value
}

impl Defaults {
    pub fn decode(bytes: &[u8]) -> Result<Self> {
        if bytes.is_empty() {
            return Ok(Self::default());
        }
        ensure!(
            bytes.len() >= 16 && &bytes[..8] == MAGIC,
            "Unknown GR2 properties extension"
        );
        ensure!(
            u32::from_le_bytes(bytes[8..12].try_into()?) == 1,
            "Unsupported RR track defaults version"
        );
        let length = u32::from_le_bytes(bytes[12..16].try_into()?) as usize;
        ensure!(
            length <= MAX_JSON && length == bytes.len() - 16,
            "Invalid RR track defaults length"
        );
        Ok(serde_json::from_slice(&bytes[16..])?)
    }

    pub fn encode(self) -> Result<Vec<u8>> {
        if self == Self::default() {
            return Ok(Vec::new());
        }
        let json = serde_json::to_vec(&self)?;
        ensure!(
            json.len() <= MAX_JSON,
            "RR track defaults exceed size limit"
        );
        let mut bytes = MAGIC.to_vec();
        bytes.extend(1u32.to_le_bytes());
        bytes.extend((json.len() as u32).to_le_bytes());
        bytes.extend(json);
        Ok(bytes)
    }

    /// Resolve only at fresh session start; replay/resume use captured conditions.
    pub fn apply_to(
        self,
        start_time: &mut crate::lighting::StartTimeChoice,
        weather: &mut crate::weather::WeatherChoice,
        use_track_time: bool,
        use_track_weather: bool,
    ) {
        if use_track_time {
            *start_time = self.default_time_of_day.unwrap_or(StartTime::NOON).into();
        }
        if weather.mode == Mode::Random {
            if use_track_weather && let Some(probability) = self.rain_probability {
                weather.rain_chance = probability.percent();
            }
        } else if weather.preset == StartingWeather::Default {
            weather.set_preset(self.default_weather.unwrap_or_default().into());
        }
    }
}
