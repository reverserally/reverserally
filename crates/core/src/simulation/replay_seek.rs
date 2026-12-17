//! Coalesced replay seeks. Workers own independent cursors and presentation caches.
use super::{REPLAY_HISTORY_TICKS, Simulation};
use anyhow::{Context, Result, ensure};
use reverserally_engine::recording::{Observation, Reader};
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicU64, Ordering},
    mpsc::{self, SyncSender},
};

struct Prepared {
    reader: Reader,
    observation: Observation,
    trails: Vec<crate::tyre_trails::History>,
    clouds: crate::particle_render::CloudHistory,
    driving_laps: Vec<crate::race::Race>,
    driving_tick: u64,
}
type Reply = (u64, bool, Result<Prepared>);
pub(super) struct Job {
    wake: SyncSender<()>,
    request: Arc<Mutex<Option<(u64, u64)>>>,
    reply: Arc<Mutex<Option<Reply>>>,
    serial: Arc<AtomicU64>,
    target: u64,
    pending: bool,
}
impl Drop for Job {
    fn drop(&mut self) {
        self.serial.store(u64::MAX, Ordering::Release);
    }
}
impl Simulation {
    pub fn replay_seeking(&self) -> bool {
        self.replay_seek.as_ref().is_some_and(|job| job.pending)
    }
    pub fn refresh_replay_effects_async(&mut self) -> Result<()> {
        if self.replay_effects_stale && !self.reverse_playback() && !self.replay_seeking() {
            let paused = self.playback.as_ref().unwrap().paused;
            self.request_replay_seek(self.bridge.tick)?;
            self.playback.as_mut().unwrap().paused = paused;
        }
        Ok(())
    }
    pub fn replay_seek_target(&self) -> Option<u64> {
        self.replay_seek
            .as_ref()
            .filter(|j| j.pending)
            .map(|j| j.target)
    }
    /// Called by interactive loading workers. The viewer can open even if
    /// speculation fails; a real request can still start a worker on demand.
    pub(crate) fn prepare_replay_seeks(&mut self) {
        if self
            .playback
            .as_ref()
            .is_some_and(|p| p.reader.schema.is_view() && p.reader.ticks > REPLAY_HISTORY_TICKS)
            && let Err(error) = self.start_replay_worker(true)
        {
            bevy::log::warn!("Could not start replay preparation: {error:#}");
        }
    }

