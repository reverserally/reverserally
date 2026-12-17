//! Live rewind capability; gameplay input binding is deliberately separate.
use super::*;
use recording::rewind::{Config, History, Memory};
use std::sync::{
    Arc,
    mpsc::{self, TryRecvError},
};

pub(super) enum RaceStart {
    Launch(Option<u32>),
    Resume(
        Option<Box<crate::race::Session>>,
        Option<Box<recording::Prefix>>,
    ),
}
struct Parked {
    tick: u64,
    frame: Frame,
    race: Option<crate::race::Session>,
    finished: bool,
    #[cfg(feature = "graphics")]
    trails: Vec<crate::tyre_trails::History>,
}
pub(super) struct LiveRewind {
    pub history: Option<History>,
    pub schema: Arc<Schema>,
    roster: recording::Roster,
    checkpoint: Arc<reverserally_engine::session::Checkpoint>,
    metadata: Arc<Value>,
    header: Option<recording::CachedHeader>,
    parked: Option<Parked>,
}
pub(super) struct Prepared {
    result: Result<Box<Simulation>>,
    history: History,
    metadata: Option<Arc<Value>>,
    recorder: Option<Writer>,
    retired_log: Option<RunLog>,
    recorded_source: PathBuf,
    original_session: Option<reverserally_engine::session::Session>,
    lap_collector: Option<laps::Collector>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResumePoll {
    Preparing,
    Ready,
}

impl Simulation {
    /// Opt-in until gameplay controls are wired. Retains every committed 100 Hz state.
    pub fn enable_rewind(&mut self, config: Config) -> Result<()> {
        ensure!(
            self.playback.is_none() && !self.rewinding() && !self.resume_waiting,
            "Cannot configure rewind while viewing/preparing"
        );
        let schema = Arc::new(Schema::new(self.bridge.world()?));
        let checkpoint = match &self.rewind_checkpoint {
            Some(cp) => Arc::clone(cp),
            None => Arc::new(self.bridge.checkpoint()?),
        };
        let world = self.bridge.world()?;
        let image = schema.capture(world, &crate::race::recording::snapshot(&self.race))?;
        let history = History::new(config, world.tick, image)?;
        let roster = recording::Roster::from_drivers(&checkpoint.metadata.roster)?;
        if let Some(collector) = &mut self.lap_collector {
            collector.enable_history(
                world.tick,
                config.max_bytes - history.memory().total_bytes(),
            )?;
        }
        self.rewind = Some(LiveRewind {
            history: Some(history),
            schema,
            roster,
            checkpoint,
            metadata: Arc::new(self.log.run()?),
            header: self.recorder.as_ref().map(Writer::cached_header),
            parked: None,
        });
        self.rewind_error = None;
        Ok(())
    }
    pub fn rewind_range(&self) -> Option<std::ops::RangeInclusive<u64>> {
        self.rewind.as_ref()?.history.as_ref().map(History::range)
    }
    pub fn rewind_tick(&self) -> Option<u64> {
        Some(self.rewind.as_ref()?.history.as_ref()?.tick())
    }
    pub fn rewind_memory(&self) -> Option<Memory> {
        let mut memory = self.rewind.as_ref()?.history.as_ref()?.memory();
        memory.index_bytes += self
            .lap_collector
            .as_ref()
            .map_or(0, laps::Collector::history_bytes);
        Some(memory)
    }
    pub fn rewinding(&self) -> bool {
        self.rewind.as_ref().is_some_and(|r| r.parked.is_some())
    }
    pub fn rewind_resume_pending(&self) -> bool {
        self.resume_waiting
    }
    pub fn rewind_resume_ready(&self) -> bool {
        self.resume_waiting && self.resume_job.is_none() && !self.rewinding()
    }

    /// A human's finish and a published result are final: rewind closes once
    /// any human car has finished or the whole session has ended.
    pub fn rewind_closed_by_finish(&self) -> bool {
        self.race.as_ref().is_some_and(|race| {
            race.complete()
                || race
                    .racers
                    .iter()
                    .enumerate()
                    .any(|(slot, racer)| !self.bridge.ai[slot] && racer.complete())
        })
    }

