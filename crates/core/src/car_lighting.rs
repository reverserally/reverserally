//! Moving cars sample the terrain's cached illumination in world space.
//! No fixture lights, source loops or per-frame mesh/texture updates.
use bevy::{
    asset::{RenderAssetUsages, load_internal_asset, uuid_handle},
    camera::visibility::NoFrustumCulling,
    mesh::MeshVertexBufferLayoutRef,
    pbr::{ExtendedMaterial, MaterialExtension, MaterialExtensionKey, MaterialExtensionPipeline},
    prelude::*,
    render::render_resource::{
        AsBindGroup, Extent3d, RenderPipelineDescriptor, ShaderType, SpecializedMeshPipelineError,
        TextureDimension, TextureFormat,
    },
    shader::ShaderRef,
};

const SHADER: Handle<Shader> = uuid_handle!("a8b46dee-7cf1-44d8-ac28-c01acf6ba0ad");
pub type Material =
    ExtendedMaterial<StandardMaterial, crate::lighting_bindings::LightingBindings<Fill>>;

#[derive(Asset, AsBindGroup, Reflect, Debug, Clone)]
#[bind_group_data(FillKey)]
#[data(50, FillUniform, binding_array(101))]
#[bindless(index_table(range(50..54), binding(100)))]
pub struct Fill {
    pub write_ghost_depth: bool,
    /// GeneRally's palette shading for a car, its tyres, head and rims; the
    /// meshes carry the original's vertex data (see `visual_mesh::car_mesh`).
    pub original: bool,
    /// Source X/Z origin, world size, cached field enabled. The recorded
    /// dusk/dawn strength is per mesh; see [crate::light_fade].
    pub grid: Vec4,
    pub reflective: bool,
    #[texture(51)]
    #[sampler(52)]
    pub lightmap: Option<Handle<Image>>,
    #[texture(53)]
    pub heights: Option<Handle<Image>>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct FillKey {
    write_ghost_depth: bool,
    original: bool,
}
impl From<&Fill> for FillKey {
    fn from(fill: &Fill) -> Self {
        Self {
            write_ghost_depth: fill.write_ghost_depth,
            original: fill.original,
        }
    }
}
#[derive(Clone, ShaderType)]
pub struct FillUniform {
    grid: Vec4,
    reflective: u32,
}
impl From<&Fill> for FillUniform {
    fn from(fill: &Fill) -> Self {
        Self {
            grid: fill.grid,
            reflective: u32::from(fill.reflective),
        }
    }
}

// Two UNORM8 channels retain sub-millimetre height precision across the full
// GR1/GR2 height range. Their linear combination can be bilinearly filtered in
// one sample, and uses Bevy's filterable bindless texture array on every backend.
const HEIGHT_RANGE: f32 = 18.;
pub fn encode_height(height: f32) -> [u8; 4] {
    let value = (height / HEIGHT_RANGE * 65535.).round() as u16;
    let [low, high] = value.to_le_bytes();
    [high, low, 0, 255]
}
impl Default for Fill {
    fn default() -> Self {
        Self {
            reflective: false,
            write_ghost_depth: false,
            original: false,
            grid: Vec4::new(0., 0., 1., 0.),
            lightmap: None,
            heights: None,
        }
    }
}
impl MaterialExtension for Fill {
    fn fragment_shader() -> ShaderRef {
        SHADER.into()
    }

