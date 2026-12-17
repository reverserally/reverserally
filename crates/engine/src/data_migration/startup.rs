//! Startup upgrades of a data folder, with backups and all-or-nothing checks.
use super::{BACKUPS, Format, MARKER, SEASON, SEASON_TEMPLATE};
use anyhow::{Context, Result, ensure};
use serde_json::Value;
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
};

/// Typed checks for formats whose types live in the game binary. Builds without
/// seasons leave their files for a build that has them.
#[derive(Clone, Copy)]
pub struct Validators {
    pub season: Option<fn(Value) -> Result<()>>,
    pub template: Option<fn(Value) -> Result<()>>,
}

struct Document {
    format: &'static Format,
    path: PathBuf,
    /// Settings are needed to start; other files are reported by their readers.
    required: bool,
    limit: usize,
    validate: Box<dyn Fn(Value) -> Result<()>>,
}

fn json_files(directory: &Path) -> Result<Vec<PathBuf>> {
    let entries = match fs::read_dir(directory) {
        Ok(entries) => entries,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(e).with_context(|| format!("Read {}", directory.display())),
    };
    let mut files = Vec::new();
    for entry in entries {
        let entry = entry?;
        let path = entry.path();
        if entry.file_type()?.is_file()
            && path.extension().is_some_and(|e| e == "json")
            && !path
                .file_name()
                .is_some_and(|n| n.to_string_lossy().starts_with('.'))
        {
            files.push(path);
        }
    }
    files.sort();
    Ok(files)
}

fn documents(root: &Path, settings: &Path, validators: &Validators) -> Result<Vec<Document>> {
    let mut documents = vec![
        Document {
            format: &crate::settings::FORMAT,
            path: settings.to_path_buf(),
            required: true,
            limit: 65536,
            validate: Box::new(|value| {
                let settings: crate::settings::GameSettings = serde_json::from_value(value)?;
                settings.validate()
            }),
        },
        Document {
            format: &crate::car_setups::FORMAT,
            path: root.join("settings/car-setups.json"),
            required: false,
            limit: crate::car_setups::MAX_BYTES,
            validate: Box::new(|value| crate::car_setups::CarSetups::decode(value).map(drop)),
        },
    ];
    for path in json_files(&root.join("settings/profiles"))? {
        documents.push(Document {
            format: &crate::profiles::FORMAT,
            path,
            required: false,
            limit: crate::profiles::MAX_BYTES,
            validate: Box::new(|value| crate::profiles::decode_one(value).map(drop)),
        });
    }
    if let Some(season) = validators.season {
        for directory in ["seasons", "seasons/finished"] {
            for path in json_files(&root.join(directory))? {
                documents.push(Document {
                    format: &SEASON,
                    path,
                    required: false,
                    limit: 16 * 1024 * 1024,
                    validate: Box::new(season),
                });
            }
        }
    }
    if let Some(template) = validators.template {
        for path in json_files(&root.join("seasons/templates"))? {
            documents.push(Document {
                format: &SEASON_TEMPLATE,
                path,
                required: false,
                limit: 2 * 1024 * 1024,
                validate: Box::new(template),
            });
        }
    }
    Ok(documents)
}

/// What startup changed, for the log.
#[derive(Debug, Default)]
pub struct Report {
    pub migrated: Vec<PathBuf>,
    pub backup: Option<PathBuf>,
    /// Files left for their readers to report, such as data from a newer build.
    pub skipped: Vec<String>,
}

impl Report {
    pub fn lines(&self) -> Vec<String> {
        let mut lines: Vec<String> = self
            .migrated
            .iter()
            .map(|path| format!("Upgraded {}", path.display()))
            .collect();
        if let Some(backup) = &self.backup {
            lines.push(format!("Originals copied to {}", backup.display()));
        }
        lines.extend(self.skipped.iter().cloned());
        lines
    }
}

struct Pending {
    path: PathBuf,
    bytes: Vec<u8>,
}

