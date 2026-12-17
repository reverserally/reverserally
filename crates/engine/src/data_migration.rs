//! Release-stamped upgrades for player data from [`BASELINE`] onward.
//!
//! Each JSON format records the release that last changed it and one upgrade
//! step per later change, keyed by the release it upgrades to. Readers upgrade
//! in memory. Startup saves upgraded files after copying the originals into
//! `backups/<version that wrote them>/`. A step stays open while its release
//! is under development and never changes once that release is cut. Readers
//! leave unsupported files untouched. See `crate::release` for `-dev` stamps.
use crate::release::{self, BASELINE, Release, Version};
use anyhow::{Context, Result};
use serde_json::{Map, Value};

#[cfg(not(target_arch = "wasm32"))]
mod startup;
#[cfg(all(test, not(target_arch = "wasm32")))]
pub(crate) use startup::tests as fixtures;
#[cfg(not(target_arch = "wasm32"))]
pub use startup::{Report, Validators, run, written_by};

/// Records the newest game version that has started with a data folder.
pub const MARKER: &str = "settings/data-version.json";
/// Originals are copied to `BACKUPS/<version that wrote them>` before upgrading.
pub const BACKUPS: &str = "backups";

/// Upgrade a document to its step's release. The runner sets the version
/// field. Running a step on its own output must change nothing: a file
/// stamped `-dev` for the step's release runs it again.
pub type Step = fn(&mut Map<String, Value>) -> Result<()>;

/// A JSON document whose version field names a release.
pub struct Format {
    pub name: &'static str,
    pub field: &'static str,
    /// Steps keyed by the plain release they upgrade to, one per release,
    /// oldest first, all after `BASELINE`.
    pub steps: &'static [(Release, Step)],
}

/// Data from a build newer than this one. Callers keep the file unchanged.
#[derive(Debug)]
pub struct Newer {
    pub name: &'static str,
    pub found: String,
    pub supported: Version,
}

impl std::fmt::Display for Newer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{} version {} was written by a newer ReverseRally build; this build reads up to version {}. \
             Use the newer build, or start this one with another data folder. The file is unchanged",
            self.name, self.found, self.supported
        )
    }
}

impl std::error::Error for Newer {}

/// Data older than the earliest supported format.
#[derive(Debug)]
pub struct Predates {
    pub name: &'static str,
    /// The version as the file records it.
    pub found: String,
}

impl std::fmt::Display for Predates {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{} version {} is too old for this build. The file is unchanged. \
             Move it out of the data folder to start without it, or keep using the build that wrote it",
            self.name, self.found
        )
    }
}

impl std::error::Error for Predates {}

/// Recognise unsupported older formats, then parse the release stamp.
/// `name` describes the document in errors.
pub fn stamp(name: &'static str, found: &Value) -> Result<Version> {
    let predates = || Predates {
        name,
        found: found.to_string(),
    };
    // Before release stamps, each format and the replay view counted from 1.
    if found.is_u64() {
        return Err(predates().into());
    }
    let version = found
        .as_str()
        .context("Expected a version")
        .and_then(Version::parse)
        .with_context(|| format!("Invalid {name} version {found}"))?;
    if version.release < BASELINE {
        return Err(predates().into());
    }
    Ok(version)
}

impl Format {
    /// The release that last changed this format.
    pub const fn current(&self) -> Release {
        match self.steps.last() {
            Some((release, _)) => *release,
            None => BASELINE,
        }
    }

    /// The stamp this build writes.
    pub const fn stamp(&self) -> Version {
        release::stamp(self.current())
    }

    /// The release a build of `at` wrote.
    pub fn as_of(&self, at: Release) -> Release {
        self.steps
            .iter()
            .map(|(release, _)| *release)
            .rfind(|release| *release <= at)
            .unwrap_or(BASELINE)
    }

