//! Offline reconstruction of every authored material. Palette-independent coverage;
//! the authoritative source map and all physics stay unchanged.
use crate::{
    assets::{records::read_bounded, sha256, track::Track},
    terrain_model as model,
};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::Read,
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
};

mod preparation;
pub use preparation::{prepare, prepare_controlled, prepare_many_controlled};

pub const SIDE: usize = model::SIDE;
pub const CHANNELS: usize = 16;
const BYTES: usize = SIDE * SIDE * CHANNELS;
const MAGIC: &[u8; 8] = b"RRMAT001";
const RECIPE: &str = "all-materials-v2;independent-masks;calibrated;paint-priority-floor;background-largest-remainder;zero-bilinear-fallback";

pub fn recipe() -> String {
    sha256(format!("{};{RECIPE}", model::recipe()).as_bytes())
}
pub fn directory(data: &Path) -> PathBuf {
    data.join("cache/terrain-materials")
}
pub fn filename(land: &[u8]) -> String {
    format!("{}-{}.rrmat", sha256(land), recipe())
}
fn recipe_for(runner: &model::Runner) -> String {
    sha256(format!("{};{RECIPE}", runner.recipe()).as_bytes())
}
fn filename_for(land: &[u8], runner: &model::Runner) -> String {
    format!("{}-{}.rrmat", sha256(land), recipe_for(runner))
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Metadata {
    pub recipe_sha256: String,
    pub land_sha256: String,
    pub coverage_sha256: String,
    pub track_sha256: String,
    pub runner_sha256: String,
    pub runtime_sha256: String,
    pub model_sha256: String,
    pub params_sha256: String,
    pub output_side: usize,
    pub channels: [u8; 16],
}
pub struct Prepared {
    pub metadata: Metadata,
    pub coverage: Vec<u8>,
}

/// Reconstruction is exclusively for the low-resolution GR1 surface map.
pub fn require_gr1(track: &Track) -> Result<()> {
    ensure!(
        track.gr2.is_none(),
        "GR2 tracks use native 2048² terrain; reconstruction is only for GR1 tracks"
    );
    require_gr1_surface(&track.land)
}

fn require_gr1_surface(land: &[u8]) -> Result<()> {
    ensure!(
        land.len() == 512 * 512,
        "Terrain reconstruction requires a GR1 512² surface; native GR2 terrain is not reconstructed"
    );
    Ok(())
}

fn validate(coverage: &[u8]) -> Result<()> {
    ensure!(
        coverage.len() == BYTES,
        "Invalid material coverage dimensions"
    );
    ensure!(
        coverage
            .as_chunks::<16>()
            .0
            .iter()
            .all(|p| p.iter().map(|&v| u16::from(v)).sum::<u16>() == 255),
        "Material coverage must partition each texel"
    );
    Ok(())
}
pub fn load(cache: &Path, land: &[u8]) -> Result<Prepared> {
    require_gr1_surface(land)?;
    let mut errors = Vec::new();
    for runner in model::RUNNERS {
        let path = cache.join(filename_for(land, runner));
        match load_file(&path, land) {
            Ok(prepared) => return Ok(prepared),
            Err(error) => errors.push(format!("{}: {error:#}", path.display())),
        }
    }
    anyhow::bail!(
        "Reconstructed terrain needs preparation: {}",
        errors.join("\n")
    )
}

fn load_file(path: &Path, land: &[u8]) -> Result<Prepared> {
    let bytes = read_bounded(path, 80 * 1024 * 1024)?;
    let prepared = decode(&bytes, land)?;
    let name = format!("{}-{}.rrmat", sha256(land), prepared.metadata.recipe_sha256);
    ensure!(
        path.file_name().is_some_and(|file| file == name.as_str()),
        "Material filename/recipe mismatch"
    );
    Ok(prepared)
}

/// Writable cache first, then portable, read-only prepared assets. Every candidate
/// is independently validated; a corrupt user cache cannot mask a valid bundle.
pub fn load_available(data: &Path, land: &[u8]) -> Result<Prepared> {
    require_gr1_surface(land)?;
    let executable = crate::paths::executable_directory()?;
    load_candidates(
        &[
            directory(data),
            data.join("assets/terrain"),
            executable.join("assets/terrain"),
        ],
        land,
    )
}
fn load_candidates(candidates: &[PathBuf], land: &[u8]) -> Result<Prepared> {
    let mut errors = Vec::new();
    for dir in candidates {
        match load(dir, land) {
            Ok(prepared) => return Ok(prepared),
            Err(error) => errors.push(format!("{error:#}")),
        }
    }
    anyhow::bail!("{}", errors.join("\n"))
}

#[derive(Clone, Default)]
pub struct Control {
    cancelled: Arc<AtomicBool>,
    progress: Arc<Mutex<String>>,
}
impl Control {
    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::Relaxed);
    }
    pub fn progress(&self) -> String {
        self.progress.lock().unwrap().clone()
    }
    pub fn check(&self) -> Result<()> {
        ensure!(
            !self.cancelled.load(Ordering::Relaxed),
            "Preparation cancelled"
        );
        Ok(())
    }
    pub fn phase(&self, message: impl Into<String>) -> Result<()> {
        self.check()?;
        *self.progress.lock().unwrap() = message.into();
        Ok(())
    }
}

