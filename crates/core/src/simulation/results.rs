//! Captures live official outcomes without depending on the lap observer.
use super::*;
use reverserally_engine::lap_database::results::Writer as ResultWriter;

#[derive(Default)]
pub(super) struct History {
    pub(super) writer: Option<ResultWriter>,
    snapshot: Option<Value>,
    queued: bool,
}

impl Simulation {
    pub(super) fn begin_result_history(&mut self, continuing: bool) {
        // Live rewind keeps the lap session; external continuations get a new ID.
        if !continuing || !self.log.settings.live_rewind() || self.log.settings.session_id.is_none()
        {
            self.log.settings.session_id = Some(reverserally_engine::profiles::new_id());
        }
        let writer = self.result_history.writer.take();
        self.result_history = History::default();
        self.result_database_error = None;
        let settings = &self.log.settings;
        let path = settings.lap_database_path.clone();
        if !continuing
            && settings.mode == RunMode::Interactive
            && self.script.is_none()
            && self.race.as_ref().is_some_and(|r| !r.qualifying)
            && !self.log.launch.metadata.launch_options.hotlap
            && (settings.resumed_from.is_none() || settings.live_rewind())
            && (self.log.launch.metadata.checkpoint_sha256.is_none() || settings.live_rewind())
            && let Some(path) = path
        {
            match writer.map(Ok).unwrap_or_else(|| ResultWriter::open(&path)) {
                Ok(writer) => self.result_history.writer = Some(writer),
                Err(e) => self.result_database_error = Some(format!("Results not saved: {e:#}")),
            }
        } else if let Some(writer) = writer {
            std::thread::spawn(move || drop(writer));
        }
    }

    /// Menu context is captured before driving and retained through live rewind.
    #[cfg(feature = "graphics")]
    pub fn set_result_season(&mut self, season: Option<&crate::menu_shared::Season>) {
        if let Some(season) = season {
            self.log.manifest["result_season"] = season.result_context();
            if let Some(id) = season.result_request() {
                self.log.manifest["result_request"] = json!({"id": id});
            }
        }
    }

    /// The snapshot this session published, once its race completed.
    #[cfg(feature = "graphics")]
    pub fn published_result(&self) -> Option<&Value> {
        self.result_history
            .queued
            .then_some(self.result_history.snapshot.as_ref())
            .flatten()
    }

