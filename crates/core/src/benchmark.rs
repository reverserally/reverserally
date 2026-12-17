//! Whole rendered race frame intervals. Never feeds measurements into physics.
use crate::race_flow;
use crate::simulation::{BenchmarkRun, Simulation};
use anyhow::{Context, Result};
use bevy::prelude::*;
use serde_json::{Value, json};
use std::{collections::BTreeMap, fs, path::PathBuf};

pub mod guard;

#[derive(Resource)]
pub struct Run {
    pub path: PathBuf,
    warmup: f64,
    duration: f64,
    warmup_elapsed: f64,
    samples: Vec<f64>,
    seconds: f64,
    start_tick: u64,
    discarded_start: f64,
    measuring: bool,
    resolution: Option<[u32; 2]>,
    pub done: bool,
    pass_timings: BTreeMap<String, PassSamples>,
    build_guard: guard::Guard,
}

#[derive(Default)]
struct PassSamples {
    last: Option<bevy::platform::time::Instant>,
    values: Vec<f64>,
}
#[derive(Resource)]
pub struct Summary(pub String);

impl Run {
    pub fn new(config: &BenchmarkRun) -> Result<Self> {
        Ok(Self {
            path: config.report.clone().context("Missing benchmark report")?,
            warmup: config.warmup_seconds,
            duration: config.seconds,
            warmup_elapsed: 0.,
            samples: Vec::new(),
            seconds: 0.,
            start_tick: 0,
            discarded_start: 0.,
            measuring: false,
            resolution: None,
            done: false,
            pass_timings: BTreeMap::new(),
            build_guard: guard::Guard::new().context("Cannot start benchmark build guard")?,
        })
    }

    pub fn accepts_resolution(&mut self, resolution: [u32; 2]) -> bool {
        *self.resolution.get_or_insert(resolution) == resolution
    }

