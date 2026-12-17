//! What an ordinary (view-only) replay stores beside its observations: the
//! launch, the run manifest and the per-tick scene, as types of their own.
//! Recording converts live state into them; playback converts them back and
//! fills what a replay does not keep. Live types change freely without
//! changing what a replay writes. These change only on purpose: add a field
//! with `#[serde(default)]`, or make any other change with a
//! `recording::view::FORMAT` step for the release under development.
//! Diagnostic traces, checkpoints, live rewind and network snapshots keep the
//! live types; they bind to the build that wrote them.
use crate::{
    assets::visual::{self, Payload},
    release::Version,
    session::{self, metadata, scene},
};
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;

/// A stored enum with the same variants as a live one. Both conversions match
/// every variant, so a new live variant fails to build until it is stored.
macro_rules! stored_enum {
    ($(#[$meta:meta])* $name:ident = $live:ty { $($variant:ident),+ $(,)? }) => {
        $(#[$meta])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
        #[serde(rename_all = "snake_case")]
        pub enum $name {
            $($variant),+
        }
        impl From<$live> for $name {
            fn from(value: $live) -> Self {
                type Live = $live;
                match value {
                    $(Live::$variant => Self::$variant),+
                }
            }
        }
        impl From<$name> for $live {
            fn from(value: $name) -> Self {
                type Live = $live;
                match value {
                    $($name::$variant => Live::$variant),+
                }
            }
        }
    };
}

stored_enum!(Controller = metadata::Controller { Human, Ai });
stored_enum!(AiModule = crate::physics::ai_module::AiModule { Gr1, Gr2 });
stored_enum!(
    WheelOverride = crate::settings::WheelOverride {
        Off,
        Sphere,
        Cylinder
    }
);
stored_enum!(ForceObjectStyle = crate::settings::ForceObjectStyle { Off, Gr1, Gr2 });
stored_enum!(Planning = crate::physics::gr2_ai::Planning { Full, Economy });
stored_enum!(
    Slipstream = crate::physics::slipstream::Slipstream {
        Off,
        Low,
        Moderate,
        High
    }
);
stored_enum!(
    SceneryPenalty = crate::physics::scenery_penalty::SceneryPenalty { Off, HumanOnly, On }
);
stored_enum!(
    MissedCheckpoints = crate::settings::MissedCheckpoints {
        Off,
        Warn,
        TimePenalty
    }
);
stored_enum!(QualifyingDistance = crate::settings::QualifyingDistance { Laps, Minutes });
stored_enum!(
    Atmosphere = crate::weather::Atmosphere {
        Clear,
        PartlyCloudy,
        Overcast,
        Foggy
    }
);
stored_enum!(
    Rain = crate::weather::Rain {
        None,
        Light,
        Moderate,
        Heavy
    }
);
stored_enum!(
    WeatherMode = crate::weather::Mode {
        Fixed,
        Scenario,
        Random
    }
);
stored_enum!(
    WeatherScenario = crate::weather::Scenario {
        PassingRain,
        Clearing,
        Rain,
        Showers,
        Cloudy,
        Random
    }
);
stored_enum!(Variability = crate::weather::Variability { Low, Medium, High });

/// INIT `ready`: session metadata, car presentations and the track view with
/// its payload.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Launch {
    pub metadata: Metadata,
    /// Car presentations by participant ID.
    pub visuals: BTreeMap<String, Car>,
    pub track: TrackView,
}

impl Launch {
    pub fn capture(launch: &session::Launch, payload: &Payload) -> Self {
        Self {
            metadata: Metadata::capture(&launch.metadata),
            visuals: launch
                .visuals
                .iter()
                .map(|(id, car)| (id.clone(), Car::capture(car)))
                .collect(),
            track: TrackView::capture(&launch.track, payload),
        }
    }

    /// The live launch and its payload. HD models are found again in their
    /// car packs by `car_hd::storage::restore`; car shadows come from each
    /// participant's recorded definition.
    pub fn restore(self) -> Result<(session::Launch, Payload)> {
        let (track, payload) = self.track.restore()?;
        let metadata = self.metadata.restore()?;
        let visuals = self
            .visuals
            .into_iter()
            .map(|(id, car)| {
                let mut car = car.restore();
                // Presentation only: a definition this build cannot read
                // draws the outline fallback rather than refusing the replay.
                if let Some(driver) = metadata.roster.iter().find(|d| d.id == id) {
                    car.shadow =
                        visual::Shadow::from_definition(&driver.definition).unwrap_or_default();
                }
                (id, car)
            })
            .collect();
        let launch = session::Launch {
            metadata,
            visuals,
            track,
            controls: None,
        };
        Ok((launch, payload))
    }
}

/// The session metadata playback reads.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Metadata {
    /// Provenance only, like `race_rules`.
    pub physics: Version,
    pub race_rules: Version,
    pub roster: Vec<Driver>,
    pub participant_ids: Vec<String>,
    pub car_name: String,
    pub settings: Settings,
    pub source: Source,
    pub launch_options: LaunchOptions,
    pub seed: u32,
    pub source_tick: u64,
    pub world_size: u8,
    pub lighting: Lighting,
    pub weather: Weather,
    pub weather_seed: u32,
    pub weather_cycle_ticks: u64,
    pub weather_race_cycles: u32,
    /// Provenance for diagnosing a replay: how AI skills were drawn and
    /// overridden. Playback reads each driver's recorded skill instead.
    #[serde(default)]
    pub ai_skill_seed: u32,
    #[serde(default)]
    pub ai_overrides: AiOverrides,
}

/// GR2 consistency and aggression applied to every AI.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AiOverrides {
    pub consistency: Option<u8>,
    pub aggression: Option<u8>,
}

