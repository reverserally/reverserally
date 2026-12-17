//! Recoverable profile awards for completed races and seasons, independent of physics.
use crate::physics::world::MAX_DRIVERS;
use crate::profiles::{self, Driver};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::{collections::HashSet, fs, path::Path};

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Statistics {
    pub finishes: [u64; MAX_DRIVERS],
    pub season_finishes: [u64; MAX_DRIVERS],
    pub total_points: u64,
    pub awarded_seasons: Vec<SeasonAward>,
    pub fastest_laps: u64,
    /// Finished races started from pole. Profiles written before this
    /// counter read it as zero.
    #[serde(default)]
    pub pole_positions: u64,
    /// Awards from races started before a reset cannot restore cleared counters.
    pub epoch: u64,
    pub applied_races: Vec<String>,
}
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SeasonAward {
    pub id: String,
    pub position: usize,
}
impl Statistics {
    pub fn races(&self) -> u64 {
        self.finishes.iter().copied().fold(0, u64::saturating_add)
    }
    pub fn seasons(&self) -> u64 {
        self.season_finishes
            .iter()
            .copied()
            .fold(0, u64::saturating_add)
    }
    pub fn validate(&self) -> Result<()> {
        ensure!(
            self.finishes
                .iter()
                .try_fold(0_u64, |sum, value| sum.checked_add(*value))
                .is_some(),
            "Race counter overflow"
        );
        let mut ids = HashSet::new();
        ensure!(
            self.season_finishes
                .iter()
                .try_fold(0_u64, |sum, value| sum.checked_add(*value))
                .is_some(),
            "Season counter overflow"
        );
        let mut seasons = HashSet::new();
        ensure!(
            self.awarded_seasons
                .iter()
                .all(|s| profiles::valid_id(&s.id)
                    && seasons.insert(&s.id)
                    && (1..=MAX_DRIVERS).contains(&s.position)),
            "Invalid awarded season IDs"
        );
        ensure!(
            self.applied_races
                .iter()
                .all(|id| profiles::valid_id(id) && ids.insert(id)),
            "Invalid awarded race IDs"
        );
        Ok(())
    }
}
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Award {
    pub profile_id: String,
    pub epoch: u64,
    pub position: usize,
    pub fastest_lap: bool,
    /// The driver started this finished race from pole.
    pub pole: bool,
    pub points: u32,
}
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct RaceResult {
    pub race_id: String,
    pub awards: Vec<Award>,
    pub season: bool,
}
impl RaceResult {
    fn validate(&self) -> Result<()> {
        ensure!(profiles::valid_id(&self.race_id), "Invalid race ID");
        ensure!(
            (1..=MAX_DRIVERS).contains(&self.awards.len()),
            "Invalid awards roster"
        );
        let mut ids = HashSet::new();
        let mut places = HashSet::new();
        for a in &self.awards {
            ensure!(
                profiles::valid_id(&a.profile_id)
                    && ids.insert(&a.profile_id)
                    && (1..=MAX_DRIVERS).contains(&a.position)
                    && (self.season || places.insert(a.position))
                    && a.points <= 500
                    && (!self.season || (a.points == 0 && !a.fastest_lap && !a.pole)),
                "Invalid profile award"
            );
        }
        ensure!(
            self.awards.iter().filter(|a| a.pole).count() <= 1,
            "Invalid profile award"
        );
        Ok(())
    }
}

/// A result waiting under `.results/` to be applied, bound to the build that
/// finished the race: another build leaves it unchanged and reports it.
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Pending {
    build: String,
    result: RaceResult,
}

fn read_pending(path: &Path) -> Result<RaceResult> {
    let pending: Pending =
        serde_json::from_slice(&crate::assets::records::read_bounded(path, 65536)?)?;
    ensure!(
        pending.build == crate::release::IDENTITY,
        "Written by another ReverseRally build; this build leaves it unchanged"
    );
    Ok(pending.result)
}

