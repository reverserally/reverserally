//! Sound pack validation shared between Options and audio playback.
use anyhow::{Context, Result};
use reverserally_engine::assets::sounds::{NAMES, REQUIRED_NAMES, sample_limit};
use std::path::Path;

pub fn validate_pack(path: &Path) -> Result<()> {
    for (index, name) in NAMES.into_iter().enumerate() {
        let file = path.join(format!("{name}.wav"));
        if index >= REQUIRED_NAMES.len() && !file.try_exists()? {
            continue;
        }
        let bytes = reverserally_engine::assets::records::read_bounded(&file, sample_limit(index))
            .with_context(|| format!("Invalid sound {}", file.display()))?;
        reverserally_engine::assets::sounds::validate_sample(&bytes)
            .with_context(|| format!("Invalid sound {}", file.display()))?;
    }
    Ok(())
}