impl Metadata {
    fn capture(m: &metadata::Metadata) -> Self {
        Self {
            physics: m.physics,
            race_rules: m.race_rules,
            roster: m.roster.iter().map(Driver::capture).collect(),
            participant_ids: m.participant_ids.clone(),
            car_name: m.car_name.clone(),
            settings: Settings::capture(m.settings),
            source: Source {
                track_sha256: m.source.track_sha256.clone(),
                track_file_sha256: m.source.track_file_sha256.clone(),
                start_index: m.source.start_index,
            },
            launch_options: LaunchOptions::capture(&m.launch_options),
            seed: m.seed,
            source_tick: m.source_tick,
            world_size: m.world_size,
            lighting: Lighting {
                start_time: m.lighting.start_time.minutes(),
                cycle_minutes: m.lighting.cycle_minutes,
            },
            weather: Weather::capture(m.weather),
            weather_seed: m.weather_seed,
            weather_cycle_ticks: m.weather_cycle_ticks,
            weather_race_cycles: m.weather_race_cycles,
            ai_skill_seed: m.ai_skill_seed,
            ai_overrides: AiOverrides {
                consistency: m.ai_overrides.consistency,
                aggression: m.ai_overrides.aggression,
            },
        }
    }

    /// Live metadata. Playback never simulates, scores statistics or resumes
    /// a checkpoint, so what only those read is left empty: the live state
    /// layout, initial fingerprints, scenario and checkpoint
    /// provenance and settings provenance. The AI skill assignment is a fixed
    /// one that repeats each driver's recorded skill.
    fn restore(self) -> Result<metadata::Metadata> {
        let roster: Vec<_> = self.roster.into_iter().map(Driver::restore).collect();
        let launch_options = self.launch_options.restore()?;
        Ok(metadata::Metadata {
            physics: self.physics,
            race_rules: self.race_rules,
            reference_model: String::new(),
            vehicle_controls: String::new(),
            protocol: 0,
            state_schema: String::new(),
            state_fields: Vec::new(),
            ai_skill_assignment: fixed_assignment(&roster),
            roster,
            participant_ids: self.participant_ids,
            car_name: self.car_name,
            settings: self.settings.restore(),
            settings_source: Value::Null,
            source: metadata::Source {
                track_sha256: self.source.track_sha256,
                track_file_sha256: self.source.track_file_sha256,
                start_index: self.source.start_index,
            },
            ai_controller: launch_options.ai_module,
            launch_options,
            seed: self.seed,
            source_tick: self.source_tick,
            world_size: self.world_size,
            cadence: String::new(),
            decision_log: String::new(),
            initial_fingerprint: None,
            initial_state_sha256: None,
            limitations: Vec::new(),
            hd_models: Default::default(),
            ai_skill_seed: self.ai_skill_seed,
            ai_overrides: metadata::AiOverrides {
                consistency: self.ai_overrides.consistency,
                aggression: self.ai_overrides.aggression,
            },
            lighting: crate::lighting::Lighting {
                start_time: crate::lighting::StartTime::from_minutes(self.lighting.start_time)?,
                cycle_minutes: self.lighting.cycle_minutes,
            },
            weather: self.weather.restore(),
            weather_seed: self.weather_seed,
            weather_cycle_ticks: self.weather_cycle_ticks,
            weather_race_cycles: self.weather_race_cycles,
            scenario: None,
            scenario_sha256: None,
            resume_checkpoint: None,
            checkpoint_sha256: None,
        })
    }
}

/// An assignment that keeps each driver's recorded skill.
fn fixed_assignment(roster: &[metadata::Driver]) -> crate::ai_skills::Assignment {
    use crate::ai_skills::{Assignment, CatchUp, DriverSkill, Mode, Range};
    Assignment {
        algorithm: 2,
        mode: Mode::Fixed,
        baseline: 0,
        range: Range::None,
        seed: 0,
        drivers: roster
            .iter()
            .enumerate()
            .map(|(slot, driver)| DriverSkill {
                id: crate::ai_skills::identity(driver, slot).unwrap_or_default(),
                pace: driver.pace,
                profile_skill: driver.skill,
                resolved_skill: driver.skill,
                form: 0,
                form_skill: 0,
            })
            .collect(),
        adaptive: None,
        catch_up: CatchUp::None,
    }
}

/// One participant as admitted, without its input bindings, statistics epoch
/// or interned HD model, which playback does not read.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Driver {
    pub id: String,
    pub label: String,
    pub short_name: String,
    /// The car pack's path as admitted.
    pub car: String,
    pub car_index: usize,
    pub car_name: String,
    #[serde(rename = "definition_hex", with = "crate::assets::hex_text")]
    pub definition: Vec<u8>,
    pub definition_sha256: String,
    pub pack_sha256: Option<String>,
    pub controller: Controller,
    pub skill: Option<u8>,
    pub consistency: u8,
    pub aggression: u8,
    pub pace: u8,
    pub hd_model_id: Option<String>,
    pub hd_warning: Option<String>,
    pub car_style: Option<CarStyle>,
    pub profile_id: Option<String>,
    pub input_slot: Option<u8>,
    pub grid_slot: Option<u8>,
    pub primary_color: Option<[u8; 3]>,
    pub secondary_color: Option<[u8; 3]>,
    #[serde(default)]
    pub helmet_color: Option<[u8; 3]>,
}

impl Driver {
    fn capture(d: &metadata::Driver) -> Self {
        Self {
            id: d.id.clone(),
            label: d.label.clone(),
            short_name: d.short_name.clone(),
            car: d.car.clone(),
            car_index: d.car_index,
            car_name: d.car_name.clone(),
            definition: d.definition.clone(),
            definition_sha256: d.definition_sha256.clone(),
            pack_sha256: d.pack_sha256.clone(),
            controller: d.controller.into(),
            skill: d.skill,
            consistency: d.consistency,
            aggression: d.aggression,
            pace: d.pace,
            hd_model_id: d.hd_model_id.clone(),
            hd_warning: d.hd_warning.clone(),
            car_style: d.car_style.map(CarStyle::capture),
            profile_id: d.profile_id.clone(),
            input_slot: d.input_slot,
            grid_slot: d.grid_slot,
            primary_color: d.primary_color,
            secondary_color: d.secondary_color,
            helmet_color: d.helmet_color,
        }
    }

