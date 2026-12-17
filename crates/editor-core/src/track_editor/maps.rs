//! Native map interchange, with bounded decoding and explicit precision rules.
use super::{Document, Format, HEIGHT_SIDE, SURFACE_COLORS, SURFACE_SIDE, publish_bytes, trk};
use anyhow::{Context, Result, bail, ensure};
use image::{DynamicImage, GenericImageView, ImageFormat};
use std::{io::Cursor, path::Path, sync::Arc};

pub const FILE_LIMIT: usize = 32 * 1024 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MapFormat {
    Surface,
    Height,
    HeightFloat,
}
impl MapFormat {
    pub fn extension(self) -> &'static str {
        if self == Self::HeightFloat {
            "f32"
        } else {
            "png"
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Self::Surface => "surface map",
            Self::Height => "heightmap",
            Self::HeightFloat => "lossless heightmap",
        }
    }
    fn side(self, gr1: bool) -> usize {
        match (self == Self::Surface, gr1) {
            (true, false) => SURFACE_SIDE,
            (false, false) => HEIGHT_SIDE,
            (true, true) => trk::SURFACE_SIDE,
            (false, true) => trk::HEIGHT_SIDE,
        }
    }
}

pub struct ImportedMap {
    gr1: bool,
    surface: bool,
    bytes: Vec<u8>,
    pub mapped_pixels: usize,
}
impl ImportedMap {
    /// Replace one map, keeping every other part of the document.
    pub fn apply(self, document: &mut Document) -> Result<()> {
        ensure!(
            self.gr1 == document.is_gr1(),
            "The map was read for a different track format"
        );
        match &mut document.0 {
            Format::Gr2(d) => d.sections[if self.surface { 7 } else { 8 }] = Arc::new(self.bytes),
            Format::Gr1(d) if self.surface => d.set_land(self.bytes),
            Format::Gr1(d) => d.set_heights(self.bytes),
        }
        Ok(())
    }
}

/// Read a map for a GR2 document. Rows are native +Z downward, columns +X rightward.
pub fn decode(bytes: &[u8], format: MapFormat, nearest_colors: bool) -> Result<ImportedMap> {
    decode_for(bytes, format, false, nearest_colors)
}

/// Rows are native +Z downward, columns +X rightward, exactly as in the 2D view.
/// GR1 documents use 512² surface maps and 64² 8-bit heightmaps.
pub fn decode_for(
    bytes: &[u8],
    format: MapFormat,
    gr1: bool,
    nearest_colors: bool,
) -> Result<ImportedMap> {
    ensure!(
        bytes.len() <= FILE_LIMIT,
        "Map file exceeds the 32 MiB limit"
    );
    if format == MapFormat::HeightFloat {
        ensure!(
            !gr1,
            "GR1 heights are whole bytes; import the PNG heightmap instead"
        );
        ensure!(
            bytes.len() == HEIGHT_SIDE * HEIGHT_SIDE * 4,
            "Float heightmap must contain exactly 256 × 256 little-endian float32 samples (262144 bytes), without a header"
        );
        for (i, sample) in bytes.as_chunks::<4>().0.iter().enumerate() {
            let v = f32::from_le_bytes(*sample);
            ensure!(
                v.is_finite() && (0. ..=1.).contains(&v),
                "Invalid height at ({}, {}): expected a finite value from 0 to 1",
                i % HEIGHT_SIDE,
                i / HEIGHT_SIDE
            );
        }
        return Ok(ImportedMap {
            gr1,
            surface: false,
            bytes: bytes.to_vec(),
            mapped_pixels: 0,
        });
    }
    let image_format = image::guess_format(bytes).context("Expected a PNG or BMP image")?;
    ensure!(
        matches!(image_format, ImageFormat::Png | ImageFormat::Bmp),
        "Use a lossless PNG or BMP image"
    );
    let side = format.side(gr1) as u32;
    let reader = || {
        let mut reader = image::ImageReader::with_format(Cursor::new(bytes), image_format);
        let mut limits = image::Limits::default();
        limits.max_image_width = Some(side);
        limits.max_image_height = Some(side);
        limits.max_alloc = Some(64 * 1024 * 1024);
        reader.limits(limits);
        reader
    };
    let dimensions = reader().into_dimensions()?;
    ensure!(
        dimensions == (side, side),
        "{} must be exactly {side} × {side} pixels; received {} × {}. Resize explicitly in your image editor.",
        format.name(),
        dimensions.0,
        dimensions.1
    );
    let image = reader().decode().context("Could not decode map image")?;
    ensure!(
        image.dimensions() == (side, side),
        "Decoded map dimensions changed"
    );
    if format == MapFormat::Surface {
        decode_surface(image, gr1, nearest_colors)
    } else {
        decode_height(image, gr1)
    }
}

