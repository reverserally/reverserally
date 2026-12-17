//! Authoring overlays drawn over the game's terrain. The terrain itself uses
//! the race's ground material; this only adds the editor's height ramp.
use bevy::{
    asset::{load_internal_asset, uuid_handle},
    pbr::{ExtendedMaterial, MaterialExtension},
    prelude::*,
    render::render_resource::AsBindGroup,
    shader::ShaderRef,
};

const SHADER: Handle<Shader> = uuid_handle!("5b8e2f4c-1d7a-4c39-a6e0-93f2b7d41c58");
pub type Material = ExtendedMaterial<StandardMaterial, Heights>;

#[derive(Asset, AsBindGroup, Reflect, Debug, Clone)]
pub struct Heights {
    /// Opacity, inverse native height scale, p2 height, inverse p2–p98 span.
    /// A zero span displays the midpoint (flat terrain).
    #[uniform(100)]
    pub ramp: Vec4,
}
impl MaterialExtension for Heights {
    fn fragment_shader() -> ShaderRef {
        SHADER.into()
    }
}

pub struct Plugin;
impl bevy::prelude::Plugin for Plugin {
    fn build(&self, app: &mut App) {
        load_internal_asset!(app, SHADER, "editor_overlay.wgsl", Shader::from_wgsl);
        app.add_plugins(MaterialPlugin::<Material>::default());
    }
}

/// The height ramp blended over the terrain mesh it shares.
pub fn height_overlay(ramp: Vec4) -> Material {
    ExtendedMaterial {
        base: StandardMaterial {
            unlit: true,
            alpha_mode: AlphaMode::Blend,
            cull_mode: None,
            // Coplanar with the ground, like the race's simple shadow patches.
            depth_bias: 1.,
            ..default()
        },
        extension: Heights { ramp },
    }
}
