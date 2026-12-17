//! Offline replay observation and photography for tools/trailer.py.
use anyhow::{Context, Result, ensure};
use clap::Parser;
use reverserally_core::Args;
use reverserally_game::recording::Reader;
use std::{
    fs::{self, File},
    io::{BufWriter, Write},
    path::{Path, PathBuf},
};

#[path = "director/archive.rs"]
mod archive;
#[path = "director/capture.rs"]
mod capture;

#[derive(Parser)]
enum Command {
    /// Print whether a decoded track has a usable AI racing line, without starting a session.
    HasAiLine { track: PathBuf },
    /// Export the game's stereo replay audio for a camera plan without rendering images.
    Wav {
        #[command(flatten)]
        input: capture::Capture,
        /// Frame rate of the plan, including any slow motion already in its ticks.
        #[arg(long, value_parser = clap::value_parser!(u32).range(1..=240))]
        fps: u32,
        /// Override the selected pack with a single sound directory.
        #[arg(long)]
        sounds_dir: Option<PathBuf>,
        /// Play the game's start sequence over 2.1 seconds of initial tick-zero frames.
        #[arg(long)]
        countdown: bool,
    },
    /// Render a JSON camera path to a fresh directory of numbered PNGs.
    Render {
        #[command(flatten)]
        input: capture::Capture,
        /// Force HD models, or use --hd=false to force SD even with an HD preset.
        #[arg(long, num_args = 0..=1, require_equals = true, default_missing_value = "true")]
        hd: Option<bool>,
    },
    /// Record a fixed-step, headless run without touching interactive player data.
    Record {
        track: PathBuf,
        roster: PathBuf,
        output: PathBuf,
        #[arg(long, default_value_t = 3500)]
        ticks: u64,
        #[arg(long, default_value_t = 17)]
        seed: u32,
        /// Game settings for light, weather and extended grids.
        #[arg(long)]
        settings: Option<PathBuf>,
        /// Keep run.rrr as a verified trace, write ordinary playback.rrr and archive the director.
        #[arg(long)]
        diagnostic: bool,
    },
    /// Dump trajectories in render coordinates, indexed by replay tick.
    Scout {
        replay: PathBuf,
        output: PathBuf,
        #[arg(long, default_value_t = 0)]
        slot: usize,
        /// Write every slot to a numbered CSV in a fresh output directory.
        #[arg(long, conflicts_with = "slot")]
        all: bool,
        /// Verify a diagnostic replay and export car and scenery contacts alongside the CSVs.
        #[arg(long, requires = "all")]
        contacts: bool,
    },
}

fn main() -> Result<()> {
    match Command::parse() {
        Command::HasAiLine { track } => {
            use reverserally_engine::assets::{files::read_bounded, track::MAX_SIZE, track::Track};
            use reverserally_engine::physics::takeover::track_has_racing_line;

            let raw = read_bounded(&track, MAX_SIZE)?;
            let course = Track::decode(&raw)?;
            course.validate_handling()?;
            println!("{}", track_has_racing_line(&course));
            Ok(())
        }
        Command::Render { input, hd } => capture::render(&input, hd),
        Command::Wav {
            input,
            fps,
            sounds_dir,
            countdown,
        } => capture::wav::export(&input, fps, sounds_dir.as_deref(), countdown),
        Command::Record {
            track,
            roster,
            output,
            ticks,
            seed,
            settings,
            diagnostic,
        } => {
            let mut args = Args::try_parse_from(["game", "--mode", "headless", "--no-menu"])?;
            args.track = Some(track);
            args.roster = Some(roster);
            args.palette =
                Some(Path::new(env!("GAME_ROOT")).join("assets/palettes/RR/ReverseRally.pal"));
            args.seed = Some(seed);
            args.ticks = Some(ticks);
            args.laps = Some(99);
            if let Some(path) = settings {
                args.preferences = reverserally_engine::settings::load(&path, false)?;
                args.settings_file = Some(path);
            }
            fs::create_dir(&output)?;
            let data = output.canonicalize()?;
            let record = data.join("run.rrr");
            args.data_dir = Some(data);
            args.record = Some(record.clone());
            args.diagnostic_replay = diagnostic;
            reverserally_core::run_session_with(args, |_, _| {
                anyhow::bail!("Expected headless launch")
            })?;
            if diagnostic {
                let playback = output.join("playback.rrr");
                export_contacts(&record, &output, Some(&playback))?;
                println!("Ordinary replay: {}", playback.display());
                archive::save(&output).context("Archive diagnostic director")
            } else {
                reverserally_core::replay::verify_binary(&record, false)
            }
        }
        Command::Scout {
            replay,
            output,
            slot,
            all,
            contacts,
        } => {
            scout(&replay, &output, (!all).then_some(slot))?;
            if contacts {
                export_contacts(&replay, &output, None)?;
            }
            Ok(())
        }
    }
}