    fn result_snapshot(&self) -> Result<Value> {
        let race = self.race.as_ref().context("Missing race")?;
        ensure!(race.complete() && !race.qualifying, "Race is not complete");
        let physics = &self.log.launch.metadata;
        let roster = &physics.roster;
        let points = self.log.settings.captured_points()?;
        let classification = race.classification(&points, self.log.settings.pole);
        let participants: Vec<_> = classification
            .iter()
            .enumerate()
            .map(|(i, outcome)| {
                let p = &roster[i];
                let mut value = serde_json::to_value(outcome).unwrap();
                value["participant_id"] = json!(race.ids[i]);
                value["profile_id"] = json!(p.profile_id);
                value["name"] = json!(p.label);
                value["controller"] = json!(p.controller);
                value["car"] =
                    json!({"name":p.car_name,"sha256":p.definition_sha256,"index":p.car_index});
                use reverserally_engine::physics::world::Condition;
                let end = self.current.consumables[i];
                value["start_condition"] = json!(p.start_condition.unwrap_or(Condition::NEW));
                value["end_condition"] = json!(Condition {
                    damage_raw: end.damage_raw,
                    fuel_raw: end.fuel_raw,
                    tyre_condition_raw: end.tyre_condition_raw,
                });
                value
            })
            .collect();
        let distance = if let Some(minutes) = race.minutes {
            json!({"kind":"time","minutes":minutes,"additional_laps":2,"final_lap_target":race.final_lap_target})
        } else if let Some(distance) = &race.kilometer_distance {
            json!({"kind":"kilometers","kilometers":distance.kilometers,"lap_meters":distance.lap_meters,"target_laps":race.racers[0].target_laps})
        } else {
            json!({"kind":"laps","laps":physics.launch_options.laps.map_or_else(|| u64::from(self.initial_race.as_ref().unwrap_or(race).racers[0].target_laps), u64::from)})
        };
        let mut snapshot = json!({
            "schema":1,"result_id":reverserally_engine::profiles::new_id(),
            "session_id":self.log.settings.session_id,"session_type":"race","status":"completed",
            "completed_unix_ms":std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)?.as_millis() as u64,
            "tick_rate_hz":100,"game_version":self.log.manifest["build_version"],"physics_version":physics.physics,"race_rules_version":physics.race_rules,
            "run_source":"interactive","rewind_used":self.log.settings.live_rewind(),
            "profile_statistics_eligible":self.tracks_profile_statistics(),
            "track":{"sha256":self.log.launch.track.course_sha256,"name":self.log.launch.track.name},
            "direction":if physics.launch_options.reverse_track {"reverse"} else {"forward"},
            "season":self.log.manifest["result_season"],"distance":distance,
            "rules":{"points":points,"settings":physics.settings,"launch_options":physics.launch_options,"lighting":physics.lighting,"finish_timeout_ticks":if race.rally {None} else {Some(crate::race::FINISH_TIMEOUT_TICKS)}, "rally_lap_limit_ticks":if race.rally {Some(crate::race::RALLY_LAP_LIMIT_TICKS)} else {None}},
            "participants":participants
        });
        if let Some(request) = self.log.manifest.get("result_request") {
            snapshot["request"] = request.clone();
        }
        Ok(snapshot)
    }

    pub(super) fn publish_result(&mut self) {
        self.poll_result_history();
        if self.failed
            || self.playback.is_some()
            || self.result_history.writer.is_none()
            || !self
                .race
                .as_ref()
                .is_some_and(|r| !r.qualifying && r.complete())
        {
            return;
        }
        let result = (|| -> Result<()> {
            if self.result_history.snapshot.is_none() {
                self.result_history.snapshot = Some(self.result_snapshot()?);
            }
            if !self.result_history.queued {
                self.result_history
                    .writer
                    .as_ref()
                    .unwrap()
                    .publish(self.result_history.snapshot.as_ref().unwrap().clone())?;
                self.result_history.queued = true;
            }
            Ok(())
        })();
        if let Err(e) = result {
            self.result_database_error = Some(format!("Results not saved: {e:#}"));
        }
    }

    pub fn poll_result_history(&mut self) {
        if let Some(writer) = &self.result_history.writer
            && let Some(status) = writer.poll_status()
        {
            self.result_database_error = status;
        }
    }

    pub fn flush_result_history(&mut self) {
        if let Some(writer) = &self.result_history.writer {
            self.result_database_error = writer.flush().err().map(|e| format!("{e:#}"));
        }
    }

    #[cfg(feature = "graphics")]
    pub fn repeat_result(&mut self, season: Option<&crate::menu_shared::Season>) {
        // A single-race repeat represents an independent race. Saved rounds replace their outcome.
        if let Some((season, round)) = season.and_then(|s| s.result_round())
            && let Some(writer) = &self.result_history.writer
            && let Err(e) = writer.invalidate_round(season, round)
        {
            self.result_database_error = Some(format!("Results not saved: {e:#}"));
        }
    }

    pub(super) fn transfer_result_history(&mut self, old: &mut Self) {
        let writer = old.result_history.writer.take();
        self.result_history.writer = writer;
        self.log.settings.session_id = old.log.settings.session_id.clone();
        self.log.manifest["result_season"] = old.log.manifest["result_season"].clone();
        if let Some(request) = old.log.manifest.get("result_request") {
            self.log.manifest["result_request"] = request.clone();
        }
    }
}

#[cfg(all(test, feature = "graphics"))]
mod tests {
    use super::*;
    use crate::test_fixture::Fixture;

