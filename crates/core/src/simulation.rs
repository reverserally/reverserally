use crate::bridge::{Bridge, Frame, InputFrame, input_frame};
use anyhow::{Context, Result, ensure};
use reverserally_engine::recording::{self, Reader, Schema, Writer};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    fs::{self, File},
    io::{BufWriter, Write},
    path::{Path, PathBuf},
};
mod debug_control;
mod driving_laps;
pub mod laps;
#[cfg(feature = "graphics")]
pub use laps::LapNote;
#[cfg(feature = "graphics")]
mod rally;
#[cfg(feature = "graphics")]
mod replay_seek;
#[cfg(feature = "graphics")]
const REPLAY_HISTORY_TICKS: u64 = 1100;
mod results;
mod solo;
#[cfg(feature = "graphics")]
pub use rally::RaceSkip;
mod rewind;
#[cfg(any(test, feature = "test-support"))]
#[cfg(feature = "graphics")]
pub mod track_record_tests;
pub use rewind::ResumePoll;

pub const DT: f64 = 0.01;
/// A diagnostic run's binary checkpoint at its first tick.
pub const INITIAL_CHECKPOINT: &str = "initial-checkpoint.rrcp";

/// How a run drives its session.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum RunMode {
    #[default]
    Interactive,
    Scripted,
    Headless,
    Playback,
    LanClient,
    /// A measured run that skips interactive-only work.
    Benchmark,
}

/// Where a run keeps its replay.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Recording {
    /// No replay.
    Off,
    /// A diagnostic log directory, also where a run names no recording.
    #[default]
    Legacy,
    /// A named replay file.
    Rrr,
    /// The replaceable autosave.
    Autosave,
}

/// The run a session continues: a replay, a checkpoint or live rewind.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ResumedFrom {
    #[serde(default)]
    pub path: Option<PathBuf>,
    #[serde(default)]
    pub tick: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_tick: Option<u64>,
    #[serde(default)]
    pub initial_sha256: Option<String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub live_rewind: bool,
}

/// A timed rendering benchmark's run.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BenchmarkRun {
    pub cars: Option<usize>,
    pub human: bool,
    pub seconds: f64,
    pub warmup_seconds: f64,
    pub skill: u8,
    pub report: Option<PathBuf>,
    pub uncapped: bool,
    pub gpu_timings: bool,
}

/// The settings a run was launched with: how it records, where it stores
/// results and laps, and what it shows. The run manifest keeps them beside
/// its report.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct RunSettings {
    #[serde(default)]
    pub mode: RunMode,
    #[serde(default)]
    pub recording: Recording,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_id: Option<String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub diagnostic_replay: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub replay_directory: Option<PathBuf>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub profile_directory: Option<PathBuf>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub settings_file: Option<PathBuf>,
    #[serde(default)]
    pub lap_database_path: Option<PathBuf>,
    /// Where this run's laps count, when not its mode.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lap_run_source: Option<String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub statistics_untracked: bool,
    #[serde(default)]
    pub resumed_from: Option<ResumedFrom>,
    #[serde(default)]
    pub profile_race_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub points: Option<reverserally_engine::settings::Points>,
    /// Roster index qualifying put on pole, captured with the points.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pole: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ghosts: Option<reverserally_engine::settings::Ghosts>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub test_drive: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub android_app: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub android_spike: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub benchmark: Option<BenchmarkRun>,
}

impl RunSettings {
    /// The settings in a run manifest, which then keeps only its report.
    pub fn take(manifest: &mut Value) -> Result<Self> {
        let settings: Self = serde_json::from_value(manifest.clone())
            .context("Invalid run settings in the manifest")?;
        if let (Some(manifest), Value::Object(fields)) = (
            manifest.as_object_mut(),
            serde_json::to_value(Self::default())?,
        ) {
            for key in fields
                .keys()
                .map(String::as_str)
                .chain(Self::OPTIONAL_KEYS.iter().copied())
            {
                manifest.remove(key);
            }
        }
        Ok(settings)
    }
    /// Keys a default value leaves out of its JSON.
    const OPTIONAL_KEYS: &'static [&'static str] = &[
        "session_id",
        "diagnostic_replay",
        "replay_directory",
        "profile_directory",
        "settings_file",
        "lap_run_source",
        "statistics_untracked",
        "points",
        "pole",
        "ghosts",
        "test_drive",
        "android_app",
        "android_spike",
        "benchmark",
    ];
    /// The point settings this run scores with, captured at launch.
    pub fn captured_points(&self) -> Result<reverserally_engine::settings::Points> {
        let points = self
            .points
            .context("Missing or invalid captured point settings")?;
        points.validate()?;
        Ok(points)
    }
    /// Whether this run continues a live rewind.
    pub fn live_rewind(&self) -> bool {
        self.resumed_from.as_ref().is_some_and(|r| r.live_rewind)
    }
    /// This run's laps' source: interactive, headless and so on.
    pub fn run_source(&self) -> String {
        self.lap_run_source.clone().unwrap_or_else(|| {
            serde_json::to_value(self.mode)
                .ok()
                .and_then(|mode| mode.as_str().map(str::to_owned))
                .unwrap_or_default()
        })
    }
}

/// These projections are supplied by the admitted ready packet during initialization.
/// Filter before cloning: track alone can contain millions of JSON landmap cells.
fn initialization_metadata(metadata: &Value) -> Result<Value> {
    Ok(Value::Object(
        metadata
            .as_object()
            .ok_or_else(|| anyhow::anyhow!("Invalid session metadata"))?
            .iter()
            .filter(|(key, _)| {
                !matches!(
                    key.as_str(),
                    "physics" | "visual" | "visuals" | "track" | "initial_state"
                )
            })
            .map(|(key, value)| (key.clone(), value.clone()))
            .collect(),
    ))
}

/// Database records carry the meshes lap history kept of their cars, so
/// reading them never reads a pack.
fn load_track_record(
    metadata: &mut Value,
    lap_database: Option<&Path>,
    launch: &mut reverserally_engine::session::Launch,
    bridge: &Bridge,
) {
    metadata
        .as_object_mut()
        .unwrap()
        .remove("track_record_error");
    let track = &launch.track;
    let physics = &launch.metadata;
    let path = track.source.clone();
    let hash = track.course_sha256.clone();
    let records = (|| -> Result<reverserally_engine::track_records::Records> {
        if physics.launch_options.reverse_track {
            let database = lap_database.context("Missing reverse lap database path")?;
            return reverserally_engine::lap_database::records::read_reverse(database, &hash);
        }
        let bytes = reverserally_engine::assets::records::read_bounded(
            Path::new(&path),
            reverserally_engine::assets::track::MAX_SIZE,
        )?;
        let records = if let Some(records) = bridge.unchanged_track_records(&bytes, &hash)? {
            records
        } else {
            let decoded = reverserally_engine::assets::track::Track::decode_with_object_style(
                &bytes,
                physics.launch_options.force_object_style,
            )?;
            ensure!(
                decoded.course_sha256() == hash,
                "Track course changed since race launch"
            );
            decoded.records()
        };
        if track.is_gr2() {
            let database = lap_database.context("Missing GR2 lap database path")?;
            reverserally_engine::lap_database::records::read_gr2(database, &hash)
        } else {
            Ok(records)
        }
    })();
    match records {
        Ok(records) => launch.track.records = records,
        Err(error) => {
            launch.track.records = reverserally_engine::track_records::Records::unavailable();
            metadata["track_record_error"] = json!(format!("Track records unavailable: {error:#}"));
        }
    }
}
#[derive(Default)]
pub struct Clock {
    pub accumulator: f64,
    pub discarded_seconds: f64,
}

impl Clock {
    pub fn add(&mut self, elapsed: f64, exact: bool) -> usize {
        self.add_scaled(elapsed, exact, 1.)
    }
    pub fn add_scaled(&mut self, elapsed: f64, exact: bool, rate: f64) -> usize {
        let elapsed = elapsed.max(0.0);
        let accepted = if exact { elapsed } else { elapsed.min(0.08) };
        self.discarded_seconds += elapsed - accepted;
        // Limit and account for discarded wall time before scaling accepted time.
        self.accumulator += accepted * rate;
        // Exact mode retains backlog, but yields to the window after eight steps.
        let ticks = ((self.accumulator / DT + 1e-9).floor() as usize).min(8);
        self.accumulator = (self.accumulator - ticks as f64 * DT).max(0.0);
        ticks
    }
    /// Return ticks taken from the clock but not run, for a later frame.
    pub fn defer(&mut self, ticks: usize) {
        self.accumulator += ticks as f64 * DT;
    }
    pub fn clear(&mut self) {
        self.accumulator = 0.0;
    }
    #[cfg(any(feature = "graphics", test))]
    pub fn alpha(&self) -> f64 {
        (self.accumulator / DT).clamp(0.0, 1.0)
    }
}

pub struct RunLog {
    pub path: PathBuf,
    states: Option<BufWriter<File>>,
    controls: Option<BufWriter<File>>,
    applied: Option<BufWriter<File>>,
    race_events: Option<BufWriter<File>>,
    /// This run's report: outcome and diagnostics.
    pub manifest: Value,
    /// The settings the run was launched with.
    pub settings: RunSettings,
    /// The race's launch: session metadata, car presentations and track view.
    pub launch: reverserally_engine::session::Launch,
}

impl RunLog {
    pub fn create(
        path: &Path,
        mut metadata: Value,
        launch: reverserally_engine::session::Launch,
        initial: Frame,
    ) -> Result<Self> {
        let settings = RunSettings::take(&mut metadata)?;
        Self::start(path, settings, metadata, launch, initial)
    }
    /// A run's log from its settings and the report it starts with.
    fn start(
        path: &Path,
        settings: RunSettings,
        metadata: Value,
        launch: reverserally_engine::session::Launch,
        initial: Frame,
    ) -> Result<Self> {
        if settings.recording != Recording::Legacy {
            return Ok(Self {
                path: path.to_owned(),
                states: None,
                controls: None,
                applied: None,
                race_events: None,
                manifest: metadata,
                settings,
                launch,
            });
        }
        fs::create_dir_all(path)?;
        let states = File::options()
            .write(true)
            .create_new(true)
            .open(path.join("states.csv"))?;
        let controls = File::options()
            .write(true)
            .create_new(true)
            .open(path.join("controls.csv"))?;
        let mut log = Self {
            path: path.to_owned(),
            states: Some(BufWriter::new(states)),
            controls: Some(BufWriter::new(controls)),
            applied: Some(BufWriter::new(
                File::options()
                    .write(true)
                    .create_new(true)
                    .open(path.join("applied-controls.jsonl"))?,
            )),
            race_events: None,
            manifest: metadata,
            settings,
            launch,
        };
        let fields = &log.launch.metadata.state_fields;
        ensure!(
            fields.len() == initial.values().len(),
            "State field schema mismatch"
        );
        writeln!(
            log.states.as_mut().unwrap(),
            "tick,player,time_seconds,{},fuel_raw,tyre_condition_raw,damage_raw,runtime_mass,servicing,pit_limiter",
            fields.join(",")
        )?;
        writeln!(
            log.controls.as_mut().unwrap(),
            "tick,player,throttle,brake,left,right"
        )?;
        log.state(0, &initial)?;
        log.manifest["status"] = json!("running");
        log.manifest["tick_hz"] = json!(100);
        log.manifest["schema"] = json!(5);
        // The caller publishes once checkpoint and race metadata are complete.
        Ok(log)
    }
    fn state(&mut self, tick: u64, state: &Frame) -> Result<()> {
        let Some(output) = &mut self.states else {
            return Ok(());
        };
        let ids = &self.launch.metadata.participant_ids;
        for (i, id) in ids.iter().enumerate() {
            write!(output, "{tick},{id},{}", tick as f64 * DT)?;
            for field in state.cars[i].values() {
                write!(output, ",{field}")?;
            }
            let c = state.consumables[i];
            writeln!(
                output,
                ",{},{},{},{},{},{}",
                c.fuel_raw,
                c.tyre_condition_raw,
                c.damage_raw,
                c.runtime_mass,
                u8::from(state.servicing[i]),
                u8::from(c.pit_limiter)
            )?;
        }
        Ok(())
    }
    pub fn append(&mut self, tick: u64, control: InputFrame, state: &Frame) -> Result<()> {
        let Some(output) = &mut self.controls else {
            return Ok(());
        };
        let ids = &self.launch.metadata.participant_ids;
        for (i, id) in ids.iter().enumerate() {
            let c = control[i];
            writeln!(output, "{tick},{id},{},{},{},{}", c[0], c[1], c[2], c[3])?;
        }
        self.state(tick + 1, state)
    }
    pub fn save(&mut self) -> Result<()> {
        let Some(states) = &mut self.states else {
            return Ok(());
        };
        states.flush()?;
        self.controls.as_mut().unwrap().flush()?;
        self.applied.as_mut().unwrap().flush()?;
        fs::write(
            self.path.join("manifest.json"),
            serde_json::to_vec(&self.document()?)?,
        )?;
        Ok(())
    }
    /// The run's report and settings, as replays and diagnostic logs keep them.
    pub fn run(&self) -> Result<Value> {
        let mut document = self.manifest.clone();
        if let (Some(document), Value::Object(settings)) = (
            document.as_object_mut(),
            serde_json::to_value(&self.settings)?,
        ) {
            document.extend(settings);
        }
        Ok(document)
    }
    /// The diagnostic manifest: this run's fields and its launch.
    pub fn document(&self) -> Result<Value> {
        let mut document = self.run()?;
        document["physics"] = serde_json::to_value(&self.launch.metadata)?;
        document["track"] = serde_json::to_value(&self.launch.track)?;
        document["visuals"] = serde_json::to_value(&self.launch.visuals)?;
        Ok(document)
    }
    fn start_race_events(&mut self) -> Result<()> {
        if self.states.is_none() {
            return Ok(());
        }
        self.race_events = Some(BufWriter::new(
            File::options()
                .write(true)
                .create_new(true)
                .open(self.path.join("race-events.jsonl"))?,
        ));
        Ok(())
    }
    fn race_events(&mut self, events: &[crate::race::PlayerGateEvent]) -> Result<()> {
        let Some(output) = self.race_events.as_mut() else {
            return Ok(());
        };
        for event in events {
            serde_json::to_writer(&mut *output, event)?;
            writeln!(output)?;
        }
        output.flush()?;
        self.states.as_mut().unwrap().flush()?;
        self.controls.as_mut().unwrap().flush()?;
        self.applied.as_mut().unwrap().flush()?;
        Ok(())
    }
    fn set_race(&mut self, race: &crate::race::Session) -> Result<()> {
        let mut value = serde_json::to_value(race)?;
        value["status"] = json!(if race.complete() {
            "finished"
        } else {
            "racing"
        });
        value["tick_hz"] = json!(100);
        let roster = &self.launch.metadata.roster;
        value["participants"] = json!(race.racers.iter().enumerate().map(|(i,r)| {
            json!({"driver":race.ids[i],"label":roster[i].label,"car":roster[i].car_name,
                "status":if r.dnf {"dnf"} else if r.complete() || (race.qualifying && race.complete()) {"finished"} else {"racing"},"progress":r,
                "best_lap_ticks":r.best_lap(),"current_lap_ticks":r.current_lap_ticks()})
        }).collect::<Vec<_>>());
        value["results"] = json!(race.finish_order.iter().enumerate().map(|(position,&i)| {
            let r=&race.racers[i];
            json!({"position":position+1,"driver":race.ids[i],"car":roster[i].car_name,
                "laps":r.lap_ticks.len(),"total_ticks":if race.rally {r.stage_ticks()} else {r.elapsed_ticks},"penalty_ticks":r.penalty_ticks(),"best_lap_ticks":r.best_lap()})
        }).collect::<Vec<_>>());
        self.manifest["race"] = value;
        Ok(())
    }
}

