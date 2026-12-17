//! Conservative process audit for rendered benchmarks, outside the frame loop.
//! Does not suspend or terminate other processes. An observed conflict invalidates
//! the whole run, even if that process exits before the next rendered frame.
use std::{
    collections::BTreeSet,
    io,
    sync::{Arc, Mutex, mpsc},
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

use serde::Serialize;

const INTERVAL: Duration = Duration::from_millis(250);

#[cfg(windows)]
mod windows;

#[derive(Clone, Debug, Serialize)]
pub(super) struct Process {
    pub pid: u32,
    pub parent: u32,
    pub name: String,
}

#[derive(Clone, Default, Serialize)]
pub struct Audit {
    poll_interval_ms: u128,
    checks: u64,
    max_check_ms: f64,
    max_check_gap_ms: f64,
    elapsed_seconds: f64,
    conflicts: Vec<Process>,
    error: Option<String>,
}

impl Audit {
    pub fn interruption(&self) -> Option<&'static str> {
        if self.error.is_some() {
            Some("build_guard_failed")
        } else if !self.conflicts.is_empty() {
            Some("background_build_or_test")
        } else {
            None
        }
    }

    pub fn details(&self) -> String {
        if let Some(error) = &self.error {
            return format!("Build activity guard failed: {error}");
        }
        let names: Vec<_> = self
            .conflicts
            .iter()
            .map(|p| format!("{} (PID {})", p.name, p.pid))
            .collect();
        format!("Build/test activity detected: {}", names.join(", "))
    }
}

pub struct Guard {
    audit: Arc<Mutex<Audit>>,
    stop: mpsc::Sender<()>,
    worker: Option<JoinHandle<()>>,
}

impl Guard {
    pub fn new() -> io::Result<Self> {
        Self::with_probe(processes)
    }

    pub(super) fn with_probe(
        mut probe: impl FnMut() -> io::Result<Vec<Process>> + Send + 'static,
    ) -> io::Result<Self> {
        let mut audit = Audit {
            poll_interval_ms: INTERVAL.as_millis(),
            ..Default::default()
        };
        let started = Instant::now();
        // Synchronous preflight: no warm-up or measurement before the first audit.
        check(&mut audit, probe(), started, started);
        // Old Windows snapshots (and some Unix ps implementations) can be
        // expensive. Keep that observer from becoming a sustained CPU workload.
        let interval = if started.elapsed() > Duration::from_millis(25) {
            Duration::from_secs(1)
        } else {
            INTERVAL
        };
        audit.poll_interval_ms = interval.as_millis();
        let audit = Arc::new(Mutex::new(audit));
        let shared = audit.clone();
        let (stop, receive) = mpsc::channel();
        let worker = thread::Builder::new()
            .name("benchmark-build-guard".into())
            .spawn(move || {
                let mut previous = started;
                loop {
                    let finishing = match receive.recv_timeout(interval) {
                        Ok(()) | Err(mpsc::RecvTimeoutError::Disconnected) => true,
                        Err(mpsc::RecvTimeoutError::Timeout) => false,
                    };
                    let now = Instant::now();
                    let result = probe();
                    let mut audit = shared.lock().unwrap();
                    audit.max_check_gap_ms = audit
                        .max_check_gap_ms
                        .max(now.duration_since(previous).as_secs_f64() * 1000.);
                    check(&mut audit, result, now, started);
                    previous = now;
                    // Always audit once more after the final frame before allowing
                    // a completed report. Drop wakes this worker immediately too.
                    if finishing {
                        break;
                    }
                }
            })?;
        Ok(Self {
            audit,
            stop,
            worker: Some(worker),
        })
    }

    pub fn interruption(&self) -> Option<&'static str> {
        let mut audit = self.audit.lock().unwrap_or_else(|e| e.into_inner());
        if self
            .worker
            .as_ref()
            .is_some_and(|worker| worker.is_finished())
        {
            audit.error = Some("Process observer stopped unexpectedly".into());
        }
        audit.interruption()
    }

    pub fn finish(&mut self) -> Audit {
        if let Some(worker) = self.worker.take() {
            let _ = self.stop.send(());
            if worker.join().is_err() {
                // A broken observer must never certify a clean benchmark.
                self.audit.lock().unwrap_or_else(|e| e.into_inner()).error =
                    Some("Process observer panicked".into());
            }
        }
        self.audit.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }
}

impl Drop for Guard {
    fn drop(&mut self) {
        self.finish();
    }
}

fn check(audit: &mut Audit, snapshot: io::Result<Vec<Process>>, now: Instant, started: Instant) {
    audit.checks += 1;
    match snapshot {
        Ok(processes) => {
            for process in conflicts(processes, std::process::id()) {
                if !audit
                    .conflicts
                    .iter()
                    .any(|p| p.pid == process.pid && p.name == process.name)
                {
                    audit.conflicts.push(process);
                }
            }
        }
        Err(error) => audit.error = Some(error.to_string()),
    }
    audit.max_check_ms = audit.max_check_ms.max(now.elapsed().as_secs_f64() * 1000.);
    audit.elapsed_seconds = started.elapsed().as_secs_f64();
}

