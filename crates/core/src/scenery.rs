//! Static procedural scenery. Source coordinates are already placed on terrain.
use anyhow::{Result, ensure};
use bevy::{asset::RenderAssetUsages, mesh::PrimitiveTopology, prelude::*};
use serde::Deserialize;
use std::collections::BTreeMap;
mod fixtures;
pub mod flags;
pub mod gallery;
pub mod ground_lighting;
mod reduction;
mod solids;
pub mod stand_lighting;
#[cfg(test)]
mod surface_tests;
mod trees;
pub mod wind;

use reverserally_visual::visual_lighting::{Primitive, Shape, emission, luminous};
use reverserally_visual::visual_mesh::{Speckled, speckle_colors, speckled};
#[derive(Deserialize)]
pub struct Asset {
    /// From the launch payload, not the view's JSON.
    #[serde(skip)]
    primitives: Vec<Primitive>,
    #[serde(skip)]
    face_masks: Vec<u16>,
    #[serde(skip)]
    sway: Vec<Option<wind::Leaves>>,
    palette: Vec<[u8; 3]>,
    rendered_objects: BTreeMap<String, usize>,
    approximate_objects: BTreeMap<String, usize>,
    pub status: String,
}

impl Asset {
    /// The view's scenery summary; its primitives come from the payload.
    pub fn new(view: &reverserally_engine::assets::visual::SceneryView) -> Self {
        Self {
            primitives: Vec::new(),
            face_masks: Vec::new(),
            sway: Vec::new(),
            palette: view.palette.clone(),
            rendered_objects: view.rendered_objects.clone(),
            approximate_objects: view.approximate_objects.clone(),
            status: view.status.clone(),
        }
    }
    pub fn palette(&self) -> &[[u8; 3]] {
        &self.palette
    }
    /// The scenery's primitives, which launches carry in their payload.
    pub fn set_primitives(&mut self, source: Vec<reverserally_engine::scenery_native::Primitive>) {
        self.face_masks.clear();
        self.sway.clear();
        self.primitives = source.into_iter().map(Into::into).collect();
    }

    /// Cached fixture light from every primitive, which `prepare` bakes into
    /// scenery meshes.
    pub fn lighting_field(&self) -> reverserally_visual::visual_lighting::static_lighting::Field {
        reverserally_visual::visual_lighting::static_lighting::Field::new(
            reverserally_visual::visual_lighting::Scene {
                primitives: &self.primitives,
                face_masks: &self.face_masks,
            },
        )
    }

    pub fn apply_palette(&mut self, colors: &[[u8; 3]]) {
        self.palette = colors.to_vec();
    }
    /// Presentation geometry generated beside a track rather than from its file.
    pub fn native(
        source: Vec<reverserally_engine::scenery_native::Primitive>,
        palette: &[[u8; 3]],
        status: &str,
    ) -> Self {
        Self {
            primitives: source.into_iter().map(Into::into).collect(),
            face_masks: Vec::new(),
            sway: Vec::new(),
            palette: palette.to_vec(),
            rendered_objects: BTreeMap::new(),
            approximate_objects: BTreeMap::new(),
            status: status.into(),
        }
    }
    pub fn primitives_for_tests(&self) -> &[Primitive] {
        &self.primitives
    }
    /// Horizontal track-axis extents of geometry reaching beyond the square.
    pub fn outside_extents(&self, size: f32) -> Vec<[f32; 4]> {
        self.primitives
            .iter()
            .filter_map(|primitive| {
                let mut extent = [
                    f32::INFINITY,
                    f32::INFINITY,
                    f32::NEG_INFINITY,
                    f32::NEG_INFINITY,
                ];
                for p in triangles(primitive).into_iter().flatten() {
                    extent = [
                        extent[0].min(p.x),
                        extent[1].min(p.z),
                        extent[2].max(p.x),
                        extent[3].max(p.z),
                    ];
                }
                (extent[0] < -0.25
                    || extent[1] < -0.25
                    || extent[2] > size + 0.25
                    || extent[3] > size + 0.25)
                    .then_some(extent)
            })
            .collect()
    }
    pub fn prepare(&mut self, graphics: crate::graphics::Settings) -> serde_json::Value {
        let stats = self.prepare_quietly(graphics);
        info!("Scenery reduction: {stats}");
        stats
    }
    pub fn prepare_quietly(&mut self, graphics: crate::graphics::Settings) -> serde_json::Value {
        self.vary(graphics);
        let (stats, sway) = reduction::apply(&mut self.primitives);
        self.sway = sway;
        let mut stats = serde_json::to_value(stats).unwrap();
        let plan = solids::reduce(&self.primitives);
        self.face_masks = plan.masks;
        stats["solids"] = serde_json::to_value(plan.stats).unwrap();
        stats
    }
    /// The foliage the race shows, before `prepare` drops hidden faces.
    pub fn vary(&mut self, graphics: crate::graphics::Settings) {
        self.apply_tree_variation();
        if !graphics.trees {
            self.hide_trees();
        }
        if !graphics.bushes {
            self.hide_bushes();
        }
    }
    /// Renderer-only diagnostic: physical objects and native recipes stay intact.
    pub fn hide_trees(&mut self) {
        self.face_masks.clear();
        self.sway.clear();
        self.primitives.retain(|p| {
            !matches!(p.kind, 4 | 5 | 19 | 20) && !reverserally_engine::gr2_objects::is_tree(p.kind)
        });
    }

