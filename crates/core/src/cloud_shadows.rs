//! Soft cloud shadows drifting over everything the race camera sees.
//!
//! One fullscreen pass after the scene multiplies the resolved colour by a
//! cloud pattern at each pixel's world position, read back from the scene's
//! final depth. Terrain, scenery, cars and the beds under translucent water
//! darken together without shadow maps, extra geometry passes or per-material
//! hooks, whether or not a material takes part in the depth prepass.
//! The water samples the same pattern to hide its sun bridge.
use bevy::{
    asset::{RenderAssetUsages, load_internal_asset, uuid_handle},
    core_pipeline::{
        Core3d, Core3dSystems, FullscreenShader, fullscreen_material::fullscreen_material_system,
        tonemapping::tonemapping,
    },
    ecs::{error::BevyError, query::QueryItem},
    image::{ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor},
    prelude::*,
    render::{
        Render, RenderApp, RenderStartup, RenderSystems,
        extract_component::{
            ComponentUniforms, DynamicUniformIndex, ExtractComponent, ExtractComponentPlugin,
            UniformComponentPlugin,
        },
        render_asset::RenderAssets,
        render_resource::{
            BindGroup, BindGroupEntries, BindGroupLayoutDescriptor, BindGroupLayoutEntries,
            BlendComponent, BlendFactor, BlendOperation, BlendState, CachedRenderPipelineId,
            Canonical, ColorTargetState, ColorWrites, Extent3d, FragmentState, LoadOp, Operations,
            PipelineCache, RenderPassColorAttachment, RenderPassDescriptor, RenderPipeline,
            RenderPipelineDescriptor, SamplerBindingType, ShaderStages, ShaderType, Specializer,
            SpecializerKey, StoreOp, TextureDimension, TextureFormat, TextureSampleType,
            TextureUsages, Variants,
            binding_types::{
                sampler, texture_2d, texture_depth_2d, texture_depth_2d_multisampled,
                uniform_buffer,
            },
        },
        renderer::{RenderContext, RenderDevice, ViewQuery},
        sync_component::SyncComponent,
        texture::GpuImage,
        view::{ExtractedView, ViewDepthTexture, ViewTarget},
    },
};
use reverserally_engine::lighting::Lighting;
use reverserally_visual::visual_lighting::ground_lighting::smooth;

const SHADER: Handle<Shader> = uuid_handle!("c2e4a8d1-3f76-4b09-8e5a-91d7b3c6f402");
/// Tiling cloud shapes read by `cloud_shadow.wgsl`, inserted by `WaterPlugin`.
pub const PATTERN: Handle<Image> = uuid_handle!("8f1d6b2a-4c3e-4a7b-b5d9-0e6c2f9a7134");

/// Scene-wide cloud shadow inputs for the race camera, set every displayed
/// tick alongside the water. Zero strength skips the pass but keeps its
/// pipeline prepared, so weather changes never compile it mid-race.
#[derive(Component, Clone, Copy, Default, PartialEq, Debug)]
pub struct CloudShadows {
    /// x: presentation seconds; y: observed cloud cover; z: darkening under a cloud.
    clock: Vec4,
    /// Direction toward the sun or moon.
    sun: Vec4,
}

impl CloudShadows {
    /// Shadows on the water's clock, cover and light direction. Only scattered
    /// clouds cast visible shadows: clear skies have none, and overcast light
    /// is already uniformly dim. Direct light sets their depth, so the dimmer
    /// moon casts fainter ones and twilight fades them out. Shadows too faint
    /// to see fade to none, which skips the pass.
    pub fn at(lighting: Lighting, tick: u64, sky: &crate::water_material::Sky) -> Self {
        let direct = (lighting.sample(tick, 0.).illuminance / 10000.).min(1.);
        let cover = sky.clock.z;
        let scattered = smooth(0.05, 0.3, cover) * (1. - smooth(0.7, 0.95, cover));
        let depth = 0.42 * direct * scattered;
        Self {
            clock: Vec4::new(sky.clock.x, cover, depth * smooth(0.02, 0.06, depth), 0.),
            sun: sky.sun.truncate().extend(0.),
        }
    }
}