pub struct Simulation {
    // Optional networking includes prediction frames; keep it off offline stacks.
    pub network: Option<Box<crate::multiplayer::Network>>,
    debug_draft: Option<Box<debug_control::Draft>>,
    pub debug_error: Option<String>,
    pub bridge: Bridge,
    pub initial: Frame,
    pub previous: Frame,
    pub current: Frame,
    /// Last submitted tick inputs for presentation; never part of native state.
    pub last_input: InputFrame,
    #[cfg(feature = "graphics")]
    pub lighting: reverserally_engine::lighting::Lighting,
    /// A clock one screen draws in place of the captured one. Never recorded.
    #[cfg(feature = "graphics")]
    pub shown_lighting: Option<reverserally_engine::lighting::Lighting>,
    /// The captured weather, for the forecast and tyre meters on screen.
    #[cfg(feature = "graphics")]
    pub weather: reverserally_engine::weather::Weather,
    pub script: Option<Vec<InputFrame>>,
    pub limit: Option<u64>,
    pub log: RunLog,
    root_output: PathBuf,
    replay_directory: PathBuf,
    pub finished: bool,
    /// Live presentation keeps driving after classification until Enter.
    pub wait_for_race_confirmation: bool,
    pub race_confirmed: bool,
    pub failed: bool,
    pub clock: Clock,
    pub race: Option<crate::race::Session>,
    driving_laps: Vec<crate::race::Race>,
    driving_replay_tick: u64,
    pub playback: Option<Playback>,
    rewind: Option<rewind::LiveRewind>,
    resume_job: Option<std::sync::mpsc::Receiver<rewind::Prepared>>,
    resume_waiting: bool,
    rewind_checkpoint: Option<std::sync::Arc<reverserally_engine::session::Checkpoint>>,
    pub rewind_error: Option<String>,
    #[cfg(feature = "graphics")]
    pub suspended_race: Option<Box<Simulation>>,
    #[cfg(feature = "graphics")]
    replay_snapshot: Option<ReplaySnapshot>,
    recorder: Option<Writer>,
    completed_recording: Option<PathBuf>,
    recording_schema: Option<Schema>,
    recording_offset: u64,
    realtime_recording: bool,
    race_offset: u64,
    initial_race: Option<crate::race::Session>,
    /// The run origin's session metadata and manifest fields that a restart
    /// after live rewind restores.
    restart_metadata: Option<(
        reverserally_engine::session::Metadata,
        serde_json::Map<String, Value>,
    )>,
    trk_records_eligible: bool,
    start_hold: Option<Vec<u8>>,
    pub multiplayer_controllers: Option<Vec<u8>>,
    pending_recovery: Vec<String>,
    pub recording_error: Option<String>,
    pub profile_statistics_error: Option<String>,
    pub lap_database_error: Option<String>,
    pub result_database_error: Option<String>,
    result_history: results::History,
    pub lap_collector: Option<laps::Collector>,
    profile_race_id: Option<String>,
    profile_statistics_done: bool,
    #[cfg(feature = "graphics")]
    pub trails: Vec<crate::tyre_trails::History>,
    #[cfg(feature = "graphics")]
    pub replay_clouds: crate::particle_render::CloudHistory,
    #[cfg(feature = "graphics")]
    replay_histories: std::collections::VecDeque<ReplayHistory>,
    #[cfg(feature = "graphics")]
    replay_history_start: u64,
    #[cfg(feature = "graphics")]
    replay_effects_stale: bool,
    #[cfg(feature = "graphics")]
    replay_seek: Option<replay_seek::Job>,
}

#[cfg(feature = "graphics")]
struct ReplayHistory {
    tick: u64,
    trails: Vec<crate::tyre_trails::History>,
    clouds: crate::particle_render::CloudHistory,
}

pub struct Playback {
    pub reader: Reader,
    pub paused: bool,
    /// Signed transport speed: negative plays recorded states in reverse.
    #[cfg(feature = "graphics")]
    pub speed: f64,
}
#[cfg(feature = "graphics")]
impl Playback {
    pub fn play_direction(&mut self, reverse: bool) {
        let magnitude = if !self.paused && (self.speed < 0.) == reverse {
            self.speed.abs() + 0.25
        } else {
            1.
        };
        self.speed = if reverse { -magnitude } else { magnitude };
        self.paused = false;
    }
    pub fn adjust_speed(&mut self, change: f64) {
        let magnitude = (self.speed.abs() + change).max(0.25);
        self.speed = if self.speed < 0. {
            -magnitude
        } else {
            magnitude
        };
    }
}

/// A private on-disk prefix owned by the in-race viewer, outside the replay browser.
#[cfg(feature = "graphics")]
pub struct ReplaySnapshot(pub PathBuf);
#[cfg(feature = "graphics")]
impl ReplaySnapshot {
    pub fn new() -> Result<Self> {
        let directory = std::env::temp_dir().join(format!(
            "reverserally-view-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)?
                .as_nanos()
        ));
        fs::create_dir(&directory)?;
        Ok(Self(directory.join("race.rrr")))
    }
}
#[cfg(feature = "graphics")]
impl Drop for ReplaySnapshot {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
        let _ = fs::remove_file(self.0.with_extension("rrr.partial"));
        if let Some(directory) = self.0.parent() {
            let _ = fs::remove_dir(directory);
        }
    }
}

impl Simulation {
    /// Network rosters reserve human slots even for remote and unclaimed cars.
    /// Ownership stays with the connection through a temporary AI takeover.
    #[cfg(feature = "graphics")]
    pub fn local_human(&self, slot: usize) -> bool {
        match &self.network {
            Some(network) => network.slot() == Some(slot),
            None => !self.bridge.ai[slot],
        }
    }

    #[cfg(feature = "graphics")]
    pub fn local_humans(&self) -> impl Iterator<Item = usize> {
        (0..self.current.count).filter(|&slot| self.local_human(slot))
    }

    /// The clock the scene is drawn with: the captured one unless a screen
    /// shows its own.
    #[cfg(feature = "graphics")]
    pub fn scene_lighting(&self) -> reverserally_engine::lighting::Lighting {
        self.shown_lighting.unwrap_or(self.lighting)
    }
    /// Clear-sky light for the displayed source tick.
    #[cfg(feature = "graphics")]
    pub fn light(&self) -> reverserally_engine::lighting::Sample {
        self.scene_lighting().sample(self.current.source_tick, 0.)
    }
    #[cfg(feature = "graphics")]
    pub fn prequalified(&self, slot: usize) -> bool {
        self.log.launch.metadata.launch_options.solo_qualifying && self.bridge.ai[slot]
    }

