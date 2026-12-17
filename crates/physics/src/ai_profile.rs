//! Opt-in development timing. Never compiled into ordinary game builds.
//! Set REVERSERALLY_AI_PROFILE to a new JSON destination with feature ai-profile.
use crate::physics::world::World;

unsafe extern "Rust" {
    #[link_name = "reverserally_identity"]
    safe static IDENTITY: &'static str;
}
use serde::Serialize;
use std::{
    cell::RefCell,
    collections::BTreeMap,
    path::PathBuf,
    sync::{
        Mutex, OnceLock,
        atomic::{AtomicU64, Ordering},
    },
    time::Instant,
};

#[derive(Clone, Copy)]
pub enum Stage {
    Rejoin,
    Planner,
    Policy,
    Merge,
    MergeScenery,
    MergeBoundary,
    MergeGeometry,
    CornerSpeed,
    TrackPosition,
    ForecastPhysics,
    PolicyBoundary,
    RejoinPlan,
    RejoinEscape,
}
const N: usize = 13;
const NAMES: [&str; N] = [
    "rejoin",
    "planner",
    "policy",
    "merge",
    "merge_scenery",
    "merge_boundary",
    "merge_geometry",
    "corner_speed",
    "track_position",
    "forecast_physics",
    "policy_boundary",
    "rejoin_plan",
    "rejoin_escape",
];
// A 90-second 24-car capture contains about 250,000 AI rows.
const LIMIT: usize = 300_000;
static DESTINATION: OnceLock<Option<PathBuf>> = OnceLock::new();
static RENDER_ENABLED: OnceLock<bool> = OnceLock::new();

/// Configure destination and render profiling programmatically (e.g. on Android
/// where process environment variables are not supplied by the launcher).
pub fn configure(path: PathBuf, render: bool) {
    let _ = DESTINATION.set(Some(path));
    let _ = RENDER_ENABLED.set(render);
}

pub fn enabled() -> bool {
    destination().is_some()
}
pub fn render_enabled() -> bool {
    enabled()
        && *RENDER_ENABLED.get_or_init(|| std::env::var_os("REVERSERALLY_RENDER_PROFILE").is_some())
}
fn destination() -> Option<&'static PathBuf> {
    DESTINATION
        .get_or_init(|| std::env::var_os("REVERSERALLY_AI_PROFILE").map(PathBuf::from))
        .as_ref()
}
#[derive(Serialize)]
struct Row {
    tick: u64,
    slot: usize,
    forecast: bool,
    speed: f32,
    lateral_error: f32,
    mistake: crate::physics::gr2_ai::consistency::Mistake,
    total_ns: u64,
    stages_ns: [u64; N],
    calls: [u32; N],
}
thread_local! { static STACK: RefCell<Vec<Row>> = const { RefCell::new(Vec::new()) }; }
#[derive(Default, Serialize)]
struct Capture {
    rows: Vec<Row>,
    frames: Vec<(u64, f64)>,
    frame_work: Vec<FrameWork>,
    render_work: Vec<RenderWork>,
    recording_work: Vec<RecordingWork>,
    dropped: usize,
    finished: bool,
}
static CAPTURE: Mutex<Capture> = Mutex::new(Capture {
    rows: Vec::new(),
    frames: Vec::new(),
    frame_work: Vec::new(),
    render_work: Vec::new(),
    recording_work: Vec::new(),
    dropped: 0,
    finished: false,
});