/// Upgrade the data folder before anything else reads it.
///
/// Every upgraded file and database is computed and checked before anything is
/// written, and the originals are copied first. Any failure before publication
/// leaves every file as it was and names the file.
pub fn run(root: &Path, settings: &Path, validators: &Validators) -> Result<Report> {
    upgrade(root, documents(root, settings, validators)?)
}

fn upgrade(root: &Path, documents: Vec<Document>) -> Result<Report> {
    let mut report = Report::default();
    let mut pending = Vec::new();
    for document in documents {
        let bytes = match crate::assets::records::read_bounded(&document.path, document.limit) {
            Ok(bytes) => bytes,
            // Missing files are created later; unreadable ones are reported by their reader.
            Err(_) => continue,
        };
        let Ok(value) = serde_json::from_slice::<Value>(&bytes) else {
            continue;
        };
        let version = match document.format.version(&value) {
            Ok(version) => version,
            Err(error) if document.required => {
                return Err(error).with_context(|| format!("Read {}", document.path.display()));
            }
            Err(error) => {
                report
                    .skipped
                    .push(format!("Skipped {}: {error:#}", document.path.display()));
                continue;
            }
        };
        if !document.format.upgrades(version) {
            continue;
        }
        let path = document.path.clone();
        let upgraded = (|| -> Result<Option<Vec<u8>>> {
            let original = value.clone();
            let value = document.format.upgrade(value)?;
            // A repeated open step that changes nothing leaves the file alone.
            if value == original {
                return Ok(None);
            }
            (document.validate)(value.clone())?;
            let mut bytes = serde_json::to_vec_pretty(&value)?;
            bytes.push(b'\n');
            Ok(Some(bytes))
        })()
        .with_context(|| {
            format!(
                "Cannot upgrade {} from {} version {version}; no data files were changed",
                path.display(),
                document.format.name
            )
        })?;
        if let Some(bytes) = upgraded {
            pending.push(Pending { path, bytes });
        }
    }
    let database_path = root.join(crate::lap_database::FILE_NAME);
    let database = crate::lap_database::schema::plan(&database_path)?;
    let mut backup = None;
    if !pending.is_empty() || database.upgrades() {
        let directory = backup_directory(root)?;
        let copied = (|| -> Result<()> {
            for file in &pending {
                let target = directory.join(backup_name(root, &file.path));
                fs::create_dir_all(target.parent().context("Backup path has no folder")?)?;
                fs::copy(&file.path, &target)
                    .with_context(|| format!("Copy {}", file.path.display()))?;
            }
            if database.upgrades() {
                crate::lap_database::schema::backup(
                    &database_path,
                    &directory.join(crate::lap_database::FILE_NAME),
                )?;
            }
            Ok(())
        })();
        copied.with_context(|| {
            format!(
                "Cannot back up data into {} before upgrading; no data files were changed",
                directory.display()
            )
        })?;
        backup = Some(directory);
    }
    let staged = stage(&pending)?;
    let published = (|| -> Result<()> {
        database.apply(&database_path).with_context(|| {
            format!(
                "Cannot upgrade {}; it is unchanged",
                database_path.display()
            )
        })?;
        for (file, temp) in pending.iter().zip(&staged) {
            crate::file_publish::replace(temp, &file.path).with_context(|| {
                format!(
                    "Cannot replace {} with its upgraded copy{}",
                    file.path.display(),
                    backup
                        .as_ref()
                        .map(|b| format!("; the original is in {}", b.display()))
                        .unwrap_or_default()
                )
            })?;
            report.migrated.push(file.path.clone());
        }
        Ok(())
    })();
    // Published copies have moved; remove any left by a failure, which
    // `published` reports.
    for temp in &staged {
        let _ = fs::remove_file(temp);
    }
    published?;
    if database.upgrades() {
        report.migrated.push(database_path);
    }
    report.backup = backup;
    record_version(root)?;
    Ok(report)
}