    /// The version a document records, or an error for unsupported versions.
    pub fn version(&self, document: &Value) -> Result<Version> {
        let found = document
            .get(self.field)
            .with_context(|| format!("Missing {} {}", self.name, self.field))?;
        let version = stamp(self.name, found)?;
        if version > self.stamp() {
            return Err(Newer {
                name: self.name,
                found: version.to_string(),
                supported: self.stamp(),
            }
            .into());
        }
        Ok(version)
    }

    /// Whether a step runs for a document at `version`: every later release,
    /// and its own release again when that was written under development.
    fn runs(release: Release, version: Version) -> bool {
        release > version.release || (release == version.release && version.development)
    }

    /// Whether `upgrade` may change a document at `version`.
    pub fn upgrades(&self, version: Version) -> bool {
        version != self.stamp()
            || self
                .steps
                .iter()
                .any(|(release, _)| Self::runs(*release, version))
    }

    /// Apply every step the document's version needs and stamp it as this
    /// build writes it.
    pub fn upgrade(&self, mut document: Value) -> Result<Value> {
        let version = self.version(&document)?;
        let object = document
            .as_object_mut()
            .with_context(|| format!("{} must be a JSON object", self.name))?;
        for (release, step) in self.steps {
            if Self::runs(*release, version) {
                step(object)
                    .with_context(|| format!("Upgrade {} to version {release}", self.name))?;
            }
        }
        object.insert(self.field.into(), self.stamp().to_string().into());
        Ok(document)
    }

    /// Parse bytes and upgrade them to the current version in memory.
    pub fn read(&self, bytes: &[u8]) -> Result<Value> {
        self.upgrade(serde_json::from_slice(bytes)?)
    }

    /// A tracked seed: stamped with the plain current release, which this
    /// build writes as its own stamp.
    pub fn seed(&self, document: &mut Value) -> Result<()> {
        let found = document
            .get(self.field)
            .with_context(|| format!("Missing {} seed {}", self.name, self.field))?;
        anyhow::ensure!(
            found.as_str() == Some(self.current().to_string().as_str()),
            "The {} seed must name release {}, found {found}",
            self.name,
            self.current()
        );
        document[self.field] = self.stamp().to_string().into();
        Ok(())
    }
}

/// Season saves; `crate::seasons` in the game binary owns their type.
pub const SEASON: Format = Format {
    name: "season",
    field: "schema",
    steps: &[
        (Release::new(0, 5, 2), season_missed_checkpoints),
        (Release::new(0, 6, 0), season_0_6_0),
        (Release::new(0, 6, 2), season_0_6_2),
        (Release::new(0, 6, 3), season_0_6_3),
    ],
};

/// Map the old driver form switch to Results or Off. Preserve an unset
/// template choice and leave existing choices, including Random, alone.
pub fn driver_form_choice(document: &mut Map<String, Value>) {
    if let Some(Value::Bool(on)) = document.get("driver_form") {
        let choice = if *on { "results" } else { "off" };
        document.insert("driver_form".into(), choice.into());
    }
}

/// Older seasons and templates keep their numeric wave time even though
/// the format also accepts `"auto"`. Only driver form needs conversion.
fn season_0_6_3(document: &mut Map<String, Value>) -> Result<()> {
    driver_form_choice(document);
    Ok(())
}

/// Start older seasons with empty add-on data and write skill seeds as
/// decimal strings so readers cannot round large integers. Earlier rounds
/// resolved their AI once. Keep those assignments even after qualifying.
fn season_0_6_2(document: &mut Map<String, Value>) -> Result<()> {
    document
        .entry("addons")
        .or_insert_with(|| Value::Object(Map::new()));
    let Some(assignments) = document.get_mut("ai_skill_assignments") else {
        return Ok(());
    };
    for assignment in assignments
        .as_array_mut()
        .context("Season AI skill assignments must be a list")?
        .iter_mut()
        .filter_map(Value::as_object_mut)
    {
        if let Some(seed) = assignment.get("seed").and_then(Value::as_u64) {
            assignment.insert("seed".into(), Value::String(seed.to_string()));
        }
        if let Some(adaptive) = assignment
            .get_mut("adaptive")
            .and_then(Value::as_object_mut)
        {
            adaptive.entry("qualifying").or_insert(Value::Bool(false));
        }
    }
    Ok(())
}