    /// Recorded drivers keep no bindings, so a human uses the default keys
    /// for its slot; the profile's requested skill is the resolved one.
    /// Playback reads the recorded condition, never the starting one.
    fn restore(self) -> metadata::Driver {
        metadata::Driver {
            id: self.id,
            label: self.label,
            car: self.car,
            car_index: self.car_index,
            car_name: self.car_name,
            definition: self.definition,
            definition_sha256: self.definition_sha256,
            pack_sha256: self.pack_sha256,
            controller: self.controller.into(),
            skill: self.skill,
            consistency: self.consistency,
            aggression: self.aggression,
            pace: self.pace,
            profile_skill: self.skill,
            hd_model: None,
            hd_model_id: self.hd_model_id,
            hd_warning: self.hd_warning,
            car_style: self.car_style.map(CarStyle::restore),
            profile_id: self.profile_id,
            statistics_epoch: None,
            short_name: self.short_name,
            bindings: None,
            recovery_binding: None,
            input_slot: self.input_slot,
            grid_slot: self.grid_slot,
            primary_color: self.primary_color,
            secondary_color: self.secondary_color,
            helmet_color: self.helmet_color,
            start_condition: None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CarStyle {
    pub hd_model: Option<bool>,
    pub wheels: Option<WheelOverride>,
    pub hd_head: Option<bool>,
    pub textures: Option<bool>,
}

impl CarStyle {
    fn capture(s: crate::settings::CarStyle) -> Self {
        Self {
            hd_model: s.hd_model,
            wheels: s.wheels.map(Into::into),
            hd_head: s.hd_head,
            textures: s.textures,
        }
    }
    fn restore(self) -> crate::settings::CarStyle {
        crate::settings::CarStyle {
            hd_model: self.hd_model,
            wheels: self.wheels.map(Into::into),
            hd_head: self.hd_head,
            textures: self.textures,
        }
    }
}

/// Consumable settings.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Settings {
    pub tyre_wear: u8,
    pub fuel_use: u8,
    pub damage: u8,
    pub car_collision_damage: i16,
    pub scenery_collision_damage: i16,
    pub fuel_mass: u8,
    /// Absent from replays recorded before the option existed.
    #[serde(default)]
    pub terminal_damage: bool,
}

impl Settings {
    fn capture(s: crate::physics::world::Settings) -> Self {
        Self {
            tyre_wear: s.tyre_wear,
            fuel_use: s.fuel_use,
            damage: s.damage,
            car_collision_damage: s.car_collision_damage,
            scenery_collision_damage: s.scenery_collision_damage,
            fuel_mass: s.fuel_mass,
            terminal_damage: s.terminal_damage,
        }
    }
    fn restore(self) -> crate::physics::world::Settings {
        crate::physics::world::Settings {
            tyre_wear: self.tyre_wear,
            fuel_use: self.fuel_use,
            damage: self.damage,
            car_collision_damage: self.car_collision_damage,
            scenery_collision_damage: self.scenery_collision_damage,
            fuel_mass: self.fuel_mass,
            terminal_damage: self.terminal_damage,
        }
    }
}

/// The track file the session admitted.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Source {
    pub track_sha256: String,
    pub track_file_sha256: String,
    pub start_index: usize,
}

/// The race rules a replay was driven with. AI planning, skill
/// randomisation, slipstream, qualifying contact penalties and the scenery
/// switch only shape the simulation, which playback never runs; they are
/// provenance for diagnosing a replay. The missed-checkpoint rule also
/// chooses playback's checkpoint cue.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LaunchOptions {
    pub ai_module: AiModule,
    pub network_controllers: bool,
    pub track: String,
    pub reverse_track: bool,
    pub laps: Option<u16>,
    pub extended_starting_grid: bool,
    /// Seconds between extended grid waves.
    pub extended_grid_wave_time: f64,
    pub rolling_start: bool,
    pub recovery: bool,
    pub hotlap: bool,
    pub qualifying: Option<QualifyingLength>,
    pub staggered_qualifying: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub solo_qualifying: bool,
    pub minutes: Option<u32>,
    pub kilometers: Option<u32>,
    pub force_object_style: ForceObjectStyle,
    pub rally: Rally,
    pub calibration: bool,
    #[serde(default)]
    pub no_scenery: bool,
    #[serde(default)]
    pub ai_skill_randomisation: u8,
    #[serde(default)]
    pub gr2_ai_planning: Option<Planning>,
    #[serde(default)]
    pub slipstream: Option<Slipstream>,
    #[serde(default)]
    pub qualifying_contact_penalty: Option<SceneryPenalty>,
    /// Absent from replays recorded before the rule existed, which always
    /// made drivers go back for a missed checkpoint.
    #[serde(default)]
    pub missed_checkpoints: Option<MissedCheckpoints>,
    /// Cars half a lap or more apart passed through each other. Absent from
    /// replays recorded before the rule existed, which had none.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub blue_flags: bool,
}

