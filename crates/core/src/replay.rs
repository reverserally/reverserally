//! Native run verification; no external assets, worker or Python interpreter.
use anyhow::{Context, Result, ensure};
use reverserally_engine::{
    assets,
    physics::{persistence, world::World},
    recording::{self, Schema, Writer},
    reference::Field,
    session::{self, Session, observation::MAX_PLAYERS, transport},
};
use serde_json::{Value, json};
use std::{
    fs::File,
    io::{BufRead, BufReader},
    path::Path,
};

fn document(path: &Path) -> Result<Value> {
    Ok(serde_json::from_slice(&assets::records::read_bounded(
        path,
        64 * 1024 * 1024,
    )?)?)
}
fn line(input: &mut impl BufRead) -> Result<String> {
    let mut row = String::new();
    // Bound individual lines even when a malformed file is supplied.
    std::io::Read::take(input, 1024 * 1024).read_line(&mut row)?;
    ensure!(
        row.ends_with('\n'),
        "Missing, truncated or oversized log row"
    );
    Ok(row.trim_end_matches(['\r', '\n']).into())
}
/// The race context and recovered cars a diagnostic event applied.
fn applied_inputs(event: &Value) -> Result<(Option<transport::RaceContext>, Vec<String>)> {
    let context = serde_json::from_value(event["context"].clone())?;
    let recover = if event["recover"].is_null() {
        Vec::new()
    } else {
        serde_json::from_value(event["recover"].clone())?
    };
    Ok((context, recover))
}
fn end(input: &mut impl BufRead) -> Result<()> {
    ensure!(input.fill_buf()?.is_empty(), "Unexpected extra log rows");
    Ok(())
}
fn state(input: &mut impl BufRead, tick: u64, ids: &[String], frame: &Value) -> Result<()> {
    let frame = crate::bridge::Frame::parse(frame, ids)?;
    for (slot, id) in ids.iter().enumerate() {
        let row = line(input)?;
        let columns: Vec<_> = row.split(',').collect();
        ensure!(
            columns.len() == 34 && columns[0].parse::<u64>()? == tick && columns[1] == id,
            "State row identity differs at {tick}/{id}"
        );
        let mut expected = vec![tick as f64 * 0.01];
        expected.extend(frame.cars[slot].values());
        let c = frame.consumables[slot];
        expected.extend([
            f64::from(c.fuel_raw),
            f64::from(c.tyre_condition_raw),
            f64::from(c.damage_raw),
            c.runtime_mass,
            f64::from(frame.servicing[slot]),
            f64::from(c.pit_limiter),
        ]);
        for (i, (text, expected)) in columns[2..].iter().zip(expected).enumerate() {
            let actual: f64 = text.parse()?;
            ensure!(
                actual.is_finite() && actual.to_bits() == expected.to_bits(),
                "State field {} differs at {tick}/{id}: {actual} != {expected}",
                i + 2
            );
        }
    }
    Ok(())
}
fn manifest(path: &Path) -> Result<Value> {
    let m = document(&path.join("manifest.json"))?;
    ensure!(
        m["schema"] == 5
            && m["backend"] == "native-rust-v1"
            && m["status"] == "completed"
            && m["tick_hz"] == 100,
        "A completed native schema-5 run is required"
    );
    Ok(m)
}
pub fn verify(path: &Path, regenerate: bool) -> Result<()> {
    let m = manifest(path)?;
    let checkpoint = path.join(crate::simulation::INITIAL_CHECKPOINT);
    ensure!(
        session::Checkpoint::read(&checkpoint)?.sha256()? == m["initial_checkpoint_sha256"],
        "Initial checkpoint identity differs"
    );
    let mut session = Session::new(
        &json!({"resume_checkpoint":checkpoint,"no_scenery":true}),
        path,
    )?;
    session.generation = m["generation"].as_u64().context("Missing generation")?;
    let ids = session.world.ids.clone();
    ensure!(
        json!(ids) == m["physics"]["participant_ids"]
            && json!(session.metadata.initial_fingerprint) == m["physics"]["initial_fingerprint"],
        "Run launch identity differs"
    );
    let ticks = m["ticks"].as_u64().context("Missing ticks")?;
    let mut controls = BufReader::new(File::open(path.join("controls.csv"))?);
    let mut states = BufReader::new(File::open(path.join("states.csv"))?);
    let mut events = BufReader::new(File::open(path.join("applied-controls.jsonl"))?);
    ensure!(
        line(&mut controls)? == "tick,player,throttle,brake,left,right",
        "Unknown controls schema"
    );
    ensure!(
        line(&mut states)?
            == format!(
                "tick,player,time_seconds,{},fuel_raw,tyre_condition_raw,damage_raw,runtime_mass,servicing,pit_limiter",
                session::fields().join(",")
            ),
        "Unknown state schema"
    );
    let generation = session.generation;
    let (_, _, initial) = session.initialize(&json!({"no_scenery":true}))?;
    let (mut particles, mut scene) = (initial.particles, initial.scene);
    state(&mut states, 0, &ids, &session::frame(&session.world)?)?;
    for tick in 0..ticks {
        let mut input = [[0; 4]; MAX_PLAYERS];
        for (slot, id) in ids.iter().enumerate() {
            let row = line(&mut controls)?;
            let c: Vec<_> = row.split(',').collect();
            ensure!(
                c.len() == 6 && c[0].parse::<u64>()? == tick && c[1] == id,
                "Control row identity differs at {tick}/{id}"
            );
            for (key, text) in input[slot].iter_mut().zip(&c[2..]) {
                *key = text.parse()?;
            }
            ensure!(
                input[slot]
                    .into_iter()
                    .all(reverserally_engine::physics::controls::valid),
                "Invalid driving controls"
            );
        }
        let event: Value = serde_json::from_str(&line(&mut events)?)?;
        let (context, recover) = applied_inputs(&event)?;
        let recorded = (!regenerate)
            .then(|| transport::Applied::recorded_decisions(&event, &ids))
            .transpose()?;
        let response = session
            .step_diagnostic(
                transport::StepRequest {
                    id: tick + 2,
                    tick,
                    generation,
                    controls: &[input],
                    race_context: context.as_ref(),
                    recover: &recover,
                },
                recorded.as_ref().map(std::slice::from_ref),
            )
            .with_context(|| format!("Replay step {tick}"))?;
        ensure!(
            response.events[0].diagnostic() == event,
            "Applied decisions/context/contacts differ at tick {}",
            tick + 1
        );
        state(&mut states, tick + 1, &ids, &response.states[0])?;
        (particles, scene) = (response.particles, response.scene);
    }
    end(&mut states)?;
    end(&mut controls)?;
    end(&mut events)?;
    let expected: Vec<Field> = serde_json::from_value(document(&path.join("final-world.json"))?)?;
    let actual = persistence::capture(&session.world);
    ensure!(
        session::digest(&expected)? == m["final_world_sha256"] && expected == actual,
        "Full final world differs"
    );
    ensure!(
        assets::records::read_bounded(
            &path.join("final-material.bin"),
            reverserally_engine::terrain_data::MAX_SURFACE_CELLS
        )? == session.world.material.as_slice()
            && m["final_material_sha256"] == assets::sha256(&session.world.material),
        "Final material differs"
    );
    ensure!(
        m["final_vehicles_hex"]
            == json!(
                session
                    .world
                    .cars
                    .iter()
                    .map(|c| assets::hex(&c.state.raw))
                    .collect::<Vec<_>>()
            ),
        "Final car records differ"
    );
    for (file, key, value) in [
        (
            "final-particles.json",
            "particles",
            serde_json::to_value(&particles)?,
        ),
        ("final-scene.json", "scene", serde_json::to_value(&scene)?),
    ] {
        ensure!(document(&path.join(file))? == value, "Final {key} differs");
    }
    println!(
        "Verified {ticks} ticks, {} participants, every state and complete final world ({})",
        ids.len(),
        if regenerate {
            "regenerated AI"
        } else {
            "recorded AI"
        }
    );
    Ok(())
}
pub fn compare(left: &Path, right: &Path) -> Result<()> {
    if left.is_file() && right.is_file() {
        let mut a = reverserally_engine::recording::Reader::open(left)?;
        let mut b = reverserally_engine::recording::Reader::open(right)?;
        ensure!(
            !a.incomplete
                && !b.incomplete
                && a.ticks == b.ticks
                && a.schema.fields() == b.schema.fields(),
            "Replay durations or schemas differ"
        );
        for tick in 0..=a.ticks {
            a.seek(tick)?;
            b.seek(tick)?;
            ensure!(
                a.image == b.image && a.history == b.history,
                "Recorded world/race differ at {tick}"
            );
            if tick < a.ticks {
                let x = a.transition(tick)?;
                let y = b.transition(tick)?;
                ensure!(
                    x["input"] == y["input"] && x["applied"] == y["applied"],
                    "Recorded controls/decisions differ at {tick}"
                );
            }
        }
        println!(
            "Binary replays match: {} ticks, every complete world/race state and input/decision",
            a.ticks
        );
        return Ok(());
    }
    verify(left, true)?;
    verify(right, true)?;
    let a = manifest(left)?;
    let b = manifest(right)?;
    for key in [
        "ticks",
        "final_world_sha256",
        "final_material_sha256",
        "final_vehicles_hex",
    ] {
        ensure!(a[key] == b[key], "Run {key} differs");
    }
    ensure!(
        a["physics"]["initial_fingerprint"] == b["physics"]["initial_fingerprint"],
        "Initial worlds differ"
    );
    // Replay already checked every state. Equal ordered input/events plus initial
    // world makes the comparison explicit and detects controls that cancel out.
    for name in ["controls.csv", "applied-controls.jsonl", "states.csv"] {
        let mut a = BufReader::new(File::open(left.join(name))?);
        let mut b = BufReader::new(File::open(right.join(name))?);
        while !a.fill_buf()?.is_empty() {
            ensure!(line(&mut a)? == line(&mut b)?, "Run {name} differs");
        }
        end(&mut b)?;
    }
    println!("Runs match exactly");
    Ok(())
}