    pub fn build_interruption(&self) -> Option<&'static str> {
        self.build_guard.interruption()
    }

    // UI tests drive synthetic time under nextest, alongside other test workers.
    // Supply observations explicitly rather than accepting those workers as a
    // clean machine. This injection is absent from playable binaries.
    pub fn set_test_build_processes(&mut self, names: &[&str]) {
        let processes: Vec<_> = names
            .iter()
            .enumerate()
            .map(|(i, name)| guard::Process {
                pid: u32::MAX - i as u32,
                parent: 0,
                name: (*name).into(),
            })
            .collect();
        self.build_guard = guard::Guard::with_probe(move || Ok(processes.clone())).unwrap();
    }

    // Render diagnostics arrive asynchronously. Record each fresh observation
    // once during measurement; do not duplicate stale values or wait on the GPU.
    pub fn collect_pass_timings(&mut self, store: &bevy::diagnostic::DiagnosticsStore) {
        if self.done {
            return;
        }
        for diagnostic in store.iter() {
            let path = diagnostic.path().to_string();
            if !path.starts_with("render/") || !path.ends_with("/elapsed_gpu") {
                continue;
            }
            if let Some(measurement) = diagnostic.measurement() {
                let samples = self.pass_timings.entry(path).or_default();
                if samples.last != Some(measurement.time) {
                    samples.last = Some(measurement.time);
                    if self.measuring {
                        samples.values.push(measurement.value);
                    }
                }
            }
        }
    }

    /// The interval crossing the warm-up boundary is excluded in its entirety.
    pub fn sample(&mut self, elapsed: f64, tick: u64, discarded: f64, all_released: bool) -> bool {
        if !self.measuring {
            self.warmup_elapsed += elapsed;
            if self.warmup_elapsed >= self.warmup && all_released {
                self.measuring = true;
                self.start_tick = tick;
                self.discarded_start = discarded;
            }
            return false;
        }
        self.samples.push(elapsed * 1000.);
        self.seconds += elapsed;
        self.seconds >= self.duration
    }

    pub fn finish(
        &mut self,
        sim: &mut Simulation,
        window: &Window,
        status: &str,
    ) -> Result<String> {
        let audit = self.build_guard.finish();
        let status = if let Some(reason) = audit.interruption() {
            sim.log.manifest["benchmark_interruption_reason"] = json!(reason);
            sim.log.manifest["benchmark_interruption_details"] = json!(audit.details());
            if status == "completed" {
                "interrupted"
            } else {
                status
            }
        } else {
            status
        };
        let target = sim.log.manifest["render_fps"]
            .as_u64()
            .context("Missing FPS target")?;
        let timing = statistics(&self.samples, target as u32);
        let gpu_passes: BTreeMap<_, _> = self
            .pass_timings
            .iter()
            .filter(|(_, samples)| !samples.values.is_empty())
            .map(|(name, samples)| {
                let stats = statistics(&samples.values, target as u32);
                (
                    name,
                    json!({
                        "samples": samples.values.len(),
                        "mean_ms": samples.values.iter().sum::<f64>() / samples.values.len() as f64,
                        "median_ms": stats["median_ms"], "p95_ms": stats["p95_ms"],
                        "p99_ms": stats["p99_ms"], "max_ms": stats["max_ms"]
                    }),
                )
            })
            .collect();
        let mut physics = serde_json::to_value(&sim.log.launch.metadata)?;
        // A benchmark recipe needs asset identities, not a second model archive.
        if let Some(physics) = physics.as_object_mut() {
            physics.remove("hd_models");
        }
        let hd_geometry: BTreeMap<_, _> = sim
            .log
            .launch
            .metadata
            .hd_models
            .iter()
            .map(|(id, model)| {
                (
                    id,
                    json!({
                        "vertices": model.vertices.len(),
                        "triangles": model.indices.len() / 3,
                    }),
                )
            })
            .collect();
        let mut report = json!({
            "schema": crate::benchmark_setup::REPORT_SCHEMA, "status": status,
            "setup": sim.log.manifest["benchmark_setup"],
            "source_report": sim.log.manifest["benchmark_source_report"],
            "scope": "rendered benchmark race frame intervals; loading, countdown and warm-up excluded",
            "includes_frame_cap": !sim.log.settings.benchmark.as_ref().is_some_and(|b| b.uncapped),
            "error": sim.log.manifest["benchmark_error"],
            "interruption_reason": sim.log.manifest["benchmark_interruption_reason"],
            "interruption_details": sim.log.manifest["benchmark_interruption_details"],
            "build_activity_guard": audit,
            "requested": sim.log.settings.benchmark,
            "measured_seconds": self.seconds,
            "actual_warmup_seconds": self.warmup_elapsed,
            "measurement_start_tick": if self.measuring {Some(self.start_tick)} else {None},
            "simulation_ticks": if self.measuring {sim.bridge.tick.saturating_sub(self.start_tick)} else {0},
            "discarded_simulation_seconds": if self.measuring {sim.clock.discarded_seconds - self.discarded_start} else {0.},
            "timing": timing,
            "gpu_pass_timings": gpu_passes,
            "gpu_profiling_enabled": sim.log.settings.benchmark.as_ref().is_some_and(|b| b.gpu_timings),
            "render_experiments": sim.log.manifest["render_experiments"],
            "terrain_reconstruction_asset": sim.log.manifest["terrain_reconstruction_asset"],
            "foliage_reduction_stats": sim.log.manifest["foliage_reduction_stats"],
            "gpu_pass_timing_scope": "asynchronous GPU timestamps received during measurement; nested spans overlap; profiling overhead included when enabled",
            "resolution": self.resolution.unwrap_or([window.physical_width(), window.physical_height()]),
            "render_device": sim.log.manifest["render_device"],
            "build_version": sim.log.manifest["build_version"], "git_sha": sim.log.manifest["git_sha"],
            "rustc": sim.log.manifest["rustc"], "target": sim.log.manifest["target"],
            "track": {"name": sim.log.launch.track.name, "path": sim.log.launch.metadata.launch_options.track, "course_sha256": sim.log.launch.track.course_sha256},
            "physics": physics, "hd_geometry": hd_geometry,
            "graphics": sim.log.manifest["graphics"], "effects": sim.log.manifest["effects_launch"],
            "camera": sim.log.manifest["camera_launch"], "sound": sim.log.manifest["sound_launch"],
            "preferences": sim.log.manifest["benchmark_preferences"],
            "recording": "off", "lap_collection": false,
        });
        report["rewind"] = json!({
            "range": sim.rewind_range().map(|r| [*r.start(), *r.end()]),
            "error": sim.rewind_error,
            "memory": sim.rewind_memory().map(|m| json!({
                "image_bytes": m.image_bytes, "cache_bytes": m.cache_bytes,
                "patch_bytes": m.patch_bytes, "index_bytes": m.index_bytes,
                "transitions": m.transitions, "total_bytes": m.total_bytes(),
            })),
        });
        if let Some(parent) = self.path.parent().filter(|p| !p.as_os_str().is_empty()) {
            fs::create_dir_all(parent)?;
        }
        let file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&self.path)
            .with_context(|| format!("Cannot create benchmark report {}", self.path.display()))?;
        serde_json::to_writer_pretty(file, &report)?;
        self.done = true;
        sim.finish(status, None)?;
        let mut summary = format!(
            "Benchmark {status}: avg {:.1} FPS, p5 {:.1} FPS, p1 {:.1} FPS (p95 {:.2} ms, p99 {:.2} ms). Report: {}",
            timing["average_fps"].as_f64().unwrap_or(0.),
            timing["p5_fps"].as_f64().unwrap_or(0.),
            timing["p1_fps"].as_f64().unwrap_or(0.),
            timing["p95_ms"].as_f64().unwrap_or(0.),
            timing["p99_ms"].as_f64().unwrap_or(0.),
            self.path.display()
        );
        if audit.interruption().is_some() {
            summary.push_str(&format!(" {}. Discard these timings.", audit.details()));
        }
        println!("{summary}");
        info!("{summary}");
        Ok(summary)
    }
}