/// Preserve older seasons without driver form, blue flags or terminal
/// damage. Unnamed seasons display their start date. Without saved entries
/// or race setup, each round still uses the current profiles and setup.
/// Apply the season's starting procedure to each round before splitting
/// shared rules from overrides in `season_races`.
fn season_0_6_0(document: &mut Map<String, Value>) -> Result<()> {
    document.entry("driver_form").or_insert(Value::Bool(false));
    document.entry("blue_flags").or_insert(Value::Bool(false));
    document.entry("name").or_insert(Value::Null);
    // Older seasons keep racing the drivers' current profiles and race
    // setup's current AI, rewind and recovery choices.
    document.entry("entries").or_insert(Value::Null);
    document.entry("race_setup").or_insert(Value::Null);
    let rolling = document
        .remove("rolling_start")
        .unwrap_or(Value::Bool(false));
    if let Some(rounds) = document.get_mut("rounds") {
        for round in rounds
            .as_array_mut()
            .context("Season rounds must be a list")?
        {
            round
                .as_object_mut()
                .context("Season rounds must be objects")?
                .entry("rolling_start")
                .or_insert(rolling.clone());
        }
    }
    season_races(document)?;
    consumables_terminal_damage(document)
}

/// Use the most common set of round rules as the All rounds defaults,
/// breaking ties by first occurrence. Keep only the overrides per round.
fn season_races(document: &mut Map<String, Value>) -> Result<()> {
    let Some(rounds) = document.remove("rounds") else {
        return Ok(());
    };
    let rounds = rounds
        .as_array()
        .context("Season rounds must be a list")?
        .clone();
    let tracks = document
        .remove("tracks")
        .context("Season tracks are missing")?;
    let tracks = tracks.as_array().context("Season tracks must be a list")?;
    anyhow::ensure!(
        !rounds.is_empty() && rounds.len() == tracks.len(),
        "Season rounds do not match its tracks"
    );
    let mut defaults = (0, &rounds[0]);
    for rules in &rounds {
        let count = rounds.iter().filter(|other| *other == rules).count();
        if count > defaults.0 {
            defaults = (count, rules);
        }
    }
    let defaults = defaults.1.clone();
    let races = tracks
        .iter()
        .zip(&rounds)
        .map(|(track, rules)| {
            let mut race = Map::new();
            race.insert("track".into(), track.clone());
            race.insert(
                "rules".into(),
                if *rules == defaults {
                    Value::Null
                } else {
                    rules.clone()
                },
            );
            Value::Object(race)
        })
        .collect();
    document.insert("default_rules".into(), defaults);
    document.insert("races".into(), Value::Array(races));
    Ok(())
}

/// Default terminal damage to off. Leave missing consumables to validation.
fn consumables_terminal_damage(document: &mut Map<String, Value>) -> Result<()> {
    if let Some(consumables) = document
        .get_mut("consumables")
        .and_then(Value::as_object_mut)
    {
        consumables
            .entry("terminal_damage")
            .or_insert(Value::Bool(false));
    }
    Ok(())
}

/// An unset rule keeps the original trip back to the missed checkpoint.
fn season_missed_checkpoints(document: &mut Map<String, Value>) -> Result<()> {
    document.entry("missed_checkpoints").or_insert(Value::Null);
    Ok(())
}

/// Season editor templates; owned by the game binary's season editor.
pub const SEASON_TEMPLATE: Format = Format {
    name: "season template",
    field: "schema",
    steps: &[
        (Release::new(0, 5, 1), template_helmet_colors),
        (Release::new(0, 5, 2), template_missed_checkpoints),
        (Release::new(0, 6, 0), template_0_6_0),
        (Release::new(0, 6, 3), season_0_6_3),
    ],
};

