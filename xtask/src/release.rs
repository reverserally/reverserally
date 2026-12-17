//! `cargo xtask release X.Y.Z`: prepare the contents of release X's pull
//! request. It sets the package version from `X-dev` to `X`, builds that
//! release and lets it capture the fixtures it writes, then leaves everything
//! as working-tree changes. It never commits, tags, pushes or publishes; a
//! failure restores the tree it found.
use anyhow::{Context, Result, bail, ensure};
use std::{
    ffi::{OsStr, OsString},
    fs,
    path::{Path, PathBuf},
    process::Command,
};

pub(crate) const HELP: &str = "cargo xtask release X.Y.Z";

const FIXTURES: &str = "tests/fixtures";

/// A strict `MAJOR.MINOR.PATCH`.
fn parse(text: &str) -> Result<String> {
    let parts: Vec<_> = text.split('.').collect();
    ensure!(
        parts.len() == 3
            && parts.iter().all(|part| {
                !part.is_empty()
                    && part.bytes().all(|b| b.is_ascii_digit())
                    && (*part == "0" || !part.starts_with('0'))
                    && part.parse::<u16>().is_ok()
            }),
        "Expected a MAJOR.MINOR.PATCH release, found {text:?}"
    );
    Ok(text.to_owned())
}

/// The manifest and lockfile with the package version moved from
/// `release-dev` to `release`, refusing any other starting version.
fn set_version(manifest: &str, lock: &str, release: &str) -> Result<(String, String)> {
    let development = format!("version = \"{release}-dev\"");
    let package = manifest
        .split("\n[")
        .next()
        .context("Cargo.toml has no package section")?;
    let found = package
        .lines()
        .find_map(|line| line.trim().strip_prefix("version = "))
        .context("Cargo.toml has no package version")?;
    ensure!(
        package.lines().any(|line| line.trim() == development),
        "The package version is {found}; `release {release}` needs {release}-dev, so it cannot skip or repeat a release"
    );
    let manifest = manifest.replacen(&development, &format!("version = \"{release}\""), 1);
    let entry = format!("name = \"reverserally-game\"\n{development}\n");
    let normalized = lock.replace("\r\n", "\n");
    ensure!(
        normalized.matches(&entry).count() == 1,
        "Cargo.lock does not list reverserally-game {release}-dev; run a build to refresh it"
    );
    let mut updated = normalized.replacen(
        &entry,
        &format!("name = \"reverserally-game\"\nversion = \"{release}\"\n"),
        1,
    );
    // Keep the checkout's line endings.
    if lock.contains("\r\n") {
        updated = updated.replace('\n', "\r\n");
    }
    Ok((manifest, updated))
}

fn git(root: &Path, args: &[&str]) -> Result<String> {
    let output = Command::new("git")
        .current_dir(root)
        .env("GIT_OPTIONAL_LOCKS", "0")
        .args(args)
        .output()
        .context("Run git")?;
    ensure!(
        output.status.success(),
        "git {} failed: {}",
        args.join(" "),
        String::from_utf8_lossy(&output.stderr).trim()
    );
    Ok(String::from_utf8(output.stdout)?)
}

/// Fixture folders the capture wrote, by name.
fn captured(staging: &Path) -> Result<Vec<String>> {
    let mut names = Vec::new();
    if staging.exists() {
        for entry in fs::read_dir(staging)? {
            names.push(entry?.file_name().into_string().map_err(|name| {
                anyhow::anyhow!("Captured a fixture with a non-UTF-8 name {name:?}")
            })?);
        }
    }
    names.sort();
    Ok(names)
}

