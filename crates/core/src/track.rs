//! Visual terrain only. Height sampling changes presentation, never kernel state.
use crate::ground_material::{GroundDetail, GroundMaterial};
use anyhow::{Result, ensure};
use bevy::{
    asset::RenderAssetUsages,
    mesh::PrimitiveTopology,
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};
use reverserally_engine::assets::visual::{Payload, TrackView};
use reverserally_engine::terrain_data::{
    height_sample, height_scale, height_side, surface_side, valid_surface_len, validate_heights,
};
use serde::Deserialize;
use std::collections::BTreeMap;

mod pixels;
#[cfg(test)]
use bevy::image::ImageSampler;
use pixels::material_rgba;
pub use pixels::{MipPixels, mip_chain_values, update_material_indices};

const BOUNDARY_WALL_HEIGHT: f32 = 1.2;
const BOUNDARY_WALL_WIDTH: f32 = 0.8;

#[derive(Deserialize)]
pub struct Start {
    pub position: [f32; 2],
    pub heading: f32,
}

/// Authored object kind and style (GR2 auxiliary byte), and where it stands
/// in world metres.
#[derive(Deserialize)]
pub struct Placement {
    pub kind: u8,
    #[serde(default)]
    pub auxiliary: u8,
    #[serde(default)]
    pub position: [f32; 2],
    #[serde(default)]
    pub heading: f32,
}

#[derive(Deserialize)]
pub struct Asset {
    #[serde(default)]
    pub gr1_moving_styles: BTreeMap<usize, u8>,
    /// Grid slots first, as in the track file.
    #[serde(default)]
    pub objects: Vec<Placement>,
    #[serde(skip)]
    pub surroundings: Option<Box<crate::surroundings::Prepared>>,
    #[serde(skip)]
    pub preview_material: Option<Vec<u8>>,
    #[serde(skip)]
    pub reconstructed: Option<std::sync::Arc<Vec<u8>>>,
    #[serde(skip)]
    pub reconstruction_notice: Option<String>,
    /// A race's ground, prepared on the loading worker for these colours.
    #[serde(skip)]
    pub race_surface: Option<PreparedSurface>,
    /// The race's starting material before any driving, from its seed.
    #[serde(skip)]
    pub pristine: Option<Vec<u8>>,
    pub name: String,
    pub world_size: f32,
    pub view_angle: i16,
    pub view_rotation: i16,
    pub original_zoom: u8,
    pub camera_height: u8,
    pub ai_line: Vec<[u16; 2]>,
    pub water_level: f32,
    /// From the launch payload, not the view's JSON.
    #[serde(skip)]
    pub landmap: Vec<u8>,
    #[serde(skip)]
    pub heights: Vec<u8>,
    pub land_colors: Vec<[u8; 3]>,
    pub runtime_colors: Vec<[u8; 3]>,
    pub runtime_mark_colors: Vec<[u8; 3]>,
    pub water_color: [u8; 3],
    pub starts: Vec<Start>,
    pub omitted_objects: BTreeMap<String, usize>,
    pub unknown_land_ids: Vec<u8>,
    #[serde(deserialize_with = "Option::deserialize")]
    pub scenery: Option<crate::scenery::Asset>,
    pub collision_scenery_visible: bool,
}

/// Read a track view carrying its own payload, as previews store it.
pub fn deserialize_view<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> std::result::Result<Asset, D::Error> {
    Asset::from_view(<serde_json::Value as serde::Deserialize>::deserialize(
        deserializer,
    )?)
    .map_err(serde::de::Error::custom)
}

#[derive(Resource)]
pub struct View {
    pub asset: Option<Asset>,
    pub pristine: Option<Vec<u8>>,
}

/// Entities replaced together when the presentation palette changes.
#[derive(Component)]
pub struct PaletteGeometry;

/// The drawn wall around the track square; hiding it leaves contacts alone.
#[derive(Component)]
pub struct BoundaryWall;

/// Scenery and terrain that cast shadow-map shadows only with Full scenery
/// shadows; the sun may still render a map for Full car shadows.
#[derive(Component)]
pub struct SceneryCaster;

fn cast_scenery(commands: &mut Commands, entity: Entity, graphics: &crate::graphics::Settings) {
    let mut entity = commands.entity(entity);
    entity.insert(SceneryCaster);
    if graphics.shadow_mode != crate::graphics::ShadowMode::Full {
        entity.insert(bevy::light::NotShadowCaster);
    }
}

pub fn boundary_wall_visibility(shown: bool) -> Visibility {
    if shown {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    }
}

#[derive(Resource)]
pub struct SurfaceTexture {
    image: Handle<Image>,
    layer: Option<crate::ground_surface::SurfaceLayer>,
    extra_paint: Option<crate::ground_surface::ExtraPaint>,
    material: Handle<GroundMaterial>,
    revision: u64,
    cosmetic_revision: Option<u64>,
    playback: bool,
    cells: Vec<u8>,
    mip_values: Vec<Vec<Vec3>>,
}

pub fn surface_colors(asset: &Asset, classic: bool) -> std::borrow::Cow<'_, [[u8; 3]]> {
    if classic
        && asset.landmap.len() != reverserally_engine::terrain_data::MAX_SURFACE_CELLS
        && let Some(scenery) = &asset.scenery
    {
        return crate::ground_pattern::colors(scenery.palette()).into();
    }
    asset.runtime_colors.as_slice().into()
}

pub fn update_surface(
    sim: NonSend<crate::simulation::Simulation>,
    view: Res<View>,
    surface: Option<ResMut<SurfaceTexture>>,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<GroundMaterial>>,
    uploads: Option<Res<crate::terrain_upload::Uploads>>,
) {
    #[cfg(feature = "ai-profile")]
    let _profile = reverserally_engine::ai_profile::CpuScope::new("terrain_surface");
    let (Some(terrain), Some(mut surface)) = (&sim.bridge.terrain, surface) else {
        return;
    };
    let cosmetic = sim.network.as_ref().and_then(|n| n.displayed_surface());
    let cosmetic_revision = cosmetic.map(|c| c.revision);
    if surface.playback == sim.playback.is_some()
        && surface.revision == terrain.revision
        && surface.cosmetic_revision == cosmetic_revision
    {
        return;
    }
    // Recorded terrain tracks the displayed tick in both directions.
    let displayed = cosmetic.map_or(terrain.cells.as_slice(), |c| c.cells.as_slice());
    let asset = view.asset.as_ref().unwrap();
    let colors = surface_colors(asset, surface.layer.as_ref().is_some_and(|l| l.classic()));
    let authored_paint = (asset.landmap.len()
        == reverserally_engine::terrain_data::MAX_SURFACE_CELLS)
        .then_some((asset.landmap.as_slice(), asset.land_colors.as_slice()));
    // Native deltas and the predicted mirror retain changed spans across all
    // ticks since this consumer last rendered. Switching between them and
    // playback mode switches diff fully.
    let incremental = surface.playback == sim.playback.is_some();
    let changed = if incremental
        && let (Some(cosmetic), Some(since)) = (cosmetic, surface.cosmetic_revision)
    {
        cosmetic.changed_indices(since, &surface.cells)
    } else if incremental && cosmetic.is_none() && surface.cosmetic_revision.is_none() {
        terrain.changed_indices(surface.revision, &surface.cells)
    } else {
        displayed
            .iter()
            .zip(&surface.cells)
            .enumerate()
            .filter_map(|(i, (a, b))| (a != b).then_some(i))
            .collect()
    };
    if let Some(extra) = &mut surface.extra_paint {
        extra.update(
            &asset.landmap,
            displayed,
            &changed,
            &mut images,
            uploads.as_deref(),
        );
    }
    let SurfaceTexture { layer, cells, .. } = &mut *surface;
    let layer_textures = layer.as_mut().and_then(|layer| {
        layer
            .update_changed(
                crate::ground_surface::CellChanges {
                    cells: displayed,
                    previous: cells,
                    indices: &changed,
                },
                &view.asset.as_ref().unwrap().landmap,
                &colors,
                &mut images,
                uploads.as_deref(),
            )
            .then(|| (layer.textures(), layer.paint_delta()))
    });
    let image = if uploads.is_some() {
        images.get_mut_untracked(&surface.image).unwrap()
    } else {
        images.get_mut(&surface.image).unwrap().into_inner()
    };
    let data = image.data.as_mut().unwrap();
    let handle = surface.image.clone();
    let SurfaceTexture {
        cells, mip_values, ..
    } = &mut *surface;
    update_material_indices(
        displayed,
        cells,
        &colors,
        MipPixels { data, mip_values },
        changed,
        uploads.as_deref().map(|uploads| (&handle, uploads)),
        authored_paint,
    );
    // Sparse writes preserve texture views/bind groups. CPU-only consumers use
    // ordinary asset events and retain the replacement-image fallback.
    if uploads.is_none() {
        let mut material = materials.get_mut(&surface.material).unwrap();
        material.base.base_color_texture = Some(surface.image.clone());
        if let Some(((base, paint, skids), delta)) = layer_textures {
            material.extension.surface = base;
            material.extension.paint = paint;
            material.extension.skids = skids;
            material.extension.paint_delta = delta;
        }
    }
    surface.revision = terrain.revision;
    surface.cosmetic_revision = cosmetic_revision;
    surface.playback = sim.playback.is_some();
}

