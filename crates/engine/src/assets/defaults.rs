//! Copy curated defaults from disk when building or packaging; never self-extract.
use anyhow::{Context, Result, ensure};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
};

/// Copy missing files, preserving existing runtime assets (including saved records).
/// Return the relative paths discovered on disk; no source inventory is required.
pub fn copy_missing(source: &Path, destination: &Path) -> Result<Vec<PathBuf>> {
    let source = source
        .canonicalize()
        .with_context(|| format!("Read default assets from {}", source.display()))?;
    fs::create_dir_all(destination)?;
    let destination = destination.canonicalize()?;
    ensure!(
        !destination.starts_with(&source),
        "Asset destination must be outside the source directory"
    );
    let mut files = Vec::new();
    copy_directory(&source, &destination, Path::new(""), &mut files)?;
    Ok(files)
}

fn copy_directory(
    source: &Path,
    destination: &Path,
    relative: &Path,
    files: &mut Vec<PathBuf>,
) -> Result<()> {
    fs::create_dir_all(destination.join(relative))?;
    let mut entries = fs::read_dir(source.join(relative))?.collect::<std::io::Result<Vec<_>>>()?;
    entries.sort_by_key(|entry| entry.file_name());
    for entry in entries {
        let path = relative.join(entry.file_name());
        let kind = entry.file_type()?;
        if kind.is_dir() {
            copy_directory(source, destination, &path, files)?;
        } else {
            ensure!(
                kind.is_file(),
                "Asset must be a regular file or directory: {}",
                entry.path().display()
            );
            copy_file(&entry.path(), &destination.join(&path))?;
            files.push(path);
        }
    }
    Ok(())
}

fn copy_file(source: &Path, destination: &Path) -> Result<()> {
    let bytes = fs::read(source).with_context(|| format!("Read {}", source.display()))?;
    fs::create_dir_all(
        destination
            .parent()
            .context("Asset has no parent directory")?,
    )?;
    match fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(destination)
    {
        Ok(mut file) => {
            file.write_all(&bytes)?;
            // A source export or Windows-created checkout may have no execute
            // bits. Apply this only to newly staged native preparation tools;
            // existing runtime files and their permissions remain untouched.
            #[cfg(unix)]
            if source
                .file_name()
                .is_some_and(|name| name == "realesrgan-ncnn-vulkan")
            {
                use std::os::unix::fs::PermissionsExt;
                file.set_permissions(fs::Permissions::from_mode(0o755))?;
            }
            file.sync_all()?;
            Ok(())
        }
        Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => Ok(()),
        Err(error) => {
            Err(error).with_context(|| format!("Copy asset to {}", destination.display()))
        }
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    #[test]
    fn native_runner_staging_sets_execute_bits_without_touching_existing_files() {
        let root = std::env::temp_dir().join(format!(
            "rr-native-runner-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let source = root.join("source");
        let destination = root.join("destination");
        fs::create_dir_all(&source).unwrap();
        let name = "realesrgan-ncnn-vulkan";
        fs::write(source.join(name), b"runner").unwrap();
        fs::set_permissions(source.join(name), fs::Permissions::from_mode(0o644)).unwrap();
        copy_missing(&source, &destination).unwrap();
        let runner = destination.join(name);
        assert_eq!(
            fs::metadata(&runner).unwrap().permissions().mode() & 0o777,
            0o755
        );
        fs::set_permissions(&runner, fs::Permissions::from_mode(0o600)).unwrap();
        fs::write(&runner, b"user content").unwrap();
        copy_missing(&source, &destination).unwrap();
        assert_eq!(fs::read(&runner).unwrap(), b"user content");
        assert_eq!(
            fs::metadata(&runner).unwrap().permissions().mode() & 0o777,
            0o600
        );
        fs::remove_dir_all(root).unwrap();
    }
}
