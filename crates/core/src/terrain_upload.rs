//! Sparse terrain texture writes. CPU images remain complete for rebuilds/tests;
//! normal driving updates existing GPU textures without extracting whole images.
use bevy::{
    prelude::*,
    render::{
        Extract, ExtractSchedule, Render, RenderApp, RenderSystems,
        render_asset::RenderAssets,
        render_resource::{
            Extent3d, Origin3d, TexelCopyBufferLayout, TexelCopyTextureInfo, TextureAspect,
        },
        renderer::RenderQueue,
        texture::GpuImage,
    },
};
use std::sync::Mutex;

#[derive(Resource, Default)]
pub struct Uploads(Mutex<Vec<Patch>>);

struct Patch {
    image: Handle<Image>,
    mip: u32,
    origin: Origin3d,
    extent: Extent3d,
    bytes: Vec<u8>,
}

impl Uploads {
    pub fn queue(
        &self,
        image: &Handle<Image>,
        mip: usize,
        side: usize,
        data: &[u8],
        indices: &[usize],
    ) {
        let mut pending = self.0.lock().unwrap();
        for [x, y, width, height] in regions(side, indices) {
            let mut bytes = Vec::with_capacity(width * height * 4);
            for row in y..y + height {
                let start = (row * side + x) * 4;
                bytes.extend_from_slice(&data[start..start + width * 4]);
            }
            pending.push(Patch {
                image: image.clone(),
                mip: mip as u32,
                origin: Origin3d {
                    x: x as u32,
                    y: y as u32,
                    z: 0,
                },
                extent: Extent3d {
                    width: width as u32,
                    height: height as u32,
                    depth_or_array_layers: 1,
                },
                bytes,
            });
        }
    }
}

// Coalesce neighboring 32-pixel tiles into row runs. Distant cars must not turn
// a few tyre marks into a full-map bounding rectangle. Dense resets use one copy.
fn regions(side: usize, indices: &[usize]) -> Vec<[usize; 4]> {
    if indices.is_empty() {
        return Vec::new();
    }
    if indices.len() > side * side / 16 {
        return vec![[0, 0, side, side]];
    }
    let tile = side.min(32);
    let columns = side.div_ceil(tile);
    let mut tiles: Vec<_> = indices
        .iter()
        .map(|&i| (i / side / tile) * columns + i % side / tile)
        .collect();
    tiles.sort_unstable();
    tiles.dedup();
    let mut result = Vec::new();
    let mut at = 0;
    while at < tiles.len() {
        let first = tiles[at];
        let mut last = first;
        at += 1;
        while at < tiles.len() && tiles[at] == last + 1 && tiles[at] / columns == first / columns {
            last = tiles[at];
            at += 1;
        }
        let x = first % columns * tile;
        let y = first / columns * tile;
        result.push([
            x,
            y,
            ((last % columns + 1) * tile).min(side) - x,
            tile.min(side - y),
        ]);
    }
    result
}

#[derive(Resource, Default)]
struct Pending(Vec<Patch>);

pub fn configure(app: &mut App) {
    if app.get_sub_app(RenderApp).is_none() {
        return;
    }
    app.init_resource::<Uploads>();
    app.sub_app_mut(RenderApp)
        .init_resource::<Pending>()
        .add_systems(ExtractSchedule, extract)
        .add_systems(Render, upload.in_set(RenderSystems::PrepareResources));
}

fn extract(source: Extract<Res<Uploads>>, mut pending: ResMut<Pending>) {
    pending.0.append(&mut source.0.lock().unwrap());
}

