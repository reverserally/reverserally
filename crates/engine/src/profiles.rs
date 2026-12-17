//! Portable driver profiles. Runtime files are separate from the tracked seed.
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashSet,
    fs,
    io::Write,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

pub const DEFAULT_JSON: &str = include_str!("../../../settings/default-profiles.json");
pub const MAX_BYTES: usize = 16 * 1024 * 1024;

/// Add or edit only the step for the release under development.
/// Keep the tracked seed current.
pub const FORMAT: crate::data_migration::Format = crate::data_migration::Format {
    name: "profile",
    field: "schema_version",
    steps: &[
        (crate::release::Release::new(0, 5, 1), add_helmet_color),
        (crate::release::Release::new(0, 6, 3), add_folder),
    ],
};

/// The most characters a profile folder name may hold.
pub const FOLDER_CHARS: usize = 22;

/// Profiles without a helmet colour keep the classic helmet in their second colour.
pub fn add_helmet_color(document: &mut serde_json::Map<String, serde_json::Value>) -> Result<()> {
    document
        .entry("helmet_color")
        .or_insert(serde_json::Value::Null);
    Ok(())
}
/// Leave existing profiles outside folders.
pub fn add_folder(document: &mut serde_json::Map<String, serde_json::Value>) -> Result<()> {
    document
        .entry("folder")
        .or_insert_with(|| serde_json::Value::String(String::new()));
    Ok(())
}

