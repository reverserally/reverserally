//! Start/finish paint follows observed race progress and never writes world state.
use bevy::{
    asset::RenderAssetUsages,
    light::{NotShadowCaster, NotShadowReceiver},
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
};
use reverserally_core::{race::Session, simulation::Simulation};

#[derive(Resource, Default)]
pub struct Enabled(pub bool);

#[derive(Component)]
pub struct Line {
    a: [f64; 2],
    b: [f64; 2],
    outline: bool,
    chequered: Option<bool>,
}

fn gate(track: &reverserally_engine::assets::visual::TrackView) -> Option<([f64; 2], [f64; 2])> {
    let raw = track.checkpoints.last()?;
    let scale = f64::from(track.world_size) / 1024.;
    let a = [raw[0] * scale, raw[1] * scale];
    let b = [raw[2] * scale, raw[3] * scale];
    (scale.is_finite() && scale > 0. && a != b).then_some((a, b))
}

pub fn spawn(commands: &mut Commands, materials: &mut Assets<StandardMaterial>, sim: &Simulation) {
    let Some((a, b)) = gate(&sim.log.launch.track) else {
        return;
    };
    for outline in [true, false] {
        commands.spawn((
            Line {
                a,
                b,
                outline,
                chequered: None,
            },
            // Hidden assets are still uploaded. Allocate only once the paint is ready.
            Mesh3d::default(),
            MeshMaterial3d(materials.add(StandardMaterial {
                base_color: if outline {
                    Color::srgb(0.12, 0.12, 0.12)
                } else {
                    Color::WHITE
                },
                unlit: true,
                double_sided: true,
                cull_mode: None,
                ..default()
            })),
            // Leave the pulsing missed-checkpoint cue above this paint.
            Transform::from_xyz(0., -0.04, 0.),
            Visibility::Hidden,
            NotShadowCaster,
            NotShadowReceiver,
        ));
    }
}

fn final_lap(race: &Session) -> bool {
    if race.qualifying && race.minutes.is_some() {
        return race.time_remaining() == Some(0) || race.session_ended;
    }
    let target = if race.minutes.is_some() {
        race.final_lap_target
    } else {
        Some(race.target_laps)
    };
    target.is_some_and(|target| target > 0 && race.leader_laps() >= target - 1)
}

fn chequered_ribbon(track: &reverserally_core::track::Asset, a: [f64; 2], b: [f64; 2]) -> Mesh {
    let a = Vec2::new(a[0] as f32, a[1] as f32);
    let b = Vec2::new(b[0] as f32, b[1] as f32);
    let direction = (b - a).normalize();
    let width = (track.world_size / 250.).clamp(0.03, 0.6);
    let offset = Vec2::new(-direction.y, direction.x) * width * 0.5;
    // Two rows of squares, bounded even on the largest admitted tracks.
    let columns = ((b - a).length() / (width * 0.5)).ceil().clamp(1., 4096.) as u32;
    let mut positions = Vec::new();
    let mut colors = Vec::new();
    let mut indices = Vec::new();
    for column in 0..columns {
        let start = a.lerp(b, column as f32 / columns as f32);
        let end = a.lerp(b, (column + 1) as f32 / columns as f32);
        for row in 0..2 {
            let low = row as f32 - 1.;
            let high = row as f32;
            let v = positions.len() as u32;
            for p in [
                start + offset * low,
                start + offset * high,
                end + offset * low,
                end + offset * high,
            ] {
                positions.push([
                    p.x,
                    track.height(p.x, p.y).max(track.water_level) + 0.09,
                    -p.y,
                ]);
            }
            let value = if (column + row) % 2 == 0 { 1. } else { 0. };
            colors.extend([[value, value, value, 1.]; 4]);
            indices.extend([v, v + 1, v + 2, v + 2, v + 1, v + 3]);
        }
    }
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0., 1., 0.]; positions.len()])
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, vec![[0., 0.]; positions.len()])
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_indices(Indices::U32(indices))
}

pub fn update(
    sim: NonSend<Simulation>,
    enabled: Res<Enabled>,
    track: Res<reverserally_core::track::View>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut lines: Query<(&mut Line, &mut Mesh3d, &mut Visibility)>,
) {
    let chequered = sim.race.as_ref().is_some_and(final_lap);
    for (mut line, mut mesh, mut visibility) in &mut lines {
        let Some(asset) = track.asset.as_ref().filter(|_| enabled.0 && !sim.failed) else {
            *visibility = Visibility::Hidden;
            continue;
        };
        if line.chequered != Some(chequered) {
            let geometry = if chequered && !line.outline {
                chequered_ribbon(asset, line.a, line.b)
            } else {
                crate::checkpoint_visual::ribbon(asset, line.a, line.b, line.outline)
            };
            if let Some(mut existing) = meshes.get_mut(&mesh.0) {
                *existing = geometry;
            } else {
                mesh.0 = meshes.add(geometry);
            }
            line.chequered = Some(chequered);
        }
        *visibility = Visibility::Visible;
    }
}
