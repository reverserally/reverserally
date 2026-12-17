//! Palette-index dithering for GR1 Classic terrain, independent of world RNG.
use bevy::{asset::RenderAssetUsages, prelude::*, render::render_resource::*};

// Display calibration of the recovered shade ramps. GR1's initial raster has
// different family distributions; this is not its camera-dependent rasterizer.
fn illumination(id: usize) -> f32 {
    match id {
        8..=11 => 0.20,
        1..=7 => 0.39,
        12..=19 => 0.36,
        20..=23 => 0.30,
        24..=27 => 0.28,
        40..=47 => 0.27,
        _ => 0.38,
    }
}

/// RGB is the expected linear display colour; W is the unrounded palette index.
/// The colour fields and fine dither use the same expectation.
pub fn ramps(colors: &[[u8; 3]]) -> [Vec4; 48] {
    let table: serde_json::Value = serde_json::from_str(include_str!(
        "../../../resources/terrain/material-ramps.json"
    ))
    .expect("bundled gravel palette is JSON");
    let light: Vec<u8> =
        serde_json::from_value(table["light"].clone()).expect("bundled light gravel ramp");
    let dark: Vec<u8> =
        serde_json::from_value(table["dark"].clone()).expect("bundled dark gravel ramp");
    std::array::from_fn(|id| {
        let shade =
            f32::from(dark[id]) + (f32::from(light[id]) - f32::from(dark[id])) * illumination(id);
        let (start, width) = if id < 40 {
            // Include neighbours even when the reference lands on an integer.
            // A fixed renderer reference lacks GR1's per-pixel illumination.
            (shade - 0.25, 1.5)
        } else {
            (shade - 1., 3.)
        };
        let mut mean = Vec3::ZERO;
        for index in start.floor() as i32..(start + width).ceil() as i32 {
            let weight = ((index as f32 + 1.).min(start + width) - (index as f32).max(start))
                .max(0.)
                / width;
            let [r, g, b] = colors[index.clamp(0, 255) as usize];
            let c = Color::srgb_u8(r, g, b).to_linear();
            mean += Vec3::new(c.red, c.green, c.blue) * weight;
        }
        mean.extend(shade)
    })
}

/// Unfiltered display colours, including grey loose material over every base.
/// Their linear-light mips retain coverage when the source becomes subpixel.
pub fn colors(palette: &[[u8; 3]]) -> Vec<[u8; 3]> {
    ramps(palette)
        .iter()
        .map(|c| {
            let [r, g, b, _] = Color::linear_rgb(c.x, c.y, c.z).to_srgba().to_u8_array();
            [r, g, b]
        })
        .collect()
}

pub fn texture(colors: &[[u8; 3]]) -> Image {
    Image::new(
        Extent3d {
            width: 256,
            height: 1,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        colors
            .iter()
            .flat_map(|&[r, g, b]| [r, g, b, 255])
            .collect(),
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    )
}
