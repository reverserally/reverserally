//! Inspect recorded observations or replay AI decisions from a diagnostic trace.
//! cargo xtask run --no-default-features --bin native-replay-inspect -- --replay run.rrr --output output/trace
use anyhow::{Context, Result, ensure};
use clap::Parser;
use reverserally_game::{
    physics::{persistence, step, world::World},
    recording::Reader,
    session::{Checkpoint, Session},
};
use serde_json::{Value, json};
use std::{fs, io::Write, path::PathBuf};

use reverserally_core::race;

#[derive(Parser)]
#[command(about = "Trace recorded car motion and inspect or continue GR2 AI decisions")]
struct Args {
    /// Ordinary replay or full diagnostic recording.
    #[arg(
        long,
        required_unless_present = "checkpoint",
        conflicts_with = "checkpoint"
    )]
    replay: Option<PathBuf>,
    /// Continue from a compatible checkpoint using neutral player controls.
    #[arg(long)]
    checkpoint: Option<PathBuf>,
    /// Continue an exported race with production lap scoring and finish rules.
    #[arg(long, requires = "checkpoint")]
    race: Option<PathBuf>,
    /// New directory for trace.jsonl, metadata and requested snapshots.
    #[arg(long)]
    output: PathBuf,
    #[arg(long, default_value_t = 25)]
    stride: u64,
    #[arg(long, default_value_t = 3000)]
    ticks: u64,
    /// Export checkpoint and race files from a diagnostic replay at these ticks.
    #[arg(long, value_delimiter = ',', requires = "replay")]
    export_at: Vec<u64>,
    /// Read-only planner inspections at selected recorded boundaries.
    #[arg(long, value_delimiter = ',', requires = "replay")]
    inspect_at: Vec<u64>,
    /// Give exported checkpoints neutral player inputs for a scripted live-AI run.
    #[arg(long, requires = "replay", value_parser = clap::value_parser!(u32).range(1..=60000))]
    neutral_controls: Option<u32>,
    /// Fail on a half-second standstill after launch, or failure to clear the human in 10 s.
    #[arg(long, requires = "checkpoint", conflicts_with = "race")]
    assert_clear: bool,
}

fn row(w: &World) -> Value {
    json!({"tick":w.tick,"cars":w.cars.iter().enumerate().map(|(i,c)| {
        let v=c.state.vec(0x64);
        json!({"slot":i,"skill":w.skills[i],"position":c.state.vec(0x58),"speed":v[0].hypot(v[2]),"controls":w.ai_applied[i],"next_gate":w.recovery.cars[i].next_gate,
            "waiting":w.waiting(i),"finished":c.state.raw[2]==2,"driver":w.gr2_ai.as_ref().map(|a| &a.drivers[i])})
    }).collect::<Vec<_>>()})
}

