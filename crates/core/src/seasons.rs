//! Captured race setup and results, independent of transient race worlds.
//! Single-race qualifying reuses the same stages without championship awards.
use anyhow::{Context, Result, ensure};
use reverserally_engine::{
    assets::records::read_bounded, data_migration::SEASON, physics::world::Settings,
    settings::Points,
};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
};

pub mod template;

/// The largest season file the game reads.
const MAX_BYTES: usize = 16 * 1024 * 1024;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DriverResult {
    pub laps_led: u32,
    pub points: u32,
    pub elapsed_ticks: u64,
    pub lap_ticks: Vec<u64>,
    /// The one-based lap of each charged missed checkpoint. Those laps set
    /// no fastest lap, and the penalties add to stage times.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub penalty_laps: Vec<usize>,
    /// Terminal damage stopped the car: a DNF at the moment it stopped.
    #[serde(default, skip_serializing_if = "is_false")]
    pub retired: bool,
}

impl DriverResult {
    fn penalised(&self, lap: usize) -> bool {
        self.penalty_laps.contains(&(lap + 1))
    }

    /// Elapsed time with its time penalties, as results rank it.
    pub fn penalised_ticks(&self) -> u64 {
        self.elapsed_ticks
            .saturating_add(crate::race::penalty_ticks(self.penalty_laps.len()))
    }

    /// The fastest lap that counts for the fastest-lap award: never a
    /// penalised lap, nor a Reverse race's opening lap.
    fn best_lap(&self, reverse: bool) -> Option<u64> {
        self.lap_ticks
            .iter()
            .copied()
            .enumerate()
            .skip(usize::from(reverse))
            .filter(|&(lap, _)| !self.penalised(lap))
            .map(|(_, ticks)| ticks)
            .min()
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RoundResult {
    #[serde(default, skip_serializing_if = "is_false")]
    pub session_ended: bool,
    pub finish_order: Vec<usize>,
    pub drivers: Vec<DriverResult>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lap_meters: Option<u32>,
}

fn is_false(value: &bool) -> bool {
    !value
}

impl RoundResult {
    /// Every roster index, best first: finishers in finishing order, then
    /// the rest by laps completed and time taken.
    pub fn classified(&self) -> Vec<usize> {
        let mut rest: Vec<_> = (0..self.drivers.len())
            .filter(|i| !self.finish_order.contains(i))
            .collect();
        rest.sort_by_key(|&i| {
            let driver = &self.drivers[i];
            (
                std::cmp::Reverse(driver.lap_ticks.len()),
                driver.penalised_ticks(),
                i,
            )
        });
        self.finish_order.iter().copied().chain(rest).collect()
    }

    /// Each driver's points by award, scored again from the stored result
    /// with the season's rule, as the race scored them: drivers who did not
    /// finish are the round's DNFs. Rally stages award nothing.
    pub fn scores(
        &self,
        points: &Points,
        pole: Option<usize>,
        reverse: bool,
        rally: bool,
    ) -> Vec<crate::race::Score> {
        let entrants: Vec<_> = self
            .drivers
            .iter()
            .enumerate()
            .map(|(i, driver)| crate::race::Entrant {
                dnf: !self.finish_order.contains(&i),
                best_lap: driver.best_lap(reverse),
                laps_led: driver.laps_led,
            })
            .collect();
        crate::race::score(points, pole, &self.finish_order, &entrants, true, !rally)
    }

    pub fn from_race(race: &crate::race::Session, points: &Points, pole: Option<usize>) -> Self {
        let classification = race.classification(points, pole);
        Self {
            session_ended: race.session_ended,
            finish_order: race.finish_order.clone(),
            lap_meters: race.kilometer_distance.as_ref().map(|d| d.lap_meters),
            drivers: classification
                .into_iter()
                .zip(&race.racers)
                .map(|(driver, racer)| DriverResult {
                    points: driver.points,
                    laps_led: driver.laps_led,
                    elapsed_ticks: driver.elapsed_ticks,
                    lap_ticks: driver.lap_ticks,
                    penalty_laps: driver.penalty_laps,
                    retired: racer.retired,
                })
                .collect(),
        }
    }
}

/// Race setup's AI difficulty, rewind and recovery choices as the season
/// started. Every round builds its AI assignment and races with them,
/// whatever race setup holds later. Season templates keep the same choices.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RaceChoices {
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
}

impl RaceChoices {
    pub fn capture(game: &reverserally_engine::settings::Game) -> Self {
        Self {
            rewind: game.rewind,
            recovery: game.recovery,
            ai_skill_mode: game.ai_skill_mode,
            ai_dynamic_baseline_mode: game.ai_dynamic_baseline_mode,
            ai_dynamic_baseline: game.ai_dynamic_baseline,
            ai_dynamic_range: game.ai_dynamic_range,
            ai_challenge: game.ai_challenge,
            ai_race_adjustment: game.ai_race_adjustment,
            ai_catch_up: game.ai_catch_up,
            ai_consistency_override: game.ai_consistency_override,
            ai_aggression_override: game.ai_aggression_override,
            ai_skill_randomisation: game.ai_skill_randomisation,
        }
    }

    pub fn apply(self, game: &mut reverserally_engine::settings::Game) {
        game.rewind = self.rewind;
        game.recovery = self.recovery;
        game.ai_skill_mode = self.ai_skill_mode;
        game.ai_dynamic_baseline_mode = self.ai_dynamic_baseline_mode;
        game.ai_dynamic_baseline = self.ai_dynamic_baseline;
        game.ai_dynamic_range = self.ai_dynamic_range;
        game.ai_challenge = self.ai_challenge;
        game.ai_race_adjustment = self.ai_race_adjustment;
        game.ai_catch_up = self.ai_catch_up;
        game.ai_consistency_override = self.ai_consistency_override;
        game.ai_aggression_override = self.ai_aggression_override;
        game.ai_skill_randomisation = self.ai_skill_randomisation;
    }

    pub fn validate(self) -> Result<()> {
        let mut settings = reverserally_engine::settings::GameSettings::default();
        self.apply(&mut settings.game);
        settings.validate()
    }
}

/// A driver's car, colours and AI ratings as the season started. Every
/// round races them, whatever the profile says later; the name, controls
/// and controller follow the profile.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Entry {
    pub car: PathBuf,
    pub car_index: u32,
    pub primary_color: [u8; 3],
    pub secondary_color: [u8; 3],
    #[serde(deserialize_with = "Option::deserialize")]
    pub helmet_color: Option<[u8; 3]>,
    /// The AI's skill; null for a driver who started as a human.
    #[serde(deserialize_with = "Option::deserialize")]
    pub skill: Option<u8>,
    pub pace: u8,
    pub consistency: u8,
    pub aggression: u8,
}

