//! Contact-point effects from live collisions or estimated replay contacts.
use super::{Cloud, CloudHistory, hash, updated_projection};
use crate::render_shared::ViewState;
use crate::simulation::Simulation;
use bevy::{
    asset::RenderAssetUsages,
    camera::visibility::NoFrustumCulling,
    light::{NotShadowCaster, NotShadowReceiver},
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
};

const MAX_BURSTS: usize = 32;
const GRAVITY: f32 = 24.;

/// World units one pixel spans at a position.
#[derive(Clone, Copy)]
pub(super) struct PixelScale {
    clip_from_world: Mat4,
    projection_y: f32,
    height: f32,
}
impl PixelScale {
    pub(super) fn new(camera: &Transform, projection: Mat4, height: f32) -> Self {
        Self {
            clip_from_world: projection * camera.to_matrix().inverse(),
            projection_y: projection.y_axis.y.abs(),
            height,
        }
    }
    pub(super) fn at(self, position: Vec3) -> f32 {
        let clip = self.clip_from_world * position.extend(1.);
        2. * clip.w.max(0.) / (self.projection_y * self.height).max(0.001)
    }
}

fn spark_size(energy: f32, pixel: f32) -> (f32, f32) {
    // Keep a readable 2.4-pixel body at ordinary distances, but cap world
    // dimensions so overview/free-camera zoom never creates giant streaks.
    (
        (0.05 + energy * 0.045).max(pixel * 1.2).min(0.16),
        (0.28 + energy * 0.50).max(pixel * 6.).min(1.1),
    )
}

fn fragment_size(energy: f32, pixel: f32) -> f32 {
    (0.09 + energy * 0.10).max(pixel * 0.95).min(0.22)
}

#[derive(Component)]
pub struct ImpactMesh;

#[derive(Default)]
pub(super) struct Geometry {
    pub(super) positions: Vec<[f32; 3]>,
    colors: Vec<[f32; 4]>,
    indices: Vec<u32>,
}
impl Geometry {
    fn triangle(&mut self, points: [Vec3; 3], color: [f32; 4]) {
        self.colored_triangle(points, [color; 3]);
    }
    pub(super) fn colored_triangle(&mut self, points: [Vec3; 3], colors: [[f32; 4]; 3]) {
        let start = self.positions.len() as u32;
        self.positions.extend(points.map(|p| p.to_array()));
        self.colors.extend(colors);
        self.indices.extend([start, start + 1, start + 2]);
    }

    pub(super) fn mesh(mut self) -> Mesh {
        if self.positions.is_empty() {
            // Bevy's mesh slab needs a nonempty allocation even while hidden.
            self.triangle([Vec3::ZERO; 3], [0.; 4]);
        }
        let count = self.positions.len();
        Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::default(),
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0., 1., 0.]; count])
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, vec![[0., 0.]; count])
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.colors)
        .with_inserted_indices(Indices::U32(self.indices))
    }
}

pub fn spawn(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
) {
    let material = materials.add(StandardMaterial {
        unlit: true,
        alpha_mode: AlphaMode::Blend,
        cull_mode: None,
        ..default()
    });
    commands.spawn((
        ImpactMesh,
        Mesh3d(meshes.add(Geometry::default().mesh())),
        MeshMaterial3d(material),
        Transform::default(),
        Visibility::Hidden,
        NoFrustumCulling,
        NotShadowCaster,
        NotShadowReceiver,
    ));
}

fn strength(c: &Cloud) -> f32 {
    // Native lifetime = 50 - floor(5000 / (impact strength + 50)).
    // Retain the first observed lifetime, never infer force from cloud movement.
    ((c.initial_life - 12.) / 30.).clamp(0., 1.)
}

fn counts(energy: f32) -> (usize, usize) {
    if energy <= 0. {
        (0, 0)
    } else {
        (
            (1. + energy * 7.).ceil() as usize,
            if energy < 0.45 {
                0
            } else {
                (1. + energy * 3.).ceil() as usize
            },
        )
    }
}