    fn specialize(
        _pipeline: &MaterialExtensionPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        layout: &MeshVertexBufferLayoutRef,
        key: MaterialExtensionKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        let key = key.bind_group_data;
        // Keep alpha blending across the fade and reject faces hidden behind
        // nearer faces already drawn.
        if key.write_ghost_depth
            && let Some(depth) = &mut descriptor.depth_stencil
        {
            depth.depth_write_enabled = Some(true);
        }
        // Only the main pass draws this shader; depth and shadow passes keep
        // Bevy's vertex stage, whose clip positions the palette stage repeats.
        let main = descriptor
            .fragment
            .as_ref()
            .is_some_and(|fragment| fragment.shader == SHADER);
        if key.original && main {
            use reverserally_visual::visual_mesh::{ATTRIBUTE_GR1_NORMAL, ATTRIBUTE_GR1_RAMP};
            descriptor.vertex.shader = SHADER;
            descriptor.vertex.buffers = vec![layout.0.get_layout(&[
                Mesh::ATTRIBUTE_POSITION.at_shader_location(0),
                ATTRIBUTE_GR1_NORMAL.at_shader_location(1),
                ATTRIBUTE_GR1_RAMP.at_shader_location(2),
            ])?];
            descriptor.vertex.shader_defs.push("GR1_ORIGINAL".into());
            if let Some(fragment) = &mut descriptor.fragment {
                fragment.shader_defs.push("GR1_ORIGINAL".into());
            }
        }
        Ok(())
    }
}

#[derive(Resource, Clone)]
pub struct Cache {
    lightmap: Handle<Image>,
    heights: Handle<Image>,
    size: f32,
    enabled: bool,
}
impl Cache {
    fn fill(&self) -> Fill {
        Fill {
            reflective: false,
            write_ghost_depth: false,
            original: false,
            grid: Vec4::new(0., 0., self.size, f32::from(self.enabled)),
            lightmap: Some(self.lightmap.clone()),
            heights: Some(self.heights.clone()),
        }
    }
}

pub struct Plugin;
#[derive(Component)]
struct Preparing;
impl bevy::prelude::Plugin for Plugin {
    fn build(&self, app: &mut App) {
        load_internal_asset!(app, SHADER, "car_lighting.wgsl", Shader::from_wgsl);
        app.add_plugins((
            MaterialPlugin::<Material>::default(),
            crate::car::StandardPartsPlugin,
        ));
        app.add_systems(Update, finish_preparation.run_if(crate::loading::idle));
    }
}

fn finish_preparation(mut commands: Commands, meshes: Query<Entity, With<Preparing>>) {
    for entity in &meshes {
        commands
            .entity(entity)
            .remove::<(Preparing, NoFrustumCulling)>();
    }
}

/// Share the exact terrain lightmap, including palette/graphics rebuilds.
/// Returns the encoded terrain heights, which standing water also samples.
pub fn install(
    commands: &mut Commands,
    images: &mut Assets<Image>,
    track: &crate::track::Asset,
    lightmap: Handle<Image>,
    enabled: bool,
) -> Handle<Image> {
    let heights = self::heights(images, track);
    let cache = Cache {
        lightmap,
        heights: heights.clone(),
        size: track.world_size,
        enabled,
    };
    commands.queue(move |world: &mut World| {
        if let Some(mut materials) = world.get_resource_mut::<Assets<Material>>() {
            for (_, material) in materials.iter_mut() {
                material.extension = Fill {
                    write_ghost_depth: material.extension.write_ghost_depth,
                    original: material.extension.original,
                    ..cache.fill()
                }
                .into();
            }
        }
        world.insert_resource(cache);
    });
    heights
}

/// The encoded terrain heights alone, for standing water without car fill.
pub fn heights(images: &mut Assets<Image>, track: &crate::track::Asset) -> Handle<Image> {
    use reverserally_engine::terrain_data::{height_sample, height_scale, height_side};
    let side = height_side(&track.heights);
    let data = (0..side * side)
        .flat_map(|i| {
            encode_height(height_sample(&track.heights, i) * height_scale(&track.heights))
        })
        .collect();
    let heights = images.add(Image::new(
        Extent3d {
            width: side as u32,
            height: side as u32,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8Unorm,
        RenderAssetUsages::default(),
    ));
    images.get_mut(&heights).unwrap().sampler = bevy::image::ImageSampler::linear();
    heights
}

/// Update a car lamp with the brightness expected by the hue-preserving shader.
pub fn set_polygon_emission(
    materials: &mut Assets<Material>,
    handle: &Handle<Material>,
    light: reverserally_engine::assets::car_hd::Light,
    headlights: f32,
    braking: bool,
) {
    let emission =
        reverserally_visual::car_visual::light_emission(light, headlights, braking) * 10000.;
    if materials
        .get(handle)
        .is_some_and(|m| m.base.emissive != emission)
    {
        materials.get_mut(handle).unwrap().base.emissive = emission;
    }
}

/// Convert this car's body, tyres, helmet and lamp polygons to game materials.
/// Deferred setup also supports renderer-free ECS tests.
pub fn attach(commands: &mut Commands, root: Entity) {
    commands.queue(move |world: &mut World| {
        let Some(handles) = world
            .get::<crate::car::GhostMaterials>(root)
            .map(|m| m.0.clone())
        else {
            return;
        };
        let original = world
            .get::<crate::car::PaintMode>(root)
            .is_some_and(|mode| mode.original);
        let fill = Fill {
            original,
            ..world
                .get_resource::<Cache>()
                .map_or_else(Fill::default, Cache::fill)
        };
        let fade = crate::light_fade::bundle(crate::light_fade::current(world));
        world.init_resource::<Assets<Material>>();
        let mut replacements = Vec::new();
        for handle in &handles {
            let Some(base) = world
                .resource::<Assets<StandardMaterial>>()
                .get(handle)
                .cloned()
            else {
                continue;
            };
            let material = world.resource_mut::<Assets<Material>>().add(Material {
                base,
                extension: fill.clone().into(),
            });
            replacements.push((handle.clone(), material));
        }
        let children = world
            .get::<Children>(root)
            .map(|c| c.iter().collect::<Vec<_>>())
            .unwrap_or_default();
        for child in children {
            let Some(old) = world.get::<MeshMaterial3d<StandardMaterial>>(child) else {
                continue;
            };
            if let Some((_, material)) = replacements
                .iter()
                .find(|(old_handle, _)| *old_handle == old.0)
            {
                world
                    .entity_mut(child)
                    .remove::<MeshMaterial3d<StandardMaterial>>()
                    // The loading camera can face away from a distant grid.
                    // Queue these pipelines before releasing the loading screen.
                    .insert((
                        MeshMaterial3d(material.clone()),
                        fade.clone(),
                        Preparing,
                        NoFrustumCulling,
                    ));
            }
        }
        world
            .entity_mut(root)
            .remove::<crate::car::GhostMaterials>()
            .insert(crate::car::GhostMaterials::<Material>(
                replacements.into_iter().map(|(_, m)| m).collect(),
            ));
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::ecs::system::RunSystemOnce;

    fn world() -> World {
        let mut world = World::new();
        world.init_resource::<Assets<Image>>();
        world.init_resource::<Assets<StandardMaterial>>();
        world.init_resource::<Assets<Material>>();
        world
    }
    fn image(world: &mut World) -> Handle<Image> {
        world.resource_mut::<Assets<Image>>().add(Image::default())
    }

    #[test]
    fn recorded_time_and_seeks_toggle_fill_without_changing_simulation_or_textures() {
        let fixture = crate::test_fixture::Fixture::new();
        let (bridge, ready) = crate::bridge::Bridge::start(&fixture.0,
            serde_json::json!({"car":fixture.0.join("test.car"),"track":fixture.0.join("test.trk"),"palette":fixture.0.join("test.pal"),"no_scenery":true})).unwrap();
        let mut sim = crate::simulation::Simulation::new(bridge, ready, &fixture.0.join("unused"),
            serde_json::json!({"recording":"off","points":reverserally_engine::settings::Points::default()}), None, None).unwrap();

        sim.lighting.cycle_minutes = 1;
        let before = sim.bridge.checkpoint().unwrap();
        let mut world = world();
        let lightmap = image(&mut world);
        let heights = image(&mut world);
        let cache = Cache {
            lightmap: lightmap.clone(),
            heights: heights.clone(),
            size: 128.,
            enabled: true,
        };
        let handle = world.resource_mut::<Assets<Material>>().add(Material {
            base: StandardMaterial::default(),
            extension: cache.fill().into(),
        });
        let mesh = world
            .spawn((MeshMaterial3d(handle.clone()), crate::light_fade::Faded))
            .id();
        world.insert_resource(cache);
        world.insert_non_send(sim);
        for (tick, lit) in [(0, false), (3000, true), (6000, false), (3000, true)] {
            world
                .non_send_mut::<crate::simulation::Simulation>()
                .current
                .source_tick = tick;
            world.run_system_once(crate::light_fade::update).unwrap();
            // The strength reaches the mesh instance; the material stays as built.
            assert_eq!(crate::light_fade::read(&world, mesh).unwrap() > 0., lit);
            let material = world.resource::<Assets<Material>>().get(&handle).unwrap();
            assert_eq!(material.extension.grid.w, 1.);
            assert_eq!(material.extension.lightmap, Some(lightmap.clone()));
            assert_eq!(material.extension.heights, Some(heights.clone()));
            assert_eq!(
                world
                    .non_send_mut::<crate::simulation::Simulation>()
                    .bridge
                    .checkpoint()
                    .unwrap(),
                before
            );
        }
    }

    /// NVIDIA's Vulkan compiler (drivers 591.59 to 621.14 at least) crashes
    /// creating a pipeline whose shader passes a bindless texture or sampler
    /// element to a function. Only texture builtins may take them directly.
    #[test]
    fn bindless_handles_reach_only_texture_builtins() {
        fn shaders(dir: &std::path::Path, found: &mut Vec<std::path::PathBuf>) {
            for entry in std::fs::read_dir(dir).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    shaders(&path, found);
                } else if path.extension().is_some_and(|ext| ext == "wgsl") {
                    found.push(path);
                }
            }
        }
        // Every crate's shaders, not only this crate's.
        let root = std::path::Path::new(env!("GAME_ROOT"));
        let mut found = Vec::new();
        shaders(&root.join("src"), &mut found);
        for member in std::fs::read_dir(root.join("crates")).unwrap() {
            let source = member.unwrap().path().join("src");
            if source.is_dir() {
                shaders(&source, &mut found);
            }
        }
        for shader in [
            "car_lighting.wgsl",
            "atmosphere.wgsl",
            "editor_overlay.wgsl",
        ] {
            assert!(found.iter().any(|path| path.ends_with(shader)), "{shader}");
        }
        for path in found {
            let source = std::fs::read_to_string(&path).unwrap();
            // Drop comments and preprocessor lines such as imports.
            let code: String = source
                .lines()
                .filter(|line| !line.trim_start().starts_with('#'))
                .map(|line| line.split("//").next().unwrap())
                .collect::<Vec<_>>()
                .join("\n");
            for name in ["bindless_textures", "bindless_samplers"] {
                for (at, _) in code.match_indices(name) {
                    let mut depth = 0;
                    let open = code[..at]
                        .char_indices()
                        .rev()
                        .find(|&(_, c)| {
                            match c {
                                ')' => depth += 1,
                                '(' if depth == 0 => return true,
                                '(' => depth -= 1,
                                _ => {}
                            }
                            false
                        })
                        .map(|(index, _)| index);
                    let callee = open.map_or("", |open| {
                        let before = code[..open].trim_end();
                        let start = before
                            .rfind(|c: char| !(c.is_alphanumeric() || c == '_'))
                            .map_or(0, |index| index + 1);
                        &before[start..]
                    });
                    assert!(
                        callee.starts_with("texture"),
                        "{}: {name} is passed to `{callee}`; sample it at the call site",
                        path.display()
                    );
                }
            }
        }
    }
}