impl LaunchOptions {
    fn capture(o: &metadata::LaunchOptions) -> Self {
        Self {
            ai_module: o.ai_module.into(),
            network_controllers: o.network_controllers,
            track: o.track.clone(),
            reverse_track: o.reverse_track,
            laps: o.laps,
            extended_starting_grid: o.extended_starting_grid,
            extended_grid_wave_time: o.extended_grid_wave_time.into(),
            rolling_start: o.rolling_start,
            recovery: o.recovery,
            hotlap: o.hotlap,
            qualifying: o.qualifying.map(|q| QualifyingLength {
                distance: q.distance.into(),
                length: q.length,
            }),
            staggered_qualifying: o.staggered_qualifying,
            solo_qualifying: o.solo_qualifying,
            minutes: o.minutes,
            kilometers: o.kilometers,
            force_object_style: o.force_object_style.into(),
            rally: Rally {
                enabled: o.rally.enabled,
                start_interval: o.rally.start_interval,
            },
            calibration: o.calibration,
            no_scenery: o.no_scenery,
            ai_skill_randomisation: o.ai_skill_randomisation,
            gr2_ai_planning: Some(o.gr2_ai_planning.into()),
            slipstream: Some(o.slipstream.into()),
            qualifying_contact_penalty: Some(o.qualifying_contact_penalty.into()),
            missed_checkpoints: Some(o.missed_checkpoints.into()),
            blue_flags: o.blue_flags,
        }
    }
    fn restore(self) -> Result<metadata::LaunchOptions> {
        Ok(metadata::LaunchOptions {
            ai_module: self.ai_module.into(),
            network_controllers: self.network_controllers,
            track: self.track,
            reverse_track: self.reverse_track,
            laps: self.laps,
            extended_starting_grid: self.extended_starting_grid,
            recovery: self.recovery,
            hotlap: self.hotlap,
            qualifying: self.qualifying.map(|q| crate::settings::QualifyingLength {
                distance: q.distance.into(),
                length: q.length,
            }),
            minutes: self.minutes,
            kilometers: self.kilometers,
            no_scenery: self.no_scenery,
            ai_skill_randomisation: self.ai_skill_randomisation,
            gr2_ai_planning: self.gr2_ai_planning.map(Into::into).unwrap_or_default(),
            slipstream: self.slipstream.map(Into::into).unwrap_or_default(),
            qualifying_contact_penalty: self
                .qualifying_contact_penalty
                .map(Into::into)
                .unwrap_or_default(),
            missed_checkpoints: self.missed_checkpoints.map(Into::into).unwrap_or_default(),
            blue_flags: self.blue_flags,
            force_object_style: self.force_object_style.into(),
            extended_grid_wave_time: self
                .extended_grid_wave_time
                .try_into()
                .context("Invalid recorded wave time")?,
            rolling_start: self.rolling_start,
            rally: crate::settings::RallySettings {
                enabled: self.rally.enabled,
                start_interval: self.rally.start_interval,
            },
            staggered_qualifying: self.staggered_qualifying,
            solo_qualifying: self.solo_qualifying,
            calibration: self.calibration,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct QualifyingLength {
    pub distance: QualifyingDistance,
    pub length: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Rally {
    pub enabled: bool,
    /// Whole seconds between stage starts.
    pub start_interval: f64,
}

/// The captured time of day.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Lighting {
    /// Minutes from midnight.
    pub start_time: u16,
    pub cycle_minutes: u32,
}

/// The captured weather rules; recorded frames carry the weather itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Weather {
    pub atmosphere: Option<Atmosphere>,
    pub rain: Rain,
    pub mode: WeatherMode,
    pub scenario: WeatherScenario,
    pub cycle_minutes: u8,
    pub variability: Variability,
    pub rain_chance: u8,
}

impl Weather {
    fn capture(w: crate::weather::Weather) -> Self {
        Self {
            atmosphere: w.atmosphere.map(Into::into),
            rain: w.rain.into(),
            mode: w.mode.into(),
            scenario: w.scenario.into(),
            cycle_minutes: w.cycle_minutes,
            variability: w.variability.into(),
            rain_chance: w.rain_chance,
        }
    }
    fn restore(self) -> crate::weather::Weather {
        crate::weather::Weather {
            atmosphere: self.atmosphere.map(Into::into),
            rain: self.rain.into(),
            mode: self.mode.into(),
            scenario: self.scenario.into(),
            cycle_minutes: self.cycle_minutes,
            variability: self.variability.into(),
            rain_chance: self.rain_chance,
        }
    }
}

/// A participant's car presentation, without the interned HD model.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Car {
    pub name: String,
    pub index: usize,
    pub source: Option<String>,
    pub file_sha256: Option<String>,
    pub record_sha256: String,
    pub handling: String,
    pub palette_source: String,
    pub palette_sha256: String,
    pub palette: Vec<[u8; 3]>,
    pub primary_color: [u8; 3],
    pub secondary_color: [u8; 3],
    pub vertices: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    pub indices: Vec<u8>,
    pub colors: Vec<u8>,
    pub show_head: bool,
    pub head_position: [f32; 3],
    pub wheels: Vec<Wheel>,
    pub body_size: [f32; 3],
    pub hd_model_id: Option<String>,
    pub car_style: Option<CarStyle>,
    /// When the colour is absent, use palette slot 5 for the helmet.
    #[serde(default)]
    pub helmet_color: Option<[u8; 3]>,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Wheel {
    pub position: [f32; 3],
    pub radius: f32,
}

impl Car {
    fn capture(c: &visual::Car) -> Self {
        let size = c.source_parameters.geometry.body_size;
        Self {
            name: c.name.clone(),
            index: c.index,
            source: c.source.clone(),
            file_sha256: c.file_sha256.clone(),
            record_sha256: c.record_sha256.clone(),
            handling: c.handling.clone(),
            palette_source: c.palette_source.clone(),
            palette_sha256: c.palette_sha256.clone(),
            palette: c.palette.clone(),
            primary_color: c.primary_color,
            secondary_color: c.secondary_color,
            vertices: c.vertices.clone(),
            normals: c.normals.clone(),
            indices: c.indices.clone(),
            colors: c.colors.clone(),
            show_head: c.show_head,
            head_position: c.head_position,
            wheels: c
                .wheels
                .iter()
                .map(|w| Wheel {
                    position: w.position,
                    radius: w.radius,
                })
                .collect(),
            body_size: [size.x, size.y, size.z],
            hd_model_id: c.hd_model_id.clone(),
            car_style: c.car_style.map(CarStyle::capture),
            helmet_color: c.helmet_color,
        }
    }
    /// The presentation schema is the live one: this one describes a car the
    /// same way.
    fn restore(self) -> visual::Car {
        let [x, y, z] = self.body_size;
        visual::Car {
            schema: 1,
            name: self.name,
            index: self.index,
            source: self.source,
            file_sha256: self.file_sha256,
            record_sha256: self.record_sha256,
            handling: self.handling,
            palette_source: self.palette_source,
            palette_sha256: self.palette_sha256,
            palette: self.palette,
            primary_color: self.primary_color,
            secondary_color: self.secondary_color,
            vertices: self.vertices,
            normals: self.normals,
            indices: self.indices,
            colors: self.colors,
            show_head: self.show_head,
            head_position: self.head_position,
            wheels: self
                .wheels
                .into_iter()
                .map(|w| visual::Wheel {
                    position: w.position,
                    radius: w.radius,
                })
                .collect(),
            source_parameters: visual::SourceParameters {
                geometry: visual::Geometry {
                    body_size: visual::Size { x, y, z },
                },
            },
            hd_model_id: self.hd_model_id,
            hd_model: None,
            car_style: self.car_style.map(CarStyle::restore),
            helmet_color: self.helmet_color,
            shadow: visual::Shadow::default(),
        }
    }
}

/// The track's presentation and race geometry. Its land and height maps,
/// scenery and starting terrain are the one binary `payload_hex` field.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TrackView {
    pub name: String,
    pub source: String,
    pub source_format: String,
    pub file_sha256: String,
    pub course_sha256: String,
    pub format_version: u16,
    pub reversed: bool,
    pub world_size: u16,
    pub water_level: f64,
    pub view_angle: i16,
    pub view_rotation: i16,
    pub original_zoom: u8,
    pub camera_height: u8,
    pub finish_line_flag: u8,
    /// Grid slots first, as in the track file.
    pub objects: Vec<TrackObject>,
    pub starts: Vec<TrackObject>,
    pub pits: Vec<[u16; 3]>,
    /// Timing lines in raw 1024-unit track coordinates.
    pub checkpoints: Vec<[f64; 4]>,
    pub limiters: Vec<[u16; 4]>,
    pub ai_line: Vec<[u16; 2]>,
    pub pit_line: Vec<[u16; 2]>,
    pub author: String,
    pub description: String,
    pub lap_length_meters: u32,
    pub calculated_lap_length_meters: u32,
    pub omitted_objects: BTreeMap<String, usize>,
    pub unknown_land_ids: Vec<u8>,
    pub import_notice: Option<String>,
    /// GR1 moving-object styles by object index.
    pub gr1_moving_styles: BTreeMap<usize, u8>,
    pub palette_source: String,
    pub palette_sha256: String,
    pub land_colors: Vec<[u8; 3]>,
    pub runtime_colors: Vec<[u8; 3]>,
    pub runtime_mark_colors: Vec<[u8; 3]>,
    pub water_color: [u8; 3],
    pub scenery: Scenery,
    pub selected_start: Option<usize>,
    pub collision_scenery_visible: bool,
    #[serde(rename = "payload_hex", with = "crate::assets::hex_text")]
    pub payload: Vec<u8>,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct TrackObject {
    pub kind: u8,
    pub auxiliary: u8,
    pub raw_position: [u16; 2],
    pub raw_angle: u16,
    pub position: [f64; 2],
    pub heading: f64,
}

/// The scenery summary; the primitives travel in the payload.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Scenery {
    pub source: Option<String>,
    pub palette: Vec<[u8; 3]>,
    pub rendered_objects: BTreeMap<String, usize>,
    pub approximate_objects: BTreeMap<String, usize>,
    pub omitted_objects: BTreeMap<String, usize>,
    pub status: String,
    pub cache_status: String,
}

impl TrackObject {
    fn capture(o: &visual::TrackObject) -> Self {
        Self {
            kind: o.kind,
            auxiliary: o.auxiliary,
            raw_position: o.raw_position,
            raw_angle: o.raw_angle,
            position: o.position,
            heading: o.heading,
        }
    }
    fn restore(self) -> visual::TrackObject {
        visual::TrackObject {
            kind: self.kind,
            auxiliary: self.auxiliary,
            raw_position: self.raw_position,
            raw_angle: self.raw_angle,
            position: self.position,
            heading: self.heading,
        }
    }
}

impl TrackView {
    fn capture(t: &visual::TrackView, payload: &Payload) -> Self {
        let s = &t.scenery;
        Self {
            name: t.name.clone(),
            source: t.source.clone(),
            source_format: t.source_format.clone(),
            file_sha256: t.file_sha256.clone(),
            course_sha256: t.course_sha256.clone(),
            format_version: t.format_version,
            reversed: t.reversed,
            world_size: t.world_size,
            water_level: t.water_level,
            view_angle: t.view_angle,
            view_rotation: t.view_rotation,
            original_zoom: t.original_zoom,
            camera_height: t.camera_height,
            finish_line_flag: t.finish_line_flag,
            objects: t.objects.iter().map(TrackObject::capture).collect(),
            starts: t.starts.iter().map(TrackObject::capture).collect(),
            pits: t.pits.clone(),
            checkpoints: t.checkpoints.clone(),
            limiters: t.limiters.clone(),
            ai_line: t.ai_line.clone(),
            pit_line: t.pit_line.clone(),
            author: t.author.clone(),
            description: t.description.clone(),
            lap_length_meters: t.lap_length_meters,
            calculated_lap_length_meters: t.calculated_lap_length_meters,
            omitted_objects: t.omitted_objects.clone(),
            unknown_land_ids: t.unknown_land_ids.clone(),
            import_notice: t.import_notice.clone(),
            gr1_moving_styles: t.gr1_moving_styles.clone(),
            palette_source: t.palette_source.clone(),
            palette_sha256: t.palette_sha256.clone(),
            land_colors: t.land_colors.clone(),
            runtime_colors: t.runtime_colors.clone(),
            runtime_mark_colors: t.runtime_mark_colors.clone(),
            water_color: t.water_color,
            scenery: Scenery {
                source: s.source.clone(),
                palette: s.palette.clone(),
                rendered_objects: s.rendered_objects.clone(),
                approximate_objects: s.approximate_objects.clone(),
                omitted_objects: s.omitted_objects.clone(),
                status: s.status.clone(),
                cache_status: s.cache_status.clone(),
            },
            selected_start: t.selected_start,
            collision_scenery_visible: t.collision_scenery_visible,
            payload: payload.encode(),
        }
    }

    /// The live view and its payload. Playback reads the track's records
    /// from the current installation, so they restore as unavailable until
    /// it does. The build's own notes on what it supports (handling scope,
    /// limitations, palette and scenery generator identities) are left empty.
    fn restore(self) -> Result<(visual::TrackView, Payload)> {
        let payload = Payload::decode(&self.payload)?;
        let s = self.scenery;
        let view = visual::TrackView {
            schema: 1,
            name: self.name,
            source: self.source,
            source_format: self.source_format,
            file_sha256: self.file_sha256,
            course_sha256: self.course_sha256,
            format_version: self.format_version,
            reversed: self.reversed,
            world_size: self.world_size,
            water_level: self.water_level,
            view_angle: self.view_angle,
            view_rotation: self.view_rotation,
            original_zoom: self.original_zoom,
            camera_height: self.camera_height,
            finish_line_flag: self.finish_line_flag,
            objects: self.objects.into_iter().map(TrackObject::restore).collect(),
            starts: self.starts.into_iter().map(TrackObject::restore).collect(),
            pits: self.pits,
            checkpoints: self.checkpoints,
            limiters: self.limiters,
            ai_line: self.ai_line,
            pit_line: self.pit_line,
            author: self.author,
            description: self.description,
            lap_length_meters: self.lap_length_meters,
            calculated_lap_length_meters: self.calculated_lap_length_meters,
            records: crate::track_records::Records::unavailable(),
            omitted_objects: self.omitted_objects,
            unknown_land_ids: self.unknown_land_ids,
            import_notice: self.import_notice,
            handling_scope: String::new(),
            limitations: Vec::new(),
            gr1_moving_styles: self.gr1_moving_styles,
            palette_source: self.palette_source,
            palette_sha256: self.palette_sha256,
            land_colors: self.land_colors,
            runtime_colors: self.runtime_colors,
            runtime_mark_colors: self.runtime_mark_colors,
            runtime_palette_schema: String::new(),
            water_color: self.water_color,
            scenery: visual::SceneryView {
                schema: 3,
                source: s.source,
                generator: String::new(),
                seed: 0,
                palette: s.palette,
                rendered_objects: s.rendered_objects,
                approximate_objects: s.approximate_objects,
                invisible_objects: BTreeMap::new(),
                omitted_objects: s.omitted_objects,
                names: BTreeMap::new(),
                status: s.status,
                cache_status: s.cache_status,
            },
            selected_start: self.selected_start,
            collision_scenery_visible: self.collision_scenery_visible,
        };
        Ok((view, payload))
    }
}

/// INIT `metadata`: the build that recorded. Playback takes every run setting
/// from the installation that plays, including its sound pack. Points are not
/// stored: playback never shows standings or results, so it scores with the
/// default table. Replays written before samples were dropped still carry a
/// `sound_samples` key, which decoding ignores.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Manifest {
    /// Provenance only.
    pub game_version: Option<String>,
    pub build_version: Option<String>,
    pub git_sha: Option<String>,
}

impl Manifest {
    /// The stored form of a run manifest's build provenance.
    pub fn capture(manifest: &Value) -> Result<Self> {
        let text = |key: &str| manifest[key].as_str().map(str::to_owned);
        Ok(Self {
            game_version: text("game_version"),
            build_version: text("build_version"),
            git_sha: text("git_sha"),
        })
    }