impl Entry {
    pub fn capture(driver: &reverserally_engine::profiles::Driver) -> Result<Self> {
        Ok(Self {
            car: std::path::absolute(&driver.car)?,
            car_index: driver.car_index,
            primary_color: driver.primary_color,
            secondary_color: driver.secondary_color,
            helmet_color: driver.helmet_color,
            skill: driver.skill,
            pace: driver.pace,
            consistency: driver.consistency,
            aggression: driver.aggression,
        })
    }

    /// The profile racing this entry's car, colours and ratings. Skill
    /// belongs to AI drivers only: a driver whose controller changed keeps
    /// the profile's.
    pub fn apply(&self, driver: &mut reverserally_engine::profiles::Driver) {
        driver.car.clone_from(&self.car);
        driver.car_index = self.car_index;
        driver.primary_color = self.primary_color;
        driver.secondary_color = self.secondary_color;
        driver.helmet_color = self.helmet_color;
        driver.pace = self.pace;
        driver.consistency = self.consistency;
        driver.aggression = self.aggression;
        if driver.controller != "human"
            && let Some(skill) = self.skill
        {
            driver.skill = Some(skill);
        }
    }

    fn validate(&self) -> Result<()> {
        ensure!(
            self.car.is_absolute(),
            "A season car requires an absolute path"
        );
        let mut driver = reverserally_engine::profiles::defaults()?
            .into_iter()
            .find(|driver| (driver.controller == "human") == self.skill.is_none())
            .context("Missing default profile")?;
        self.apply(&mut driver);
        driver.validate().context("Invalid season driver entry")
    }
}

/// Season and template names, as typed in season setup.
pub const NAME_LIMIT: usize = 40;

pub fn valid_name(name: &str) -> bool {
    !name.is_empty()
        && name.trim() == name
        && name.chars().count() <= NAME_LIMIT
        && !name.chars().any(char::is_control)
}

/// One round of a season or a template: its track, and its own rules or
/// None to race All rounds.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Race {
    pub track: PathBuf,
    #[serde(deserialize_with = "Option::deserialize")]
    pub rules: Option<RoundRules>,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SavedSeason {
    /// Immutable inputs, seed and resolved difficulty for each started round.
    #[serde(with = "assignment_seeds")]
    pub ai_skill_assignments: Vec<Option<reverserally_engine::ai_skills::Assignment>>,
    /// The rules every round races unless it has its own.
    pub default_rules: RoundRules,
    /// The rounds in order, as templates keep them.
    pub races: Vec<Race>,
    pub qualifying_results: Vec<Option<QualifyingResult>>,
    pub schema: reverserally_engine::release::Version,
    /// The name chosen in season setup. Null for a series started from race
    /// setup and for seasons saved before names existed; menus show the start
    /// date from the file name instead.
    #[serde(deserialize_with = "Option::deserialize")]
    pub name: Option<String>,
    pub season_id: String,
    pub driver_ids: Vec<String>,
    /// Each driver's car, colours and AI ratings from the season's start, in
    /// `driver_ids` order. Null means each round uses the current profiles.
    #[serde(deserialize_with = "Option::deserialize")]
    pub entries: Option<Vec<Entry>>,
    /// Race setup's AI difficulty, rewind and recovery choices from the
    /// season's start. Null means each round uses the current race setup.
    #[serde(deserialize_with = "Option::deserialize")]
    pub race_setup: Option<RaceChoices>,
    pub seed: Option<u32>,
    pub points: Points,
    pub starting_order: reverserally_engine::settings::StartingOrder,
    pub consumables: Settings,
    /// Captured race mode, independent of the participant count.
    pub extended_starting_grid: bool,
    /// Null for seasons saved before the rule existed: they keep the classic
    /// trip back and show it as the current preference does.
    #[serde(deserialize_with = "Option::deserialize")]
    pub missed_checkpoints: Option<reverserally_engine::settings::MissedCheckpoints>,
    pub rally: reverserally_engine::settings::RallySettings,
    pub extended_grid_wave_time: reverserally_engine::physics::start_grid::WaveChoice,
    pub palette: Option<PathBuf>,
    pub no_scenery: bool,
    /// AI gain or lose pace by their recent finishes or at random before
    /// each session. Seasons saved before the rule existed have it off.
    pub driver_form: reverserally_engine::settings::DriverForm,
    /// Every race flies blue flags. Seasons saved before the rule existed
    /// have none.
    pub blue_flags: bool,
    pub results: Vec<Option<RoundResult>>,
    /// Add-ons' own data, each under its own key. The game keeps it as
    /// written and merges changes made while the season is open.
    pub addons: serde_json::Map<String, serde_json::Value>,
}

/// Season files store each AI skill seed as a decimal string, which
/// JavaScript and other readers that round integers above 2^53 keep exact.
mod assignment_seeds {
    use reverserally_engine::ai_skills::Assignment;
    use serde::{Deserialize, Deserializer, Serialize, Serializer, de, ser};
    use serde_json::Value;