const PATTERN_SIZE: u32 = 512;

/// Domain-warped gradient noise over 20 x 20 cells of 72 world units, filling
/// one 1440-unit tile of `cloud_shadow.wgsl`, stored as 0.5 + 0.5 * noise.
/// Every lattice wraps within the tile, so it repeats without seams.
pub fn pattern() -> Image {
    let cells = 20.;
    let data = (0..PATTERN_SIZE * PATTERN_SIZE)
        .map(|i| {
            let texel = Vec2::new((i % PATTERN_SIZE) as f32, (i / PATTERN_SIZE) as f32);
            let q = (texel + 0.5) * (cells / PATTERN_SIZE as f32);
            // A gentle warp keeps the broad shapes irregular; with no fine
            // octave, patches stay whole instead of breaking into islands.
            let warp = Vec2::new(
                gradient_noise(q * 0.6 + 1.7, 12.),
                gradient_noise(q * 0.6 - 3.1, 12.),
            );
            let w = q + warp * 0.6;
            let n = gradient_noise(w, cells) * 0.8 + gradient_noise(w * 1.9 + 5.2, 38.) * 0.2;
            ((0.5 + 0.5 * n).clamp(0., 1.) * 255.).round() as u8
        })
        .collect();
    let mut image = Image::new(
        Extent3d {
            width: PATTERN_SIZE,
            height: PATTERN_SIZE,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        data,
        TextureFormat::R8Unorm,
        RenderAssetUsages::RENDER_WORLD,
    );
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::Repeat,
        address_mode_v: ImageAddressMode::Repeat,
        mag_filter: ImageFilterMode::Linear,
        min_filter: ImageFilterMode::Linear,
        ..default()
    });
    image
}

// Signed gradient noise with a quintic fade, repeating every `period` cells.
fn gradient_noise(p: Vec2, period: f32) -> f32 {
    let i = p.floor();
    let f = p - i;
    let u = f * f * f * (f * (f * 6. - 15.) + 10.);
    let corner = |o: Vec2| (hash((i + o).rem_euclid(Vec2::splat(period))) * 2. - 1.).dot(f - o);
    let lerp = |a: f32, b: f32, t: f32| a + (b - a) * t;
    lerp(
        lerp(corner(Vec2::ZERO), corner(Vec2::X), u.x),
        lerp(corner(Vec2::Y), corner(Vec2::ONE), u.x),
        u.y,
    )
}

fn hash(p: Vec2) -> Vec2 {
    let fract = |v: Vec3| v - v.floor();
    let mut p3 = fract(Vec3::new(p.x, p.y, p.x) * Vec3::new(0.1031, 0.1030, 0.0973));
    p3 += p3.dot(Vec3::new(p3.y, p3.z, p3.x) + 33.33);
    let h = (Vec2::new(p3.x, p3.x) + Vec2::new(p3.y, p3.z)) * Vec2::new(p3.z, p3.y);
    h - h.floor()
}

#[derive(Component, Clone, Copy, ShaderType)]
pub struct ShadowUniform {
    world_from_clip: Mat4,
    clock: Vec4,
    sun: Vec4,
}

impl SyncComponent for CloudShadows {
    type Target = ShadowUniform;
}

impl ExtractComponent for CloudShadows {
    type QueryData = (
        &'static CloudShadows,
        &'static Camera,
        &'static GlobalTransform,
    );
    type QueryFilter = ();
    type Out = ShadowUniform;

    fn extract_component(
        (shadows, camera, transform): QueryItem<'_, '_, Self::QueryData>,
    ) -> Option<ShadowUniform> {
        Some(ShadowUniform {
            world_from_clip: transform.to_matrix() * camera.clip_from_view().inverse(),
            clock: shadows.clock,
            sun: shadows.sun,
        })
    }
}

