//! Atomic file publication with Android no-link creation and bounded Windows retries.
use anyhow::{Context, Result, bail, ensure};
use std::{
    io::Write,
    path::{Path, PathBuf},
};

/// Publish only complete, validated output, retaining an existing file on failure.
///
/// `expected` holds the destination bytes captured when the user chose the
/// path (`None` for a new file). A concurrent modification fails before
/// publication, retaining both files. New files are never overwritten.
pub fn publish_checked(
    path: &Path,
    bytes: &[u8],
    expected: Option<&[u8]>,
    limit: usize,
    kind: &str,
) -> Result<()> {
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let stage: PathBuf = parent.join(format!(".rr-{kind}-{}.tmp", crate::profiles::new_id()));
    let result = (|| -> Result<()> {
        let mut file = std::fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(&stage)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        drop(file);
        match (crate::assets::records::read_bounded(path, limit), expected) {
            (Ok(current), Some(original)) => ensure!(
                current == original,
                "Destination changed since it was selected; choose Save As again"
            ),
            (Err(_), None) if !path.try_exists()? => {}
            _ => bail!("Destination changed or cannot be verified; existing file was not replaced"),
        }
        if expected.is_some() {
            replace(&stage, path)?;
        } else {
            create(&stage, path).context("Could not publish the new file without overwriting")?;
            // Hard-link publication leaves the stage behind; rename does not,
            // so a missing stage is expected.
            let _ = std::fs::remove_file(&stage);
        }
        Ok(())
    })();
    if result.is_err() {
        // Best-effort cleanup; the publication error is returned.
        let _ = std::fs::remove_file(&stage);
    }
    result
}

/// Publish a staged file atomically without replacing an existing destination.
/// On success the source may have moved; callers can remove a leftover stage.
/// Android forbids hard links, including inside the app's private directory.
pub fn create(source: &std::path::Path, destination: &std::path::Path) -> std::io::Result<()> {
    #[cfg(target_os = "android")]
    return create_without_links(source, destination);
    #[cfg(not(target_os = "android"))]
    retry(|| std::fs::hard_link(source, destination))
}

// Compile the Android implementation into Linux tests so CI can exercise the
// actual syscall, including no-overwrite behavior, without an Android device.
#[cfg(any(target_os = "android", all(test, target_os = "linux")))]
fn create_without_links(
    source: &std::path::Path,
    destination: &std::path::Path,
) -> std::io::Result<()> {
    use std::{ffi::CString, os::unix::ffi::OsStrExt};
    let source = CString::new(source.as_os_str().as_bytes())?;
    let destination = CString::new(destination.as_os_str().as_bytes())?;
    // SAFETY: both paths are live NUL-terminated strings. RENAME_NOREPLACE
    // preserves publication's no-overwrite guarantee without forbidden links.
    // Use the syscall so this also works below bionic's renameat2 API level.
    let result = unsafe {
        libc::syscall(
            libc::SYS_renameat2,
            libc::AT_FDCWD,
            source.as_ptr(),
            libc::AT_FDCWD,
            destination.as_ptr(),
            libc::RENAME_NOREPLACE,
        )
    };
    if result == 0 {
        Ok(())
    } else {
        Err(std::io::Error::last_os_error())
    }
}

/// Write a new file atomically through a stage beside it: readers see all of
/// it or nothing, and an existing destination is never replaced.
pub fn write_new(destination: &std::path::Path, bytes: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    let stage = destination.with_file_name(format!(
        ".{}.{}.tmp",
        destination
            .file_name()
            .unwrap_or_default()
            .to_string_lossy(),
        std::process::id()
    ));
    let result = (|| {
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&stage)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        drop(file);
        create(&stage, destination)
    })();
    // Publication moved or linked the stage; drop any leftover.
    let _ = std::fs::remove_file(&stage);
    result
}

/// Replace a staged file without deleting the destination, using the shared retry policy.
pub fn replace(source: &std::path::Path, destination: &std::path::Path) -> std::io::Result<()> {
    retry(|| std::fs::rename(source, destination))
}

/// Retry transient Windows sharing/access errors; all other errors return immediately.
pub fn retry(mut operation: impl FnMut() -> std::io::Result<()>) -> std::io::Result<()> {
    #[cfg(windows)]
    {
        let started = std::time::Instant::now();
        retry_with_clock(&mut operation, std::thread::sleep, || started.elapsed())
    }
    #[cfg(not(windows))]
    operation()
}

