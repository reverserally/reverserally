//! Bounded game-asset imports from private copies of Android documents.
use crate::{assets, file_publish};
use anyhow::{Context, Result, ensure};
use serde::Deserialize;
use std::{
    collections::HashMap,
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
};

pub const MAX_FILES: usize = 1_000;
pub const MAX_BYTES: u64 = 256 * 1024 * 1024;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Source {
    pub name: String,
    pub path: PathBuf,
}

#[derive(Default, Debug)]
pub struct Report {
    pub imported: usize,
    pub renamed: usize,
    pub duplicates: usize,
    pub ignored: usize,
}

impl std::fmt::Display for Report {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "Imported {} {}. {} renamed, {} already present, {} unsupported {} skipped.",
            self.imported,
            if self.imported == 1 { "file" } else { "files" },
            self.renamed,
            self.duplicates,
            self.ignored,
            if self.ignored == 1 { "file" } else { "files" }
        )
    }
}

fn parts(name: &str) -> Result<Vec<&str>> {
    ensure!(
        name.len() <= 1024 && !name.contains(['\\', ':']) && !name.chars().any(char::is_control),
        "Unsafe asset path: {name}"
    );
    let parts: Vec<_> = name.split('/').collect();
    ensure!(
        parts.len() <= 16
            && parts.iter().all(|p| !matches!(*p, "" | "." | "..")
                && p.len() <= 200
                && !p.ends_with(['.', ' '])),
        "Unsafe asset path: {name}"
    );
    Ok(parts)
}

fn destination(name: &str) -> Result<Option<(PathBuf, usize)>> {
    let parts = parts(name)?;
    let extension = Path::new(name)
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let (root, limit) = match extension.as_str() {
        "car" => ("cars", assets::car::MAX_PACK_BYTES),
        "trk" | "track" => ("tracks", assets::track::MAX_SIZE),
        "pal" => ("palettes", 64 * 1024),
        "wav" => {
            let Some(index) = assets::sounds::NAMES.iter().position(|slot| {
                Path::new(name)
                    .file_stem()
                    .is_some_and(|stem| stem.eq_ignore_ascii_case(slot))
            }) else {
                return Ok(None);
            };
            ("sounds", assets::sounds::sample_limit(index))
        }
        _ => return Ok(None),
    };
    // Collections often wrap their cars/tracks folders in a distribution folder.
    let start = parts
        .iter()
        .position(|p| p.eq_ignore_ascii_case(root))
        .map_or(0, |i| i + 1);
    let mut path = PathBuf::from(root);
    if root == "sounds" && parts.len() - start == 1 {
        path.push("Default");
    }
    for part in &parts[start..] {
        path.push(part);
    }
    if root == "sounds" {
        let filename = path
            .file_name()
            .and_then(|name| name.to_str())
            .expect("a sound path ends in its validated UTF-8 file name")
            .to_ascii_lowercase();
        path.set_file_name(filename);
    }
    Ok(Some((path, limit)))
}

fn validate(path: &Path, bytes: &[u8]) -> Result<()> {
    if path.starts_with("cars") {
        for car in assets::car::decode_pack(bytes)? {
            car.validate_visual()?;
            ensure!(
                car.hd_warning.is_none(),
                "Invalid HD car data: {}",
                car.hd_warning.unwrap_or_default()
            );
        }
    } else if path.starts_with("tracks") {
        // Importing unfinished human-only tracks must not require AI routes or race gates.
        assets::track::Track::decode(bytes)?.validate_handling()?;
    } else if path.starts_with("palettes") {
        assets::car::decode_palette(bytes)?;
    } else {
        assets::sounds::validate_sample(bytes)?;
    }
    Ok(())
}