#[derive(SystemSet, Debug, Hash, PartialEq, Eq, Clone)]
pub struct ShadowPass;

// The imported pattern is loaded by `WaterPlugin`, part of every ground setup.
pub fn configure(app: &mut App) {
    load_internal_asset!(app, SHADER, "cloud_shadows.wgsl", Shader::from_wgsl);
    app.add_plugins((
        ExtractComponentPlugin::<CloudShadows>::default(),
        UniformComponentPlugin::<ShadowUniform>::default(),
    ));
    app.add_systems(PostUpdate, sample_depth);
    let Some(render_app) = app.get_sub_app_mut(RenderApp) else {
        return;
    };
    render_app
        .add_systems(RenderStartup, init_pipeline)
        .add_systems(
            Render,
            (
                prepare_pipelines.in_set(RenderSystems::Prepare),
                prepare_bind_groups.in_set(RenderSystems::PrepareBindGroups),
            ),
        )
        // Shadows belong to the scene; lens water lies on top of it.
        .add_systems(
            Core3d,
            draw.in_set(Core3dSystems::PostProcess)
                .in_set(ShadowPass)
                .before(tonemapping)
                .before(fullscreen_material_system::<super::lens_drops::LensDrops>),
        );
}

/// The pass samples the depth the main pass leaves behind.
fn sample_depth(mut cameras: Query<&mut Camera3d, With<CloudShadows>>) {
    for mut camera in &mut cameras {
        let usages = TextureUsages::from(camera.depth_texture_usages);
        if !usages.contains(TextureUsages::TEXTURE_BINDING) {
            camera.depth_texture_usages = (usages | TextureUsages::TEXTURE_BINDING).into();
        }
    }
}

// Multiplies the scene by the shader's output and keeps its alpha.
const MULTIPLY: BlendState = BlendState {
    color: BlendComponent {
        src_factor: BlendFactor::Dst,
        dst_factor: BlendFactor::Zero,
        operation: BlendOperation::Add,
    },
    alpha: BlendComponent {
        src_factor: BlendFactor::Zero,
        dst_factor: BlendFactor::One,
        operation: BlendOperation::Add,
    },
};

/// Single-sampled and multisampled depth layouts.
#[derive(Resource)]
struct ShadowPipeline {
    layouts: [BindGroupLayoutDescriptor; 2],
    variants: Variants<RenderPipeline, ShadowSpecializer>,
}

struct ShadowSpecializer {
    layouts: [BindGroupLayoutDescriptor; 2],
}

#[derive(PartialEq, Eq, Hash, Clone, Copy, SpecializerKey)]
struct ShadowKey {
    format: TextureFormat,
    multisampled: bool,
}

impl Specializer<RenderPipeline> for ShadowSpecializer {
    type Key = ShadowKey;

    fn specialize(
        &self,
        key: ShadowKey,
        descriptor: &mut RenderPipelineDescriptor,
    ) -> Result<Canonical<ShadowKey>, BevyError> {
        descriptor.layout = vec![self.layouts[usize::from(key.multisampled)].clone()];
        let fragment = descriptor.fragment_mut()?;
        if key.multisampled {
            fragment.shader_defs.push("MULTISAMPLED".into());
        }
        fragment.set_target(
            0,
            ColorTargetState {
                format: key.format,
                blend: Some(MULTIPLY),
                write_mask: ColorWrites::ALL,
            },
        );
        Ok(key)
    }
}

