use super::*;
use crate::test_fixture::Fixture;
#[cfg(test)]
use reverserally_engine::assets::track::Track;

/// A started bridge, empty run metadata and its launch.
#[cfg(test)]
fn start(fixture: &Fixture, path: &Path) -> (Bridge, Value, reverserally_engine::session::Launch) {
    let (bridge, launch) = Bridge::start(
        &fixture.0,
        json!({
            "roster":fixture.0.join("roster.json"), "track":path,
            "palette":fixture.0.join("test.pal"), "no_scenery":true
        }),
    )
    .unwrap();
    (bridge, json!({}), launch)
}

#[test]
fn unchanged_gr1_source_reuses_admitted_records_but_updates_and_invalid_sources_are_checked() {
    let fixture = Fixture::new();
    let path = fixture.0.join("test.trk");
    let original = fs::read(&path).unwrap();
    let admitted = Track::decode(&original).unwrap();
    let (bridge, mut metadata, mut launch) = start(&fixture, &path);
    let hash = admitted.course_sha256();
    let before = bridge.world().unwrap().fields();
    assert_eq!(
        bridge.unchanged_track_records(&original, &hash).unwrap(),
        Some(admitted.records())
    );
    // A cached result comes from the admitted native asset, not mutable metadata.
    launch.track.records = crate::preview::test_records(true, Some(1));
    load_track_record(&mut metadata, None, &mut launch, &bridge);
    assert_eq!(launch.track.records, admitted.records());
    assert!(metadata["track_record_error"].is_null());
    let mut different_course = original.clone();
    different_course[9] = 1; // Valid GR1 water-level change, inside the course hash.
    assert!(Track::decode(&different_course).is_ok());
    fs::write(&path, different_course).unwrap();
    load_track_record(&mut metadata, None, &mut launch, &bridge);
    assert!(
        metadata["track_record_error"]
            .as_str()
            .unwrap()
            .contains("course changed")
    );
    fs::write(&path, &original).unwrap();

    let mut updated = original.clone();
    let end = admitted.main_end;
    updated.resize(updated.len().max(end + 9625), 0);
    updated[end..end + 2].copy_from_slice(&321u16.to_le_bytes());
    updated[end + 14..end + 27].fill(0);
    updated[end + 14..end + 20].copy_from_slice(b"Driver");
    assert!(
        bridge
            .unchanged_track_records(&updated, &hash)
            .unwrap()
            .is_none()
    );
    fs::write(&path, &updated).unwrap();
    load_track_record(&mut metadata, None, &mut launch, &bridge);
    assert!(metadata["track_record_error"].is_null());
    assert_eq!(launch.track.records.best().unwrap().centiseconds, 321);

    fs::write(&path, &original).unwrap();
    launch.track.course_sha256 = "wrong course".into();
    load_track_record(&mut metadata, None, &mut launch, &bridge);
    assert!(
        metadata["track_record_error"]
            .as_str()
            .unwrap()
            .contains("course changed")
    );
    launch.track.course_sha256 = hash.clone();
    load_track_record(&mut metadata, None, &mut launch, &bridge);
    assert!(metadata["track_record_error"].is_null());
    fs::write(&path, b"truncated track").unwrap();
    load_track_record(&mut metadata, None, &mut launch, &bridge);
    assert!(metadata["track_record_error"].is_string());
    fs::remove_file(&path).unwrap();
    load_track_record(&mut metadata, None, &mut launch, &bridge);
    assert!(metadata["track_record_error"].is_string());
    assert!(!launch.track.records.available);
    assert_eq!(bridge.world().unwrap().fields(), before);
}

#[test]
fn unchanged_gr2_source_skips_decoding_without_inventing_embedded_records() {
    let fixture = Fixture::new();
    let path = fixture.0.join("moderna.track");
    fs::copy(
        std::path::PathBuf::from(env!("GAME_ROOT")).join("assets/tracks/RR/Aragon.track"),
        &path,
    )
    .unwrap();
    let bytes = fs::read(&path).unwrap();
    let (bridge, mut metadata, mut launch) = start(&fixture, &path);
    let hash = launch.track.course_sha256.clone();
    let cached = bridge
        .unchanged_track_records(&bytes, &hash)
        .unwrap()
        .unwrap();
    assert!(!cached.available);
    assert!(cached.slots.iter().all(Option::is_none));
    let database = fixture.0.join("rr.sqlite");
    load_track_record(&mut metadata, Some(&database), &mut launch, &bridge);
    assert!(launch.track.records.available);
    assert_eq!(launch.track.records.slots, cached.slots);
    assert!(metadata["track_record_error"].is_null());
    // Extra bytes invalidate the shortcut and must reach the strict GR2 parser.
    let mut changed = bytes;
    changed.push(0);
    assert!(
        bridge
            .unchanged_track_records(&changed, &hash)
            .unwrap()
            .is_none()
    );
    fs::write(&path, changed).unwrap();
    load_track_record(&mut metadata, Some(&database), &mut launch, &bridge);
    assert!(!launch.track.records.available);
    assert!(
        metadata["track_record_error"]
            .as_str()
            .unwrap()
            .contains("Trailing GR2 data")
    );
    fs::remove_file(&path).unwrap();
    load_track_record(&mut metadata, Some(&database), &mut launch, &bridge);
    assert!(metadata["track_record_error"].is_string());
}