/// No `-dev` name or stamp may reach a release's fixtures.
fn check_release_fixtures(staging: &Path, release: &str) -> Result<()> {
    let names = captured(staging)?;
    for name in &names {
        ensure!(
            name == &format!("data-{release}"),
            "The release build captured {name}; expected data-{release}"
        );
    }
    let mut pending = vec![staging.to_path_buf()];
    while let Some(directory) = pending.pop() {
        for entry in fs::read_dir(&directory)? {
            let path = entry?.path();
            if path.is_dir() {
                pending.push(path);
            } else if path.extension().is_some_and(|e| e == "json") {
                let document: serde_json::Value = serde_json::from_slice(&fs::read(&path)?)
                    .with_context(|| format!("Read {}", path.display()))?;
                for field in ["schema_version", "schema"] {
                    ensure!(
                        !document[field]
                            .as_str()
                            .is_some_and(|v| v.ends_with("-dev")),
                        "{} carries a development stamp",
                        path.display()
                    );
                }
            }
        }
    }
    Ok(())
}

/// Everything `prepare` changed, undone in reverse on failure.
#[derive(Default)]
struct Undo {
    files: Vec<(PathBuf, Vec<u8>)>,
    created: Vec<PathBuf>,
}

impl Undo {
    fn write(&mut self, path: &Path, bytes: &[u8]) -> Result<()> {
        self.files.push((path.to_path_buf(), fs::read(path)?));
        fs::write(path, bytes).with_context(|| format!("Write {}", path.display()))
    }
    fn restore(self) {
        for path in self.created.iter().rev() {
            let _ = fs::remove_dir_all(path);
        }
        for (path, bytes) in self.files.iter().rev() {
            let _ = fs::write(path, bytes);
        }
    }
}

/// Set the release version, let `capture` write the release build's fixtures
/// into the staging folder it is given, check them, store them and remove
/// the release's `-dev` fixtures. Returns what changed, for the summary.
fn prepare(
    root: &Path,
    release: &str,
    status: &str,
    capture: impl FnOnce(&Path) -> Result<()>,
) -> Result<Vec<String>> {
    ensure!(
        status.trim().is_empty(),
        "The working tree has changes; commit or stash them before preparing a release:\n{}",
        status.trim_end()
    );
    let manifest_path = root.join("Cargo.toml");
    let lock_path = root.join("Cargo.lock");
    let (manifest, lock) = set_version(
        &fs::read_to_string(&manifest_path)?,
        &fs::read_to_string(&lock_path)?,
        release,
    )?;
    let fixtures = root.join(FIXTURES);
    let staging = root.join("target/release-fixtures").join(release);
    if staging.exists() {
        fs::remove_dir_all(&staging)?;
    }
    let mut undo = Undo::default();
    let result = (|| -> Result<Vec<String>> {
        undo.write(&manifest_path, manifest.as_bytes())?;
        undo.write(&lock_path, lock.as_bytes())?;
        let mut changes = vec![format!(
            "Cargo.toml and Cargo.lock: {release}-dev -> {release}"
        )];
        capture(&staging).context("The release build could not capture its fixtures")?;
        check_release_fixtures(&staging, release)?;
        for name in captured(&staging)? {
            let target = fixtures.join(&name);
            ensure!(
                !target.exists(),
                "{} already exists; release {release} was already captured",
                target.display()
            );
            fs::rename(staging.join(&name), &target)
                .with_context(|| format!("Store {}", target.display()))?;
            undo.created.push(target);
            changes.push(format!("Added {FIXTURES}/{name}"));
        }
        // The release replaces what its development builds stored.
        {
            let name = format!("data-{release}-dev");
            let path = fixtures.join(&name);
            if path.exists() {
                fs::remove_dir_all(&path).with_context(|| format!("Remove {}", path.display()))?;
                changes.push(format!("Removed {FIXTURES}/{name}"));
            }
        }
        Ok(changes)
    })();
    let _ = fs::remove_dir_all(&staging);
    match result {
        Ok(changes) => Ok(changes),
        Err(error) => {
            undo.restore();
            Err(error.context("Release preparation failed; the working tree is as it was"))
        }
    }
}