fn init_pipeline(mut commands: Commands, fullscreen: Res<FullscreenShader>) {
    let layout = |depth| {
        BindGroupLayoutDescriptor::new(
            "cloud_shadows_bind_group_layout",
            &BindGroupLayoutEntries::sequential(
                ShaderStages::FRAGMENT,
                (
                    depth,
                    uniform_buffer::<ShadowUniform>(true),
                    texture_2d(TextureSampleType::Float { filterable: true }),
                    sampler(SamplerBindingType::Filtering),
                ),
            ),
        )
    };
    let layouts = [
        layout(texture_depth_2d()),
        layout(texture_depth_2d_multisampled()),
    ];
    let descriptor = RenderPipelineDescriptor {
        label: Some("cloud_shadows_pipeline".into()),
        layout: vec![layouts[0].clone()],
        vertex: fullscreen.to_vertex_state(),
        fragment: Some(FragmentState {
            shader: SHADER,
            targets: vec![Some(ColorTargetState {
                format: TextureFormat::Rgba8UnormSrgb,
                blend: Some(MULTIPLY),
                write_mask: ColorWrites::ALL,
            })],
            ..default()
        }),
        ..default()
    };
    commands.insert_resource(ShadowPipeline {
        layouts: layouts.clone(),
        variants: Variants::new(ShadowSpecializer { layouts }, descriptor),
    });
}

#[derive(Component)]
struct ShadowPipelineId(CachedRenderPipelineId);

#[derive(Component)]
struct ShadowBindGroup(BindGroup);

fn prepare_pipelines(
    mut commands: Commands,
    cache: Res<PipelineCache>,
    mut pipeline: ResMut<ShadowPipeline>,
    views: Query<(Entity, &ExtractedView, &Msaa), With<ShadowUniform>>,
) -> Result<(), BevyError> {
    for (entity, view, msaa) in &views {
        let key = ShadowKey {
            format: view.target_format,
            multisampled: msaa.samples() > 1,
        };
        let id = pipeline.variants.specialize(&cache, key)?;
        commands.entity(entity).insert(ShadowPipelineId(id));
    }
    Ok(())
}

fn prepare_bind_groups(
    mut commands: Commands,
    views: Query<(Entity, &ViewDepthTexture, &Msaa), With<ShadowUniform>>,
    pipeline: Res<ShadowPipeline>,
    cache: Res<PipelineCache>,
    uniforms: Res<ComponentUniforms<ShadowUniform>>,
    images: Res<RenderAssets<GpuImage>>,
    device: Res<RenderDevice>,
) {
    let (Some(binding), Some(pattern)) = (uniforms.uniforms().binding(), images.get(&PATTERN))
    else {
        return;
    };
    for (entity, depth, msaa) in &views {
        // A camera that joined this frame gets its sampled depth on the next.
        if !depth
            .texture
            .usage()
            .contains(TextureUsages::TEXTURE_BINDING)
        {
            continue;
        }
        let layout = &pipeline.layouts[usize::from(msaa.samples() > 1)];
        let group = device.create_bind_group(
            "cloud_shadows_bind_group",
            &cache.get_bind_group_layout(layout),
            &BindGroupEntries::sequential((
                depth.view(),
                binding.clone(),
                &pattern.texture_view,
                &pattern.sampler,
            )),
        );
        commands.entity(entity).insert(ShadowBindGroup(group));
    }
}

fn draw(
    view: ViewQuery<(
        &ViewTarget,
        &ShadowUniform,
        &DynamicUniformIndex<ShadowUniform>,
        &ShadowBindGroup,
        &ShadowPipelineId,
    )>,
    cache: Res<PipelineCache>,
    mut ctx: RenderContext,
) {
    let (target, uniform, index, group, id) = view.into_inner();
    if uniform.clock.z <= 0. {
        return;
    }
    let Some(pipeline) = cache.get_render_pipeline(id.0) else {
        return;
    };
    let descriptor = RenderPassDescriptor {
        label: Some("cloud_shadows_pass"),
        color_attachments: &[Some(RenderPassColorAttachment {
            view: target.main_texture_view(),
            depth_slice: None,
            resolve_target: None,
            ops: Operations {
                load: LoadOp::Load,
                store: StoreOp::Store,
            },
        })],
        depth_stencil_attachment: None,
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    };
    let mut pass = ctx.command_encoder().begin_render_pass(&descriptor);
    pass.set_pipeline(pipeline);
    pass.set_bind_group(0, &group.0, &[index.index()]);
    pass.draw(0..3, 0..1);
}
