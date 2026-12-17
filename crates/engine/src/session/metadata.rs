//! A session's captured identity: its models, roster, launch rules and the
//! provenance of its initial world. Replays, checkpoints, network admission
//! and lap history keep it with the same field names.
use crate::{
    physics::{
        ai_module::AiModule, gr2_ai::Planning, scenery_penalty::SceneryPenalty,
        slipstream::Slipstream, start_grid::WaveTime, world::Settings,
    },
    settings::{CarStyle, ForceObjectStyle, QualifyingLength, RallySettings},
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::sync::Arc;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Controller {
    #[default]
    Human,
    Ai,
}

/// One participant as admitted: identity, car and its source pack, controller
/// and the driver's own look and controls.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Driver {
    pub id: String,
    pub label: String,
    /// The car pack's path as admitted.
    pub car: String,
    pub car_index: usize,
    pub car_name: String,
    /// The car record, which the session simulates. Stored session context
    /// omits it: laps name their cars by pack path, index and hash.
    #[serde(
        rename = "definition_hex",
        default,
        skip_serializing_if = "Vec::is_empty",
        with = "crate::assets::hex_text"
    )]
    pub definition: Vec<u8>,
    pub definition_sha256: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pack_sha256: Option<String>,
    pub controller: Controller,
    /// AI skill, as the round resolved it; none for humans.
    pub skill: Option<u8>,
    pub consistency: u8,
    pub aggression: u8,
    pub pace: u8,
    /// The skill the profile asked for before the round resolved it.
    #[serde(default)]
    pub profile_skill: Option<u8>,
    /// An HD model before the session interns it in its shared table.
    #[serde(default, skip_serializing_if = "Option::is_none", with = "json_tree")]
    pub hd_model: Option<crate::assets::car_hd::Model>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hd_model_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hd_warning: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub car_style: Option<CarStyle>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub profile_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub statistics_epoch: Option<u64>,
    pub short_name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bindings: Option<[String; 4]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub recovery_binding: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub input_slot: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub grid_slot: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub primary_color: Option<[u8; 3]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub secondary_color: Option<[u8; 3]>,
    /// The helmet paint; without one the helmet shows the secondary colour.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub helmet_color: Option<[u8; 3]>,
    /// Damage, fuel and tyre wear carried in from an earlier event; none
    /// starts the car new.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub start_condition: Option<crate::physics::world::Condition>,
}

impl Driver {
    pub fn is_ai(&self) -> bool {
        self.controller == Controller::Ai
    }
    /// The participant's grid slot, its roster position unless assigned.
    pub fn grid_slot_or(&self, slot: usize) -> usize {
        self.grid_slot.map_or(slot, usize::from)
    }
}

/// The track file a session admitted.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Source {
    pub track_sha256: String,
    pub track_file_sha256: String,
    pub start_index: usize,
}

/// The race rules a session launched with. Restoration rejects any change.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LaunchOptions {
    pub ai_module: AiModule,
    pub network_controllers: bool,
    pub track: String,
    pub reverse_track: bool,
    pub laps: Option<u16>,
    pub extended_starting_grid: bool,
    pub recovery: bool,
    pub hotlap: bool,
    pub qualifying: Option<QualifyingLength>,
    pub minutes: Option<u32>,
    pub kilometers: Option<u32>,
    pub no_scenery: bool,
    pub ai_skill_randomisation: u8,
    pub gr2_ai_planning: Planning,
    pub slipstream: Slipstream,
    pub qualifying_contact_penalty: SceneryPenalty,
    /// Sessions from before this rule existed read as Off: drive back.
    #[serde(default)]
    pub missed_checkpoints: crate::settings::MissedCheckpoints,
    /// Cars half a lap or more apart pass through each other. Only circuit
    /// races fly them; multiplayer races always do.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub blue_flags: bool,
    pub force_object_style: ForceObjectStyle,
    pub extended_grid_wave_time: WaveTime,
    pub rolling_start: bool,
    pub rally: RallySettings,
    pub staggered_qualifying: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub solo_qualifying: bool,
    /// Only calibration sessions record their field.
    #[serde(default)]
    pub calibration: bool,
}

impl LaunchOptions {
    pub fn timed(&self) -> bool {
        self.minutes.is_some()
    }
}

/// GR2 consistency and aggression applied to every AI regardless of profile.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AiOverrides {
    pub consistency: Option<u8>,
    pub aggression: Option<u8>,
}

