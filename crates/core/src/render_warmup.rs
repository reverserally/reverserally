//! Track-independent pipeline preparation, rendered only to a tiny private target.
use bevy::{
    camera::{RenderTarget, visibility::RenderLayers},
    core_pipeline::tonemapping::Tonemapping,
    light::ShadowFilteringMethod,
    prelude::*,
    render::{
        Render, RenderApp, RenderSystems,
        render_resource::{PipelineCache, TextureFormat},
    },
};
use std::{
    sync::{
        Arc,
        atomic::{AtomicU32, Ordering},
    },
    time::Instant,
};

// Compile the browser's resource-free paint extension in the native adapter
// fallback checks as well as exercising it on actual browser WebGPU.
#[cfg(all(test, feature = "wasm-spike"))]
#[path = "../../../web/src/paint.rs"]
mod browser_paint;

#[derive(Resource, Clone, Default)]
struct Ready(Arc<AtomicU32>);

#[derive(Resource)]
struct Warmup {
    graphics: crate::graphics::Settings,
    entities: Vec<Entity>,
    target: Option<Handle<Image>>,
    frames: u32,
    started: Instant,
}

pub struct WarmupPlugin(pub crate::graphics::Settings);
impl Plugin for WarmupPlugin {
    fn build(&self, app: &mut App) {
        let ready = Ready::default();
        app.insert_resource(ready.clone())
            .insert_resource(Warmup {
                graphics: self.0,
                entities: Vec::new(),
                target: None,
                frames: 0,
                started: Instant::now(),
            })
            .add_systems(Startup, prepare)
            .add_systems(Update, finish);
        app.sub_app_mut(RenderApp)
            .insert_resource(ready)
            .add_systems(Render, poll.in_set(RenderSystems::Cleanup));
    }
}

fn poll(cache: Res<PipelineCache>, ready: Res<Ready>) {
    if ready.0.load(Ordering::Relaxed) == u32::MAX {
        return;
    }
    if cache.waiting_pipelines().next().is_some() {
        ready.0.store(0, Ordering::Relaxed);
    } else {
        ready.0.fetch_add(1, Ordering::Relaxed);
    }
}