/// Write each upgraded file beside its original; remove all of them on failure.
fn stage(pending: &[Pending]) -> Result<Vec<PathBuf>> {
    let mut staged = Vec::new();
    for file in pending {
        let result = (|| -> Result<PathBuf> {
            let parent = file.path.parent().context("Data file has no folder")?;
            ensure!(
                !fs::metadata(&file.path)?.permissions().readonly(),
                "File is read-only"
            );
            let temp = parent.join(format!(".upgrade-{}.tmp", crate::profiles::new_id()));
            let mut output = fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&temp)?;
            let written = output
                .write_all(&file.bytes)
                .and_then(|()| output.sync_all());
            drop(output);
            if let Err(error) = written {
                // Best-effort cleanup; the write error is returned.
                let _ = fs::remove_file(&temp);
                return Err(error.into());
            }
            Ok(temp)
        })();
        match result {
            Ok(temp) => staged.push(temp),
            Err(error) => {
                // Best-effort cleanup; the staging error is returned.
                for temp in &staged {
                    let _ = fs::remove_file(temp);
                }
                return Err(error).with_context(|| {
                    format!(
                        "Cannot stage the upgraded {}; no data files were changed",
                        file.path.display()
                    )
                });
            }
        }
    }
    Ok(staged)
}

fn backup_name(root: &Path, path: &Path) -> PathBuf {
    match path.strip_prefix(root) {
        Ok(relative) => relative.to_path_buf(),
        Err(_) => Path::new("external").join(path.file_name().unwrap_or_default()),
    }
}

/// `backups/<version>`, or a numbered sibling when that folder already exists.
fn backup_directory(root: &Path) -> Result<PathBuf> {
    let version = written_by(root)?;
    let parent = root.join(BACKUPS);
    for attempt in 1u32.. {
        let name = if attempt == 1 {
            version.clone()
        } else {
            format!("{version}-{attempt}")
        };
        let path = parent.join(name);
        if !path.try_exists()? {
            return Ok(path);
        }
    }
    unreachable!()
}

#[derive(serde::Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
struct Marker {
    game_version: String,
}

/// The newest game version that has started with this folder, including any
/// `-dev` suffix; `unknown` for a folder without a marker.
pub fn written_by(root: &Path) -> Result<String> {
    let path = root.join(MARKER);
    if !path.try_exists()? {
        return Ok("unknown".into());
    }
    let marker: Marker =
        serde_json::from_slice(&crate::assets::records::read_bounded(&path, 4096)?)
            .with_context(|| format!("Read {}", path.display()))?;
    semver::Version::parse(&marker.game_version)
        .with_context(|| format!("Read {}", path.display()))?;
    Ok(marker.game_version)
}