#[cfg(any(windows, test))]
pub(crate) fn retry_with_clock(
    mut operation: impl FnMut() -> std::io::Result<()>,
    mut sleep: impl FnMut(std::time::Duration),
    mut elapsed: impl FnMut() -> std::time::Duration,
) -> std::io::Result<()> {
    use std::time::Duration;
    let timeout = Duration::from_secs(5);
    let mut delay = Duration::from_millis(10);
    loop {
        match operation() {
            Ok(()) => return Ok(()),
            Err(error) => {
                let remaining = timeout.saturating_sub(elapsed());
                if !matches!(error.raw_os_error(), Some(5 | 32)) || remaining.is_zero() {
                    return Err(error);
                }
                sleep(delay.min(remaining));
                delay = (delay * 2).min(Duration::from_millis(100));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::retry_with_clock;
    use std::{cell::Cell, io, time::Duration};

    #[test]
    fn create_publishes_complete_bytes_and_never_replaces_existing_files() {
        check_create_contract(super::create);
    }

    #[test]
    #[cfg(target_os = "linux")]
    fn android_rename_publication_never_needs_hard_links() {
        check_create_contract(super::create_without_links);
    }

    fn check_create_contract(create: fn(&std::path::Path, &std::path::Path) -> io::Result<()>) {
        let directory = std::env::temp_dir().join(crate::profiles::new_id());
        std::fs::create_dir(&directory).unwrap();
        let staged = directory.join("staged");
        let destination = directory.join("settings.json");
        std::fs::write(&staged, b"complete first settings").unwrap();
        create(&staged, &destination).unwrap();
        assert_eq!(
            std::fs::read(&destination).unwrap(),
            b"complete first settings"
        );
        if staged.exists() {
            std::fs::remove_file(&staged).unwrap();
        }
        std::fs::write(&staged, b"replacement must not publish").unwrap();
        assert_eq!(
            create(&staged, &destination).unwrap_err().kind(),
            io::ErrorKind::AlreadyExists
        );
        assert_eq!(
            std::fs::read(&destination).unwrap(),
            b"complete first settings"
        );
        assert_eq!(
            std::fs::read(&staged).unwrap(),
            b"replacement must not publish"
        );
        std::fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn replacement_retries_transient_windows_errors_without_waiting_on_success() {
        let clock = Cell::new(Duration::ZERO);
        let mut attempts = 0;
        let mut delays = Vec::new();
        retry_with_clock(
            || {
                attempts += 1;
                match attempts {
                    1 => Err(io::Error::from_raw_os_error(5)),
                    2 => Err(io::Error::from_raw_os_error(32)),
                    _ => Ok(()),
                }
            },
            |delay| {
                delays.push(delay);
                clock.set(clock.get() + delay);
            },
            || clock.get(),
        )
        .unwrap();
        assert_eq!(attempts, 3);
        assert_eq!(
            delays,
            [Duration::from_millis(10), Duration::from_millis(20)]
        );
        retry_with_clock(
            || Ok(()),
            |_| panic!("Successful save must not sleep"),
            || Duration::ZERO,
        )
        .unwrap();
    }

    #[test]
    fn replacement_limits_persistent_locks_and_does_not_retry_other_errors() {
        let clock = Cell::new(Duration::ZERO);
        let mut delays = Vec::new();
        let error = retry_with_clock(
            || Err(io::Error::from_raw_os_error(32)),
            |delay| {
                delays.push(delay);
                clock.set(clock.get() + delay);
            },
            || clock.get(),
        )
        .unwrap_err();
        assert_eq!(error.raw_os_error(), Some(32));
        assert_eq!(clock.get(), Duration::from_secs(5));
        assert!(
            delays
                .iter()
                .all(|delay| *delay <= Duration::from_millis(100))
        );
        assert_eq!(&delays[..4], &[10, 20, 40, 80].map(Duration::from_millis));
        for code in [2, 3, 19, 112] {
            let error = retry_with_clock(
                || Err(io::Error::from_raw_os_error(code)),
                |_| panic!("Non-transient error must not sleep"),
                || Duration::ZERO,
            )
            .unwrap_err();
            assert_eq!(error.raw_os_error(), Some(code));
        }
    }
}