/// Leave driver form, blue flags and race setup unset and terminal damage
/// off. Apply the template's start choice to All rounds and every override.
fn template_0_6_0(document: &mut Map<String, Value>) -> Result<()> {
    document.entry("driver_form").or_insert(Value::Null);
    document.entry("blue_flags").or_insert(Value::Null);
    document.entry("race_setup").or_insert(Value::Null);
    let rolling = document
        .remove("rolling_start")
        .unwrap_or(Value::Bool(false));
    let races = match document.get_mut("races") {
        Some(races) => races
            .as_array_mut()
            .context("Season template races must be a list")?
            .iter_mut()
            .filter_map(|race| race.get_mut("rules"))
            .collect(),
        None => Vec::new(),
    };
    for rules in races {
        if let Some(rules) = rules.as_object_mut() {
            rules.entry("rolling_start").or_insert(rolling.clone());
        }
    }
    if let Some(rules) = document
        .get_mut("default_rules")
        .and_then(Value::as_object_mut)
    {
        rules.entry("rolling_start").or_insert(rolling);
    }
    consumables_terminal_damage(document)
}

/// Keep the missed-checkpoint rule unset in older templates.
fn template_missed_checkpoints(document: &mut Map<String, Value>) -> Result<()> {
    document.entry("missed_checkpoints").or_insert(Value::Null);
    Ok(())
}

/// Allow the same optional helmet colour as driver profiles.
fn template_helmet_colors(document: &mut Map<String, Value>) -> Result<()> {
    let drivers = document
        .get_mut("drivers")
        .and_then(Value::as_array_mut)
        .context("Season template drivers must be a list")?;
    for driver in drivers {
        crate::profiles::add_helmet_color(
            driver
                .as_object_mut()
                .context("Season template drivers must be objects")?,
        )?;
    }
    Ok(())
}