/// Record this build when it is newer than every build that used the folder.
fn record_version(root: &Path) -> Result<()> {
    let current = semver::Version::parse(crate::release::VERSION)?;
    let path = root.join(MARKER);
    if path.try_exists()? && semver::Version::parse(&written_by(root)?)? >= current {
        return Ok(());
    }
    let mut bytes = serde_json::to_vec_pretty(&Marker {
        game_version: current.to_string(),
    })?;
    bytes.push(b'\n');
    crate::profiles::publish(&path, &bytes, !path.exists())
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::release::{self, Release, Version};
    use serde_json::json;

    const FIXTURES: &str = concat!(env!("GAME_ROOT"), "/tests/fixtures");

    fn copy(source: &Path, target: &Path, root: &str) {
        fs::create_dir_all(target).unwrap();
        for entry in fs::read_dir(source).unwrap() {
            let entry = entry.unwrap();
            let path = entry.path();
            let destination = target.join(entry.file_name());
            if entry.file_type().unwrap().is_dir() {
                copy(&path, &destination, root);
            } else if path.extension().is_some_and(|e| e == "json") {
                let text = fs::read_to_string(&path).unwrap();
                fs::write(destination, text.replace("@ROOT@", root)).unwrap();
            } else {
                fs::copy(&path, destination).unwrap();
            }
        }
    }

    /// Every stored data folder, `tests/fixtures/data-<release>`, oldest first.
    pub(crate) fn stored_releases() -> Vec<Version> {
        let mut releases: Vec<_> = fs::read_dir(FIXTURES)
            .unwrap()
            .filter_map(|entry| {
                let name = entry.unwrap().file_name().into_string().ok()?;
                Version::parse(name.strip_prefix("data-")?).ok()
            })
            .collect();
        releases.sort();
        releases
    }

    /// A copy of the data folder `release` wrote, with its absolute paths
    /// pointing into the copy.
    pub(crate) fn release_fixture(release: Version) -> PathBuf {
        let root = std::env::temp_dir().join(format!("rr-data-{}", crate::profiles::new_id()));
        let escaped = serde_json::to_string(&root.to_string_lossy()).unwrap();
        copy(
            &Path::new(FIXTURES).join(format!("data-{release}")),
            &root,
            &escaped[1..escaped.len() - 1],
        );
        root
    }

    fn files(root: &Path) -> Vec<(PathBuf, Vec<u8>)> {
        let mut found = Vec::new();
        let mut pending = vec![root.to_path_buf()];
        while let Some(directory) = pending.pop() {
            for entry in fs::read_dir(directory).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    pending.push(path);
                } else {
                    let bytes = fs::read(&path).unwrap();
                    found.push((path.strip_prefix(root).unwrap().to_path_buf(), bytes));
                }
            }
        }
        found.sort();
        found
    }

    /// Seasons and templates are typed in the game binary; here they only
    /// need to be found and stamped.
    const ANY: Validators = Validators {
        season: Some(|_| Ok(())),
        template: Some(|_| Ok(())),
    };

    /// Every stored folder still upgrades to this build, skipped releases
    /// included, and a second start changes nothing.
    #[test]
    fn every_stored_release_upgrades_to_this_build_and_then_stays_unchanged() {
        for release in stored_releases() {
            let root = release_fixture(release);
            let settings = root.join("settings/settings.json");
            let database = root.join(crate::lap_database::FILE_NAME);
            let laps = || -> i64 {
                rusqlite::Connection::open(&database)
                    .unwrap()
                    .query_row("SELECT count(*) FROM laps", [], |row| row.get(0))
                    .unwrap()
            };
            let stored_laps = laps();
            let report = run(&root, &settings, &ANY).unwrap();
            assert!(report.skipped.is_empty(), "{report:?}");
            if release == release::stamp(release::BUILD) {
                // The folder this build would write needs nothing.
                assert!(report.migrated.is_empty(), "{release}: {report:?}");
            }
            assert_eq!(written_by(&root).unwrap(), crate::release::VERSION);
            assert_eq!(laps(), stored_laps);
            assert_eq!(
                crate::lap_database::schema::version(
                    &rusqlite::Connection::open(&database).unwrap()
                )
                .unwrap(),
                crate::lap_database::schema::stamp().code()
            );

            let preferences = crate::settings::read(&settings).unwrap();
            assert_eq!(preferences.schema_version, crate::settings::FORMAT.stamp());
            assert_eq!(
                crate::car_setups::CarSetups::load(&root.join("settings/car-setups.json"))
                    .unwrap()
                    .cars
                    .len(),
                1
            );
            let loaded = crate::profiles::load(&root.join("settings/profiles")).unwrap();
            assert!(loaded.warnings.is_empty(), "{:?}", loaded.warnings);
            assert_eq!(loaded.drivers.len(), 3);
            assert!(
                loaded
                    .drivers
                    .iter()
                    .any(|driver| driver.statistics.total_points > 0)
            );
            assert!(crate::lap_database::cameras::load_presets(&database).unwrap()[1].is_some());
            let writer =
                crate::lap_database::Writer::open(&database, crate::lap_database::test_context())
                    .unwrap();
            writer.flush().unwrap();
            drop(writer);

            // A second start changes nothing; SQLite manages its own companions.
            let documents = || -> Vec<_> {
                files(&root)
                    .into_iter()
                    .filter(|(path, _)| !path.to_string_lossy().contains("rr.sqlite"))
                    .collect()
            };
            let before = documents();
            let report = run(&root, &settings, &ANY).unwrap();
            assert!(report.migrated.is_empty() && report.backup.is_none());
            assert_eq!(documents(), before);
            assert_eq!(
                crate::lap_database::schema::plan(&database).unwrap(),
                crate::lap_database::schema::Plan::Nothing
            );
            fs::remove_dir_all(root).unwrap();
        }
    }

    /// Legacy builds numbered every format from 1 and left rr.sqlite
    /// at 0 to 2. Startup recognises each one, names it and changes nothing.
    #[test]
    fn data_from_before_0_5_0_is_refused_unchanged_with_its_file_named() {
        // A read-only look at a WAL database may add SQLite's own companions.
        let stored = |root: &Path| -> Vec<_> {
            files(root)
                .into_iter()
                .filter(|(path, _)| !path.to_string_lossy().starts_with("rr.sqlite-"))
                .collect()
        };
        let root = release_fixture(*stored_releases().last().unwrap());
        let settings = root.join("settings/settings.json");
        let stamp = |path: &Path, field: &str, version: Value| {
            let mut value: Value = serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
            value[field] = version;
            fs::write(path, serde_json::to_vec_pretty(&value).unwrap()).unwrap();
        };
        let old_documents = [
            (settings.clone(), "schema_version", 1),
            (root.join("settings/car-setups.json"), "schema_version", 1),
            (
                root.join("settings/profiles/default-01.json"),
                "schema_version",
                1,
            ),
            (
                root.join("seasons/season-1795243895745451439.json"),
                "schema",
                10,
            ),
            (
                root.join("seasons/templates/season-template-fixture.json"),
                "schema",
                9,
            ),
        ];
        for (path, field, old) in &old_documents {
            stamp(path, field, json!(old));
        }
        let database = root.join(crate::lap_database::FILE_NAME);
        rusqlite::Connection::open(&database)
            .unwrap()
            .pragma_update(None, "user_version", 0)
            .unwrap();
        let before = stored(&root);

        // Settings are needed to start.
        let message = format!("{:#}", run(&root, &settings, &ANY).unwrap_err());
        assert!(
            message.contains(&settings.display().to_string()),
            "{message}"
        );
        assert!(
            message.contains("settings version 1 is too old for this build"),
            "{message}"
        );
        assert!(
            message.contains("Move it out of the data folder"),
            "{message}"
        );
        assert_eq!(stored(&root), before);

        // So is the lap history.
        stamp(
            &settings,
            "schema_version",
            json!(crate::settings::FORMAT.stamp()),
        );
        let before = stored(&root);
        let message = format!("{:#}", run(&root, &settings, &ANY).unwrap_err());
        assert!(
            message.contains(&database.display().to_string()),
            "{message}"
        );
        assert!(
            message.contains("lap database version 0 is too old for this build"),
            "{message}"
        );
        assert_eq!(stored(&root), before);

        // Other files are left for their readers, which refuse them by name.
        fs::remove_file(&database).unwrap();
        let before = stored(&root);
        let report = run(&root, &settings, &ANY).unwrap();
        // Files later releases changed still upgrade beside them.
        for (path, _, _) in &old_documents[1..] {
            assert!(
                !report
                    .migrated
                    .iter()
                    .any(|m| m.ends_with(path.strip_prefix(&root).unwrap())),
                "{}: {:?}",
                path.display(),
                report.migrated
            );
        }
        for (path, _, old) in &old_documents[1..] {
            assert!(
                report.skipped.iter().any(|line| line
                    .contains(&*path.file_name().unwrap().to_string_lossy())
                    && line.contains(&format!("version {old} is too old for this build"))),
                "{}: {:?}",
                path.display(),
                report.skipped
            );
        }
        assert_eq!(report.skipped.len(), old_documents.len() - 1);
        let unchanged = |path: &Path| {
            let relative = path.strip_prefix(&root).unwrap();
            let stored = &before.iter().find(|(p, _)| p == relative).unwrap().1;
            assert_eq!(&fs::read(path).unwrap(), stored, "{}", path.display());
        };
        for (path, _, _) in &old_documents[1..] {
            unchanged(path);
        }
        let message = format!(
            "{:#}",
            crate::car_setups::CarSetups::load(&root.join("settings/car-setups.json")).unwrap_err()
        );
        assert!(message.contains("car-setups.json"), "{message}");
        assert!(message.contains("is too old for this build"), "{message}");
        let loaded = crate::profiles::load(&root.join("settings/profiles")).unwrap();
        assert!(
            loaded
                .warnings
                .iter()
                .any(|warning| warning.contains("default-01.json")
                    && warning.contains("is too old for this build")),
            "{:?}",
            loaded.warnings
        );
        assert!(
            !loaded
                .drivers
                .iter()
                .any(|driver| driver.id == "default-01")
        );
        for (path, _, _) in &old_documents[1..] {
            unchanged(path);
        }
        fs::remove_dir_all(root).unwrap();
    }

    fn rename_name(document: &mut serde_json::Map<String, Value>) -> Result<()> {
        let name = document.remove("name").context("Missing name")?;
        document.insert("title".into(), name);
        Ok(())
    }

    static TEST: Format = Format {
        name: "test",
        field: "schema_version",
        steps: &[(Release::new(9, 0, 0), rename_name)],
    };

    fn document(path: PathBuf, required: bool) -> Document {
        Document {
            format: &TEST,
            path,
            required,
            limit: 4096,
            validate: Box::new(|value| {
                ensure!(value["title"] != "invalid", "Invalid title");
                Ok(())
            }),
        }
    }

    fn scratch() -> PathBuf {
        let root = std::env::temp_dir().join(format!("rr-upgrade-{}", crate::profiles::new_id()));
        fs::create_dir_all(root.join("a")).unwrap();
        fs::create_dir_all(root.join("b")).unwrap();
        fs::create_dir_all(root.join("settings")).unwrap();
        root
    }

    #[test]
    fn older_files_are_copied_into_a_backup_named_for_their_writer_then_upgraded() {
        let root = scratch();
        let one = root.join("a/one.json");
        let two = root.join("b/two.json");
        let current = root.join("b/current.json");
        fs::write(&one, br#"{"schema_version":"0.5.0","name":"first"}"#).unwrap();
        fs::write(&two, br#"{"schema_version":"0.5.0","name":"second"}"#).unwrap();
        fs::write(&current, br#"{"schema_version":"9.0.0","title":"kept"}"#).unwrap();
        fs::write(root.join(MARKER), br#"{"game_version":"0.5.0"}"#).unwrap();
        let report = upgrade(
            &root,
            vec![
                document(one.clone(), true),
                document(two.clone(), false),
                document(current.clone(), false),
            ],
        )
        .unwrap();
        assert_eq!(report.migrated, [one.clone(), two.clone()]);
        let backup = root.join("backups/0.5.0");
        assert_eq!(report.backup.as_deref(), Some(backup.as_path()));
        assert_eq!(
            fs::read(backup.join("a/one.json")).unwrap(),
            br#"{"schema_version":"0.5.0","name":"first"}"#
        );
        assert_eq!(
            fs::read(backup.join("b/two.json")).unwrap(),
            br#"{"schema_version":"0.5.0","name":"second"}"#
        );
        assert!(!backup.join("b/current.json").exists());
        let upgraded: Value = serde_json::from_slice(&fs::read(&one).unwrap()).unwrap();
        assert_eq!(
            upgraded,
            json!({"schema_version": "9.0.0", "title": "first"})
        );
        assert_eq!(
            fs::read(&current).unwrap(),
            br#"{"schema_version":"9.0.0","title":"kept"}"#
        );
        assert!(report.lines().iter().any(|line| line.contains("backups")));

        // The next upgrade is named for the build that wrote the data, without
        // replacing an earlier backup of the same name.
        fs::write(root.join(MARKER), br#"{"game_version":"0.5.7"}"#).unwrap();
        fs::create_dir_all(root.join("backups/0.5.7")).unwrap();
        fs::write(&two, br#"{"schema_version":"0.5.0","name":"again"}"#).unwrap();
        let report = upgrade(&root, vec![document(two.clone(), false)]).unwrap();
        assert_eq!(
            report.backup.as_deref(),
            Some(root.join("backups/0.5.7-2").as_path())
        );
        assert_eq!(
            fs::read(root.join("backups/0.5.7-2/b/two.json")).unwrap(),
            br#"{"schema_version":"0.5.0","name":"again"}"#
        );
        // A folder last used by an older build records this one, including a
        // development build's suffix.
        fs::write(root.join(MARKER), br#"{"game_version":"0.0.1-dev"}"#).unwrap();
        record_version(&root).unwrap();
        assert_eq!(written_by(&root).unwrap(), crate::release::VERSION);
        fs::remove_file(root.join(MARKER)).unwrap();
        assert_eq!(written_by(&root).unwrap(), "unknown");
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_failed_upgrade_leaves_every_file_untouched_and_names_the_file() {
        for broken in [
            br#"{"schema_version":"0.5.0","name":"invalid"}"#.as_slice(),
            br#"{"schema_version":"0.5.0","title":"missing name"}"#.as_slice(),
        ] {
            let root = scratch();
            let good = root.join("a/good.json");
            let bad = root.join("b/bad.json");
            fs::write(&good, br#"{"schema_version":"0.5.0","name":"fine"}"#).unwrap();
            fs::write(&bad, broken).unwrap();
            let before = files(&root);
            let error = upgrade(
                &root,
                vec![document(good.clone(), true), document(bad.clone(), false)],
            )
            .unwrap_err();
            let message = format!("{error:#}");
            assert!(message.contains(&bad.display().to_string()), "{message}");
            assert!(message.contains("no data files were changed"), "{message}");
            assert_eq!(files(&root), before);
            fs::remove_dir_all(root).unwrap();
        }
    }

    #[test]
    fn newer_files_are_refused_unchanged() {
        let root = scratch();
        let required = root.join("a/settings.json");
        let optional = root.join("b/profile.json");
        let older = root.join("b/older.json");
        fs::write(&required, br#"{"schema_version":"9.0.1"}"#).unwrap();
        fs::write(&optional, br#"{"schema_version":"9.1.0"}"#).unwrap();
        fs::write(&older, br#"{"schema_version":"0.5.0","name":"x"}"#).unwrap();
        let before = files(&root);
        let error = upgrade(
            &root,
            vec![
                document(required.clone(), true),
                document(older.clone(), false),
            ],
        )
        .unwrap_err();
        let message = format!("{error:#}");
        assert!(
            message.contains(&required.display().to_string()),
            "{message}"
        );
        assert!(message.contains("newer ReverseRally build"), "{message}");
        assert_eq!(files(&root), before);

        // Other files are left for their readers to report.
        let report = upgrade(
            &root,
            vec![
                document(optional.clone(), false),
                document(older.clone(), false),
            ],
        )
        .unwrap();
        assert_eq!(report.migrated, [older]);
        assert_eq!(report.skipped.len(), 1);
        assert!(report.skipped[0].contains("newer ReverseRally build"));
        assert_eq!(
            fs::read(&optional).unwrap(),
            br#"{"schema_version":"9.1.0"}"#
        );
        fs::remove_dir_all(root).unwrap();
    }
}
