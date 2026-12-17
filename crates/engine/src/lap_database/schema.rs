//! Release-stamped rr.sqlite layout in `PRAGMA user_version`.
//!
//! `user_version` stores the last layout change as [`Version::code`]. Refuse
//! databases older than [`BASELINE`] unchanged. To change the layout, edit
//! the step for the release under development and describe new columns in `LAYOUT`.
use crate::{
    data_migration::{Newer, Predates},
    release::{self, BASELINE, Release, Version},
};
use anyhow::{Context, Result, bail};
use rusqlite::{Connection, OpenFlags, Transaction};
use std::path::Path;

/// Must leave the layout unchanged when run on its own output: a database
/// stamped `-dev` for the step's release runs it again.
type Step = fn(&Transaction) -> Result<()>;

/// Steps keyed by the plain release they upgrade to, one per release, oldest
/// first, all after the baseline. A cut release's step never changes.
const STEPS: &[(Release, Step)] = &[];
/// The release that last changed the layout.
pub const VERSION: Release = match STEPS.last() {
    Some((release, _)) => *release,
    None => BASELINE,
};

/// The step targets, for checks over every versioned contract.
pub fn steps() -> impl DoubleEndedIterator<Item = Release> {
    STEPS.iter().map(|(release, _)| *release)
}

/// The stamp this build writes.
pub const fn stamp() -> Version {
    release::stamp(VERSION)
}

/// Tables and their columns; each writer creates its own tables lazily.
const LAYOUT: &[(&str, &str)] = &[
    (
        "sessions",
        "id, started_unix_ms, track_sha256, track_name, mode, run_source, resumed, context_json, rules_sha256, closed",
    ),
    (
        "laps",
        "id, session_id, participant_id, profile_id, driver_name, controller, ai_skill, effective_skill, peak_skill, car_name, car_path, car_index, car_sha256, lap_number, lap_ticks, start_tick, end_tick, start_sample_tick, completed_unix_ms, start_tyre_condition_raw, end_tyre_condition_raw, start_damage_raw, end_damage_raw, start_fuel_raw, end_fuel_raw, start_servicing, end_servicing, in_lap, out_lap, pit_service_ticks, pit_stops, partial_lap, first_lap, wet, weather_json, traffic_fraction, traffic_samples, excursion_seconds, tyre_grip, water_grip, sector_ticks",
    ),
    ("lap_ghosts", "lap_id, trajectory"),
    ("meshes", "sha256, mesh"),
    ("car_meshes", "car_sha256, mesh_sha256"),
    ("record_ghosts", "track_sha256, lap_id, record_json"),
    ("custom_cameras", "track_sha256, pose_json"),
    ("camera_presets", "slot, pose_json"),
    ("session_results", "result_id, session_id, snapshot_json"),
    (
        "result_events",
        "sequence, result_id, event, reason, created_unix_ms",
    ),
];

/// The raw `user_version`.
pub fn version(connection: &Connection) -> Result<u32> {
    Ok(connection.pragma_query_value(None, "user_version", |row| row.get(0))?)
}

fn has_tables(connection: &Connection) -> Result<bool> {
    Ok(connection.query_row(
        "SELECT EXISTS(SELECT 1 FROM sqlite_schema WHERE type IN ('table','view'))",
        [],
        |row| row.get(0),
    )?)
}

/// What a database's `user_version` says about it.
#[derive(Debug)]
enum Stamp {
    /// A new file no writer has created tables in yet.
    Empty,
    /// Older databases used 0 to 2 for `user_version`.
    Predates(u32),
    Version(Version),
}

fn read_stamp(connection: &Connection) -> Result<Stamp> {
    let found = version(connection)?;
    let baseline = Version {
        release: BASELINE,
        development: true,
    };
    Ok(if found == 0 && !has_tables(connection)? {
        Stamp::Empty
    } else if found < baseline.code() {
        Stamp::Predates(found)
    } else {
        Stamp::Version(
            Version::from_code(found)
                .with_context(|| format!("Invalid lap database version {found}"))?,
        )
    })
}