    pub fn hide_bushes(&mut self) {
        self.face_masks.clear();
        self.sway.clear();
        self.primitives.retain(|p| !matches!(p.kind, 6 | 162));
    }

    pub fn apply_tree_variation(&mut self) {
        self.face_masks.clear();
        self.sway.clear();
        trees::apply(&mut self.primitives);
    }
    /// Read-only projections of the existing recipe geometry; no new RNG or recipes.
    pub fn ground_shadow_faces(&self) -> impl Iterator<Item = (u8, [Vec3; 3])> + '_ {
        self.primitives
            .iter()
            .filter(|p| {
                matches!(p.kind, 4..=6 | 17..=20 | 22 | 30 | 162 | 221)
                    || reverserally_engine::gr2_objects::is_tree(p.kind)
            })
            .filter(|p| {
                p.kind != 22
                    || matches!(p.shape, Shape::Box)
                        && p.points[1..].iter().map(|a| a[1].abs()).sum::<f32>() < 2.1
            })
            .flat_map(|p| triangles(p).into_iter().map(move |face| (p.kind, face)))
    }
    pub fn concrete_color(&self) -> Color {
        let [r, g, b] = self.palette[144];
        Color::srgb_u8(r, g, b)
    }

    pub fn expand_bounds(&self, bounds: &mut crate::graphics::scene::Bounds) {
        for primitive in &self.primitives {
            for face in triangles(primitive) {
                for p in face {
                    bounds.include(Vec3::new(p.x, p.y, -p.z));
                }
            }
        }
    }
    pub fn validate(&self) -> Result<()> {
        ensure!(self.palette.len() == 256, "Invalid scenery palette");
        ensure!(
            self.primitives.len() <= reverserally_engine::scenery_native::MAX_PRIMITIVES,
            "Scenery budget exceeded"
        );
        for primitive in &self.primitives {
            let count = match primitive.shape {
                Shape::Triangle => 3,
                Shape::Box => 4,
            };
            ensure!(primitive.points.len() == count, "Invalid scenery primitive");
            ensure!(
                primitive
                    .points
                    .iter()
                    .flatten()
                    .all(|v| v.is_finite() && v.abs() <= 65536.),
                "Invalid scenery coordinates"
            );
        }
        Ok(())
    }

    pub fn label(&self) -> String {
        let rendered = self.rendered_objects.values().sum::<usize>();
        let approximate = self.approximate_objects.values().sum::<usize>();
        if rendered + approximate == 0 {
            format!(" / scenery {}", self.status)
        } else {
            format!(" / {rendered} objects + {approximate} static previews")
        }
    }
}

fn triangles(primitive: &Primitive) -> Vec<[Vec3; 3]> {
    reverserally_visual::visual_mesh::scenery_triangles(primitive)
}

fn palette_index(surface: u8) -> usize {
    reverserally_visual::visual_mesh::palette_index(surface)
}