fn decode_surface(image: DynamicImage, gr1: bool, nearest: bool) -> Result<ImportedMap> {
    // GR1 reserved IDs read back exactly, but nearest-colour matching never picks them.
    let (colors, paintable): (&[[u8; 3]], usize) = if gr1 {
        (&trk::SURFACE_COLORS, usize::from(trk::PAINTABLE))
    } else {
        (&SURFACE_COLORS, SURFACE_COLORS.len())
    };
    ensure!(
        image.color().bits_per_pixel() / u16::from(image.color().channel_count()) == 8,
        "Surface maps require 8-bit RGB colours; export or convert to RGB8 first"
    );
    let image = image.into_rgba8();
    let mut bytes = Vec::with_capacity(image.len() / 4);
    let mut mapped_pixels = 0;
    // Cache colour matches: most surface images contain very few unique colours.
    let mut cache = std::collections::HashMap::new();
    for (x, z, pixel) in image.enumerate_pixels() {
        let [r, g, b, alpha] = pixel.0;
        ensure!(
            alpha == 255,
            "Transparent surface pixel at ({x}, {z}); flatten the image first"
        );
        let rgb = [r, g, b];
        let (id, mapped) = if let Some(&entry) = cache.get(&rgb) {
            entry
        } else {
            let exact = colors.iter().position(|color| *color == rgb);
            let id = if let Some(id) = exact {
                id
            } else {
                ensure!(
                    nearest,
                    "Unknown surface colour #{r:02X}{g:02X}{b:02X} at ({x}, {z}). Use the editor palette or enable nearest-colour matching."
                );
                colors[..paintable]
                    .iter()
                    .enumerate()
                    .min_by_key(|(_, color)| {
                        (0..3)
                            .map(|i| (i32::from(rgb[i]) - i32::from(color[i])).pow(2))
                            .sum::<i32>()
                    })
                    .unwrap()
                    .0
            };
            let entry = (id as u8, exact.is_none());
            // Bound auxiliary memory even for photographic inputs.
            if cache.len() < 4096 {
                cache.insert(rgb, entry);
            }
            entry
        };
        bytes.push(id);
        mapped_pixels += usize::from(mapped);
    }
    Ok(ImportedMap {
        gr1,
        surface: true,
        bytes,
        mapped_pixels,
    })
}

fn decode_height(image: DynamicImage, gr1: bool) -> Result<ImportedMap> {
    let image = image.into_rgba16();
    let mut bytes = Vec::with_capacity(image.len());
    for (x, z, pixel) in image.enumerate_pixels() {
        let [r, g, b, alpha] = pixel.0;
        ensure!(
            alpha == u16::MAX,
            "Transparent height pixel at ({x}, {z}); flatten the image first"
        );
        ensure!(
            r == g && g == b,
            "Heightmap must be grayscale; coloured pixel at ({x}, {z})"
        );
        if gr1 {
            // 8-bit samples widen by 257, so they read back exactly.
            bytes.push((f32::from(r) / 257.).round() as u8);
        } else {
            bytes.extend((f32::from(r) / 65535.).to_le_bytes());
        }
    }
    Ok(ImportedMap {
        gr1,
        surface: false,
        bytes,
        mapped_pixels: 0,
    })
}

pub fn encode(document: &Document, format: MapFormat) -> Result<Vec<u8>> {
    let d = match &document.0 {
        Format::Gr2(d) => d,
        Format::Gr1(d) => return encode_gr1(d, format),
    };
    if format == MapFormat::HeightFloat {
        return Ok(d.sections[8].as_ref().clone());
    }
    let image = match format {
        MapFormat::Surface => {
            let rgb = d.sections[7]
                .iter()
                .flat_map(|&id| SURFACE_COLORS[id as usize])
                .collect();
            DynamicImage::ImageRgb8(
                image::RgbImage::from_raw(SURFACE_SIDE as u32, SURFACE_SIDE as u32, rgb)
                    .expect("validated surface map size"),
            )
        }
        MapFormat::Height => {
            let values = d.sections[8]
                .as_chunks::<4>()
                .0
                .iter()
                .map(|b| (f32::from_le_bytes(*b) * 65535.).round() as u16)
                .collect();
            DynamicImage::ImageLuma16(
                image::ImageBuffer::from_raw(HEIGHT_SIDE as u32, HEIGHT_SIDE as u32, values)
                    .expect("validated height map size"),
            )
        }
        MapFormat::HeightFloat => unreachable!(),
    };
    png(&image)
}

fn encode_gr1(document: &trk::Trk, format: MapFormat) -> Result<Vec<u8>> {
    let image = match format {
        MapFormat::Surface => {
            let side = trk::SURFACE_SIDE as u32;
            let rgb = document
                .land()
                .iter()
                .flat_map(|&id| trk::SURFACE_COLORS[usize::from(id)])
                .collect();
            DynamicImage::ImageRgb8(
                image::RgbImage::from_raw(side, side, rgb).expect("validated surface map size"),
            )
        }
        MapFormat::Height => {
            let side = trk::HEIGHT_SIDE as u32;
            DynamicImage::ImageLuma8(
                image::GrayImage::from_raw(side, side, document.heights().to_vec())
                    .expect("validated height map size"),
            )
        }
        MapFormat::HeightFloat => bail!("GR1 heights are whole bytes; export the PNG heightmap"),
    };
    png(&image)
}

fn png(image: &DynamicImage) -> Result<Vec<u8>> {
    let mut bytes = Cursor::new(Vec::new());
    image.write_to(&mut bytes, ImageFormat::Png)?;
    Ok(bytes.into_inner())
}

pub fn export(
    document: &Document,
    format: MapFormat,
    path: &Path,
    expected: Option<&[u8]>,
) -> Result<()> {
    if !path
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case(format.extension()))
    {
        bail!(
            "Export {} with a .{} extension",
            format.name(),
            format.extension()
        );
    }
    let bytes = encode(document, format)?;
    // Check our complete output before publication, without mutating the track.
    decode_for(&bytes, format, document.is_gr1(), false)?;
    publish_bytes(path, &bytes, expected, FILE_LIMIT)
}

#[cfg(test)]
mod tests;
