//! Reproducible solo-driving assessment using production physics and race gates.
use anyhow::{Context, Result, ensure};
use clap::Parser;
use reverserally_game::physics::gr2_ai::corridor;
use reverserally_game::{
    assets::{self, car, track::Track},
    physics::{
        step,
        world::{Participant, World},
    },
    session,
};
use serde_json::json;
use std::{collections::BTreeMap, fs, io::Write, path::PathBuf};

#[derive(Default, serde::Serialize)]
struct BoundaryStats {
    measured_ticks: u64,
    outside_ticks: u64,
    episodes: u64,
    longest_outside_ticks: u64,
    max_excursion: f32,
    minimum_clearance: Option<f32>,
    safety_active_ticks: u64,
    #[serde(skip)]
    streak: u64,
}
impl BoundaryStats {
    fn observe(&mut self, clearance: f32, active: bool) {
        self.measured_ticks += 1;
        self.safety_active_ticks += u64::from(active);
        self.minimum_clearance = Some(
            self.minimum_clearance
                .map_or(clearance, |m| m.min(clearance)),
        );
        self.max_excursion = self.max_excursion.max(-clearance);
        // Two centimetres suppress only numerical/segment approximation noise.
        if clearance < -0.02 {
            self.outside_ticks += 1;
            if self.streak == 0 {
                self.episodes += 1;
            }
            self.streak += 1;
            self.longest_outside_ticks = self.longest_outside_ticks.max(self.streak);
        } else {
            self.streak = 0;
        }
    }
}

// Reuse the game's actual swept-gate race observer without constructing presentation.
use reverserally_core::race;

#[derive(Parser)]
struct Args {
    #[arg(long, value_enum, default_value = "gr2")]
    ai_module: reverserally_game::physics::ai_module::AiModule,
    #[arg(long, default_value = "assets/tracks/RR")]
    track_root: PathBuf,
    #[arg(long)]
    reverse_track: bool,
    /// Explicit format selection for comparisons against original GR1 tracks.
    #[arg(long, value_parser = ["track", "trk"], default_value = "track")]
    track_extension: String,
    #[arg(long)]
    output: PathBuf,
    #[arg(long, default_value = "assets/cars/RR/ReverseRally.car")]
    car: PathBuf,
    #[arg(long, default_value_t = 0)]
    car_index: usize,
    /// AI skill, including the shared above-100 vehicle authority boost.
    #[arg(long, default_value_t = 100, value_parser = clap::value_parser!(u8).range(0..=200))]
    skill: u8,
    /// GR2 consistency; 10 disables deliberate driving mistakes.
    #[arg(long, default_value_t = 10, value_parser = clap::value_parser!(u8).range(0..=10))]
    consistency: u8,
    #[arg(long, default_value_t = 0)]
    seed: u32,
    /// Fixed observed conditions; wetness still evolves through production weather.
    #[arg(long, default_value = "clear", value_parser = ["clear", "light-rain", "moderate-rain", "heavy-rain"])]
    weather: String,
    /// Override initial global water for residual-water and compound checks, 0..=1.
    #[arg(long)]
    initial_wetness: Option<f32>,
    #[arg(long, default_value = "auto", value_parser = ["auto", "dry", "wet"])]
    tyres: String,
    #[arg(long, default_value_t = 30000)]
    ticks: u64,
    #[arg(long, default_value_t = 11)]
    laps: u32,
    /// Return failure after preserving reports if any track misses the lap target.
    #[arg(long)]
    require_complete: bool,
    /// Export read-only planner choices at exact fixed ticks, outside live AI work.
    #[arg(long, value_delimiter = ',')]
    inspect_at: Vec<u64>,
    #[arg(long, default_value_t = 0)]
    fuel_use: u8,
    #[arg(long, default_value_t = 0)]
    tyre_wear: u8,
    #[arg(long, default_value_t = 0)]
    damage: u8,
    /// Verify full-world checkpoint, recorded decisions and rewind across each pit phase.
    #[arg(long)]
    verify_pits: bool,
    #[arg(
        long,
        value_delimiter = ',',
        default_value = "Aragon,Cadwell_Park,Mandalika,Sokol,Termas,Al-Mahayda-RR"
    )]
    tracks: Vec<String>,
}