#[cfg(test)]
fn update_material_pixels(
    material: &[u8],
    previous: &mut [u8],
    colors: &[[u8; 3]],
    data: &mut [u8],
    mip_values: &mut [Vec<Vec3>],
) {
    let changed = material
        .iter()
        .zip(previous.iter())
        .enumerate()
        .filter_map(|(i, (a, b))| (a != b).then_some(i))
        .collect();
    update_material_indices(
        material,
        previous,
        colors,
        MipPixels { data, mip_values },
        changed,
        None,
        None,
    );
}

impl Asset {
    /// A launch's track view beside its payload's bytes.
    pub fn decode(view: &TrackView, payload: &Payload) -> Result<Self> {
        let mut scenery = crate::scenery::Asset::new(&view.scenery);
        scenery.set_primitives(payload.primitives()?);
        Ok(Self {
            gr1_moving_styles: view.gr1_moving_styles.clone(),
            objects: view
                .objects
                .iter()
                .map(|object| Placement {
                    kind: object.kind,
                    auxiliary: object.auxiliary,
                    position: object.position.map(|v| v as f32),
                    heading: object.heading as f32,
                })
                .collect(),
            surroundings: None,
            preview_material: None,
            reconstructed: None,
            reconstruction_notice: None,
            race_surface: None,
            pristine: None,
            name: view.name.clone(),
            world_size: f32::from(view.world_size),
            view_angle: view.view_angle,
            view_rotation: view.view_rotation,
            original_zoom: view.original_zoom,
            camera_height: view.camera_height,
            ai_line: view.ai_line.clone(),
            water_level: view.water_level as f32,
            landmap: payload.landmap.clone(),
            heights: payload.heights.clone(),
            land_colors: view.land_colors.clone(),
            runtime_colors: view.runtime_colors.clone(),
            runtime_mark_colors: view.runtime_mark_colors.clone(),
            water_color: view.water_color,
            starts: view
                .starts
                .iter()
                .map(|start| Start {
                    position: start.position.map(|v| v as f32),
                    heading: start.heading as f32,
                })
                .collect(),
            omitted_objects: view.omitted_objects.clone(),
            unknown_land_ids: view.unknown_land_ids.clone(),
            scenery: Some(scenery),
            collision_scenery_visible: view.collision_scenery_visible,
        })
    }

    /// A track view carrying its own payload, as preview processes write it.
    pub fn from_view(mut view: serde_json::Value) -> Result<Self> {
        let payload = Payload::take(&mut view)?;
        Self::decode(&serde_json::from_value(view)?, &payload)
    }

    /// A test's hand-written view, its land and height maps and packed
    /// scenery inline.
    pub fn from_test_view(mut view: serde_json::Value) -> Result<Self> {
        let mut array =
            |key: &str| -> Result<Vec<u8>> { Ok(serde_json::from_value(view[key].take())?) };
        let landmap = array("landmap")?;
        let heights = array("heights")?;
        let scenery = match view
            .get_mut("scenery")
            .and_then(serde_json::Value::as_object_mut)
            .and_then(|scenery| scenery.remove("packed_primitives_hex"))
        {
            Some(chunks) => {
                let chunks: Vec<String> = serde_json::from_value(chunks)?;
                reverserally_engine::scenery_native::codec::encode(
                    &reverserally_engine::scenery_native::codec::unpack(&chunks)?,
                )?
            }
            None => Vec::new(),
        };
        let payload = Payload {
            landmap,
            heights,
            scenery,
            material: Vec::new(),
        };
        let mut asset: Self = serde::Deserialize::deserialize(&view)?;
        asset.landmap = payload.landmap;
        asset.heights = payload.heights;
        if let Some(scenery) = &mut asset.scenery {
            scenery.set_primitives(
                reverserally_engine::assets::visual::Payload {
                    scenery: payload.scenery,
                    ..Default::default()
                }
                .primitives()?,
            );
        }
        Ok(asset)
    }

    /// Called by the preview preparation worker, without constructing a world.
    pub fn prepare_preview_material(&mut self) -> Result<()> {
        let (_, state) = reverserally_engine::physics::rng::RandomState::from_seed(0);
        self.preview_material =
            Some(reverserally_engine::physics::land::generate(&self.landmap, state)?.0);
        Ok(())
    }

    /// Load GR1 coverage for reconstruction. An offline session load passes its
    /// track's file SHA-256 as `prepare_missing` to run the one-time preparation
    /// on its loading worker; multiplayer, previews and checks never run the model.
    pub fn prepare_terrain(
        &mut self,
        filter: crate::graphics::TerrainFilter,
        reconstruction: bool,
        data: &std::path::Path,
        prepare_missing: Option<&str>,
    ) -> Result<Option<serde_json::Value>> {
        self.reconstructed = None;
        self.reconstruction_notice = None;
        if self.landmap.len() == reverserally_engine::terrain_data::MAX_SURFACE_CELLS {
            return Ok(Some(serde_json::json!({
                "actual":"off", "rendering":filter.for_surface(self.landmap.len()),
                "reason":"GR2 native terrain", "side":2048
            })));
        }
        if !reconstruction {
            return Ok(None);
        }
        use reverserally_engine::terrain_materials;
        let loaded = terrain_materials::load_available(data, &self.landmap).or_else(|missing| {
            match prepare_missing {
                Some(track_sha256) => {
                    terrain_materials::prepare_loaded(data, &self.landmap, track_sha256)
                }
                None => Err(missing),
            }
        });
        match loaded {
            Ok(p) => {
                self.reconstructed = Some(std::sync::Arc::new(p.coverage));
                Ok(Some(
                    serde_json::json!({"actual":"reconstructed", "rendering":filter, "metadata":p.metadata}),
                ))
            }
            Err(error) => {
                let notice = if error.is::<terrain_materials::Skipped>() {
                    "Terrain upscaling skipped · it runs again the next time this track loads"
                } else if prepare_missing.is_none() {
                    "Terrain upscaling not prepared · loading this track outside multiplayer sets it up"
                } else {
                    "Terrain upscaling unavailable · showing standard GR1 terrain"
                }
                .to_string();
                eprintln!("{notice}: {error:#}");
                self.reconstruction_notice = Some(notice);
                Ok(Some(
                    serde_json::json!({"actual":"off", "rendering":filter, "reason":format!("{error:#}")}),
                ))
            }
        }
    }
    pub fn bounds(&self) -> crate::graphics::scene::Bounds {
        let mut bounds = crate::graphics::scene::Bounds(
            Vec3::new(
                -BOUNDARY_WALL_WIDTH,
                0.,
                -self.world_size - BOUNDARY_WALL_WIDTH,
            ),
            Vec3::new(
                self.world_size + BOUNDARY_WALL_WIDTH,
                (height_scale(&self.heights)
                    * if height_side(&self.heights) == 64 {
                        255.0
                    } else {
                        1.0
                    }
                    + BOUNDARY_WALL_HEIGHT)
                    .max(self.water_level),
                BOUNDARY_WALL_WIDTH,
            ),
        );
        if let Some(scenery) = &self.scenery {
            scenery.expand_bounds(&mut bounds);
        }
        bounds
    }
    pub fn camera(&self) -> crate::camera::TrackCamera {
        crate::camera::TrackCamera::new(
            self.world_size,
            self.view_angle,
            self.view_rotation,
            self.original_zoom,
            self.camera_height,
            &self.heights,
        )
    }

