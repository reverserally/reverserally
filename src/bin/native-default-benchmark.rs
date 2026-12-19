//! Fixed rendered race, durable batches and explicitly accepted baselines.
use anyhow::{Context, Result, bail, ensure};
use clap::Parser;
use reverserally_game::assets::{records::read_bounded, sha256};
use reverserally_game::lighting::StartTimeChoice;
use reverserally_game::settings::{self, GameSettings, TerrainFilter};
use reverserally_game::weather::{Mode as WeatherMode, Preset as WeatherPreset, StartingWeather};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    process::Command,
};

const PRESET: &str = include_str!("../../benchmarks/default.json");
const SETTINGS: &str = include_str!("../../benchmarks/default-settings.json");
const METRICS: [&str; 3] = ["average_fps", "p5_fps", "p1_fps"];
const RESOLUTION: [u32; 2] = [3840, 2160];

#[derive(Parser)]
#[command(about = "Run three 4K rendering benchmarks with 24 AI cars (default track: Le Mans 2)")]
struct Args {
    /// Start from a saved game or batch settings.json. Explicit options take precedence.
    /// Keeps 4K, a 144 FPS budget, uncapped rendering and the benchmark assets.
    #[arg(long, value_name = "FILE")]
    settings: Option<PathBuf>,
    /// GR1 .trk or GR2 .track path under the selected asset root's tracks/ folder.
    #[arg(long, value_parser = track_path, value_name = "PATH")]
    track: Option<PathBuf>,
    /// Hold a fixed sky and rain intensity. Otherwise use the settings file's weather.
    #[arg(long, value_enum)]
    weather: Option<WeatherPreset>,
    /// Measure a terrain option using the same fixed race/preset. Different
    /// filters require separate measure-only batches, never a mismatched baseline.
    #[arg(long, value_enum)]
    terrain_filter: Option<TerrainFilter>,
    /// Enable prepared GR1 contours independently of the selected terrain filter.
    #[arg(long, action = clap::ArgAction::Set, num_args = 0..=1, default_missing_value = "true")]
    terrain_reconstruction: Option<bool>,
    /// Fill the world outside the track square. Its batches differ in settings, so
    /// compare them with separate measure-only batches, never a mismatched baseline.
    #[arg(long, action = clap::ArgAction::Set, num_args = 0..=1, default_missing_value = "true")]
    outside_world: Option<bool>,
    /// Measure an opt-in lighting treatment separately from the default baseline.
    #[arg(long, requires = "measure_only", value_parser = ["rays", "glow", "cinematic"])]
    atmosphere: Option<String>,
    /// Override the repository's curated benchmark assets with a complete external asset root.
    #[arg(long)]
    asset_root: Option<PathBuf>,
    /// Shared history directory; defaults to the primary checkout's output/benchmarks/default.
    #[arg(long)]
    history: Option<PathBuf>,
    /// Already built release game executable; defaults to the runner's sibling.
    #[arg(long)]
    game: Option<PathBuf>,
    /// Accept this clean batch. Custom tracks, weather and settings have separate baselines.
    #[arg(long, conflicts_with = "baseline")]
    set_baseline: bool,
    /// Compare against a specific saved batch instead of the accepted baseline.
    #[arg(long)]
    baseline: Option<PathBuf>,
    /// Measure consistency without comparing or replacing the accepted baseline.
    #[arg(long, conflicts_with_all = ["baseline", "set_baseline"])]
    measure_only: bool,
    /// Play the game's sound; runs are otherwise muted with sound still mixed.
    #[arg(long)]
    unmute: bool,
    /// Human-readable description stored with this batch.
    #[arg(long, default_value = "")]
    label: String,
}

// Keep the same portable relative path in the staged tree, asset hashes and baseline key.
fn track_path(input: &str) -> Result<PathBuf, String> {
    let path = input.replace('\\', "/");
    let path = path.strip_prefix("./").unwrap_or(&path);
    let path = path
        .strip_prefix("assets/tracks/")
        .or_else(|| path.strip_prefix("tracks/"))
        .unwrap_or(path);
    if path.contains(':') || path.split('/').any(|part| matches!(part, "" | "." | "..")) {
        return Err("expected a relative path under tracks/ without parent directories".into());
    }
    if !Path::new(path)
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("trk") || ext.eq_ignore_ascii_case("track"))
    {
        return Err("expected a .trk or .track file".into());
    }
    Ok(format!("tracks/{path}").into())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Preset {
    schema: u32,
    name: String,
    track: PathBuf,
    car: PathBuf,
    car_name: String,
    palette: PathBuf,
    sounds: PathBuf,
    cars: u8,
    skill: u8,
    seconds: u32,
    warmup_seconds: u32,
    repetitions: usize,
    regression_percent: BTreeMap<String, f64>,
    max_spread_percent: BTreeMap<String, f64>,
}

fn read_json(path: &Path) -> Result<Value> {
    serde_json::from_slice(&read_bounded(path, 4 * 1024 * 1024)?)
        .with_context(|| format!("Invalid JSON: {}", path.display()))
}

