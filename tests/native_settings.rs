use reverserally_game::{
    physics::world::Settings as Consumables,
    settings::{self, GameSettings},
};
use serde_json::json;
use std::{
    fs,
    path::PathBuf,
    sync::atomic::{AtomicUsize, Ordering},
};

struct Scratch(PathBuf);

#[test]
fn edits_to_different_sections_persist_together_and_leave_other_fields_alone() {
    let dir = Scratch::new();
    let path = dir.0.join("settings.json");
    let mut before = settings::load(&path, true).unwrap();
    // Unedited preferences already differ from the shipped file.
    before.game.race_laps = 7;
    before.sound.volume = 32;
    before.graphics.render_fps = 165;
    before.game.start_finish_line = true;
    settings::save(&path, &before).unwrap();

    let edits = [
        ("/consumables/car_collision_damage", json!(-100)),
        ("/consumables/scenery_collision_damage", json!(100)),
        ("/game/draw_starting_grid", json!(true)),
        ("/game/recovery", json!(true)),
        ("/game/missed_checkpoints", json!("time_penalty")),
        ("/game/gr2_ai_planning", json!("economy")),
        ("/game/slipstream", json!("moderate")),
        ("/game/extended_grid_wave_time", json!(1.7)),
        ("/window/mode", json!("fullscreen")),
        ("/graphics/show_fps", json!("number")),
        ("/graphics/terrain_filter", json!("textured")),
        ("/graphics/terrain_reconstruction", json!(true)),
        ("/graphics/vsync", json!(false)),
        ("/graphics/palette", json!("palettes/Night.pal")),
        ("/graphics/antialiasing", json!("msaa4")),
        ("/graphics/car_shading", json!("smooth")),
        ("/graphics/hd_cars", json!(true)),
        ("/graphics/hd_car_textures", json!(false)),
        ("/graphics/default_wheel_style", json!("cylinder")),
        ("/graphics/default_sd_head", json!(true)),
        ("/graphics/real_spheres", json!(true)),
        ("/sound/pack", json!("../assets/sounds/custom")),
        ("/sound/distance_falloff", json!(175)),
        ("/camera/mode", json!("follow")),
        ("/camera/match_track_camera", json!(false)),
        ("/camera/remember_adjustments", json!(false)),
        ("/camera/dynamic_pan", json!(true)),
        ("/camera/rotation", json!(359)),
        ("/effects/smoke_dust_style", json!("classic")),
        ("/effects/particle_size", json!(200)),
        ("/effects/dust/amount", json!(1.25)),
        ("/effects/smoke/amount", json!(4.0)),
        ("/effects/water/amount", json!(0.0)),
        ("/effects/car_name_labels", json!(true)),
        ("/effects/hud_style", json!("modern")),
        ("/effects/hud_corner", json!("bottom_right")),
        ("/effects/hud_player_rows", json!("bottom_left")),
        ("/effects/hud_positions", json!("lap")),
        ("/effects/hud_gap", json!("player")),
        ("/effects/hud_car_limit", json!(6)),
        ("/effects/hud_scale", json!(80)),
        ("/effects/car_hud_scale", json!(200)),
        ("/effects/car_hud_slow_motion", json!(false)),
        ("/effects/skill_estimate", json!("always")),
        ("/effects/show_replay_controls", json!(false)),
        ("/effects/weather_forecast", json!(false)),
    ];
    let saved = settings::save_fields(&path, &edits).unwrap();
    let mut reloaded = json!(settings::read(&path).unwrap());
    assert_eq!(reloaded, json!(saved));
    let before = json!(before);
    for (pointer, value) in edits {
        let field = reloaded.pointer_mut(pointer).unwrap();
        assert_eq!(*field, value, "{pointer}");
        *field = before.pointer(pointer).unwrap().clone();
    }
    // Undoing just the edits must give us the entire original document.
    assert_eq!(reloaded, before);

    let original = fs::read(&path).unwrap();
    for invalid in [
        ("/game/recovery", json!(1)),
        ("/sound/distance_falloff", json!(24)),
        ("/unknown", json!(true)),
    ] {
        let changes = [("/sound/volume", json!(99)), invalid];
        assert!(settings::save_fields(&path, &changes).is_err());
        assert_eq!(fs::read(&path).unwrap(), original);
    }
}

