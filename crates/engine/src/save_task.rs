//! Background file writes and the shared delay for edits that repeat.
use anyhow::{Context, Result, anyhow};
use std::{thread::JoinHandle, time::Duration};

pub const SAVE_DELAY: Duration = Duration::from_millis(500);

pub struct SaveTask<T>(Option<JoinHandle<Result<T>>>);

impl<T: Send + 'static> SaveTask<T> {
    pub fn start(write: impl FnOnce() -> Result<T> + Send + 'static) -> Result<Self> {
        let handle = std::thread::Builder::new()
            .name("menu-save".into())
            .spawn(write)
            .context("Start save worker")?;
        Ok(Self(Some(handle)))
    }

    pub fn poll(&mut self) -> Option<Result<T>> {
        self.0.as_ref()?.is_finished().then(|| self.finish())
    }

    pub fn finish(&mut self) -> Result<T> {
        self.0
            .take()
            .context("Save already finished")?
            .join()
            .unwrap_or_else(|_| Err(anyhow!("Save worker panicked")))
    }
}

impl<T> Drop for SaveTask<T> {
    fn drop(&mut self) {
        if let Some(handle) = self.0.take() {
            let _ = handle.join();
        }
    }
}