fn uniform_color(mesh: &mut Mesh) -> Option<Color> {
    use bevy::mesh::VertexAttributeValues;
    let VertexAttributeValues::Float32x4(colors) = mesh.attribute(Mesh::ATTRIBUTE_COLOR)? else {
        return None;
    };
    let color = *colors.first()?;
    if !colors.iter().all(|value| *value == color) {
        return None;
    }
    mesh.remove_attribute(Mesh::ATTRIBUTE_COLOR);
    Some(Color::linear_rgba(color[0], color[1], color[2], color[3]))
}

/// Gallery and racing share geometry, material roles and fitted light fixtures.
pub fn gallery_mesh(
    source: Vec<reverserally_engine::scenery_native::Primitive>,
    palette: &[[u8; 3]],
) -> Mesh {
    let asset = gallery_asset(source, palette);
    build_mesh_visible(
        asset
            .primitives
            .iter()
            .zip(asset.face_masks.iter().copied()),
        palette,
    )
}

pub fn gallery_asset(
    source: Vec<reverserally_engine::scenery_native::Primitive>,
    palette: &[[u8; 3]],
) -> Asset {
    let primitives: Vec<_> = source
        .into_iter()
        .map(|p| Primitive {
            kind: p.kind,
            shape: if p.shape == "box" {
                Shape::Box
            } else {
                Shape::Triangle
            },
            color: p.color,
            points: p.points,
        })
        .collect();
    // The gallery must omit the same internal solid faces as a loaded race.
    // In particular, closed porch panels can cover an entire neighbouring face.
    let face_masks = solids::reduce(&primitives).masks;
    Asset {
        primitives,
        face_masks,
        sway: Vec::new(),
        palette: palette.to_vec(),
        rendered_objects: BTreeMap::new(),
        approximate_objects: BTreeMap::new(),
        status: "gallery".into(),
    }
}

fn build_mesh<'a>(primitives: impl Iterator<Item = &'a Primitive>, palette: &[[u8; 3]]) -> Mesh {
    build_mesh_visible(primitives.map(|p| (p, u16::MAX)), palette)
}

fn build_mesh_visible<'a>(
    primitives: impl Iterator<Item = (&'a Primitive, u16)>,
    palette: &[[u8; 3]],
) -> Mesh {
    build_mesh_tagged(primitives, palette, |_| None)
}

/// [build_mesh_visible], with UV.x set to each face's `tag`, or zero for a
/// face without one, when any face has one.
fn build_mesh_tagged<'a>(
    primitives: impl Iterator<Item = (&'a Primitive, u16)>,
    palette: &[[u8; 3]],
    mut tag: impl FnMut(&Primitive) -> Option<f32>,
) -> Mesh {
    let mut positions = Vec::new();
    let mut normals = Vec::new();
    let mut colors = Vec::new();
    let mut baked = Vec::new();
    let mut tags = Vec::new();
    let mut tagged = false;
    let mut stand = stand_lighting::Baker::default();
    for (primitive, mask) in primitives {
        stand.observe(primitive);
        let face_tag = tag(primitive);
        tagged |= face_tag.is_some();
        let [r, g, b] = if primitive.color <= 255 {
            palette[palette_index(primitive.color as u8)]
        } else {
            [
                (primitive.color >> 16) as u8,
                (primitive.color >> 8) as u8,
                primitive.color as u8,
            ]
        };
        let color = Color::srgb_u8(r, g, b).to_linear().to_f32_array();
        for (face_id, source) in triangles(primitive).into_iter().enumerate() {
            if mask & (1 << face_id) == 0 {
                continue;
            }
            // Reflect Z and reverse winding together, retaining outward normals.
            let reflect = |p: Vec3| Vec3::new(p.x, p.y, -p.z);
            let face = [reflect(source[0]), reflect(source[2]), reflect(source[1])];
            let normal = (face[1] - face[0])
                .cross(face[2] - face[0])
                .normalize_or_zero();
            if normal == Vec3::ZERO {
                continue;
            }
            for point in face {
                positions.push(point.to_array());
                normals.push(normal.to_array());
                colors.push(color);
                tags.push([face_tag.unwrap_or(0.), 0.]);
                if primitive.kind == 14 {
                    baked.push([stand.irradiance(primitive, point, normal), 0.]);
                }
            }
        }
    }
    let mut mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors);
    if !baked.is_empty() && baked.len() == mesh.count_vertices() {
        mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, baked);
    } else if tagged {
        mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, tags);
    }
    mesh
}