fn conflicts(processes: Vec<Process>, own_pid: u32) -> Vec<Process> {
    let mut ancestors = BTreeSet::new();
    let mut pid = own_pid;
    while let Some(process) = processes.iter().find(|p| p.pid == pid) {
        pid = process.parent;
        if pid == 0 || !ancestors.insert(pid) {
            break;
        }
    }
    processes
        .into_iter()
        .filter(|p| {
            let name = p.name.to_ascii_lowercase();
            let name = name.strip_suffix(".exe").unwrap_or(&name);
            // `cargo run` remains alive while its game child runs. It has already
            // finished compiling; any new compiler process is still detected.
            p.pid != own_pid
                && !(name == "cargo" && ancestors.contains(&p.pid))
                && is_build_or_test(name)
        })
        .collect()
}

fn is_build_or_test(name: &str) -> bool {
    matches!(
        name,
        "cargo"
            | "cargo-nextest"
            | "rustc"
            | "rustdoc"
            | "worktree_rustc"
            | "rust-lld"
            | "lld"
            | "lld-link"
            | "link"
            | "cl"
            | "clang"
            | "clang++"
            | "gcc"
            | "g++"
            | "cc"
            | "c++"
            | "cmake"
            | "ninja"
            | "make"
            | "msbuild"
            | "build-script-build"
    ) || ["native-", "reverserally_game-", "reverserally-game-"]
        .iter()
        .any(|prefix| {
            name.strip_prefix(prefix)
                .is_some_and(|hash| hash.len() == 16 && hash.bytes().all(|c| c.is_ascii_hexdigit()))
        })
}

#[cfg(windows)]
fn processes() -> io::Result<Vec<Process>> {
    windows::processes()
}

#[cfg(windows)]
fn toolhelp() -> io::Result<Vec<Process>> {
    use std::ffi::c_void;
    // PROCESSENTRY32W from tlhelp32.h. A process-only Tool Help snapshot does
    // not open other processes or require elevation, unlike CIM inspection.
    #[repr(C)]
    struct Entry {
        size: u32,
        usage: u32,
        pid: u32,
        heap: usize,
        module: u32,
        threads: u32,
        parent: u32,
        priority: i32,
        flags: u32,
        name: [u16; 260],
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn CreateToolhelp32Snapshot(flags: u32, pid: u32) -> *mut c_void;
        fn Process32FirstW(snapshot: *mut c_void, entry: *mut Entry) -> i32;
        fn Process32NextW(snapshot: *mut c_void, entry: *mut Entry) -> i32;
        fn CloseHandle(handle: *mut c_void) -> i32;
    }
    struct Snapshot(*mut c_void);
    impl Drop for Snapshot {
        fn drop(&mut self) {
            // SAFETY: owns the valid snapshot handle until this drop.
            unsafe {
                CloseHandle(self.0);
            }
        }
    }
    // SAFETY: process-only snapshot, no pointers or target process access.
    let handle = unsafe { CreateToolhelp32Snapshot(2, 0) };
    if handle == -1isize as *mut c_void {
        return Err(io::Error::last_os_error());
    }
    let snapshot = Snapshot(handle);
    // SAFETY: zero is valid for all integer fields; size is set before use.
    let mut entry: Entry = unsafe { std::mem::zeroed() };
    entry.size = std::mem::size_of::<Entry>() as u32;
    let mut result = Vec::new();
    // SAFETY: live snapshot and writable correctly sized Win32 entry.
    let mut available = unsafe { Process32FirstW(snapshot.0, &mut entry) };
    loop {
        if available == 0 {
            let error = io::Error::last_os_error();
            if error.raw_os_error() == Some(18) {
                // ERROR_NO_MORE_FILES
                break;
            }
            return Err(error);
        }
        let length = entry
            .name
            .iter()
            .position(|&c| c == 0)
            .unwrap_or(entry.name.len());
        result.push(Process {
            pid: entry.pid,
            parent: entry.parent,
            name: String::from_utf16_lossy(&entry.name[..length]),
        });
        // SAFETY: same live snapshot and writable entry as above.
        available = unsafe { Process32NextW(snapshot.0, &mut entry) };
    }
    Ok(result)
}

/// An Android app sees only its own processes, and a phone runs no
/// background builds or tests to audit.
#[cfg(target_os = "android")]
fn processes() -> io::Result<Vec<Process>> {
    Ok(Vec::new())
}

#[cfg(all(unix, not(target_os = "android")))]
fn processes() -> io::Result<Vec<Process>> {
    // POSIX ps covers both Linux and macOS; it runs on the observer thread.
    let output = std::process::Command::new("ps")
        .args(["-A", "-o", "pid=", "-o", "ppid=", "-o", "comm="])
        .output()?;
    if !output.status.success() {
        return Err(io::Error::other("ps could not enumerate processes"));
    }
    let text = String::from_utf8(output.stdout).map_err(io::Error::other)?;
    parse_ps(&text)
}