pub fn ohkyt_with_record() -> (Fixture, Simulation) {
    ohkyt_with_lap(|_, _| {})
}

/// The Ohkyt fixture with one stored record lap, which `adjust` can change
/// from the first session before it is stored.
pub fn ohkyt_with_lap(
    adjust: impl FnOnce(&mut reverserally_engine::lap_database::Lap, &Simulation),
) -> (Fixture, Simulation) {
    use reverserally_engine::lap_database::{Context, Lap, Physics, Snapshot, Writer};
    let fixture = Fixture::new();
    let source = fixture.0.join("Ohkyt.track");
    fs::copy(
        std::path::PathBuf::from(env!("GAME_ROOT")).join("assets/tracks/RR/Aragon.track"),
        &source,
    )
    .unwrap();
    let database = fixture.0.join("rr.sqlite");
    let create = |name: &str| {
        let (bridge,ready) = Bridge::start(&fixture.0,json!({"roster":fixture.0.join("roster.json"),"track":source,"palette":fixture.0.join("test.pal"),"no_scenery":true,"hotlap":true})).unwrap();
        Simulation::new(bridge,ready,&fixture.0.join(name),json!({"points":reverserally_engine::settings::Points::default(),"recording":"off","mode":"interactive","lap_database_path":database}),None,None).unwrap()
    };
    let first = create("first");
    let launch = first.log.launch.clone();
    assert!(launch.track.records.best().is_none());
    let mut player = launch.metadata.roster[0].clone();
    player.controller = reverserally_engine::session::metadata::Controller::Human;
    let mut physics = launch.metadata.clone();
    physics.roster[0] = player.clone();
    // Seed the same stored history an earlier build left behind, without new metadata fields.
    let writer = Writer::open(
        &database,
        Context {
            session_id: None,
            track_sha256: launch.track.course_sha256.clone(),
            track_name: String::new(),
            mode: "hotlap".into(),
            track_format: None,
            run_source: "interactive".into(),
            resumed: false,
            game_version: None,
            physics: Physics::session(&physics),
            official_record: None,
            lap_start: 0,
            resumed_from: None,
            tick_hz: None,
            traffic: None,
            probe: None,
        },
    )
    .unwrap();
    let mut lap = Lap {
        effective_skill: None,
        peak_skill: None,
        participant: player,
        number: 2,
        start_tick: 100,
        end_tick: 1635,
        start_sample_tick: 100,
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
        excursion_ticks: Some(0),
        weather: Default::default(),
        sectors: Vec::new(),
        trajectory: Some(reverserally_engine::ghost::Trajectory(vec![
            reverserally_engine::ghost::Sample {
                tick: 0,
                position: [0.; 3],
                rotation: [0., 0., 0., 1.],
            },
            reverserally_engine::ghost::Sample {
                tick: 1535,
                position: [1.; 3],
                rotation: [0., 0., 0., 1.],
            },
        ])),
    };
    adjust(&mut lap, &first);
    drop(first);
    writer.record(lap).unwrap();
    writer.flush().unwrap();
    drop(writer);
    let next = create("next");
    (fixture, next)
}

#[test]
fn ohkyt_records_and_ghosts_reopen_from_lap_history_without_changing_the_track_or_world() {
    let (fixture, mut next) = ohkyt_with_record();
    let source = fixture.0.join("Ohkyt.track");
    let original = fs::read(&source).unwrap();
    assert!(next.log.manifest["track_record_error"].is_null());
    assert_eq!(
        next.log.launch.track.records.best().unwrap().centiseconds,
        1535
    );
    let ghosts = next.ghost_view(0, 0.).unwrap().0;
    let ghost = ghosts.laps[0][1].as_ref().unwrap();
    assert_eq!(ghost.duration, 1535);
    // The ghost draws the mesh lap history kept of the lap's car.
    assert!(ghost.mesh.is_some());
    let checkpoint = next.bridge.checkpoint().unwrap();
    next.finish("interrupted", None).unwrap();
    assert_eq!(next.bridge.checkpoint().unwrap(), checkpoint);
    next.reset().unwrap();
    assert_eq!(
        next.log.launch.track.records.best().unwrap().centiseconds,
        1535
    );
    assert_eq!(fs::read(source).unwrap(), original);
}

#[test]
fn hotlap_applies_the_time_penalty_rule_to_its_lap_observers() {
    let fixture = Fixture::new();
    let source = fixture.0.join("test.trk");
    for (rule, penalises) in [("warn", false), ("time_penalty", true)] {
        let (bridge, ready) = Bridge::start(
            &fixture.0,
            json!({"roster":fixture.0.join("roster.json"),"track":source,
                "palette":fixture.0.join("test.pal"),"no_scenery":true,"hotlap":true,
                "missed_checkpoints":rule}),
        )
        .unwrap();
        let sim = Simulation::new(
            bridge,
            ready,
            &fixture.0.join(rule),
            json!({"points":reverserally_engine::settings::Points::default(),
                "recording":"off","mode":"interactive"}),
            None,
            None,
        )
        .unwrap();
        assert!(sim.race.is_none());
        assert!(!sim.lap_observers().is_empty());
        assert!(
            sim.lap_observers()
                .iter()
                .all(|r| r.penalises() == penalises)
        );
    }
}
