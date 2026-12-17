//! An open sky for the race and editor cameras. Bevy draws its skybox triangle
//! after opaque geometry and before transparency, with the view's MSAA samples.
use crate::{cloud_shadows::PATTERN, water_material::Sky};
use bevy::{
    asset::{load_internal_asset, uuid_handle},
    core_pipeline::{
        FullscreenShader,
        core_3d::CORE_3D_DEPTH_FORMAT,
        skybox::{SkyboxBindGroup, SkyboxPipelineId},
    },
    prelude::*,
    render::{
        Render, RenderApp, RenderSystems,
        extract_component::{
            ComponentUniforms, DynamicUniformIndex, ExtractComponent, ExtractComponentPlugin,
            UniformComponentPlugin,
        },
        render_asset::RenderAssets,
        render_resource::{
            BindGroupEntries, BindGroupLayoutDescriptor, BindGroupLayoutEntries,
            CachedRenderPipelineId, CompareFunction, DepthStencilState, FragmentState,
            MultisampleState, PipelineCache, RenderPipelineDescriptor, SamplerBindingType,
            ShaderStages, ShaderType, TextureFormat, TextureSampleType,
            binding_types::{sampler, texture_2d, uniform_buffer},
        },
        renderer::RenderDevice,
        sync_component::SyncComponent,
        texture::GpuImage,
        view::{ExtractedView, ViewUniform, ViewUniforms},
    },
};
use reverserally_visual::visual_lighting::ground_lighting::smooth;
use std::collections::HashMap;

const SHADER: Handle<Shader> = uuid_handle!("eebe14b7-f327-4fc7-a368-4db62712e630");

#[derive(Component, Clone, Copy, Debug, Default, PartialEq, ShaderType)]
pub struct OpenSky {
    top: Vec4,
    bottom: Vec4,
    glow: Vec4,
    cloud: Vec4,
    // Sun azimuth, seconds and cloud cover.
    conditions: Vec4,
}

impl OpenSky {
    /// Share the water's linear palette and cloud clock. The signed sun height
    /// distinguishes a dark sky from a bright one even when the moon is up.
    pub fn new(sky: &Sky, elevation: f32, fog: f32) -> Self {
        let cover = sky.clock.z;
        let overcast = smooth(0.45, 1., cover);
        let day = smooth(-0.2, 0.35, elevation);
        // The reflection glow already fades with cloud cover. Keep the
        // violet-to-peach gradient until the cloud deck closes.
        let dusk = 1. - smooth(0., 0.35, elevation.abs());
        let clear = sky.zenith.truncate();
        let grey = sky.shade.truncate();
        let high = clear * Vec3::new(1.5, 1.05, 0.83)
            + Vec3::new(0.29, 0.25, 0.04) * day
            + Vec3::new(0.018, 0.034, 0.072) * (1. - day);
        let low = clear * Vec3::new(0.66, 0.45, 0.37) + Vec3::new(0.001, 0.002, 0.007) * (1. - day);
        let top = high
            .lerp(Vec3::new(0.18, 0.12, 0.24), dusk)
            .lerp(grey * 1.7, overcast);
        let bottom = low
            .lerp(Vec3::new(0.025, 0.035, 0.09), dusk)
            .lerp(grey * 0.48, overcast);
        let glow = Vec3::new(0.54, 0.35, 0.12) * day * (1. - 0.88 * cover)
            + sky.glow.truncate() * Vec3::new(1.45, 1.65, 0.45);
        let stars = (1. - smooth(-0.34, -0.07, elevation)) * (1. - overcast);
        Self {
            top: top.lerp(grey, fog).extend(stars),
            bottom: bottom.lerp(grey, fog).extend(0.),
            glow: (glow * (1. - fog)).extend(0.),
            cloud: sky
                .cloud
                .truncate()
                .extend((1. - fog) * (1. - 0.25 * sky.clock.y)),
            conditions: Vec4::new(sky.azimuth.x, sky.azimuth.y, sky.clock.x, cover),
        }
    }
}

