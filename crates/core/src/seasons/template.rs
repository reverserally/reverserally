//! Season templates: the configuration race setup's Save and Load and the
//! season editor share, never statistics or results.
use super::{Race, RaceChoices, RoundRules};
use crate::Args;
use anyhow::{Result, ensure};
use reverserally_engine::{
    data_migration::SEASON_TEMPLATE,
    physics::world::driver_limit,
    profiles::{self, Driver},
    settings::StartingOrder,
};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// Check a stored template, for data upgrades.
pub fn validate(document: serde_json::Value) -> Result<()> {
    Template::decode(document).map(drop)
}

/// Statistics belong to the permanent profile, never a reusable template.
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TemplateDriver {
    pub id: String,
    pub name: String,
    pub short_name: String,
    pub car: PathBuf,
    pub car_index: u32,
    pub controller: String,
    pub skill: Option<u8>,
    pub pace: u8,
    pub consistency: u8,
    pub aggression: u8,
    pub bindings: [String; 4],
    pub recovery_binding: Option<String>,
    pub primary_color: [u8; 3],
    pub secondary_color: [u8; 3],
    #[serde(deserialize_with = "Option::deserialize")]
    pub helmet_color: Option<[u8; 3]>,
}
impl TemplateDriver {
    pub fn capture(driver: &Driver) -> Result<Self> {
        Ok(Self {
            id: driver.id.clone(),
            name: driver.name.clone(),
            short_name: driver.short_name.clone(),
            car: std::path::absolute(&driver.car)?,
            car_index: driver.car_index,
            controller: driver.controller.clone(),
            skill: driver.skill,
            pace: driver.pace,
            consistency: driver.consistency,
            aggression: driver.aggression,
            bindings: driver.bindings.clone(),
            recovery_binding: driver.recovery_binding.clone(),
            primary_color: driver.primary_color,
            secondary_color: driver.secondary_color,
            helmet_color: driver.helmet_color,
        })
    }
    pub fn apply(&self, current: &Driver) -> Driver {
        Driver {
            id: self.id.clone(),
            name: self.name.clone(),
            short_name: self.short_name.clone(),
            car: self.car.clone(),
            car_index: self.car_index,
            controller: self.controller.clone(),
            skill: self.skill,
            pace: self.pace,
            consistency: self.consistency,
            aggression: self.aggression,
            bindings: self.bindings.clone(),
            recovery_binding: self.recovery_binding.clone(),
            primary_color: self.primary_color,
            secondary_color: self.secondary_color,
            helmet_color: self.helmet_color,
            ..current.clone()
        }
    }
}

