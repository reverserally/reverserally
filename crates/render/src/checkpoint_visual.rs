//! Optional checkpoint cues, derived from race observations without world writes.
use bevy::{
    asset::RenderAssetUsages,
    light::{NotShadowCaster, NotShadowReceiver},
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
};
use reverserally_core::simulation::Simulation;
use reverserally_race_ui::race_ui::{Flow, Phase};

use reverserally_core::render_shared::CheckpointVisualEnabled;

#[derive(Component)]
pub struct Line {
    slot: usize,
    outline: bool,
    gate: Option<([f64; 2], [f64; 2])>,
}

pub fn spawn(commands: &mut Commands, materials: &mut Assets<StandardMaterial>, count: usize) {
    for slot in 0..count {
        for outline in [true, false] {
            commands.spawn((
                Line {
                    slot,
                    outline,
                    gate: None,
                },
                // Hidden assets are still uploaded. Allocate only once a cue is ready.
                Mesh3d::default(),
                MeshMaterial3d(materials.add(StandardMaterial {
                    base_color: Color::NONE,
                    unlit: true,
                    alpha_mode: AlphaMode::Blend,
                    double_sided: true,
                    cull_mode: None,
                    ..default()
                })),
                Visibility::Hidden,
                NotShadowCaster,
                NotShadowReceiver,
            ));
        }
    }
}

fn pulse(age: u64, brief: bool) -> f32 {
    // 1.5 Hz. Simulation time freezes with pause and follows recorded time
    // during seeking and rewind. A waiting cue stays visible at its dimmest
    // point; a penalty's flashes fade out between peaks and after the third.
    let wave = (age as f32 * 0.01 * 1.5 * std::f32::consts::TAU).cos();
    if brief {
        0.5 + 0.5 * wave
    } else {
        0.7 + 0.3 * wave
    }
}

pub fn ribbon(
    track: &reverserally_core::track::Asset,
    a: [f64; 2],
    b: [f64; 2],
    outline: bool,
) -> Mesh {
    raised_ribbon(track, a, b, outline, 0.)
}

/// [ribbon] raised by `raise`, so ribbons sharing a gate never fight for depth.
fn raised_ribbon(
    track: &reverserally_core::track::Asset,
    a: [f64; 2],
    b: [f64; 2],
    outline: bool,
    raise: f32,
) -> Mesh {
    let a = Vec2::new(a[0] as f32, a[1] as f32);
    let b = Vec2::new(b[0] as f32, b[1] as f32);
    let direction = (b - a).normalize();
    let width = (track.world_size / 250.).clamp(0.03, 0.6);
    let offset = Vec2::new(-direction.y, direction.x) * width * if outline { 0.85 } else { 0.5 };
    let lift = raise + if outline { 0.07 } else { 0.09 };
    let steps = ((b - a).length() / (track.world_size / 128.))
        .ceil()
        .clamp(1., 128.) as u32;
    let mut positions = Vec::new();
    let mut indices = Vec::new();
    for i in 0..=steps {
        let p = a.lerp(b, i as f32 / steps as f32);
        for p in [p - offset, p + offset] {
            positions.push([
                p.x,
                track.height(p.x, p.y).max(track.water_level) + lift,
                -p.y,
            ]);
        }
        if i < steps {
            let v = i * 2;
            indices.extend([v, v + 1, v + 2, v + 2, v + 1, v + 3]);
        }
    }
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0., 1., 0.]; positions.len()])
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, vec![[0., 0.]; positions.len()])
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_indices(Indices::U32(indices))
}

pub fn update(
    sim: NonSend<Simulation>,
    enabled: Res<CheckpointVisualEnabled>,
    flow: Res<Flow>,
    track: Res<reverserally_core::track::View>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut lines: Query<(
        &mut Line,
        &mut Mesh3d,
        &MeshMaterial3d<StandardMaterial>,
        &mut Visibility,
    )>,
) {
    // With several humans on the one screen, each line takes its driver's car
    // colour and its own height; a lone driver keeps the amber warning.
    let humans: Vec<_> = sim.local_humans().collect();
    for (mut line, mut mesh, material, mut visibility) in &mut lines {
        let rank = humans.iter().position(|&slot| slot == line.slot);
        let warning = sim
            .race
            .as_ref()
            .filter(|_| {
                enabled.0 && !sim.failed && matches!(flow.phase, Phase::Racing | Phase::Paused)
            })
            .and_then(|race| race.racers.get(line.slot)?.checkpoint_warning());
        let (Some(rank), Some((a, b, since, brief)), Some(asset)) =
            (rank, warning, track.asset.as_ref())
        else {
            *visibility = Visibility::Hidden;
            continue;
        };
        if line.gate != Some((a, b)) {
            let geometry = raised_ribbon(asset, a, b, line.outline, rank as f32 * 0.03);
            if let Some(mut existing) = meshes.get_mut(&mesh.0) {
                *existing = geometry;
            } else {
                mesh.0 = meshes.add(geometry);
            }
            line.gate = Some((a, b));
        }
        if let Some(mut material) = materials.get_mut(&material.0) {
            let alpha = pulse(
                sim.race
                    .as_ref()
                    .unwrap()
                    .elapsed_ticks
                    .saturating_sub(since),
                brief,
            );
            material.base_color = if line.outline {
                Color::srgba(0.12, 0.055, 0.005, alpha * 0.9)
            } else if humans.len() > 1 {
                let [r, g, b] = reverserally_race_ui::hud::modern::car_colour(&sim, line.slot);
                Color::srgba_u8(r, g, b, 255).with_alpha(alpha)
            } else {
                Color::srgba(1., 0.65, 0.04, alpha)
            };
        }
        *visibility = Visibility::Visible;
    }
}
