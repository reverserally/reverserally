//! Read-only water atlas uploads. Rain changes uniforms; traffic uploads dirty
//! tiles only. Palette replacement, seeks and new sessions rebuild from state.
use crate::ground_material::{GroundDetail, GroundMaterial};
use crate::simulation::Simulation;
use bevy::prelude::*;
use bevy::{
    asset::RenderAssetUsages,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};
use reverserally_engine::local_water::LocalWater;

#[derive(Component)]
pub struct GlobalWaterDeck;

type Decks<'w, 's> = Query<
    'w,
    's,
    (
        Entity,
        &'static Mesh3d,
        Option<&'static MeshMaterial3d<StandardMaterial>>,
        Option<&'static MeshMaterial3d<crate::scenery::stand_lighting::StandMaterial>>,
    ),
    With<GlobalWaterDeck>,
>;

/// Water decks still waiting for the ground's water material, the materials
/// they carry until then and the meshes that gain its UVs.
#[derive(bevy::ecs::system::SystemParam)]
pub struct WaterDecks<'w, 's> {
    decks: Decks<'w, 's>,
    standard: Res<'w, Assets<StandardMaterial>>,
    stands: Res<'w, Assets<crate::scenery::stand_lighting::StandMaterial>>,
    meshes: ResMut<'w, Assets<Mesh>>,
}

#[derive(Default)]
pub struct Atlas {
    previous: Option<LocalWater>,
    cells: Handle<Image>,
    material: Handle<Image>,
    land: Vec<u8>,
    land_revision: u64,
    track: String,
}

pub fn empty(images: &mut Assets<Image>) -> Handle<Image> {
    images.add(image(1, vec![0; 4], TextureFormat::R32Float))
}
fn image(side: usize, data: Vec<u8>, format: TextureFormat) -> Image {
    Image::new(
        Extent3d {
            width: side as u32,
            height: side as u32,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        data,
        format,
        RenderAssetUsages::default(),
    )
}

pub fn update(
    mut commands: Commands,
    sim: NonSend<Simulation>,
    mut atlas: Local<Atlas>,
    mut images: ResMut<Assets<Image>>,
    mut ground: ResMut<Assets<GroundMaterial>>,
    decks: WaterDecks<'_, '_>,
    uploads: Option<Res<crate::terrain_upload::Uploads>>,
) {
    #[cfg(feature = "ai-profile")]
    let _profile = reverserally_engine::ai_profile::CpuScope::new("water_atlas");
    let Some(water) = sim.bridge.local_water() else {
        return;
    };
    let Some(terrain) = &sim.bridge.terrain else {
        return;
    };
    let track = sim.log.launch.track.file_sha256.as_str();
    let reset = atlas.track != track
        || atlas.previous.as_ref().is_none_or(|p| p.grid != water.grid)
        || !images.contains(&atlas.cells)
        || atlas.land.len() != terrain.cells.len()
        || terrain.revision < atlas.land_revision;
    if reset {
        atlas.track = track.to_owned();
        atlas.cells = images.add(image(256, vec![0; 256 * 256 * 4], TextureFormat::R32Float));
        atlas.material = images.add(image(
            terrain.cells.len().isqrt(),
            vec![0; terrain.cells.len() * 4],
            TextureFormat::Rgba8Unorm,
        ));
        atlas.land = vec![255; terrain.cells.len()];
        atlas.previous = None;
    }
    let changed = water.changed_cells(atlas.previous.as_ref());
    if !changed.is_empty() {
        let img = if uploads.is_some() {
            images.get_mut_untracked(&atlas.cells).unwrap()
        } else {
            images.get_mut(&atlas.cells).unwrap().into_inner()
        };
        let data = img.data.as_mut().unwrap();
        for &i in &changed {
            data[i * 4..i * 4 + 4].copy_from_slice(&(water.threshold(i) as f32).to_le_bytes());
        }
        if let Some(uploads) = &uploads {
            uploads.queue(&atlas.cells, 0, 256, data, &changed);
        }
    }
    let land_changes = if reset {
        (0..terrain.cells.len()).collect()
    } else {
        terrain.changed_indices(atlas.land_revision, &atlas.land)
    };
    atlas.land_revision = terrain.revision;
    if !land_changes.is_empty() {
        let img = if uploads.is_some() {
            images.get_mut_untracked(&atlas.material).unwrap()
        } else {
            images.get_mut(&atlas.material).unwrap().into_inner()
        };
        let data = img.data.as_mut().unwrap();
        for &i in &land_changes {
            data[i * 4] = terrain.cells[i];
            atlas.land[i] = terrain.cells[i];
        }
        if let Some(uploads) = &uploads {
            uploads.queue(
                &atlas.material,
                0,
                terrain.cells.len().isqrt(),
                data,
                &land_changes,
            );
        }
    }
    atlas.previous = Some(water.clone());
    let ids: Vec<_> = ground
        .iter()
        .filter_map(|(id, m)| {
            let e = &m.extension;
            (e.water_cells != atlas.cells
                || e.water_material != atlas.material
                || e.wetness.x != sim.current.weather.wetness
                || e.wetness.y != water.rain as f32
                || e.wetness.z != reverserally_engine::local_water::MAX_DRYING
                || e.wetness.w == 0.)
                .then_some(id)
        })
        .collect();
    for id in ids {
        let mut m = ground.get_mut(id).unwrap();
        let e = &mut m.extension;
        e.water_cells = atlas.cells.clone();
        e.water_material = atlas.material.clone();
        e.wetness.x = sim.current.weather.wetness;
        e.wetness.y = water.rain as f32;
        e.wetness.z = reverserally_engine::local_water::MAX_DRYING;
        if e.water_grid.w >= 0. {
            e.water_grid = Vec4::new(0., 0., water.grid.size, 256.);
            e.wetness.w = 1.;
        }
    }
    let Some(template) = ground
        .iter()
        .find(|(_, m)| m.extension.water_grid.w > 0.)
        .map(|(_, m)| m.extension.clone())
    else {
        return;
    };
    let WaterDecks {
        decks,
        standard,
        stands,
        mut meshes,
    } = decks;
    for (entity, handle, material, cached) in &decks {
        let Some(mut mesh) = meshes.get_mut(&handle.0) else {
            continue;
        };
        let base = material
            .and_then(|m| standard.get(&m.0))
            .or_else(|| cached.and_then(|m| stands.get(&m.0)).map(|m| &m.base));
        let Some(base) = base else {
            continue;
        };
        let count = mesh.count_vertices();
        if cached.is_none() {
            mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, vec![[0_f32; 2]; count]);
        }
        let mut detail: GroundDetail = template.clone();
        detail.strength = Vec4::ZERO;
        // Preserve cached vertex channels on illuminated decks. Other decks use
        // synthetic UVs; neither samples the terrain's illumination texture.
        detail.scenery_light = if cached.is_some() {
            Vec4::new(0., 1., 1., 0.)
        } else {
            Vec4::ZERO
        };
        detail.water_grid.w = -1.;
        commands
            .entity(entity)
            .remove::<MeshMaterial3d<StandardMaterial>>()
            .remove::<MeshMaterial3d<crate::scenery::stand_lighting::StandMaterial>>()
            .remove::<GlobalWaterDeck>()
            .insert((
                MeshMaterial3d(ground.add(GroundMaterial {
                    base: base.clone(),
                    extension: detail,
                })),
                crate::light_fade::Faded,
            ));
    }
}
