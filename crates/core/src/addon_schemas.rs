//! The add-on JSON schemas in `schemas/` against what the game reads and
//! writes. Tests check every output file against a strict copy that refuses
//! fields a schema does not describe, so a new field fails until its schema
//! names it; the published schemas stay open to fields later releases add.
mod validate;
use serde_json::{Value, json};
use std::path::PathBuf;
pub use validate::assert_valid;
use validate::{directory, validate};

fn stored_snapshots() -> Vec<Value> {
    let fixtures = std::path::PathBuf::from(env!("GAME_ROOT")).join("tests/fixtures");
    let mut snapshots = Vec::new();
    for entry in std::fs::read_dir(fixtures).unwrap() {
        let path = entry.unwrap().path().join("rr.sqlite");
        if !path.is_file() {
            continue;
        }
        // Immutable, so reading leaves no -shm or -wal beside the fixture.
        let connection = rusqlite::Connection::open_with_flags(
            format!("file:{}?immutable=1", path.display()),
            rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY | rusqlite::OpenFlags::SQLITE_OPEN_URI,
        )
        .unwrap();
        let mut statement = connection
            .prepare("SELECT snapshot_json FROM session_results")
            .unwrap();
        for text in statement.query_map([], |r| r.get::<_, String>(0)).unwrap() {
            snapshots.push(serde_json::from_str(&text.unwrap()).unwrap());
        }
    }
    assert!(!snapshots.is_empty(), "No stored results");
    snapshots
}

struct Scratch(PathBuf);
impl Scratch {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!(
            "rr-schemas-{}",
            reverserally_engine::profiles::new_id()
        ));
        std::fs::create_dir_all(&path).unwrap();
        Self(path)
    }
}
impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// What the game makes of a request: the checks `--race` runs before it
/// opens, then the roster checks the race runs at its start.
fn game_reads(request: &Value) -> anyhow::Result<()> {
    let scratch = Scratch::new();
    let path = scratch.0.join("race.json");
    std::fs::write(&path, serde_json::to_vec(request)?)?;
    let request = crate::race_request::Request::read(&path)?;
    let entries: Vec<reverserally_engine::assets::launch::Entry> =
        serde_json::from_value(Value::Array(request.roster))?;
    reverserally_engine::assets::launch::roster(&entries, &scratch.0, None, false, 0)?;
    Ok(())
}

fn assets() -> PathBuf {
    std::path::PathBuf::from(env!("GAME_ROOT")).join("assets")
}

/// A request that sets every field the game reads.
fn full_request() -> Value {
    use reverserally_engine::{
        lighting::LightingChoice,
        physics::{slipstream::Slipstream, start_grid::WaveTime, world::Settings},
        settings::{Game, MissedCheckpoints, Points, QualifyingSettings, RallySettings},
        weather::WeatherChoice,
    };
    let cars = assets().join("cars/RR/ReverseRally.car");
    let pack =
        reverserally_engine::assets::car::decode_pack(&std::fs::read(&cars).unwrap()).unwrap();
    let human = json!({
        "profile_id": "career-player", "car": cars, "car_index": 0,
        "name": "Alpha Driver", "short_name": "ALP", "controller": "human",
        "input_slot": 0, "bindings": ["KeyW", "KeyS", "KeyA", "KeyD"],
        "recovery_binding": "KeyT", "statistics_epoch": 0,
        "primary_color": "#ff6e1a", "secondary_color": [230, 235, 240],
        "helmet_color": "102030",
        "car_style": {"hd_model": true, "wheels": "sphere", "hd_head": false, "textures": true},
        "start_condition": {"damage_raw": 21000, "fuel_raw": 40000, "tyre_condition_raw": 52000},
        "car_tuning": {
            "air_resistance": 0.5, "downforce": 2, "power": 1.08, "top_speed": 1.02,
            "sliding": 0.9, "mass": 0.97, "balance": 1.05,
            "grip": {"oil": 1, "tarmac": 1.03, "tarmac_2": 1.03, "grass": 0.98, "mud": 0.98,
                "gravel": 1.01, "gravel_2": 1.01, "sand": 0.99, "sand_2": 0.99, "snow": 1.1,
                "ice": 1.1, "kerb": 1, "kerb_2": 1, "loose_gravel": 0.95},
            "slowdown": {"sand": 0.9, "grass": 1.2}
        }
    });
    let ai = json!({
        "profile_id": "career-rival-1", "car": cars, "car_name": pack[0].name,
        "controller": "ai", "skill": 200, "pace": 10, "consistency": 0, "aggression": 1
    });
    let rules = json!({
        "qualifying": QualifyingSettings { laps: 2, ..Default::default() },
        "weather": WeatherChoice::default(),
        "lighting": LightingChoice::default(),
        "use_track_time": false,
        "use_track_weather": false,
        "rolling_start": true,
        "slipstream": Slipstream::Moderate,
        "blue_flags": true,
        "missed_checkpoints": MissedCheckpoints::TimePenalty,
        "rally": RallySettings::default(),
        "extended_starting_grid": true,
        "extended_grid_wave_time": WaveTime::default(),
        "points": Points::default(),
        "consumables": Settings::default(),
        "race_setup": crate::seasons::RaceChoices::capture(&Game::default()),
    });
    let mut request = json!({
        "schema": 1,
        "request_id": "career-round-3",
        "track": assets().join("tracks/RR/kaward.trk"),
        "laps": 3,
        "reverse": true,
        "seed": 4_294_967_295u32,
        "roster": [human, ai],
    });
    request
        .as_object_mut()
        .unwrap()
        .extend(rules.as_object().unwrap().clone());
    request
}