fn prepare(world: &mut World) {
    let graphics = world.resource::<Warmup>().graphics;
    if world
        .get_resource::<bevy::render::renderer::RenderAdapter>()
        .is_some_and(|adapter| !graphics.supports_msaa(adapter))
    {
        // Keep the menu available so an unsupported saved choice can be edited.
        world
            .resource::<Ready>()
            .0
            .store(u32::MAX, Ordering::Relaxed);
        return;
    }
    let target = world
        .resource_mut::<Assets<Image>>()
        .add(Image::new_target_texture(
            16,
            16,
            TextureFormat::Rgba8UnormSrgb,
            None,
        ));
    let pixel = world.resource_mut::<Assets<Image>>().add(Image::new_fill(
        bevy::render::render_resource::Extent3d {
            width: 1,
            height: 1,
            depth_or_array_layers: 1,
        },
        bevy::render::render_resource::TextureDimension::D2,
        &[128, 128, 128, 255],
        TextureFormat::Rgba8UnormSrgb,
        bevy::asset::RenderAssetUsages::default(),
    ));
    let mesh = Mesh::from(Rectangle::new(1., 1.));
    let mut colored = mesh.clone();
    colored.remove_attribute(Mesh::ATTRIBUTE_UV_0);
    colored.insert_attribute(
        Mesh::ATTRIBUTE_COLOR,
        vec![[1., 1., 1., 1.]; colored.count_vertices()],
    );
    let mut stand_mesh = colored.clone();
    stand_mesh.insert_attribute(
        Mesh::ATTRIBUTE_UV_0,
        vec![[0.5, 0.]; stand_mesh.count_vertices()],
    );
    stand_mesh.insert_attribute(
        Mesh::ATTRIBUTE_UV_1,
        vec![[0.; 2]; stand_mesh.count_vertices()],
    );
    let stand_mesh = world.resource_mut::<Assets<Mesh>>().add(stand_mesh);
    let stand = world
        .resource_mut::<Assets<crate::scenery::stand_lighting::StandMaterial>>()
        .add(crate::scenery::stand_lighting::StandMaterial {
            base: StandardMaterial::default(),
            extension: default(),
        });
    // Classic car shading, the default, swaps in its own vertex stage that
    // reads the palette data every car mesh carries.
    let mut classic_mesh = colored.clone();
    classic_mesh.insert_attribute(
        reverserally_visual::visual_mesh::ATTRIBUTE_GR1_NORMAL,
        vec![[0., 0., 1.]; classic_mesh.count_vertices()],
    );
    classic_mesh.insert_attribute(
        reverserally_visual::visual_mesh::ATTRIBUTE_GR1_RAMP,
        vec![[0x80_8080_u32; 4]; classic_mesh.count_vertices()],
    );
    let classic_mesh = world.resource_mut::<Assets<Mesh>>().add(classic_mesh);
    let colored = world.resource_mut::<Assets<Mesh>>().add(colored);
    let car = world
        .resource_mut::<Assets<crate::car_lighting::Material>>()
        .add(crate::car_lighting::Material {
            base: StandardMaterial {
                cull_mode: None,
                ..default()
            },
            extension: crate::car_lighting::Fill {
                reflective: false,
                write_ghost_depth: false,
                original: false,
                grid: Vec4::new(0., 0., 4., 1.),
                lightmap: Some(pixel.clone()),
                heights: Some(pixel.clone()),
            }
            .into(),
        });
    let classic = {
        let mut materials = world.resource_mut::<Assets<crate::car_lighting::Material>>();
        let mut material = materials.get(&car).unwrap().clone();
        material.extension.original = true;
        // A lit lamp, so the glow path runs too.
        material.base.emissive = LinearRgba::rgb(1., 0.95, 0.8);
        materials.add(material)
    };
    let mesh = world.resource_mut::<Assets<Mesh>>().add(mesh);
    let wake_mesh = world
        .resource_mut::<Assets<Mesh>>()
        .add(crate::water_effects::warmup_wake_mesh());
    let water = world
        .resource_mut::<Assets<crate::water_material::WaterMaterial>>()
        .add(crate::water_material::material([32, 80, 120]));
    let wake = world
        .resource_mut::<Assets<crate::water_material::WakeMaterial>>()
        .add(crate::water_material::wake_material());
    let opaque = world
        .resource_mut::<Assets<StandardMaterial>>()
        .add(StandardMaterial {
            cull_mode: None,
            ..default()
        });
    let ground = world
        .resource_mut::<Assets<crate::ground_material::GroundMaterial>>()
        .add(crate::ground_material::GroundMaterial {
            base: StandardMaterial {
                base_color_texture: Some(pixel.clone()),
                ..default()
            },
            extension: crate::ground_material::GroundDetail {
                pattern_material: pixel.clone(),
                pattern_palette: pixel.clone(),
                pattern_ramps: [Vec4::ONE; 48],
                scenery_lightmap: pixel.clone(),
                scenery_light: Vec4::new(1., 1., 0., 0.),
                atmosphere: Vec4::ZERO,
                wetness: Vec4::ZERO,
                water_cells: pixel.clone(),
                water_material: pixel.clone(),
                water_grid: Vec4::ZERO,
                strength: Vec4::new(
                    if graphics.terrain_filter == crate::graphics::TerrainFilter::Classic {
                        2.
                    } else if graphics.terrain_filter == crate::graphics::TerrainFilter::Nearest {
                        0.
                    } else {
                        1.
                    },
                    f32::from(graphics.shadow_mode == crate::graphics::ShadowMode::Simple),
                    1.,
                    if graphics.terrain_reconstruction {
                        4.
                    } else {
                        0.
                    },
                ),
                surface: pixel.clone(),
                paint: pixel.clone(),
                paint_delta: pixel.clone(),
                ground_shadows: pixel.clone(),
                extra_paint: pixel.clone(),
                skids: pixel,
                paint_colors: [Vec4::ONE; 6],
            },
        });
    let texture = world.resource::<crate::particle_render::CloudTextures>().0[0].clone();
    let cloud = world
        .resource_mut::<Assets<crate::cloud_material::CloudMaterial>>()
        .add(crate::cloud_material::CloudMaterial {
            base: StandardMaterial {
                base_color_texture: Some(texture.clone()),
                unlit: true,
                alpha_mode: AlphaMode::Blend,
                cull_mode: None,
                ..default()
            },
            extension: default(),
        });
    let mut sprites = world.resource_scope(
        |world, mut materials: Mut<Assets<crate::cloud_material::sprites::SpriteMaterial>>| {
            crate::cloud_material::sprites::SharedSprites::new(
                &mut materials,
                &mut world.resource_mut::<Assets<bevy::render::storage::ShaderBuffer>>(),
                &[texture],
            )
        },
    );
    let mut sprite_frame = crate::cloud_material::sprites::Frame::default();
    sprite_frame.slots[0].color = Vec4::ONE;
    sprite_frame.slots[0].parameters.x = -1.;
    sprites.upload(
        sprite_frame,
        &mut world.resource_mut::<Assets<bevy::render::storage::ShaderBuffer>>(),
    );
    let layers = RenderLayers::layer(2);
    let entities = vec![
        world
            .spawn((
                Mesh3d(mesh.clone()),
                MeshMaterial3d(water),
                Transform::from_xyz(0., -1.5, 0.),
                layers.clone(),
            ))
            .id(),
        world
            .spawn((
                Mesh3d(wake_mesh),
                MeshMaterial3d(wake),
                Transform::from_xyz(0., -1.5, 0.1),
                layers.clone(),
            ))
            .id(),
        world
            .spawn((
                Mesh3d(colored.clone()),
                MeshMaterial3d(car),
                Transform::from_xyz(0., -0.5, 0.),
                layers.clone(),
            ))
            .id(),
        world
            .spawn((
                Mesh3d(classic_mesh),
                MeshMaterial3d(classic),
                Transform::from_xyz(1., -0.5, 0.),
                layers.clone(),
            ))
            .id(),
        world
            .spawn((
                Mesh3d(stand_mesh),
                MeshMaterial3d(stand),
                Transform::from_xyz(0., 1., 0.),
                layers.clone(),
            ))
            .id(),
        {
            let warmup_camera = world
                .spawn((
                    Camera3d::default(),
                    Camera {
                        order: -2,
                        ..default()
                    },
                    RenderTarget::Image(target.clone().into()),
                    Transform::from_xyz(0., 0., 5.).looking_at(Vec3::ZERO, Vec3::Y),
                    Tonemapping::AcesFitted,
                    Msaa::from_samples(graphics.msaa_samples),
                    graphics.fxaa(),
                    ShadowFilteringMethod::Gaussian,
                    layers.clone(),
                ))
                .id();
            // Match the race camera's main-pass and prepass specializations.
            #[cfg(not(target_os = "android"))]
            world
                .entity_mut(warmup_camera)
                .insert(bevy::core_pipeline::prepass::DepthPrepass);
            warmup_camera
        },
        world
            .spawn((
                Mesh3d(colored),
                MeshMaterial3d(opaque),
                Transform::from_xyz(-1., 0., 0.),
                layers.clone(),
            ))
            .id(),
        world
            .spawn((
                Mesh3d(mesh.clone()),
                MeshMaterial3d(ground),
                Transform::default(),
                layers.clone(),
            ))
            .id(),
        world
            .spawn((
                Mesh3d(mesh.clone()),
                MeshMaterial3d(cloud),
                Transform::from_xyz(1., 0., 0.),
                layers.clone(),
            ))
            .id(),
        world
            .spawn((
                Mesh3d(mesh.clone()),
                MeshMaterial3d(sprites.material(0, false).clone()),
                bevy::mesh::MeshTag(0),
                Transform::from_xyz(-1., -1., 0.),
                layers.clone(),
            ))
            .id(),
        world
            .spawn((
                Mesh3d(mesh),
                MeshMaterial3d(sprites.material(0, true).clone()),
                bevy::mesh::MeshTag(0),
                Transform::from_xyz(1., -1., 0.),
                layers.clone(),
            ))
            .id(),
        world
            .spawn((
                DirectionalLight {
                    illuminance: 10000.,
                    shadow_maps_enabled: graphics.shadow_maps(),
                    ..default()
                },
                Transform::from_xyz(0., 0., 5.).looking_at(Vec3::ZERO, Vec3::Y),
                layers,
            ))
            .id(),
    ];
    let mut warmup = world.resource_mut::<Warmup>();
    warmup.entities = entities;
    warmup.target = Some(target);
    warmup.started = Instant::now();
    world.resource::<Ready>().0.store(0, Ordering::Relaxed);
}

