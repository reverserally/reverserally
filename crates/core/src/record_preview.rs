//! Read-only lap-record car preview rasterization shared across preview, race_ui and menu.
use anyhow::Result;
use bevy::prelude::Image;
use reverserally_engine::assets::visual;

pub fn load_embedded_preview(
    definition: &[u8],
    track: &std::path::Path,
    palette: Option<&std::path::Path>,
    data_directory: Option<&std::path::Path>,
) -> Result<Image> {
    load_painted_embedded_preview(
        definition,
        track,
        palette,
        data_directory,
        visual::Livery {
            primary: reverserally_engine::profiles::default_primary(),
            secondary: reverserally_engine::profiles::default_secondary(),
            helmet: None,
        },
    )
}

pub fn load_record_preview(
    record: &crate::preview::LapRecord,
    track: &std::path::Path,
    palette: Option<&std::path::Path>,
    data_directory: Option<&std::path::Path>,
) -> Result<Image> {
    if let Some(definition) = record.car_definition.as_deref() {
        let Some(livery) = record_livery(record) else {
            return load_embedded_preview(definition, track, palette, data_directory);
        };
        return load_painted_embedded_preview(definition, track, palette, data_directory, livery);
    }
    let palette = visual::Palette::load_in_directory(
        palette.and_then(|p| p.to_str()),
        &[track],
        data_directory,
    )?;
    crate::car::Asset::record_mesh_preview(record, palette)
}

fn load_painted_embedded_preview(
    definition: &[u8],
    track: &std::path::Path,
    palette: Option<&std::path::Path>,
    data_directory: Option<&std::path::Path>,
    livery: visual::Livery,
) -> Result<Image> {
    let palette = visual::Palette::load_in_directory(
        palette.and_then(|p| p.to_str()),
        &[track],
        data_directory,
    )?;
    let player = reverserally_engine::session::Driver {
        definition: definition.to_vec(),
        car_index: 0,
        primary_color: Some(livery.primary),
        secondary_color: Some(livery.secondary),
        helmet_color: livery.helmet,
        ..Default::default()
    };
    let asset = crate::car::Asset::from(visual::car(&player, &palette, "record-preview")?);
    asset.validate_ghost()?;
    Ok(asset.preview_image())
}

fn record_livery(record: &crate::preview::LapRecord) -> Option<visual::Livery> {
    record.colors.map(|[primary, secondary]| visual::Livery {
        primary,
        secondary,
        helmet: record.helmet_color,
    })
}