/// `value` with the field at `pointer` replaced, added or, for `None`, removed.
fn with(value: &Value, pointer: &str, field: Option<Value>) -> Value {
    let mut value = value.clone();
    let (parent, key) = pointer.rsplit_once('/').unwrap();
    match (value.pointer_mut(parent).unwrap(), field) {
        (Value::Object(map), Some(field)) => {
            map.insert(key.into(), field);
        }
        (Value::Object(map), None) => {
            map.remove(key);
        }
        (Value::Array(items), Some(field)) => items[key.parse::<usize>().unwrap()] = field,
        (parent, _) => panic!("{pointer}: {parent}"),
    }
    value
}

#[test]
fn every_request_field_and_choice_the_game_reads_matches_the_schema() {
    use reverserally_engine::{lighting::StartTimeChoice, weather::StartingWeather};
    let full = full_request();
    let mut variants = vec![
        full.clone(),
        with(
            &full,
            "/roster/0",
            Some(json!({"profile_id": "default-01"})),
        ),
        with(&with(&full, "/laps", None), "/minutes", Some(json!(999))),
        with(&with(&full, "/laps", None), "/kilometers", Some(json!(1))),
        with(
            &with(&full, "/qualifying", None),
            "/rally/enabled",
            Some(json!(true)),
        ),
        with(&full, "/rally/start_interval", Some(json!(20))),
        with(&full, "/extended_grid_wave_time", Some(json!(0.3))),
        with(&full, "/extended_grid_wave_time", Some(json!(3))),
        with(&full, "/extended_grid_wave_time", Some(json!("auto"))),
        with(
            &full,
            "/race_setup/ai_consistency_override",
            Some(json!(10)),
        ),
        with(&full, "/race_setup/ai_aggression_override", Some(json!(1))),
        with(
            &full,
            "/consumables/car_collision_damage",
            Some(json!(-32768)),
        ),
        with(&full, "/roster/1/skill", Some(json!(0))),
    ];
    for preset in StartingWeather::ALL {
        variants.push(with(&full, "/weather/preset", Some(json!(preset))));
    }
    for start in StartTimeChoice::PRESETS {
        variants.push(with(&full, "/lighting/start_time", Some(json!(start))));
    }
    for (pointer, choices) in [
        ("/weather/mode", &["fixed", "scenario", "random"][..]),
        (
            "/weather/scenario",
            &[
                "passing_rain",
                "clearing",
                "rain",
                "showers",
                "cloudy",
                "random",
            ],
        ),
        ("/weather/variability", &["low", "medium", "high"]),
        ("/slipstream", &["off", "low", "moderate", "high"]),
        ("/missed_checkpoints", &["off", "warn", "time_penalty"]),
        ("/qualifying/start", &["flying", "staggered", "solo"]),
        ("/qualifying/contact_penalty", &["off", "human_only", "on"]),
        ("/qualifying/distance", &["laps", "minutes"]),
        ("/race_setup/ai_skill_mode", &["fixed", "dynamic"]),
        ("/race_setup/ai_dynamic_baseline_mode", &["auto", "manual"]),
        (
            "/race_setup/ai_dynamic_range",
            &["none", "low", "medium", "high"],
        ),
        (
            "/race_setup/ai_challenge",
            &["relaxed", "balanced", "challenging"],
        ),
        (
            "/race_setup/ai_race_adjustment",
            &["none", "low", "medium", "high"],
        ),
        (
            "/race_setup/ai_catch_up",
            &["none", "low", "medium", "high"],
        ),
        ("/roster/0/car_style/wheels", &["off", "sphere", "cylinder"]),
    ] {
        for choice in choices {
            variants.push(with(&full, pointer, Some(json!(choice))));
        }
    }
    for request in variants {
        if let Err(error) = validate("race-request.v1.json", &request, false) {
            panic!("{error}\n{request:#}");
        }
        if request["roster"][0]["profile_id"] != "default-01" {
            // A profile's driver gets its car from the profile when it races.
            game_reads(&request).unwrap_or_else(|e| panic!("{e:#}\n{request:#}"));
        }
    }
}

