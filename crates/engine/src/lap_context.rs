use crate::track_records::Record;
use anyhow::Result;
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// What a session keeps about itself in `sessions.context_json`: identity,
/// rules and roster, without car records or HD models. Stored laps name their
/// cars by pack path, index and record hash.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Context {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_id: Option<String>,
    pub track_sha256: String,
    pub track_name: String,
    pub mode: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub track_format: Option<String>,
    pub run_source: String,
    pub resumed: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub game_version: Option<String>,
    pub physics: Physics,
    /// The record the session started against, frozen at admission.
    #[serde(default)]
    pub official_record: Option<Record>,
    #[serde(default)]
    pub lap_start: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resumed_from: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tick_hz: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub traffic: Option<Traffic>,
    /// An AI probe's measurements.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub probe: Option<Value>,
}

/// A driving session's captured metadata, or the physics an AI probe measured.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Physics {
    Session(Box<crate::session::Metadata>),
    Probe { physics: crate::release::Version },
}

impl Physics {
    /// The session's metadata as stored: no car records or HD models.
    pub fn session(metadata: &crate::session::Metadata) -> Self {
        let mut stored = metadata.clone();
        stored.hd_models = Default::default();
        for driver in &mut stored.roster {
            driver.definition.clear();
            driver.hd_model = None;
        }
        Self::Session(Box::new(stored))
    }
    pub fn metadata(&self) -> Option<&crate::session::Metadata> {
        match self {
            Self::Session(metadata) => Some(metadata),
            Self::Probe { .. } => None,
        }
    }
    /// The physics stamp the laps were driven with.
    pub fn physics(&self) -> crate::release::Version {
        match self {
            Self::Session(metadata) => metadata.physics,
            Self::Probe { physics } => *physics,
        }
    }
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn reverse_track(&self) -> bool {
        self.metadata()
            .is_some_and(|metadata| metadata.launch_options.reverse_track)
    }
}

/// How the session sampled nearby traffic for lap evidence.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Traffic {
    pub enabled: bool,
    pub sample_hz: u32,
    pub distance_car_lengths: f64,
    pub method: String,
}

/// Immutable driving rules and weather timeline, excluding grid and roster.
/// Stored sessions keep this hash of the rules' JSON; an AI probe has only a
/// physics stamp.
pub fn rules_key(physics: &Physics) -> Result<String> {
    let rules = match physics.metadata() {
        Some(m) => {
            let fixed = m.weather.mode == crate::weather::Mode::Fixed;
            serde_json::json!({
                "physics": m.physics,
                "weather": m.weather,
                "weather_seed": m.weather_seed,
                "weather_cycle_ticks": (!fixed).then_some(m.weather_cycle_ticks),
                "weather_race_cycles": (!fixed).then_some(m.weather_race_cycles),
                "controls": m.vehicle_controls,
                "no_scenery": m.launch_options.no_scenery,
                "settings": m.settings,
                "hotlap": m.launch_options.hotlap,
                "slipstream": m.launch_options.slipstream,
                "qualifying_contact_penalty": m.launch_options.qualifying_contact_penalty,
                "reverse_track": m.launch_options.reverse_track,
            })
        }
        None => serde_json::json!({
            "physics": physics.physics(),
            "weather": null, "weather_seed": null,
            "weather_cycle_ticks": null, "weather_race_cycles": null,
            "controls": null, "no_scenery": false, "settings": null,
            "hotlap": null, "slipstream": null, "qualifying_contact_penalty": null,
            "reverse_track": null,
        }),
    };
    Ok(crate::assets::sha256(rules.to_string().as_bytes()))
}
