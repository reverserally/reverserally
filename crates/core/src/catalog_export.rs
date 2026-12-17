//! `--catalog FILE`: the cars and tracks this installation races, for an
//! add-on choosing what a race request names. See docs/ADDONS.md.
use anyhow::{Context, Result};
use reverserally_engine::{
    assets::{catalog, records::read_bounded, track::Track},
    settings::ForceObjectStyle,
};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

/// The catalog format this build writes.
pub const SCHEMA: u32 = 1;

/// Each direction's course identity under the installation's object style,
/// as results record it; a direction the track cannot race is null.
fn courses(path: &Path, style: ForceObjectStyle) -> Result<Value> {
    let mut track = Track::decode_with_object_style(&read_bounded(path, 32 * 1024 * 1024)?, style)?;
    let forward = track.course_sha256();
    let reverse = track.reverse().ok().map(|()| track.course_sha256());
    Ok(json!({"forward": forward, "reverse": reverse}))
}

/// Every car and track in the installation's asset folders, as the menu
/// lists them.
pub fn catalog(args: &crate::Args) -> Result<Value> {
    let absolute = |dirs: Vec<&PathBuf>| {
        dirs.into_iter()
            .map(std::path::absolute)
            .collect::<std::io::Result<Vec<_>>>()
    };
    let cars_dirs = absolute(
        std::iter::once(&args.cars_dir)
            .chain(&args.additional_cars_dirs)
            .collect(),
    )?;
    let tracks_dirs = absolute(
        std::iter::once(&args.tracks_dir)
            .chain(&args.additional_tracks_dirs)
            .collect(),
    )?;
    let listing = catalog::catalog_directories(
        &cars_dirs.iter().map(PathBuf::as_path).collect::<Vec<_>>(),
        &tracks_dirs.iter().map(PathBuf::as_path).collect::<Vec<_>>(),
        None,
        None,
    );
    let list = |key: &str| listing[key].as_array().cloned().unwrap_or_default();
    let mut cars = list("cars");
    for car in &mut cars {
        // Results name a car by its definition's SHA-256.
        if let Some(hash) = car
            .as_object_mut()
            .and_then(|car| car.remove("definition_hash"))
        {
            car["sha256"] = hash;
        }
    }
    let mut tracks = list("tracks");
    let style = args.preferences.game.force_object_style;
    let identities = reverserally_engine::parallel::indexed(tracks.len(), |i| {
        let track = &tracks[i];
        (track.get("error").is_none())
            .then(|| courses(Path::new(track["path"].as_str()?), style).ok())
            .flatten()
    });
    for (track, identity) in tracks.iter_mut().zip(identities) {
        if let Some(meters) = track
            .as_object_mut()
            .and_then(|track| track.remove("lap_length"))
        {
            track["lap_meters"] = meters;
        }
        track["course_sha256"] = identity.unwrap_or(Value::Null);
    }
    Ok(json!({
        "schema": SCHEMA,
        "game_version": crate::BUILD_VERSION,
        "data_dir": crate::data_folder(args)?,
        "cars": cars,
        "tracks": tracks,
        "warnings": listing["warnings"],
    }))
}

/// Write the catalog to a new file atomically.
pub fn write(args: &crate::Args, path: &Path) -> Result<()> {
    let mut bytes = serde_json::to_vec_pretty(&catalog(args)?)?;
    bytes.push(b'\n');
    reverserally_engine::file_publish::write_new(path, &bytes)
        .with_context(|| format!("Cannot write catalog {}", path.display()))
}