fn main() -> Result<()> {
    let args = Args::parse();
    ensure!(
        args.initial_wetness
            .is_none_or(|v| v.is_finite() && (0. ..=1.).contains(&v)),
        "Initial wetness must be finite and within 0..=1"
    );
    ensure!(!args.output.exists(), "Assessment output already exists");
    fs::create_dir_all(&args.output)?;
    let pack = fs::read(&args.car)?;
    let cars = car::decode_pack(&pack)?;
    let car = cars.get(args.car_index).context("Car index outside pack")?;
    let mut reports = Vec::new();
    for name in &args.tracks {
        ensure!(
            !name.contains(['/', '\\', '.']),
            "Expected a track basename without extension"
        );
        let filename = format!("{name}.{}", args.track_extension);
        let bytes = fs::read(args.track_root.join(&filename))?;
        // Keep an immutable copy beside the evidence; never run record writes on originals.
        fs::write(args.output.join(filename), &bytes)?;
        let result = (|| -> Result<_> {
            let mut track = Track::decode(&bytes)?;
            if args.reverse_track {
                track.reverse()?;
            }
            let line: Vec<[f64; 2]> = track.gr2.as_ref().map_or_else(
                || {
                    track
                        .ai_line
                        .iter()
                        .map(|p| p.map(|v| f64::from(v) * f64::from(track.size) / 1024.))
                        .collect()
                },
                |g| g.racing.iter().map(|p| p.map(f64::from)).collect(),
            );
            let length: f64 = line
                .iter()
                .zip(line.iter().cycle().skip(1))
                .map(|(a, b)| (b[0] - a[0]).hypot(b[1] - a[1]))
                .sum();
            // Sparse GR2 nodes are curve anchors, not straight road segments.
            // Report the controller's unadjusted interpretation separately so
            // comparisons do not mistake sparse chords for a shorter layout.
            let reference = track.gr2.as_ref().map(|g| {
                match reverserally_game::physics::gr2_ai::Route::new(&g.racing, &g.racing_guidance) {
                    Ok(r) => json!({"line":r.samples.iter().map(|s|s.position).collect::<Vec<_>>(),"length":r.length}),
                    Err(e) => json!({"error":format!("{e:#}")}),
                }
            });
            session::write_new(
                &args.output.join(format!("{name}-layout.json")),
                &json!({"track":name,"track_sha256":assets::sha256(&bytes),"course_sha256":track.course_sha256(),"reverse_track":track.reversed,"format":if track.gr2.is_some(){"gr2"}else{"gr1"},"world_size":track.size,"author":track.author,"description":track.description,"authored_line":line,"authored_line_length":length,"gr2_reference":reference,"gates":track.checkpoints_world()}),
            )?;
            let mut world = World::construct(
                &track,
                &[Participant {
                    id: "Player".into(),
                    car: car.clone(),
                    skill: Some(args.skill),
                }],
                args.seed,
                reverserally_game::physics::world::Settings {
                    fuel_use: args.fuel_use,
                    tyre_wear: args.tyre_wear,
                    damage: args.damage,
                    ..Default::default()
                },
                0,
                Some(args.laps as u16),
                false,
            )?;
            world.observe_scenery = true;
            let preset = match args.weather.as_str() {
                "light-rain" => reverserally_game::weather::Preset::LightRain,
                "moderate-rain" => reverserally_game::weather::Preset::ModerateRain,
                "heavy-rain" => reverserally_game::weather::Preset::HeavyRain,
                _ => reverserally_game::weather::Preset::Clear,
            };
            world.weather.set_preset(preset);
            world.wetness = args
                .initial_wetness
                .unwrap_or(world.weather.rain.initial_wetness());
            for slot in 0..world.cars.len() {
                let wet = match args.tyres.as_str() {
                    "wet" => true,
                    "dry" => false,
                    _ => {
                        reverserally_game::physics::tyres::grid_wet(&world.cars[slot], slot, &world)
                    }
                };
                world.tyres[slot] = reverserally_game::physics::tyres::State {
                    wet,
                    service_wet: wet,
                    hold: 0,
                    confirm: 0,
                };
            }
            reverserally_game::physics::ai_module::select(&mut world, &track, args.ai_module)?;
            reverserally_game::physics::gr2_ai::consistency::configure(
                &mut world,
                &[args.consistency],
                u64::from(args.seed),
            )?;
            let surface_at = |world: &World, position: [f32; 2]| {
                let side = world.surface_side();
                let x = (position[0] / world.drawing.cell).clamp(0., (side - 1) as f32) as usize;
                let z = (position[1] / world.drawing.cell).clamp(0., (side - 1) as f32) as usize;
                world.material[z * side + x]
            };
            if let Some(ai) = &world.gr2_ai {
                if let Some(pit) = ai.pits.first() {
                    session::write_new(
                        &args.output.join(format!("{name}-pits.json")),
                        &json!({"path":pit.lane.samples.iter().map(|s|s.position).collect::<Vec<_>>(),"corridor":pit.lane.corridor,"entry":pit.entry,"exit":pit.exit,"crews":world.pits.iter().zip(&pit.crews).map(|(p,s)|json!({"position":p.vec(0x16c),"axis":p.vec(0x178),"progress":s})).collect::<Vec<_>>()}),
                    )?;
                }
                let objects: Vec<_> = world
                    .objects
                    .iter()
                    .enumerate()
                    .filter(|(_, o)| o.raw[0] == 9)
                    .map(|(i, o)| json!({"index":i,"position":o.vec(4)}))
                    .collect();
                session::write_new(
                    &args.output.join(format!("{name}-geometry.json")),
                    &json!({"corridor":ai.route.corridor,"path":ai.route.samples.iter().map(|s|s.position).collect::<Vec<_>>(),"point_scenery":objects,"car_grip":(0..14).map(|i|world.cars[0].param(0x2c+4*i)).collect::<Vec<_>>(),"profile":ai.route.samples.iter().map(|s|json!({"s":s.distance,"curvature":s.curvature,"cut_room":s.cut_room,"crest":s.crest,"clearance":s.clearance,"surface":surface_at(&world,s.position),"height":world.heightmap.height([s.position[0],0.,s.position[1]],true)})).collect::<Vec<_>>() }),
                )?;
            }
            let p = world.cars[0].state.vec(0x58);
            let mut race = race::Race::new(
                &reverserally_game::assets::visual::TrackView::geometry(&track),
                args.laps,
                [p[0] as f64, p[2] as f64],
                65535,
            )?;
            let mut trace = std::io::BufWriter::new(fs::File::create(
                args.output.join(format!("{name}.jsonl")),
            )?);
            let mut traction = std::io::BufWriter::new(fs::File::create(
                args.output.join(format!("{name}-traction.jsonl")),
            )?);
            let mut incidents = Vec::new();
            let mut last_contact = BTreeMap::<usize, u64>::new();
            let mut contact_ticks = 0;
            let mut significant = 0;
            let mut error = None;
            let mut opening_boundary = BoundaryStats::default();
            let mut full_lap_boundary = BoundaryStats::default();
            let mut pit_boundary = BoundaryStats::default();
            let mut limited_ticks = 0u64;
            let mut phase_ticks = BTreeMap::<String, u64>::new();
            let mut checked_phases = std::collections::BTreeSet::new();
            let mut fuel_added = 0u64;
            let mut tyres_added = 0u64;
            let mut damage_repaired = 0u64;
            let mut stuck_events = 0u64;
            let mut previously_stuck = false;
            let mut lap_phases = Vec::new();
            let mut phases = std::collections::BTreeSet::new();
            let mut lap_distances = Vec::new();
            let mut distance = 0.;
            let mut previous_mistake =
                reverserally_game::physics::gr2_ai::consistency::Mistake::None;
            let mut previous_throttle = false;
            for _ in 0..args.ticks {
                let opening_lap = race.lap_ticks.is_empty();
                let before = world.cars[0].state.vec(0x58);
                let consumables = [0xe0, 0xde, 0xe2].map(|o| world.cars[0].state.u16(o));
                if args.verify_pits
                    && let Some(ai) = &world.gr2_ai
                {
                    let phase = format!("{:?}", ai.drivers[0].pit.phase);
                    if checked_phases.insert(phase) {
                        verify_pit_continuation(&world, &race)?;
                    }
                }
                if let Err(e) = step::advance(&mut world, &[[false; 4]]) {
                    error = Some(e.to_string());
                    break;
                }
                let after = world.cars[0].state.vec(0x58);
                limited_ticks += u64::from(world.cars[0].state.raw[0xd8] == 1);
                let stuck =
                    reverserally_game::physics::recovery::stalled_ai(&mut world).contains(&0);
                stuck_events += u64::from(stuck && !previously_stuck);
                previously_stuck = stuck;
                fuel_added +=
                    u64::from(world.cars[0].state.u16(0xe0).saturating_sub(consumables[0]));
                tyres_added +=
                    u64::from(world.cars[0].state.u16(0xde).saturating_sub(consumables[1]));
                damage_repaired +=
                    u64::from(consumables[2].saturating_sub(world.cars[0].state.u16(0xe2)));
                let phase = world.gr2_ai.as_ref().map_or("Racing".to_owned(), |ai| {
                    format!("{:?}", ai.drivers[0].pit.phase)
                });
                *phase_ticks.entry(phase.clone()).or_default() += 1;
                phases.insert(phase.clone());
                distance += f64::from(after[0] - before[0]).hypot(f64::from(after[2] - before[2]));
                let footprint = corridor::footprint(&world.cars[0]);
                let clearance = world.gr2_ai.as_ref().map(|ai| ai.clearance(0, &footprint));
                if let Some(c) = clearance {
                    let active = world
                        .gr2_ai
                        .as_ref()
                        .is_some_and(|ai| ai.drivers[0].boundary_active);
                    if phase != "Racing" {
                        pit_boundary.observe(c, active);
                    } else if opening_lap {
                        opening_boundary.observe(c, active);
                    } else {
                        full_lap_boundary.observe(c, active);
                    }
                }
                race.observe(
                    world.tick,
                    [before[0] as f64, before[2] as f64],
                    [after[0] as f64, after[2] as f64],
                );
                world.cars[0]
                    .state
                    .set_u16(0xd4, race.lap_ticks.len() as u16);
                world.leader_lap = race.lap_ticks.len() as u16;
                if args.inspect_at.contains(&world.tick) {
                    session::write_new(
                        &args
                            .output
                            .join(format!("{name}-planner-{}.json", world.tick)),
                        &reverserally_game::physics::gr2_ai::inspect_planner(&world, 0)?,
                    )?;
                }
                if race.lap_ticks.len() > lap_distances.len() {
                    lap_distances.push(distance);
                    lap_phases.push(std::mem::take(&mut phases));
                    distance = 0.;
                }
                if !world.scenery_contacts.is_empty() {
                    contact_ticks += 1;
                }
                for c in &world.scenery_contacts {
                    let major = c.impact || c.velocity_change >= 2.0 || c.correction >= 0.25;
                    if major {
                        significant += 1;
                    }
                    if last_contact
                        .get(&c.object)
                        .is_none_or(|&t| world.tick - t > 50)
                    {
                        incidents.push(
                            json!({"tick":world.tick,"lap":race.lap_ticks.len()+1,"contact":c}),
                        );
                    }
                    last_contact.insert(c.object, world.tick);
                }
                // Controls were chosen at the preceding boundary. Capture every
                // transition, including lapses shorter than the 10 Hz trace cadence.
                let mistake = world.gr2_ai.as_ref().map_or(
                    reverserally_game::physics::gr2_ai::consistency::Mistake::None,
                    |ai| ai.drivers[0].consistency.active(world.tick - 1),
                );
                let mistake_changed = mistake != previous_mistake;
                previous_mistake = mistake;
                let throttle = world.ai_applied[0].is_some_and(|(action, _)| action > 1);
                let throttle_changed = throttle != previous_throttle;
                previous_throttle = throttle;
                if world.tick % 10 == 0
                    || throttle_changed
                    || mistake_changed
                    || race.complete()
                    || !world.scenery_contacts.is_empty()
                    || clearance.is_some_and(|c| c < -0.02)
                {
                    let car = &world.cars[0];
                    let materials: [u8; 4] = std::array::from_fn(|i| {
                        let p = car.point(i);
                        surface_at(&world, [p[0], p[2]])
                    });
                    writeln!(
                        traction,
                        "{}",
                        json!({"tick":world.tick,"body_material":surface_at(&world,[after[0],after[2]]),"wheel_materials":materials,"wheel_flags":&car.state.raw[0xe4..0xe8],"support_loads":(0..5).map(|i|car.state.get(0xa4+4*i)).collect::<Vec<_>>(),"steering_authority":car.state.get(0xcc)})
                    )?;
                    writeln!(
                        trace,
                        "{}",
                        json!({"tick":world.tick,"mistake":mistake,"position":after,"velocity":world.cars[0].state.vec(0x64),"forward":world.cars[0].basis(2),"gate":race.next_gate,"laps":race.lap_ticks.len(),"controls":world.ai_applied[0],"gr2":world.gr2_ai.as_ref().map(|ai| &ai.drivers[0]),"pit_limiter":world.cars[0].state.raw[0xd8] == 1,"fuel":world.cars[0].state.u16(0xe0),"tyres":world.cars[0].state.u16(0xde),"damage":world.cars[0].state.u16(0xe2),"contacts":world.scenery_contacts,"footprint":footprint.as_slice(),"boundary_clearance":clearance})
                    )?;
                }
                if race.complete() {
                    break;
                }
            }
            trace.flush()?;
            traction.flush()?;
            Ok(
                json!({"track":name,"track_sha256":assets::sha256(&bytes),"course_sha256":track.course_sha256(),"reverse_track":track.reversed,"ticks":world.tick,"completed_laps":race.lap_ticks.len(),"lap_ticks":race.lap_ticks,"lap_distances":lap_distances,"lap_phases":lap_phases,"phase_ticks":phase_ticks,"verified_phases":checked_phases,"pit":world.gr2_ai.as_ref().map(|ai|&ai.drivers[0].pit),"fuel_added":fuel_added,"tyres_added":tyres_added,"damage_repaired":damage_repaired,"stuck_events":stuck_events,"limited_ticks":limited_ticks,"limiter_polygons":world.limiter_polygons.iter().map(|p|p.vertices()).collect::<Vec<_>>(),"pit_boundary":pit_boundary,"next_gate":race.next_gate,"gate_count":race.gate_count(),"contact_ticks":contact_ticks,"significant_contact_ticks":significant,"incidents":incidents,"opening_boundary":opening_boundary,"full_lap_boundary":full_lap_boundary,"error":error}),
            )
        })();
        let report = match result {
            Ok(r) => r,
            Err(e) => json!({"track":name,"error":format!("{e:#}")}),
        };
        eprintln!(
            "{name}: laps={} contacts={} significant={} outside={} max={} error={}",
            report["completed_laps"],
            report["contact_ticks"],
            report["significant_contact_ticks"],
            report["full_lap_boundary"]["outside_ticks"],
            report["full_lap_boundary"]["max_excursion"],
            report["error"]
        );
        reports.push(report);
        session::write_new(
            &args.output.join(format!("{name}-report.json")),
            reports.last().unwrap(),
        )?;
    }
    session::write_new(
        &args.output.join("report.json"),
        &json!({"schema":"gr2-solo-assessment-v6","model":reverserally_game::release::IDENTITY,"reverse_track":args.reverse_track,"track_extension":args.track_extension,"ai_module":args.ai_module,"car":car.name,"car_estimates":reverserally_game::car_performance::estimate(car),"car_pack_sha256":assets::sha256(&pack),"car_index":args.car_index,"seed":args.seed,"weather":args.weather,"initial_wetness":args.initial_wetness,"tyres":args.tyres,"skill":args.skill,"consistency":args.consistency,"consumables":{"fuel_use":args.fuel_use,"tyre_wear":args.tyre_wear,"damage":args.damage},"recovery":false,"tick_limit":args.ticks,"lap_target":args.laps,"reports":reports}),
    )?;
    if args.require_complete {
        ensure!(
            reports.iter().all(|report| report["error"].is_null()
                && report["completed_laps"].as_u64() == Some(u64::from(args.laps))),
            "Assessment incomplete; preserved reports in {}",
            args.output.display()
        );
    }
    Ok(())
}

