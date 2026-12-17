//! Process lifetime of the initialized SDK, independent of lobby/platform lifetime.
use anyhow::{Result, ensure};
use std::{
    path::{Path, PathBuf},
    sync::Arc,
    thread::{self, ThreadId},
};

pub(super) struct Runtime<T> {
    loaded: Option<(PathBuf, ThreadId, Arc<T>)>,
    closed: bool,
}
impl<T> Runtime<T> {
    pub const fn new() -> Self {
        Self {
            loaded: None,
            closed: false,
        }
    }

    pub fn acquire(
        &mut self,
        library: &Path,
        initialize: impl FnOnce() -> Result<T>,
    ) -> Result<Arc<T>> {
        ensure!(
            !self.closed,
            "EOS runtime has shut down; restart the application"
        );
        if let Some((path, owner, api)) = &self.loaded {
            ensure!(
                path == library,
                "Cannot change the EOS SDK library within one process"
            );
            ensure!(
                *owner == thread::current().id(),
                "EOS must stay on its initializing thread"
            );
            return Ok(api.clone());
        }
        let api = Arc::new(initialize()?);
        self.loaded = Some((library.into(), thread::current().id(), api.clone()));
        Ok(api)
    }

    pub fn shutdown(&mut self, shutdown: impl FnOnce(&T) -> Result<()>) -> Result<()> {
        if let Some((_, owner, api)) = &self.loaded {
            ensure!(
                *owner == thread::current().id(),
                "EOS shutdown must run on its initializing thread"
            );
            ensure!(
                Arc::strong_count(api) == 1,
                "EOS platforms must be released before shutdown"
            );
        }
        self.closed = true;
        if let Some((_, _, api)) = self.loaded.take() {
            shutdown(&api)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    #[test]
    fn leaving_and_reopening_sessions_initializes_once_and_shuts_down_only_at_exit() {
        let initialized = Cell::new(0);
        let shutdowns = Cell::new(0);
        let mut runtime = Runtime::new();
        for _ in 0..3 {
            let session = runtime
                .acquire(Path::new("sdk"), || {
                    initialized.set(initialized.get() + 1);
                    Ok(())
                })
                .unwrap();
            assert!(
                runtime
                    .shutdown(|_| panic!("live platform must block shutdown"))
                    .is_err()
            );
            drop(session);
            assert_eq!(shutdowns.get(), 0);
        }
        assert_eq!(initialized.get(), 1);
        runtime
            .shutdown(|_| {
                shutdowns.set(shutdowns.get() + 1);
                Ok(())
            })
            .unwrap();
        runtime.shutdown(|_| panic!("duplicate shutdown")).unwrap();
        assert_eq!(shutdowns.get(), 1);
        assert!(
            runtime
                .acquire(Path::new("sdk"), || panic!("reinitialize after shutdown"))
                .is_err()
        );
    }

    #[test]
    fn failed_platform_setup_does_not_unload_sdk_or_allow_library_switching() {
        let mut runtime = Runtime::new();
        let session = runtime.acquire(Path::new("sdk"), || Ok(7)).unwrap();
        // Client initialization may fail after SDK initialization. Its platform
        // lease drops, but another attempt must reuse the initialized library.
        drop(session);
        assert!(
            runtime
                .acquire(Path::new("other"), || panic!("load second SDK"))
                .is_err()
        );
        let session = runtime
            .acquire(Path::new("sdk"), || panic!("duplicate initialize"))
            .unwrap();
        assert_eq!(*session, 7);
        drop(session);
        runtime.shutdown(|_| Ok(())).unwrap();
    }

    #[test]
    fn failed_initialization_can_retry_and_unused_runtime_needs_no_shutdown() {
        let mut runtime = Runtime::<()>::new();
        assert!(
            runtime
                .acquire(Path::new("sdk"), || anyhow::bail!("initialization failed"))
                .is_err()
        );
        drop(runtime.acquire(Path::new("sdk"), || Ok(())).unwrap());
        runtime.shutdown(|_| Ok(())).unwrap();
        Runtime::<()>::new()
            .shutdown(|_| panic!("SDK was never initialized"))
            .unwrap();
    }
}
