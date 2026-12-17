//! Shared graphics setup with only the anti-aliasing paths exposed by the game.
use crate::settings::WindowsGraphicsBackend;
use anyhow::Context;
use bevy::{
    app::{PluginGroup, PluginGroupBuilder},
    prelude::DefaultPlugins,
    render::{
        RenderPlugin,
        settings::{Backends, InstanceFlags, RenderCreation, WgpuSettings},
    },
};
use bevy_anti_alias::fxaa::FxaaPlugin;

/// Check before the menu that the Windows graphics API finds a GPU. Auto stays
/// Auto in settings: Vulkan, or DX12 for this launch when Vulkan finds no GPU.
/// A saved API that finds no GPU is replaced by the other and saved.
/// WGPU_BACKEND overrides are temporary and never probed or saved.
pub fn initialize_windows_backend(
    graphics: &mut crate::settings::Graphics,
    path: Option<&std::path::Path>,
) -> anyhow::Result<()> {
    if cfg!(target_os = "windows") && Backends::from_env().is_none() {
        if graphics.windows_backend == WindowsGraphicsBackend::Auto {
            automatic_windows_backend()?;
        } else {
            keep_working_choice(graphics, path, &mut SystemProbe)?;
        }
    }
    Ok(())
}

fn keep_working_choice(
    graphics: &mut crate::settings::Graphics,
    path: Option<&std::path::Path>,
    probe: &mut impl GpuProbe,
) -> anyhow::Result<()> {
    let saved = graphics.windows_backend;
    let backend = resolve_windows_backend(saved, probe)?;
    if backend == saved {
        return Ok(());
    }
    if let Some(path) = path {
        crate::settings::save_fields(
            path,
            &[("/graphics/windows_backend", serde_json::to_value(backend)?)],
        )
        .with_context(|| format!("Save Windows graphics API in {}", path.display()))?;
    }
    graphics.windows_backend = backend;
    eprintln!("Saved Windows graphics API {saved:?} finds no GPU; switched to {backend:?}");
    Ok(())
}

/// Bevy's standard plugins plus FXAA and late presentation. MSAA is provided by
/// the camera pipeline.
///
/// Keep Bevy's `bevy_anti_alias` feature disabled: its default plugin group also
/// registers SMAA, TAA and sharpening, retaining unused systems and shaders.
pub struct GraphicsPlugins;

impl PluginGroup for GraphicsPlugins {
    fn build(self) -> PluginGroupBuilder {
        self.with_windows_backend(WindowsGraphicsBackend::default())
    }
}

impl GraphicsPlugins {
    /// Fail before opening the window so the caller can display the specific fault.
    pub fn prepare(backend: WindowsGraphicsBackend) -> anyhow::Result<()> {
        if cfg!(target_os = "windows")
            && windows_backends(backend, Backends::from_env())?.contains(Backends::DX12)
        {
            crate::shader_compiler::prepare().map_err(|error| {
                anyhow::anyhow!("Prepare bundled DX12 shader compiler: {error:#}")
            })?;
        }
        Ok(())
    }

    /// Select the saved Windows API before creating the renderer. Other platforms
    /// retain Bevy's backends; WGPU_BACKEND overrides the saved Windows choice.
    /// The instance flags follow the backends the renderer can use.
    pub fn with_windows_backend(self, backend: WindowsGraphicsBackend) -> PluginGroupBuilder {
        let mut settings = WgpuSettings::default();
        let backends = if cfg!(target_os = "windows") {
            let backends = windows_backends(backend, Backends::from_env())
                .unwrap_or_else(|error| panic!("Cannot select Windows graphics API: {error:#}"));
            settings.backends = Some(backends);
            if backends.contains(Backends::DX12) {
                settings.dx12_shader_compiler =
                    crate::shader_compiler::compiler().unwrap_or_else(|error| {
                        panic!("Cannot prepare DX12 shader compiler: {error:#}")
                    });
            }
            backends
        } else {
            // Bevy's default backends name DX12, which wgpu has only on Windows.
            settings.backends.unwrap_or(Backends::all()) - Backends::DX12
        };
        settings.instance_flags = renderer_instance_flags(backends);
        eprintln!(
            "Renderer backends {backends:?}, wgpu instance flags {:?}",
            settings.instance_flags
        );
        let group = PluginGroupBuilder::start::<Self>()
            .add_group(DefaultPlugins)
            .set(RenderPlugin {
                render_creation: RenderCreation::Automatic(Box::new(settings)),
                ..Default::default()
            });
        // On Android big.LITTLE SoCs, Bevy's default thread count spills tiny
        // ECS/render tasks onto efficiency cores and contends with AI workers.
        #[cfg(target_os = "android")]
        let group = group
            .set(bevy::app::TaskPoolPlugin {
                task_pool_options: bevy::app::TaskPoolOptions {
                    min_total_threads: 1,
                    max_total_threads: 4,
                    io: bevy::app::TaskPoolThreadAssignmentPolicy {
                        min_threads: 1,
                        max_threads: 1,
                        percent: 0.25,
                        on_thread_spawn: None,
                        on_thread_destroy: None,
                    },
                    async_compute: bevy::app::TaskPoolThreadAssignmentPolicy {
                        min_threads: 1,
                        max_threads: 1,
                        percent: 0.25,
                        on_thread_spawn: None,
                        on_thread_destroy: None,
                    },
                    compute: bevy::app::TaskPoolThreadAssignmentPolicy {
                        min_threads: 1,
                        max_threads: 2,
                        percent: 0.5,
                        on_thread_spawn: None,
                        on_thread_destroy: None,
                    },
                },
            })
            .add(android_perf::AndroidPerformancePlugin);
        group
            .add(crate::gamepad::ControllerPlugin)
            .add(FxaaPlugin)
            .add(crate::late_present::LatePresentPlugin)
    }
}