fn main() -> Result<()> {
    let args = Args::parse();
    ensure!(
        args.stride > 0 && !args.output.exists(),
        "Use a positive stride and a fresh output folder"
    );
    fs::create_dir_all(&args.output)?;
    let mut trace = std::io::BufWriter::new(fs::File::create(args.output.join("trace.jsonl"))?);
    if let Some(path) = &args.race {
        return continue_race(&args, path, &mut trace);
    }
    if let Some(path) = args.replay {
        let mut r = Reader::open_verified(&path)?;
        if r.schema.is_view() {
            ensure!(
                args.export_at.is_empty()
                    && args.inspect_at.is_empty()
                    && args.neutral_controls.is_none(),
                "Planner inspection and checkpoint export require an explicit --diagnostic-replay recording; ordinary replays support read-only observation traces"
            );
            fs::write(
                args.output.join("metadata.json"),
                serde_json::to_vec_pretty(&json!({
                "schema":"replay-observations-v1","ticks":r.ticks,"metadata":r.header["metadata"],"source":path}))?,
            )?;
            for tick in (0..=r.ticks).step_by(args.stride as usize) {
                r.seek(tick)?;
                let frame = r.observation_since(0, tick.saturating_sub(1))?.frame;
                let drivers = r.schema.view_drivers(&r.image)?;
                let controls = if tick == 0 {
                    Value::Null
                } else {
                    r.transition(tick - 1)?
                };
                writeln!(
                    trace,
                    "{}",
                    json!({"schema":"replay-observations-v1","tick":tick,"source_tick":frame.source_tick,
                    "controls":controls,"weather":frame.weather,"cars":(0..frame.count).map(|slot|json!({
                        "slot":slot,"skill":frame.ai_skills[slot],"position":&frame.cars[slot].values[..3],
                        "velocity":&frame.cars[slot].values[3..6],"waiting":frame.consumables[slot].waiting,
                        "wheel_water":frame.wheel_water[slot],"driver":drivers[slot]})).collect::<Vec<_>>()})
                )?;
            }
            println!(
                "Inspected {} recorded ticks without restoring or running AI/physics",
                r.ticks
            );
            return Ok(());
        }
        let base = Session::from_checkpoint(r.continuation()?, &json!({}))?;
        fs::write(
            args.output.join("metadata.json"),
            serde_json::to_vec_pretty(
                &json!({"ticks":r.ticks,"skills":base.world.skills,"metadata":base.metadata,"source":path}),
            )?,
        )?;
        println!("Replay: {} ticks, skills {:?}", r.ticks, base.world.skills);
        for tick in (0..=r.ticks).step_by(args.stride as usize) {
            r.seek(tick)?;
            let fields = r.schema.decode_binary(&r.image)?.0;
            let w = persistence::restore_binary(&base.world, fields)?;
            writeln!(trace, "{}", row(&w))?;
        }
        for tick in args.inspect_at {
            r.seek(tick)?;
            let w = Session::from_checkpoint(r.continuation()?, &json!({}))?.world;
            fs::write(
                args.output.join(format!("planner-{tick}.json")),
                serde_json::to_vec_pretty(&reverserally_game::physics::gr2_ai::inspect_planner(
                    &w, 0,
                )?)?,
            )?;
        }
        for tick in args.export_at {
            r.seek(tick)?;
            fs::write(
                args.output.join(format!("race-{tick}.json")),
                serde_json::to_vec(&race::recording::restore(
                    r.schema.decode_binary(&r.image)?.1,
                    None,
                    &r.history,
                    &base.world.ids,
                )?)?,
            )?;
            let mut checkpoint = r.continuation()?;
            if let Some(ticks) = args.neutral_controls {
                let keys: serde_json::Map<String, Value> = base
                    .world
                    .ids
                    .iter()
                    .map(|id| (id.clone(), json!([0, 0, 0, 0])))
                    .collect();
                checkpoint.remaining_controls = Some(vec![Value::Object(keys); ticks as usize]);
                Session::from_checkpoint(checkpoint.clone(), &json!({}))?;
            }
            fs::write(
                args.output.join(format!("checkpoint-{tick}.rrcp")),
                checkpoint.file_bytes()?,
            )?;
        }
    } else {
        let path = args.checkpoint.context("Missing checkpoint")?;
        let mut w = Session::from_checkpoint(Checkpoint::read(&path)?, &json!({}))?.world;
        w.observe_scenery = true;
        let start_tick = w.tick;
        let initial = row(&w);
        let human = w.skills.iter().position(Option::is_none);
        let ai = w.gr2_ai.as_ref().context("GR2 checkpoint required")?;
        let length = ai.route.length;
        let relative = |a: f32, b: f32| (a - b + length * 0.5).rem_euclid(length) - length * 0.5;
        let behind: Vec<_> = ai
            .drivers
            .iter()
            .enumerate()
            .map(|(i, d)| {
                w.skills[i].is_some()
                    && human.is_some_and(|h| {
                        let gap = relative(ai.drivers[h].progress, d.progress);
                        gap > 0. && gap < 40.
                    })
            })
            .collect();
        let mut cleared = vec![None; w.cars.len()];
        let keys = vec![[false; 4]; w.cars.len()];
        let mut stopped = vec![0u64; w.cars.len()];
        let mut worst = stopped.clone();
        let mut test_stopped = stopped.clone();
        let mut test_worst = stopped.clone();
        let mut outside = stopped.clone();
        let mut scenery = 0;
        let mut contacts = 0;
        for tick in 0..args.ticks {
            let events = step::advance_observed(&mut w, &keys, None)?;
            contacts += events.contacts.len();
            scenery += usize::from(!w.scenery_contacts.is_empty());
            for (i, c) in w.cars.iter().enumerate() {
                let v = c.state.vec(0x64);
                if w.skills[i].is_some() && !w.waiting(i) && c.state.raw[2] != 2 {
                    stopped[i] = if v[0].hypot(v[2]) < 0.5 {
                        stopped[i] + 1
                    } else {
                        0
                    };
                    worst[i] = worst[i].max(stopped[i]);
                    if tick >= 50 {
                        test_stopped[i] = if v[0].hypot(v[2]) < 0.5 {
                            test_stopped[i] + 1
                        } else {
                            0
                        };
                        test_worst[i] = test_worst[i].max(test_stopped[i]);
                    }
                    let ai = w.gr2_ai.as_ref().unwrap();
                    if let Some(h) = human
                        && behind[i]
                        && cleared[i].is_none()
                        && relative(ai.drivers[i].progress, ai.drivers[h].progress)
                            > c.param(0x18) + w.cars[h].param(0x18) + 2.
                    {
                        cleared[i] = Some(w.tick - start_tick);
                    }
                    ai.drivers[i].validate(ai.route_for(i))?;
                    outside[i] += u64::from(
                        ai.clearance(
                            i,
                            &reverserally_game::physics::gr2_ai::corridor::footprint(c),
                        ) < -0.02,
                    );
                }
            }
            if tick.is_multiple_of(args.stride) {
                writeln!(trace, "{}", row(&w))?;
            }
        }
        let passed = test_worst.iter().all(|&n| n < 50)
            && behind
                .iter()
                .enumerate()
                .all(|(i, &b)| !b || cleared[i].is_some_and(|t| t <= 1000));
        let report = json!({"source":path,"ticks":args.ticks,"initial":initial,"initially_behind_human":behind,"cleared_human_after_ticks":cleared,"worst_stopped_ticks":worst,"worst_stopped_ticks_after_launch_grace":test_worst,"passed":passed,"outside_ticks":outside,"scenery_contact_ticks":scenery,"pair_contacts":contacts,"final":row(&w)});
        fs::write(
            args.output.join("report.json"),
            serde_json::to_vec_pretty(&report)?,
        )?;
        println!("Worst stopped ticks: {worst:?}; scenery {scenery}; contacts {contacts}");
        ensure!(
            !args.assert_clear || passed,
            "AI did not clear the stopped car. See report.json"
        );
    }
    Ok(())
}

