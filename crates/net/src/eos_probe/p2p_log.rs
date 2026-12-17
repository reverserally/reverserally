//! Opt-in, bounded local SDK P2P text. Never copied into a public probe report.
//! eos-sys omits eos_logging.h; these declarations match the vendored PC C SDK.
use anyhow::{Result, ensure};
use libloading::Library;
use serde::Serialize;
use serde_json::json;
use std::{
    ffi::{CStr, c_char},
    fs::File,
    io::Write,
    sync::Mutex,
    time::Instant,
};

#[repr(C)]
struct LogMessage {
    category: *const c_char,
    message: *const c_char,
    level: i32,
}
type Callback = unsafe extern "C" fn(*const LogMessage);
type SetCallback = unsafe extern "C" fn(Option<Callback>) -> i32;
type SetLevel = unsafe extern "C" fn(i32, i32) -> i32;
const MAX_BYTES: usize = 16 * 1024 * 1024;
const MAX_LINE: usize = 16 * 1024;
const P2P: i32 = 7;
const ALL: i32 = 0x7fffffff;
static SINK: Mutex<Option<Sink>> = Mutex::new(None);

#[derive(Clone, Default, Serialize)]
pub struct Stats {
    written: u64,
    filtered: u64,
    suppressed: u64,
    bytes: usize,
    write_failed: bool,
}
struct Sink {
    file: File,
    started: Instant,
    stats: Stats,
}
impl Sink {
    fn write(&mut self, category: &str, message: &str, level: i32) {
        if category != "LogEOSP2P" {
            return;
        }
        // P2P may mention TURN credentials. Drop the whole line, not just a
        // guessed token format. Network addresses remain local diagnostic data.
        let lower = message.to_ascii_lowercase();
        if ["credential", "token", "password", "secret", "authorization"]
            .iter()
            .any(|word| lower.contains(word))
        {
            self.stats.filtered += 1;
            return;
        }
        if message.len() > MAX_LINE || self.stats.write_failed {
            self.stats.suppressed += 1;
            return;
        }
        let mut line = json!({"utc_ms":super::timing::utc_ms(),"elapsed_us":self.started.elapsed().as_micros() as u64,"category":category,"level":level,"message":message}).to_string();
        line.push('\n');
        if self.stats.bytes + line.len() > MAX_BYTES {
            self.stats.suppressed += 1;
            return;
        }
        if self.file.write_all(line.as_bytes()).is_err() {
            self.stats.write_failed = true;
        } else {
            self.stats.written += 1;
            self.stats.bytes += line.len();
        }
    }
}
unsafe extern "C" fn callback(info: *const LogMessage) {
    if info.is_null() {
        return;
    }
    // EOS owns the strings for this callback only. Its logging threads are
    // serialized at the sink; no SDK calls or report output happen under lock.
    let info = unsafe { &*info };
    if info.category.is_null() || info.message.is_null() {
        return;
    }
    let category = unsafe { CStr::from_ptr(info.category) }.to_string_lossy();
    if category != "LogEOSP2P" {
        return;
    }
    let message = unsafe { CStr::from_ptr(info.message) }.to_string_lossy();
    if let Ok(mut guard) = SINK.lock()
        && let Some(sink) = guard.as_mut()
    {
        sink.write(&category, &message, info.level);
    }
}
pub struct Log {
    set_callback: SetCallback,
}
impl Log {
    /// The owner must drop this before unloading the SDK or shutting it down.
    pub unsafe fn start(library: &Library, file: File) -> Result<Self> {
        let set_callback: SetCallback = unsafe { *library.get(b"EOS_Logging_SetCallback\0")? };
        let set_level: SetLevel = unsafe { *library.get(b"EOS_Logging_SetLogLevel\0")? };
        *SINK.lock().unwrap() = Some(Sink {
            file,
            started: Instant::now(),
            stats: Stats::default(),
        });
        let log = Self { set_callback };
        ensure!(
            unsafe { set_level(ALL, 0) } == 0,
            "Disable non-P2P SDK logging failed"
        );
        ensure!(
            unsafe { set_level(P2P, 600) } == 0,
            "Enable verbose P2P SDK logging failed"
        );
        ensure!(
            unsafe { set_callback(Some(callback)) } == 0,
            "Set P2P SDK log callback failed"
        );
        Ok(log)
    }
    pub fn stats(&self) -> Stats {
        SINK.lock()
            .unwrap()
            .as_ref()
            .map(|s| s.stats.clone())
            .unwrap_or_default()
    }
}
impl Drop for Log {
    fn drop(&mut self) {
        unsafe { (self.set_callback)(None) };
        if let Ok(mut sink) = SINK.lock() {
            *sink = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn logging_abi_matches_pc_sdk_on_64_bit_targets() {
        assert_eq!(std::mem::size_of::<LogMessage>(), 24);
        assert_eq!(std::mem::offset_of!(LogMessage, message), 8);
        assert_eq!(std::mem::offset_of!(LogMessage, level), 16);
    }
    #[test]
    fn only_bounded_noncredential_p2p_lines_are_retained() {
        let path = std::env::temp_dir().join(format!("rr-p2p-log-{}", crate::profiles::new_id()));
        let file = File::create_new(&path).unwrap();
        let mut sink = Sink {
            file,
            started: Instant::now(),
            stats: Stats::default(),
        };
        sink.write("LogEOSAuth", "not retained", 400);
        sink.write("LogEOSP2P", "TURN Credentials=private", 500);
        sink.write("LogEOSP2P", "Connection established", 400);
        sink.write("LogEOSP2P", &"x".repeat(MAX_LINE + 1), 600);
        assert_eq!(
            (
                sink.stats.written,
                sink.stats.filtered,
                sink.stats.suppressed
            ),
            (1, 1, 1)
        );
        sink.stats.bytes = MAX_BYTES;
        sink.write("LogEOSP2P", "over budget", 400);
        assert_eq!(sink.stats.suppressed, 2);
        drop(sink);
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("Connection established"));
        assert!(!text.contains("private") && !text.contains("not retained"));
        std::fs::remove_file(path).unwrap();
    }
}
