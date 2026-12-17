use bevy::prelude::*;
pub fn texture(track: &crate::track::Asset) -> (Image, bool) {
    bake(
        track.scenery.as_ref(),
        Vec2::ZERO,
        track.world_size,
        track.water_level,
        |point| track.height(point.x, point.y),
    )
}

pub(super) fn bake(
    scenery: Option<&super::Asset>,
    origin: Vec2,
    size: f32,
    water_level: f32,
    height: impl Fn(Vec2) -> f32,
) -> (Image, bool) {
    reverserally_visual::visual_lighting::ground_lighting::bake(
        scenery.map(|asset| reverserally_visual::visual_lighting::Scene {
            primitives: &asset.primitives,
            face_masks: &asset.face_masks,
        }),
        origin,
        size,
        water_level,
        height,
    )
}