fn continue_race(args: &Args, path: &std::path::Path, trace: &mut impl Write) -> Result<()> {
    use reverserally_game::session::{observation::Frame, transport::StepRequest};
    let mut session = Session::from_checkpoint(
        Checkpoint::read(args.checkpoint.as_ref().unwrap())?,
        &json!({}),
    )?;
    let mut race: race::Session = serde_json::from_slice(&fs::read(path)?)?;
    race.validate(&session.world.ids)?;
    let initial = row(&session.world);
    let initial_laps: Vec<_> = race.racers.iter().map(|r| r.lap_ticks.len()).collect();
    let mut stopped = vec![0u64; session.world.cars.len()];
    let mut worst = stopped.clone();
    let mut attempted = stopped.clone();
    for id in 1..=args.ticks {
        if race.complete() {
            break;
        }
        let before = Frame::from_world(&session.world)?;
        let context = race.ai_context_typed(session.tick);
        session.step_native(StepRequest {
            id,
            tick: session.tick,
            generation: session.generation,
            controls: &[[[0; 4]; reverserally_game::session::observation::MAX_PLAYERS]],
            race_context: Some(&context),
            recover: &[],
        })?;
        let after = Frame::from_world(&session.world)?;
        race.observe(session.world.tick, &before, &after);
        for (i, car) in session.world.cars.iter().enumerate() {
            if race.racers[i].ended() || session.world.waiting(i) {
                continue;
            }
            let v = car.state.vec(0x64);
            stopped[i] = if v[0].hypot(v[2]) < 0.5 {
                stopped[i] + 1
            } else {
                0
            };
            worst[i] = worst[i].max(stopped[i]);
            attempted[i] +=
                u64::from(session.world.ai_applied[i].is_some_and(|(action, _)| action != 0));
        }
        if id.is_multiple_of(args.stride) || race.complete() {
            let mut sample = row(&session.world);
            sample["laps"] = json!(
                race.racers
                    .iter()
                    .map(|r| r.lap_ticks.len())
                    .collect::<Vec<_>>()
            );
            writeln!(trace, "{sample}")?;
        }
    }
    let laps: Vec<_> = race.racers.iter().map(|r| r.lap_ticks.len()).collect();
    let report = json!({"checkpoint":args.checkpoint,"race_source":path,"simulation_model":reverserally_game::release::IDENTITY,"initial":initial,"initial_laps":initial_laps,"final":row(&session.world),"laps":laps,"complete":race.complete(),"worst_stopped_ticks":worst,"attempted_ticks":attempted,"race":race});
    fs::write(
        args.output.join("report.json"),
        serde_json::to_vec_pretty(&report)?,
    )?;
    println!("Laps: {laps:?}; worst stopped ticks: {worst:?}");
    #[cfg(feature = "ai-profile")]
    reverserally_game::ai_profile::write(&json!({
        "mode": "headless-race-continuation",
        "status": if race.complete() { "complete" } else { "tick-limit" },
        "build_version": env!("GAME_GIT_REVISION"),
    }))?;
    Ok(())
}
