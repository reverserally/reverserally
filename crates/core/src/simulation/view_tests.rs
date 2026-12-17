//! End-to-end coverage of the ordinary recorder, separate from full-world trace fixtures.
use super::*;
use crate::test_fixture::Fixture;

fn simulation(f: &Fixture, name: &str, diagnostic: bool) -> Simulation {
    let (bridge, ready) = Bridge::start(
        &f.0,
        json!({"roster":f.0.join("roster.json"),
        "track":f.0.join("test.trk"),"palette":f.0.join("test.pal"),"no_scenery":true,"laps":3}),
    )
    .unwrap();
    Simulation::new(
        bridge,
        ready,
        &f.0.join(name),
        json!({"recording":"rrr","diagnostic_replay":diagnostic,
        "points":reverserally_engine::settings::Points::default(),"mode":"headless"}),
        None,
        Some(3),
    )
    .unwrap()
}

#[test]
fn observation_replay_keeps_every_tick_and_is_smaller_than_the_matching_world_trace() {
    let f = Fixture::new();
    let mut compact = simulation(&f, "compact.rrr", false);
    // Reuse the captured world, including independent AI-skill/weather seeds.
    let session = reverserally_engine::session::Session::from_checkpoint(
        compact.bridge.checkpoint().unwrap(),
        &json!({}),
    )
    .unwrap();
    let (bridge, ready) = Bridge::from_session(session, json!({})).unwrap();
    let mut trace=Simulation::new(bridge,ready,&f.0.join("trace.rrr"),
        json!({"recording":"rrr","diagnostic_replay":true,"points":reverserally_engine::settings::Points::default(),"mode":"headless"}),None,Some(3)).unwrap();
    assert!(compact.recording_schema.as_ref().unwrap().is_view());
    let mut expected = vec![compact.current];
    for tick in 0..650 {
        let input = if tick % 9 == 0 {
            [[1, 0, 1, 0]; crate::bridge::MAX_PLAYERS]
        } else {
            [[1, 0, 0, 0]; crate::bridge::MAX_PLAYERS]
        };
        compact.advance(1, input).unwrap();
        trace.advance(1, input).unwrap();
        assert_eq!(compact.current, trace.current, "{tick}");
        assert_eq!(
            crate::race::recording::capture(&compact.race).unwrap(),
            crate::race::recording::capture(&trace.race).unwrap(),
            "{tick}"
        );
        expected.push(compact.current);
    }
    reverserally_engine::assert_same_fields!(
        compact.bridge.world().unwrap(),
        trace.bridge.world().unwrap()
    );
    compact.finish("completed", None).unwrap();
    trace.finish("completed", None).unwrap();
    assert!(
        compact.recording_error.is_none(),
        "{:?}",
        compact.recording_error
    );
    let path = f.0.join("compact.rrr");
    let mut reader = Reader::open_verified(&path).unwrap();
    assert!(reader.header["checkpoint"].is_null());
    assert!(reader.header["assets"]["track_hex"].as_str().is_some());
    for (tick, frame) in expected.iter().enumerate() {
        reader.seek(tick as u64).unwrap();
        assert_eq!(reader.observation(0).unwrap().frame, *frame);
    }
    for tick in (0..650).rev() {
        reader.seek(tick).unwrap();
        assert_eq!(
            reader.observation(0).unwrap().frame,
            expected[tick as usize]
        );
    }
    assert!(reader.continuation().is_err());
    // The director writes an ordinary replay during trace verification. It
    // must contain exactly what the live ordinary writer observed, including
    // the race journal and applied controls through the final tick.
    let companion = f.0.join("playback.rrr");
    let diagnostic = f.0.join("trace.rrr");
    crate::replay::regenerate_binary(&diagnostic, None, Some(&companion)).unwrap();
    crate::replay::compare(&path, &companion).unwrap();
    let mut portable = Reader::open_verified(&companion).unwrap();
    assert!(portable.schema.is_view());
    assert!(portable.continuation().is_err());
    assert_eq!(portable.header["assets"], reader.header["assets"]);
    assert_eq!(portable.header["roster"], reader.header["roster"]);
    for tick in 0..reader.ticks {
        assert_eq!(
            portable.transition(tick).unwrap(),
            reader.transition(tick).unwrap()
        );
    }
    assert!(
        fs::metadata(&path).unwrap().len() < fs::metadata(f.0.join("trace.rrr")).unwrap().len()
    );
    let mut viewer = Simulation::open_replay(&path, &f.0.join("viewer.rrr")).unwrap();
    viewer.seek_replay(530).unwrap();
    assert_eq!(viewer.current, expected[530]);
    assert!(viewer.bridge.world().is_err());
    assert!(viewer.resume_replay(false, None).is_err());
    let exported = f.0.join("export.rrr");
    viewer
        .save_replay(&exported)
        .unwrap()
        .recv()
        .unwrap()
        .unwrap();
    assert_eq!(fs::read(exported).unwrap(), fs::read(path).unwrap());
}

