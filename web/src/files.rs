//! Files owned by the browser admission worker.
use std::{
    cell::RefCell,
    collections::HashMap,
    io,
    path::{Path, PathBuf},
};

// One admission worker owns its downloaded selection until it exits.
thread_local! {
    static FILES: RefCell<HashMap<PathBuf, Vec<u8>>> = RefCell::default();
}
pub fn mount(path: PathBuf, bytes: Vec<u8>) {
    FILES.with_borrow_mut(|files| files.insert(path, bytes));
}
pub fn is_file(path: &Path) -> bool {
    FILES.with_borrow(|files| files.contains_key(path))
}
pub fn canonicalize(path: impl AsRef<Path>) -> io::Result<PathBuf> {
    let path = Path::new("/").join(path);
    if is_file(&path) {
        Ok(path)
    } else {
        Err(io::Error::new(
            io::ErrorKind::NotFound,
            path.display().to_string(),
        ))
    }
}
pub fn read_bounded(path: &Path, limit: usize) -> anyhow::Result<Vec<u8>> {
    FILES.with_borrow(|files| {
        let data = files
            .get(path)
            .ok_or_else(|| anyhow::anyhow!("Missing bundled file {}", path.display()))?;
        anyhow::ensure!(data.len() <= limit, "Asset exceeds size limit");
        Ok(data.clone())
    })
}
