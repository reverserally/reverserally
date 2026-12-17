//! Shared SQLite storage for laps, ghosts, course cameras and official results.
//! Storage never changes simulation state.
use crate::{session::Driver, track_records::Record};
use anyhow::{Context as _, Result, ensure};
use rusqlite::{Connection, named_params};
use std::sync::{Arc, Mutex};
use std::{path::Path, sync::mpsc, thread};
pub mod cameras;
pub mod ghosts;
pub mod records;
pub mod results;
pub mod schema;

pub const FILE_NAME: &str = "rr.sqlite";

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Snapshot {
    pub tyre_condition: u16,
    pub damage: u16,
    pub fuel: u16,
    pub servicing: bool,
}

#[derive(Clone, Debug)]
pub struct Lap {
    pub weather: crate::weather::LapWeather,
    pub participant: Driver,
    /// Mean skill an AI actually drove this lap with, including in-race
    /// randomness and trim; None for humans. The captured skill stays in
    /// `participant`.
    pub effective_skill: Option<f64>,
    /// Highest skill an AI drove any tick of this lap with; None for humans.
    /// Only an AI lap that never went above 100 can set a record.
    pub peak_skill: Option<u8>,
    pub number: usize,
    pub start_tick: u64,
    pub end_tick: u64,
    pub start_sample_tick: u64,
    pub start: Snapshot,
    pub end: Snapshot,
    /// Mean tyre grip over the lap against fresh dry tyres on dry ground, in
    /// its tyre and water parts; None where the lap took no sample.
    pub grip: Option<crate::physics::tyres::LapGrip>,
    pub in_lap: bool,
    pub out_lap: bool,
    pub service_ticks: u64,
    pub pit_stops: u32,
    pub partial: bool,
    pub traffic_samples: u64,
    pub traffic_fraction: Option<f64>,
    /// Total outside-boundary ticks at 100 Hz; None on GR1 tracks.
    pub excursion_ticks: Option<u64>,
    /// Ticks between the lap's timing lines, the finish line's sector last;
    /// empty where the lap did not time every line.
    pub sectors: Vec<u64>,
    pub trajectory: Option<crate::ghost::Trajectory>,
}

pub use crate::lap_context::{Context, Physics, Traffic, rules_key};

/// The identity a record ghost keeps of the record it set: the record's JSON.
fn record_identity(record: Option<&Record>) -> Result<String> {
    Ok(serde_json::to_value(record)?.to_string())
}

struct Store {
    connection: Connection,
    session: String,
    context: Context,
    gr2_record: Option<i64>,
}