static NEXT: AtomicU64 = AtomicU64::new(0);
pub fn new_id() -> String {
    format!(
        "{:032x}-{:x}-{:x}",
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos(),
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    )
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Driver {
    pub schema_version: crate::release::Version,
    pub id: String,
    pub name: String,
    pub short_name: String,
    pub car: PathBuf,
    pub car_index: u32,
    pub controller: String,
    #[serde(deserialize_with = "Option::deserialize")]
    pub skill: Option<u8>,
    pub pace: u8,
    pub consistency: u8,
    pub aggression: u8,
    pub bindings: [String; 4],
    #[serde(deserialize_with = "Option::deserialize")]
    pub recovery_binding: Option<String>,
    pub primary_color: [u8; 3],
    pub secondary_color: [u8; 3],
    /// Drawn on the helmet instead of the second colour when set.
    #[serde(deserialize_with = "Option::deserialize")]
    pub helmet_color: Option<[u8; 3]>,
    /// The folder the driver picker groups this profile under; empty for none.
    pub folder: String,
    pub statistics: crate::profile_stats::Statistics,
}

impl Driver {
    pub fn validate(&self) -> Result<()> {
        ensure!(
            self.schema_version == FORMAT.stamp(),
            "Unsupported profile schema"
        );
        ensure!(valid_id(&self.id), "Invalid profile ID");
        ensure!(
            !self.name.trim().is_empty()
                && self.name.chars().count() <= 40
                && !self.name.chars().any(char::is_control),
            "Driver names require 1..40 printable characters"
        );
        validate_short_name(&self.short_name)?;
        validate_folder(&self.folder)?;
        ensure!(
            match self.controller.as_str() {
                "human" => self.skill.is_none(),
                "ai" => self.skill.is_some_and(|s| s <= 200),
                _ => false,
            },
            "Invalid driver controller or skill"
        );
        validate_profile_keys(&self.bindings, self.recovery_binding.as_deref())?;
        ensure!(self.consistency <= 10, "AI consistency must be 0..10");
        ensure!((1..=10).contains(&self.pace), "AI pace must be 1..10");
        ensure!(
            (1..=10).contains(&self.aggression),
            "AI aggression must be 1..10"
        );
        self.statistics.validate()?;
        Ok(())
    }
}

pub fn validate_short_name(name: &str) -> Result<()> {
    ensure!(
        name.chars().count() == 3 && name.chars().all(|c| !c.is_control() && !c.is_whitespace()),
        "Driver short names require exactly 3 printable, non-space characters"
    );
    Ok(())
}

/// Empty, or up to [`FOLDER_CHARS`] printable characters without
/// surrounding spaces.
pub fn validate_folder(folder: &str) -> Result<()> {
    ensure!(
        folder.chars().count() <= FOLDER_CHARS
            && folder.trim() == folder
            && !folder.chars().any(char::is_control),
        "Driver folders require up to {FOLDER_CHARS} printable characters without surrounding spaces"
    );
    Ok(())
}

pub fn default_bindings() -> [String; 4] {
    ["ArrowUp", "ArrowDown", "ArrowLeft", "ArrowRight"].map(str::to_owned)
}

/// A separate human profile; never included in offline collections or statistics.
pub mod multiplayer {
    use super::*;
    pub fn read(directory: &Path) -> Result<Option<Driver>> {
        let path = directory.join("multiplayer.json");
        if !path.try_exists()? {
            return Ok(None);
        }
        let driver = read_one(&path)?;
        ensure!(
            driver.controller == "human",
            "Multiplayer profiles must be human"
        );
        Ok(Some(driver))
    }
    pub fn draft() -> Driver {
        let mut driver = defaults().expect("valid profile seed").remove(0);
        driver.id = "multiplayer".into();
        driver.recovery_binding = None;
        driver
    }
}
/// Canonical gamepad controls. Slots are one-based in saved binding tokens.
pub const GAMEPAD_CONTROLS: [&str; 31] = [
    "South",
    "East",
    "North",
    "West",
    "C",
    "Z",
    "LeftTrigger",
    "LeftTrigger2",
    "RightTrigger",
    "RightTrigger2",
    "Select",
    "Start",
    "Mode",
    "LeftThumb",
    "RightThumb",
    "DPadUp",
    "DPadDown",
    "DPadLeft",
    "DPadRight",
    "LeftStickX-",
    "LeftStickX+",
    "LeftStickY-",
    "LeftStickY+",
    "LeftZ-",
    "LeftZ+",
    "RightStickX-",
    "RightStickX+",
    "RightStickY-",
    "RightStickY+",
    "RightZ-",
    "RightZ+",
];

pub fn gamepad_binding(token: &str) -> Option<(usize, usize)> {
    let (slot, control) = token.strip_prefix("Pad")?.split_once(':')?;
    let number: usize = slot.parse().ok()?;
    if !(1..=crate::physics::world::MAX_DRIVERS).contains(&number) || slot != number.to_string() {
        return None;
    }
    Some((
        number - 1,
        GAMEPAD_CONTROLS.iter().position(|name| *name == control)?,
    ))
}

pub fn gamepad_bindings(slot: usize) -> [String; 4] {
    [
        "RightTrigger2",
        "LeftTrigger2",
        "LeftStickX-",
        "LeftStickX+",
    ]
    .map(|control| format!("Pad{}:{control}", slot + 1))
}

pub fn driving_binding_allowed(token: &str) -> bool {
    key_allowed(token) || gamepad_binding(token).is_some()
}
pub fn default_recovery_binding(id: &str) -> Option<String> {
    (id == "default-01").then(|| "KeyT".to_owned())
}
pub fn default_primary() -> [u8; 3] {
    [255, 110, 26]
}
pub fn default_secondary() -> [u8; 3] {
    [230, 235, 240]
}
pub fn key_allowed(name: &str) -> bool {
    matches!(
        name,
        "ArrowUp"
            | "ArrowDown"
            | "ArrowLeft"
            | "ArrowRight"
            | "Comma"
            | "Period"
            | "Slash"
            | "Semicolon"
            | "Quote"
            | "BracketLeft"
            | "BracketRight"
            | "Backslash"
            | "Backquote"
            | "Minus"
            | "Equal"
            | "ShiftLeft"
            | "ShiftRight"
            | "ControlLeft"
            | "ControlRight"
            | "AltLeft"
            | "AltRight"
            | "NumpadAdd"
            | "NumpadSubtract"
            | "NumpadMultiply"
            | "NumpadDivide"
            | "NumpadDecimal"
    ) || name.strip_prefix("Key").is_some_and(|s| {
        s.len() == 1
            && s.as_bytes()[0].is_ascii_uppercase()
            && !matches!(s, "C" | "H" | "O" | "R" | "Z")
    }) || name
        .strip_prefix("Digit")
        .or_else(|| name.strip_prefix("Numpad"))
        .is_some_and(|s| s.len() == 1 && s.as_bytes()[0].is_ascii_digit())
}
pub fn validate_bindings(bindings: &[String; 4]) -> Result<()> {
    let mut used = HashSet::new();
    for key in bindings {
        ensure!(
            driving_binding_allowed(key),
            "Unsupported or reserved driving binding: {key}"
        );
        ensure!(
            used.insert(key),
            "Each driving action needs a distinct binding"
        );
    }
    Ok(())
}
pub fn validate_profile_keys(bindings: &[String; 4], recovery: Option<&str>) -> Result<()> {
    validate_bindings(bindings)?;
    if let Some(key) = recovery {
        ensure!(
            driving_binding_allowed(key),
            "Unsupported or reserved recovery binding: {key}"
        );
        ensure!(
            !bindings.iter().any(|driving| driving == key),
            "Recovery and driving actions need distinct bindings"
        );
    }
    Ok(())
}
pub fn validate_human_keys<'a>(
    drivers: impl IntoIterator<Item = &'a Driver>,
    recovery_enabled: bool,
) -> Result<()> {
    let mut used = std::collections::HashMap::new();
    for d in drivers.into_iter().filter(|d| d.controller == "human") {
        let recovery = d.recovery_binding.as_ref().filter(|_| recovery_enabled);
        validate_profile_keys(&d.bindings, recovery.map(String::as_str))?;
        for key in d.bindings.iter().chain(recovery) {
            if let Some(previous) = used.insert(key, &d.name) {
                anyhow::bail!(
                    "{previous} and {} both use {key}; edit their keys before starting",
                    d.name
                );
            }
        }
    }
    Ok(())
}
pub fn valid_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 80 && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct DriverProfiles {
    pub profiles: Vec<Driver>,
}

