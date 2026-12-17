//! Replace an installation's shipped files with a verified staged package.
//!
//! The game swaps after its window closes. A journal lists every planned path
//! before anything moves, so a failed or interrupted swap is rolled back by
//! whichever build starts next. Only paths listed in the old or new
//! `package.json` move. Seeded settings and profiles are only created, and a
//! shipped file the tester changed is kept beside its replacement.
use super::{Manifest, PREVIOUS, STAGING, sha256_file};
use anyhow::{Context, Result, bail, ensure};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeSet,
    fs,
    path::{Path, PathBuf},
};

const JOURNAL: &str = "swap.json";
const MANIFEST: &str = "package.json";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum State {
    Swapping,
    Complete,
    RolledBack,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Operation {
    path: String,
    /// The installation had a file here; it moves to `previous` first.
    existed: bool,
    /// Put the staged file here. False removes a file the new package dropped.
    install: bool,
    /// A copy of a file the tester changed, kept beside it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    kept: Option<String>,
}

/// Every build reads journals written by earlier builds; keep this format.
#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Journal {
    schema: u32,
    /// Build identities, as `--version` prints them after the program name.
    pub from: String,
    pub to: String,
    pub state: State,
    operations: Vec<Operation>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

/// Seeded once by the package; an update creates them only when missing.
fn seeded(path: &str) -> bool {
    path == "settings/settings.json" || path.starts_with(PROFILES)
}

const PROFILES: &str = "settings/profiles/";

fn journal_path(root: &Path) -> PathBuf {
    root.join(super::DIRECTORY).join(JOURNAL)
}

fn write_journal(root: &Path, journal: &Journal) -> Result<()> {
    let mut bytes = serde_json::to_vec_pretty(journal)?;
    bytes.push(b'\n');
    let path = journal_path(root);
    crate::profiles::publish(&path, &bytes, !path.exists())
}

pub fn read_journal(root: &Path) -> Result<Option<Journal>> {
    let path = journal_path(root);
    if !path.try_exists()? {
        return Ok(None);
    }
    let journal: Journal = serde_json::from_slice(&crate::assets::records::read_bounded(
        &path,
        16 * 1024 * 1024,
    )?)
    .with_context(|| format!("Read update journal {}", path.display()))?;
    ensure!(
        journal.schema == 1,
        "Update journal {} has unknown schema {}; it is unchanged",
        path.display(),
        journal.schema
    );
    Ok(Some(journal))
}

fn move_file(from: &Path, to: &Path) -> Result<()> {
    if let Some(parent) = to.parent() {
        fs::create_dir_all(parent)?;
    }
    crate::file_publish::retry(|| fs::rename(from, to))
        .with_context(|| format!("Move {} to {}", from.display(), to.display()))
}

/// `name (edited VERSION).ext`, numbered when that name is taken.
fn kept_name(
    root: &Path,
    path: &str,
    version: &str,
    new: &Manifest,
    taken: &mut BTreeSet<String>,
) -> Result<String> {
    let (directory, name) = path.rsplit_once('/').map_or(("", path), |(d, n)| (d, n));
    let (stem, extension) = match name.rsplit_once('.') {
        Some((stem, extension)) if !stem.is_empty() => (stem, format!(".{extension}")),
        _ => (name, String::new()),
    };
    for attempt in 1u32..10_000 {
        let suffix = if attempt == 1 {
            format!(" (edited {version})")
        } else {
            format!(" (edited {version} {attempt})")
        };
        let candidate = format!("{stem}{suffix}{extension}");
        let candidate = if directory.is_empty() {
            candidate
        } else {
            format!("{directory}/{candidate}")
        };
        if !taken.contains(&candidate)
            && !new.files.contains_key(&candidate)
            && !root.join(&candidate).try_exists()?
        {
            taken.insert(candidate.clone());
            return Ok(candidate);
        }
    }
    bail!("No free name to keep the changed {path}")
}

fn current(path: &Path) -> Result<Option<String>> {
    match fs::symlink_metadata(path) {
        Ok(metadata) if metadata.is_file() => Ok(Some(sha256_file(path)?)),
        Ok(_) => bail!("{} is not a regular file", path.display()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e).with_context(|| format!("Inspect {}", path.display())),
    }
}

fn plan(root: &Path, old: &Manifest, new: &Manifest, version: &str) -> Result<Vec<Operation>> {
    let mut operations = Vec::new();
    let mut taken = BTreeSet::new();
    // Deleting a seeded profile never restores it, as with profiles::initialize.
    let profiles = root.join(PROFILES).join(".initialized").try_exists()?;
    let paths: BTreeSet<&String> = old.files.keys().chain(new.files.keys()).collect();
    for path in paths {
        let installed = current(&root.join(path))?;
        let wanted = new.files.get(path);
        if seeded(path) {
            if wanted.is_some() && installed.is_none() && !(profiles && path.starts_with(PROFILES))
            {
                operations.push(Operation {
                    path: path.clone(),
                    existed: false,
                    install: true,
                    kept: None,
                });
            }
            continue;
        }
        if wanted.is_some_and(|entry| installed.as_deref() == Some(entry.sha256.as_str()))
            || (wanted.is_none() && installed.is_none())
        {
            continue;
        }
        let changed = installed.as_ref().is_some_and(|sha256| {
            old.files
                .get(path)
                .is_none_or(|entry| &entry.sha256 != sha256)
        });
        operations.push(Operation {
            path: path.clone(),
            existed: installed.is_some(),
            install: wanted.is_some(),
            kept: changed
                .then(|| kept_name(root, path, version, new, &mut taken))
                .transpose()?,
        });
    }
    // The manifest goes last: it describes what is installed.
    operations.push(Operation {
        path: MANIFEST.into(),
        existed: root.join(MANIFEST).try_exists()?,
        install: true,
        kept: None,
    });
    Ok(operations)
}

struct Folders {
    root: PathBuf,
    staging: PathBuf,
    previous: PathBuf,
}

impl Folders {
    fn new(root: &Path) -> Self {
        let directory = root.join(super::DIRECTORY);
        Self {
            root: root.to_path_buf(),
            staging: directory.join(STAGING),
            previous: directory.join(PREVIOUS),
        }
    }

    fn apply(&self, operation: &Operation) -> Result<()> {
        let target = self.root.join(&operation.path);
        if let Some(kept) = &operation.kept {
            fs::copy(&target, self.root.join(kept))
                .with_context(|| format!("Keep the changed {}", target.display()))?;
        }
        if operation.existed {
            move_file(&target, &self.previous.join(&operation.path))?;
        }
        if operation.install {
            move_file(&self.staging.join(&operation.path), &target)?;
        }
        Ok(())
    }

    /// Safe to repeat: each step checks where the files are now.
    fn undo(&self, operation: &Operation) -> Result<()> {
        let target = self.root.join(&operation.path);
        let saved = self.previous.join(&operation.path);
        let staged = self.staging.join(&operation.path);
        let placed = operation.install && !staged.try_exists()? && target.try_exists()?;
        if placed && (!operation.existed || saved.try_exists()?) {
            move_file(&target, &staged)?;
        }
        if operation.existed && saved.try_exists()? && !target.try_exists()? {
            move_file(&saved, &target)?;
        }
        if let Some(kept) = &operation.kept {
            let copy = self.root.join(kept);
            if copy.try_exists()?
                && target.try_exists()?
                && sha256_file(&copy)? == sha256_file(&target)?
            {
                fs::remove_file(&copy)?;
            }
        }
        Ok(())
    }

    fn undo_all(&self, operations: &[Operation]) -> Result<()> {
        for operation in operations.iter().rev() {
            self.undo(operation)?;
        }
        Ok(())
    }
}

/// Check every staged file against the package's manifest before swapping.
pub fn verify_staged(staging: &Path) -> Result<Manifest> {
    let manifest = Manifest::read(&staging.join(MANIFEST))?;
    for (path, entry) in &manifest.files {
        let file = staging.join(path);
        let metadata =
            fs::symlink_metadata(&file).with_context(|| format!("Missing staged {path}"))?;
        ensure!(
            metadata.is_file()
                && metadata.len() == entry.bytes
                && sha256_file(&file)? == entry.sha256,
            "Staged {path} does not match the signed package"
        );
    }
    Ok(manifest)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(not(test), expect(dead_code, reason = "failure injection for tests"))]
pub(super) enum Interrupt {
    /// Fail before this operation, as a locked file would.
    Fail(usize),
    /// Stop before this operation, as a crash or power loss would.
    Crash(usize),
}

/// Swap in `.update/staging`, rolling back on failure.
pub fn install(root: &Path, from: &str, to: &str) -> Result<()> {
    install_with(root, from, to, None)
}

pub(super) fn install_with(
    root: &Path,
    from: &str,
    to: &str,
    interrupt: Option<Interrupt>,
) -> Result<()> {
    ensure!(
        read_journal(root)?.is_none_or(|journal| journal.state != State::Swapping),
        "An earlier update has not been rolled back; restart the game"
    );
    let folders = Folders::new(root);
    let old = Manifest::read(&root.join(MANIFEST))
        .context("This installation has no valid package.json to update")?;
    let new = verify_staged(&folders.staging)?;
    let version = from.split('+').next().unwrap_or(from);
    match fs::remove_dir_all(&folders.previous) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
            return Err(e).context("Remove the files kept from the update before");
        }
        _ => (),
    }
    let operations = plan(root, &old, &new, version)?;
    let mut journal = Journal {
        schema: 1,
        from: from.into(),
        to: to.into(),
        state: State::Swapping,
        operations,
        error: None,
    };
    write_journal(root, &journal)?;
    for index in 0..journal.operations.len() {
        let result = match interrupt {
            Some(Interrupt::Crash(at)) if at == index => return Ok(()),
            Some(Interrupt::Fail(at)) if at == index => Err(anyhow::anyhow!("Injected failure")),
            _ => folders.apply(&journal.operations[index]),
        };
        if let Err(error) = result {
            let undone = folders.undo_all(&journal.operations[..=index]);
            journal.state = State::RolledBack;
            journal.error = Some(format!("{error:#}"));
            write_journal(root, &journal)?;
            undone.context("Roll back the failed update")?;
            return Err(error.context(format!("Update to {to} failed and was rolled back")));
        }
    }
    // Empty folders the package ships, such as replays/.
    for directory in staged_directories(&folders.staging)? {
        fs::create_dir_all(root.join(directory))?;
    }
    journal.state = State::Complete;
    write_journal(root, &journal)
}