/// Race setup choices outside the round rules.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RaceSetup {
    pub rewind: bool,
    pub recovery: bool,
    pub ai_skill_mode: reverserally_engine::ai_skills::Mode,
    pub ai_dynamic_baseline_mode: reverserally_engine::ai_skills::BaselineMode,
    pub ai_dynamic_baseline: u8,
    pub ai_dynamic_range: reverserally_engine::ai_skills::Range,
    pub ai_challenge: reverserally_engine::ai_skills::Challenge,
    pub ai_race_adjustment: reverserally_engine::ai_skills::Adjustment,
    pub ai_catch_up: reverserally_engine::ai_skills::CatchUp,
    #[serde(deserialize_with = "Option::deserialize")]
    pub ai_consistency_override: Option<u8>,
    #[serde(deserialize_with = "Option::deserialize")]
    pub ai_aggression_override: Option<u8>,
    pub ai_skill_randomisation: u8,
    /// Race setup's practice or hotlap: no race length. Seasons always race.
    pub practice: bool,
    /// Practice as a hotlap.
    pub hotlap: bool,
}
impl RaceSetup {
    pub fn capture(
        game: &reverserally_engine::settings::Game,
        practice: bool,
        hotlap: bool,
    ) -> Self {
        let choices = RaceChoices::capture(game);
        Self {
            rewind: choices.rewind,
            recovery: choices.recovery,
            ai_skill_mode: choices.ai_skill_mode,
            ai_dynamic_baseline_mode: choices.ai_dynamic_baseline_mode,
            ai_dynamic_baseline: choices.ai_dynamic_baseline,
            ai_dynamic_range: choices.ai_dynamic_range,
            ai_challenge: choices.ai_challenge,
            ai_race_adjustment: choices.ai_race_adjustment,
            ai_catch_up: choices.ai_catch_up,
            ai_consistency_override: choices.ai_consistency_override,
            ai_aggression_override: choices.ai_aggression_override,
            ai_skill_randomisation: choices.ai_skill_randomisation,
            practice,
            hotlap: practice && hotlap,
        }
    }
    /// The AI, rewind and recovery choices a season keeps too.
    pub fn choices(self) -> RaceChoices {
        RaceChoices {
            rewind: self.rewind,
            recovery: self.recovery,
            ai_skill_mode: self.ai_skill_mode,
            ai_dynamic_baseline_mode: self.ai_dynamic_baseline_mode,
            ai_dynamic_baseline: self.ai_dynamic_baseline,
            ai_dynamic_range: self.ai_dynamic_range,
            ai_challenge: self.ai_challenge,
            ai_race_adjustment: self.ai_race_adjustment,
            ai_catch_up: self.ai_catch_up,
            ai_consistency_override: self.ai_consistency_override,
            ai_aggression_override: self.ai_aggression_override,
            ai_skill_randomisation: self.ai_skill_randomisation,
        }
    }
    pub fn validate(self) -> Result<()> {
        self.choices().validate()?;
        ensure!(self.practice || !self.hotlap, "Hotlap requires practice");
        Ok(())
    }
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Template {
    pub schema: reverserally_engine::release::Version,
    pub default_rules: RoundRules,
    pub name: String,
    pub races: Vec<Race>,
    pub drivers: Vec<TemplateDriver>,
    pub points: reverserally_engine::settings::Points,
    pub starting_order: StartingOrder,
    pub consumables: reverserally_engine::physics::world::Settings,
    pub extended_starting_grid: bool,
    /// Null in templates saved before the rule existed: loading one keeps
    /// the current preference.
    #[serde(deserialize_with = "Option::deserialize")]
    pub missed_checkpoints: Option<reverserally_engine::settings::MissedCheckpoints>,
    /// Null in templates saved before the rule existed: loading one keeps
    /// the current preference.
    #[serde(deserialize_with = "Option::deserialize")]
    pub driver_form: Option<reverserally_engine::settings::DriverForm>,
    /// Null in templates saved before the rule existed: loading one keeps
    /// the current preference.
    #[serde(deserialize_with = "Option::deserialize")]
    pub blue_flags: Option<bool>,
    /// Null in templates saved before race setup choices were captured:
    /// loading one keeps the current choices.
    #[serde(deserialize_with = "Option::deserialize")]
    pub race_setup: Option<RaceSetup>,
    pub rally: reverserally_engine::settings::RallySettings,
    pub extended_grid_wave_time: reverserally_engine::physics::start_grid::WaveChoice,
    pub palette: Option<PathBuf>,
    pub seed: Option<u32>,
    pub no_scenery: bool,
}
impl Template {
    pub fn validate(&self) -> Result<()> {
        ensure!(
            self.schema == SEASON_TEMPLATE.stamp(),
            "Unsupported season template schema"
        );
        self.default_rules.validate()?;
        self.rally.validate()?;
        ensure!(
            !self.rally.enabled
                || std::iter::once(self.default_rules)
                    .chain(self.races.iter().filter_map(|r| r.rules))
                    .all(|r| r.laps > 0
                        && r.minutes.is_none()
                        && r.kilometers.is_none()
                        && !r.qualifying.enabled()),
            "Rally templates require lap stages without qualifying"
        );
        ensure!(
            !self.name.trim().is_empty()
                && self.name.chars().count() <= 40
                && !self.name.chars().any(char::is_control),
            "Invalid template name"
        );
        // Race setup saves its selection, which may be empty; seasons need
        // two races before Apply.
        ensure!(
            self.races.len() <= 1024,
            "A season supports up to 1024 races"
        );
        for race in &self.races {
            ensure!(
                race.track.is_absolute(),
                "Template tracks require absolute paths"
            );
            if let Some(rules) = race.rules {
                rules.validate()?;
            }
        }
        // Structural maximum; selected track capacities are checked at setup/launch.
        ensure!(
            self.drivers.len()
                <= driver_limit(self.extended_starting_grid || self.rally.enabled, 8),
            "Invalid template roster size"
        );
        if let Some(setup) = self.race_setup {
            setup.validate()?;
            ensure!(
                !self.rally.enabled || !setup.practice,
                "Rally templates require lap stages"
            );
        }
        let mut ids = std::collections::HashSet::new();
        let mut names = std::collections::HashSet::new();
        for driver in &self.drivers {
            ensure!(
                ids.insert(&driver.id) && names.insert(driver.name.to_lowercase()),
                "Duplicate template profile"
            );
            ensure!(
                driver.car.is_absolute(),
                "Template cars require absolute paths"
            );
            driver.apply(&profiles::defaults()?[0]).validate()?;
        }
        ensure!(
            self.palette.as_ref().is_none_or(|path| path.is_absolute()),
            "Template palette requires an absolute path"
        );
        self.points.validate()?;
        self.consumables.validate()?;
        Ok(())
    }
    pub fn read(path: &std::path::Path) -> Result<Self> {
        Self::decode(
            SEASON_TEMPLATE.read(&reverserally_engine::assets::records::read_bounded(
                path,
                2 * 1024 * 1024,
            )?)?,
        )
    }
    pub fn decode(document: serde_json::Value) -> Result<Self> {
        let template: Self = serde_json::from_value(document)?;
        template.validate()?;
        Ok(template)
    }
    pub fn new<'a>(
        name: &str,
        default_rules: RoundRules,
        races: Vec<Race>,
        drivers: impl Iterator<Item = &'a Driver>,
        args: &Args,
        race_setup: RaceSetup,
    ) -> Result<Self> {
        let template = Self {
            schema: SEASON_TEMPLATE.stamp(),
            default_rules,
            name: name.trim().to_owned(),
            races,
            drivers: drivers
                .map(TemplateDriver::capture)
                .collect::<Result<_>>()?,
            points: args.preferences.points,
            starting_order: args.preferences.game.starting_order,
            consumables: args.preferences.consumables,
            extended_starting_grid: args.preferences.game.extended_starting_grid,
            missed_checkpoints: Some(args.preferences.game.missed_checkpoints),
            driver_form: Some(args.preferences.game.driver_form),
            blue_flags: Some(args.preferences.game.blue_flags),
            race_setup: Some(race_setup),
            rally: args.preferences.game.rally,
            extended_grid_wave_time: args.preferences.game.extended_grid_wave_time,
            palette: args.palette.as_ref().map(std::path::absolute).transpose()?,
            seed: args.seed,
            no_scenery: args.no_scenery,
        };
        template.validate()?;
        Ok(template)
    }
}
