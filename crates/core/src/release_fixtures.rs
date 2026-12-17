//! Capture player data written by a release for upgrade tests.
use anyhow::{Context, Result, ensure};
use reverserally_engine::{
    data_migration::{self, SEASON, SEASON_TEMPLATE},
    release::{self, Release, Version},
};
use serde_json::{Value, json};
use std::{
    fs,
    path::{Path, PathBuf},
};

/// What this build writes, named as the fixture folders are.
fn written() -> Version {
    release::stamp(release::BUILD)
}

/// Whether this build's release changed a player data format.
fn data_changed() -> bool {
    data_migration::formats()
        .iter()
        .any(|format| format.current() == release::BUILD)
        || reverserally_engine::lap_database::schema::VERSION == release::BUILD
}

/// Stored fixture folders named `<prefix><version>`, oldest first.
pub fn stored(fixtures: &Path, prefix: &str) -> Result<Vec<(Version, PathBuf)>> {
    let mut found = Vec::new();
    for entry in fs::read_dir(fixtures).with_context(|| format!("Read {}", fixtures.display()))? {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().into_owned();
        // Folders whose suffix names no version are not stored fixtures.
        if let Some(version) = name
            .strip_prefix(prefix)
            .and_then(|v| Version::parse(v).ok())
        {
            found.push((version, entry.path()));
        }
    }
    found.sort();
    Ok(found)
}

/// Capture into `output` the fixtures of every format this build's release
/// changed, from the stored fixtures under `repository`. Prints what it wrote.
pub fn capture(repository: &Path, output: &Path) -> Result<()> {
    let fixtures = repository.join("tests/fixtures");
    ensure!(
        fixtures.is_dir(),
        "{} has no tests/fixtures; pass the repository as the working directory",
        repository.display()
    );
    fs::create_dir_all(output)?;
    let version = written();
    let mut captured = Vec::new();
    if data_changed() {
        let target = output.join(format!("data-{version}"));
        capture_data(&fixtures, &target)
            .with_context(|| format!("Capture {}", target.display()))?;
        captured.push(target);
    }
    println!(
        "{}",
        json!({"version": version, "data": data_changed(),
            "captured": captured})
    );
    Ok(())
}

fn files(root: &Path) -> Result<Vec<PathBuf>> {
    let mut found = Vec::new();
    let mut pending = vec![root.to_path_buf()];
    while let Some(directory) = pending.pop() {
        for entry in fs::read_dir(&directory)? {
            let path = entry?.path();
            if path.is_dir() {
                pending.push(path);
            } else {
                found.push(path.strip_prefix(root)?.to_path_buf());
            }
        }
    }
    found.sort();
    Ok(found)
}

/// JSON text of `root` as stored fixtures write it.
fn escaped(root: &Path) -> Result<String> {
    let text = serde_json::to_string(&root.to_string_lossy())?;
    Ok(text[1..text.len() - 1].to_owned())
}