fn staged_directories(staging: &Path) -> Result<Vec<PathBuf>> {
    let mut found = Vec::new();
    let mut pending = vec![PathBuf::new()];
    while let Some(relative) = pending.pop() {
        for entry in fs::read_dir(staging.join(&relative))? {
            let entry = entry?;
            if entry.file_type()?.is_dir() {
                let path = relative.join(entry.file_name());
                found.push(path.clone());
                pending.push(path);
            }
        }
    }
    Ok(found)
}

/// What startup found from an earlier update.
#[derive(Debug, PartialEq, Eq)]
pub enum Recovery {
    None,
    Updated {
        to: String,
    },
    RolledBack {
        to: String,
        error: String,
    },
    /// This process is the new build of a swap that was rolled back on disk.
    Restart,
}

/// Finish or undo an earlier swap. Runs at every desktop start.
pub fn recover(root: &Path, running: &str) -> Result<Recovery> {
    let Some(mut journal) = read_journal(root)? else {
        return Ok(Recovery::None);
    };
    let folders = Folders::new(root);
    let mut restart = false;
    if journal.state == State::Swapping {
        folders.undo_all(&journal.operations)?;
        journal.state = State::RolledBack;
        journal.error = Some("The update was interrupted".into());
        write_journal(root, &journal)?;
        restart = running == journal.to;
    }
    if restart {
        return Ok(Recovery::Restart);
    }
    let recovery = match journal.state {
        State::Complete if running == journal.to => Recovery::Updated {
            to: journal.to.clone(),
        },
        // Another build is running, such as a copy kept from before the update.
        State::Complete => return Ok(Recovery::None),
        State::RolledBack => Recovery::RolledBack {
            to: journal.to.clone(),
            error: journal.error.clone().unwrap_or_default(),
        },
        State::Swapping => unreachable!(),
    };
    super::remove_work(root)?;
    fs::remove_file(journal_path(root))?;
    Ok(recovery)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::collections::BTreeMap;

    pub(crate) fn package(root: &Path, files: &[(&str, &[u8])]) {
        let mut listed = BTreeMap::new();
        for (path, bytes) in files {
            let file = root.join(path);
            fs::create_dir_all(file.parent().unwrap()).unwrap();
            fs::write(&file, bytes).unwrap();
            listed.insert(
                path.to_string(),
                serde_json::json!({"bytes": bytes.len(), "sha256": crate::assets::sha256(bytes)}),
            );
        }
        let executable = if listed.contains_key("reverserally.exe") {
            "reverserally.exe"
        } else {
            "reverserally"
        };
        fs::write(
            root.join(MANIFEST),
            serde_json::to_vec_pretty(
                &serde_json::json!({"schema": 3, "executable": executable, "files": listed}),
            )
            .unwrap(),
        )
        .unwrap();
    }

    /// Every file outside `.update`, by relative path.
    pub(crate) fn tree(root: &Path) -> BTreeMap<String, Vec<u8>> {
        let mut found = BTreeMap::new();
        let mut pending = vec![root.to_path_buf()];
        while let Some(directory) = pending.pop() {
            for entry in fs::read_dir(directory).unwrap() {
                let path = entry.unwrap().path();
                let relative = path
                    .strip_prefix(root)
                    .unwrap()
                    .to_string_lossy()
                    .replace('\\', "/");
                if relative == super::super::DIRECTORY {
                    continue;
                }
                if path.is_dir() {
                    pending.push(path);
                } else {
                    found.insert(relative, fs::read(&path).unwrap());
                }
            }
        }
        found
    }

    const OLD: &str = "0.4.1+aaaaaaa";
    const NEW: &str = "0.5.0+bbbbbbb";

    /// An installation with player data and a staged update.
    fn installation() -> PathBuf {
        let root = std::env::temp_dir().join(format!("rr-swap-{}", crate::profiles::new_id()));
        package(
            &root,
            &[
                ("reverserally", b"old game"),
                ("README.md", b"old readme"),
                ("assets/cars/RR/a.car", b"old a"),
                ("assets/tracks/RR/t.track", b"same track"),
                ("removed.txt", b"dropped later"),
                ("settings/settings.json", b"seed"),
                ("settings/profiles/default-01.json", b"profile seed"),
                ("settings/profiles/.initialized", b"1\n"),
            ],
        );
        // The tester's data and edits.
        for (path, bytes) in [
            ("README.md", b"my notes".as_slice()),
            ("settings/settings.json", b"my settings"),
            ("assets/cars/RR/b.car", b"my own b"),
            ("assets/cars/mine.car", b"mine"),
            ("rr.sqlite", b"laps"),
            ("replays/race.rrr", b"replay"),
        ] {
            fs::create_dir_all(root.join(path).parent().unwrap()).unwrap();
            fs::write(root.join(path), bytes).unwrap();
        }
        fs::remove_file(root.join("settings/profiles/default-01.json")).unwrap();
        let staging = root.join(super::super::DIRECTORY).join(STAGING);
        package(
            &staging,
            &[
                ("reverserally", b"new game"),
                ("README.md", b"new readme"),
                ("assets/cars/RR/a.car", b"new a"),
                ("assets/cars/RR/b.car", b"new b"),
                ("assets/tracks/RR/t.track", b"same track"),
                ("added.txt", b"added"),
                ("settings/settings.json", b"new seed"),
                ("settings/profiles/default-01.json", b"new profile seed"),
                ("settings/profiles/.initialized", b"1\n"),
            ],
        );
        fs::create_dir_all(staging.join("assets/sounds")).unwrap();
        root
    }

    #[test]
    fn swap_replaces_only_listed_files_keeps_edits_and_never_reseeds() {
        let root = installation();
        install(&root, OLD, NEW).unwrap();
        let installed = tree(&root);
        let text = |path: &str| String::from_utf8(installed[path].clone()).unwrap();
        assert_eq!(text("reverserally"), "new game");
        assert_eq!(text("assets/cars/RR/a.car"), "new a");
        assert_eq!(text("assets/tracks/RR/t.track"), "same track");
        assert_eq!(text("added.txt"), "added");
        assert!(!installed.contains_key("removed.txt"));
        // Changed shipped files and the tester's own file at a newly shipped path.
        assert_eq!(text("README.md"), "new readme");
        assert_eq!(text("README (edited 0.4.1).md"), "my notes");
        assert_eq!(text("assets/cars/RR/b.car"), "new b");
        assert_eq!(text("assets/cars/RR/b (edited 0.4.1).car"), "my own b");
        // Seeds are only created when missing, and deleted profiles stay deleted.
        assert_eq!(text("settings/settings.json"), "my settings");
        assert!(!installed.contains_key("settings/profiles/default-01.json"));
        for (path, bytes) in [
            ("assets/cars/mine.car", "mine"),
            ("rr.sqlite", "laps"),
            ("replays/race.rrr", "replay"),
        ] {
            assert_eq!(text(path), bytes);
        }
        assert_eq!(
            Manifest::read(&root.join(MANIFEST)).unwrap().files["reverserally"].sha256,
            crate::assets::sha256(b"new game")
        );
        assert!(root.join("assets/sounds").is_dir());
        let previous = root.join(super::super::DIRECTORY).join(PREVIOUS);
        assert_eq!(
            fs::read(previous.join("reverserally")).unwrap(),
            b"old game"
        );
        assert_eq!(
            fs::read(previous.join("removed.txt")).unwrap(),
            b"dropped later"
        );
        assert_eq!(read_journal(&root).unwrap().unwrap().state, State::Complete);

        assert_eq!(
            recover(&root, NEW).unwrap(),
            Recovery::Updated { to: NEW.into() }
        );
        assert!(read_journal(&root).unwrap().is_none());
        assert!(!root.join(".update/staging").exists());
        assert!(previous.join("reverserally").exists());
        assert_eq!(recover(&root, NEW).unwrap(), Recovery::None);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_fresh_profile_folder_receives_the_seeds() {
        let root = installation();
        fs::remove_dir_all(root.join("settings")).unwrap();
        install(&root, OLD, NEW).unwrap();
        assert_eq!(
            fs::read(root.join("settings/settings.json")).unwrap(),
            b"new seed"
        );
        assert_eq!(
            fs::read(root.join("settings/profiles/default-01.json")).unwrap(),
            b"new profile seed"
        );
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn failed_and_interrupted_swaps_roll_back_at_every_step() {
        rolls_back_at_every_step(installation, OLD, NEW);
    }

    /// Fail or crash before each operation in turn; the installation must come
    /// back exactly as `installation` made it.
    fn rolls_back_at_every_step(installation: fn() -> PathBuf, old: &str, new: &str) {
        let original = tree(&installation());
        for index in 0.. {
            for (crash, running) in [(false, old), (true, old), (true, new)] {
                let root = installation();
                let interrupt = if crash {
                    Interrupt::Crash(index)
                } else {
                    Interrupt::Fail(index)
                };
                let result = install_with(&root, old, new, Some(interrupt));
                let journal = read_journal(&root).unwrap().unwrap();
                if journal.state == State::Complete {
                    assert_eq!(index, journal.operations.len());
                    fs::remove_dir_all(root).unwrap();
                    return;
                }
                if crash {
                    result.unwrap();
                    assert_eq!(journal.state, State::Swapping);
                } else {
                    assert!(format!("{:#}", result.unwrap_err()).contains("rolled back"));
                    assert_eq!(journal.state, State::RolledBack);
                    assert_eq!(tree(&root), original, "failure before operation {index}");
                }
                let recovery = recover(&root, running).unwrap();
                assert_eq!(tree(&root), original, "interrupt before operation {index}");
                if crash && running == new {
                    assert_eq!(recovery, Recovery::Restart);
                    // The restarted old game reports it and cleans up.
                    assert!(matches!(
                        recover(&root, old).unwrap(),
                        Recovery::RolledBack { .. }
                    ));
                } else {
                    let Recovery::RolledBack { to, error } = recovery else {
                        panic!("{recovery:?}");
                    };
                    assert_eq!(to, new);
                    assert!(!error.is_empty());
                }
                assert!(read_journal(&root).unwrap().is_none());
                assert!(!root.join(".update/staging").exists());
                fs::remove_dir_all(root).unwrap();
            }
        }
    }

    const PUBLISHED_OLD: &str = "0.5.0+aaaaaaa";
    const PUBLISHED_NEW: &str = "0.5.2+ccccccc";

    /// A published package's file list with synthetic contents, equal exactly
    /// where the published bytes are.
    fn published(manifest: &str) -> BTreeMap<String, Vec<u8>> {
        Manifest::parse(manifest.as_bytes())
            .unwrap()
            .files
            .into_iter()
            .map(|(path, entry)| {
                let bytes = format!("{path} {}", entry.sha256).into_bytes();
                (path, bytes)
            })
            .collect()
    }

    fn release_0_5_0() -> BTreeMap<String, Vec<u8>> {
        published(include_str!(
            "../../../../tests/fixtures/update-packages/windows-x64-0.5.0.json"
        ))
    }

    fn release_0_5_2() -> BTreeMap<String, Vec<u8>> {
        published(include_str!(
            "../../../../tests/fixtures/update-packages/windows-x64-0.5.2.json"
        ))
    }

    fn listed(files: &BTreeMap<String, Vec<u8>>) -> Vec<(&str, &[u8])> {
        files
            .iter()
            .map(|(path, bytes)| (path.as_str(), bytes.as_slice()))
            .collect()
    }

    /// Two published Windows packages with one intervening release skipped.
    fn installation_0_5_0() -> PathBuf {
        let root = std::env::temp_dir().join(format!("rr-swap-{}", crate::profiles::new_id()));
        package(&root, &listed(&release_0_5_0()));
        for (path, bytes) in [
            ("README.md", b"my notes".as_slice()),
            ("assets/tracks/RR/Aragon.track", b"my Aragon"),
            // Data upgrades rewrite settings and profiles in place.
            ("settings/settings.json", b"settings upgraded by 0.5.0"),
            ("settings/profiles/default-03.json", b"my driver"),
            ("assets/cars/Mine/mine.car", b"my car"),
            ("rr.sqlite", b"laps"),
            ("replays/race.rrr", b"replay"),
        ] {
            fs::create_dir_all(root.join(path).parent().unwrap()).unwrap();
            fs::write(root.join(path), bytes).unwrap();
        }
        fs::remove_file(root.join("settings/profiles/default-07.json")).unwrap();
        package(
            &root.join(super::super::DIRECTORY).join(STAGING),
            &listed(&release_0_5_2()),
        );
        root
    }

    #[test]
    fn a_published_0_5_0_installation_updates_straight_to_0_5_2() {
        let (old, new) = (release_0_5_0(), release_0_5_2());
        // The published packages share paths. The synthetic pair covers
        // additions and removals.
        assert!(old.keys().eq(new.keys()));
        let changed: Vec<&str> = new
            .iter()
            .filter(|(path, bytes)| !seeded(path) && old[*path] != **bytes)
            .map(|(path, _)| path.as_str())
            .collect();
        assert_eq!(
            changed,
            ["README.md", "assets/sounds/README.md", "reverserally.exe"]
        );
        for seed in [
            "settings/settings.json",
            "settings/profiles/default-01.json",
        ] {
            assert_ne!(old[seed], new[seed], "0.5.1 changed the {seed} seed");
        }

        let root = installation_0_5_0();
        let before = tree(&root);
        let staged = fs::read(root.join(".update/staging").join(MANIFEST)).unwrap();
        install(&root, PUBLISHED_OLD, PUBLISHED_NEW).unwrap();

        // Keep edits beside the replacements from the new package. Seeds,
        // the deleted profile and unlisted data stay as they were.
        let mut expected = before.clone();
        for (path, bytes) in &new {
            if !seeded(path) {
                expected.insert(path.clone(), bytes.clone());
            }
        }
        for (kept, bytes) in [
            ("README (edited 0.5.0).md", b"my notes".as_slice()),
            ("assets/tracks/RR/Aragon (edited 0.5.0).track", b"my Aragon"),
            (MANIFEST, &staged),
        ] {
            expected.insert(kept.into(), bytes.to_vec());
        }
        assert_eq!(tree(&root), expected);
        let previous = root.join(super::super::DIRECTORY).join(PREVIOUS);
        let replaced = [
            "README.md",
            "assets/sounds/README.md",
            "assets/tracks/RR/Aragon.track",
            "reverserally.exe",
            MANIFEST,
        ];
        assert_eq!(
            tree(&previous),
            BTreeMap::from(replaced.map(|path| (path.to_string(), before[path].clone())))
        );

        assert_eq!(
            recover(&root, PUBLISHED_NEW).unwrap(),
            Recovery::Updated {
                to: PUBLISHED_NEW.into()
            }
        );
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn an_interrupted_0_5_0_to_0_5_2_swap_rolls_back_at_every_step() {
        rolls_back_at_every_step(installation_0_5_0, PUBLISHED_OLD, PUBLISHED_NEW);
    }

    #[test]
    fn staged_files_that_differ_from_their_manifest_stop_the_swap_untouched() {
        let root = installation();
        let original = tree(&root);
        fs::write(
            root.join(".update/staging/assets/cars/RR/a.car"),
            b"tampered",
        )
        .unwrap();
        let error = install(&root, OLD, NEW).unwrap_err();
        assert!(format!("{error:#}").contains("does not match the signed package"));
        assert_eq!(tree(&root), original);
        assert!(read_journal(&root).unwrap().is_none());
        fs::remove_file(root.join(".update/staging/assets/cars/RR/a.car")).unwrap();
        assert!(install(&root, OLD, NEW).is_err());
        assert_eq!(tree(&root), original);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn journals_from_unknown_builds_are_left_alone() {
        let root = installation();
        fs::write(root.join(".update/swap.json"), br#"{"schema":2}"#).unwrap();
        assert!(recover(&root, OLD).is_err());
        assert_eq!(
            fs::read(root.join(".update/swap.json")).unwrap(),
            br#"{"schema":2}"#
        );
        fs::remove_dir_all(root).unwrap();
    }
}
