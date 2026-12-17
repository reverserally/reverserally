//! Rain and snow animated on the GPU. The mesh holds each drop's square,
//! seed and rank, and changes only when the view needs other squares. The
//! vertex shader moves every drop from one small uniform, so a frame uploads
//! no geometry. The standard unlit fragment shades it, fog included.
use bevy::{
    asset::{load_internal_asset, uuid_handle},
    pbr::{ExtendedMaterial, MaterialExtension},
    prelude::*,
    render::render_resource::{AsBindGroup, ShaderType},
    shader::ShaderRef,
};

const SHADER: Handle<Shader> = uuid_handle!("6f1c2b8e-93a4-4d7e-b5a0-1e8d4c7f2a63");

pub type PrecipitationMaterial = ExtendedMaterial<StandardMaterial, Fall>;

/// Ground heights carried by the uniform: a 33² grid, four per vector.
pub const HEIGHT_VECTORS: usize = (33 * 33_usize).div_ceil(4);

#[derive(Clone, Copy, Debug, PartialEq, Reflect, ShaderType)]
pub struct FallUniform {
    /// X: animation seconds; Y: intensity; Z: drops shown per square, compared
    /// with each drop's rank; W: 1 for snow.
    pub motion: Vec4,
    /// X: streak and flake width unit; Y: precipitation brightness; Z: ground grid
    /// cells per side; W: track world size.
    pub look: Vec4,
    /// `(side + 1)²` ground heights in track axes, x fastest.
    pub heights: [Vec4; HEIGHT_VECTORS],
}

impl Default for FallUniform {
    fn default() -> Self {
        Self {
            motion: Vec4::ZERO,
            look: Vec4::new(0.035, 1., 1., 255.),
            heights: [Vec4::ZERO; HEIGHT_VECTORS],
        }
    }
}

#[derive(Asset, AsBindGroup, Reflect, Debug, Clone, Default)]
pub struct Fall {
    #[uniform(100)]
    pub params: FallUniform,
}

impl MaterialExtension for Fall {
    fn vertex_shader() -> ShaderRef {
        SHADER.into()
    }

    fn enable_prepass() -> bool {
        false
    }

    fn enable_shadows() -> bool {
        false
    }
}

pub struct PrecipitationPlugin;
impl Plugin for PrecipitationPlugin {
    fn build(&self, app: &mut App) {
        load_internal_asset!(app, SHADER, "precipitation.wgsl", Shader::from_wgsl);
        app.add_plugins(MaterialPlugin::<PrecipitationMaterial>::default());
    }
}
