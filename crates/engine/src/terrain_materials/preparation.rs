//! Shared, bounded preparation for one track or a collection. Scheduling is an
//! output-preserving optimization of the pinned single-worker reference recipe.
use super::*;
use std::{
    collections::{BTreeMap, BTreeSet},
    fmt,
    io::{BufRead, BufReader, Write},
    process::{Command, Stdio},
    time::{Duration, Instant},
};

// Tests cross a batch boundary with a few tracks. Three keep the ignored real
// batch test's three tracks in one batch.
const BATCH_SIZE: usize = if cfg!(test) { 3 } else { 32 };
const STALL_TIMEOUT: Duration = Duration::from_secs(120);

#[cfg(test)]
mod tests;

pub fn prepare(
    track: &Path,
    runner: &Path,
    models: &Path,
    cache: &Path,
    work: &Path,
) -> Result<serde_json::Value> {
    prepare_controlled(track, runner, models, cache, work, &Control::default())
}
pub fn prepare_controlled(
    track: &Path,
    runner: &Path,
    models: &Path,
    cache: &Path,
    work: &Path,
    control: &Control,
) -> Result<serde_json::Value> {
    let report =
        prepare_many_controlled(&[track.to_path_buf()], runner, models, cache, work, control)?;
    let mut track = report["tracks"][0].clone();
    if track["status"] == "prepared" {
        track["timings_seconds"] = report["timings_seconds"].clone();
        track["workers"] = report["batches"][0]["workers"].clone();
    }
    Ok(track)
}

/// A track to prepare: a file, re-read before publication in case it changed,
/// or a surface a session load already admitted.
pub(super) enum Source<'a> {
    File(&'a Path),
    Loaded {
        land: &'a [u8],
        track_sha256: &'a str,
    },
}

struct Candidate {
    land: Vec<u8>,
    ids: Vec<u8>,
    sources: Vec<(Option<PathBuf>, String)>,
}
struct Staged {
    path: PathBuf,
    name: String,
    report: serde_json::Value,
}
#[derive(Default, serde::Serialize)]
struct Timings {
    check: f64,
    inputs: f64,
    inference: f64,
    outputs: f64,
    combine: f64,
    validate_and_save: f64,
    total: f64,
}

pub fn prepare_many_controlled(
    tracks: &[PathBuf],
    runner: &Path,
    models: &Path,
    cache: &Path,
    work: &Path,
    control: &Control,
) -> Result<serde_json::Value> {
    let sources: Vec<_> = tracks.iter().map(|path| Source::File(path)).collect();
    prepare_sources(&sources, runner, models, cache, work, control)
}