/// Only inspect tables that exist: each writer creates its own tables.
fn check_layout(connection: &Connection) -> Result<()> {
    for (table, columns) in LAYOUT {
        let exists: bool = connection.query_row(
            "SELECT EXISTS(SELECT 1 FROM sqlite_schema WHERE type='table' AND name=?1)",
            [table],
            |row| row.get(0),
        )?;
        if exists {
            connection.prepare(&format!("SELECT {columns} FROM {table} LIMIT 0"))?;
        }
    }
    Ok(())
}

const MOVE: &str = "With the game closed, move rr.sqlite and any rr.sqlite-wal and rr.sqlite-shm beside it \
                    out of the data folder together; the next start creates a new lap history";

fn incompatible(path: &Path) -> String {
    format!(
        "Incompatible lap database at {}: its tables differ from version {}. \
         Preserve/rename rr.sqlite and any -wal/-shm companions with the game closed, then restart to create a fresh database with this build",
        path.display(),
        stamp()
    )
}

fn predates(path: &Path, found: u32) -> anyhow::Error {
    anyhow::Error::new(Predates {
        name: "lap database",
        found: found.to_string(),
    })
    .context(format!("Cannot open {}. {MOVE}", path.display()))
}

fn newer(path: &Path, found: Version, supported: Version) -> anyhow::Error {
    anyhow::Error::new(Newer {
        name: "lap database",
        found: found.to_string(),
        supported,
    })
    .context(format!("Cannot open {}", path.display()))
}

/// A step runs for every later release, and for its own release again on a
/// database written while that release was under development.
fn runs(release: Release, found: Version) -> bool {
    release > found.release || (release == found.release && found.development)
}

fn target(steps: &[(Release, Step)]) -> Version {
    release::stamp(steps.last().map_or(BASELINE, |(release, _)| *release))
}

/// What startup must do to bring an existing database to this build's stamp.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Plan {
    /// Missing, new or already current.
    Nothing,
    /// Run the steps this stamp needs and restamp the database.
    Upgrade(Version),
}

impl Plan {
    /// Whether rows or tables change, which needs a backup first.
    pub fn upgrades(self) -> bool {
        self != Plan::Nothing
    }

    pub fn apply(self, path: &Path) -> Result<()> {
        apply(self, path, STEPS)
    }
}

fn apply(plan: Plan, path: &Path, steps: &[(Release, Step)]) -> Result<()> {
    if plan == Plan::Nothing {
        return Ok(());
    }
    let target = target(steps);
    let mut connection = Connection::open(path)?;
    connection.busy_timeout(std::time::Duration::from_secs(5))?;
    let transaction =
        connection.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    // Another instance may have upgraded it since the plan was made.
    match read_stamp(&transaction)? {
        Stamp::Empty => {}
        Stamp::Predates(found) => return Err(predates(path, found)),
        Stamp::Version(found) if found > target => return Err(newer(path, found, target)),
        Stamp::Version(found) => {
            for (release, step) in steps {
                if runs(*release, found) {
                    step(&transaction)
                        .with_context(|| format!("Upgrade lap database to {release}"))?;
                }
            }
        }
    }
    check_layout(&transaction)?;
    transaction.pragma_update(None, "user_version", target.code())?;
    transaction.commit()?;
    Ok(())
}

/// Inspect an existing database read-only before anything opens it for writing.
pub fn plan(path: &Path) -> Result<Plan> {
    plan_with(path, STEPS)
}