fn launch(c: &Cloud, index: usize, fragment: bool) -> Vec3 {
    let seed = (c.born as u32)
        .wrapping_mul(31)
        .wrapping_add(c.particle.slot as u32);
    let energy = strength(c);
    let (sparks, fragments) = counts(energy);
    let count = if fragment { fragments } else { sparks }.max(1);
    // Spread evenly around contact; independent random angles could put almost
    // every streak under the same car. Small variation keeps the fan irregular.
    let angle = (hash(0, 0, seed)
        + index as f32 / count as f32
        + (hash(index as i32, 2, seed) - 0.5) * 0.08)
        * std::f32::consts::TAU;
    let speed = (3. + energy * 6.) * (0.8 + hash(index as i32, 1, seed) * 0.2);
    let scale = if fragment { 0.65 } else { 1. };
    Vec3::new(angle.cos() * speed, 2. + energy * 2.5, angle.sin() * speed) * scale
        + Vec3::new(c.launch_velocity.x, 0., -c.launch_velocity.z) * 0.12
}

fn trajectory(origin: Vec3, velocity: Vec3, age: f32, floor: f32, bounce: bool) -> Vec3 {
    let mut p = origin + velocity * age - Vec3::Y * (0.5 * GRAVITY * age * age);
    if bounce && p.y < floor {
        let contact = (velocity.y
            + (velocity.y * velocity.y + 2. * GRAVITY * (origin.y - floor).max(0.)).sqrt())
            / GRAVITY;
        let after = (age - contact).max(0.);
        p = origin + velocity * (contact + after * 0.45);
        p.y = floor + (GRAVITY * contact - velocity.y).max(0.) * 0.28 * after
            - 0.5 * GRAVITY * after * after;
        p.y = p.y.max(floor); // one bounce, then settle
    }
    p
}

fn append(
    geometry: &mut Geometry,
    c: &Cloud,
    age: f32,
    camera: &Transform,
    pixels: PixelScale,
    height: &impl Fn(Vec3) -> f32,
) {
    let energy = strength(c);
    let (sparks, fragments) = counts(energy);
    // A small cosmetic lift lets the initial burst clear the body/wheel edges.
    let origin = Vec3::new(c.origin.x, c.origin.y + 0.10 + energy * 0.12, -c.origin.z);
    for fragment in [false, true] {
        for index in 0..if fragment { fragments } else { sparks } {
            let life = if fragment { 0.48 } else { 0.24 + energy * 0.20 };
            if !(0. ..life).contains(&age) {
                continue;
            }
            let velocity = launch(c, index, fragment);
            let probe = trajectory(origin, velocity, age, f32::MIN, false);
            let floor = height(probe) + 0.045;
            let position = trajectory(origin, velocity, age, floor, fragment);
            if position.y < floor {
                continue;
            }
            let fade = ((life - age) / 0.12).clamp(0., 1.);
            if fragment {
                let size = fragment_size(energy, pixels.at(position));
                let rotation =
                    Quat::from_euler(EulerRot::XYZ, age * 11., index as f32 + age * 7., age * 15.);
                let points = [
                    Vec3::new(-1., -0.5, -0.6),
                    Vec3::new(1., -0.5, -0.6),
                    Vec3::new(0., -0.5, 0.8),
                    Vec3::new(0., 0.7, 0.),
                ]
                .map(|p| position + rotation * p * size);
                for (face, shade) in [
                    ([0, 1, 2], 0.12),
                    ([0, 1, 3], 0.90),
                    ([1, 2, 3], 0.24),
                    ([2, 0, 3], 0.65),
                ] {
                    geometry.triangle(face.map(|i| points[i]), [shade, shade, shade * 1.04, fade]);
                }
            } else {
                let forward = *camera.forward();
                let motion = velocity - Vec3::Y * (GRAVITY * age);
                let along = (motion - forward * motion.dot(forward))
                    .try_normalize()
                    .unwrap_or(*camera.up());
                let (width, length) = spark_size(energy, pixels.at(position));
                let side = forward.cross(along).normalize_or_zero() * width;
                let tail = position - along * length;
                let shoulder = position - along * (length * 0.22);
                // HDR vertex colour survives tonemapping: white-hot shoulders
                // and point, with an amber tail. No bloom, light or large flash.
                let hot = [3.5, 3.0, 1.8, fade];
                let warm = [2.0, 0.65, 0.08, fade * 0.35];
                geometry.colored_triangle([tail, shoulder - side, position], [warm, hot, hot]);
                geometry.colored_triangle([tail, position, shoulder + side], [warm, hot, hot]);
            }
        }
    }
}

