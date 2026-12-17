//! Cosmetic lens water, applied to the race view before the UI is drawn.
use bevy::{
    asset::{load_internal_asset, uuid_handle},
    core_pipeline::fullscreen_material::{FullscreenMaterial, FullscreenMaterialPlugin},
    prelude::*,
    render::{extract_component::ExtractComponent, render_resource::ShaderType},
    shader::ShaderRef,
};

const SHADER: Handle<Shader> = uuid_handle!("97d0252b-3ac8-4d41-a798-b3bb424650c9");

#[derive(Component, Default, Clone, Copy, PartialEq, Debug, ExtractComponent, ShaderType)]
pub struct LensDrops {
    // Recorded/cosmetic seconds and lens coverage. No wall-clock shader input.
    parameters: Vec4,
}

impl LensDrops {
    pub fn at(tick: u64, rain: f32) -> Option<Self> {
        let coverage = ((rain - 0.4) / 0.6).clamp(0., 1.);
        (coverage > 0.).then_some(Self {
            parameters: Vec4::new((tick as f64 * 0.01) as f32, coverage, 0., 0.),
        })
    }
}

impl FullscreenMaterial for LensDrops {
    fn fragment_shader() -> ShaderRef {
        SHADER.into()
    }
}

pub fn configure(app: &mut App) {
    load_internal_asset!(app, SHADER, "lens_drops.wgsl", Shader::from_wgsl);
    app.add_plugins(FullscreenMaterialPlugin::<LensDrops>::default());
}
