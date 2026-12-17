//! Optional starting-grid paint; only presentation uses these meshes.
use bevy::{
    light::{NotShadowCaster, NotShadowReceiver},
    prelude::*,
};

#[derive(Resource, Default)]
pub struct Enabled(pub bool);

#[derive(Component)]
pub struct Mark;

fn front_outline(start: &reverserally_core::track::Start) -> [[f64; 2]; 4] {
    // Match the authored start orientation, reflecting physics Z for rendering.
    let rotation = Quat::from_rotation_y(std::f32::consts::FRAC_PI_2 + start.heading);
    // Local +Z is forward. Leave the rear half and centre edge unpainted.
    [(-1.3, 0.), (-1.3, 2.2), (1.3, 2.2), (1.3, 0.)].map(|(x, z)| {
        let offset = rotation * Vec3::new(x, 0., z);
        [
            f64::from(start.position[0] + offset.x),
            f64::from(start.position[1] - offset.z),
        ]
    })
}

pub fn spawn(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    track: &reverserally_core::track::Asset,
) {
    let white = materials.add(StandardMaterial {
        base_color: Color::WHITE,
        unlit: true,
        double_sided: true,
        cull_mode: None,
        ..default()
    });
    for start in &track.starts {
        let outline = front_outline(start);
        for edge in outline.windows(2) {
            commands.spawn((
                Mark,
                Mesh3d(meshes.add(crate::checkpoint_visual::ribbon(
                    track, edge[0], edge[1], false,
                ))),
                MeshMaterial3d(white.clone()),
                // Match the finish paint's height; warning cues sit above it.
                Transform::from_xyz(0., -0.04, 0.),
                Visibility::Visible,
                NotShadowCaster,
                NotShadowReceiver,
            ));
        }
    }
}
