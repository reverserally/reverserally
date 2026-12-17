//! Official outcomes and an ordered change feed for read-only add-ons.
use anyhow::{Context, Result, ensure};
use rusqlite::{Connection, OptionalExtension, params};
use serde_json::{Value, json};
use std::{
    collections::VecDeque,
    path::{Path, PathBuf},
    sync::mpsc,
    thread,
    time::Duration,
};

const SCHEMA: &str = include_str!("results.sql");

/// The folder beside the database that mirrors its result feed as files.
pub const FILES_DIRECTORY: &str = "results";

/// Mirror every result event after `after` into `directory`: a publication
/// as `<result_id>.json` holding its snapshot, an invalidation as
/// `<result_id>.invalidated.json`. Files are immutable; an existing one is
/// kept, so a deleted file returns and two writers never conflict.
fn export(connection: &Connection, directory: &Path, after: &mut i64) -> Result<()> {
    let mut statement = connection.prepare(
        "SELECT e.sequence,e.result_id,e.event,e.reason,e.created_unix_ms,r.snapshot_json
         FROM result_events e JOIN session_results r USING(result_id)
         WHERE e.sequence>?1 ORDER BY e.sequence",
    )?;
    let events = statement
        .query_map([*after], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, Option<String>>(3)?,
                r.get::<_, i64>(4)?,
                r.get::<_, String>(5)?,
            ))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    if events.is_empty() {
        return Ok(());
    }
    std::fs::create_dir_all(directory)
        .with_context(|| format!("Create {}", directory.display()))?;
    for (sequence, id, event, reason, created, snapshot) in events {
        ensure!(crate::profiles::valid_id(&id), "Invalid result identity");
        let (name, value) = if event == "published" {
            (format!("{id}.json"), serde_json::from_str(&snapshot)?)
        } else {
            (
                format!("{id}.invalidated.json"),
                json!({"schema":1,"result_id":id,"event":event,"reason":reason,
                    "sequence":sequence,"created_unix_ms":created}),
            )
        };
        create_file(&directory.join(name), &value)?;
        *after = sequence;
    }
    Ok(())
}

fn create_file(path: &Path, value: &Value) -> Result<()> {
    if path.exists() {
        return Ok(());
    }
    let mut bytes = serde_json::to_vec_pretty(value)?;
    bytes.push(b'\n');
    match crate::file_publish::write_new(path, &bytes) {
        Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => Ok(()),
        other => other.with_context(|| format!("Write {}", path.display())),
    }
}

struct Store(Connection);
impl Store {
    fn open(path: &Path) -> Result<Self> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let mut connection = Connection::open(path)?;
        connection.busy_timeout(Duration::from_secs(5))?;
        connection.execute_batch("PRAGMA journal_mode=WAL; PRAGMA synchronous=FULL;")?;
        let transaction =
            connection.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        super::schema::admit(&transaction, path)?;
        transaction.execute_batch(SCHEMA)?;
        transaction.commit()?;
        Ok(Self(connection))
    }

    fn publish(&mut self, snapshot: &Value) -> Result<()> {
        ensure!(
            snapshot["schema"] == 1
                && snapshot["session_type"] == "race"
                && snapshot["status"] == "completed",
            "Invalid result schema/type"
        );
        let id = snapshot["result_id"]
            .as_str()
            .context("Missing result ID")?;
        let session = snapshot["session_id"]
            .as_str()
            .context("Missing session ID")?;
        ensure!(
            crate::profiles::valid_id(id) && crate::profiles::valid_id(session),
            "Invalid result identity"
        );
        let json = snapshot.to_string();
        let tx = self.0.transaction()?;
        let previous: Option<String> = tx
            .query_row(
                "SELECT snapshot_json FROM session_results WHERE result_id=?1",
                [id],
                |r| r.get(0),
            )
            .optional()?;
        if let Some(previous) = previous {
            ensure!(
                previous == json,
                "Result identity was reused with different content"
            );
            return Ok(());
        }
        // Replace only the same saved season's same round occurrence.
        if let (Some(season), Some(round)) = (
            snapshot["season"]["id"].as_str(),
            snapshot["season"]["round_number"].as_i64(),
        ) {
            tx.execute("INSERT INTO result_events(result_id,event,reason,created_unix_ms) SELECT result_id,'invalidated','superseded',?3 FROM current_results_v1 WHERE season_id=?1 AND round_number=?2", params![season, round, super::unix_ms()])?;
        }
        tx.execute(
            "INSERT INTO session_results VALUES (?1,?2,?3)",
            params![id, session, json],
        )?;
        tx.execute("INSERT INTO result_events(result_id,event,reason,created_unix_ms) VALUES (?1,'published',NULL,?2)", params![id,super::unix_ms()])?;
        tx.commit()?;
        Ok(())
    }

    /// A repeated saved round withdraws its current result.
    fn invalidate_round(&mut self, season: &str, round: usize) -> Result<()> {
        self.0.execute("INSERT INTO result_events(result_id,event,reason,created_unix_ms) SELECT result_id,'invalidated','repeat',?3 FROM current_results_v1 WHERE season_id=?1 AND round_number=?2", params![season,i64::try_from(round)?,super::unix_ms()])?;
        Ok(())
    }
}
enum Operation {
    Publish(Value),
    Invalidate(String, usize),
}
enum Command {
    Write(Operation),
    Flush(mpsc::Sender<std::result::Result<(), String>>),
}