pub(super) fn prepare_sources(
    tracks: &[Source<'_>],
    runner: &Path,
    models: &Path,
    cache: &Path,
    work: &Path,
    control: &Control,
) -> Result<serde_json::Value> {
    let started = Instant::now();
    control.check()?;
    ensure!(!tracks.is_empty(), "Select at least one track");
    let mut reports = Vec::new();
    let mut batches = Vec::new();
    let mut checked_tools = false;
    let mut package = None;
    let mut cached = 0;
    let mut prepared = 0;
    let mut shared = 0;
    let mut timings = Timings::default();
    for (batch_index, paths) in tracks.chunks(BATCH_SIZE).enumerate() {
        control.phase(format!(
            "Checking tracks {} / {}...",
            batch_index * BATCH_SIZE + 1,
            tracks.len()
        ))?;
        let check_started = Instant::now();
        let mut candidates: Vec<Candidate> = Vec::new();
        let mut by_land = BTreeMap::<String, usize>::new();
        for source in paths {
            control.check()?;
            let (land, source) = match *source {
                Source::File(path) => {
                    let raw = read_bounded(path, crate::assets::track::MAX_SIZE)?;
                    let track = Track::decode(&raw)?;
                    require_gr1(&track)?;
                    (track.land, (Some(path.to_path_buf()), sha256(&raw)))
                }
                Source::Loaded { land, track_sha256 } => {
                    require_gr1_surface(land)?;
                    (land.to_vec(), (None, track_sha256.to_owned()))
                }
            };
            if let Ok(p) = load(cache, &land) {
                let destination = cache.join(format!(
                    "{}-{}.rrmat",
                    sha256(&land),
                    p.metadata.recipe_sha256
                ));
                cached += 1;
                reports.push(
                    serde_json::json!({"status":"hit","path":destination,"metadata":p.metadata}),
                );
                continue;
            }
            let land_hash = sha256(&land);
            if let Some(&index) = by_land.get(&land_hash) {
                candidates[index].sources.push(source);
                shared += 1;
                continue;
            }
            by_land.insert(land_hash, candidates.len());
            candidates.push(Candidate {
                ids: (0..16).filter(|id| land.contains(id)).collect(),
                land,
                sources: vec![source],
            });
        }
        if candidates.is_empty() {
            timings.check += check_started.elapsed().as_secs_f64();
            continue;
        }
        if !checked_tools {
            package = Some(validate_tools(runner, models)?);
            ensure!(
                !work.try_exists()?,
                "Preparation work directory already exists; choose a new directory"
            );
            fs::create_dir_all(work)?;
            checked_tools = true;
        }
        let package = package.context("Terrain runner was not validated")?;
        // Preserve a rejected cache only during explicit preparation, after
        // admitting the tools. Portable caches from other recipes stay intact.
        for candidate in &candidates {
            let destination = cache.join(filename_for(&candidate.land, package));
            if destination.try_exists()? {
                fs::rename(
                    &destination,
                    destination.with_extension(format!("rejected-{}", crate::profiles::new_id())),
                )?;
            }
        }
        timings.check += check_started.elapsed().as_secs_f64();
        let batch = work.join(format!("batch-{batch_index:03}"));
        let inputs = batch.join("input");
        fs::create_dir_all(&inputs)?;
        let input_started = Instant::now();
        for (index, item) in candidates.iter().enumerate() {
            control.phase(format!(
                "Preparing masks for track {} / {}...",
                index + 1,
                candidates.len()
            ))?;
            for &id in &item.ids {
                control.check()?;
                model::png_write(&inputs.join(mask_name(index, id)), &item.land, id)?;
            }
        }
        timings.inputs += input_started.elapsed().as_secs_f64();
        let (workers, (staged, attempt)) =
            with_worker_fallback(control, &batch, |workers, attempt| {
                let tools = Tools {
                    runner,
                    models,
                    package,
                };
                run_attempt(&candidates, tools, &inputs, attempt, workers, control)
            })?;
        timings.inference += attempt.inference;
        timings.outputs += attempt.outputs;
        timings.combine += attempt.combine;
        timings.validate_and_save += attempt.validate_and_save;
        control.phase(format!(
            "Saving prepared terrain {} / {}...",
            batch_index + 1,
            tracks.len().div_ceil(BATCH_SIZE)
        ))?;
        let publish_started = Instant::now();
        publish(&candidates, &staged, cache, control)?;
        timings.validate_and_save += publish_started.elapsed().as_secs_f64();
        prepared += staged.len();
        for mut item in staged {
            item.report["path"] = serde_json::json!(cache.join(&item.name));
            reports.push(item.report);
        }
        batches.push(serde_json::json!({"workers":workers,"tracks":candidates.len(),"timings_seconds":attempt}));
    }
    timings.total = started.elapsed().as_secs_f64();
    let report = serde_json::json!({"status":"ready","requested":tracks.len(),"prepared":prepared,"cached":cached,"shared":shared,"tracks":reports,"batches":batches,"timings_seconds":timings});
    if checked_tools {
        fs::write(
            work.join("manifest.json"),
            serde_json::to_vec_pretty(&report)?,
        )?;
    }
    Ok(report)
}

pub(super) fn validate_tools(runner: &Path, models: &Path) -> Result<&'static model::Runner> {
    let hash = sha256(&read_bounded(runner, 128 * 1024 * 1024)?);
    let package = model::RUNNERS
        .into_iter()
        .find(|package| package.sha256 == hash)
        .context("Unrecognized terrain runner hash; restore terrain tools from the game package")?;
    ensure!(
        package.sha256 == model::host_runner()?.sha256,
        "Terrain runner is for a different operating system or architecture"
    );
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        ensure!(
            fs::metadata(runner)?.permissions().mode() & 0o111 != 0,
            "Terrain runner is not executable; restore terrain tools from the game package"
        );
    }
    let mut files = vec![
        (models.join(format!("{}.bin", model::MODEL)), model::WEIGHTS),
        (
            models.join(format!("{}.param", model::MODEL)),
            model::PARAMS,
        ),
    ];
    if let Some((file, hash)) = package.runtime {
        files.push((
            runner.parent().context("Runner directory")?.join(file),
            hash,
        ));
    }
    for (path, hash) in files {
        ensure!(
            sha256(&read_bounded(&path, 128 * 1024 * 1024)?) == hash,
            "Unrecognized tool/model hash: {}",
            path.display()
        );
    }
    Ok(package)
}
fn mask_name(track: usize, id: u8) -> String {
    format!("track-{track:02}-material-{id:02}.png")
}