impl Store {
    fn open(path: &Path, context: &Context) -> Result<Self> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let mut connection = Connection::open(path)?;
        connection.busy_timeout(std::time::Duration::from_secs(5))?;
        connection.execute_batch(
            "PRAGMA journal_mode=WAL; PRAGMA synchronous=FULL; PRAGMA foreign_keys=ON;",
        )?;
        // Reserve the writer before schema reads so another results/camera
        // connection cannot make this transaction fail while upgrading its lock.
        let transaction =
            connection.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        schema::admit(&transaction, path)?;
        transaction.execute_batch(include_str!("lap_database/laps.sql"))?;
        let session = context
            .session_id
            .clone()
            .unwrap_or_else(crate::profiles::new_id);
        transaction.execute(
            "INSERT INTO sessions (id,started_unix_ms,track_sha256,track_name,mode,run_source,resumed,context_json,rules_sha256) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            rusqlite::params![
                session,
                unix_ms(),
                context.track_sha256,
                context.track_name,
                context.mode,
                context.run_source,
                context.resumed,
                serde_json::to_string(context)?,
                rules_key(&context.physics)?
            ],
        )?;
        transaction.commit()?;
        // Freeze the official reference at admission, just as GR1 captures its
        // track-file record. Faster laps during this session must not replace it.
        let gr2_record = if context.track_format.as_deref() == Some("gr2-track-v8") {
            records::entries(&connection, &context.track_sha256, false)?
                .into_iter()
                .next()
                .filter(|(_, record)| Some(record) == context.official_record.as_ref())
                .map(|(id, _)| id)
        } else {
            None
        };
        Ok(Self {
            connection,
            session,
            context: context.clone(),
            gr2_record,
        })
    }

    fn insert(&self, lap: &Lap) -> Result<()> {
        lap.weather.start.validate()?;
        lap.weather.end.validate()?;
        ensure!(
            [lap.weather.max_wetness, lap.weather.max_rain]
                .into_iter()
                .all(|v| v.is_finite() && (0. ..=1.).contains(&v)),
            "Invalid lap weather maximum"
        );
        ensure!(lap.end_tick >= lap.start_tick, "Invalid lap clock");
        ensure!(
            lap.sectors.is_empty()
                || (lap.sectors.len() <= 255
                    && lap.sectors.iter().sum::<u64>() == lap.end_tick - lap.start_tick),
            "Invalid lap sectors"
        );
        ensure!(
            lap.traffic_fraction
                .is_none_or(|fraction| (0. ..=1.).contains(&fraction)),
            "Invalid traffic fraction"
        );
        ensure!(
            lap.grip.is_none_or(|grip| [grip.tyre, grip.water]
                .iter()
                .all(|part| (0. ..=1.).contains(part))),
            "Invalid lap grip"
        );
        let p = &lap.participant;
        let transaction = self.connection.unchecked_transaction()?;
        let inserted = transaction.execute(
            include_str!("lap_database/insert_lap.sql"),
            named_params! {
                ":session": self.session, ":participant": p.id,
                ":profile": p.profile_id, ":name": p.label,
                ":controller": if p.is_ai() { "ai" } else { "human" }, ":skill": p.skill,
                ":effective": lap.effective_skill, ":peak": lap.peak_skill,
                ":car": p.car_name, ":path": p.car,
                ":index": i64::try_from(p.car_index)?, ":hash": p.definition_sha256,
                ":number": i64::try_from(lap.number)?, ":ticks": i64::try_from(lap.end_tick - lap.start_tick)?,
                ":start_tick": i64::try_from(lap.start_tick)?, ":end_tick": i64::try_from(lap.end_tick)?, ":completed": unix_ms(),
                ":sample_tick": i64::try_from(lap.start_sample_tick)?,
                ":start_tyre": lap.start.tyre_condition, ":end_tyre": lap.end.tyre_condition,
                ":start_damage": lap.start.damage, ":end_damage": lap.end.damage,
                ":start_fuel": lap.start.fuel, ":end_fuel": lap.end.fuel,
                ":start_service": lap.start.servicing, ":end_service": lap.end.servicing,
                ":in_lap": lap.in_lap, ":out_lap": lap.out_lap,
                ":service_ticks": i64::try_from(lap.service_ticks)?, ":pit_stops": lap.pit_stops,
                ":partial": lap.partial, ":first": lap.number == 1,
                ":traffic_fraction": lap.traffic_fraction,
                ":traffic_samples": i64::try_from(lap.traffic_samples)?,
                ":excursion_seconds": lap.excursion_ticks.map(|ticks| i64::try_from(ticks.div_ceil(100))).transpose()?,
                ":wet": lap.weather.wet(), ":weather": serde_json::to_string(&lap.weather)?,
                ":tyre_grip": lap.grip.map(|grip| grip.tyre), ":water_grip": lap.grip.map(|grip| grip.water),
                ":sector_ticks": (!lap.sectors.is_empty()).then(|| serde_json::to_string(&lap.sectors)).transpose()?,
            },
        )?;
        let id = transaction.last_insert_rowid();
        if inserted > 0 {
            keep_mesh(&transaction, p)?;
        }
        if inserted > 0
            && !(lap.number == 1
                && (self.context.physics.reverse_track() || self.context.mode == "qualifying"))
            && !lap.partial
            && !lap.in_lap
            && !lap.out_lap
            && lap.pit_stops == 0
            && let Some(path) = &lap.trajectory
        {
            transaction.execute(
                "INSERT INTO lap_ghosts VALUES (?1,?2)",
                rusqlite::params![id, path.encode(lap.end_tick - lap.start_tick)?],
            )?;
        }
        transaction.commit()?;
        Ok(())
    }
    fn close(&self) -> Result<()> {
        let transaction = self.connection.unchecked_transaction()?;
        transaction.execute("UPDATE sessions SET closed=1 WHERE id=?1", [&self.session])?;
        // Active sessions retain earlier candidates so rewind can restore them.
        let gr2_record = if self.context.track_format.as_deref() == Some("gr2-track-v8") {
            records::entries(&transaction, &self.context.track_sha256, false)?
                .first()
                .map(|(id, _)| *id)
        } else {
            None
        };
        transaction.execute("DELETE FROM lap_ghosts WHERE lap_id NOT IN (
            SELECT id FROM (SELECT l.id,
                row_number() OVER (PARTITION BY s.track_sha256,s.rules_sha256,l.first_lap ORDER BY l.lap_ticks,l.id) a,
                row_number() OVER (PARTITION BY s.track_sha256,s.rules_sha256,l.first_lap,l.profile_id,l.controller ORDER BY l.lap_ticks,l.id) b,
                row_number() OVER (PARTITION BY s.track_sha256,s.rules_sha256,l.first_lap,l.car_sha256 ORDER BY l.lap_ticks,l.id) c,
                row_number() OVER (PARTITION BY s.track_sha256,s.rules_sha256,l.first_lap,l.profile_id,l.controller,l.car_sha256 ORDER BY l.lap_ticks,l.id) d
                FROM lap_ghosts g JOIN laps l ON l.id=g.lap_id JOIN sessions s ON s.id=l.session_id)
            WHERE a=1 OR b=1 OR c=1 OR d=1
            UNION SELECT l.id FROM laps l JOIN sessions s ON s.id=l.session_id WHERE s.closed=0
            UNION SELECT lap_id FROM record_ghosts
            UNION SELECT ?1 WHERE ?1 IS NOT NULL);", [gr2_record])?;
        transaction.execute_batch(
            "DELETE FROM car_meshes WHERE car_sha256 NOT IN (SELECT car_sha256 FROM laps);
            DELETE FROM meshes WHERE sha256 NOT IN (SELECT mesh_sha256 FROM car_meshes);",
        )?;
        transaction.commit()?;
        Ok(())
    }
}

