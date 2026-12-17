//! Keep cached-lighting extensions on the same binding path as StandardMaterial.
use bevy::{
    ecs::system::SystemParamItem,
    mesh::MeshVertexBufferLayoutRef,
    pbr::{MaterialExtension, MaterialExtensionKey, MaterialExtensionPipeline},
    prelude::*,
    render::{
        render_resource::{
            AsBindGroup, AsBindGroupError, BindGroupLayout, BindGroupLayoutEntry,
            BindlessDescriptor, BindlessSlabResourceLimit, RenderPipelineDescriptor,
            SpecializedMeshPipelineError, UnpreparedBindGroup,
        },
        renderer::RenderDevice,
    },
    shader::ShaderRef,
};

// Bevy's ExtendedMaterial does not propagate the base material's device-specific
// bindless fallback to the extension layout. These lighting extensions need fewer
// samplers than StandardMaterial, so they can otherwise select bindless alone on
// devices with limited sampler arrays, including DX12. Keep batching where both
// support it, and force an ordinary extension layout when the base falls back.
// Review this workaround when upgrading Bevy.
#[derive(Asset, Reflect, Debug, Clone, Default, Deref, DerefMut)]
pub struct LightingBindings<E: Asset>(pub E);

impl<E: Asset> From<E> for LightingBindings<E> {
    fn from(extension: E) -> Self {
        Self(extension)
    }
}

impl<E: Asset + AsBindGroup> AsBindGroup for LightingBindings<E> {
    type Data = E::Data;
    type Param = E::Param;

    fn label() -> &'static str {
        E::label()
    }

    fn bind_group_data(&self) -> Self::Data {
        self.0.bind_group_data()
    }

    fn bindless_slot_count() -> Option<BindlessSlabResourceLimit> {
        E::bindless_slot_count()
    }

    fn bindless_supported(device: &RenderDevice) -> bool {
        StandardMaterial::bindless_supported(device) && E::bindless_supported(device)
    }

    fn bindless_descriptor() -> Option<BindlessDescriptor> {
        E::bindless_descriptor()
    }

    fn bind_group_layout_entries(device: &RenderDevice, force: bool) -> Vec<BindGroupLayoutEntry> {
        E::bind_group_layout_entries(device, force || !Self::bindless_supported(device))
    }

    fn unprepared_bind_group(
        &self,
        layout: &BindGroupLayout,
        device: &RenderDevice,
        param: &mut SystemParamItem<'_, '_, Self::Param>,
        force: bool,
    ) -> Result<UnpreparedBindGroup, AsBindGroupError> {
        self.0.unprepared_bind_group(
            layout,
            device,
            param,
            force || !Self::bindless_supported(device),
        )
    }
}

impl<E: MaterialExtension> MaterialExtension for LightingBindings<E> {
    fn fragment_shader() -> ShaderRef {
        E::fragment_shader()
    }

    fn specialize(
        pipeline: &MaterialExtensionPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        layout: &MeshVertexBufferLayoutRef,
        key: MaterialExtensionKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        E::specialize(
            pipeline,
            descriptor,
            layout,
            MaterialExtensionKey {
                mesh_key: key.mesh_key,
                bind_group_data: key.bind_group_data,
            },
        )
    }
}
