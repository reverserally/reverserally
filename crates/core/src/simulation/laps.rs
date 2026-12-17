use super::*;
use crate::bridge::MAX_PLAYERS;
use reverserally_engine::lap_database::{Lap, Snapshot, Writer};
use reverserally_engine::physics::tyres::{Grip, GripSum};
mod history;
mod paths;
mod traffic;

#[derive(Clone, Debug, PartialEq)]
struct Progress {
    weather: reverserally_engine::weather::LapWeather,
    start: Snapshot,
    start_tick: u64,
    number: usize,
    in_lap: bool,
    out_lap: bool,
    service_ticks: u64,
    pit_stops: u32,
    partial: bool,
    traffic_samples: u64,
    nearby_samples: u64,
    active_service: bool,
    excursion_ticks: Option<u64>,
    outside: bool,
    finished: bool,
    /// Effective AI skill at the latest observation and its sum over the lap.
    skill: Option<u8>,
    skill_sum: u64,
    skill_ticks: u64,
    /// Highest effective AI skill observed on this lap.
    skill_peak: u8,
    /// Tyre grip sampled every `traffic::SAMPLE_TICKS`, in every mode.
    grip: GripSum,
}

/// A completed lap as the standings screen shows it: the observations the
/// lap store receives, kept here so the screen never waits on or reads the
/// database. Rewind drops the laps after its tick.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LapNote {
    /// One-based, as the lap store numbers laps.
    pub number: usize,
    pub end_tick: u64,
    /// Tyres, damage and fuel as the lap ended.
    pub end: Snapshot,
    pub wet_tyres: bool,
    pub in_lap: bool,
    pub out_lap: bool,
    /// Service stops begun on this lap, and the ticks spent in service.
    pub pit_stops: u32,
    pub service_ticks: u64,
}

pub struct Collector {
    writer: Writer,
    /// Each roster slot's completed laps since collection began.
    notes: Vec<Vec<LapNote>>,
    roster: Vec<reverserally_engine::session::Driver>,
    progress: Vec<Progress>,
    practice: Vec<crate::race::Race>,
    native_origin: u64,
    traffic_enabled: bool,
    traffic_cars: Vec<traffic::Car>,
    nearby: Vec<bool>,
    history: Option<history::History>,
    paths: paths::Paths,
    ghost_targets: Vec<reverserally_engine::lap_database::ghosts::Target>,
    /// Each practice observer's gate events, kept beyond the tick that made
    /// them so a lap resumed after a rewind still times its sectors. Race
    /// scoring keeps its own.
    lines: Vec<Vec<crate::race::GateEvent>>,
    /// This session's human laps the adaptive baseline will read, with their
    /// end ticks and roster slots: None where the session is no evidence.
    evidence: Option<Evidence>,
}

/// A session's laps as `ai_pace` reads them from lap history.
pub struct Evidence {
    session: String,
    track: String,
    started_ms: i64,
    race: bool,
    pub laps: Vec<(u64, usize, reverserally_engine::ai_pace::Lap)>,
}

use crate::race::sectors::sectors;

fn snapshot(frame: &Frame, i: usize) -> Snapshot {
    let c = frame.consumables[i];
    Snapshot {
        tyre_condition: c.tyre_condition_raw,
        damage: c.damage_raw,
        fuel: c.fuel_raw,
        servicing: frame.servicing[i],
    }
}