#[derive(Debug)]
struct InferenceFailure;
impl fmt::Display for InferenceFailure {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("Terrain inference failed")
    }
}
impl std::error::Error for InferenceFailure {}

fn with_worker_fallback<T>(
    control: &Control,
    batch: &Path,
    mut run: impl FnMut(usize, &Path) -> Result<T>,
) -> Result<(usize, T)> {
    control.check()?;
    match run(2, &batch.join("attempt-2")) {
        Ok(result) => Ok((2, result)),
        Err(error) if error.is::<InferenceFailure>() => {
            control.phase("GPU preparation failed; retrying with one inference worker...")?;
            run(1, &batch.join("attempt-1"))
                .map(|result| (1, result))
                .with_context(|| {
                    format!("Two-worker attempt failed: {error:#}. One-worker retry also failed; logs retained at {}", batch.display())
                })
        }
        Err(error) => Err(error),
    }
}

fn read_log(
    stderr: std::process::ChildStderr,
    mut log: fs::File,
    expected: BTreeMap<String, (usize, u8)>,
    send: std::sync::mpsc::Sender<Result<(usize, u8), String>>,
) -> Result<()> {
    let result = (|| {
        let mut source = BufReader::new(stderr);
        let mut line = Vec::new();
        // Bound allocation as well as parsing, even if the child emits no newline.
        while source
            .by_ref()
            .take(128 * 1024 + 1)
            .read_until(b'\n', &mut line)?
            != 0
        {
            ensure!(line.len() <= 128 * 1024, "Invalid inference log line");
            log.write_all(&line)?;
            let text = String::from_utf8_lossy(&line);
            if let Some(item) = completion(&text, &expected) {
                let _ = send.send(Ok(item));
            }
            line.clear();
        }
        Ok(())
    })();
    if let Err(error) = &result {
        let _ = send.send(Err(format!("{error:#}")));
    }
    result
}

fn completion(line: &str, expected: &BTreeMap<String, (usize, u8)>) -> Option<(usize, u8)> {
    let (_, output) = line.trim_end().rsplit_once(" -> ")?;
    let name = output.strip_suffix(" done")?.rsplit(['/', '\\']).next()?;
    expected.get(name).copied()
}

struct Running(std::process::Child);
impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}
/// The validated terrain runner, its model directory and their admitted identity.
#[derive(Clone, Copy)]
struct Tools<'a> {
    runner: &'a Path,
    models: &'a Path,
    package: &'a model::Runner,
}

