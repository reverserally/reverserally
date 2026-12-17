//! Race requests: one race an add-on sets up with `--race FILE`, raced
//! through the same stages as race setup's Start, and the outcome it reads
//! back from `--result FILE`. See docs/ADDONS.md.
use anyhow::{Context, Result, bail, ensure};
use reverserally_engine::{
    lighting::LightingChoice,
    physics::{slipstream::Slipstream, start_grid::WaveChoice, world::Settings as Consumables},
    settings::{MissedCheckpoints, Points, QualifyingSettings, RallySettings},
    weather::WeatherChoice,
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

/// The request format this build reads.
pub const SCHEMA: u32 = 1;
/// The result file format this build writes.
pub const RESULT_SCHEMA: u32 = 1;
const MAX_BYTES: usize = 256 * 1024;
const EXTERNAL: &str = "${REVERSERALLY_EXTERNAL_ASSETS}";

/// One race. Rules left out race as the player's race setup last saved them.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Request {
    pub schema: u32,
    pub request_id: String,
    pub track: PathBuf,
    #[serde(default)]
    pub reverse: bool,
    #[serde(default)]
    pub laps: Option<u32>,
    #[serde(default)]
    pub minutes: Option<u32>,
    #[serde(default)]
    pub kilometers: Option<u32>,
    #[serde(default)]
    pub qualifying: Option<QualifyingSettings>,
    #[serde(default)]
    pub weather: Option<WeatherChoice>,
    #[serde(default)]
    pub lighting: Option<LightingChoice>,
    #[serde(default)]
    pub use_track_time: Option<bool>,
    #[serde(default)]
    pub use_track_weather: Option<bool>,
    #[serde(default)]
    pub rolling_start: Option<bool>,
    #[serde(default)]
    pub slipstream: Option<Slipstream>,
    #[serde(default)]
    pub blue_flags: Option<bool>,
    #[serde(default)]
    pub missed_checkpoints: Option<MissedCheckpoints>,
    #[serde(default)]
    pub rally: Option<RallySettings>,
    #[serde(default)]
    pub extended_starting_grid: Option<bool>,
    #[serde(default)]
    pub extended_grid_wave_time: Option<WaveChoice>,
    #[serde(default)]
    pub points: Option<Points>,
    #[serde(default)]
    pub consumables: Option<Consumables>,
    #[serde(default)]
    pub race_setup: Option<crate::seasons::RaceChoices>,
    #[serde(default)]
    pub seed: Option<u32>,
    /// `--roster` entries in grid order. Every entry needs a `profile_id`.
    pub roster: Vec<Value>,
}

impl Request {
    /// Read, validate and resolve paths against the request's folder.
    pub fn read(path: &Path) -> Result<Self> {
        let path = std::path::absolute(path)?;
        let bytes = reverserally_engine::assets::records::read_bounded(&path, MAX_BYTES)
            .with_context(|| format!("Cannot read race request {}", path.display()))?;
        let mut request: Self = serde_json::from_slice(&bytes)
            .with_context(|| format!("Invalid race request {}", path.display()))?;
        request
            .resolve(path.parent().context("Race request has no folder")?)
            .with_context(|| format!("Invalid race request {}", path.display()))?;
        Ok(request)
    }