/// A session's captured metadata.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Metadata {
    /// The stamp of `PHYSICS` the session was driven with.
    pub physics: crate::release::Version,
    /// The stamp of `RACE_RULES`: provenance only.
    pub race_rules: crate::release::Version,
    pub reference_model: String,
    pub vehicle_controls: String,
    pub protocol: u32,
    pub state_schema: String,
    pub state_fields: Vec<String>,
    pub roster: Vec<Driver>,
    pub participant_ids: Vec<String>,
    pub car_name: String,
    pub settings: Settings,
    /// Where the consumable settings came from, with their values: provenance
    /// only.
    pub settings_source: Value,
    pub source: Source,
    pub launch_options: LaunchOptions,
    pub seed: u32,
    pub source_tick: u64,
    pub world_size: u8,
    pub cadence: String,
    pub ai_controller: AiModule,
    pub decision_log: String,
    /// Fingerprints of the session's initial world; forks for prediction omit
    /// them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub initial_fingerprint: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub initial_state_sha256: Option<String>,
    pub limitations: Vec<String>,
    /// Interned HD models by the SHA-256 of their JSON. Replays keep only the
    /// identifiers and find each model again in its car pack. Shared: copies
    /// of a launch or checkpoint keep one table of these large models.
    #[serde(default, skip_serializing_if = "no_models", with = "shared_tree")]
    pub hd_models: Arc<crate::assets::car_hd::storage::Table>,
    pub ai_skill_seed: u32,
    pub ai_skill_assignment: crate::ai_skills::Assignment,
    pub ai_overrides: AiOverrides,
    pub lighting: crate::lighting::Lighting,
    pub weather: crate::weather::Weather,
    pub weather_seed: u32,
    pub weather_cycle_ticks: u64,
    pub weather_race_cycles: u32,
    /// A scenario file's document, as read.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scenario: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scenario_sha256: Option<String>,
    /// The checkpoint file this session resumed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resume_checkpoint: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub checkpoint_sha256: Option<String>,
}

/// HD models travel as the JSON tree their identities hash, so every encoding
/// of a model is the tree its identifier names.
mod json_tree {
    use serde::{Deserialize, Deserializer, Serialize, Serializer, de::DeserializeOwned};

    pub fn serialize<T: Serialize, S: Serializer>(
        value: &T,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        serde_json::to_value(value)
            .map_err(serde::ser::Error::custom)?
            .serialize(serializer)
    }
    pub fn deserialize<'de, T: DeserializeOwned, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<T, D::Error> {
        serde_json::from_value(serde_json::Value::deserialize(deserializer)?)
            .map_err(serde::de::Error::custom)
    }
}

fn no_models(models: &Arc<crate::assets::car_hd::storage::Table>) -> bool {
    models.is_empty()
}

/// A shared HD model table, as the JSON tree its identities hash.
mod shared_tree {
    use crate::assets::car_hd::storage::Table;
    use serde::{Deserializer, Serializer};
    use std::sync::Arc;

    pub fn serialize<S: Serializer>(value: &Arc<Table>, serializer: S) -> Result<S::Ok, S::Error> {
        super::json_tree::serialize(&**value, serializer)
    }
    pub fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Arc<Table>, D::Error> {
        super::json_tree::deserialize(deserializer).map(Arc::new)
    }
}

impl Metadata {
    pub fn driver(&self, id: &str) -> Option<&Driver> {
        self.roster.iter().find(|driver| driver.id == id)
    }
    /// Roster slots in grid order.
    pub fn grid_order(&self) -> Vec<usize> {
        let mut grid: Vec<_> = (0..self.roster.len()).collect();
        grid.sort_by_key(|&i| self.roster[i].grid_slot_or(i));
        grid
    }
}

/// Metadata for tests to fill in: no roster, default rules and conditions.
#[cfg(not(target_arch = "wasm32"))]
pub fn test_metadata() -> Metadata {
    Metadata {
        physics: crate::release::stamp(super::PHYSICS),
        race_rules: crate::release::stamp(super::RACE_RULES),
        reference_model: String::new(),
        vehicle_controls: String::new(),
        protocol: 0,
        state_schema: String::new(),
        state_fields: Vec::new(),
        roster: Vec::new(),
        participant_ids: Vec::new(),
        car_name: String::new(),
        settings: Default::default(),
        settings_source: Value::Null,
        source: Default::default(),
        launch_options: Default::default(),
        seed: 0,
        source_tick: 0,
        world_size: 0,
        cadence: String::new(),
        ai_controller: Default::default(),
        decision_log: String::new(),
        initial_fingerprint: None,
        initial_state_sha256: None,
        limitations: Vec::new(),
        hd_models: Default::default(),
        ai_skill_seed: 0,
        // An assignment needs a driver; tests that care set their own.
        ai_skill_assignment: crate::ai_skills::Assignment::new(
            &[Driver {
                pace: 5,
                ..Default::default()
            }],
            &Default::default(),
            0,
        )
        .unwrap(),
        ai_overrides: Default::default(),
        lighting: Default::default(),
        weather: Default::default(),
        weather_seed: 0,
        weather_cycle_ticks: 0,
        weather_race_cycles: 0,
        scenario: None,
        scenario_sha256: None,
        resume_checkpoint: None,
        checkpoint_sha256: None,
    }
}
