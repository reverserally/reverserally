//! Stable sprite materials with one fixed-size, in-place GPU data update.
use super::*;
use bevy::{
    mesh::MeshVertexBufferLayoutRef,
    pbr::{MaterialExtensionKey, MaterialExtensionPipeline},
    render::{
        render_resource::{RenderPipelineDescriptor, SpecializedMeshPipelineError},
        storage::ShaderBuffer,
    },
};

pub const SLOTS: usize = 512;
pub type SpriteMaterial = ExtendedMaterial<StandardMaterial, SpriteStorage>;

#[derive(Asset, AsBindGroup, Reflect, Debug, Clone)]
pub struct SpriteStorage {
    #[storage(100, read_only)]
    pub data: Handle<ShaderBuffer>,
    // The shared fragment shader also contains the trail branch. Sprites use
    // its fallback texture; their stream.x is always zero.
    #[texture(101)]
    #[sampler(102)]
    pub trail_noise: Option<Handle<Image>>,
}
impl MaterialExtension for SpriteStorage {
    fn fragment_shader() -> ShaderRef {
        SHADER.into()
    }
    fn specialize(
        _: &MaterialExtensionPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        _: &MeshVertexBufferLayoutRef,
        _: MaterialExtensionKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        descriptor
            .fragment
            .as_mut()
            .unwrap()
            .shader_defs
            .push("CLOUD_SPRITES".into());
        Ok(())
    }
}

#[derive(Clone, Copy, Default, Debug, PartialEq, ShaderType)]
pub struct Sprite {
    pub color: Vec4,
    // Terrain floor, particle kind, classic flag, reserved.
    pub parameters: Vec4,
}
#[derive(Clone, PartialEq, ShaderType)]
pub struct Frame {
    pub clearance: Clearance,
    pub slots: [Sprite; SLOTS],
}
impl Default for Frame {
    fn default() -> Self {
        Self {
            clearance: Clearance::default(),
            slots: [Sprite::default(); SLOTS],
        }
    }
}

#[derive(Resource)]
pub struct SharedSprites {
    pub materials: Vec<Handle<SpriteMaterial>>,
    pub classic: Handle<SpriteMaterial>,
    buffer: Handle<ShaderBuffer>,
    frame: Frame,
}
impl SharedSprites {
    pub fn new(
        materials: &mut Assets<SpriteMaterial>,
        buffers: &mut Assets<ShaderBuffer>,
        textures: &[Handle<Image>],
    ) -> Self {
        let frame = Frame::default();
        let buffer = buffers.add(ShaderBuffer::from(frame.clone()));
        let mut make = |texture| {
            materials.add(SpriteMaterial {
                base: StandardMaterial {
                    base_color_texture: texture,
                    alpha_mode: AlphaMode::Blend,
                    unlit: true,
                    cull_mode: None,
                    ..default()
                },
                extension: SpriteStorage {
                    data: buffer.clone(),
                    trail_noise: None,
                },
            })
        };
        let materials = textures.iter().map(|t| make(Some(t.clone()))).collect();
        let classic = make(None);
        Self {
            materials,
            classic,
            buffer,
            frame,
        }
    }
    pub fn material(&self, slot: usize, classic: bool) -> &Handle<SpriteMaterial> {
        if classic {
            &self.classic
        } else {
            &self.materials[slot % self.materials.len()]
        }
    }
    pub fn upload(&mut self, frame: Frame, buffers: &mut Assets<ShaderBuffer>) {
        if self.frame != frame {
            // Bevy 0.19 reuses an existing COPY_DST ShaderBuffer when its size,
            // usage and label are unchanged. No material handles/bindings change.
            buffers
                .get_mut(&self.buffer)
                .unwrap()
                .set_data(frame.clone());
            self.frame = frame;
        }
    }
}