fn plan_with(path: &Path, steps: &[(Release, Step)]) -> Result<Plan> {
    if !path.try_exists()? {
        return Ok(Plan::Nothing);
    }
    let connection = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)
        .with_context(|| format!("Cannot open lap database {}", path.display()))?;
    let target = target(steps);
    match read_stamp(&connection).with_context(|| incompatible(path))? {
        Stamp::Empty => Ok(Plan::Nothing),
        Stamp::Predates(found) => Err(predates(path, found)),
        Stamp::Version(found) if found > target => Err(newer(path, found, target)),
        Stamp::Version(found) if found < target => Ok(Plan::Upgrade(found)),
        // This build's own development stamp re-runs its open step only when
        // the tables lag behind it, so ordinary starts make no backup.
        Stamp::Version(found) => match check_layout(&connection) {
            Ok(()) => Ok(Plan::Nothing),
            Err(_) if steps.iter().any(|(release, _)| runs(*release, found)) => {
                Ok(Plan::Upgrade(found))
            }
            Err(error) => Err(error).with_context(|| incompatible(path)),
        },
    }
}

/// Write a consistent copy, including committed WAL content, to a new file.
pub fn backup(path: &Path, target: &Path) -> Result<()> {
    if let Some(parent) = target.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let connection = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    connection.execute(
        "VACUUM INTO ?1",
        [target.to_str().context("Backup path must be UTF-8")?],
    )?;
    Ok(())
}