/// Upgrade the newest stored data folder with this build and keep what it
/// wrote. Formats this build did not change keep their stored stamps.
fn capture_data(fixtures: &Path, target: &Path) -> Result<()> {
    let (source_version, source) = stored(fixtures, "data-")?
        .into_iter()
        .rfind(|(version, _)| *version <= written())
        .context("No stored data folder to start from")?;
    ensure!(
        !target.exists(),
        "{} already exists; nothing was captured",
        target.display()
    );
    let scratch = std::env::temp_dir().join(format!(
        "rr-release-data-{}",
        reverserally_engine::profiles::new_id()
    ));
    let result = (|| -> Result<()> {
        let root = escaped(&scratch)?;
        let names = files(&source)?;
        for name in &names {
            let (from, to) = (source.join(name), scratch.join(name));
            fs::create_dir_all(to.parent().context("Fixture file has no folder")?)?;
            if name.extension().is_some_and(|e| e == "json") {
                fs::write(&to, fs::read_to_string(&from)?.replace("@ROOT@", &root))?;
            } else {
                fs::copy(&from, &to)?;
            }
        }
        let report = data_migration::run(
            &scratch,
            &scratch.join("settings/settings.json"),
            &crate::VALIDATORS,
        )
        .with_context(|| format!("Upgrade the stored data folder {source_version}"))?;
        ensure!(report.skipped.is_empty(), "{:?}", report.skipped);
        for name in &names {
            let (from, to) = (scratch.join(name), target.join(name));
            fs::create_dir_all(to.parent().context("Fixture file has no folder")?)?;
            if name == Path::new(reverserally_engine::lap_database::FILE_NAME) {
                // One consistent file. A rollback journal lets checks open
                // the stored copy read-only without creating WAL companions.
                reverserally_engine::lap_database::schema::backup(&from, &to)?;
                rusqlite::Connection::open(&to)?.pragma_update(None, "journal_mode", "DELETE")?;
            } else if name.extension().is_some_and(|e| e == "json") {
                fs::write(&to, fs::read_to_string(&from)?.replace(&root, "@ROOT@"))?;
            } else {
                fs::copy(&from, &to)?;
            }
        }
        check_data(target, written())
    })();
    // Best-effort cleanup of temporary and partial output; `result` holds the error.
    let _ = fs::remove_dir_all(&scratch);
    if result.is_err() {
        let _ = fs::remove_dir_all(target);
    }
    result
}

/// Every file in a stored data folder carries the stamp the build of
/// `version` wrote; a release build's folder has no `-dev` stamp.
pub fn check_data(root: &Path, version: Version) -> Result<()> {
    let stamp =
        |release: Release| release::stamp_for(release, version.release, version.development);
    let mut documents = vec![
        (
            root.join("settings/settings.json"),
            &reverserally_engine::settings::FORMAT,
        ),
        (
            root.join("settings/car-setups.json"),
            &reverserally_engine::car_setups::FORMAT,
        ),
    ];
    for (directory, format) in [
        ("settings/profiles", &reverserally_engine::profiles::FORMAT),
        ("seasons", &SEASON),
        ("seasons/templates", &SEASON_TEMPLATE),
    ] {
        for entry in fs::read_dir(root.join(directory))? {
            let path = entry?.path();
            if path.extension().is_some_and(|e| e == "json") {
                documents.push((path, format));
            }
        }
    }
    for (path, format) in documents {
        let value: Value = serde_json::from_slice(&fs::read(&path)?)
            .with_context(|| format!("Read {}", path.display()))?;
        let found = data_migration::stamp(format.name, &value[format.field])?;
        let expected = stamp(format.as_of(version.release));
        ensure!(
            found == expected,
            "{} is stamped {found}; the build of {version} writes {expected}",
            path.display()
        );
    }
    let database = root.join(reverserally_engine::lap_database::FILE_NAME);
    let code = reverserally_engine::lap_database::schema::version(
        &rusqlite::Connection::open_with_flags(
            &database,
            rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
        )
        .with_context(|| format!("Open {}", database.display()))?,
    )?;
    let expected = stamp(
        reverserally_engine::lap_database::schema::steps()
            .rfind(|release| *release <= version.release)
            .unwrap_or(release::BASELINE),
    );
    ensure!(
        code == expected.code(),
        "{} is stamped {code}; the build of {version} writes {expected} ({})",
        database.display(),
        expected.code()
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stored_data_folders_carry_the_stamps_their_build_wrote() {
        let fixtures = Path::new(env!("GAME_ROOT")).join("tests/fixtures");
        let folders = stored(&fixtures, "data-").unwrap();
        assert_eq!(
            folders.first().map(|(v, _)| v.release),
            Some(release::BASELINE)
        );
        for (version, folder) in folders {
            // Only the release under development may have a development fixture.
            if version.development {
                assert!(
                    release::DEVELOPMENT && version.release == release::BUILD,
                    "Replace tests/fixtures/data-{version} with what release {} writes",
                    version.release
                );
            } else {
                assert!(
                    version.release < release::BUILD
                        || (version.release == release::BUILD && !release::DEVELOPMENT),
                    "tests/fixtures/data-{version} is ahead of this build"
                );
            }
            check_data(&folder, version).unwrap();
        }
    }
}