/// Share the ordinary replay format between live recording and verified director takes.
pub(crate) fn playback_writer(
    path: &Path,
    autosave: bool,
    world: &World,
    race: &Option<crate::race::Session>,
    ready: recording::stored::Launch,
    manifest: &Value,
    assets: Value,
) -> Result<(Schema, Writer)> {
    let schema = Schema::playback(world)?;
    let image = crate::race::recording::image(&schema, world, race)?;
    let roster = world
        .ids
        .iter()
        .zip(&world.cars)
        .map(|(id, car)| json!({"id": id, "definition_hex": assets::hex(&car.definition.raw)}))
        .collect::<Vec<_>>();
    let mut header = json!({
        "compatibility": recording::COMPATIBILITY,
        "observation_schema": 5,
        "race_history": crate::race::recording::history(race)?,
        "metadata": recording::stored::Manifest::capture(manifest)?,
        "roster": roster,
    });
    header["ready"] = serde_json::to_value(ready)?;
    header["assets"] = assets;
    let writer = Writer::playback_session(path, header, image, schema.clone(), autosave)?;
    Ok((schema, writer))
}

pub(crate) fn playback_event(
    input: Vec<[u8; 4]>,
    applied: &transport::Applied,
    pit_changed: bool,
    race: &Option<crate::race::Session>,
    event_count: usize,
) -> recording::PlaybackEvent {
    recording::PlaybackEvent {
        input,
        ids: applied.ids.clone(),
        decisions: applied
            .decisions
            .iter()
            .map(|d| d.as_ref().map(|d| (d.action, d.steering)))
            .collect(),
        contacts: applied.contacts.clone(),
        recover: applied.recover.clone(),
        auto_recover: applied.auto_recover.clone(),
        pit_changed,
        race: race.as_ref().map(|r| r.events[event_count..].to_vec()),
    }
}