fn upload(
    mut pending: ResMut<Pending>,
    images: Res<RenderAssets<GpuImage>>,
    queue: Res<RenderQueue>,
) {
    #[cfg(feature = "ai-profile")]
    let _profile = reverserally_engine::ai_profile::RenderScope::new(
        "terrain_gpu_upload",
        Some(pending.0.len()),
    );
    // Retain writes until initial image preparation has completed. Handles keep
    // their assets alive, including across palette replacement and scene unload.
    pending.0.retain(|patch| {
        let Some(image) = images.get(&patch.image) else {
            return true;
        };
        queue.write_texture(
            TexelCopyTextureInfo {
                texture: &image.texture,
                mip_level: patch.mip,
                origin: patch.origin,
                aspect: TextureAspect::All,
            },
            &patch.bytes,
            TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(patch.extent.width * 4),
                rows_per_image: Some(patch.extent.height),
            },
            patch.extent,
        );
        false
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "requires GPU; verifies sparse writes by reading every mip back"]
    fn gpu_sparse_writes_keep_texture_identity_and_all_mip_bytes() {
        use bevy::{
            asset::RenderAssetUsages,
            render::{render_resource::*, renderer::RenderDevice},
        };
        let mut app = App::new();
        app.add_plugins(
            reverserally_visual::graphics_plugins::GraphicsPlugins
                .build()
                .disable::<bevy::winit::WinitPlugin>()
                .disable::<bevy::audio::AudioPlugin>()
                .disable::<bevy::render::pipelined_rendering::PipelinedRenderingPlugin>()
                .set(WindowPlugin {
                    primary_window: None,
                    ..default()
                }),
        );
        configure(&mut app);
        app.finish();
        app.cleanup();
        let mut image = Image::new_uninit(
            Extent3d {
                width: 64,
                height: 64,
                depth_or_array_layers: 1,
            },
            TextureDimension::D2,
            TextureFormat::Rgba8Unorm,
            RenderAssetUsages::default(),
        );
        image.texture_descriptor.mip_level_count = 7;
        image.texture_descriptor.usage |= TextureUsages::COPY_SRC;
        image.data = Some(vec![0; (0..7).map(|m| (64 >> m) * (64 >> m) * 4).sum()]);
        let handle = app.world_mut().resource_mut::<Assets<Image>>().add(image);
        for _ in 0..4 {
            app.update();
        }
        let texture_id = app
            .sub_app(RenderApp)
            .world()
            .resource::<RenderAssets<GpuImage>>()
            .get(&handle)
            .unwrap()
            .texture
            .id();
        let mut expected = Vec::new();
        for mip in 0..7 {
            let side = 64 >> mip;
            let mut bytes = vec![0; side * side * 4];
            let indices = [0, side - 1, side * side - 1];
            for &i in &indices {
                bytes[i * 4..i * 4 + 4].copy_from_slice(&[mip as u8 + 10, 23, 71, 255]);
            }
            app.world()
                .resource::<Uploads>()
                .queue(&handle, mip, side, &bytes, &indices);
            expected.push(bytes);
        }
        app.update();
        let render = app.sub_app(RenderApp).world();
        assert!(render.resource::<Pending>().0.is_empty());
        let image = render
            .resource::<RenderAssets<GpuImage>>()
            .get(&handle)
            .unwrap();
        assert_eq!(image.texture.id(), texture_id);
        let device = app.world().resource::<RenderDevice>();
        let queue = app.world().resource::<RenderQueue>();
        for (mip, expected) in expected.iter().enumerate() {
            let side = 64 >> mip;
            let pitch = 256;
            let buffer = device.create_buffer(&BufferDescriptor {
                label: Some("terrain mip correctness readback"),
                size: (pitch * side) as u64,
                usage: BufferUsages::COPY_DST | BufferUsages::MAP_READ,
                mapped_at_creation: false,
            });
            let mut encoder = device.create_command_encoder(&CommandEncoderDescriptor::default());
            encoder.copy_texture_to_buffer(
                TexelCopyTextureInfo {
                    texture: &image.texture,
                    mip_level: mip as u32,
                    origin: Origin3d::ZERO,
                    aspect: TextureAspect::All,
                },
                TexelCopyBufferInfo {
                    buffer: &buffer,
                    layout: TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some(pitch as u32),
                        rows_per_image: Some(side as u32),
                    },
                },
                Extent3d {
                    width: side as u32,
                    height: side as u32,
                    depth_or_array_layers: 1,
                },
            );
            queue.submit([encoder.finish()]);
            let (tx, rx) = std::sync::mpsc::channel();
            buffer.slice(..).map_async(MapMode::Read, move |result| {
                tx.send(result).unwrap();
            });
            device
                .poll(PollType::Wait {
                    submission_index: None,
                    timeout: Some(std::time::Duration::from_secs(30)),
                })
                .unwrap();
            rx.recv().unwrap().unwrap();
            let data = buffer.slice(..).get_mapped_range();
            for row in 0..side {
                assert_eq!(
                    &data[row * pitch..row * pitch + side * 4],
                    &expected[row * side * 4..(row + 1) * side * 4],
                    "mip {mip} row {row}"
                );
            }
        }
    }

    #[test]
    fn reconstructed_surface_sparse_and_dense_uploads_match_complete_images() {
        use crate::ground_surface::{CellChanges, SurfaceLayer, SurfaceSource};
        let side = 16;
        let mut authored = vec![0; side * side];
        authored[136] = 9;
        let mut initial = vec![2; side * side];
        initial[136] = 28;
        let mut coverage = vec![0; side * side * 16 * 16];
        for y in 0..side * 4 {
            for x in 0..side * 4 {
                coverage[(y * side * 4 + x) * 16 + authored[y / 4 * side + x / 4] as usize] = 255;
            }
        }
        let colors: Vec<_> = (0..48).map(|i| [i * 5, i * 3, i * 2]).collect();
        let mut images = Assets::<Image>::default();
        let mut layer = SurfaceLayer::new(
            crate::graphics::TerrainFilter::Classic,
            side,
            SurfaceSource {
                cells: &initial,
                authored: &authored,
                initial: &initial,
                colors: &colors,
                mark_colors: &colors,
                runtime: true,
            },
            &mut images,
        )
        .with_prepared_materials(
            &authored,
            std::sync::Arc::new(coverage),
            &colors[..16],
            &colors,
            true,
            &mut images,
        );
        let (base, paint, skids) = layer.textures();
        let handles = [base, paint, skids, layer.paint_delta()];
        let mut destinations: Vec<_> = handles
            .iter()
            .map(|h| images.get(h).unwrap().data.clone().unwrap())
            .collect();
        let uploads = Uploads::default();
        let mut sparse = initial.clone();
        sparse[136] = 43;
        sparse[120] = 7;
        let dense = vec![43; initial.len()];
        let indices: Vec<_> = (0..initial.len()).collect();
        let mut previous = initial.clone();
        for cells in [&sparse, &dense, &initial] {
            assert!(layer.update_changed(
                CellChanges {
                    cells,
                    previous: &previous,
                    indices: &indices
                },
                &authored,
                &colors,
                &mut images,
                Some(&uploads)
            ));
            let patches = std::mem::take(&mut *uploads.0.lock().unwrap());
            assert!(!patches.is_empty());
            for patch in patches {
                // Low-resolution internal fields need not be material bindings.
                let Some(index) = handles.iter().position(|h| h == &patch.image) else {
                    continue;
                };
                let image = images.get(&patch.image).unwrap();
                let mip_side = image.width() as usize >> patch.mip;
                let offset: usize = (0..patch.mip)
                    .map(|m| (image.width() as usize >> m).pow(2) * 4)
                    .sum();
                for (row, bytes) in patch
                    .bytes
                    .chunks_exact(patch.extent.width as usize * 4)
                    .enumerate()
                {
                    let start = offset
                        + ((patch.origin.y as usize + row) * mip_side + patch.origin.x as usize)
                            * 4;
                    destinations[index][start..start + bytes.len()].copy_from_slice(bytes);
                }
            }
            for (handle, destination) in handles.iter().zip(&destinations) {
                assert_eq!(
                    destination,
                    images.get(handle).unwrap().data.as_ref().unwrap()
                );
            }
            previous = cells.clone();
        }
    }
}