#[test]
fn the_request_schema_refuses_what_the_game_refuses() {
    let full = full_request();
    let ai = full["roster"][1].clone();
    let crowd: Vec<_> = (0..25)
        .map(|i| with(&ai, "/profile_id", Some(json!(format!("rival-{i}")))))
        .collect();
    for (pointer, field) in [
        ("/surprise", Some(json!(true))),
        ("/schema", Some(json!(2))),
        ("/request_id", Some(json!("bad id"))),
        ("/request_id", Some(json!("a".repeat(81)))),
        ("/minutes", Some(json!(5))),
        ("/laps", None),
        ("/laps", Some(json!(0))),
        ("/laps", Some(json!(1000))),
        ("/seed", Some(json!(-1))),
        ("/roster", Some(json!([]))),
        ("/roster", Some(json!(crowd))),
        ("/roster/0/grid_slot", Some(json!(0))),
        ("/roster/0/profile_id", None),
        ("/roster/0/surprise", Some(json!(true))),
        ("/roster/0/name", Some(json!(""))),
        ("/roster/0/name", Some(json!("n".repeat(41)))),
        ("/roster/0/short_name", Some(json!("AB"))),
        ("/roster/0/short_name", Some(json!("A B"))),
        ("/roster/0/input_slot", Some(json!(24))),
        (
            "/roster/0/bindings",
            Some(json!(["KeyW", "KeyW", "KeyA", "KeyD"])),
        ),
        ("/roster/0/car_name", Some(json!("Formula"))),
        ("/roster/0/primary_color", Some(json!("#12345"))),
        ("/roster/0/helmet_color", Some(json!([256, 0, 0]))),
        ("/roster/0/car_style/wheels", Some(json!("square"))),
        ("/roster/0/start_condition/damage_raw", Some(json!(65208))),
        ("/roster/0/start_condition/fuel_raw", Some(json!(0))),
        ("/roster/0/car_tuning/power", Some(json!(2.01))),
        ("/roster/0/car_tuning/mass", Some(json!(0.49))),
        ("/roster/0/car_tuning/ai_value", Some(json!(1))),
        ("/roster/0/car_tuning/grip/asphalt", Some(json!(1))),
        ("/roster/0/car_tuning/slowdown/sand", Some(json!("1"))),
        ("/roster/0/controller", Some(json!("robot"))),
        ("/roster/1/skill", Some(json!(201))),
        ("/roster/1/pace", Some(json!(0))),
        ("/roster/1/consistency", Some(json!(11))),
        ("/roster/1/aggression", Some(json!(0))),
        ("/qualifying/laps", Some(json!(1000))),
        ("/qualifying/start", Some(json!("rolling"))),
        ("/weather/preset", Some(json!("sunny"))),
        ("/weather/cycle_minutes", Some(json!(61))),
        ("/weather/rain_chance", Some(json!(101))),
        ("/lighting/start_time", Some(json!(1440))),
        ("/lighting/start_time", Some(json!("dusk"))),
        ("/lighting/cycle_minutes", Some(json!(61))),
        ("/slipstream", Some(json!("extreme"))),
        ("/rally/start_interval", Some(json!(2.5))),
        ("/rally/start_interval", Some(json!(21))),
        ("/extended_grid_wave_time", Some(json!(0.25))),
        ("/extended_grid_wave_time", Some(json!(3.1))),
        ("/extended_grid_wave_time", Some(json!("Auto"))),
        ("/points/positions/0", Some(json!(101))),
        ("/points/pole", Some(json!(101))),
        ("/consumables/fuel_mass", Some(json!(201))),
        ("/consumables/terminal_damage", None),
        ("/race_setup/ai_dynamic_baseline", Some(json!(201))),
        ("/race_setup/ai_aggression_override", Some(json!(0))),
        ("/race_setup/ai_skill_randomisation", Some(json!(21))),
    ] {
        let request = with(&full, pointer, field);
        assert!(
            validate("race-request.v1.json", &request, false).is_err(),
            "The schema accepts {pointer}"
        );
        assert!(game_reads(&request).is_err(), "The game reads {pointer}");
    }
    let rally = with(&full, "/rally/enabled", Some(json!(true)));
    let timed = with(&with(&rally, "/laps", None), "/minutes", Some(json!(5)));
    assert!(validate("race-request.v1.json", &timed, false).is_err());
    assert!(game_reads(&timed).is_err());
}

