//! The blue dot over a car about to be lapped, from observed blue flag pairs.
//! Presentation only: it never writes world state.
//!
//! Only pairs with a human car show it. The lapping car must be behind on
//! the track, measured round the lap through the checkpoints, so the dot
//! follows the road through corners. A car close by on the other leg of a
//! hairpin or a parallel stretch is far round the lap, or heading the other
//! way, and shows nothing.
//!
//! The dot is a small, steady blue disc ringed in white and outlined in near
//! black, so it reads on asphalt, grass, water and sky alike. It faces the
//! camera and keeps one size on screen, above its car as the screen sees it,
//! so it reads the same from the whole-track view as from a close follow
//! camera.
use super::*;
use bevy::light::{NotShadowCaster, NotShadowReceiver};

/// A lapping car this close behind, round the lap and in a straight line,
/// shows the dot over the car it laps.
const RANGE: f64 = 40.;
/// Still shown while the lapping car draws alongside, until it is this far
/// ahead round the lap.
const ALONGSIDE: f64 = 2.;
/// The cosine between the two cars' headings below which they head opposite
/// ways, about 120 degrees apart: the two legs of a hairpin that lie between
/// the same two checkpoints.
const OPPOSITE: f32 = -0.5;
/// The disc's radius as a share of the screen's height, rings included.
const SCREEN_RADIUS: f32 = 0.01;
/// How far above its car's centre the dot sits on screen, as a share of the
/// screen's height, beyond the car itself.
const SCREEN_LIFT: f32 = 0.015;
/// Never smaller or lower than this in world units, for close cameras.
const MIN_RADIUS: f32 = 0.3;
const CAR_CLEARANCE: f32 = 1.4;
/// Each layer's share of the disc's radius and its colour, back to front:
/// the outline, the white ring and the blue fill. Unlit colours still pass
/// through tonemapping, so the ring is brighter than white to stay white.
const LAYERS: [(f32, Color); 3] = [
    (1., Color::srgb(0.02, 0.03, 0.08)),
    (0.86, Color::linear_rgb(1.6, 1.6, 1.6)),
    (0.64, Color::srgb(0.05, 0.36, 1.)),
];

#[derive(Component)]
pub struct Dot(pub usize);

pub(super) fn spawn(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    count: usize,
) {
    let disc = meshes.add(Circle::new(1.).mesh().resolution(32));
    let material = |materials: &mut Assets<StandardMaterial>, color| {
        materials.add(StandardMaterial {
            base_color: color,
            unlit: true,
            cull_mode: None,
            ..default()
        })
    };
    let layers = LAYERS.map(|(scale, color)| (scale, material(materials, color)));
    for slot in 0..count {
        commands
            .spawn((Dot(slot), Transform::default(), Visibility::Hidden))
            .with_children(|dot| {
                for (layer, (scale, material)) in layers.iter().enumerate() {
                    dot.spawn((
                        Mesh3d(disc.clone()),
                        MeshMaterial3d(material.clone()),
                        // The disc faces +Z, towards the camera; each layer
                        // sits just in front of the one behind it.
                        Transform::from_xyz(0., 0., 0.02 * layer as f32)
                            .with_scale(Vec3::splat(*scale)),
                        NotShadowCaster,
                        NotShadowReceiver,
                    ));
                }
            });
    }
}

/// Whether `slot` is about to be lapped: a car ahead of it in the race passes
/// through it, a human drives one of the two, and that car is close behind
/// or alongside it on the track.
pub fn flagged(sim: &Simulation, poses: &[Transform], slot: usize) -> bool {
    let Some(race) = &sim.race else {
        return false;
    };
    let lap_position = |car: usize| {
        let at = &sim.current.cars[car].values;
        race.racers.get(car).map(|r| r.lap_position([at[0], at[2]]))
    };
    let Some((here, lap)) = lap_position(slot) else {
        return false;
    };
    let human = !cars::ai_driven(sim, slot);
    (0..sim.current.count).any(|other| {
        sim.current.lapping[other] >> slot & 1 != 0
            && (human || !cars::ai_driven(sim, other))
            && lap_position(other)
                .is_some_and(|(there, _)| behind(here - there, lap, &poses[slot], &poses[other]))
    })
}