/// The loading screen skipped a session load's preparation.
#[derive(Debug)]
pub struct Skipped;
impl std::fmt::Display for Skipped {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("Terrain upscaling skipped")
    }
}
impl std::error::Error for Skipped {}

/// The preparation a session load is waiting on, for its loading screen.
static LOADING: Mutex<Option<Control>> = Mutex::new(None);

/// Progress of a session load's one-time preparation, while one runs.
pub fn loading_progress() -> Option<String> {
    LOADING.lock().unwrap().as_ref().map(Control::progress)
}

/// Stop a session load's preparation, waiting up to `wait` for its runner to
/// be killed. The load continues without reconstruction.
pub fn skip_loading_preparation(wait: std::time::Duration) {
    if let Some(control) = LOADING.lock().unwrap().as_ref() {
        control.cancel();
    }
    let deadline = std::time::Instant::now() + wait;
    while LOADING.lock().unwrap().is_some() && std::time::Instant::now() < deadline {
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
}

/// Prepare coverage for a GR1 surface a session load admitted, on its
/// loading worker. This and explicit preparation (the CLI and editor import)
/// are the only paths that run the model. Publishes into the writable cache.
pub fn prepare_loaded(data: &Path, land: &[u8], track_sha256: &str) -> Result<Prepared> {
    struct Shown(Control);
    impl Drop for Shown {
        fn drop(&mut self) {
            let mut loading = LOADING.lock().unwrap();
            if loading
                .as_ref()
                .is_some_and(|c| Arc::ptr_eq(&c.cancelled, &self.0.cancelled))
            {
                *loading = None;
            }
        }
    }
    require_gr1_surface(land)?;
    let (runner, models) = managed_tools(data)?;
    let control = Control::default();
    control.phase("Starting terrain upscaling...")?;
    *LOADING.lock().unwrap() = Some(control.clone());
    let _shown = Shown(control.clone());
    let cache = directory(data);
    let work = data
        .join("cache/terrain-work")
        .join(crate::profiles::new_id());
    let result = preparation::prepare_sources(
        &[preparation::Source::Loaded { land, track_sha256 }],
        &runner,
        &models,
        &cache,
        &work,
        &control,
    )
    .and_then(|_| load(&cache, land));
    let skipped = control.check().is_err();
    // Logs stay for a failure; a finished or skipped run leaves nothing to
    // inspect, so removing its work folder is best effort.
    if result.is_ok() || skipped {
        let _ = fs::remove_dir_all(&work);
    }
    match result {
        Err(_) if skipped => Err(Skipped.into()),
        result => result,
    }
}

/// Supported preparation tools ship as assets; no downloads or PATH discovery.
pub fn managed_tools(data: &Path) -> Result<(PathBuf, PathBuf)> {
    let package = model::host_runner()?;
    let executable = crate::paths::executable_directory()?;
    for root in [
        data.join("assets/terrain-tools"),
        executable.join("assets/terrain-tools"),
    ] {
        let runner = root.join(package.directory).join(package.executable);
        let models = root.join("models");
        if runner.is_file() {
            preparation::validate_tools(&runner, &models)?;
            return Ok((runner, models));
        }
    }
    anyhow::bail!(
        "Terrain preparation tools for {}/{} are missing. Restore assets/terrain-tools from the game package and retry. Textured remains available.",
        std::env::consts::OS,
        std::env::consts::ARCH
    )
}

fn decode(bytes: &[u8], land: &[u8]) -> Result<Prepared> {
    ensure!(
        bytes.len() >= 12 && &bytes[..8] == MAGIC,
        "Invalid material header"
    );
    let n = u32::from_le_bytes(bytes[8..12].try_into()?) as usize;
    ensure!(
        n <= 65536 && n <= bytes.len() - 12,
        "Invalid material metadata length"
    );
    let m: Metadata = serde_json::from_slice(&bytes[12..12 + n])?;
    ensure!(
        land.len() == 512 * 512 && m.land_sha256 == sha256(land),
        "Material source mismatch"
    );
    ensure!(
        model::RUNNERS
            .iter()
            .any(|runner| m.recipe_sha256 == recipe_for(runner)
                && m.runner_sha256 == runner.sha256
                && m.runtime_sha256 == runner.runtime_hash())
            && m.model_sha256 == model::WEIGHTS
            && m.params_sha256 == model::PARAMS,
        "Material recipe/model mismatch"
    );
    ensure!(
        m.output_side == SIDE && m.channels == std::array::from_fn(|i| i as u8),
        "Invalid material layout"
    );
    let mut coverage = Vec::with_capacity(BYTES);
    zstd::stream::read::Decoder::new(&bytes[12 + n..])?
        .take(BYTES as u64 + 1)
        .read_to_end(&mut coverage)?;
    validate(&coverage)?;
    ensure!(
        sha256(&coverage) == m.coverage_sha256,
        "Material checksum mismatch"
    );
    Ok(Prepared {
        metadata: m,
        coverage,
    })
}
fn encode(p: &Prepared) -> Result<Vec<u8>> {
    validate(&p.coverage)?;
    let header = serde_json::to_vec(&p.metadata)?;
    let mut bytes = MAGIC.to_vec();
    bytes.extend((header.len() as u32).to_le_bytes());
    bytes.extend(header);
    bytes.extend(zstd::stream::encode_all(p.coverage.as_slice(), 3)?);
    Ok(bytes)
}

// One shared partition at each texel, including anti-aliased colour contacts.
// Exact byte sums avoid ground showing through a seam between material masks.
fn partition(weights: [f64; 16], budget: usize) -> [u8; 16] {
    let total = weights.iter().sum::<f64>();
    if budget == 0 {
        return [0; 16];
    }
    let scaled = weights.map(|w| w / total * budget as f64);
    let mut out = scaled.map(|w| w.floor() as u8);
    let mut order = std::array::from_fn::<_, 16, _>(|i| i);
    order.sort_by(|&a, &b| {
        (scaled[b] - f64::from(out[b]))
            .total_cmp(&(scaled[a] - f64::from(out[a])))
            .then(a.cmp(&b))
    });
    let left = budget - out.iter().map(|&v| usize::from(v)).sum::<usize>();
    for &i in order.iter().take(left) {
        out[i] += 1;
    }
    out
}
fn prior(land: &[u8], side: usize, x: usize, y: usize) -> [f64; 16] {
    let px = (x as f64 + 0.5) / 4. - 0.5;
    let py = (y as f64 + 0.5) / 4. - 0.5;
    let ix = px.floor() as isize;
    let iy = py.floor() as isize;
    let tx = px - ix as f64;
    let ty = py - iy as f64;
    let mut w = [0.; 16];
    for (dx, wx) in [(0, 1. - tx), (1, tx)] {
        for (dy, wy) in [(0, 1. - ty), (1, ty)] {
            let sx = (ix + dx).clamp(0, side as isize - 1) as usize;
            let sy = (iy + dy).clamp(0, side as isize - 1) as usize;
            w[land[sy * side + sx] as usize] += wx * wy;
        }
    }
    w
}
fn combine(
    channels: &[Vec<u8>],
    land: &[u8],
    side: usize,
    lut: &[f64],
    control: &Control,
) -> Result<Vec<u8>> {
    let target = side * 4;
    let mut out = Vec::with_capacity(target * target * 16);
    let background_id = land.iter().copied().find(|id| !(9..=12).contains(id));
    for i in 0..target * target {
        if i % 4096 == 0 {
            control.check()?;
        }
        let mut w = std::array::from_fn::<_, 16, _>(|c| {
            if channels[c].is_empty() {
                0.
            } else {
                lut[channels[c][i] as usize]
            }
        });
        // Reserve calibrated paint coverage before distributing the remaining
        // coverage among other materials, so ground masks cannot erode paint.
        let paint_total = w[9..13].iter().sum::<f64>().max(1.);
        let mut p = [0u8; 16];
        for c in 9..13 {
            p[c] = (w[c] / paint_total * 255.).floor() as u8;
            w[c] = 0.;
        }
        let remaining = 255 - p.iter().map(|&v| usize::from(v)).sum::<usize>();
        if remaining > 0 {
            if w.iter().sum::<f64>() < 1e-8 {
                w = prior(land, side, i % target, i / target);
                w[9..13].fill(0.);
            }
            if w.iter().sum::<f64>() < 1e-8 {
                if let Some(id) = background_id {
                    w[id as usize] = 1.;
                } else {
                    // A track containing paint exclusively has no underlying
                    // ground identity; its strongest paint completes the surface.
                    let c = if p.iter().all(|&v| v == 0) {
                        land[(i / target / 4) * side + i % target / 4] as usize
                    } else {
                        (9..13).max_by_key(|&c| p[c]).unwrap()
                    };
                    p[c] += remaining as u8;
                    out.extend(p);
                    continue;
                }
            }
            let background = partition(w, remaining);
            for c in 0..16 {
                p[c] += background[c];
            }
        }
        out.extend(p);
    }
    Ok(out)
}

#[cfg(test)]
fn test_materials(land: &[u8]) -> Prepared {
    let mut coverage = vec![0; BYTES];
    for p in coverage.as_chunks_mut::<16>().0 {
        p[7] = 255;
    }
    let metadata = Metadata {
        recipe_sha256: recipe(),
        land_sha256: sha256(land),
        coverage_sha256: sha256(&coverage),
        track_sha256: "source".into(),
        runner_sha256: model::RUNNER.into(),
        runtime_sha256: model::LLVM_OPENMP.into(),
        model_sha256: model::WEIGHTS.into(),
        params_sha256: model::PARAMS.into(),
        output_side: SIDE,
        channels: std::array::from_fn(|i| i as u8),
    };
    Prepared { metadata, coverage }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bundled_gr1_tracks_have_matching_portable_materials() {
        let assets = Path::new(env!("GAME_ROOT")).join("assets");
        let files = crate::assets::distribution::distribution_files(&assets).unwrap();
        let mut expected = std::collections::BTreeSet::new();
        for path in &files {
            if path.to_ascii_lowercase().ends_with(".trk") {
                let track = Track::decode(&fs::read(assets.join(path)).unwrap()).unwrap();
                if expected.insert(format!("terrain/{}", filename(&track.land))) {
                    load(&assets.join("terrain"), &track.land)
                        .unwrap_or_else(|error| panic!("{path}: {error:#}"));
                }
            }
        }
        let shipped: std::collections::BTreeSet<_> = files
            .into_iter()
            .filter(|p| p.starts_with("terrain/"))
            .collect();
        assert_eq!(expected, shipped);
    }

    #[test]
    fn cancellation_never_starts_inference_or_creates_work() {
        let control = Control::default();
        control.cancel();
        let root = std::env::temp_dir().join(crate::profiles::new_id());
        let error = prepare_controlled(
            &root.join("missing.trk"),
            &root,
            &root,
            &root,
            &root,
            &control,
        )
        .unwrap_err();
        assert!(error.to_string().contains("cancelled"));
        assert!(!root.exists());
        assert!(combine(&vec![vec![0; 64]; 16], &[7; 4], 2, &[0.; 256], &control).is_err());
    }

    #[test]
    fn terrain_tools_match_pinned_hashes() {
        let root = Path::new(env!("GAME_ROOT")).join("assets");
        for (file, hash) in [
            ("windows/llvm21/realesrgan-ncnn-vulkan.exe", model::RUNNER),
            ("windows/llvm21/libomp.dll", model::LLVM_OPENMP),
            ("models/realesrgan-x4plus-anime.bin", model::WEIGHTS),
            ("models/realesrgan-x4plus-anime.param", model::PARAMS),
            (
                "macos/upstream-20220424/realesrgan-ncnn-vulkan",
                model::MACOS.sha256,
            ),
            (
                "linux/upstream-20220424/realesrgan-ncnn-vulkan",
                model::LINUX.sha256,
            ),
        ] {
            assert_eq!(
                sha256(&fs::read(root.join("terrain-tools").join(file)).unwrap()),
                hash
            );
        }
        let tools = root.join("terrain-tools");
        assert!(!tools.join("windows/vcomp140.dll").exists());
        let build: serde_json::Value =
            serde_json::from_slice(&fs::read(tools.join("windows/llvm21/build.json")).unwrap())
                .unwrap();
        assert_eq!(build["runner_sha256"], model::RUNNER);
        assert_eq!(build["runtime_sha256"], model::LLVM_OPENMP);
        assert_eq!(build["runtime_file"], "libomp.dll");
        assert!(tools.join("LLVM-OpenMP-LICENSE.txt").is_file());
        // A corrupt local override must not hide a valid bundled asset.
        let scratch = std::env::temp_dir().join(crate::profiles::new_id());
        fs::create_dir(&scratch).unwrap();
        let source = Track::decode(&fs::read(root.join("tracks/RR/kaward.trk")).unwrap()).unwrap();
        let bad = scratch.join(filename(&source.land));
        fs::write(&bad, b"corrupted").unwrap();
        let good = scratch.join("good");
        fs::create_dir(&good).unwrap();
        fs::write(
            good.join(filename(&source.land)),
            encode(&test_materials(&source.land)).unwrap(),
        )
        .unwrap();
        assert!(load_candidates(&[scratch.clone(), good], &source.land).is_ok());
        assert_eq!(fs::read(bad).unwrap(), b"corrupted");
        fs::remove_dir_all(scratch).unwrap();
    }
    #[test]
    fn native_cache_recipes_are_portable_distinct_and_bind_runner_provenance() {
        let root = Path::new(env!("GAME_ROOT")).join("assets");
        let track = Track::decode(&fs::read(root.join("tracks/RR/kaward.trk")).unwrap()).unwrap();
        let mut prepared = test_materials(&track.land);
        let scratch = std::env::temp_dir().join(crate::profiles::new_id());
        fs::create_dir(&scratch).unwrap();
        let original_key = filename(&track.land);
        fs::write(scratch.join(&original_key), b"rejected Windows cache").unwrap();
        for runner in [&model::MACOS, &model::LINUX] {
            prepared.metadata.recipe_sha256 = recipe_for(runner);
            prepared.metadata.runner_sha256 = runner.sha256.into();
            prepared.metadata.runtime_sha256 = runner.runtime_hash().into();
            let key = filename_for(&track.land, runner);
            assert_ne!(key, original_key);
            fs::write(scratch.join(&key), encode(&prepared).unwrap()).unwrap();
            let loaded = load(&scratch, &track.land).unwrap();
            assert_eq!(loaded.metadata.runner_sha256, runner.sha256);
            assert!(loaded.coverage == prepared.coverage);
            prepared.metadata.runner_sha256 = model::RUNNER.into();
            assert!(decode(&encode(&prepared).unwrap(), &track.land).is_err());
            fs::remove_file(scratch.join(key)).unwrap();
        }
        assert_eq!(
            fs::read(scratch.join(original_key)).unwrap(),
            b"rejected Windows cache"
        );
        fs::remove_dir_all(scratch).unwrap();
    }
    #[test]
    fn shared_partition_retains_nonpaint_identity_and_fills_no_seams() {
        let mut channels = vec![vec![0; 64]; 16];
        channels[7].fill(128);
        channels[9].fill(128);
        let lut: Vec<_> = (0..256).map(|v| f64::from(v) / 255.).collect();
        let out = combine(&channels, &[7, 9, 7, 9], 2, &lut, &Control::default()).unwrap();
        for p in out.as_chunks::<16>().0 {
            assert_eq!(p.iter().map(|&v| u16::from(v)).sum::<u16>(), 255);
            assert!(p[7] >= 127 && p[9] >= 127);
        }
        // Competing ground coverage never changes the calibrated paint mask.
        channels[0].fill(255);
        channels[9].fill(91);
        channels[10].fill(31);
        let out = combine(&channels, &[0, 7, 9, 10], 2, &lut, &Control::default()).unwrap();
        assert!(
            out.as_chunks::<16>()
                .0
                .iter()
                .all(|p| p[9] == 91 && p[10] == 31)
        );
        channels.iter_mut().for_each(|c| c.fill(0));
        let out = combine(&channels, &[7, 7, 7, 7], 2, &lut, &Control::default()).unwrap();
        assert!(out.as_chunks::<16>().0.iter().all(|p| p[7] == 255));
    }
    #[test]
    fn material_cache_rejects_wrong_source_layout_and_corruption() {
        let land = vec![7; 512 * 512];
        let mut p = test_materials(&land);
        let bytes = encode(&p).unwrap();
        assert_eq!(decode(&bytes, &land).unwrap().coverage, p.coverage);
        p.metadata.runtime_sha256 = "other runtime".into();
        assert!(decode(&encode(&p).unwrap(), &land).is_err());
        p.metadata.runtime_sha256 = model::LLVM_OPENMP.into();
        assert!(decode(&bytes, &vec![9; 512 * 512]).is_err());
        assert!(decode(&bytes[..bytes.len() - 2], &land).is_err());
        p.metadata.channels.swap(7, 9);
        assert!(decode(&encode(&p).unwrap(), &land).is_err());
        p.coverage[0] = 1;
        assert!(encode(&p).is_err());
    }
}