pub fn validate_collection(drivers: &[Driver]) -> Result<()> {
    let mut ids = HashSet::new();
    let mut names = HashSet::new();
    for d in drivers {
        d.validate()?;
        ensure!(ids.insert(&d.id), "Duplicate profile ID");
        ensure!(
            names.insert(d.name.trim().to_lowercase()),
            "Driver names must be distinct"
        );
    }
    Ok(())
}
fn decode(bytes: &[u8]) -> Result<Vec<Driver>> {
    let selection: DriverProfiles = serde_json::from_slice(bytes)?;
    validate_collection(&selection.profiles)?;
    Ok(selection.profiles)
}

pub fn read(path: &Path) -> Result<Vec<Driver>> {
    Ok(load(path)?.drivers)
}

/// The tracked default profiles with this build's stamp.
pub fn defaults() -> Result<Vec<Driver>> {
    let mut seed: serde_json::Value = serde_json::from_str(DEFAULT_JSON)?;
    for profile in seed["profiles"]
        .as_array_mut()
        .context("Default profiles must be an array")?
    {
        FORMAT.seed(profile)?;
    }
    decode(&serde_json::to_vec(&seed)?)
}

pub struct Loaded {
    pub drivers: Vec<Driver>,
    pub warnings: Vec<String>,
}
/// Seed individual profiles once; deleting a profile never restores it.
pub fn initialize(directory: &Path) -> Result<()> {
    let marker = directory.join(".initialized");
    if marker.exists() {
        return Ok(());
    }
    fs::create_dir_all(directory)?;
    let seeds = defaults()?;
    for d in &seeds {
        let path = directory.join(format!("{}.json", d.id));
        if !path.exists() {
            publish(&path, &serde_json::to_vec_pretty(d)?, true)?;
        }
    }
    publish(&marker, b"1\n", true)
}
pub fn load(directory: &Path) -> Result<Loaded> {
    initialize(directory)?;
    let mut paths: Vec<_> = fs::read_dir(directory)?
        .filter_map(|e| {
            e.inspect_err(|error| {
                eprintln!(
                    "Skipping an unreadable entry in {}: {error}",
                    directory.display()
                )
            })
            .ok()
        })
        .map(|e| e.path())
        .filter(|p| {
            p.extension().is_some_and(|e| e == "json")
                && p.file_stem().is_some_and(|name| name != "multiplayer")
        })
        .collect();
    paths.sort();
    let mut loaded = Loaded {
        drivers: Vec::new(),
        warnings: Vec::new(),
    };
    match crate::profile_stats::recover(directory) {
        Ok(warnings) => loaded.warnings.extend(warnings),
        Err(e) => loaded.warnings.push(format!("Statistics recovery: {e:#}")),
    }
    let mut ids = HashSet::new();
    let mut names = HashSet::new();
    for path in paths {
        let result = (|| -> Result<Driver> {
            let driver = read_one(&path)?;
            ensure!(
                !ids.contains(&driver.id) && !names.contains(&driver.name.trim().to_lowercase()),
                "Duplicate profile ID or name"
            );
            Ok(driver)
        })();
        match result {
            Ok(d) => {
                ids.insert(d.id.clone());
                names.insert(d.name.trim().to_lowercase());
                loaded.drivers.push(d);
            }
            Err(e) => loaded.warnings.push(format!("{}: {e:#}", path.display())),
        }
    }
    Ok(loaded)
}
/// Decode an upgraded profile document.
pub fn decode_one(document: serde_json::Value) -> Result<Driver> {
    let driver: Driver = serde_json::from_value(document)?;
    driver.validate()?;
    Ok(driver)
}

pub fn read_one(path: &Path) -> Result<Driver> {
    let bytes = crate::assets::records::read_bounded(path, MAX_BYTES)?;
    let driver = decode_one(FORMAT.read(&bytes)?)?;
    ensure!(
        path.file_stem().is_some_and(|s| s == driver.id.as_str()),
        "Profile filename and ID differ"
    );
    Ok(driver)
}
pub(crate) fn lock(directory: &Path) -> Result<fs::File> {
    fs::create_dir_all(directory)?;
    let file = fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(directory.join(".store.lock"))?;
    file.try_lock()
        .context("Driver profiles are busy in another game instance; retry shortly")?;
    Ok(file)
}
pub fn save(directory: &Path, driver: &Driver) -> Result<()> {
    driver.validate()?;
    let _lock = lock(directory)?;
    let mut updated = driver.clone();
    let path = directory.join(format!("{}.json", driver.id));
    if path.exists() {
        updated.statistics = read_one(&path)?.statistics;
    }
    save_unlocked(directory, &updated)
}

/// A session only owns the controls. Keep the latest profile and statistics
/// under the same lock, and never recreate a profile deleted during a race.
pub fn save_controls(
    directory: &Path,
    id: &str,
    bindings: [String; 4],
    recovery: Option<String>,
) -> Result<Driver> {
    ensure!(valid_id(id), "Invalid profile ID");
    let _lock = lock(directory)?;
    let mut driver = read_one(&directory.join(format!("{id}.json")))?;
    ensure!(
        driver.controller == "human",
        "This profile is no longer human"
    );
    driver.bindings = bindings;
    driver.recovery_binding = recovery;
    save_unlocked(directory, &driver)?;
    Ok(driver)
}