    fn resolve(&mut self, base: &Path) -> Result<()> {
        ensure!(
            self.schema == SCHEMA,
            "Unsupported race request schema {}; this build reads {SCHEMA}",
            self.schema
        );
        ensure!(
            reverserally_engine::profiles::valid_id(&self.request_id),
            "request_id needs 1 to 80 letters, digits or hyphens"
        );
        self.track = resolve(base, &self.track)?;
        ensure!(
            self.track.is_file(),
            "Missing track {}",
            self.track.display()
        );
        ensure!(
            [self.laps, self.minutes, self.kilometers]
                .iter()
                .flatten()
                .count()
                == 1
                && [self.laps, self.minutes, self.kilometers]
                    .iter()
                    .flatten()
                    .all(|n| (1..=999).contains(n)),
            "Set exactly one of laps, minutes or kilometers, in 1..999"
        );
        ensure!(
            (1..=reverserally_engine::physics::world::MAX_DRIVERS).contains(&self.roster.len()),
            "A race request needs one to twenty-four drivers"
        );
        let mut ids = std::collections::HashSet::new();
        for (slot, entry) in self.roster.iter_mut().enumerate() {
            let fields = entry
                .as_object_mut()
                .with_context(|| format!("Driver {} is not an object", slot + 1))?;
            ensure!(
                !fields.contains_key("grid_slot"),
                "Driver {}: the roster order is the starting grid; remove grid_slot",
                slot + 1
            );
            let id = fields
                .get("profile_id")
                .and_then(Value::as_str)
                .with_context(|| format!("Driver {} needs a profile_id", slot + 1))?;
            ensure!(
                reverserally_engine::profiles::valid_id(id) && ids.insert(id.to_owned()),
                "Driver {}: invalid or duplicate profile_id",
                slot + 1
            );
            if let Some(car) = fields.get("car") {
                let car = car
                    .as_str()
                    .with_context(|| format!("Driver {}: car must be a path", slot + 1))?;
                let car = resolve(base, Path::new(car))?;
                ensure!(
                    car.is_file(),
                    "Driver {}: missing car {}",
                    slot + 1,
                    car.display()
                );
                fields.insert("car".into(), json!(car));
            }
        }
        if let Some(qualifying) = self.qualifying {
            qualifying.validate()?;
        }
        if let Some(rally) = self.rally {
            rally.validate()?;
            ensure!(
                !rally.enabled
                    || (self.laps.is_some()
                        && !self.qualifying.is_some_and(QualifyingSettings::enabled)),
                "Rally stages race laps without qualifying"
            );
        }
        if let Some(points) = &self.points {
            points.validate()?;
        }
        if let Some(consumables) = self.consumables {
            consumables.validate()?;
        }
        if let Some(weather) = self.weather {
            weather.validate()?;
        }
        if let Some(lighting) = self.lighting {
            lighting.validate()?;
        }
        if let Some(choices) = self.race_setup {
            choices.validate()?;
        }
        Ok(())
    }

    /// Lay the request's rules over the player's race setup.
    pub fn apply(&self, settings: &mut reverserally_engine::settings::GameSettings) {
        let game = &mut settings.game;
        if let Some(choices) = self.race_setup {
            choices.apply(game);
        }
        game.reverse_track = self.reverse;
        game.qualifying = self.qualifying.unwrap_or_default();
        macro_rules! overlay {
            ($($field:ident),*) => {$(
                if let Some(value) = self.$field {
                    game.$field = value;
                }
            )*};
        }
        overlay!(
            weather,
            lighting,
            use_track_time,
            use_track_weather,
            rolling_start,
            slipstream,
            blue_flags,
            missed_checkpoints,
            rally,
            extended_starting_grid,
            extended_grid_wave_time
        );
        if let Some(points) = self.points {
            settings.points = points;
        }
        if let Some(consumables) = self.consumables {
            settings.consumables = consumables;
        }
    }
}

/// A path relative to the request's folder, absolute, or under the external
/// asset root through `${REVERSERALLY_EXTERNAL_ASSETS}/`.
fn resolve(base: &Path, path: &Path) -> Result<PathBuf> {
    let text = path.to_string_lossy();
    let path = match text
        .strip_prefix(EXTERNAL)
        .and_then(|rest| rest.strip_prefix(['/', '\\']))
    {
        Some(rest) => PathBuf::from(
            std::env::var_os("REVERSERALLY_EXTERNAL_ASSETS")
                .context("Set REVERSERALLY_EXTERNAL_ASSETS or use explicit paths")?,
        )
        .join(rest),
        None if text.starts_with(EXTERNAL) => bail!("Invalid path {text}"),
        None => base.join(path),
    };
    Ok(std::path::absolute(path)?)
}

/// What a race request ended as.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Completed,
    Abandoned,
    Failed,
}

impl Status {
    pub fn exit_code(self) -> i32 {
        match self {
            Self::Completed => 0,
            Self::Failed => 1,
            Self::Abandoned => 2,
        }
    }
}

/// The result file: the race's published snapshot when it finished, or why
/// it did not.
pub fn outcome(id: &str, result: Option<&Value>, error: Option<&str>) -> (Status, Value) {
    let status = match (result, error) {
        (Some(_), _) => Status::Completed,
        (None, Some(_)) => Status::Failed,
        (None, None) => Status::Abandoned,
    };
    let name = match status {
        Status::Completed => "completed",
        Status::Abandoned => "abandoned",
        Status::Failed => "failed",
    };
    (
        status,
        json!({"schema":RESULT_SCHEMA,"request_id":id,"status":name,
            "error":error.filter(|_| result.is_none()),"result":result}),
    )
}