    fn simulation(f: &Fixture, mode: &str, reverse: bool) -> Simulation {
        simulation_with_recording(f, mode, reverse, "race.rrr")
    }

    fn simulation_with_recording(
        f: &Fixture,
        mode: &str,
        reverse: bool,
        recording: &str,
    ) -> Simulation {
        let roster = json!([
            {"name":"Alpha","car":"test.car","car_index":0,"controller":"human","profile_id":"driver-a"},
            {"name":"Bravo","car":"test.car","car_index":0,"controller":"ai","skill":100,"profile_id":"driver-b"},
            {"name":"Charlie","car":"test.car","car_index":0,"controller":"ai","skill":100}
        ]);
        simulation_from_roster(f, &roster, mode, reverse, recording)
    }

    fn simulation_from_roster(
        f: &Fixture,
        roster: &Value,
        mode: &str,
        reverse: bool,
        recording: &str,
    ) -> Simulation {
        fs::write(f.0.join("roster.json"), serde_json::to_vec(roster).unwrap()).unwrap();
        let (bridge,ready) = Bridge::start(&f.0,json!({"roster":f.0.join("roster.json"),"track":f.0.join("test.trk"),"palette":f.0.join("test.pal"),"no_scenery":true,"reverse_track":reverse,"laps":3})).unwrap();
        Simulation::new(bridge,ready,&f.0.join(recording),json!({"recording":"rrr","mode":mode,"points":reverserally_engine::settings::Points::default(),"lap_database_path":f.0.join("rr.sqlite"),"build_version":crate::BUILD_VERSION}),None,Some(3)).unwrap()
    }
    fn complete(sim: &mut Simulation) {
        let race = sim.race.as_mut().unwrap();
        race.racers[0].lap_ticks = vec![100, 200, 200].into();
        race.racers[0].elapsed_ticks = 500;
        // Lapped finisher, with a tied eligible fastest lap in Reverse.
        race.racers[1].lap_ticks = vec![120, 200].into();
        race.racers[1].elapsed_ticks = 520;
        race.racers[1].flagged = true;
        race.racers[2].lap_ticks = vec![50].into();
        race.racers[2].elapsed_ticks = 6500;
        race.racers[2].dnf = true;
        race.finish_order = vec![0, 1];
        race.elapsed_ticks = 6500;
        assert!(race.complete());
    }
    fn database(f: &Fixture) -> rusqlite::Connection {
        rusqlite::Connection::open(f.0.join("rr.sqlite")).unwrap()
    }

    #[test]
    fn sqlite_results_and_lap_sessions_use_authored_course_identity_after_record_updates() {
        let mut directions = Vec::new();
        for reverse in [false, true] {
            let f = Fixture::new();
            let path = f.0.join("test.trk");
            let original = fs::read(&path).unwrap();
            let main_end = reverserally_engine::assets::track::Track::decode(&original)
                .unwrap()
                .main_end;
            let mut saved = original[..main_end].to_vec();
            saved.extend(vec![17; 105 + 7 * 1344 + 132]);
            let mut updated = saved.clone();
            for offset in [0, 14, 104, 105, 1448, 9513, saved.len() - main_end - 1] {
                updated[main_end + offset] ^= 255;
            }
            let mut course_ids = Vec::new();
            let mut file_ids = Vec::new();
            for (revision, bytes) in [original, saved, updated].into_iter().enumerate() {
                fs::write(&path, &bytes).unwrap();
                let mut sim = simulation_with_recording(
                    &f,
                    "interactive",
                    reverse,
                    &format!("identity-{revision}.rrr"),
                );
                let course = sim.log.launch.track.course_sha256.clone();
                assert_eq!(sim.log.launch.metadata.source.track_sha256, course);
                let file = reverserally_engine::assets::sha256(&bytes);
                assert_eq!(sim.log.launch.metadata.source.track_file_sha256, file);
                complete(&mut sim);
                sim.publish_result();
                sim.flush_result_history();
                assert!(
                    sim.result_database_error.is_none(),
                    "{:?}",
                    sim.result_database_error
                );
                let db = database(&f);
                let stored: (String,String) = db.query_row("SELECT r.track_sha256,s.track_sha256 FROM current_results_v1 r JOIN sessions s ON s.id=r.session_id WHERE r.session_id=?1",[sim.log.settings.session_id.as_deref().unwrap()],|r|Ok((r.get(0)?,r.get(1)?))).unwrap();
                assert_eq!(stored, (course.clone(), course.clone()));
                course_ids.push(course);
                file_ids.push(file);
            }
            assert!(course_ids.iter().all(|id| *id == course_ids[0]));
            assert!(file_ids.windows(2).all(|ids| ids[0] != ids[1]));
            directions.push(course_ids[0].clone());
        }
        assert_ne!(directions[0], directions[1]);
    }