pub(crate) fn statistics(samples: &[f64], target: u32) -> Value {
    let mut sorted = samples.to_vec();
    sorted.sort_unstable_by(f64::total_cmp);
    let percentile = |p: usize| {
        sorted
            .get((sorted.len() * p).div_ceil(100).saturating_sub(1))
            .copied()
    };
    // Nearest rank over ascending per-frame FPS, matching the gameplay HUD.
    // Inverting a nearest-rank frame-time percentile differs at rank boundaries.
    let low_fps = |p: usize| {
        sorted
            .len()
            .checked_sub((sorted.len() * p).div_ceil(100).max(1))
            .and_then(|i| sorted.get(i))
            .map(|ms| 1000. / ms)
    };
    let total = samples.iter().sum::<f64>();
    let budget = (target != 0).then(|| 1000. / f64::from(target));
    let misses = budget.map(|budget| samples.iter().filter(|&&ms| ms > budget).count());
    json!({"frames":samples.len(), "target_fps":target, "target_budget_ms":budget,
        "average_fps": if total > 0. {Some(samples.len() as f64 * 1000. / total)} else {None},
        "p1_fps":low_fps(1), "p5_fps":low_fps(5),
        "min_ms":sorted.first(), "median_ms":percentile(50), "p95_ms":percentile(95), "p99_ms":percentile(99), "max_ms":sorted.last(),
        "target_misses":misses, "target_miss_percent": misses.filter(|_| !samples.is_empty()).map(|misses| misses as f64 * 100. / samples.len() as f64),
        "target_misses_5pct": budget.map(|budget| samples.iter().filter(|&&ms| ms > budget * 1.05).count())})
}

#[derive(Component)]
pub struct Progress;