#[cfg(any(all(unix, not(target_os = "android")), test))]
fn parse_ps(text: &str) -> io::Result<Vec<Process>> {
    text.lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| {
            let line = line.trim();
            let (pid, tail) = line
                .split_once(char::is_whitespace)
                .ok_or_else(|| io::Error::other("Missing process PID"))?;
            let (parent, name) = tail
                .trim_start()
                .split_once(char::is_whitespace)
                .ok_or_else(|| io::Error::other("Missing process parent/name"))?;
            let name = name.trim();
            if name.is_empty() {
                return Err(io::Error::other("Empty process name"));
            }
            Ok(Process {
                pid: pid.parse().map_err(io::Error::other)?,
                parent: parent.parse().map_err(io::Error::other)?,
                name: name.rsplit('/').next().unwrap_or(name).to_owned(),
            })
        })
        .collect()
}

#[cfg(not(any(windows, unix)))]
fn processes() -> io::Result<Vec<Process>> {
    Err(io::Error::other(
        "Process audit is unavailable on this platform",
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn process(pid: u32, parent: u32, name: &str) -> Process {
        Process {
            pid,
            parent,
            name: name.into(),
        }
    }

    #[test]
    fn detects_builds_and_tests_but_allows_waiting_launcher_and_idle_cache() {
        let found = conflicts(
            vec![
                process(10, 5, "reverserally-game.exe"),
                process(5, 1, "Cargo.exe"),
                process(11, 1, "cargo.exe"),
                process(12, 1, "rustc.exe"),
                process(13, 1, "rust-lld.exe"),
                process(14, 1, "cargo-nextest.exe"),
                process(15, 1, "native-0123456789abcdef.exe"),
                process(16, 1, "sccache.exe"),
                process(17, 1, "rust-analyzer.exe"),
                process(18, 1, "powershell.exe"),
                process(19, 1, "build-script-build.exe"),
                process(20, 1, "reverserally_game-abcdef0123456789.exe"),
                process(21, 1, "native-assets.exe"),
            ],
            10,
        );
        assert_eq!(
            found.iter().map(|p| p.pid).collect::<Vec<_>>(),
            [11, 12, 13, 14, 15, 19, 20]
        );
    }

    #[test]
    fn conflict_remains_after_process_exits_and_audit_errors_fail_closed() {
        let mut audit = Audit::default();
        let now = Instant::now();
        check(
            &mut audit,
            Ok(vec![process(999_999, 0, "rustc.exe")]),
            now,
            now,
        );
        check(&mut audit, Ok(Vec::new()), now, now);
        assert_eq!(audit.interruption(), Some("background_build_or_test"));
        assert!(audit.details().contains("rustc.exe (PID 999999)"));
        check(&mut audit, Err(io::Error::other("denied")), now, now);
        assert_eq!(audit.interruption(), Some("build_guard_failed"));
        check(&mut audit, Ok(Vec::new()), now, now);
        assert_eq!(audit.error.as_deref(), Some("denied"));
    }

    #[test]
    fn worker_detects_activity_after_preflight_and_final_check_closes_run() {
        let active = Arc::new(Mutex::new(Vec::new()));
        let shared = active.clone();
        let (observed, receive) = mpsc::channel();
        let mut guard = Guard::with_probe(move || {
            let snapshot = shared.lock().unwrap().clone();
            observed.send(()).unwrap();
            Ok(snapshot)
        })
        .unwrap();
        receive.recv_timeout(Duration::from_secs(2)).unwrap();
        assert!(guard.interruption().is_none());
        active
            .lock()
            .unwrap()
            .push(process(999_999, 0, "cargo.exe"));
        receive.recv_timeout(Duration::from_secs(2)).unwrap();
        let audit = guard.finish();
        assert_eq!(audit.interruption(), Some("background_build_or_test"));
        assert!(audit.checks >= 3);
        let shared = active.clone();
        active.lock().unwrap().clear();
        let mut guard = Guard::with_probe(move || Ok(shared.lock().unwrap().clone())).unwrap();
        active.lock().unwrap().push(process(999_999, 0, "link.exe"));
        // No poll wait: completion must audit the final frame itself.
        assert_eq!(
            guard.finish().interruption(),
            Some("background_build_or_test")
        );
    }

    #[test]
    fn parses_unix_names_with_paths_spaces_and_rejects_bad_observations() {
        let result =
            parse_ps("  21   1 /usr/bin/cargo\n22 21 /a path/reverserally-game\n").unwrap();
        assert_eq!(result[0].name, "cargo");
        assert_eq!(result[1].name, "reverserally-game");
        assert!(parse_ps("21").is_err());
        assert!(parse_ps("bad 0 rustc").is_err());
    }

    #[cfg(windows)]
    #[test]
    fn native_snapshot_includes_this_process() {
        assert!(
            processes()
                .unwrap()
                .iter()
                .any(|p| p.pid == std::process::id())
        );
    }
}