pub fn verify_binary(path: &Path, regenerate: bool) -> Result<()> {
    if regenerate {
        return regenerate_binary(path, None, None);
    }
    let mut reader = recording::Reader::open_verified(path)?;
    let suffix = if reader.incomplete {
        " (incomplete prefix)"
    } else {
        ""
    };
    if reader.schema.is_view() {
        let origin = reader.observation(0)?.frame.source_tick;
        for tick in 0..=reader.ticks {
            reader.seek(tick)?;
            let frame = reader.observation_since(0, tick.saturating_sub(1))?.frame;
            ensure!(
                origin.checked_add(tick) == Some(frame.source_tick),
                "Replay source tick discontinuity at {tick}"
            );
            reader.schema.view_drivers(&reader.image)?;
            if tick < reader.ticks {
                let event = reader.transition(tick)?;
                let input: Vec<[u8; 4]> = serde_json::from_value(event["input"].clone())?;
                ensure!(
                    input.len() == frame.count
                        && input
                            .iter()
                            .flatten()
                            .copied()
                            .all(reverserally_engine::physics::controls::valid),
                    "Invalid replay input at {tick}"
                );
            }
        }
        println!(
            "Verified {} ticks: exact recorded car observations, AI diagnostics and container integrity{suffix}",
            reader.ticks,
        );
    } else {
        reader.seek(reader.ticks)?;
        reader.observation(0)?;
        println!(
            "Verified RRR container, keyframes and {} recorded transitions{suffix}",
            reader.ticks,
        );
    }
    Ok(())
}

