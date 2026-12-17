//! Shared menu and season resources and small utilities used across core and presentation crates.
use crate::Args;
use anyhow::Result;
use bevy::{
    prelude::*,
    winit::{UpdateMode, WinitSettings},
};
use std::{collections::VecDeque, path::PathBuf, time::Duration};

#[derive(Resource)]
pub struct Session(pub std::collections::HashSet<Entity>);

#[derive(Resource)]
pub struct ReturnToMenu;

#[derive(Resource)]
pub struct ReturnToHome;

#[derive(Resource)]
pub struct DrivingError(pub String);

#[derive(Resource)]
pub struct NextRace;

#[derive(Resource, Default)]
pub struct NextMultiplayerRace(pub Option<std::time::Instant>);

#[derive(Resource)]
pub struct Season {
    pub args: Args,
    pub tracks: VecDeque<PathBuf>,
    pub race: usize,
    pub points: Vec<u32>,
    pub round_points: Option<Vec<u32>>,
    pub saved: Option<crate::seasons::Save>,
    /// The race request this series races, which its result names.
    pub request: Option<String>,
}

impl Season {
    pub fn result_context(&self) -> serde_json::Value {
        serde_json::json!({"id":self.saved.as_ref().map(|s| &s.config.season_id),
            "round_number":self.race_number(),"round_count":self.total_races()})
    }
    pub fn result_request(&self) -> Option<&str> {
        self.request.as_deref()
    }
    pub fn result_round(&self) -> Option<(String, usize)> {
        self.saved
            .as_ref()
            .map(|s| (s.config.season_id.clone(), self.race_number()))
    }
    pub fn race_number(&self) -> usize {
        self.race
    }
    pub fn total_races(&self) -> usize {
        self.race + self.tracks.len()
    }
    pub fn championship(&self) -> bool {
        self.saved
            .as_ref()
            .is_none_or(|saved| saved.config.round_count() > 1)
    }
    pub fn saved_profile_result(
        &self,
        roster: &[reverserally_engine::session::Driver],
    ) -> Option<reverserally_engine::profile_stats::RaceResult> {
        if !self.championship() {
            return None;
        }
        self.saved.as_ref()?.config.profile_result(roster)
    }
    pub fn has_next_race(&self) -> bool {
        self.args.qualifying.is_some() || !self.tracks.is_empty()
    }
    pub fn qualifying(&self) -> bool {
        self.args.qualifying.is_some()
    }
    pub fn result_recorded(&self) -> bool {
        self.round_points.is_some()
    }
    /// Each driver's points from the rounds before this one.
    pub fn points_before(&self) -> &[u32] {
        &self.points
    }
    /// This round's points, once its result is recorded.
    pub fn round_points(&self) -> Option<&[u32]> {
        self.round_points.as_deref()
    }
    /// The saved season behind this one, with every recorded round.
    pub fn saved_config(&self) -> Option<&crate::seasons::SavedSeason> {
        self.saved.as_ref().map(|saved| &saved.config)
    }
    pub fn rally(&self) -> bool {
        self.args.preferences.game.rally.enabled
    }
    /// Each driver's driver form for the next round, once this round's
    /// result is recorded; None without the rule or a next round.
    pub fn next_form(&self) -> Option<Vec<i16>> {
        // Random form is drawn as each session starts, so it has no next.
        let saved = self.saved.as_ref().filter(|saved| {
            saved.config.driver_form == reverserally_engine::settings::DriverForm::Results
        })?;
        (self.result_recorded() && !self.tracks.is_empty() && !self.qualifying())
            .then(|| saved.config.form(self.race))
    }
    pub fn total_points(&self, driver: usize) -> u32 {
        self.points[driver]
            + self
                .round_points
                .as_ref()
                .map_or(0, |points| points[driver])
    }

    pub fn stage_total(&self, driver: usize) -> (usize, u64) {
        self.saved
            .as_ref()
            .map_or((0, 0), |saved| saved.config.stage_total(driver, self.race))
    }