/// Every candidate is decoded before publication starts. Each file is published
/// atomically without replacement; an I/O failure reports any completed files.
pub fn import(root: &Path, sources: &[Source]) -> Result<Report> {
    ensure!(
        !sources.is_empty() && sources.len() <= MAX_FILES,
        "Select 1..={MAX_FILES} files"
    );
    let mut source_bytes = 0_u64;
    for source in sources {
        parts(&source.name)?;
        ensure!(
            !source.name.contains('/'),
            "Document name must be a filename"
        );
        let metadata = fs::symlink_metadata(&source.path)?;
        ensure!(metadata.is_file(), "Import source must be a regular file");
        source_bytes = source_bytes
            .checked_add(metadata.len())
            .context("Import size overflow")?;
        ensure!(source_bytes <= MAX_BYTES, "Selected files exceed 256 MiB");
    }
    real_directory(root)?;
    let stage = root.join(format!(".asset-import-{}", crate::profiles::new_id()));
    fs::create_dir(&stage)?;
    let result = prepare_and_publish(root, &stage, sources);
    // Best-effort cleanup of the private stage; the import result is returned.
    let _ = fs::remove_dir_all(&stage);
    result
}

fn prepare_and_publish(root: &Path, stage: &Path, sources: &[Source]) -> Result<Report> {
    let mut report = Report::default();
    let mut pending = Vec::new();
    let mut total = 0_u64;
    let mut entries = 0;
    let mut archives = HashMap::new();
    for (source_index, source) in sources.iter().enumerate() {
        if source.name.to_ascii_lowercase().ends_with(".zip") {
            let first = pending.len();
            let mut zip = zip::ZipArchive::new(fs::File::open(&source.path)?)
                .with_context(|| format!("Open {}", source.name))?;
            ensure!(
                !zip.has_duplicate_names(),
                "ZIP contains duplicate entry names: {}",
                source.name
            );
            ensure!(
                zip.len() <= MAX_FILES - entries,
                "Import exceeds {MAX_FILES} entries"
            );
            for i in 0..zip.len() {
                let mut file = zip
                    .by_index(i)
                    .with_context(|| format!("Read {} entry {}", source.name, i + 1))?;
                entries += 1;
                let name = file.name()?.into_owned();
                parts(name.strip_suffix('/').unwrap_or(&name))?;
                ensure!(
                    !file.is_symlink(),
                    "Archive links are unsupported: {}",
                    name
                );
                ensure!(
                    file.unix_mode()
                        .is_none_or(|mode| matches!(mode & 0o170000, 0 | 0o100000 | 0o040000)),
                    "Archive entry must be a regular file or directory"
                );
                total = total
                    .checked_add(file.size())
                    .context("Archive size overflow")?;
                ensure!(total <= MAX_BYTES, "Expanded import exceeds 256 MiB");
                if file.is_dir() {
                    continue;
                }
                prepare(
                    stage,
                    &name,
                    file.size(),
                    &mut file,
                    &mut pending,
                    &mut report,
                )
                .with_context(|| format!("{} / {name}", source.name))?;
            }
            for (temporary, _) in &pending[first..] {
                archives.insert(temporary.clone(), source_index);
            }
        } else {
            entries += 1;
            ensure!(entries <= MAX_FILES, "Import exceeds {MAX_FILES} entries");
            let mut file = fs::File::open(&source.path)?;
            let size = file.metadata()?.len();
            total = total.checked_add(size).context("Import size overflow")?;
            ensure!(total <= MAX_BYTES, "Expanded import exceeds 256 MiB");
            prepare(
                stage,
                &source.name,
                size,
                &mut file,
                &mut pending,
                &mut report,
            )
            .with_context(|| format!("Import {}", source.name))?;
        }
    }
    ensure!(
        !pending.is_empty(),
        "No supported assets found. Choose .car, .trk, .track, .pal, engine/skid/damage/ding/yeah/fuel.wav files or a ZIP containing them."
    );
    let mut sound_files = HashMap::<_, Vec<_>>::new();
    for (temporary, relative) in &pending {
        if relative.starts_with("sounds")
            && let Some(&archive) = archives.get(temporary)
        {
            let (Some(parent), Some(name)) = (relative.parent(), relative.file_name()) else {
                unreachable!("destination paths hold a root folder and a file name");
            };
            sound_files
                .entry((archive, parent.to_path_buf()))
                .or_default()
                .push((temporary.as_path(), name));
        }
    }
    let mut sound_packs = HashMap::new();
    for (temporary, relative) in &pending {
        let mut relative = relative.clone();
        let mut pack_renamed = false;
        if relative.starts_with("sounds")
            && let Some(&archive) = archives.get(temporary)
        {
            let parent = relative
                .parent()
                .expect("destination paths hold a root folder")
                .to_path_buf();
            let destination = match sound_packs.entry((archive, parent.clone())) {
                std::collections::hash_map::Entry::Occupied(e) => e.into_mut(),
                std::collections::hash_map::Entry::Vacant(e) => e.insert(
                    new_sound_pack(root, &parent, &sound_files[&(archive, parent.clone())])
                        .with_context(|| {
                            format!(
                                "Create sound pack after publishing {} files",
                                report.imported
                            )
                        })?,
                ),
            };
            let Some(destination) = destination else {
                report.duplicates += 1;
                continue;
            };
            pack_renamed = *destination != parent;
            relative = destination.join(
                relative
                    .file_name()
                    .expect("destination paths end in a file name"),
            );
        }
        let result = publish(root, temporary, &relative);
        let renamed = result.with_context(|| {
            format!(
                "Import {} failed after publishing {} files",
                relative.display(),
                report.imported
            )
        })?;
        if let Some(renamed) = renamed {
            report.imported += 1;
            report.renamed += usize::from(renamed || pack_renamed);
        } else {
            report.duplicates += 1;
        }
    }
    Ok(report)
}

