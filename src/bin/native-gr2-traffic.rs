//! Fixed-duration traffic assessments using production physics and swept lap gates.
use anyhow::{Context, Result, ensure};
use clap::Parser;
use reverserally_game::{
    assets::{self, car, track::Track},
    physics::{
        gr2_ai,
        math::*,
        step,
        world::{IDS, Participant, World},
    },
    session,
};
use serde_json::json;
use std::{collections::BTreeMap, fs, io::Write, path::PathBuf, time::Instant};

use reverserally_core::race;

#[derive(Parser)]
struct Args {
    /// Measure only production physics ticks, excluding trace serialization and I/O.
    /// Run timing assessments sequentially after builds and other tests finish.
    #[arg(long)]
    timing: bool,
    /// With --timing, skip per-tick analysis and traces so each tick starts as
    /// soon as the previous one ends, like a later tick in a rendered frame.
    /// The report then omits clearance, excursion and trace data.
    #[arg(long, requires = "timing")]
    back_to_back: bool,
    /// Diagnostic control: same grid/skills with traffic guidance and pair contacts disabled.
    #[arg(long)]
    ghost_field: bool,
    /// GR2 planning mode captured at the start of the assessment.
    #[arg(long, value_enum, default_value = "full")]
    planning: gr2_ai::Planning,
    #[arg(long, value_delimiter = ',', conflicts_with = "timing")]
    inspect_at: Vec<u64>,
    #[arg(long, default_value_t = 0)]
    inspect_slot: usize,
    #[arg(long, default_value = "assets/tracks/RR")]
    track_root: PathBuf,
    #[arg(long)]
    reverse_track: bool,
    #[arg(long)]
    output: PathBuf,
    #[arg(long, default_value = "assets/cars/RR/ReverseRally.car")]
    car: PathBuf,
    #[arg(long, default_value_t = 0)]
    car_index: usize,
    #[arg(long, default_value_t = 4)]
    cars: usize,
    /// Put the last participant (a neutral-input human) on this fraction of the route.
    #[arg(long)]
    parked_at: Option<f32>,
    /// Occupy a crew with the human car, then drive away at human-release-tick.
    #[arg(long)]
    human_pit_crew: Option<usize>,
    #[arg(long, default_value_t = 3000)]
    human_release_tick: u64,
    #[arg(long, default_value_t = 0)]
    fuel_use: u8,
    #[arg(long, default_value_t = 0)]
    tyre_wear: u8,
    #[arg(long, default_value_t = 100)]
    skill: u8,
    /// GR2 consistency for each AI; 10 disables deliberate mistakes.
    #[arg(long, default_value_t = 10, value_parser = clap::value_parser!(u8).range(0..=10))]
    consistency: u8,
    /// GR2 aggression for each AI; 5 is the balanced default.
    #[arg(long, default_value_t = 5, value_parser = clap::value_parser!(u8).range(1..=10))]
    aggression: u8,
    /// Per-grid-slot AI skills, e.g. 90,90,95,95,100,100.
    #[arg(long, value_delimiter = ',', conflicts_with = "skill")]
    skills: Vec<u8>,
    #[arg(long, default_value_t = 65535)]
    laps: u16,
    #[arg(long)]
    extended_grid: bool,
    #[arg(long, default_value_t = 0)]
    seed: u32,
    #[arg(long, default_value_t = 10000)]
    ticks: u64,
    #[arg(
        long,
        value_delimiter = ',',
        default_value = "Aragon,Cadwell_Park,Mandalika,Sokol"
    )]
    tracks: Vec<String>,
}

fn park(world: &mut World, slot: usize, fraction: f32) -> Result<()> {
    let route = world.gr2_ai.as_ref().unwrap().route_for(slot);
    let s = route.sample(route.length * fraction);
    place(world, slot, s.position, s.tangent)
}
fn place(world: &mut World, slot: usize, position: [f32; 2], tangent: [f32; 2]) -> Result<()> {
    let (p, up) = world.heightmap.query([position[0], 0., position[1]])?;
    let right = cross(up, [tangent[0], 0., tangent[1]]);
    let right = divide(right, sqrt(xyz(right, right)) + 0.001);
    let forward = cross(right, up);
    let v = &mut world.cars[slot];
    let p = add(p, scale(up, v.param(0x14)));
    v.state.set_vec(0x58, p);
    v.state.set_vec(0x7c, right);
    v.state.set_vec(0x88, up);
    v.state.set_vec(0x94, forward);
    v.state.set_vec(0x64, [0.; 3]);
    v.state.set_vec(0x70, [0.; 3]);
    for i in 0..4 {
        let local = v.wheel(i);
        let mut wheel = add(
            add(add(p, scale(right, local[0])), scale(up, local[1])),
            scale(forward, local[2]),
        );
        wheel[1] = world.heightmap.height(wheel, false);
        v.set_point(i, wheel);
    }
    Ok(())
}

