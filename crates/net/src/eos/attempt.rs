//! Retained connection evidence exists before game admission, including open failures.
use crate::eos_sdk::Diagnostics;
use anyhow::{Context, Result};
use serde_json::json;
use std::{
    fs::{self, File, OpenOptions},
    io::Write,
    path::{Path, PathBuf},
    time::{Instant, SystemTime, UNIX_EPOCH},
};

pub(super) struct Attempt {
    directory: PathBuf,
    host: bool,
    started: Instant,
    utc_anchor_ms: u64,
    pub outcome: &'static str,
    pub diagnostics: Option<Diagnostics>,
}
fn utc_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}
fn new_file(path: &Path) -> std::io::Result<File> {
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    options.open(path)
}
impl Attempt {
    pub fn enable_p2p_log(&self, client: &mut crate::eos_sdk::Client, enabled: bool) -> Result<()> {
        if enabled {
            let path = self.directory.join("p2p.jsonl");
            client.retain_p2p_log(new_file(&path).context("Create private EOS P2P log")?)?;
            eprintln!("Detailed EOS P2P log: {}", path.display());
        }
        Ok(())
    }
    pub fn create(root: &Path, host: bool) -> Result<(Self, File)> {
        fs::create_dir_all(root)?;
        let directory = root.join(format!(
            "eos-{}-{}",
            if host { "host" } else { "client" },
            crate::profiles::new_id()
        ));
        fs::create_dir(&directory)?;
        let attempt = Self {
            directory,
            host,
            started: Instant::now(),
            utc_anchor_ms: utc_ms(),
            outcome: "open_failed",
            diagnostics: None,
        };
        let mut events = new_file(&attempt.directory.join("connection.jsonl"))?;
        writeln!(
            events,
            "{}",
            json!({"kind":"attempt_start","host":host,"utc_anchor_ms":attempt.utc_anchor_ms})
        )?;
        eprintln!(
            "EOS connection diagnostics: {}",
            attempt.directory.display()
        );
        Ok((attempt, events))
    }
    fn finish(&self) -> Result<()> {
        let report = json!({
            "schema":1, "host":self.host, "outcome":self.outcome,
            "attempt_utc_anchor_ms":self.utc_anchor_ms,
            "report_finalized_utc_ms":utc_ms(),
            "attempt_duration_ms":self.started.elapsed().as_millis() as u64,
            "eos":self.diagnostics,
        });
        let mut file = new_file(&self.directory.join("report.json"))
            .context("Create EOS connection report")?;
        file.write_all(&serde_json::to_vec_pretty(&report)?)?;
        Ok(())
    }
}
impl Drop for Attempt {
    fn drop(&mut self) {
        if let Err(error) = self.finish() {
            eprintln!("Cannot retain EOS connection report: {error}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn multiplayer_report_survives_eos_before_or_after_race_trace() {
        use crate::lan::report::Directory;
        let root =
            std::env::temp_dir().join(format!("mp-eos-report-{}", crate::profiles::new_id()));
        for host in [false, true] {
            for explicit in [false, true] {
                let requested = root.join(format!("explicit-{host}"));
                let report =
                    Directory::create(explicit.then_some(requested.as_path()), &root, host)
                        .unwrap();
                let mut trace = host.then(|| report.create_trace().unwrap());
                let (attempt, events) = Attempt::create(report.path(), host).unwrap();
                let diagnostics = attempt.directory.clone();
                // Joining opens EOS before admission creates the race trace; hosting
                // creates the trace first. Both share the reserved directory.
                let trace = trace.get_or_insert_with(|| report.create_trace().unwrap());
                writeln!(trace, "race evidence").unwrap();
                drop(events);
                drop(attempt);
                assert_eq!(
                    fs::read_to_string(report.path().join("trace.jsonl")).unwrap(),
                    "race evidence\n"
                );
                assert!(diagnostics.join("connection.jsonl").is_file());
                let retained = fs::read(diagnostics.join("report.json")).unwrap();
                assert!(Directory::create(Some(report.path()), &root, host).is_err());
                assert_eq!(fs::read(diagnostics.join("report.json")).unwrap(), retained);
            }
        }
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn early_open_failure_and_post_callback_failure_both_retain_reports() {
        let root = std::env::temp_dir().join(format!("eos-attempt-{}", crate::profiles::new_id()));
        let (early, events) = Attempt::create(&root, false).unwrap();
        let directory = early.directory.clone();
        drop(events);
        drop(early);
        let report: serde_json::Value =
            serde_json::from_slice(&fs::read(directory.join("report.json")).unwrap()).unwrap();
        assert_eq!(report["outcome"], "open_failed");
        assert_eq!(report["host"], false);
        assert!(report["eos"].is_null());
        assert!(directory.join("connection.jsonl").exists());
        let (mut failed, events) = Attempt::create(&root, true).unwrap();
        let directory = failed.directory.clone();
        failed.outcome = "failed";
        failed.diagnostics = Some(Diagnostics {
            requests: 1,
            close_reason: Some("TimedOut"),
            ..Default::default()
        });
        drop(failed);
        let report: serde_json::Value =
            serde_json::from_slice(&fs::read(directory.join("report.json")).unwrap()).unwrap();
        assert_eq!(report["eos"]["requests"], 1);
        assert_eq!(report["eos"]["close_reason"], "TimedOut");
        drop(events);
        fs::remove_dir_all(root).unwrap();
    }
}