impl Collector {
    fn new(sim: &Simulation, path: &Path) -> Result<Self> {
        let settings = &sim.log.settings;
        let physics = &sim.log.launch.metadata;
        let launch = &physics.launch_options;
        // Qualifying shares Hotlap's ghost-car rules.
        let traffic_enabled = !sim.bridge.world()?.hotlap;
        let resumed = settings.resumed_from.is_some() || physics.source_tick > 0;
        let mode = if sim.race.as_ref().is_some_and(|r| r.qualifying) {
            "qualifying"
        } else if sim.race.is_some() {
            "race"
        } else if launch.hotlap {
            "hotlap"
        } else {
            "practice"
        };
        let flying = launch.calibration;
        let mut practice = Vec::new();
        if sim.race.is_none() {
            for (i, car) in sim.current.cars[..sim.current.count].iter().enumerate() {
                let slot = if launch.hotlap {
                    0
                } else if sim.current.count == 1 {
                    physics.source.start_index
                } else {
                    physics
                        .roster
                        .get(i)
                        .map_or(i, |driver| driver.grid_slot_or(i))
                };
                // Continuation may be on either side of the finish; retain the grid's direction.
                let start = sim
                    .log
                    .launch
                    .track
                    .starts
                    .get(slot)
                    .map(|start| start.position)
                    .filter(|_| !flying)
                    .unwrap_or([car.values[0], car.values[2]]);
                let mut observer = crate::race::Race::new(
                    &sim.log.launch.track,
                    1,
                    start,
                    sim.current.consumables[i].fuel_raw,
                )?;
                observer.target_laps = 0;
                if flying {
                    observer.fly();
                }
                practice.push(observer);
            }
        }
        let track = &sim.log.launch.track;
        let writer = Writer::open(
            path,
            reverserally_engine::lap_database::Context {
                session_id: settings.session_id.clone(),
                track_sha256: track.course_sha256.clone(),
                track_name: track.name.clone(),
                mode: mode.into(),
                track_format: Some(track.source_format.clone()),
                run_source: settings.run_source(),
                resumed,
                game_version: sim.log.manifest["build_version"]
                    .as_str()
                    .map(str::to_owned),
                physics: reverserally_engine::lap_database::Physics::session(physics),
                official_record: track.records.best().cloned(),
                lap_start: sim.race_offset,
                resumed_from: Some(serde_json::to_value(&settings.resumed_from)?),
                tick_hz: Some(100),
                traffic: Some(reverserally_engine::lap_database::Traffic {
                    enabled: traffic_enabled,
                    sample_hz: if traffic_enabled { 10 } else { 0 },
                    distance_car_lengths: traffic::NEARBY_LENGTHS,
                    method: "distance-3d".into(),
                }),
                probe: None,
            },
        )?;
        let evidence = (matches!(mode, "race" | "qualifying" | "hotlap")
            && settings.run_source() == "interactive")
            .then(|| Evidence {
                session: settings.session_id.clone().unwrap_or_default(),
                track: sim.log.launch.track.course_sha256.clone(),
                started_ms: std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map_or(0, |time| time.as_millis() as i64),
                race: mode == "race",
                laps: Vec::new(),
            });
        let excursion_ticks = sim.bridge.world()?.gr2_ai.as_ref().map(|_| 0);
        let progress = (0..sim.current.count)
            .map(|i| Progress {
                weather: reverserally_engine::weather::LapWeather::new(sim.current.weather),
                start: snapshot(&sim.current, i),
                start_tick: sim.race_offset,
                number: sim.race.as_ref().map_or(0, |r| r.racers[i].lap_ticks.len()),
                in_lap: sim.current.servicing[i],
                out_lap: false,
                service_ticks: 0,
                pit_stops: 0,
                // A flying run-up is not a lap.
                partial: resumed || launch.reverse_track || mode == "qualifying" || flying,
                traffic_samples: 0,
                nearby_samples: 0,
                active_service: sim.current.servicing[i],
                excursion_ticks,
                outside: false,
                finished: sim.race.as_ref().is_some_and(|r| r.racers[i].complete()),
                skill: sim.current.ai_skills[i],
                skill_sum: 0,
                skill_ticks: 0,
                skill_peak: 0,
                grip: GripSum::default(),
            })
            .collect();
        let ghost_targets = writer.ghosts().targets.clone();
        Ok(Self {
            writer,
            notes: vec![Vec::new(); sim.current.count],
            roster: physics.roster.clone(),
            progress,
            practice,
            native_origin: sim
                .bridge
                .world()?
                .tick
                .checked_sub(sim.race_offset)
                .context("Invalid lap timeline origin")?,
            traffic_enabled,
            traffic_cars: sim
                .bridge
                .world()?
                .cars
                .iter()
                .map(|car| traffic::Car {
                    position: [0.; 3],
                    length: f64::from(car.definition.get(0x18)) * 2.,
                })
                .collect(),
            nearby: vec![false; sim.current.count],
            history: None,
            paths: paths::Paths::new(sim.race_offset, &sim.current),
            ghost_targets,
            lines: vec![Vec::new(); sim.current.count],
            evidence,
        })
    }

    #[cfg(feature = "graphics")]
    pub fn evidence(&self) -> Option<&Evidence> {
        self.evidence.as_ref()
    }