    #[cfg(feature = "ai-profile")]
    pub fn recorder_queue_memory(&self) -> Option<(usize, usize)> {
        self.recorder.as_ref().map(Writer::queue_memory)
    }
    #[cfg(feature = "ai-profile")]
    pub fn recorder_capture_memory(&self) -> Option<usize> {
        self.recorder.as_ref().map(Writer::capture_memory)
    }
    pub fn new(
        bridge: Bridge,
        launch: reverserally_engine::session::Launch,
        output: &Path,
        metadata: Value,
        limit: Option<u64>,
        laps: Option<u32>,
    ) -> Result<Self> {
        Self::initialize(
            bridge,
            launch,
            output,
            metadata,
            limit,
            rewind::RaceStart::Launch(laps),
        )
    }
    fn initialize(
        bridge: Bridge,
        mut launch: reverserally_engine::session::Launch,
        output: &Path,
        mut metadata: Value,
        limit: Option<u64>,
        race_start: rewind::RaceStart,
    ) -> Result<Self> {
        let settings = RunSettings::take(&mut metadata)?;
        settings.captured_points()?;
        ensure!(
            settings
                .pole
                .is_none_or(|pole| pole < launch.metadata.roster.len()),
            "Captured pole position is not in the roster"
        );
        let continuing_lap_data = matches!(&race_start, rewind::RaceStart::Resume(..));
        let playing_recording = settings.mode == RunMode::Playback;
        let initial = bridge.initial_frame()?;
        let mut qualifying = None;
        if !continuing_lap_data
            && !playing_recording
            && let Some(length) = launch.metadata.launch_options.qualifying
        {
            let mut race = crate::race::Session::new_qualifying(
                &launch.track,
                length,
                launch.metadata.launch_options.staggered_qualifying,
                &initial,
                bridge.ids.clone(),
            )?;
            race.qualifying_grid = launch.metadata.grid_order();
            if launch.metadata.launch_options.solo_qualifying {
                solo::qualify(&mut race, &bridge, &launch.metadata.launch_options)?;
            }
            qualifying = Some(race);
        }
        #[cfg(feature = "graphics")]
        let water =
            crate::water_effects::Surface::from_track(&launch.track, &bridge.payload.heights);
        #[cfg(feature = "graphics")]
        let trails = bridge
            .ids
            .iter()
            .map(|id| -> Result<_> {
                let visual = launch.visual(id)?;
                let mut history = crate::tyre_trails::History::from_visual(
                    visual,
                    f32::from(launch.track.world_size),
                    &launch.metadata.hd_models,
                );
                history.water.configure(water.clone(), visual);
                Ok(history)
            })
            .collect::<Result<_>>()?;
        let script: Option<Vec<InputFrame>> = launch
            .controls
            .take()
            .map(|frames| {
                frames
                    .iter()
                    .map(|v| input_frame(v, &bridge.ids))
                    .collect::<Result<Vec<_>>>()
            })
            .transpose()?;
        let limit = match (&script, limit) {
            (Some(c), Some(n)) => {
                ensure!(n <= c.len() as u64, "--ticks exceeds the scenario length");
                Some(n)
            }
            (Some(c), None) => Some(c.len() as u64),
            (_, limit) => limit,
        };
        let lighting = launch.metadata.lighting;
        lighting.validate()?;
        let weather = launch.metadata.weather;
        weather.validate()?;
        metadata["backend"] = json!("native-rust-v1");
        load_track_record(
            &mut metadata,
            settings.lap_database_path.as_deref(),
            &mut launch,
            &bridge,
        );
        metadata["requested_ticks"] = json!(limit);
        metadata["generation"] = json!(0);
        let replay_directory = settings
            .replay_directory
            .clone()
            .unwrap_or_else(|| output.parent().unwrap_or(Path::new("replays")).to_owned());
        let trk_records_eligible = !continuing_lap_data
            && script.is_none()
            && settings.mode == RunMode::Interactive
            && !settings.statistics_untracked
            && launch.metadata.checkpoint_sha256.is_none()
            && launch.metadata.source_tick == 0
            && settings.resumed_from.is_none();
        let mut log = RunLog::start(output, settings, metadata, launch, initial)?;
        if log.states.is_some() {
            let snapshot = bridge.checkpoint()?;
            snapshot.write_new(&output.join(INITIAL_CHECKPOINT))?;
            log.manifest["initial_checkpoint_sha256"] = json!(snapshot.sha256()?);
        }
        let mut sim = Self {
            network: None,
            debug_draft: None,
            debug_error: None,
            bridge,
            initial,
            previous: initial,
            current: initial,
            last_input: [[0; 4]; crate::bridge::MAX_PLAYERS],
            script,
            limit,
            log,
            root_output: output.to_owned(),
            replay_directory,
            finished: false,
            wait_for_race_confirmation: false,
            race_confirmed: false,
            failed: false,
            clock: Clock::default(),
            race: None,
            driving_laps: Vec::new(),
            driving_replay_tick: 0,
            playback: None,
            rewind: None,
            resume_job: None,
            resume_waiting: false,
            rewind_checkpoint: None,
            #[cfg(feature = "graphics")]
            lighting,
            #[cfg(feature = "graphics")]
            shown_lighting: None,
            #[cfg(feature = "graphics")]
            weather,
            rewind_error: None,
            #[cfg(feature = "graphics")]
            suspended_race: None,
            #[cfg(feature = "graphics")]
            replay_snapshot: None,
            #[cfg(feature = "graphics")]
            replay_seek: None,
            recorder: None,
            completed_recording: None,
            recording_schema: None,
            recording_offset: 0,
            realtime_recording: false,
            race_offset: 0,
            initial_race: None,
            restart_metadata: None,
            trk_records_eligible,
            start_hold: None,
            multiplayer_controllers: None,
            pending_recovery: Vec::new(),
            recording_error: None,
            profile_statistics_error: None,
            lap_database_error: None,
            result_database_error: None,
            result_history: results::History::default(),
            lap_collector: None,
            profile_race_id: None,
            profile_statistics_done: false,
            #[cfg(feature = "graphics")]
            replay_clouds: crate::particle_render::CloudHistory::default(),
            #[cfg(feature = "graphics")]
            replay_histories: std::collections::VecDeque::new(),
            #[cfg(feature = "graphics")]
            replay_history_start: 0,
            #[cfg(feature = "graphics")]
            replay_effects_stale: false,
            #[cfg(feature = "graphics")]
            trails,
        };
        let mut prefix = None;
        if let rewind::RaceStart::Resume(race, retained) = race_start {
            prefix = retained.map(|p| *p);
            sim.race = race.map(|race| *race);
            sim.race_offset = sim.race.as_ref().map_or(0, |r| r.elapsed_ticks);
            if sim.race.is_some() {
                sim.log.start_race_events()?;
                sim.record_race()?;
            }
        } else if let Some(race) = qualifying {
            sim.race = Some(race);
            sim.log.start_race_events()?;
            sim.record_race()?;
        } else if !playing_recording
            && let Some(minutes) = sim.log.launch.metadata.launch_options.minutes
        {
            sim.race = Some(crate::race::Session::new_timed(
                &sim.log.launch.track,
                minutes,
                &sim.initial,
                sim.bridge.ids.clone(),
            )?);
            sim.log.start_race_events()?;
            sim.record_race()?;
        } else if !playing_recording
            && let Some(kilometers) = sim.log.launch.metadata.launch_options.kilometers
        {
            sim.race = Some(crate::race::Session::new_kilometers(
                &sim.log.launch.track,
                kilometers,
                &sim.initial,
                sim.bridge.ids.clone(),
            )?);
            sim.log.start_race_events()?;
            sim.record_race()?;
        } else if !playing_recording && let rewind::RaceStart::Launch(Some(laps)) = race_start {
            sim.enable_race(laps)?;
        }
        if let Some(race) = &mut sim.race
            && !continuing_lap_data
        {
            let metadata = &sim.log.launch.metadata;
            race.staggered_qualifying = metadata.launch_options.staggered_qualifying;
            race.rally = metadata.launch_options.rally.enabled;
            if metadata.launch_options.missed_checkpoints.penalties() {
                race.penalise_missed_checkpoints();
            }
            if metadata.launch_options.rolling_start {
                race.roll();
            }
            race.retire_on_terminal_damage(metadata.settings);
            if race.individual_starts() {
                for (i, r) in race.racers.iter_mut().enumerate() {
                    let rank = metadata
                        .roster
                        .get(i)
                        .map_or(i, |driver| driver.grid_slot_or(i))
                        as u64;
                    let interval = metadata.launch_options.rally.start_interval as u64 * 100;
                    r.schedule_stage_start(rank * interval);
                }
            }
        }
        sim.initial_race = sim.race.clone();
        sim.begin_driving_laps();
        sim.begin_result_history(continuing_lap_data);
        if !continuing_lap_data {
            sim.begin_lap_collection();
        } else {
            sim.lap_database_error = sim.log.manifest["lap_database_error"]
                .as_str()
                .map(str::to_owned);
        }
        sim.begin_profile_race();
        sim.start_recording_from(prefix)?;
        sim.log.save()?;
        Ok(sim)
    }
    fn begin_profile_race(&mut self) {
        self.profile_statistics_done = false;
        self.profile_statistics_error = None;
        self.profile_race_id = None;
        if self.log.settings.mode == RunMode::Interactive
            && !self.log.settings.statistics_untracked
            && self.log.launch.metadata.checkpoint_sha256.is_none()
            && self.script.is_none()
            && self.race.as_ref().is_some_and(|r| !r.qualifying)
            && self.log.settings.profile_directory.is_some()
            && self
                .log
                .launch
                .metadata
                .roster
                .iter()
                .any(|p| p.profile_id.is_some())
        {
            self.profile_race_id = Some(reverserally_engine::profiles::new_id());
        }
        self.log.settings.profile_race_id = self.profile_race_id.clone();
        self.log
            .manifest
            .as_object_mut()
            .unwrap()
            .remove("profile_statistics_status");
        self.log
            .manifest
            .as_object_mut()
            .unwrap()
            .remove("profile_statistics_error");
    }
    fn award_profile_statistics(&mut self) {
        if self.profile_statistics_done
            || self.failed
            || self.playback.is_some()
            || !self.race.as_ref().is_some_and(|r| r.complete())
        {
            return;
        }
        let Some(race_id) = &self.profile_race_id else {
            return;
        };
        let result = (|| -> Result<()> {
            use reverserally_engine::profile_stats::{Award, RaceResult};
            let race = self.race.as_ref().unwrap();
            let roster = &self.log.launch.metadata.roster;
            let points = self.log.settings.captured_points()?;
            let classification = race.classification(&points, self.log.settings.pole);
            let awards: Vec<_> = race
                .finish_order
                .iter()
                .enumerate()
                .filter_map(|(position, &i)| {
                    roster[i].profile_id.as_ref().map(|id| Award {
                        profile_id: id.clone(),
                        epoch: roster[i].statistics_epoch.unwrap_or(0),
                        position: position + 1,
                        fastest_lap: classification[i].fastest_lap,
                        pole: classification[i].pole,
                        points: classification[i].points,
                    })
                })
                .collect();
            if awards.is_empty() {
                return Ok(());
            }
            let directory = self
                .log
                .settings
                .profile_directory
                .as_deref()
                .context("Missing profile directory")?;
            reverserally_engine::profile_stats::apply(
                directory,
                &RaceResult {
                    race_id: race_id.clone(),
                    season: false,
                    awards,
                },
            )
        })();
        match result {
            Ok(()) => {
                self.profile_statistics_done = true;
                self.profile_statistics_error = None;
                self.log.manifest["profile_statistics_status"] = json!("saved");
                self.log
                    .manifest
                    .as_object_mut()
                    .unwrap()
                    .remove("profile_statistics_error");
            }
            Err(e) => {
                let error = format!("Race statistics could not be saved: {e:#}");
                eprintln!("{error}");
                self.log.manifest["profile_statistics_error"] = json!(error);
                self.profile_statistics_error = Some(error);
            }
        }
    }
    pub fn tracks_profile_statistics(&self) -> bool {
        self.profile_race_id.is_some() && self.playback.is_none() && !self.failed
    }
    pub fn is_android_spike(&self) -> bool {
        cfg!(feature = "android-spike") && self.log.settings.android_spike
    }

    #[cfg(all(feature = "graphics", feature = "android-spike"))]
    pub fn is_android(&self) -> bool {
        self.is_android_spike() || self.is_android_app()
    }

