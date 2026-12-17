//! Assemble the release catalog and native comparison fixture on the build host.
use super::spike;

pub(super) fn build() -> anyhow::Result<()> {
    use serde_json::json;
    use std::path::Path;
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    let [flag, path] = args.as_slice() else {
        anyhow::bail!("Usage: wasm-spike (--package | --verify) NEW_DIRECTORY");
    };
    if flag == "--verify-save" {
        return verify_save(Path::new(path));
    }
    anyhow::ensure!(
        flag == "--package" || flag == "--verify",
        "Usage: wasm-spike (--package | --verify) NEW_DIRECTORY"
    );
    let directory = Path::new(path);
    std::fs::create_dir(directory)?;
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    image::open(root.join("resources/app-icon.png"))?
        .thumbnail(128, 128)
        .save(directory.join("app-icon.png"))?;
    let assets = directory.join("assets");
    reverserally_game::assets::distribution::copy_distribution(&root.join("assets"), &assets)?;
    let mut catalog = reverserally_game::assets::catalog::catalog(
        &assets.join("cars"),
        &assets.join("tracks"),
        None,
        None,
    );
    anyhow::ensure!(
        catalog["warnings"] == json!([]),
        "Bundled catalog: {}",
        catalog["warnings"]
    );
    let base = std::fs::canonicalize(directory)?;
    catalog["database_version"] = json!(reverserally_game::lap_database::schema::stamp().code());
    catalog["hd_car_textures"] = json!(reverserally_game::assets::car_hd::TEXTURES);
    catalog["build"] = json!(concat!(
        env!("CARGO_PKG_VERSION"),
        "+",
        env!("GAME_GIT_REVISION")
    ));
    let base = reverserally_game::assets::display_path(&base);
    for key in ["cars", "tracks"] {
        for entry in catalog[key].as_array_mut().unwrap() {
            anyhow::ensure!(
                entry.get("error").is_none(),
                "Invalid bundled asset: {entry}"
            );
            let relative = Path::new(entry["path"].as_str().unwrap())
                .strip_prefix(&base)?
                .to_owned();
            if key == "tracks" {
                let bytes = reverserally_game::assets::records::read_bounded(
                    &directory.join(&relative),
                    reverserally_game::assets::track::MAX_SIZE,
                )?;
                let mut track = reverserally_game::assets::track::Track::decode(&bytes)?;
                let route: Vec<[f32; 2]> = if let Some(native) = &track.gr2 {
                    native.racing.clone()
                } else {
                    track.ai_line.iter().map(|p| p.map(f32::from)).collect()
                };
                entry["route"] = json!(route);
                entry["meters"] = json!(track.ai_track_length());
                entry["author"] = json!(track.author);
                // Forecast workers help only the GR2 planner.
                entry["gr2"] = json!(track.gr2.is_some());
                entry["course"] = json!(track.course_sha256());
                track.reversed = true;
                entry["reverse_course"] = json!(track.course_sha256());
            }
            entry["path"] = json!(relative.to_string_lossy().replace('\\', "/"));
        }
    }
    std::fs::write(
        directory.join("catalog.json"),
        serde_json::to_vec(&catalog)?,
    )?;
    if flag == "--verify" {
        write_reference(root, &directory.join("fixture.bin"))?;
    }
    Ok(())
}