    pub fn standing_key(&self, driver: usize) -> (usize, u64, i64) {
        if self.args.preferences.game.rally.enabled {
            let (dnfs, ticks) = self.stage_total(driver);
            (dnfs, ticks, 0)
        } else {
            (0, 0, -i64::from(self.total_points(driver)))
        }
    }

    pub fn record_result(&mut self, race: &crate::race::Session) -> Result<()> {
        if race.qualifying {
            if race.complete()
                && let Some(saved) = &mut self.saved
            {
                let mut config = saved.config.clone();
                let result = crate::seasons::QualifyingResult {
                    dnf: if race.racers.iter().any(|r| r.dnf) {
                        race.racers.iter().map(|r| r.dnf).collect()
                    } else {
                        Vec::new()
                    },
                    best_laps: race.racers.iter().map(|r| r.best_lap()).collect(),
                };
                if config.qualifying_results[self.race - 1].as_ref() != Some(&result) {
                    config.qualifying_results[self.race - 1] = Some(result);
                    saved.update(config)?;
                }
            }
            return Ok(());
        }
        if race.complete() {
            let pole = self
                .saved
                .as_ref()
                .and_then(|saved| saved.config.pole(self.race - 1));
            let result =
                crate::seasons::RoundResult::from_race(race, &self.args.preferences.points, pole);
            let round_points = result.drivers.iter().map(|driver| driver.points).collect();
            if let Some(saved) = &mut self.saved
                && saved.config.results[self.race - 1].as_ref() != Some(&result)
            {
                let mut config = saved.config.clone();
                config.results[self.race - 1] = Some(result);
                saved.update(config)?;
            }
            self.round_points = Some(round_points);
        }
        Ok(())
    }

    pub fn repeat_round(&mut self) -> Result<()> {
        if self.qualifying() {
            if let Some(saved) = &mut self.saved {
                let mut config = saved.config.clone();
                config.qualifying_results[self.race - 1] = None;
                saved.update(config)?;
            }
            return Ok(());
        }
        if let Some(saved) = &mut self.saved {
            let mut config = saved.config.clone();
            config.results[self.race - 1] = None;
            saved.update(config)?;
        }
        self.round_points = None;
        Ok(())
    }

    pub fn champions(&self) -> Vec<usize> {
        if !self.championship() || self.has_next_race() || self.round_points.is_none() {
            return Vec::new();
        }
        let best = (0..self.points.len())
            .map(|driver| self.standing_key(driver))
            .min();
        (0..self.points.len())
            .filter(|&driver| Some(self.standing_key(driver)) == best)
            .collect()
    }
}

pub fn idle_updates() -> WinitSettings {
    menu_updates(false)
}

pub fn menu_updates(preview_busy: bool) -> WinitSettings {
    #[cfg(not(target_arch = "wasm32"))]
    let eos_busy = reverserally_net::eos::needs_updates();
    #[cfg(target_arch = "wasm32")]
    let eos_busy = false;
    if preview_busy || eos_busy {
        return WinitSettings::continuous();
    }
    WinitSettings {
        focused_mode: UpdateMode::reactive(Duration::from_millis(100)),
        unfocused_mode: UpdateMode::reactive_low_power(Duration::from_millis(250)),
    }
}

pub fn stamp() -> u128 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos()
}

pub fn skill_roster(
    entries: &[serde_json::Value],
) -> Result<Vec<reverserally_engine::session::Driver>> {
    use reverserally_engine::session::metadata::Controller;
    entries
        .iter()
        .map(|entry| {
            let ai = entry["controller"] == "ai";
            Ok(reverserally_engine::session::Driver {
                controller: if ai {
                    Controller::Ai
                } else {
                    Controller::Human
                },
                skill: if ai {
                    Some(serde_json::from_value(entry["skill"].clone())?)
                } else {
                    None
                },
                pace: entry
                    .get("pace")
                    .map_or(Ok(5), |pace| serde_json::from_value(pace.clone()))?,
                profile_id: entry["profile_id"].as_str().map(str::to_owned),
                ..Default::default()
            })
        })
        .collect()
}