/// Luminous window/fixture mesh. Its stand material holds the full authored
/// emission, which the shader fades with recorded time.
#[derive(Component)]
pub struct SceneryGlow;

pub fn spawn(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    asset: &Asset,
) -> Vec<Entity> {
    let prepared = prepare(asset, &asset.lighting_field());
    let shared = Materials::new(materials);
    spawn_prepared(commands, meshes, materials, &shared, prepared)
}

/// One mesh of a prepared scene, in the race's draw order.
enum Part {
    Flag((Mesh, flags::FlagCloth, bevy::camera::primitives::Aabb)),
    /// Shared paint, or its own colour for uniform foliage.
    Plain {
        mesh: Mesh,
        closed: bool,
        material: Option<StandardMaterial>,
        water_deck: bool,
    },
    /// Cached fixture fill, stands, vehicle paint and speckled ramps.
    Stand {
        mesh: Mesh,
        base: StandardMaterial,
        speckle: Option<stand_lighting::Speckle>,
        sway: Option<wind::Leaves>,
        water_deck: bool,
    },
    Glow {
        mesh: Mesh,
        base: StandardMaterial,
        emission: LinearRgba,
    },
}

/// Scenery meshes and materials, prepared off the main thread. The editor
/// prepares one per placed object so each can move independently.
pub struct Prepared(Vec<Part>);

/// Opaque paint shared by the water decks of one spawn, which the ground's
/// water material replaces. Other plain scenery shares a colour-preserving
/// [stand_lighting::insert_paint] material per spawn.
pub struct Materials {
    open: Handle<StandardMaterial>,
    closed: Handle<StandardMaterial>,
}
impl Materials {
    pub fn new(materials: &mut Assets<StandardMaterial>) -> Self {
        Self {
            open: materials.add(scenery_material(false)),
            closed: materials.add(scenery_material(true)),
        }
    }
}