    /// The run manifest playback starts from, with the default point table the
    /// session setup requires.
    pub fn restore(&self) -> Result<Value> {
        let mut manifest = json!({"points": crate::settings::Points::default()});
        for (key, value) in [
            ("game_version", &self.game_version),
            ("build_version", &self.build_version),
            ("git_sha", &self.git_sha),
        ] {
            if let Some(value) = value {
                manifest[key] = json!(value);
            }
        }
        Ok(manifest)
    }
}

/// `/view/scene`: visible movable objects and pit crews at one tick.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Scene {
    pub objects: Vec<SceneObject>,
    pub pits: Vec<ScenePit>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SceneObject {
    pub id: usize,
    pub kind: u8,
    pub position: [f64; 3],
    pub axis: [f64; 3],
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ScenePit {
    pub id: usize,
    pub members: [[f64; 3]; 8],
}

impl Scene {
    pub fn capture(s: &scene::Scene) -> Self {
        Self {
            objects: s
                .objects
                .iter()
                .map(|o| SceneObject {
                    id: o.id,
                    kind: o.kind,
                    position: o.position,
                    axis: o.axis,
                })
                .collect(),
            pits: s
                .pits
                .iter()
                .map(|p| ScenePit {
                    id: p.id,
                    members: p.members,
                })
                .collect(),
        }
    }

    /// The live scene at `tick`. Replays keep no transient effects.
    pub fn restore(self, generation: u64, tick: u64) -> scene::Scene {
        scene::Scene {
            schema: "collision-scene-v1".into(),
            generation,
            tick,
            objects: self
                .objects
                .into_iter()
                .map(|o| scene::Object {
                    id: o.id,
                    kind: o.kind,
                    position: o.position,
                    axis: o.axis,
                })
                .collect(),
            pits: self
                .pits
                .into_iter()
                .map(|p| scene::Pit {
                    id: p.id,
                    members: p.members,
                })
                .collect(),
            effects: Vec::new(),
        }
    }
}

/// Every field path in an encoded stored value with its JSON kind, sorted:
/// `/a/b number`, with `[]` for any array element. Shape tests compare these
/// against tracked lists, so a stored type cannot change by accident. A null
/// or an empty collection is refused: the value must show every field.
pub fn field_paths(value: &Value) -> Result<Vec<String>> {
    fn walk(value: &Value, path: &str, out: &mut std::collections::BTreeSet<String>) -> Result<()> {
        match value {
            Value::Null => anyhow::bail!("{path} is null; fill every optional field"),
            Value::Bool(_) => out.insert(format!("{path} bool")),
            Value::Number(_) => out.insert(format!("{path} number")),
            Value::String(_) => out.insert(format!("{path} string")),
            Value::Array(items) => {
                anyhow::ensure!(!items.is_empty(), "{path} is empty; give it an item");
                for item in items {
                    walk(item, &format!("{path}/[]"), out)?;
                }
                true
            }
            Value::Object(fields) => {
                anyhow::ensure!(!fields.is_empty(), "{path} is empty; give it a field");
                for (key, item) in fields {
                    walk(item, &format!("{path}/{key}"), out)?;
                }
                true
            }
        };
        Ok(())
    }
    let mut paths = std::collections::BTreeSet::new();
    walk(value, "", &mut paths)?;
    Ok(paths.into_iter().collect())
}

/// A tracked shape list, without its blank and `#` comment lines.
pub fn tracked_paths(path: &std::path::Path) -> Result<Vec<String>> {
    Ok(std::fs::read_to_string(path)
        .with_context(|| format!("Read {}", path.display()))?
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .map(str::to_owned)
        .collect())
}

/// Panic with the paths to review when `value`'s shape differs from the
/// tracked list `tests/fixtures/replay-shape/{name}`.
pub fn assert_tracked_shape(value: &Value, name: &str) {
    let actual = field_paths(value).unwrap();
    let file = std::path::Path::new(env!("GAME_ROOT"))
        .join("tests/fixtures/replay-shape")
        .join(name);
    let expected = tracked_paths(&file).unwrap();
    let added: Vec<_> = actual.iter().filter(|p| !expected.contains(p)).collect();
    let removed: Vec<_> = expected.iter().filter(|p| !actual.contains(p)).collect();
    assert!(
        added.is_empty() && removed.is_empty(),
        "The stored replay shape in {} changed.\nAdded: {added:#?}\nRemoved: {removed:#?}\n\
         Stored types change only by adding fields with #[serde(default)]; anything else \
         needs a recording::view::FORMAT step (see docs/REPLAY.md). Update the list only \
         for an intended change.",
        file.display()
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    fn style() -> CarStyle {
        CarStyle {
            hd_model: Some(true),
            wheels: Some(WheelOverride::Sphere),
            hd_head: Some(false),
            textures: Some(true),
        }
    }

    fn object() -> TrackObject {
        TrackObject {
            kind: 3,
            auxiliary: 1,
            raw_position: [10, 20],
            raw_angle: 5,
            position: [1.5, 2.5],
            heading: -0.25,
        }
    }

    fn payload() -> Payload {
        Payload {
            landmap: vec![1, 2],
            heights: vec![3],
            scenery: Vec::new(),
            material: vec![4],
        }
    }

    /// A launch with every optional field present and every list filled.
    fn launch() -> Launch {
        let counts = BTreeMap::from([("tree".to_owned(), 2)]);
        Launch {
            metadata: Metadata {
                physics: crate::release::stamp(session::PHYSICS),
                race_rules: crate::release::stamp(session::RACE_RULES),
                roster: vec![Driver {
                    id: "player-1".into(),
                    label: "Driver".into(),
                    short_name: "DRV".into(),
                    car: "cars/RR/ReverseRally.car".into(),
                    car_index: 1,
                    car_name: "Formula".into(),
                    definition: vec![0, 255],
                    definition_sha256: "a".into(),
                    pack_sha256: Some("b".into()),
                    controller: Controller::Ai,
                    skill: Some(90),
                    consistency: 5,
                    aggression: 6,
                    pace: 7,
                    hd_model_id: Some("c".into()),
                    hd_warning: Some("warning".into()),
                    car_style: Some(style()),
                    profile_id: Some("profile".into()),
                    input_slot: Some(1),
                    grid_slot: Some(2),
                    primary_color: Some([1, 2, 3]),
                    secondary_color: Some([4, 5, 6]),
                    helmet_color: Some([7, 8, 9]),
                }],
                participant_ids: vec!["player-1".into()],
                car_name: "Formula".into(),
                settings: Settings {
                    tyre_wear: 1,
                    fuel_use: 2,
                    damage: 3,
                    car_collision_damage: -1,
                    scenery_collision_damage: 4,
                    fuel_mass: 5,
                    terminal_damage: true,
                },
                source: Source {
                    track_sha256: "d".into(),
                    track_file_sha256: "e".into(),
                    start_index: 1,
                },
                launch_options: LaunchOptions {
                    ai_module: AiModule::Gr2,
                    network_controllers: true,
                    track: "tracks/a.track".into(),
                    reverse_track: true,
                    laps: Some(3),
                    extended_starting_grid: true,
                    extended_grid_wave_time: 1.5,
                    rolling_start: true,
                    recovery: true,
                    hotlap: false,
                    qualifying: Some(QualifyingLength {
                        distance: QualifyingDistance::Minutes,
                        length: 4,
                    }),
                    staggered_qualifying: true,
                    solo_qualifying: true,
                    minutes: Some(5),
                    kilometers: Some(6),
                    force_object_style: ForceObjectStyle::Gr1,
                    rally: Rally {
                        enabled: true,
                        start_interval: 4.,
                    },
                    calibration: true,
                    no_scenery: true,
                    ai_skill_randomisation: 5,
                    gr2_ai_planning: Some(Planning::Economy),
                    slipstream: Some(Slipstream::Moderate),
                    qualifying_contact_penalty: Some(SceneryPenalty::HumanOnly),
                    missed_checkpoints: Some(MissedCheckpoints::TimePenalty),
                    blue_flags: true,
                },
                seed: 7,
                source_tick: 8,
                world_size: 9,
                lighting: Lighting {
                    start_time: 480,
                    cycle_minutes: 10,
                },
                weather: Weather {
                    atmosphere: Some(Atmosphere::PartlyCloudy),
                    rain: Rain::Light,
                    mode: WeatherMode::Scenario,
                    scenario: WeatherScenario::Showers,
                    cycle_minutes: 3,
                    variability: Variability::High,
                    rain_chance: 40,
                },
                weather_seed: 11,
                weather_cycle_ticks: 12,
                weather_race_cycles: 13,
                ai_skill_seed: 14,
                ai_overrides: AiOverrides {
                    consistency: Some(6),
                    aggression: Some(7),
                },
            },
            visuals: BTreeMap::from([(
                "player-1".to_owned(),
                Car {
                    name: "Formula".into(),
                    index: 1,
                    source: Some("cars/RR/ReverseRally.car".into()),
                    file_sha256: Some("b".into()),
                    record_sha256: "f".into(),
                    handling: "native".into(),
                    palette_source: "palette".into(),
                    palette_sha256: "g".into(),
                    palette: vec![[1, 2, 3]],
                    primary_color: [1, 2, 3],
                    secondary_color: [4, 5, 6],
                    vertices: vec![[0.5, 1., -1.]],
                    normals: vec![[0., 1., 0.]],
                    indices: vec![0, 1, 2],
                    colors: vec![8],
                    show_head: true,
                    head_position: [0., 0.5, 0.],
                    wheels: vec![Wheel {
                        position: [1., 0., 1.],
                        radius: 0.25,
                    }],
                    body_size: [1., 0.5, 2.],
                    hd_model_id: Some("c".into()),
                    car_style: Some(style()),
                    helmet_color: Some([7, 8, 9]),
                },
            )]),
            track: TrackView {
                name: "Track".into(),
                source: "tracks/a.track".into(),
                source_format: "gr2-track-v8".into(),
                file_sha256: "h".into(),
                course_sha256: "i".into(),
                format_version: 8,
                reversed: true,
                world_size: 128,
                water_level: 0.5,
                view_angle: 45,
                view_rotation: -10,
                original_zoom: 100,
                camera_height: 50,
                finish_line_flag: 1,
                objects: vec![object()],
                starts: vec![object()],
                pits: vec![[1, 2, 3]],
                checkpoints: vec![[1., 2., 3., 4.]],
                limiters: vec![[1, 2, 3, 4]],
                ai_line: vec![[1, 2]],
                pit_line: vec![[3, 4]],
                author: "Author".into(),
                description: "Description".into(),
                lap_length_meters: 1000,
                calculated_lap_length_meters: 990,
                omitted_objects: counts.clone(),
                unknown_land_ids: vec![20],
                import_notice: Some("notice".into()),
                gr1_moving_styles: BTreeMap::from([(6, 1)]),
                palette_source: "palette".into(),
                palette_sha256: "g".into(),
                land_colors: vec![[1, 1, 1]],
                runtime_colors: vec![[2, 2, 2]],
                runtime_mark_colors: vec![[3, 3, 3]],
                water_color: [0, 0, 255],
                scenery: Scenery {
                    source: Some("scenery".into()),
                    palette: vec![[4, 4, 4]],
                    rendered_objects: counts.clone(),
                    approximate_objects: counts.clone(),
                    omitted_objects: counts,
                    status: "native-procedural".into(),
                    cache_status: "cached".into(),
                },
                selected_start: Some(0),
                collision_scenery_visible: true,
                payload: payload().encode(),
            },
        }
    }

    fn manifest() -> Manifest {
        Manifest {
            game_version: Some("0.5.0-dev".into()),
            build_version: Some("build".into()),
            git_sha: Some("sha".into()),
        }
    }

    fn scene() -> Scene {
        Scene {
            objects: vec![SceneObject {
                id: 6,
                kind: 36,
                position: [1., 2., 3.],
                axis: [0., 1., 0.],
            }],
            pits: vec![ScenePit {
                id: 0,
                members: [[1., 0., 1.]; 8],
            }],
        }
    }

    /// The fields an ordinary replay's INIT and scene observations store are
    /// the tracked lists: changing a live type cannot change them.
    #[test]
    fn stored_replay_types_keep_their_tracked_shape() {
        let header = json!({
            "ready": serde_json::to_value(launch()).unwrap(),
            "metadata": serde_json::to_value(manifest()).unwrap(),
        });
        assert_tracked_shape(&header, "init.txt");
        assert_tracked_shape(&serde_json::to_value(scene()).unwrap(), "scene.txt");
    }

    /// Every stored field reaches the live types and comes back unchanged.
    #[test]
    fn stored_launch_manifest_and_scene_survive_their_live_types() {
        let stored = launch();
        let (live, restored_payload) = stored.clone().restore().unwrap();
        assert_eq!(restored_payload, payload());
        assert_eq!(Launch::capture(&live, &restored_payload), stored);
        assert_eq!(
            live.metadata.ai_controller,
            live.metadata.launch_options.ai_module
        );
        assert_eq!(
            live.metadata.ai_skill_assignment.drivers[0].resolved_skill,
            Some(90)
        );

        let stored = manifest();
        let restored = stored.restore().unwrap();
        assert_eq!(
            serde_json::from_value::<crate::settings::Points>(restored["points"].clone()).unwrap(),
            crate::settings::Points::default()
        );
        assert_eq!(Manifest::capture(&restored).unwrap(), stored);
        // A run manifest's sound pack never reaches the replay.
        let mut run = restored.clone();
        run["sound_samples"] = json!({"engine_hex": "00ff"});
        run["sound_launch"] = json!({"directories": ["sounds/RR"]});
        let written = serde_json::to_value(Manifest::capture(&run).unwrap()).unwrap();
        assert!(written.get("sound_samples").is_none() && written.get("sound_launch").is_none());

        let live = scene().restore(4, 9);
        live.validate(4, 9).unwrap();
        assert_eq!(Scene::capture(&live), scene());
    }

    /// Older replays use the secondary colour in palette slot 5 for helmets.
    #[test]
    fn replays_without_helmet_colours_restore_the_classic_helmet() {
        let mut old = serde_json::to_value(launch()).unwrap();
        old["metadata"]["roster"][0]
            .as_object_mut()
            .unwrap()
            .remove("helmet_color");
        old["visuals"]["player-1"]
            .as_object_mut()
            .unwrap()
            .remove("helmet_color");
        let (live, _) = serde_json::from_value::<Launch>(old)
            .unwrap()
            .restore()
            .unwrap();
        assert_eq!(live.metadata.roster[0].helmet_color, None);
        assert_eq!(live.visuals["player-1"].helmet_color, None);
        let (live, _) = launch().restore().unwrap();
        assert_eq!(live.metadata.roster[0].helmet_color, Some([7, 8, 9]));
        assert_eq!(live.visuals["player-1"].helmet_color, Some([7, 8, 9]));
    }

    /// Replays keep no shadow of their own: playback reads each car's
    /// shadow from its recorded definition, and an unreadable one draws the
    /// outline fallback instead of refusing the replay.
    #[test]
    fn replays_recover_car_shadows_from_recorded_definitions() {
        let (live, _) = launch().restore().unwrap();
        assert!(live.visuals["player-1"].shadow.is_empty());
        let pack = crate::assets::car::decode_pack(include_bytes!(
            "../../../../assets/cars/RR/Aeon Cars.car"
        ))
        .unwrap();
        let mut stored = launch();
        stored.metadata.roster[0].definition = pack[0].definition.raw.to_vec();
        let (live, _) = stored.restore().unwrap();
        let shadow = &live.visuals["player-1"].shadow;
        assert_eq!(
            *shadow,
            visual::Shadow::from_definition(&pack[0].definition.raw).unwrap()
        );
        assert_eq!(shadow.indices.len(), 24);
    }

    /// The replay value encoding carries a stored launch exactly, its payload
    /// as one raw blob.
    #[test]
    fn stored_launch_crosses_the_replay_value_encoding() {
        let encoded = payload().encode();
        let bytes =
            crate::recording::encode_value(&serde_json::to_value(launch()).unwrap()).unwrap();
        assert!(bytes.windows(encoded.len()).any(|w| w == encoded));
        let decoded: Launch =
            serde_json::from_value(crate::recording::decode_value(&bytes).unwrap()).unwrap();
        assert_eq!(decoded, launch());
    }
}