#[test]
fn preparing_seeks_keeps_the_viewer_still_and_yields_to_the_latest_request() {
    let f = Fixture::new();
    let mut source = simulation(&f, "warm.rrr", false);
    for _ in 0..180 {
        source
            .advance(10, [[1, 0, 1, 0]; crate::bridge::MAX_PLAYERS])
            .unwrap();
    }
    source.finish("completed", None).unwrap();
    let path = f.0.join("warm.rrr");
    let mut direct = Simulation::open_replay(&path, &f.0.join("direct.rrr")).unwrap();
    let mut viewer = Simulation::open_replay(&path, &f.0.join("viewer.rrr")).unwrap();
    viewer.prepare_replay_seeks();
    assert!(viewer.replay_seek.is_some());
    assert!(!viewer.replay_seeking());
    assert_eq!(viewer.replay_seek_target(), None);
    assert_eq!(viewer.bridge.tick, 0);
    assert_eq!(viewer.current, direct.current);
    viewer.request_replay_seek(1100).unwrap();
    viewer.request_replay_seek(45).unwrap();
    for target in [1730, 300, 1800] {
        viewer.request_replay_seek(target).unwrap();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        while viewer.replay_seeking() {
            viewer.poll_replay_seek().unwrap();
            assert!(std::time::Instant::now() < deadline);
            std::thread::yield_now();
        }
        direct.seek_replay(target).unwrap();
        assert_eq!(viewer.bridge.tick, target);
        assert_eq!(viewer.current, direct.current);
        assert_eq!(
            viewer.bridge.terrain.as_ref().unwrap().cells,
            direct.bridge.terrain.as_ref().unwrap().cells
        );
        let water = viewer.bridge.local_water().unwrap();
        let expected = direct.bridge.local_water().unwrap();
        assert_eq!(water.cells, expected.cells);
        assert_eq!(water.rain.to_bits(), expected.rain.to_bits());
        assert_eq!(
            viewer.bridge.particles.as_ref().unwrap().frame,
            direct.bridge.particles.as_ref().unwrap().frame
        );
        assert!(
            viewer
                .trails
                .iter()
                .all(|trail| trail.sampled_tick() == target)
        );
        assert_eq!(
            crate::race::recording::capture(&viewer.race).unwrap(),
            crate::race::recording::capture(&direct.race).unwrap()
        );
    }
}

#[test]
fn rewind_closes_once_a_human_finishes_or_the_session_ends() {
    let f = Fixture::new();
    let roster = ["ai", "human", "ai"]
        .map(|controller| json!({"car":"test.car","car_index":0,"controller":controller}));
    fs::write(
        f.0.join("roster.json"),
        serde_json::to_vec(&roster).unwrap(),
    )
    .unwrap();
    let mut sim = simulation(&f, "finish.rrr", false);
    sim.enable_rewind(recording::rewind::Config::seconds(30))
        .unwrap();
    sim.advance(20, [[1, 0, 0, 0]; crate::bridge::MAX_PLAYERS])
        .unwrap();
    assert_eq!(sim.race.as_ref().unwrap().racers.len(), 3);
    assert_eq!(sim.bridge.ai[..3], [true, false, true]);
    fn racers(sim: &mut Simulation) -> &mut Vec<crate::race::Race> {
        &mut sim.race.as_mut().unwrap().racers
    }
    // An AI car's finish leaves rewind to the human still racing.
    racers(&mut sim)[0].flagged = true;
    assert!(!sim.rewind_closed_by_finish());
    racers(&mut sim)[1].flagged = true;
    assert!(sim.rewind_closed_by_finish());
    assert!(sim.begin_rewind().is_err());
    // A retired human can still rewind until the result is final.
    racers(&mut sim)[1].flagged = false;
    racers(&mut sim)[1].dnf = true;
    assert!(!sim.rewind_closed_by_finish());
    for racer in racers(&mut sim).iter_mut() {
        racer.dnf |= !racer.ended();
    }
    assert!(sim.rewind_closed_by_finish());
    assert!(sim.begin_rewind().is_err());
}

#[test]
fn observation_recording_survives_exact_live_rewind_and_repeated_branches() {
    let f = Fixture::new();
    let mut sim = simulation(&f, "source.rrr", false);
    sim.enable_rewind(recording::rewind::Config::seconds(30))
        .unwrap();
    let controls = [[1, 0, 0, 0]; crate::bridge::MAX_PLAYERS];
    sim.advance(80, controls).unwrap();
    let expected_world = sim.bridge.world().unwrap().fields();
    let expected_race = crate::race::recording::capture(&sim.race).unwrap();
    for branch in 0..2 {
        sim.advance(20, controls).unwrap();
        sim.begin_rewind().unwrap();
        sim.seek_rewind(80).unwrap();
        sim.release_rewind(true, Some(&f.0.join(format!("branch-{branch}.rrr"))))
            .unwrap();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(20);
        while sim.poll_rewind_resume().unwrap() == ResumePoll::Preparing {
            assert!(std::time::Instant::now() < deadline);
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert_eq!(sim.bridge.world().unwrap().fields(), expected_world);
        assert_eq!(
            crate::race::recording::capture(&sim.race).unwrap(),
            expected_race
        );
        assert!(sim.recording_schema.as_ref().unwrap().is_view());
        sim.complete_rewind_resume().unwrap();
    }
    sim.advance(10, controls).unwrap();
    let final_frame = sim.current;
    sim.finish("completed", None).unwrap();
    let mut reader = Reader::open_verified(&sim.log.path).unwrap();
    assert_eq!(reader.ticks, 90);
    reader.seek(90).unwrap();
    assert_eq!(reader.observation(0).unwrap().frame, final_frame);
}