    pub fn serialize<S: Serializer>(
        assignments: &[Option<Assignment>],
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        assignments
            .iter()
            .map(|assignment| {
                assignment
                    .as_ref()
                    .map(|assignment| {
                        let mut value =
                            serde_json::to_value(assignment).map_err(ser::Error::custom)?;
                        value["seed"] = Value::String(assignment.seed.to_string());
                        Ok(value)
                    })
                    .transpose()
            })
            .collect::<Result<Vec<_>, S::Error>>()?
            .serialize(serializer)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<Vec<Option<Assignment>>, D::Error> {
        Vec::<Option<Value>>::deserialize(deserializer)?
            .into_iter()
            .map(|value| {
                value
                    .map(|mut value| {
                        let seed = value
                            .get("seed")
                            .and_then(Value::as_str)
                            .and_then(|seed| seed.parse::<u64>().ok())
                            .ok_or_else(|| {
                                de::Error::custom("AI skill seed must be a decimal string")
                            })?;
                        value["seed"] = seed.into();
                        serde_json::from_value(value).map_err(de::Error::custom)
                    })
                    .transpose()
            })
            .collect()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RoundRules {
    pub slipstream: reverserally_engine::physics::slipstream::Slipstream,
    pub force_object_style: reverserally_engine::settings::ForceObjectStyle,
    pub gr2_ai_planning: reverserally_engine::physics::gr2_ai::Planning,
    pub use_track_time: bool,
    pub use_track_weather: bool,
    pub weather: reverserally_engine::weather::WeatherChoice,
    pub laps: u32,
    pub minutes: Option<u32>,
    pub kilometers: Option<u32>,
    pub qualifying: reverserally_engine::settings::QualifyingSettings,
    pub lighting: reverserally_engine::lighting::LightingChoice,
    pub reverse_track: bool,
    /// The race starts rolling instead of from a standing grid. Qualifying
    /// and rally stages ignore it.
    pub rolling_start: bool,
}

impl RoundRules {
    pub fn validate(&self) -> Result<()> {
        ensure!(
            self.laps <= 999
                && self.minutes.is_none_or(|m| (1..=999).contains(&m))
                && self.kilometers.is_none_or(|k| (1..=999).contains(&k))
                && [
                    self.laps > 0,
                    self.minutes.is_some(),
                    self.kilometers.is_some()
                ]
                .into_iter()
                .filter(|selected| *selected)
                .count()
                    == 1,
            "Invalid race distance"
        );
        self.qualifying.validate()?;
        self.weather.validate()?;
        self.lighting.validate()
    }

    pub fn distance_label(&self) -> String {
        if let Some(minutes) = self.minutes {
            format!("{minutes} min + 2 laps")
        } else if let Some(km) = self.kilometers {
            format!("{km} km")
        } else {
            format!("{} lap{}", self.laps, if self.laps == 1 { "" } else { "s" })
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct QualifyingResult {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub dnf: Vec<bool>,
    pub best_laps: Vec<Option<u64>>,
}

impl SavedSeason {
    pub fn validate(&self) -> Result<()> {
        self.rally.validate()?;
        ensure!(
            !self.rally.enabled
                || (0..self.round_count()).all(|round| {
                    let r = self.rules(round);
                    r.laps > 0
                        && r.minutes.is_none()
                        && r.kilometers.is_none()
                        && !r.qualifying.enabled()
                }),
            "Rally seasons require lap stages without qualifying"
        );
        ensure!(
            self.schema == SEASON.stamp(),
            "Unsupported season schema {}",
            self.schema
        );
        ensure!(
            reverserally_engine::profiles::valid_id(&self.season_id),
            "Invalid season ID"
        );
        if let Some(name) = &self.name {
            ensure!(
                valid_name(name),
                "A season name needs 1 to {NAME_LIMIT} characters without surrounding spaces"
            );
        }
        if let Some(choices) = self.race_setup {
            choices
                .validate()
                .context("Invalid season race setup choices")?;
        }
        if let Some(entries) = &self.entries {
            ensure!(
                entries.len() == self.driver_ids.len(),
                "Season driver entries do not match its drivers"
            );
            for entry in entries {
                entry.validate()?;
            }
        }
        let mut profile_ids = std::collections::HashSet::new();
        for id in &self.driver_ids {
            ensure!(
                reverserally_engine::profiles::valid_id(id) && profile_ids.insert(id),
                "Invalid or duplicate season profile ID"
            );
        }
        ensure!(
            !self.races.is_empty() && self.races.iter().all(|race| race.track.is_absolute()),
            "A session requires absolute track paths"
        );
        // Structural maximum; selected track capacities are checked at setup/launch.
        ensure!(
            (1..=reverserally_engine::physics::world::driver_limit(
                self.extended_starting_grid || self.rally.enabled,
                8
            ))
                .contains(&self.driver_ids.len()),
            "Invalid season roster"
        );
        self.default_rules.validate()?;
        for rules in self.races.iter().filter_map(|race| race.rules.as_ref()) {
            rules.validate()?;
        }
        ensure!(
            self.ai_skill_assignments.len() == self.round_count(),
            "AI assignment count differs from tracks"
        );
        for assignment in self.ai_skill_assignments.iter().flatten() {
            assignment.validate()?;
            ensure!(
                assignment
                    .drivers
                    .iter()
                    .map(|d| &d.id)
                    .eq(self.driver_ids.iter()),
                "Season AI assignment identities differ"
            );
        }
        self.points.validate()?;
        self.consumables.validate()?;
        ensure!(
            self.qualifying_results.len() == self.round_count(),
            "Qualifying result count does not match tracks"
        );
        for (round, result) in self.qualifying_results.iter().enumerate() {
            if let Some(result) = result {
                ensure!(
                    self.rules(round).qualifying.enabled()
                        && result.best_laps.len() == self.driver_ids.len()
                        && (result.dnf.is_empty() || result.dnf.len() == self.driver_ids.len())
                        && result.best_laps.iter().flatten().all(|&t| t > 0)
                        && self.next_race().is_none_or(|next| round <= next),
                    "Invalid saved qualifying result"
                );
            }
        }
        ensure!(
            self.results.len() == self.round_count(),
            "Season result count does not match its tracks"
        );
        let mut unfinished = false;
        for (round, result) in self.results.iter().enumerate() {
            let rules = self.rules(round);
            let Some(result) = result else {
                unfinished = true;
                continue;
            };
            ensure!(!unfinished, "Completed races must precede unfinished races");
            ensure!(
                !self.needs_qualifying(round),
                "Completed race is missing its qualifying result"
            );
            let n = self.driver_ids.len();
            let mut order = result.finish_order.clone();
            order.sort_unstable();
            ensure!(
                result.drivers.len() == n
                    && (!order.is_empty() || result.session_ended)
                    && order.iter().all(|&i| i < n)
                    && order.windows(2).all(|pair| pair[0] != pair[1]),
                "Invalid season finish order"
            );
            let eligible = |d: &DriverResult| {
                d.lap_ticks
                    .iter()
                    .copied()
                    .enumerate()
                    .skip(usize::from(self.rules(round).reverse_track))
                    .filter(|(lap, _)| !d.penalised(*lap))
                    .map(|(_, ticks)| ticks)
                    .min()
            };
            let fastest = result
                .finish_order
                .iter()
                .filter_map(|&i| eligible(&result.drivers[i]))
                .min();
            let expected_laps = if let Some(km) = rules.kilometers {
                reverserally_engine::assets::track::kilometer_laps(
                    km,
                    result
                        .lap_meters
                        .context("Missing season track lap length")?,
                )?
            } else {
                ensure!(
                    result.lap_meters.is_none(),
                    "Unexpected season track lap length"
                );
                rules.laps
            };
            let timed_target = rules.minutes.map(|minutes| {
                let expiry = u64::from(minutes) * 6000;
                result
                    .drivers
                    .iter()
                    .map(|driver| {
                        let mut elapsed = 0u64;
                        driver
                            .lap_ticks
                            .iter()
                            .take_while(|&&ticks| {
                                elapsed = elapsed.saturating_add(ticks);
                                elapsed < expiry
                            })
                            .count()
                    })
                    .max()
                    .unwrap_or(0)
                    + 2
            });
            let full_distance = timed_target.unwrap_or(expected_laps as usize);
            if let Some(&winner) = result.finish_order.first() {
                ensure!(
                    result.drivers[winner].lap_ticks.len() == full_distance,
                    "Invalid season winner lap count"
                );
            }
            // Time penalties can classify the first car to take the flag lower.
            let flag = result
                .finish_order
                .iter()
                .map(|&i| &result.drivers[i])
                .filter(|d| d.lap_ticks.len() == full_distance)
                .map(|d| d.elapsed_ticks)
                .min();
            for (i, d) in result.drivers.iter().enumerate() {
                // A finisher's penalties fall on completed laps; a DNF can
                // also have one on the lap it was driving.
                let last = d.lap_ticks.len() + usize::from(!result.finish_order.contains(&i));
                ensure!(
                    d.penalty_laps.is_sorted()
                        && d.penalty_laps.iter().all(|&lap| (1..=last).contains(&lap)),
                    "Invalid season time penalties"
                );
            }
            let led_total: u64 = result.drivers.iter().map(|d| u64::from(d.laps_led)).sum();
            let completed_laps = result
                .drivers
                .iter()
                .map(|d| d.lap_ticks.len() as u64)
                .max()
                .unwrap_or(0);
            ensure!(
                led_total
                    == if self.rally.enabled {
                        0
                    } else {
                        completed_laps
                    },
                "Season leading-lap counts do not match completed laps"
            );
            let maximum_led = result.drivers.iter().map(|d| d.laps_led).max().unwrap_or(0);
            let most_led =
                result.finish_order.iter().copied().find(|&driver| {
                    maximum_led > 0 && result.drivers[driver].laps_led == maximum_led
                });
            for (driver, d) in result.drivers.iter().enumerate() {
                let finished = result.finish_order.contains(&driver);
                ensure!(
                    !self.rally.enabled || !finished || d.lap_ticks.len() == expected_laps as usize,
                    "Rally finisher did not complete the stage"
                );
                ensure!(
                    !d.retired || (!finished && self.consumables.terminal_damage),
                    "Season retirement without terminal damage"
                );
                if d.retired {
                    // Terminal damage stops a car at any moment before the deadline.
                    let deadline = if self.rally.enabled {
                        Some(u64::from(expected_laps) * crate::race::RALLY_LAP_LIMIT_TICKS)
                    } else {
                        flag.map(|flag| flag.saturating_add(crate::race::FINISH_TIMEOUT_TICKS))
                    };
                    ensure!(
                        deadline.is_none_or(|deadline| d.elapsed_ticks <= deadline)
                            && d.lap_ticks.len() < timed_target.unwrap_or(expected_laps as usize),
                        "Invalid season retirement time or lap count"
                    );
                } else if !finished {
                    let valid_deadline = if self.rally.enabled {
                        result.session_ended
                            || d.elapsed_ticks
                                == u64::from(expected_laps) * crate::race::RALLY_LAP_LIMIT_TICKS
                    } else {
                        flag.is_none_or(|flag| {
                            d.elapsed_ticks.checked_sub(flag).is_some_and(|elapsed| {
                                if result.session_ended {
                                    elapsed <= crate::race::FINISH_TIMEOUT_TICKS
                                } else {
                                    elapsed == crate::race::FINISH_TIMEOUT_TICKS
                                }
                            })
                        })
                    };
                    ensure!(
                        valid_deadline
                            && d.lap_ticks.len() < timed_target.unwrap_or(expected_laps as usize),
                        "Invalid season DNF deadline or lap count"
                    );
                }
                ensure!(
                    d.lap_ticks.iter().all(|&ticks| ticks > 0)
                        && d.lap_ticks
                            .iter()
                            .try_fold(0u64, |sum, &ticks| sum.checked_add(ticks))
                            .is_some_and(|sum| sum <= d.elapsed_ticks),
                    "Invalid season lap times"
                );
                ensure!(
                    d.laps_led as usize <= d.lap_ticks.len()
                        && (!self.rally.enabled || d.laps_led == 0),
                    "Invalid season leading-lap evidence"
                );
                let position = result.finish_order.iter().position(|&i| i == driver);
                let bonus = if !self.rally.enabled
                    && finished
                    && fastest.is_some()
                    && eligible(d) == fastest
                {
                    self.points.fastest_lap
                } else {
                    0
                };
                ensure!(
                    d.points
                        == if self.rally.enabled {
                            0
                        } else {
                            position
                                .and_then(|position| self.points.positions.get(position))
                                .copied()
                                .unwrap_or(0)
                                + bonus
                                + self.points.lead_lap * u32::from(finished && d.laps_led > 0)
                                + self.points.most_laps_led * u32::from(most_led == Some(driver))
                                + self.points.pole
                                    * u32::from(finished && self.pole(round) == Some(driver))
                        },
                    "Season points do not match its scoring rules"
                );
            }
        }
        if self.rally.enabled {
            for driver in 0..self.driver_ids.len() {
                ensure!(
                    self.results
                        .iter()
                        .flatten()
                        .try_fold(0u64, |total, result| {
                            total.checked_add(result.drivers[driver].penalised_ticks())
                        })
                        .is_some(),
                    "Season stage time total overflow"
                );
            }
        }
        Ok(())
    }

    pub fn read(path: &Path) -> Result<Self> {
        Self::decode(SEASON.read(&read_bounded(path, MAX_BYTES)?)?)
    }

    /// Decode an upgraded season document.
    pub fn decode(document: serde_json::Value) -> Result<Self> {
        let saved: Self = serde_json::from_value(document)?;
        saved.validate()?;
        Ok(saved)
    }

    pub fn resolve_profiles(
        &self,
        directory: &Path,
        recovery_enabled: bool,
    ) -> Result<Vec<reverserally_engine::profiles::Driver>> {
        self.validate()?;
        let mut drivers = self
            .driver_ids
            .iter()
            .map(|id| {
                reverserally_engine::profiles::read_one(&directory.join(format!("{id}.json")))
                    .with_context(|| format!("Cannot load season driver profile {id}"))
            })
            .collect::<Result<Vec<_>>>()?;
        for (driver, entry) in drivers.iter_mut().zip(self.entries.iter().flatten()) {
            ensure!(
                entry.car.is_file(),
                "Missing season car {} for {}",
                entry.car.display(),
                driver.name
            );
            entry.apply(driver);
        }
        reverserally_engine::profiles::validate_human_keys(&drivers, recovery_enabled)?;
        Ok(drivers)
    }

    /// The name from season setup, or the start date for a series and for
    /// seasons saved before names existed.
    pub fn title(&self, path: &Path) -> String {
        self.name.clone().unwrap_or_else(|| {
            started(path).map_or_else(
                || {
                    path.file_stem()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .into()
                },
                |date| format!("Season {date}"),
            )
        })
    }

    /// The rules `round` races: its own, or All rounds.
    pub fn rules(&self, round: usize) -> RoundRules {
        self.races[round].rules.unwrap_or(self.default_rules)
    }

    pub fn track(&self, round: usize) -> &Path {
        &self.races[round].track
    }

    pub fn round_count(&self) -> usize {
        self.races.len()
    }

    pub fn next_race(&self) -> Option<usize> {
        self.results.iter().position(Option::is_none)
    }

    /// A fresh AI allocation for `round` carrying each AI's driver form for
    /// the round's next session.
    pub fn assignment(
        &self,
        round: usize,
        roster: &[reverserally_engine::session::Driver],
        game: &reverserally_engine::settings::Game,
    ) -> Result<reverserally_engine::ai_skills::Assignment> {
        use reverserally_engine::settings::DriverForm;
        let mut assignment = reverserally_engine::ai_skills::Assignment::fresh(roster, game)?;
        match self.driver_form {
            DriverForm::Off => {}
            DriverForm::Results => assignment.set_form(&self.form(round))?,
            DriverForm::Random => {
                assignment.set_form(&assignment.random_form(self.needs_qualifying(round)))?
            }
        }
        Ok(assignment)
    }

    /// The round's captured AI allocation for its qualifying or race. Random
    /// form draws each session's own form from the allocation's seed; the
    /// other choices race both sessions with the form the round captured.
    pub fn session_assignment(
        &self,
        round: usize,
        qualifying: bool,
    ) -> Result<Option<reverserally_engine::ai_skills::Assignment>> {
        let Some(mut assignment) = self.ai_skill_assignments[round].clone() else {
            return Ok(None);
        };
        if self.driver_form == reverserally_engine::settings::DriverForm::Random {
            assignment.set_form(&assignment.random_form(qualifying))?;
        }
        Ok(Some(assignment))
    }

    /// Each driver's form for `round`, from the results of the rounds before
    /// it, in roster order; all zero unless form follows results. AI are
    /// ranked among the round's AI only, so the field's form adds up to
    /// about zero.
    pub fn form(&self, round: usize) -> Vec<i16> {
        let mut form = vec![0; self.driver_ids.len()];
        if self.driver_form != reverserally_engine::settings::DriverForm::Results {
            return form;
        }
        for (result, assignment) in self
            .results
            .iter()
            .zip(&self.ai_skill_assignments)
            .take(round)
        {
            let Some(result) = result else {
                break;
            };
            let ai = |driver: usize| {
                assignment
                    .as_ref()
                    .is_some_and(|a| a.drivers[driver].resolved_skill.is_some())
            };
            let classified: Vec<_> = result
                .classified()
                .into_iter()
                .filter(|&driver| ai(driver))
                .collect();
            form = reverserally_engine::ai_skills::form::next(&form, &classified);
        }
        form
    }

    /// Incomplete stages sort after completed stages; elapsed time breaks ties.
    pub fn stage_total(&self, driver: usize, rounds: usize) -> (usize, u64) {
        self.results
            .iter()
            .take(rounds)
            .flatten()
            .fold((0, 0), |(dnfs, ticks), result| {
                (
                    dnfs + usize::from(!result.finish_order.contains(&driver)),
                    ticks
                        .checked_add(result.drivers[driver].penalised_ticks())
                        .expect("validated stage totals"),
                )
            })
    }

    pub fn standing_key(&self, driver: usize, rounds: usize) -> (usize, u64, i64) {
        if self.rally.enabled {
            let (dnfs, ticks) = self.stage_total(driver, rounds);
            (dnfs, ticks, 0)
        } else {
            (
                0,
                0,
                -self
                    .results
                    .iter()
                    .take(rounds)
                    .flatten()
                    .map(|r| i64::from(r.drivers[driver].points))
                    .sum::<i64>(),
            )
        }
    }

    /// Roster indices in grid order; permanent driver/result indices never change.
    pub fn starting_grid(&self, round: usize) -> Vec<usize> {
        let mut order = self.fallback_grid(round);
        if let Some(result) = self.qualifying_results.get(round).and_then(Option::as_ref) {
            order.sort_by_key(|&i| result.best_laps[i].unwrap_or(u64::MAX));
        }
        order
    }

    /// The race's first grid slot when qualifying gave that driver a valid
    /// lap: the fastest qualifier, with ties in fallback grid order. Rounds
    /// without a qualifying result have no pole.
    pub fn pole(&self, round: usize) -> Option<usize> {
        let result = self.qualifying_results.get(round)?.as_ref()?;
        let first = *self.starting_grid(round).first()?;
        result.best_laps.get(first)?.map(|_| first)
    }

    fn fallback_grid(&self, round: usize) -> Vec<usize> {
        use reverserally_engine::settings::StartingOrder;
        let mut order: Vec<_> = (0..self.driver_ids.len()).collect();
        if round == 0 && !self.rules(round).qualifying.enabled() {
            return order;
        }
        let totals: Vec<_> = order.iter().map(|&i| self.standing_key(i, round)).collect();
        match self.starting_order {
            StartingOrder::Points => order.sort_by_key(|&i| totals[i]),
            StartingOrder::PointsReversed => order.sort_by_key(|&i| std::cmp::Reverse(totals[i])),
            // Independent of the physics RNG; replaying/loading a round keeps its grid.
            StartingOrder::Random => order.sort_by_cached_key(|&i| {
                reverserally_engine::assets::sha256(
                    format!("{}:{round}:{}", self.season_id, self.driver_ids[i]).as_bytes(),
                )
            }),
        }
        order
    }
    pub fn needs_qualifying(&self, round: usize) -> bool {
        self.rules(round).qualifying.enabled()
            && self
                .qualifying_results
                .get(round)
                .is_none_or(Option::is_none)
    }

    pub fn profile_result(
        &self,
        roster: &[reverserally_engine::session::Driver],
    ) -> Option<reverserally_engine::profile_stats::RaceResult> {
        use reverserally_engine::profile_stats::{Award, RaceResult};
        if self.round_count() < 2 || self.next_race().is_some() {
            return None;
        }
        let id = &self.season_id;
        let totals: Vec<_> = (0..self.driver_ids.len())
            .map(|i| self.standing_key(i, self.results.len()))
            .collect();
        let awards: Vec<_> = self
            .driver_ids
            .iter()
            .enumerate()
            .filter_map(|(i, id)| {
                let entry = roster.get(i)?;
                if entry.profile_id.as_deref() != Some(id.as_str()) {
                    return None;
                }
                Some(Award {
                    profile_id: id.clone(),
                    epoch: entry.statistics_epoch?,
                    position: 1 + totals.iter().filter(|&&key| key < totals[i]).count(),
                    fastest_lap: false,
                    pole: false,
                    points: 0,
                })
            })
            .collect();
        (!awards.is_empty()).then(|| RaceResult {
            race_id: id.clone(),
            awards,
            season: true,
        })
    }

    pub fn write(&self, path: &Path, create: bool) -> Result<()> {
        self.validate()?;
        let parent = path.parent().context("Season path has no directory")?;
        fs::create_dir_all(parent)?;
        let permissions = if create {
            None
        } else {
            let permissions = fs::metadata(path)?.permissions();
            ensure!(!permissions.readonly(), "Season file is read-only");
            Some(permissions)
        };
        let temp = parent.join(format!(
            ".season-{}-{}.tmp",
            std::process::id(),
            crate::menu_shared::stamp()
        ));
        let result = (|| -> Result<()> {
            let mut file = fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&temp)
                .context("Create staged season file")?;
            file.write_all(&serde_json::to_vec_pretty(self)?)
                .context("Write staged season file")?;
            file.write_all(b"\n").context("Write season newline")?;
            file.sync_all().context("Flush staged season file")?;
            drop(file);
            if let Some(permissions) = permissions {
                fs::set_permissions(&temp, permissions).context("Preserve season permissions")?;
            }
            if create {
                reverserally_engine::file_publish::create(&temp, path)
                    .context("Publish new season file")?;
            } else {
                reverserally_engine::file_publish::replace(&temp, path)
                    .context("Replace saved season file")?;
            }
            Ok(())
        })();
        // Publication moved or linked the stage; drop any leftover. `result`
        // carries the error.
        let _ = fs::remove_file(temp);
        result.with_context(|| format!("Cannot save season {}", path.display()))
    }
}

/// The UTC start date in a `season-<nanoseconds>.json` file name, as
/// "21 Nov 2026".
pub fn started(path: &Path) -> Option<String> {
    let nanos: u128 = path
        .file_stem()?
        .to_str()?
        .strip_prefix("season-")?
        .parse()
        .ok()?;
    let days = i64::try_from(nanos / 86_400_000_000_000).ok()?;
    // Days since 1970-01-01 to a proleptic Gregorian date (Howard Hinnant).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    const MONTHS: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    Some(format!("{day} {} {year}", MONTHS[month as usize - 1]))
}

/// Season views and edits for tests written against every round's rules.
impl SavedSeason {
    pub fn all_rules(&self) -> Vec<RoundRules> {
        (0..self.round_count())
            .map(|round| self.rules(round))
            .collect()
    }

    pub fn tracks(&self) -> Vec<PathBuf> {
        self.races.iter().map(|race| race.track.clone()).collect()
    }

    pub fn set_tracks(&mut self, tracks: impl IntoIterator<Item = PathBuf>) {
        for (race, track) in self.races.iter_mut().zip(tracks) {
            race.track = track;
        }
    }

    /// One round's rules to edit, giving it its own.
    pub fn rules_mut(&mut self, round: usize) -> &mut RoundRules {
        let defaults = self.default_rules;
        self.races[round].rules.get_or_insert(defaults)
    }

    /// All rounds and every round's own rules, to edit every round at once.
    pub fn each_rules_mut(&mut self) -> impl Iterator<Item = &mut RoundRules> {
        std::iter::once(&mut self.default_rules)
            .chain(self.races.iter_mut().filter_map(|race| race.rules.as_mut()))
    }
}

pub struct Save {
    pub path: PathBuf,
    pub config: SavedSeason,
}

impl Save {
    pub fn update(&mut self, config: SavedSeason) -> Result<()> {
        let config = self.reconcile(config)?;
        let parent = self.path.parent().context("Season path has no directory")?;
        let archived = parent.file_name().is_some_and(|name| name == "finished");
        let complete = config.next_race().is_none();
        if config.round_count() == 1 || complete == archived {
            config.write(&self.path, false)?;
        } else {
            let directory = if complete {
                parent.join("finished")
            } else {
                parent
                    .parent()
                    .context("Archived season has no active directory")?
                    .to_path_buf()
            };
            let destination = directory.join(
                self.path
                    .file_name()
                    .context("Season path has no filename")?,
            );
            let permissions = fs::metadata(&self.path)?.permissions();
            ensure!(!permissions.readonly(), "Season file is read-only");
            // Publish the updated results without replacing another season. Keep
            // the original save until its replacement is durable and ready.
            config.write(&destination, true)?;
            let moved = fs::set_permissions(&destination, permissions)
                .and_then(|()| fs::remove_file(&self.path));
            if let Err(error) = moved {
                fs::remove_file(&destination).context("Remove staged season relocation")?;
                return Err(error)
                    .with_context(|| format!("Cannot move season to {}", destination.display()));
            }
            self.path = destination;
        }
        self.config = config;
        Ok(())
    }

    /// Keep what add-ons wrote to the file since the game last read or saved
    /// it. The game's own change wins a field both changed. A file that no
    /// longer merges into the same valid season is kept beside the save as
    /// `<name>.json.conflict-<stamp>` before the game's version replaces it.
    fn reconcile(&self, config: SavedSeason) -> Result<SavedSeason> {
        let Ok(bytes) = read_bounded(&self.path, MAX_BYTES) else {
            return Ok(config);
        };
        let written = |season: &SavedSeason| -> Result<serde_json::Value> {
            Ok(serde_json::from_slice(&serde_json::to_vec(season)?)?)
        };
        let base = written(&self.config)?;
        let theirs = SEASON.read(&bytes).ok();
        if theirs.as_ref() == Some(&base) {
            return Ok(config);
        }
        let ours = written(&config)?;
        let merged = theirs
            .map(|theirs| merge(&base, &ours, &theirs))
            .and_then(|merged| SavedSeason::decode(merged).ok())
            .filter(|merged| {
                merged.season_id == config.season_id
                    && merged.driver_ids == config.driver_ids
                    && merged.round_count() == config.round_count()
            });
        if let Some(merged) = merged {
            return Ok(merged);
        }
        let kept = self
            .path
            .with_extension(format!("json.conflict-{}", crate::menu_shared::stamp()));
        fs::write(&kept, &bytes)
            .with_context(|| format!("Cannot keep the changed season as {}", kept.display()))?;
        eprintln!(
            "Season {} changed outside the game and no longer merges; kept that version as {}",
            self.path.display(),
            kept.display()
        );
        Ok(config)
    }
}

/// A three-way merge of JSON documents: what changed from `base` in `ours`
/// wins, and what changed only in `theirs` survives. Objects merge by key
/// and equal-length lists by position; anything else both changed is ours.
fn merge(
    base: &serde_json::Value,
    ours: &serde_json::Value,
    theirs: &serde_json::Value,
) -> serde_json::Value {
    use serde_json::Value;
    if ours == base {
        return theirs.clone();
    }
    if theirs == base || theirs == ours {
        return ours.clone();
    }
    match (base, ours, theirs) {
        (Value::Object(base), Value::Object(ours), Value::Object(theirs)) => {
            let mut merged = serde_json::Map::new();
            for key in ours.keys().chain(theirs.keys()) {
                if merged.contains_key(key) {
                    continue;
                }
                let value = match (base.get(key), ours.get(key), theirs.get(key)) {
                    (base, Some(ours), Some(theirs)) => {
                        Some(merge(base.unwrap_or(&Value::Null), ours, theirs))
                    }
                    // Kept only on the side that changed it.
                    (Some(base), Some(value), None) | (Some(base), None, Some(value)) => {
                        (value != base).then(|| value.clone())
                    }
                    (None, Some(value), None) | (None, None, Some(value)) => Some(value.clone()),
                    (_, None, None) => None,
                };
                if let Some(value) = value {
                    merged.insert(key.clone(), value);
                }
            }
            Value::Object(merged)
        }
        (Value::Array(base), Value::Array(ours), Value::Array(theirs))
            if base.len() == ours.len() && ours.len() == theirs.len() =>
        {
            Value::Array(
                base.iter()
                    .zip(ours)
                    .zip(theirs)
                    .map(|((base, ours), theirs)| merge(base, ours, theirs))
                    .collect(),
            )
        }
        _ => ours.clone(),
    }
}

/// The stored season, upgraded but not validated, for tests that
/// replace its roster and results.
pub fn stored_fixture() -> SavedSeason {
    let document = SEASON
        .upgrade(
            serde_json::from_str(include_str!(concat!(
                env!("GAME_ROOT"),
                "/tests/fixtures/data-0.5.2/seasons/season-1795243895745451439.json"
            )))
            .unwrap(),
        )
        .unwrap();
    serde_json::from_value(document).unwrap()
}

#[cfg(test)]
mod tests {
    use super::*;
    use reverserally_engine::{
        ai_skills::Assignment,
        session::{Driver, metadata::Controller},
    };

    /// One human and three AI.
    fn roster() -> Vec<Driver> {
        ["a", "b", "c", "d"]
            .into_iter()
            .enumerate()
            .map(|(i, id)| Driver {
                profile_id: Some(id.into()),
                controller: if i == 0 {
                    Controller::Human
                } else {
                    Controller::Ai
                },
                skill: (i > 0).then_some(80),
                pace: 5,
                ..Default::default()
            })
            .collect()
    }

    fn result(finish_order: Vec<usize>, laps: [usize; 4]) -> RoundResult {
        RoundResult {
            session_ended: false,
            finish_order,
            lap_meters: None,
            drivers: laps
                .into_iter()
                .map(|laps| DriverResult {
                    laps_led: 0,
                    points: 0,
                    elapsed_ticks: 1_000,
                    lap_ticks: vec![100; laps],
                    penalty_laps: Vec::new(),
                    retired: false,
                })
                .collect(),
        }
    }

    /// The stored season, recast as four drivers over three rounds.
    fn season() -> SavedSeason {
        let mut season = stored_fixture();
        assert_eq!(
            season.driver_form,
            reverserally_engine::settings::DriverForm::Off,
            "0.5.2 seasons have no driver form"
        );
        let game = reverserally_engine::settings::Game::default();
        season.driver_ids = ["a", "b", "c", "d"].map(String::from).to_vec();
        season.ai_skill_assignments = (0..3)
            .map(|round| Some(Assignment::new(&roster(), &game, round).unwrap()))
            .collect();
        season.results = vec![
            // The AI in 3rd retires without a lap; the human finishes 2nd.
            Some(result(vec![3, 0, 1], [3, 3, 0, 3])),
            Some(result(vec![1, 2, 3, 0], [3; 4])),
            None,
        ];
        season
    }

    #[test]
    fn saves_keep_addon_changes_made_while_the_season_is_open() {
        use serde_json::{Value, json};
        let dir = std::env::temp_dir().join(format!(
            "rr-season-merge-{}",
            reverserally_engine::profiles::new_id()
        ));
        let path = dir.join("season-1.json");
        let mut config = season();
        for race in &mut config.races {
            race.track = dir.join(&race.track);
        }
        // Round one has started; the game saves each later round's AI as it starts.
        let started = config.ai_skill_assignments.clone();
        config.ai_skill_assignments[1..].fill(None);
        config.results.fill(None);
        config.write(&path, true).unwrap();
        let mut save = Save {
            path: path.clone(),
            config,
        };
        let edit = |change: &dyn Fn(&mut Value)| {
            let mut document: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
            change(&mut document);
            fs::write(&path, serde_json::to_vec_pretty(&document).unwrap()).unwrap();
        };
        edit(&|document| {
            // JavaScript reads the seed exactly.
            assert!(document["ai_skill_assignments"][0]["seed"].is_string());
            document["addons"] = json!({"season-centre": {"tier": 2}});
            document["no_scenery"] = json!(true);
            document["name"] = json!("Spring Cup");
        });
        let mut next = save.config.clone();
        next.ai_skill_assignments[1] = started[1].clone();
        next.name = Some("Game Cup".into());
        save.update(next.clone()).unwrap();
        let saved = SavedSeason::read(&path).unwrap();
        assert_eq!(saved.addons["season-centre"], json!({"tier": 2}));
        assert!(saved.no_scenery);
        assert_eq!(saved.ai_skill_assignments, next.ai_skill_assignments);
        // The game's own change wins a field both changed.
        assert_eq!(saved.name.as_deref(), Some("Game Cup"));
        assert_eq!(save.config.addons, saved.addons);
        // A file that is no longer the same season is kept aside.
        edit(&|document| document["season_id"] = json!("other"));
        let mut last = save.config.clone();
        last.ai_skill_assignments[2] = started[2].clone();
        save.update(last.clone()).unwrap();
        let saved = SavedSeason::read(&path).unwrap();
        assert_eq!(saved.season_id, last.season_id);
        assert_eq!(saved.ai_skill_assignments, started);
        let kept: Vec<_> = fs::read_dir(&dir)
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .filter(|path| path.to_string_lossy().contains(".json.conflict-"))
            .collect();
        assert_eq!(kept.len(), 1, "{kept:?}");
        let kept: Value = serde_json::from_slice(&fs::read(&kept[0]).unwrap()).unwrap();
        assert_eq!(kept["season_id"], "other");
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn merges_take_each_sides_own_changes_and_ours_where_both_changed() {
        use serde_json::json;
        let base = json!({"a": 1, "b": {"c": 1, "d": 1}, "list": [1, 2], "gone": 1});
        let ours = json!({"a": 2, "b": {"c": 2, "d": 1}, "list": [1, 3], "gone": 1});
        let theirs = json!({"a": 3, "b": {"c": 1, "d": 3}, "list": [4, 2, 5], "new": 1});
        assert_eq!(
            merge(&base, &ours, &theirs),
            json!({"a": 2, "b": {"c": 2, "d": 3}, "list": [1, 3], "new": 1})
        );
        assert_eq!(merge(&base, &base, &theirs), theirs);
        assert_eq!(merge(&base, &ours, &base), ours);
    }

    #[test]
    fn race_choices_keep_ai_difficulty_rewind_and_recovery() {
        let mut game = reverserally_engine::settings::Game {
            rewind: true,
            recovery: true,
            ai_skill_randomisation: 2,
            ai_consistency_override: Some(4),
            ..Default::default()
        };
        let choices = RaceChoices::capture(&game);
        choices.validate().unwrap();
        let mut later = reverserally_engine::settings::Game::default();
        choices.apply(&mut later);
        assert_eq!(RaceChoices::capture(&later), choices);
        assert!(later.rewind && later.recovery);
        game.rewind = false;
        assert_ne!(RaceChoices::capture(&game), choices);
    }

    #[test]
    fn entries_keep_cars_colours_and_ai_ratings_but_not_names_or_controls() {
        let mut season = season();
        assert_eq!(season.entries, None, "0.5.2 seasons follow profiles");
        let profiles = reverserally_engine::profiles::defaults().unwrap();
        let human = &profiles[0];
        let mut ai = profiles[1].clone();
        ai.car = "cars/a.car".into();
        let ai = &ai;
        let mut entry = Entry::capture(ai).unwrap();
        entry.primary_color = [1, 2, 3];
        entry.pace = 9;
        entry.skill = Some(150);
        // A renamed AI keeps its name and controls but races the season's
        // colours and ratings.
        let mut current = ai.clone();
        current.name = "Renamed".into();
        current.bindings = ["KeyI", "KeyK", "KeyJ", "KeyL"].map(str::to_owned);
        entry.apply(&mut current);
        assert_eq!(current.name, "Renamed");
        assert_eq!(current.bindings[0], "KeyI");
        assert_eq!((current.primary_color, current.pace), ([1, 2, 3], 9));
        assert_eq!(current.skill, Some(150));
        // A driver who became human keeps no AI skill.
        let mut taken_over = human.clone();
        taken_over.id.clone_from(&ai.id);
        entry.apply(&mut taken_over);
        assert_eq!(taken_over.skill, None);
        taken_over.validate().unwrap();
        // Entries match the roster, with absolute cars and valid ratings.
        season.entries = Some(vec![entry.clone(); 3]);
        let error = format!("{:#}", season.validate().unwrap_err());
        assert!(error.contains("entries do not match"), "{error}");
        entry.validate().unwrap();
        let mut relative = entry.clone();
        relative.car = "cars/a.car".into();
        assert!(relative.validate().is_err());
        entry.pace = 0;
        assert!(entry.validate().is_err());
    }

    #[test]
    fn unnamed_seasons_show_their_start_date_and_names_are_bounded() {
        let mut season = season();
        assert_eq!(season.name, None, "0.5.2 seasons have no name");
        let path = Path::new("seasons/season-1795243895745451439.json");
        assert_eq!(started(path).as_deref(), Some("21 Nov 2026"));
        assert_eq!(
            started(Path::new("season-0.json")).as_deref(),
            Some("1 Jan 1970")
        );
        assert_eq!(started(Path::new("my season.json")), None);
        assert_eq!(season.title(path), "Season 21 Nov 2026");
        assert_eq!(season.title(Path::new("renamed.json")), "renamed");
        season.name = Some("Spring Cup".into());
        assert_eq!(season.title(path), "Spring Cup");
        for name in [
            "",
            " Cup",
            "Cup ",
            &"x".repeat(NAME_LIMIT + 1),
            "a
b",
        ] {
            assert!(!valid_name(name), "{name:?}");
        }
        assert!(valid_name(&"x".repeat(NAME_LIMIT)));
    }

    #[test]
    fn driver_form_ranks_ai_among_ai_and_fades_round_by_round() {
        let mut season = season();
        assert_eq!(season.form(2), [0; 4]);
        season.driver_form = reverserally_engine::settings::DriverForm::Results;
        assert_eq!(season.form(0), [0; 4]);
        // Three AI: the winner gains what the retired AI loses.
        assert_eq!(season.form(1), [0, 0, -80, 80]);
        assert_eq!(season.form(2), [0, 80, -40, -40]);
        // An unfinished round adds nothing.
        assert_eq!(season.form(3), season.form(2));

        let game = reverserally_engine::settings::Game {
            ai_dynamic_baseline_mode: reverserally_engine::ai_skills::BaselineMode::Manual,
            ..Default::default()
        };
        let plain = season.form(2);
        let assignment = season.assignment(2, &roster(), &game).unwrap();
        assert_eq!(
            assignment
                .drivers
                .iter()
                .map(|d| d.form)
                .collect::<Vec<_>>(),
            plain
        );
        assert!(assignment.drivers[1].form_skill > 0 && assignment.drivers[2].form_skill < 0);
        // Both sessions of a round race the form it captured.
        season.ai_skill_assignments[2] = Some(assignment.clone());
        for qualifying in [true, false] {
            assert_eq!(
                season.session_assignment(2, qualifying).unwrap(),
                Some(assignment.clone())
            );
        }
        season.driver_form = reverserally_engine::settings::DriverForm::Off;
        let assignment = season.assignment(2, &roster(), &game).unwrap();
        assert!(assignment.drivers.iter().all(|d| d.form == 0));
    }

    #[test]
    fn random_driver_form_draws_for_each_session_from_the_round_seed() {
        use reverserally_engine::settings::DriverForm;
        let mut season = season();
        season.driver_form = DriverForm::Random;
        assert_eq!(season.form(2), [0; 4], "results do not count");
        let game = reverserally_engine::settings::Game {
            ai_dynamic_baseline_mode: reverserally_engine::ai_skills::BaselineMode::Manual,
            ..Default::default()
        };
        let forms = |assignment: &reverserally_engine::ai_skills::Assignment| -> Vec<i16> {
            assignment.drivers.iter().map(|d| d.form).collect()
        };
        let mut seen = std::collections::HashSet::new();
        for _ in 0..20 {
            let captured = season.assignment(2, &roster(), &game).unwrap();
            assert_eq!(
                forms(&captured),
                captured.random_form(season.needs_qualifying(2)),
                "the round's first session races its own draw"
            );
            assert!(captured.drivers[0].form == 0, "humans keep none");
            season.ai_skill_assignments[2] = Some(captured.clone());
            let qualifying = season.session_assignment(2, true).unwrap().unwrap();
            let race = season.session_assignment(2, false).unwrap().unwrap();
            assert_eq!(forms(&qualifying), captured.random_form(true));
            assert_eq!(forms(&race), captured.random_form(false));
            assert_eq!(qualifying.seed, captured.seed);
            assert!(race.validate().is_ok());
            // Repeats and reloads read the same draw again.
            assert_eq!(season.session_assignment(2, false).unwrap().unwrap(), race);
            seen.insert(forms(&race));
        }
        assert!(seen.len() > 1, "each round draws anew");
        season.ai_skill_assignments[2] = None;
        assert_eq!(season.session_assignment(2, false).unwrap(), None);
    }

    #[test]
    fn unfinished_drivers_rank_by_laps_then_time() {
        let mut round = result(vec![2], [3, 1, 3, 2]);
        round.drivers[3].elapsed_ticks = 1_800;
        round.drivers[0].elapsed_ticks = 1_500;
        round.drivers[0].lap_ticks = vec![100; 2];
        assert_eq!(round.classified(), [2, 0, 3, 1]);
        round.drivers[0].penalty_laps = vec![1];
        // A time penalty counts like elapsed time.
        assert_eq!(round.classified(), [2, 3, 0, 1]);
    }
}