fn write_new(path: &Path, value: &Value) -> Result<()> {
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)?;
    serde_json::to_writer_pretty(&mut file, value)?;
    file.sync_all()?;
    Ok(())
}

fn git(args: &[&str]) -> Result<String> {
    let output = Command::new("git").args(args).output()?;
    ensure!(
        output.status.success(),
        "Git query failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    Ok(String::from_utf8(output.stdout)?.trim().to_owned())
}

fn primary_checkout() -> Result<PathBuf> {
    let common = PathBuf::from(git(&[
        "rev-parse",
        "--path-format=absolute",
        "--git-common-dir",
    ])?);
    Ok(common
        .parent()
        .context("Git directory has no parent")?
        .to_owned())
}

fn history_directory() -> Result<PathBuf> {
    Ok(primary_checkout()?.join("output/benchmarks/default"))
}

fn check_track(track: &Path, external: Option<&Path>) -> Result<()> {
    let root = external.unwrap_or(Path::new("assets"));
    let path = root.join(track);
    let resolved = path
        .canonicalize()
        .with_context(|| format!("Find benchmark track {}", path.display()))?;
    ensure!(
        resolved.is_file() && resolved.starts_with(root.canonicalize()?.join("tracks")),
        "Expected a file inside the selected tracks folder: {}",
        path.display()
    );
    if external.is_none() {
        // Brackets in collection names such as [GR2] are literal, not Git globs.
        git(&[
            "--literal-pathspecs",
            "ls-files",
            "--error-unmatch",
            "--",
            path.to_str().context("Invalid track path")?,
        ])
        .context(
            "Choose a tracked benchmark asset or select a complete collection with --asset-root",
        )?;
    }
    Ok(())
}

fn benchmark_files(preset: &Preset) -> impl Iterator<Item = PathBuf> + '_ {
    use reverserally_game::assets::sounds::{NAMES, RAIN, REQUIRED_NAMES};
    // The pack's weather and trackside loops mix in every race, so they are
    // part of the workload; its announcements are not.
    [
        preset.track.clone(),
        preset.car.clone(),
        preset.palette.clone(),
    ]
    .into_iter()
    .chain(
        REQUIRED_NAMES
            .iter()
            .chain(&NAMES[RAIN..])
            .map(|name| preset.sounds.join(format!("{name}.wav"))),
    )
}

fn benchmark_assets(
    external: Option<PathBuf>,
    source: &Path,
    directory: &Path,
    preset: &Preset,
) -> Result<PathBuf> {
    let root = if let Some(root) = external {
        root
    } else {
        let root = directory.join("assets");
        fs::create_dir_all(directory)?;
        fs::create_dir(&root)?;
        for relative in benchmark_files(preset) {
            let destination = root.join(&relative);
            fs::create_dir_all(
                destination
                    .parent()
                    .context("Benchmark asset has no parent")?,
            )?;
            fs::copy(source.join(&relative), destination)
                .with_context(|| format!("Copy benchmark asset {}", relative.display()))?;
        }
        root
    };
    Ok(root.canonicalize()?)
}

fn host() -> Result<Value> {
    let output = Command::new("hostname").output()?;
    ensure!(output.status.success(), "Cannot identify benchmark machine");
    Ok(json!({"hostname": String::from_utf8(output.stdout)?.trim(),
        "os": std::env::consts::OS, "arch": std::env::consts::ARCH,
        "processor": std::env::var("PROCESSOR_IDENTIFIER").ok()}))
}

fn metric(timing: &Value, name: &str) -> Result<f64> {
    let value = timing[name].as_f64().with_context(|| {
        format!("Missing {name}; regenerate reports with the current benchmark")
    })?;
    ensure!(value.is_finite() && value > 0., "Invalid timing: {name}");
    Ok(value)
}

fn validate_report(report: &Value, preset: &Preset) -> Result<()> {
    ensure!(
        report["schema"] == 3 && report["status"] == "completed",
        "Benchmark failed or was interrupted; retain its report, discard its timings"
    );
    ensure!(
        report["build_activity_guard"]["checks"]
            .as_u64()
            .is_some_and(|n| n > 0)
            && report["build_activity_guard"]["error"].is_null()
            && report["build_activity_guard"]["conflicts"]
                .as_array()
                .is_some_and(Vec::is_empty),
        "Missing or contaminated build activity audit"
    );
    ensure!(
        report["measured_seconds"]
            .as_f64()
            .is_some_and(|s| s >= f64::from(preset.seconds)),
        "Incomplete measurement"
    );
    ensure!(
        report["timing"]["frames"].as_u64().is_some_and(|n| n > 0),
        "No measured frames"
    );
    ensure!(
        report["setup"]["cars"] == preset.cars
            && report["setup"]["human"] == false
            && report["setup"]["uncapped"] == true
            && report["gpu_profiling_enabled"] == false,
        "Run does not match default benchmark mode"
    );
    ensure!(
        report["render_device"]["name"]
            .as_str()
            .is_some_and(|s| !s.is_empty())
            && report["render_device"]["backend"]
                .as_str()
                .is_some_and(|s| !s.is_empty())
            && report["resolution"].as_array().is_some_and(
                |r| r.len() == 2 && r.iter().all(|v| v.as_u64().is_some_and(|n| n > 0))
            ),
        "Missing hardware/resolution identity"
    );
    let compiler = &report["render_device"]["shader_compiler"];
    let digest = |name: &str| {
        compiler[name]
            .as_str()
            .is_some_and(|s| s.len() == 64 && s.bytes().all(|c| c.is_ascii_hexdigit()))
    };
    ensure!(
        if report["render_device"]["backend"] == "Dx12" {
            match compiler["kind"].as_str() {
                Some("dxc") => {
                    digest("compiler_sha256")
                        && digest("validator_sha256")
                        && compiler["version"].as_str().is_some_and(|s| !s.is_empty())
                }
                Some("fxc") => {
                    digest("compiler_sha256")
                        && compiler["requested"]
                            .as_str()
                            .is_some_and(|s| s.eq_ignore_ascii_case("fxc"))
                }
                _ => false,
            }
        } else {
            compiler["kind"] == "not_applicable"
        },
        "Missing shader compiler provenance; DX12 reports require a selected compiler and DXC artifact identity"
    );
    for name in METRICS {
        metric(&report["timing"], name)?;
    }
    ensure!(
        report["resolution"] == json!(RESOLUTION),
        "Default benchmark requires 3840x2160 physical render pixels; observed {}. Check display scaling/window configuration",
        report["resolution"]
    );
    Ok(())
}