/// Every writer calls this in its schema transaction before creating tables.
/// A fresh file takes the current version; anything else must already be current.
pub(super) fn admit(transaction: &Transaction, path: &Path) -> Result<()> {
    let target = stamp();
    match read_stamp(transaction)? {
        Stamp::Empty => {
            transaction.pragma_update(None, "user_version", target.code())?;
            Ok(())
        }
        Stamp::Predates(found) => Err(predates(path, found)),
        Stamp::Version(found) if found > target => Err(newer(path, found, target)),
        Stamp::Version(found) if found == target => {
            check_layout(transaction).with_context(|| incompatible(path))
        }
        Stamp::Version(_) => bail!(
            "Lap database {} has not been upgraded to version {target}; restart the game to upgrade it",
            path.display()
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A copy of the stored database of the newest stored release.
    fn fixture() -> (std::path::PathBuf, std::path::PathBuf) {
        let release = *crate::data_migration::fixtures::stored_releases()
            .last()
            .unwrap();
        let source = crate::data_migration::fixtures::release_fixture(release);
        let path = source.join(super::super::FILE_NAME);
        // The game keeps its database in WAL mode; the stored copy has a
        // rollback journal so checks can read it without companions.
        Connection::open(&path)
            .unwrap()
            .pragma_update(None, "journal_mode", "WAL")
            .unwrap();
        (source, path)
    }

    fn set_version(path: &Path, version: u32) {
        Connection::open(path)
            .unwrap()
            .pragma_update(None, "user_version", version)
            .unwrap();
    }

    fn count(path: &Path, table: &str) -> i64 {
        Connection::open(path)
            .unwrap()
            .query_row(&format!("SELECT count(*) FROM {table}"), [], |row| {
                row.get(0)
            })
            .unwrap()
    }

    fn pose() -> super::super::cameras::Pose {
        super::super::cameras::Pose {
            position: [0.; 3],
            yaw: 0.,
            pitch: 0.,
            fov: 1.,
        }
    }

    /// Startup and every writer must reject legacy integer versions by name.
    #[test]
    fn writers_refuse_a_database_from_before_0_5_0_unchanged() {
        // Startup tests cover the plan; writers share the same recognition.
        let (directory, path) = fixture();
        set_version(&path, 2);
        let before = std::fs::read(&path).unwrap();
        let error = super::super::Store::open(&path, &super::super::test_context())
            .err()
            .unwrap();
        assert!(error.downcast_ref::<Predates>().is_some(), "{error:#}");
        assert_eq!(std::fs::read(&path).unwrap(), before);
        std::fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn newer_databases_are_refused_by_startup_and_every_writer_unchanged() {
        let current = stamp();
        let mut newer = vec![Version {
            release: Release::new(VERSION.major, VERSION.minor, VERSION.patch + 1),
            development: true,
        }];
        if current.development {
            newer.push(Version {
                development: false,
                ..current
            });
        }
        for next in newer {
            let (directory, path) = fixture();
            set_version(&path, next.code());
            let before = std::fs::read(&path).unwrap();
            let error = plan(&path).unwrap_err();
            let message = format!("{error:#}");
            assert!(message.contains(&path.display().to_string()), "{message}");
            assert!(message.contains("newer ReverseRally build"), "{message}");
            assert!(message.contains(&next.to_string()), "{message}");
            for error in [
                super::super::Store::open(&path, &super::super::test_context())
                    .err()
                    .unwrap(),
                super::super::cameras::save_preset(&path, 1, pose()).unwrap_err(),
                Plan::Upgrade(current).apply(&path).unwrap_err(),
            ] {
                assert!(
                    format!("{error:#}").contains("newer ReverseRally build"),
                    "{error:#}"
                );
            }
            assert_eq!(std::fs::read(&path).unwrap(), before);
            std::fs::remove_dir_all(directory).unwrap();
        }
    }

    fn add_note(transaction: &Transaction) -> Result<()> {
        transaction.execute_batch("CREATE TABLE IF NOT EXISTS note (text TEXT)")?;
        Ok(())
    }

    fn add_flag(transaction: &Transaction) -> Result<()> {
        transaction.execute_batch(
            "CREATE TABLE IF NOT EXISTS flag (value INTEGER); INSERT INTO flag VALUES (1)",
        )?;
        Ok(())
    }

    fn has_table(path: &Path, table: &str) -> bool {
        Connection::open(path)
            .unwrap()
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM sqlite_schema WHERE type='table' AND name=?1)",
                [table],
                |row| row.get(0),
            )
            .unwrap()
    }

    #[test]
    fn steps_run_in_one_transaction_skip_releases_and_repeat_for_dev_stamps() {
        let next = Release::new(VERSION.major, VERSION.minor, VERSION.patch + 1);
        let last = Release::new(VERSION.major, VERSION.minor, VERSION.patch + 3);
        let steps: &[(Release, Step)] = &[(next, add_note), (last, add_flag)];
        let (directory, path) = fixture();
        let laps = count(&path, "laps");
        let stored =
            Version::from_code(version(&Connection::open(&path).unwrap()).unwrap()).unwrap();
        // Skipping releases runs both steps.
        assert_eq!(plan_with(&path, steps).unwrap(), Plan::Upgrade(stored));
        apply(Plan::Upgrade(stored), &path, steps).unwrap();
        assert!(has_table(&path, "note") && has_table(&path, "flag"));
        let written = release::stamp(last);
        assert_eq!(
            version(&Connection::open(&path).unwrap()).unwrap(),
            written.code()
        );
        assert_eq!(count(&path, "laps"), laps);
        assert_eq!(plan_with(&path, steps).unwrap(), Plan::Nothing);
        // Written while the last release was open, the database runs its
        // step again; earlier steps stay done.
        let dev = Version {
            release: last,
            development: true,
        };
        set_version(&path, dev.code());
        apply(Plan::Upgrade(dev), &path, steps).unwrap();
        assert_eq!(count(&path, "flag"), 2);
        std::fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn fresh_databases_take_the_current_version_from_their_first_writer() {
        let directory = std::env::temp_dir().join(crate::profiles::new_id());
        let path = directory.join(super::super::FILE_NAME);
        assert_eq!(plan(&path).unwrap(), Plan::Nothing);
        super::super::cameras::load_presets(&path).unwrap();
        assert_eq!(
            version(&Connection::open(&path).unwrap()).unwrap(),
            stamp().code()
        );
        super::super::Store::open(&path, &super::super::test_context()).unwrap();
        assert_eq!(plan(&path).unwrap(), Plan::Nothing);
        std::fs::remove_dir_all(directory).unwrap();
    }
}
