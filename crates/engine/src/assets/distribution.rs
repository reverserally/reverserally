//! The playable RR collection that desktop, browser and Android packages ship.
use super::defaults::copy_missing;
use anyhow::{Context, Result, ensure};
use std::{fs, path::Path};

/// Which file names a folder ships; `None` ships the whole tree.
type Include = Option<fn(&str) -> bool>;

/// Each shipped folder with the files it ships. Tracks ship whole and keep the
/// records a destination has saved into them.
const FOLDERS: [(&str, Include); 5] = [
    ("cars/RR", Some(car_file)),
    ("palettes/RR", Some(palette_file)),
    ("tracks/RR", None),
    ("terrain", Some(|name| extension(name, &["rrmat"]))),
    ("sounds/RR", Some(sound_file)),
];

fn extension(name: &str, allowed: &[&str]) -> bool {
    name.rsplit_once('.')
        .is_some_and(|(_, e)| allowed.iter().any(|a| e.eq_ignore_ascii_case(a)))
}

fn car_file(name: &str) -> bool {
    extension(name, &["car"])
}

fn palette_file(name: &str) -> bool {
    extension(name, &["pal", "gpl"]) || name == "README.md"
}

/// The RR sound pack ships only its samples and provenance; anything else left
/// in the folder, such as a synthesis script, stays behind.
fn sound_file(name: &str) -> bool {
    extension(name, &["wav"]) || name == "README.md"
}

/// Stage the playable RR collection for desktop and browser distributions.
pub fn copy_distribution(source: &Path, destination: &Path) -> Result<()> {
    for (folder, include) in FOLDERS {
        let (source, destination) = (source.join(folder), destination.join(folder));
        match include {
            Some(include) => copy_distribution_files(&source, &destination, include)?,
            None => {
                copy_missing(&source, &destination)?;
            }
        }
    }
    Ok(())
}

/// The files [`copy_distribution`] ships, as `/`-separated paths under
/// `source`. The Android packager bundles exactly these.
pub fn distribution_files(source: &Path) -> Result<Vec<String>> {
    fn walk(
        source: &Path,
        relative: &str,
        include: Include,
        files: &mut Vec<String>,
    ) -> Result<()> {
        let mut entries = fs::read_dir(source.join(relative))
            .with_context(|| format!("Read distribution assets from {relative}"))?
            .collect::<std::io::Result<Vec<_>>>()?;
        entries.sort_by_key(|entry| entry.file_name());
        for entry in entries {
            let name = entry.file_name();
            let name = name
                .to_str()
                .with_context(|| format!("Distribution asset name in {relative} is not UTF-8"))?;
            let path = format!("{relative}/{name}");
            let kind = entry.file_type()?;
            match include {
                Some(include) if kind.is_file() && include(name) => files.push(path),
                Some(_) => {}
                None if kind.is_dir() => walk(source, &path, None, files)?,
                None => {
                    ensure!(
                        kind.is_file(),
                        "Asset must be a regular file or directory: {path}"
                    );
                    files.push(path);
                }
            }
        }
        Ok(())
    }
    let mut files = Vec::new();
    for (folder, include) in FOLDERS {
        walk(source, folder, include, &mut files)?;
    }
    Ok(files)
}

fn copy_distribution_files(
    source: &Path,
    destination: &Path,
    include: fn(&str) -> bool,
) -> Result<()> {
    fs::create_dir_all(destination)?;
    let entries = fs::read_dir(source)
        .with_context(|| format!("Read distribution assets from {}", source.display()))?;
    for entry in entries {
        let entry = entry?;
        let path = entry.path();
        if entry.file_type()?.is_file() && entry.file_name().to_str().is_some_and(include) {
            fs::copy(&path, destination.join(entry.file_name()))
                .with_context(|| format!("Copy distribution asset {}", path.display()))?;
        }
    }
    Ok(())
}