    pub fn begin_rewind(&mut self) -> Result<()> {
        ensure!(
            self.playback.is_none() && !self.rewinding() && !self.resume_waiting,
            "Already viewing/preparing"
        );
        ensure!(
            !self.rewind_closed_by_finish(),
            "Rewind closes at the finish"
        );
        self.bridge.world()?;
        let rewind = self
            .rewind
            .as_mut()
            .ok_or_else(|| anyhow::anyhow!("Live rewind is not enabled"))?;
        rewind.parked = Some(Parked {
            tick: self.bridge.tick,
            frame: self.current,
            race: self.race.clone(),
            finished: self.finished,
            #[cfg(feature = "graphics")]
            trails: self.trails.clone(),
        });
        self.clock.clear();
        #[cfg(feature = "graphics")]
        {
            for trail in &mut self.trails {
                trail.clear();
            }
            self.replay_clouds = Default::default();
        }
        Ok(())
    }
    /// Absolute native-world ticks, including across continuation branches.
    pub fn seek_rewind(&mut self, tick: u64) -> Result<()> {
        self.seek_rewind_with_transport_tick(tick, tick)
    }
    fn seek_rewind_with_transport_tick(&mut self, tick: u64, transport_tick: u64) -> Result<()> {
        ensure!(
            self.rewinding() && !self.resume_waiting,
            "Not seeking a live rewind"
        );
        let rewind = self.rewind.as_mut().unwrap();
        let history = rewind
            .history
            .as_mut()
            .ok_or_else(|| anyhow::anyhow!("Rewind history unavailable after worker failure"))?;
        history.seek(tick)?;
        let observation = rewind.schema.observe_cached(
            history.image(),
            &rewind.roster,
            transport_tick,
            self.bridge.generation,
        )?;
        let race = crate::race::recording::restore_parked(
            observation.race.clone(),
            &mut self.race,
            &rewind.parked.as_ref().unwrap().race,
        )?;
        self.current = self.bridge.show_recorded(observation, transport_tick)?;
        self.previous = self.current;
        self.bridge.scene_previous = self.bridge.scene.clone();
        self.race = race;
        self.seek_lap_ghosts(tick);
        self.clock.clear();
        #[cfg(feature = "graphics")]
        {
            self.replay_clouds = Default::default();
            if let Some(particles) = &self.bridge.particles {
                self.replay_clouds
                    .observe(self.bridge.generation, tick, &particles.frame.items);
            }
        }
        Ok(())
    }
    pub fn advance_rewind(&mut self, elapsed: f64, speed: f64) -> Result<()> {
        ensure!(speed >= 0., "Invalid rewind speed");
        self.advance_rewind_playback(elapsed, -speed)
    }
    /// Signed transport speed: negative reverses, positive plays retained states forward.
    pub fn advance_rewind_playback(&mut self, elapsed: f64, speed: f64) -> Result<()> {
        ensure!(
            elapsed.is_finite() && elapsed >= 0. && speed.is_finite(),
            "Invalid rewind speed/time"
        );
        ensure!(self.rewinding() && !self.resume_waiting, "Not rewinding");
        let count = self.clock.add(elapsed * speed.abs(), true);
        let remainder = self.clock.accumulator;
        let history = self
            .rewind
            .as_ref()
            .and_then(|rewind| rewind.history.as_ref())
            .ok_or_else(|| anyhow::anyhow!("Rewind history unavailable after worker failure"))?;
        let tick = if speed < 0. {
            history
                .tick()
                .saturating_sub(count as u64)
                .max(*history.range().start())
        } else {
            history
                .tick()
                .saturating_add(count as u64)
                .min(*history.range().end())
        };
        if tick != history.tick() {
            self.seek_rewind(tick)?;
        }
        self.clock.accumulator = remainder;
        Ok(())
    }
    /// Cancellation before release preserves the live native session and its writer.
    pub fn cancel_rewind(&mut self) -> Result<()> {
        ensure!(
            self.rewinding() && !self.resume_waiting,
            "Cannot cancel pending continuation"
        );
        let tick = *self
            .rewind_range()
            .ok_or_else(|| anyhow::anyhow!("Rewind history unavailable after worker failure"))?
            .end();
        // History uses cumulative world ticks; the parked native session uses
        // local transport ticks after continuation. Restore every presentation
        // packet with that local tick so the next live delta remains consecutive.
        let transport_tick = self.rewind.as_ref().unwrap().parked.as_ref().unwrap().tick;
        self.seek_rewind_with_transport_tick(tick, transport_tick)?;
        self.restore_parked_for_shutdown();
        self.bridge.recorded_sound = None;
        Ok(())
    }
    /// Returns immediately; checkpoint conversion, validation and recorder setup run on a worker.
    /// The caller starts lights immediately, polls readiness, then calls complete_rewind_resume at GO.
    pub fn release_rewind(&mut self, keep: bool, destination: Option<&Path>) -> Result<()> {
        ensure!(
            self.rewinding() && !self.resume_waiting,
            "Not releasing a live rewind"
        );
        ensure!(
            !self.race.as_ref().is_some_and(|r| r.complete()),
            "Choose a point before race completion"
        );
        let rewind = self.rewind.as_mut().unwrap();
        let schema = Arc::clone(&rewind.schema);
        let checkpoint = Arc::clone(&rewind.checkpoint);
        let metadata = Arc::clone(&rewind.metadata);
        let header = rewind.header.clone();
        let directory = self.replay_directory.clone();
        let source_path = self.log.path.clone();
        let recorded_source = self
            .recorder
            .as_ref()
            .map(|r| r.path.clone())
            .or_else(|| self.completed_recording.clone())
            .unwrap_or_else(|| source_path.clone());
        let native_origin = self
            .bridge
            .world()?
            .tick
            .checked_sub(rewind.parked.as_ref().unwrap().tick)
            .context("Invalid native rewind origin")?;
        let recording_origin = native_origin
            .checked_sub(self.recording_offset)
            .context("Invalid replay origin")?;
        let recording_tick = rewind
            .history
            .as_ref()
            .context("Rewind history unavailable after worker failure")?
            .tick()
            .checked_sub(recording_origin)
            .context("Rewind point predates recording")?;
        let mut history = rewind
            .history
            .take()
            .ok_or_else(|| anyhow::anyhow!("Rewind history unavailable after worker failure"))?;
        let destination = destination.map(Path::to_owned);
        let mut recorder = self.recorder.take();
        let selected_race = self.race.clone();
        let parked_tick = rewind.parked.as_ref().unwrap().tick;
        let parked_race = self
            .log
            .states
            .as_ref()
            .and_then(|_| rewind.parked.as_ref().unwrap().race.clone());
        // The diagnostic log's writers leave with the worker, which builds the
        // retired log around them; the frame copies the launch only once.
        let retired_writers = self.log.states.is_some().then(|| {
            (
                self.log.path.clone(),
                self.log.settings.clone(),
                self.log.states.take(),
                self.log.controls.take(),
                self.log.applied.take(),
                self.log.race_events.take(),
            )
        });
        let (send, receive) = mpsc::channel();
        let mut original_session = Some(self.bridge.take_session()?);
        let original_launch = self.log.launch.clone();
        let payload = self.bridge.payload.clone();
        let mut lap_collector = self.lap_collector.take();
        let lap_database_error = self.lap_database_error.clone();
        self.resume_job = Some(receive);
        self.resume_waiting = true;
        self.clock.clear();
        std::thread::spawn(move || {
            let mut retired_log =
                retired_writers.map(|(path, settings, states, controls, applied, race_events)| {
                    RunLog {
                        path,
                        states,
                        controls,
                        applied,
                        race_events,
                        manifest: Value::Null,
                        settings,
                        launch: original_launch.clone(),
                    }
                });
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Result<Box<Simulation>> {
                let race = selected_race;
                let session = original_session.as_ref().unwrap().fork_recorded(&schema, history.image())?;
                let (bridge, launch) =
                    Bridge::from_rewind_session(session, &original_launch, payload.clone())?;
                if let Some(race) = &race {
                    race.validate(&bridge.ids)?;
                }
                let keep = keep || destination.is_some();
                let path = match destination {
                    Some(path) => path,
                    None if keep => Self::fresh_path(&directory)?,
                    None => directory.join("autosave.rrr"),
                };
                ensure!(
                    !keep || (!path.exists() && !path.with_extension("rrr.partial").exists()),
                    "Continuation destination exists"
                );
                // Keep the old writer recoverable until validation/path admission succeeds.
                // Publish the old future before acquiring a new autosave writer.
                if let Some(log) = &mut retired_log {
                    let mut report = (*metadata).clone();
                    log.settings = RunSettings::take(&mut report)?;
                    log.manifest = report;
                    if let Some(race) = &parked_race {
                        log.set_race(race)?;
                        if !race.complete() {
                            log.manifest["race"]["status"] = json!("unfinished");
                            for participant in log.manifest["race"]["participants"].as_array_mut().unwrap() {
                                if participant["status"] != "finished" {participant["status"] = json!("unfinished");}
                            }
                        }
                    }
                    log.manifest["ticks"] = json!(parked_tick);
                    log.manifest["status"] = json!("rewound");
                    log.save()?;
                }
                let finalized = recorder.take().map(|recorder| recorder.finish_retained("rewound")).transpose()?;
                let recording_schema=header.as_ref().map(|h| Schema::parse(&h.value()["schema"])).transpose()?;
                let recording_image=match recording_schema {
                    Some(schema) if schema.is_view()=>schema.capture(bridge.world()?,&crate::race::stored::snapshot(&race))?,
                    _=>history.image().to_vec(),
                };
                let prefix = match finalized {
                    Some(recording) => recording.prefix(recording_tick, recording_image)?,
                    None => recording::Prefix::open_cached(&recorded_source, recording_tick, recording_image, header.as_ref())?,
                };
                let mut metadata = initialization_metadata(&metadata)?;
                metadata["recording"] = json!(if keep { "rrr" } else { "autosave" });
                metadata["mode"] = json!("interactive");
                metadata["profile_race_id"] = Value::Null;
                metadata["statistics_untracked"] = json!(true);
                metadata["lap_database_error"] = json!(lap_database_error);
                metadata["replay_directory"] = json!(directory);
                metadata["resumed_from"] = json!({"path":source_path,"tick":history.tick().checked_sub(checkpoint.source_tick),"source_tick":history.tick(),"initial_sha256":checkpoint.sha256()?,"live_rewind":true});
                let mut sim = Self::initialize(
                    bridge,
                    launch,
                    &path,
                    metadata,
                    None,
                    RaceStart::Resume(race.map(Box::new), Some(Box::new(prefix))),
                )?;
                ensure!(
                    sim.recording_error.is_none(),
                    "Continuation recording failed: {:?}",
                    sim.recording_error
                );
                if let Some(collector) = &mut lap_collector
                    && let Err(error) = collector.branch(history.tick()) {
                    sim.lap_collection_failed(error);
                    lap_collector = None;
                }
                sim.lap_collector = lap_collector.take();
                Ok(Box::new(sim))
            })).unwrap_or_else(|_| Err(anyhow::anyhow!("Continuation worker panicked")));
            if result.is_ok() {
                history.branch();
                retired_log = None;
                original_session = None;
            }
            // Disconnection means the owner left the session; prepared simulation drops on this worker.
            let metadata = result
                .as_ref()
                .ok()
                .and_then(|sim| sim.log.run().ok())
                .map(Arc::new);
            let _ = send.send(Prepared {
                result,
                history,
                metadata,
                recorder,
                retired_log,
                recorded_source,
                original_session,
                lap_collector,
            });
        });
        Ok(())
    }
    pub fn poll_rewind_resume(&mut self) -> Result<ResumePoll> {
        ensure!(self.resume_waiting, "No pending rewind continuation");
        let prepared = match self.resume_job.as_ref().map(|r| r.try_recv()) {
            None => return Ok(ResumePoll::Ready),
            Some(Err(TryRecvError::Empty)) => return Ok(ResumePoll::Preparing),
            Some(Err(TryRecvError::Disconnected)) => {
                self.resume_waiting = false;
                self.resume_job = None;
                self.failed = true;
                self.rewind_error = Some("Continuation worker stopped".into());
                anyhow::bail!("Continuation worker stopped");
            }
            Some(Ok(prepared)) => prepared,
        };
        self.resume_job = None;
        let Prepared {
            result,
            history,
            metadata,
            recorder,
            retired_log,
            recorded_source,
            original_session,
            lap_collector,
        } = prepared;
        match result {
            Ok(mut prepared) => {
                // Continuation has its own transport origin; restarting keeps the
                // original session's world, race and recording provenance.
                prepared.initial = self.initial;
                // Rewind restores the recorded race, while the player keeps
                // the controls currently assigned to each local input slot.
                prepared.bridge.bindings.clone_from(&self.bridge.bindings);
                prepared
                    .bridge
                    .recovery_bindings
                    .clone_from(&self.bridge.recovery_bindings);
                prepared.driving_laps = self.driving_laps.clone();
                for observer in &mut prepared.driving_laps {
                    observer.truncate_observations(prepared.current.source_tick);
                }
                prepared.trk_records_eligible = self.trk_records_eligible;
                prepared.initial_race = self.initial_race.clone();
                prepared.restart_metadata =
                    Some(self.restart_metadata.take().unwrap_or_else(|| {
                        let mut origin = serde_json::Map::new();
                        let settings = serde_json::to_value(&self.log.settings).unwrap_or_default();
                        for key in ["resumed_from", "statistics_untracked"] {
                            if let Some(value) = settings.get(key) {
                                origin.insert(key.into(), value.clone());
                            }
                        }
                        (self.log.launch.metadata.clone(), origin)
                    }));
                prepared.transfer_result_history(self);
                prepared.rewind = Some(LiveRewind {
                    roster: self.rewind.as_ref().unwrap().roster.clone(),
                    history: Some(history),
                    schema: Arc::clone(&self.rewind.as_ref().unwrap().schema),
                    checkpoint: prepared
                        .rewind_checkpoint
                        .clone()
                        .unwrap_or_else(|| Arc::clone(&self.rewind.as_ref().unwrap().checkpoint)),
                    metadata: metadata.unwrap(),
                    header: prepared.recorder.as_ref().map(Writer::cached_header),
                    parked: None,
                });
                prepared.resume_waiting = true;
                prepared.wait_for_race_confirmation = self.wait_for_race_confirmation;
                prepared.race_confirmed = false;
                // Old writer was finalized on the worker. Retire remaining large state off-thread too.
                self.finished = true;
                let retired = std::mem::replace(self, *prepared);
                std::thread::spawn(move || drop(retired));
                Ok(ResumePoll::Ready)
            }
            Err(error) => {
                self.lap_collector = lap_collector;
                if let Some(session) = original_session {
                    self.bridge.restore_session(session);
                }
                if let Some(log) = retired_log {
                    self.log.states = log.states;
                    self.log.controls = log.controls;
                    self.log.applied = log.applied;
                    self.log.race_events = log.race_events;
                }
                self.recorder = recorder;
                if self.recorder.is_none() && recorded_source.exists() {
                    self.completed_recording = Some(recorded_source);
                }
                self.rewind.as_mut().unwrap().history = Some(history);
                self.resume_waiting = false;
                self.rewind_error = Some(format!("Continuation failed: {error:#}"));
                if self.recorder.is_none() {
                    self.recording_error = Some("Original recording finalized during rewind preparation; retry continuation to start recording.".into());
                }
                Err(error)
            }
        }
    }
    pub fn complete_rewind_resume(&mut self) -> Result<()> {
        ensure!(
            self.rewind_resume_ready(),
            "Continuation is not ready for GO"
        );
        self.resume_waiting = false;
        self.clock.clear();
        Ok(())
    }
    pub(super) fn restore_parked_for_shutdown(&mut self) {
        if let Some(parked) = self.rewind.as_mut().and_then(|r| r.parked.take()) {
            self.bridge.tick = parked.tick;
            self.current = parked.frame;
            self.previous = parked.frame;
            self.race = parked.race;
            self.finished = parked.finished;
            #[cfg(feature = "graphics")]
            {
                self.trails = parked.trails;
            }
            self.clock.clear();
        }
    }
}