/// Regenerate every tick of a diagnostic trace, optionally exporting contact
/// evidence and an ordinary replay. Only publish contacts on success.
pub fn regenerate_binary(
    path: &Path,
    mut contacts: Option<&mut dyn std::io::Write>,
    playback: Option<&Path>,
) -> Result<()> {
    let mut reader = recording::Reader::open_verified(path)?;
    ensure!(
        !reader.schema.is_view(),
        "Ordinary replays contain observations, not a resumable world; record with --diagnostic-replay for AI regeneration"
    );
    let mut live = Session::from_checkpoint(reader.continuation()?, &json!({}))?;
    let mut race = crate::race::recording::restore(
        reader.observation(0)?.race.clone(),
        None,
        &reader.history,
        &live.world.ids,
    )?;
    if let Some(r) = &race {
        r.validate(&live.world.ids)?;
    }
    let offset = race.as_ref().map_or(0, |r| r.elapsed_ticks);
    live.world.observe_scenery = contacts.is_some();
    live.initialize(&json!({"no_scenery":true}))?;
    let mut previous = crate::bridge::Frame::from_world(&live.world)?;
    let mut companion = if let Some(destination) = playback {
        ensure!(
            !reader.incomplete,
            "Cannot export an incomplete diagnostic take"
        );
        // The verification session has no scenery. Keep the filmed launch and
        // payload, including original visual assets and presentation settings.
        let (launch, payload) = session::Launch::from_stored(reader.header["ready"].clone())?;
        Some(playback_writer(
            destination,
            false,
            &live.world,
            &race,
            recording::stored::Launch::capture(&launch, &payload),
            &reader.header["metadata"],
            live.replay_assets(),
        )?)
    } else {
        None
    };
    // Reuse one multi-megabyte image buffer: a fresh allocation for every tick
    // cost more than encoding the world into it.
    let mut image = Vec::new();
    for tick in 0..reader.ticks {
        let event = reader.transition(tick)?;
        let keys: Vec<[u8; 4]> =
            serde_json::from_value(event["input"].clone()).context("Missing replay input")?;
        ensure!(
            keys.len() == live.world.ids.len(),
            "Replay input roster mismatch"
        );
        let mut input = [[0; 4]; MAX_PLAYERS];
        input[..keys.len()].copy_from_slice(&keys);
        let (context, recover) = applied_inputs(&event["applied"])?;
        let response = live.step_native(transport::StepRequest {
            id: tick + 2,
            tick,
            generation: 0,
            controls: &[input],
            race_context: context.as_ref(),
            recover: &recover,
        })?;
        ensure!(
            response.events[0].diagnostic() == event["applied"],
            "Regenerated decisions differ at tick {}",
            tick + 1
        );
        if let Some(output) = contacts.as_deref_mut() {
            let cars = &response.events[0].contacts;
            let scenery = &live.world.scenery_contacts;
            if !cars.is_empty() || !scenery.is_empty() {
                let row = json!({"tick": tick+1, "cars": cars, "scenery": scenery});
                writeln!(output, "{row}")?;
            }
        }
        let current = response.states[0];
        previous = previous.recovery_before(&current, &live.world.ids, &event["applied"]);
        let event_count = race.as_ref().map_or(0, |r| r.events.len());
        if let Some(r) = &mut race {
            r.observe(offset + tick + 1, &previous, &current);
        }
        reader.seek(tick + 1)?;
        image = reader.schema.capture_into(
            &live.world,
            &crate::race::recording::snapshot(&race),
            std::mem::take(&mut image),
        )?;
        ensure!(
            image == reader.image && crate::race::recording::history(&race)? == reader.history,
            "Complete world or race state differs at tick {}",
            tick + 1
        );
        if let Some((schema, writer)) = &mut companion {
            let observation = schema.capture_view(
                &live.world,
                &current,
                &crate::race::stored::snapshot(&race),
            )?;
            let event = playback_event(
                keys,
                &response.events[0],
                previous.servicing != current.servicing,
                &race,
                event_count,
            );
            writer.push_prepared(tick + 1, writer.prepare(observation)?, event, true)?;
        }
        previous = current;
    }
    if let Some((_, writer)) = companion {
        writer.finish("completed")?;
    }
    println!(
        "Verified {} ticks: regenerated AI, complete world and race state match every recorded tick",
        reader.ticks
    );
    #[cfg(feature = "ai-profile")]
    reverserally_engine::ai_profile::write(&json!({
        "mode": "headless-replay-regeneration",
        "status": "complete",
        // The short revision; only the final package's build script knows it.
        "build_version": reverserally_engine::release::GIT_SHA
            .get(..7)
            .unwrap_or(reverserally_engine::release::GIT_SHA),
    }))?;
    Ok(())
}