    #[test]
    fn cars_start_in_their_roster_condition_and_results_report_start_and_end_condition() {
        use reverserally_engine::physics::world::Condition;
        let f = Fixture::new();
        let worn = json!({"damage_raw":30000,"fuel_raw":40000,"tyre_condition_raw":20000});
        let roster = json!([
            {"name":"Alpha","car":"test.car","car_index":0,"controller":"human","profile_id":"driver-a"},
            {"name":"Bravo","car":"test.car","car_index":0,"controller":"ai","skill":100,"profile_id":"driver-b","start_condition":worn}
        ]);
        let mut sim = simulation_from_roster(&f, &roster, "interactive", false, "race.rrr");
        let started = |sim: &Simulation, slot: usize| {
            let c = sim.current.consumables[slot];
            json!({"damage_raw":c.damage_raw,"fuel_raw":c.fuel_raw,"tyre_condition_raw":c.tyre_condition_raw})
        };
        assert_eq!(started(&sim, 1), worn);
        assert_eq!(started(&sim, 0), json!(Condition::NEW));
        // Restart starts the car in the same condition again.
        sim.advance(20, [[0; 4]; crate::bridge::MAX_PLAYERS])
            .unwrap();
        sim.reset().unwrap();
        assert_eq!(started(&sim, 1), worn);
        sim.advance(20, [[0; 4]; crate::bridge::MAX_PLAYERS])
            .unwrap();
        sim.end_session().unwrap();
        sim.publish_result();
        let snapshot = sim.result_history.snapshot.clone().unwrap();
        crate::addon_schemas::assert_valid("result-snapshot.v1.json", &snapshot);
        let participants = snapshot["participants"].as_array().unwrap();
        assert_eq!(participants[1]["start_condition"], worn);
        assert_eq!(participants[0]["start_condition"], json!(Condition::NEW));
        for (slot, driver) in participants.iter().enumerate() {
            assert_eq!(driver["end_condition"], started(&sim, slot));
        }
    }

    #[test]
    fn ending_a_session_publishes_all_dnf_once_without_advancing_the_world() {
        let f = Fixture::new();
        let mut sim = simulation(&f, "interactive", false);
        sim.advance(20, [[0; 4]; crate::bridge::MAX_PLAYERS])
            .unwrap();
        let checkpoint = sim.bridge.checkpoint().unwrap();
        sim.end_session().unwrap();
        sim.publish_result();
        sim.flush_result_history();
        assert!(sim.result_database_error.is_none());
        assert_eq!(sim.bridge.checkpoint().unwrap(), checkpoint);
        let db = database(&f);
        let snapshot: String = db
            .query_row("SELECT snapshot_json FROM current_results_v1", [], |r| {
                r.get(0)
            })
            .unwrap();
        let snapshot: Value = serde_json::from_str(&snapshot).unwrap();
        for driver in snapshot["participants"].as_array().unwrap() {
            assert_eq!(driver["status"], "dnf");
            assert_eq!(driver["position"], Value::Null);
            assert_eq!(driver["points"], 0);
        }
        assert_eq!(
            db.query_row("SELECT COUNT(*) FROM result_events_v1", [], |r| r
                .get::<_, u32>(0))
                .unwrap(),
            1
        );
        drop(db);
        drop(sim);
        crate::replay::verify_binary(&f.0.join("race.rrr"), false).unwrap();
    }