/// Build meshes with fill lighting baked from `field`, the whole scene's
/// cached lights. Pure CPU work: no assets, entities or world access.
pub fn prepare(
    asset: &Asset,
    field: &reverserally_visual::visual_lighting::static_lighting::Field,
) -> Prepared {
    let mut parts = Vec::new();
    let paint = scenery_material(false);
    let solid_paint = scenery_material(true);
    let mut kinds = BTreeMap::<_, Vec<(usize, &Primitive)>>::new();
    for (id, primitive) in asset.primitives.iter().enumerate() {
        let sway = asset.sway.get(id).copied().flatten();
        kinds
            .entry((primitive.kind, sway))
            .or_default()
            .push((id, primitive));
    }
    // Wind and stationary faces can share a paint code, even within one bush.
    for (&(kind, sway), primitives) in &kinds {
        // GR2 parked car, trailer, truck and van: lower reflectance. Every
        // scenery surface but glows preserves colour under the tone curve.
        let vehicle_paint = matches!(kind, 233..=236);
        if kind == 179 {
            parts.push(Part::Flag(flags::prepare(
                primitives.iter().map(|(_, p)| *p),
                &asset.palette,
            )));
        }
        for closed in [true, false] {
            if kind == 179 && !closed {
                continue;
            }
            let base_paint = if closed { &solid_paint } else { &paint };
            // Speckled kinds batch each speckled code on its own.
            for group in speckle_groups(kind, primitives.iter().map(|(_, p)| *p), &asset.palette) {
                let mut mesh = build_mesh_visible(
                    primitives
                        .iter()
                        .copied()
                        .filter(|(_, p)| {
                            !luminous(p)
                                && closed_solid(p) == closed
                                && in_group(kind, group, p, &asset.palette)
                        })
                        .map(|(id, p)| (p, asset.face_masks.get(id).copied().unwrap_or(u16::MAX))),
                    &asset.palette,
                );
                if mesh.count_vertices() > 0 {
                    let receives_fill = field.bake_mesh(&mut mesh, Transform::default(), !closed);
                    let mut base = if !closed
                        && matches!(kind, 4 | 5 | 19 | 20)
                        && let Some(base_color) = uniform_color(&mut mesh)
                    {
                        StandardMaterial {
                            base_color,
                            ..base_paint.clone()
                        }
                    } else {
                        base_paint.clone()
                    };
                    if vehicle_paint {
                        base.reflectance = 0.1;
                        if !mesh.contains_attribute(Mesh::ATTRIBUTE_UV_0) {
                            mesh.insert_attribute(
                                Mesh::ATTRIBUTE_UV_0,
                                vec![[0.; 2]; mesh.count_vertices()],
                            );
                        }
                    }
                    let water_deck = reverserally_engine::local_water::paved_deck(kind)
                        || matches!(kind, 16 | 220 | 229);
                    let speckle = group.and_then(|code| {
                        Some(stand_lighting::Speckle {
                            ramp: speckle_colors(kind, code, &asset.palette)?,
                            foliage: speckled(kind)? == Speckled::Foliage,
                        })
                    });
                    parts.push(
                        if kind == 14 || receives_fill || vehicle_paint || speckle.is_some() {
                            Part::Stand {
                                mesh,
                                base,
                                speckle,
                                sway,
                                water_deck,
                            }
                        } else {
                            Part::Plain {
                                mesh,
                                closed,
                                material: (base.base_color != base_paint.base_color)
                                    .then_some(base),
                                water_deck,
                            }
                        },
                    );
                }
            }
            let mesh = build_mesh_visible(
                primitives
                    .iter()
                    .copied()
                    .filter(|(_, p)| luminous(p) && closed_solid(p) == closed)
                    .map(|(id, p)| (p, asset.face_masks.get(id).copied().unwrap_or(u16::MAX))),
                &asset.palette,
            );
            if mesh.count_vertices() > 0 {
                parts.push(Part::Glow {
                    mesh,
                    base: base_paint.clone(),
                    emission: emission(kind),
                });
            }
        }
    }
    let fixtures = fixtures::build(&asset.primitives);
    if !fixtures.heads.is_empty() {
        parts.push(Part::Glow {
            mesh: build_mesh(fixtures.heads.iter(), &asset.palette),
            base: solid_paint,
            emission: LinearRgba::rgb(4000., 3600., 2880.),
        });
    }
    Prepared(parts)
}

/// Add prepared meshes and spawn their entities. Plain open and closed
/// scenery shares one colour-preserving material each; water decks share
/// `shared` until the ground's water material replaces it.
pub fn spawn_prepared(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    shared: &Materials,
    prepared: Prepared,
) -> Vec<Entity> {
    let mut entities = Vec::new();
    let mut painted = [Vec::new(), Vec::new()];
    for part in prepared.0 {
        let (entity, water_deck) = match part {
            Part::Flag(flag) => {
                let entity = flags::spawn(commands, meshes, flag);
                painted[0].push(entity);
                (entity, false)
            }
            Part::Plain {
                mesh,
                closed,
                material,
                water_deck,
            } => {
                let entity = commands
                    .spawn((crate::track::PaletteGeometry, Mesh3d(meshes.add(mesh))))
                    .id();
                match material {
                    Some(material) if water_deck => {
                        commands
                            .entity(entity)
                            .insert(MeshMaterial3d(materials.add(material)));
                    }
                    Some(material) => {
                        stand_lighting::insert_paint(commands, material, vec![entity])
                    }
                    None if water_deck => {
                        let material = if closed { &shared.closed } else { &shared.open };
                        commands
                            .entity(entity)
                            .insert(MeshMaterial3d(material.clone()));
                    }
                    None => painted[usize::from(closed)].push(entity),
                }
                (entity, water_deck)
            }
            Part::Stand {
                mesh,
                base,
                speckle,
                sway,
                water_deck,
            } => {
                let entity = stand_lighting::spawn(commands, meshes.add(mesh), base, speckle);
                if let Some(leaves) = sway {
                    commands.entity(entity).insert(leaves);
                }
                (entity, water_deck)
            }
            Part::Glow {
                mesh,
                base,
                emission,
            } => (
                spawn_glow(commands, meshes.add(mesh), base, emission),
                false,
            ),
        };
        if water_deck {
            commands
                .entity(entity)
                .insert(crate::local_water::GlobalWaterDeck);
        }
        entities.push(entity);
    }
    let [open, closed] = painted;
    stand_lighting::insert_paint(commands, scenery_material(false), open);
    stand_lighting::insert_paint(commands, scenery_material(true), closed);
    entities
}

