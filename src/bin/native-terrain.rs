//! Offline preparation and inspection for packaged terrain assets.
use anyhow::Result;
use clap::{Parser, Subcommand};
use std::path::PathBuf;
#[derive(Parser)]
struct Args {
    #[command(subcommand)]
    operation: Operation,
}
#[derive(Subcommand)]
enum Operation {
    /// Export checked 16-channel coverage, interleaved material IDs 0..15.
    ExportMaterials {
        #[arg(long)]
        track: PathBuf,
        #[arg(long)]
        cache_dir: PathBuf,
        #[arg(long)]
        output: PathBuf,
    },
    /// Prepare shared coverage for all sixteen GR1 terrain materials (never GR2).
    PrepareMaterials {
        #[arg(long, num_args = 1.., required_unless_present = "track_dir")]
        track: Vec<PathBuf>,
        /// Recursively prepare TRK files from a collection directory.
        #[arg(long)]
        track_dir: Vec<PathBuf>,
        #[arg(long)]
        runner: PathBuf,
        #[arg(long)]
        models: PathBuf,
        #[arg(long)]
        cache_dir: PathBuf,
        #[arg(long)]
        work_dir: PathBuf,
    },
}
fn main() -> Result<()> {
    let args = Args::parse();
    let report = match args.operation {
        Operation::ExportMaterials {
            track,
            cache_dir,
            output,
        } => {
            use std::io::Write;
            let track = reverserally_game::assets::track::Track::decode(
                &reverserally_game::assets::records::read_bounded(
                    &track,
                    reverserally_game::assets::track::MAX_SIZE,
                )?,
            )?;
            reverserally_game::terrain_materials::require_gr1(&track)?;
            let p = reverserally_game::terrain_materials::load(&cache_dir, &track.land)?;
            let mut f = std::fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&output)?;
            f.write_all(&p.coverage)?;
            serde_json::json!({"output":output,"metadata":p.metadata})
        }
        Operation::PrepareMaterials {
            track,
            track_dir,
            runner,
            models,
            cache_dir,
            work_dir,
        } => {
            let tracks = collect_tracks(track, &track_dir)?;
            if tracks.len() == 1 {
                reverserally_game::terrain_materials::prepare(
                    &tracks[0], &runner, &models, &cache_dir, &work_dir,
                )?
            } else {
                reverserally_game::terrain_materials::prepare_many_controlled(
                    &tracks,
                    &runner,
                    &models,
                    &cache_dir,
                    &work_dir,
                    &reverserally_game::terrain_materials::Control::default(),
                )?
            }
        }
    };
    println!("{}", serde_json::to_string_pretty(&report)?);
    Ok(())
}

fn collect_tracks(mut files: Vec<PathBuf>, directories: &[PathBuf]) -> Result<Vec<PathBuf>> {
    fn collect(directory: &std::path::Path, out: &mut Vec<PathBuf>) -> Result<()> {
        for entry in std::fs::read_dir(directory)? {
            let entry = entry?;
            let kind = entry.file_type()?;
            if kind.is_dir() {
                collect(&entry.path(), out)?;
            } else if kind.is_file()
                && entry
                    .path()
                    .extension()
                    .is_some_and(|v| v.eq_ignore_ascii_case("trk"))
            {
                out.push(entry.path());
            }
        }
        Ok(())
    }
    let mut discovered = Vec::new();
    for directory in directories {
        collect(directory, &mut discovered)?;
    }
    discovered.sort();
    files.extend(discovered);
    let mut seen = std::collections::BTreeSet::new();
    files.retain(|path| seen.insert(path.clone()));
    anyhow::ensure!(!files.is_empty(), "No tracks selected");
    Ok(files)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn collection_arguments_accept_files_directories_or_both_and_require_selection() {
        for selection in [
            vec!["--track", "a.trk", "b.trk"],
            vec!["--track-dir", "tracks"],
            vec![
                "--track",
                "a.trk",
                "--track-dir",
                "tracks",
                "--track-dir",
                "more",
            ],
        ] {
            let mut args = vec!["native-terrain", "prepare-materials"];
            args.extend(selection);
            args.extend([
                "--runner",
                "runner",
                "--models",
                "models",
                "--cache-dir",
                "cache",
                "--work-dir",
                "work",
            ]);
            assert!(Args::try_parse_from(args).is_ok());
        }
        assert!(
            Args::try_parse_from([
                "native-terrain",
                "prepare-materials",
                "--runner",
                "runner",
                "--models",
                "models",
                "--cache-dir",
                "cache",
                "--work-dir",
                "work"
            ])
            .is_err()
        );
    }

    #[test]
    fn discovery_recurses_sorts_and_deduplicates_explicit_paths() {
        let root = std::env::temp_dir().join(reverserally_game::profiles::new_id());
        let nested = root.join("nested");
        std::fs::create_dir_all(&nested).unwrap();
        let a = root.join("a.trk");
        let b = nested.join("b.TRK");
        std::fs::write(&a, []).unwrap();
        std::fs::write(&b, []).unwrap();
        std::fs::write(root.join("ignored.txt"), []).unwrap();
        std::fs::write(root.join("native.track"), []).unwrap();
        let tracks = collect_tracks(vec![b.clone()], &[root.clone(), nested]).unwrap();
        assert_eq!(tracks, [b, a]);
        std::fs::remove_dir_all(&root).unwrap();
        std::fs::create_dir(&root).unwrap();
        assert!(collect_tracks(Vec::new(), std::slice::from_ref(&root)).is_err());
        std::fs::remove_dir(root).unwrap();
    }
}