    pub fn is_android_app(&self) -> bool {
        self.log.settings.android_app
    }
    fn save_track_record(&mut self) -> Result<()> {
        if self.log.launch.metadata.launch_options.reverse_track {
            return Ok(());
        }
        if self.log.launch.track.is_gr2() {
            load_track_record(
                &mut self.log.manifest,
                self.log.settings.lap_database_path.as_deref(),
                &mut self.log.launch,
                &self.bridge,
            );
            return Ok(());
        }
        let path = self.log.launch.track.source.clone();
        let hash = self.log.launch.track.course_sha256.clone();
        let (path, hash) = (path.as_str(), hash.as_str());
        let mut best = Vec::new();
        for (driver, racer) in self.lap_observers().iter().enumerate() {
            for (lap, ticks) in racer.record_laps() {
                if ticks > 0 && ticks <= u64::from(u16::MAX) {
                    best.push((driver, lap, ticks));
                    best.sort_by_key(|&(_, _, time)| time);
                    best.truncate(7);
                }
            }
        }
        if best.is_empty() {
            return Ok(());
        }
        let unix_ms = u64::try_from(
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)?
                .as_millis(),
        )?;
        let laps = best
            .iter()
            .map(|&(driver, _, ticks)| {
                let player = self
                    .log
                    .launch
                    .metadata
                    .roster
                    .get(driver)
                    .context("Missing record car definition")?;
                Ok(reverserally_engine::track_records::Lap {
                    centiseconds: ticks,
                    driver: player.label.clone(),
                    car_definition: player.definition.clone(),
                    unix_ms,
                })
            })
            .collect::<Result<Vec<_>>>()?;
        let saved = reverserally_engine::track_records::save(Path::new(path), hash, &laps)?;
        let (driver, _, ticks) = best[0];
        let link_ghost = saved.changed
            && saved.records.best().map(|r| r.centiseconds) == Some(ticks)
            && saved
                .previous
                .best()
                .is_none_or(|before| ticks < before.centiseconds);
        let record = saved.records.best().cloned();
        self.log.launch.track.records = saved.records;
        if link_ghost {
            if let Err(error) = self.link_record_ghost(driver, ticks, record) {
                self.lap_collection_failed(error);
            } else {
                self.flush_lap_collection();
            }
        }
        Ok(())
    }
    pub fn remaining(&self) -> u64 {
        if let Some(p) = &self.playback {
            return p.reader.ticks.saturating_sub(p.reader.tick);
        }
        if self.race.as_ref().is_some_and(|r| r.complete())
            && (!self.wait_for_race_confirmation || self.race_confirmed)
        {
            return 0;
        }
        self.limit
            .map(|n| n.saturating_sub(self.bridge.tick))
            .unwrap_or(u64::MAX)
    }
    /// Explicit tick runs use recorder backpressure, independently of presentation mode.
    pub fn advance(&mut self, count: usize, live: InputFrame) -> Result<()> {
        ensure!(
            !self.debug_control_active(),
            "Cannot advance during debug control"
        );
        ensure!(
            !self.rewinding() && !self.resume_waiting,
            "Rewind/countdown cannot advance physics"
        );
        if self.race.is_some()
            || !self.driving_laps.is_empty()
            || self.recorder.is_some()
            || self.rewind.is_some()
            || !self.pending_recovery.is_empty()
        {
            // Observe every race tick, including the finish deadline and live cool-down.
            for _ in 0..count.min(1000) {
                if self.remaining() == 0 {
                    break;
                }
                #[cfg(feature = "ai-profile")]
                let _profile =
                    reverserally_engine::ai_profile::CpuScope::race_tick(self.current.source_tick);
                self.advance_batch(1, live)?;
            }
            return Ok(());
        }
        self.advance_batch(count, live)
    }

    /// Wall-clock driving must not wait for disk/compression. All other callers
    /// (including tests of interactive sessions) consume every recorded tick.
    pub fn advance_realtime(&mut self, count: usize, live: InputFrame) -> Result<()> {
        self.realtime_recording = true;
        let result = self.advance(count, live);
        self.realtime_recording = false;
        result
    }

    fn enable_race(&mut self, laps: u32) -> Result<()> {
        self.race = Some(crate::race::Session::new(
            &self.log.launch.track,
            laps,
            &self.initial,
            self.bridge.ids.clone(),
        )?);
        self.log.start_race_events()?;
        self.record_race()
    }

    fn record_race(&mut self) -> Result<()> {
        if let Some(race) = &self.race {
            self.log.set_race(race)?;
        }
        Ok(())
    }

    pub fn has_start_sequence(&self) -> bool {
        self.race.is_some() || self.log.launch.metadata.launch_options.hotlap
    }
    #[cfg(feature = "graphics")]
    pub fn queue_recovery(&mut self, pressed: u32) -> Result<()> {
        if !self.bridge.recovery_enabled
            || self.script.is_some()
            || self.playback.is_some()
            || self.debug_control_active()
        {
            return Ok(());
        }
        let world = self.bridge.world()?;
        for slot in (0..self.current.count).filter(|&s| !self.bridge.ai[s]) {
            if pressed & (1 << slot) != 0
                && !world.waiting(slot)
                && !world.retired(slot)
                && !self
                    .race
                    .as_ref()
                    .is_some_and(|race| race.racers[slot].complete())
            {
                let id = self.bridge.ids[slot].clone();
                if !self.pending_recovery.contains(&id) {
                    self.pending_recovery.push(id);
                }
            }
        }
        Ok(())
    }
    pub fn queue_recorded_recovery(&mut self, event: &Value) -> Result<()> {
        self.pending_recovery = if event["recover"].is_null() {
            Vec::new()
        } else {
            serde_json::from_value(event["recover"].clone())?
        };
        Ok(())
    }
    /// Apply countdown samples once, through the recorded first-tick context.
    pub fn arm_start(&mut self, holds: [u8; crate::bridge::MAX_PLAYERS]) {
        if self.bridge.tick == 0
            && self.bridge.world().is_ok_and(|world| world.tick == 0)
            && self.has_start_sequence()
            && self.script.is_none()
            && self.playback.is_none()
            && self.race_offset == 0
        {
            self.start_hold = Some(
                (0..self.current.count)
                    .map(|i| {
                        if self.bridge.ai[i] {
                            0
                        } else {
                            holds[self.bridge.input_slots[i]]
                        }
                    })
                    .collect(),
            );
        }
    }

    fn advance_batch(&mut self, count: usize, live: InputFrame) -> Result<()> {
        let count = count.min(self.remaining() as usize).min(1000);
        if count == 0 {
            return Ok(());
        }
        let start_tick = self.bridge.tick;
        let mut controls: Vec<InputFrame> = match &self.script {
            Some(script) => script[start_tick as usize..start_tick as usize + count].to_vec(),
            None => vec![live; count],
        };
        if self.script.is_none() {
            for frame in &mut controls {
                *frame = map_live_inputs(live, &self.bridge.ai, &self.bridge.input_slots);
            }
        }
        let blue_flags = self.bridge.world()?.blue_flags.is_some();
        let mut context = self.race.as_ref().and_then(|race| {
            let ai = self.multiplayer_controllers.is_some()
                || self.start_hold.is_some()
                || self.bridge.ai.iter().any(|ai| *ai)
                || race.racers.iter().any(crate::race::Race::complete);
            (ai || blue_flags).then(|| {
                let mut context = race.ai_context_typed(start_tick);
                context.progress_only = !ai;
                context
            })
        });
        if let Some(holds) = &self.start_hold {
            if context.is_none() {
                context = Some(reverserally_engine::session::transport::RaceContext {
                    tick: start_tick,
                    laps: self.bridge.world()?.laps,
                    completed: vec![0; self.current.count],
                    ..Default::default()
                });
            }
            let context = context.as_mut().unwrap();
            if !self.bridge.ai.iter().any(|ai| *ai) && !context.timed {
                // Use the native lap horizon for the first-tick hold.
                context.laps = self.bridge.world()?.laps;
            }
            context.start_hold = Some(holds.clone());
        }
        if let (Some(modes), Some(context)) = (&self.multiplayer_controllers, &mut context) {
            context.controllers = modes.clone();
        }
        let native_start_tick = self.bridge.world()?.tick;
        let states = self
            .bridge
            .step_native(&controls, context, &self.pending_recovery)?;
        self.pending_recovery.clear();
        self.start_hold = None;
        for (i, (control, state)) in controls.into_iter().zip(states).enumerate() {
            #[cfg(feature = "ai-profile")]
            let _post_profile = reverserally_engine::ai_profile::CpuScope::new("post_tick");
            self.current = self
                .current
                .recovery_before_native(&state, &self.bridge.events[i]);
            #[cfg(feature = "graphics")]
            if self.bridge.particles.is_some()
                && let Some(terrain) = &self.bridge.terrain
            {
                for (player, trail) in self.trails.iter_mut().enumerate() {
                    trail.observe_weather(
                        start_tick + i as u64 + 1,
                        &state.cars[player],
                        &terrain.cells,
                        state.weather.wetness,
                        state.wheel_water[player],
                    );
                }
            }
            self.log.append(start_tick + i as u64, control, &state)?;
            if let Some(applied) = &mut self.log.applied {
                serde_json::to_writer(&mut *applied, &self.bridge.events[i])?;
                writeln!(applied)?;
            }
            let event_count = self.race.as_ref().map_or(0, |r| r.events.len());
            if let Some(race) = &mut self.race {
                race.observe(
                    self.race_offset + start_tick + i as u64 + 1,
                    &self.current,
                    &state,
                );
                if race.events.len() != event_count {
                    // Keep gate evidence durable without serializing the large
                    // track/terrain manifest on the driving thread at each gate.
                    self.log.race_events(&race.events[event_count..])?;
                }
            }
            let before = self.current;
            self.observe_driving_laps(&before, &state);
            if let Some(collector) = &mut self.lap_collector
                && let Err(error) = collector.observe(
                    native_start_tick + i as u64 + 1,
                    &self.current,
                    &state,
                    self.race.as_ref(),
                    self.bridge.excursions[i].as_ref(),
                    &self.bridge.grip[i],
                )
            {
                self.lap_collection_failed(error);
            }
            self.previous = self.current;
            self.current = state;
            self.last_input = control;
            if let Some(schema) = self
                .recording_schema
                .as_ref()
                .or_else(|| self.rewind.as_ref().map(|r| r.schema.as_ref()))
            {
                let race_value = crate::race::recording::snapshot(&self.race);
                let view_capture = schema.is_view();
                #[cfg(feature = "ai-profile")]
                let _history_profile =
                    reverserally_engine::ai_profile::CpuScope::new("history_capture");
                let captured = if let Some(recorder) = &mut self.recorder {
                    Some(if schema.is_view() {
                        schema
                            .capture_view(
                                self.bridge.world()?,
                                &self.current,
                                &crate::race::stored::snapshot(&self.race),
                            )
                            .and_then(|image| recorder.prepare(image))
                    } else {
                        recorder.capture_world(schema, self.bridge.world()?, &race_value)
                    })
                } else {
                    None
                };
                let result = (|| -> Result<()> {
                    let prepared = captured.transpose()?;
                    if let Some(rewind) = &mut self.rewind {
                        let history = rewind.history.as_mut().unwrap();
                        let world = self.bridge.world()?;
                        let result = if let Some(prepared) = &prepared
                            && !view_capture
                        {
                            history.push_prepared(world.tick, prepared)
                        } else {
                            history.push_world(world.tick, &rewind.schema, world, &race_value)
                        };
                        let result = result.and_then(|()| {
                            let history = rewind.history.as_mut().unwrap();
                            if let Some(collector) = &mut self.lap_collector {
                                collector.retain_history(*history.range().start());
                                while history.memory().total_bytes() + collector.history_bytes()
                                    > history.config.max_bytes
                                {
                                    let oldest = *history.range().start();
                                    ensure!(
                                        oldest < *history.range().end(),
                                        "Lap rewind history exceeds memory limit"
                                    );
                                    history.trim_before(collector.next_history_tick(oldest))?;
                                    collector.retain_history(*history.range().start());
                                }
                            }
                            Ok(())
                        });
                        if let Err(error) = result {
                            self.rewind_error = Some(format!("Rewind capture stopped: {error:#}"));
                            self.rewind = None;
                            if let Some(collector) = &mut self.lap_collector {
                                collector.disable_history();
                            }
                        }
                    }
                    if let Some(recorder) = &mut self.recorder {
                        let prepared = prepared.context("Missing recording capture")?;
                        let recording_tick = self.recording_offset + start_tick + i as u64 + 1;
                        let applied = &self.bridge.events[i];
                        let event = if view_capture {
                            recording::PendingEvent::from(crate::replay::playback_event(
                                control[..self.current.count].to_vec(),
                                applied,
                                self.previous.servicing != self.current.servicing,
                                &self.race,
                                event_count,
                            ))
                        } else {
                            let mut applied = applied.clone();
                            // Native requests restart at zero after continuation;
                            // the complete race recording keeps its original clock.
                            applied.tick = recording_tick;
                            if let Some(context) = &mut applied.context {
                                context.tick = recording_tick - 1;
                            }
                            recording::PendingEvent::from(
                                reverserally_engine::recording::NativeEvent {
                                    input: control[..self.current.count].to_vec(),
                                    applied,
                                    pit_changed: self.previous.servicing != self.current.servicing,
                                    race: self
                                        .race
                                        .as_ref()
                                        .map(|r| r.events[event_count..].to_vec()),
                                },
                            )
                        };
                        recorder.push_prepared(
                            self.recording_offset + self.bridge.tick,
                            prepared,
                            event,
                            !self.realtime_recording,
                        )?;
                    }
                    Ok(())
                })();
                if let Err(e) = result {
                    self.recording_error = Some(format!("{e:#}"));
                    eprintln!("{e:#}");
                    self.recorder.take();
                    self.recording_schema = None;
                }
            }
        }
        self.award_profile_statistics();
        self.publish_result();
        Ok(())
    }
    #[cfg(feature = "graphics")]
    pub fn end_session(&mut self) -> Result<()> {
        ensure!(self.playback.is_none(), "Cannot end recorded playback");
        let mut result = self.race.clone().context("No race session to end")?;
        result.end_session()?;
        result.validate(&self.bridge.ids)?;
        // The menu decision occurs after the last driving tick. Seal the recorded
        // physics timeline first, then save the final classification for results.
        self.finish("completed", None)?;
        self.race = Some(result);
        self.race_confirmed = true;
        self.award_profile_statistics();
        self.publish_result();
        self.record_race()?;
        self.log.save()
    }

    pub fn finish(&mut self, status: &str, error: Option<String>) -> Result<()> {
        self.cancel_debug_control();
        self.restore_parked_for_shutdown();
        if status != "failed" {
            self.publish_result();
        }
        self.flush_lap_collection();
        if self.playback.is_some() {
            self.finished = true;
            return Ok(());
        }
        let live_rewind = self.log.settings.live_rewind();
        if status != "failed"
            && !self.failed
            && !self.finished
            && self.log.settings.mode == RunMode::Interactive
            && self.trk_records_eligible
            && (!self.log.settings.statistics_untracked || live_rewind)
            && self.script.is_none()
            && (self.race.is_some() || self.log.launch.metadata.launch_options.hotlap)
            && let Err(error) = self.save_track_record()
        {
            eprintln!("Track records could not be saved: {error:#}");
            self.log.manifest["track_record_error"] =
                json!(format!("Track record could not be saved: {error:#}"));
        }
        if status == "failed" {
            self.abort_recording();
        } else {
            self.award_profile_statistics();
        }
        if let Some(recorder) = self.recorder.take() {
            let destination = recorder.path.clone();
            if let Err(e) = recorder.finish(status) {
                self.recording_error = Some(format!("{e:#}"));
                eprintln!("Replay recording failed: {e:#}");
            } else {
                self.completed_recording = Some(destination);
            }
            self.recording_schema = None;
        }
        self.record_race()?;
        if self.race.as_ref().is_some_and(|race| !race.complete()) {
            self.log.manifest["race"]["status"] = json!("unfinished");
            for participant in self.log.manifest["race"]["participants"]
                .as_array_mut()
                .unwrap()
            {
                if participant["status"] != "finished" {
                    participant["status"] = json!("unfinished");
                }
            }
        }
        if status == "completed" && !self.finished && self.log.states.is_some() {
            // Diagnostic logs keep the complete final world as hexadecimal
            // fields for independent verification.
            let world = self.bridge.world()?;
            let fields = reverserally_engine::physics::persistence::capture(world);
            let vehicles: Vec<_> = world
                .cars
                .iter()
                .map(|car| reverserally_engine::assets::hex(&car.state.raw))
                .collect();
            let material_sha256 = reverserally_engine::assets::sha256(&world.material);
            if let Some(particles) = &self.bridge.particles {
                fs::write(
                    self.log.path.join("final-particles.json"),
                    serde_json::to_vec(&particles.frame)?,
                )?;
            }
            self.log.manifest["final_vehicles_hex"] = json!(vehicles);
            if let Some(scene) = &self.bridge.scene {
                fs::write(
                    self.log.path.join("final-scene.json"),
                    serde_json::to_vec(scene)?,
                )?;
            }
            self.log.manifest["final_world_sha256"] =
                json!(reverserally_engine::session::digest(&fields)?);
            fs::write(
                self.log.path.join("final-world.json"),
                serde_json::to_vec(&fields)?,
            )?;
            if let Some(terrain) = &self.bridge.terrain {
                self.log.manifest["final_material_sha256"] = json!(material_sha256);
                fs::write(self.log.path.join("final-material.bin"), &terrain.cells)?;
            }
        }
        self.log.manifest["status"] = json!(status);
        self.log.manifest["error"] = json!(error);
        self.log.manifest["ticks"] = json!(self.bridge.tick);
        self.log.manifest["discarded_wall_seconds"] = json!(self.clock.discarded_seconds);
        let mut times = self.bridge.latency_ms.clone();
        times.sort_by(f64::total_cmp);
        if !times.is_empty() {
            let percentile = |p: f64| times[((times.len() - 1) as f64 * p).round() as usize];
            self.log.manifest["bridge_roundtrip_ms"] = json!({"requests":times.len(), "median":percentile(0.5), "p95":percentile(0.95), "p99":percentile(0.99)});
        }
        self.failed = status == "failed";
        self.log.save()?;
        #[cfg(feature = "ai-profile")]
        reverserally_engine::ai_profile::write(&self.log.run()?)?;
        self.finished = true;
        Ok(())
    }
    #[cfg(feature = "graphics")]
    pub fn reset(&mut self) -> Result<()> {
        ensure!(
            !self.rewinding() && !self.resume_waiting,
            "Cannot reset during rewind preparation"
        );
        let rewind_config = self
            .rewind
            .as_ref()
            .map(|r| r.history.as_ref().unwrap().config);
        self.rewind = None;
        self.start_hold = None;
        self.pending_recovery.clear();
        if !self.finished {
            self.finish("reset", None)?;
        }
        let state = self.bridge.reset()?;
        ensure!(
            state == self.initial,
            "Reset did not reproduce initial state"
        );
        let mut metadata = self.log.run()?;
        let mut launch = self.log.launch.clone();
        if let Some((physics, origin)) = self.restart_metadata.take() {
            for key in ["resumed_from", "statistics_untracked"] {
                if let Some(value) = origin.get(key) {
                    metadata[key] = value.clone();
                } else {
                    metadata.as_object_mut().unwrap().remove(key);
                }
            }
            launch.metadata = physics;
        }
        load_track_record(
            &mut metadata,
            self.log.settings.lap_database_path.as_deref(),
            &mut launch,
            &self.bridge,
        );
        for key in [
            "ticks",
            "error",
            "bridge_roundtrip_ms",
            "discarded_wall_seconds",
            "final_vehicles_hex",
            "final_collision",
            "final_material_sha256",
            "final_world_sha256",
            "render_timing",
        ] {
            metadata.as_object_mut().unwrap().remove(key);
        }
        metadata["generation"] = json!(self.bridge.generation);
        metadata.as_object_mut().unwrap().remove("race");
        let path = if self.log.states.is_some() {
            self.root_output
                .join(format!("restart-{:04}", self.bridge.generation))
        } else if metadata["recording"] != "rrr" {
            self.replay_directory.join("autosave.rrr")
        } else {
            Self::fresh_path(self.root_output.parent().unwrap_or(Path::new("replays")))?
        };
        self.log = RunLog::create(&path, metadata, launch, state)?;
        if self.log.states.is_some() {
            let snapshot = self.bridge.checkpoint()?;
            snapshot.write_new(&path.join(INITIAL_CHECKPOINT))?;
            self.log.manifest["initial_checkpoint_sha256"] = json!(snapshot.sha256()?);
        }
        self.current = state;
        self.previous = state;
        self.clock = Clock::default();
        self.race = self.initial_race.clone();
        self.race_offset = self.race.as_ref().map_or(0, |race| race.elapsed_ticks);
        if self.race_offset == 0
            && let Some(race) = &mut self.race
        {
            race.reset();
        }
        if self.race.is_some() {
            self.log.start_race_events()?;
        }
        self.record_race()?;
        self.log.save()?;
        #[cfg(feature = "graphics")]
        for trail in &mut self.trails {
            trail.clear();
        }
        self.finished = false;
        self.race_confirmed = false;
        self.failed = false;
        self.begin_result_history(false);
        self.begin_profile_race();
        self.begin_driving_laps();
        self.begin_lap_collection();
        self.start_recording()?;
        if let Some(config) = rewind_config {
            self.enable_rewind(config)?;
        }
        Ok(())
    }

    fn fresh_path(parent: &Path) -> Result<PathBuf> {
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)?
            .as_nanos();
        Ok(parent.join(format!("run-{stamp}.rrr")))
    }
    fn start_recording(&mut self) -> Result<()> {
        self.start_recording_from(None)
    }
    fn start_recording_from(&mut self, prefix: Option<recording::Prefix>) -> Result<()> {
        self.recording_offset = prefix.as_ref().map_or(0, |prefix| prefix.tick);
        self.recording_error = None;
        self.completed_recording = None;
        // Benchmarks, the fixed Android spike and editor test drives keep no replay files.
        if self.log.settings.benchmark.is_some()
            || self.is_android_spike()
            || self.log.settings.test_drive
        {
            return Ok(());
        }
        if self.bridge.world().is_err() {
            return Ok(());
        }
        if self.log.states.is_none() && self.log.settings.recording != Recording::Rrr {
            self.log.settings.recording = Recording::Autosave;
            self.log.path = self.replay_directory.join("autosave.rrr");
        }
        let result = (|| -> Result<(Schema, Writer)> {
            if let Some(prefix) = prefix {
                let world = self.bridge.world()?;
                let schema = prefix.continuation_schema(|schema| {
                    crate::race::recording::image(schema, world, &self.race)
                })?;
                ensure!(
                    prefix.history == crate::race::recording::history(&self.race)?,
                    "Rewind race history differs from recording prefix"
                );
                if !schema.is_view() {
                    self.rewind_checkpoint = Some(prefix.checkpoint()?);
                }
                let writer = Writer::from_prefix(
                    &self.log.path,
                    prefix,
                    self.log.settings.recording != Recording::Rrr,
                )?;
                return Ok((schema, writer));
            }
            let autosave = self.log.settings.recording != Recording::Rrr;
            let path = if autosave {
                self.replay_directory.join("autosave.rrr")
            } else {
                self.log.path.clone()
            };
            let world = self.bridge.world()?;
            if !self.log.settings.diagnostic_replay && self.log.states.is_none() {
                return crate::replay::playback_writer(
                    &path,
                    autosave,
                    world,
                    &self.race,
                    recording::stored::Launch::capture(&self.log.launch, &self.bridge.payload),
                    &self.log.manifest,
                    self.bridge.replay_assets()?,
                );
            }
            let schema = Schema::new(world);
            let image = crate::race::recording::image(&schema, world, &self.race)?;
            let header = json!({
                "compatibility": recording::COMPATIBILITY,
                "observation_schema": 5,
                "race_history": crate::race::recording::history(&self.race)?,
                "ready": self.log.launch.stored(&self.bridge.payload)?,
                "metadata": initialization_metadata(&self.log.run()?)?,
            });
            let checkpoint = std::sync::Arc::new(self.bridge.checkpoint()?.without_script());
            self.rewind_checkpoint = Some(checkpoint.clone());
            let writer =
                Writer::session(&path, header, image, schema.clone(), checkpoint, autosave)?;
            Ok((schema, writer))
        })();
        match result {
            Ok((schema, writer)) => {
                self.bridge.set_diagnostic_evidence(!schema.is_view());
                self.recorder = Some(writer);
                self.recording_schema = Some(schema);
            }
            Err(e) => {
                self.recording_error = Some(format!("Replay recording could not start: {e:#}"));
                eprintln!("{}", self.recording_error.as_ref().unwrap());
            }
        }
        Ok(())
    }
    #[cfg(feature = "graphics")]
    pub fn save_replay(&mut self, path: &Path) -> Result<std::sync::mpsc::Receiver<Result<()>>> {
        if let Some(playback) = &self.playback {
            return playback.reader.save(path);
        }
        if self.finished && self.recording_error.is_none() {
            return Reader::open(
                self.completed_recording
                    .as_deref()
                    .unwrap_or(&self.log.path),
            )?
            .save(path);
        }
        let recorder = self.recorder.as_mut().ok_or_else(|| {
            anyhow::anyhow!(
                self.recording_error
                    .clone()
                    .unwrap_or_else(|| "Replay recording is unavailable".into())
            )
        })?;
        recorder.save(path)
    }
    #[cfg(feature = "graphics")]
    pub fn open_race_replay(&mut self, snapshot: ReplaySnapshot) -> Result<()> {
        ensure!(self.playback.is_none(), "Already viewing a replay");
        let mut viewer =
            Self::open_replay(&snapshot.0, &self.replay_directory.join("playback.rrr"))?;
        viewer.replay_snapshot = Some(snapshot);
        self.install_race_replay(viewer)
    }
    #[cfg(feature = "graphics")]
    pub fn prepare_race_replay(&mut self) -> Result<std::sync::mpsc::Receiver<Result<Self>>> {
        ensure!(self.playback.is_none(), "Already viewing a replay");
        ensure!(
            self.recording_error.is_none(),
            "{}",
            self.recording_error
                .as_deref()
                .unwrap_or("Replay recording is unavailable")
        );
        ensure!(
            self.recorder.is_some() || (self.finished && self.completed_recording.is_some()),
            "Replay recording is unavailable"
        );
        let pending = if let Some(writer) = &mut self.recorder {
            Some(writer.view()?)
        } else {
            None
        };
        let source = self
            .completed_recording
            .as_ref()
            .unwrap_or(&self.log.path)
            .clone();
        let output = self.replay_directory.join("playback.rrr");
        let lap_database_path = self.log.settings.lap_database_path.clone();
        let (tx, rx) = std::sync::mpsc::sync_channel(1);
        std::thread::spawn(move || {
            let result = (|| -> Result<Self> {
                let reader = if let Some(pending) = pending {
                    pending.recv().context("Replay writer stopped")??
                } else {
                    Reader::open(&source)?
                };
                let mut sim = Self::from_reader(reader, &output)?;
                sim.log.settings.lap_database_path = lap_database_path;
                sim.prepare_replay_seeks();
                Ok(sim)
            })();
            let _ = tx.send(result);
        });
        Ok(rx)
    }
    #[cfg(feature = "graphics")]
    pub fn install_race_replay(&mut self, mut viewer: Self) -> Result<()> {
        ensure!(self.playback.is_none(), "Already viewing a replay");
        viewer.log.settings.android_app = self.is_android_app();
        // Keep the native world, writer, race, scripts and visual histories intact.
        self.clock.clear();
        let race = std::mem::replace(self, viewer);
        self.suspended_race = Some(Box::new(race));
        Ok(())
    }
    #[cfg(feature = "graphics")]
    pub fn return_to_race(&mut self) -> Result<()> {
        let race = self
            .suspended_race
            .take()
            .ok_or_else(|| anyhow::anyhow!("No suspended race"))?;
        *self = *race;
        self.previous = self.current;
        self.bridge.scene_previous = self.bridge.scene.clone();
        self.clock.clear();
        Ok(())
    }
    pub fn open_replay(path: &Path, output: &Path) -> Result<Self> {
        let reader = Reader::open(path)?;
        Self::from_reader(reader, output)
    }
    fn from_reader(mut reader: Reader, output: &Path) -> Result<Self> {
        let ready = reader.header["ready"].clone();
        let view = reader.schema.is_view();
        let (mut launch, payload) = if view {
            serde_json::from_value::<recording::stored::Launch>(ready)
                .context("Invalid recorded launch")?
                .restore()?
        } else {
            reverserally_engine::session::Launch::from_stored(ready)?
        };
        reverserally_engine::assets::car_hd::storage::restore(&mut launch)?;
        // Playback starts from the recording's first keyframe, wherever a
        // forked reader was.
        reader.seek(0)?;
        let first = reader.observation(0)?;
        let initial = reverserally_engine::session::transport::InitialState {
            frame: first.frame,
            material: payload.material.clone(),
            scene_previous: first.scene.clone(),
            scene: first.scene,
            particles: first.particles,
        };
        let mut metadata = if view {
            serde_json::from_value::<recording::stored::Manifest>(reader.header["metadata"].clone())
                .context("Invalid recorded run manifest")?
                .restore()?
        } else {
            reader.header["metadata"].clone()
        };
        // Indexing below turns a missing (null) manifest into an object and
        // would panic on any other shape.
        ensure!(
            metadata.is_object() || metadata.is_null(),
            "Recorded run manifest is not an object"
        );
        metadata["recording"] = json!("off");
        metadata["mode"] = json!("playback");
        // Runtime storage paths come from the current installation, not the recording.
        metadata
            .as_object_mut()
            .expect("the manifest became an object above")
            .remove("lap_database_path");
        metadata["statistics_untracked"] = json!(true);
        metadata["replay_directory"] = json!(output.parent().unwrap_or(Path::new("replays")));
        let (bridge, launch) = Bridge::recorded(launch, payload, initial)?;
        let mut sim = Self::new(bridge, launch, output, metadata, None, None)?;
        sim.script = None;
        sim.playback = Some(Playback {
            reader,
            paused: true,
            #[cfg(feature = "graphics")]
            speed: 1.,
        });
        sim.seek_replay(0)?;
        // The first observation supplies the recorded race. Refresh any
        // free-driving observers created before that race was available.
        sim.begin_driving_laps();
        Ok(sim)
    }
    #[cfg(feature = "graphics")]
    pub fn reverse_playback(&self) -> bool {
        self.rewinding()
            || self
                .playback
                .as_ref()
                .is_some_and(|p| p.speed < 0. && !p.paused)
    }
    #[cfg(feature = "graphics")]
    pub fn refresh_replay_effects(&mut self) -> Result<()> {
        if self.replay_seeking() {
            return Ok(());
        }
        if self.replay_effects_stale && !self.reverse_playback() {
            self.seek_replay(self.bridge.tick)?;
        }
        Ok(())
    }
    pub fn seek_replay(&mut self, tick: u64) -> Result<()> {
        self.seek_replay_controlled(tick, &|| false).map(|_| ())
    }
    fn seek_replay_controlled(&mut self, tick: u64, cancelled: &dyn Fn() -> bool) -> Result<bool> {
        let discontinuity = self.bridge.tick + 1 != tick;
        let metadata = &self.log.launch.metadata;
        let water_rate = metadata.weather.water_rate(metadata.weather_cycle_ticks);
        #[cfg(feature = "graphics")]
        if self.reverse_playback() {
            // Reverse frames display one recorded state without replaying the
            // preceding effects history. Restore that history on pause/forward.
            if !self.replay_effects_stale {
                for trail in &mut self.trails {
                    trail.clear();
                }
            }
            self.replay_effects_stale = true;
        } else if discontinuity || self.replay_effects_stale {
            self.replay_effects_stale = false;
            // These checkpoints contain presentation history, never world state.
            let cached = self
                .replay_histories
                .iter()
                .filter(|h| h.tick <= tick && tick - h.tick < 50)
                .max_by_key(|h| h.tick);
            let start = if let Some(history) = cached {
                self.trails = history.trails.clone();
                self.replay_clouds = history.clouds.clone();
                self.replay_history_start = 0;
                history.tick + 1
            } else {
                for trail in &mut self.trails {
                    trail.clear();
                }
                self.replay_clouds = crate::particle_render::CloudHistory::default();
                let start = tick.saturating_sub(REPLAY_HISTORY_TICKS);
                self.replay_history_start = start;
                start
            };
            if !self.observe_replay_history(start..tick, water_rate, cancelled)? {
                return Ok(false);
            }
        }
        let playback = self.playback.as_mut().context("Not a replay")?;
        if cancelled() || !playback.reader.seek_playback(tick, water_rate, cancelled)? {
            return Ok(false);
        }
        self.show_replay_tick(tick)?;
        if discontinuity {
            self.previous = self.current;
            self.bridge.scene_previous = self.bridge.scene.clone();
            self.clock.clear();
        }
        Ok(true)
    }
    /// Playback changes only the recorded-state cursor, never the native simulation.
    #[cfg(feature = "graphics")]
    pub fn advance_playback(&mut self, elapsed: f64) -> Result<()> {
        #[cfg(feature = "graphics")]
        if self.replay_seeking() {
            self.clock.clear();
            return Ok(());
        }
        let playback = self
            .playback
            .as_ref()
            .ok_or_else(|| anyhow::anyhow!("Not a replay"))?;
        if playback.paused {
            self.clock.clear();
            return Ok(());
        }
        let reverse = playback.speed < 0.;
        let speed = playback.speed.abs();
        let count = self.clock.add(elapsed * speed, true);
        if reverse {
            // Restore visual history once per rendered frame, rather than for every tick.
            let target = self
                .playback
                .as_ref()
                .unwrap()
                .reader
                .tick
                .saturating_sub(count as u64);
            if target != self.bridge.tick {
                let remainder = self.clock.accumulator;
                self.seek_replay(target)?;
                self.clock.accumulator = remainder;
            }
        } else {
            for _ in 0..count {
                let reader = &self.playback.as_ref().unwrap().reader;
                if reader.tick == reader.ticks {
                    break;
                }
                self.seek_replay(reader.tick + 1)?;
            }
        }
        let playback = self.playback.as_mut().unwrap();
        if (reverse && playback.reader.tick == 0)
            || (!reverse && playback.reader.tick == playback.reader.ticks)
        {
            playback.paused = true;
            self.clock.clear();
        }
        #[cfg(feature = "graphics")]
        self.refresh_replay_effects()?;
        Ok(())
    }
    fn show_replay_tick(&mut self, tick: u64) -> Result<()> {
        #[cfg(feature = "graphics")]
        let reverse = self.reverse_playback();
        let p = self
            .playback
            .as_mut()
            .ok_or_else(|| anyhow::anyhow!("Not a replay"))?;
        debug_assert_eq!(p.reader.tick, tick);
        #[cfg(feature = "graphics")]
        let ordinary = p.reader.schema.is_view();
        let packet = p
            .reader
            .observation_since(self.bridge.generation, self.bridge.tick)?;
        #[cfg(feature = "graphics")]
        let impacts =
            ordinary.then(|| recording::view::ImpactFrame::new(&packet.frame, &packet.sound));
        let race = crate::race::recording::restore_recorded(
            &p.reader.schema,
            packet.race.clone(),
            self.race.take(),
            &p.reader.history,
            &self.bridge.ids,
        )?;
        self.observe_driving_replay(tick)?;
        self.previous = self.current;
        self.current = self.bridge.show_recorded(packet, tick)?;
        self.race = race;
        #[cfg(feature = "graphics")]
        if reverse {
            // Only the particles in this recorded snapshot are shown in reverse;
            // never link them to clouds from a later tick.
            self.replay_clouds = crate::particle_render::CloudHistory::default();
            for (i, trail) in self.trails.iter_mut().enumerate() {
                trail.wheel_motion.observe(tick, &self.current.cars[i]);
            }
        }
        #[cfg(feature = "graphics")]
        if !(reverse && ordinary)
            && let Some(particles) = &self.bridge.particles
        {
            self.replay_clouds.observe_replay(
                self.bridge.generation,
                tick,
                &particles.frame.items,
                impacts,
            );
        }
        #[cfg(feature = "graphics")]
        if !reverse && let Some(terrain) = &self.bridge.terrain {
            for (i, trail) in self.trails.iter_mut().enumerate() {
                trail.observe_weather(
                    tick,
                    &self.current.cars[i],
                    &terrain.cells,
                    self.current.weather.wetness,
                    self.current.wheel_water[i],
                );
            }
        }
        #[cfg(feature = "graphics")]
        if !reverse
            && tick.is_multiple_of(50)
            && (self.replay_history_start == 0
                || tick >= self.replay_history_start + REPLAY_HISTORY_TICKS)
        {
            self.replay_histories.retain(|history| history.tick != tick);
            self.replay_histories.push_back(ReplayHistory {
                tick,
                trails: self.trails.clone(),
                clouds: self.replay_clouds.clone(),
            });
            while self.replay_histories.len() > 26 {
                self.replay_histories.pop_front();
            }
        }
        if tick == self.playback.as_ref().unwrap().reader.ticks {
            self.playback.as_mut().unwrap().paused = true;
        }
        Ok(())
    }
    #[cfg(feature = "graphics")]
    fn observe_replay_history(
        &mut self,
        range: std::ops::Range<u64>,
        water_rate: f32,
        cancelled: &dyn Fn() -> bool,
    ) -> Result<bool> {
        let reader = &mut self.playback.as_mut().unwrap().reader;
        reader.visit_playback_history(range, water_rate, cancelled, |tick, observation| {
            for (i, (trail, values)) in self.trails.iter_mut().zip(&observation.cars).enumerate() {
                let state = crate::bridge::State { values: *values };
                let water = observation.wheel_water[i];
                match observation.material {
                    recording::HistoryMaterial::Flat(cells) => {
                        trail.observe_weather(tick, &state, cells, observation.wetness, water);
                    }
                    recording::HistoryMaterial::Pages(cells) => {
                        trail.observe_surface(
                            tick,
                            &state,
                            (cells, cells.len().isqrt()),
                            observation.wetness,
                            water,
                        );
                    }
                }
            }
            self.replay_clouds.observe_replay(
                self.bridge.generation,
                tick,
                &observation.particles,
                observation.impacts,
            );
            if tick.is_multiple_of(50)
                && (self.replay_history_start == 0
                    || tick >= self.replay_history_start + REPLAY_HISTORY_TICKS)
            {
                self.replay_histories.retain(|h| h.tick != tick);
                self.replay_histories.push_back(ReplayHistory {
                    tick,
                    trails: self.trails.clone(),
                    clouds: self.replay_clouds.clone(),
                });
                while self.replay_histories.len() > 26 {
                    self.replay_histories.pop_front();
                }
            }
        })
    }
    pub fn resume_replay(&mut self, keep: bool, destination: Option<&Path>) -> Result<()> {
        #[cfg(feature = "graphics")]
        ensure!(
            !self.replay_seeking(),
            "Wait for the selected replay tick to finish loading"
        );
        let p = self
            .playback
            .as_ref()
            .ok_or_else(|| anyhow::anyhow!("Not a replay"))?;
        ensure!(
            !self.race.as_ref().is_some_and(|r| r.complete()),
            "This race has already finished; choose an earlier point"
        );
        let cp = p.reader.continuation()?;
        let initial_sha256 = p
            .reader
            .checkpoint()?
            .map(|checkpoint| checkpoint.sha256())
            .transpose()?;
        let source =
            json!({"path":p.reader.path,"tick":p.reader.tick,"initial_sha256":initial_sha256});
        let session = reverserally_engine::session::Session::from_checkpoint(cp, &json!({}))?;
        let (bridge, mut launch) = Bridge::from_session(session, json!({}))?;
        let current = bridge.initial_frame()?;
        // The continuation keeps the replay's car presentations and track view
        // with its records.
        launch.visuals = self.log.launch.visuals.clone();
        launch.track = self.log.launch.track.clone();
        let keep = keep || destination.is_some();
        let path = match destination {
            Some(p) => p.to_owned(),
            None if keep => Self::fresh_path(&self.replay_directory)?,
            None => self.replay_directory.join("autosave.rrr"),
        };
        ensure!(
            !keep || (!path.exists() && !path.with_extension("rrr.partial").exists()),
            "Continuation destination exists"
        );
        let mut metadata = self.log.run()?;
        metadata["recording"] = json!(if keep { "rrr" } else { "autosave" });
        metadata["mode"] = json!("interactive");
        metadata["resumed_from"] = source;
        metadata["profile_race_id"] = Value::Null;
        metadata["statistics_untracked"] = json!(true);
        self.profile_race_id = None;
        self.profile_statistics_done = false;
        self.profile_statistics_error = None;
        let log = RunLog::create(&path, metadata, launch, current)?;
        self.bridge = bridge;
        self.initial = current;
        self.current = current;
        self.previous = current;
        self.log = log;
        self.initial_race = self.race.clone();
        self.race_offset = self.race.as_ref().map_or(0, |r| r.elapsed_ticks);
        self.script = None;
        self.limit = None;
        self.playback = None;
        self.begin_result_history(true);
        self.begin_driving_laps();
        self.begin_lap_collection();
        self.clock.clear();
        self.finished = false;
        self.race_confirmed = false;
        self.failed = false;
        #[cfg(feature = "graphics")]
        for trail in &mut self.trails {
            trail.clear();
        }
        self.start_recording()?;
        Ok(())
    }

    pub fn abort_recording(&mut self) {
        self.recorder.take();
        self.recording_schema = None;
    }

    pub fn save_checkpoint(&mut self, path: &Path) -> Result<()> {
        ensure!(
            !self.is_android_app(),
            "Checkpoints are unavailable on Android"
        );
        let snapshot = self.bridge.checkpoint()?;
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        snapshot.write_new(path)?;
        self.log.manifest["last_checkpoint"] = json!(path);
        self.log.save()
    }
}