fn run_attempt(
    tracks: &[Candidate],
    tools: Tools<'_>,
    inputs: &Path,
    work: &Path,
    workers: usize,
    control: &Control,
) -> Result<(Vec<Staged>, Timings)> {
    let Tools {
        runner,
        models,
        package,
    } = tools;
    let started = Instant::now();
    let outputs = work.join("output");
    let pending = work.join("pending");
    fs::create_dir_all(&outputs)?;
    fs::create_dir(&pending)?;
    let expected: BTreeMap<_, _> = tracks
        .iter()
        .enumerate()
        .flat_map(|(i, t)| t.ids.iter().map(move |&id| (mask_name(i, id), (i, id))))
        .collect();
    let total = expected.len();
    let lut: Vec<f64> = serde_json::from_str(model::TRANSFER)?;
    ensure!(
        lut.len() == 256
            && lut.windows(2).all(|v| v[0] <= v[1])
            && lut.iter().all(|v| v.is_finite() && (0. ..=1.).contains(v)),
        "Invalid coverage transfer"
    );
    let staging = Staging {
        outputs: &outputs,
        pending: &pending,
        lut: &lut,
        control,
        package,
    };
    let mut completed = vec![BTreeSet::new(); tracks.len()];
    let mut finished: Vec<Option<Staged>> = (0..tracks.len()).map(|_| None).collect();
    let mut timings = Timings::default();
    let inference_started = Instant::now();
    let (send, receive) = std::sync::mpsc::channel();
    std::thread::scope(|scope| -> Result<()> {
        let log = fs::File::create(work.join("inference.log"))?;
        let mut command = Command::new(runner);
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            command.creation_flags(0x08000000);
        }
        let jobs = format!("1:{workers}:1");
        let child = command
            .arg("-m")
            .arg(models)
            .args([
                "-n",
                model::MODEL,
                "-s",
                "4",
                "-t",
                "128",
                "-j",
                &jobs,
                "-i",
            ])
            .arg(inputs)
            .arg("-o")
            .arg(&outputs)
            .args(["-f", "png", "-v"])
            .stdin(Stdio::null())
            .stdout(log.try_clone()?)
            .stderr(Stdio::piped())
            .spawn()
            .context("Start offline material upscaler")?;
        // Owned inside scope: errors/cancellation kill and reap the child before
        // scope teardown joins a reader that may still be waiting on its pipe.
        let mut running = Running(child);
        let stderr = running.0.stderr.take().context("Inference stderr")?;
        let reader = scope.spawn(move || read_log(stderr, log, expected, send));
        let mut saved = 0;
        let mut finalized = 0;
        let mut last_progress = Instant::now();
        let mut last_status = Instant::now() - Duration::from_secs(1);
        loop {
            control.check()?;
            for event in receive.try_iter() {
                let (index, id) = event.map_err(anyhow::Error::msg)?;
                if completed[index].insert(id) {
                    saved += 1;
                    last_progress = Instant::now();
                }
                if finished[index].is_none() && completed[index].len() == tracks[index].ids.len() {
                    control.phase(format!(
                        "Finishing track {} / {}; reconstructed {saved} / {total} masks...",
                        index + 1,
                        tracks.len()
                    ))?;
                    finished[index] = Some(staging.finish(index, &tracks[index], &mut timings)?);
                    finalized += 1;
                }
            }
            if let Some(status) = running.0.try_wait()? {
                if !status.success() {
                    return Err(anyhow::Error::new(InferenceFailure).context(format!(
                        "Terrain runner exited with {status}; see {}",
                        work.join("inference.log").display()
                    )));
                }
                reader
                    .join()
                    .map_err(|_| anyhow::anyhow!("Inference log reader stopped"))??;
                break;
            }
            ensure!(last_progress.elapsed() < STALL_TIMEOUT, InferenceFailure);
            if last_status.elapsed() >= Duration::from_millis(200) {
                control.phase(if tracks.len() == 1 {
                    format!("Reconstructing {saved} / {total} masks...")
                } else {
                    format!(
                        "Reconstructing {saved} / {total} masks; finished {finalized} / {} tracks...",
                        tracks.len()
                    )
                })?;
                last_status = Instant::now();
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        Ok(())
    })
    .with_context(|| format!("Preparation logs retained at {}", work.display()))?;
    timings.inference = inference_started.elapsed().as_secs_f64();
    // Drain acknowledgements that arrived just before process exit, then require
    // every mask to be explicitly saved and every staged result to validate.
    for event in receive.try_iter() {
        let (index, id) = event.map_err(anyhow::Error::msg)?;
        completed[index].insert(id);
    }
    for (index, item) in tracks.iter().enumerate() {
        ensure!(completed[index].len() == item.ids.len(), InferenceFailure);
        if finished[index].is_none() {
            finished[index] = Some(staging.finish(index, item, &mut timings)?);
        }
    }
    timings.total = started.elapsed().as_secs_f64();
    Ok((finished.into_iter().map(Option::unwrap).collect(), timings))
}

/// Where one inference attempt's masks land and how each finished track is
/// combined, validated and staged for publication.
struct Staging<'a> {
    outputs: &'a Path,
    pending: &'a Path,
    lut: &'a [f64],
    control: &'a Control,
    package: &'a model::Runner,
}

