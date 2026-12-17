//! Small untextured motes from the native pool. No connected trails or cloud wakes.
use super::*;

const MOTES: usize = 32;

#[derive(Resource)]
pub struct Geometry {
    quad: Handle<Mesh>,
    clusters: Vec<Handle<Mesh>>,
    size: u16,
}

impl Geometry {
    pub(super) fn new(meshes: &mut Assets<Mesh>, quad: Handle<Mesh>) -> Self {
        Self {
            quad,
            clusters: (0..VARIANTS).map(|i| meshes.add(cluster(i, 100))).collect(),
            size: 100,
        }
    }

    pub(super) fn resize(&mut self, meshes: &mut Assets<Mesh>, size: u16) {
        if self.size != size {
            for (variant, mesh) in self.clusters.iter().enumerate() {
                *meshes.get_mut(mesh).unwrap() = cluster(variant, size);
            }
            self.size = size;
        }
    }

    pub(super) fn mesh(&self, slot: usize, classic: bool) -> Handle<Mesh> {
        if classic {
            self.clusters[slot % VARIANTS].clone()
        } else {
            self.quad.clone()
        }
    }
}

// Native records describe emission bursts. Each burst draws a fixed collection
// of separate square motes in one mesh, retaining bounded draw calls. Adjusting
// mote size leaves the burst's spread and its native trajectory unchanged.
fn cluster(variant: usize, size: u16) -> Mesh {
    use bevy::mesh::{Indices, PrimitiveTopology};
    let mut positions = Vec::with_capacity(MOTES * 4);
    let mut indices = Vec::with_capacity(MOTES * 6);
    for i in 0..MOTES {
        let radius = hash(i as i32, variant as i32, 181).sqrt() * 0.65;
        let angle = hash(i as i32, variant as i32, 283) * std::f32::consts::TAU;
        let center = Vec2::new(angle.cos(), angle.sin()) * radius;
        let half =
            (0.018 + hash(i as i32, variant as i32, 182) * 0.018) * classic_particle_scale(size);
        for corner in [
            Vec2::new(-1., -1.),
            Vec2::new(1., -1.),
            Vec2::ONE,
            Vec2::new(-1., 1.),
        ] {
            positions.push((center + corner * half).extend(0.).to_array());
        }
        let start = i as u32 * 4;
        indices.extend([start, start + 1, start + 2, start, start + 2, start + 3]);
    }
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0., 0., 1.]; MOTES * 4])
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, vec![[0., 0.]; MOTES * 4])
    .with_inserted_indices(Indices::U32(indices))
}

pub(super) fn supports(kind: u8) -> bool {
    matches!(kind, 0 | 1 | 3 | 5..=8)
}

pub(super) fn copies(
    c: &Cloud,
    tick: u64,
    alpha: f32,
    tuning: Tuning,
) -> [Option<(usize, Appearance)>; 2] {
    let p = &c.particle;
    let elapsed = (tick.saturating_sub(c.observed) as f32 + alpha - 1.) * 0.01;
    if !supports(p.kind)
        || !tuning.enabled
        || tuning.amount <= 0.
        || elapsed >= p.remaining as f32 * 0.01
    {
        return [None; 2];
    }
    let pos = Vec3::from_array(p.position.map(|v| v as f32))
        + Vec3::from_array(p.velocity.map(|v| v as f32)) * elapsed;
    let center = Vec3::new(pos.x, pos.y, -pos.z);
    let size = 1.8;
    let rgb = match p.kind {
        0 | 3 => [0.8, 0.83, 0.86],
        1 => [0.79, 0.91, 1.],
        7 => [1., 1., 1.],
        8 => [0.82, 0.73, 0.64],
        _ => [0.84, 0.76, 0.63],
    };
    // Fade only the native lifetime's final ten ticks. Size and placement remain
    // stable while paused, and old source slots cannot leave analytic clouds.
    let fade = ((p.remaining as f32 - elapsed * 100.) / 10.).clamp(0., 1.);
    std::array::from_fn(|copy| {
        let fraction = (tuning.amount - copy as f32).clamp(0., 1.);
        if fraction <= 0. || hash(p.slot as i32, copy as i32, 391) >= fraction {
            return None;
        }
        let offset = if copy == 0 {
            Vec3::ZERO
        } else {
            Vec3::new(
                hash(p.slot as i32, 0, 719) - 0.5,
                hash(p.slot as i32, 2, 719) * 0.5,
                hash(p.slot as i32, 1, 719) - 0.5,
            ) * 0.65
        };
        Some((
            p.slot as usize * 2 + copy,
            (
                center + offset,
                size,
                Color::srgba(
                    rgb[0],
                    rgb[1],
                    rgb[2],
                    fade * (0.55 + tuning.amount * 0.1).min(0.95),
                ),
                0.,
            ),
        ))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classic_motes_expire_with_native_life_without_cloud_growth() {
        for kind in [0, 1, 3, 5, 6, 7, 8] {
            let mut history = CloudHistory::default();
            let mut p = super::super::tests::particle(85);
            p.kind = kind;
            history.observe(0, 1, &[p]);
            let c = history.slots[0].as_ref().unwrap();
            let a = copies(c, 20, 1., Tuning::default())[0].unwrap().1;
            assert_eq!(a, copies(c, 20, 1., Tuning::default())[0].unwrap().1);
            assert_eq!(a.1, copies(c, 40, 1., Tuning::default())[0].unwrap().1.1);
            assert!(
                copies(c, 86, 1., Tuning::default())
                    .iter()
                    .all(Option::is_none)
            );
            assert!(
                copies(
                    c,
                    20,
                    1.,
                    Tuning {
                        amount: 0.,
                        ..default()
                    }
                )
                .iter()
                .all(Option::is_none)
            );
        }
        for kind in [2, 4] {
            assert!(!supports(kind));
        }
    }
}
