//! Sound packs are complete directories, never mixtures of different packs.
use anyhow::Result;
use std::{
    collections::HashSet,
    fs,
    path::{Path, PathBuf},
};

pub const REQUIRED_NAMES: [&str; 5] = ["engine", "skid", "damage", "ding", "yeah"];
pub const NAMES: [&str; 62] = [
    "engine",
    "skid",
    "damage",
    "ding",
    "yeah",
    "fuel",
    "fastest-lap",
    "win",
    "pit",
    "finish",
    "pit-release",
    "p1",
    "p2",
    "p3",
    "p4",
    "p5",
    "p6",
    "p7",
    "p8",
    "p9",
    "p10",
    "p11",
    "p12",
    "p13",
    "p14",
    "p15",
    "p16",
    "p17",
    "p18",
    "p19",
    "p20",
    "p21",
    "p22",
    "p23",
    "p24",
    // Race-progress calls: the final lap, then two to ten laps left.
    "final-lap",
    "laps-left-2",
    "laps-left-3",
    "laps-left-4",
    "laps-left-5",
    "laps-left-6",
    "laps-left-7",
    "laps-left-8",
    "laps-left-9",
    "laps-left-10",
    // A missed-checkpoint time penalty of five or fifteen seconds, and the
    // end of a qualifying run.
    "penalty-5",
    "penalty-15",
    "qualifying-over",
    // Weather: rain, light then heavy, and thunder.
    "rain-soft",
    "rain-heavy",
    "thunder",
    // Trackside sounds: the beds in `Bed` order, then the pass-by rush and
    // the crowd's gasp, horn and start cheer.
    "crowd-murmur",
    "crowd-cheer",
    "birds",
    "leaves",
    "crickets",
    "cicadas",
    "water",
    "whoosh",
    "crowd-gasp",
    "crowd-horn",
    "crowd-yeah",
];
/// Index of the light rain loop in `NAMES`; the heavy one follows.
pub const RAIN: usize = 48;
/// Index of the thunder loop in `NAMES`.
pub const THUNDER: usize = 50;
/// Index of the first trackside sound in `NAMES`.
pub const TRACKSIDE: usize = 51;
pub const MAX_SAMPLE_BYTES: usize = 8 * 1024 * 1024;
// The original six samples, weather and the trackside sounds may be long;
// the other cues are short announcements.
pub const LEGACY_SAMPLE_COUNT: usize = 6;

pub const fn sample_limit(index: usize) -> usize {
    if index < LEGACY_SAMPLE_COUNT || index >= RAIN {
        MAX_SAMPLE_BYTES
    } else {
        1024 * 1024
    }
}
/// Folder of the original RR pack that automatic selection uses.
pub const DEFAULT_PACK: &str = "RR";

/// Validate the complete sample before playback or import, without an audio device.
#[cfg(feature = "graphics")]
pub fn validate_sample(bytes: &[u8]) -> Result<f32> {
    use anyhow::{Context, ensure};
    ensure!(bytes.len() <= MAX_SAMPLE_BYTES, "WAV exceeds 8 MiB");
    let mut wav = hound::WavReader::new(std::io::Cursor::new(bytes)).context("Invalid WAV")?;
    let spec = wav.spec();
    ensure!(
        (1..=2).contains(&spec.channels) && (8000..=192000).contains(&spec.sample_rate),
        "Unsupported WAV channels/rate"
    );
    ensure!(wav.duration() > 0, "Empty WAV");
    let seconds = wav.duration() as f32 / spec.sample_rate as f32;
    match spec.sample_format {
        hound::SampleFormat::Int => {
            for sample in wav.samples::<i32>() {
                sample?;
            }
        }
        hound::SampleFormat::Float => {
            for sample in wav.samples::<f32>() {
                ensure!(sample?.is_finite(), "Nonfinite WAV sample");
            }
        }
    }
    Ok(seconds)
}

#[derive(Clone, Debug)]
pub struct Entry {
    pub path: PathBuf,
    pub name: String,
}

