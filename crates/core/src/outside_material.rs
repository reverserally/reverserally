//! Lighting for the optional outside world. It stands in for an empty
//! background, so it takes only the sun or moon and ambient light: no shadow
//! maps and no car or stand lights, which the track's boundary wall would stop
//! anyway. Land lights its colours like the track's ground; vegetation,
//! including forest canopy textures, lights its colours as reflectance.
//!
//! Nothing outside takes part in the depth prepass. Its land is one layer
//! with a cheap shader and its trees are many small triangles, so drawing it
//! all twice costs more than the hidden pixels the prepass would save.
use bevy::{
    asset::{load_internal_asset, uuid_handle},
    mesh::MeshVertexBufferLayoutRef,
    pbr::{ExtendedMaterial, MaterialExtension, MaterialExtensionKey, MaterialExtensionPipeline},
    prelude::*,
    render::render_resource::{
        AsBindGroup, RenderPipelineDescriptor, ShaderType, SpecializedMeshPipelineError,
    },
    shader::ShaderRef,
};

const SHADER: Handle<Shader> = uuid_handle!("2a75fe4b-8da5-4726-b01d-d15ac7d4cbb5");

pub type OutsideMaterial = ExtendedMaterial<StandardMaterial, Outside>;

#[derive(Clone, Copy, Debug, Default, PartialEq, Reflect, ShaderType)]
pub struct OutsideUniform {
    /// X/Y: track-axis origin of `shade`; Z: its extent; W: shade strength,
    /// zero with shadows off.
    pub shade: Vec4,
    /// X: 1 for land, 0 for vegetation; Y: texture alpha below which
    /// vegetation is cut away, zero for none; Z: share of direct light
    /// reaching vegetation, standing in for shade among trees; W: land
    /// colours are Classic display colours, or vegetation speckles its
    /// `ramps` with Classic foliage ([apply_foliage]).
    pub mode: Vec4,
}

#[derive(Asset, AsBindGroup, Reflect, Debug, Clone, Default)]
#[bind_group_data(Cut)]
pub struct Outside {
    #[uniform(100)]
    pub params: OutsideUniform,
    /// Baked contact shade beneath outside trees, on land that has trees.
    #[texture(101)]
    #[sampler(102)]
    pub shade: Option<Handle<Image>>,
    /// Foliage speckle ramps of outside trees: column i holds the linear
    /// darkest, middle and lightest colours of the faces whose UV.x is i + 1
    /// ([crate::scenery::plain_meshes]). Faces with UV.x zero stay plain.
    #[texture(103)]
    pub ramps: Option<Handle<Image>>,
    /// Forest canopy textures for Simple and Classic foliage, when they
    /// differ; [apply_foliage] makes one the base colour texture.
    pub foliage: Option<[Handle<Image>; 2]>,
}

/// Whether the texture's alpha cuts the surface away. The cut stays in the
/// opaque phase, since a phase of its own costs render-thread time every
/// frame. Only its pipeline carries the discard, which would cost every
/// other one its early depth test.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct Cut(bool);

impl From<&Outside> for Cut {
    fn from(outside: &Outside) -> Self {
        Self(outside.params.mode.y > 0.)
    }
}

impl MaterialExtension for Outside {
    fn fragment_shader() -> ShaderRef {
        SHADER.into()
    }

    fn enable_prepass() -> bool {
        false
    }

    fn specialize(
        _: &MaterialExtensionPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        _: &MeshVertexBufferLayoutRef,
        key: MaterialExtensionKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        if key.bind_group_data.0
            && let Some(fragment) = &mut descriptor.fragment
        {
            fragment.shader_defs.push("OUTSIDE_CUT".into());
        }
        Ok(())
    }
}

/// The `ramps` texture for [Outside], one column per ramp, darkest row first.
pub fn ramp_image(ramps: &[[[u8; 3]; 3]]) -> Image {
    use bevy::{
        asset::RenderAssetUsages,
        render::render_resource::{Extent3d, TextureDimension, TextureFormat},
    };
    let data = (0..3)
        .flat_map(|row| ramps.iter().map(move |ramp| ramp[row]))
        .flat_map(|[r, g, b]| [r, g, b, 255])
        .collect();
    Image::new(
        Extent3d {
            width: ramps.len() as u32,
            height: 3,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    )
}

/// Turn outside tree speckle on for Classic foliage and off for Simple, like
/// [crate::scenery::stand_lighting::apply_foliage] does for the track's own,
/// and give forest canopy the matching texture.
pub fn apply_foliage(
    graphics: Option<Res<crate::graphics::Settings>>,
    mut materials: ResMut<Assets<OutsideMaterial>>,
) {
    let speckle = crate::scenery::stand_lighting::classic_foliage(graphics.as_deref());
    let texture = |m: &OutsideMaterial| {
        m.extension
            .foliage
            .as_ref()
            .map(|textures| textures[usize::from(speckle)].clone())
    };
    let stale: Vec<_> = materials
        .iter()
        .filter(|(_, m)| {
            m.extension.ramps.is_some() && (m.extension.params.mode.w > 0.) != speckle
                || texture(m).is_some_and(|t| m.base.base_color_texture.as_ref() != Some(&t))
        })
        .map(|(id, _)| id)
        .collect();
    for id in stale {
        if let Some(mut material) = materials.get_mut(id) {
            if material.extension.ramps.is_some() {
                material.extension.params.mode.w = f32::from(u8::from(speckle));
            }
            if let Some(texture) = texture(&material) {
                material.base.base_color_texture = Some(texture);
            }
        }
    }
}

pub struct OutsidePlugin;
impl Plugin for OutsidePlugin {
    fn build(&self, app: &mut App) {
        load_internal_asset!(app, SHADER, "outside.wgsl", Shader::from_wgsl);
        app.add_plugins(MaterialPlugin::<OutsideMaterial>::default());
        app.add_systems(
            Update,
            crate::surroundings::finish_preparation.run_if(crate::loading::idle),
        );
    }
}