static LATEST_TICK: AtomicU64 = AtomicU64::new(0);
static PLAN_REQUESTS: [AtomicU64; 2] = [AtomicU64::new(0), AtomicU64::new(0)];
/// GR2 planning requests that had a head start from the previous tick, and
/// requests that had to be made when their own tick began.
pub fn plan_request(head_start: bool) {
    PLAN_REQUESTS[usize::from(!head_start)].fetch_add(1, Ordering::Relaxed);
}
#[derive(Serialize)]
struct RecordingWork {
    tick: u64,
    stage: &'static str,
    elapsed_ns: u64,
}
/// Recorder-worker timing uses its own exact recording tick, not a render tick.
pub struct RecordingScope(Option<(Instant, RecordingWork)>);
impl RecordingScope {
    pub fn new(tick: u64, stage: &'static str) -> Self {
        Self(render_enabled().then(|| {
            (
                Instant::now(),
                RecordingWork {
                    tick,
                    stage,
                    elapsed_ns: 0,
                },
            )
        }))
    }
}
impl Drop for RecordingScope {
    fn drop(&mut self) {
        if let Some((start, mut row)) = self.0.take() {
            row.elapsed_ns = start.elapsed().as_nanos() as u64;
            let mut capture = CAPTURE.lock().unwrap();
            if !capture.finished {
                if capture.recording_work.len() < LIMIT {
                    capture.recording_work.push(row);
                } else {
                    capture.dropped += 1;
                }
            }
        }
    }
}
#[derive(Serialize)]
struct RenderWork {
    latest_main_tick: u64,
    stage: &'static str,
    elapsed_ns: u64,
    assets: Option<usize>,
}
/// Renderer threads have no main-thread CpuScope. The tick is a correlation
/// marker sampled at entry, not a claim of exact GPU/render-frame alignment.
pub struct RenderScope(Option<(Instant, RenderWork)>);
impl RenderScope {
    pub fn new(stage: &'static str, assets: Option<usize>) -> Self {
        let tick = LATEST_TICK.load(Ordering::Relaxed);
        // No active frame has been captured during loading/initial replay
        // pause. Do not fill the bounded renderer log before playback starts.
        Self((render_enabled() && tick != 0).then(|| {
            (
                Instant::now(),
                RenderWork {
                    latest_main_tick: tick,
                    stage,
                    elapsed_ns: 0,
                    assets,
                },
            )
        }))
    }
}
impl Drop for RenderScope {
    fn drop(&mut self) {
        if let Some((start, mut row)) = self.0.take() {
            row.elapsed_ns = start.elapsed().as_nanos() as u64;
            let mut capture = CAPTURE.lock().unwrap();
            if !capture.finished {
                if capture.render_work.len() < LIMIT {
                    capture.render_work.push(row);
                } else {
                    capture.dropped += 1;
                }
            }
        }
    }
}

