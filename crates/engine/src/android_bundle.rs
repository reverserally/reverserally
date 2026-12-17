//! Bounded APK game-content inventory, shared by the packager and startup.
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{collections::BTreeSet, fs, io::Read, path::Path};

pub const MANIFEST: &str = "android-assets.json";
pub const MAX_MANIFEST_BYTES: usize = 4 * 1024 * 1024;
pub const MAX_FILES: usize = 10_000;
pub const MAX_TOTAL_BYTES: u64 = 512 * 1024 * 1024;
pub const DEFAULT_CAR: &str = "cars/RR/ReverseRally.car";
pub const DEFAULT_TRACK: &str = "tracks/RR/Aragon.track";

/// Keep APK member names short and ASCII. Logical game paths remain in the
/// inventory and are restored unchanged during private-file extraction.
pub fn asset_name(index: usize) -> String {
    format!("payload/{index:05}.dat")
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Bundle {
    pub files: Vec<Entry>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Entry {
    pub path: String,
    pub bytes: u64,
    pub sha256: String,
}

/// Android game files and support notices only. Platform preparation runners and
/// models are not executable content of this app.
pub fn file_limit(path: &str) -> Option<u64> {
    let (root, relative) = path.split_once('/').unwrap_or((path, ""));
    let extension = path
        .rsplit_once('.')
        .map(|(_, ext)| ext.to_ascii_lowercase());
    match (root, extension.as_deref()) {
        ("cars", Some("car")) => Some(16 * 1024 * 1024),
        ("tracks", Some("trk" | "track")) => Some(32 * 1024 * 1024),
        ("palettes", Some("pal")) => Some(64 * 1024),
        ("sounds", Some("wav")) => Some(8 * 1024 * 1024),
        ("terrain", Some("rrmat")) => Some(80 * 1024 * 1024),
        // The palette's editable source and each collection's provenance.
        ("palettes", Some("gpl")) => Some(64 * 1024),
        ("cars" | "tracks" | "palettes" | "sounds", _) if path.ends_with("/README.md") => {
            Some(64 * 1024)
        }
        _ if matches!(
            path,
            "README.md"
                | "terrain/README.md"
                | "terrain-tools/README.md"
                | "FiraMono-LICENSE.txt"
                | "Barlow-LICENSE.txt"
        ) || (root == "terrain-tools"
            && !relative.is_empty()
            && !relative.contains('/')
            && path.ends_with("-LICENSE.txt")) =>
        {
            Some(64 * 1024)
        }
        _ => None,
    }
}

impl Entry {
    pub fn new(path: String, bytes: &[u8]) -> Result<Self> {
        let entry = Self {
            path,
            bytes: bytes.len() as u64,
            sha256: format!("{:x}", Sha256::digest(bytes)),
        };
        entry.validate()?;
        Ok(entry)
    }

    pub fn validate(&self) -> Result<()> {
        ensure!(
            self.path.len() <= 1024
                && !self.path.contains(['\\', ':'])
                && !self.path.chars().any(char::is_control),
            "Invalid bundled asset path"
        );
        let parts: Vec<_> = self.path.split('/').collect();
        ensure!(
            parts.len() <= 16
                && parts
                    .iter()
                    .all(|part| !matches!(*part, "" | "." | "..") && part.len() <= 255),
            "Invalid bundled asset path"
        );
        let limit = file_limit(&self.path).context("Unsupported bundled asset type")?;
        ensure!(self.bytes <= limit, "Oversized bundled asset {}", self.path);
        ensure!(
            self.sha256.len() == 64
                && self
                    .sha256
                    .bytes()
                    .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)),
            "Invalid bundled asset checksum"
        );
        Ok(())
    }

    pub fn verify(&self, bytes: &[u8]) -> Result<()> {
        self.validate()?;
        ensure!(
            bytes.len() as u64 == self.bytes,
            "Bundled asset size differs: {}",
            self.path
        );
        ensure!(
            format!("{:x}", Sha256::digest(bytes)) == self.sha256,
            "Bundled asset checksum differs: {}",
            self.path
        );
        Ok(())
    }

    pub fn read(&self, path: &Path) -> Result<Vec<u8>> {
        self.validate()?;
        let bytes = read_bounded(path, self.bytes)?;
        self.verify(&bytes)?;
        Ok(bytes)
    }
}