fn spawn_glow(
    commands: &mut Commands,
    mesh: Handle<Mesh>,
    base: StandardMaterial,
    emission: LinearRgba,
) -> Entity {
    let entity = stand_lighting::spawn_glow(
        commands,
        mesh,
        StandardMaterial {
            emissive: emission,
            ..base
        },
    );
    commands.entity(entity).insert(SceneryGlow);
    entity
}

/// A speckled kind's batches: its plain faces (`None`), then each speckled
/// colour on its own. Other kinds keep one batch.
fn speckle_groups<'a>(
    kind: u8,
    primitives: impl Iterator<Item = &'a Primitive>,
    palette: &[[u8; 3]],
) -> Vec<Option<u32>> {
    let mut groups = vec![None];
    if speckled(kind).is_some() {
        let colors: std::collections::BTreeSet<_> = primitives
            .map(|p| p.color)
            .filter(|&c| speckle_colors(kind, c, palette).is_some())
            .collect();
        groups.extend(colors.into_iter().map(Some));
    }
    groups
}

fn in_group(kind: u8, group: Option<u32>, p: &Primitive, palette: &[[u8; 3]]) -> bool {
    match group {
        Some(color) => p.color == color,
        None => speckle_colors(kind, p.color, palette).is_none(),
    }
}

fn closed_solid(p: &Primitive) -> bool {
    reverserally_visual::visual_lighting::closed_solid(p)
}

/// Closed and open meshes of plain generated vegetation, for materials
/// without fitted fixture lighting. A face that speckles with Classic foliage
/// carries one plus its ramp's index in `ramps` as UV.x, adding the ramp when
/// new, so meshes sharing `ramps` share one material.
pub fn plain_meshes(asset: &Asset, ramps: &mut Vec<[[u8; 3]; 3]>) -> Vec<(Mesh, bool)> {
    [true, false]
        .into_iter()
        .filter_map(|closed| {
            let mesh = build_mesh_tagged(
                asset
                    .primitives
                    .iter()
                    .enumerate()
                    .filter(|(_, p)| !luminous(p) && closed_solid(p) == closed)
                    .map(|(id, p)| (p, asset.face_masks.get(id).copied().unwrap_or(u16::MAX))),
                &asset.palette,
                |p| {
                    let ramp = speckle_colors(p.kind, p.color, &asset.palette)
                        .filter(|_| speckled(p.kind) == Some(Speckled::Foliage))?;
                    let index = ramps.iter().position(|r| *r == ramp).unwrap_or_else(|| {
                        ramps.push(ramp);
                        ramps.len() - 1
                    });
                    Some((index + 1) as f32)
                },
            );
            (mesh.count_vertices() > 0).then_some((mesh, closed))
        })
        .collect()
}

pub fn scenery_material(closed: bool) -> StandardMaterial {
    StandardMaterial {
        perceptual_roughness: 0.85,
        reflectance: 0.15,
        cull_mode: closed.then_some(bevy::render::render_resource::Face::Back),
        double_sided: !closed,
        ..default()
    }
}

#[cfg(test)]
pub mod tests {

    #[test]
    fn gr2_paint_is_independent_of_the_gr1_palette() {
        use reverserally_engine::{gr2_objects, scenery_native};
        let mut source = Vec::new();
        gr2_objects::generate(
            &scenery_native::Object {
                kind: 208,
                style: 1,
                position: [0.; 3],
                axis: [0., 0., 1.],
            },
            &mut source,
        )
        .unwrap();
        let primitives: Vec<_> = source
            .into_iter()
            .map(|p| Primitive {
                kind: p.kind,
                shape: if p.shape == "box" {
                    Shape::Box
                } else {
                    Shape::Triangle
                },
                color: p.color,
                points: p.points,
            })
            .collect();
        let a = build_mesh(primitives.iter(), &[[0, 0, 0]; 256]);
        let b = build_mesh(primitives.iter(), &[[255, 255, 255]; 256]);
        assert_eq!(
            a.attribute(Mesh::ATTRIBUTE_COLOR),
            b.attribute(Mesh::ATTRIBUTE_COLOR)
        );
    }
    use super::*;
    use bevy::ecs::system::RunSystemOnce;