    pub(super) fn observe(
        &mut self,
        native_tick: u64,
        before: &Frame,
        after: &Frame,
        race: Option<&crate::race::Session>,
        excursions: Option<&[bool; MAX_PLAYERS]>,
        grip: &[Grip; MAX_PLAYERS],
    ) -> Result<()> {
        if let Some(error) = self.writer.error() {
            anyhow::bail!("{error}");
        }
        let tick = native_tick
            .checked_sub(self.native_origin)
            .context("Invalid lap observation tick")?;
        // Rewind restores the sums of the newest sample at or before its
        // tick: every sample is a history checkpoint.
        let sample = tick.is_multiple_of(traffic::SAMPLE_TICKS);
        let sampled = self.traffic_enabled && sample;
        let mut changed = sample;
        let mut boundary = false;
        if sampled {
            for (i, car) in self.traffic_cars.iter_mut().enumerate() {
                car.position.copy_from_slice(&after.cars[i].values[..3]);
            }
            traffic::sample(&self.traffic_cars, &mut self.nearby);
        }
        for (i, p) in self.progress.iter_mut().enumerate() {
            if race.is_some_and(|race| race.racers[i].prequalified) {
                continue;
            }
            if let Some(race) = race.filter(|r| r.rally) {
                if !race.racers[i].started {
                    continue;
                }
                if p.number == 0 && p.start_tick < race.racers[i].start_tick {
                    p.start_tick = race.racers[i].start_tick;
                    p.start = snapshot(before, i);
                    p.weather = reverserally_engine::weather::LapWeather::new(before.weather);
                }
            }
            if race
                .is_some_and(|r| r.racers[i].lap_ticks.len() == p.number && r.racers[i].complete())
            {
                continue;
            }
            let end = snapshot(after, i);
            p.weather.observe(after.weather);
            changed |= before.weather != after.weather;
            changed |= p.active_service != end.servicing;
            p.active_service = end.servicing;
            let outside = excursions.is_some_and(|cars| cars[i]);
            changed |= p.outside != outside;
            p.outside = outside;
            if let Some(ticks) = &mut p.excursion_ticks {
                *ticks += u64::from(outside);
            }
            // Randomness and the in-race trim change skill rarely; rewind
            // rebuilds the sum from the value held since the last change.
            changed |= p.skill != after.ai_skills[i];
            p.skill = after.ai_skills[i];
            if let Some(skill) = p.skill {
                p.skill_sum += u64::from(skill);
                p.skill_ticks += 1;
                // A new peak arrives with a skill change, which rewind keeps.
                p.skill_peak = p.skill_peak.max(skill);
            }
            if sampled {
                p.traffic_samples += 1;
                p.nearby_samples += u64::from(self.nearby[i]);
            }
            if sample {
                p.grip.add(grip[i]);
            }
            p.in_lap |= before.servicing[i] || end.servicing;
            p.service_ticks += u64::from(end.servicing);
            p.pit_stops += u32::from(!before.servicing[i] && end.servicing);
            let mut timed = Vec::new();
            let mut penalised = false;
            let duration = if let Some(race) = race {
                let racer = &race.racers[i];
                // A lap with a charged missed checkpoint skipped part of the
                // course: store it as partial, never as a record or evidence.
                penalised = racer
                    .penalties
                    .iter()
                    .any(|lap| lap.lap as usize == p.number);
                let duration =
                    (racer.lap_ticks.len() > p.number).then(|| racer.lap_ticks[p.number]);
                if let Some(duration) = duration {
                    timed = sectors(
                        &racer.events,
                        racer.gate_count(),
                        Some(p.number as u32 + 1),
                        duration,
                    );
                }
                duration
            } else {
                let observer = &mut self.practice[i];
                let cursor = observer.lap_cursor();
                observer.observe(
                    tick,
                    [before.cars[i].values[0], before.cars[i].values[2]],
                    [after.cars[i].values[0], after.cars[i].values[2]],
                );
                changed |= observer.lap_cursor() != cursor;
                let lines = &mut self.lines[i];
                lines.append(&mut observer.events);
                let duration = observer.lap_ticks.pop();
                if let Some(duration) = duration {
                    timed = sectors(lines, observer.gate_count(), None, duration);
                    // Without rewind nothing returns to an earlier lap.
                    if self.history.is_none() {
                        lines.clear();
                    }
                }
                duration
            };
            if let Some(duration) = duration {
                boundary = true;
                changed = true;
                self.paths.sample(i, tick, &after.cars[i].values, true);
                if let Some(evidence) = &mut self.evidence
                    && !self.roster[i].is_ai()
                    // The opening lap's sectors after its first are flying.
                    && (p.number > 0 || !timed.is_empty())
                    && !p.partial
                    && !penalised
                    && duration > 0
                {
                    let damage = p.start.damage.max(end.damage);
                    evidence.laps.push((
                        tick,
                        i,
                        reverserally_engine::ai_pace::Lap {
                            probe: None,
                            race: evidence.race,
                            session: evidence.session.clone(),
                            track: evidence.track.clone(),
                            started_ms: evidence.started_ms,
                            skill: None,
                            car: self.roster[i].definition_sha256.clone(),
                            grip: p.grip.mean(),
                            damaged: damage >= reverserally_engine::ai_pace::DAMAGE,
                            ticks: u32::try_from(duration).unwrap_or(u32::MAX),
                            sectors: timed
                                .iter()
                                .map(|ticks| u32::try_from(*ticks).unwrap_or(u32::MAX))
                                .collect(),
                            opening: p.number == 0,
                            traffic: if self.traffic_enabled {
                                (p.traffic_samples > 0)
                                    .then(|| p.nearby_samples as f64 / p.traffic_samples as f64)
                            } else {
                                Some(0.)
                            },
                            in_lap: p.in_lap || p.pit_stops > 0,
                            out_lap: p.out_lap,
                        },
                    ));
                }
                self.writer.record(Lap {
                    weather: p.weather,
                    participant: self.roster[i].clone(),
                    effective_skill: (p.skill_ticks > 0)
                        .then(|| p.skill_sum as f64 / p.skill_ticks as f64),
                    peak_skill: (p.skill_ticks > 0).then_some(p.skill_peak),
                    number: p.number + 1,
                    start_tick: tick - duration,
                    end_tick: tick,
                    start_sample_tick: p.start_tick,
                    start: p.start,
                    end,
                    grip: p.grip.mean(),
                    in_lap: p.in_lap,
                    out_lap: p.out_lap,
                    service_ticks: p.service_ticks,
                    pit_stops: p.pit_stops,
                    partial: p.partial || penalised,
                    trajectory: if p.partial || penalised || p.in_lap || p.out_lap {
                        None
                    } else {
                        self.paths.lap(i, tick - duration, tick)
                    },
                    traffic_samples: p.traffic_samples,
                    excursion_ticks: p.excursion_ticks,
                    sectors: timed,
                    traffic_fraction: if self.traffic_enabled {
                        (p.traffic_samples > 0)
                            .then(|| p.nearby_samples as f64 / p.traffic_samples as f64)
                    } else {
                        Some(0.)
                    },
                })?;
                self.notes[i].push(LapNote {
                    number: p.number + 1,
                    end_tick: tick,
                    end,
                    wet_tyres: after.consumables[i].wet_tyres,
                    in_lap: p.in_lap,
                    out_lap: p.out_lap,
                    pit_stops: p.pit_stops,
                    service_ticks: p.service_ticks,
                });
                p.number += 1;
                p.weather = reverserally_engine::weather::LapWeather::new(after.weather);
                p.start = end;
                p.start_tick = tick;
                p.out_lap = p.in_lap;
                p.in_lap = end.servicing;
                p.service_ticks = 0;
                p.pit_stops = 0;
                p.partial = false;
                p.traffic_samples = 0;
                p.nearby_samples = 0;
                p.excursion_ticks = p.excursion_ticks.map(|_| 0);
                p.skill_sum = 0;
                p.skill_ticks = 0;
                p.skill_peak = 0;
                p.grip = GripSum::default();
                p.finished = race.is_some_and(|r| r.racers[i].complete());
            }
            self.paths.sample(i, tick, &after.cars[i].values, false);
        }
        let state = (changed && self.history.is_some()).then(|| self.state(native_tick));
        if let Some(history) = &mut self.history {
            if let Some(state) = state {
                history.push(state);
            } else {
                history.advanced(native_tick);
            }
        }
        if self.history.is_none() {
            self.paths
                .retain(self.progress.iter().map(|p| p.start_tick));
        }
        if boundary {
            self.refresh_ghosts(None)?;
        }
        Ok(())
    }

