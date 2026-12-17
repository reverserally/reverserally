//! Shared literal local asset defaults for development tools.
use anyhow::{Context, Result, ensure};
use std::{
    ffi::OsString,
    fs,
    io::Read,
    path::{Path, PathBuf},
    process::Command,
};

pub fn parse(content: &str) -> Result<Option<String>> {
    parse_setting(content, "DEFAULT_REVERSERALLY_EXTERNAL_ASSETS")
}

pub fn parse_setting(content: &str, setting: &str) -> Result<Option<String>> {
    let mut selected = None;
    for (index, line) in content.trim_start_matches('\u{feff}').lines().enumerate() {
        let Some((name, value)) = line.split_once('=') else {
            continue;
        };
        if name.trim() != setting {
            continue;
        }
        ensure!(
            selected.is_none(),
            "Duplicate {setting} setting at .env line {}",
            index + 1
        );
        let value = value.trim();
        let value = if value.starts_with(['\'', '"']) {
            let quote = value.as_bytes()[0];
            ensure!(
                value.len() >= 2 && value.as_bytes().last() == Some(&quote),
                "Unmatched quotes in {setting} setting at .env line {}",
                index + 1
            );
            &value[1..value.len() - 1]
        } else {
            value
        };
        selected = Some(value.to_owned());
    }
    Ok(selected.filter(|value| !value.is_empty()))
}

pub fn asset_root(
    root: &Path,
    explicit: Option<PathBuf>,
    environment: Option<OsString>,
) -> Result<Option<PathBuf>> {
    if let Some(value) = explicit.or_else(|| {
        environment
            .filter(|value| !value.is_empty())
            .map(PathBuf::from)
    }) {
        return Ok(Some(value));
    }
    let Some((file, content)) = local_file(root)? else {
        return Ok(None);
    };
    let Some(value) = parse(&content)? else {
        return Ok(None);
    };
    let value = PathBuf::from(value);
    Ok(Some(if value.is_absolute() {
        value
    } else {
        file.parent().unwrap().join(value)
    }))
}

/// Read a named, literal setting using the same checkout/primary fallback as assets.
pub fn setting(root: &Path, name: &str) -> Result<Option<String>> {
    local_file(root)?
        .map(|(_, content)| parse_setting(&content, name))
        .transpose()
        .map(Option::flatten)
}

fn local_file(root: &Path) -> Result<Option<(PathBuf, String)>> {
    let mut file = root.join(".env");
    if !file.try_exists()?
        && root.join(".git").try_exists()?
        && let Ok(output) = Command::new("git")
            .current_dir(root)
            .args(["rev-parse", "--path-format=absolute", "--git-common-dir"])
            .output()
        && output.status.success()
    {
        let common = PathBuf::from(String::from_utf8(output.stdout)?.trim());
        if let Some(primary) = common.parent() {
            file = primary.join(".env");
        }
    }
    if !file.try_exists()? {
        return Ok(None);
    }
    let mut bytes = Vec::new();
    fs::File::open(&file)?
        .take(65537)
        .read_to_end(&mut bytes)
        .with_context(|| format!("Read {}", file.display()))?;
    ensure!(bytes.len() <= 65536, "Local .env exceeds 64 KiB");
    let content = String::from_utf8(bytes).context("Local .env is not UTF-8")?;
    Ok(Some((file, content)))
}