    #[test]
    fn hiding_trees_preserves_bushes_buildings_and_other_scenery() {
        use reverserally_engine::scenery_native::{Object, Terrain, generate};
        let native = generate(
            &Terrain {
                world_size: 200.,
                heights: vec![0; 4096],
                water_level: 0.,
            },
            &[4, 5, 19, 20, 6, 8, 9, 21, 30].map(|kind| Object {
                style: 0,
                kind,
                position: [50., 0., 50.],
                axis: [1., 0., 0.],
            }),
        )
        .unwrap();
        {
            let mut asset = Asset {
                face_masks: Vec::new(),
                sway: Vec::new(),
                primitives: serde_json::from_value(serde_json::to_value(&native).unwrap()).unwrap(),
                palette: vec![[90, 130, 170]; 256],
                rendered_objects: BTreeMap::new(),
                approximate_objects: BTreeMap::new(),
                status: "test".into(),
            };
            asset.apply_tree_variation();
            let snapshot = |p: &Primitive| {
                (
                    p.kind,
                    p.color,
                    std::mem::discriminant(&p.shape),
                    p.points.clone(),
                )
            };
            let expected: Vec<_> = asset
                .primitives
                .iter()
                .filter(|p| !matches!(p.kind, 4 | 5 | 19 | 20))
                .map(snapshot)
                .collect();
            let count = asset.primitives.len();
            asset.hide_trees();
            asset.validate().unwrap();
            assert!(asset.primitives.len() < count);
            assert_eq!(
                asset.primitives.iter().map(snapshot).collect::<Vec<_>>(),
                expected
            );
            for kind in [6, 8, 9, 21, 30] {
                assert!(asset.primitives.iter().any(|p| p.kind == kind));
            }
            let without_bushes = asset
                .primitives
                .iter()
                .filter(|p| p.kind != 6)
                .map(snapshot)
                .collect::<Vec<_>>();
            asset.hide_bushes();
            asset.validate().unwrap();
            assert_eq!(
                asset.primitives.iter().map(snapshot).collect::<Vec<_>>(),
                without_bushes
            );
            assert!(
                asset
                    .ground_shadow_faces()
                    .all(|(kind, _)| !matches!(kind, 4 | 5 | 19 | 20))
            );
        }
    }

    pub(super) fn lighting_asset() -> Asset {
        use reverserally_engine::scenery_native::{Object, Terrain, generate};
        let primitives = generate(
            &Terrain {
                world_size: 255.,
                heights: vec![0; 4096],
                water_level: 0.,
            },
            &[8, 11, 12, 13, 14, 27, 28, 30, 9].map(|kind| Object {
                style: 0,
                kind,
                position: [50., 0., 50.],
                axis: [1., 0., 0.],
            }),
        )
        .unwrap();
        Asset {
            face_masks: Vec::new(),
            sway: Vec::new(),
            primitives: serde_json::from_value(serde_json::to_value(primitives).unwrap()).unwrap(),
            palette: vec![[90, 130, 170]; 256],
            rendered_objects: BTreeMap::new(),
            approximate_objects: BTreeMap::new(),
            status: "test".into(),
        }
    }