    fn start_replay_worker(&mut self, warm: bool) -> Result<()> {
        if self.replay_seek.is_some() {
            return Ok(());
        }
        let reader = self.playback.as_ref().unwrap().reader.fork()?;
        let output = self.replay_directory.join("seek-worker.rrr");
        let generation = self.bridge.generation;
        let (wake, rx) = mpsc::sync_channel(1);
        let request = Arc::new(Mutex::new(None));
        let reply = Arc::new(Mutex::new(None));
        let serial = Arc::new(AtomicU64::new(0));
        let (worker_request, worker_reply, worker_serial) =
            (request.clone(), reply.clone(), serial.clone());
        std::thread::Builder::new()
            .name("replay-seek".into())
            .spawn(move || {
                if worker_serial.load(Ordering::Acquire) == u64::MAX {
                    return;
                }
                let mut worker = Simulation::from_reader(reader, &output);
                if warm && let Ok(sim) = &mut worker {
                    let metadata = &sim.log.launch.metadata;
                    let rate = metadata.weather.water_rate(metadata.weather_cycle_ticks);
                    let reader = &mut sim.playback.as_mut().unwrap().reader;
                    // Serial zero belongs to speculative work. A request or
                    // viewer teardown interrupts it before the next tick.
                    if let Err(error) = reader.warm_playback_surface(
                        reader.ticks.saturating_sub(REPLAY_HISTORY_TICKS),
                        rate,
                        &|| worker_serial.load(Ordering::Acquire) != 0,
                    ) {
                        bevy::log::warn!("Could not prepare replay surface: {error:#}");
                    }
                }
                while rx.recv().is_ok() {
                    let Some((version, target)) = worker_request.lock().unwrap().take() else {
                        continue;
                    };
                    let cancelled = || worker_serial.load(Ordering::Acquire) != version;
                    let result = (|| -> Result<Prepared> {
                        let sim = worker.as_mut().map_err(|e| anyhow::anyhow!("{e:#}"))?;
                        sim.bridge.generation = generation;
                        let reader = &mut sim.playback.as_mut().unwrap().reader;
                        reader.seek(target)?;
                        let preview = Prepared {
                            observation: reader.observation(generation)?,
                            reader: reader.fork()?,
                            trails: Vec::new(),
                            clouds: Default::default(),
                            driving_laps: Vec::new(),
                            driving_tick: 0,
                        };
                        if !cancelled() {
                            *worker_reply.lock().unwrap() = Some((version, false, Ok(preview)));
                        }
                        // A cancelled partial effects pass must never seed a later cache.
                        if !sim.seek_replay_controlled(target, &cancelled)? {
                            sim.replay_histories.clear();
                            sim.replay_effects_stale = true;
                            anyhow::bail!("Replay seek superseded");
                        }
                        let reader = &sim.playback.as_ref().unwrap().reader;
                        Ok(Prepared {
                            observation: reader.observation(generation)?,
                            reader: reader.fork()?,
                            trails: sim.trails.clone(),
                            clouds: sim.replay_clouds.clone(),
                            driving_laps: sim.driving_laps.clone(),
                            driving_tick: sim.driving_replay_tick,
                        })
                    })();
                    if !cancelled() {
                        *worker_reply.lock().unwrap() = Some((version, true, result));
                    }
                }
            })?;
        self.replay_seek = Some(Job {
            wake,
            request,
            reply,
            serial,
            target: 0,
            pending: false,
        });
        Ok(())
    }
    pub fn request_replay_seek(&mut self, tick: u64) -> Result<()> {
        let playback = self.playback.as_mut().context("Not a replay")?;
        ensure!(
            tick <= playback.reader.ticks,
            "Replay tick outside recording"
        );
        if self
            .replay_seek
            .as_ref()
            .is_some_and(|j| j.pending && j.target == tick)
            || (!self.replay_seeking() && self.bridge.tick == tick && !self.replay_effects_stale)
        {
            return Ok(());
        }
        self.playback.as_mut().unwrap().paused = true;
        self.start_replay_worker(false)?;
        let job = self.replay_seek.as_mut().unwrap();
        let version = job.serial.fetch_add(1, Ordering::AcqRel) + 1;
        *job.request.lock().unwrap() = Some((version, tick));
        job.target = tick;
        job.pending = true;
        let _ = job.wake.try_send(());
        self.clock.clear();
        Ok(())
    }
    pub fn poll_replay_seek(&mut self) -> Result<()> {
        let Some(job) = &mut self.replay_seek else {
            return Ok(());
        };
        let Some((version, complete, result)) = job.reply.lock().unwrap().take() else {
            return Ok(());
        };
        if version != job.serial.load(Ordering::Acquire) {
            return Ok(());
        }
        if complete {
            job.pending = false;
        }
        let prepared = result?;
        let tick = prepared.reader.tick;
        let race = crate::race::recording::restore_recorded(
            &prepared.reader.schema,
            prepared.observation.race.clone(),
            None,
            &prepared.reader.history,
            &self.bridge.ids,
        )?;
        self.current = self.bridge.show_recorded(prepared.observation, tick)?;
        self.previous = self.current;
        self.bridge.scene_previous = self.bridge.scene.clone();
        self.race = race;
        self.playback.as_mut().unwrap().reader = prepared.reader;
        self.replay_histories.clear();
        self.replay_effects_stale = !complete;
        if complete {
            self.trails = prepared.trails;
            self.driving_laps = prepared.driving_laps;
            self.driving_replay_tick = prepared.driving_tick;
        } else {
            for trail in &mut self.trails {
                trail.clear();
            }
        }
        self.replay_clouds = prepared.clouds;
        self.clock.clear();
        Ok(())
    }
}
