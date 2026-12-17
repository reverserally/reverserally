//! Apply the race scenery lighting to isolated gallery layers, without a simulation.
use super::*;
use crate::ground_material::{GroundDetail, GroundMaterial};

const FLOOR_SIZE: f32 = 100.;
const FLOOR_HEIGHT: f32 = -0.055;

/// Give each specimen its own cached field and material, isolated by render layer.
pub fn floor(commands: &mut Commands, meshes: &mut Assets<Mesh>, asset: &Asset) -> Entity {
    let mut mesh = Plane3d::default()
        .mesh()
        .size(FLOOR_SIZE, FLOOR_SIZE)
        .build();
    // Scenery renders source Z reflected. Explicit UVs keep the baked field in
    // the same source X/Z coordinates as the production terrain mesh.
    let bevy::mesh::VertexAttributeValues::Float32x3(positions) =
        mesh.attribute(Mesh::ATTRIBUTE_POSITION).unwrap()
    else {
        unreachable!()
    };
    let uv: Vec<[f32; 2]> = positions
        .iter()
        .map(|p| [p[0] / FLOOR_SIZE + 0.5, -p[2] / FLOOR_SIZE + 0.5])
        .collect();
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uv);
    let (lightmap, enabled) = super::ground_lighting::bake(
        Some(asset),
        Vec2::splat(-FLOOR_SIZE * 0.5),
        FLOOR_SIZE,
        FLOOR_HEIGHT,
        |_| FLOOR_HEIGHT,
    );
    let entity = commands
        .spawn((
            Mesh3d(meshes.add(mesh)),
            Transform::from_xyz(0., FLOOR_HEIGHT, 0.),
            crate::light_fade::Faded,
        ))
        .id();
    commands.queue(move |world: &mut World| {
        world.init_resource::<Assets<Image>>();
        world.init_resource::<Assets<GroundMaterial>>();
        let mut images = world.resource_mut::<Assets<Image>>();
        let blank = images.add(super::ground_lighting::bake(None, Vec2::ZERO, 1., 0., |_| 0.).0);
        let detail = GroundDetail {
            pattern_material: blank.clone(),
            pattern_palette: blank.clone(),
            pattern_ramps: [Vec4::ZERO; 48],
            scenery_lightmap: images.add(lightmap),
            scenery_light: Vec4::new(0., f32::from(enabled), 0., 0.),
            atmosphere: Vec4::ZERO,
            wetness: Vec4::ZERO,
            water_cells: crate::local_water::empty(&mut images),
            water_material: blank.clone(),
            water_grid: Vec4::ZERO,
            strength: Vec4::ZERO,
            surface: blank.clone(),
            paint: blank.clone(),
            paint_delta: blank.clone(),
            skids: blank.clone(),
            ground_shadows: blank.clone(),
            extra_paint: blank,
            paint_colors: [Vec4::ZERO; 6],
        };
        let material = world
            .resource_mut::<Assets<GroundMaterial>>()
            .add(GroundMaterial {
                base: StandardMaterial {
                    base_color: Color::srgb(0.23, 0.27, 0.24),
                    perceptual_roughness: 1.,
                    ..default()
                },
                extension: detail,
            });
        world.entity_mut(entity).insert(MeshMaterial3d(material));
    });
    entity
}

/// Floors, stands and glows share the race path: their meshes carry the strength.
pub fn illuminate(world: &mut World, strength: f32) {
    crate::light_fade::apply_world(world, strength);
}