    pub fn validate(&self) -> Result<()> {
        ensure!(
            self.world_size.is_finite() && self.world_size > 0.,
            "Invalid track world size"
        );
        ensure!(
            valid_surface_len(self.landmap.len()) && validate_heights(&self.heights).is_ok(),
            "Invalid normalized track map dimensions"
        );
        ensure!(
            self.land_colors.len() == 16 && self.landmap.iter().all(|v| *v < 16),
            "Invalid track palette/index count"
        );
        ensure!(
            self.runtime_colors.len() == 48 && self.runtime_mark_colors.len() == 48,
            "Current track visuals require both 48-color runtime palettes"
        );
        if let Some(scenery) = &self.scenery {
            scenery.validate()?;
        }
        Ok(())
    }

    pub fn height(&self, x: f32, z: f32) -> f32 {
        // Samples span [0, world_size], in x-fast row order.
        let side = height_side(&self.heights);
        let u = (x / self.world_size).clamp(0., 1.) * (side - 1) as f32;
        let v = (z / self.world_size).clamp(0., 1.) * (side - 1) as f32;
        let ix = (u.floor() as usize).min(side - 2);
        let iz = (v.floor() as usize).min(side - 2);
        let a = u - ix as f32;
        let b = v - iz as f32;
        let h = |x, z| height_sample(&self.heights, z * side + x) * height_scale(&self.heights);
        (h(ix, iz) * (1. - a) + h(ix + 1, iz) * a) * (1. - b)
            + (h(ix, iz + 1) * (1. - a) + h(ix + 1, iz + 1) * a) * b
    }

    pub fn contains(&self, x: f32, z: f32) -> bool {
        (0. ..=self.world_size).contains(&x) && (0. ..=self.world_size).contains(&z)
    }

    pub fn label(&self) -> String {
        let scenery = self.scenery.as_ref().map_or(String::new(), |s| s.label());
        format!(
            "TRACK: {}{scenery} / {} objects omitted / {} unknown land IDs",
            self.name,
            self.omitted_objects.values().sum::<usize>(),
            self.unknown_land_ids.len()
        )
    }
}

fn terrain_mesh(asset: &Asset) -> Mesh {
    reverserally_visual::visual_mesh::terrain_mesh(asset.world_size, &asset.heights)
}

fn boundary_wall_mesh(asset: &Asset) -> Mesh {
    let size = asset.world_size;
    let width = BOUNDARY_WALL_WIDTH;
    // Clockwise in render coordinates. Inner faces coincide with the existing
    // collision bounds; all thickness extends outside the playable square.
    let inner = [
        Vec2::new(0., 0.),
        Vec2::new(size, 0.),
        Vec2::new(size, -size),
        Vec2::new(0., -size),
    ];
    let outer = [
        Vec2::new(-width, width),
        Vec2::new(size + width, width),
        Vec2::new(size + width, -size - width),
        Vec2::new(-width, -size - width),
    ];
    let segments = height_side(&asset.heights) - 1;
    let mut positions = Vec::with_capacity(4 * segments * 18);
    for side in 0..4 {
        let next = (side + 1) % 4;
        for segment in 0..segments {
            let section = |index: usize| {
                let t = index as f32 / segments as f32;
                let sample = |corners: &[Vec2; 4]| match index {
                    0 => corners[side],
                    i if i == segments => corners[next],
                    _ => corners[side] + (corners[next] - corners[side]) * t,
                };
                let inside = sample(&inner);
                let outside = sample(&outer);
                let height = asset.height(inside.x, -inside.y);
                let a = Vec3::new(inside.x, height, inside.y);
                let b = Vec3::new(outside.x, height, outside.y);
                [
                    a,
                    a + Vec3::Y * BOUNDARY_WALL_HEIGHT,
                    b + Vec3::Y * BOUNDARY_WALL_HEIGHT,
                    b,
                ]
            };
            let [a, b, c, d] = section(segment);
            let [e, f, g, h] = section(segment + 1);
            // Inner face, top cap and outer face. Shared corner sections close
            // the ring without overlapping end caps or gaps on sloped edges.
            for quad in [[a, e, f, b], [b, f, g, c], [c, g, h, d]] {
                for index in [0, 2, 1, 0, 3, 2] {
                    positions.push(quad[index].to_array());
                }
            }
        }
    }
    let mut mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.compute_flat_normals();
    mesh
}

pub struct PreparedSurface {
    texture: Image,
    mip_values: Vec<Vec<Vec3>>,
    layer: Option<crate::ground_surface::SurfaceLayer>,
    extra_paint: Option<crate::ground_surface::ExtraPaint>,
    images: Assets<Image>,
    /// Fixture light cached on the ground, when baked off the main thread.
    pub scenery_lighting: Option<(Image, bool)>,
}

/// CPU-only terrain preparation, also used by the preview worker.
pub fn prepare_surface(
    asset: &Asset,
    graphics: &crate::graphics::Settings,
    cells: &[u8],
    pristine: Option<&[u8]>,
) -> PreparedSurface {
    let mut images = Assets::default();
    let gr2 = asset.landmap.len() == reverserally_engine::terrain_data::MAX_SURFACE_CELLS;
    let side = surface_side(cells.len());
    let filter = graphics.terrain_filter.for_surface(asset.landmap.len());
    let colors = surface_colors(asset, filter == crate::graphics::TerrainFilter::Classic);
    let authored_paint = gr2.then_some((asset.landmap.as_slice(), asset.land_colors.as_slice()));
    let rgba = material_rgba(cells, &colors, authored_paint);
    let nearest = filter == crate::graphics::TerrainFilter::Nearest;
    let (texture, mip_values) = pixels::texture(rgba, side, nearest, graphics.anisotropy);
    let upscaled = graphics.terrain_reconstruction && !gr2 && asset.reconstructed.is_some();
    let detailed = !nearest || upscaled;
    let extra_paint = detailed
        .then(|| crate::ground_surface::ExtraPaint::new(&asset.landmap, cells, true, &mut images))
        .flatten();
    let layer = detailed.then(|| {
        if gr2 {
            return crate::ground_surface::SurfaceLayer::native_gr2(
                cells,
                &asset.landmap,
                &colors,
                pristine.unwrap_or(cells),
                &asset.runtime_mark_colors,
                &mut images,
            );
        }
        let layer = crate::ground_surface::SurfaceLayer::new(
            filter,
            side,
            crate::ground_surface::SurfaceSource {
                cells,
                authored: &asset.landmap,
                initial: pristine.unwrap_or(cells),
                colors: &colors,
                mark_colors: if filter == crate::graphics::TerrainFilter::Classic {
                    &colors
                } else {
                    &asset.runtime_mark_colors
                },
                runtime: true,
            },
            &mut images,
        );
        if upscaled && let Some(coverage) = &asset.reconstructed {
            // Extended model contours can lack a nearby source cell. Their
            // fallback must use the same display palette as Classic interiors.
            let authored_colors: std::borrow::Cow<'_, [[u8; 3]]> =
                if filter == crate::graphics::TerrainFilter::Classic {
                    [2, 1, 8, 16, 12, 43, 20, 24, 26, 28, 32, 36, 0, 16, 16, 16]
                        .map(|id| colors[id])
                        .to_vec()
                        .into()
                } else {
                    asset.land_colors.as_slice().into()
                };
            layer.with_prepared_materials(
                &asset.landmap,
                coverage.clone(),
                &authored_colors,
                &colors,
                true,
                &mut images,
            )
        } else {
            layer
        }
    });
    if nearest && let Some(layer) = &layer {
        layer.sample_nearest(&mut images);
    }
    PreparedSurface {
        texture,
        mip_values,
        layer,
        extra_paint,
        images,
        scenery_lighting: None,
    }
}