    #[test]
    fn live_sqlite_results_match_official_classification_and_preserve_identity() {
        for reverse in [false, true] {
            let f = Fixture::new();
            let mut sim = simulation(&f, "interactive", reverse);
            let session_id = json!(sim.log.settings.session_id);
            complete(&mut sim);
            sim.publish_result();
            sim.flush_result_history();
            assert!(
                sim.result_database_error.is_none(),
                "{:?}",
                sim.result_database_error
            );
            let db = database(&f);
            let snapshot: String = db
                .query_row("SELECT snapshot_json FROM current_results_v1", [], |r| {
                    r.get(0)
                })
                .unwrap();
            let snapshot: Value = serde_json::from_str(&snapshot).unwrap();
            crate::addon_schemas::assert_valid("result-snapshot.v1.json", &snapshot);
            assert_eq!(snapshot["session_id"], session_id);
            assert_eq!(snapshot["distance"], json!({"kind":"laps","laps":3}));
            let expected = sim.race.as_ref().unwrap().classification(
                &sim.log.settings.captured_points().unwrap(),
                sim.log.settings.pole,
            );
            for (i, outcome) in expected.iter().enumerate() {
                let recorded = &snapshot["participants"][i];
                assert_eq!(recorded["name"], sim.log.launch.metadata.roster[i].label);
                assert_eq!(recorded["position"], json!(outcome.position));
                assert_eq!(recorded["status"], outcome.status);
                assert_eq!(recorded["points"], outcome.points);
                assert_eq!(recorded["best_lap_ticks"], json!(outcome.best_lap_ticks));
            }
            assert_eq!(snapshot["participants"][2]["position"], Value::Null);
            assert_eq!(snapshot["participants"][2]["profile_id"], Value::Null);
            assert_eq!(snapshot["participants"][0]["fastest_lap"], true);
            assert_eq!(snapshot["participants"][1]["fastest_lap"], reverse);
            let lap_session: String = db
                .query_row("SELECT id FROM sessions", [], |r| r.get(0))
                .unwrap();
            assert_eq!(json!(lap_session), session_id);
            // Retry and shutdown cannot create another result or timestamp.
            sim.publish_result();
            sim.flush_result_history();
            assert_eq!(
                db.query_row("SELECT COUNT(*) FROM result_events_v1", [], |r| r
                    .get::<_, u32>(0))
                    .unwrap(),
                1
            );
        }
    }

    #[test]
    fn unfinished_and_non_live_sessions_do_not_publish_and_restart_gets_new_identity() {
        for mode in ["interactive", "headless"] {
            let f = Fixture::new();
            let mut sim = simulation(&f, mode, false);
            if mode == "interactive" {
                sim.publish_result();
                sim.flush_result_history();
                assert_eq!(
                    database(&f)
                        .query_row("SELECT COUNT(*) FROM results_v1", [], |r| r
                            .get::<_, u32>(0))
                        .unwrap(),
                    0
                );
                let old = sim.log.settings.session_id.clone();
                sim.reset().unwrap();
                assert_ne!(sim.log.settings.session_id, old);
                sim.race.as_mut().unwrap().enable_qualifying();
                complete(&mut sim);
                sim.publish_result();
                sim.flush_result_history();
                assert_eq!(
                    database(&f)
                        .query_row("SELECT COUNT(*) FROM results_v1", [], |r| r
                            .get::<_, u32>(0))
                        .unwrap(),
                    0
                );
            } else {
                complete(&mut sim);
                sim.publish_result();
                assert!(sim.result_history.writer.is_none());
            }
        }
    }
}
