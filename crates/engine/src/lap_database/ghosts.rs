//! Best-lap selection runs on the database worker, never in a rendered frame.
use super::*;
use crate::assets::visual::Mesh;
use rusqlite::{OptionalExtension, params};
use std::{collections::HashMap, sync::Arc};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Target {
    pub profile: Option<String>,
    pub car: String,
    pub standing: bool,
    pub partial: bool,
    pub start: u64,
}
pub struct GhostLap {
    pub id: i64,
    /// The SHA-256 of the car record that drove the lap.
    pub car: String,
    pub duration: u64,
    pub standing: bool,
    pub path: crate::ghost::Trajectory,
    /// The SD mesh lap history kept of the lap's car, whatever its pack holds
    /// now; a generic ghost draws laps without one.
    pub mesh: Option<Arc<Mesh>>,
}
#[derive(Default)]
pub struct Bank {
    pub targets: Vec<Target>,
    /// Qualifying session, official record, personal, car, personal/car, personal session.
    pub laps: Vec<[Option<Arc<GhostLap>>; 6]>,
}

impl Store {
    pub(super) fn targets(&self) -> Vec<Target> {
        let context = &self.context;
        if context.mode != "hotlap" && context.mode != "qualifying" {
            return vec![];
        }
        let Some(metadata) = context.physics.metadata() else {
            return vec![];
        };
        metadata
            .roster
            .iter()
            .map(|p| Target {
                profile: p.profile_id.clone(),
                car: p.definition_sha256.clone(),
                standing: true,
                partial: context.resumed
                    || metadata.launch_options.reverse_track
                    || context.mode == "qualifying",
                start: context.lap_start,
            })
            .collect()
    }
    pub(super) fn ghosts(&self, targets: Vec<Target>, previous: &Bank) -> Result<Bank> {
        let context = &self.context;
        let mut cached: HashMap<i64, Arc<GhostLap>> = previous
            .laps
            .iter()
            .flatten()
            .flatten()
            .map(|l| (l.id, Arc::clone(l)))
            .collect();
        // Laps whose cars share a mesh share its decoded copy.
        let mut meshes: HashMap<String, Option<Arc<Mesh>>> = HashMap::new();
        let physics = context.physics.physics().to_string();
        let official_record = record_identity(context.official_record.as_ref())?;
        let rules = rules_key(&context.physics)?;
        let mut laps = Vec::with_capacity(targets.len());
        for (player, target) in targets.iter().enumerate() {
            if target.partial {
                laps.push(std::array::from_fn(|_| None));
                continue;
            }
            if previous.targets.get(player) == Some(target) {
                laps.push(previous.laps[player].clone());
                continue;
            }
            let mut selected = std::array::from_fn(|_| None);
            for (kind, slot) in selected.iter_mut().enumerate() {
                if matches!(kind, 2 | 4 | 5) && target.profile.is_none() {
                    continue;
                }
                if kind == 0 && context.mode != "qualifying" {
                    continue;
                }
                let id: Option<i64> = if kind == 1
                    && context.track_format.as_deref() == Some("gr2-track-v8")
                {
                    self.gr2_record_ghost(target)?
                } else {
                    self.connection.query_row(
                    "SELECT l.id FROM lap_ghosts g JOIN laps l ON l.id=g.lap_id
                    JOIN sessions s ON s.id=l.session_id
                    LEFT JOIN record_ghosts r ON r.lap_id=l.id
                    WHERE s.track_sha256=?1 AND (l.first_lap=?2 OR ?5 IN (0,1,5))
                    AND (s.id<>?3 OR l.end_tick<=?4)
                    AND (s.id=?3 OR s.run_source='interactive')
                    AND ((?5=1 AND r.track_sha256=?1 AND r.record_json=?9
                        AND json_extract(s.context_json,'$.physics.physics') IS ?10)
                        OR (?5<>1 AND s.rules_sha256=?6 AND
                        ((?5=0 AND s.id=?3) OR (?5=2 AND l.profile_id=?7 AND l.controller='human')
                        OR (?5=3 AND l.car_sha256=?8) OR (?5=4 AND l.profile_id=?7 AND l.car_sha256=?8 AND l.controller='human')
                        OR (?5=5 AND s.id=?3 AND l.profile_id=?7 AND l.controller='human'))))
                    ORDER BY l.lap_ticks,l.id LIMIT 1",
                    params![context.track_sha256, target.standing, self.session,
                        i64::try_from(target.start)?,kind as i64,rules, target.profile,target.car,
                        official_record,physics], |r|r.get(0)).optional()?
                };
                if let Some(id) = id {
                    let value = if let Some(lap) = cached.get(&id) {
                        Arc::clone(lap)
                    } else {
                        let (duration, blob, hash, standing, mesh_hash): (i64, Vec<u8>, String, bool, Option<String>) =
                            self.connection.query_row(
                                "SELECT l.lap_ticks,g.trajectory,l.car_sha256,l.first_lap,c.mesh_sha256 FROM laps l JOIN lap_ghosts g ON g.lap_id=l.id
                                LEFT JOIN car_meshes c ON c.car_sha256=l.car_sha256 WHERE l.id=?1",
                                [id],
                                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
                            )?;
                        let duration = u64::try_from(duration)?;
                        let mesh = match mesh_hash {
                            Some(mesh_hash) => match meshes.get(&mesh_hash) {
                                Some(mesh) => mesh.clone(),
                                None => {
                                    let mesh = self.mesh(&mesh_hash)?.map(Arc::new);
                                    meshes.insert(mesh_hash, mesh.clone());
                                    mesh
                                }
                            },
                            None => None,
                        };
                        let lap = Arc::new(GhostLap {
                            id,
                            car: hash,
                            duration,
                            standing,
                            path: crate::ghost::Trajectory::decode(&blob, duration)?,
                            mesh,
                        });
                        cached.insert(id, Arc::clone(&lap));
                        lap
                    };
                    *slot = Some(value);
                }
            }
            laps.push(selected);
        }
        Ok(Bank { targets, laps })
    }
    /// A stored mesh, if it is still there and intact; a damaged one leaves
    /// its laps to the generic shape.
    fn mesh(&self, sha256: &str) -> Result<Option<Mesh>> {
        let bytes: Option<Vec<u8>> = self
            .connection
            .query_row("SELECT mesh FROM meshes WHERE sha256=?1", [sha256], |row| {
                row.get(0)
            })
            .optional()?;
        Ok(bytes.and_then(|bytes| {
            if crate::assets::sha256(&bytes) != sha256 {
                eprintln!("Stored ghost car mesh {sha256} rejected: its bytes do not match");
                return None;
            }
            Mesh::decode(&bytes)
                .inspect_err(|error| {
                    eprintln!("Stored ghost car mesh {sha256} rejected: {error:#}")
                })
                .ok()
        }))
    }
    fn gr2_record_ghost(&self, target: &Target) -> Result<Option<i64>> {
        let Some(id) = self.gr2_record else {
            return Ok(None);
        };
        let context = &self.context;
        Ok(self.connection.query_row(
            "SELECT l.id FROM laps l JOIN sessions s ON s.id=l.session_id JOIN lap_ghosts g ON g.lap_id=l.id
             WHERE l.id=?1 AND (s.id<>?2 OR l.end_tick<=?3)
             AND json_extract(s.context_json,'$.physics.physics') IS ?4",
            params![id, self.session, i64::try_from(target.start)?, context.physics.physics().to_string()],
            |row| row.get(0)).optional()?)
    }