fn map_live_inputs(
    live: InputFrame,
    ai: &[bool; crate::bridge::MAX_PLAYERS],
    slots: &[usize; crate::bridge::MAX_PLAYERS],
) -> InputFrame {
    std::array::from_fn(|i| if ai[i] { [0; 4] } else { live[slots[i]] })
}

impl Drop for Simulation {
    fn drop(&mut self) {
        if !self.finished {
            self.abort_recording();
            if let Err(error) = self.finish("interrupted", None) {
                eprintln!(
                    "Cannot finish the interrupted run in {}: {error:#}",
                    self.log.path.display()
                );
            }
        }
        self.flush_result_history();
    }
}

#[cfg(all(test, feature = "graphics"))]
mod view_tests;

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn human_profile_uses_arrows_in_sixth_grid_slot_and_ai_stays_neutral() {
        let mut ai = [true; crate::bridge::MAX_PLAYERS];
        ai[5] = false;
        let mut slots = std::array::from_fn(|i| i);
        slots[5] = 0;
        let mut live = [[0; 4]; crate::bridge::MAX_PLAYERS];
        live[0] = [1, 0, 1, 0];
        let mapped = map_live_inputs(live, &ai, &slots);
        assert_eq!(mapped[5], live[0]);
        assert!(mapped[..5].iter().all(|keys| *keys == [0; 4]));
        assert_eq!(
            map_live_inputs(
                live,
                &[false; crate::bridge::MAX_PLAYERS],
                &std::array::from_fn(|i| i)
            ),
            live
        );
    }
    #[test]
    fn exact_clock_preserves_ticks_across_fps_and_stalls() {
        for fps in [30, 60, 144] {
            let mut clock = Clock::default();
            let mut ticks = 0;
            for frame in 0..fps * 10 {
                ticks += clock.add(1.0 / fps as f64 + if frame == 50 { 1.0 } else { 0.0 }, true);
            }
            while clock.accumulator >= DT {
                ticks += clock.add(0.0, true);
            }
            assert_eq!(ticks, 1100);
            assert!(clock.accumulator < 1e-8);
            assert_eq!(clock.discarded_seconds, 0.0);
        }
    }
    #[test]
    fn live_stall_is_bounded_and_pause_clears_backlog() {
        let mut clock = Clock::default();
        assert_eq!(clock.add(5.0, false), 8);
        assert!((clock.discarded_seconds - 4.92).abs() < 1e-10);
        clock.add(0.005, false);
        clock.clear();
        assert_eq!(clock.add(0.005, false), 0);
    }
    #[test]
    fn quarter_speed_clock_preserves_fixed_steps_fractions_and_wall_time_limits() {
        for fps in [30, 60, 144, 360] {
            let mut clock = Clock::default();
            let ticks: usize = (0..fps * 4)
                .map(|_| clock.add_scaled(1. / fps as f64, false, 0.25))
                .sum();
            assert_eq!(ticks, 100);
            assert!(clock.accumulator < 1e-8);
            assert_eq!(clock.discarded_seconds, 0.);
        }
        let mut clock = Clock::default();
        assert_eq!(clock.add_scaled(0.02, false, 0.25), 0);
        assert!((clock.alpha() - 0.5).abs() < 1e-10);
        assert_eq!(clock.add_scaled(0.01, false, 0.25), 0);
        assert_eq!(clock.add(0.0025, false), 1);
        assert!(clock.accumulator < 1e-10);
        assert_eq!(clock.add_scaled(5., false, 0.25), 2);
        assert!((clock.discarded_seconds - 4.92).abs() < 1e-10);
        assert_eq!(clock.add(0.04, false), 4);
        clock.clear();
        assert_eq!(clock.add_scaled(0.02, false, 0.25), 0);
    }
}