    #[test]
    fn scenery_lights_follow_recorded_time_independently_of_the_headlight_toggle() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins);
        app.insert_resource(Assets::<Mesh>::default());
        app.insert_resource(Assets::<StandardMaterial>::default());
        app.world_mut()
            .spawn((crate::render_shared::FollowCamera, Transform::default()));
        let fixture = crate::test_fixture::Fixture::new();
        let (bridge, ready) = crate::bridge::Bridge::start(
            &fixture.0,
            serde_json::json!({"roster":fixture.0.join("roster.json"), "track":fixture.0.join("test.trk"), "palette":fixture.0.join("test.pal"), "no_scenery":true}),
        ).unwrap();
        let mut sim = crate::simulation::Simulation::new(
            bridge, ready, &fixture.0.join("unused"),
            serde_json::json!({"recording":"off","points":reverserally_engine::settings::Points::default()}),
            None, None,
        ).unwrap();

        sim.lighting.cycle_minutes = 1;
        let before = sim.bridge.world().unwrap().fields();
        app.insert_non_send(sim);
        app.world_mut()
            .run_system_once(
                |mut commands: Commands,
                 mut meshes: ResMut<Assets<Mesh>>,
                 mut materials: ResMut<Assets<StandardMaterial>>| {
                    spawn(
                        &mut commands,
                        &mut meshes,
                        &mut materials,
                        &lighting_asset(),
                    );
                },
            )
            .unwrap();
        app.world_mut().flush();
        let entity_count = app.world().entities().len();
        // Includes dawn/dusk, wrap to day, and seeking back into night.
        for (tick, on) in [
            (0, false),
            (1400, true),
            (3000, true),
            (4600, true),
            (6000, false),
            (3000, true),
        ] {
            app.world_mut()
                .non_send_mut::<crate::simulation::Simulation>()
                .current
                .source_tick = tick;
            let built = app
                .world()
                .resource::<Assets<stand_lighting::StandMaterial>>()
                .iter()
                .map(|(id, m)| (id, m.extension.strength, m.base.emissive))
                .collect::<Vec<_>>();
            app.world_mut()
                .run_system_once(crate::light_fade::update)
                .unwrap();
            assert_eq!(app.world().entities().len(), entity_count);
            let world = app.world_mut();
            let expected = world
                .non_send::<crate::simulation::Simulation>()
                .lighting
                .sample(tick, 0.)
                .headlights;
            // Recorded time reaches every stand/glow mesh through its tag; the
            // materials, and therefore their pipelines, remain exactly as built.
            let stands = world.resource::<Assets<stand_lighting::StandMaterial>>();
            assert!(!stands.is_empty());
            assert_eq!(
                stands
                    .iter()
                    .map(|(id, m)| (id, m.extension.strength, m.base.emissive))
                    .collect::<Vec<_>>(),
                built
            );
            let mut query = world
                .query_filtered::<Entity, With<MeshMaterial3d<stand_lighting::StandMaterial>>>();
            let meshes: Vec<_> = query.iter(world).collect();
            for entity in meshes {
                let strength = crate::light_fade::read(world, entity).unwrap();
                assert_eq!(strength, expected);
                assert_eq!(strength > 0., on);
            }
            let mut query = world.query_filtered::<
                &MeshMaterial3d<stand_lighting::StandMaterial>,
                With<SceneryGlow>,
            >();
            let glows: Vec<_> = query.iter(world).map(|m| m.0.clone()).collect();
            assert_eq!(glows.len(), 7);
            for handle in glows {
                let material = world
                    .resource::<Assets<stand_lighting::StandMaterial>>()
                    .get(&handle)
                    .unwrap();
                // The full authored emission stays in the material at any time.
                assert_eq!(material.extension.strength.x, 1.);
                assert!(material.base.emissive.red > 0.);
            }
            assert_eq!(world.query::<&SpotLight>().iter(world).count(), 0);
            assert_eq!(
                world
                    .non_send::<crate::simulation::Simulation>()
                    .bridge
                    .world()
                    .unwrap()
                    .fields(),
                before
            );
        }
    }

    #[test]
    fn dense_scenery_validates_and_keeps_every_rendered_triangle() {
        let mut asset = Asset {
            face_masks: Vec::new(),
            sway: Vec::new(),
            primitives: (0..250_001)
                .map(|_| Primitive {
                    kind: 5,
                    shape: Shape::Triangle,
                    color: 144,
                    points: vec![[0., 1., 0.], [1., 1., 0.], [0., 1., 1.]],
                })
                .collect(),
            palette: vec![[255, 0, 0]; 256],
            rendered_objects: BTreeMap::new(),
            approximate_objects: BTreeMap::new(),
            status: "native-procedural".into(),
        };
        asset.validate().unwrap();
        let mesh = build_mesh(asset.primitives.iter(), &asset.palette);
        assert_eq!(mesh.count_vertices(), 250_001 * 3);
        asset.primitives[250_000].points[0][0] = f32::NAN;
        assert!(asset.validate().is_err());
    }
}
