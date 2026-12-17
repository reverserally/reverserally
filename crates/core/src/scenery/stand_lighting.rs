//! Cached diffuse scenery/stand fill. No light entities or simulation state.
use bevy::{
    asset::{load_internal_asset, uuid_handle},
    pbr::{ExtendedMaterial, MaterialExtension},
    prelude::*,
    render::render_resource::{AsBindGroup, ShaderType},
    shader::ShaderRef,
};

const SHADER: Handle<Shader> = uuid_handle!("c7bd69b8-6157-4afa-b2e5-b87a253e43af");
pub type StandMaterial =
    ExtendedMaterial<StandardMaterial, crate::lighting_bindings::LightingBindings<StandFill>>;

#[derive(Asset, AsBindGroup, Reflect, Debug, Clone, Default)]
#[data(50, StandUniform, binding_array(101))]
#[bindless(index_table(range(50..51), binding(100)))]
pub struct StandFill {
    /// X: fixture glow, scaling the base emission instead of cached fill.
    /// Y: preserve lit colour proportions under the tone curve, as car paint
    /// does; every scenery surface except glows sets it. Z: speckle the base colour
    /// between the `ramp` entries as GR1 does. W: the foliage option turns Z
    /// on and off ([apply_foliage]). The recorded dusk/dawn strength is per
    /// mesh; see [crate::light_fade].
    pub strength: Vec4,
    /// Linear palette colours of a speckled surface's ramp, darkest first;
    /// see [reverserally_visual::visual_mesh::speckle_ramp].
    pub ramp: [Vec4; 3],
}

#[derive(Clone, ShaderType)]
pub struct StandUniform {
    strength: Vec4,
    ramp: [Vec4; 3],
}
impl From<&StandFill> for StandUniform {
    fn from(fill: &StandFill) -> Self {
        Self {
            strength: fill.strength,
            ramp: fill.ramp,
        }
    }
}

impl MaterialExtension for StandFill {
    fn fragment_shader() -> ShaderRef {
        SHADER.into()
    }
}

pub struct StandPlugin;
impl Plugin for StandPlugin {
    fn build(&self, app: &mut App) {
        load_internal_asset!(app, SHADER, "stand_lighting.wgsl", Shader::from_wgsl);
        app.add_plugins(MaterialPlugin::<StandMaterial>::default());
    }
}

/// A speckled surface: the sRGB ramp its faces choose from, darkest first,
/// and whether the foliage option decides if it speckles.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Speckle {
    pub ramp: [[u8; 3]; 3],
    pub foliage: bool,
}

pub(super) fn spawn(
    commands: &mut Commands,
    mesh: Handle<Mesh>,
    base: StandardMaterial,
    speckle: Option<Speckle>,
) -> Entity {
    let fill = StandFill {
        strength: Vec4::new(
            0.,
            1.,
            f32::from(speckle.is_some()),
            f32::from(speckle.is_some_and(|s| s.foliage)),
        ),
        ramp: speckle.map_or([Vec4::ZERO; 3], |speckle| {
            speckle.ramp.map(|[r, g, b]| {
                Vec4::from_array(Color::srgb_u8(r, g, b).to_linear().to_f32_array())
            })
        }),
    };
    spawn_fill(commands, mesh, base, fill)
}

/// Give `entities` one shared colour-preserving scenery material on `base`,
/// without cached fill or speckle. Plain scenery shares it; it reads no light
/// fade, so these meshes need no [crate::light_fade::Faded] tag.
pub fn insert_paint(commands: &mut Commands, base: StandardMaterial, entities: Vec<Entity>) {
    if entities.is_empty() {
        return;
    }
    commands.queue(move |world: &mut World| {
        world.init_resource::<Assets<StandMaterial>>();
        let material = world
            .resource_mut::<Assets<StandMaterial>>()
            .add(StandMaterial {
                base,
                extension: StandFill {
                    strength: Vec4::Y,
                    ..default()
                }
                .into(),
            });
        for entity in entities {
            if let Ok(mut entity) = world.get_entity_mut(entity) {
                entity.insert(MeshMaterial3d(material.clone()));
            }
        }
    });
}

/// Turn foliage speckle on for Classic and off for Simple, changing only the
/// materials whose state differs. Simple shows the faces' palette colours.
pub fn apply_foliage(
    graphics: Option<Res<crate::graphics::Settings>>,
    mut materials: ResMut<Assets<StandMaterial>>,
) {
    let speckle = classic_foliage(graphics.as_deref());
    let stale: Vec<_> = materials
        .iter()
        .filter(|(_, m)| m.extension.strength.w > 0. && (m.extension.strength.z > 0.) != speckle)
        .map(|(id, _)| id)
        .collect();
    for id in stale {
        if let Some(mut material) = materials.get_mut(id) {
            material.extension.strength.z = f32::from(speckle);
        }
    }
}

pub fn classic_foliage(graphics: Option<&crate::graphics::Settings>) -> bool {
    graphics.is_none_or(|g| g.foliage == crate::graphics::Foliage::Classic)
}

/// Luminous windows/fixtures: the base emission fades with recorded time.
pub(super) fn spawn_glow(
    commands: &mut Commands,
    mesh: Handle<Mesh>,
    base: StandardMaterial,
) -> Entity {
    spawn_fill(
        commands,
        mesh,
        base,
        StandFill {
            strength: Vec4::X,
            ..default()
        },
    )
}

fn spawn_fill(
    commands: &mut Commands,
    mesh: Handle<Mesh>,
    base: StandardMaterial,
    fill: StandFill,
) -> Entity {
    let entity = commands.spawn_empty().id();
    // Resolve the material asset through the deferred world, keeping the scenery
    // builder shared by scene setup, palette rebuilds and small CPU-only tests.
    commands.queue(move |world: &mut World| {
        world.init_resource::<Assets<StandMaterial>>();
        let mut fill = fill;
        if fill.strength.w > 0. {
            fill.strength.z = f32::from(classic_foliage(
                world.get_resource::<crate::graphics::Settings>(),
            ));
        }
        let material = world
            .resource_mut::<Assets<StandMaterial>>()
            .add(StandMaterial {
                base,
                extension: fill.into(),
            });
        let fade = crate::light_fade::bundle(crate::light_fade::current(world));
        world.entity_mut(entity).insert((
            crate::track::PaletteGeometry,
            Mesh3d(mesh),
            MeshMaterial3d(material),
            fade,
        ));
    });
    entity
}

pub(super) use reverserally_visual::visual_lighting::stand_lighting::Baker;