/// Independent background writer. Failed operations retain their order and retry.
/// SQLite commits survive process exit; uncommitted operations do not.
pub struct Writer {
    sender: Option<mpsc::Sender<Command>>,
    status: mpsc::Receiver<Option<String>>,
    worker: Option<thread::JoinHandle<()>>,
}
impl Writer {
    pub fn open(path: &Path) -> Result<Self> {
        let path = path.to_owned();
        let files: PathBuf = path.with_file_name(FILES_DIRECTORY);
        let (sender, receiver) = mpsc::channel();
        let (status_tx, status) = mpsc::channel();
        let worker = thread::Builder::new()
            .name("session-results".into())
            .spawn(move || {
                let mut store = None;
                let mut pending = VecDeque::new();
                let mut last_error = None;
                // Each writer starts from the first event, restoring missing files.
                let mut exported = 0;
                let mut export_due = true;
                loop {
                    let command = receiver.recv_timeout(Duration::from_secs(1));
                    let disconnected = matches!(command, Err(mpsc::RecvTimeoutError::Disconnected));
                    let mut reply = None;
                    match command {
                        Ok(Command::Write(op)) => pending.push_back(op),
                        Ok(Command::Flush(tx)) => reply = Some(tx),
                        Err(_) => (),
                    }
                    let result = (|| -> Result<()> {
                        if store.is_none() {
                            store = Some(Store::open(&path)?);
                        }
                        let store = store.as_mut().unwrap();
                        while let Some(op) = pending.front() {
                            match op {
                                Operation::Publish(snapshot) => store.publish(snapshot)?,
                                Operation::Invalidate(season, round) => {
                                    store.invalidate_round(season, *round)?
                                }
                            }
                            pending.pop_front();
                            export_due = true;
                        }
                        Ok(())
                    })()
                    .map_err(|e| format!("Results not saved: {e:#}"))
                    .and_then(|()| {
                        // Files follow committed events; the database stays authoritative.
                        if export_due {
                            export(&store.as_ref().unwrap().0, &files, &mut exported)
                                .map_err(|e| format!("Result files not saved: {e:#}"))?;
                            export_due = false;
                        }
                        Ok(())
                    });
                    let error = result.as_ref().err().cloned();
                    if error != last_error {
                        if let Some(error) = &error {
                            eprintln!("{error}");
                        }
                        let _ = status_tx.send(error.clone());
                        last_error = error;
                    }
                    if let Some(reply) = reply {
                        let _ = reply.send(result);
                    }
                    if disconnected {
                        break;
                    }
                }
            })?;
        Ok(Self {
            sender: Some(sender),
            status,
            worker: Some(worker),
        })
    }
    pub fn publish(&self, snapshot: Value) -> Result<()> {
        self.sender
            .as_ref()
            .unwrap()
            .send(Command::Write(Operation::Publish(snapshot)))?;
        Ok(())
    }
    pub fn invalidate_round(&self, season: String, round: usize) -> Result<()> {
        self.sender
            .as_ref()
            .unwrap()
            .send(Command::Write(Operation::Invalidate(season, round)))?;
        Ok(())
    }
    pub fn poll_status(&self) -> Option<Option<String>> {
        self.status.try_iter().last()
    }
    /// Used at shutdown and in verification, never during ordinary simulation ticks.
    pub fn flush(&self) -> Result<()> {
        let (tx, rx) = mpsc::channel();
        self.sender.as_ref().unwrap().send(Command::Flush(tx))?;
        rx.recv()?.map_err(anyhow::Error::msg)
    }
}
impl Drop for Writer {
    fn drop(&mut self) {
        self.sender.take();
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    struct Scratch(std::path::PathBuf);
    impl Scratch {
        fn new() -> Self {
            let path =
                std::env::temp_dir().join(format!("rr-results-{}", crate::profiles::new_id()));
            std::fs::create_dir_all(&path).unwrap();
            Self(path)
        }
    }
    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
    fn snapshot(session: &str, round: usize) -> Value {
        json!({"schema":1,"status":"completed","result_id":crate::profiles::new_id(),"session_id":session,
            "completed_unix_ms":1234,"session_type":"race","run_source":"interactive","track":{"name":"Test","sha256":"course"},
            "direction":"reverse","season":{"id":"season-01","round_number":round},"rewind_used":false,"profile_statistics_eligible":true,
            "distance":{"kind":"laps","laps":2},"rules":{"points":{"positions":[10,6],"fastest_lap":1}},
            "participants":[{"participant_id":"car-0","profile_id":"driver-01","name":"Driver","car":{"name":"Car","sha256":"definition","index":2},
                "position":1,"status":"finished","completed_laps":2,"elapsed_ticks":300,"best_lap_ticks":200,"fastest_lap":true,
                "position_points":10,"fastest_lap_points":1,"points":11,"display_order":1,"lap_ticks":[100,200]},
                {"participant_id":"car-1","profile_id":null,"name":"No profile","position":null,"status":"dnf","points":0,"lap_ticks":[120],"display_order":2}]
        })
    }
    fn count(connection: &Connection, view: &str) -> i64 {
        connection
            .query_row(&format!("SELECT COUNT(*) FROM {view}"), [], |r| r.get(0))
            .unwrap()
    }

    #[test]
    fn sqlite_result_views_are_complete_idempotent_and_survive_reopening() {
        let scratch = Scratch::new();
        let path = scratch.0.join(super::super::FILE_NAME);
        let value = snapshot("session-01", 1);
        let mut store = Store::open(&path).unwrap();
        store.publish(&value).unwrap();
        store.publish(&value).unwrap();
        assert_eq!(count(&store.0, "result_events_v1"), 1);
        assert_eq!(count(&store.0, "result_participants_v1"), 2);
        assert_eq!(count(&store.0, "result_laps_v1"), 3);
        let dnf: (Option<String>,Option<i64>,String,i64) = store.0.query_row("SELECT profile_id,position,status,points FROM result_participants_v1 WHERE participant_id='car-1'",[],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?))).unwrap();
        assert_eq!(dnf, (None, None, "dnf".into(), 0));
        let mut changed = value.clone();
        changed["participants"][0]["points"] = json!(99);
        assert!(store.publish(&changed).is_err());
        assert_eq!(count(&store.0, "result_events_v1"), 1);
        drop(store);
        let connection =
            Connection::open_with_flags(&path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
        let restored: String = connection
            .query_row("SELECT snapshot_json FROM current_results_v1", [], |r| {
                r.get(0)
            })
            .unwrap();
        assert_eq!(serde_json::from_str::<Value>(&restored).unwrap(), value);
        assert_eq!(count(&connection, "result_events_v1"), 1);
    }

