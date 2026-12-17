//! Depth slices for the race camera's clustered car lights.
//!
//! Bevy slices a perspective view exponentially from `first_slice_depth` (5 m
//! by default) out to the farthest light. The track camera sits a few hundred
//! metres from the course, so the default spends nearly every slice on empty
//! air and leaves the slices around the cars tens of metres deep. Each pixel
//! then evaluates every headlight in that deep slab of its screen tile. Starting
//! the slices where the nearest light's range begins keeps them a few metres
//! deep around the cars. Light assignment stays conservative, so the image is
//! unchanged.
use bevy::{
    camera::CameraUpdateSystems,
    light::{PointLight, SimulationLightSystems, SpotLight, cluster::ClusterConfig},
    prelude::*,
    transform::TransformSystems,
};

/// Bevy's default first slice, kept when no light is in front of the camera.
const DEFAULT_FIRST_SLICE: f32 = 5.;

pub fn configure(app: &mut App) {
    app.add_systems(
        PostUpdate,
        update
            .after(TransformSystems::Propagate)
            .after(CameraUpdateSystems)
            .before(SimulationLightSystems::AssignLightsToClusters),
    );
}

/// View depth where the nearest light's range begins, never below the default.
fn first_slice_depth(view_from_world: Mat4, lights: impl IntoIterator<Item = (Vec3, f32)>) -> f32 {
    lights
        .into_iter()
        .map(|(position, range)| -view_from_world.transform_point3(position).z - range)
        .reduce(f32::min)
        .map_or(DEFAULT_FIRST_SLICE, |depth| depth.max(DEFAULT_FIRST_SLICE))
}

type Lights<'w, 's, T> = Query<
    'w,
    's,
    (
        &'static T,
        &'static GlobalTransform,
        &'static InheritedVisibility,
    ),
>;

fn update(
    mut cameras: Query<
        (&GlobalTransform, &Projection, &mut ClusterConfig),
        With<crate::render_shared::FollowCamera>,
    >,
    spots: Lights<SpotLight>,
    points: Lights<PointLight>,
) {
    for (camera, projection, mut clusters) in &mut cameras {
        // Orthographic views slice linearly from their near plane instead.
        if !matches!(projection, Projection::Perspective(_)) {
            continue;
        }
        let depth = first_slice_depth(
            camera.affine().inverse().into(),
            spots
                .iter()
                .filter(|(_, _, shown)| shown.get())
                .map(|(light, at, _)| (at.translation(), light.range))
                .chain(
                    points
                        .iter()
                        .filter(|(_, _, shown)| shown.get())
                        .map(|(light, at, _)| (at.translation(), light.range)),
                ),
        );
        let (ClusterConfig::FixedZ { z_config, .. } | ClusterConfig::XYZ { z_config, .. }) =
            clusters.bypass_change_detection()
        else {
            continue;
        };
        if z_config.first_slice_depth != depth {
            z_config.first_slice_depth = depth;
            clusters.set_changed();
        }
    }
}
