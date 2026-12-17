//! Render-only surface detail. The authoritative surface map remains untouched.
use bevy::{
    asset::{load_internal_asset, uuid_handle},
    mesh::MeshVertexBufferLayoutRef,
    pbr::{ExtendedMaterial, MaterialExtension, MaterialExtensionKey, MaterialExtensionPipeline},
    prelude::*,
    render::render_resource::{
        AsBindGroup, RenderPipelineDescriptor, SpecializedMeshPipelineError,
    },
    shader::ShaderRef,
};

const SHADER: Handle<Shader> = uuid_handle!("d4e78b16-23a9-45f2-9e40-6fc11125ec00");
pub type GroundMaterial = ExtendedMaterial<StandardMaterial, GroundDetail>;

#[derive(Asset, AsBindGroup, Reflect, Debug, Clone)]
#[bind_group_data(GroundKey)]
pub struct GroundDetail {
    #[texture(116)]
    pub pattern_material: Handle<Image>,
    #[texture(117)]
    pub pattern_palette: Handle<Image>,
    #[uniform(118)]
    pub pattern_ramps: [Vec4; 48],
    /// Road reflection strength, splash brightness, elapsed rain time and daylight.
    #[uniform(119)]
    pub atmosphere: Vec4,
    #[uniform(112)]
    pub wetness: Vec4,
    #[texture(113, sample_type = "float", filterable = false)]
    pub water_cells: Handle<Image>,
    #[texture(114)]
    pub water_material: Handle<Image>,
    #[uniform(115)]
    pub water_grid: Vec4,
    #[uniform(100)]
    pub strength: Vec4,
    #[texture(101)]
    #[sampler(102)]
    pub surface: Handle<Image>,
    #[texture(103)]
    pub paint: Handle<Image>,
    #[uniform(104)]
    pub paint_colors: [Vec4; 6],
    #[texture(105)]
    pub skids: Handle<Image>,
    #[texture(106)]
    #[sampler(107)]
    pub ground_shadows: Handle<Image>,
    #[texture(108)]
    pub extra_paint: Handle<Image>,
    #[texture(109)]
    pub scenery_lightmap: Handle<Image>,
    /// X: unused; Y: cached field enabled; Z: vertex-lit deck. The recorded
    /// dusk/dawn strength is per mesh; see [crate::light_fade].
    #[uniform(110)]
    pub scenery_light: Vec4,
    #[texture(111)]
    pub paint_delta: Handle<Image>,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct GroundKey {
    detailed: bool,
    classic: bool,
    nearest: bool,
    upscaled: bool,
    simple_shadows: bool,
    extra_paint: bool,
}

impl From<&GroundDetail> for GroundKey {
    fn from(detail: &GroundDetail) -> Self {
        Self {
            detailed: detail.strength.x != 0.0 || detail.strength.w > 1.0,
            classic: detail.strength.x == 2.0,
            nearest: detail.strength.x == 0.0,
            upscaled: detail.strength.w > 1.0,
            simple_shadows: detail.strength.y != 0.0,
            extra_paint: detail.strength.w == 1.0,
        }
    }
}

impl MaterialExtension for GroundDetail {
    fn fragment_shader() -> ShaderRef {
        SHADER.into()
    }

    fn specialize(
        _pipeline: &MaterialExtensionPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        _layout: &MeshVertexBufferLayoutRef,
        key: MaterialExtensionKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        if key.bind_group_data.nearest
            && let Some(fragment) = &mut descriptor.fragment
        {
            fragment.shader_defs.push("GROUND_NEAREST".into());
        }
        if key.bind_group_data.classic
            && let Some(fragment) = &mut descriptor.fragment
        {
            fragment.shader_defs.push("GROUND_CLASSIC".into());
        }
        if key.bind_group_data.detailed
            && let Some(fragment) = &mut descriptor.fragment
        {
            fragment.shader_defs.push("GROUND_DETAILED".into());
        }
        if key.bind_group_data.simple_shadows
            && let Some(fragment) = &mut descriptor.fragment
        {
            fragment.shader_defs.push("GROUND_SIMPLE_SHADOWS".into());
        }
        if key.bind_group_data.extra_paint
            && let Some(fragment) = descriptor.fragment.as_mut()
        {
            fragment.shader_defs.push("GROUND_EXTRA_PAINT".into());
        }
        if key.bind_group_data.upscaled
            && let Some(fragment) = &mut descriptor.fragment
        {
            fragment.shader_defs.push("GROUND_UPSCALED".into());
        }
        Ok(())
    }
}

pub struct GroundPlugin;
impl Plugin for GroundPlugin {
    fn build(&self, app: &mut App) {
        load_internal_asset!(
            app,
            uuid_handle!("8f0551a0-79c3-456a-8cc5-8846758508ed"),
            "paint_tonemapping.wgsl",
            Shader::from_wgsl
        );
        load_internal_asset!(
            app,
            uuid_handle!("2b6f0d1e-5a7c-4f39-9e21-6c0d8a4b7f13"),
            "light_fade.wgsl",
            Shader::from_wgsl
        );
        load_internal_asset!(
            app,
            uuid_handle!("5d3e9a72-c1b8-4f06-a47d-93e2b6c58f10"),
            "speckle.wgsl",
            Shader::from_wgsl
        );
        app.add_plugins(crate::car_lighting::Plugin);
        app.add_plugins(crate::water_material::WaterPlugin);
        app.add_plugins(crate::outside_material::OutsidePlugin);
        app.add_plugins(crate::precipitation_material::PrecipitationPlugin);
        app.add_plugins(crate::scenery::stand_lighting::StandPlugin);
        app.add_systems(Update, crate::scenery::flags::animate);
        load_internal_asset!(app, SHADER, "ground.wgsl", Shader::from_wgsl);
        app.add_plugins(MaterialPlugin::<GroundMaterial>::default());
        crate::terrain_upload::configure(app);
    }
}