/// Whether `other`, `gap` world units back round a lap of length `lap` from
/// `here`, is close behind it on the track or drawing alongside it.
fn behind(gap: f64, lap: f64, here: &Transform, other: &Transform) -> bool {
    if lap <= 0. {
        return false;
    }
    let gap = (gap + lap * 0.5).rem_euclid(lap) - lap * 0.5;
    let heading = (here.rotation * Vec3::Z).dot(other.rotation * Vec3::Z);
    (-ALONGSIDE..=RANGE).contains(&gap)
        && f64::from(here.translation.distance(other.translation)) <= RANGE
        && heading >= OPPOSITE
}

/// World units the screen spans vertically at `point`.
fn screen_height(camera: &Transform, projection: &Projection, point: Vec3) -> f32 {
    match projection {
        Projection::Perspective(p) => {
            let depth = (point - camera.translation).dot(camera.forward().as_vec3());
            2. * depth.max(p.near) * (p.fov * 0.5).tan()
        }
        Projection::Orthographic(o) => match o.scaling_mode {
            bevy::camera::ScalingMode::FixedVertical { viewport_height } => {
                viewport_height * o.scale
            }
            _ => o.area.height(),
        },
        _ => 20.,
    }
}

/// Where the dot over a car at `car` sits for this camera.
pub fn placement(car: Vec3, camera: &Transform, projection: &Projection) -> Transform {
    let height = screen_height(camera, projection, car);
    let radius = (SCREEN_RADIUS * height).max(MIN_RADIUS);
    let lift = CAR_CLEARANCE + radius + SCREEN_LIFT * height;
    Transform::from_translation(car + camera.up().as_vec3() * lift)
        .with_rotation(camera.rotation)
        .with_scale(Vec3::splat(radius))
}

pub(super) fn update(
    sim: NonSend<Simulation>,
    view: Res<ViewState>,
    camera: Single<(&Transform, &Projection), CameraOnly>,
    mut dots: Query<(&Dot, &mut Transform, &mut Visibility), Without<FollowCamera>>,
) {
    let (camera, projection) = *camera;
    let alpha = view.render_alpha(&sim);
    let poses: Vec<Transform> = (0..sim.current.count)
        .map(|slot| cars::displayed_pose(&sim, slot, alpha))
        .collect();
    for (dot, mut transform, mut visibility) in &mut dots {
        let slot = dot.0;
        let shown = slot < poses.len()
            && !sim.failed
            && cars::shown_before_passing(&sim, slot)
            && flagged(&sim, &poses, slot);
        visibility.set_if_neq(if shown {
            Visibility::Visible
        } else {
            Visibility::Hidden
        });
        if shown {
            *transform = placement(poses[slot].translation, camera, projection);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A car at `x`, `z` turned `degrees` from the lapped car's heading.
    fn car(x: f32, z: f32, degrees: f32) -> Transform {
        Transform::from_xyz(x, 0., z).with_rotation(Quat::from_rotation_y(degrees.to_radians()))
    }

    #[test]
    fn a_lapping_car_counts_as_behind_round_the_lap_through_corners() {
        let here = car(0., 0., 0.);
        let behind = |gap, other| super::behind(gap, 400., &here, &other);
        // Straight behind, then pulling alongside, then clear ahead.
        assert!(behind(20., car(0., -20., 0.)));
        assert!(behind(-1.5, car(2.5, 1.5, 0.)));
        assert!(!behind(-5., car(0., 5., 0.)));
        // Through a corner: well off any straight line back and turned 60
        // degrees, but 30 units back round the lap.
        assert!(behind(30., car(-15., -20., 60.)));
        // Across the finish line from the other side of the lap.
        assert!(behind(-390., car(0., -10., 0.)));
        // Too far back round the lap, or in a straight line.
        assert!(!behind(45., car(0., -30., 0.)));
        assert!(!behind(35., car(0., -45., 0.)));
        // A parallel stretch, close by but far round the lap.
        assert!(!behind(180., car(12., -5., 0.)));
        // The other leg of a hairpin between the same two checkpoints.
        assert!(!behind(5., car(10., -5., 180.)));
        // No lap to measure.
        assert!(!super::behind(5., 0., &here, &car(0., -5., 0.)));
    }
}