fn read_bounded(path: &Path, limit: u64) -> Result<Vec<u8>> {
    let mut bytes = Vec::new();
    fs::File::open(path)?
        .take(limit + 1)
        .read_to_end(&mut bytes)?;
    ensure!(
        bytes.len() as u64 <= limit,
        "Oversized bundled asset {}",
        path.display()
    );
    Ok(bytes)
}

impl Bundle {
    pub fn parse(bytes: &[u8]) -> Result<Self> {
        ensure!(
            bytes.len() <= MAX_MANIFEST_BYTES,
            "Oversized APK asset inventory"
        );
        let bundle: Self = serde_json::from_slice(bytes).context("Invalid APK asset inventory")?;
        bundle.validate()?;
        Ok(bundle)
    }

    pub fn validate(&self) -> Result<()> {
        ensure!(
            !self.files.is_empty() && self.files.len() <= MAX_FILES,
            "Invalid bundled asset count"
        );
        let mut paths = BTreeSet::new();
        let mut total = 0_u64;
        for entry in &self.files {
            entry.validate()?;
            ensure!(
                paths.insert(entry.path.to_lowercase()),
                "Duplicate bundled asset path: {}",
                entry.path
            );
            total = total
                .checked_add(entry.bytes)
                .context("APK asset size overflow")?;
            ensure!(
                total <= MAX_TOTAL_BYTES,
                "APK game content exceeds size limit"
            );
        }
        Ok(())
    }

    pub fn entry(&self, name: &str) -> Option<&Entry> {
        self.files.iter().find(|entry| entry.path == name)
    }

    pub fn collect(source: &Path) -> Result<Self> {
        fn walk(
            source: &Path,
            relative: &Path,
            files: &mut Vec<Entry>,
            total: &mut u64,
        ) -> Result<()> {
            ensure!(
                relative.components().count() <= 16,
                "APK asset directory nesting exceeds limit"
            );
            for child in fs::read_dir(source.join(relative))? {
                let child = child?;
                let path = relative.join(child.file_name());
                let kind = child.file_type()?;
                ensure!(
                    !kind.is_symlink(),
                    "APK assets must not follow links: {}",
                    child.path().display()
                );
                if kind.is_dir() {
                    walk(source, &path, files, total)?;
                } else {
                    ensure!(kind.is_file(), "APK assets must be regular files");
                    let name = path
                        .to_str()
                        .context("Asset path must be UTF-8")?
                        .replace('\\', "/");
                    if let Some(limit) = file_limit(&name) {
                        let size = child.metadata()?.len();
                        ensure!(size <= limit, "Oversized bundled asset {name}");
                        ensure!(files.len() < MAX_FILES, "Too many bundled assets");
                        *total = total.checked_add(size).context("APK asset size overflow")?;
                        ensure!(
                            *total <= MAX_TOTAL_BYTES,
                            "APK game content exceeds size limit"
                        );
                        files.push(Entry::new(name, &read_bounded(&child.path(), limit)?)?);
                    }
                }
            }
            Ok(())
        }
        let mut bundle = Self { files: Vec::new() };
        ensure!(
            fs::symlink_metadata(source)?.is_dir()
                && !fs::symlink_metadata(source)?.file_type().is_symlink(),
            "APK asset root must be a real directory"
        );
        walk(source, Path::new(""), &mut bundle.files, &mut 0)?;
        bundle.files.sort_by(|a, b| a.path.cmp(&b.path));
        bundle.validate()?;
        Ok(bundle)
    }
}

#[cfg(test)]
#[path = "android_bundle/tests.rs"]
mod tests;