#[test]
fn invalid_settings_report_the_file_field_value_and_expected_limits_without_rewriting() {
    let fixture = Scratch::new();
    let path = fixture.0.join("invalid settings.json");
    let defaults = serde_json::to_value(settings::defaults().unwrap()).unwrap();
    for (pointer, value, expected) in [
        (
            "/graphics/render_fps",
            json!(1),
            vec!["graphics.render_fps = 1", "10..360"],
        ),
        (
            "/graphics/shadow_mode",
            json!("ultra"),
            vec!["graphics.shadow_mode", "unknown variant", "line", "column"],
        ),
        (
            "/game/force_object_style",
            json!("automatic"),
            vec![
                "game.force_object_style",
                "unknown variant",
                "line",
                "column",
            ],
        ),
        (
            "/sound/volume",
            json!("loud"),
            vec!["sound.volume", "invalid type", "line", "column"],
        ),
        (
            "/camera/tilt",
            json!(91),
            vec!["camera.tilt = 91", "15..90"],
        ),
        (
            "/game/race_minutes",
            json!(1000),
            vec!["game.race_minutes = 1000", "0..999"],
        ),
        (
            "/game/weather/rain_chance",
            json!(101),
            vec!["game.weather", "rain_chance = 101", "0..100"],
        ),
        (
            "/game/weather/cycle_minutes",
            json!(61),
            vec!["game.weather", "cycle_minutes = 61", "0..60"],
        ),
        (
            "/consumables/fuel_mass",
            json!(201),
            vec!["consumables", "fuel_mass = 201", "0..200"],
        ),
        (
            "/points/positions/3",
            json!(101),
            vec!["points", "positions[3] = 101", "0..100"],
        ),
        (
            "/effects/dust/amount",
            json!(4.5),
            vec!["effects.dust.amount", "4.5", "0..4"],
        ),
    ] {
        let mut document = defaults.clone();
        *document.pointer_mut(pointer).unwrap() = value;
        let original = serde_json::to_vec_pretty(&document).unwrap();
        fs::write(&path, &original).unwrap();
        let message = format!("{:#}", settings::read(&path).unwrap_err());
        assert!(message.contains(&path.display().to_string()), "{message}");
        for expected in expected {
            assert!(
                message.contains(expected),
                "Missing {expected} in {message}"
            );
        }
        assert_eq!(fs::read(&path).unwrap(), original);
    }
    for (original, expected) in [
        (b"{\n  invalid\n}".to_vec(), "line 2 column 3"),
        (
            br#"{"schema_version":1,"sound":{"volume":23}}"#.to_vec(),
            "settings version 1 is too old for this build",
        ),
        (
            defaults
                .to_string()
                .replacen('{', r#"{"log_to_file":false,"#, 1)
                .into_bytes(),
            "duplicate field",
        ),
        (
            [serde_json::to_vec(&defaults).unwrap(), b" true".to_vec()].concat(),
            "trailing characters",
        ),
    ] {
        fs::write(&path, &original).unwrap();
        let message = format!("{:#}", settings::read(&path).unwrap_err());
        assert!(message.contains(expected), "{message}");
        assert_eq!(fs::read(&path).unwrap(), original);
    }
    let mut missing = defaults;
    missing["graphics"]
        .as_object_mut()
        .unwrap()
        .remove("shadow_mode");
    fs::write(&path, serde_json::to_vec_pretty(&missing).unwrap()).unwrap();
    let message = format!("{:#}", settings::read(&path).unwrap_err());
    assert!(message.contains("graphics"), "{message}");
    assert!(message.contains("missing field `shadow_mode`"), "{message}");
}

#[test]
fn sound_levels_accept_the_endpoints_and_reject_out_of_range_percentages() {
    let defaults = settings::default_value().unwrap();
    assert_eq!(defaults["sound"]["ambience_volume"], 70);
    assert_eq!(defaults["sound"]["passby_volume"], 100);
    for field in [
        "volume",
        "engine_volume",
        "ai_volume",
        "skid_volume",
        "effects_volume",
        "rain_volume",
        "stereo_width",
        "doppler",
        "ambience_volume",
        "passby_volume",
    ] {
        for volume in [0, 100, 101] {
            let mut document = defaults.clone();
            document["sound"][field] = json!(volume);
            let config: GameSettings = serde_json::from_value(document).unwrap();
            assert_eq!(
                config.validate().is_ok(),
                volume <= 100,
                "{field} = {volume}"
            );
        }
    }
}

#[test]
fn older_settings_gain_trackside_defaults_without_losing_sound_choices() {
    // Settings from every earlier release gain the volumes at their defaults
    // and keep everything else they chose for sound.
    for release in ["0.5.0", "0.5.1", "0.5.2"] {
        let stored: serde_json::Value = serde_json::from_slice(
            &fs::read(format!(
                "{}/tests/fixtures/data-{release}/settings/settings.json",
                env!("CARGO_MANIFEST_DIR")
            ))
            .unwrap(),
        )
        .unwrap();
        assert!(stored["sound"].get("ambience_volume").is_none());
        assert!(stored["sound"].get("passby_volume").is_none());
        let upgraded = settings::FORMAT.upgrade(stored.clone()).unwrap();
        let mut expected = stored["sound"].clone();
        expected["ambience_volume"] = json!(70);
        expected["passby_volume"] = json!(100);
        assert_eq!(upgraded["sound"], expected, "{release}");
        let settings: GameSettings = serde_json::from_value(upgraded.clone()).unwrap();
        assert_eq!(
            (settings.sound.ambience_volume, settings.sound.passby_volume),
            (70, 100)
        );
        // A development build reruns the step and keeps a saved choice.
        let mut chosen = upgraded;
        chosen["sound"]["ambience_volume"] = json!(35);
        chosen["sound"]["passby_volume"] = json!(0);
        let again = settings::FORMAT.upgrade(chosen.clone()).unwrap();
        assert_eq!(again["sound"], chosen["sound"]);
        let mut broken = stored;
        broken["sound"] = serde_json::Value::Null;
        assert!(settings::FORMAT.upgrade(broken).is_err());
    }
}

#[test]
fn hud_style_resolves_per_track_and_explicit_choices_override_it() {
    use settings::HudStyle::{Automatic, Classic, Modern};
    assert_eq!(Automatic.resolve(false), Classic);
    assert_eq!(Automatic.resolve(true), Modern);
    for gr2 in [false, true] {
        assert_eq!(Classic.resolve(gr2), Classic);
        assert_eq!(Modern.resolve(gr2), Modern);
    }
}

#[test]
fn hud_limits_and_scale_steps_are_enforced_independently() {
    let mut config = settings::defaults().unwrap();
    for limit in 0..=25 {
        config.effects.hud_car_limit = limit;
        assert_eq!(
            config.validate().is_ok(),
            limit == 0 || (4..=24).contains(&limit),
            "limit {limit}"
        );
    }
    config.effects.hud_car_limit = 6;
    for scale in [79, 80, 85, 110, 200, 201] {
        let valid = matches!(scale, 80 | 110 | 200);
        config.effects.hud_scale = scale;
        assert_eq!(config.validate().is_ok(), valid, "HUD scale {scale}");
        config.effects.hud_scale = 100;
        config.effects.car_hud_scale = scale;
        assert_eq!(config.validate().is_ok(), valid, "car HUD scale {scale}");
        config.effects.car_hud_scale = 100;
    }
}

#[test]
fn qualifying_distance_alone_enables_every_round() {
    use settings::{QualifyingDistance, QualifyingSettings};
    assert!(!QualifyingSettings::default().enabled());
    let mut qualifying = QualifyingSettings {
        laps: 3,
        ..Default::default()
    };
    assert!(qualifying.enabled());
    for mode in ["off", "first_race", "always"] {
        let mut old = serde_json::to_value(qualifying).unwrap();
        old["mode"] = json!(mode);
        assert!(serde_json::from_value::<QualifyingSettings>(old).is_err());
    }
    for (laps, minutes) in [(0, 999), (1, 0), (999, 1)] {
        qualifying.laps = laps;
        qualifying.minutes = minutes;
        qualifying.validate().unwrap();
        for (distance, expected) in [
            (QualifyingDistance::Laps, laps),
            (QualifyingDistance::Minutes, minutes),
        ] {
            qualifying.distance = distance;
            assert_eq!(qualifying.length().length, expected);
            assert_eq!(qualifying.enabled(), expected > 0);
        }
    }
    assert!(
        QualifyingSettings {
            laps: 1000,
            ..qualifying
        }
        .validate()
        .is_err()
    );
    assert!(
        QualifyingSettings {
            minutes: 1000,
            ..qualifying
        }
        .validate()
        .is_err()
    );
}

impl Scratch {
    fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let path = std::env::temp_dir().join(format!(
            "game-settings-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&path).unwrap();
        Self(path)
    }
}
impl Drop for Scratch {
    fn drop(&mut self) {
        // A failed cleanup must not panic again while a test failure unwinds.
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn simultaneous_window_and_option_saves_preserve_both_edits() {
    let dir = Scratch::new();
    let path = dir.0.join("settings.json");
    settings::load(&path, true).unwrap();
    let barrier = std::sync::Arc::new(std::sync::Barrier::new(2));
    std::thread::scope(|scope| {
        let window_barrier = barrier.clone();
        let path = &path;
        scope.spawn(move || {
            window_barrier.wait();
            settings::save_fields(
                path,
                &[
                    ("/window/resolution", json!([1600, 900])),
                    ("/window/maximized", json!(true)),
                ],
            )
            .unwrap();
        });
        scope.spawn(|| {
            barrier.wait();
            settings::save_fields(path, &[("/sound/volume", json!(23))]).unwrap();
        });
    });
    let saved = settings::read(&path).unwrap();
    assert_eq!(saved.window.resolution, [1600, 900]);
    assert!(saved.window.maximized);
    assert_eq!(saved.sound.volume, 23);
}

#[test]
fn first_use_ignores_legacy_files_and_preserves_existing_unified_settings() {
    let dir = Scratch::new();
    let legacy = dir.0.join("consumables.json");
    let original = br#"{"tyre_wear":60,"fuel_use":40,"damage":0,"fuel_mass":0}"#;
    fs::write(&legacy, original).unwrap();
    let path = dir.0.join("settings.json");
    let loaded = settings::load(&path, true).unwrap();
    assert_eq!(json!(loaded), json!(settings::defaults().unwrap()));
    assert_eq!(json!(loaded), json!(GameSettings::default()));
    assert_eq!(loaded.graphics.show_fps, settings::FpsDisplay::Graph);
    assert_eq!(
        loaded.game.slipstream,
        reverserally_game::physics::slipstream::Slipstream::Off
    );
    assert_eq!(
        loaded.game.missed_checkpoints,
        settings::MissedCheckpoints::Off
    );
    assert!(
        !loaded.game.recovery && !loaded.game.start_finish_line && !loaded.game.draw_starting_grid
    );
    assert!(loaded.sound.pack.is_none());
    assert!(!loaded.effects.car_name_labels);
    assert_eq!(loaded.points.pole, 0);
    assert_eq!(loaded.consumables.tyre_wear, 0);
    assert_eq!(loaded.consumables.fuel_use, 0);
    assert_eq!(fs::read(&legacy).unwrap(), original);
    let bytes = fs::read(&path).unwrap();
    fs::write(&legacy, b"invalid legacy profile").unwrap();
    assert_eq!(
        settings::load(&path, true).unwrap().consumables.tyre_wear,
        0
    );
    assert_eq!(fs::read(&path).unwrap(), bytes);
    assert_eq!(fs::read_dir(&dir.0).unwrap().count(), 2);
    let fresh = Scratch::new();
    let malformed = fresh.0.join("consumables.json");
    fs::write(&malformed, b"invalid legacy profile").unwrap();
    assert_eq!(
        settings::load(&fresh.0.join("settings.json"), true)
            .unwrap()
            .consumables
            .fuel_use,
        0
    );
    assert_eq!(fs::read(&malformed).unwrap(), b"invalid legacy profile");
}

#[test]
fn retired_options_are_rejected_without_rewriting_settings() {
    let dir = Scratch::new();
    let path = dir.0.join("settings.json");
    let retired_particles = &[
        "enabled",
        "size",
        "wake_seconds",
        "opacity",
        "lift",
        "flow",
        "stream",
    ][..];
    for (section, keys) in [
        ("/game", &["ai_skill_override"][..]),
        ("/ghosts", &["unknown_option"][..]),
        (
            "/graphics",
            &[
                "level",
                "scenery",
                "msaa_samples",
                "textured_trees",
                "tree_style",
            ][..],
        ),
        ("/window", &["menu_resolution"][..]),
        ("/sound", &["directory"][..]),
        (
            "/assets",
            &[
                "cars_directory",
                "tracks_directory",
                "palette",
                "scenery_cache",
            ][..],
        ),
        ("/effects/dust", retired_particles),
        ("/effects/smoke", retired_particles),
    ] {
        for key in keys {
            let mut document = serde_json::to_value(settings::GameSettings::default()).unwrap();
            document.pointer_mut(section).unwrap()[*key] = json!(false);
            let original = serde_json::to_vec(&document).unwrap();
            fs::write(&path, &original).unwrap();
            let error = settings::read(&path).unwrap_err();
            assert!(
                format!("{error:#}").contains("unknown field"),
                "{section}/{key}: {error:#}"
            );
            assert!(settings::load(&path, true).is_err());
            assert!(settings::save_fields(&path, &[("/sound/volume", json!(19))]).is_err());
            assert_eq!(fs::read(&path).unwrap(), original, "{section}/{key}");
        }
    }
}

#[test]
fn sound_discovery_uses_local_then_external_samples() {
    let dir = Scratch::new();
    let local = dir.0.join("local");
    let external = dir.0.join("external");
    fs::create_dir(&local).unwrap();
    fs::create_dir(&external).unwrap();
    fs::write(local.join("engine.wav"), b"local engine").unwrap();
    fs::write(external.join("engine.wav"), b"external engine").unwrap();
    fs::write(external.join("skid.wav"), b"external skid").unwrap();
    fs::write(external.join("fuel.wav"), b"external fuel").unwrap();
    let directories = [local.clone(), external.clone()];
    let path = |name| reverserally_game::recording::sound_sample_path(&directories, name);
    assert_eq!(path("engine"), local.join("engine.wav"));
    assert_eq!(path("skid"), external.join("skid.wav"));
    assert_eq!(path("fuel"), external.join("fuel.wav"));
    // A sample no folder holds resolves to the first folder, where it is missing.
    assert_eq!(path("yeah"), local.join("yeah.wav"));
    fs::write(local.join("fuel.wav"), b"local fuel").unwrap();
    assert_eq!(path("fuel"), local.join("fuel.wav"));
    fs::remove_file(local.join("engine.wav")).unwrap();
    assert_eq!(path("engine"), external.join("engine.wav"));
}

#[test]
fn portable_package_ships_fresh_defaults_and_checksums() {
    let dir = Scratch::new();
    let binary = dir.0.join("game.exe");
    fs::write(&binary, b"prebuilt executable fixture").unwrap();
    fs::create_dir(dir.0.join("settings")).unwrap();
    fs::write(dir.0.join("settings/settings.json"), b"local preferences").unwrap();
    fs::write(dir.0.join("settings/profiles.json"), b"local profiles").unwrap();
    let source = dir.0.join("source-assets");
    reverserally_game::assets::defaults::copy_missing(
        &std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets"),
        &source,
    )
    .unwrap();
    fs::create_dir_all(source.join("cars/extra")).unwrap();
    fs::copy(
        source.join("cars/RR/ReverseRally.car"),
        source.join("cars/extra/Cars.car"),
    )
    .unwrap();
    fs::create_dir_all(source.join("tracks/extra/empty")).unwrap();
    fs::copy(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/tracks/RR/kaward.trk"),
        source.join("tracks/extra/new.trk"),
    )
    .unwrap();
    fs::write(
        source.join("tracks/extra/notes.txt"),
        b"nested asset metadata",
    )
    .unwrap();
    let out = dir.0.join("package");
    let result = std::process::Command::new(env!("CARGO_BIN_EXE_native-package"))
        .arg("--binary")
        .arg(&binary)
        .arg("--out")
        .arg(&out)
        .arg("--asset-root")
        .arg(&source)
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let defaults = fs::read(out.join("settings/settings.json")).unwrap();
    assert_eq!(
        fs::read(out.join("FiraMono-LICENSE.txt")).unwrap(),
        include_bytes!("../resources/fonts/LICENSE")
    );
    assert_eq!(
        fs::read(out.join("Barlow-LICENSE.txt")).unwrap(),
        include_bytes!("../resources/fonts/Barlow-LICENSE")
    );
    assert_eq!(defaults, settings::default_bytes().unwrap());
    let drivers = reverserally_game::profiles::read(&out.join("settings/profiles")).unwrap();
    assert_eq!(drivers.len(), 25);
    assert_eq!(drivers[0].name, "Player");
    assert!(drivers.iter().all(|d| d.car.as_os_str().is_empty()));
    for directory in [
        "replays",
        "assets/cars",
        "assets/tracks",
        "assets/sounds",
        "assets/palettes",
    ] {
        let path = out.join(directory);
        assert!(path.is_dir(), "Missing {}", path.display());
    }
    assert_eq!(fs::read_dir(out.join("replays")).unwrap().count(), 0);
    let manifest: serde_json::Value =
        serde_json::from_slice(&fs::read(out.join("package.json")).unwrap()).unwrap();
    let files = manifest["files"].as_object().unwrap();
    for path in [
        "assets/cars/extra/Cars.car",
        "assets/tracks/extra/new.trk",
        "assets/tracks/extra/notes.txt",
        "assets/README.md",
        "settings/settings.json",
        "settings/profiles/default-01.json",
    ] {
        assert!(files.contains_key(path));
    }
    assert_eq!(
        fs::read(out.join("assets/tracks/extra/notes.txt")).unwrap(),
        b"nested asset metadata"
    );
    assert!(out.join("assets/tracks/extra/empty").is_dir());
    assert!(!source.join("default-bundle.json").exists());
    for (relative, entry) in files {
        let bytes = fs::read(out.join(relative)).unwrap();
        assert_eq!(entry["bytes"], bytes.len());
        assert_eq!(entry["sha256"], reverserally_game::assets::sha256(&bytes));
        if let Some(asset) = relative.strip_prefix("assets/") {
            assert_eq!(bytes, fs::read(source.join(asset)).unwrap());
        }
        if relative == "assets/cars/RR/ReverseRally.car" {
            let cars = reverserally_game::assets::car::decode_pack(&bytes).unwrap();
            assert_eq!(cars[0].name, "Marshal");
            cars[0].validate_visual().unwrap();
            cars[0].validate_handling().unwrap();
        } else if relative == "assets/tracks/extra/new.trk" {
            reverserally_game::assets::track::Track::decode(&bytes).unwrap();
        } else if relative == "assets/palettes/RR/ReverseRally.pal" {
            reverserally_game::assets::car::decode_palette(&bytes).unwrap();
        }
    }
    assert_eq!(manifest["schema"], 3);
    assert_eq!(
        fs::read(out.join("game.exe")).unwrap(),
        fs::read(binary).unwrap()
    );
}

#[test]
fn release_package_includes_default_assets_and_only_selected_support() {
    let dir = Scratch::new();
    let binary = dir.0.join("development-game.exe");
    fs::write(&binary, b"prebuilt game fixture").unwrap();
    let tools = dir.0.join("support source");
    fs::create_dir_all(tools.join("models")).unwrap();
    fs::write(tools.join("models/model.bin"), b"model fixture").unwrap();
    fs::write(tools.join("LICENSE.txt"), b"support notice").unwrap();
    let sdk = dir.0.join("vendored SDK");
    fs::create_dir_all(sdk.join("SDK/Bin/x64")).unwrap();
    fs::create_dir_all(sdk.join("SDK/Bin/arm64")).unwrap();
    fs::create_dir_all(sdk.join("ThirdPartyNotices")).unwrap();
    let library = reverserally_game::eos::library_filename();
    fs::write(sdk.join("SDK/Bin").join(library), b"platform SDK fixture").unwrap();
    fs::write(sdk.join("SDK/Bin/other-platform-library"), b"must not ship").unwrap();
    fs::write(
        sdk.join("ThirdPartyNotices/notice.txt"),
        b"EOS notice fixture",
    )
    .unwrap();
    for arch in ["x64", "arm64"] {
        fs::write(
            sdk.join("SDK/Bin").join(arch).join("audio.dll"),
            b"SDK audio fixture",
        )
        .unwrap();
    }
    let tracked = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets");
    let assets = dir.0.join("distribution source");
    for folder in ["cars", "palettes", "tracks/RR", "sounds/RR", "terrain"] {
        reverserally_game::assets::defaults::copy_missing(
            &tracked.join(folder),
            &assets.join(folder),
        )
        .unwrap();
    }
    // A synthesis script left beside the samples must not ship.
    fs::write(assets.join("sounds/RR/build-sound-pack.mjs"), b"// script").unwrap();
    fs::write(assets.join("terrain/stale.rejected"), b"bad cache").unwrap();
    fs::copy(
        assets.join("cars/RR/ReverseRally.car"),
        assets.join("cars/RR/Extra.CAR"),
    )
    .unwrap();
    fs::copy(
        assets.join("palettes/RR/ReverseRally.pal"),
        assets.join("palettes/RR/Extra.PAL"),
    )
    .unwrap();
    for relative in [
        "cars/RR/local.txt",
        "palettes/RR/local.txt",
        "palettes/extra.pal",
    ] {
        fs::write(assets.join(relative), b"outside the distribution rule").unwrap();
    }
    for relative in [
        "cars/private.car",
        "cars/RR/ReverseRally.car",
        "tracks/RR/private.track",
        "palettes/RR/ReverseRally.pal",
    ] {
        let path = dir.0.join("assets").join(relative);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, b"private asset").unwrap();
    }
    fs::create_dir_all(dir.0.join("settings")).unwrap();
    fs::write(dir.0.join("settings/settings.json"), b"private settings").unwrap();
    for include_tools in [false, true] {
        let out = dir.0.join(if include_tools {
            "with tools"
        } else {
            "minimal"
        });
        let mut command = std::process::Command::new(env!("CARGO_BIN_EXE_native-package"));
        command
            .current_dir(&dir.0)
            .arg("--binary")
            .arg(&binary)
            .arg("--out")
            .arg(&out)
            .arg("--dist-assets")
            .arg(&assets)
            .env("REVERSERALLY_EXTERNAL_ASSETS", dir.0.join("assets"));
        if include_tools {
            let bridge = dir.0.join("bridge.exe");
            fs::write(&bridge, b"prebuilt bridge fixture").unwrap();
            command.arg("--server").arg(bridge);
            command.arg("--terrain-tools").arg(&tools);
            command.arg("--eos-sdk").arg(&sdk);
            let licenses = dir.0.join("rust.txt");
            fs::write(&licenses, b"Rust notices").unwrap();
            command.arg("--rust-notices").arg(licenses);
        }
        let result = command.output().unwrap();
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        assert_eq!(
            fs::read(out.join("reverserally.exe")).unwrap(),
            b"prebuilt game fixture"
        );
        assert!(!out.join("development-game.exe").exists());
        assert_eq!(
            out.join("tools/reverserally-server.exe").is_file(),
            include_tools
        );
        // The game embeds the editor and its interface fonts.
        assert!(!out.join("track-editor.exe").exists());
        assert!(out.join("licenses/editor-fonts/UFL.txt").is_file());
        assert_eq!(out.join("eos").is_dir(), include_tools);
        assert_eq!(out.join("licenses/rust.txt").is_file(), include_tools);
        assert!(!out.join("eos/other-platform-library").exists());
        if include_tools {
            assert_eq!(
                fs::read(out.join("eos").join(library)).unwrap(),
                b"platform SDK fixture"
            );
            assert!(!out.join("eos/config.json").exists());
            assert!(out.join("eos/ThirdPartyNotices/notice.txt").is_file());
        }
        assert_eq!(
            fs::read(out.join("settings/settings.json")).unwrap(),
            settings::default_bytes().unwrap()
        );
        assert_eq!(
            reverserally_game::profiles::read(&out.join("settings/profiles"))
                .unwrap()
                .len(),
            25
        );
        assert!(out.join("settings/profiles/.initialized").is_file());
        for (name, count) in [("tracks", 1), ("sounds", 2)] {
            assert_eq!(
                fs::read_dir(out.join("assets").join(name)).unwrap().count(),
                count
            );
        }
        // Sounds hold only the original RR pack: its 5 required, 3 weather and
        // 11 trackside samples and provenance, without the scripts that
        // synthesize them.
        assert_eq!(
            fs::read_dir(out.join("assets/sounds/RR")).unwrap().count(),
            20
        );
        assert!(reverserally_game::assets::sounds::complete(
            &out.join("assets/sounds/RR")
        ));
        assert_eq!(out.join("assets/terrain-tools").is_dir(), include_tools);
        assert!(!out.join("assets/terrain/stale.rejected").exists());
        assert_eq!(fs::read_dir(out.join("replays")).unwrap().count(), 0);
        let manifest: serde_json::Value =
            serde_json::from_slice(&fs::read(out.join("package.json")).unwrap()).unwrap();
        assert_eq!(manifest["executable"], "reverserally.exe");
        let files = manifest["files"].as_object().unwrap();
        for name in ["engine.wav", "README.md"] {
            assert_eq!(
                fs::read(out.join("assets/sounds/RR").join(name)).unwrap(),
                fs::read(assets.join("sounds/RR").join(name)).unwrap()
            );
            assert!(files.contains_key(&format!("assets/sounds/RR/{name}")));
        }
        assert!(!out.join("assets/sounds/RR/build-sound-pack.mjs").exists());
        let mut shipped = std::collections::BTreeSet::new();
        for (folder, extensions) in [
            ("cars/RR", ["car"].as_slice()),
            ("palettes/RR", ["pal", "gpl"].as_slice()),
            ("terrain", ["rrmat"].as_slice()),
        ] {
            for entry in fs::read_dir(assets.join(folder)).unwrap() {
                let entry = entry.unwrap();
                let source = entry.path();
                let name = entry.file_name();
                let extension = source
                    .extension()
                    .and_then(|ext| ext.to_str())
                    .unwrap_or("");
                if !entry.file_type().unwrap().is_file()
                    || !(extensions
                        .iter()
                        .any(|ext| extension.eq_ignore_ascii_case(ext))
                        || folder == "palettes/RR" && name == "README.md")
                {
                    continue;
                }
                let relative = format!("assets/{folder}/{}", name.to_str().unwrap());
                let bytes = fs::read(out.join(&relative)).unwrap();
                assert_eq!(bytes, fs::read(&source).unwrap());
                if extension.eq_ignore_ascii_case("car") {
                    for car in reverserally_game::assets::car::decode_pack(&bytes).unwrap() {
                        car.validate_visual().unwrap();
                        car.validate_handling().unwrap();
                    }
                } else if extension.eq_ignore_ascii_case("pal") {
                    reverserally_game::assets::car::decode_palette(&bytes).unwrap();
                }
                shipped.insert(relative);
            }
        }
        let packaged: std::collections::BTreeSet<_> = files
            .keys()
            .filter(|path| {
                path.starts_with("assets/cars/")
                    || path.starts_with("assets/palettes/")
                    || path.starts_with("assets/terrain/")
            })
            .cloned()
            .collect();
        assert_eq!(packaged, shipped);
        let tracks: std::collections::BTreeSet<_> = fs::read_dir(assets.join("tracks/RR"))
            .unwrap()
            .map(|entry| {
                let entry = entry.unwrap();
                assert!(entry.file_type().unwrap().is_file());
                let relative = format!("assets/tracks/RR/{}", entry.file_name().to_str().unwrap());
                assert_eq!(
                    fs::read(out.join(&relative)).unwrap(),
                    fs::read(entry.path()).unwrap()
                );
                relative
            })
            .collect();
        assert!(
            tracks.len() > 1,
            "Tracks and author credits must be bundled"
        );
        assert!(tracks.contains("assets/tracks/RR/README.md"));
        let packaged_tracks: std::collections::BTreeSet<_> = files
            .keys()
            .filter(|path| path.starts_with("assets/tracks/"))
            .cloned()
            .collect();
        assert_eq!(packaged_tracks, tracks);
        for relative in files.keys().filter_map(|path| path.strip_prefix("assets/")) {
            assert!(
                relative.starts_with("cars/RR/")
                    || relative.starts_with("palettes/RR/")
                    || relative.starts_with("tracks/RR/")
                    || relative.starts_with("terrain/") && relative.ends_with(".rrmat")
                    || relative.starts_with("sounds/RR/")
                    || relative == "sounds/README.md"
                    || include_tools && relative.starts_with("terrain-tools/"),
                "Unexpected distribution asset: {relative}"
            );
        }
        assert_eq!(
            files.contains_key("tools/reverserally-server.exe"),
            include_tools
        );
        assert_eq!(
            files.contains_key("tools/quick-race/index.html"),
            include_tools
        );
        assert_eq!(files.contains_key("tools/add-ons.html"), include_tools);
        assert_eq!(
            files.contains_key("tools/fonts/FiraMono-Medium.ttf"),
            include_tools
        );
        if include_tools {
            assert_eq!(
                fs::read(out.join("tools/fonts/FiraMono-Medium.ttf")).unwrap(),
                include_bytes!("../resources/fonts/FiraMono-Medium.ttf")
            );
            assert_eq!(
                fs::read(out.join("tools/add-ons.html")).unwrap(),
                include_bytes!(concat!(env!("OUT_DIR"), "/add-ons.html"))
            );
            assert_eq!(
                fs::read(out.join("tools/quick-race/index.html")).unwrap(),
                include_bytes!("../resources/quick-race/index.html")
            );
        }
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        for name in ["README.md", "LICENSE", "CREDITS.md"] {
            assert!(files.contains_key(name));
            assert_eq!(
                fs::read(out.join(name)).unwrap(),
                fs::read(root.join(name)).unwrap()
            );
        }
        let shipped_schemas: std::collections::BTreeSet<_> = fs::read_dir(root.join("schemas"))
            .unwrap()
            .map(|entry| format!("schemas/{}", entry.unwrap().file_name().to_str().unwrap()))
            .collect();
        let packaged_schemas: std::collections::BTreeSet<_> = files
            .keys()
            .filter(|path| path.starts_with("schemas/"))
            .cloned()
            .collect();
        assert_eq!(
            packaged_schemas, shipped_schemas,
            "Every add-on schema ships"
        );
        for relative in &shipped_schemas {
            assert_eq!(
                fs::read(out.join(relative)).unwrap(),
                fs::read(root.join(relative)).unwrap()
            );
        }
        assert_eq!(
            fs::read(out.join("assets/sounds/README.md")).unwrap(),
            fs::read(tracked.join("sounds/README.md")).unwrap(),
        );
        assert_eq!(files.contains_key("licenses/rust.txt"), include_tools);
        assert!(files.contains_key("FiraMono-LICENSE.txt"));
        assert!(files.contains_key("Barlow-LICENSE.txt"));
        if cfg!(windows) {
            for name in [
                "LICENSE-LLVM.txt",
                "LICENSE-MIT.txt",
                "LICENSE-MS.txt",
                "manifest.json",
            ] {
                assert_eq!(
                    fs::read(out.join("licenses/dxc").join(name)).unwrap(),
                    fs::read(
                        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                            .join("third_party/dxc")
                            .join(name)
                    )
                    .unwrap()
                );
                assert!(files.contains_key(&format!("licenses/dxc/{name}")));
            }
        }
        assert!(files.contains_key("settings/profiles/default-01.json"));
        assert!(!files.contains_key("package.json"));
        for (relative, entry) in files {
            let bytes = fs::read(out.join(relative)).unwrap();
            assert_eq!(entry["bytes"], bytes.len());
            assert_eq!(entry["sha256"], reverserally_game::assets::sha256(&bytes));
            assert!(!relative.contains('\\'));
        }
        assert_eq!(
            files.contains_key("assets/terrain-tools/models/model.bin"),
            include_tools
        );
        if include_tools {
            assert_eq!(
                fs::read(out.join("assets/terrain-tools/LICENSE.txt")).unwrap(),
                b"support notice"
            );
        }
        // Existing distribution folders and user edits must never be overwritten.
        fs::write(out.join("README.md"), b"tester edits").unwrap();
        let result = command.output().unwrap();
        assert!(!result.status.success());
        assert_eq!(fs::read(out.join("README.md")).unwrap(), b"tester edits");
    }
    assert_eq!(
        fs::read(dir.0.join("settings/settings.json")).unwrap(),
        b"private settings"
    );
    let result = std::process::Command::new(env!("CARGO_BIN_EXE_native-package"))
        .arg("--binary")
        .arg(binary)
        .arg("--out")
        .arg(dir.0.join("conflicting"))
        .arg("--dist-assets")
        .arg(&assets)
        .arg("--asset-root")
        .arg(dir.0.join("assets"))
        .output()
        .unwrap();
    assert!(!result.status.success());
    assert!(!dir.0.join("conflicting").exists());
}

#[test]
fn standalone_game_uses_adjacent_assets_without_extracting_into_custom_data() {
    let dir = Scratch::new();
    let data = dir.0.join("data");
    let binary = dir.0.join(format!("game{}", std::env::consts::EXE_SUFFIX));
    fs::copy(env!("CARGO_BIN_EXE_reverserally-game"), &binary).unwrap();
    let assets = dir.0.join("assets");
    reverserally_game::assets::defaults::copy_missing(
        &std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets"),
        &assets,
    )
    .unwrap();
    // External GR collections need no renamed/copied palette. Use the shipped
    // RR palette even when both selected files live outside the installation.
    let external = dir.0.join("external");
    for relative in ["cars/RR/ReverseRally.car", "tracks/RR/Aragon.track"] {
        let destination = external.join(relative);
        fs::create_dir_all(destination.parent().unwrap()).unwrap();
        fs::copy(assets.join(relative), destination).unwrap();
    }
    fs::create_dir_all(external.join("palettes")).unwrap();
    fs::write(external.join("palettes/Default.pal"), b"unused old palette").unwrap();
    let result = std::process::Command::new(&binary)
        .current_dir(&dir.0)
        .env("REVERSERALLY_EXTERNAL_ASSETS", &external)
        .env("PATH", "")
        .args(["--mode", "headless", "--data-dir"])
        .arg(&data)
        .arg("--car")
        .arg(external.join("cars/RR/ReverseRally.car"))
        .args(["--car-name", "Marshal", "--track"])
        .arg(external.join("tracks/RR/Aragon.track"))
        .args(["--ticks", "1", "--out"])
        .arg(dir.0.join("run"))
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert!(!data.join("assets/README.md").exists());
    assert!(
        settings::read(&data.join("settings/settings.json"))
            .unwrap()
            .log_to_file
    );
    assert!(!data.join("rr.log").exists());
    let console = String::from_utf8_lossy(&result.stderr);
    assert!(console.contains("Initializing native physics"));
    assert!(String::from_utf8_lossy(&result.stdout).contains("Completed 1 ticks"));
    assert!(!data.join("assets/cars/RR/ReverseRally.car").exists());
    assert!(!data.join("assets/tracks/RR/Aragon.track").exists());
}

#[test]
fn particle_density_limits_and_smoke_presets() {
    let mut config = settings::defaults().unwrap();
    assert_eq!(
        config.effects.smoke.smoke_tuning(),
        settings::EffectTuning::smoke_default()
    );
    assert_eq!(
        config.effects.dust.tuning(),
        settings::EffectTuning::default()
    );
    for amount in [0., 4.] {
        config.effects.dust.amount = amount;
        config.effects.smoke.amount = amount;
        config.effects.water.amount = amount;
        config.validate().unwrap();
    }
    let smoke = config.effects.smoke.smoke_tuning();
    assert_eq!(smoke.amount, 4.);
    assert_eq!(smoke.wake_seconds, 1.6);
    assert_eq!(smoke.size, 1.75);

    for amount in [-0.1, 4.1, f32::NAN, f32::INFINITY] {
        let mut invalid = config.clone();
        invalid.effects.water.amount = amount;
        assert!(invalid.validate().is_err());
        let mut invalid = config.clone();
        invalid.effects.smoke.amount = amount;
        assert!(invalid.validate().is_err());
        let mut invalid = config.clone();
        invalid.effects.dust.amount = amount;
        assert!(invalid.validate().is_err());
    }
}

#[test]
fn options_save_preserves_every_other_preference_and_fails_without_data_loss() {
    let dir = Scratch::new();
    let path = dir.0.join("settings.json");
    let mut config = settings::load(&path, true).unwrap();
    config.window.resolution = [3840, 2160];
    config.graphics.shadow_map_size = 4096;
    config.graphics.anisotropy = 8;
    config.sound.volume = 19;
    config.effects.smoke.amount = 0.;
    config.replay.auto_save = !config.replay.auto_save;
    config.game.rewind = true;
    settings::save(&path, &config).unwrap();
    let updated = Consumables {
        tyre_wear: 25,
        fuel_use: 15,
        damage: 50,
        fuel_mass: 200,
        ..Default::default()
    };
    let mut expected = serde_json::to_value(&config).unwrap();
    expected["consumables"] = serde_json::to_value(updated).unwrap();
    config.consumables = updated;
    settings::save(&path, &config).unwrap();
    assert_eq!(
        serde_json::to_value(settings::read(&path).unwrap()).unwrap(),
        expected
    );
    assert_eq!(settings::read(&path).unwrap().consumables.damage, 50);
    let bytes = fs::read(&path).unwrap();
    let mut invalid = settings::read(&path).unwrap();
    invalid.sound.volume = 101;
    assert!(settings::save(&path, &invalid).is_err());
    let permissions = fs::metadata(&path).unwrap().permissions();
    let mut readonly = permissions.clone();
    readonly.set_readonly(true);
    fs::set_permissions(&path, readonly).unwrap();
    assert!(settings::save(&path, &GameSettings::default()).is_err());
    fs::set_permissions(&path, permissions).unwrap();
    assert_eq!(fs::read(&path).unwrap(), bytes);
    assert_eq!(fs::read_dir(&dir.0).unwrap().count(), 1);
}

#[test]
fn invalid_preference_values_are_rejected_in_a_current_document() {
    let defaults = json!(settings::defaults().unwrap());
    for (pointer, values) in [
        ("/window/mode", json!(["borderless", null])),
        ("/window/maximized", json!([null])),
        ("/window/resolution", json!([[0, 2160]])),
        ("/graphics/shadow_mode", json!([null])),
        ("/graphics/shadow_map_size", json!([8192, null])),
        ("/graphics/anisotropy", json!([3, null])),
        ("/graphics/antialiasing", json!([3, null, "msaa16"])),
        ("/graphics/car_shading", json!([null, "flat", "original"])),
        ("/graphics/palette", json!([""])),
        ("/graphics/vsync", json!([null])),
        ("/graphics/show_fps", json!(["invalid"])),
        ("/graphics/hd_cars", json!(["false"])),
        ("/graphics/default_wheel_style", json!(["false"])),
        ("/graphics/default_sd_head", json!([null])),
        ("/graphics/hd_car_textures", json!([null])),
        ("/graphics/real_spheres", json!([null])),
        ("/camera/default_preset", json!([0, 10])),
        (
            "/camera/mode",
            json!([null, "automatic", "overview", "rotated-chase"]),
        ),
        ("/camera/rotation", json!([360])),
        ("/sound/pack", json!(["", 42])),
        ("/sound/volume", json!([-1, 70.0])),
        ("/sound/distance_falloff", json!([24, 201, 50.5])),
        ("/effects/particle_size", json!([201])),
        ("/effects/car_name_labels", json!(["yes"])),
        ("/effects/car_hud_slow_motion", json!([0, "true", null])),
        ("/game/ai_dynamic_baseline", json!([201, null])),
        ("/game/ai_skill_mode", json!(["adaptive"])),
        ("/game/ai_dynamic_range", json!([20])),
        ("/game/ai_dynamic_baseline_mode", json!([true])),
        ("/game/ai_challenge", json!(["hard"])),
        ("/game/ai_race_adjustment", json!([3, "normal"])),
        ("/game/ai_catch_up", json!(["off"])),
        ("/game/race_distance", json!(["seconds"])),
        ("/game/rewind", json!([1])),
        ("/game/race_minutes", json!([-1, 1.5])),
        ("/game/race_kilometers", json!([1000, -1, 1.5])),
        ("/game/slipstream", json!(["medium", null, 2])),
        ("/game/gr2_ai_planning", json!(["fast", null])),
        ("/game/recovery", json!(["true", null])),
        ("/game/missed_checkpoints", json!([true])),
        ("/consumables/tyre_wear", json!([101, true, 0.0])),
        ("/consumables/damage", json!([101])),
        (
            "/consumables/car_collision_damage",
            json!([101, null, true, 1.5, "50"]),
        ),
        ("/consumables/scenery_collision_damage", json!([101])),
        ("/points/fastest_lap", json!([-1, 1.5, null])),
    ] {
        for value in values.as_array().unwrap() {
            let mut document = defaults.clone();
            *document.pointer_mut(pointer).unwrap() = value.clone();
            if let Ok(config) = serde_json::from_value::<GameSettings>(document) {
                assert!(config.validate().is_err(), "accepted {pointer} = {value}");
            }
        }
    }
}

#[test]
fn point_awards_require_exactly_twenty_four_positions_without_rewriting() {
    let dir = Scratch::new();
    let path = dir.0.join("settings.json");
    let current = serde_json::to_value(settings::defaults().unwrap()).unwrap();
    for count in [6, 12, 13, 23, 25] {
        let mut invalid = current.clone();
        invalid["points"]["positions"] = json!(vec![0u32; count]);
        let original = serde_json::to_vec(&invalid).unwrap();
        fs::write(&path, &original).unwrap();
        assert!(
            settings::load(&path, true).is_err(),
            "accepted {count} awards"
        );
        assert!(settings::save_fields(&path, &[("/sound/volume", json!(23))]).is_err());
        assert_eq!(fs::read(&path).unwrap(), original);
    }
}

#[test]
fn missing_fields_use_only_documented_defaults_and_never_rewrite_the_file() {
    fn fields(value: &serde_json::Value, parent: Vec<String>, out: &mut Vec<Vec<String>>) {
        if let Some(object) = value.as_object() {
            for (key, value) in object {
                let mut path = parent.clone();
                path.push(key.clone());
                out.push(path.clone());
                fields(value, path, out);
            }
        }
    }
    let dir = Scratch::new();
    let path = dir.0.join("settings.json");
    let current = serde_json::to_value(settings::defaults().unwrap()).unwrap();
    let mut paths = Vec::new();
    fields(&current, Vec::new(), &mut paths);
    for keys in paths {
        let mut old = current.clone();
        let mut parent = &mut old;
        for key in &keys[..keys.len() - 1] {
            parent = &mut parent[key];
        }
        parent.as_object_mut().unwrap().remove(keys.last().unwrap());
        if keys == ["graphics", "windows_backend"]
            || keys == ["effects", "car_name_labels"]
            || keys == ["points", "pole"]
        {
            let parsed: GameSettings = serde_json::from_value(old).unwrap();
            assert_eq!(json!(parsed), current, "default for {keys:?}");
            continue;
        }
        // A development stamp reruns its own release's upgrade step, which
        // may supply the field again; only fields left missing must fail.
        let pointer: String = keys.iter().map(|key| format!("/{key}")).collect();
        if settings::FORMAT
            .upgrade(old.clone())
            .is_ok_and(|upgraded| upgraded.pointer(&pointer).is_some())
        {
            continue;
        }
        let original = serde_json::to_vec(&old).unwrap();
        fs::write(&path, &original).unwrap();
        assert!(
            settings::load(&path, true).is_err(),
            "accepted missing {keys:?}"
        );
        assert!(settings::save_fields(&path, &[("/sound/volume", json!(23))]).is_err());
        assert_eq!(fs::read(&path).unwrap(), original);
    }
}

#[test]
fn ai_override_settings_distinguish_zero_from_profiles_and_validate_ranges() {
    for (field, min, max) in [
        ("ai_consistency_override", 0, 10),
        ("ai_aggression_override", 1, 10),
    ] {
        for valid in [serde_json::Value::Null, json!(min), json!(max)] {
            let mut document = serde_json::to_value(settings::defaults().unwrap()).unwrap();
            document["game"][field] = valid;
            serde_json::from_value::<settings::GameSettings>(document)
                .unwrap()
                .validate()
                .unwrap();
        }
        for invalid in [json!(min - 1), json!(max + 1), json!(1.5), json!(true)] {
            let mut document = serde_json::to_value(settings::defaults().unwrap()).unwrap();
            document["game"][field] = invalid;
            let parsed = serde_json::from_value::<settings::GameSettings>(document);
            assert!(parsed.is_err() || parsed.unwrap().validate().is_err());
        }
    }
}

#[cfg(windows)]
#[test]
fn background_save_reuses_staged_file_and_recovers_when_lock_is_released() {
    use std::{
        os::windows::fs::OpenOptionsExt,
        time::{Duration, Instant},
    };
    let dir = Scratch::new();
    let path = dir.0.join("settings.json");
    settings::load(&path, true).unwrap();
    let original = fs::read(&path).unwrap();
    let reader = fs::OpenOptions::new()
        .read(true)
        .share_mode(0x1 | 0x2)
        .open(&path)
        .unwrap();
    let destination = path.clone();
    let mut task = reverserally_game::save_task::SaveTask::start(move || {
        settings::save_fields(&destination, &[("/sound/volume", json!(23))])
    })
    .unwrap();
    let deadline = Instant::now() + Duration::from_secs(3);
    let staged = loop {
        assert!(Instant::now() < deadline, "Save did not stage its file");
        assert!(task.poll().is_none());
        if let Some(entry) = fs::read_dir(&dir.0)
            .unwrap()
            .map(Result::unwrap)
            .find(|entry| entry.file_name().to_string_lossy().ends_with(".tmp"))
        {
            break entry.path();
        }
        std::thread::sleep(Duration::from_millis(1));
    };
    // Several retries occur while the original remains readable and intact.
    std::thread::sleep(Duration::from_millis(100));
    assert!(task.poll().is_none());
    assert!(staged.exists());
    assert_eq!(fs::read_dir(&dir.0).unwrap().count(), 2);
    assert_eq!(fs::read(&path).unwrap(), original);
    drop(reader);
    let deadline = Instant::now() + Duration::from_secs(7);
    let saved = loop {
        if let Some(result) = task.poll() {
            break result.unwrap();
        }
        assert!(
            Instant::now() < deadline,
            "Save did not complete after unlock"
        );
        std::thread::sleep(Duration::from_millis(1));
    };
    assert_eq!(saved.sound.volume, 23);
    assert_eq!(settings::read(&path).unwrap().sound.volume, 23);
    assert_eq!(saved.game.race_laps, 3);
    assert_eq!(fs::read_dir(&dir.0).unwrap().count(), 1);
    assert!(task.poll().is_none());
}

#[test]
fn point_awards_round_trip_limits_and_reject_excess_values() {
    let dir = Scratch::new();
    let path = dir.0.join("settings.json");
    let mut config = settings::load(&path, true).unwrap();
    config.sound.volume = 23;
    config.points.positions = [
        0, 1, 99, 100, 50, 75, 1, 2, 3, 4, 5, 100, 99, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 100,
    ];
    config.points.fastest_lap = 100;
    config.points.lead_lap = 100;
    config.points.most_laps_led = 100;
    config.points.pole = 100;
    settings::save(&path, &config).unwrap();
    let saved = settings::read(&path).unwrap();
    assert_eq!(saved.points, config.points);
    assert_eq!(saved.sound.volume, 23);
    let bytes = fs::read(&path).unwrap();
    for index in [11, 12, 23] {
        let mut invalid = config.clone();
        invalid.points.positions[index] = 101;
        assert!(settings::save(&path, &invalid).is_err());
        assert_eq!(fs::read(&path).unwrap(), bytes);
    }
    let mut invalid = config.clone();
    invalid.points.lead_lap = 101;
    assert!(settings::save(&path, &invalid).is_err());
    let mut invalid = config.clone();
    invalid.points.most_laps_led = 101;
    assert!(settings::save(&path, &invalid).is_err());
    let mut invalid = config.clone();
    invalid.points.pole = 101;
    assert!(settings::save(&path, &invalid).is_err());
    config.points.fastest_lap = 101;
    assert!(settings::save(&path, &config).is_err());
    assert_eq!(fs::read(&path).unwrap(), bytes);
}
