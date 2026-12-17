#[test]
fn season_track_validation_rejects_stale_later_tracks_before_driving_and_preserves_progress() {
    for mode in ["season", "series", "resume"] {
        let fixture = Fixture::new();
        let mut world = season_world(&fixture, "legacy");
        if mode == "resume" {
            finish_season_round(&mut world);
        }
        let saved_path = world
            .resource::<Season>()
            .saved
            .as_ref()
            .unwrap()
            .path
            .clone();
        world.insert_resource(ReturnToMenu);
        test_transition(&mut world);
        {
            let mut menu = world.resource_mut::<Menu>();
            if mode == "resume" {
                menu.load_season(&saved_path).unwrap();
            } else {
                if mode == "series" {
                    menu.setup_mode = setup::Mode::Single;
                    menu.modals.season_races = None;
                }
                menu.start().unwrap();
            }
            let output = fixture.0.join("must-not-start");
            menu.pending.as_mut().unwrap().out = Some(output);
        }
        let saved = world
            .resource::<Menu>()
            .pending_season
            .as_ref()
            .unwrap()
            .saved
            .as_ref()
            .unwrap()
            .path
            .clone();
        let before = fs::read(&saved).unwrap();
        let profiles_before =
            serde_json::to_value(profiles::read(&fixture.0.join("settings/profiles")).unwrap())
                .unwrap();
        // The catalog still regards this last track as supported.
        let last = fixture.0.join("round-1.trk");
        let original = fs::read(&last).unwrap();
        if mode == "season" {
            fs::remove_file(&last).unwrap();
        } else {
            fs::write(&last, b"broken track").unwrap();
        }
        test_transition(&mut world);
        assert!(!crate::render::active(&world));
        assert!(!world.contains_resource::<Season>());
        let menu = world.resource::<Menu>();
        assert!(menu.status.contains("Round 3 of 3"), "{}", menu.status);
        assert!(
            menu.status.contains(last.to_str().unwrap()),
            "{}",
            menu.status
        );
        assert!(!fixture.0.join("must-not-start").exists());
        assert_eq!(fs::read(&saved).unwrap(), before);
        assert_eq!(
            serde_json::to_value(profiles::read(&fixture.0.join("settings/profiles")).unwrap())
                .unwrap(),
            profiles_before
        );
        // Fixing the file permits retry without changing the selected calendar.
        fs::write(&last, original).unwrap();
        world.resource_mut::<Menu>().load_season(&saved).unwrap();
        test_transition(&mut world);
        assert!(
            crate::render::active(&world),
            "{}",
            world.resource::<Menu>().status
        );
        assert_eq!(
            world
                .non_send::<crate::simulation::Simulation>()
                .bridge
                .tick,
            0
        );
        crate::render::stop(&mut world).unwrap();
    }
}

#[test]
fn human_only_10a_race_without_ai_routes_finishes_through_checkpoints() {
    let fixture = Fixture::new();
    let path = fixture.0.join("test.trk");
    let mut bytes = fs::read(&path).unwrap();
    bytes[..2].copy_from_slice(&0x10au16.to_le_bytes());
    let line: Vec<_> = [4u16, 512, 512, 700, 512, 700, 700, 512, 700]
        .into_iter()
        .flat_map(u16::to_le_bytes)
        .collect();
    let offset = bytes.windows(line.len()).position(|b| b == line).unwrap();
    // The fixture is 1.20; 1.0A omits its empty limiter block entirely.
    assert_eq!(bytes[offset - 1], 0);
    bytes.splice(offset - 1..offset + line.len(), [0, 0]);
    let length = bytes.len() as u32;
    bytes[4..8].copy_from_slice(&length.to_le_bytes());
    fs::write(&path, &bytes).unwrap();
    assert!(
        reverserally_game::assets::track::Track::decode(&bytes)
            .unwrap()
            .ai_line
            .is_empty()
    );
    let mut args = Args::parse_from(["game", "--no-menu", "--no-scenery"]);
    args.data_dir = Some(fixture.0.clone());
    args.track = Some(path.clone());
    args.palette = Some(fixture.0.join("test.pal"));
    args.roster = Some(fixture.0.join("roster.json"));
    args.laps = Some(1);
    fs::write(
        args.roster.as_ref().unwrap(),
        serde_json::to_vec(&json!([
            {"car":"test.car", "car_index":0, "controller":"human"}
        ]))
        .unwrap(),
    )
    .unwrap();
    launch::validate_track_launch(&args, false).unwrap();
    assert!(launch::validate_track_launch(&args, true).is_err());
    let options = crate::session_options(&args, &fixture.0);
    let native = reverserally_game::session::Session::with_settings(
        &options,
        &fixture.0,
        args.preferences.clone(),
    )
    .unwrap();
    let (launch, _) = native.launch(&options).unwrap();
    assert_eq!(launch.track.format_version, 0x10a);
    assert!(launch.track.ai_line.is_empty());
    let initial = crate::bridge::Frame::from_world(&native.world).unwrap();
    let mut race =
        crate::race::Session::new(&launch.track, 1, &initial, native.world.ids.clone()).unwrap();
    let scale = f64::from(launch.track.world_size) / 1024.;
    let gates = launch.track.checkpoints.clone();
    // Feed checkpoint crossings as observed human positions. Race scoring must
    // not depend on an AI route or advance the owned physics world.
    let checkpoint = native.checkpoint().unwrap();
    for (index, [x1, z1, x2, z2]) in gates.iter().copied().enumerate() {
        let center = [(x1 + x2) * scale * 0.5, (z1 + z2) * scale * 0.5];
        let length = (x2 - x1).hypot(z2 - z1);
        let normal = [(z1 - z2) / length, (x2 - x1) / length];
        let mut before = initial;
        let mut after = initial;
        before.cars[0].values[0] = center[0] - normal[0];
        before.cars[0].values[2] = center[1] - normal[1];
        after.cars[0].values[0] = center[0] + normal[0];
        after.cars[0].values[2] = center[1] + normal[1];
        race.observe((index as u64 + 1) * 100, &before, &after);
        assert_eq!(race.complete(), index + 1 == gates.len());
    }
    assert_eq!(race.finish_order, [0]);
    assert_eq!(race.racers[0].lap_ticks.len(), 1);
    race.validate(&native.world.ids).unwrap();
    assert_eq!(native.checkpoint().unwrap(), checkpoint);
    assert_eq!(fs::read(path).unwrap(), bytes);
    fs::write(
        args.roster.as_ref().unwrap(),
        serde_json::to_vec(&json!([
            {"car":"test.car", "car_index":0, "controller":"ai", "skill":100}
        ]))
        .unwrap(),
    )
    .unwrap();
    assert!(launch::validate_track_launch(&args, false).is_err());
    assert!(!fixture.0.join("replays").exists());
    assert!(!fixture.0.join("settings").exists());
}