/// The asset stores a spawned track adds its meshes, materials and textures to.
pub struct TrackAssets<'a> {
    pub meshes: &'a mut Assets<Mesh>,
    pub materials: &'a mut Assets<StandardMaterial>,
    pub images: &'a mut Assets<Image>,
    pub grounds: &'a mut Assets<GroundMaterial>,
}

/// The cells a spawned ground shows. Without live terrain it shows the
/// worker-prepared preview materials.
#[derive(Default)]
pub struct GroundSource<'a> {
    /// The session's live terrain.
    pub terrain: Option<&'a crate::terrain::Terrain>,
    /// The cells the session started from.
    pub pristine: Option<&'a [u8]>,
    /// A surface already prepared on a worker for these cells.
    pub prepared: Option<PreparedSurface>,
}

pub fn spawn(
    commands: &mut Commands,
    assets: TrackAssets<'_>,
    asset: &Asset,
    graphics: &crate::graphics::Settings,
    ground: GroundSource<'_>,
) {
    if let Some(scenery) = &asset.scenery {
        for entity in crate::scenery::spawn(commands, assets.meshes, assets.materials, scenery) {
            cast_scenery(commands, entity, graphics);
        }
    }
    spawn_terrain(commands, assets, asset, graphics, ground, true);
}

/// The track without its scenery: ground, boundary walls, water and the
/// outside world. `car_fill` shares the ground's cached light with car
/// materials; previews without cars leave those materials alone.
pub fn spawn_terrain(
    commands: &mut Commands,
    assets: TrackAssets<'_>,
    asset: &Asset,
    graphics: &crate::graphics::Settings,
    ground: GroundSource<'_>,
    car_fill: bool,
) {
    let TrackAssets {
        meshes,
        materials,
        images,
        grounds,
    } = assets;
    let GroundSource {
        terrain,
        pristine,
        prepared,
    } = ground;
    let concrete = materials.add(StandardMaterial {
        base_color: asset.scenery.as_ref().map_or(
            Color::srgb_u8(224, 224, 204),
            crate::scenery::Asset::concrete_color,
        ),
        perceptual_roughness: 0.85,
        reflectance: 0.15,
        ..default()
    });
    let wall = commands
        .spawn((
            PaletteGeometry,
            BoundaryWall,
            Mesh3d(meshes.add(boundary_wall_mesh(asset))),
            MeshMaterial3d(concrete),
            boundary_wall_visibility(graphics.boundary_wall),
        ))
        .id();
    cast_scenery(commands, wall, graphics);
    // Both preview formats use physical materials prepared on the import worker.
    let gr2 = asset.landmap.len() == reverserally_engine::terrain_data::MAX_SURFACE_CELLS;
    let cells = terrain.map_or_else(
        || {
            asset
                .preview_material
                .as_deref()
                .expect("preview materials prepared on worker")
        },
        |terrain| terrain.cells.as_slice(),
    );
    let side = surface_side(cells.len());
    let filter = graphics.terrain_filter.for_surface(asset.landmap.len());
    let upscaled = graphics.terrain_reconstruction && !gr2 && asset.reconstructed.is_some();
    let PreparedSurface {
        texture,
        mip_values,
        mut layer,
        mut extra_paint,
        images: mut prepared_images,
        scenery_lighting,
    } = prepared.unwrap_or_else(|| prepare_surface(asset, graphics, cells, pristine));
    if let Some(layer) = &mut layer {
        layer.publish_images(&mut prepared_images, images);
    }
    if let Some(paint) = &mut extra_paint {
        paint.publish_images(&mut prepared_images, images);
    }
    let image = images.add(texture);
    let (surface, paint, skids) = layer.as_ref().map(|l| l.textures()).unwrap_or_else(|| {
        let empty = images.add(Image::new(
            Extent3d {
                width: 1,
                height: 1,
                depth_or_array_layers: 1,
            },
            TextureDimension::D2,
            vec![0; 4],
            TextureFormat::Rgba8Unorm,
            RenderAssetUsages::default(),
        ));
        (image.clone(), empty.clone(), empty)
    });
    let (scenery_lightmap, scenery_lights) =
        scenery_lighting.unwrap_or_else(|| crate::scenery::ground_lighting::texture(asset));
    let scenery_lightmap = images.add(scenery_lightmap);
    let heights = if car_fill {
        crate::car_lighting::install(
            commands,
            images,
            asset,
            scenery_lightmap.clone(),
            scenery_lights,
        )
    } else {
        crate::car_lighting::heights(images, asset)
    };
    let paint_delta = layer
        .as_ref()
        .map_or_else(|| paint.clone(), |l| l.paint_delta());
    let pattern_palette = asset
        .scenery
        .as_ref()
        .map_or(&[[255; 3]; 256][..], |s| s.palette());
    let classic_colors = surface_colors(asset, filter == crate::graphics::TerrainFilter::Classic);
    let ground = grounds.add(GroundMaterial {
        base: StandardMaterial {
            base_color_texture: Some(image.clone()),
            perceptual_roughness: 1.0,
            reflectance: 0.15,
            ..default()
        },
        extension: GroundDetail {
            pattern_material: layer
                .as_ref()
                .map_or_else(|| surface.clone(), |l| l.pattern_material()),
            pattern_palette: images.add(crate::ground_pattern::texture(pattern_palette)),
            pattern_ramps: crate::ground_pattern::ramps(pattern_palette),
            scenery_lightmap,
            scenery_light: Vec4::new(0., f32::from(scenery_lights), 0., 0.),
            atmosphere: Vec4::ZERO,
            wetness: Vec4::ZERO,
            water_cells: crate::local_water::empty(images),
            water_material: surface.clone(),
            water_grid: Vec4::ZERO,
            ground_shadows: images.add(crate::simple_shadows::static_texture(
                asset,
                graphics.shadow_mode,
            )),
            surface,
            paint,
            paint_delta,
            skids,
            extra_paint: extra_paint
                .as_ref()
                .map(|p| p.texture())
                .unwrap_or_else(|| {
                    images.add(Image::new(
                        Extent3d {
                            width: 1,
                            height: 1,
                            depth_or_array_layers: 1,
                        },
                        TextureDimension::D2,
                        vec![0; 4],
                        TextureFormat::Rgba8Unorm,
                        RenderAssetUsages::default(),
                    ))
                }),
            paint_colors: [9, 10, 11, 12, 13, 14].map(|i| {
                let [r, g, b] = if filter == crate::graphics::TerrainFilter::Classic && i < 13 {
                    classic_colors[[28, 32, 36, 0][i - 9]]
                } else {
                    asset.land_colors[i]
                };
                let c = Color::srgb_u8(r, g, b).to_linear();
                Vec4::new(c.red, c.green, c.blue, 1.)
            }),
            strength: Vec4::new(
                if filter == crate::graphics::TerrainFilter::Classic {
                    2.
                } else if filter == crate::graphics::TerrainFilter::Nearest {
                    0.
                } else {
                    1.
                },
                f32::from(graphics.shadow_mode == crate::graphics::ShadowMode::Simple),
                asset.world_size / side as f32,
                if upscaled {
                    crate::ground_upscale::SCALE as f32
                } else {
                    f32::from(extra_paint.is_some())
                },
            ),
        },
    });
    if let Some(terrain) = terrain {
        commands.insert_resource(SurfaceTexture {
            image: image.clone(),
            layer,
            extra_paint,
            material: ground.clone(),
            revision: terrain.revision,
            cosmetic_revision: None,
            playback: false,
            cells: terrain.cells.clone(),
            mip_values,
        });
    }
    let ground = commands
        .spawn((
            PaletteGeometry,
            Mesh3d(meshes.add(terrain_mesh(asset))),
            MeshMaterial3d(ground),
            crate::light_fade::Faded,
        ))
        .id();
    cast_scenery(commands, ground, graphics);
    if (0..height_side(&asset.heights).pow(2)).any(|i| {
        height_sample(&asset.heights, i) * height_scale(&asset.heights) < asset.water_level
    }) {
        crate::water_material::spawn(
            commands,
            asset.water_color,
            heights,
            asset.world_size,
            asset.water_level,
        );
    }
    crate::surroundings::spawn(commands, meshes, images, asset, graphics);
}