fn prepare(
    stage: &Path,
    name: &str,
    size: u64,
    reader: &mut impl Read,
    pending: &mut Vec<(PathBuf, PathBuf)>,
    report: &mut Report,
) -> Result<()> {
    let Some((relative, limit)) = destination(name)? else {
        report.ignored += 1;
        return Ok(());
    };
    ensure!(size <= limit as u64, "Asset exceeds {} KiB", limit / 1024);
    let mut bytes = Vec::new();
    reader.take(limit as u64 + 1).read_to_end(&mut bytes)?;
    ensure!(
        bytes.len() as u64 == size && bytes.len() <= limit,
        "Asset size differs or exceeds its limit"
    );
    validate(&relative, &bytes)?;
    let path = stage.join(pending.len().to_string());
    let mut output = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&path)?;
    output.write_all(&bytes)?;
    output.sync_all()?;
    pending.push((path, relative));
    Ok(())
}

fn real_directory(path: &Path) -> Result<()> {
    match fs::create_dir(path) {
        Ok(()) => (),
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => (),
        Err(e) => return Err(e.into()),
    }
    ensure!(
        fs::symlink_metadata(path)?.is_dir(),
        "Asset directory must be a real directory: {}",
        path.display()
    );
    Ok(())
}

/// Skip a matching ZIP pack as a unit; otherwise reserve a fresh directory.
/// Existing partial packs must never donate samples to another import.
fn new_sound_pack(
    root: &Path,
    relative: &Path,
    samples: &[(&Path, &std::ffi::OsStr)],
) -> Result<Option<PathBuf>> {
    let mut parent = root.to_path_buf();
    let prefix = relative.parent().context("Missing sound pack parent")?;
    for component in prefix.components() {
        parent.push(component);
        real_directory(&parent)?;
    }
    let name = relative
        .file_name()
        .and_then(|v| v.to_str())
        .context("Missing sound pack name")?;
    let occupied = directory_entries(&parent)?;
    for suffix in 0..=MAX_FILES {
        let candidate = numbered(name, suffix);
        if let Some(existing) = occupied.get(&candidate.to_lowercase())
            && same_sound_pack(existing, samples)?
        {
            return Ok(None);
        }
    }
    for suffix in 0..=MAX_FILES {
        let name = numbered(name, suffix);
        if occupied.contains_key(&name.to_lowercase()) {
            continue;
        }
        match fs::create_dir(parent.join(&name)) {
            Ok(()) => return Ok(Some(prefix.join(name))),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e.into()),
        }
    }
    anyhow::bail!("Too many sound packs with the same name")
}