#[cfg(test)]
mod metadata_tests {
    use super::*;
    #[cfg(feature = "graphics")]
    #[test]
    fn human_only_race_hands_off_the_finished_driver_on_the_next_tick() {
        let f = crate::test_fixture::Fixture::new();
        let roster = [0, 1]
            .map(|i| json!({"car":"test.car","car_index":0,"controller":"human","input_slot":i}));
        fs::write(
            f.0.join("roster.json"),
            serde_json::to_vec(&roster).unwrap(),
        )
        .unwrap();
        let options = json!({"roster":f.0.join("roster.json"),"track":f.0.join("test.trk"),
            "palette":f.0.join("test.pal"),"no_scenery":true,"laps":3});
        let (bridge, ready) = Bridge::start(&f.0, options).unwrap();
        let mut sim = Simulation::new(
            bridge, ready, &f.0.join("race"),
            json!({"recording":"off","mode":"interactive","points":reverserally_engine::settings::Points::default()}),
            None, Some(3),
        ).unwrap();
        let mut keys = [[0; 4]; crate::bridge::MAX_PLAYERS];
        keys[0] = [0, 1, 1, 0];
        sim.advance(1, keys).unwrap();
        assert!(sim.bridge.events[0].decisions[0].is_none());
        sim.race.as_mut().unwrap().racers[0].flagged = true;
        sim.advance(1, keys).unwrap();
        assert!(sim.bridge.events[0].decisions[0].is_some());
        assert!(sim.bridge.events[0].decisions[1].is_none());
        assert!(sim.race.as_ref().unwrap().racers[0].complete());
        assert!(!sim.race.as_ref().unwrap().complete());
    }