pub(super) fn execute(root: &Path, cargo: &OsStr, args: &[OsString]) -> Result<i32> {
    let release = match args {
        [version] => parse(version.to_str().context("Release is not valid UTF-8")?)?,
        _ => bail!("Usage: {HELP}"),
    };
    let status = git(root, &["status", "--porcelain", "--untracked-files=normal"])?;
    let changes = prepare(root, &release, &status, |staging| {
        let (code, executables) = super::build_binaries(
            cargo,
            root,
            &["reverserally-game"],
            &["--release".into()],
            None,
        )?;
        ensure!(code == 0, "Building release {release} failed");
        let data = staging.with_file_name(format!("{release}-data"));
        let output = Command::new(&executables[0])
            .current_dir(root)
            .arg("--mode")
            .arg("headless")
            .arg("--data-dir")
            .arg(&data)
            .arg("--capture-release-fixtures")
            .arg(staging)
            .status()
            .context("Start the release build")?;
        let _ = fs::remove_dir_all(&data);
        ensure!(output.success(), "The release build exited with {output}");
        Ok(())
    })?;
    for change in &changes {
        println!("{change}");
    }
    println!(
        "Review and commit these changes. After hosted verification passes on main, \
         dispatch Publish stable release with v{release}. The workflow creates the tag. \
         Move Cargo.toml to the following -dev version before the next change."
    );
    Ok(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    const MANIFEST: &str = "[package]\nname = \"reverserally-game\"\nversion = \"1.1.0-dev\"\nedition = \"2024\"\n\n[workspace]\nmembers = [\"xtask\"]\n\n[dependencies]\nfoo = { version = \"1.1.0-dev\" }\n";
    const LOCK: &str = "[[package]]\nname = \"foo\"\nversion = \"1.1.0-dev\"\n\n[[package]]\nname = \"reverserally-game\"\nversion = \"1.1.0-dev\"\ndependencies = [\n \"foo\",\n]\n";

    fn repository() -> PathBuf {
        let root = std::env::temp_dir().join(format!(
            "xtask-release-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(root.join(FIXTURES).join("data-1.1.0-dev/settings")).unwrap();
        fs::write(root.join("Cargo.toml"), MANIFEST).unwrap();
        fs::write(root.join("Cargo.lock"), LOCK).unwrap();
        root
    }

    #[test]
    fn releases_parse_strictly() {
        assert_eq!(parse("1.1.0").unwrap(), "1.1.0");
        for bad in [
            "1.1",
            "v1.1.0",
            "1.1.0-dev",
            "1.01.0",
            "1.1.0.1",
            "",
            "1.1.x",
        ] {
            assert!(parse(bad).is_err(), "{bad}");
        }
    }

    /// Seeds are stamped `-dev` for the release a `-dev` or candidate
    /// version develops, as the game stamps what it writes.
    #[test]
    fn development_and_candidate_versions_develop_their_release() {
        assert_eq!(crate::developing("1.1.0-dev"), Some("1.1.0"));
        assert_eq!(crate::developing("1.1.0-rc.1"), Some("1.1.0"));
        assert_eq!(crate::developing("1.1.0-rc.10"), Some("1.1.0"));
        for plain in [
            "1.1.0",
            "1.1.0-rc1",
            "1.1.0-rc.",
            "1.1.0-rc.0",
            "1.1.0-rc.1a",
        ] {
            assert_eq!(crate::developing(plain), None, "{plain}");
        }
    }

    #[test]
    fn only_the_matching_development_version_moves_to_its_release() {
        let (manifest, lock) = set_version(MANIFEST, LOCK, "1.1.0").unwrap();
        assert!(
            manifest.contains("[package]\nname = \"reverserally-game\"\nversion = \"1.1.0\"\n")
        );
        // Only the package's own entries change.
        assert!(manifest.contains("foo = { version = \"1.1.0-dev\" }"));
        assert!(lock.contains("name = \"foo\"\nversion = \"1.1.0-dev\""));
        assert!(lock.contains("name = \"reverserally-game\"\nversion = \"1.1.0\"\n"));
        for (release, reason) in [
            ("1.1.1", "needs 1.1.1-dev"),
            ("1.0.9", "cannot skip or repeat"),
        ] {
            let message = format!("{:#}", set_version(MANIFEST, LOCK, release).unwrap_err());
            assert!(message.contains(reason), "{message}");
        }
        // A release already cut cannot be cut again.
        let message = format!("{:#}", set_version(&manifest, &lock, "1.1.0").unwrap_err());
        assert!(
            message.contains("The package version is \"1.1.0\""),
            "{message}"
        );
        let message = format!(
            "{:#}",
            set_version(MANIFEST, "[[package]]\nname = \"other\"\n", "1.1.0").unwrap_err()
        );
        assert!(message.contains("Cargo.lock"), "{message}");
    }

    fn write_capture(staging: &Path, name: &str, stamp: &str) -> Result<()> {
        let folder = staging.join(name).join("settings");
        fs::create_dir_all(&folder)?;
        fs::write(
            folder.join("settings.json"),
            format!("{{\"schema_version\": \"{stamp}\"}}"),
        )?;
        Ok(())
    }

    #[test]
    fn a_release_stores_its_fixtures_and_replaces_its_development_ones() {
        let root = repository();
        let changes = prepare(&root, "1.1.0", "", |staging| {
            write_capture(staging, "data-1.1.0", "1.1.0")?;
            Ok(())
        })
        .unwrap();
        assert_eq!(changes.len(), 3, "{changes:?}");
        let fixtures = root.join(FIXTURES);
        assert!(fixtures.join("data-1.1.0/settings/settings.json").is_file());
        assert!(!fixtures.join("data-1.1.0-dev").exists());
        assert!(
            fs::read_to_string(root.join("Cargo.toml"))
                .unwrap()
                .contains("version = \"1.1.0\"\n")
        );
        assert!(!root.join("target/release-fixtures/1.1.0").exists());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_failed_or_unclean_release_leaves_the_tree_as_it_was() {
        let root = repository();
        let message = format!(
            "{:#}",
            prepare(&root, "1.1.0", " M src/main.rs\n", |_| Ok(())).unwrap_err()
        );
        assert!(message.contains("working tree has changes"), "{message}");
        assert!(message.contains("src/main.rs"), "{message}");
        for capture in [
            Box::new(|_: &Path| bail!("session did not finish"))
                as Box<dyn FnOnce(&Path) -> Result<()>>,
            Box::new(|staging: &Path| write_capture(staging, "data-1.1.0", "1.1.0-dev")),
            Box::new(|staging: &Path| write_capture(staging, "data-1.1.0-dev", "1.1.0-dev")),
        ] {
            let message = format!("{:#}", prepare(&root, "1.1.0", "", capture).unwrap_err());
            assert!(
                message.contains("the working tree is as it was"),
                "{message}"
            );
            assert_eq!(
                fs::read_to_string(root.join("Cargo.toml")).unwrap(),
                MANIFEST
            );
            assert_eq!(fs::read_to_string(root.join("Cargo.lock")).unwrap(), LOCK);
            assert!(!root.join(FIXTURES).join("data-1.1.0").exists());
            assert!(root.join(FIXTURES).join("data-1.1.0-dev").exists());
            assert!(!root.join("target/release-fixtures/1.1.0").exists());
        }
        // A fixture that is already stored is never replaced.
        fs::create_dir_all(root.join(FIXTURES).join("data-1.1.0")).unwrap();
        let message = format!(
            "{:#}",
            prepare(&root, "1.1.0", "", |staging| write_capture(
                staging,
                "data-1.1.0",
                "1.1.0"
            ))
            .unwrap_err()
        );
        assert!(message.contains("already captured"), "{message}");
        assert_eq!(
            fs::read_to_string(root.join("Cargo.toml")).unwrap(),
            MANIFEST
        );
        assert!(
            root.join(FIXTURES)
                .join("data-1.1.0")
                .read_dir()
                .unwrap()
                .next()
                .is_none()
        );
        fs::remove_dir_all(root).unwrap();
    }
}