pub fn progress(
    mut commands: Commands,
    run: Option<Res<Run>>,
    flow: Res<race_flow::Flow>,
    mut labels: Query<&mut Text, With<Progress>>,
) {
    let Some(run) = run else {
        return;
    };
    let text = if flow.blocking() {
        "Benchmark: countdown".into()
    } else if !run.measuring && run.warmup_elapsed >= run.warmup {
        format!(
            "Benchmark: waiting for all start waves ({:.0}s)",
            run.warmup_elapsed
        )
    } else if !run.measuring {
        format!(
            "Benchmark: warming up {:.0}/{:.0}s",
            run.warmup_elapsed, run.warmup
        )
    } else {
        format!(
            "Benchmark: measuring {:.0}/{:.0}s | Escape cancels",
            run.seconds, run.duration
        )
    };
    if let Ok(mut label) = labels.single_mut() {
        // Measured frames must not pay for re-laying out an unchanged label.
        if label.0 != text {
            label.0 = text;
        }
    } else {
        commands.spawn((
            Progress,
            Text::new(text),
            TextFont {
                font_size: 18.0.into(),
                ..default()
            },
            Node {
                position_type: PositionType::Absolute,
                bottom: px(12),
                left: px(12),
                ..default()
            },
            BackgroundColor(Color::srgba(0., 0., 0., 0.85)),
            GlobalZIndex(110),
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// A one-second benchmark after `warmup_seconds`.
    fn test_run(warmup_seconds: f64) -> BenchmarkRun {
        BenchmarkRun {
            cars: None,
            human: false,
            seconds: 1.,
            warmup_seconds,
            skill: 100,
            report: Some("unused.json".into()),
            uncapped: false,
            gpu_timings: false,
        }
    }
    #[test]
    fn gpu_samples_exclude_warmup_and_do_not_duplicate_stale_diagnostics() {
        use bevy::diagnostic::{
            Diagnostic, DiagnosticMeasurement, DiagnosticPath, DiagnosticsStore,
        };
        let path = DiagnosticPath::new("render/test/elapsed_gpu");
        let mut diagnostic = Diagnostic::new(path.clone());
        let now = bevy::platform::time::Instant::now();
        diagnostic.add_measurement(DiagnosticMeasurement {
            time: now,
            value: 3.,
        });
        let mut store = DiagnosticsStore::default();
        store.add(diagnostic);
        let mut run = Run::new(&test_run(1.)).unwrap();
        run.collect_pass_timings(&store);
        assert!(run.pass_timings[path.as_str()].values.is_empty());
        run.sample(1., 100, 0., true);
        run.collect_pass_timings(&store);
        run.collect_pass_timings(&store);
        assert!(run.pass_timings[path.as_str()].values.is_empty());
        store
            .get_mut(&path)
            .unwrap()
            .add_measurement(DiagnosticMeasurement {
                time: now + std::time::Duration::from_millis(1),
                value: 5.,
            });
        run.collect_pass_timings(&store);
        assert_eq!(run.pass_timings[path.as_str()].values, [5.]);
    }
    #[test]
    fn excludes_warmup_and_keeps_every_measured_stall() {
        let mut run = Run::new(&test_run(2.)).unwrap();
        assert!(!run.sample(1.5, 150, 0., false));
        assert!(!run.sample(0.6, 210, 0.1, false));
        assert!(!run.measuring);
        assert!(!run.sample(0.1, 220, 0.1, true));
        assert!(run.samples.is_empty());
        assert!(!run.sample(0.5, 270, 0.1, true));
        assert!(run.sample(0.5, 320, 0.1, true));
        assert_eq!(run.start_tick, 220);
        assert_eq!(run.seconds, 1.);
        assert_eq!(run.samples, [500., 500.]);
        let mut frames = vec![5.; 98];
        frames.extend([20., 50.]);
        let stats = statistics(&frames, 144);
        assert_eq!(stats["p95_ms"], 5.);
        assert_eq!(stats["p99_ms"], 20.);
        assert_eq!(stats["max_ms"], 50.);
        assert_eq!(stats["p1_fps"], 20.);
        assert_eq!(stats["p5_fps"], 200.);
        assert_eq!(stats["target_misses"], 2);
        assert_eq!(stats["average_fps"], 100000. / 560.);
        assert_eq!(statistics(&[], 144)["average_fps"], Value::Null);
        assert_eq!(statistics(&[], 144)["p1_fps"], Value::Null);
        assert_eq!(statistics(&[8.], 144)["p1_fps"], 125.);
        // At 101 frames the second-slowest frame is the nearest-rank p1.
        frames.push(5.);
        assert_eq!(statistics(&frames, 144)["p1_fps"], 50.);
        let unlimited = statistics(&frames, 0);
        assert_eq!(
            unlimited["average_fps"],
            statistics(&frames, 144)["average_fps"]
        );
        for field in [
            "target_budget_ms",
            "target_misses",
            "target_miss_percent",
            "target_misses_5pct",
        ] {
            assert!(unlimited[field].is_null());
        }
    }
}