/// Keeps the SD mesh of a stored lap's car so its ghost and record draw that
/// car whatever its pack holds later: one row per distinct mesh, and one per
/// car record naming its mesh, so records that differ only outside the mesh
/// share it. A car whose record is not in hand or does not match its hash
/// keeps no mesh; its ghosts draw the generic shape and its records no car.
fn keep_mesh(transaction: &rusqlite::Transaction, driver: &Driver) -> Result<()> {
    let known: bool = transaction.query_row(
        "SELECT EXISTS(SELECT 1 FROM car_meshes WHERE car_sha256=?1)",
        [&driver.definition_sha256],
        |row| row.get(0),
    )?;
    if known || crate::assets::sha256(&driver.definition) != driver.definition_sha256 {
        return Ok(());
    }
    let Ok(mesh) = crate::assets::visual::Mesh::from_definition(&driver.definition) else {
        return Ok(());
    };
    let mesh = mesh.encode();
    let hash = crate::assets::sha256(&mesh);
    transaction.execute(
        "INSERT OR IGNORE INTO meshes VALUES (?1,?2)",
        rusqlite::params![hash, mesh],
    )?;
    transaction.execute(
        "INSERT OR IGNORE INTO car_meshes VALUES (?1,?2)",
        rusqlite::params![driver.definition_sha256, hash],
    )?;
    Ok(())
}

fn unix_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as i64
}

enum Command {
    Lap(Box<Lap>),
    Flush(mpsc::Sender<std::result::Result<(), String>>),
    Rewind(u64, mpsc::Sender<std::result::Result<(), String>>),
    Targets(Vec<ghosts::Target>),
    Record(
        String,
        u64,
        Option<Record>,
        mpsc::Sender<std::result::Result<(), String>>,
    ),
}

/// Bounded background writer; errors are reported, never silently dropped.
pub struct Writer {
    sender: Option<mpsc::SyncSender<Command>>,
    errors: mpsc::Receiver<String>,
    worker: Option<thread::JoinHandle<()>>,
    bank: Arc<Mutex<Arc<ghosts::Bank>>>,
}

impl Writer {
    pub fn open(path: &Path, context: Context) -> Result<Self> {
        let path = path.to_owned();
        let (sender, receiver) = mpsc::sync_channel(1024);
        let (errors_tx, errors) = mpsc::channel();
        let (ready_tx, ready) = mpsc::channel();
        let bank = Arc::new(Mutex::new(Arc::new(ghosts::Bank::default())));
        let shared = Arc::clone(&bank);
        let worker = thread::Builder::new()
            .name("lap-database".into())
            .spawn(move || {
                let store = match Store::open(&path, &context) {
                    Ok(store) => {
                        match store.ghosts(store.targets(), &ghosts::Bank::default()) {
                            Ok(bank) => *shared.lock().unwrap() = Arc::new(bank),
                            Err(error) => {
                                let _ = ready_tx.send(Err(format!("{error:#}")));
                                return;
                            }
                        }
                        let _ = ready_tx.send(Ok(()));
                        store
                    }
                    Err(error) => {
                        let _ = ready_tx.send(Err(format!("{error:#}")));
                        return;
                    }
                };
                let mut failure = None;
                while let Ok(command) = receiver.recv() {
                    match command {
                        Command::Lap(lap) if failure.is_none() => {
                            if let Err(error) = store.insert(&lap) {
                                let error = format!("{error:#}");
                                let _ = errors_tx.send(error.clone());
                                failure = Some(error);
                            }
                        }
                        Command::Lap(_) => {}
                        Command::Targets(targets) => {
                            if failure.is_none() {
                                let previous = Arc::clone(&shared.lock().unwrap());
                                match store.ghosts(targets, &previous) {
                                    Ok(bank) => *shared.lock().unwrap() = Arc::new(bank),
                                    Err(e) => {
                                        let error = format!("{e:#}");
                                        let _ = errors_tx.send(error.clone());
                                        failure = Some(error);
                                    }
                                }
                            }
                        }
                        Command::Record(player, ticks, record, reply) => {
                            let result = store
                                .link_record(&player, ticks, &record)
                                .map_err(|e| format!("{e:#}"));
                            let _ = reply.send(result);
                        }
                        Command::Flush(reply) => {
                            let _ = reply.send(failure.clone().map_or(Ok(()), Err));
                        }
                        Command::Rewind(tick, reply) => {
                            let result = (|| -> Result<()> {
                                if let Some(error) = &failure {
                                    anyhow::bail!("{error}");
                                }
                                store.connection.execute(
                                    "DELETE FROM laps WHERE session_id=?1 AND end_tick>?2",
                                    rusqlite::params![store.session, i64::try_from(tick)?],
                                )?;
                                Ok(())
                            })()
                            .map_err(|e| format!("{e:#}"));
                            let _ = reply.send(result);
                        }
                    }
                }
                if failure.is_none()
                    && let Err(error) = store.close()
                {
                    let _ = errors_tx.send(format!("{error:#}"));
                }
            })?;
        ready
            .recv()
            .context("Lap database worker disconnected")?
            .map_err(anyhow::Error::msg)?;
        Ok(Self {
            sender: Some(sender),
            errors,
            worker: Some(worker),
            bank,
        })
    }

