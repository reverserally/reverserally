//! One reserved directory shared by connection diagnostics and race reports.
use anyhow::{Context, Result};
use serde_json::Value;
use std::{
    fs::{self, File},
    io::{BufWriter, Write},
    path::{Path, PathBuf},
};

const TRACE_BYTES: u64 = 500_000_000;

pub struct Directory {
    path: PathBuf,
    budget: Option<u64>,
}

impl Directory {
    /// Reserve a fresh endpoint directory before opening its connection.
    pub fn create(requested: Option<&Path>, data: &Path, host: bool) -> Result<Self> {
        let path = requested.map(Path::to_path_buf).unwrap_or_else(|| {
            data.join("lan").join(format!(
                "{}-{}",
                if host { "host" } else { "client" },
                crate::profiles::new_id()
            ))
        });
        fs::create_dir_all(
            path.parent()
                .context("Multiplayer report needs a parent directory")?,
        )?;
        fs::create_dir(&path).with_context(|| {
            format!(
                "Multiplayer report directory must be new: {}",
                path.display()
            )
        })?;
        Ok(Self {
            path,
            budget: requested.is_none().then_some(TRACE_BYTES),
        })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Admission may reach this point after EOS has already written diagnostics.
    pub(crate) fn create_trace(&self) -> Result<File> {
        File::create_new(self.path.join("trace.jsonl")).context("Create multiplayer race trace")
    }

    pub fn start(self) -> Result<Trace> {
        Ok(Trace {
            writer: BufWriter::new(self.create_trace()?),
            directory: self,
            line: Vec::new(),
            written: 0,
            truncated: false,
        })
    }
}

pub struct Trace {
    directory: Directory,
    writer: BufWriter<File>,
    line: Vec<u8>,
    written: u64,
    truncated: bool,
}

impl Trace {
    pub fn report_path(&self) -> PathBuf {
        self.directory.path.join("report.json")
    }

    pub fn event(&mut self, value: &Value) -> Result<()> {
        if self.truncated {
            return Ok(());
        }
        // Keep complete JSON lines even if a single race consumes the whole budget.
        self.line.clear();
        serde_json::to_writer(&mut self.line, value)?;
        self.line.push(b'\n');
        let next = self.written + self.line.len() as u64;
        if self.directory.budget.is_some_and(|budget| next > budget) {
            self.truncated = true;
            return Ok(());
        }
        self.writer.write_all(&self.line)?;
        self.written = next;
        Ok(())
    }