fn signature(report: &Value, assets: &Value, machine: &Value, settings_sha256: &str) -> Value {
    let mut setup = report["setup"].clone();
    for key in ["track", "car", "palette", "sound_directories", "asset_root"] {
        setup.as_object_mut().unwrap().remove(key);
    }
    setup["settings"]["assets"]["root"] = Value::Null;
    let mut device = report["render_device"].clone();
    if let Some(compiler) = device["shader_compiler"].as_object_mut() {
        // Equivalent spellings select the same bytes. Retain the request in raw reports.
        compiler.remove("requested");
    }
    json!({"preset_sha256":sha256(PRESET.as_bytes()), "settings_sha256":settings_sha256,
        "assets": assets, "machine": machine, "setup": setup,
        "resolution": report["resolution"], "render_device":device,
        "render_experiments":report["render_experiments"]})
}

fn aggregate(reports: &[Value], preset: &Preset) -> Result<Value> {
    ensure!(reports.len() == preset.repetitions, "Incomplete batch");
    let mut result = json!({});
    for name in METRICS {
        let mut values = reports
            .iter()
            .map(|r| metric(&r["timing"], name))
            .collect::<Result<Vec<_>>>()?;
        values.sort_by(f64::total_cmp);
        let median = values[values.len() / 2];
        let spread = (values.last().unwrap() - values[0]) / median * 100.;
        result[name] = json!(median);
        result[format!("{name}_spread_percent")] = json!(spread);
    }
    let mut misses = reports
        .iter()
        .map(|r| {
            r["timing"]["target_miss_percent"]
                .as_f64()
                .context("Missing miss percentage")
        })
        .collect::<Result<Vec<_>>>()?;
    misses.sort_by(f64::total_cmp);
    result["target_miss_percent"] = json!(misses[misses.len() / 2]);
    Ok(result)
}

fn validate_stability(aggregate: &Value, preset: &Preset) -> Result<()> {
    let unstable: Vec<_> = METRICS
        .into_iter()
        .filter_map(|name| {
            let spread = aggregate[format!("{name}_spread_percent")]
                .as_f64()
                .unwrap();
            let limit = preset.max_spread_percent[name];
            (spread > limit).then(|| format!("{name} spread {spread:.2}% exceeds {limit:.2}%"))
        })
        .collect();
    ensure!(
        unstable.is_empty(),
        "Unstable batch: {}",
        unstable.join("; ")
    );
    Ok(())
}

fn compare(baseline: &Value, current: &Value, thresholds: &BTreeMap<String, f64>) -> Result<Value> {
    ensure!(
        baseline["schema"] == 2 && baseline["status"] == "completed",
        "Baseline is not a completed batch"
    );
    ensure!(
        baseline["signature"] == current["signature"],
        "Baseline mismatch: preset, assets, machine, GPU/driver, settings or physical resolution changed; use a matching --baseline or explicitly --set-baseline"
    );
    let mut deltas = json!({});
    let mut regression = false;
    for name in METRICS {
        let before = baseline["aggregate"][name]
            .as_f64()
            .context("Invalid baseline timing")?;
        let after = current["aggregate"][name]
            .as_f64()
            .context("Invalid batch timing")?;
        ensure!(
            before.is_finite() && before > 0. && after.is_finite() && after > 0.,
            "Invalid comparison timing"
        );
        let delta = (after / before - 1.) * 100.;
        let threshold = thresholds[name];
        let regressed = after < before * (1. - threshold / 100.);
        regression |= regressed;
        deltas[name] = json!({"baseline_fps":before,"current_fps":after,"change_percent":delta,
            "threshold_percent":threshold,"regression":regressed});
    }
    Ok(json!({"regression":regression,"metrics":deltas}))
}