fn windows_backends(
    backend: WindowsGraphicsBackend,
    environment: Option<Backends>,
) -> anyhow::Result<Backends> {
    select_windows_backends(backend, environment, automatic_windows_backend)
}

/// Auto uses Vulkan, which measured faster than DX12 on NVIDIA and AMD, unless
/// Vulkan finds no GPU; DX12 is otherwise only an explicit choice. WGPU_BACKEND
/// replaces either for one launch.
fn select_windows_backends(
    backend: WindowsGraphicsBackend,
    environment: Option<Backends>,
    automatic: impl FnOnce() -> anyhow::Result<WindowsGraphicsBackend>,
) -> anyhow::Result<Backends> {
    if let Some(explicit) = environment {
        return Ok(explicit);
    }
    Ok(match backend {
        WindowsGraphicsBackend::Auto => match automatic()? {
            WindowsGraphicsBackend::Dx12 => Backends::DX12,
            _ => Backends::VULKAN,
        },
        WindowsGraphicsBackend::Dx12 => Backends::DX12,
        WindowsGraphicsBackend::Vulkan => Backends::VULKAN,
    })
}

/// The renderer's and the startup probe's wgpu instance flags for `backends`.
/// `WGPU_*` flag variables apply last, so `WGPU_DISCARD_HAL_LABELS=0` restores
/// labels for GPU captures of release builds.
fn renderer_instance_flags(backends: Backends) -> InstanceFlags {
    instance_flags(backends, cfg!(debug_assertions)).with_env()
}

/// Debug builds keep wgpu's debugging and validation flags. Release builds apply
/// Bevy's rule to the backends actually selected, where `WgpuSettings::default`
/// sees every backend unless WGPU_BACKEND names some: indirect-call validation
/// stays only where DX12 may run, because wgpu's DX12 backend fills indirect
/// calls' shader builtins in that pass, and elsewhere it only costs time.
/// HAL labels are discarded, since DX12 would otherwise name every internal
/// staging buffer it uploads through.
fn instance_flags(backends: Backends, debug_assertions: bool) -> InstanceFlags {
    if debug_assertions {
        return InstanceFlags::debugging();
    }
    let mut flags = InstanceFlags::DISCARD_HAL_LABELS;
    flags.set(
        InstanceFlags::VALIDATION_INDIRECT_CALL,
        backends.contains(Backends::DX12),
    );
    flags
}

/// Auto probes once per process, so the startup check, DX12 shader compiler
/// preparation and the renderer agree.
fn automatic_windows_backend() -> anyhow::Result<WindowsGraphicsBackend> {
    static RESOLVED: std::sync::OnceLock<Result<WindowsGraphicsBackend, String>> =
        std::sync::OnceLock::new();
    RESOLVED
        .get_or_init(|| {
            resolve_windows_backend(WindowsGraphicsBackend::Auto, &mut SystemProbe)
                .map_err(|error| format!("{error:#}"))
        })
        .clone()
        .map_err(anyhow::Error::msg)
}

/// What startup can learn about the GPUs before choosing a Windows graphics API.
trait GpuProbe {
    /// Names of the hardware adapters DXGI lists, excluding software renderers.
    fn gpus(&mut self) -> anyhow::Result<Vec<String>>;
    /// Whether the renderer would find a hardware adapter through this API.
    fn finds_gpu(&mut self, backend: WindowsGraphicsBackend) -> anyhow::Result<bool>;
}