pub(crate) fn save_unlocked(directory: &Path, driver: &Driver) -> Result<()> {
    driver.validate()?;
    fs::create_dir_all(directory)?;
    let path = directory.join(format!("{}.json", driver.id));
    let bytes = serde_json::to_vec_pretty(driver)?;
    if fs::read(&path).is_ok_and(|previous| previous == bytes) {
        return Ok(());
    }
    publish(&path, &bytes, !path.exists())
}
pub fn remove(directory: &Path, id: &str) -> Result<()> {
    let _lock = lock(directory)?;
    ensure!(valid_id(id), "Invalid profile ID");
    fs::remove_file(directory.join(format!("{id}.json")))?;
    Ok(())
}
pub fn publish(path: &Path, bytes: &[u8], create: bool) -> Result<()> {
    publish_with(path, bytes, create, |temp, destination| {
        if create {
            match crate::file_publish::create(temp, destination) {
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => Ok(()),
                result => result,
            }
        } else {
            // Windows scanners may briefly open a new JSON without delete sharing.
            // Retry replacement without removing the destination or losing the draft.
            crate::file_publish::retry(|| fs::rename(temp, destination))
        }
    })
}

// Keep staging, cleanup and error reporting on the real path while allowing
// tests to supply lock errors without depending on OS scheduling or scanners.
fn publish_with(
    path: &Path,
    bytes: &[u8],
    create: bool,
    operation: impl FnOnce(&Path, &Path) -> std::io::Result<()>,
) -> Result<()> {
    if path.exists() {
        ensure!(
            !fs::metadata(path)?.permissions().readonly(),
            "File is read-only: {}",
            path.display()
        );
    }
    let parent = path.parent().context("Missing parent directory")?;
    fs::create_dir_all(parent)?;
    let temp = parent.join(format!(".{}.tmp", new_id()));
    let result = (|| -> Result<()> {
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temp)
            .context("Create temporary profile")?;
        file.write_all(bytes).context("Write temporary profile")?;
        file.sync_all().context("Flush temporary profile")?;
        drop(file);
        operation(&temp, path).context(if create {
            "Publish new profile"
        } else {
            "Replace profile"
        })?;
        Ok(())
    })();
    // Publication moved or linked the stage; drop any leftover. `result`
    // carries the error.
    let _ = fs::remove_file(temp);
    result.with_context(|| format!("Save {}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn gamepad_bindings_save_and_validate_independent_human_controls() {
        let scratch = Scratch::new();
        let mut drivers = defaults().unwrap();
        drivers[0].bindings = gamepad_bindings(0);
        drivers[0].recovery_binding = Some("Pad1:South".into());
        drivers[1].controller = "human".into();
        drivers[1].skill = None;
        drivers[1].bindings = gamepad_bindings(1);
        validate_human_keys(&drivers, true).unwrap();
        save(&scratch.0, &drivers[0]).unwrap();
        assert_eq!(read(&scratch.0).unwrap()[0], drivers[0]);
        drivers[1].bindings = default_bindings();
        validate_human_keys(&drivers, true).unwrap();
        drivers[1].bindings = gamepad_bindings(0);
        assert!(validate_human_keys(&drivers, true).is_err());
        for (i, control) in GAMEPAD_CONTROLS.iter().enumerate() {
            assert_eq!(gamepad_binding(&format!("Pad24:{control}")), Some((23, i)));
        }
        for invalid in [
            "Pad0:South",
            "Pad25:South",
            "Pad01:South",
            "Pad+1:South",
            "Pad1:Other(0)",
            "Pad1:LeftStickX",
            "Pad1:Unknown",
        ] {
            assert!(!driving_binding_allowed(invalid), "{invalid}");
        }
        assert!(!key_allowed("Pad1:South"));
    }
    #[test]
    fn helmet_colors_are_optional_and_0_5_0_profiles_upgrade_without_one() {
        let mut drivers = defaults().unwrap();
        assert!(drivers.iter().all(|d| d.helmet_color.is_none()));
        let mut stored = serde_json::to_value(&drivers[1]).unwrap();
        stored.as_object_mut().unwrap().remove("helmet_color");
        stored["schema_version"] = "0.5.0".into();
        let upgraded = FORMAT.upgrade(stored).unwrap();
        assert_eq!(upgraded["helmet_color"], serde_json::Value::Null);
        let driver: Driver = serde_json::from_value(upgraded).unwrap();
        driver.validate().unwrap();
        assert_eq!(driver, drivers[1]);
        // A set colour persists, and rerunning the open step keeps it.
        drivers[1].helmet_color = Some([1, 2, 3]);
        let mut written = serde_json::to_value(&drivers[1]).unwrap();
        assert_eq!(
            serde_json::from_value::<Driver>(written.clone()).unwrap(),
            drivers[1]
        );
        written["schema_version"] = "0.5.1-dev".into();
        assert_eq!(
            FORMAT.upgrade(written).unwrap()["helmet_color"],
            serde_json::json!([1, 2, 3])
        );
    }
    #[test]
    fn folders_are_bounded_and_0_6_2_profiles_upgrade_into_none() {
        let mut drivers = defaults().unwrap();
        assert!(drivers.iter().all(|d| d.folder.is_empty()));
        let mut stored = serde_json::to_value(&drivers[1]).unwrap();
        stored.as_object_mut().unwrap().remove("folder");
        stored["schema_version"] = "0.6.2".into();
        let driver = decode_one(FORMAT.upgrade(stored).unwrap()).unwrap();
        assert_eq!(driver, drivers[1]);
        // A set folder persists, and rerunning the open step keeps it.
        drivers[1].folder = "Série 1 – 2026".into();
        drivers[1].validate().unwrap();
        let mut written = serde_json::to_value(&drivers[1]).unwrap();
        written["schema_version"] = "0.6.3-dev".into();
        assert_eq!(
            decode_one(FORMAT.upgrade(written).unwrap()).unwrap(),
            drivers[1]
        );
        drivers[1].folder = "x".repeat(FOLDER_CHARS);
        drivers[1].validate().unwrap();
        for invalid in [
            "x".repeat(FOLDER_CHARS + 1),
            " Leading".into(),
            "Trailing ".into(),
            "Tab\there".into(),
        ] {
            drivers[1].folder = invalid.clone();
            assert!(drivers[1].validate().is_err(), "{invalid:?}");
        }
    }
    #[test]
    fn driver_ratings_keep_their_own_defaults_and_bounds_on_disk() {
        let scratch = Scratch::new();
        let mut drivers = defaults().unwrap();
        assert!(
            drivers
                .iter()
                .all(|d| d.consistency == 10 && d.aggression == 5)
        );
        let driver = &mut drivers[1];
        assert_eq!(driver.pace, 5);
        let path = scratch.0.join(format!("{}.json", driver.id));
        for (consistency, aggression, pace) in [(0, 1, 10), (5, 10, 1), (10, 5, 5)] {
            driver.consistency = consistency;
            driver.aggression = aggression;
            driver.pace = pace;
            save(&scratch.0, driver).unwrap();
            assert_eq!(read_one(&path).unwrap(), *driver);
        }
        for (consistency, aggression, pace) in
            [(11, 5, 5), (10, 0, 5), (10, 11, 5), (10, 5, 0), (10, 5, 11)]
        {
            driver.consistency = consistency;
            driver.aggression = aggression;
            driver.pace = pace;
            assert!(driver.validate().is_err(), "{driver:?}");
        }
    }
    #[test]
    fn recovery_is_a_profile_binding_and_conflicts_with_driving_and_other_humans() {
        let mut drivers = defaults().unwrap();
        assert_eq!(drivers[0].recovery_binding.as_deref(), Some("KeyT"));
        assert_eq!(
            default_recovery_binding(&drivers[0].id),
            drivers[0].recovery_binding
        );
        assert!(
            crate::keybinds::Keybinds::default()
                .profile_conflicts(&drivers[0])
                .is_empty()
        );
        assert!(drivers[1..].iter().all(|d| d.recovery_binding.is_none()));
        drivers[0].bindings[0] = "KeyT".into();
        assert!(drivers[0].validate().is_err());
        assert!(key_allowed("KeyT"));
        assert!(validate_human_keys(&drivers, true).is_err());
        drivers[0].bindings[0] = "ArrowUp".into();
        validate_human_keys(&drivers, true).unwrap();
        drivers[1].controller = "human".into();
        drivers[1].skill = None;
        drivers[1].bindings = ["KeyW", "KeyS", "KeyA", "KeyD"].map(str::to_owned);
        drivers[1].recovery_binding = Some("KeyT".into());
        assert!(validate_human_keys(&drivers, true).is_err());
        validate_human_keys(&drivers, false).unwrap();
        drivers[1].recovery_binding = Some("Digit2".into());
        validate_human_keys(&drivers, true).unwrap();
        drivers[0].recovery_binding = Some("KeyW".into());
        assert!(validate_human_keys(&drivers, true).is_err());
        validate_human_keys(&drivers, false).unwrap();
        drivers[0].recovery_binding = None;
        validate_human_keys(&drivers, true).unwrap();
    }
    #[test]
    fn simultaneous_humans_need_distinct_physical_bindings() {
        let mut drivers = defaults().unwrap();
        drivers[1].controller = "human".into();
        drivers[1].skill = None;
        assert!(validate_human_keys(&drivers, true).is_err());
        drivers[1].bindings = ["KeyW", "KeyS", "KeyA", "KeyD"].map(str::to_owned);
        validate_human_keys(&drivers, true).unwrap();
        drivers[1].bindings[0] = "KeyR".into();
        assert!(drivers[1].validate().is_err());
    }
    struct Scratch(PathBuf);
    impl Scratch {
        fn new() -> Self {
            let s = Self(std::env::temp_dir().join(format!("rr-profiles-{}", new_id())));
            fs::create_dir(&s.0).unwrap();
            s
        }
    }
    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    #[test]
    fn short_names_require_three_characters_and_persist_independently() {
        let scratch = Scratch::new();
        let mut driver = defaults().unwrap().remove(0);
        for invalid in ["", "AB", "ABCD", "A B", " AB", "A\nB", "A\u{a0}B"] {
            driver.short_name = invalid.into();
            assert!(driver.validate().is_err(), "accepted {invalid:?}");
            assert!(save(&scratch.0, &driver).is_err());
        }
        for valid in ["XYZ", "ÅÖÄ", "aß3"] {
            driver.short_name = valid.into();
            save(&scratch.0, &driver).unwrap();
            let saved = read_one(&scratch.0.join(format!("{}.json", driver.id))).unwrap();
            assert_eq!(saved.short_name, valid);
            assert_eq!(saved.name, "Player");
        }
    }
    #[test]
    fn obsolete_collection_is_ignored_and_deleted_profiles_stay_deleted() {
        let s = Scratch::new();
        let dir = s.0.join("profiles");
        let mut d = defaults().unwrap();
        d[0].name = "Renamed".into();
        d[1].skill = Some(173);
        d[2].car = "mine.car".into();
        let bytes = serde_json::to_vec(&DriverProfiles {
            profiles: d.clone(),
        })
        .unwrap();
        fs::write(s.0.join("profiles.json"), &bytes).unwrap();
        assert_eq!(load(&dir).unwrap().drivers, defaults().unwrap());
        assert_eq!(fs::read(s.0.join("profiles.json")).unwrap(), bytes);
        for driver in &d {
            remove(&dir, &driver.id).unwrap();
        }
        assert!(load(&dir).unwrap().drivers.is_empty());
    }
    #[test]
    fn incomplete_profiles_are_rejected_without_rewriting() {
        let scratch = Scratch::new();
        let driver = defaults().unwrap().remove(0);
        let current = serde_json::to_value(&driver).unwrap();
        let path = scratch.0.join(format!("{}.json", driver.id));
        for field in [
            "schema_version",
            "id",
            "short_name",
            "skill",
            "pace",
            "consistency",
            "aggression",
            "bindings",
            "recovery_binding",
            "primary_color",
            "secondary_color",
            "statistics",
        ] {
            let mut old = current.clone();
            old.as_object_mut().unwrap().remove(field);
            let bytes = serde_json::to_vec(&old).unwrap();
            fs::write(&path, &bytes).unwrap();
            assert!(read_one(&path).is_err(), "accepted missing {field}");
            assert_eq!(fs::read(&path).unwrap(), bytes);
        }
        let mut empty_id = current;
        empty_id["id"] = serde_json::json!("");
        assert!(
            decode(&serde_json::to_vec(&serde_json::json!({"profiles": [empty_id]})).unwrap())
                .is_err()
        );
    }
    #[test]
    fn bad_files_are_preserved_and_do_not_hide_valid_profiles() {
        let s = Scratch::new();
        initialize(&s.0).unwrap();
        fs::write(s.0.join("broken.json"), b"bad").unwrap();
        let loaded = load(&s.0).unwrap();
        assert_eq!(loaded.drivers.len(), 25);
        assert_eq!(loaded.warnings.len(), 1);
        assert_eq!(fs::read(s.0.join("broken.json")).unwrap(), b"bad");
        assert!(remove(&s.0, "../escape").is_err());
    }
    #[test]
    fn save_controls_preserves_the_latest_profile_and_rejects_missing_or_ai_drivers() {
        let s = Scratch::new();
        let mut drivers = defaults().unwrap();
        let mut player = drivers.remove(0);
        player.name = "Renamed".into();
        player.statistics.epoch += 1;
        save(&s.0, &player).unwrap();
        let bindings = gamepad_bindings(1);
        let recovery = Some("Pad2:South".to_owned());
        let saved = save_controls(&s.0, &player.id, bindings.clone(), recovery.clone()).unwrap();
        player.bindings = bindings.clone();
        player.recovery_binding = recovery;
        assert_eq!(saved, player);
        assert_eq!(
            read_one(&s.0.join(format!("{}.json", player.id))).unwrap(),
            player
        );
        let ai = drivers.iter().find(|p| p.controller == "ai").unwrap();
        save(&s.0, ai).unwrap();
        assert!(save_controls(&s.0, &ai.id, bindings.clone(), None).is_err());
        assert!(save_controls(&s.0, "missing", bindings.clone(), None).is_err());
        assert!(!s.0.join("missing.json").exists());
        assert!(save_controls(&s.0, "../escape", bindings, None).is_err());
    }

    #[test]
    fn multiplayer_file_shares_directory_without_entering_the_offline_collection() {
        let s = Scratch::new();
        assert!(multiplayer::read(&s.0).unwrap().is_none());
        let profile = multiplayer::draft();
        save(&s.0, &profile).unwrap();
        let original = fs::read(s.0.join("multiplayer.json")).unwrap();
        let loaded = load(&s.0).unwrap();
        assert_eq!(loaded.drivers, defaults().unwrap());
        assert!(loaded.warnings.is_empty());
        assert_eq!(multiplayer::read(&s.0).unwrap(), Some(profile));
        for driver in &loaded.drivers {
            remove(&s.0, &driver.id).unwrap();
        }
        assert!(load(&s.0).unwrap().drivers.is_empty());
        assert_eq!(fs::read(s.0.join("multiplayer.json")).unwrap(), original);
        fs::write(s.0.join("multiplayer.json"), b"broken").unwrap();
        assert!(multiplayer::read(&s.0).is_err());
        assert!(load(&s.0).unwrap().warnings.is_empty());
        assert_eq!(fs::read(s.0.join("multiplayer.json")).unwrap(), b"broken");
    }
    #[test]
    fn rename_keeps_id_and_readonly_save_preserves_original() {
        let s = Scratch::new();
        let mut d = defaults().unwrap().remove(0);
        save(&s.0, &d).unwrap();
        let path = s.0.join(format!("{}.json", d.id));
        let original = fs::read(&path).unwrap();
        let mut p = fs::metadata(&path).unwrap().permissions();
        p.set_readonly(true);
        fs::set_permissions(&path, p.clone()).unwrap();
        d.name = "Different".into();
        assert!(save(&s.0, &d).is_err());
        assert_eq!(fs::read(&path).unwrap(), original);
        #[expect(
            clippy::permissions_set_readonly_false,
            reason = "restores write access to a test file it made read-only"
        )]
        {
            p.set_readonly(false);
        }
        fs::set_permissions(&path, p).unwrap();
        save(&s.0, &d).unwrap();
        assert_eq!(
            serde_json::from_slice::<Driver>(&fs::read(path).unwrap()).unwrap(),
            d
        );
    }

    fn staged_files(directory: &Path) -> Vec<PathBuf> {
        fs::read_dir(directory)
            .unwrap()
            .map(Result::unwrap)
            .map(|entry| entry.path())
            .filter(|path| path.extension().is_some_and(|extension| extension == "tmp"))
            .collect()
    }

    #[test]
    fn replacement_reuses_complete_stage_across_simulated_long_lock() {
        use std::{cell::Cell, io, time::Duration};
        let scratch = Scratch::new();
        let mut driver = defaults().unwrap().remove(0);
        save(&scratch.0, &driver).unwrap();
        let path = scratch.0.join(format!("{}.json", driver.id));
        let original = fs::read(&path).unwrap();
        driver.name = "Updated under simulated lock".into();
        let bytes = serde_json::to_vec_pretty(&driver).unwrap();
        let clock = Cell::new(Duration::ZERO);
        let mut attempts = 0;
        publish_with(&path, &bytes, false, |temp, destination| {
            crate::file_publish::retry_with_clock(
                || {
                    attempts += 1;
                    assert_eq!(staged_files(&scratch.0), [temp.to_owned()]);
                    assert_eq!(fs::read(temp).unwrap(), bytes);
                    assert_eq!(fs::read(destination).unwrap(), original);
                    if clock.get() < Duration::from_millis(1300) {
                        Err(io::Error::from_raw_os_error(if attempts % 2 == 0 {
                            5
                        } else {
                            32
                        }))
                    } else {
                        crate::file_publish::replace(temp, destination)
                    }
                },
                |delay| clock.set(clock.get() + delay),
                || clock.get(),
            )
        })
        .unwrap();
        assert!(attempts > 10);
        assert!(clock.get() >= Duration::from_millis(1300));
        assert_eq!(read_one(&path).unwrap(), driver);
        assert!(staged_files(&scratch.0).is_empty());
    }

    #[test]
    fn persistent_simulated_lock_preserves_profile_and_cleans_stage() {
        use std::{cell::Cell, io, time::Duration};
        for code in [5, 32] {
            let scratch = Scratch::new();
            let mut driver = defaults().unwrap().remove(0);
            save(&scratch.0, &driver).unwrap();
            let path = scratch.0.join(format!("{}.json", driver.id));
            let original = fs::read(&path).unwrap();
            driver.name = "Rejected under simulated lock".into();
            let bytes = serde_json::to_vec_pretty(&driver).unwrap();
            let clock = Cell::new(Duration::ZERO);
            let error = publish_with(&path, &bytes, false, |temp, destination| {
                crate::file_publish::retry_with_clock(
                    || {
                        assert_eq!(staged_files(&scratch.0), [temp.to_owned()]);
                        assert_eq!(fs::read(temp).unwrap(), bytes);
                        assert_eq!(fs::read(destination).unwrap(), original);
                        Err(io::Error::from_raw_os_error(code))
                    },
                    |delay| clock.set(clock.get() + delay),
                    || clock.get(),
                )
            })
            .unwrap_err();
            assert!(format!("{error:#}").contains("Replace profile"));
            assert!(error.chain().any(|e| {
                e.downcast_ref::<io::Error>()
                    .is_some_and(|e| e.raw_os_error() == Some(code))
            }));
            assert_eq!(clock.get(), Duration::from_secs(5));
            assert_eq!(fs::read(&path).unwrap(), original);
            assert!(staged_files(&scratch.0).is_empty());
        }
    }

    #[test]
    fn ordinary_replacement_preserves_fresh_statistics_in_stale_editor_draft() {
        let scratch = Scratch::new();
        let mut driver = defaults().unwrap().remove(0);
        driver.statistics.finishes[0] = 2;
        save(&scratch.0, &driver).unwrap();
        let mut draft = driver.clone();
        draft.name = "Edited name".into();
        draft.statistics = Default::default();
        save(&scratch.0, &draft).unwrap();
        driver.name = draft.name;
        assert_eq!(
            read_one(&scratch.0.join(format!("{}.json", driver.id))).unwrap(),
            driver
        );
        assert!(staged_files(&scratch.0).is_empty());
        drop(lock(&scratch.0).unwrap());
    }

    #[cfg(windows)]
    #[test]
    #[ignore = "real Windows lock timing stress; opt in serially, deterministic retry coverage runs by default"]
    fn replacement_reuses_staged_profile_and_recovers_after_a_long_lock() {
        use std::{
            os::windows::fs::OpenOptionsExt,
            time::{Duration, Instant},
        };
        let scratch = Scratch::new();
        let mut driver = defaults().unwrap().remove(0);
        driver.statistics.finishes[0] = 2;
        save(&scratch.0, &driver).unwrap();
        let path = scratch.0.join(format!("{}.json", driver.id));
        let original = fs::read(&path).unwrap();
        let reader = fs::OpenOptions::new()
            .read(true)
            .share_mode(0x1 | 0x2)
            .open(&path)
            .unwrap();
        driver.name = "Updated under lock".into();
        // An editor's stale statistics must not overwrite the current awards.
        let mut draft = driver.clone();
        draft.statistics = Default::default();
        let directory = scratch.0.clone();
        let worker = std::thread::spawn(move || save(&directory, &draft));
        let staged_files = || {
            fs::read_dir(&scratch.0)
                .unwrap()
                .map(Result::unwrap)
                .map(|entry| entry.path())
                .filter(|path| path.extension().is_some_and(|extension| extension == "tmp"))
                .collect::<Vec<_>>()
        };
        let deadline = Instant::now() + Duration::from_secs(3);
        let staged = loop {
            assert!(
                Instant::now() < deadline,
                "Profile save did not stage its file"
            );
            assert!(!worker.is_finished(), "Save returned while still locked");
            if let Some(path) = staged_files().into_iter().next() {
                break path;
            }
            std::thread::sleep(Duration::from_millis(1));
        };
        // Exceed the old one-second retry limit while keeping the destination
        // readable. All retries must use this one complete staged file.
        std::thread::sleep(Duration::from_millis(1300));
        assert!(
            !worker.is_finished(),
            "Save gave up before the settings retry limit"
        );
        assert_eq!(staged_files().as_slice(), std::slice::from_ref(&staged));
        assert_eq!(
            fs::read(&staged).unwrap(),
            serde_json::to_vec_pretty(&driver).unwrap()
        );
        assert_eq!(fs::read(&path).unwrap(), original);
        drop(reader);
        worker.join().unwrap().unwrap();
        assert_eq!(read_one(&path).unwrap(), driver);
        assert!(staged_files().is_empty());
        // Successful publication must release the profile-store lock too.
        drop(lock(&scratch.0).unwrap());
    }

    #[cfg(windows)]
    #[test]
    #[ignore = "real Windows lock timing stress; opt in serially, deterministic retry coverage runs by default"]
    fn persistent_replacement_lock_preserves_profile_and_cleans_staged_file() {
        use std::os::windows::fs::OpenOptionsExt;
        let scratch = Scratch::new();
        let mut driver = defaults().unwrap().remove(0);
        save(&scratch.0, &driver).unwrap();
        let path = scratch.0.join(format!("{}.json", driver.id));
        let original = fs::read(&path).unwrap();
        let reader = fs::OpenOptions::new()
            .read(true)
            .share_mode(0x1 | 0x2)
            .open(&path)
            .unwrap();
        driver.name = "Retry after unlock".into();
        let error = save(&scratch.0, &driver).unwrap_err();
        assert!(
            format!("{error:#}").contains("Replace profile"),
            "{error:#}"
        );
        assert!(error.chain().any(|cause| {
            cause
                .downcast_ref::<std::io::Error>()
                .is_some_and(|error| matches!(error.raw_os_error(), Some(5 | 32)))
        }));
        assert_eq!(fs::read(&path).unwrap(), original);
        assert!(
            fs::read_dir(&scratch.0)
                .unwrap()
                .map(Result::unwrap)
                .all(|entry| entry
                    .path()
                    .extension()
                    .is_none_or(|extension| extension != "tmp"))
        );
        drop(reader);
        save(&scratch.0, &driver).unwrap();
        assert_eq!(read_one(&path).unwrap(), driver);
    }
}