/// Persist the complete result first; a partial multi-profile save can be resumed.
pub fn apply(directory: &Path, result: &RaceResult) -> Result<()> {
    result.validate()?;
    let pending = directory.join(".results");
    fs::create_dir_all(&pending)?;
    let path = pending.join(format!("{}.json", result.race_id));
    let bytes = serde_json::to_vec_pretty(&Pending {
        build: crate::release::IDENTITY.into(),
        result: result.clone(),
    })?;
    if path.exists() {
        let previous = read_pending(&path)?;
        ensure!(
            previous == *result || (previous.season && result.season),
            "Race result identity was reused"
        );
        if previous != *result {
            profiles::publish(&path, &bytes, false)?;
        }
    } else {
        profiles::publish(&path, &bytes, true)?;
    }
    let _lock = profiles::lock(directory)?;
    apply_locked(directory, result)?;
    match fs::remove_file(path) {
        Ok(()) => (),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => (),
        Err(e) => return Err(e).context("Remove applied result"),
    }
    Ok(())
}
fn apply_locked(directory: &Path, result: &RaceResult) -> Result<()> {
    result.validate()?;
    for award in &result.awards {
        let path = directory.join(format!("{}.json", award.profile_id));
        if !path.exists() {
            continue;
        } // Deleted drivers stay deleted.
        let mut driver = profiles::read_one(&path)?;
        if driver.statistics.epoch != award.epoch
            || (!result.season && driver.statistics.applied_races.contains(&result.race_id))
        {
            continue;
        }
        let stats = &mut driver.statistics;
        if result.season {
            if let Some(previous) = stats
                .awarded_seasons
                .iter_mut()
                .find(|s| s.id == result.race_id)
            {
                if previous.position == award.position {
                    continue;
                }
                stats.season_finishes[previous.position - 1] = stats.season_finishes
                    [previous.position - 1]
                    .checked_sub(1)
                    .context("Invalid season counter")?;
                previous.position = award.position;
            } else {
                stats.awarded_seasons.push(SeasonAward {
                    id: result.race_id.clone(),
                    position: award.position,
                });
            }
            stats.season_finishes[award.position - 1] = stats.season_finishes[award.position - 1]
                .checked_add(1)
                .context("Season counter overflow")?;
            profiles::save_unlocked(directory, &driver)?;
            continue;
        }
        stats.total_points = stats
            .total_points
            .checked_add(u64::from(award.points))
            .context("Points counter overflow")?;
        stats.finishes[award.position - 1] = stats.finishes[award.position - 1]
            .checked_add(1)
            .context("Race counter overflow")?;
        if award.fastest_lap {
            stats.fastest_laps = stats
                .fastest_laps
                .checked_add(1)
                .context("Fastest-lap counter overflow")?;
        }
        if award.pole {
            stats.pole_positions = stats
                .pole_positions
                .checked_add(1)
                .context("Pole-position counter overflow")?;
        }
        stats.applied_races.push(result.race_id.clone());
        profiles::save_unlocked(directory, &driver)?;
    }
    Ok(())
}
pub fn recover(directory: &Path) -> Result<Vec<String>> {
    let pending = directory.join(".results");
    if !pending.exists() {
        return Ok(Vec::new());
    }
    let _lock = profiles::lock(directory)?;
    let mut warnings = Vec::new();
    let mut paths: Vec<_> = fs::read_dir(pending)?
        .map(|e| e.map(|e| e.path()))
        .collect::<std::io::Result<_>>()?;
    paths.sort();
    for path in paths
        .into_iter()
        .filter(|p| p.extension().is_some_and(|e| e == "json"))
    {
        let result = (|| -> Result<()> {
            let result = read_pending(&path)?;
            ensure!(
                path.file_stem()
                    .is_some_and(|s| s == result.race_id.as_str()),
                "Result filename and ID differ"
            );
            apply_locked(directory, &result)?;
            fs::remove_file(&path)?;
            Ok(())
        })();
        if let Err(e) = result {
            warnings.push(format!("Pending result {}: {e:#}", path.display()));
        }
    }
    Ok(warnings)
}
pub fn reset(directory: &Path, id: &str) -> Result<Driver> {
    ensure!(profiles::valid_id(id), "Invalid profile ID");
    let _lock = profiles::lock(directory)?;
    let mut driver = profiles::read_one(&directory.join(format!("{id}.json")))?;
    driver.statistics.epoch = driver
        .statistics
        .epoch
        .checked_add(1)
        .context("Statistics reset counter overflow")?;
    driver.statistics.finishes = [0; MAX_DRIVERS];
    driver.statistics.fastest_laps = 0;
    driver.statistics.pole_positions = 0;
    driver.statistics.total_points = 0;
    driver.statistics.season_finishes = [0; MAX_DRIVERS];
    driver.statistics.awarded_seasons.clear();
    profiles::save_unlocked(directory, &driver)?;
    Ok(driver)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn place_statistics_require_twenty_four_counters() {
        let stats = Statistics {
            finishes: [2; MAX_DRIVERS],
            season_finishes: [3; MAX_DRIVERS],
            ..Statistics::default()
        };
        let saved = serde_json::to_value(&stats).unwrap();
        let restored: Statistics = serde_json::from_value(saved.clone()).unwrap();
        assert_eq!(restored, stats);
        assert_eq!((restored.races(), restored.seasons()), (48, 72));
        for length in [6, 12, 23, 25] {
            for field in ["finishes", "season_finishes"] {
                let mut outdated = saved.clone();
                outdated[field] = serde_json::json!(vec![0; length]);
                assert!(serde_json::from_value::<Statistics>(outdated).is_err());
            }
        }
    }
    struct Scratch(std::path::PathBuf);
    impl Scratch {
        fn new() -> Self {
            let s = Self(std::env::temp_dir().join(format!("rr-stats-{}", profiles::new_id())));
            profiles::initialize(&s.0).unwrap();
            s
        }
    }
    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    fn result() -> RaceResult {
        RaceResult {
            race_id: profiles::new_id(),
            season: false,
            awards: vec![
                Award {
                    profile_id: "default-01".into(),
                    epoch: 0,
                    position: 1,
                    fastest_lap: true,
                    pole: true,
                    points: 11,
                },
                Award {
                    profile_id: "default-02".into(),
                    epoch: 0,
                    position: 2,
                    fastest_lap: true,
                    pole: false,
                    points: 7,
                },
            ],
        }
    }
    #[test]
    fn combined_position_and_bonuses_allow_five_hundred_points_once() {
        let s = Scratch::new();
        let mut result = result();
        result.awards[0].points = 500;
        apply(&s.0, &result).unwrap();
        apply(&s.0, &result).unwrap();
        assert_eq!(
            profiles::read_one(&s.0.join("default-01.json"))
                .unwrap()
                .statistics
                .total_points,
            500
        );
        let mut invalid = result.clone();
        invalid.race_id = profiles::new_id();
        invalid.awards[0].points = 501;
        assert!(apply(&s.0, &invalid).is_err());
        assert_eq!(
            profiles::read_one(&s.0.join("default-01.json"))
                .unwrap()
                .statistics
                .total_points,
            500
        );
    }

    #[test]
    fn twelve_car_results_award_every_place_once() {
        let s = Scratch::new();
        let drivers = profiles::read(&s.0).unwrap();
        let result = RaceResult {
            race_id: profiles::new_id(),
            season: false,
            awards: drivers
                .iter()
                .take(MAX_DRIVERS)
                .enumerate()
                .map(|(i, driver)| Award {
                    profile_id: driver.id.clone(),
                    epoch: 0,
                    position: i + 1,
                    fastest_lap: i == MAX_DRIVERS - 1,
                    pole: i == 0,
                    points: (i + 1) as u32,
                })
                .collect(),
        };
        apply(&s.0, &result).unwrap();
        apply(&s.0, &result).unwrap();
        for (i, driver) in profiles::read(&s.0)
            .unwrap()
            .iter()
            .take(MAX_DRIVERS)
            .enumerate()
        {
            assert_eq!(driver.statistics.finishes[i], 1);
            assert_eq!(driver.statistics.races(), 1);
            assert_eq!(driver.statistics.total_points, (i + 1) as u64);
            assert_eq!(
                driver.statistics.fastest_laps,
                u64::from(i == MAX_DRIVERS - 1)
            );
            assert_eq!(driver.statistics.pole_positions, u64::from(i == 0));
        }
    }
    #[test]
    fn twelve_driver_season_awards_replace_places_and_reset_once() {
        let s = Scratch::new();
        let mut season = RaceResult {
            race_id: profiles::new_id(),
            season: true,
            awards: profiles::read(&s.0)
                .unwrap()
                .iter()
                .take(MAX_DRIVERS)
                .enumerate()
                .map(|(i, driver)| Award {
                    profile_id: driver.id.clone(),
                    epoch: 0,
                    position: i + 1,
                    fastest_lap: false,
                    pole: false,
                    points: 0,
                })
                .collect(),
        };
        apply(&s.0, &season).unwrap();
        apply(&s.0, &season).unwrap();
        for (i, driver) in profiles::read(&s.0)
            .unwrap()
            .iter()
            .take(MAX_DRIVERS)
            .enumerate()
        {
            assert_eq!(driver.statistics.season_finishes[i], 1);
            assert_eq!(driver.statistics.seasons(), 1);
            driver.statistics.validate().unwrap();
        }
        for (i, award) in season.awards.iter_mut().enumerate() {
            award.position = MAX_DRIVERS - i;
        }
        apply(&s.0, &season).unwrap();
        let drivers = profiles::read(&s.0).unwrap();
        for (i, driver) in drivers.iter().take(MAX_DRIVERS).enumerate() {
            assert_eq!(driver.statistics.season_finishes[MAX_DRIVERS - i - 1], 1);
            assert_eq!(driver.statistics.seasons(), 1);
        }
        reset(&s.0, &drivers[0].id).unwrap();
        let driver = profiles::read_one(&s.0.join(format!("{}.json", drivers[0].id))).unwrap();
        assert_eq!(driver.statistics.season_finishes, [0; MAX_DRIVERS]);
    }

    #[test]
    fn pending_results_from_another_build_are_reported_and_kept() {
        let s = Scratch::new();
        let result = result();
        let pending = s.0.join(".results");
        fs::create_dir_all(&pending).unwrap();
        let path = pending.join(format!("{}.json", result.race_id));
        let bytes =
            serde_json::to_vec(&serde_json::json!({"build": "other", "result": result})).unwrap();
        fs::write(&path, &bytes).unwrap();
        let warnings = recover(&s.0).unwrap();
        assert_eq!(warnings.len(), 1);
        assert!(
            warnings[0].contains("another ReverseRally build"),
            "{warnings:?}"
        );
        assert_eq!(fs::read(&path).unwrap(), bytes);
        assert_eq!(
            profiles::read_one(&s.0.join("default-01.json"))
                .unwrap()
                .statistics
                .races(),
            0
        );
    }

    #[test]
    fn busy_store_keeps_result_durable_for_later_recovery() {
        let s = Scratch::new();
        let result = result();
        let lock = profiles::lock(&s.0).unwrap();
        assert!(apply(&s.0, &result).is_err());
        assert!(
            s.0.join(".results")
                .join(format!("{}.json", result.race_id))
                .exists()
        );
        drop(lock);
        assert!(recover(&s.0).unwrap().is_empty());
        assert_eq!(
            profiles::read_one(&s.0.join("default-01.json"))
                .unwrap()
                .statistics
                .races(),
            1
        );
    }
    #[test]
    fn partial_save_recovers_without_double_awards_and_keeps_profile_edits() {
        let s = Scratch::new();
        let result = result();
        let path = s.0.join("default-02.json");
        let original = fs::metadata(&path).unwrap().permissions();
        let mut readonly = original.clone();
        readonly.set_readonly(true);
        fs::set_permissions(&path, readonly).unwrap();
        assert!(apply(&s.0, &result).is_err());
        assert_eq!(
            profiles::read_one(&s.0.join("default-01.json"))
                .unwrap()
                .statistics
                .finishes[0],
            1
        );
        fs::set_permissions(&path, original).unwrap();
        assert!(recover(&s.0).unwrap().is_empty());
        apply(&s.0, &result).unwrap();
        let drivers = profiles::read(&s.0).unwrap();
        assert_eq!(drivers[0].statistics.finishes[0], 1);
        assert_eq!(drivers[1].statistics.finishes[1], 1);
        assert_eq!(drivers[0].statistics.fastest_laps, 1);
        assert_eq!(drivers[0].statistics.pole_positions, 1);
        assert_eq!(drivers[1].statistics.pole_positions, 0);
        assert_eq!(drivers[0].statistics.total_points, 11);
        assert_eq!(drivers[1].statistics.total_points, 7);
        let mut stale = profiles::defaults().unwrap().remove(0);
        stale.name = "New name".into();
        profiles::save(&s.0, &stale).unwrap();
        assert_eq!(
            profiles::read_one(&s.0.join("default-01.json"))
                .unwrap()
                .statistics
                .finishes[0],
            1
        );
    }
    #[test]
    fn reset_and_deletion_do_not_restore_old_results() {
        let s = Scratch::new();
        let result = result();
        apply(&s.0, &result).unwrap();
        let reset = reset(&s.0, "default-01").unwrap();
        assert_eq!(reset.statistics.races(), 0);
        assert_eq!(reset.statistics.total_points, 0);
        assert_eq!(reset.statistics.pole_positions, 0);
        assert_eq!(reset.name, "Player");
        apply(&s.0, &result).unwrap();
        assert_eq!(
            profiles::read_one(&s.0.join("default-01.json"))
                .unwrap()
                .statistics
                .races(),
            0
        );
        profiles::remove(&s.0, "default-02").unwrap();
        apply(&s.0, &result).unwrap();
        assert!(!s.0.join("default-02.json").exists());
    }

    #[test]
    fn season_ties_replacements_and_partial_recovery_keep_one_season_per_driver() {
        let s = Scratch::new();
        let mut season = result();
        season.season = true;
        for award in &mut season.awards {
            award.points = 0;
            award.fastest_lap = false;
            award.pole = false;
            award.position = 1;
        }
        apply(&s.0, &season).unwrap();
        apply(&s.0, &season).unwrap();
        let drivers = profiles::read(&s.0).unwrap();
        assert_eq!(
            drivers[0].statistics.season_finishes,
            [
                1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0
            ]
        );
        assert_eq!(
            drivers[1].statistics.season_finishes,
            [
                1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0
            ]
        );
        assert_eq!(drivers[0].statistics.total_points, 0);
        let path = s.0.join("default-02.json");
        let writable = fs::metadata(&path).unwrap().permissions();
        let mut readonly = writable.clone();
        readonly.set_readonly(true);
        fs::set_permissions(&path, readonly).unwrap();
        season.awards[0].position = 2;
        // Force a change in the second profile so the partial write fails there.
        season.awards[1].position = 2;
        assert!(apply(&s.0, &season).is_err());
        fs::set_permissions(&path, writable).unwrap();
        assert!(recover(&s.0).unwrap().is_empty());
        let drivers = profiles::read(&s.0).unwrap();
        assert_eq!(
            drivers[0].statistics.season_finishes,
            [
                0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0
            ]
        );
        assert_eq!(drivers[1].statistics.seasons(), 1);
        reset(&s.0, "default-01").unwrap();
        profiles::remove(&s.0, "default-02").unwrap();
        season.awards[0].position = 1;
        apply(&s.0, &season).unwrap();
        let driver = profiles::read_one(&s.0.join("default-01.json")).unwrap();
        assert_eq!(driver.statistics.seasons(), 0);
        assert!(!path.exists());
    }

    #[test]
    fn incomplete_statistics_and_pending_results_are_rejected() {
        let current = serde_json::to_value(Statistics::default()).unwrap();
        for field in current.as_object().unwrap().keys() {
            let mut old = current.clone();
            old.as_object_mut().unwrap().remove(field);
            if field == "pole_positions" {
                // Profiles written before the counter start it at zero.
                assert_eq!(
                    serde_json::from_value::<Statistics>(old).unwrap(),
                    Statistics::default()
                );
                continue;
            }
            assert!(
                serde_json::from_value::<Statistics>(old).is_err(),
                "accepted missing {field}"
            );
        }
        let current = serde_json::to_value(result()).unwrap();
        let mut old = current.clone();
        old.as_object_mut().unwrap().remove("season");
        assert!(serde_json::from_value::<RaceResult>(old).is_err());
        let mut old = current;
        old["awards"][0].as_object_mut().unwrap().remove("points");
        assert!(serde_json::from_value::<RaceResult>(old).is_err());
    }

    #[test]
    fn one_race_awards_at_most_one_pole_and_seasons_award_none() {
        let s = Scratch::new();
        let mut two = result();
        two.awards[1].pole = true;
        assert!(apply(&s.0, &two).is_err());
        let mut season = result();
        season.season = true;
        for award in &mut season.awards {
            award.points = 0;
            award.fastest_lap = false;
        }
        assert!(apply(&s.0, &season).is_err());
        let drivers = profiles::read(&s.0).unwrap();
        assert!(drivers.iter().all(|d| d.statistics.races() == 0
            && d.statistics.seasons() == 0
            && d.statistics.pole_positions == 0));
    }

    #[test]
    fn points_overflow_preserves_the_original_profile() {
        let s = Scratch::new();
        let path = s.0.join("default-01.json");
        let mut driver = profiles::read_one(&path).unwrap();
        driver.statistics.total_points = u64::MAX;
        profiles::save_unlocked(&s.0, &driver).unwrap();
        let original = fs::read(&path).unwrap();
        assert!(apply(&s.0, &result()).is_err());
        assert_eq!(fs::read(path).unwrap(), original);
    }
}