/// Auto starts with Vulkan; a saved API starts with itself. An API that finds no
/// GPU yields to the other, and with neither startup stops naming the adapters.
fn resolve_windows_backend(
    saved: WindowsGraphicsBackend,
    probe: &mut impl GpuProbe,
) -> anyhow::Result<WindowsGraphicsBackend> {
    use WindowsGraphicsBackend::{Auto, Dx12, Vulkan};
    let first = if saved == Auto { Vulkan } else { saved };
    let second = if first == Dx12 { Vulkan } else { Dx12 };
    for backend in [first, second] {
        if probe.finds_gpu(backend)? {
            return Ok(backend);
        }
        eprintln!("Windows graphics API {backend:?} finds no GPU");
    }
    let adapters = match probe.gpus() {
        Ok(gpus) if gpus.is_empty() => "none".to_owned(),
        Ok(gpus) => gpus.join(", "),
        Err(error) => format!("unknown ({error:#})"),
    };
    anyhow::bail!(
        "No GPU supports Vulkan or Direct3D 12 as ReverseRally requires. Graphics adapters: \
         {adapters}. Install the latest graphics driver from the GPU maker; older GPUs without \
         these drivers cannot run the game."
    )
}

/// Probes the installed drivers.
struct SystemProbe;

impl GpuProbe for SystemProbe {
    fn gpus(&mut self) -> anyhow::Result<Vec<String>> {
        dxgi_gpus()
    }

    fn finds_gpu(&mut self, backend: WindowsGraphicsBackend) -> anyhow::Result<bool> {
        Ok(!renderer_adapters(backend)?.is_empty())
    }
}

/// Name DXGI's hardware adapters without creating a graphics device.
fn dxgi_gpus() -> anyhow::Result<Vec<String>> {
    #[cfg(target_os = "windows")]
    {
        use windows::Win32::Graphics::Dxgi::{
            CreateDXGIFactory1, DXGI_ADAPTER_FLAG_SOFTWARE, DXGI_ERROR_NOT_FOUND, IDXGIFactory1,
        };
        // SAFETY: the generated bindings own the returned COM interfaces and
        // initialize each output. No raw interface pointers escape these calls.
        let factory: IDXGIFactory1 =
            unsafe { CreateDXGIFactory1() }.context("Create DXGI adapter factory")?;
        let mut gpus = Vec::new();
        for index in 0.. {
            // SAFETY: factory is a live DXGI interface; index is only an ordinal.
            let adapter = match unsafe { factory.EnumAdapters1(index) } {
                Ok(adapter) => adapter,
                Err(error) if error.code() == DXGI_ERROR_NOT_FOUND => break,
                Err(error) => return Err(error).context("Enumerate DXGI adapters"),
            };
            // SAFETY: adapter is live and the binding supplies the output storage.
            let description = unsafe { adapter.GetDesc1() }.context("Read DXGI adapter")?;
            if description.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32 != 0 {
                continue;
            }
            let name = &description.Description;
            let length = name
                .iter()
                .position(|&unit| unit == 0)
                .unwrap_or(name.len());
            gpus.push(String::from_utf16_lossy(&name[..length]));
        }
        Ok(gpus)
    }
    #[cfg(not(target_os = "windows"))]
    anyhow::bail!("DXGI adapters exist only on Windows")
}

/// Hardware adapters the renderer would enumerate through one API, using the
/// renderer's instance flags for that API and the DX12 shader compiler, which
/// decide exposure: with the bundled DXC, wgpu lists only DX12 adapters with
/// shader model 6.
fn renderer_adapters(backend: WindowsGraphicsBackend) -> anyhow::Result<Vec<String>> {
    #[cfg(target_os = "windows")]
    {
        let (backends, shader_compiler) = match backend {
            WindowsGraphicsBackend::Dx12 => (
                Backends::DX12,
                crate::shader_compiler::compiler().map_err(|error| {
                    anyhow::anyhow!("Prepare bundled DX12 shader compiler: {error:#}")
                })?,
            ),
            _ => (Backends::VULKAN, Default::default()),
        };
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
            backends,
            flags: renderer_instance_flags(backends),
            memory_budget_thresholds: WgpuSettings::default().instance_memory_budget_thresholds,
            backend_options: wgpu::BackendOptions {
                dx12: wgpu::Dx12BackendOptions {
                    shader_compiler,
                    ..Default::default()
                },
                ..Default::default()
            },
            display: None,
        });
        Ok(bevy::tasks::block_on(instance.enumerate_adapters(backends))
            .into_iter()
            .map(|adapter| adapter.get_info())
            .filter(|info| info.device_type != wgpu::DeviceType::Cpu)
            .map(|info| info.name)
            .collect())
    }
    #[cfg(not(target_os = "windows"))]
    anyhow::bail!("Cannot probe {backend:?}: Windows graphics APIs exist only on Windows")
}