fn publish(root: &Path, staged: &Path, relative: &Path) -> Result<Option<bool>> {
    let mut parent = root.to_path_buf();
    for component in relative
        .parent()
        .context("Missing import directory")?
        .components()
    {
        parent.push(component);
        real_directory(&parent)?;
    }
    let occupied = directory_entries(&parent)?;
    let stem = relative
        .file_stem()
        .and_then(|v| v.to_str())
        .context("Missing filename")?;
    let ext = relative
        .extension()
        .and_then(|v| v.to_str())
        .context("Missing extension")?;
    // Search the whole collision family before filling any gap in its numbering.
    for suffix in 0..=MAX_FILES {
        let name = format!("{}.{ext}", numbered(stem, suffix));
        if let Some(existing) = occupied.get(&name.to_lowercase())
            && same_file(staged, existing)?
        {
            return Ok(None);
        }
    }
    for suffix in 0..=MAX_FILES {
        let name = format!("{}.{ext}", numbered(stem, suffix));
        if occupied.contains_key(&name.to_lowercase()) {
            continue;
        }
        match file_publish::create(staged, &parent.join(&name)) {
            Ok(()) => return Ok(Some(suffix != 0)),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                if same_file(staged, &parent.join(&name))? {
                    return Ok(None);
                }
            }
            Err(e) => return Err(e.into()),
        }
    }
    anyhow::bail!("Too many files with the same name")
}

fn numbered(stem: &str, suffix: usize) -> String {
    if suffix == 0 {
        stem.to_owned()
    } else {
        format!("{stem} ({suffix})")
    }
}

fn directory_entries(parent: &Path) -> Result<HashMap<String, PathBuf>> {
    fs::read_dir(parent)?
        .map(|entry| {
            let entry = entry?;
            Ok((
                entry.file_name().to_string_lossy().to_lowercase(),
                entry.path(),
            ))
        })
        .collect()
}

fn same_sound_pack(existing: &Path, samples: &[(&Path, &std::ffi::OsStr)]) -> Result<bool> {
    if !fs::symlink_metadata(existing)?.is_dir() {
        return Ok(false);
    }
    let files = directory_entries(existing)?;
    let count = files
        .keys()
        .filter(|name| {
            assets::sounds::NAMES
                .iter()
                .any(|slot| **name == format!("{slot}.wav"))
        })
        .count();
    if count != samples.len() {
        return Ok(false);
    }
    for (staged, name) in samples {
        let Some(target) = files.get(&name.to_string_lossy().to_lowercase()) else {
            return Ok(false);
        };
        if !same_file(staged, target)? {
            return Ok(false);
        }
    }
    Ok(true)
}

fn same_file(staged: &Path, existing: &Path) -> Result<bool> {
    let mut source = fs::File::open(staged)?;
    let mut remaining = source.metadata()?.len();
    let metadata = fs::symlink_metadata(existing)?;
    if !metadata.is_file() || metadata.len() != remaining {
        return Ok(false);
    }
    let mut target = fs::File::open(existing)?;
    let mut left = [0; 8192];
    let mut right = [0; 8192];
    while remaining != 0 {
        let count = remaining.min(left.len() as u64) as usize;
        source.read_exact(&mut left[..count])?;
        target.read_exact(&mut right[..count])?;
        if left[..count] != right[..count] {
            return Ok(false);
        }
        remaining -= count as u64;
    }
    Ok(target.read(&mut right[..1])? == 0)
}

#[cfg(test)]
mod tests;
