//! Inexpensive cloud shading with a soft screen-facing clearance around the car.
use crate::bridge::MAX_PLAYERS;
use bevy::{
    asset::{load_internal_asset, uuid_handle},
    pbr::{ExtendedMaterial, MaterialExtension},
    prelude::*,
    render::render_resource::{AsBindGroup, ShaderType},
    shader::ShaderRef,
};

const SHADER: Handle<Shader> = uuid_handle!("b6ab1b0f-7774-419e-9ba3-4381a8e9a4c0");
pub type CloudMaterial = ExtendedMaterial<StandardMaterial, CloudClearance>;
#[path = "cloud_material/sprites.rs"]
pub mod sprites;

#[derive(Clone, Copy, Debug, Default, PartialEq, Reflect, ShaderType)]
pub struct Clearance {
    pub car: Vec4,
    pub cars: HumanCars,
    pub right: Vec4,
    pub up: Vec4,
    pub stream: Vec4,
}

// Keep roster slots stable, but skip trailing empty slots in every fragment.
// All-AI fields have no clearance work; a solo human in slot zero checks once.
#[derive(Clone, Copy, Debug, Default, PartialEq, Reflect, ShaderType)]
pub struct HumanCars {
    positions: [Vec4; MAX_PLAYERS],
    slot_count: u32,
}

pub fn human_car_positions<'a>(
    cars: impl Iterator<Item = (usize, &'a Transform)>,
    ai: &[bool],
) -> HumanCars {
    let mut humans = HumanCars::default();
    for (slot, car) in cars {
        if ai.get(slot) == Some(&false)
            && let Some(dst) = humans.positions.get_mut(slot)
        {
            *dst = car.translation.extend(1.);
            humans.slot_count = humans.slot_count.max(slot as u32 + 1);
        }
    }
    humans
}

#[derive(Asset, AsBindGroup, Reflect, Debug, Clone, Default)]
pub struct CloudClearance {
    #[uniform(100)]
    pub clearance: Clearance,
    #[texture(101)]
    #[sampler(102)]
    pub trail_noise: Option<Handle<Image>>,
}

impl MaterialExtension for CloudClearance {
    fn fragment_shader() -> ShaderRef {
        SHADER.into()
    }
}

pub struct CloudPlugin;
impl Plugin for CloudPlugin {
    fn build(&self, app: &mut App) {
        load_internal_asset!(app, SHADER, "cloud.wgsl", Shader::from_wgsl);
        app.add_plugins(MaterialPlugin::<CloudMaterial>::default());
        app.add_plugins(MaterialPlugin::<sprites::SpriteMaterial>::default());
    }
}