fn main() -> Result<()> {
    let args = Args::parse();
    ensure!(
        (1..=reverserally_game::physics::world::MAX_DRIVERS).contains(&args.cars)
            && (args.cars <= 8 || args.extended_grid),
        "Assessment supports up to eight cars, or twenty-four with --extended-grid"
    );
    ensure!(
        args.parked_at
            .is_none_or(|f| args.cars >= 2 && (0. ..1.).contains(&f)),
        "Invalid parked scenario"
    );
    ensure!(!args.output.exists(), "Assessment output already exists");
    fs::create_dir_all(&args.output)?;
    let pack = fs::read(&args.car)?;
    let cars = car::decode_pack(&pack)?;
    let car = cars.get(args.car_index).context("Car index outside pack")?;
    ensure!(
        args.human_pit_crew.is_none() || (args.cars >= 2 && args.parked_at.is_none()),
        "Human pit scenario requires two cars and no parked-at"
    );
    let ai_count =
        args.cars - usize::from(args.parked_at.is_some() || args.human_pit_crew.is_some());
    ensure!(
        args.skills.is_empty() || args.skills.len() == ai_count,
        "Supply one skill per AI slot"
    );
    let skills = if args.skills.is_empty() {
        vec![args.skill; ai_count]
    } else {
        args.skills.clone()
    };
    ensure!(
        skills.iter().all(|s| *s <= 200),
        "AI skills must be in 0..=200"
    );
    let mut reports = Vec::new();
    for name in &args.tracks {
        ensure!(
            !name.contains(['/', '\\', '.']),
            "Expected a track basename"
        );
        let bytes = fs::read(args.track_root.join(format!("{name}.track")))?;
        fs::write(args.output.join(format!("{name}.track")), &bytes)?;
        let mut track = Track::decode(&bytes)?;
        if args.reverse_track {
            track.reverse()?;
        }
        let roster: Vec<_> = (0..args.cars)
            .map(|i| Participant {
                id: IDS[i].into(),
                car: car.clone(),
                skill: skills.get(i).copied(),
            })
            .collect();
        let mut world = World::construct(
            &track,
            &roster,
            args.seed,
            reverserally_game::physics::world::Settings {
                fuel_use: args.fuel_use,
                tyre_wear: args.tyre_wear,
                ..Default::default()
            },
            0,
            Some(args.laps),
            args.extended_grid,
        )?;
        reverserally_game::physics::ai_module::select(
            &mut world,
            &track,
            reverserally_game::physics::ai_module::AiModule::Gr2,
        )?;
        gr2_ai::configure_planning(&mut world, args.planning)?;
        gr2_ai::consistency::configure(
            &mut world,
            &vec![args.consistency; args.cars],
            u64::from(args.seed),
        )?;
        gr2_ai::aggression::configure(&mut world, &vec![args.aggression; args.cars])?;
        world.observe_scenery = true;
        world.hotlap = args.ghost_field;
        let ai = world.gr2_ai.as_ref().unwrap();
        session::write_new(
            &args.output.join(format!("{name}-route.json")),
            &json!({"length":ai.route.length,"limits":ai.route.limits,"corridor":ai.route.corridor,"samples":ai.route.samples.iter().map(|s| json!({"position":s.position,"tangent":s.tangent,"clearance":s.clearance,"distance":s.distance,"curvature":s.curvature,"room":s.cut_room,"passing_room":s.passing_room,"crest":s.crest})).collect::<Vec<_>>()}),
        )?;
        if let Some(pit) = ai.pits.first() {
            session::write_new(
                &args.output.join(format!("{name}-pit-route.json")),
                &json!({"entry":pit.entry,"exit":pit.exit,"length":pit.lane.length,"corridor":pit.lane.corridor,"samples":pit.lane.samples.iter().map(|s|json!({"position":s.position,"tangent":s.tangent,"curvature":s.curvature,"distance":s.distance,"clearance":s.clearance})).collect::<Vec<_>>(),"crews":world.pits.iter().enumerate().map(|(i,p)|json!({"slot":i,"position":p.vec(0x16c),"progress":pit.crews[i]})).collect::<Vec<_>>(),"limiters":world.limiter_polygons.iter().map(|p|p.vertices()).collect::<Vec<_>>()}),
            )?;
        }
        if let Some(f) = args.parked_at {
            park(&mut world, args.cars - 1, f)?;
        }
        if let Some(crew) = args.human_pit_crew {
            let pit = world
                .pits
                .get(crew)
                .context("Human crew index outside track")?;
            let p = pit.vec(0x16c);
            let axis = pit.vec(0x178);
            place(&mut world, args.cars - 1, [p[0], p[2]], [axis[0], axis[2]])?;
        }
        let initial: Vec<_> = world.cars.iter().map(|v| v.state.vec(0x58)).collect();
        let mut races = (0..ai_count)
            .map(|i| {
                race::Race::new(
                    &reverserally_game::assets::visual::TrackView::geometry(&track),
                    u32::from(args.laps),
                    [initial[i][0] as f64, initial[i][2] as f64],
                    65535,
                )
            })
            .collect::<Result<Vec<_>>>()?;
        let mut trace =
            std::io::BufWriter::new(fs::File::create(args.output.join(format!("{name}.jsonl")))?);
        let mut last = BTreeMap::new();
        let mut pair_ticks = 0u64;
        let mut episodes = 0u64;
        let mut steady_pair_ticks = 0u64;
        let mut steady_ticks = 0u64;
        let mut scenery_ticks = 0u64;
        let mut outside = vec![0u64; ai_count];
        let mut racing_outside = vec![0u64; ai_count];
        let mut minimum_clearance = vec![f32::INFINITY; ai_count];
        let mut finish_ticks = vec![None; ai_count];
        let mut lap_excursion_ticks = vec![0u64; ai_count];
        let mut excursion_laps = vec![Vec::<u64>::new(); ai_count];
        let mut previous_outside = vec![false; ai_count];
        let mut previous_mistakes = vec![gr2_ai::consistency::Mistake::None; ai_count];
        let mut error = None;
        let mut keys = vec![[false; 4]; args.cars];
        let mut fuel_added = vec![0u64; args.cars];
        let mut stuck_ticks = vec![0u64; args.cars];
        let mut stuck_events = vec![0u64; args.cars];
        let mut previously_stuck = vec![false; args.cars];
        let mut phases = vec![BTreeMap::<String, u64>::new(); args.cars];
        let mut tick_ns = Vec::new();
        let mut active_cars = Vec::new();
        for _ in 0..args.ticks {
            if args.human_pit_crew.is_some() {
                keys[args.cars - 1][0] =
                    (args.human_release_tick..args.human_release_tick + 200).contains(&world.tick);
                keys[args.cars - 1][1] = world.tick >= args.human_release_tick + 200;
            }
            let fuel: Vec<_> = world.cars.iter().map(|c| c.state.u16(0xe0)).collect();
            let before: Vec<_> = world.cars.iter().map(|v| v.state.vec(0x58)).collect();
            let steady = races.iter().all(|r| !r.lap_ticks.is_empty());
            if args.timing {
                active_cars.push(
                    world
                        .cars
                        .iter()
                        .enumerate()
                        .filter(|(i, car)| !world.waiting(*i) && car.state.raw[2] != 2)
                        .count(),
                );
            }
            let started = args.timing.then(Instant::now);
            let result = step::advance_observed(&mut world, &keys, None);
            if let Some(started) = started {
                tick_ns.push(started.elapsed().as_nanos() as u64);
            }
            let events = match result {
                Ok(e) => e,
                Err(e) => {
                    error = Some(format!("{e:#}"));
                    break;
                }
            };
            pair_ticks += events.contacts.len() as u64;
            let stalled = reverserally_game::physics::recovery::stalled_ai(&mut world);
            for i in 0..ai_count {
                let stuck = stalled.contains(&i);
                stuck_events[i] += u64::from(stuck && !previously_stuck[i]);
                previously_stuck[i] = stuck;
            }
            if steady {
                steady_pair_ticks += events.contacts.len() as u64;
                steady_ticks += 1;
            }
            for &pair in &events.contacts {
                if last.get(&pair).is_none_or(|&t| world.tick - t > 50) {
                    episodes += 1;
                }
                last.insert(pair, world.tick);
            }
            scenery_ticks += u64::from(!world.scenery_contacts.is_empty());
            let ai = world.gr2_ai.as_ref().unwrap();
            let mut clearances = Vec::new();
            let mut whole_outside = vec![false; ai_count];
            let mut mistakes = vec![gr2_ai::consistency::Mistake::None; ai_count];
            let mut lap_completed = false;
            for i in 0..ai_count {
                let p = world.cars[i].state.vec(0x58);
                if args.back_to_back {
                    races[i].observe(
                        world.tick,
                        [before[i][0] as f64, before[i][2] as f64],
                        [p[0] as f64, p[2] as f64],
                    );
                    continue;
                }
                let footprint = gr2_ai::corridor::footprint(&world.cars[i]);
                let c = ai.clearance(i, &footprint);
                if !races[i].complete() {
                    mistakes[i] = ai.drivers[i].consistency.active(world.tick - 1);
                    whole_outside[i] = !world.waiting(i)
                        && ai
                            .route_for(i)
                            .corridor
                            .fully_outside(&footprint, ai.drivers[i].segment);
                    lap_excursion_ticks[i] += u64::from(whole_outside[i]);
                }
                fuel_added[i] += u64::from(world.cars[i].state.u16(0xe0).saturating_sub(fuel[i]));
                *phases[i]
                    .entry(format!("{:?}", ai.drivers[i].pit.phase))
                    .or_default() += 1;
                let delta = sub(world.cars[i].state.vec(0x58), before[i]);
                if xyz(delta, delta) < 0.000001
                    && ai.drivers[i].pit.phase != gr2_ai::pit::Phase::Service
                    && ai.drivers[i].target_speed > 0.
                {
                    stuck_ticks[i] += 1;
                }
                // Wave release restores grid positions after the physics step.
                // The driver has no route segment until its first driving tick.
                if !races[i].complete() && !world.waiting(i) && ai.drivers[i].initialized {
                    minimum_clearance[i] = minimum_clearance[i].min(c);
                    racing_outside[i] += u64::from(c < -0.02);
                }
                if !races[i].complete() && !races[i].lap_ticks.is_empty() && c < -0.02 {
                    outside[i] += 1;
                }
                clearances.push(c);
                let completed_before = races[i].lap_ticks.len();
                races[i].observe(
                    world.tick,
                    [before[i][0] as f64, before[i][2] as f64],
                    [p[0] as f64, p[2] as f64],
                );
                if races[i].lap_ticks.len() != completed_before {
                    lap_completed = true;
                    excursion_laps[i].push(std::mem::take(&mut lap_excursion_ticks[i]));
                }
            }
            let transition = whole_outside != previous_outside || mistakes != previous_mistakes;
            if !args.back_to_back
                && (world.tick % 10 == 0
                    || transition
                    || lap_completed
                    || !events.contacts.is_empty()
                    || !world.scenery_contacts.is_empty()
                    || clearances.iter().any(|c| *c < -0.02))
            {
                writeln!(
                    trace,
                    "{}",
                    json!({"tick":world.tick,"route_length":ai.route.length,"cars":world.cars.iter().enumerate().map(|(i,v)|json!({"slot":i,"mistake":mistakes.get(i),"whole_body_outside":whole_outside.get(i),"position":v.state.vec(0x58),"velocity":v.state.vec(0x64),"fuel":v.state.u16(0xe0),"limiter":v.state.raw[0xd8]==1,"forward":v.basis(2),"gr2":ai.drivers[i],"controls":world.ai_applied[i],"ghost":world.ghost(i),"waiting":world.waiting(i),"finished":races.get(i).is_some_and(|r|r.complete()),"laps":races.get(i).map(|r|r.lap_ticks.len())})).collect::<Vec<_>>(),"contacts":events.contacts,"scenery":world.scenery_contacts,"clearance":clearances,"pit_owners":world.pits.iter().map(reverserally_game::physics::pits::owner).collect::<Vec<_>>()})
                )?;
            }
            previous_outside = whole_outside;
            previous_mistakes = mistakes;
            for (i, r) in races.iter().enumerate() {
                world.cars[i].state.set_u16(0xd4, r.lap_ticks.len() as u16);
                if r.complete() {
                    finish_ticks[i].get_or_insert(world.tick);
                    world.cars[i].state.raw[2] = 2;
                }
            }
            if args.inspect_at.contains(&world.tick) {
                session::write_new(
                    &args
                        .output
                        .join(format!("{name}-planner-{}.json", world.tick)),
                    &gr2_ai::inspect_planner(&world, args.inspect_slot)?,
                )?;
            }
            world.leader_lap = races
                .iter()
                .map(|r| r.lap_ticks.len() as u16)
                .max()
                .unwrap_or(0);
            if races.iter().all(|r| r.complete()) {
                break;
            }
        }
        trace.flush()?;
        if args.timing {
            let all_racing: Vec<_> = tick_ns
                .iter()
                .zip(&active_cars)
                .filter_map(|(&ns, &active)| (active == args.cars).then_some(ns))
                .collect();
            let mut timing = timing_summary(&tick_ns);
            timing["scope"] = json!("advance_observed wall time, no rendering or trace I/O");
            timing["all_cars_racing"] = timing_summary(&all_racing);
            timing["all_cars_racing_definition"] = json!(
                "Every car released and unfinished at the start of the measured tick; released ghosts are included"
            );
            timing["active_cars"] = json!(active_cars);
            timing["tick_ns"] = json!(tick_ns);
            session::write_new(&args.output.join(format!("{name}-timing.json")), &timing)?;
        }
        let report = json!({"track":name,"track_sha256":assets::sha256(&bytes),"course_sha256":track.course_sha256(),"reverse_track":track.reversed,"ticks":world.tick,"error":error,"pair_contact_ticks":pair_ticks,"pair_contact_episodes":episodes,"steady_pair_contact_ticks":steady_pair_ticks,"steady_ticks":steady_ticks,"scenery_contact_ticks":scenery_ticks,"initial_positions":initial,"final_positions":world.cars.iter().map(|v|v.state.vec(0x58)).collect::<Vec<_>>(),"drivers":races.iter().enumerate().map(|(i,r)|json!({"slot":i,"whole_body_excursion_ticks_per_lap":excursion_laps[i],"excursion_seconds_per_lap":excursion_laps[i].iter().map(|ticks|ticks.div_ceil(100)).collect::<Vec<_>>(),"lap_ticks":r.lap_ticks,"completed_laps":r.lap_ticks.len(),"finish_tick":finish_ticks[i],"racing_outside_ticks":racing_outside[i],"minimum_clearance":minimum_clearance[i],"next_gate":r.next_gate,"full_lap_outside_ticks":outside[i],"pit":world.gr2_ai.as_ref().unwrap().drivers[i].pit,"fuel_added":fuel_added[i],"phase_ticks":phases[i],"stuck_events":stuck_events[i],"stationary_ticks_outside_wait":stuck_ticks[i]})).collect::<Vec<_>>()});
        eprintln!(
            "{name}: pair ticks={pair_ticks} episodes={episodes} scenery={scenery_ticks} laps={:?}",
            races.iter().map(|r| r.lap_ticks.len()).collect::<Vec<_>>()
        );
        session::write_new(&args.output.join(format!("{name}-report.json")), &report)?;
        reports.push(report);
    }
    session::write_new(
        &args.output.join("report.json"),
        &json!({"schema":"gr2-traffic-assessment-v4","planning":args.planning,"ghost_field":args.ghost_field,"model":reverserally_game::release::IDENTITY,"reverse_track":args.reverse_track,"cars":args.cars,"car":car.name,"body_half_size":[car.definition.get(0x10),car.definition.get(0x18)],"car_pack_sha256":assets::sha256(&pack),"seed":args.seed,"requested_laps":args.laps,"ticks":args.ticks,"parked_at":args.parked_at,"human_pit_crew":args.human_pit_crew,"human_release_tick":args.human_release_tick,"skills":skills,"consistency":args.consistency,"aggression":args.aggression,"fuel_use":args.fuel_use,"tyre_wear":args.tyre_wear,"extended_grid":args.extended_grid,"recovery":false,"reports":reports}),
    )?;
    Ok(())
}

fn timing_summary(tick_ns: &[u64]) -> serde_json::Value {
    let mut sorted = tick_ns.to_vec();
    sorted.sort_unstable();
    let percentile_ms = |percent: usize| {
        sorted
            .get((sorted.len() * percent).div_ceil(100).saturating_sub(1))
            .map(|ns| *ns as f64 / 1_000_000.)
    };
    json!({
        "samples":tick_ns.len(),
        "p50_ms":percentile_ms(50),"p95_ms":percentile_ms(95),
        "p99_ms":percentile_ms(99),"max_ms":percentile_ms(100),
        "over_6_94_ms":tick_ns.iter().filter(|&&ns| ns > 6_940_000).count(),
        "over_10_ms":tick_ns.iter().filter(|&&ns| ns > 10_000_000).count()
    })
}