    pub fn write_report(&mut self, report: &mut Value, final_report: bool) -> Result<()> {
        // A failure can publish an interim report while this trace is still open.
        let budget = self.directory.budget.filter(|_| final_report);
        report["trace_managed"] = budget.is_some().into();
        report["trace_truncated"] = self.truncated.into();
        let path = self.report_path();
        finish(&mut self.writer, &path, report)?;
        if let Some(budget) = budget
            && let Err(error) = prune(self.directory.path.parent().unwrap(), budget)
        {
            eprintln!("Cannot trim multiplayer traces: {error:#}");
        }
        Ok(())
    }
}

// Only direct, game-generated race directories. Never descend into links, EOS
// diagnostics, lobby data or arbitrary directories under the same data root.
fn race_directory(name: &str) -> bool {
    let mut parts = name.split('-');
    let hex = |part: &str| !part.is_empty() && part.bytes().all(|b| b.is_ascii_hexdigit());
    matches!(parts.next(), Some("host" | "client"))
        && parts.next().is_some_and(|s| s.len() == 32 && hex(s))
        && parts.next().is_some_and(|s| s.len() <= 8 && hex(s))
        && parts.next().is_some_and(|s| s.len() <= 16 && hex(s))
        && parts.next().is_none()
}

fn managed_report(path: &Path) -> bool {
    let Ok(bytes) = crate::assets::records::read_bounded(path, 1024 * 1024) else {
        return false;
    };
    let Ok(report) = serde_json::from_slice::<Value>(&bytes) else {
        return false;
    };
    // Existing automatic reports predate the flag. New explicit --mp-report
    // exports opt out even if given a generated-looking name.
    match report.get("trace_managed") {
        Some(value) => value == true,
        None => {
            report["schema"] == 4
                && report["host"].is_boolean()
                && report.get("trace_flush_error").is_some()
        }
    }
}

fn prune(root: &Path, budget: u64) -> Result<()> {
    if !root.symlink_metadata()?.is_dir() {
        return Ok(());
    }
    let mut traces = Vec::new();
    let mut total = 0u64;
    for entry in fs::read_dir(root)? {
        let entry = entry?;
        if !entry.file_name().to_str().is_some_and(race_directory) || !entry.file_type()?.is_dir() {
            continue;
        }
        let path = entry.path().join("trace.jsonl");
        let Ok(meta) = path.symlink_metadata() else {
            continue;
        };
        let report = entry.path().join("report.json");
        if meta.is_file() && report.symlink_metadata().is_ok_and(|m| m.is_file()) {
            total = total.saturating_add(meta.len());
            traces.push((meta.modified()?, path, report, meta.len()));
        }
    }
    if total <= budget {
        return Ok(());
    }
    // Only open summaries when there is actually space to reclaim.
    traces.retain(|(_, _, report, bytes)| {
        let managed = managed_report(report);
        if !managed {
            total -= bytes;
        }
        managed
    });
    traces.sort_unstable();
    for (_, path, _, bytes) in traces {
        if total <= budget {
            break;
        }
        // If a file is locked, retry next race instead of sacrificing newer evidence.
        if let Err(error) = fs::remove_file(&path)
            && error.kind() != std::io::ErrorKind::NotFound
        {
            return Err(error).with_context(|| format!("Remove {}", path.display()));
        }
        total -= bytes;
    }
    Ok(())
}

/// Preserve a trace-flush failure in the summary, then report any final write error.
fn finish(trace: &mut impl Write, path: &Path, report: &mut Value) -> Result<()> {
    let trace_error = trace.flush().err().map(|error| error.to_string());
    report["trace_flush_error"] = serde_json::json!(trace_error);
    fs::write(path, serde_json::to_vec_pretty(report)?)
        .with_context(|| format!("Write multiplayer report {}", path.display()))?;
    if let Some(error) = trace_error {
        anyhow::bail!("Flush multiplayer trace: {error}");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::time::{Duration, UNIX_EPOCH};

    #[test]
    fn closing_a_race_trims_old_host_and_guest_traces_only() -> Result<()> {
        let root = std::env::temp_dir().join(format!("mp-traces-{}", crate::profiles::new_id()));
        let lan = root.join("lan");
        let old = Directory::create(None, &root, true)?;
        let guest = Directory::create(None, &root, false)?;
        let diagnostic = old.path().join("eos-host-attempt");
        fs::create_dir(&diagnostic)?;
        fs::write(diagnostic.join("connection.jsonl"), b"diagnostics")?;
        // A previous release, then a smaller guest trace. Directory order and
        // the host/client prefix must not decide which race is discarded.
        for (dir, seconds, host) in [(&old, 1, true), (&guest, 2, false)] {
            let mut file = dir.create_trace()?;
            file.write_all(if host { b"12345\n" } else { b"1\n" })?;
            file.set_modified(UNIX_EPOCH + Duration::from_secs(seconds))?;
            fs::write(
                dir.path().join("report.json"),
                json!({"schema":4,"host":host,"trace_flush_error":null}).to_string(),
            )?;
        }
        let mut current = Directory::create(None, &root, true)?;
        current.budget = Some(4);
        let mut trace = current.start()?;
        trace.event(&json!(2))?;
        trace.write_report(&mut json!({}), true)?;
        assert!(!old.path().join("trace.jsonl").exists());
        assert!(old.path().join("report.json").is_file());
        assert_eq!(
            fs::read(diagnostic.join("connection.jsonl"))?,
            b"diagnostics"
        );
        assert_eq!(fs::read(guest.path().join("trace.jsonl"))?, b"1\n");
        assert_eq!(
            fs::read(trace.directory.path().join("trace.jsonl"))?,
            b"2\n"
        );
        drop(trace);
        prune(&lan, 0)?;
        assert!(!guest.path().join("trace.jsonl").exists());
        assert!(guest.path().join("report.json").is_file());
        fs::remove_dir_all(root)?;
        Ok(())
    }

    #[test]
    fn cleanup_preserves_exports_active_sessions_and_unrelated_files() -> Result<()> {
        let root = std::env::temp_dir().join(format!("mp-exports-{}", crate::profiles::new_id()));
        let lan = root.join("lan");
        let explicit = lan.join(format!("client-{}", crate::profiles::new_id()));
        let mut export = Directory::create(Some(&explicit), &root, false)?.start()?;
        assert!(export.directory.budget.is_none());
        export.event(&json!(0))?;
        export.write_report(&mut json!({}), true)?;
        drop(export);
        let mut live = Directory::create(None, &root, true)?.start()?;
        live.event(&json!(1))?;
        live.write_report(&mut json!({"error":"disconnected"}), false)?;
        let interrupted = Directory::create(None, &root, false)?;
        fs::write(interrupted.path().join("trace.jsonl"), b"partial")?;
        let other = lan.join("host-backup");
        fs::create_dir(&other)?;
        fs::write(other.join("trace.jsonl"), b"other")?;
        fs::write(other.join("report.json"), br#"{"trace_managed":true}"#)?;
        #[cfg(unix)]
        std::os::unix::fs::symlink(
            &other,
            lan.join(format!("host-{}", crate::profiles::new_id())),
        )?;
        prune(&lan, 0)?;
        assert_eq!(fs::read(explicit.join("trace.jsonl"))?, b"0\n");
        assert_eq!(fs::read(live.directory.path().join("trace.jsonl"))?, b"1\n");
        assert_eq!(
            fs::read(interrupted.path().join("trace.jsonl"))?,
            b"partial"
        );
        assert_eq!(fs::read(other.join("trace.jsonl"))?, b"other");
        drop(live);
        fs::remove_dir_all(root)?;
        Ok(())
    }

    #[test]
    fn oversized_race_stops_at_the_last_complete_event_and_reports_it() -> Result<()> {
        let root = std::env::temp_dir().join(format!("mp-long-{}", crate::profiles::new_id()));
        let mut dir = Directory::create(None, &root, true)?;
        assert_eq!(dir.budget, Some(500_000_000));
        dir.budget = Some(4);
        let mut trace = dir.start()?;
        for value in [1, 23, 4] {
            trace.event(&json!(value))?;
        }
        trace.write_report(&mut json!({}), true)?;
        let report: Value = serde_json::from_slice(&fs::read(trace.report_path())?)?;
        assert_eq!(report["trace_truncated"], true);
        assert_eq!(
            fs::read(trace.directory.path().join("trace.jsonl"))?,
            b"1\n"
        );
        drop(trace);
        fs::remove_dir_all(root)?;
        Ok(())
    }

    #[test]
    fn finalization_reports_trace_flush_and_summary_write_errors() {
        struct Broken;
        impl Write for Broken {
            fn write(&mut self, _: &[u8]) -> std::io::Result<usize> {
                unreachable!()
            }
            fn flush(&mut self) -> std::io::Result<()> {
                Err(std::io::Error::other("disk full"))
            }
        }
        let root =
            std::env::temp_dir().join(format!("mp-report-write-{}", crate::profiles::new_id()));
        fs::create_dir(&root).unwrap();
        let path = root.join("report.json");
        let mut report = serde_json::json!({"phase":"Results"});
        assert!(finish(&mut Broken, &path, &mut report).is_err());
        let saved: serde_json::Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        assert_eq!(saved["trace_flush_error"], "disk full");
        assert!(finish(&mut Vec::new(), &root, &mut report).is_err());
        finish(&mut Vec::new(), &path, &mut report).unwrap();
        assert!(report["trace_flush_error"].is_null());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn default_reports_are_unique_and_existing_reports_are_preserved() {
        let root = std::env::temp_dir().join(format!("mp-report-{}", crate::profiles::new_id()));
        let first = Directory::create(None, &root, false).unwrap();
        let second = Directory::create(None, &root, false).unwrap();
        let host = Directory::create(None, &root, true).unwrap();
        assert_ne!(first.path(), second.path());
        assert_ne!(first.path(), host.path());
        let trace = first.path().join("trace.jsonl");
        fs::write(&trace, b"existing evidence").unwrap();
        assert!(Directory::create(Some(first.path()), &root, false).is_err());
        assert!(first.create_trace().is_err());
        assert_eq!(fs::read(trace).unwrap(), b"existing evidence");
        fs::remove_dir_all(root).unwrap();
    }
}
