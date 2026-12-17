//! Load-time stand, window, streetlamp and bridge fill in one terrain texture.
//! No lights, overlay geometry, simulation data or per-frame texture uploads.
use super::stand_lighting::side_rail;
use bevy::{
    asset::RenderAssetUsages,
    image::ImageSampler,
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};

const SIDE: usize = 512;
const REACH: f32 = 44.;

pub(super) struct Pool {
    front: Vec2,
    forward: Vec2,
    half_width: f32,
    pub(super) source: Vec3,
}

pub fn smooth(low: f32, high: f32, value: f32) -> f32 {
    let t = ((value - low) / (high - low)).clamp(0., 1.);
    t * t * (3. - 2. * t)
}

impl Pool {
    pub(super) fn from_rails(rails: &[[Vec3; 4]; 2]) -> Self {
        // Work in source X/Z throughout; terrain UV uses the same unreflected axes.
        let center = (rails[0][0] + rails[1][0]) * 0.5;
        let along = rails[0][3];
        Self {
            front: (center + along).xz(),
            forward: along.xz().normalize_or_zero(),
            half_width: rails[0][0].xz().distance(rails[1][0].xz()) * 0.5,
            source: center + Vec3::Y * 7.,
        }
    }

    pub(super) fn bounds(&self) -> (Vec2, Vec2) {
        let side = Vec2::new(-self.forward.y, self.forward.x);
        let width = self.half_width * 1.75 + REACH * 0.28;
        let corners = [-4., REACH].into_iter().flat_map(|distance| {
            [-width, width].map(|offset| self.front + self.forward * distance + side * offset)
        });
        corners.fold(
            (Vec2::splat(f32::INFINITY), Vec2::splat(f32::NEG_INFINITY)),
            |(lo, hi), point| (lo.min(point), hi.max(point)),
        )
    }

    pub(super) fn footprint(&self, point: Vec2) -> f32 {
        let delta = point - self.front;
        let distance = delta.dot(self.forward);
        let lateral = delta.perp_dot(self.forward).abs();
        // A broad feather around the bright centre blends neighbouring stands
        // and lets the outer pool disappear gradually into unlit terrain.
        let width = self.half_width * 1.75 + distance.max(0.) * 0.28;
        smooth(-4., 4., distance)
            * (1. - smooth(10., REACH, distance))
            * (1. - smooth(width * 0.35, width, lateral))
    }

    fn weight(&self, point: Vec2, height: f32) -> f32 {
        let footprint = self.footprint(point);
        if footprint == 0. {
            return 0.;
        }
        let rise = (self.source.y - height).max(0.);
        let square_distance = self.source.xz().distance_squared(point) + rise * rise;
        // A soft projected diffuse field, with height and distance attenuation.
        // Static/dynamic occlusion is deliberately outside this approximation.
        footprint * rise / square_distance.max(0.01).sqrt() / (1. + square_distance / 1800.)
    }
}

/// GR2 stands face local -X, unlike GR1's placement-axis-facing stands.
/// Their ascending concrete rows identify each front edge without relying on
/// paint colours, a world-axis assumption, or a separate light per stair.
pub(super) fn gr2_pools(scenery: super::Scene<'_>) -> Vec<Pool> {
    let mut pools = Vec::new();
    let mut previous: Option<(u8, Vec3, Vec3, Vec3)> = None;
    for primitive in scenery.primitives {
        if !matches!(primitive.kind, 205 | 211) {
            previous = None;
            continue;
        }
        if primitive.color != 0x018b8d87 || !matches!(primitive.shape, super::Shape::Box) {
            continue;
        }
        let [center, across, up, along] = primitive.points[..] else {
            continue;
        };
        let [center, across, up, along] = [center, across, up, along].map(Vec3::from);
        let top = center + up;
        let rising = previous.is_some_and(|(kind, last_top, last_across, last_along)| {
            let rise = top - last_top - across * 2.;
            kind == primitive.kind
                && across.abs_diff_eq(last_across, 0.001)
                && along.abs_diff_eq(last_along, 0.001)
                && rise.dot(up) > 0.
                && rise.cross(up.normalize_or_zero()).length() < 0.001
        });
        if !rising {
            pools.push(Pool {
                front: (top - across).xz(),
                forward: -across.xz().normalize_or_zero(),
                half_width: along.xz().length(),
                source: top + Vec3::Y * 7.,
            });
        }
        previous = Some((primitive.kind, top, across, along));
    }
    pools
}