    fn refresh_ghosts(&mut self, selected: Option<u64>) -> Result<()> {
        if self.traffic_enabled {
            return Ok(());
        }
        let state = selected
            .map(|tick| {
                self.history
                    .as_ref()
                    .context("Missing lap history")?
                    .at(tick)
            })
            .transpose()?;
        let progress = state
            .as_ref()
            .map_or(self.progress.as_slice(), |s| s.progress.as_slice());
        let targets = self
            .roster
            .iter()
            .zip(progress)
            .map(
                |(p, lap)| reverserally_engine::lap_database::ghosts::Target {
                    profile: p.profile_id.clone(),
                    car: p.definition_sha256.clone(),
                    standing: lap.number == 0,
                    partial: lap.partial,
                    start: lap.start_tick,
                },
            )
            .collect::<Vec<_>>();
        if targets != self.ghost_targets {
            self.writer.ghost_targets(targets.clone())?;
            self.ghost_targets = targets;
        }
        Ok(())
    }

    fn state(&self, native_tick: u64) -> history::State {
        history::State {
            tick: native_tick,
            progress: self.progress.clone(),
            practice: self
                .practice
                .iter()
                .map(crate::race::Race::lap_cursor)
                .collect(),
        }
    }

    pub(super) fn enable_history(&mut self, native_tick: u64, max_bytes: usize) -> Result<()> {
        let history = history::History::new(self.state(native_tick));
        ensure!(
            history.bytes() + self.paths.bytes() <= max_bytes,
            "Lap rewind history exceeds memory limit"
        );
        self.history = Some(history);
        Ok(())
    }

    pub(super) fn disable_history(&mut self) {
        self.history = None;
    }

    pub(super) fn history_bytes(&self) -> usize {
        self.history.as_ref().map_or(0, history::History::bytes) + self.paths.bytes()
    }

    pub(super) fn retain_history(&mut self, oldest: u64) {
        if let Some(history) = &mut self.history {
            history.retain_from(oldest);
            self.paths.retain(history.starts());
            // A lap under way keeps its lines from before the window.
            let floor = oldest.saturating_sub(self.native_origin);
            for (lines, progress) in self.lines.iter_mut().zip(&self.progress) {
                let kept = floor.min(progress.start_tick);
                lines.retain(|line| line.tick >= kept);
            }
        }
    }

    pub(super) fn next_history_tick(&self, tick: u64) -> u64 {
        self.history.as_ref().unwrap().next_after(tick)
    }

    pub(super) fn branch(&mut self, native_tick: u64) -> Result<()> {
        let mut state = self
            .history
            .as_ref()
            .context("Missing lap rewind history")?
            .at(native_tick)?;
        let elapsed = native_tick - state.tick;
        for p in &mut state.progress {
            if p.active_service && !p.finished {
                p.service_ticks += elapsed;
            }
            if p.outside
                && !p.finished
                && let Some(ticks) = &mut p.excursion_ticks
            {
                *ticks += elapsed;
            }
            if let Some(skill) = p.skill.filter(|_| !p.finished) {
                p.skill_sum += elapsed * u64::from(skill);
                p.skill_ticks += elapsed;
                p.skill_peak = p.skill_peak.max(skill);
            }
        }
        let tick = native_tick
            .checked_sub(self.native_origin)
            .context("Invalid lap branch tick")?;
        // Preserve retained rows and remove only the superseded future, after all queued writes.
        self.writer.rewind(tick)?;
        for notes in &mut self.notes {
            notes.retain(|lap| lap.end_tick <= tick);
        }
        if let Some(evidence) = &mut self.evidence {
            evidence.laps.retain(|lap| lap.0 <= tick);
        }
        self.paths.branch(tick);
        for lines in &mut self.lines {
            lines.retain(|line| line.tick <= tick);
        }
        self.progress = state.progress;
        for (observer, cursor) in self.practice.iter_mut().zip(state.practice) {
            observer.restore_lap_cursor(cursor, tick);
        }
        let state = self.state(native_tick);
        self.history.as_mut().unwrap().branch(state);
        // Seeking may already have requested these targets before the database was branched.
        self.ghost_targets.clear();
        self.refresh_ghosts(None)?;
        Ok(())
    }
}

impl Simulation {
    /// A driver's completed laps since lap collection began; None without
    /// lap collection, such as when lap storage failed.
    #[cfg(feature = "graphics")]
    pub fn lap_notes(&self, driver: usize) -> Option<&[LapNote]> {
        Some(self.lap_collector.as_ref()?.notes.get(driver)?.as_slice())
    }

    /// Service stops begun on a driver's lap in progress, and its ticks in
    /// service so far.
    #[cfg(feature = "graphics")]
    pub fn lap_service(&self, driver: usize) -> Option<(u32, u64)> {
        let progress = self.lap_collector.as_ref()?.progress.get(driver)?;
        Some((progress.pit_stops, progress.service_ticks))
    }

    /// This session's laps that count as adaptive-baseline evidence, as the
    /// estimator will read them once stored.
    #[cfg(feature = "graphics")]
    pub fn lap_evidence(&self) -> Option<&Evidence> {
        self.lap_collector.as_ref()?.evidence()
    }

