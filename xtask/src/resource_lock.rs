//! Coordinate build/test workloads across worktrees, including nested runner fixtures.
//! Builds share the lock and run in separate build slots; verification is exclusive.
use super::build_slots;
use anyhow::{Context, Result};
use std::{env, fs, path::Path, process::Command};

const OWNER: &str = "REVERSERALLY_RESOURCE_LOCK";
const BUILD_DIR: &str = "CARGO_BUILD_BUILD_DIR";
const WRAPPER: &str = "RUSTC_WORKSPACE_WRAPPER";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Access {
    /// Compilation only; other builds may run in other slots.
    Shared,
    /// Verification; waits for every other build and verification.
    Exclusive,
}

pub(super) struct Guard {
    _file: Option<fs::File>,
    path: std::path::PathBuf,
    slot: Option<build_slots::Slot>,
    wrapper: Option<std::path::PathBuf>,
}

impl Guard {
    pub(super) fn acquire(root: &Path, access: Access) -> Result<Self> {
        let path = env::temp_dir().join("reverserally-build-verification.lock");
        let mut guard = Self::at(&path, env::var_os(OWNER).as_deref(), access)?;
        // Always this checkout's wrapper: nested fixtures share their parent's
        // build dir and must not inherit its artifact hashes.
        guard.wrapper = Some(super::workspace_wrapper(root));
        // Nested workloads inherit the parent's slot; an explicit build dir opts out.
        if guard._file.is_some() && env::var_os(BUILD_DIR).is_none_or(|value| value.is_empty()) {
            guard.slot = Some(build_slots::acquire(root)?);
        }
        Ok(guard)
    }

    fn at(path: &Path, inherited: Option<&std::ffi::OsStr>, access: Access) -> Result<Self> {
        if inherited == Some(path.as_os_str()) {
            return Ok(Self {
                _file: None,
                path: path.into(),
                slot: None,
                wrapper: None,
            });
        }
        let file = fs::OpenOptions::new()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(path)
            .with_context(|| format!("Open resource lock {}", path.display()))?;
        let attempt = match access {
            Access::Shared => file.try_lock_shared(),
            Access::Exclusive => file.try_lock(),
        };
        if let Err(error) = attempt {
            match error {
                fs::TryLockError::WouldBlock => {
                    eprintln!(
                        "Waiting for {}: {}",
                        match access {
                            Access::Shared => "a running ReverseRally verification",
                            Access::Exclusive => "other ReverseRally builds/verification",
                        },
                        path.display()
                    );
                    match access {
                        Access::Shared => file.lock_shared(),
                        Access::Exclusive => file.lock(),
                    }
                    .context("Wait for build/verification resource lock")?;
                }
                fs::TryLockError::Error(error) => return Err(error.into()),
            }
        }
        Ok(Self {
            _file: Some(file),
            path: path.into(),
            slot: None,
            wrapper: None,
        })
    }

    /// The build slot this workload owns; `None` when inherited or explicitly configured.
    pub(super) fn build_directory(&self) -> Option<&Path> {
        self.slot.as_ref().map(build_slots::Slot::directory)
    }

    // Only descendants of the owning workload inherit this marker. They must
    // finish before their parent returns; nested Cargo/runner fixtures otherwise deadlock.
    pub(super) fn configure<'a>(&self, command: &'a mut Command) -> &'a mut Command {
        command.env(OWNER, &self.path);
        if let Some(wrapper) = &self.wrapper {
            command.env(WRAPPER, wrapper);
        }
        if let Some(slot) = &self.slot {
            command.env(BUILD_DIR, slot.directory());
        }
        command
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        io::{BufRead, BufReader, Write},
        process::{Child, Stdio},
    };

    #[test]
    fn resource_lock_child() {
        let Some(path) = env::var_os("REVERSERALLY_LOCK_TEST_CHILD") else {
            return;
        };
        let access = match env::var("REVERSERALLY_LOCK_TEST_ACCESS").as_deref() {
            Ok("shared") => Access::Shared,
            _ => Access::Exclusive,
        };
        let _guard = Guard::at(Path::new(&path), None, access).unwrap();
        println!("locked");
        std::io::stdout().flush().unwrap();
        let mut line = String::new();
        std::io::stdin().read_line(&mut line).unwrap();
    }

    fn holder(path: &Path, access: &str) -> Child {
        let mut child = Command::new(env::current_exe().unwrap())
            .args([
                "--exact",
                "resource_lock::tests::resource_lock_child",
                "--nocapture",
            ])
            .env("REVERSERALLY_LOCK_TEST_CHILD", path)
            .env("REVERSERALLY_LOCK_TEST_ACCESS", access)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let mut output = BufReader::new(child.stdout.take().unwrap());
        let mut line = String::new();
        loop {
            line.clear();
            assert!(
                output.read_line(&mut line).unwrap() > 0,
                "Lock child exited before readiness"
            );
            if line.trim() == "locked" {
                break;
            }
        }
        child
    }

    fn probe(path: &Path) -> fs::File {
        fs::OpenOptions::new()
            .read(true)
            .write(true)
            .open(path)
            .unwrap()
    }

    #[test]
    fn independent_processes_exclude_each_other_and_exit_releases_the_lock() {
        let path = env::temp_dir().join(format!("rr-lock-test-{}", std::process::id()));
        let mut child = holder(&path, "exclusive");
        let probe = probe(&path);
        assert!(matches!(
            probe.try_lock_shared(),
            Err(fs::TryLockError::WouldBlock)
        ));
        // A nested runner participates in its parent's workload without reacquiring.
        let nested = Guard::at(&path, Some(path.as_os_str()), Access::Exclusive).unwrap();
        drop(nested);
        assert!(matches!(
            probe.try_lock(),
            Err(fs::TryLockError::WouldBlock)
        ));
        child.kill().unwrap();
        child.wait().unwrap();
        probe.try_lock().unwrap();
        drop(probe);
        fs::remove_file(path).unwrap();
    }

    #[test]
    fn builds_share_the_lock_but_exclude_verification() {
        let path = env::temp_dir().join(format!("rr-shared-lock-test-{}", std::process::id()));
        let mut first = holder(&path, "shared");
        let mut second = holder(&path, "shared");
        let probe = probe(&path);
        assert!(matches!(
            probe.try_lock(),
            Err(fs::TryLockError::WouldBlock)
        ));
        first.kill().unwrap();
        first.wait().unwrap();
        assert!(matches!(
            probe.try_lock(),
            Err(fs::TryLockError::WouldBlock)
        ));
        second.kill().unwrap();
        second.wait().unwrap();
        probe.try_lock().unwrap();
        drop(probe);
        fs::remove_file(path).unwrap();
    }
}
