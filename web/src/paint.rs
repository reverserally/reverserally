//! The desktop paint tone curve without native cached night-lighting bindings.
use bevy::{
    asset::{load_internal_asset, uuid_handle},
    pbr::{ExtendedMaterial, MaterialExtension},
    prelude::*,
    render::render_resource::AsBindGroup,
    shader::ShaderRef,
};
const SHADER: Handle<Shader> = uuid_handle!("eae97454-7d6d-42d0-906d-cb9461bb1cde");
pub(super) type Material = ExtendedMaterial<StandardMaterial, Paint>;

// No extension bindings or bindless arrays: this uses StandardMaterial's ordinary
// layout on every adapter, including devices with limited sampler-array support.
#[derive(Asset, AsBindGroup, Reflect, Debug, Clone, Default)]
pub(super) struct Paint {}
impl MaterialExtension for Paint {
    fn fragment_shader() -> ShaderRef {
        SHADER.into()
    }
}
pub(super) fn material(base: StandardMaterial) -> Material {
    Material {
        base,
        extension: Paint {},
    }
}
pub(super) struct Plugin;
impl bevy::prelude::Plugin for Plugin {
    fn build(&self, app: &mut App) {
        load_internal_asset!(
            app,
            uuid_handle!("8f0551a0-79c3-456a-8cc5-8846758508ed"),
            "../../crates/core/src/paint_tonemapping.wgsl",
            Shader::from_wgsl
        );
        load_internal_asset!(app, SHADER, "paint.wgsl", Shader::from_wgsl);
        app.add_plugins(MaterialPlugin::<Material>::default());
    }
}