fn export_contacts(replay: &Path, output: &Path, playback: Option<&Path>) -> Result<()> {
    // An empty contact log means a clean run. Never publish a failed verification as one.
    let pending = output.join("contacts.jsonl.partial");
    let mut contacts = BufWriter::new(File::create_new(&pending)?);
    reverserally_core::replay::regenerate_binary(replay, Some(&mut contacts), playback)?;
    if let Some(path) = playback {
        reverserally_core::replay::verify_binary(path, false)?;
    }
    contacts.flush()?;
    drop(contacts);
    fs::rename(pending, output.join("contacts.jsonl"))?;
    Ok(())
}

fn scout(replay: &Path, output: &Path, slot: Option<usize>) -> Result<()> {
    let mut reader = Reader::open_verified(replay)?;
    let count = reader.history_observation()?.cars.len();
    let slots = if let Some(slot) = slot {
        ensure!(slot < count, "Unknown car slot {slot}");
        slot..slot + 1
    } else {
        fs::create_dir(output)?;
        0..count
    };
    // Both replay schemas carry the authored track positions in world coordinates.
    let track = &reader.header["ready"]["track"];
    let tyre_kind = match track["source_format"].as_str() {
        Some("gr1-trk") => 10,
        Some("gr2-track-v8") => 44,
        _ => anyhow::bail!("Unknown track format in replay"),
    };
    let objects: Vec<reverserally_engine::assets::visual::TrackObject> =
        serde_json::from_value(track["objects"].clone())?;
    let starts = track["starts"]
        .as_array()
        .context("Missing recorded grid")?
        .len();
    let tyres: Vec<_> = objects
        .iter()
        .skip(starts)
        .filter(|o| o.kind == tyre_kind)
        .map(|o| o.position)
        .collect();
    let mut files = Vec::new();
    for i in slots {
        let path = if slot.is_some() {
            output.to_owned()
        } else {
            output.join(format!("{i}.csv"))
        };
        let mut csv = BufWriter::new(File::create_new(path).context("Create trajectory")?);
        writeln!(csv, "tick,x,y,z,vx,vy,vz,up,load,near_sunk_tyre")?;
        files.push((i, csv));
    }
    let mut result = Ok(());
    reader.visit_history(0..reader.ticks + 1, &|| false, |tick, sample| {
        for (i, csv) in &mut files {
            if result.is_err() {
                return;
            }
            let v = sample.cars[*i];
            let load = v[20..24].iter().sum::<f64>();
            // A conservative scouting exclusion, not a reconstruction of contacts.
            let near = u8::from(
                tyres
                    .iter()
                    .any(|[x, z]| (v[0] - x).powi(2) + (v[2] - z).powi(2) <= 16.0),
            );
            result = writeln!(
                csv,
                "{tick},{},{},{},{},{},{},{},{load},{near}",
                v[0], v[1], -v[2], v[3], v[4], -v[5], v[13]
            );
        }
    })?;
    result?;
    for (_, mut csv) in files {
        csv.flush()?;
    }
    Ok(())
}
