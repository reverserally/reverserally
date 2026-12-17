//! Atomic updates to the saved record trailer; authored course bytes stay intact.
use super::{
    sha256,
    track::{MAX_SIZE, Track},
};
use anyhow::{Result, ensure};
use std::{
    fs::{self, OpenOptions},
    io::{Read, Write},
    path::Path,
    sync::atomic::{AtomicU64, Ordering},
};
static NEXT: AtomicU64 = AtomicU64::new(0);
pub use super::files::read_bounded;
pub fn reset(path: &Path, expected_sha256: &str) -> Result<serde_json::Value> {
    let path = fs::canonicalize(path)?;
    let original = read_bounded(&path, MAX_SIZE)?;
    ensure!(
        sha256(&original) == expected_sha256,
        "Track changed since preview"
    );
    let track = Track::decode(&original)?;
    let updated = track.cleared_records()?;
    replace(&path, &original, &updated)?;
    Ok(
        serde_json::json!({"records":Track::decode(&updated)?.records(),"source_sha256":sha256(&updated)}),
    )
}

pub(crate) fn replace(path: &Path, original: &[u8], updated: &[u8]) -> Result<()> {
    if updated != original {
        ensure!(
            !fs::metadata(path)?.permissions().readonly(),
            "Track is read-only"
        );
        let parent = path
            .parent()
            .ok_or_else(|| anyhow::anyhow!("Track has no parent"))?;
        let mut reservation = None;
        for _ in 0..100 {
            let temp = parent.join(format!(
                ".record-update-{}-{}.tmp",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            match OpenOptions::new().create_new(true).write(true).open(&temp) {
                Ok(file) => {
                    reservation = Some((temp, file));
                    break;
                }
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(e) => return Err(e.into()),
            }
        }
        let (temp, mut file) =
            reservation.ok_or_else(|| anyhow::anyhow!("Cannot reserve record update temporary"))?;
        let result = (|| -> Result<()> {
            file.write_all(updated)?;
            file.sync_all()?;
            drop(file);
            fs::set_permissions(&temp, fs::metadata(path)?.permissions())?;
            ensure!(
                read_bounded(path, MAX_SIZE)? == original,
                "Track changed during record update"
            );
            crate::file_publish::retry(|| {
                let mut current = Vec::new();
                fs::File::open(path)?
                    .take(original.len() as u64 + 1)
                    .read_to_end(&mut current)?;
                if current != original {
                    return Err(std::io::Error::other("Track changed during record update"));
                }
                fs::rename(&temp, path)
            })?;
            Ok(())
        })();
        if temp.exists() {
            // Best-effort cleanup; the update error is returned.
            let _ = fs::remove_file(&temp);
        }
        result?;
    }
    Ok(())
}