/// Publish the result file atomically; an existing file is never replaced.
pub fn write_outcome(path: &Path, value: &Value) -> Result<()> {
    let mut bytes = serde_json::to_vec_pretty(value)?;
    bytes.push(b'\n');
    reverserally_engine::file_publish::write_new(path, &bytes)
        .with_context(|| format!("Cannot write race result {}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch() -> PathBuf {
        let path = std::env::temp_dir().join(format!(
            "rr-request-{}",
            reverserally_engine::profiles::new_id()
        ));
        std::fs::create_dir_all(path.join("tracks")).unwrap();
        std::fs::create_dir_all(path.join("cars")).unwrap();
        std::fs::write(path.join("tracks/test.trk"), b"track").unwrap();
        std::fs::write(path.join("cars/test.car"), b"car").unwrap();
        path
    }

    fn request(value: Value) -> Result<Request> {
        let directory = scratch();
        let path = directory.join("race.json");
        std::fs::write(&path, serde_json::to_vec(&value).unwrap()).unwrap();
        let result = Request::read(&path);
        std::fs::remove_dir_all(directory).unwrap();
        result
    }

    fn minimal() -> Value {
        json!({"schema":1,"request_id":"career-01","track":"tracks/test.trk","laps":3,
            "roster":[{"profile_id":"player","car":"cars/test.car","car_index":0}]})
    }

    #[test]
    fn requests_resolve_paths_against_their_folder_and_keep_left_out_rules_unset() {
        let parsed = request(minimal()).unwrap();
        assert!(parsed.track.is_absolute() && parsed.track.ends_with("tracks/test.trk"));
        let car = parsed.roster[0]["car"].as_str().unwrap();
        assert!(
            Path::new(car).is_absolute() && car.ends_with("test.car"),
            "{car}"
        );
        assert_eq!(parsed.laps, Some(3));
        assert!(parsed.weather.is_none() && parsed.points.is_none());
        let mut settings = reverserally_engine::settings::GameSettings::default();
        settings.game.slipstream = Slipstream::High;
        settings.game.qualifying.laps = 2;
        parsed.apply(&mut settings);
        assert_eq!(settings.game.slipstream, Slipstream::High);
        assert!(!settings.game.qualifying.enabled());
    }

    #[test]
    fn requests_reject_ambiguous_distance_unknown_fields_and_missing_driver_ids() {
        for (change, message) in [
            (json!({"schema":2}), "Unsupported race request schema"),
            (json!({"request_id":"bad id"}), "request_id"),
            (json!({"minutes":5}), "exactly one of laps"),
            (json!({"laps":0}), "exactly one of laps"),
            (json!({"track":"tracks/missing.trk"}), "Missing track"),
            (json!({"roster":[]}), "one to twenty-four"),
            (
                json!({"roster":[{"profile_id":"a","car":"cars/missing.car"}]}),
                "Driver 1: missing car",
            ),
            (json!({"roster":[{"car":"a.car"}]}), "needs a profile_id"),
            (
                json!({"roster":[{"profile_id":"a"},{"profile_id":"a"}]}),
                "duplicate profile_id",
            ),
            (
                json!({"roster":[{"profile_id":"a","grid_slot":0}]}),
                "remove grid_slot",
            ),
            (json!({"surprise":true}), "unknown field"),
        ] {
            let mut value = minimal();
            for (key, field) in change.as_object().unwrap() {
                value[key] = field.clone();
            }
            let error = format!("{:#}", request(value).unwrap_err());
            assert!(error.contains(message), "{message}: {error}");
        }
    }

    #[test]
    fn outcomes_name_their_status_and_exit_code() {
        let snapshot = json!({"result_id":"r1"});
        let (status, value) = outcome("career-01", Some(&snapshot), None);
        assert_eq!((status, status.exit_code()), (Status::Completed, 0));
        assert_eq!(value["result"], snapshot);
        let (status, value) = outcome("career-01", None, None);
        assert_eq!(
            (status.exit_code(), &value["status"]),
            (2, &json!("abandoned"))
        );
        let (status, value) = outcome("career-01", None, Some("Missing car"));
        assert_eq!(
            (status.exit_code(), &value["error"], &value["result"]),
            (1, &json!("Missing car"), &Value::Null)
        );
    }
}