#[cfg(target_os = "android")]
pub mod android_perf {
    use bevy::{
        ecs::schedule::SingleThreadedExecutor,
        prelude::*,
        render::{Render, RenderApp, RenderSystems},
    };
    use std::{
        cell::RefCell,
        ffi::c_void,
        sync::{Mutex, OnceLock},
        time::Instant,
    };

    /// 14.5 ms target for 60 FPS (16.67 ms budget with a ~2.1 ms margin for PowerHAL).
    const TARGET_WORK_NS: i64 = 14_500_000;

    unsafe extern "C" {
        fn gettid() -> i32;
        fn sched_setaffinity(pid: i32, cpusetsize: usize, mask: *const u64) -> i32;
    }

    fn performance_cpus() -> &'static [usize] {
        static CPUS: OnceLock<Vec<usize>> = OnceLock::new();
        CPUS.get_or_init(|| {
            // 1. Prefer kernel-reported CPU capacity when readable.
            let mut caps = Vec::new();
            for cpu in 0..64 {
                let path = format!("/sys/devices/system/cpu/cpu{cpu}/cpu_capacity");
                let Ok(text) = std::fs::read_to_string(&path) else {
                    break;
                };
                if let Ok(cap) = text.trim().parse::<u64>() {
                    caps.push((cpu, cap));
                }
            }
            if let Some(selected) = super::select_performance_cpus(&caps) {
                return selected;
            }
            // 2. Fallback: `/proc/cpuinfo` is always readable under Android SELinux.
            if let Ok(cpuinfo) = std::fs::read_to_string("/proc/cpuinfo") {
                let parts = super::parse_cpuinfo_parts(&cpuinfo);
                if let Some(selected) = super::select_performance_cpus(&parts) {
                    return selected;
                }
            }
            Vec::new()
        })
    }

    fn pin_to_performance_cores() {
        let cpus = performance_cpus();
        if cpus.is_empty() {
            return;
        }
        let mut mask = [0u64; 16];
        for &cpu in cpus {
            if cpu < 1024 {
                mask[cpu / 64] |= 1u64 << (cpu % 64);
            }
        }
        // SAFETY: `mask` is a valid 1024-bit Linux `cpu_set_t` for the calling thread.
        unsafe {
            let _ = sched_setaffinity(0, std::mem::size_of_val(&mask), mask.as_ptr());
        }
    }

    struct AdpfApi {
        _lib: libloading::Library,
        get_manager: unsafe extern "C" fn() -> *mut c_void,
        create_session: unsafe extern "C" fn(*mut c_void, *const i32, usize, i64) -> *mut c_void,
        set_threads: Option<unsafe extern "C" fn(*mut c_void, *const i32, usize) -> i32>,
        report_actual: unsafe extern "C" fn(*mut c_void, i64) -> i32,
        close_session: unsafe extern "C" fn(*mut c_void),
    }

    // SAFETY: Function pointers loaded from `libandroid.so` are process-global.
    unsafe impl Send for AdpfApi {}
    unsafe impl Sync for AdpfApi {}

    fn adpf() -> Option<&'static AdpfApi> {
        static API: OnceLock<Option<AdpfApi>> = OnceLock::new();
        API.get_or_init(|| {
            // SAFETY: Loading the standard Android NDK runtime library and
            // resolving documented API 33+ ADPF symbols (absent on older APIs).
            unsafe {
                let lib = libloading::Library::new("libandroid.so").ok()?;
                let get_manager = *lib
                    .get::<unsafe extern "C" fn() -> *mut c_void>(b"APerformanceHint_getManager\0")
                    .ok()?;
                let create_session = *lib
                    .get::<unsafe extern "C" fn(*mut c_void, *const i32, usize, i64) -> *mut c_void>(
                        b"APerformanceHint_createSession\0",
                    )
                    .ok()?;
                let set_threads = lib
                    .get::<unsafe extern "C" fn(*mut c_void, *const i32, usize) -> i32>(
                        b"APerformanceHint_setThreads\0",
                    )
                    .ok()
                    .map(|s| *s);
                let report_actual = *lib
                    .get::<unsafe extern "C" fn(*mut c_void, i64) -> i32>(
                        b"APerformanceHint_reportActualWorkDuration\0",
                    )
                    .ok()?;
                let close_session = *lib
                    .get::<unsafe extern "C" fn(*mut c_void)>(b"APerformanceHint_closeSession\0")
                    .ok()?;
                Some(AdpfApi {
                    _lib: lib,
                    get_manager,
                    create_session,
                    set_threads,
                    report_actual,
                    close_session,
                })
            }
        })
        .as_ref()
    }

    static WORKER_TIDS: Mutex<Vec<i32>> = Mutex::new(Vec::new());

    /// Register a frame-critical worker thread (such as a GR2 AI forecast worker)
    /// so Android PowerHAL boosts it alongside the main frame thread, and pin it
    /// to non-efficiency cores so a single straggler cannot stall frame pacing.
    pub fn register_frame_thread() {
        pin_to_performance_cores();
        // SAFETY: `gettid` is a standard Linux/Bionic syscall wrapper with no preconditions.
        let tid = unsafe { gettid() };
        let mut tids = WORKER_TIDS.lock().unwrap();
        if !tids.contains(&tid) {
            tids.push(tid);
        }
    }

    struct ThreadSession {
        session: *mut c_void,
        tids: Vec<i32>,
    }

    impl ThreadSession {
        fn new(tids: Vec<i32>, target_ns: i64) -> Option<Self> {
            let api = adpf()?;
            // SAFETY: `tids` is a live slice of process thread IDs for ADPF.
            unsafe {
                let manager = (api.get_manager)();
                if manager.is_null() || tids.is_empty() {
                    return None;
                }
                let session = (api.create_session)(manager, tids.as_ptr(), tids.len(), target_ns);
                (!session.is_null()).then_some(Self { session, tids })
            }
        }

        fn sync_threads(&mut self, desired: &[i32], target_ns: i64) {
            if self.tids == desired || desired.is_empty() {
                return;
            }
            let Some(api) = adpf() else {
                return;
            };
            if let Some(set_threads) = api.set_threads {
                // SAFETY: `self.session` is live on this thread and `desired` is valid.
                let rc = unsafe { set_threads(self.session, desired.as_ptr(), desired.len()) };
                if rc == 0 {
                    self.tids.clear();
                    self.tids.extend_from_slice(desired);
                    return;
                }
            }
            if let Some(replacement) = Self::new(desired.to_vec(), target_ns) {
                *self = replacement;
            }
        }

        fn report(&self, actual_ns: i64) {
            if let Some(api) = adpf() {
                let clamped = actual_ns.clamp(100_000, 100_000_000);
                // SAFETY: `self.session` is live until Drop on this thread.
                unsafe {
                    let _ = (api.report_actual)(self.session, clamped);
                }
            }
        }
    }

    impl Drop for ThreadSession {
        fn drop(&mut self) {
            if let Some(api) = adpf() {
                // SAFETY: `self.session` was returned by `create_session` and is closed once.
                unsafe {
                    (api.close_session)(self.session);
                }
            }
        }
    }

    thread_local! {
        static MAIN_SESSION: RefCell<Option<Option<ThreadSession>>> = const { RefCell::new(None) };
        static MAIN_WALL_START: RefCell<Option<Instant>> = const { RefCell::new(None) };
        static RENDER_SESSION: RefCell<Option<Option<ThreadSession>>> = const { RefCell::new(None) };
        static RENDER_WALL_START: RefCell<Option<Instant>> = const { RefCell::new(None) };
    }

    /// Start measuring active main-thread frame work (called right after any
    /// frame-cap sleep, so sleep is excluded while worker joins are included).
    pub fn begin_frame_work() {
        MAIN_WALL_START.with_borrow_mut(|start| {
            *start = Some(Instant::now());
        });
    }

    fn main_hint_begin() {
        // Fallback start for menu/loading frames where the race frame driver does not run.
        MAIN_WALL_START.with_borrow_mut(|start| {
            *start = Some(Instant::now());
        });
    }

    fn main_hint_end() {
        let Some(start) = MAIN_WALL_START.with_borrow_mut(Option::take) else {
            return;
        };
        let elapsed = start.elapsed().as_nanos().min(i64::MAX as u128) as i64;
        if elapsed <= 0 {
            return;
        }
        // SAFETY: `gettid` is a standard Linux/Bionic syscall wrapper.
        let main_tid = unsafe { gettid() };
        let mut desired = Vec::with_capacity(8);
        desired.push(main_tid);
        if let Ok(workers) = WORKER_TIDS.try_lock() {
            for &tid in workers.iter() {
                if !desired.contains(&tid) {
                    desired.push(tid);
                }
            }
        }
        MAIN_SESSION.with_borrow_mut(|slot| {
            let entry = slot.get_or_insert_with(|| {
                pin_to_performance_cores();
                ThreadSession::new(desired.clone(), TARGET_WORK_NS)
            });
            if let Some(session) = entry {
                session.sync_threads(&desired, TARGET_WORK_NS);
                session.report(elapsed);
            }
        });
    }

    fn render_hint_begin() {
        RENDER_SESSION.with_borrow_mut(|slot| {
            slot.get_or_insert_with(|| {
                pin_to_performance_cores();
                // SAFETY: `gettid` is a standard Linux/Bionic syscall wrapper.
                let tid = unsafe { gettid() };
                ThreadSession::new(vec![tid], TARGET_WORK_NS)
            });
        });
        RENDER_WALL_START.with_borrow_mut(|start| {
            *start = Some(Instant::now());
        });
    }

    fn render_hint_end() {
        let Some(start) = RENDER_WALL_START.with_borrow_mut(Option::take) else {
            return;
        };
        let elapsed = start.elapsed().as_nanos().min(i64::MAX as u128) as i64;
        if elapsed > 0 {
            RENDER_SESSION.with_borrow(|slot| {
                if let Some(Some(session)) = slot {
                    session.report(elapsed);
                }
            });
        }
    }

    /// Run Bevy's per-frame schedules single-threaded on Android to eliminate
    /// multi-threaded executor contention on big.LITTLE cores, while keeping
    /// pipelined rendering and GR2 AI workers parallel, and report main/render
    /// frame durations to Android ADPF (`APerformanceHintManager`).
    pub(super) struct AndroidPerformancePlugin;

    impl Plugin for AndroidPerformancePlugin {
        fn build(&self, app: &mut App) {
            reverserally_engine::types::set_frame_thread_hook(register_frame_thread);
            app.add_systems(First, main_hint_begin)
                .add_systems(Last, main_hint_end);
        }

        fn finish(&self, app: &mut App) {
            fn single_thread_all(world: &mut World) {
                if let Some(mut schedules) = world.get_resource_mut::<Schedules>() {
                    for (_, schedule) in schedules.iter_mut() {
                        schedule.set_executor(SingleThreadedExecutor::new());
                    }
                }
            }
            single_thread_all(app.world_mut());
            if let Some(render) = app.get_sub_app_mut(RenderApp) {
                render
                    .add_systems(
                        Render,
                        render_hint_begin.before(RenderSystems::ExtractCommands),
                    )
                    .add_systems(Render, render_hint_end.after(RenderSystems::PostCleanup));
                single_thread_all(render.world_mut());
            }
        }
    }
}