/// Keep authored level zero intact. Average in linear light so distant texture
/// detail neither shimmers nor darkens through gamma-incorrect downsampling.
#[cfg(test)]
fn mip_chain(base: Vec<u8>, side: usize) -> (Vec<u8>, u32) {
    let (bytes, values) = mip_chain_values(base, side);
    (bytes, values.len() as u32)
}

pub fn prepare_track(
    sim: &mut crate::simulation::Simulation,
    args: &crate::Args,
) -> anyhow::Result<Option<Asset>> {
    let graphics = args.graphics_settings();
    let mut track = prepare_track_source(sim, graphics)?;
    if let Some(asset) = &mut track {
        let data = reverserally_engine::paths::data_directory(args.data_dir.as_deref())?;
        // A missing GR1 upscale is prepared once here, behind the loading
        // screen. Multiplayer never waits for it: peers would stall.
        let prepare_missing = sim
            .network
            .is_none()
            .then_some(sim.log.launch.track.file_sha256.as_str());
        let report = asset.prepare_terrain(
            args.terrain_filter,
            args.terrain_reconstruction,
            &data,
            prepare_missing,
        )?;
        sim.log.manifest["terrain_reconstruction_asset"] = serde_json::to_value(report)?;
        if graphics.outside_world {
            let views = crate::surroundings::views(
                asset,
                Some(crate::camera::Settings::from_args(args).follow_angles(Some(asset.camera()))),
            );
            let prepared = crate::surroundings::prepare(asset, &graphics, &views)?;
            bevy::prelude::info!("Outside world: {}", prepared.report);
            sim.log.manifest["outside_world"] = prepared.report.clone();
            asset.surroundings = Some(Box::new(prepared));
        }
        // Build the ground here rather than on the main thread, as previews do.
        // Invalid material is left for the scene's own check to report.
        if let Some(terrain) = sim.bridge.terrain.as_ref().filter(|terrain| {
            terrain
                .cells
                .iter()
                .all(|&cell| usize::from(cell) < asset.runtime_colors.len())
        }) {
            let pristine = pristine_material(sim, asset)?;
            asset.race_surface = Some(prepare_surface(
                asset,
                &graphics,
                &terrain.cells,
                Some(&pristine),
            ));
            asset.pristine = Some(pristine);
        }
    }
    Ok(track)
}

/// Recreate only the pristine presentation reference. This local RNG never
/// reads or advances the running world's random state.
pub fn pristine_material(
    sim: &crate::simulation::Simulation,
    asset: &Asset,
) -> anyhow::Result<Vec<u8>> {
    let seed = sim.log.launch.metadata.seed;
    let (_, crt) = reverserally_engine::physics::rng::RandomState::from_seed(seed);
    Ok(reverserally_engine::physics::land::generate(&asset.landmap, crt)?.0)
}

pub fn prepare_track_source(
    sim: &mut crate::simulation::Simulation,
    graphics: crate::graphics::Settings,
) -> anyhow::Result<Option<Asset>> {
    let mut track = Some(Asset::decode(&sim.log.launch.track, &sim.bridge.payload)?);
    if let Some(track) = &track {
        track.validate()?;
    }
    if let Some(scenery) = track.as_mut().and_then(|asset| asset.scenery.as_mut()) {
        let reduced = scenery.prepare(graphics);
        sim.log.manifest["foliage_reduction_stats"] = serde_json::json!(reduced);
    }
    if let Some(track) = &track {
        track.validate()?;
    }
    Ok(track)
}

#[cfg(test)]
mod tests {
    use super::*;
    use reverserally_visual::track_camera::TrackCameraFrame as _;

    #[test]
    fn nearest_keeps_one_point_sampled_level_and_updates_raw_source_pixels() {
        use reverserally_engine::assets::{track::Track, visual};
        let root = std::path::PathBuf::from(env!("GAME_ROOT")).join("assets");
        let palette = visual::Palette::load(
            Some(root.join("palettes/RR/ReverseRally.pal").to_str().unwrap()),
            &[],
        )
        .unwrap();
        let path = root.join("tracks/RR/kaward.trk");
        let track = Track::decode(&std::fs::read(&path).unwrap()).unwrap();
        let asset = Asset::from_view(
            visual::track(
                &track,
                &path,
                &palette,
                true,
                visual::TrackUse::Race { cars: 1 },
                0,
                None,
            )
            .unwrap(),
        )
        .unwrap();
        let graphics = crate::graphics::Settings::from_options(
            crate::graphics::TerrainFilter::Nearest,
            false,
            crate::graphics::ShadowMode::Full,
            crate::graphics::Antialiasing::Off,
            2048,
            16,
        );
        let mut cells = vec![8; 512 * 512];
        cells[17] = 43;
        let mut previous = cells.clone();
        let mut prepared = prepare_surface(&asset, &graphics, &cells, Some(&cells));
        assert!(prepared.layer.is_none() && prepared.extra_paint.is_none());
        assert!(prepared.mip_values.is_empty());
        assert_eq!(prepared.texture.texture_descriptor.mip_level_count, 1);
        let ImageSampler::Descriptor(sampler) = &prepared.texture.sampler else {
            panic!("explicit point sampler")
        };
        assert_eq!(sampler.mag_filter, bevy::image::ImageFilterMode::Nearest);
        assert_eq!(sampler.min_filter, bevy::image::ImageFilterMode::Nearest);
        assert_eq!(sampler.anisotropy_clamp, 1);
        let bytes = prepared.texture.data.as_mut().unwrap();
        assert_eq!(*bytes, material_rgba(&cells, &asset.runtime_colors, None));
        for id in [16, 28, 43] {
            cells[17] = id;
            update_material_pixels(
                &cells,
                &mut previous,
                &asset.runtime_colors,
                bytes,
                &mut prepared.mip_values,
            );
            assert_eq!(*bytes, material_rgba(&cells, &asset.runtime_colors, None));
            assert!(prepared.mip_values.is_empty());
        }
    }
    use bevy::mesh::VertexAttributeValues;