    #[cfg(feature = "graphics")]
    fn fixed_skills(
        f: &crate::test_fixture::Fixture,
    ) -> reverserally_engine::ai_skills::Assignment {
        let roster: Vec<Value> =
            serde_json::from_slice(&fs::read(f.0.join("roster.json")).unwrap()).unwrap();
        // Record-eligibility assertions depend on the authored skills, not a
        // fresh dynamic allocation chosen by the gameplay defaults.
        reverserally_engine::ai_skills::Assignment::new(
            &crate::menu_shared::skill_roster(&roster).unwrap(),
            &reverserally_engine::settings::Game {
                ai_skill_mode: reverserally_engine::ai_skills::Mode::Fixed,
                ..Default::default()
            },
            123,
        )
        .unwrap()
    }
    #[cfg(feature = "graphics")]
    #[test]
    fn hotlap_and_qualifying_exit_save_full_laps_without_awarding_statistics() {
        for qualifying in [false, true] {
            let f = crate::test_fixture::Fixture::new();
            let options = json!({"roster":f.0.join("roster.json"),"track":f.0.join("test.trk"),
                "palette":f.0.join("test.pal"),"no_scenery":true,"hotlap":true});
            let (bridge, ready) = Bridge::start(&f.0, options).unwrap();
            let mut sim = Simulation::new(
                bridge,
                ready,
                &f.0.join("run"),
                json!({"recording":"off","mode":"interactive",
                    "points":reverserally_engine::settings::Points::default()}),
                None,
                None,
            )
            .unwrap();
            if qualifying {
                sim.enable_race(20).unwrap();
                sim.race.as_mut().unwrap().enable_qualifying();
            }
            for end in [100, 400, 600] {
                for (tick, a, b) in [(end - 1, 140., 160.), (end, 120., 90.)] {
                    let mut before = sim.current;
                    let mut after = before;
                    before.cars[0].values[0] = 127.5;
                    before.cars[0].values[2] = a;
                    after.cars[0].values[0] = 127.5;
                    after.cars[0].values[2] = b;
                    after.source_tick = tick;
                    if qualifying {
                        sim.race.as_mut().unwrap().observe(tick, &before, &after);
                    } else {
                        sim.observe_driving_laps(&before, &after);
                    }
                }
            }
            assert!(!sim.tracks_profile_statistics());
            sim.finish("interrupted", None).unwrap();
            let bytes = fs::read(f.0.join("test.trk")).unwrap();
            let records = reverserally_engine::assets::track::Track::decode(&bytes)
                .unwrap()
                .records();
            assert_eq!(records.slots[0].as_ref().unwrap().centiseconds, 200);
            assert_eq!(records.slots[1].as_ref().unwrap().centiseconds, 300);
            assert!(records.slots[2].is_none());
            sim.finish("interrupted", None).unwrap();
            assert_eq!(fs::read(f.0.join("test.trk")).unwrap(), bytes);
        }
    }
    #[cfg(feature = "graphics")]
    #[test]
    fn race_end_writes_top_seven_full_laps_even_when_leaving_early_and_is_idempotent() {
        let f = crate::test_fixture::Fixture::new();
        let options = json!({"roster":f.0.join("roster.json"),"track":f.0.join("test.trk"),
            "palette":f.0.join("test.pal"),"no_scenery":true,"laps":20,
            "ai_skill_assignment":fixed_skills(&f)});
        let (bridge, ready) = Bridge::start(&f.0, options).unwrap();
        let mut sim = Simulation::new(
            bridge,
            ready,
            &f.0.join("run"),
            json!({"recording":"off","mode":"interactive",
            "points":reverserally_engine::settings::Points::default()}),
            None,
            Some(20),
        )
        .unwrap();
        let path = f.0.join("test.trk");
        let before = fs::read(&path).unwrap();
        let main_end = reverserally_engine::assets::track::Track::decode(&before)
            .unwrap()
            .main_end;
        let world = reverserally_engine::physics::persistence::capture(sim.bridge.world().unwrap());
        let race = sim.race.as_mut().unwrap();
        race.racers[0].lap_ticks = vec![50, 900, 800, 700, 600, 500, 400, 300, 200, 100].into();
        race.racers[1].lap_ticks = vec![25, 150, 250].into();
        assert!(!race.complete());
        sim.finish("interrupted", None).unwrap();
        assert!(sim.log.manifest["track_record_error"].is_null());
        let after = fs::read(&path).unwrap();
        let records = reverserally_engine::assets::track::Track::decode(&after)
            .unwrap()
            .records();
        let times: Vec<_> = records
            .slots
            .iter()
            .map(|r| r.as_ref().unwrap().centiseconds)
            .collect();
        assert_eq!(times, [100, 150, 200, 250, 300, 400, 500]);
        assert_eq!(&after[..main_end], &before[..main_end]);
        assert_eq!(
            reverserally_engine::physics::persistence::capture(sim.bridge.world().unwrap()),
            world
        );
        assert_eq!(sim.log.launch.track.records, records);
        assert!(!f.0.join("track-records").exists());
        sim.finish("interrupted", None).unwrap();
        assert_eq!(fs::read(&path).unwrap(), after);
        sim.reset().unwrap();
        assert_eq!(sim.log.launch.track.records, records);
    }

    #[cfg(feature = "graphics")]
    #[test]
    fn forward_records_exclude_laps_driven_above_skill_100_from_every_slot_in_mixed_grids() {
        let f = crate::test_fixture::Fixture::new();
        let roster_path = f.0.join("roster.json");
        let mut roster: Value = serde_json::from_slice(&fs::read(&roster_path).unwrap()).unwrap();
        let base = roster[0].clone();
        roster = json!(
            (0..4)
                .map(|i| {
                    let mut player = base.clone();
                    player["name"] = json!(format!("Driver {i}"));
                    player["controller"] = json!(if i == 3 { "human" } else { "ai" });
                    if i < 3 {
                        player["skill"] = json!([101, 100, 99][i]);
                    } else {
                        player["input_slot"] = json!(0);
                    }
                    player
                })
                .collect::<Vec<_>>()
        );
        fs::write(&roster_path, serde_json::to_vec(&roster).unwrap()).unwrap();
        let (bridge, ready) = Bridge::start(
            &f.0,
            json!({"roster":roster_path,
            "track":f.0.join("test.trk"),"palette":f.0.join("test.pal"),"no_scenery":true,"laps":20,
            "ai_skill_assignment":fixed_skills(&f)}),
        )
        .unwrap();
        let mut sim = Simulation::new(bridge, ready, &f.0.join("run"),
            json!({"recording":"off","mode":"interactive","points":reverserally_engine::settings::Points::default()}), None, Some(20)).unwrap();
        for (racer, times) in sim.race.as_mut().unwrap().racers.iter_mut().zip([
            vec![1, 2, 3, 4, 5, 6, 7, 8],
            vec![10, 200, 400, 600],
            vec![10, 300, 500, 50],
            vec![10, 100, 700],
        ]) {
            racer.lap_ticks = times.into();
        }
        // Eligibility follows the skill driven on each lap: the first AI was
        // above 100 on every lap, the third only on its last and fastest.
        let racers = &mut sim.race.as_mut().unwrap().racers;
        racers[0].set_boosts(vec![1, 2, 4, 7, 11, 16, 22, 29]);
        racers[2].set_boosts(vec![811]);
        // Editing the source roster after Start changes nothing.
        roster[0]["skill"] = json!(100);
        roster[1]["skill"] = json!(101);
        fs::write(&roster_path, serde_json::to_vec(&roster).unwrap()).unwrap();
        sim.finish("interrupted", None).unwrap();
        let records = &sim.log.launch.track.records.slots;
        assert_eq!(
            records
                .iter()
                .map(|r| r.as_ref().unwrap().centiseconds)
                .collect::<Vec<_>>(),
            [100, 200, 300, 400, 500, 600, 700]
        );
        assert!(
            records
                .iter()
                .all(|r| r.as_ref().unwrap().driver != "Driver 0")
        );
        assert_eq!(sim.race.as_ref().unwrap().racers[0].best_lap(), Some(1));
    }