// Removing the component on a live switch to Classic must also stop the
// opaque pass drawing the last frame's sky.
impl SyncComponent for OpenSky {
    type Target = (
        Self,
        SkyboxPipelineId,
        SkyboxBindGroup,
        DynamicUniformIndex<Self>,
    );
}

impl ExtractComponent for OpenSky {
    type QueryData = &'static Self;
    type QueryFilter = ();
    type Out = Self;
    fn extract_component(sky: &Self) -> Option<Self> {
        Some(*sky)
    }
}

pub(crate) fn configure(app: &mut App) {
    load_internal_asset!(app, SHADER, "skybox.wgsl", Shader::from_wgsl);
    app.add_plugins((
        ExtractComponentPlugin::<OpenSky>::default(),
        UniformComponentPlugin::<OpenSky>::default(),
    ));
    if let Some(render) = app.get_sub_app_mut(RenderApp) {
        render.add_systems(Render, prepare.in_set(RenderSystems::PrepareBindGroups));
    }
}

#[derive(Default)]
struct Pipelines {
    layout: Option<BindGroupLayoutDescriptor>,
    ids: HashMap<(TextureFormat, u32), CachedRenderPipelineId>,
}

fn prepare(
    mut commands: Commands,
    cameras: Query<(Entity, &ExtractedView, &Msaa, &DynamicUniformIndex<OpenSky>)>,
    uniforms: (Res<ViewUniforms>, Res<ComponentUniforms<OpenSky>>),
    images: Res<RenderAssets<GpuImage>>,
    fullscreen: Res<FullscreenShader>,
    renderer: (Res<RenderDevice>, Res<PipelineCache>),
    mut pipelines: Local<Pipelines>,
) {
    let (Some(view), Some(sky), Some(pattern)) = (
        uniforms.0.uniforms.binding(),
        uniforms.1.binding(),
        images.get(&PATTERN),
    ) else {
        return;
    };
    let (device, cache) = renderer;
    let Pipelines { layout, ids } = &mut *pipelines;
    // The main opaque pass supplies these two dynamic offsets in this order.
    let layout = layout.get_or_insert_with(|| {
        BindGroupLayoutDescriptor::new(
            "open_sky",
            &BindGroupLayoutEntries::sequential(
                ShaderStages::FRAGMENT,
                (
                    uniform_buffer::<ViewUniform>(true),
                    uniform_buffer::<OpenSky>(true),
                    texture_2d(TextureSampleType::Float { filterable: true }),
                    sampler(SamplerBindingType::Filtering),
                ),
            ),
        )
    });
    for (entity, camera, msaa, index) in &cameras {
        let format = camera.target_format;
        let count = msaa.samples();
        let id = ids.entry((format, count)).or_insert_with(|| {
            cache.queue_render_pipeline(RenderPipelineDescriptor {
                label: Some("open_sky".into()),
                layout: vec![layout.clone()],
                vertex: fullscreen.to_vertex_state(),
                depth_stencil: Some(DepthStencilState {
                    format: CORE_3D_DEPTH_FORMAT,
                    depth_write_enabled: Some(false),
                    // The fullscreen triangle sits at cleared reverse depth.
                    depth_compare: Some(CompareFunction::Equal),
                    stencil: default(),
                    bias: default(),
                }),
                multisample: MultisampleState { count, ..default() },
                fragment: Some(FragmentState {
                    shader: SHADER,
                    targets: vec![Some(format.into())],
                    ..default()
                }),
                ..default()
            })
        });
        let group = device.create_bind_group(
            "open_sky",
            &cache.get_bind_group_layout(layout),
            &BindGroupEntries::sequential((
                view.clone(),
                sky.clone(),
                &pattern.texture_view,
                &pattern.sampler,
            )),
        );
        commands.entity(entity).insert((
            SkyboxPipelineId(*id),
            SkyboxBindGroup((group, index.index())),
        ));
    }
}