    pub fn record(&self, lap: Lap) -> Result<()> {
        self.sender
            .as_ref()
            .unwrap()
            .try_send(Command::Lap(Box::new(lap)))
            .map_err(|e| anyhow::anyhow!("Lap database queue unavailable: {e}"))
    }
    pub fn ghosts(&self) -> Arc<ghosts::Bank> {
        Arc::clone(&self.bank.lock().unwrap())
    }
    pub fn ghost_targets(&self, targets: Vec<ghosts::Target>) -> Result<()> {
        self.sender
            .as_ref()
            .unwrap()
            .try_send(Command::Targets(targets))
            .map_err(|e| anyhow::anyhow!("Ghost selection queue unavailable: {e}"))
    }
    pub fn link_record(&self, player: String, ticks: u64, record: Option<Record>) -> Result<()> {
        let (send, recv) = mpsc::channel();
        self.sender
            .as_ref()
            .unwrap()
            .send(Command::Record(player, ticks, record, send))?;
        recv.recv()?.map_err(anyhow::Error::msg)
    }

    pub fn error(&self) -> Option<String> {
        self.errors.try_recv().ok()
    }

    pub fn flush(&self) -> Result<()> {
        let (sender, receiver) = mpsc::channel();
        self.sender
            .as_ref()
            .unwrap()
            .send(Command::Flush(sender))
            .context("Lap database worker disconnected")?;
        receiver
            .recv()
            .context("Lap database worker disconnected")?
            .map_err(anyhow::Error::msg)
    }

