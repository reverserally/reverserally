//! Optional process-wide console capture, installed before the game starts.
use anyhow::{Context, Result};
use filedescriptor::{FileDescriptor, StdioDescriptor};
use std::{fs::File, io::Write, path::Path};

/// Keep failures that occur before settings can enable console capture.
/// Appending preserves the previous run's diagnostics.
pub fn append_startup_error(
    directory: &Path,
    version: &str,
    message: &str,
) -> Result<std::path::PathBuf> {
    std::fs::create_dir_all(directory)
        .with_context(|| format!("Create diagnostic log folder {}", directory.display()))?;
    let path = directory.join("rr.log");
    let mut file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
        .with_context(|| format!("Append startup error to {}", path.display()))?;
    writeln!(file, "\nReverseRally {version} startup failed\n{message}")?;
    file.flush()?;
    Ok(path)
}

struct Redirect {
    original: FileDescriptor,
    stream: StdioDescriptor,
}

impl Redirect {
    fn new(file: &File, stream: StdioDescriptor) -> Result<Self> {
        Ok(Self {
            original: FileDescriptor::redirect_stdio(file, stream)?,
            stream,
        })
    }
}

impl Drop for Redirect {
    fn drop(&mut self) {
        let _ = FileDescriptor::redirect_stdio(&self.original, self.stream);
    }
}

/// Retain until shutdown, including fatal-error reporting and SDK teardown.
pub struct LogCapture {
    _stdout: Redirect,
    _stderr: Redirect,
}

impl LogCapture {
    pub fn start(directory: &Path, version: &str) -> Result<Self> {
        std::fs::create_dir_all(directory)
            .with_context(|| format!("Create diagnostic log folder {}", directory.display()))?;
        let path = directory.join("rr.log");
        let mut file = File::create(&path)
            .with_context(|| format!("Create diagnostic log {}", path.display()))?;
        writeln!(file, "ReverseRally {version}")?;
        writeln!(
            file,
            "Started at Unix seconds: {}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)?
                .as_secs()
        )?;
        writeln!(
            file,
            "Platform: {} / {}",
            std::env::consts::OS,
            std::env::consts::ARCH
        )?;
        writeln!(file, "Data folder: {}", directory.display())?;
        std::io::stdout().flush()?;
        std::io::stderr().flush()?;
        let stdout =
            Redirect::new(&file, StdioDescriptor::Stdout).context("Redirect stdout to rr.log")?;
        let stderr =
            Redirect::new(&file, StdioDescriptor::Stderr).context("Redirect stderr to rr.log")?;
        Ok(Self {
            _stdout: stdout,
            _stderr: stderr,
        })
    }
}

impl Drop for LogCapture {
    fn drop(&mut self) {
        let _ = std::io::stdout().flush();
        let _ = std::io::stderr().flush();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Run capture in its own process so concurrent tests keep their console handles.
    #[test]
    fn capture_child() {
        let Some(directory) = std::env::var_os("REVERSERALLY_LOG_TEST_DIRECTORY") else {
            return;
        };
        let capture = LogCapture::start(Path::new(&directory), "test-build").unwrap();
        println!("stdout capture marker");
        eprintln!("stderr capture marker");
        let _ = std::panic::catch_unwind(|| panic!("panic capture marker"));
        drop(capture);
        println!("restored stdout marker");
        eprintln!("restored stderr marker");
    }

    #[test]
    fn capture_includes_output_and_panics_and_restores_streams() {
        let directory = std::env::temp_dir().join(crate::profiles::new_id());
        let output = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "logging::tests::capture_child", "--nocapture"])
            .env("REVERSERALLY_LOG_TEST_DIRECTORY", &directory)
            .env_remove("RUST_LOG")
            .output()
            .unwrap();
        assert!(output.status.success(), "{output:?}");
        let text = std::fs::read_to_string(directory.join("rr.log")).unwrap();
        for marker in [
            "ReverseRally test-build",
            "stdout capture marker",
            "stderr capture marker",
            "panic capture marker",
        ] {
            assert!(text.contains(marker), "Missing {marker}: {text}");
            assert!(!String::from_utf8_lossy(&output.stdout).contains(marker));
            assert!(!String::from_utf8_lossy(&output.stderr).contains(marker));
        }
        assert!(!text.contains("restored stdout marker"));
        assert!(!text.contains("restored stderr marker"));
        assert!(String::from_utf8_lossy(&output.stdout).contains("restored stdout marker"));
        assert!(String::from_utf8_lossy(&output.stderr).contains("restored stderr marker"));
        std::fs::remove_dir_all(directory).unwrap();
    }
}