/// One-way import through the compatible native engine. Never modifies the source.
pub fn import(path: &Path, destination: &Path, diagnostic: bool) -> Result<()> {
    verify(path, true)?;
    ensure!(
        !destination.exists() && !destination.with_extension("rrr.partial").exists(),
        "Replay destination exists"
    );
    let mut metadata = manifest(path)?;
    let ticks = metadata["ticks"].as_u64().context("Missing ticks")?;
    let laps = metadata["physics"]["launch_options"]["laps"]
        .as_u64()
        .or_else(|| metadata["race"]["racers"][0]["target_laps"].as_u64())
        .map(|x| x as u32);
    metadata["recording"] = json!("rrr");
    metadata["diagnostic_replay"] = json!(diagnostic);
    metadata["mode"] = json!("headless");
    // Importing existing observations must not gather the same laps again.
    metadata
        .as_object_mut()
        .expect("the checked manifest is an object")
        .remove("lap_database_path");
    let (bridge, ready) = crate::bridge::Bridge::start(
        path,
        json!({"resume_checkpoint":path.join(crate::simulation::INITIAL_CHECKPOINT)}),
    )?;
    let ids = bridge.ids.clone();
    let mut sim = crate::simulation::Simulation::new(
        bridge,
        ready,
        destination,
        metadata,
        Some(ticks),
        laps,
    )?;
    let mut controls = BufReader::new(File::open(path.join("controls.csv"))?);
    line(&mut controls)?;
    let mut states = BufReader::new(File::open(path.join("states.csv"))?);
    line(&mut states)?;
    state(&mut states, 0, &ids, &session::frame(sim.bridge.world()?)?)?;
    let mut events = BufReader::new(File::open(path.join("applied-controls.jsonl"))?);
    let mut frames = Vec::new();
    for t in 0..ticks {
        let mut frame = [[0; 4]; crate::bridge::MAX_PLAYERS];
        for (i, id) in ids.iter().enumerate() {
            let row = line(&mut controls)?;
            let c: Vec<_> = row.split(',').collect();
            ensure!(
                c.len() == 6 && c[0].parse::<u64>()? == t && c[1] == id,
                "Invalid source controls"
            );
            for (j, key) in frame[i].iter_mut().enumerate() {
                *key = c[j + 2].parse()?;
            }
        }
        frames.push(frame);
    }
    sim.script = Some(frames);
    for tick in 1..=ticks {
        let event: Value = serde_json::from_str(&line(&mut events)?)?;
        sim.queue_recorded_recovery(&event)?;
        sim.advance(1, [[0; 4]; crate::bridge::MAX_PLAYERS])?;
        state(
            &mut states,
            tick,
            &ids,
            &session::frame(sim.bridge.world()?)?,
        )?;
        ensure!(
            sim.bridge.events[0].diagnostic() == event,
            "Import decision/context mismatch at {tick}"
        );
        ensure!(
            sim.recording_error.is_none(),
            "Replay import writer failed: {:?}",
            sim.recording_error
        );
    }
    let expected: Vec<Field> = serde_json::from_value(document(&path.join("final-world.json"))?)?;
    ensure!(
        persistence::capture(sim.bridge.world()?) == expected,
        "Imported final world differs"
    );
    sim.finish("completed", None)?;
    ensure!(
        sim.recording_error.is_none(),
        "Replay import failed: {:?}",
        sim.recording_error
    );
    println!(
        "Imported {ticks} verified ticks to {}",
        destination.display()
    );
    Ok(())
}
