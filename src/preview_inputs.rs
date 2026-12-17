//! Resolve preview inputs without creating settings or migrating player data.
use crate::{
    assets::{palettes, visual::Palette},
    settings,
};
use anyhow::{Context, Result};
use std::path::Path;

pub fn palette(
    data: &Path,
    settings_file: Option<&Path>,
    explicit: Option<&Path>,
    game_directory: &Path,
) -> Result<Palette> {
    if let Some(path) = explicit {
        return palettes::load(path);
    }
    let default = data.join("settings/settings.json");
    let path = settings_file.unwrap_or(&default);
    let (config, path) = if settings_file.is_none() && !path.try_exists()? {
        (settings::defaults()?, default)
    } else {
        (settings::read(path)?, path.canonicalize()?)
    };
    let base = path.parent().context("Settings file has no parent")?;
    let mut roots = vec![data.join("assets/palettes")];
    if let Some(root) = std::env::var_os("REVERSERALLY_EXTERNAL_ASSETS")
        .filter(|root| !root.is_empty())
        .map(std::path::PathBuf::from)
        .or_else(|| {
            config
                .assets
                .root
                .as_ref()
                .map(|p| settings::relative(p, base))
        })
    {
        roots.push(root.join("palettes"));
    }
    roots.push(game_directory.join("assets/palettes"));
    let path = palettes::resolve(config.graphics.palette.as_deref(), &roots, base)
        .context("Cannot find ReverseRally.pal for previews")?;
    palettes::load(&path)
}