    #[cfg(feature = "graphics")]
    pub fn ghost_view(
        &self,
        player: usize,
        alpha: f64,
    ) -> Option<(
        std::sync::Arc<reverserally_engine::lap_database::ghosts::Bank>,
        f64,
    )> {
        if self.playback.is_some() || self.resume_waiting {
            return None;
        }
        let collector = self.lap_collector.as_ref()?;
        if collector.traffic_enabled {
            return None;
        }
        let target = collector.ghost_targets.get(player)?;
        let bank = collector.writer.ghosts();
        if bank.targets.get(player) != Some(target) {
            return None;
        }
        let native = if self.rewinding() {
            self.bridge.tick
        } else {
            self.bridge.world().ok()?.tick
        };
        let tick = native
            .checked_sub(collector.native_origin)?
            .checked_sub(target.start)?;
        Some((bank, (tick as f64 + alpha - 1.).max(0.)))
    }
    pub(super) fn seek_lap_ghosts(&mut self, tick: u64) {
        if let Some(collector) = &mut self.lap_collector
            && let Err(e) = collector.refresh_ghosts(Some(tick))
        {
            self.lap_collection_failed(e);
        }
    }
    pub(super) fn link_record_ghost(
        &self,
        player: usize,
        ticks: u64,
        record: Option<reverserally_engine::track_records::Record>,
    ) -> Result<()> {
        if let Some(collector) = &self.lap_collector {
            collector
                .writer
                .link_record(collector.roster[player].id.clone(), ticks, record)?;
        }
        Ok(())
    }
    pub(super) fn begin_lap_collection(&mut self) {
        self.lap_collector = None;
        self.lap_database_error = None;
        self.log
            .manifest
            .as_object_mut()
            .unwrap()
            .remove("lap_database_error");
        if self.playback.is_some() || self.bridge.world().is_err() {
            return;
        }
        let Some(path) = self.log.settings.lap_database_path.clone() else {
            return;
        };
        match Collector::new(self, &path) {
            Ok(collector) => self.lap_collector = Some(collector),
            Err(error) => self.lap_collection_failed(error),
        }
    }

    pub(super) fn lap_collection_failed(&mut self, error: anyhow::Error) {
        let error = format!("Lap data could not be saved: {error:#}");
        eprintln!("{error}");
        self.log.manifest["lap_database_error"] = json!(error);
        self.lap_database_error = Some(error);
        self.lap_collector = None;
    }

    pub(super) fn flush_lap_collection(&mut self) {
        if let Some(collector) = &self.lap_collector
            && let Err(error) = collector.writer.flush()
        {
            self.lap_collection_failed(error);
        }
    }
}

#[cfg(test)]
mod sector_tests {
    use super::sectors;
    use crate::race::GateEvent;

    fn event(tick: u64, gate: usize, completed_laps: u32) -> GateEvent {
        GateEvent {
            tick,
            gate,
            completed_laps,
            crossing_fraction: 0.,
        }
    }

