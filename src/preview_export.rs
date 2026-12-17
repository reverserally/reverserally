//! Only explicit camera views need graphics. No preview starts a session.
use anyhow::{Context, Result, ensure};
use image::{DynamicImage, ImageFormat, Rgb, RgbImage, RgbaImage, imageops};
use reverserally_core::preview::CameraExporter;
use reverserally_game::{
    assets::{
        car,
        records::read_bounded,
        track,
        visual::{self, Livery, Palette},
    },
    car_visual::Asset,
    file_publish, paths, preview_inputs, profiles, terrain_data,
};
use serde::Deserialize;
use serde_json::json;
use std::{
    io::Cursor,
    path::{Path, PathBuf},
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Manifest {
    schema: u32,
    items: Vec<Item>,
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase", deny_unknown_fields)]
enum Item {
    Car {
        path: PathBuf,
        index: u32,
        #[serde(default)]
        model: Model,
        #[serde(default = "profiles::default_primary")]
        primary_color: [u8; 3],
        #[serde(default = "profiles::default_secondary")]
        secondary_color: [u8; 3],
        size: u32,
        output: String,
    },
    Track {
        #[serde(default)]
        view: View,
        path: PathBuf,
        size: u32,
        output: String,
    },
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "lowercase")]
enum View {
    #[default]
    Map,
    Camera,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Model {
    #[default]
    Auto,
    Sd,
    Hd,
}

impl Item {
    fn output(&self) -> &str {
        match self {
            Self::Car { output, .. } | Self::Track { output, .. } => output,
        }
    }

    fn export(&self, base: &Path, palette: &Palette, renderer: &mut CameraExporter) -> Result<()> {
        let stem = self
            .output()
            .strip_suffix(".png")
            .context("Expected a .png filename")?;
        ensure!(
            (1..=80).contains(&stem.len())
                && stem
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_')),
            "Invalid output filename"
        );
        let output = base.join(self.output());
        let (path, size) = match self {
            Self::Car { path, size, .. } | Self::Track { path, size, .. } => (path, *size),
        };
        ensure!((32..=512).contains(&size), "Size must be 32 to 512");
        ensure!(!path.as_os_str().is_empty(), "Missing input path");
        let path = base.join(path);
        let image = match self {
            Self::Car {
                index,
                model,
                primary_color,
                secondary_color,
                ..
            } => {
                let pack = car::decode_pack(&read_bounded(&path, car::MAX_PACK_BYTES)?)?;
                let car = pack.get(*index as usize).context("No such car index")?;
                car.validate_visual()?;
                if !matches!(model, Model::Sd)
                    && let Some(warning) = &car.hd_warning
                {
                    anyhow::bail!("Cannot load HD model: {warning}");
                }
                ensure!(
                    !matches!(model, Model::Hd) || car.hd.is_some(),
                    "Car has no embedded HD model"
                );
                let mut asset = Asset::from_definition(
                    car,
                    palette,
                    *index,
                    Livery {
                        primary: *primary_color,
                        secondary: *secondary_color,
                        helmet: None,
                    },
                )?;
                asset.set_hd_options(!matches!(model, Model::Sd), Default::default(), true);
                let image = asset.preview_image_sized([size as usize; 2]);
                DynamicImage::ImageRgba8(
                    RgbaImage::from_raw(size, size, image.data.context("Empty preview")?)
                        .context("Invalid car raster")?,
                )
            }
            Self::Track { view, .. } => {
                let track = track::Track::decode(&read_bounded(&path, track::MAX_SIZE)?)?;
                match view {
                    View::Map => DynamicImage::ImageRgb8(map(&track, palette, size)?),
                    View::Camera => {
                        let (view, payload) = visual::track_parts(
                            &track,
                            &path,
                            palette,
                            false,
                            visual::TrackUse::Preview,
                            0,
                            Some("off"),
                        )?;
                        renderer.render(
                            reverserally_core::track::Asset::decode(&view, &payload)?,
                            size,
                        )?
                    }
                }
            }
        };
        let mut png = Cursor::new(Vec::new());
        image.write_to(&mut png, ImageFormat::Png)?;
        file_publish::write_new(&output, png.get_ref())?;
        Ok(())
    }
}

fn map(track: &track::Track, palette: &Palette, size: u32) -> Result<RgbImage> {
    use terrain_data::{height_sample, height_scale, height_side, surface_side};
    let gr2 = track.gr2.is_some();
    let (mut colors, runtime, _) = visual::terrain_colors(palette, gr2)?;
    if gr2 {
        colors[0] = runtime[2];
        colors[1] = runtime[1];
        colors[12] = runtime[0];
    }
    // Light the height grid from the northwest, then interpolate onto the
    // authored landmap before filtering. Keep thin kerbs and dithering.
    let side = surface_side(track.land.len()) as u32;
    let n = height_side(&track.heights) as u32;
    let height =
        |x, y| height_sample(&track.heights, (y * n + x) as usize) * height_scale(&track.heights);
    let relief = image::ImageBuffer::from_fn(n, n, |x, y| {
        let rise = height((x + 1).min(n - 1), y) - height(x.saturating_sub(1), y)
            + height(x, (y + 1).min(n - 1))
            - height(x, y.saturating_sub(1));
        let shade = (1. + rise * n as f32 / f32::from(track.size) * 0.32).clamp(0.58, 1.32);
        image::LumaA([height(x, y) / 18., shade / 2.])
    });
    let relief = imageops::resize(&relief, side, side, imageops::FilterType::Triangle);
    let map = RgbImage::from_fn(side, side, |x, y| {
        let [h, light] = relief.get_pixel(x, y).0;
        if h * 18. < track.water_level() {
            return Rgb(palette.colors[122]);
        }
        let color = colors[track.land[(y * side + x) as usize] as usize];
        Rgb(color.map(|c| (f32::from(c) * light * 2.).round() as u8))
    });
    Ok(imageops::resize(
        &map,
        size,
        size,
        imageops::FilterType::Lanczos3,
    ))
}

pub fn run(args: &super::Args, path: &Path) -> Result<()> {
    let path = std::path::absolute(path)?;
    let base = path.parent().context("Manifest needs a folder")?;
    let manifest: Manifest = serde_json::from_slice(&read_bounded(&path, 256 * 1024)?)
        .with_context(|| format!("Invalid preview manifest {}", path.display()))?;
    ensure!(manifest.schema == 1, "Unsupported preview schema");
    ensure!(
        (1..=128).contains(&manifest.items.len()),
        "Expected 1 to 128 items"
    );
    let palette = preview_inputs::palette(
        &paths::data_directory(args.data_dir.as_deref())?,
        args.settings_file.as_deref(),
        args.palette.as_deref(),
        &paths::executable_directory()?,
    )?;
    let mut renderer = CameraExporter::default();
    let mut failed = false;
    let mut results = Vec::new();
    for item in manifest.items {
        let error = item
            .export(base, &palette, &mut renderer)
            .err()
            .map(|e| format!("{e:#}"));
        failed |= error.is_some();
        results.push(json!({"output":item.output(), "error":error}));
    }
    println!("{}", json!({"schema":1, "items":results}));
    ensure!(!failed, "One or more previews failed");
    Ok(())
}