/// Given `(cpu_id, tier)` pairs from `cpu_capacity` or ARM `CPU part`, exclude
/// the lowest-tier efficiency cluster when at least three higher-tier cores exist.
#[cfg(any(target_os = "android", test))]
fn select_performance_cpus(tiers: &[(usize, u64)]) -> Option<Vec<usize>> {
    let min = tiers.iter().map(|&(_, tier)| tier).min()?;
    let max = tiers.iter().map(|&(_, tier)| tier).max()?;
    if min == max {
        return None;
    }
    let fast: Vec<usize> = tiers
        .iter()
        .filter(|&&(_, tier)| tier > min)
        .map(|&(cpu, _)| cpu)
        .collect();
    (fast.len() >= 3).then_some(fast)
}

#[cfg(any(target_os = "android", test))]
fn parse_cpuinfo_parts(cpuinfo: &str) -> Vec<(usize, u64)> {
    let mut result = Vec::new();
    let mut current: Option<usize> = None;
    for line in cpuinfo.lines() {
        let Some((key, value)) = line.split_once(':') else {
            continue;
        };
        match key.trim() {
            "processor" => current = value.trim().parse().ok(),
            "CPU part" => {
                if let Some(cpu) = current.take() {
                    let hex = value.trim().strip_prefix("0x").unwrap_or(value.trim());
                    if let Ok(part) = u64::from_str_radix(hex, 16) {
                        result.push((cpu, part));
                    }
                }
            }
            _ => {}
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::WindowsGraphicsBackend::{Auto, Dx12, Vulkan};

    /// Lists fixed adapters and records which APIs startup initialized.
    struct FakeProbe {
        gpus: Option<Vec<&'static str>>,
        working: Vec<WindowsGraphicsBackend>,
        probed: Vec<WindowsGraphicsBackend>,
        listed: bool,
    }

    impl FakeProbe {
        fn new(gpus: &[&'static str], working: &[WindowsGraphicsBackend]) -> Self {
            Self {
                gpus: Some(gpus.to_vec()),
                working: working.to_vec(),
                probed: Vec::new(),
                listed: false,
            }
        }
    }

    impl GpuProbe for FakeProbe {
        fn gpus(&mut self) -> anyhow::Result<Vec<String>> {
            self.listed = true;
            let gpus = self.gpus.as_ref().context("DXGI unavailable")?;
            Ok(gpus.iter().map(|&name| name.into()).collect())
        }

        fn finds_gpu(&mut self, backend: WindowsGraphicsBackend) -> anyhow::Result<bool> {
            self.probed.push(backend);
            Ok(self.working.contains(&backend))
        }
    }

    const AMD: &str = "AMD Radeon HD 5450";
    const INTEL: &str = "Intel(R) HD Graphics Family";

    #[test]
    fn each_api_falls_back_to_the_other_when_it_finds_no_gpu() {
        for (saved, working, expected, probed) in [
            (Auto, vec![Vulkan, Dx12], Vulkan, vec![Vulkan]),
            (Auto, vec![Dx12], Dx12, vec![Vulkan, Dx12]),
            (Vulkan, vec![Vulkan, Dx12], Vulkan, vec![Vulkan]),
            (Vulkan, vec![Dx12], Dx12, vec![Vulkan, Dx12]),
            (Dx12, vec![Vulkan, Dx12], Dx12, vec![Dx12]),
            (Dx12, vec![Vulkan], Vulkan, vec![Dx12, Vulkan]),
        ] {
            let mut probe = FakeProbe::new(&[AMD], &working);
            assert_eq!(
                resolve_windows_backend(saved, &mut probe).unwrap(),
                expected,
                "{saved:?} with {working:?}"
            );
            assert_eq!(probe.probed, probed, "{saved:?} with {working:?}");
            // DXGI only names adapters for the error.
            assert!(!probe.listed, "{saved:?} with {working:?}");
        }
    }

    #[test]
    fn no_working_api_names_the_adapters() {
        for saved in [Auto, Dx12, Vulkan] {
            let error = resolve_windows_backend(saved, &mut FakeProbe::new(&[AMD, INTEL], &[]))
                .unwrap_err()
                .to_string();
            assert!(error.contains("Vulkan or Direct3D 12"), "{error}");
            assert!(
                error.contains("AMD Radeon HD 5450, Intel(R) HD Graphics Family"),
                "{error}"
            );
        }
        let error = resolve_windows_backend(Auto, &mut FakeProbe::new(&[], &[]))
            .unwrap_err()
            .to_string();
        assert!(error.contains("Graphics adapters: none"), "{error}");
        let mut no_dxgi = FakeProbe::new(&[], &[]);
        no_dxgi.gpus = None;
        let error = resolve_windows_backend(Auto, &mut no_dxgi)
            .unwrap_err()
            .to_string();
        assert!(error.contains("unknown (DXGI unavailable)"), "{error}");
    }

    #[test]
    fn probe_failures_stop_startup() {
        struct Failing;
        impl GpuProbe for Failing {
            fn gpus(&mut self) -> anyhow::Result<Vec<String>> {
                Ok(vec![])
            }
            fn finds_gpu(&mut self, _: WindowsGraphicsBackend) -> anyhow::Result<bool> {
                anyhow::bail!("Prepare bundled DX12 shader compiler: invalid cache")
            }
        }
        for saved in [Auto, Dx12, Vulkan] {
            assert!(resolve_windows_backend(saved, &mut Failing).is_err());
        }
    }

    #[test]
    fn a_saved_api_that_finds_no_gpu_is_replaced_and_saved() {
        use crate::settings;
        let directory =
            std::env::temp_dir().join(format!("rr-graphics-api-{}", crate::profiles::new_id()));
        std::fs::create_dir(&directory).unwrap();
        let path = directory.join("settings.json");
        std::fs::write(&path, settings::default_bytes().unwrap()).unwrap();
        settings::save_fields(&path, &[("/graphics/windows_backend", "vulkan".into())]).unwrap();
        let mut graphics = settings::read(&path).unwrap().graphics;
        assert_eq!(graphics.windows_backend, Vulkan);

        // A saved API that still finds a GPU is kept without a save.
        let saved_bytes = std::fs::read(&path).unwrap();
        let mut working = FakeProbe::new(&[AMD], &[Vulkan]);
        keep_working_choice(&mut graphics, Some(&path), &mut working).unwrap();
        assert_eq!(working.probed, [Vulkan]);
        assert_eq!(std::fs::read(&path).unwrap(), saved_bytes);

        // Only the replaced field is persisted, not temporary launch preferences.
        graphics.vsync = false;
        keep_working_choice(
            &mut graphics,
            Some(&path),
            &mut FakeProbe::new(&[AMD], &[Dx12]),
        )
        .unwrap();
        assert_eq!(graphics.windows_backend, Dx12);
        let saved = settings::read(&path).unwrap();
        assert_eq!(saved.graphics.windows_backend, Dx12);
        assert!(saved.graphics.vsync);

        // Without any working API, startup stops and the saved choice stays.
        let saved_bytes = std::fs::read(&path).unwrap();
        assert!(
            keep_working_choice(&mut graphics, Some(&path), &mut FakeProbe::new(&[AMD], &[]))
                .is_err()
        );
        assert_eq!(graphics.windows_backend, Dx12);
        assert_eq!(std::fs::read(&path).unwrap(), saved_bytes);

        // Captured settings without a backing file switch only in memory.
        keep_working_choice(&mut graphics, None, &mut FakeProbe::new(&[AMD], &[Vulkan])).unwrap();
        assert_eq!(graphics.windows_backend, Vulkan);
        assert_eq!(std::fs::read(&path).unwrap(), saved_bytes);
        std::fs::remove_file(path).unwrap();
        std::fs::remove_dir(directory).unwrap();
    }

    #[test]
    fn auto_follows_the_probe_and_the_environment_overrides_any_saved_api() {
        let unused = || -> anyhow::Result<WindowsGraphicsBackend> { panic!("must not probe") };
        assert_eq!(
            select_windows_backends(Auto, None, || Ok(Vulkan)).unwrap(),
            Backends::VULKAN
        );
        assert_eq!(
            select_windows_backends(Auto, None, || Ok(Dx12)).unwrap(),
            Backends::DX12
        );
        assert!(select_windows_backends(Auto, None, || anyhow::bail!("no GPU")).is_err());
        assert_eq!(
            select_windows_backends(Vulkan, None, unused).unwrap(),
            Backends::VULKAN
        );
        assert_eq!(
            select_windows_backends(Dx12, None, unused).unwrap(),
            Backends::DX12
        );
        for saved in [Auto, Dx12, Vulkan] {
            for explicit in [
                Backends::DX12,
                Backends::VULKAN,
                Backends::DX12 | Backends::VULKAN,
            ] {
                assert_eq!(
                    select_windows_backends(saved, Some(explicit), unused).unwrap(),
                    explicit
                );
            }
        }
    }

    #[test]
    fn release_instance_flags_follow_the_selected_api_from_every_source() {
        let release = |saved, environment, automatic: Option<WindowsGraphicsBackend>| {
            let backends =
                select_windows_backends(saved, environment, || automatic.context("must not probe"))
                    .unwrap();
            instance_flags(backends, false)
        };
        let vulkan = InstanceFlags::DISCARD_HAL_LABELS;
        let dx12 = InstanceFlags::DISCARD_HAL_LABELS | InstanceFlags::VALIDATION_INDIRECT_CALL;
        // Saved choices and Auto's probe result.
        assert_eq!(release(Vulkan, None, None), vulkan);
        assert_eq!(release(Dx12, None, None), dx12);
        assert_eq!(release(Auto, None, Some(Vulkan)), vulkan);
        assert_eq!(release(Auto, None, Some(Dx12)), dx12);
        // WGPU_BACKEND replaces any saved API, and the flags follow it.
        for saved in [Auto, Dx12, Vulkan] {
            for (explicit, expected) in [
                (Backends::VULKAN, vulkan),
                (Backends::DX12, dx12),
                (Backends::DX12 | Backends::VULKAN, dx12),
            ] {
                assert_eq!(release(saved, Some(explicit), None), expected);
            }
        }
        // Debug builds keep wgpu's debugging flags whatever the API.
        for backends in [Backends::VULKAN, Backends::DX12] {
            assert_eq!(instance_flags(backends, true), InstanceFlags::debugging());
        }
    }

    #[test]
    fn performance_cpu_selection_excludes_efficiency_cluster_when_enough_fast_cores_exist() {
        let cpuinfo = "\
processor\t: 0\nCPU part\t: 0xd80\n\
processor\t: 1\nCPU part\t: 0xd80\n\
processor\t: 2\nCPU part\t: 0xd80\n\
processor\t: 3\nCPU part\t: 0xd80\n\
processor\t: 4\nCPU part\t: 0xd81\n\
processor\t: 5\nCPU part\t: 0xd81\n\
processor\t: 6\nCPU part\t: 0xd81\n\
processor\t: 7\nCPU part\t: 0xd81\n\
processor\t: 8\nCPU part\t: 0xd81\n\
processor\t: 9\nCPU part\t: 0xd82\n";
        let parts = parse_cpuinfo_parts(cpuinfo);
        assert_eq!(parts.len(), 10);
        assert_eq!(
            select_performance_cpus(&parts),
            Some(vec![4, 5, 6, 7, 8, 9])
        );
        // Homogeneous SoCs keep default affinity.
        assert_eq!(
            select_performance_cpus(&[(0, 1024), (1, 1024), (2, 1024), (3, 1024)]),
            None
        );
        // Too few fast cores to host main + render + forecast workers keeps default affinity.
        assert_eq!(
            select_performance_cpus(&[(0, 256), (1, 256), (2, 1024), (3, 1024)]),
            None
        );
        assert_eq!(select_performance_cpus(&[]), None);
    }
}