#[test]
fn track_validation_never_probes_ai_for_the_round_it_checks() {
    let fixture = Fixture::new();
    let mut args = Args::parse_from(["game", "--no-menu", "--no-scenery"]);
    args.data_dir = Some(fixture.0.clone());
    args.track = Some(fixture.0.join("test.trk"));
    args.palette = Some(fixture.0.join("test.pal"));
    args.roster = Some(fixture.0.join("roster.json"));
    args.laps = Some(1);
    fs::write(
        args.roster.as_ref().unwrap(),
        serde_json::to_vec(&json!([
            {"car":"test.car", "car_index":0, "controller":"human", "profile_id":"player"},
            {"car":"test.car", "car_index":0, "controller":"ai", "skill":100}
        ]))
        .unwrap(),
    )
    .unwrap();
    let database = fixture.0.join(reverserally_game::lap_database::FILE_NAME);
    launch::validate_track_launch(&args, false).unwrap();
    assert!(!database.exists());
    // The round's own interactive load still probes this new Auto round.
    let options = crate::session_options(&args, &fixture.0);
    reverserally_game::session::Session::with_settings(
        &options,
        &fixture.0,
        args.preferences.clone(),
    )
    .unwrap();
    assert!(database.exists());
}

#[test]
fn season_validation_checks_race_distance_after_qualifying_and_finish_lines_in_both_directions() {
    let fixture = Fixture::new();
    let mut world = season_world(&fixture, "legacy");
    let season = world.resource::<Season>();
    let args = season.args.clone();
    let mut config = season.saved.as_ref().unwrap().config.clone();
    crate::render::stop(&mut world).unwrap();
    let path = config.track(1).to_path_buf();
    let original = fs::read(&path).unwrap();
    let mut bytes = original.clone();
    let end = bytes.len();
    bytes[end - 4..].fill(0); // A decodable track with no cached lap length.
    fs::write(&path, &bytes).unwrap();
    let rules = config.rules_mut(1);
    rules.qualifying.distance = QualifyingDistance::Laps;
    rules.qualifying.laps = 1;
    rules.laps = 0;
    rules.kilometers = Some(1);
    let error = launch::validate_season_tracks(&args, &config).unwrap_err();
    let message = format!("{error:#}");
    assert!(message.contains("Round 2 of 3 (race)"), "{message}");
    assert!(
        message.contains("positive stored track length"),
        "{message}"
    );

    // Only round two uses reverse. A zero-length finish is rejected there.
    let mut bytes = original.clone();
    let finish: Vec<_> = [560u16, 300, 560, 750]
        .into_iter()
        .flat_map(u16::to_le_bytes)
        .collect();
    let offset = bytes
        .windows(finish.len())
        .position(|b| b == finish)
        .unwrap();
    bytes[offset + 6..offset + 8].copy_from_slice(&300u16.to_le_bytes());
    fs::write(&path, &bytes).unwrap();
    *config.rules_mut(1) = config.rules(0);
    config.rules_mut(1).reverse_track = true;
    let message = format!(
        "{:#}",
        launch::validate_season_tracks(&args, &config).unwrap_err()
    );
    assert!(message.contains("Round 2 of 3"), "{message}");
    assert!(
        message.contains("Reverse track requires a nonzero finish checkpoint"),
        "{message}"
    );

    // Ordinary direction must also reject the broken finish after catalog decoding.
    fs::write(&path, original).unwrap();
    *config.rules_mut(1) = config.rules(0);
    let path = config.track(2);
    fs::write(path, &bytes).unwrap();
    reverserally_game::assets::track::Track::decode(&bytes)
        .unwrap()
        .validate_handling()
        .unwrap();
    let message = format!(
        "{:#}",
        launch::validate_season_tracks(&args, &config).unwrap_err()
    );
    assert!(message.contains("Round 3 of 3 (race)"), "{message}");
    assert!(message.contains("zero-length race checkpoint"), "{message}");
}