    #[test]
    fn preview_materials_match_default_seed_gr1_and_gr2_worlds() {
        use reverserally_engine::{
            assets::{car, track::Track, visual},
            physics::world::{Participant, World},
        };
        let root = std::path::PathBuf::from(env!("GAME_ROOT")).join("assets");
        let palette = visual::Palette::load(
            Some(root.join("palettes/RR/ReverseRally.pal").to_str().unwrap()),
            &[],
        )
        .unwrap();
        for name in ["tracks/RR/kaward.trk", "tracks/RR/Aragon.track"] {
            let path = root.join(name);
            let track = Track::decode(&std::fs::read(&path).unwrap()).unwrap();
            let mut asset = Asset::from_view(
                visual::track(
                    &track,
                    &path,
                    &palette,
                    true,
                    visual::TrackUse::Race { cars: 1 },
                    0,
                    None,
                )
                .unwrap(),
            )
            .unwrap();
            assert!(asset.preview_material.is_none());
            asset.prepare_preview_material().unwrap();
            let car =
                car::decode_pack(&std::fs::read(root.join("cars/RR/ReverseRally.car")).unwrap())
                    .unwrap()
                    .remove(0);
            let world = World::construct(
                &track,
                &[Participant {
                    id: "Player".into(),
                    car,
                    skill: None,
                }],
                0,
                Default::default(),
                0,
                None,
                false,
            )
            .unwrap();
            assert!(
                asset
                    .preview_material
                    .as_ref()
                    .unwrap()
                    .iter()
                    .eq(world.material.iter())
            );
            assert_eq!(asset.landmap, track.land);
        }
    }

    #[test]
    fn gr2_mud_and_ice_use_endpoint_palette_colours() {
        use reverserally_engine::assets::visual::{Palette, terrain_colors};
        let root = std::path::PathBuf::from(env!("GAME_ROOT"));
        let palette = Palette::load(
            Some(
                root.join("assets/palettes/RR/ReverseRally.pal")
                    .to_str()
                    .unwrap(),
            ),
            &[],
        )
        .unwrap();
        let (land_colors, colors, _) = terrain_colors(&palette, true).unwrap();
        let mut authored = vec![4; 2048 * 2048];
        authored[1] = 8;
        let (cells, _) = reverserally_engine::physics::land::generate(&authored, 0).unwrap();
        assert_eq!(&cells[..2], &[15, 27]);
        let rgba = material_rgba(&cells, &colors, Some((&authored, &land_colors)));
        for (at, old, endpoint, rgb) in [(0, 12, 45, [67, 53, 43]), (1, 26, 90, [144, 171, 194])] {
            assert_eq!(&rgba[at * 4..at * 4 + 3], &palette.colors[endpoint]);
            assert_eq!(palette.colors[endpoint], rgb);
            assert_ne!(&rgba[at * 4..at * 4 + 3], &colors[old]);
        }
    }

    #[test]
    fn authored_gr2_grass_and_gravel_survive_sparse_wear_paint_restore_and_palette_changes() {
        let mut authored = vec![2; 2048 * 2048];
        authored[2048 + 17] = 3;
        let mut colors: Vec<_> = (0..48).map(|i| [i * 4, i * 3, i * 2]).collect();
        let land_colors = vec![[0; 3]; 16];
        let paint = Some((authored.as_slice(), land_colors.as_slice()));
        let (mut cells, _) = reverserally_engine::physics::land::generate(&authored, 1234).unwrap();
        let at = cells.iter().position(|&id| id == 16).unwrap();
        let clean = material_rgba(&cells, &colors, paint);
        assert_eq!(&clean[at * 4..at * 4 + 3], &colors[16]);
        assert_eq!(cells.iter().filter(|&&id| id == 16).count(), 1);
        assert_eq!(cells[at - 1], 8);
        let (mut data, mut mips) = mip_chain_values(clean, 2048);
        let mut previous = cells.clone();
        for material in [28, 9, 16] {
            cells[at] = material;
            update_material_indices(
                &cells,
                &mut previous,
                &colors,
                MipPixels {
                    data: &mut data,
                    mip_values: &mut mips,
                },
                vec![at],
                None,
                paint,
            );
            let fresh = mip_chain_values(material_rgba(&cells, &colors, paint), 2048);
            assert_eq!(data, fresh.0);
            assert_eq!(mips, fresh.1);
        }
        colors[16] = [200, 100, 50];
        let recolored = material_rgba(&cells, &colors, paint);
        assert_eq!(&recolored[at * 4..at * 4 + 3], &colors[16]);
    }

    #[test]
    fn gr2_paint_colours_survive_sparse_updates_mips_and_restore() {
        let land = vec![13; 512 * 512];
        let mut authored = land;
        authored[1] = 14;
        let mut land_colors = vec![[0; 3]; 16];
        land_colors[13..15].copy_from_slice(&reverserally_engine::terrain_data::GR2_TARMAC_COLORS);
        let colors = vec![[180; 3]; 48];
        let paint = Some((authored.as_slice(), land_colors.as_slice()));
        let mut cells = vec![28; authored.len()];
        let clean = material_rgba(&cells, &colors, paint);
        assert_eq!(&clean[..8], &[80, 123, 62, 255, 60, 112, 170, 255]);
        assert_eq!(
            &material_rgba(&cells, &colors, None)[..4],
            &[180, 180, 180, 255]
        );
        let (mut data, mut mips) = mip_chain_values(clean.clone(), 512);
        let mut previous = cells.clone();
        for material in [45, 0, 28] {
            cells[0] = material;
            update_material_indices(
                &cells,
                &mut previous,
                &colors,
                MipPixels {
                    data: &mut data,
                    mip_values: &mut mips,
                },
                vec![0],
                None,
                paint,
            );
            let fresh = mip_chain_values(material_rgba(&cells, &colors, paint), 512);
            assert_eq!(data, fresh.0);
            assert_eq!(mips, fresh.1);
        }
        assert_eq!(&data[..8], &clean[..8]);
    }

    #[test]
    fn classic_display_palette_updates_loose_materials_mips_and_palette_without_recolouring_gr2() {
        use reverserally_engine::assets::{track::Track, visual};
        let root = std::path::PathBuf::from(env!("GAME_ROOT")).join("assets");
        let palette = visual::Palette::load(
            Some(root.join("palettes/RR/ReverseRally.pal").to_str().unwrap()),
            &[],
        )
        .unwrap();
        let path = root.join("tracks/RR/kaward.trk");
        let track = Track::decode(&std::fs::read(&path).unwrap()).unwrap();
        let mut asset = Asset::from_view(
            visual::track(
                &track,
                &path,
                &palette,
                true,
                visual::TrackUse::Race { cars: 1 },
                0,
                None,
            )
            .unwrap(),
        )
        .unwrap();
        let original = asset.runtime_colors.clone();
        let colors = surface_colors(&asset, true).into_owned();
        assert_ne!(colors[16], colors[43]);
        assert_eq!(surface_colors(&asset, false).as_ref(), original);
        let mut cells = vec![16; 512 * 512];
        let mut previous = cells.clone();
        let (mut bytes, mut levels) = mip_chain_values(material_rgba(&cells, &colors, None), 512);
        for id in [43, 16, 43] {
            cells[17] = id;
            update_material_pixels(&cells, &mut previous, &colors, &mut bytes, &mut levels);
            let fresh = mip_chain_values(material_rgba(&cells, &colors, None), 512);
            assert_eq!(bytes, fresh.0);
            assert_eq!(levels, fresh.1);
            assert_eq!(&bytes[17 * 4..17 * 4 + 3], colors[id as usize]);
        }
        asset
            .scenery
            .as_mut()
            .unwrap()
            .apply_palette(&[[10, 20, 30]; 256]);
        assert_eq!(surface_colors(&asset, true).as_ref(), [[10, 20, 30]; 48]);
        assert_eq!(asset.runtime_colors, original);
        asset
            .landmap
            .resize(reverserally_engine::terrain_data::MAX_SURFACE_CELLS, 2);
        assert_eq!(surface_colors(&asset, true).as_ref(), original);
    }