impl Staging<'_> {
    fn finish(&self, index: usize, item: &Candidate, timings: &mut Timings) -> Result<Staged> {
        let Self {
            outputs,
            pending,
            lut,
            control,
            package,
        } = *self;
        let started = Instant::now();
        let mut channels = Vec::with_capacity(CHANNELS);
        for id in 0..16 {
            control.check()?;
            if !item.ids.contains(&id) {
                channels.push(Vec::new());
                continue;
            }
            let image = model::png_read(&outputs.join(mask_name(index, id)))?;
            channels.push(
                image
                    .as_chunks::<3>()
                    .0
                    .iter()
                    .map(|p| ((u16::from(p[0]) + u16::from(p[1]) + u16::from(p[2]) + 1) / 3) as u8)
                    .collect(),
            );
        }
        timings.outputs += started.elapsed().as_secs_f64();
        let started = Instant::now();
        let coverage = combine(&channels, &item.land, 512, lut, control)?;
        timings.combine += started.elapsed().as_secs_f64();
        let metadata = Metadata {
            recipe_sha256: recipe_for(package),
            land_sha256: sha256(&item.land),
            coverage_sha256: sha256(&coverage),
            track_sha256: item.sources[0].1.clone(),
            runner_sha256: package.sha256.into(),
            runtime_sha256: package.runtime_hash().into(),
            model_sha256: model::WEIGHTS.into(),
            params_sha256: model::PARAMS.into(),
            output_side: SIDE,
            channels: std::array::from_fn(|i| i as u8),
        };
        let prepared = Prepared { metadata, coverage };
        let started = Instant::now();
        let bytes = encode(&prepared)?;
        decode(&bytes, &item.land)?;
        control.check()?;
        let name = filename_for(&item.land, package);
        let path = pending.join(&name);
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)?;
        file.write_all(&bytes)?;
        file.sync_all()?;
        timings.validate_and_save += started.elapsed().as_secs_f64();
        Ok(Staged {
            path,
            name,
            report: serde_json::json!({"status":"prepared","metadata":prepared.metadata,"bytes":bytes.len(),"uncompressed_bytes":BYTES}),
        })
    }
}
fn publish(tracks: &[Candidate], staged: &[Staged], cache: &Path, control: &Control) -> Result<()> {
    // Check every source before making any result in this batch visible.
    for track in tracks {
        for (path, hash) in &track.sources {
            let Some(path) = path else {
                continue;
            };
            control.check()?;
            ensure!(
                sha256(&read_bounded(path, 32 * 1024 * 1024)?) == *hash,
                "Track changed during preparation: {}",
                path.display()
            );
        }
    }
    control.check()?;
    fs::create_dir_all(cache)?;
    for (track, item) in tracks.iter().zip(staged) {
        control.check()?;
        let destination = cache.join(&item.name);
        // Stage on the destination filesystem, so custom CLI scratch directories
        // can live on another drive while publication remains atomic.
        let local = cache.join(format!(".{}.tmp", crate::profiles::new_id()));
        let result = (|| -> Result<()> {
            let mut source = fs::File::open(&item.path)?;
            let mut file = fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&local)?;
            std::io::copy(&mut source, &mut file)?;
            file.sync_all()?;
            drop(file);
            control.check()?;
            if let Err(error) = fs::hard_link(&local, &destination) {
                // A concurrent preparation may win publication. Never overwrite
                // it; accept only independently validated current coverage.
                load_file(&destination, &track.land)
                    .with_context(|| format!("Publish prepared terrain: {error}"))?;
            }
            Ok(())
        })();
        // Best-effort cleanup of the stage; a publication error is returned.
        let _ = fs::remove_file(&local);
        result?;
        fs::remove_file(&item.path)?;
    }
    Ok(())
}
