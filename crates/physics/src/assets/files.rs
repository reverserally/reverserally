//! Read-only files used during session admission.
#[cfg(not(target_arch = "wasm32"))]
pub use std::fs::canonicalize;
#[cfg(not(target_arch = "wasm32"))]
pub fn is_file(path: &std::path::Path) -> bool {
    path.is_file()
}
#[cfg(not(target_arch = "wasm32"))]
pub fn read_bounded(path: &std::path::Path, limit: usize) -> anyhow::Result<Vec<u8>> {
    use std::io::Read as _;
    let mut data = Vec::new();
    std::fs::File::open(path)?
        .take(limit as u64 + 1)
        .read_to_end(&mut data)?;
    anyhow::ensure!(data.len() <= limit, "Asset exceeds size limit");
    Ok(data)
}

#[cfg(target_arch = "wasm32")]
pub use bundled::*;
#[cfg(target_arch = "wasm32")]
#[path = "../../../../web/src/files.rs"]
mod bundled;