/// The fixed, hash-identified settings, with fields added after them at their
/// defaults so the measured configuration stays unchanged. The file keeps the
/// version it was hashed with; it takes this build's settings stamp here.
fn fixed_preferences() -> Result<GameSettings> {
    let mut preferences: Value = serde_json::from_str(SETTINGS)?;
    preferences["schema_version"] = reverserally_game::settings::FORMAT
        .stamp()
        .to_string()
        .into();
    preferences["stick_deadzone"] = 0.into();
    preferences["camera"]["match_track_camera"] = false.into();
    preferences["camera"]["remember_adjustments"] = true.into();
    let graphics = preferences["graphics"]
        .as_object_mut()
        .context("Missing benchmark graphics settings")?;
    graphics.remove("scenery"); // The fixed preset shows scenery, now the CLI default.
    for (field, value) in [
        ("hd_car_textures", true),
        ("outside_world", false),
        ("boundary_wall", true),
    ] {
        graphics.entry(field).or_insert(value.into());
    }
    // Measured at the display's resolution, before the 3D resolution existed.
    graphics
        .entry("looks")
        .or_insert_with(|| json!(reverserally_game::settings::VisualEffects::default()));
    graphics.entry("scene_resolution").or_insert(0.into());
    graphics.entry("skybox").or_insert("classic".into());
    preferences["effects"]
        .as_object_mut()
        .context("Missing benchmark effects settings")?
        .entry("hud_player_rows")
        .or_insert("leaderboard".into());
    let sound = preferences["sound"]
        .as_object_mut()
        .context("Missing benchmark sound settings")?;
    sound.entry("ambience_volume").or_insert(70.into());
    sound.entry("passby_volume").or_insert(100.into());
    Ok(serde_json::from_value(preferences)?)
}

fn custom_preferences(path: &Path) -> Result<GameSettings> {
    // Read and upgrade in memory. The game only receives the batch-local copy.
    let mut profile = settings::read(path)?;
    // The runner supplies all asset paths and the race grid. A player's paths
    // must not be reinterpreted relative to the history directory.
    profile.assets.root = None;
    profile.graphics.palette = None;
    profile.sound.pack = None;
    profile.game.rally.enabled = false;
    profile.window.resolution = RESOLUTION;
    profile.graphics.render_fps = 144;
    profile.graphics.vsync = false;
    Ok(profile)
}

struct Workload {
    preset: Preset,
    preferences: GameSettings,
    settings_sha256: String,
    baseline_file: String,
}

impl Workload {
    fn new(args: &Args) -> Result<Self> {
        let mut preset: Preset = serde_json::from_str(PRESET)?;
        let mut preferences = match &args.settings {
            Some(path) => custom_preferences(path)?,
            None => fixed_preferences()?,
        };
        if let Some(filter) = args.terrain_filter {
            preferences.graphics.terrain_filter = filter;
        }
        if let Some(enabled) = args.terrain_reconstruction {
            preferences.graphics.terrain_reconstruction = enabled;
        }
        if let Some(enabled) = args.outside_world {
            preferences.graphics.outside_world = enabled;
        }
        if let Some(track) = &args.track {
            preset.track.clone_from(track);
        }
        if let Some(weather) = args.weather {
            preferences.game.weather.mode = WeatherMode::Fixed;
            preferences.game.weather.set_preset(weather);
            preferences.game.use_track_weather = false;
        }
        let weather = preferences.game.weather;
        ensure!(
            !weather.random_start() && !weather.uses_seed(),
            "Benchmark races need repeatable weather. Use --weather to select a fixed preset"
        );
        ensure!(
            matches!(
                preferences.game.lighting.start_time,
                StartTimeChoice::Fixed(_)
            ),
            "Benchmark races require a fixed game.lighting.start_time in the settings file"
        );
        preferences.validate()?;
        // Keep existing preset signatures and baseline filenames stable.
        // Custom profiles are identified by the final settings, independent of path.
        let settings_sha256 = if args.settings.is_some() {
            sha256(&serde_json::to_vec_pretty(&preferences)?)
        } else {
            sha256(SETTINGS.as_bytes())
        };
        let baseline_file =
            if args.track.is_some() || args.weather.is_some() || args.settings.is_some() {
                preset.name = format!(
                    "{} / {} / {} AI / 4K",
                    preset.track.display(),
                    weather.preset.label(),
                    preset.cars
                );
                let key = if args.settings.is_some() {
                    preset
                        .name
                        .push_str(&format!(" / settings {}", &settings_sha256[..8]));
                    serde_json::to_vec(&(&preset.track, &settings_sha256))?
                } else {
                    serde_json::to_vec(&(&preset.track, args.weather))?
                };
                format!("baseline-{}.json", sha256(&key))
            } else {
                "baseline.json".into()
            };
        Ok(Self {
            preset,
            preferences,
            settings_sha256,
            baseline_file,
        })
    }

    fn validate_selection(&self, setup: &Value, assets: &Value) -> Result<()> {
        ensure!(
            assets[self.preset.track.to_string_lossy().as_ref()].is_string(),
            "Missing selected benchmark track: {}",
            self.preset.track.display()
        );
        ensure!(
            setup["settings"] == json!(self.preferences),
            "Benchmark settings differ from the requested profile or overrides"
        );
        Ok(())
    }