    pub(super) fn link_record(
        &self,
        participant: &str,
        ticks: u64,
        record: &Option<Record>,
    ) -> Result<()> {
        let track = &self.context.track_sha256;
        let tx = self.connection.unchecked_transaction()?;
        tx.execute("DELETE FROM record_ghosts WHERE track_sha256=?1", [track])?;
        tx.execute("INSERT INTO record_ghosts SELECT ?1,l.id,?2 FROM laps l JOIN lap_ghosts g ON g.lap_id=l.id WHERE l.session_id=?3 AND l.participant_id=?4 AND l.lap_ticks=?5 AND l.first_lap=0 ORDER BY l.lap_number LIMIT 1",
            params![track, record_identity(record.as_ref())?, self.session, participant, i64::try_from(ticks)?])?;
        tx.commit()?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        lap_database::test_context,
        session::{Driver, metadata::test_metadata},
        track_records::Record,
    };

    fn recorded(store: &Store, player: Driver, number: usize, start: u64, duration: u64) -> i64 {
        let mut lap = super::super::tests::lap(number, 100);
        lap.end_tick = start + duration;
        lap.start_tick = start;
        lap.start_sample_tick = start;
        // These AI drive every lap at their captured skill.
        lap.peak_skill = player.skill.filter(|_| player.is_ai());
        lap.participant = player;
        lap.trajectory = Some(crate::ghost::Trajectory(vec![
            crate::ghost::Sample {
                tick: 0,
                position: [0.; 3],
                rotation: [0., 0., 0., 1.],
            },
            crate::ghost::Sample {
                tick: duration as u32,
                position: [1.; 3],
                rotation: [0., 0., 0., 1.],
            },
        ]));
        store.insert(&lap).unwrap();
        // The lap's insert may also have kept its car's mesh.
        store
            .connection
            .query_row("SELECT max(id) FROM laps", [], |r| r.get(0))
            .unwrap()
    }