    #[test]
    fn current_track_visuals_require_complete_metadata_and_both_48_color_palettes() {
        let current = serde_json::json!({"name":"current","world_size":63.,"view_angle":57,"view_rotation":0,"original_zoom":100,"camera_height":100,"ai_line":[],"water_level":0.,"landmap":vec![0u8;512*512],"heights":vec![0u8;4096],"land_colors":vec![[0u8;3];16],"runtime_colors":vec![[0u8;3];48],"runtime_mark_colors":vec![[0u8;3];48],"water_color":[0,0,0],"starts":[],"selected_start":null,"omitted_objects":{},"unknown_land_ids":[],"scenery":null,"collision_scenery_visible":false});
        Asset::from_test_view(current.clone())
            .unwrap()
            .validate()
            .unwrap();
        for field in [
            "camera_height",
            "ai_line",
            "omitted_objects",
            "unknown_land_ids",
            "collision_scenery_visible",
            "runtime_colors",
            "runtime_mark_colors",
            "scenery",
        ] {
            let mut old = current.clone();
            old.as_object_mut().unwrap().remove(field);
            assert!(
                Asset::from_test_view(old).is_err(),
                "accepted missing {field}"
            );
        }
        for field in ["runtime_colors", "runtime_mark_colors"] {
            let mut old = current.clone();
            old[field] = serde_json::json!(vec![[0u8; 3]; 40]);
            assert!(Asset::from_test_view(old).unwrap().validate().is_err());
        }
    }

    #[test]
    fn gr2_file_camera_height_reaches_default_game_camera_through_recorded_visuals() {
        use reverserally_engine::assets::{
            track::Track,
            visual::{self, Palette},
        };
        let root = std::path::PathBuf::from(env!("GAME_ROOT"));
        let path = root.join("assets/tracks/RR/Aragon.track");
        let source = std::fs::read(&path).unwrap();
        let palette_path = root.join("assets/palettes/RR/ReverseRally.pal");
        let palette = Palette::load(palette_path.to_str(), &[]).unwrap();
        for height in [0, 71, 100, 255] {
            let mut bytes = source.clone();
            bytes[95 + 5] = height;
            let track = Track::decode(&bytes).unwrap();
            let visual = visual::track(
                &track,
                &path,
                &palette,
                true,
                visual::TrackUse::Race { cars: 1 },
                0,
                None,
            )
            .unwrap();
            // The same view, payload included, is stored in replays and drawn.
            let recorded = serde_json::to_vec(&visual).unwrap();
            let asset = Asset::from_view(serde_json::from_slice(&recorded).unwrap()).unwrap();
            asset.validate().unwrap();
            assert_eq!(asset.camera_height, height);
            let authored = asset.camera();
            let neutral = crate::camera::TrackCamera {
                height: 100,
                ..authored
            };
            for aspect in [0.6, 1.6] {
                let (base, _) = neutral.frame(aspect, 1.);
                let mut rig = crate::camera::Rig::new(
                    crate::camera::Settings {
                        match_track_camera: true,
                        tilt: 57.,
                        span: 48.,
                        dynamic: false,
                        dynamic_pan: false,
                        rotation: 0.,
                        mode: crate::CameraMode::Track,
                        default_preset: 1,
                    },
                    Some(authored),
                );
                let (pose, _) =
                    rig.sample(Vec3::ZERO, crate::camera::Motion::default(), aspect, 0.1);
                let expected = base.translation + base.up() * ((f32::from(height) - 100.) * 0.5);
                assert!(pose.translation.distance(expected) < 0.0001);
                assert_eq!(pose.rotation, base.rotation);
            }
        }
    }

    #[test]
    fn material_texture_keeps_asymmetric_cells_and_rebuilds_mips() {
        let colors = [[12, 34, 56], [230, 45, 67], [89, 210, 100], [110, 120, 240]];
        let mut cells = vec![0; 512 * 512];
        cells[511] = 1;
        cells[511 * 512] = 2;
        cells[512 * 512 - 1] = 3;
        let base = material_rgba(&cells, &colors, None);
        for (index, color) in [
            (0, colors[0]),
            (511, colors[1]),
            (511 * 512, colors[2]),
            (512 * 512 - 1, colors[3]),
        ] {
            assert_eq!(&base[index * 4..index * 4 + 3], &color);
        }
        let (before, levels) = mip_chain(base.clone(), 512);
        assert_eq!(&before[..base.len()], &base);
        assert_eq!(levels, 10);
        cells[513] = 3;
        let changed = material_rgba(&cells, &colors, None);
        let (after, _) = mip_chain(changed.clone(), 512);
        assert_eq!(&after[..changed.len()], &changed);
        assert_ne!(
            &after[changed.len()..changed.len() + 4],
            &before[base.len()..base.len() + 4]
        );
        let mut previous = cells.clone();
        previous[513] = 0;
        let (mut incremental, mut values) = mip_chain_values(base, 512);
        update_material_pixels(
            &cells,
            &mut previous,
            &colors,
            &mut incremental,
            &mut values,
        );
        assert_eq!(incremental, after);
        // A reset refresh and distant changes update every affected ancestor.
        cells.fill(0);
        cells[11 * 512 + 301] = 2;
        cells[499 * 512 + 4] = 1;
        update_material_pixels(
            &cells,
            &mut previous,
            &colors,
            &mut incremental,
            &mut values,
        );
        assert_eq!(
            incremental,
            mip_chain(material_rgba(&cells, &colors, None), 512).0
        );
    }

    #[test]
    fn mips_preserve_source_pixels_and_average_in_linear_light() {
        let base = vec![
            0, 0, 0, 255, 255, 255, 255, 255, 255, 255, 255, 255, 0, 0, 0, 255,
        ];
        let (mips, levels) = mip_chain(base.clone(), 2);
        assert_eq!(levels, 2);
        assert_eq!(&mips[..16], &base);
        assert_eq!(&mips[16..], &[188, 188, 188, 255]);
        let (mips, levels) = mip_chain(vec![255; 512 * 512 * 4], 512);
        assert_eq!(levels, 10);
        assert_eq!(
            mips.len(),
            (0..10).map(|i| (512_usize >> i).pow(2) * 4).sum::<usize>()
        );
        assert!(mips.iter().all(|v| *v == 255));
    }