fn verify_pit_continuation(world: &World, race: &race::Race) -> Result<()> {
    use reverserally_game::{physics::persistence, recording::Schema};
    let schema = Schema::new(world);
    let race_json = serde_json::to_value(race)?;
    let image = schema.capture(world, &race_json)?;
    let (fields, restored_race) = schema.decode_binary(&image)?;
    let mut restored = persistence::restore_binary(world, fields)?;
    ensure!(restored_race == race_json, "Pit checkpoint race differs");
    let mut recorded = persistence::restore_binary(world, world.fields())?;
    let mut expected = world.clone();
    let mut history = reverserally_game::recording::rewind::History::new(
        reverserally_game::recording::rewind::Config::seconds(20),
        world.tick,
        image.clone(),
    )?;
    let mut races = [
        race.clone(),
        serde_json::from_value(restored_race)?,
        race.clone(),
    ];
    let initial_phase = world.gr2_ai.as_ref().unwrap().drivers[0].pit.phase;
    let mut transitioned_at = None;
    for tick in 0..1500 {
        let before = expected.cars[0].state.vec(0x58);
        let events = step::advance_observed(&mut expected, &[[false; 4]], None)?;
        step::advance_observed(&mut restored, &[[false; 4]], None)?;
        step::advance_observed(&mut recorded, &[[false; 4]], Some(&events.decisions))?;
        ensure!(
            expected.fields() == restored.fields() && expected.fields() == recorded.fields(),
            "Pit continuation/regenerated AI world differs"
        );
        for (w, r) in [&mut expected, &mut restored, &mut recorded]
            .into_iter()
            .zip(&mut races)
        {
            let after = w.cars[0].state.vec(0x58);
            r.observe(
                w.tick,
                [before[0] as f64, before[2] as f64],
                [after[0] as f64, after[2] as f64],
            );
            w.cars[0].state.set_u16(0xd4, r.lap_ticks.len() as u16);
            w.leader_lap = r.lap_ticks.len() as u16;
        }
        ensure!(
            serde_json::to_value(&races[0])? == serde_json::to_value(&races[1])?
                && serde_json::to_value(&races[0])? == serde_json::to_value(&races[2])?,
            "Pit regenerated race differs"
        );
        history.push(
            expected.tick,
            schema.capture(&expected, &serde_json::to_value(&races[0])?)?,
        )?;
        let phase = expected.gr2_ai.as_ref().unwrap().drivers[0].pit.phase;
        if phase != initial_phase {
            transitioned_at.get_or_insert(tick);
        }
        if transitioned_at.is_some_and(|t| tick >= t + 10)
            || (initial_phase == reverserally_game::physics::gr2_ai::pit::Phase::Racing
                && tick >= 30)
        {
            break;
        }
    }
    ensure!(
        initial_phase == reverserally_game::physics::gr2_ai::pit::Phase::Racing
            || transitioned_at.is_some(),
        "Pit continuation did not leave {initial_phase:?} within 1500 ticks"
    );
    history.seek(world.tick)?;
    ensure!(history.image() == image, "Pit rewind image differs");
    let rewind = persistence::restore_binary(world, schema.decode_binary(history.image())?.0)?;
    ensure!(
        rewind.fields() == world.fields(),
        "Pit rewind state differs"
    );
    history.seek(expected.tick)?;
    ensure!(
        history.image() == schema.capture(&expected, &serde_json::to_value(&races[0])?)?,
        "Pit forward seek differs"
    );
    Ok(())
}