    fn driver(id: &str, ai: bool, profile: Option<&str>, car: &str) -> Driver {
        Driver {
            id: id.into(),
            controller: if ai {
                crate::session::metadata::Controller::Ai
            } else {
                crate::session::metadata::Controller::Human
            },
            profile_id: profile.map(str::to_owned),
            definition_sha256: car.into(),
            ..Default::default()
        }
    }

    /// An interactive session on "track" with this roster and direction.
    fn context(mode: &str, roster: &[Driver], reverse: bool) -> Context {
        let mut metadata = test_metadata();
        metadata.roster = roster.to_vec();
        metadata.launch_options.reverse_track = reverse;
        Context {
            track_sha256: "track".into(),
            mode: mode.into(),
            run_source: "interactive".into(),
            physics: Physics::session(&metadata),
            ..test_context()
        }
    }

    fn record(driver: &str, centiseconds: u64) -> Record {
        Record {
            driver: driver.into(),
            centiseconds,
            date: None,
            car_name: None,
            car_definition: None,
            car_mesh: None,
            colors: None,
            helmet_color: None,
        }
    }

    #[test]
    fn gr2_record_recovers_saved_laps_and_retains_the_eligible_ghost_after_closing() {
        let directory = std::env::temp_dir().join(crate::profiles::new_id());
        let path = directory.join(FILE_NAME);
        let p = Driver {
            label: "AI".into(),
            skill: Some(100),
            ..driver("a", true, None, "car-a")
        };
        let mut metadata = Context {
            track_sha256: "gr2-course".into(),
            track_format: Some("gr2-track-v8".into()),
            ..context("hotlap", std::slice::from_ref(&p), false)
        };
        let store = Store::open(&path, &metadata).unwrap();
        recorded(&store, p.clone(), 1, 0, 10); // Opening laps cannot be records.
        let official = recorded(&store, p.clone(), 2, 10, 100);
        let boosted = Driver {
            skill: Some(101),
            ..p.clone()
        };
        recorded(&store, boosted, 3, 110, 50);
        store.close().unwrap();
        drop(store);
        let records = super::super::records::read_gr2(&path, "gr2-course").unwrap();
        assert_eq!(records.slots[0].as_ref().unwrap().centiseconds, 100);
        assert!(records.slots[1].is_none());
        assert!(
            super::super::records::read_reverse(&path, "gr2-course")
                .unwrap()
                .slots[0]
                .is_none()
        );
        metadata.official_record = records.slots[0].clone();
        let store = Store::open(&path, &metadata).unwrap();
        let bank = store.ghosts(store.targets(), &Bank::default()).unwrap();
        assert_eq!(bank.laps[0][1].as_ref().unwrap().id, official);
        assert_eq!(bank.laps[0][1].as_ref().unwrap().duration, 100);
        recorded(&store, p, 2, 0, 60);
        let mut targets = store.targets();
        targets[0].start = 1000;
        let bank = store.ghosts(targets, &bank).unwrap();
        assert_eq!(bank.laps[0][1].as_ref().unwrap().id, official);
        // Another course, changed official record or incompatible physics cannot substitute a ghost.
        drop(store);
        for changed in [
            Context {
                track_sha256: "other".into(),
                ..metadata.clone()
            },
            Context {
                official_record: None,
                ..metadata.clone()
            },
        ] {
            let store = Store::open(&path, &changed).unwrap();
            assert!(
                store
                    .ghosts(store.targets(), &Bank::default())
                    .unwrap()
                    .laps[0][1]
                    .is_none()
            );
        }
        std::fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn reverse_and_qualifying_opening_laps_stay_in_history_without_best_lap_ghosts() {
        for (mode, reverse) in [
            ("hotlap", false),
            ("hotlap", true),
            ("qualifying", false),
            ("qualifying", true),
        ] {
            let full_laps_only = reverse || mode == "qualifying";
            let directory = std::env::temp_dir().join(crate::profiles::new_id());
            let p = driver("a", false, Some("profile-a"), "car-a");
            let metadata = context(mode, std::slice::from_ref(&p), reverse);
            let store = Store::open(&directory.join(FILE_NAME), &metadata).unwrap();
            let targets = store.targets();
            assert_eq!(targets[0].partial, full_laps_only);
            let opening = recorded(&store, p.clone(), 1, 0, 50);
            let full = recorded(&store, p, 2, 50, 100);
            let bank = store
                .ghosts(
                    vec![Target {
                        profile: Some("profile-a".into()),
                        car: "car-a".into(),
                        standing: false,
                        partial: false,
                        start: 150,
                    }],
                    &Bank::default(),
                )
                .unwrap();
            assert_eq!(
                bank.laps[0][5].as_ref().unwrap().id,
                if full_laps_only { full } else { opening }
            );
            let laps: u32 = store
                .connection
                .query_row("SELECT count(*) FROM laps", [], |r| r.get(0))
                .unwrap();
            let ghosts: u32 = store
                .connection
                .query_row("SELECT count(*) FROM lap_ghosts", [], |r| r.get(0))
                .unwrap();
            assert_eq!(laps, 2);
            assert_eq!(ghosts, if full_laps_only { 1 } else { 2 });
            drop(store);
            std::fs::remove_dir_all(directory).unwrap();
        }
    }
    #[test]
    fn official_record_ghost_uses_a_full_lap_when_opening_lap_has_the_same_time() {
        let directory = std::env::temp_dir().join(crate::profiles::new_id());
        let p = driver("a", false, None, "car-a");
        let metadata = context("hotlap", std::slice::from_ref(&p), false);
        let store = Store::open(&directory.join(FILE_NAME), &metadata).unwrap();
        let opening = recorded(&store, p.clone(), 1, 0, 100);
        let full = recorded(&store, p, 2, 100, 100);
        store
            .link_record("a", 100, &Some(record("A", 100)))
            .unwrap();
        let linked: i64 = store
            .connection
            .query_row("SELECT lap_id FROM record_ghosts", [], |r| r.get(0))
            .unwrap();
        assert_ne!(linked, opening);
        assert_eq!(linked, full);
        drop(store);
        std::fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn selections_respect_identity_rules_start_type_boundary_and_official_provenance() {
        let directory = std::env::temp_dir().join(crate::profiles::new_id());
        let path = directory.join(FILE_NAME);
        let a = driver("a", false, Some("profile-a"), "car-a");
        let b = driver("b", true, Some("profile-b"), "car-b");
        let mut physics = test_metadata();
        physics.roster = vec![a.clone(), b.clone()];
        physics.physics = crate::release::Version::parse("0.5.0").unwrap();
        let metadata = Context {
            physics: Physics::session(&physics),
            ..context("qualifying", &[], false)
        };
        let old = Store::open(&path, &metadata).unwrap();
        let personal = recorded(&old, a.clone(), 2, 0, 100);
        let other = recorded(&old, b.clone(), 2, 0, 80);
        recorded(&old, a.clone(), 1, 0, 50);
        let official = Some(record("B", 80));
        old.link_record("b", 80, &official).unwrap();
        old.close().unwrap();
        let next = Context {
            official_record: official.clone(),
            ..metadata.clone()
        };
        let store = Store::open(&path, &next).unwrap();
        let first = recorded(&store, a.clone(), 1, 0, 120);
        let first_bank = store
            .ghosts(
                vec![Target {
                    profile: Some("profile-a".into()),
                    car: "car-a".into(),
                    standing: false,
                    partial: false,
                    start: 120,
                }],
                &Bank::default(),
            )
            .unwrap();
        assert!(first_bank.laps[0][0].is_none());
        assert!(first_bank.laps[0][5].is_none());
        let opening_ghost: bool = store
            .connection
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM lap_ghosts WHERE lap_id=?1)",
                [first],
                |r| r.get(0),
            )
            .unwrap();
        assert!(!opening_ghost);
        let own = recorded(&store, a.clone(), 2, 0, 90);
        let session = recorded(&store, b.clone(), 2, 0, 60);
        let future = recorded(&store, a.clone(), 3, 90, 70);
        let target = Target {
            profile: Some("profile-a".into()),
            car: "car-a".into(),
            standing: false,
            partial: false,
            start: 100,
        };
        let bank = store
            .ghosts(vec![target.clone()], &Bank::default())
            .unwrap();
        let ids = bank.laps[0].each_ref().map(|l| l.as_ref().map(|l| l.id));
        assert_eq!(
            ids,
            [
                Some(session),
                Some(other),
                Some(own),
                Some(own),
                Some(own),
                Some(own)
            ]
        );
        assert!(Arc::ptr_eq(
            bank.laps[0][2].as_ref().unwrap(),
            bank.laps[0][4].as_ref().unwrap()
        ));
        let bank = store
            .ghosts(
                vec![Target {
                    start: 200,
                    ..target.clone()
                }],
                &bank,
            )
            .unwrap();
        assert_eq!(bank.laps[0][2].as_ref().unwrap().id, future);
        store
            .connection
            .execute(
                "DELETE FROM laps WHERE session_id=?1 AND end_tick>100",
                [&store.session],
            )
            .unwrap();
        let bank = store.ghosts(vec![target.clone()], &bank).unwrap();
        assert_eq!(bank.laps[0][2].as_ref().unwrap().id, own);
        physics.physics = crate::release::Version::parse("9.0.0").unwrap();
        let incompatible = Context {
            physics: Physics::session(&physics),
            official_record: Some(record("Missing", 79)),
            ..next.clone()
        };
        let different = Store::open(&path, &incompatible).unwrap();
        let bank = different.ghosts(vec![target], &Bank::default()).unwrap();
        assert!(bank.laps[0].iter().all(Option::is_none));
        assert!(
            old.connection
                .query_row(
                    "SELECT EXISTS(SELECT 1 FROM lap_ghosts WHERE lap_id=?1)",
                    [personal],
                    |r| r.get::<_, bool>(0)
                )
                .unwrap()
        );
        drop(different);
        drop(store);
        drop(old);
        std::fs::remove_dir_all(directory).unwrap();
    }

