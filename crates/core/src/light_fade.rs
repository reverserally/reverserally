//! Recorded dusk/dawn strength for cached car/scenery fill and fixture glows.
//!
//! A day/night cycle changes this value every frame during dusk and dawn. Keep
//! it out of material assets: Bevy re-prepares a modified material and
//! re-specializes every mesh that uses it. Each faded mesh instead carries the
//! strength's bits in its `MeshTag`, which only refreshes that mesh's instance
//! data. Shaders read it with `reverserally::light_fade::strength`.
use bevy::{mesh::MeshTag, prelude::*};

/// A mesh whose fragment shader scales cached light or glow by the strength.
#[derive(Component, Clone, Default)]
#[require(MeshTag)]
pub struct Faded;

pub fn tag(strength: f32) -> MeshTag {
    MeshTag(strength.to_bits())
}

/// Insert on a newly built mesh so its first frame already has the strength.
pub fn bundle(strength: f32) -> (Faded, MeshTag) {
    (Faded, tag(strength))
}

pub fn strength(sim: &crate::simulation::Simulation) -> f32 {
    sim.light().headlights
}

/// Deferred spawns outside a race (galleries, renderer-free tests) start unlit.
pub fn current(world: &World) -> f32 {
    world
        .get_non_send::<crate::simulation::Simulation>()
        .map_or(0., strength)
}

/// Unchanged strength leaves every tag, and therefore every instance, untouched.
pub fn apply(strength: f32, meshes: &mut Query<&mut MeshTag, With<Faded>>) {
    let tag = tag(strength);
    for mut current in meshes {
        current.set_if_neq(tag.clone());
    }
}

pub fn update(
    sim: NonSend<crate::simulation::Simulation>,
    mut meshes: Query<&mut MeshTag, With<Faded>>,
) {
    apply(strength(&sim), &mut meshes);
}

/// Exclusive-world variant for galleries and deferred scene setup.
pub fn apply_world(world: &mut World, strength: f32) {
    let tag = tag(strength);
    let mut meshes = world.query_filtered::<&mut MeshTag, With<Faded>>();
    for mut current in meshes.iter_mut(world) {
        current.set_if_neq(tag.clone());
    }
}

pub fn read(world: &World, entity: Entity) -> Option<f32> {
    world
        .get::<Faded>(entity)
        .and(world.get::<MeshTag>(entity))
        .map(|tag| f32::from_bits(tag.0))
}