fn write_reference(root: &std::path::Path, output: &std::path::Path) -> anyhow::Result<()> {
    use reverserally_game::{session::Session, settings::GameSettings};
    use serde_json::json;
    let options = json!({
        "track": root.join("assets/tracks/RR/Aragon.track"),
        "car": root.join("assets/cars/RR/ReverseRally.car"), "car_index": 0,
        "palette": root.join("assets/palettes/RR/ReverseRally.pal"),
        "benchmark_cars": 4, "benchmark_human": true, "benchmark_skill": 90,
        "benchmark_consumables": GameSettings::default().consumables,
        "laps": 3, "seed": 0, "scenery_cache": "off"
    });
    let mut settings = GameSettings::default();
    settings.game.ai_skill_mode = reverserally_game::ai_skills::Mode::Fixed;
    let session = Session::with_settings(&options, root, settings)?;
    let (mut launch, payload) = session.launch(&options)?;
    let mut checkpoint = session.checkpoint()?;
    let palette = checkpoint.palette.clone();
    // Distinguish the human and AI visually without consuming world RNG.
    for (slot, color) in [
        [255, 110, 26],
        [65, 145, 240],
        [245, 210, 65],
        [185, 90, 225],
    ]
    .into_iter()
    .enumerate()
    {
        let mut driver = session.metadata.roster[slot].clone();
        driver.primary_color = Some(color);
        launch.visuals.insert(
            driver.id.clone(),
            reverserally_game::assets::visual::car(
                &driver,
                &palette,
                &reverserally_game::release::stamp(reverserally_game::session::PHYSICS).to_string(),
            )?,
        );
    }
    let mut run = spike::Run::new(&checkpoint, &launch, &payload)?;
    run.step_script()?;
    // The downloadable fixture must not publish this checkout's absolute path.
    let root = root.to_string_lossy();
    let expected = run.state_digest()?;
    fn scrub(value: &mut serde_json::Value, root: &str) {
        match value {
            serde_json::Value::String(s) => *s = s.replace(root, "bundled"),
            serde_json::Value::Array(a) => a.iter_mut().for_each(|v| scrub(v, root)),
            serde_json::Value::Object(o) => o.values_mut().for_each(|v| scrub(v, root)),
            _ => (),
        }
    }
    // Any metadata string may name an asset path. Keep one HD model table
    // shared between the checkpoint and launch, as before scrubbing.
    let shared_models =
        std::sync::Arc::ptr_eq(&checkpoint.metadata.hd_models, &launch.metadata.hd_models);
    for metadata in [&mut checkpoint.metadata, &mut launch.metadata] {
        let mut value = serde_json::to_value(&*metadata)?;
        scrub(&mut value, &root);
        *metadata = serde_json::from_value(value)?;
    }
    if shared_models {
        launch.metadata.hd_models = checkpoint.metadata.hd_models.clone();
    }
    let bundled = |path: &mut String| *path = path.replace(&*root, "bundled");
    bundled(&mut checkpoint.palette.source);
    bundled(&mut launch.track.source);
    bundled(&mut launch.track.palette_source);
    for visual in launch.visuals.values_mut() {
        bundled(&mut visual.palette_source);
        if let Some(source) = &mut visual.source {
            bundled(source);
        }
    }
    let package = spike::Package {
        checkpoint,
        launch,
        payload,
        expected: Some(expected),
        awards: Default::default(),
        model: reverserally_game::release::SOURCES.into(),
    };
    let bytes = package.encode()?;
    // Refuse accidental replacement of unrelated data.
    use std::io::Write;
    std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(output)?
        .write_all(&bytes)?;
    println!(
        "Prepared four-car Aragon fixture and {}-tick full-state reference: {}",
        spike::PARITY_TICKS,
        output.display()
    );
    Ok(())
}

/// Compare a browser save downloaded at an Auto race's briefing with the
/// desktop readers. The new session has no laps of its own yet.
fn verify_save(path: &std::path::Path) -> anyhow::Result<()> {
    use anyhow::{Context as _, ensure};
    use reverserally_game::{ai_pace, ai_skills::Assignment, lap_database};
    let db =
        rusqlite::Connection::open_with_flags(path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    let raw: String = db.query_row(
        "SELECT context_json FROM sessions WHERE mode='race'
        ORDER BY started_unix_ms DESC,id DESC LIMIT 1",
        [],
        |row| row.get(0),
    )?;
    let context: lap_database::Context = serde_json::from_str(&raw)?;
    let metadata = context
        .physics
        .metadata()
        .context("Missing session metadata")?;
    let captured = &metadata.ai_skill_assignment;
    let adaptive = captured
        .adaptive
        .as_ref()
        .context("Expected an Auto race")?;
    let human = &metadata.roster[0];
    let profile = human.profile_id.as_ref().context("Missing profile")?;
    let laps = ai_pace::load(path, profile)?;
    let (baseline, resolution) = ai_pace::estimate(
        &laps,
        Some(profile.clone()),
        &ai_pace::Query {
            track: &context.track_sha256,
            car: &human.definition_sha256,
            configured_baseline: adaptive.configured_baseline,
            challenge: adaptive.challenge,
        },
    );
    let game = reverserally_game::settings::Game {
        ai_skill_mode: captured.mode,
        ai_dynamic_baseline: adaptive.configured_baseline,
        ai_dynamic_baseline_mode: reverserally_game::ai_skills::BaselineMode::Auto,
        ai_challenge: adaptive.challenge,
        ai_race_adjustment: adaptive.adjustment,
        ai_dynamic_range: captured.range,
        ai_catch_up: captured.catch_up,
        ..Default::default()
    };
    let mut roster = metadata.roster.clone();
    for driver in &mut roster {
        driver.skill = driver.profile_skill;
    }
    let mut native = Assignment::new(&roster, &game, captured.seed)?;
    native.resolve(baseline, resolution, false)?;
    ensure!(
        &native == captured,
        "Browser and desktop resolved different AI assignments"
    );
    let records = if metadata.launch_options.reverse_track {
        lap_database::records::read_reverse(path, &context.track_sha256)?
    } else {
        lap_database::records::read_gr2(path, &context.track_sha256)?
    };
    ensure!(
        records.best() == context.official_record.as_ref(),
        "Browser and desktop records differ"
    );
    println!("Desktop matched the browser's record and complete Auto skill assignment.");
    Ok(())
}