/// Imported ZIPs can wrap a complete pack in several folders. Never follow links.
pub fn discover_nested(root: &Path) -> Result<Vec<Entry>> {
    fn walk(root: &Path, directory: &Path, depth: usize, entries: &mut Vec<Entry>) -> Result<()> {
        anyhow::ensure!(depth <= 16, "Sound pack nesting exceeds limit");
        if complete(directory) {
            entries.push(Entry {
                path: fs::canonicalize(directory)?,
                name: super::display_path(directory.strip_prefix(root).unwrap_or(directory)),
            });
        }
        let mut children = fs::read_dir(directory)?.collect::<std::io::Result<Vec<_>>>()?;
        children.sort_by_key(|e| e.file_name().to_string_lossy().to_lowercase());
        for child in children {
            if child.file_type()?.is_dir() {
                walk(root, &child.path(), depth + 1, entries)?;
            }
        }
        Ok(())
    }
    let mut entries = Vec::new();
    if root.is_dir() {
        walk(root, root, 0, &mut entries)?;
    }
    Ok(entries)
}

pub fn complete(path: &Path) -> bool {
    REQUIRED_NAMES
        .iter()
        .all(|name| path.join(format!("{name}.wav")).is_file())
}

/// Scan immediate subdirectories. Earlier roots own duplicate pack names.
pub fn discover(roots: &[PathBuf], explicit: Option<&Path>) -> Result<Vec<Entry>> {
    let mut entries = Vec::new();
    let mut seen = HashSet::new();
    for root in roots.iter().filter(|r| r.is_dir()) {
        let mut dirs = fs::read_dir(root)?.collect::<std::io::Result<Vec<_>>>()?;
        dirs.sort_by_key(|e| e.file_name().to_string_lossy().to_lowercase());
        for dir in dirs {
            let name = dir.file_name().to_string_lossy().into_owned();
            if dir.file_type()?.is_dir()
                && complete(&dir.path())
                && seen.insert(name.to_lowercase())
            {
                entries.push(Entry {
                    path: fs::canonicalize(dir.path())?,
                    name,
                });
            }
        }
    }
    if let Some(path) = explicit.filter(|p| complete(p)) {
        let path = fs::canonicalize(path)?;
        if !entries.iter().any(|e| e.path == path) {
            entries.push(Entry {
                name: super::display_path(&path),
                path,
            });
        }
    }
    let mut paths = HashSet::new();
    entries.retain(|e| paths.insert(e.path.clone()));
    entries.sort_by_key(|e| e.name.to_lowercase());
    Ok(entries)
}

#[cfg(all(test, feature = "graphics"))]
mod tests {
    #[test]
    fn rr_pack_is_canonical_mono_pcm_with_seamless_loops() {
        let samples = [
            include_bytes!("../../../../assets/sounds/RR/engine.wav").as_slice(),
            include_bytes!("../../../../assets/sounds/RR/skid.wav"),
            include_bytes!("../../../../assets/sounds/RR/damage.wav"),
            include_bytes!("../../../../assets/sounds/RR/ding.wav"),
            include_bytes!("../../../../assets/sounds/RR/yeah.wav"),
        ];
        for (name, bytes) in super::REQUIRED_NAMES.iter().zip(samples) {
            super::validate_sample(bytes).unwrap();
            let wav = hound::WavReader::new(bytes).unwrap();
            let spec = wav.spec();
            assert_eq!(
                (spec.channels, spec.sample_rate, spec.bits_per_sample),
                (1, 22050, 16),
                "{name}"
            );
            // Canonical header with no extra chunks or trailing bytes.
            assert_eq!(bytes.len(), 44 + wav.duration() as usize * 2, "{name}");
            let pcm: Vec<_> = wav
                .into_samples::<i16>()
                .map(|s| i32::from(s.unwrap()))
                .collect();
            let largest_step = pcm.windows(2).map(|w| (w[1] - w[0]).abs()).max().unwrap();
            let seam = (pcm[0] - pcm[pcm.len() - 1]).abs();
            if matches!(*name, "engine" | "skid") {
                // The loop point is no rougher than the waveform itself.
                assert!(seam <= largest_step, "{name}: {seam} > {largest_step}");
            } else {
                // One-shot cues start and end at silence.
                assert!(
                    pcm[0].abs() <= 64 && pcm[pcm.len() - 1].abs() <= 64,
                    "{name}"
                );
            }
        }
    }
}