pub fn update(
    sim: NonSend<Simulation>,
    view: Res<ViewState>,
    history: Res<CloudHistory>,
    ground: Res<crate::track::View>,
    camera: Single<(&Transform, &Projection, &Camera), ImpactCamera>,
    mut sprites: Query<(&Mesh3d, &mut Visibility), With<ImpactMesh>>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    #[cfg(feature = "ai-profile")]
    let _profile = reverserally_engine::ai_profile::CpuScope::new("impacts");
    let history = if sim.playback.is_some() || sim.rewinding() {
        &sim.replay_clouds
    } else {
        &*history
    };
    let alpha = view.render_alpha(&sim);
    let (camera, projection, info) = *camera;
    let viewport = info.logical_viewport_size().unwrap_or(Vec2::ONE);
    let pixels = PixelScale::new(camera, updated_projection(projection, viewport), viewport.y);
    let mut geometry = Geometry::default();
    for c in history
        .slots
        .iter()
        .flatten()
        .filter(|c| {
            c.particle.kind == 2
                && c.impact_visible
                && sim.bridge.tick >= c.born
                && sim.bridge.tick - c.born < 50
        })
        .take(MAX_BURSTS)
    {
        let age = (sim.bridge.tick - c.born) as f32 * 0.01 + (alpha - 1.) * 0.01;
        append(&mut geometry, c, age, camera, pixels, &|p| {
            ground
                .asset
                .as_ref()
                .map_or(6.4, |track| track.height(p.x, -p.z))
        });
    }
    let visible = !geometry.positions.is_empty();
    for (mesh, mut visibility) in &mut sprites {
        *visibility = if visible {
            Visibility::Visible
        } else {
            Visibility::Hidden
        };
        if visible {
            *meshes.get_mut(&mesh.0).unwrap() = std::mem::take(&mut geometry).mesh();
        }
    }
}

type ImpactCamera = (With<Camera3d>, Without<ImpactMesh>);

#[cfg(test)]
mod tests {
    use super::*;
    use crate::particles::Particle;

    fn impact(slot: u16, life: u8) -> Particle {
        Particle {
            slot,
            kind: 2,
            remaining: life,
            position: [10., 7., 20.],
            velocity: [5., 0., 0.],
        }
    }

    #[test]
    fn effects_are_repeatable_short_lived_bounded_and_never_render_as_clouds() {
        let mut h = CloudHistory::default();
        h.observe(0, 1, &[impact(0, 42)]);
        let c = h.slots[0].as_ref().unwrap();
        let camera =
            Transform::from_xyz(10., 20., 0.).looking_at(Vec3::new(10., 7., -20.), Vec3::Y);
        let pixels = PixelScale::new(&camera, Mat4::IDENTITY, 800.);
        let mut a = Geometry::default();
        let mut b = Geometry::default();
        append(&mut a, c, 0.1, &camera, pixels, &|_| 6.4);
        append(&mut b, c, 0.1, &camera, pixels, &|_| 6.4);
        assert!(!a.positions.is_empty());
        assert_eq!(a.positions, b.positions); // repeated/paused frames
        assert_eq!(a.colors, b.colors);
        assert!(a.positions.len() <= 8 * 6 + 4 * 12);
        let mut expired = Geometry::default();
        append(&mut expired, c, 0.5, &camera, pixels, &|_| 6.4);
        assert!(expired.positions.is_empty());
        assert!(
            super::super::cloud_copies(c, None, 1, 1., Default::default())
                .iter()
                .all(Option::is_none)
        );
        assert_eq!(counts(0.), (0, 0));
        assert_eq!(counts(1.), (8, 4));
        assert_eq!(counts(0.1).1, 0);
    }
}
