//! Resolve imported presentation assets exclusively within private app storage.
use crate::Args;
use anyhow::{Context, Result, ensure};
use reverserally_engine::assets::{palettes, sounds};
use std::path::{Path, PathBuf};

fn selected(args: &Args, root: &Path, value: &Path) -> Result<PathBuf> {
    let base = args
        .settings_file
        .as_ref()
        .and_then(|p| p.parent())
        .context("Missing Android settings directory")?;
    let path = reverserally_engine::settings::relative(value, base);
    let path = path
        .canonicalize()
        .with_context(|| format!("Cannot open imported asset {}", path.display()))?;
    ensure!(
        path.starts_with(root.canonicalize()?),
        "Select an imported asset inside {}",
        root.display()
    );
    Ok(path)
}

pub fn palette(args: &Args) -> Result<Option<PathBuf>> {
    let root = args
        .asset_root
        .as_ref()
        .context("Missing private asset root")?
        .join("palettes");
    let path = if let Some(value) = &args.preferences.graphics.palette {
        Some(selected(args, &root, value)?)
    } else if root.join("RR/ReverseRally.pal").is_file() {
        Some(root.join("RR/ReverseRally.pal"))
    } else {
        palettes::discover(&[root], None)?
            .into_iter()
            .next()
            .map(|e| e.path)
    };
    if let Some(path) = &path {
        palettes::load(path)?;
    }
    Ok(path)
}

pub fn sound_pack(args: &Args) -> Result<Option<PathBuf>> {
    let root = args
        .asset_root
        .as_ref()
        .context("Missing private asset root")?
        .join("sounds");
    if let Some(value) = &args.preferences.sound.pack {
        let path = selected(args, &root, value)?;
        ensure!(
            sounds::complete(&path),
            "Incomplete imported sound pack: {}",
            path.display()
        );
        return Ok(Some(path));
    }
    // As on desktop, automatic selection takes the original RR pack.
    let original = root.join(sounds::DEFAULT_PACK);
    if sounds::complete(&original) {
        return Ok(Some(original));
    }
    Ok(sounds::discover_nested(&root)?
        .into_iter()
        .next()
        .map(|e| e.path))
}

pub fn refresh(args: &mut Args) -> Result<()> {
    args.palette = palette(args)?;
    args.sounds_dir = sound_pack(args)?.unwrap_or(
        args.asset_root
            .as_ref()
            .context("Missing private asset root")?
            .join("sounds")
            .join(sounds::DEFAULT_PACK),
    );
    args.additional_sounds_dirs.clear();
    Ok(())
}