fn finish(world: &mut World) {
    let Some(mut warmup) = world.get_resource_mut::<Warmup>() else {
        return;
    };
    warmup.frames += 1;
    let eligible = warmup.frames >= 8;
    let expired = warmup.started.elapsed().as_secs() >= 10;
    if expired || (eligible && world.resource::<Ready>().0.load(Ordering::Relaxed) >= 3) {
        stop(world);
    }
}

pub fn stop(world: &mut World) {
    if let Some(warmup) = world.remove_resource::<Warmup>() {
        world
            .resource::<Ready>()
            .0
            .store(u32::MAX, Ordering::Relaxed);
        for entity in warmup.entities {
            world.despawn(entity);
        }
        if let Some(target) = warmup.target {
            world.resource_mut::<Assets<Image>>().remove(target.id());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cleanup_keeps_shared_images_and_menu_entities() {
        let mut world = World::new();
        world.init_resource::<Assets<Image>>();
        world.init_resource::<Assets<Mesh>>();
        world.init_resource::<Assets<StandardMaterial>>();
        world.init_resource::<Assets<crate::car_lighting::Material>>();
        world.init_resource::<Assets<crate::scenery::stand_lighting::StandMaterial>>();
        world.init_resource::<Assets<crate::ground_material::GroundMaterial>>();
        world.init_resource::<Assets<crate::cloud_material::CloudMaterial>>();
        world.init_resource::<Assets<crate::water_material::WaterMaterial>>();
        world.init_resource::<Assets<crate::water_material::WakeMaterial>>();
        world.init_resource::<Assets<crate::cloud_material::sprites::SpriteMaterial>>();
        world.init_resource::<Assets<bevy::render::storage::ShaderBuffer>>();
        world.init_resource::<crate::particle_render::CloudTextures>();
        world.init_resource::<Ready>();
        world.insert_resource(Warmup {
            graphics: crate::graphics::Settings::from_options(
                crate::graphics::TerrainFilter::Smooth,
                false,
                crate::graphics::ShadowMode::Full,
                crate::graphics::Antialiasing::Msaa4,
                2048,
                4,
            ),
            entities: vec![],
            target: None,
            frames: 0,
            started: Instant::now(),
        });
        let menu = world.spawn_empty().id();
        prepare(&mut world);
        let entities = world.resource::<Warmup>().entities.clone();
        let target = world.resource::<Warmup>().target.clone().unwrap();
        let shared = world
            .resource::<crate::particle_render::CloudTextures>()
            .0
            .clone();
        stop(&mut world);
        stop(&mut world);
        assert!(world.get_entity(menu).is_ok());
        assert!(entities.iter().all(|&id| world.get_entity(id).is_err()));
        assert!(world.resource::<Assets<Image>>().get(&target).is_none());
        assert!(
            shared
                .iter()
                .all(|id| world.resource::<Assets<Image>>().get(id).is_some())
        );
    }

    #[test]
    #[ignore = "requires a GPU; explicit offscreen development check"]
    fn offscreen_warmup_compiles_and_cleans_up() {
        check_offscreen_warmup(crate::graphics::Antialiasing::Msaa4, default());
        check_offscreen_warmup(crate::graphics::Antialiasing::Fxaa, default());
    }

    #[test]
    #[ignore = "requires a GPU; explicit offscreen development check"]
    fn offscreen_warmup_without_texture_binding_arrays() {
        check_offscreen_warmup(
            crate::graphics::Antialiasing::Msaa4,
            bevy::render::settings::WgpuSettings {
                disabled_features: Some(
                    bevy::render::settings::WgpuFeatures::TEXTURE_BINDING_ARRAY,
                ),
                ..default()
            },
        );
    }

    #[test]
    #[ignore = "requires a GPU with texture binding arrays; explicit offscreen development check"]
    fn offscreen_warmup_with_limited_sampler_arrays() {
        use bevy::render::{
            render_resource::AUTO_BINDLESS_SLAB_RESOURCE_LIMIT,
            settings::{WgpuFeatures, WgpuLimits, WgpuSettingsPriority},
        };
        check_offscreen_warmup(
            crate::graphics::Antialiasing::Msaa4,
            bevy::render::settings::WgpuSettings {
                // Request explicit limits instead of using adapter maxima.
                priority: WgpuSettingsPriority::WebGPU,
                features: WgpuFeatures::TEXTURE_BINDING_ARRAY,
                limits: WgpuLimits {
                    // Ground material textures plus Bevy's view bindings.
                    max_sampled_textures_per_shader_stage: 32,
                    max_binding_array_elements_per_shader_stage: AUTO_BINDLESS_SLAB_RESOURCE_LIMIT,
                    max_binding_array_sampler_elements_per_shader_stage:
                        AUTO_BINDLESS_SLAB_RESOURCE_LIMIT,
                    ..default()
                },
                ..default()
            },
        );
    }

    fn check_offscreen_warmup(
        antialiasing: crate::graphics::Antialiasing,
        mut settings: bevy::render::settings::WgpuSettings,
    ) {
        if cfg!(windows) {
            settings.dx12_shader_compiler =
                reverserally_visual::shader_compiler::compiler().unwrap();
        }
        let limited_sampler_arrays = settings
            .limits
            .max_binding_array_sampler_elements_per_shader_stage
            > 0;
        let mut app = App::new();
        app.add_plugins(
            reverserally_visual::graphics_plugins::GraphicsPlugins
                .build()
                .set(bevy::render::RenderPlugin {
                    render_creation: bevy::render::settings::RenderCreation::Automatic(Box::new(
                        settings,
                    )),
                    ..default()
                })
                .disable::<bevy::winit::WinitPlugin>()
                .disable::<bevy::log::LogPlugin>()
                .disable::<bevy::render::pipelined_rendering::PipelinedRenderingPlugin>()
                .set(WindowPlugin {
                    primary_window: None,
                    ..default()
                }),
        );
        app.add_plugins((
            crate::ground_material::GroundPlugin,
            crate::cloud_material::CloudPlugin,
        ));
        #[cfg(feature = "wasm-spike")]
        app.add_plugins(browser_paint::Plugin);
        app.init_resource::<crate::particle_render::CloudTextures>();
        app.add_plugins(WarmupPlugin(crate::graphics::Settings::from_options(
            crate::graphics::TerrainFilter::Smooth,
            false,
            crate::graphics::ShadowMode::Full,
            antialiasing,
            2048,
            4,
        )));
        app.finish();
        app.cleanup();
        use bevy::render::{render_resource::AsBindGroup, renderer::RenderDevice};
        #[cfg(feature = "wasm-spike")]
        {
            let mut browser_mesh = Mesh::from(Rectangle::new(1., 1.));
            browser_mesh.insert_attribute(
                Mesh::ATTRIBUTE_COLOR,
                vec![[0.8, 0.1, 0.02, 1.]; browser_mesh.count_vertices()],
            );
            let browser_mesh = app
                .world_mut()
                .resource_mut::<Assets<Mesh>>()
                .add(browser_mesh);
            let browser_material = app
                .world_mut()
                .resource_mut::<Assets<browser_paint::Material>>()
                .add(browser_paint::material(
                    reverserally_visual::visual_mesh::car_material(),
                ));
            app.world_mut().spawn((
                Mesh3d(browser_mesh),
                MeshMaterial3d(browser_material),
                Transform::from_xyz(1., 0.5, 0.),
                RenderLayers::layer(2),
            ));
            // With no extension bindings, browser paint always retains one ordinary
            // layout, even when the adapter offers arrays to the base material.
            assert!(browser_paint::Material::bindless_slot_count().is_none());
            assert_eq!(
                browser_paint::Material::bind_group_layout_entries(
                    app.world().resource::<RenderDevice>(),
                    false
                ),
                browser_paint::Material::bind_group_layout_entries(
                    app.world().resource::<RenderDevice>(),
                    true
                )
            );
        }
        let device = app.world().resource::<RenderDevice>();
        if limited_sampler_arrays {
            // Reproduce DX12's partial support even on a Vulkan test device:
            // the stand extension qualifies, but StandardMaterial does not.
            assert!(crate::scenery::stand_lighting::StandFill::bindless_supported(device));
            assert!(!StandardMaterial::bindless_supported(device));
        }
        if !StandardMaterial::bindless_supported(device) {
            fn assert_fallback<M: AsBindGroup>(device: &RenderDevice) {
                assert!(!M::bindless_supported(device));
                assert_eq!(
                    M::bind_group_layout_entries(device, false),
                    M::bind_group_layout_entries(device, true),
                    "{} must use ordinary bindings for both base and extension",
                    M::label(),
                );
            }
            assert_fallback::<crate::scenery::stand_lighting::StandMaterial>(device);
            assert_fallback::<crate::car_lighting::Material>(device);
            assert_fallback::<crate::water_material::WaterMaterial>(device);
            assert_fallback::<crate::water_material::WakeMaterial>(device);
        }
        // Water extensions declare no bindless resources, so both materials keep
        // ordinary bindings for their StandardMaterial base on every device.
        assert!(crate::water_material::WaterMaterial::bindless_slot_count().is_none());
        assert!(crate::water_material::WakeMaterial::bindless_slot_count().is_none());
        app.insert_resource(bevy::render::error_handler::RenderErrorHandler(
            |error, _, _| {
                panic!("Warmup rendering failed: {error:?}");
            },
        ));
        let start = Instant::now();
        for frame in 0..500 {
            app.update();
            if !app.world().contains_resource::<Warmup>() {
                let cache = app.sub_app(RenderApp).world().resource::<PipelineCache>();
                let mut count = 0;
                for pipeline in cache.pipelines() {
                    assert!(
                        matches!(
                            pipeline.state,
                            bevy::render::render_resource::CachedPipelineState::Ok(_)
                        ),
                        "{:?}",
                        pipeline.state
                    );
                    count += 1;
                }
                assert!(count > 0);
                println!(
                    "offscreen warmup: {} pipelines, {} frames, {:.1} ms",
                    count,
                    frame + 1,
                    start.elapsed().as_secs_f64() * 1000.
                );
                app.world_mut().insert_resource(Warmup {
                    graphics: crate::graphics::Settings::from_options(
                        crate::graphics::TerrainFilter::Smooth,
                        false,
                        crate::graphics::ShadowMode::Full,
                        antialiasing,
                        2048,
                        4,
                    ),
                    entities: vec![],
                    target: None,
                    frames: 0,
                    started: Instant::now(),
                });
                prepare(app.world_mut());
                let second = Instant::now();
                for _ in 0..100 {
                    app.update();
                    if !app.world().contains_resource::<Warmup>() {
                        let cache = app.sub_app(RenderApp).world().resource::<PipelineCache>();
                        assert_eq!(cache.pipelines().count(), count);
                        assert!(cache.waiting_pipelines().next().is_none());
                        println!(
                            "repeat representative scene: no new pipelines, {:.1} ms (includes eight-frame settling)",
                            second.elapsed().as_secs_f64() * 1000.
                        );
                        return;
                    }
                    std::thread::sleep(std::time::Duration::from_millis(10));
                }
                panic!("repeat warmup did not finish");
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        panic!("warmup did not finish");
    }
}