    fn rows(store: &Store, table: &str) -> i64 {
        store
            .connection
            .query_row(&format!("SELECT count(*) FROM {table}"), [], |r| r.get(0))
            .unwrap()
    }

    #[test]
    fn ghosts_draw_their_kept_mesh_whatever_the_pack_holds_and_share_it() {
        let directory = std::env::temp_dir().join(crate::profiles::new_id());
        let path = directory.join(FILE_NAME);
        let pack = concat!(env!("GAME_ROOT"), "/assets/cars/RR/ReverseRally.car");
        let cars = crate::assets::car::decode_pack(&std::fs::read(pack).unwrap()).unwrap();
        let raw = cars[1].definition.raw.to_vec();
        // Another record with the same mesh: only its name differs.
        let mut renamed = raw.clone();
        renamed[0] ^= 1;
        let other = cars[2].definition.raw.to_vec();
        let mesh = |raw: &[u8]| Mesh::from_definition(raw).unwrap();
        assert_eq!(mesh(&raw), mesh(&renamed));
        assert_ne!(mesh(&raw), mesh(&other));
        let gone = directory.join("gone.car").to_string_lossy().into_owned();
        let with = |id: &str, definition: &[u8]| Driver {
            car: gone.clone(),
            car_index: 1,
            definition: definition.to_vec(),
            ..driver(id, false, Some(id), &crate::assets::sha256(definition))
        };
        let roster = [
            with("first", &raw),
            with("renamed", &renamed),
            with("other", &other),
            // No record in hand keeps no mesh.
            driver("missing", false, Some("missing"), "missing"),
        ];
        let store = Store::open(&path, &context("hotlap", &roster, false)).unwrap();
        let ids: Vec<_> = roster
            .iter()
            .enumerate()
            .flat_map(|(i, p)| {
                [2, 3].map(|number| {
                    recorded(
                        &store,
                        p.clone(),
                        number,
                        200 * number as u64,
                        100 + i as u64,
                    )
                })
            })
            .collect();
        // Two distinct meshes for three car records, however many laps.
        assert_eq!(rows(&store, "meshes"), 2);
        assert_eq!(rows(&store, "car_meshes"), 3);
        let targets = roster
            .iter()
            .map(|p| Target {
                profile: p.profile_id.clone(),
                car: p.definition_sha256.clone(),
                standing: false,
                partial: false,
                start: 1000,
            })
            .collect();
        let bank = store.ghosts(targets, &Bank::default()).unwrap();
        // Same profile and car: every lap has a ghost whether or not its car
        // can be drawn, and none of the packs is there.
        let meshes: Vec<_> = bank
            .laps
            .iter()
            .zip(ids.chunks(2))
            .map(|(laps, ids)| {
                let lap = laps[4].as_ref().unwrap();
                assert_eq!(lap.id, ids[0]);
                lap.mesh.clone()
            })
            .collect();
        assert_eq!(meshes[0].as_deref(), Some(&mesh(&raw)));
        assert!(Arc::ptr_eq(
            meshes[0].as_ref().unwrap(),
            meshes[1].as_ref().unwrap()
        ));
        assert_eq!(meshes[2].as_deref(), Some(&mesh(&other)));
        assert!(meshes[3].is_none());
        // A damaged mesh draws the generic shape.
        store
            .connection
            .execute("UPDATE meshes SET mesh=x'00'", [])
            .unwrap();
        let damaged = store
            .ghosts(bank.targets.clone(), &Bank::default())
            .unwrap();
        assert!(
            damaged
                .laps
                .iter()
                .all(|laps| laps[4].as_ref().unwrap().mesh.is_none())
        );
        // Meshes go with the last lap of their cars, as rewind discards laps.
        store
            .connection
            .execute(
                "DELETE FROM laps WHERE participant_id IN ('first','other')",
                [],
            )
            .unwrap();
        store.close().unwrap();
        assert_eq!(rows(&store, "meshes"), 1);
        assert_eq!(rows(&store, "car_meshes"), 1);
        drop(store);
        std::fs::remove_dir_all(directory).unwrap();
    }
}