    #[cfg(feature = "graphics")]
    #[test]
    fn non_live_practice_reverse_and_failed_sessions_never_write_trk_records() {
        for case in [
            "headless",
            "scripted",
            "practice",
            "reverse",
            "continuation",
            "untracked",
            "failed",
        ] {
            let f = crate::test_fixture::Fixture::new();
            let path = f.0.join("test.trk");
            let original = fs::read(&path).unwrap();
            let options = json!({"roster":f.0.join("roster.json"),"track":path,"palette":f.0.join("test.pal"),
                "no_scenery":true,"reverse_track":case=="reverse","laps":20});
            let (bridge, ready) = Bridge::start(&f.0, options).unwrap();
            let mut metadata = json!({"recording":"off","mode":if matches!(case,"headless"|"scripted") {case} else {"interactive"},
                "points":reverserally_engine::settings::Points::default()});
            if case == "continuation" {
                metadata["resumed_from"] = json!({"tick":1});
            }
            if case == "untracked" {
                metadata["statistics_untracked"] = json!(true);
            }
            let mut sim =
                Simulation::new(bridge, ready, &f.0.join("run"), metadata, None, Some(20)).unwrap();
            if let Some(race) = &mut sim.race {
                race.racers[0].lap_ticks = vec![50, 100].into();
            }
            if case == "practice" {
                sim.race = None;
            }
            sim.finish(
                if case == "failed" {
                    "failed"
                } else {
                    "interrupted"
                },
                None,
            )
            .unwrap();
            assert_eq!(fs::read(path).unwrap(), original, "{case}");
        }
    }

    #[cfg(feature = "graphics")]
    #[test]
    fn editor_test_drives_write_no_replay_while_ordinary_sessions_autosave() {
        for test_drive in [false, true] {
            let f = crate::test_fixture::Fixture::new();
            let options = json!({"roster":f.0.join("roster.json"),"track":f.0.join("test.trk"),
                "palette":f.0.join("test.pal"),"no_scenery":true,"hotlap":true});
            let (bridge, ready) = Bridge::start(&f.0, options).unwrap();
            let replays = f.0.join("replays");
            let metadata = json!({"recording":"off","mode":"interactive","test_drive":test_drive,
                "statistics_untracked":test_drive,"replay_directory":replays,
                "points":reverserally_engine::settings::Points::default()});
            let mut sim =
                Simulation::new(bridge, ready, &f.0.join("run"), metadata, None, None).unwrap();
            sim.advance(10, [[0; 4]; crate::bridge::MAX_PLAYERS])
                .unwrap();
            let written = fs::read_dir(&replays)
                .map(|d| {
                    d.filter_map(|e| e.ok())
                        .any(|e| e.file_name().to_string_lossy().starts_with("autosave.rrr"))
                })
                .unwrap_or(false);
            assert_eq!(written, !test_drive, "test drive {test_drive}");
            sim.finish("interrupted", None).unwrap();
        }
    }

    #[cfg(feature = "graphics")]
    #[test]
    fn readonly_trk_reports_record_failure_without_changing_track_or_physics() {
        let f = crate::test_fixture::Fixture::new();
        let path = f.0.join("test.trk");
        let before = fs::read(&path).unwrap();
        let (bridge, ready) = Bridge::start(
            &f.0,
            json!({"roster":f.0.join("roster.json"),"track":path,
            "palette":f.0.join("test.pal"),"no_scenery":true,"laps":20}),
        )
        .unwrap();
        let mut sim = Simulation::new(
            bridge,
            ready,
            &f.0.join("run"),
            json!({"recording":"off","mode":"interactive",
            "points":reverserally_engine::settings::Points::default()}),
            None,
            Some(20),
        )
        .unwrap();
        if let Some(race) = &mut sim.race {
            race.racers[0].lap_ticks = vec![50, 100].into();
        }
        let world = reverserally_engine::physics::persistence::capture(sim.bridge.world().unwrap());
        let mut permission = fs::metadata(&path).unwrap().permissions();
        permission.set_readonly(true);
        fs::set_permissions(&path, permission.clone()).unwrap();
        let result = sim.finish("interrupted", None);
        #[expect(
            clippy::permissions_set_readonly_false,
            reason = "restores write access to a test file it made read-only"
        )]
        {
            permission.set_readonly(false);
        }
        fs::set_permissions(&path, permission).unwrap();
        result.unwrap();
        assert!(
            sim.log.manifest["track_record_error"]
                .as_str()
                .unwrap()
                .contains("read-only")
        );
        assert_eq!(fs::read(path).unwrap(), before);
        assert_eq!(
            reverserally_engine::physics::persistence::capture(sim.bridge.world().unwrap()),
            world
        );
    }
    #[cfg(feature = "graphics")]
    #[test]
    fn reverse_race_exit_retains_full_laps_in_sqlite_and_never_changes_trk() {
        let f = crate::test_fixture::Fixture::new();
        let source = f.0.join("test.trk");
        let original = fs::read(&source).unwrap();
        let database = f.0.join(reverserally_engine::lap_database::FILE_NAME);
        let options = json!({"roster":f.0.join("roster.json"),"track":source,
            "palette":f.0.join("test.pal"),"no_scenery":true,"reverse_track":true,"laps":20});
        let (bridge, ready) = Bridge::start(&f.0, options).unwrap();
        let mut sim = Simulation::new(
            bridge,
            ready,
            &f.0.join("reverse.rrr"),
            json!({"points":reverserally_engine::settings::Points::default(),"recording":"rrr","diagnostic_replay":true,
                "mode":"interactive","lap_database_path":database}),
            None,
            Some(20),
        )
        .unwrap();
        let hash = sim.log.launch.track.course_sha256.clone();
        let world = reverserally_engine::physics::persistence::capture(sim.bridge.world().unwrap());
        for end_tick in [100, 400, 700] {
            for (tick, a, b) in [(end_tick - 1, 140., 160.), (end_tick, 90., 120.)] {
                let mut before = sim.current;
                let mut after = before;
                before.cars[0].values[0] = 127.5;
                before.cars[0].values[2] = a;
                after.cars[0].values[0] = 127.5;
                after.cars[0].values[2] = b;
                sim.race.as_mut().unwrap().observe(tick, &before, &after);
                sim.lap_collector
                    .as_mut()
                    .unwrap()
                    .observe(
                        tick,
                        &before,
                        &after,
                        sim.race.as_ref(),
                        None,
                        &[Default::default(); crate::bridge::MAX_PLAYERS],
                    )
                    .unwrap();
            }
        }
        sim.finish("interrupted", None).unwrap();
        let records =
            reverserally_engine::lap_database::records::read_reverse(&database, &hash).unwrap();
        assert_eq!(records.slots[0].as_ref().unwrap().centiseconds, 300);
        assert_eq!(records.slots[1].as_ref().unwrap().centiseconds, 300);
        assert!(records.slots[2].is_none());
        assert_eq!(fs::read(&source).unwrap(), original);
        assert_eq!(
            reverserally_engine::physics::persistence::capture(sim.bridge.world().unwrap()),
            world
        );
        sim.reset().unwrap();
        assert_eq!(sim.log.launch.track.records, records);
        assert_eq!(fs::read(source).unwrap(), original);
    }

    #[cfg(feature = "graphics")]
    #[test]
    fn official_records_select_full_laps_without_changing_forward_best_laps() {
        for reverse in [false, true] {
            let f = crate::test_fixture::Fixture::new();
            let original = fs::read(f.0.join("test.trk")).unwrap();
            let options = json!({"roster":f.0.join("roster.json"),"track":f.0.join("test.trk"),
                "palette":f.0.join("test.pal"),"no_scenery":true,"reverse_track":reverse,"laps":2});
            let (bridge, ready) = Bridge::start(&f.0, options).unwrap();
            let mut sim = Simulation::new(
                bridge,
                ready,
                &f.0.join("record.rrr"),
                json!({"points":reverserally_engine::settings::Points::default(),"recording":"rrr","diagnostic_replay":true,
                    "mode":"headless"}),
                None,
                Some(2),
            )
            .unwrap();
            let hash = sim.log.launch.track.course_sha256.clone();
            for end_tick in [100, 400] {
                for (tick, a, b) in [
                    (end_tick - 1, 140., 160.),
                    (
                        end_tick,
                        if reverse { 90. } else { 120. },
                        if reverse { 120. } else { 90. },
                    ),
                ] {
                    let mut before = sim.current;
                    let mut after = before;
                    before.cars[0].values[0] = 127.5;
                    before.cars[0].values[2] = a;
                    after.cars[0].values[0] = 127.5;
                    after.cars[0].values[2] = b;
                    sim.race.as_mut().unwrap().observe(tick, &before, &after);
                }
                sim.save_track_record().unwrap();
                let bytes = fs::read(f.0.join("test.trk")).unwrap();
                let track = reverserally_engine::assets::track::Track::decode(&bytes).unwrap();
                let records = track.records();
                let record = records.best();
                if end_tick == 100 || reverse {
                    assert!(record.is_none());
                } else {
                    let record = record.unwrap();
                    assert_eq!(record.centiseconds, 300);
                    assert_eq!(record.date.as_ref().unwrap().len(), 10);
                    assert_eq!(track.course_sha256(), hash);
                }
                assert_eq!(
                    sim.race.as_ref().unwrap().racers[0].best_lap(),
                    if end_tick == 100 && reverse {
                        None
                    } else {
                        Some(if reverse { 300 } else { 100 })
                    }
                );
            }
            if reverse {
                assert_eq!(fs::read(f.0.join("test.trk")).unwrap(), original);
            }
        }
    }

    #[cfg(feature = "graphics")]
    #[test]
    fn ordinary_replays_store_no_points_and_play_with_the_default_table() {
        let f = crate::test_fixture::Fixture::new();
        let (bridge, ready) = Bridge::start(
            &f.0,
            json!({
                "roster": f.0.join("roster.json"), "track": f.0.join("test.trk"),
                "palette": f.0.join("test.pal"), "no_scenery": true, "laps": 3,
            }),
        )
        .unwrap();
        let mut points = reverserally_engine::settings::Points::default();
        points.positions[11] = 7;
        let path = f.0.join("source.rrr");
        let mut sim = Simulation::new(
            bridge,
            ready,
            &path,
            json!({
                "mode": "headless", "recording": "rrr", "points": points,
            }),
            Some(1),
            Some(3),
        )
        .unwrap();
        sim.advance(1, [[0; 4]; crate::bridge::MAX_PLAYERS])
            .unwrap();
        sim.finish("completed", None).unwrap();
        let reader = Reader::open(&path).unwrap();
        assert!(reader.schema.is_view());
        // Playback never shows standings or results, so the race's table is
        // not recorded.
        assert!(reader.header["metadata"].get("points").is_none());
        let bytes = fs::read(&path).unwrap();
        let viewer = Simulation::open_replay(&path, &f.0.join("viewer")).unwrap();
        assert_eq!(
            viewer.log.settings.captured_points().unwrap(),
            reverserally_engine::settings::Points::default()
        );
        assert!(
            viewer
                .playback
                .as_ref()
                .unwrap()
                .reader
                .continuation()
                .is_err()
        );
        assert_eq!(fs::read(&path).unwrap(), bytes);
    }

    #[test]
    fn scoring_requires_complete_valid_captured_points() {
        for metadata in [
            json!({}),
            json!({"points":null}),
            json!({"points":{"positions":vec![0; 12],"fastest_lap":1}}),
            json!({"points":{"positions":[10,6,4,2,1,0]}}),
            json!({"points":{"positions":[101,0,0,0,0,0],"fastest_lap":1}}),
        ] {
            let mut metadata = metadata;
            assert!(
                RunSettings::take(&mut metadata)
                    .and_then(|settings| settings.captured_points())
                    .is_err()
            );
        }
        let points = reverserally_engine::settings::Points {
            positions: [
                0, 1, 2, 3, 4, 5, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
            ],
            fastest_lap: 0,
            lead_lap: 0,
            most_laps_led: 0,
            pole: 0,
        };
        let settings = RunSettings::take(&mut json!({"points":points})).unwrap();
        assert_eq!(settings.captured_points().unwrap(), points);
    }
}