/// Every player data format the library knows, for checks over all of them.
pub fn formats() -> [&'static Format; 5] {
    [
        &crate::settings::FORMAT,
        &crate::car_setups::FORMAT,
        &crate::profiles::FORMAT,
        &SEASON,
        &SEASON_TEMPLATE,
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn rename_name(document: &mut Map<String, Value>) -> Result<()> {
        if let Some(name) = document.remove("name") {
            document.insert("title".into(), name);
        }
        anyhow::ensure!(document.contains_key("title"), "Missing name");
        Ok(())
    }

    fn add_flag(document: &mut Map<String, Value>) -> Result<()> {
        document.entry("flag").or_insert(true.into());
        Ok(())
    }

    /// Released steps only, so the stamps do not depend on this build.
    const TEST: Format = Format {
        name: "test",
        field: "schema_version",
        steps: &[
            (Release::new(0, 0, 2), rename_name),
            (Release::new(0, 0, 3), add_flag),
        ],
    };

    fn upgraded(version: &str, fields: Value) -> Value {
        let mut document = fields;
        document["schema_version"] = version.into();
        // Test stamps sit below the baseline; compare the step logic alone.
        let version = Version::parse(version).unwrap();
        let object = document.as_object_mut().unwrap();
        for (release, step) in TEST.steps {
            if Format::runs(*release, version) {
                step(object).unwrap();
            }
        }
        document
    }

    #[test]
    fn template_drivers_from_0_5_0_gain_an_unset_helmet_color() {
        let upgraded = SEASON_TEMPLATE
            .upgrade(json!({
                "schema": "0.5.0",
                "drivers": [{"name": "a"}, {"name": "b", "helmet_color": [1, 2, 3]}]
            }))
            .unwrap();
        assert_eq!(upgraded["drivers"][0]["helmet_color"], Value::Null);
        assert_eq!(upgraded["drivers"][1]["helmet_color"], json!([1, 2, 3]));
        assert_eq!(upgraded["missed_checkpoints"], Value::Null);
        assert!(
            SEASON_TEMPLATE
                .upgrade(json!({"schema": "0.5.0", "drivers": {}}))
                .is_err()
        );
    }

    #[test]
    fn seasons_and_templates_from_0_5_1_record_no_missed_checkpoint_rule() {
        for format in [SEASON, SEASON_TEMPLATE] {
            let upgraded = format
                .upgrade(json!({"schema": "0.5.1", "drivers": []}))
                .unwrap();
            assert_eq!(upgraded["missed_checkpoints"], Value::Null);
            assert_eq!(upgraded["schema"], json!(format.stamp()));
        }
        let upgraded = SEASON.upgrade(json!({"schema": "0.5.0"})).unwrap();
        assert_eq!(upgraded["missed_checkpoints"], Value::Null);
        let chosen = json!({"schema": "0.5.2-dev", "missed_checkpoints": "time_penalty"});
        assert_eq!(
            SEASON.upgrade(chosen.clone()).unwrap()["missed_checkpoints"],
            chosen["missed_checkpoints"]
        );
    }

    #[test]
    fn rounds_from_0_5_2_take_their_season_or_template_race_start() {
        for stored in ["0.5.0", "0.5.1", "0.5.2"] {
            let season = SEASON
                .upgrade(json!({
                    "schema": stored,
                    "rolling_start": true,
                    "tracks": ["a.trk", "b.trk"],
                    "rounds": [{}, {}],
                }))
                .unwrap();
            assert!(season.get("rolling_start").is_none());
            assert_eq!(season["default_rules"], json!({"rolling_start": true}));
            assert_eq!(
                season["races"],
                json!([{"track": "a.trk", "rules": null}, {"track": "b.trk", "rules": null}])
            );
            let template = SEASON_TEMPLATE
                .upgrade(json!({
                    "schema": stored,
                    "drivers": [],
                    "rolling_start": true,
                    "default_rules": {},
                    "races": [{"rules": null}, {"rules": {}}],
                }))
                .unwrap();
            assert!(template.get("rolling_start").is_none());
            assert_eq!(template["default_rules"], json!({"rolling_start": true}));
            assert_eq!(
                template["races"],
                json!([{"rules": null}, {"rules": {"rolling_start": true}}])
            );
        }
        // A development file reruns the step and keeps each round's choice.
        let chosen = SEASON
            .upgrade(json!({
                "schema": "0.6.0-dev",
                "tracks": ["a.trk", "b.trk"],
                "rounds": [{"rolling_start": true}, {"rolling_start": false}],
            }))
            .unwrap();
        assert_eq!(chosen["default_rules"], json!({"rolling_start": true}));
        assert_eq!(
            chosen["races"],
            json!([
                {"track": "a.trk", "rules": null},
                {"track": "b.trk", "rules": {"rolling_start": false}},
            ])
        );
    }

    #[test]
    fn rounds_from_0_6_1_keep_their_resolved_baseline_for_the_race() {
        let season = SEASON
            .upgrade(json!({
                "schema": "0.6.0",
                "ai_skill_assignments": [
                    {"adaptive": {"resolution": {}}},
                    {"adaptive": null},
                    null,
                ],
            }))
            .unwrap();
        assert_eq!(
            season["ai_skill_assignments"],
            json!([
                {"adaptive": {"resolution": {}, "qualifying": false}},
                {"adaptive": null},
                null,
            ])
        );
        // A development file keeps qualifying's mark.
        let marked = json!({"adaptive": {"qualifying": true}});
        let season = SEASON
            .upgrade(json!({"schema": "0.6.2-dev", "ai_skill_assignments": [marked]}))
            .unwrap();
        assert_eq!(season["ai_skill_assignments"], json!([marked]));
    }

    #[test]
    fn seasons_from_0_5_2_keep_the_rules_most_rounds_share_for_all_rounds() {
        let (a, b) = (json!({"laps": 3}), json!({"laps": 5}));
        let season = SEASON
            .upgrade(json!({
                "schema": "0.5.2",
                "tracks": ["a.trk", "b.trk", "c.trk"],
                "rounds": [a, b, b],
            }))
            .unwrap();
        assert!(season.get("rounds").is_none() && season.get("tracks").is_none());
        let rolling = |mut rules: Value| {
            rules["rolling_start"] = json!(false);
            rules
        };
        assert_eq!(season["default_rules"], rolling(b.clone()));
        assert_eq!(
            season["races"],
            json!([
                {"track": "a.trk", "rules": rolling(a)},
                {"track": "b.trk", "rules": null},
                {"track": "c.trk", "rules": null},
            ])
        );
        // A development file already in this shape stays as it is.
        let current = json!({"schema": "0.6.0-dev", "default_rules": {}, "races": season["races"]});
        let upgraded = SEASON.upgrade(current.clone()).unwrap();
        assert_eq!(upgraded["default_rules"], current["default_rules"]);
        assert_eq!(upgraded["races"], current["races"]);
        // Rounds that do not match their tracks are refused.
        for broken in [
            json!({"schema": "0.5.2", "rounds": [{}]}),
            json!({"schema": "0.5.2", "tracks": ["a.trk"], "rounds": [{}, {}]}),
            json!({"schema": "0.5.2", "tracks": [], "rounds": []}),
        ] {
            assert!(SEASON.upgrade(broken).is_err());
        }
    }

    #[test]
    fn seasons_from_0_5_2_play_without_driver_form_and_templates_leave_it_and_race_setup_unset() {
        for stored in ["0.5.0", "0.5.1", "0.5.2"] {
            let season = SEASON.upgrade(json!({"schema": stored})).unwrap();
            assert_eq!(season["driver_form"], json!("off"));
            assert_eq!(season["blue_flags"], json!(false));
            assert_eq!(season["name"], Value::Null, "Older seasons have no name");
            assert_eq!(
                season["entries"],
                Value::Null,
                "Older seasons follow profiles"
            );
            assert_eq!(season["race_setup"], Value::Null, "and race setup");
            let template = SEASON_TEMPLATE
                .upgrade(json!({"schema": stored, "drivers": []}))
                .unwrap();
            assert_eq!(template["driver_form"], Value::Null);
            assert_eq!(template["blue_flags"], Value::Null);
            assert_eq!(template["race_setup"], Value::Null);
        }
        let flagged = json!({"schema": "0.6.0-dev", "blue_flags": true});
        assert_eq!(SEASON.upgrade(flagged.clone()).unwrap()["blue_flags"], true);
        assert_eq!(
            SEASON_TEMPLATE.upgrade(flagged).unwrap()["blue_flags"],
            true
        );
        // A development file reruns the step and keeps its choice,
        // which the next migration reads as following results.
        let chosen = json!({"schema": "0.6.0-dev", "driver_form": true});
        assert_eq!(
            SEASON.upgrade(chosen.clone()).unwrap()["driver_form"],
            "results"
        );
        let named = json!({"schema": "0.6.0-dev", "name": "Spring Cup"});
        assert_eq!(SEASON.upgrade(named).unwrap()["name"], "Spring Cup");
        assert_eq!(
            SEASON_TEMPLATE.upgrade(chosen).unwrap()["driver_form"],
            "results"
        );
        let setup = json!({"schema": "0.6.0-dev", "race_setup": {"hotlap": true}});
        assert_eq!(
            SEASON_TEMPLATE.upgrade(setup.clone()).unwrap()["race_setup"],
            setup["race_setup"]
        );
    }

    #[test]
    fn seasons_and_templates_from_0_5_2_capture_terminal_damage_off() {
        for format in [SEASON, SEASON_TEMPLATE] {
            let upgraded = format
                .upgrade(json!({"schema": "0.5.2", "drivers": [], "consumables": {"damage": 50}}))
                .unwrap();
            assert_eq!(
                upgraded["consumables"],
                json!({"damage": 50, "terminal_damage": false})
            );
            // A development file reruns the step and keeps its choice.
            let chosen = json!({
                "schema": "0.6.0-dev",
                "drivers": [],
                "consumables": {"terminal_damage": true}
            });
            assert_eq!(
                format.upgrade(chosen).unwrap()["consumables"]["terminal_damage"],
                true
            );
        }
    }

    #[test]
    fn driver_form_from_0_6_2_becomes_a_choice_and_reruns_keep_it() {
        let stored = |path: &str| -> Value {
            serde_json::from_slice(
                &std::fs::read(
                    std::path::Path::new(env!("GAME_ROOT"))
                        .join("tests/fixtures/data-0.6.2")
                        .join(path),
                )
                .unwrap(),
            )
            .unwrap()
        };
        let season = stored("seasons/season-1795243895745451439.json");
        assert_eq!(season["driver_form"], false);
        let upgraded = SEASON.upgrade(season.clone()).unwrap();
        assert_eq!(upgraded["driver_form"], "off");
        let mut expected = season;
        expected["driver_form"] = json!("off");
        expected["schema"] = upgraded["schema"].clone();
        assert_eq!(upgraded, expected, "only driver form changes");
        let template = stored("seasons/templates/season-template-fixture.json");
        assert_eq!(template["driver_form"], Value::Null);
        assert_eq!(
            SEASON_TEMPLATE.upgrade(template).unwrap()["driver_form"],
            Value::Null
        );
        for format in [SEASON, SEASON_TEMPLATE] {
            let on = json!({"schema": "0.6.2", "drivers": [], "driver_form": true});
            assert_eq!(format.upgrade(on).unwrap()["driver_form"], "results");
            // A development file reruns the step and keeps its choice.
            let random = json!({"schema": "0.6.3-dev", "drivers": [], "driver_form": "random"});
            assert_eq!(format.upgrade(random).unwrap()["driver_form"], "random");
        }
    }

    #[test]
    fn seasons_from_0_6_0_gain_empty_addons_and_write_ai_seeds_as_text() {
        let season = SEASON
            .upgrade(json!({
                "schema": "0.6.0",
                "ai_skill_assignments": [null, {"seed": u64::MAX}],
            }))
            .unwrap();
        assert_eq!(season["addons"], json!({}));
        assert_eq!(
            season["ai_skill_assignments"],
            json!([null, {"seed": "18446744073709551615"}])
        );
        // A development file reruns the step and keeps what it holds.
        let current = json!({
            "schema": "0.6.2-dev",
            "addons": {"season-centre": {"tier": 2}},
            "ai_skill_assignments": [{"seed": "7"}],
        });
        let upgraded = SEASON.upgrade(current.clone()).unwrap();
        assert_eq!(upgraded["addons"], current["addons"]);
        assert_eq!(
            upgraded["ai_skill_assignments"],
            current["ai_skill_assignments"]
        );
        assert!(
            SEASON
                .upgrade(json!({"schema": "0.6.0", "ai_skill_assignments": {}}))
                .is_err()
        );
    }

    #[test]
    fn steps_after_the_stored_release_run_in_order_and_dev_stamps_repeat_their_own() {
        assert_eq!(TEST.current(), Release::new(0, 0, 3));
        assert_eq!(TEST.as_of(Release::new(0, 0, 1)), BASELINE);
        assert_eq!(TEST.as_of(Release::new(0, 0, 2)), Release::new(0, 0, 2));
        // Skipping releases runs every step in between.
        let all = upgraded("0.0.1", json!({"name": "a"}));
        assert_eq!(all["title"], "a");
        assert_eq!(all["flag"], true);
        // A development file may predate the final step.
        let dev = upgraded("0.0.3-dev", json!({"title": "b"}));
        assert_eq!(dev["flag"], true);
        let released = upgraded("0.0.3", json!({"title": "c"}));
        assert!(released.get("flag").is_none());
        let partial = upgraded("0.0.2-dev", json!({"name": "d"}));
        assert_eq!(
            (&partial["title"], &partial["flag"]),
            (&json!("d"), &json!(true))
        );
    }

    #[test]
    fn upgrades_stamp_what_this_build_writes_and_report_the_failing_step() {
        fn add_default(document: &mut Map<String, Value>) -> Result<()> {
            anyhow::ensure!(!document.contains_key("broken"), "Broken");
            document.entry("added").or_insert(1.into());
            Ok(())
        }
        let open = Format {
            name: "open",
            field: "v",
            steps: &[(release::BUILD, add_default)],
        };
        let written = open.stamp();
        assert_eq!(written.development, release::DEVELOPMENT);
        // A file this build wrote is re-run only while its release is open,
        // and a repeated step changes nothing.
        let current = json!({"v": written.to_string(), "added": 1});
        assert_eq!(open.upgrades(written), release::DEVELOPMENT);
        assert_eq!(open.upgrade(current.clone()).unwrap(), current);
        let error = open
            .upgrade(json!({"v": format!("{}-dev", release::BUILD), "broken": true}))
            .unwrap_err();
        assert!(
            format!("{error:#}").contains(&format!("Upgrade open to version {}", release::BUILD)),
            "{error:#}"
        );
        // A release build restamps what its development builds wrote.
        let plain = Format {
            name: "plain",
            field: "v",
            steps: &[],
        };
        let dev = json!({"v": "0.5.0-dev"});
        assert_eq!(
            plain.upgrade(dev).unwrap(),
            json!({"v": plain.stamp().to_string()})
        );
    }

    #[test]
    fn data_before_0_5_0_and_from_newer_builds_is_refused_with_its_reason() {
        let format = &crate::settings::FORMAT;
        let written = format.stamp();
        let next = Version {
            release: Release::new(
                written.release.major,
                written.release.minor,
                written.release.patch + 1,
            ),
            development: true,
        };
        let mut newer_stamps = vec![next];
        if written.development {
            // A release build of the version under development is newer.
            newer_stamps.push(Version {
                development: false,
                ..written
            });
        }
        for newer in newer_stamps {
            let error = format
                .upgrade(json!({"schema_version": newer.to_string()}))
                .unwrap_err();
            let typed = error.downcast_ref::<Newer>().expect("typed newer error");
            assert_eq!(
                (typed.found.clone(), typed.supported),
                (newer.to_string(), written)
            );
            let message = error.to_string();
            assert!(message.contains("newer ReverseRally build"), "{message}");
            assert!(
                message.contains(&format!("reads up to version {written}")),
                "{message}"
            );
        }
        // Reject both integer stamps and releases older than the baseline.
        for old in [
            json!(1),
            json!(4),
            json!(10),
            json!("0.4.1"),
            json!("0.4.9-dev"),
        ] {
            let error = format
                .upgrade(json!({"schema_version": old, "name": "a"}))
                .unwrap_err();
            let predates = error.downcast_ref::<Predates>().expect("typed old error");
            assert_eq!(predates.found, old.to_string());
            let message = error.to_string();
            assert!(message.contains("is too old for this build"), "{message}");
            assert!(message.contains("The file is unchanged"), "{message}");
            assert!(
                message.contains("Move it out of the data folder"),
                "{message}"
            );
        }
        for invalid in [
            json!({"name": "a"}),
            json!({"schema_version": "0.5"}),
            json!({"schema_version": -1}),
            json!({"schema_version": "0.5.0-rc.1"}),
        ] {
            assert!(format.upgrade(invalid).is_err());
        }
        assert!(
            format
                .read(format!("{{\"schema_version\": \"{written}\"}} trailing").as_bytes())
                .is_err()
        );
    }

    #[test]
    fn seeds_name_the_plain_current_release_and_take_this_builds_stamp() {
        let mut seed = json!({"schema": SEASON.current().to_string()});
        SEASON.seed(&mut seed).unwrap();
        assert_eq!(seed["schema"], json!(SEASON.stamp().to_string()));
        let mut dev = json!({"schema": format!("{}-dev", SEASON.current())});
        assert!(SEASON.seed(&mut dev).is_err());
    }

    #[test]
    fn every_format_starts_at_the_baseline_with_one_ordered_step_per_release() {
        for format in formats() {
            let mut previous = BASELINE;
            for (release, _) in format.steps {
                assert!(
                    *release > previous,
                    "{}: one step per release, oldest first, after {BASELINE}",
                    format.name
                );
                previous = *release;
            }
        }
    }
}