    fn validate_run(&self, report: &Value, assets: &Value) -> Result<()> {
        self.validate_selection(&report["setup"], assets)?;
        let track = &self.preset.track;
        let hash = &assets[track.to_string_lossy().as_ref()];
        ensure!(
            report["setup"]["track"]
                .as_str()
                .is_some_and(|s| Path::new(s).ends_with(track))
                && report["physics"]["source"]["track_file_sha256"] == *hash,
            "Benchmark did not load the selected track: {}",
            track.display()
        );
        let weather = self.preferences.game.weather;
        if let StartingWeather::Fixed(_) = weather.preset {
            ensure!(
                report["physics"]["weather"] == json!(weather.resolve(0)),
                "The race did not use the requested fixed weather"
            );
        }
        Ok(())
    }
}

fn run(args: Args) -> Result<bool> {
    if let Some(track) = &args.track {
        check_track(track, args.asset_root.as_deref())?;
    }
    let workload = Workload::new(&args)?;
    let preset = &workload.preset;
    ensure!(
        preset.schema == 2 && preset.repetitions == 3,
        "Invalid default preset"
    );
    for limits in [&preset.regression_percent, &preset.max_spread_percent] {
        ensure!(
            limits.len() == METRICS.len()
                && METRICS.iter().all(|name| limits
                    .get(*name)
                    .is_some_and(|v| v.is_finite() && *v > 0. && *v < 100.)),
            "Invalid per-metric limits"
        );
    }
    let history = std::path::absolute(match args.history {
        Some(path) => path,
        None => history_directory()?,
    })?;
    fs::create_dir_all(&history)?;
    let baseline_path = args
        .baseline
        .unwrap_or_else(|| history.join(&workload.baseline_file));
    let baseline = if args.set_baseline || args.measure_only {
        None
    } else {
        Some(read_json(&baseline_path).context(
            "No readable baseline; establish one on the unchanged base with --set-baseline",
        )?)
    };
    if let Some(reference) = &baseline {
        ensure!(
            reference["schema"] == 2 && reference["status"] == "completed",
            "Baseline must be a completed schema-2 batch; use --measure-only for calibration or establish a fresh unchanged-base baseline"
        );
        for name in METRICS {
            metric(&reference["aggregate"], name)?;
        }
        let signature = &reference["signature"];
        ensure!(
            signature["settings_sha256"] == workload.settings_sha256,
            "Baseline mismatch: choose a baseline with matching settings"
        );
        workload
            .validate_selection(&signature["setup"], &signature["assets"])
            .context("Baseline mismatch: choose a baseline with matching track and settings")?;
    }
    let directory = history.join(reverserally_game::profiles::new_id());
    fs::create_dir(&directory)?;
    let root = benchmark_assets(args.asset_root, Path::new("assets"), &directory, preset)?;
    println!("Benchmark assets: {}", root.display());
    let game = args
        .game
        .unwrap_or(
            std::env::current_exe()?
                .with_file_name(format!("reverserally-game{}", std::env::consts::EXE_SUFFIX)),
        )
        .canonicalize()?;
    let mut hashes = BTreeMap::new();
    for relative in benchmark_files(preset) {
        let bytes = read_bounded(&root.join(&relative), 64 * 1024 * 1024).with_context(|| {
            format!(
                "Missing benchmark asset: {}",
                root.join(&relative).display()
            )
        })?;
        hashes.insert(relative.to_string_lossy().into_owned(), sha256(&bytes));
    }
    let assets = json!(hashes);
    if let Some(reference) = &baseline {
        ensure!(
            reference["signature"]["assets"] == assets,
            "Baseline mismatch: choose a baseline with matching track and assets"
        );
    }
    let machine = host()?;
    let settings = directory.join("settings.json");
    fs::write(&settings, serde_json::to_vec_pretty(&workload.preferences)?)?;
    let executable_sha = sha256(&fs::read(&game)?);
    let revision = git(&["rev-parse", "HEAD"])?;
    // Preserve the actual patch and untracked source digests, since embedded SHA omits dirtiness.
    let diff = Command::new("git")
        .args(["diff", "--binary", "HEAD"])
        .output()?;
    ensure!(diff.status.success(), "Cannot capture source patch");
    fs::write(directory.join("source.patch"), &diff.stdout)?;
    let mut untracked = BTreeMap::new();
    let paths = git(&["ls-files", "--others", "--exclude-standard"])?;
    for path in paths.lines() {
        if Path::new(path).is_file() {
            untracked.insert(path.to_owned(), sha256(&fs::read(path)?));
        }
    }
    let created = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)?
        .as_secs();
    let mut batch = json!({"schema":2,"created_unix_seconds":created,"preset":preset.name,"status":"failed","label":args.label,
        "track":preset.track,"weather":workload.preferences.game.weather,"settings_sha256":workload.settings_sha256,
        "git_sha":revision,"source_patch_sha256":sha256(&diff.stdout),"untracked_sha256":untracked,
        "executable":game,"executable_sha256":executable_sha,"reports":[],
        "baseline":if baseline.is_none() {Value::Null} else {json!(baseline_path)},
        "regression_percent":preset.regression_percent,"max_spread_percent":preset.max_spread_percent,
        "aggregation":"median of three per-run average/p5/p1 FPS; full range divided by median for spread", "directory":directory});
    println!(
        "Benchmark: {}. Keep this window focused for each run. History: {}",
        preset.name,
        directory.display()
    );
    let outcome = (|| -> Result<bool> {
        let mut reports = Vec::new();
        for i in 1..=preset.repetitions {
            let path = directory.join(format!("run-{i}.json"));
            println!("Run {i}/{}", preset.repetitions);
            let status = Command::new(&game)
                .env("REVERSERALLY_EXTERNAL_ASSETS", &root)
                .args([
                    "--benchmark",
                    &preset.cars.to_string(),
                    "--benchmark-skill",
                    &preset.skill.to_string(),
                    "--benchmark-seconds",
                    &preset.seconds.to_string(),
                    "--benchmark-warmup",
                    &preset.warmup_seconds.to_string(),
                    "--benchmark-uncapped",
                    "--car-name",
                    &preset.car_name,
                    "--primary-color",
                    "FF6E1A",
                    "--secondary-color",
                    "FFFFFF",
                ])
                .arg("--track")
                .arg(root.join(&preset.track))
                .arg("--car")
                .arg(root.join(&preset.car))
                .arg("--palette")
                .arg(root.join(&preset.palette))
                .arg("--sounds-dir")
                .arg(root.join(&preset.sounds))
                .arg("--settings")
                .arg(&settings)
                .arg("--data-dir")
                .arg(directory.join("data"))
                .arg("--benchmark-report")
                .arg(&path)
                .args(
                    args.atmosphere
                        .as_deref()
                        .map(|mode| format!("--atmosphere={mode}")),
                )
                .args(args.unmute.then_some("--unmute"))
                .status()?;
            batch["reports"].as_array_mut().unwrap().push(json!(path));
            ensure!(status.success(), "Game failed: {status}");
            let report = read_json(&path)?;
            validate_report(&report, preset)?;
            workload.validate_run(&report, &assets)?;
            ensure!(
                report["render_experiments"]["atmosphere"].as_str() == args.atmosphere.as_deref(),
                "Atmosphere setting was not applied"
            );
            if workload.preferences.graphics.terrain_reconstruction {
                ensure!(
                    report["terrain_reconstruction_asset"]["actual"] == "reconstructed",
                    "Reconstructed coverage was unavailable; do not accept fallback timings"
                );
            }
            let identity = signature(&report, &assets, &machine, &workload.settings_sha256);
            if reports.is_empty() {
                batch["signature"] = identity;
                // Fail after the first run if this baseline cannot be compared.
                if let Some(reference) = &baseline {
                    ensure!(
                        reference["signature"] == batch["signature"],
                        "Baseline mismatch: assets, hardware, preset or settings changed; choose a matching baseline"
                    );
                }
            } else {
                ensure!(
                    batch["signature"] == identity,
                    "Benchmark identity changed within batch"
                );
            }
            reports.push(report);
        }
        batch["aggregate"] = aggregate(&reports, preset)?;
        validate_stability(&batch["aggregate"], preset)?;
        batch["status"] = json!("completed");
        let regression = if let Some(reference) = &baseline {
            batch["comparison"] = compare(reference, &batch, &preset.regression_percent)?;
            batch["comparison"]["regression"] == true
        } else {
            false
        };
        Ok(regression)
    })();
    if let Err(error) = &outcome {
        batch["status"] = json!("failed");
        batch["error"] = json!(format!("{error:#}"));
    }
    let batch_path = directory.join("batch.json");
    write_new(&batch_path, &batch)?;
    if outcome.is_err() && batch["aggregate"].is_object() {
        println!("INCONCLUSIVE: retained all measured metrics");
        for name in METRICS {
            println!(
                "{name:<12} {:.2} FPS, spread {:.2}% / {:.2}%",
                batch["aggregate"][name].as_f64().unwrap(),
                batch["aggregate"][format!("{name}_spread_percent")]
                    .as_f64()
                    .unwrap(),
                preset.max_spread_percent[name]
            );
        }
    }
    let regression =
        outcome.with_context(|| format!("Batch retained at {}", batch_path.display()))?;
    if args.set_baseline {
        let staged = directory.join("baseline-staged.json");
        write_new(&staged, &batch)?;
        reverserally_game::file_publish::replace(&staged, &baseline_path)?;
        println!("Accepted baseline: {}", baseline_path.display());
    }
    println!(
        "{}",
        if regression {
            "PERFORMANCE REGRESSION"
        } else if args.set_baseline {
            "BASELINE SAVED"
        } else if args.measure_only {
            "CONSISTENT BATCH (no baseline comparison)"
        } else {
            "PASS"
        }
    );
    println!("Metric       Current FPS  Baseline FPS  Change     Spread / limit");
    for name in METRICS {
        let current = batch["aggregate"][name].as_f64().unwrap();
        if baseline.is_some() {
            let comparison = &batch["comparison"]["metrics"][name];
            println!(
                "{name:<12} {current:>9.2}     {:>9.2}   {:+.2}%   {:.2}% / {:.2}%",
                comparison["baseline_fps"].as_f64().unwrap(),
                comparison["change_percent"].as_f64().unwrap(),
                batch["aggregate"][format!("{name}_spread_percent")]
                    .as_f64()
                    .unwrap(),
                preset.max_spread_percent[name]
            );
        } else {
            println!(
                "{name:<12} {current:>9.2}                             {:.2}% / {:.2}%",
                batch["aggregate"][format!("{name}_spread_percent")]
                    .as_f64()
                    .unwrap(),
                preset.max_spread_percent[name]
            );
        }
    }
    println!(
        "144 FPS budget misses: {:.2}%\nSaved: {}",
        batch["aggregate"]["target_miss_percent"].as_f64().unwrap(),
        batch_path.display()
    );
    Ok(regression)
}