/// Bake the same field for a track or an origin-centred gallery floor.
pub fn bake(
    scenery: Option<super::Scene<'_>>,
    origin: Vec2,
    size: f32,
    water_level: f32,
    height: impl Fn(Vec2) -> f32,
) -> (Image, bool) {
    let rails: Vec<_> = scenery
        .into_iter()
        .flat_map(|asset| asset.primitives.iter())
        .filter_map(side_rail)
        .collect();
    let pools: Vec<_> = rails
        .as_chunks::<2>()
        .0
        .iter()
        .map(Pool::from_rails)
        .chain(scenery.into_iter().flat_map(gr2_pools))
        .collect();
    let windows = scenery
        .map(super::window_lighting::windows)
        .unwrap_or_default();
    let fixtures = scenery
        .map(|s| super::fixtures::build(s.primitives).lights)
        .unwrap_or_default();
    let (side, data) = if pools.is_empty() && windows.is_empty() && fixtures.is_empty() {
        (1, vec![0; 4])
    } else {
        let scale = SIDE as f32 / size;
        // RGB stores neutral fill and warm/cool windows; alpha stores warm
        // streetlamp pools. All fixtures share one sample and dusk/dawn fade.
        let mut field = vec![Vec4::ZERO; SIDE * SIDE];
        let sources = pools
            .iter()
            .map(|p| (p.bounds(), 0, p as &dyn Field))
            .chain(
                windows
                    .iter()
                    .map(|w| (w.bounds(), w.channel, w as &dyn Field)),
            )
            .chain(
                fixtures
                    .iter()
                    .map(|f| (f.bounds(), f.channel, f as &dyn Field)),
            );
        for ((lo, hi), channel, source) in sources {
            let lo = lo - origin;
            let hi = hi - origin;
            if hi.x < 0. || hi.y < 0. || lo.x > size || lo.y > size {
                continue;
            }
            let lo = (lo * scale)
                .floor()
                .clamp(Vec2::ZERO, Vec2::splat((SIDE - 1) as f32));
            let hi = (hi * scale)
                .ceil()
                .clamp(Vec2::ZERO, Vec2::splat((SIDE - 1) as f32));
            for z in lo.y as usize..=hi.y as usize {
                for x in lo.x as usize..=hi.x as usize {
                    let point = origin + Vec2::new(x as f32 + 0.5, z as f32 + 0.5) / scale;
                    let height = height(point);
                    // The field only lights dry terrain; water has its own material.
                    if height < water_level {
                        continue;
                    }
                    let weight = source.weight(point, height).clamp(0., 1.);
                    let cell = &mut field[z * SIDE + x][channel];
                    // Soft union joins adjacent pools without seams or unbounded
                    // brightness when many stands overlap. Work ends at load time.
                    *cell = if channel == 0 || channel == 3 {
                        1. - (1. - *cell) * (1. - weight)
                    } else {
                        // Extra storeys and duplicate/adjacent buildings cannot
                        // amplify a restrained window pool into a floodlight.
                        cell.max(weight)
                    };
                }
            }
        }
        (
            SIDE as u32,
            field
                .into_iter()
                .flat_map(|v| {
                    [
                        (v.x * 255.).round() as u8,
                        (v.y * 255.).round() as u8,
                        (v.z * 255.).round() as u8,
                        (v.w * 255.).round() as u8,
                    ]
                })
                .collect(),
        )
    };
    let enabled = data
        .as_chunks::<4>()
        .0
        .iter()
        .any(|v| v.iter().any(|c| *c != 0));
    let mut image = Image::new(
        Extent3d {
            width: side,
            height: side,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8Unorm,
        RenderAssetUsages::default(),
    );
    image.sampler = ImageSampler::linear();
    (image, enabled)
}

trait Field {
    fn weight(&self, point: Vec2, height: f32) -> f32;
}
impl Field for Pool {
    fn weight(&self, point: Vec2, height: f32) -> f32 {
        self.weight(point, height)
    }
}
impl Field for super::window_lighting::Window {
    fn weight(&self, point: Vec2, height: f32) -> f32 {
        self.weight(point, height)
    }
}
impl Field for super::fixtures::LightFixture {
    fn weight(&self, point: Vec2, height: f32) -> f32 {
        self.irradiance(Vec3::new(point.x, height, point.y), Vec3::Y, false)
    }
}