#[test]
fn stored_results_and_the_files_mirroring_them_match_their_schemas() {
    use reverserally_engine::lap_database::results::{FILES_DIRECTORY, Writer};
    for snapshot in stored_snapshots() {
        assert_valid("result-snapshot.v1.json", &snapshot);
        let scratch = Scratch::new();
        let writer = Writer::open(&scratch.0.join("rr.sqlite")).unwrap();
        writer.publish(snapshot.clone()).unwrap();
        writer.flush().unwrap();
        let season = &snapshot["season"];
        writer
            .invalidate_round(
                season["id"].as_str().unwrap().into(),
                season["round_number"].as_u64().unwrap() as usize,
            )
            .unwrap();
        writer.flush().unwrap();
        drop(writer);
        let id = snapshot["result_id"].as_str().unwrap();
        let read = |name: String| -> Value {
            let path = scratch.0.join(FILES_DIRECTORY).join(name);
            serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap()
        };
        assert_valid("result-snapshot.v1.json", &read(format!("{id}.json")));
        assert_valid(
            "result-invalidated.v1.json",
            &read(format!("{id}.invalidated.json")),
        );
        for (result, error) in [
            (Some(&snapshot), None),
            (None, None),
            (None, Some("Missing car")),
        ] {
            let (_, file) = crate::race_request::outcome("career-round-3", result, error);
            assert_valid("race-result.v1.json", &file);
        }
    }
}

#[test]
fn output_schemas_accept_fields_a_later_release_adds_and_tests_refuse_them() {
    let snapshot = with(
        &stored_snapshots()[0],
        "/participants/0/later",
        Some(json!(true)),
    );
    assert!(validate("result-snapshot.v1.json", &snapshot, false).is_ok());
    assert!(validate("result-snapshot.v1.json", &snapshot, true).is_err());
    let (_, file) = crate::race_request::outcome("career-round-3", Some(&snapshot), None);
    assert!(validate("race-result.v1.json", &file, false).is_ok());
    assert!(validate("race-result.v1.json", &file, true).is_err());
    let (_, mismatched) = crate::race_request::outcome("career-round-3", None, None);
    let mismatched = with(&mismatched, "/status", Some(json!("completed")));
    assert!(validate("race-result.v1.json", &mismatched, false).is_err());
}

/// The fields a type with `deny_unknown_fields` reads, from the error its
/// deserializer gives for an unknown one.
fn fields<T: serde::de::DeserializeOwned>() -> std::collections::BTreeSet<String> {
    let error = serde_json::from_value::<T>(json!({"__unknown": 0}))
        .err()
        .unwrap()
        .to_string();
    let (_, expected) = error.split_once("expected").unwrap();
    expected
        .split('`')
        .skip(1)
        .step_by(2)
        .map(str::to_owned)
        .collect()
}

#[test]
fn the_request_schema_names_every_field_the_game_reads() {
    use reverserally_engine::{
        assets::{
            car_tuning::{Surfaces, Tuning},
            launch::Entry,
        },
        lighting::LightingChoice,
        physics::world::{Condition, Settings},
        settings::{CarStyle, Points, QualifyingSettings, RallySettings},
        weather::WeatherChoice,
    };
    let schema: Value =
        serde_json::from_slice(&std::fs::read(directory().join("race-request.v1.json")).unwrap())
            .unwrap();
    let mut driver = fields::<Entry>();
    // The roster order is the grid, so a request refuses `grid_slot`.
    assert!(driver.remove("grid_slot"));
    for (pointer, read) in [
        ("", fields::<crate::race_request::Request>()),
        ("/$defs/driver", driver),
        ("/$defs/car_style", fields::<CarStyle>()),
        ("/$defs/condition", fields::<Condition>()),
        ("/$defs/car_tuning", fields::<Tuning>()),
        ("/$defs/surfaces", fields::<Surfaces>()),
        ("/$defs/qualifying", fields::<QualifyingSettings>()),
        ("/$defs/weather", fields::<WeatherChoice>()),
        ("/$defs/lighting", fields::<LightingChoice>()),
        ("/$defs/rally", fields::<RallySettings>()),
        ("/$defs/points", fields::<Points>()),
        ("/$defs/consumables", fields::<Settings>()),
        ("/$defs/race_setup", fields::<crate::seasons::RaceChoices>()),
    ] {
        let named: std::collections::BTreeSet<_> = schema.pointer(pointer).unwrap()["properties"]
            .as_object()
            .unwrap()
            .keys()
            .cloned()
            .collect();
        assert!(read.len() > 1, "{pointer}: {read:?}");
        assert_eq!(named, read, "{pointer}");
    }
}
