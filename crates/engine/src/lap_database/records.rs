//! Database records for Reverse courses and read-only GR2 tracks.
use crate::track_records::{Record, Records};
use anyhow::Result;
use rusqlite::{Connection, OpenFlags};
use std::path::Path;

/// Each record's car is the mesh lap history kept of it, never a pack read.
pub fn read_reverse(path: &Path, course_sha256: &str) -> Result<Records> {
    read(path, course_sha256, true)
}

pub fn read_gr2(path: &Path, course_sha256: &str) -> Result<Records> {
    read(path, course_sha256, false)
}

fn read(path: &Path, course_sha256: &str, reverse: bool) -> Result<Records> {
    let mut records = Records {
        available: true,
        ..Default::default()
    };
    if path.try_exists()? {
        let connection = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
        connection.busy_timeout(std::time::Duration::from_secs(1))?;
        for (slot, (_, record)) in
            records
                .slots
                .iter_mut()
                .zip(entries(&connection, course_sha256, reverse)?)
        {
            *slot = Some(record);
        }
    }
    Ok(records)
}

pub(super) fn entries(
    connection: &Connection,
    course_sha256: &str,
    reverse: bool,
) -> Result<Vec<(i64, Record)>> {
    // A database no build with meshes has written to yet keeps none.
    let meshes: bool = connection.query_row(
        "SELECT EXISTS(SELECT 1 FROM sqlite_schema WHERE type='table' AND name='car_meshes')",
        [],
        |row| row.get(0),
    )?;
    let mesh = if meshes {
        "(SELECT c.mesh_sha256 FROM car_meshes c WHERE c.car_sha256=l.car_sha256),
            (SELECT m.mesh FROM car_meshes c JOIN meshes m ON m.sha256=c.mesh_sha256
             WHERE c.car_sha256=l.car_sha256)"
    } else {
        "NULL, NULL"
    };
    // An AI lap counts when no tick of it was driven above skill 100.
    let mut statement = connection.prepare(&format!(include_str!("records.sql"), mesh = mesh))?;
    let rows = statement.query_map(rusqlite::params![course_sha256, reverse], |row| {
        let ticks = unsigned(row, 0)?;
        let completed_ms = unsigned(row, 2)?;
        #[derive(serde::Deserialize)]
        struct Colors {
            primary_color: [u8; 3],
            secondary_color: [u8; 3],
            #[serde(default)]
            helmet_color: Option<[u8; 3]>,
        }
        // A roster entry without readable paint draws the car in default colours.
        let paint = row
            .get::<_, Option<String>>(4)?
            .and_then(|s| serde_json::from_str::<Colors>(&s).ok());
        let colors = paint.as_ref().map(|c| [c.primary_color, c.secondary_color]);
        let helmet_color = paint.and_then(|c| c.helmet_color);
        // Only an intact mesh draws the record car.
        let mesh = match (
            row.get::<_, Option<String>>(6)?,
            row.get::<_, Option<Vec<u8>>>(7)?,
        ) {
            (Some(hash), Some(mesh))
                if crate::assets::sha256(&mesh) == hash
                    && crate::assets::visual::Mesh::decode(&mesh).is_ok() =>
            {
                Some(mesh)
            }
            _ => None,
        };
        Ok((
            row.get::<_, i64>(5)?,
            Record {
                centiseconds: ticks,
                driver: row.get(1)?,
                date: Some(crate::track_records::date(completed_ms / 1000)),
                car_name: Some(row.get(3)?),
                car_definition: None,
                car_mesh: mesh,
                colors,
                helmet_color,
            },
        ))
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

fn unsigned(row: &rusqlite::Row<'_>, index: usize) -> rusqlite::Result<u64> {
    let value: i64 = row.get(index)?;
    u64::try_from(value).map_err(|_| rusqlite::Error::IntegralValueOutOfRange(index, value))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lap_database::{Context, FILE_NAME, Physics, Store, test_context, tests::lap};
    use crate::session::{Driver, metadata::Controller};

    /// A session on this course with this direction rule, or none at all.
    fn session(
        track: &str,
        mode: &str,
        run_source: &str,
        resumed: bool,
        reverse: Option<bool>,
        roster: &[Driver],
    ) -> Context {
        let physics = match reverse {
            Some(reverse) => {
                let mut metadata = crate::session::metadata::test_metadata();
                metadata.launch_options.reverse_track = reverse;
                metadata.roster = roster.to_vec();
                Physics::session(&metadata)
            }
            None => Physics::Probe {
                physics: crate::release::stamp(crate::session::PHYSICS),
            },
        };
        Context {
            track_sha256: track.into(),
            mode: mode.into(),
            run_source: run_source.into(),
            resumed,
            physics,
            ..test_context()
        }
    }

    /// An interactive reverse race on the "reverse" course.
    fn reverse_race() -> Context {
        session("reverse", "race", "interactive", false, Some(true), &[])
    }

    fn driver(id: &str, label: &str, controller: Controller, skill: Option<u8>) -> Driver {
        Driver {
            id: id.into(),
            label: label.into(),
            controller,
            skill,
            ..Default::default()
        }
    }

    #[test]
    fn faster_wet_laps_replace_dry_records_and_keep_their_measurements() {
        let directory = std::env::temp_dir().join(crate::profiles::new_id());
        let path = directory.join(FILE_NAME);
        let store = Store::open(&path, &reverse_race()).unwrap();
        let mut dry = lap(2, 1000);
        dry.participant = driver("driver", "Dry", Controller::Human, None);
        store.insert(&dry).unwrap();
        let mut wet = dry.clone();
        wet.number = 3;
        wet.start_tick = 990;
        wet.participant.label = "Wet".into();
        wet.weather = crate::weather::LapWeather::new(crate::weather::Sample {
            rain: 0.5,
            wetness: 0.7,
            ..Default::default()
        });
        store.insert(&wet).unwrap();
        assert_eq!(
            read_reverse(&path, "reverse").unwrap().slots[0]
                .as_ref()
                .unwrap()
                .driver,
            "Wet"
        );
        let saved: String = store
            .connection
            .query_row("SELECT weather_json FROM laps WHERE wet=1", [], |r| {
                r.get(0)
            })
            .unwrap();
        assert_eq!(
            serde_json::from_str::<crate::weather::LapWeather>(&saved).unwrap(),
            wet.weather
        );
        drop(store);
        std::fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn reverse_records_require_both_direction_and_course_and_keep_seven_full_race_laps() {
        let directory = std::env::temp_dir().join(crate::profiles::new_id());
        let path = directory.join(FILE_NAME);
        assert!(read_reverse(&path, "reverse").unwrap().slots[0].is_none());
        assert!(!directory.exists());
        let pack = concat!(env!("GAME_ROOT"), "/assets/cars/RR/ReverseRally.car");
        let (index, car) = crate::assets::car::decode_pack(&std::fs::read(pack).unwrap())
            .unwrap()
            .into_iter()
            .enumerate()
            .find(|(_, car)| car.name.trim() == "Marshal")
            .unwrap();
        let player = Driver {
            car_name: "Marshal".into(),
            car: pack.into(),
            car_index: index,
            definition: car.definition.raw.to_vec(),
            definition_sha256: crate::assets::sha256(&car.definition.raw),
            primary_color: Some([10, 20, 30]),
            secondary_color: Some([40, 50, 60]),
            helmet_color: Some([70, 80, 90]),
            ..driver("driver", "Reverse driver", Controller::Human, None)
        };
        for (hash, reverse, mode, source, resumed) in [
            ("reverse", Some(true), "race", "interactive", false),
            ("reverse", Some(false), "race", "interactive", false),
            ("reverse", None, "race", "interactive", false),
            ("forward", Some(true), "race", "interactive", false),
            ("reverse", Some(true), "qualifying", "interactive", false),
            ("reverse", Some(true), "hotlap", "interactive", false),
            ("reverse", Some(true), "practice", "interactive", false),
            ("reverse", Some(true), "race", "headless", false),
            ("reverse", Some(true), "race", "interactive", true),
        ] {
            let store = Store::open(
                &path,
                &session(
                    hash,
                    mode,
                    source,
                    resumed,
                    reverse,
                    std::slice::from_ref(&player),
                ),
            )
            .unwrap();
            for number in 1..=11 {
                let eligible = hash == "reverse"
                    && reverse == Some(true)
                    && matches!(mode, "race" | "hotlap" | "qualifying")
                    && source == "interactive"
                    && !resumed;
                let ticks = if eligible {
                    70000 - number as u64 * 10
                } else {
                    1
                };
                let mut entry = lap(number, 1000 + ticks);
                entry.start_tick = 1000;
                entry.start_sample_tick = 1000;
                entry.participant = player.clone();
                entry.partial = number == 11;
                store.insert(&entry).unwrap();
            }
        }
        let records = read_reverse(&path, "reverse").unwrap();
        assert!(records.available);
        assert_eq!(
            records
                .slots
                .iter()
                .map(|r| r.as_ref().unwrap().centiseconds)
                .collect::<Vec<_>>(),
            [69900, 69900, 69900, 69910, 69910, 69910, 69920]
        );
        let best = records.best().unwrap();
        assert_eq!(best.driver, "Reverse driver");
        assert_eq!(best.car_name.as_deref(), Some("Marshal"));
        // The car is the mesh lap history kept, the colours from the roster.
        assert_eq!(best.car_definition, None);
        assert_eq!(
            best.car_mesh,
            Some(
                crate::assets::visual::Mesh::from_definition(&car.definition.raw)
                    .unwrap()
                    .encode()
            )
        );
        assert_eq!(best.colors, Some([[10, 20, 30], [40, 50, 60]]));
        assert_eq!(best.helmet_color, Some([70, 80, 90]));
        assert_eq!(best.date.as_ref().unwrap().len(), 10);
        assert!(read_reverse(&path, "other").unwrap().slots[0].is_none());
        // A record whose car kept no mesh keeps its time without one.
        let changed = Driver {
            id: "changed".into(),
            definition_sha256: "another record".into(),
            ..player.clone()
        };
        let store = Store::open(&path, &reverse_race()).unwrap();
        let mut entry = lap(2, 1100);
        entry.participant = changed;
        store.insert(&entry).unwrap();
        let records = read_reverse(&path, "reverse").unwrap();
        assert_eq!(records.slots[0].as_ref().unwrap().centiseconds, 100);
        assert_eq!(records.slots[0].as_ref().unwrap().car_mesh, None);
        assert!(records.slots[1].as_ref().unwrap().car_mesh.is_some());
        drop(store);
        std::fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn reverse_records_exclude_boosted_ai_before_selecting_seven_and_keep_lap_history() {
        let directory = std::env::temp_dir().join(crate::profiles::new_id());
        let path = directory.join(FILE_NAME);
        let store = Store::open(&path, &reverse_race()).unwrap();
        for (id, controller, skill, ticks) in [
            ("boosted", Controller::Ai, 101, 1),
            ("boundary", Controller::Ai, 100, 200),
            ("ordinary", Controller::Ai, 99, 300),
            ("human", Controller::Human, 200, 100),
        ] {
            for number in 2..=9 {
                let mut entry = lap(number, 1000 + ticks + number as u64);
                entry.start_tick = 1000;
                entry.participant = driver(id, id, controller, Some(skill));
                entry.peak_skill = (controller == Controller::Ai).then_some(skill);
                store.insert(&entry).unwrap();
            }
        }
        let records = read_reverse(&path, "reverse").unwrap();
        assert!(
            records
                .slots
                .iter()
                .all(|r| r.as_ref().unwrap().driver == "human")
        );
        store
            .connection
            .execute("DELETE FROM laps WHERE participant_id='human'", [])
            .unwrap();
        let records = read_reverse(&path, "reverse").unwrap();
        assert!(
            records
                .slots
                .iter()
                .all(|r| r.as_ref().unwrap().driver == "boundary")
        );
        assert_eq!(
            store
                .connection
                .query_row(
                    "SELECT count(*) FROM laps WHERE controller='ai' AND ai_skill=101",
                    [],
                    |r| r.get::<_, i64>(0)
                )
                .unwrap(),
            8
        );
        drop(store);
        std::fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn ai_laps_count_by_the_skill_driven_on_each_lap() {
        let directory = std::env::temp_dir().join(crate::profiles::new_id());
        let path = directory.join(FILE_NAME);
        let store = Store::open(&path, &reverse_race()).unwrap();
        // (driver, captured skill, peak, ticks): fastest first.
        for (number, (id, skill, peak, ticks)) in [
            ("raised", 98, Some(101), 100),
            ("unobserved", 98, None, 200),
            ("lowered", 101, Some(100), 300),
            ("steady", 98, Some(98), 400),
        ]
        .into_iter()
        .enumerate()
        {
            let mut entry = lap(number + 2, 1000 + ticks);
            entry.start_tick = 1000;
            entry.participant = driver(id, id, Controller::Ai, Some(skill));
            entry.peak_skill = peak;
            store.insert(&entry).unwrap();
        }
        let records = read_reverse(&path, "reverse").unwrap();
        let drivers: Vec<_> = records
            .slots
            .iter()
            .flatten()
            .map(|r| r.driver.as_str())
            .collect();
        assert_eq!(drivers, ["lowered", "steady"]);
        let mut invalid = lap(9, 2000);
        invalid.peak_skill = Some(201);
        assert!(store.insert(&invalid).is_err());
        drop(store);
        std::fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn invalid_database_is_reported_without_rewriting_it() {
        let path = std::env::temp_dir().join(crate::profiles::new_id());
        std::fs::write(&path, b"invalid sqlite").unwrap();
        assert!(read_reverse(&path, "reverse").is_err());
        assert_eq!(std::fs::read(&path).unwrap(), b"invalid sqlite");
        std::fs::remove_file(path).unwrap();
    }
}