    /// Runs after all queued inserts, on the rewind preparation worker.
    pub fn rewind(&self, tick: u64) -> Result<()> {
        let (sender, receiver) = mpsc::channel();
        self.sender
            .as_ref()
            .unwrap()
            .send(Command::Rewind(tick, sender))
            .context("Lap database worker disconnected")?;
        receiver
            .recv()
            .context("Lap database worker disconnected")?
            .map_err(anyhow::Error::msg)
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

/// A session context for tests to fill in: no course, mode or source, and
/// only a model version for physics.
#[cfg(test)]
pub(crate) fn test_context() -> Context {
    Context {
        session_id: None,
        track_sha256: String::new(),
        track_name: String::new(),
        mode: String::new(),
        track_format: None,
        run_source: String::new(),
        resumed: false,
        game_version: None,
        physics: Physics::Probe {
            physics: crate::release::stamp(crate::session::PHYSICS),
        },
        official_record: None,
        lap_start: 0,
        resumed_from: None,
        tick_hz: None,
        traffic: None,
        probe: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::metadata::test_metadata;

    /// Ghosts and records follow the physics stamp; the race-rules stamp and
    /// the build are provenance.
    #[test]
    fn ghost_rules_follow_the_physics_stamp_only() {
        use crate::release::{Release, Version};
        let mut metadata = test_metadata();
        let key =
            |metadata: &crate::session::Metadata| rules_key(&Physics::session(metadata)).unwrap();
        let first = key(&metadata);
        let later = Version {
            release: Release::new(9, 0, 0),
            development: false,
        };
        metadata.race_rules = later;
        assert_eq!(first, key(&metadata));
        metadata.physics = later;
        assert_ne!(first, key(&metadata));
        let probe = Physics::Probe { physics: later };
        assert_eq!(probe.physics(), later);
        assert_ne!(rules_key(&probe).unwrap(), key(&metadata));
        let stored: Physics =
            serde_json::from_value(serde_json::to_value(&probe).unwrap()).unwrap();
        assert_eq!(stored.physics(), later);
        assert!(stored.metadata().is_none());
    }

    #[test]
    fn slipstream_levels_have_distinct_captured_ghost_rules() {
        use crate::physics::slipstream::Slipstream;
        let mut metadata = test_metadata();
        let mut keys = std::collections::HashSet::new();
        for level in [
            Slipstream::Off,
            Slipstream::Low,
            Slipstream::Moderate,
            Slipstream::High,
        ] {
            metadata.launch_options.slipstream = level;
            assert!(keys.insert(rules_key(&Physics::session(&metadata)).unwrap()));
        }
    }

    #[test]
    fn weather_ghost_identity_uses_captured_pace_only_for_changing_conditions() {
        let mut metadata = test_metadata();
        metadata.weather.mode = crate::weather::Mode::Scenario;
        metadata.weather.scenario = crate::weather::Scenario::Showers;
        metadata.weather_cycle_ticks = 3000;
        metadata.weather_seed = 17;
        let key =
            |metadata: &crate::session::Metadata| rules_key(&Physics::session(metadata)).unwrap();
        let first = key(&metadata);
        metadata.weather_cycle_ticks = 6000;
        assert_ne!(first, key(&metadata));
        let paced = key(&metadata);
        metadata.weather_race_cycles = 4;
        assert_ne!(paced, key(&metadata));
        metadata.weather.mode = crate::weather::Mode::Fixed;
        let fixed = key(&metadata);
        metadata.weather_cycle_ticks = 12000;
        metadata.weather_race_cycles = 8;
        assert_eq!(fixed, key(&metadata));
    }

    #[test]
    fn stored_context_keeps_the_roster_without_car_records_or_hd_models() {
        let mut metadata = test_metadata();
        metadata.physics = crate::release::Version::parse("9.0.0").unwrap();
        metadata.roster = vec![crate::session::Driver {
            id: "Player".into(),
            car_name: "Manta".into(),
            definition: vec![1, 2, 3],
            definition_sha256: "car".into(),
            hd_model_id: Some("abc".into()),
            ..Default::default()
        }];
        let model = crate::assets::car_hd::Model {
            vertices: Vec::new(),
            normals: Vec::new(),
            indices: Vec::new(),
            paints: Vec::new(),
            parts: Vec::new(),
            texture: None,
            texcoords: Vec::new(),
            textured: Default::default(),
            lights: Default::default(),
            wheel_style: Default::default(),
            wheel_radius: None,
            wheel_width: None,
            wheel_rim: None,
            head_style: Default::default(),
        };
        metadata.roster[0].hd_model = Some(model.clone());
        metadata.hd_models = std::sync::Arc::new([("abc".into(), model)].into());
        let Physics::Session(stored) = Physics::session(&metadata) else {
            panic!("session physics");
        };
        assert!(stored.hd_models.is_empty());
        assert!(stored.roster[0].definition.is_empty());
        assert!(stored.roster[0].hd_model.is_none());
        assert_eq!(stored.roster[0].hd_model_id.as_deref(), Some("abc"));
        assert_eq!(stored.roster[0].definition_sha256, "car");
        assert_eq!(stored.physics.to_string(), "9.0.0");
        let json = serde_json::to_value(Context {
            physics: Physics::Session(stored),
            ..test_context()
        })
        .unwrap();
        assert!(json["physics"].get("hd_models").is_none());
        assert!(json["physics"]["roster"][0].get("definition_hex").is_none());
        assert_eq!(json["physics"]["roster"][0]["car_name"], "Manta");
    }

    #[test]
    fn lap_and_result_writers_initialize_the_shared_database_concurrently() {
        let directory = std::env::temp_dir().join(crate::profiles::new_id());
        for round in 0..8 {
            let path = directory.join(format!("round-{round}")).join(FILE_NAME);
            cameras::load(&path, "track").unwrap();
            let ready = Arc::new(std::sync::Barrier::new(2));
            let result_path = path.clone();
            let result_ready = Arc::clone(&ready);
            let result_worker = thread::spawn(move || {
                let writer = results::Writer::open(&result_path).unwrap();
                result_ready.wait();
                writer.flush()
            });
            ready.wait();
            let laps = Writer::open(&path, test_context()).and_then(|writer| {
                writer.record(lap(1, 100))?;
                writer.flush()
            });
            result_worker.join().unwrap().unwrap();
            laps.unwrap();
            assert_eq!(schema::plan(&path).unwrap(), schema::Plan::Nothing);
        }
        std::fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn startup_validation_accepts_missing_camera_only_and_current_databases() {
        let directory = std::env::temp_dir().join(crate::profiles::new_id());
        let path = directory.join(FILE_NAME);
        assert_eq!(schema::plan(&path).unwrap(), schema::Plan::Nothing);
        assert!(!directory.exists());

        cameras::load(&path, "track").unwrap();
        let before = std::fs::read(&path).unwrap();
        assert_eq!(schema::plan(&path).unwrap(), schema::Plan::Nothing);
        assert_eq!(std::fs::read(&path).unwrap(), before);

        let store = Store::open(&path, &test_context()).unwrap();
        store.insert(&lap(1, 100)).unwrap();
        drop(store);
        let before = std::fs::read(&path).unwrap();
        assert_eq!(schema::plan(&path).unwrap(), schema::Plan::Nothing);
        assert_eq!(std::fs::read(&path).unwrap(), before);
        std::fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn startup_validation_rejects_outdated_columns_without_changing_history() {
        let directory = std::env::temp_dir().join(crate::profiles::new_id());
        for (table, column) in [
            ("laps", "excursion_seconds"),
            ("laps", "tyre_grip"),
            ("laps", "water_grip"),
            ("laps", "sector_ticks"),
            ("laps", "wet"),
            ("laps", "weather_json"),
            ("laps", "traffic_fraction"),
            ("laps", "start_sample_tick"),
            ("sessions", "rules_sha256"),
        ] {
            let path = directory.join(column).join(FILE_NAME);
            let store = Store::open(&path, &test_context()).unwrap();
            store.insert(&lap(1, 100)).unwrap();
            store
                .connection
                .execute_batch(&format!("ALTER TABLE {table} DROP COLUMN {column}"))
                .unwrap();
            drop(store);
            let before = std::fs::read(&path).unwrap();

            let error = schema::plan(&path).unwrap_err();
            let message = format!("{error:#}");
            assert!(message.contains("Incompatible lap database"), "{message}");
            assert!(message.contains(&path.display().to_string()), "{message}");
            assert!(message.contains("Preserve/rename rr.sqlite"), "{message}");
            assert!(message.contains(column), "{message}");
            assert_eq!(std::fs::read(&path).unwrap(), before);
            assert!(Store::open(&path, &test_context()).is_err());
            assert_eq!(std::fs::read(&path).unwrap(), before);
        }
        std::fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn trajectories_are_atomic_pit_filtered_and_pruned_without_losing_lap_statistics() {
        let directory = std::env::temp_dir().join(crate::profiles::new_id());
        let path = directory.join(FILE_NAME);
        let store = Store::open(
            &path,
            &Context {
                track_sha256: "track".into(),
                ..test_context()
            },
        )
        .unwrap();
        let mut value = lap(2, 100);
        value.trajectory = Some(crate::ghost::Trajectory(vec![
            crate::ghost::Sample {
                tick: 0,
                position: [0.; 3],
                rotation: [0., 0., 0., 1.],
            },
            crate::ghost::Sample {
                tick: 100,
                position: [1.; 3],
                rotation: [0., 0., 0., 1.],
            },
        ]));
        store.insert(&value).unwrap();
        store.insert(&value).unwrap();
        value.number = 3;
        value.start_tick = 100;
        value.end_tick = 200;
        store.insert(&value).unwrap();
        value.number = 4;
        value.in_lap = true;
        value.start_tick = 200;
        value.end_tick = 300;
        store.insert(&value).unwrap();
        assert_eq!(
            store
                .connection
                .query_row("SELECT count(*) FROM lap_ghosts", [], |r| r
                    .get::<_, u32>(0))
                .unwrap(),
            2
        );
        store.close().unwrap();
        assert_eq!(
            store
                .connection
                .query_row("SELECT count(*) FROM lap_ghosts", [], |r| r
                    .get::<_, u32>(0))
                .unwrap(),
            1
        );
        assert_eq!(
            store
                .connection
                .query_row("SELECT count(*) FROM laps", [], |r| r.get::<_, u32>(0))
                .unwrap(),
            3
        );
        value.number = 5;
        value.in_lap = false;
        value.end_tick = 310;
        assert!(store.insert(&value).is_err());
        assert_eq!(
            store
                .connection
                .query_row("SELECT count(*) FROM laps", [], |r| r.get::<_, u32>(0))
                .unwrap(),
            3
        );
        drop(store);
        std::fs::remove_dir_all(directory).unwrap();
    }

    pub(super) fn lap(number: usize, end_tick: u64) -> Lap {
        Lap {
            weather: Default::default(),
            participant: crate::session::Driver {
                id: "driver".into(),
                ..Default::default()
            },
            effective_skill: None,
            peak_skill: None,
            number,
            start_tick: end_tick - 100,
            end_tick,
            start_sample_tick: end_tick - 100,
            start: Snapshot::default(),
            end: Snapshot::default(),
            grip: None,
            in_lap: false,
            out_lap: false,
            service_ticks: 0,
            pit_stops: 0,
            partial: false,
            traffic_samples: 4,
            traffic_fraction: Some(0.25),
            excursion_ticks: None,
            sectors: Vec::new(),
            trajectory: None,
        }
    }

    #[test]
    fn sector_times_are_stored_with_their_lap() {
        let directory = std::env::temp_dir().join(crate::profiles::new_id());
        let path = directory.join(FILE_NAME);
        let store = Store::open(&path, &test_context()).unwrap();
        let mut timed = lap(1, 1000);
        timed.start_tick = 0;
        timed.sectors = vec![300, 450, 250];
        store.insert(&timed).unwrap();
        // A lap that did not time every line has none.
        store.insert(&lap(2, 2000)).unwrap();
        // Times that do not add up to the lap are no sectors of it.
        let mut wrong = lap(3, 3000);
        wrong.sectors = vec![10, 20];
        assert!(store.insert(&wrong).is_err());
        let stored: Vec<(i64, Option<String>)> = store
            .connection
            .prepare("SELECT lap_number, sector_ticks FROM laps ORDER BY lap_number")
            .unwrap()
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))
            .unwrap()
            .collect::<rusqlite::Result<Vec<_>>>()
            .unwrap();
        assert_eq!(stored, [(1, Some("[300,450,250]".to_owned())), (2, None)]);
        drop(store);
        std::fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn excursions_round_the_lap_total_up_and_preserve_gr1_null() {
        let directory = std::env::temp_dir().join(crate::profiles::new_id());
        let path = directory.join(FILE_NAME);
        let store = Store::open(&path, &test_context()).unwrap();
        for (i, ticks) in [
            None,
            Some(0),
            Some(1),
            Some(40),
            Some(100),
            Some(101),
            Some(250),
        ]
        .into_iter()
        .enumerate()
        {
            let mut value = lap(i + 1, (i as u64 + 1) * 1000);
            value.start_tick = value.end_tick - 1000;
            value.excursion_ticks = ticks;
            store.insert(&value).unwrap();
        }
        let values = store
            .connection
            .prepare("SELECT excursion_seconds FROM laps ORDER BY lap_number")
            .unwrap()
            .query_map([], |r| r.get::<_, Option<i64>>(0))
            .unwrap()
            .collect::<rusqlite::Result<Vec<_>>>()
            .unwrap();
        assert_eq!(
            values,
            [None, Some(0), Some(1), Some(1), Some(1), Some(2), Some(3)]
        );
        drop(store);
        // Old databases are rejected without silently migrating or deleting lap history.
        let db = Connection::open(&path).unwrap();
        db.execute_batch("ALTER TABLE laps DROP COLUMN excursion_seconds")
            .unwrap();
        drop(db);
        let error = Store::open(&path, &test_context()).err().unwrap();
        assert!(error.to_string().contains("Incompatible lap database"));
        assert!(format!("{error:#}").contains("excursion_seconds"));
        let db = Connection::open(&path).unwrap();
        assert_eq!(
            db.query_row("SELECT COUNT(*) FROM laps", [], |r| r.get::<_, i64>(0))
                .unwrap(),
            7
        );
        assert_eq!(
            db.query_row("SELECT COUNT(*) FROM sessions", [], |r| r.get::<_, i64>(0))
                .unwrap(),
            1
        );
        drop(db);
        std::fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn traffic_fractions_preserve_unknown_zero_and_full_exposure() {
        let directory = std::env::temp_dir().join(crate::profiles::new_id());
        let path = directory.join(FILE_NAME);
        {
            let store = Store::open(
                &path,
                &Context {
                    mode: "race".into(),
                    ..test_context()
                },
            )
            .unwrap();
            for (number, total, fraction) in [
                (1, 0, None),
                (2, 4, Some(0.)),
                (3, 4, Some(0.25)),
                (4, 4, Some(1.)),
                (5, 0, Some(0.)),
            ] {
                let mut lap = lap(number, number as u64 * 100);
                lap.traffic_samples = total;
                lap.traffic_fraction = fraction;
                store.insert(&lap).unwrap();
            }
            let measured: Vec<(Option<f64>, i64)> = store
                .connection
                .prepare("SELECT traffic_fraction,traffic_samples FROM laps ORDER BY lap_number")
                .unwrap()
                .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
                .unwrap()
                .collect::<rusqlite::Result<_>>()
                .unwrap();
            assert_eq!(
                measured,
                [
                    (None, 0),
                    (Some(0.), 4),
                    (Some(0.25), 4),
                    (Some(1.), 4),
                    (Some(0.), 0)
                ]
            );
            for fraction in [-0.1, 1.1, f64::NAN, f64::INFINITY] {
                let mut invalid = lap(6, 600);
                invalid.traffic_fraction = Some(fraction);
                assert!(store.insert(&invalid).is_err());
            }
            assert!(
                store
                    .connection
                    .execute("UPDATE laps SET traffic_fraction=1.1", [])
                    .is_err()
            );
        }
        std::fs::remove_dir_all(directory).unwrap();
    }
    #[test]
    fn rewind_orders_queued_writes_retains_other_sessions_and_replaces_discarded_laps() {
        let directory = std::env::temp_dir().join(crate::profiles::new_id());
        let path = directory.join(FILE_NAME);
        {
            let writer = Writer::open(&path, test_context()).unwrap();
            writer.record(lap(1, 300)).unwrap();
        }
        let writer = Writer::open(&path, test_context()).unwrap();
        for number in 1..=3 {
            writer.record(lap(number, number as u64 * 100)).unwrap();
        }
        writer.rewind(100).unwrap(); // No preceding flush: must also delete queued future writes.
        let db = Connection::open(&path).unwrap();
        assert_eq!(
            db.query_row("SELECT COUNT(*) FROM laps", [], |r| r.get::<_, u32>(0))
                .unwrap(),
            2
        );
        let mut replacement = lap(2, 250);
        replacement.traffic_fraction = Some(0.75);
        writer.record(replacement).unwrap();
        writer.flush().unwrap();
        assert_eq!(
            db.query_row(
                "SELECT traffic_fraction FROM laps WHERE lap_number=2",
                [],
                |r| r.get::<_, f64>(0)
            )
            .unwrap(),
            0.75
        );
        assert_eq!(
            db.query_row("SELECT COUNT(*) FROM laps WHERE end_tick=300", [], |r| r
                .get::<_, u32>(0))
                .unwrap(),
            1
        );
        drop(db);
        drop(writer);
        std::fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn effective_skills_are_optional_bounded_and_follow_rewound_laps() {
        let directory = std::env::temp_dir().join(crate::profiles::new_id());
        let path = directory.join(FILE_NAME);
        let writer = Writer::open(&path, test_context()).unwrap();
        for (number, skill) in [(1, None), (2, Some(87.25)), (3, Some(200.))] {
            let mut lap = lap(number, number as u64 * 100);
            lap.effective_skill = skill;
            writer.record(lap).unwrap();
        }
        writer.flush().unwrap();
        let db = Connection::open(&path).unwrap();
        let skills = |db: &Connection| -> Vec<(i64, f64)> {
            db.prepare(
                "SELECT lap_number,effective_skill FROM laps
                 WHERE effective_skill IS NOT NULL ORDER BY lap_number",
            )
            .unwrap()
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
            .unwrap()
            .collect::<rusqlite::Result<_>>()
            .unwrap()
        };
        assert_eq!(skills(&db), [(2, 87.25), (3, 200.)]);
        // The captured skill is stored apart from the skill driven.
        assert_eq!(
            db.query_row(
                "SELECT count(*) FROM laps WHERE ai_skill IS NOT NULL",
                [],
                |r| r.get::<_, u32>(0)
            )
            .unwrap(),
            0
        );
        writer.rewind(200).unwrap();
        assert_eq!(skills(&db), [(2, 87.25)]);
        let mut invalid = lap(3, 300);
        invalid.effective_skill = Some(200.5);
        writer.record(invalid).unwrap();
        assert!(writer.flush().is_err());
        assert_eq!(skills(&db), [(2, 87.25)]);
        drop(db);
        drop(writer);
        assert_eq!(schema::plan(&path).unwrap(), schema::Plan::Nothing);
        std::fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn completed_laps_survive_reopen_and_repeated_delivery_is_idempotent() {
        let directory = std::env::temp_dir().join(crate::profiles::new_id());
        let path = directory.join(FILE_NAME);
        let metadata = Context {
            track_sha256: "track".into(),
            track_name: "Test".into(),
            mode: "race".into(),
            run_source: "interactive".into(),
            ..test_context()
        };
        let lap = Lap {
            weather: Default::default(),
            participant: crate::session::Driver {
                id: "player".into(),
                profile_id: Some("permanent".into()),
                label: "Player".into(),
                car_name: "Test".into(),
                car: "test.car".into(),
                car_index: 1,
                definition_sha256: "car-hash".into(),
                ..Default::default()
            },
            effective_skill: None,
            peak_skill: None,
            number: 1,
            start_tick: 0,
            end_tick: 1234,
            start_sample_tick: 0,
            start: Snapshot {
                tyre_condition: 65535,
                fuel: 50000,
                ..Default::default()
            },
            end: Snapshot {
                tyre_condition: 60000,
                fuel: 40000,
                damage: 200,
                servicing: false,
            },
            grip: None,
            in_lap: true,
            out_lap: false,
            service_ticks: 100,
            pit_stops: 1,
            partial: false,
            traffic_samples: 4,
            traffic_fraction: Some(0.25),
            excursion_ticks: None,
            sectors: Vec::new(),
            trajectory: None,
        };
        {
            let writer = Writer::open(&path, metadata.clone()).unwrap();
            writer.record(lap.clone()).unwrap();
            writer.record(lap.clone()).unwrap();
            writer.flush().unwrap();
        }
        {
            let writer = Writer::open(&path, metadata).unwrap();
            writer.record(lap).unwrap();
            writer.flush().unwrap();
        }
        let db = Connection::open(&path).unwrap();
        assert_eq!(
            db.query_row("SELECT COUNT(*) FROM laps", [], |r| r.get::<_, u32>(0))
                .unwrap(),
            2
        );
        assert_eq!(
            db.query_row("SELECT COUNT(DISTINCT session_id) FROM laps", [], |r| r
                .get::<_, u32>(0))
                .unwrap(),
            2
        );
        let row: (i64, u16, u16, u16, bool, String) = db.query_row(
            "SELECT lap_ticks,start_tyre_condition_raw,end_fuel_raw,end_damage_raw,in_lap,car_sha256 FROM laps LIMIT 1",
            [], |r| Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?,r.get(4)?,r.get(5)?))).unwrap();
        assert_eq!(row, (1234, 65535, 40000, 200, true, "car-hash".into()));
        assert_eq!(
            db.query_row("PRAGMA integrity_check", [], |r| r.get::<_, String>(0))
                .unwrap(),
            "ok"
        );
        drop(db);
        std::fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn worker_reports_insert_failures_and_preserves_committed_laps() {
        let directory = std::env::temp_dir().join(crate::profiles::new_id());
        let path = directory.join(FILE_NAME);
        let writer = Writer::open(&path, test_context()).unwrap();
        let mut lap = Lap {
            weather: Default::default(),
            participant: crate::session::Driver {
                id: "driver".into(),
                ..Default::default()
            },
            effective_skill: None,
            peak_skill: None,
            number: 1,
            start_tick: 0,
            end_tick: 100,
            start_sample_tick: 0,
            start: Snapshot::default(),
            end: Snapshot::default(),
            grip: None,
            in_lap: false,
            out_lap: false,
            service_ticks: 0,
            pit_stops: 0,
            partial: false,
            traffic_samples: 0,
            traffic_fraction: None,
            excursion_ticks: None,
            sectors: Vec::new(),
            trajectory: None,
        };
        writer.record(lap.clone()).unwrap();
        writer.flush().unwrap();
        lap.number = 0; // Deliberately violates the persisted schema.
        writer.record(lap).unwrap();
        assert!(writer.flush().is_err());
        assert!(writer.error().is_some());
        drop(writer);
        let db = Connection::open(&path).unwrap();
        assert_eq!(
            db.query_row("SELECT COUNT(*) FROM laps", [], |r| r.get::<_, u32>(0))
                .unwrap(),
            1
        );
        drop(db);
        std::fs::remove_dir_all(directory).unwrap();
    }
}