    #[test]
    fn gr2_terrain_mesh_and_texture_retain_fine_features_above_gr1_height_limit() {
        let mut heights: Vec<u8> = (0..256 * 256).flat_map(|_| 0.8f32.to_le_bytes()).collect();
        heights[(201 * 256 + 199) * 4..(201 * 256 + 199) * 4 + 4]
            .copy_from_slice(&0.8123457f32.to_le_bytes());
        let mut asset = Asset::from_test_view(serde_json::json!({
            "name":"gr2", "world_size":255.,"view_angle":57,"view_rotation":0,"original_zoom":100,"camera_height":100,
            "ai_line":[],"water_level":0.,"landmap":vec![0u8;2048*2048],"heights":heights,
            "land_colors":vec![[0u8;3];16],"runtime_colors":vec![[0u8;3];48],"runtime_mark_colors":vec![[0u8;3];48],
            "water_color":[0,0,0],"starts":[],"omitted_objects":{},"unknown_land_ids":[],"scenery":null,"collision_scenery_visible":false
        })).unwrap();
        asset.validate().unwrap();
        // A stale attached reconstruction must not leak into a native GR2 scene.
        asset.reconstructed = Some(std::sync::Arc::new(vec![255]));
        asset.reconstruction_notice = Some("old cache notice".into());
        for filter in [
            crate::graphics::TerrainFilter::Classic,
            crate::graphics::TerrainFilter::Textured,
            crate::graphics::TerrainFilter::Smooth,
            crate::graphics::TerrainFilter::Nearest,
        ] {
            for reconstruction in [false, true] {
                asset.reconstructed = Some(std::sync::Arc::new(vec![255]));
                asset.reconstruction_notice = Some("old cache notice".into());
                let report = asset
                    .prepare_terrain(
                        filter,
                        reconstruction,
                        std::path::Path::new("missing-gr2-cache"),
                        Some("gr2"),
                    )
                    .unwrap()
                    .unwrap();
                assert_eq!(report["actual"], "off");
                assert_eq!(
                    report["rendering"],
                    serde_json::to_value(filter.for_surface(2048 * 2048)).unwrap()
                );
                assert_eq!(report["side"], 2048);
                assert!(asset.reconstructed.is_none() && asset.reconstruction_notice.is_none());
            }
        }
        assert_eq!(asset.height(199., 201.), 0.8123457 * 18.);
        let physics =
            reverserally_engine::physics::terrain::Heightmap::new(&asset.heights, 255.).unwrap();
        assert_eq!(
            asset.height(199., 201.),
            physics.height([199., 0., 201.], false)
        );
        let mesh = terrain_mesh(&asset);
        let Some(VertexAttributeValues::Float32x3(vertices)) =
            mesh.attribute(Mesh::ATTRIBUTE_POSITION)
        else {
            panic!()
        };
        assert_eq!(vertices.len(), 256 * 256);
        assert_eq!(vertices[201 * 256 + 199][1], 0.8123457 * 18.);
        assert_eq!(mesh.indices().unwrap().len(), 255 * 255 * 6);
        assert!(asset.bounds().1.y > 18.);
        let colors = [[0, 0, 0], [255, 0, 0]];
        let mut cells = vec![0; 2048 * 2048];
        let (mut pixels, mut mips) = mip_chain_values(material_rgba(&cells, &colors, None), 2048);
        let mut changed = cells.clone();
        changed[2048 * 2048 - 1] = 1;
        update_material_pixels(&changed, &mut cells, &colors, &mut pixels, &mut mips);
        assert_eq!(
            &pixels[(2048 * 2048 - 1) * 4..2048 * 2048 * 4],
            &[255, 0, 0, 255]
        );
        assert_eq!(mips.len(), 12);
        assert_eq!(mips[1][1024 * 1024 - 1], Vec3::new(0.25, 0., 0.));
    }

    #[test]
    fn missing_reconstruction_keeps_each_filter_and_off_clears_stale_coverage() {
        let mut asset = Asset::from_test_view(serde_json::json!({
            "name":"fallback", "world_size":120.,"view_angle":57,"view_rotation":0,"original_zoom":100,"camera_height":100,
            "ai_line":[],"water_level":0.,"landmap":vec![14u8;512*512],"heights":vec![0u8;4096],
            "land_colors":vec![[0u8;3];16],"runtime_colors":vec![[0u8;3];48],"runtime_mark_colors":vec![[0u8;3];48],
            "water_color":[0,0,0],"starts":[],"omitted_objects":{},"unknown_land_ids":[],"scenery":null,"collision_scenery_visible":false
        })).unwrap();
        asset.landmap[0] = 7;
        let root = std::env::temp_dir().join(reverserally_engine::profiles::new_id());
        for filter in [
            crate::graphics::TerrainFilter::Textured,
            crate::graphics::TerrainFilter::Classic,
            crate::graphics::TerrainFilter::Smooth,
            crate::graphics::TerrainFilter::Nearest,
        ] {
            let report = asset
                .prepare_terrain(filter, true, &root, None)
                .unwrap()
                .unwrap();
            assert_eq!(report["actual"], "off");
            assert_eq!(report["rendering"], serde_json::to_value(filter).unwrap());
            assert!(asset.reconstructed.is_none());
            assert!(asset.reconstruction_notice.is_some());
            asset.reconstructed = Some(std::sync::Arc::new(vec![255]));
            assert!(
                asset
                    .prepare_terrain(filter, false, &root, None)
                    .unwrap()
                    .is_none()
            );
            assert!(asset.reconstructed.is_none() && asset.reconstruction_notice.is_none());
        }
        assert!(!root.exists());
    }

    #[test]
    fn asymmetric_terrain_preserves_physics_axes_uv_and_height_boundaries() {
        let mut asset = Asset {
            objects: Vec::new(),
            surroundings: None,
            preview_material: None,
            name: "fixture".into(),
            world_size: 63.,
            view_angle: 60,
            view_rotation: 0,
            original_zoom: 105,
            camera_height: 100,
            ai_line: vec![],
            water_level: 0.,
            landmap: vec![0; 512 * 512],
            reconstructed: None,
            reconstruction_notice: None,
            race_surface: None,
            pristine: None,
            heights: vec![0; 4096],
            land_colors: vec![[0; 3]; 16],
            runtime_colors: vec![[0; 3]; 48],
            runtime_mark_colors: vec![[0; 3]; 48],
            water_color: [0; 3],
            starts: vec![],
            gr1_moving_styles: BTreeMap::new(),
            omitted_objects: BTreeMap::new(),
            unknown_land_ids: vec![],
            scenery: None,
            collision_scenery_visible: false,
        };
        for z in 0..64 {
            for x in 0..64 {
                asset.heights[z * 64 + x] = (x + 2 * z) as u8;
            }
        }
        assert!((asset.height(0.5, 0.5) - 0.075).abs() < 1e-6);
        assert!((asset.height(63., 63.) - 9.45).abs() < 1e-5);
        assert_eq!(asset.height(-1., -1.), 0.);
        assert!(!asset.contains(64., 10.));
        let mesh = terrain_mesh(&asset);
        let Some(VertexAttributeValues::Float32x3(p)) = mesh.attribute(Mesh::ATTRIBUTE_POSITION)
        else {
            panic!()
        };
        assert_eq!(p[1], [1., 0.05, 0.]);
        assert_eq!(p[64], [0., 0.1, -1.]);
        let Some(VertexAttributeValues::Float32x2(uv)) = mesh.attribute(Mesh::ATTRIBUTE_UV_0)
        else {
            panic!()
        };
        assert_eq!(uv[0], [0., 0.]);
        assert_eq!(uv[4095], [1., 1.]);
        let Some(VertexAttributeValues::Float32x3(n)) = mesh.attribute(Mesh::ATTRIBUTE_NORMAL)
        else {
            panic!()
        };
        assert!(n.iter().all(|v| v[1] > 0.));

        // Check the perimeter on small and large worlds as well as this slope:
        // exposed faces must point toward their visible side, fit the scene
        // bounds, and meet the terrain without intruding into the world.
        for size in [1., 63., 255.] {
            asset.world_size = size;
            let wall = boundary_wall_mesh(&asset);
            let Some(VertexAttributeValues::Float32x3(positions)) =
                wall.attribute(Mesh::ATTRIBUTE_POSITION)
            else {
                panic!()
            };
            let Some(VertexAttributeValues::Float32x3(normals)) =
                wall.attribute(Mesh::ATTRIBUTE_NORMAL)
            else {
                panic!()
            };
            let bounds = asset.bounds();
            let center = Vec3::new(size * 0.5, 0., -size * 0.5);
            let mut caps = 0;
            for (point, normal) in positions.iter().zip(normals) {
                let point = Vec3::from(*point);
                let normal = Vec3::from(*normal);
                assert!(
                    point.cmpge(bounds.0).all() && point.cmple(bounds.1).all(),
                    "wall point {point:?} outside scene bounds on world size {size}"
                );
                assert!(normal.is_finite() && (normal.length() - 1.).abs() < 1e-5);
                if normal.y > 0. {
                    caps += 1;
                    continue;
                }
                let inside = asset.contains(point.x, -point.z);
                let toward_center = (center - point).with_y(0.);
                assert_eq!(normal.dot(toward_center) > 0., inside);
                if inside {
                    assert!(point.x == 0. || point.x == size || point.z == 0. || point.z == -size);
                    let clearance = point.y - asset.height(point.x, -point.z);
                    assert!(clearance.abs() < 1e-5 || (clearance - 1.2).abs() < 1e-5);
                }
            }
            assert_eq!(caps, 4 * 63 * 6);
        }
    }
}
