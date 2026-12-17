//! Track surface colours and incremental, linear-light mipmaps.
use bevy::{
    asset::RenderAssetUsages,
    image::{ImageSampler, ImageSamplerDescriptor},
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};
use reverserally_engine::terrain_data::surface_side;

type AuthoredPaint<'a> = Option<(&'a [u8], &'a [[u8; 3]])>;

fn material_color(id: u8, index: usize, colors: &[[u8; 3]], paint: AuthoredPaint<'_>) -> [u8; 3] {
    if let Some((land, palette)) = paint
        && let Some(channel) =
            reverserally_engine::terrain_data::gr2_paint_channel(land[index], id, true)
    {
        return palette[13 + channel];
    }
    colors[id as usize]
}

pub fn material_rgba(cells: &[u8], colors: &[[u8; 3]], paint: AuthoredPaint<'_>) -> Vec<u8> {
    cells
        .iter()
        .enumerate()
        .flat_map(|(i, &id)| {
            let [r, g, b] = material_color(id, i, colors, paint);
            [r, g, b, 255]
        })
        .collect()
}

pub fn texture(
    rgba: Vec<u8>,
    side: usize,
    nearest: bool,
    anisotropy: u16,
) -> (Image, Vec<Vec<Vec3>>) {
    let (rgba, mip_values) = if nearest {
        (rgba, Vec::new())
    } else {
        mip_chain_values(rgba, side)
    };
    let mip_levels = mip_values.len().max(1) as u32;
    let mut texture = Image::new_uninit(
        Extent3d {
            width: side as u32,
            height: side as u32,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    );
    texture.data = Some(rgba);
    texture.texture_descriptor.mip_level_count = mip_levels;
    texture.sampler = if nearest {
        ImageSampler::nearest()
    } else {
        ImageSampler::Descriptor(ImageSamplerDescriptor {
            anisotropy_clamp: anisotropy,
            ..ImageSamplerDescriptor::linear()
        })
    };
    (texture, mip_values)
}

pub fn mip_chain_values(base: Vec<u8>, mut side: usize) -> (Vec<u8>, Vec<Vec<Vec3>>) {
    assert!(side.is_power_of_two() && base.len() == side * side * 4);
    let mut pixels: Vec<Vec3> = base
        .as_chunks::<4>()
        .0
        .iter()
        .map(|p| {
            let c = Color::srgb_u8(p[0], p[1], p[2]).to_linear();
            Vec3::new(c.red, c.green, c.blue)
        })
        .collect();
    let mut bytes = base;
    let mut levels = vec![pixels.clone()];
    while side > 1 {
        let next_side = side / 2;
        let mut next = Vec::with_capacity(next_side * next_side);
        for y in 0..next_side {
            for x in 0..next_side {
                let i = 2 * (y * side + x);
                let c =
                    (pixels[i] + pixels[i + 1] + pixels[i + side] + pixels[i + side + 1]) * 0.25;
                next.push(c);
                bytes.extend_from_slice(&Color::linear_rgb(c.x, c.y, c.z).to_srgba().to_u8_array());
            }
        }
        pixels = next;
        side = next_side;
        levels.push(pixels.clone());
    }
    (bytes, levels)
}

/// A terrain texture's sRGB bytes, level zero followed by its mip chain, and
/// the linear colours each level was averaged from.
pub struct MipPixels<'a> {
    pub data: &'a mut [u8],
    pub mip_values: &'a mut [Vec<Vec3>],
}

pub fn update_material_indices(
    material: &(impl std::ops::Index<usize, Output = u8> + ?Sized),
    previous: &mut [u8],
    colors: &[[u8; 3]],
    pixels: MipPixels<'_>,
    mut changed: Vec<usize>,
    upload: Option<(&Handle<Image>, &crate::terrain_upload::Uploads)>,
    paint: AuthoredPaint<'_>,
) {
    let MipPixels { data, mip_values } = pixels;
    let to_linear = |[r, g, b]: [u8; 3]| {
        let c = Color::srgb_u8(r, g, b).to_linear();
        Vec3::new(c.red, c.green, c.blue)
    };
    let linear_palette = (paint.is_none() && !mip_values.is_empty())
        .then(|| colors.iter().copied().map(to_linear).collect::<Vec<_>>());
    changed.retain(|&index| {
        let new = material[index];
        previous[index] = new;
        let [r, g, b] = material_color(new, index, colors, paint);
        let pixel = &mut data[index * 4..index * 4 + 4];
        let rgba = [r, g, b, 255];
        if pixel == rgba {
            return false;
        }
        pixel.copy_from_slice(&rgba);
        if !mip_values.is_empty() {
            mip_values[0][index] = match &linear_palette {
                Some(linear) => linear[new as usize],
                None => to_linear([r, g, b]),
            };
        }
        true
    });
    if changed.is_empty() {
        return;
    }
    let mut side = surface_side(previous.len());
    if let Some((handle, uploads)) = upload {
        uploads.queue(handle, 0, side, &data[..side * side * 4], &changed);
    }
    let mut offset = side * side * 4;
    let mut upload_indices = Vec::new();
    for level in 1..mip_values.len() {
        let next_side = side / 2;
        for index in &mut changed {
            *index = (*index / side / 2) * next_side + (*index % side / 2);
        }
        changed.sort_unstable();
        changed.dedup();
        upload_indices.clear();
        changed.retain(|&index| {
            let i = (index / next_side * 2) * side + (index % next_side * 2);
            let pixels = &mip_values[level - 1];
            let c = (pixels[i] + pixels[i + 1] + pixels[i + side] + pixels[i + side + 1]) * 0.25;
            if mip_values[level][index] == c {
                return false;
            }
            mip_values[level][index] = c;
            let byte = offset + index * 4;
            let rgba = Color::linear_rgb(c.x, c.y, c.z).to_srgba().to_u8_array();
            if data[byte..byte + 4] != rgba {
                data[byte..byte + 4].copy_from_slice(&rgba);
                if upload.is_some() {
                    upload_indices.push(index);
                }
            }
            // A sub-byte change still contributes to the average at the next level.
            true
        });
        if changed.is_empty() {
            break;
        }
        if let Some((handle, uploads)) = upload
            && !upload_indices.is_empty()
        {
            uploads.queue(
                handle,
                level,
                next_side,
                &data[offset..offset + next_side * next_side * 4],
                &upload_indices,
            );
        }
        side = next_side;
        offset += side * side * 4;
    }
}
