//! Visual-only cloth motion, shared by races and the object gallery.
use super::{Primitive, Shape, build_mesh};
use bevy::{camera::primitives::Aabb, mesh::VertexAttributeValues, prelude::*};

const AMPLITUDE: f32 = 0.22;
const PERIOD: f64 = 2.8;

struct Vertex {
    rest: Vec3,
    across: Vec3,
    distance: f32,
    phase: f32,
}

#[derive(Component)]
pub struct FlagCloth(Vec<Vertex>);

fn reflect(p: Vec3) -> Vec3 {
    Vec3::new(p.x, p.y, -p.z)
}

impl FlagCloth {
    fn new<'a>(primitives: impl Iterator<Item = &'a Primitive>) -> Self {
        let mut vertices = Vec::new();
        let mut pole = Vec3::ZERO;
        let mut across = Vec3::X;
        let mut along = Vec3::Z;
        for p in primitives {
            if matches!(p.shape, Shape::Box) {
                // The tall pole precedes its base and cloth in the native recipe.
                if Vec3::from(p.points[2]).length() > 5. {
                    pole = Vec3::from(p.points[0]);
                    across = Vec3::from(p.points[1]).normalize();
                    along = Vec3::from(p.points[3]).normalize();
                }
                continue;
            }
            // Same reflected winding and vertex order as build_mesh.
            for i in [0, 2, 1] {
                let point = Vec3::from(p.points[i]);
                vertices.push(Vertex {
                    rest: reflect(point),
                    across: reflect(across),
                    // Cloth runs from local Z=-0.08 (hoist) to -3.78 (fly).
                    distance: ((-(point - pole).dot(along) - 0.08) / 3.70).clamp(0., 1.),
                    phase: (pole.x * 0.37 + pole.z * 0.23).rem_euclid(std::f32::consts::TAU),
                });
            }
        }
        Self(vertices)
    }

    fn deform(&self, mesh: &mut Mesh, time: f64) {
        let phase = (time.rem_euclid(PERIOD) / PERIOD) as f32 * std::f32::consts::TAU;
        let Some(VertexAttributeValues::Float32x3(positions)) =
            mesh.attribute_mut(Mesh::ATTRIBUTE_POSITION)
        else {
            return;
        };
        for (p, vertex) in positions.iter_mut().zip(&self.0) {
            let angle = vertex.distance * std::f32::consts::TAU * 1.25 - phase + vertex.phase;
            let wave =
                AMPLITUDE * vertex.distance * (angle.sin() + 0.25 * (2. * angle).sin()) / 1.25;
            *p = (vertex.rest + vertex.across * wave).to_array();
        }
        // Recompute lighting normals from the waved surface, including shadows.
        mesh.compute_flat_normals();
    }
}

/// Cloth mesh at rest with its conservative bounds, built off the main thread.
pub(super) fn prepare<'a>(
    primitives: impl Iterator<Item = &'a Primitive> + Clone,
    palette: &[[u8; 3]],
) -> (Mesh, FlagCloth, Aabb) {
    let cloth = FlagCloth::new(primitives.clone());
    let mut mesh = build_mesh(
        primitives.filter(|p| matches!(p.shape, Shape::Triangle)),
        palette,
    );
    // Keep a conservative bound throughout the wave, even for a flat rest mesh.
    let mut low = Vec3::splat(f32::INFINITY);
    let mut high = Vec3::splat(f32::NEG_INFINITY);
    for vertex in &cloth.0 {
        low = low.min(vertex.rest - Vec3::splat(AMPLITUDE));
        high = high.max(vertex.rest + Vec3::splat(AMPLITUDE));
    }
    cloth.deform(&mut mesh, 0.);
    (mesh, cloth, Aabb::from_min_max(low, high))
}

/// The caller inserts the open scenery paint material.
pub(super) fn spawn(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    (mesh, cloth, bounds): (Mesh, FlagCloth, Aabb),
) -> Entity {
    commands
        .spawn((
            crate::track::PaletteGeometry,
            Mesh3d(meshes.add(mesh)),
            bounds,
            cloth,
        ))
        .id()
}

pub fn animate(
    time: Res<Time<Real>>,
    mut meshes: ResMut<Assets<Mesh>>,
    flags: Query<(&Mesh3d, &FlagCloth)>,
) {
    for (handle, cloth) in &flags {
        if let Some(mut mesh) = meshes.get_mut(&handle.0) {
            cloth.deform(&mut mesh, time.elapsed_secs_f64());
        }
    }
}
