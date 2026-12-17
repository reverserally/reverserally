//! Load-time diffuse illumination of scenery vertices from all cached sources.
//! Spatial bins bound source lookup to nearby pools; no per-frame light loops.
use super::{
    Scene,
    ground_lighting::{Pool, gr2_pools},
    stand_lighting::side_rail,
    window_lighting::{Window, windows},
};
use bevy::{mesh::VertexAttributeValues, prelude::*};
use std::collections::BTreeMap;

const CELL: f32 = 16.;

enum Source {
    Stand(Pool),
    Window(Window),
    Fixture(super::fixtures::LightFixture),
}
impl Source {
    fn bounds(&self) -> (Vec2, Vec2) {
        match self {
            Self::Stand(p) => p.bounds(),
            Self::Window(w) => w.bounds(),
            Self::Fixture(f) => f.bounds(),
        }
    }
    fn sample(&self, point: Vec3, normal: Vec3, two_sided: bool) -> (usize, f32) {
        if let Self::Fixture(f) = self {
            return (f.channel, f.irradiance(point, normal, two_sided));
        }
        let (position, channel, footprint, attenuation) = match self {
            Self::Stand(p) => (p.source, 0, p.footprint(point.xz()), 1800.),
            Self::Window(w) => {
                // Evaluate the same outward footprint, with symmetric vertical
                // falloff for objects above as well as below the window.
                let height = w.center.y - (w.center.y - point.y).abs().max(0.001);
                (w.center, w.channel, w.weight(point.xz(), height), 49.)
            }
            Self::Fixture(_) => unreachable!(),
        };
        let delta = position - point;
        let incidence = normal.dot(delta.normalize_or_zero());
        let diffuse = if two_sided {
            incidence.abs()
        } else {
            incidence.max(0.)
        };
        (
            channel,
            footprint * diffuse / (1. + delta.length_squared() / attenuation),
        )
    }
}

pub struct Field {
    sources: Vec<Source>,
    bins: BTreeMap<(i32, i32), Vec<usize>>,
}
fn cell(p: Vec2) -> (i32, i32) {
    let p = (p / CELL).floor();
    (p.x as i32, p.y as i32)
}
impl Field {
    pub fn new(scene: Scene<'_>) -> Self {
        let rails: Vec<_> = scene.primitives.iter().filter_map(side_rail).collect();
        let sources: Vec<_> = rails
            .as_chunks::<2>()
            .0
            .iter()
            .map(Pool::from_rails)
            .chain(gr2_pools(scene))
            .map(Source::Stand)
            .chain(windows(scene).into_iter().map(Source::Window))
            .chain(
                super::fixtures::build(scene.primitives)
                    .lights
                    .into_iter()
                    .map(Source::Fixture),
            )
            .collect();
        let mut bins = BTreeMap::<_, Vec<_>>::new();
        for (i, source) in sources.iter().enumerate() {
            let (lo, hi) = source.bounds();
            let (lo, hi) = (cell(lo), cell(hi));
            for z in lo.1..=hi.1 {
                for x in lo.0..=hi.0 {
                    bins.entry((x, z)).or_default().push(i);
                }
            }
        }
        Self { sources, bins }
    }

    /// Source coordinates, with outward unit normals; open sheets receive both sides.
    pub fn irradiance(&self, point: Vec3, normal: Vec3, two_sided: bool) -> Vec4 {
        let mut result = Vec4::ZERO;
        if let Some(indices) = self.bins.get(&cell(point.xz())) {
            for &index in indices {
                let (channel, weight) = self.sources[index].sample(point, normal, two_sided);
                let weight = weight.clamp(0., 1.);
                result[channel] = if channel == 0 || channel == 3 {
                    1. - (1. - result[channel]) * (1. - weight)
                } else {
                    result[channel].max(weight)
                };
            }
        }
        result
    }

    /// Bake an unlit mesh: UV.x starts with the stand's own fill. Pack it with
    /// white fill in UV.x, streetlamps in UV.y and window tints in UV_B.
    /// Repeated preview bakes must start from the original stand UVs.
    pub fn bake_mesh(&self, mesh: &mut Mesh, pose: Transform, two_sided: bool) -> bool {
        let Some(VertexAttributeValues::Float32x3(points)) =
            mesh.attribute(Mesh::ATTRIBUTE_POSITION)
        else {
            return false;
        };
        let Some(VertexAttributeValues::Float32x3(normals)) =
            mesh.attribute(Mesh::ATTRIBUTE_NORMAL)
        else {
            return false;
        };
        let reflect = |v: Vec3| Vec3::new(v.x, v.y, -v.z);
        let values: Vec<_> = points
            .iter()
            .zip(normals)
            .map(|(&p, &n)| {
                self.irradiance(
                    reflect(pose.transform_point(p.into())),
                    reflect(pose.rotation * Vec3::from(n)),
                    two_sided,
                )
            })
            .collect();
        let enabled = values.iter().any(|v| v.max_element() > 0.);
        // Unaffected race batches keep their existing vertex layout/material.
        // A previously lit preview mesh still needs its old channels cleared.
        if !enabled && !mesh.contains_attribute(Mesh::ATTRIBUTE_UV_0) {
            return false;
        }
        let mut uv = match mesh.attribute(Mesh::ATTRIBUTE_UV_0) {
            Some(VertexAttributeValues::Float32x2(uv)) => uv.clone(),
            _ => vec![[0.; 2]; values.len()],
        };
        for (uv, value) in uv.iter_mut().zip(&values) {
            *uv = [uv[0] * (2600. / 3600.) + value.x, value.w];
        }
        mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uv);
        mesh.insert_attribute(
            Mesh::ATTRIBUTE_UV_1,
            values.iter().map(|v| [v.y, v.z]).collect::<Vec<_>>(),
        );
        enabled
    }
}