fn main() -> Result<()> {
    if run(Args::parse())? {
        bail!("Default rendering benchmark exceeded the regression threshold");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn workload(args: &[&str]) -> Workload {
        let args =
            Args::try_parse_from(std::iter::once("bench").chain(args.iter().copied())).unwrap();
        Workload::new(&args).unwrap()
    }

    #[test]
    fn settings_are_checked_before_launch_and_upgraded_only_in_memory() {
        let path = std::env::temp_dir().join(reverserally_game::profiles::new_id());
        let args = Args::try_parse_from(["bench", "--settings", path.to_str().unwrap()]).unwrap();
        assert!(Workload::new(&args).is_err());
        assert!(!path.exists());
        let old = include_bytes!("../../tests/fixtures/data-0.6.3/settings/settings.json");
        fs::write(&path, old).unwrap();
        let imported = Workload::new(&args).unwrap();
        assert_eq!(
            imported.preferences.schema_version,
            settings::FORMAT.stamp()
        );
        assert_eq!(fs::read(&path).unwrap(), old);
        let mut profile = json!(imported.preferences);
        profile["game"]["weather"]["mode"] = json!("random");
        fs::write(&path, serde_json::to_vec(&profile).unwrap()).unwrap();
        assert!(Workload::new(&args).is_err());
        let forced = workload(&[
            "--settings",
            path.to_str().unwrap(),
            "--weather",
            "heavy-rain",
        ]);
        assert_eq!(forced.preferences.game.weather.mode, WeatherMode::Fixed);
        profile["game"]["weather"]["mode"] = json!("fixed");
        profile["game"]["lighting"]["start_time"] = json!("random");
        fs::write(&path, serde_json::to_vec(&profile).unwrap()).unwrap();
        assert!(Workload::new(&args).is_err());
        fs::write(&path, b"{}").unwrap();
        assert!(Workload::new(&args).is_err());
        assert_eq!(fs::read(&path).unwrap(), b"{}");
        fs::remove_file(path).unwrap();
    }

    #[test]
    fn batches_get_pristine_assets_and_external_overrides_are_not_seeded() {
        let scratch = std::env::temp_dir().join(reverserally_game::profiles::new_id());
        let preset: Preset = serde_json::from_str(PRESET).unwrap();
        let source = scratch.join("source");
        reverserally_game::assets::defaults::copy_missing(
            &Path::new(env!("CARGO_MANIFEST_DIR")).join("assets"),
            &source,
        )
        .unwrap();
        fs::write(source.join("tracks/another.trk"), b"unrelated track").unwrap();
        let first = benchmark_assets(None, &source, &scratch.join("first"), &preset).unwrap();
        assert!(!first.join("tracks/another.trk").exists());
        assert!(!first.join("README.md").exists());
        // The RR pack's weather and trackside loops come along; its notes
        // do not.
        for name in ["engine", "rain-heavy", "thunder", "crowd-murmur", "whoosh"] {
            assert!(
                first.join(format!("sounds/RR/{name}.wav")).is_file(),
                "{name}"
            );
        }
        assert!(!first.join("sounds/RR/README.md").exists());
        let track = Path::new("tracks/RR/Aragon.track");
        let original = fs::read(first.join(track)).unwrap();
        fs::write(first.join(track), b"edited track records").unwrap();
        let second = benchmark_assets(None, &source, &scratch.join("second"), &preset).unwrap();
        assert_eq!(fs::read(second.join(track)).unwrap(), original);
        let external = scratch.join("external");
        fs::create_dir(&external).unwrap();
        let selected = benchmark_assets(
            Some(external.clone()),
            &source,
            &scratch.join("unused"),
            &preset,
        )
        .unwrap();
        assert_eq!(selected, external.canonicalize().unwrap());
        assert_eq!(fs::read_dir(selected).unwrap().count(), 0);
        assert!(!scratch.join("unused").exists());
        fs::remove_dir_all(scratch).unwrap();
    }
    fn batch(value: f64) -> Value {
        json!({"schema":2,"status":"completed","signature":{"gpu":"same"},
            "aggregate":{"average_fps":value,"p5_fps":value,"p1_fps":value}})
    }
    #[test]
    fn comparison_flags_tail_regressions_and_rejects_mismatches() {
        let preset: Preset = serde_json::from_str(PRESET).unwrap();
        let limits = &preset.regression_percent;
        let baseline = batch(100.);
        assert_eq!(
            compare(&baseline, &batch(120.), limits).unwrap()["regression"],
            false
        );
        for name in METRICS {
            let mut current = baseline.clone();
            current["aggregate"][name] = json!(100. - limits[name]);
            assert_eq!(
                compare(&baseline, &current, limits).unwrap()["regression"],
                false
            );
            current["aggregate"][name] = json!(99. - limits[name]);
            let comparison = compare(&baseline, &current, limits).unwrap();
            assert_eq!(comparison["regression"], true);
            assert_eq!(comparison["metrics"][name]["regression"], true);
            assert!(
                comparison["metrics"][name]["change_percent"]
                    .as_f64()
                    .unwrap()
                    < 0.
            );
        }
        let mut current = baseline.clone();
        current["aggregate"]["max_ms"] = json!(1000.);
        current["aggregate"]["p99_fps"] = json!(1.);
        assert_eq!(
            compare(&baseline, &current, limits).unwrap()["regression"],
            false
        );
        current["signature"]["gpu"] = json!("other");
        assert!(compare(&baseline, &current, limits).is_err());
        let mut invalid = baseline.clone();
        invalid["status"] = json!("interrupted");
        assert!(compare(&invalid, &baseline, limits).is_err());
        invalid = baseline.clone();
        invalid["aggregate"]["average_fps"] = json!(0.);
        assert!(compare(&invalid, &baseline, limits).is_err());
        invalid = baseline.clone();
        invalid["schema"] = json!(1);
        assert!(compare(&invalid, &baseline, limits).is_err());
    }
    #[test]
    fn fixed_settings_are_valid_and_reports_require_complete_measurements() {
        let settings = fixed_preferences().unwrap();
        settings.validate().unwrap();
        assert!(!settings.log_to_file);
        assert_eq!(settings.stick_deadzone, 0);
        assert_eq!(
            settings.graphics.windows_backend,
            reverserally_game::settings::WindowsGraphicsBackend::Auto
        );
        assert_eq!(
            settings.keybinds,
            reverserally_game::settings::defaults().unwrap().keybinds
        );
        assert!(!settings.game.use_track_time && !settings.game.use_track_weather);
        assert_eq!(
            settings.game.lighting.start_time,
            reverserally_game::lighting::StartTime::NOON.into()
        );
        assert_eq!(settings.game.ai_skill_randomisation, 0);
        assert_eq!(
            settings.game.ai_skill_mode,
            reverserally_game::ai_skills::Mode::Fixed
        );
        assert_eq!(settings.game.ai_consistency_override, None);
        assert_eq!(settings.window.resolution, RESOLUTION);
        assert_eq!(
            settings.window.mode,
            reverserally_game::settings::WindowMode::WindowedFullscreen,
            "The default benchmark runs borderless so Windows presents without composition"
        );
        assert!(
            !settings.graphics.vsync,
            "The default benchmark must keep VSync off"
        );
        assert_eq!(settings.game.lighting.cycle_minutes, 1);
        let preset: Preset = serde_json::from_str(PRESET).unwrap();
        let mut report = json!({"schema":3,"status":"completed","measured_seconds":120.,
            "setup":{"cars":24,"human":false,"uncapped":true},"gpu_profiling_enabled":false,
            "build_activity_guard":{"checks":200,"error":null,"conflicts":[]},
            "render_device":{"name":"test GPU","backend":"Vulkan","shader_compiler":{"kind":"not_applicable"}},"resolution":[3840,2160],
            "timing":{"frames":100,"average_fps":200.,"p5_fps":160.,"p1_fps":140.,"p95_ms":6.,"p99_ms":7.}});
        validate_report(&report, &preset).unwrap();
        report["render_device"]["backend"] = json!("Dx12");
        assert!(validate_report(&report, &preset).is_err());
        report["render_device"]["shader_compiler"] =
            json!({"kind":"fxc","requested":"fxc","compiler_sha256":"c".repeat(64)});
        validate_report(&report, &preset).unwrap();
        report["render_device"]["shader_compiler"] = json!({"kind":"dxc","version":"1.8.2502.8","compiler_sha256":"a".repeat(64),"validator_sha256":"b".repeat(64)});
        validate_report(&report, &preset).unwrap();
        report["render_device"]["shader_compiler"]["compiler_sha256"] = json!("unknown");
        assert!(validate_report(&report, &preset).is_err());
        report["render_device"] = json!({"name":"test GPU","backend":"Vulkan","shader_compiler":{"kind":"not_applicable"}});
        report["resolution"] = json!([2560, 1440]);
        assert!(validate_report(&report, &preset).is_err());
        report["resolution"] = json!(RESOLUTION);
        report["status"] = json!("interrupted");
        assert!(validate_report(&report, &preset).is_err());
        report["status"] = json!("completed");
        report["measured_seconds"] = json!(1.);
        assert!(validate_report(&report, &preset).is_err());
    }
}