#[derive(Default, Serialize)]
struct FrameWork {
    start_tick: u64,
    end_tick: u64,
    main_ns: u64,
    cpu_ns: BTreeMap<&'static str, u64>,
    // GPU/renderer diagnostics arrive asynchronously: these belong to earlier
    // render frames, not necessarily this simulation tick. Preserve their age.
    render_diagnostics: Vec<(String, f64, f64)>,
    counters: serde_json::Value,
}
thread_local! {
    static FRAME_WORK: RefCell<Option<(Instant, FrameWork)>> = const { RefCell::new(None) };
}
pub struct CpuScope(Option<(&'static str, Instant)>);
impl CpuScope {
    /// Measure the complete race step, including post-tick session work. A
    /// frame can advance its ticks in one batch or several separate calls.
    pub fn race_tick(tick: u64) -> Self {
        Self(FRAME_WORK.with_borrow(|frame| {
            let (_, row) = frame.as_ref()?;
            let name = if tick == row.start_tick {
                "first_race_tick"
            } else {
                "later_race_ticks"
            };
            Some((name, Instant::now()))
        }))
    }
    pub fn new(name: &'static str) -> Self {
        Self(FRAME_WORK.with_borrow(|f| f.as_ref().map(|_| (name, Instant::now()))))
    }
}
impl Drop for CpuScope {
    fn drop(&mut self) {
        if let Some((name, start)) = self.0 {
            let ns = start.elapsed().as_nanos() as u64;
            FRAME_WORK.with_borrow_mut(|f| {
                if let Some((_, row)) = f {
                    *row.cpu_ns.entry(name).or_default() += ns;
                }
            });
        }
    }
}
pub fn frame_active() -> bool {
    FRAME_WORK.with_borrow(|f| f.is_some())
}
pub fn finish_frame(tick: u64, diagnostics: Vec<(String, f64, f64)>, counters: serde_json::Value) {
    if let Some((start, mut row)) = FRAME_WORK.with_borrow_mut(Option::take) {
        row.main_ns = start.elapsed().as_nanos() as u64;
        row.end_tick = tick;
        row.render_diagnostics = diagnostics;
        row.counters = counters;
        let mut capture = CAPTURE.lock().unwrap();
        if capture.frame_work.len() < LIMIT {
            capture.frame_work.push(row);
        } else {
            capture.dropped += 1;
        }
    }
}

pub struct Batch(Option<Instant>);
impl Batch {
    pub fn new(world: &World, slot: usize, forecast: bool) -> Self {
        if destination().is_none() {
            return Self(None);
        }
        let d = &world.gr2_ai.as_ref().unwrap().drivers[slot];
        let v = world.cars[slot].state.vec(0x64);
        STACK.with_borrow_mut(|s| {
            s.push(Row {
                tick: world.tick,
                slot,
                forecast,
                speed: v[0].hypot(v[2]),
                lateral_error: d.lateral_error,
                mistake: d.consistency.active(world.tick),
                total_ns: 0,
                stages_ns: [0; N],
                calls: [0; N],
            })
        });
        Self(Some(Instant::now()))
    }
}
impl Drop for Batch {
    fn drop(&mut self) {
        if let Some(start) = self.0 {
            let mut row = STACK.with_borrow_mut(|s| s.pop().unwrap());
            row.total_ns = start.elapsed().as_nanos() as u64;
            let mut capture = CAPTURE.lock().unwrap();
            if capture.rows.len() < LIMIT {
                capture.rows.push(row);
            } else {
                capture.dropped += 1;
            }
        }
    }
}
pub struct Scope(Option<(Stage, Instant)>);
impl Scope {
    pub fn new(stage: Stage) -> Self {
        Self(destination().map(|_| (stage, Instant::now())))
    }
}
impl Drop for Scope {
    fn drop(&mut self) {
        if let Some((stage, start)) = self.0 {
            let ns = start.elapsed().as_nanos() as u64;
            STACK.with_borrow_mut(|s| {
                if let Some(row) = s.last_mut() {
                    row.stages_ns[stage as usize] += ns;
                    row.calls[stage as usize] += 1;
                }
            });
        }
    }
}
pub fn frame(tick: u64, ms: f64) {
    if destination().is_none() {
        return;
    }
    let mut capture = CAPTURE.lock().unwrap();
    if capture.frames.len() < LIMIT {
        capture.frames.push((tick, ms));
    } else {
        capture.dropped += 1;
    }
    if render_enabled() {
        LATEST_TICK.store(tick, Ordering::Relaxed);
        FRAME_WORK.with_borrow_mut(|f| {
            *f = Some((
                Instant::now(),
                FrameWork {
                    start_tick: tick,
                    ..Default::default()
                },
            ));
        });
    }
}
pub fn write(manifest: &serde_json::Value) -> anyhow::Result<()> {
    let Some(path) = destination() else {
        return Ok(());
    };
    let mut capture = CAPTURE.lock().unwrap();
    if capture.finished {
        return Ok(());
    }
    capture.finished = true;
    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        std::fs::create_dir_all(parent)?;
    }
    let file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)?;
    serde_json::to_writer(
        std::io::BufWriter::new(file),
        &serde_json::json!({
            "schema":"ai-stage-profile-v1", "stages":NAMES, "capture":&*capture,
            "note":"Stage times are inclusive; forecast rows are per worker, not summed wall time. Frame intervals include the frame cap and exclude the first ten frames.",
            "graphics":manifest["graphics"], "window_size":manifest["window_size"],
            "render_fps":manifest["render_fps"], "vsync":manifest["vsync"],
            "camera":manifest["camera_launch"], "status":manifest["status"],
            "mode":manifest["mode"], "effects":manifest["cloud_debug"],
            "physical_resolution":manifest["profile_physical_resolution"],
            "render_profile":render_enabled(),
            "plan_requests":{"head_start":PLAN_REQUESTS[0].load(Ordering::Relaxed),"tick_start":PLAN_REQUESTS[1].load(Ordering::Relaxed)},
            "frame_work_note":"Main CPU interval starts before simulation/playback advance and ends in Last, excluding frame-cap sleep and render-subapp work. CPU scopes are inclusive. Render diagnostics are asynchronous (path, milliseconds, measurement age in milliseconds); do not sum nested passes or equate their receive tick with the originating frame. The final frame may finish after capture is written.",
            "render_device":manifest["render_device"],
            "model":IDENTITY, "build":manifest["build_version"]
        }),
    )?;
    Ok(())
}