    #[test]
    fn a_lap_that_crossed_every_line_in_order_has_its_sector_ticks() {
        // Three lines: the opening lap from tick 0, then a full lap.
        let events = [
            event(300, 1, 0),
            event(700, 2, 0),
            event(1_000, 3, 1),
            event(1_250, 1, 1),
            event(1_600, 2, 1),
            event(1_900, 3, 2),
        ];
        assert_eq!(sectors(&events, 3, Some(1), 1_000), [300, 400, 300]);
        assert_eq!(sectors(&events, 3, Some(2), 900), [250, 350, 300]);
        // An observer that counts no laps keeps the current lap's events.
        assert_eq!(sectors(&events, 3, None, 900), [250, 350, 300]);
        // A lap that began midway, one that skipped a line and one still
        // under way have none.
        assert!(sectors(&events[4..], 3, Some(2), 900).is_empty());
        assert!(sectors(&[event(300, 1, 0), event(1_000, 3, 1)], 3, Some(1), 1_000).is_empty());
        assert!(sectors(&events[..2], 3, Some(1), 1_000).is_empty());
        // Neither has a lap longer than the clock, or one whose first line
        // was crossed before it began.
        assert!(sectors(&events, 3, Some(1), 2_000).is_empty());
        assert!(sectors(&events, 3, Some(2), 600).is_empty());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bridge::{Consumables, MAX_PLAYERS, State};
    use reverserally_engine::session::{Driver, metadata::Controller};

    /// A session context of this mode with no course, rules or roster.
    fn context(mode: &str) -> reverserally_engine::lap_database::Context {
        reverserally_engine::lap_database::Context {
            session_id: None,
            track_sha256: String::new(),
            track_name: String::new(),
            mode: mode.into(),
            track_format: None,
            run_source: String::new(),
            resumed: false,
            game_version: None,
            physics: reverserally_engine::lap_database::Physics::Probe {
                physics: reverserally_engine::release::stamp(reverserally_engine::session::PHYSICS),
            },
            official_record: None,
            lap_start: 0,
            resumed_from: None,
            tick_hz: None,
            traffic: None,
            probe: None,
        }
    }

    fn controller(i: usize) -> Controller {
        if i == 0 {
            Controller::Human
        } else {
            Controller::Ai
        }
    }

    fn frame() -> Frame {
        let mut f = Frame {
            weather: Default::default(),
            wheel_water: Default::default(),
            ai_skills: Default::default(),
            controllers: Default::default(),
            controller_ghosts: Default::default(),
            lapping: Default::default(),
            braking: Default::default(),
            cars: [State { values: [0.; 25] }; MAX_PLAYERS],
            consumables: [Consumables {
                tyre_condition_raw: 65535,
                fuel_raw: 50000,
                runtime_mass: 1.,
                ..Default::default()
            }; MAX_PLAYERS],
            servicing: [false; MAX_PLAYERS],
            released_at: [Some(0); MAX_PLAYERS],
            wave_countdown: None,
            source_tick: 0,
            count: MAX_PLAYERS,
        };
        for car in &mut f.cars {
            car.values[0] = 5.;
            car.values[2] = 1.;
        }
        f
    }

    fn track() -> reverserally_engine::assets::visual::TrackView {
        crate::race::test_view(
            &json!({"world_size":1024, "checkpoints":[[0,10,10,10],[10,0,10,10],[0,2,10,2]]}),
        )
    }

    #[test]
    fn rewound_race_and_practice_laps_match_uninterrupted_laps_in_the_same_session() {
        for (racing, traffic_enabled) in
            [(false, false), (false, true), (true, false), (true, true)]
        {
            let directory = std::env::temp_dir().join(reverserally_engine::profiles::new_id());
            let path = directory.join(reverserally_engine::lap_database::FILE_NAME);
            let f = frame();
            let mut race = racing.then(|| {
                crate::race::Session::new(
                    &track(),
                    10,
                    &f,
                    (0..MAX_PLAYERS).map(|i| format!("driver{i}")).collect(),
                )
                .unwrap()
            });
            let mut collector = Collector {
                writer: Writer::open(&path, context(if racing { "race" } else { "practice" }))
                    .unwrap(),
                notes: vec![Vec::new(); MAX_PLAYERS],
                roster: (0..MAX_PLAYERS)
                    .map(|i| Driver {
                        id: format!("driver{i}"),
                        controller: controller(i),
                        ..Default::default()
                    })
                    .collect(),
                progress: (0..MAX_PLAYERS)
                    .map(|i| Progress {
                        weather: Default::default(),
                        start: snapshot(&f, i),
                        start_tick: 0,
                        number: 0,
                        in_lap: false,
                        out_lap: false,
                        service_ticks: 0,
                        pit_stops: 0,
                        partial: false,
                        traffic_samples: 0,
                        nearby_samples: 0,
                        active_service: false,
                        excursion_ticks: Some(0),
                        outside: false,
                        finished: false,
                        skill: None,
                        skill_sum: 0,
                        skill_ticks: 0,
                        skill_peak: 0,
                        grip: GripSum::default(),
                    })
                    .collect(),
                practice: if racing {
                    vec![]
                } else {
                    (0..MAX_PLAYERS)
                        .map(|_| {
                            let mut observer =
                                crate::race::Race::new(&track(), 1, [5., 1.], 50000).unwrap();
                            observer.target_laps = 0;
                            observer
                        })
                        .collect()
                },
                native_origin: 1000,
                traffic_enabled,
                traffic_cars: vec![
                    traffic::Car {
                        position: [0.; 3],
                        length: 4.
                    };
                    MAX_PLAYERS
                ],
                nearby: vec![false; MAX_PLAYERS],
                history: None,
                paths: paths::Paths::new(0, &f),
                ghost_targets: vec![],
                lines: vec![Vec::new(); MAX_PLAYERS],
                evidence: None,
            };
            collector.enable_history(1000, usize::MAX).unwrap();
            let frames = |tick: u64| {
                let (a, b) = match tick {
                    15 | 45 | 75 => ([5., 9.], [5., 11.]),
                    25 | 55 | 85 => ([11., 5.], [9., 5.]),
                    35 | 65 | 95 => ([5., 1.], [5., 3.]),
                    _ => ([5., 1.], [5., 1.]),
                };
                let mut before = f;
                let mut after = f;
                for i in 0..MAX_PLAYERS {
                    before.cars[i].values[..3].copy_from_slice(&[a[0], 0., a[1]]);
                    after.cars[i].values[..3].copy_from_slice(&[
                        b[0],
                        if tick <= 20 || (60..=80).contains(&tick) {
                            0.
                        } else {
                            i as f64 * 100.
                        },
                        b[1],
                    ]);
                    after.consumables[i].fuel_raw = 50000 - tick as u16;
                    after.consumables[i].damage_raw = tick as u16;
                }
                before.servicing[0] =
                    (8..=18).contains(&(tick - 1)) || (53..=59).contains(&(tick - 1));
                after.servicing[0] = (8..=18).contains(&tick) || (53..=59).contains(&tick);
                (before, after)
            };
            let excursions = |tick| {
                std::array::from_fn(|i| {
                    (8..=18).contains(&tick)
                        || (27..=31).contains(&tick)
                        || (i == 0 && ((33..=37).contains(&tick) || (53..=59).contains(&tick)))
                })
            };
            // Grip moves every tick; only the samples every ten ticks count.
            let grips = |tick: u64| {
                std::array::from_fn(|i| Grip {
                    tyre: 1. - tick as f32 / 1000. - i as f32 / 10_000.,
                    water: 1. - (tick % 7) as f32 / 100.,
                })
            };
            let mut races = vec![race.clone()];
            for tick in 1..=100 {
                let (before, after) = frames(tick);
                if let Some(race) = &mut race {
                    race.observe(tick, &before, &after);
                }
                collector
                    .observe(
                        1000 + tick,
                        &before,
                        &after,
                        race.as_ref(),
                        Some(&excursions(tick)),
                        &grips(tick),
                    )
                    .unwrap();
                races.push(race.clone());
            }
            collector.writer.flush().unwrap();
            let db = rusqlite::Connection::open(&path).unwrap();
            let rows = || {
                let mut statement=db.prepare("SELECT session_id,participant_id,lap_number,lap_ticks,
                    start_tick,end_tick,start_sample_tick,start_fuel_raw,end_fuel_raw,
                    start_damage_raw,end_damage_raw,in_lap,out_lap,pit_service_ticks,pit_stops,
                    partial_lap,traffic_fraction,traffic_samples,excursion_seconds,tyre_grip,water_grip,
                    sector_ticks
                    FROM laps ORDER BY participant_id,lap_number").unwrap();
                let columns = statement.column_count();
                statement
                    .query_map([], |r| {
                        (0..columns)
                            .map(|i| r.get::<_, rusqlite::types::Value>(i))
                            .collect()
                    })
                    .unwrap()
                    .collect::<rusqlite::Result<Vec<Vec<_>>>>()
                    .unwrap()
            };
            let expected = rows();
            assert_eq!(expected.len(), MAX_PLAYERS * 3);
            // Every lap timed its three lines, the opening lap from the grid.
            let sectors: Vec<String> = db
                .prepare(
                    "SELECT sector_ticks FROM laps
                    WHERE participant_id='driver0' ORDER BY lap_number",
                )
                .unwrap()
                .query_map([], |r| r.get(0))
                .unwrap()
                .collect::<rusqlite::Result<_>>()
                .unwrap();
            assert_eq!(sectors, ["[15,10,10]", "[10,10,10]", "[10,10,10]"]);
            for driver in 0..MAX_PLAYERS {
                let seconds = db.prepare("SELECT excursion_seconds FROM laps WHERE participant_id=?1 ORDER BY lap_number").unwrap()
                    .query_map([format!("driver{driver}")], |r| r.get::<_, i64>(0)).unwrap()
                    .collect::<rusqlite::Result<Vec<_>>>().unwrap();
                assert_eq!(seconds, [1, i64::from(driver == 0), 0]);
            }
            let traffic:Vec<(f64,i64)>=db.prepare("SELECT traffic_fraction,traffic_samples FROM laps WHERE participant_id='driver0' ORDER BY lap_number")
                .unwrap().query_map([],|r|Ok((r.get(0)?,r.get(1)?))).unwrap().collect::<rusqlite::Result<_>>().unwrap();
            assert_eq!(
                traffic,
                if traffic_enabled {
                    [(2. / 3., 3), (1. / 3., 3), (2. / 3., 3)]
                } else {
                    [(0., 0); 3]
                }
            );
            // A lap's grip is the mean of its samples: ticks 10, 20 and 30 for
            // the lap ending at 35, with or without traffic sampling.
            let grip: Vec<(f64, f64)> = db
                .prepare("SELECT tyre_grip,water_grip FROM laps WHERE participant_id='driver3' ORDER BY lap_number")
                .unwrap()
                .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
                .unwrap()
                .collect::<rusqlite::Result<_>>()
                .unwrap();
            assert_eq!(grip.len(), 3);
            for (lap, (tyre, water)) in grip.into_iter().enumerate() {
                let mean = |part: fn(&Grip) -> f32| {
                    [10, 20, 30]
                        .map(|tick| f64::from(part(&grips(tick + 30 * lap as u64)[3])))
                        .iter()
                        .sum::<f64>()
                        / 3.
                };
                assert!((tyre - mean(|g| g.tyre)).abs() < 1e-9, "lap {lap}: {tyre}");
                assert!(
                    (water - mean(|g| g.water)).abs() < 1e-9,
                    "lap {lap}: {water}"
                );
            }
            // Cross completed laps, a gate, traffic samples and a point between service checkpoints.
            for selected in [95, 65, 35, 57, 37, 36, 34, 28, 12] {
                collector.branch(1000 + selected).unwrap();
                // Sparse history must interpolate outside time between transition anchors.
                // Lap boundaries are at 35,65,95; the first lap starts at zero.
                let lap_start = if selected < 35 {
                    0
                } else {
                    (selected - 5) / 30 * 30 + 5
                };
                let expected_ticks = (lap_start + 1..=selected)
                    .filter(|&tick| excursions(tick)[0])
                    .count() as u64;
                assert_eq!(collector.progress[0].excursion_ticks, Some(expected_ticks));
                race = races[selected as usize].clone();
                assert_eq!(rows().len(), ((selected - 5) / 30) as usize * MAX_PLAYERS);
                for tick in selected + 1..=100 {
                    let (before, after) = frames(tick);
                    if let Some(race) = &mut race {
                        race.observe(tick, &before, &after);
                    }
                    collector
                        .observe(
                            1000 + tick,
                            &before,
                            &after,
                            race.as_ref(),
                            Some(&excursions(tick)),
                            &grips(tick),
                        )
                        .unwrap();
                }
                collector.writer.flush().unwrap();
                assert_eq!(
                    rows(),
                    expected,
                    "rewind at tick {selected}, racing={racing}"
                );
            }
            assert_eq!(
                db.query_row("SELECT COUNT(*) FROM sessions", [], |r| r.get::<_, u32>(0))
                    .unwrap(),
                1
            );
            drop(db);
            drop(collector);
            std::fs::remove_dir_all(directory).unwrap();
        }
    }

    #[test]
    fn twenty_four_drivers_capture_each_boundary_and_independent_pit_history_in_race_and_practice()
    {
        for (racing, traffic_enabled) in
            [(false, false), (false, true), (true, false), (true, true)]
        {
            let directory = std::env::temp_dir().join(reverserally_engine::profiles::new_id());
            let path = directory.join(reverserally_engine::lap_database::FILE_NAME);
            let f = frame();
            let ids: Vec<String> = (0..MAX_PLAYERS).map(|i| format!("driver{i}")).collect();
            let mut race =
                racing.then(|| crate::race::Session::new(&track(), 3, &f, ids.clone()).unwrap());
            let mut collector = Collector {
                writer: Writer::open(&path, context(if racing { "race" } else { "practice" }))
                    .unwrap(),
                notes: vec![Vec::new(); MAX_PLAYERS],
                roster: ids
                    .iter()
                    .enumerate()
                    .map(|(i, id)| Driver {
                        id: id.clone(),
                        profile_id: Some(format!("profile{i}")),
                        controller: controller(i),
                        skill: (i != 0).then(|| 100 + i as u8),
                        car_index: i,
                        ..Default::default()
                    })
                    .collect(),
                progress: (0..MAX_PLAYERS)
                    .map(|i| Progress {
                        weather: Default::default(),
                        start: snapshot(&f, i),
                        start_tick: 0,
                        number: 0,
                        in_lap: false,
                        out_lap: false,
                        service_ticks: 0,
                        pit_stops: 0,
                        partial: false,
                        traffic_samples: 0,
                        nearby_samples: 0,
                        active_service: false,
                        excursion_ticks: None,
                        outside: false,
                        finished: false,
                        skill: None,
                        skill_sum: 0,
                        skill_ticks: 0,
                        skill_peak: 0,
                        grip: GripSum::default(),
                    })
                    .collect(),
                practice: if racing {
                    vec![]
                } else {
                    (0..MAX_PLAYERS)
                        .map(|_| {
                            let mut r =
                                crate::race::Race::new(&track(), 1, [5., 1.], 50000).unwrap();
                            r.target_laps = 0;
                            r
                        })
                        .collect()
                },
                native_origin: 0,
                traffic_enabled,
                traffic_cars: vec![
                    traffic::Car {
                        position: [0.; 3],
                        length: 4.
                    };
                    MAX_PLAYERS
                ],
                nearby: vec![false; MAX_PLAYERS],
                history: None,
                paths: paths::Paths::new(0, &f),
                ghost_targets: vec![],
                lines: vec![Vec::new(); MAX_PLAYERS],
                evidence: None,
            };
            let mut previous_service = false;
            let mut previous_ai_service = false;
            for tick in 1..=10u64 {
                let (a, b) = match (tick - 1) % 3 {
                    0 => ([5., 9.], [5., 11.]),
                    1 => ([11., 5.], [9., 5.]),
                    _ => ([5., 1.], [5., 3.]),
                };
                let mut before = f;
                let mut after = f;
                for i in 0..MAX_PLAYERS {
                    before.cars[i].values[0] = a[0];
                    before.cars[i].values[2] = a[1];
                    after.cars[i].values[0] = b[0];
                    after.cars[i].values[2] = b[1];
                    after.consumables[i].fuel_raw = 50000 - tick as u16;
                    after.consumables[i].tyre_condition_raw = 65535 - tick as u16;
                    after.consumables[i].damage_raw = tick as u16;
                }
                before.servicing[0] = previous_service;
                after.servicing[0] = tick == 1;
                previous_service = after.servicing[0];
                // AI service spans the finish line, affecting both adjacent laps.
                before.servicing[1] = previous_ai_service;
                after.servicing[1] = tick == 3 || tick == 4;
                previous_ai_service = after.servicing[1];
                if let Some(race) = &mut race {
                    race.observe(tick, &before, &after);
                }
                collector
                    .observe(
                        tick,
                        &before,
                        &after,
                        race.as_ref(),
                        None,
                        &[Grip::default(); MAX_PLAYERS],
                    )
                    .unwrap();
            }
            collector.writer.flush().unwrap();
            let db = rusqlite::Connection::open(&path).unwrap();
            let count: u32 = db
                .query_row("SELECT COUNT(*) FROM laps", [], |r| r.get(0))
                .unwrap();
            let completed_laps = 3 * MAX_PLAYERS as u32;
            assert_eq!(count, completed_laps); // No unfinished fourth lap, nor laps after the flag.
            assert_eq!(
                db.query_row(
                    "SELECT COUNT(*) FROM laps WHERE excursion_seconds IS NULL",
                    [],
                    |r| r.get::<_, u32>(0)
                )
                .unwrap(),
                completed_laps
            );
            if traffic_enabled {
                assert_eq!(db.query_row("SELECT COUNT(*) FROM laps WHERE traffic_fraction IS NULL AND traffic_samples=0",[],|r|r.get::<_,u32>(0)).unwrap(),completed_laps);
            } else {
                assert_eq!(
                    db.query_row(
                        "SELECT COUNT(*) FROM laps WHERE traffic_fraction=0 AND traffic_samples=0",
                        [],
                        |r| r.get::<_, u32>(0)
                    )
                    .unwrap(),
                    completed_laps
                );
                assert!(collector.nearby.iter().all(|nearby| !nearby));
                assert!(
                    collector
                        .progress
                        .iter()
                        .all(|p| p.traffic_samples == 0 && p.nearby_samples == 0)
                );
            }
            let flags: Vec<(u32,bool,bool,u32,u32)> = db.prepare(
                "SELECT lap_number,in_lap,out_lap,pit_service_ticks,pit_stops FROM laps WHERE participant_id='driver0' ORDER BY lap_number")
                .unwrap().query_map([],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?,r.get(4)?))).unwrap()
                .collect::<rusqlite::Result<_>>().unwrap();
            assert_eq!(
                flags,
                [
                    (1, true, false, 1, 1),
                    (2, false, true, 0, 0),
                    (3, false, false, 0, 0)
                ]
            );
            let ai_pit_laps: u32 = db
                .query_row(
                    "SELECT COUNT(*) FROM laps WHERE controller='ai' AND (in_lap OR out_lap)",
                    [],
                    |r| r.get(0),
                )
                .unwrap();
            assert_eq!(ai_pit_laps, 3);
            let ai_flags: Vec<(u32,bool,bool)> = db.prepare(
                "SELECT lap_number,in_lap,out_lap FROM laps WHERE participant_id='driver1' ORDER BY lap_number")
                .unwrap().query_map([], |r| Ok((r.get(0)?,r.get(1)?,r.get(2)?))).unwrap()
                .collect::<rusqlite::Result<_>>().unwrap();
            assert_eq!(
                ai_flags,
                [(1, true, false), (2, true, true), (3, false, true)]
            );
            let snapshots: Vec<(u16,u16,i64)> = db.prepare(
                "SELECT start_fuel_raw,end_fuel_raw,lap_ticks FROM laps WHERE participant_id='driver0' ORDER BY lap_number")
                .unwrap().query_map([],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?))).unwrap()
                .collect::<rusqlite::Result<_>>().unwrap();
            assert_eq!(
                snapshots,
                [(50000, 49997, 3), (49997, 49994, 3), (49994, 49991, 3)]
            );
            drop(db);
            drop(collector);
            std::fs::remove_dir_all(directory).unwrap();
        }
    }
}