    #[test]
    fn result_snapshot_and_event_rollback_together_and_readers_see_a_consistent_snapshot() {
        let scratch = Scratch::new();
        let path = scratch.0.join("history.sqlite3");
        let mut store = Store::open(&path).unwrap();
        store.0.execute_batch("CREATE TRIGGER fail_event BEFORE INSERT ON result_events BEGIN SELECT RAISE(ABORT,'failure'); END;").unwrap();
        let value = snapshot("session-01", 1);
        assert!(store.publish(&value).is_err());
        assert_eq!(count(&store.0, "results_v1"), 0);
        assert_eq!(count(&store.0, "result_events_v1"), 0);
        store.0.execute_batch("DROP TRIGGER fail_event;").unwrap();
        store.publish(&value).unwrap();
        let reader =
            Connection::open_with_flags(&path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
        reader.execute_batch("BEGIN;").unwrap();
        assert_eq!(count(&reader, "current_results_v1"), 1);
        store.invalidate_round("season-01", 1).unwrap();
        assert_eq!(count(&reader, "current_results_v1"), 1);
        assert_eq!(count(&reader, "result_events_v1"), 1);
        reader.execute_batch("COMMIT;").unwrap();
        assert_eq!(count(&reader, "current_results_v1"), 0);
        assert_eq!(count(&reader, "result_events_v1"), 2);
    }

    #[test]
    fn repeated_rounds_invalidate_only_the_target_and_keep_history() {
        let scratch = Scratch::new();
        let mut store = Store::open(&scratch.0.join("history.sqlite3")).unwrap();
        let a = snapshot("session-a", 1);
        let b = snapshot("session-b", 2); // Same course, different round occurrence.
        store.publish(&a).unwrap();
        store.publish(&b).unwrap();
        store.invalidate_round("season-01", 1).unwrap();
        store.invalidate_round("season-01", 1).unwrap();
        assert_eq!(count(&store.0, "current_results_v1"), 1);
        assert_eq!(count(&store.0, "results_v1"), 2);
        assert_eq!(count(&store.0, "result_events_v1"), 3);
        let replacement = snapshot("session-c", 1);
        store.publish(&replacement).unwrap();
        let newer = snapshot("session-d", 1);
        store.publish(&newer).unwrap();
        assert_eq!(count(&store.0, "current_results_v1"), 2);
        assert_eq!(count(&store.0, "result_events_v1"), 6);
        store.invalidate_round("season-01", 1).unwrap();
        assert_eq!(count(&store.0, "current_results_v1"), 1);
        let restored = snapshot("session-d", 1);
        store.publish(&restored).unwrap();
        assert_eq!(count(&store.0, "current_results_v1"), 2);
        assert_eq!(count(&store.0, "results_v1"), 5);
        assert_eq!(count(&store.0, "result_laps_v1"), 15);
    }

    #[test]
    fn result_files_mirror_publications_and_invalidations_and_restore_missing_files() {
        let scratch = Scratch::new();
        let path = scratch.0.join(super::super::FILE_NAME);
        let files = scratch.0.join(FILES_DIRECTORY);
        // A file in the folder's place fails only the files; the database commits.
        std::fs::write(&files, b"blocker").unwrap();
        let writer = Writer::open(&path).unwrap();
        let (a, b) = (snapshot("session-a", 1), snapshot("session-b", 2));
        writer.publish(a.clone()).unwrap();
        writer.publish(b.clone()).unwrap();
        let error = writer.flush().unwrap_err().to_string();
        assert!(error.starts_with("Result files not saved"), "{error}");
        assert_eq!(count(&Connection::open(&path).unwrap(), "results_v1"), 2);
        std::fs::remove_file(&files).unwrap();
        writer.flush().unwrap();
        writer.invalidate_round("season-01".into(), 1).unwrap();
        writer.flush().unwrap();
        drop(writer);
        let read = |name: String| -> Value {
            serde_json::from_slice(&std::fs::read(files.join(name)).unwrap()).unwrap()
        };
        let id = |value: &Value| value["result_id"].as_str().unwrap().to_owned();
        assert_eq!(read(format!("{}.json", id(&a))), a);
        assert_eq!(read(format!("{}.json", id(&b))), b);
        let invalidated = read(format!("{}.invalidated.json", id(&a)));
        assert_eq!(
            (
                &invalidated["event"],
                &invalidated["reason"],
                &invalidated["sequence"]
            ),
            (&json!("invalidated"), &json!("repeat"), &json!(3))
        );
        assert!(!files.join(format!("{}.invalidated.json", id(&b))).exists());
        let mut names: Vec<_> = std::fs::read_dir(&files)
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        assert_eq!(names.len(), 3, "{names:?}");
        // Existing files are kept; a missing one returns with the next writer.
        std::fs::write(files.join(format!("{}.json", id(&b))), b"kept").unwrap();
        std::fs::remove_file(files.join(format!("{}.json", id(&a)))).unwrap();
        Writer::open(&path).unwrap().flush().unwrap();
        assert_eq!(read(format!("{}.json", id(&a))), a);
        assert_eq!(
            std::fs::read(files.join(format!("{}.json", id(&b)))).unwrap(),
            b"kept"
        );
    }

    #[test]
    fn background_result_failure_retains_operations_and_recovers_in_order() {
        let scratch = Scratch::new();
        let blocker = scratch.0.join("blocked");
        std::fs::write(&blocker, b"blocker").unwrap();
        let writer = Writer::open(&blocker.join("results.sqlite3")).unwrap();
        let value = snapshot("session-01", 1);
        writer.publish(value.clone()).unwrap();
        writer.invalidate_round("season-01".into(), 1).unwrap();
        assert!(writer.flush().is_err());
        assert!(writer.poll_status().unwrap().is_some());
        std::fs::remove_file(&blocker).unwrap();
        writer.flush().unwrap();
        assert_eq!(writer.poll_status(), Some(None));
        let connection = Connection::open(blocker.join("results.sqlite3")).unwrap();
        assert_eq!(count(&connection, "results_v1"), 1);
        assert_eq!(count(&connection, "current_results_v1"), 0);
        assert_eq!(count(&connection, "result_events_v1"), 2);
        writer.publish(value).unwrap(); // Retrying a publication cannot undo its invalidation.
        writer.flush().unwrap();
        assert_eq!(count(&connection, "current_results_v1"), 0);
        assert_eq!(count(&connection, "result_events_v1"), 2);
    }
}
