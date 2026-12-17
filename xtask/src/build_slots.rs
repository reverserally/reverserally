//! Pool of warm Cargo build directories so worktrees can compile concurrently,
//! with bounded per-checkout data (workspace artifacts and incremental state).
use anyhow::{Context, Result, ensure};
use std::{
    collections::{HashMap, HashSet},
    env, fs,
    path::{Path, PathBuf},
    process::Command,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

const SLOTS: &str = "REVERSERALLY_BUILD_SLOTS";
const CAP: &str = "REVERSERALLY_BUILD_CACHE_GIB";
const DEFAULT_SLOTS: usize = 2;
const DEFAULT_CAP_GIB: u64 = 32;
const GIB: u64 = 1 << 30;
/// Per-checkout entries not rebuilt for this long are removed regardless of size.
const MAX_AGE: Duration = Duration::from_secs(7 * 24 * 60 * 60);
/// Recently written entries may belong to a build that bypassed slot locking.
const GRACE: Duration = Duration::from_secs(60 * 60);
const PRUNE_INTERVAL: Duration = Duration::from_secs(60 * 60);
const PRUNE_STAMP: &str = ".reverserally-prune";
/// Slot 0. Direct Cargo commands keep Cargo's default per-checkout build dir.
const SHARED_BUILD_DIR: &str = "build.build-dir=\"{cargo-cache-home}/build/reverserally\"";

pub(super) struct Slot {
    _lock: fs::File,
    directory: PathBuf,
}

impl Slot {
    pub(super) fn directory(&self) -> &Path {
        &self.directory
    }
}

/// Lock the checkout's preferred slot, any free slot, or wait for the preferred one.
pub(super) fn acquire(root: &Path) -> Result<Slot> {
    let layout = Layout::query(root)?;
    let count = setting(SLOTS, DEFAULT_SLOTS as u64, 1..=16)? as usize;
    let cap = setting(CAP, DEFAULT_CAP_GIB, 1..=4096)? * GIB;
    let slot = lock_slot(&layout.build, count, &layout.target.join(".build-slot"))?;
    if let Err(error) = prune_if_due(&slot.directory, &layout.members, cap, SystemTime::now()) {
        eprintln!("xtask: Skipped build cache pruning: {error:#}");
    }
    Ok(slot)
}

fn lock_slot(base: &Path, count: usize, preference: &Path) -> Result<Slot> {
    let stored = fs::read_to_string(preference)
        .ok()
        .and_then(|text| text.trim().parse::<usize>().ok());
    let preferred = stored.filter(|index| *index < count).unwrap_or(0);
    let mut chosen = None;
    for index in std::iter::once(preferred).chain((0..count).filter(|i| *i != preferred)) {
        let file = open_lock(base, index)?;
        match file.try_lock() {
            Ok(()) => {
                chosen = Some((index, file));
                break;
            }
            Err(fs::TryLockError::WouldBlock) => {}
            Err(fs::TryLockError::Error(error)) => return Err(error.into()),
        }
    }
    let (index, file) = match chosen {
        Some(chosen) => chosen,
        None => {
            eprintln!("Waiting for a free ReverseRally build slot ({count} busy)");
            let file = open_lock(base, preferred)?;
            file.lock().context("Wait for a build slot")?;
            (preferred, file)
        }
    };
    if stored != Some(index) {
        // Affinity keeps this checkout's incremental state in one slot.
        let _ = preference
            .parent()
            .map_or(Ok(()), fs::create_dir_all)
            .and_then(|()| fs::write(preference, index.to_string()));
    }
    Ok(Slot {
        _lock: file,
        directory: slot_directory(base, index),
    })
}

struct Layout {
    build: PathBuf,
    target: PathBuf,
    members: HashSet<String>,
}

impl Layout {
    fn query(root: &Path) -> Result<Self> {
        let cargo = env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
        let output = Command::new(cargo)
            .current_dir(root)
            .args([
                "metadata",
                "--format-version",
                "1",
                "--no-deps",
                "--offline",
                "--config",
                SHARED_BUILD_DIR,
            ])
            .output()
            .context("Run cargo metadata")?;
        ensure!(
            output.status.success(),
            "cargo metadata failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        let metadata: serde_json::Value =
            serde_json::from_slice(&output.stdout).context("Parse cargo metadata")?;
        let path = |key: &str| {
            metadata[key]
                .as_str()
                .map(PathBuf::from)
                .with_context(|| format!("cargo metadata has no {key}"))
        };
        Ok(Self {
            build: path("build_directory")?,
            target: path("target_directory")?,
            members: metadata["packages"]
                .as_array()
                .context("cargo metadata has no packages")?
                .iter()
                .filter_map(|package| package["name"].as_str().map(str::to_owned))
                .collect(),
        })
    }
}

fn setting(name: &str, default: u64, range: std::ops::RangeInclusive<u64>) -> Result<u64> {
    let Some(value) = env::var_os(name).filter(|value| !value.is_empty()) else {
        return Ok(default);
    };
    let value = value
        .to_str()
        .and_then(|value| value.parse::<u64>().ok())
        .filter(|value| range.contains(value))
        .with_context(|| {
            format!(
                "{name} must be an integer from {} to {}",
                range.start(),
                range.end()
            )
        })?;
    Ok(value)
}

/// Slot 0 is the shared base directory; slot N is its sibling `NAME-N`.
fn slot_directory(base: &Path, index: usize) -> PathBuf {
    if index == 0 {
        return base.into();
    }
    let mut name = base.file_name().unwrap_or_default().to_owned();
    name.push(format!("-{index}"));
    base.with_file_name(name)
}

fn open_lock(base: &Path, index: usize) -> Result<fs::File> {
    let mut path = slot_directory(base, index).into_os_string();
    path.push(".lock");
    let path = PathBuf::from(path);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(&path)
        .with_context(|| format!("Open build slot lock {}", path.display()))
}

fn prune_if_due(
    directory: &Path,
    members: &HashSet<String>,
    cap: u64,
    now: SystemTime,
) -> Result<()> {
    if !directory.is_dir() {
        return Ok(());
    }
    let stamp = directory.join(PRUNE_STAMP);
    let now_seconds = now.duration_since(UNIX_EPOCH)?.as_secs();
    let last = fs::read_to_string(&stamp)
        .ok()
        .and_then(|text| text.trim().parse::<u64>().ok());
    if last.is_some_and(|last| now_seconds.saturating_sub(last) < PRUNE_INTERVAL.as_secs()) {
        return Ok(());
    }
    let summary = prune(directory, members, cap, now)?;
    fs::write(&stamp, now_seconds.to_string())?;
    if summary.removed > 0 {
        eprintln!(
            "xtask: Pruned {} stale build cache entries ({:.1} GiB) from {}; {:.1} GiB of per-checkout data remains",
            summary.removed,
            summary.freed as f64 / GIB as f64,
            directory.display(),
            summary.retained as f64 / GIB as f64
        );
    }
    for failure in summary.failures.iter().take(3) {
        eprintln!("xtask: Could not prune {failure}");
    }
    Ok(())
}

#[derive(Debug, Default)]
struct Summary {
    removed: usize,
    freed: u64,
    retained: u64,
    failures: Vec<String>,
}

/// One removable unit of per-checkout data. Cargo does not touch fresh
/// artifacts, so `used` is the last rebuild rather than the last read.
#[derive(Debug)]
struct Entry {
    paths: Vec<PathBuf>,
    used: SystemTime,
    bytes: u64,
}

impl Entry {
    fn new() -> Self {
        Self {
            paths: Vec::new(),
            used: UNIX_EPOCH,
            bytes: 0,
        }
    }

    fn add(&mut self, path: PathBuf) {
        self.used = self.used.max(newest_modification(&path));
        self.bytes += size(&path);
        self.paths.push(path);
    }
}

/// Remove workspace-member units and incremental state older than `MAX_AGE`,
/// then the least recently rebuilt entries until they fit within `cap`.
/// Dependencies from registries stay: fresh ones would look stale by age.
fn prune(
    directory: &Path,
    members: &HashSet<String>,
    cap: u64,
    now: SystemTime,
) -> Result<Summary> {
    let mut entries = Vec::new();
    for profile in profiles(directory)? {
        collect(&profile, members, &mut entries)?;
    }
    entries.sort_by_key(|entry| entry.used);
    let mut summary = Summary {
        retained: entries.iter().map(|entry| entry.bytes).sum(),
        ..Summary::default()
    };
    for entry in &entries {
        let age = now.duration_since(entry.used).unwrap_or_default();
        if age < GRACE || (age < MAX_AGE && summary.retained <= cap) {
            break;
        }
        match remove(entry) {
            Ok(()) => {
                summary.removed += 1;
                summary.freed += entry.bytes;
                summary.retained -= entry.bytes;
            }
            Err(error) => summary.failures.push(format!("{error:#}")),
        }
    }
    Ok(summary)
}

/// Cargo profile directories, including `<target triple>/<profile>`.
fn profiles(directory: &Path) -> Result<Vec<PathBuf>> {
    let mut profiles = Vec::new();
    for child in subdirectories(directory)? {
        if child.join(".fingerprint").is_dir() {
            profiles.push(child);
        } else {
            profiles.extend(
                subdirectories(&child)?
                    .into_iter()
                    .filter(|grandchild| grandchild.join(".fingerprint").is_dir()),
            );
        }
    }
    Ok(profiles)
}

fn collect(profile: &Path, members: &HashSet<String>, entries: &mut Vec<Entry>) -> Result<()> {
    let mut units: HashMap<String, Entry> = HashMap::new();
    // Fingerprints come first so removal invalidates a unit before its outputs.
    for path in children(&profile.join(".fingerprint"))? {
        if let Some((package, hash)) = unit(&path)
            && members.contains(package)
        {
            units
                .entry(hash.to_owned())
                .or_insert_with(Entry::new)
                .add(path.clone());
        }
    }
    for path in children(&profile.join("build"))? {
        if let Some((_, hash)) = unit(&path)
            && let Some(entry) = units.get_mut(hash)
        {
            entry.add(path.clone());
        }
    }
    for directory in ["deps", "examples"] {
        for path in children(&profile.join(directory))? {
            if let Some(hash) = artifact_hash(&path)
                && let Some(entry) = units.get_mut(hash)
            {
                entry.add(path.clone());
            }
        }
    }
    entries.extend(units.into_values());
    for path in subdirectories(&profile.join("incremental"))? {
        let mut entry = Entry::new();
        entry.add(path);
        entries.push(entry);
    }
    Ok(())
}

fn is_hash(text: &str) -> bool {
    text.len() == 16
        && text
            .bytes()
            .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
}

/// `<package>-<16 hex>` names used by `.fingerprint` and `build`.
fn unit(path: &Path) -> Option<(&str, &str)> {
    let (package, hash) = path.file_name()?.to_str()?.rsplit_once('-')?;
    is_hash(hash).then_some((package, hash))
}

/// `[lib]<crate>-<16 hex>[.extension...]` names used by `deps` and `examples`.
fn artifact_hash(path: &Path) -> Option<&str> {
    let name = path.file_name()?.to_str()?;
    let stem = name.split_once('.').map_or(name, |(stem, _)| stem);
    let (_, hash) = stem.rsplit_once('-')?;
    is_hash(hash).then_some(hash)
}

fn children(directory: &Path) -> Result<Vec<PathBuf>> {
    match fs::read_dir(directory) {
        Ok(entries) => entries
            .map(|entry| Ok(entry?.path()))
            .collect::<std::io::Result<_>>()
            .with_context(|| format!("List {}", directory.display())),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(error) => Err(error).with_context(|| format!("List {}", directory.display())),
    }
}

fn subdirectories(directory: &Path) -> Result<Vec<PathBuf>> {
    Ok(children(directory)?
        .into_iter()
        .filter(|path| fs::symlink_metadata(path).is_ok_and(|metadata| metadata.is_dir()))
        .collect())
}

fn modified(path: &Path) -> SystemTime {
    fs::symlink_metadata(path)
        .and_then(|metadata| metadata.modified())
        .unwrap_or(UNIX_EPOCH)
}

/// Newest direct child, or the path itself when it is a file or empty directory.
fn newest_modification(path: &Path) -> SystemTime {
    match fs::read_dir(path) {
        Ok(entries) => entries
            .filter_map(|entry| entry.ok())
            .map(|entry| modified(&entry.path()))
            .max()
            .unwrap_or_else(|| modified(path)),
        Err(_) => modified(path),
    }
}

fn size(path: &Path) -> u64 {
    let Ok(metadata) = fs::symlink_metadata(path) else {
        return 0;
    };
    if !metadata.is_dir() {
        return metadata.len();
    }
    fs::read_dir(path)
        .map(|entries| {
            entries
                .filter_map(|entry| entry.ok())
                .map(|entry| size(&entry.path()))
                .sum()
        })
        .unwrap_or(0)
}

fn remove(entry: &Entry) -> Result<()> {
    for path in &entry.paths {
        let result = match fs::symlink_metadata(path) {
            Ok(metadata) if metadata.is_dir() => fs::remove_dir_all(path),
            Ok(_) => fs::remove_file(path),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(error) => Err(error),
        };
        // A partial removal is safe once the fingerprint is gone: Cargo rebuilds.
        result.with_context(|| path.display().to_string())?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const DAY: Duration = Duration::from_secs(24 * 60 * 60);

    struct Fixture {
        root: PathBuf,
        now: SystemTime,
    }

    impl Fixture {
        fn new(name: &str) -> Self {
            let root = env::temp_dir().join(format!(
                "rr-build-slots-{name}-{}-{}",
                std::process::id(),
                SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .unwrap()
                    .as_nanos()
            ));
            fs::create_dir_all(&root).unwrap();
            Self {
                root,
                now: SystemTime::now(),
            }
        }

        fn file(&self, relative: &str, bytes: usize, age: Duration) -> PathBuf {
            let path = self.root.join(relative);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(&path, vec![0; bytes]).unwrap();
            fs::File::options()
                .write(true)
                .open(&path)
                .unwrap()
                .set_modified(self.now - age)
                .unwrap();
            path
        }

        /// A workspace or registry unit with fingerprint, build and deps outputs.
        fn unit(&self, profile: &str, package: &str, hash: &str, age: Duration) {
            let name = package.replace('-', "_");
            self.file(
                &format!("{profile}/.fingerprint/{package}-{hash}/lib-{name}"),
                10,
                age,
            );
            self.file(
                &format!("{profile}/build/{package}-{hash}/build_script_build-{hash}.d"),
                10,
                age,
            );
            self.file(&format!("{profile}/deps/lib{name}-{hash}.rlib"), 1000, age);
            self.file(&format!("{profile}/deps/{name}-{hash}.d"), 10, age);
        }

        fn exists(&self, relative: &str) -> bool {
            self.root.join(relative).exists()
        }
    }

    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.root);
        }
    }

    fn members() -> HashSet<String> {
        ["reverserally-game".to_owned(), "xtask".to_owned()].into()
    }

    #[test]
    fn stale_workspace_units_and_incremental_state_go_while_dependencies_stay() {
        let fixture = Fixture::new("age");
        let old = 20 * DAY;
        fixture.unit("debug", "reverserally-game", "0123456789abcdef", old);
        fixture.unit("debug", "reverserally-game", "fedcba9876543210", DAY);
        fixture.unit("debug", "bevy_pbr", "00112233445566ff", old);
        fixture.unit(
            "x86_64-linux-android/release",
            "xtask",
            "aaaaaaaaaaaaaaaa",
            old,
        );
        fixture.file("debug/deps/reverserally_game.d", 10, old);
        fixture.file("debug/incremental/reverserally_game-old/s-a.lock", 10, old);
        fixture.file("debug/incremental/reverserally_game-new/s-b.lock", 10, DAY);

        let summary = prune(&fixture.root, &members(), 1 << 40, fixture.now).unwrap();

        assert_eq!(summary.removed, 3, "{summary:?}");
        assert!(summary.failures.is_empty());
        for gone in [
            "debug/.fingerprint/reverserally-game-0123456789abcdef",
            "debug/build/reverserally-game-0123456789abcdef",
            "debug/deps/libreverserally_game-0123456789abcdef.rlib",
            "debug/deps/reverserally_game-0123456789abcdef.d",
            "debug/incremental/reverserally_game-old",
            "x86_64-linux-android/release/deps/libxtask-aaaaaaaaaaaaaaaa.rlib",
        ] {
            assert!(!fixture.exists(gone), "{gone}");
        }
        for kept in [
            "debug/.fingerprint/reverserally-game-fedcba9876543210",
            "debug/deps/libreverserally_game-fedcba9876543210.rlib",
            "debug/deps/libbevy_pbr-00112233445566ff.rlib",
            "debug/.fingerprint/bevy_pbr-00112233445566ff",
            "debug/deps/reverserally_game.d",
            "debug/incremental/reverserally_game-new",
        ] {
            assert!(fixture.exists(kept), "{kept}");
        }
    }

    #[test]
    fn size_cap_removes_least_recently_rebuilt_entries_but_spares_recent_ones() {
        let fixture = Fixture::new("cap");
        fixture.file("debug/incremental/a-1/s.bin", 4000, 5 * DAY);
        fixture.file("debug/incremental/b-2/s.bin", 4000, 3 * DAY);
        fixture.file("debug/incremental/c-3/s.bin", 4000, 2 * DAY);
        fixture.file("debug/incremental/d-4/s.bin", 4000, Duration::from_secs(60));
        fixture.file("debug/.fingerprint/.keep", 0, DAY);

        let summary = prune(&fixture.root, &members(), 8000, fixture.now).unwrap();
        assert_eq!(summary.removed, 2, "{summary:?}");
        assert_eq!(summary.retained, 8000);
        assert!(!fixture.exists("debug/incremental/a-1"));
        assert!(!fixture.exists("debug/incremental/b-2"));
        assert!(fixture.exists("debug/incremental/c-3"));

        // Entries inside the grace period survive even when the cap is exceeded.
        let summary = prune(&fixture.root, &members(), 1, fixture.now).unwrap();
        assert_eq!(summary.removed, 1, "{summary:?}");
        assert!(fixture.exists("debug/incremental/d-4"));
    }

    #[test]
    fn pruning_is_throttled_by_a_stamp() {
        let fixture = Fixture::new("stamp");
        fixture.file("debug/.fingerprint/.keep", 0, DAY);
        fixture.file("debug/incremental/a-1/s.bin", 10, 30 * DAY);
        let now = fixture.now.duration_since(UNIX_EPOCH).unwrap().as_secs();
        fs::write(fixture.root.join(PRUNE_STAMP), now.to_string()).unwrap();
        prune_if_due(&fixture.root, &members(), GIB, fixture.now).unwrap();
        assert!(fixture.exists("debug/incremental/a-1"));
        prune_if_due(&fixture.root, &members(), GIB, fixture.now + PRUNE_INTERVAL).unwrap();
        assert!(!fixture.exists("debug/incremental/a-1"));
    }

    #[test]
    fn busy_preferred_slot_moves_the_checkout_to_a_free_slot_and_keeps_affinity() {
        let fixture = Fixture::new("select");
        let base = fixture.root.join("build").join("reverserally");
        let preference = fixture.root.join("target").join(".build-slot");
        // Another workload holds slot 0 through its own handle.
        let other = open_lock(&base, 0).unwrap();
        other.try_lock().unwrap();
        let slot = lock_slot(&base, 2, &preference).unwrap();
        assert_eq!(slot.directory(), slot_directory(&base, 1));
        assert_eq!(fs::read_to_string(&preference).unwrap(), "1");
        assert!(matches!(
            open_lock(&base, 1).unwrap().try_lock(),
            Err(fs::TryLockError::WouldBlock)
        ));
        drop(slot);
        drop(other);
        // With every slot free, the checkout returns to its recorded slot.
        let slot = lock_slot(&base, 2, &preference).unwrap();
        assert_eq!(slot.directory(), slot_directory(&base, 1));
        drop(slot);
        // A shrunken pool falls back to slot 0.
        let slot = lock_slot(&base, 1, &preference).unwrap();
        assert_eq!(slot.directory(), base);
        assert_eq!(fs::read_to_string(&preference).unwrap(), "0");
    }

    #[test]
    fn slots_and_locks_sit_beside_the_shared_build_dir() {
        let base = Path::new("cache").join("build").join("reverserally");
        assert_eq!(slot_directory(&base, 0), base);
        assert_eq!(
            slot_directory(&base, 2),
            Path::new("cache").join("build").join("reverserally-2")
        );
        assert_eq!(
            artifact_hash(Path::new("libbevy-0123456789abcdef.dll.lib")),
            Some("0123456789abcdef")
        );
        assert_eq!(artifact_hash(Path::new("reverserally_game.exe")), None);
        assert_eq!(
            unit(Path::new("native-lan-test-0123456789abcdef")),
            Some(("native-lan-test", "0123456789abcdef"))
        );
    }
}
