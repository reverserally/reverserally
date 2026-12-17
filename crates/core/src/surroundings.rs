//! Optional land beyond the track square: terrain continued from the boundary
//! heights, a tiling patch of the track's dominant natural material, copies of
//! the track's own vegetation and standing water where the edge is wet.
//! Presentation only: physics, contacts, the boundary wall, shadow-map bounds
//! and world RNG never see it. Visual randomness is hashed from positions.
use anyhow::{Result, ensure};
use bevy::{
    asset::RenderAssetUsages,
    camera::visibility::NoFrustumCulling,
    image::{ImageAddressMode, ImageSampler, ImageSamplerDescriptor},
    light::NotShadowCaster,
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};
use reverserally_engine::{
    scenery_native::{self, Object, Primitive},
    terrain_data::{MAX_SURFACE_CELLS, height_sample, height_scale, height_side, surface_side},
};
use reverserally_visual::track_camera::TrackCameraFrame as _;
use std::collections::BTreeMap;

/// Texels per side of the tiling material patch, at the track's texel size.
const PATCH: usize = 256;
/// Bound on outside foliage triangles; boxes count as twelve.
const TREE_TRIANGLES: usize = 120_000;
/// Boundary smoothing grows with distance so edge features widen and soften.
const SMOOTHING: f32 = 0.35;
/// Geometric spacing of the terrain rings beyond the boundary samples.
const RING_GROWTH: f32 = 1.15;
/// Height error allowed when the mesh drops a ring vertex between two kept ones.
const RING_TOLERANCE: f32 = 0.05;
/// Noise stream of the forest mask.
const FOREST_SALT: u32 = 3;
/// Forest contour grid spacing across the visible band.
const FOREST_CELL: f32 = 4.;
/// Width in world units and texels of the tiling tree wall texture.
const SIDE_TILE: f32 = 64.;
const SIDE_TEXELS: [usize; 2] = [512, 128];
/// Tree wall height over canopy height: crowns break the canopy's edge.
const SIDE_RISE: f32 = 1.3;
/// Crown view markers: clear above the wall, dark wood between crowns.
const CLEAR: u32 = u32::MAX;
const WOOD: u32 = u32::MAX - 1;
/// Texels per side and per world unit of the tiling canopy texture.
const CANOPY_SIDE: usize = 512;
const CANOPY_TEXELS: f32 = 4.;
/// Crown area of the track's vegetation over its square at which the outside
/// turns from copses into forest, and the largest forest share of the land.
const FOREST_COVER: [f32; 2] = [0.2, 0.7];
const FOREST_SHARE: f32 = 0.75;
/// Bound on real trees lining forest edges, and how far from the track they
/// reach; beyond, the canopy's tree wall alone forms the edge.
const EDGE_TRIANGLES: usize = 480_000;
const EDGE_REACH: f32 = 220.;
/// Share of direct light reaching outside trees without shadow maps.
const VEGETATION_SUN: f32 = 0.6;
/// Relief on the camera side stays below this fraction of the sight line
/// from the camera to the track edge.
const SIGHT_CLEARANCE: f32 = 0.6;
/// Ground continues at least this far, so ordinary views never reach its edge.
const MIN_EXTENT: f32 = 2000.;
const MAX_LAKES: usize = 4;
/// Lakes reshape terrain within this many shore radii of their centre.
const LAKE_REACH: f32 = 2.4;
/// Water depth texture covering the shore region around the track.
const WATER_SIDE: usize = 512;
/// Contact shadow field beneath outside vegetation, like Simple track shadows.
const SHADE_SIDE: usize = 1024;
const SHADE_DARKNESS: f32 = 0.48;
/// Seeds the GR1 material pattern and the position hashes; never world RNG.
const SEED: u32 = 0x5eed_0b0e;
/// Representative authored land ID per surface family (grass, dirt, gravel,
/// sand, snow); see `ground_surface::family`.
const FAMILY_LAND: [u8; 6] = [2, 2, 4, 3, 6, 7];
const FAMILY_NAMES: [&str; 6] = ["grass", "grass", "dirt", "gravel", "sand", "snow"];

/// Points a race or preview camera views the track from, in render axes.
#[derive(Clone, Copy, Debug)]
pub enum View {
    Eye(Vec3),
    Direction(Vec3),
}

/// Worker-prepared, palette-independent data. Spawning builds materials from
/// the current palette, so live palette replacement rebuilds it unchanged.
pub struct Prepared {
    grid: Grid,
    patch: Vec<u8>,
    trees: Vec<crate::scenery::Asset>,
    shade: Option<Shade>,
    canopy: Option<Canopy>,
    water: Option<Water>,
    pub report: serde_json::Value,
}

impl Prepared {
    pub fn apply_palette(&mut self, colors: &[[u8; 3]]) {
        for chunk in &mut self.trees {
            chunk.apply_palette(colors);
        }
    }
}

/// R8 darkness over a square starting at `origin` on both track axes.
struct Shade {
    data: Vec<u8>,
    origin: f32,
    extent: f32,
}

/// Forest canopy geometry and the views of the track's own trees that
/// texture it.
struct Canopy {
    /// Crown layer at tree height over forested land.
    roof: Sheet,
    /// Upright wall of trees along the forest outline.
    wall: Sheet,
    /// Tiling top and side views, resolved with the palette when spawned.
    crowns: Vec<Crown>,
    sides: Vec<Crown>,
}

/// One texel of a crown view: the top-most face's colour code, or `CLEAR` or
/// `WOOD`, its baked shade in percent, its species kind, and the ramp entry,
/// counted from the darkest, that Classic foliage speckles it with.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Crown {
    code: u32,
    shade: u8,
    kind: u8,
    entry: u8,
}

impl Crown {
    const fn floor(code: u32) -> Self {
        Self {
            code,
            shade: 0,
            kind: 0,
            entry: 0,
        }
    }
}

/// GR1's speckle choice (`speckle.wgsl`) for texel `i` of a crown view
/// `width` wide, on a face whose normal makes sine `s` with the view's
/// direction: entry 2 - floor(1.5 * (s + r)) from the darkest, with r random
/// per texel. Each texel is one speckle cell of the tiling texture.
fn speckle_entry(s: f32, i: usize, width: usize, salt: u32) -> u8 {
    let r = hash((i % width) as i32, (i / width) as i32, salt);
    match (1.5 * (s + r)).floor() {
        k if k < 0.5 => 2,
        k if k < 1.5 => 1,
        _ => 0,
    }
}

struct Water {
    /// Flat surfaces with their water levels: the track's own level first.
    surfaces: Vec<(f32, Vec<[f32; 4]>)>,
    heights: Vec<u8>,
    origin: Vec2,
    extent: f32,
}

/// The authored and follow camera directions, used to keep trees from hiding
/// the track's own edge.
pub fn views(asset: &crate::track::Asset, follow: Option<(f32, f32)>) -> Vec<View> {
    let (transform, projection) = asset.camera().frame(16. / 9., 1.);
    let mut views = vec![match projection {
        Projection::Perspective(_) => View::Eye(transform.translation),
        _ => View::Direction(*transform.forward()),
    }];
    if let Some((tilt, rotation)) = follow {
        let angle = tilt.to_radians();
        let forward = Quat::from_rotation_y(rotation.to_radians()) * Vec3::NEG_Z;
        views.push(View::Direction(
            (forward * angle.cos() - Vec3::Y * angle.sin()).normalize(),
        ));
    }
    views
}

fn smoothstep(low: f32, high: f32, x: f32) -> f32 {
    let t = ((x - low) / (high - low)).clamp(0., 1.);
    t * t * (3. - 2. * t)
}

fn hash(x: i32, z: i32, salt: u32) -> f32 {
    let mut v = (x as u32).wrapping_mul(0x8da6_b343)
        ^ (z as u32).wrapping_mul(0xd816_3841)
        ^ salt.wrapping_add(SEED).wrapping_mul(0xcb1a_b31f);
    v ^= v >> 16;
    v = v.wrapping_mul(0x7feb_352d);
    v ^= v >> 15;
    v = v.wrapping_mul(0x846c_a68b);
    v ^= v >> 16;
    (v >> 8) as f32 / 16_777_216.
}

fn noise(x: f32, z: f32, salt: u32) -> f32 {
    let (ix, iz) = (x.floor(), z.floor());
    let (fx, fz) = (x - ix, z - iz);
    let (u, v) = (fx * fx * (3. - 2. * fx), fz * fz * (3. - 2. * fz));
    let h = |dx: i32, dz: i32| hash(ix as i32 + dx, iz as i32 + dz, salt);
    let near = h(0, 0) + (h(1, 0) - h(0, 0)) * u;
    let far = h(0, 1) + (h(1, 1) - h(0, 1)) * u;
    near + (far - near) * v
}

fn fbm(x: f32, z: f32, salt: u32) -> f32 {
    noise(x, z, salt) * 0.65 + noise(x * 2.1 + 5.3, z * 2.1 - 1.7, salt + 1) * 0.35
}

/// Piecewise-linear values around the perimeter, with exact window means.
struct Periodic {
    values: Vec<f32>,
    integral: Vec<f32>,
}

impl Periodic {
    fn new(values: Vec<f32>) -> Self {
        let mut integral = vec![0.; values.len() + 1];
        for j in 0..values.len() {
            integral[j + 1] = integral[j] + 0.5 * (values[j] + values[(j + 1) % values.len()]);
        }
        Self { values, integral }
    }

    fn integral_at(&self, t: f32) -> f32 {
        let m = self.values.len();
        let wraps = (t / m as f32).floor();
        let r = t - wraps * m as f32;
        let j = (r.floor() as usize).min(m - 1);
        let f = r - j as f32;
        let (a, b) = (self.values[j], self.values[(j + 1) % m]);
        wraps * self.integral[m] + self.integral[j] + f * (a + 0.5 * f * (b - a))
    }

    /// Mean over `t ± window` sample units; the interpolated value when narrow.
    fn mean(&self, t: f32, window: f32) -> f32 {
        if window < 0.01 {
            let m = self.values.len();
            let r = t.rem_euclid(m as f32);
            let j = (r.floor() as usize).min(m - 1);
            let f = r - j as f32;
            return self.values[j] + (self.values[(j + 1) % m] - self.values[j]) * f;
        }
        (self.integral_at(t + window) - self.integral_at(t - window)) / (2. * window)
    }
}

/// Boundary heights around the perimeter and the wide wet sections that
/// continue outward as rivers or open water.
struct Profile {
    size: f32,
    step: f32,
    edge: Periodic,
    channel: Periodic,
    bank: f32,
    base: f32,
    falloff: f32,
    /// Rolling hills that start gently near the edge.
    rolling: f32,
    /// Larger hills further out, a backdrop behind and beside the track.
    distant: f32,
    /// Feature sizes of the two hill layers; smooth tracks get broader hills.
    rolling_scale: f32,
    distant_scale: f32,
    /// Horizontal view direction in track axes and the tangent of its pitch.
    sights: Vec<(Vec2, f32)>,
}

impl Profile {
    fn new(asset: &crate::track::Asset, water: bool, views: &[View]) -> Self {
        let side = height_side(&asset.heights);
        let n = side - 1;
        let scale = height_scale(&asset.heights);
        let step = asset.world_size / n as f32;
        let at = |x: usize, z: usize| height_sample(&asset.heights, z * side + x) * scale;
        // Counter-clockwise in track axes: z=0, x=size, z=size, then x=0.
        let samples: Vec<f32> = (0..4 * n)
            .map(|j| match j / n {
                0 => at(j, 0),
                1 => at(n, j - n),
                2 => at(3 * n - j, n),
                _ => at(0, 4 * n - j),
            })
            .collect();
        // Wet runs narrower than about two car widths are puddles, not rivers.
        let m = samples.len();
        let wet: Vec<bool> = samples
            .iter()
            .map(|&h| water && h < asset.water_level - 0.05)
            .collect();
        let shortest = (4. / step).ceil() as usize;
        let mut channel = vec![0.; m];
        if let Some(dry) = wet.iter().position(|w| !w) {
            let mut j = 0;
            while j < m {
                let start = (dry + j) % m;
                if !wet[start] {
                    j += 1;
                    continue;
                }
                let run = (0..m - j).take_while(|&k| wet[(start + k) % m]).count();
                if run >= shortest {
                    for k in 0..run {
                        channel[(start + k) % m] = 1.;
                    }
                }
                j += run;
            }
        } else if water {
            channel.fill(1.);
        }
        let mut sorted = samples.clone();
        sorted.sort_by(f32::total_cmp);
        let base = sorted[sorted.len() / 2];
        let size = asset.world_size;
        let center = Vec3::new(size * 0.5, base, -size * 0.5);
        let sights = views
            .iter()
            .filter_map(|view| {
                let d = match *view {
                    View::Eye(eye) => center - eye,
                    View::Direction(d) => d,
                };
                let flat = Vec2::new(d.x, -d.z);
                (flat.length() > 1e-4 && d.y < 0.).then(|| (flat.normalize(), -d.y / flat.length()))
            })
            .collect();
        // Outside hills follow the track's own relief. The middle 90% ignores
        // isolated pits and spikes, such as a flat track's single dip.
        let heights: Vec<f32> = (0..side * side)
            .map(|i| height_sample(&asset.heights, i) * scale)
            .collect();
        let mut ordered = heights.clone();
        ordered.sort_by(f32::total_cmp);
        let at = |q: f32| ordered[((ordered.len() - 1) as f32 * q).round() as usize];
        let spread = at(0.95) - at(0.05);
        let slope = (0..side)
            .flat_map(|z| (0..side - 1).map(move |x| z * side + x))
            .map(|i| (heights[i + 1] - heights[i]).abs())
            .sum::<f32>()
            / (side * (side - 1)) as f32
            / step;
        let rough = smoothstep(0.02, 0.09, slope);
        Self {
            size,
            step,
            base,
            sights,
            edge: Periodic::new(samples),
            channel: Periodic::new(channel),
            bank: (2. / step).max(1.5),
            falloff: (size * 0.6).max(40.),
            rolling: (spread * 1.15).clamp(0.3, 12.),
            distant: (spread * 3.5).clamp(1., 40.),
            rolling_scale: size * (0.4 - 0.22 * rough),
            distant_scale: size * (1.2 - 0.4 * rough),
        }
    }

    /// Perimeter parameter in sample units and distance of an outside point.
    fn param(&self, x: f32, z: f32) -> (f32, f32) {
        let s = self.size;
        let (qx, qz) = (x.clamp(0., s), z.clamp(0., s));
        let n = (self.edge.values.len() / 4) as f32;
        let t = if z <= 0. && x < s {
            qx / self.step
        } else if x >= s && z < s {
            n + qz / self.step
        } else if z >= s && x > 0. {
            2. * n + (s - qx) / self.step
        } else {
            3. * n + (s - qz) / self.step
        };
        (t, (x - qx).hypot(z - qz))
    }

    /// Hills never rise above the boundary level, so they create no lakes;
    /// they grow from nothing at the edge so the boundary stays exact.
    fn relief(&self, x: f32, z: f32, d: f32) -> f32 {
        let near = self.rolling_scale;
        let rolling = smoothstep(0.25, 0.85, fbm(x / near, z / near, 7))
            * self.rolling
            * smoothstep(self.falloff * 0.02, self.falloff * 0.35, d);
        let far = self.distant_scale;
        let distant = smoothstep(0.35, 0.9, fbm(x / far, z / far, 11)).powi(2)
            * self.distant
            * smoothstep(self.falloff * 0.3, self.falloff * 1.5, d);
        rolling + distant
    }

    /// Relief between a camera and the track edge stays under its sight line.
    fn sight_limit(&self, x: f32, z: f32, d: f32) -> f32 {
        if d <= 0. {
            return 0.;
        }
        let (qx, qz) = (x.clamp(0., self.size), z.clamp(0., self.size));
        let outward = Vec2::new(x - qx, z - qz) / d;
        self.sights
            .iter()
            .filter_map(|&(direction, slope)| {
                let facing = -outward.dot(direction);
                (facing > 0.05).then(|| SIGHT_CLEARANCE * slope * d / facing.min(1.))
            })
            .fold(f32::INFINITY, f32::min)
    }

    /// Continue the boundary outward, softening with distance, then settle on
    /// the median boundary height with rolling and distant hills. Wide wet
    /// sections keep their cross-section, so rivers and coasts carry on
    /// instead of closing off.
    fn height(&self, x: f32, z: f32) -> f32 {
        self.height_with(x, z, 0.)
    }

    /// The height with `extra` dry relief, such as a forest canopy, which
    /// obeys the same sight-line limit as the hills.
    fn height_with(&self, x: f32, z: f32, extra: f32) -> f32 {
        let (t, d) = self.param(x, z);
        let dry = 1. - self.channel.mean(t, self.bank);
        let edge = self.edge.mean(t, SMOOTHING * d / self.step * dry);
        let settled = edge + (self.base - edge) * smoothstep(0., self.falloff, d) * dry;
        settled + ((self.relief(x, z, d) + extra) * dry).min(self.sight_limit(x, z, d))
    }

    /// One on dry land, falling to zero across continued rivers and coasts.
    fn dry(&self, x: f32, z: f32) -> f32 {
        1. - self.channel.mean(self.param(x, z).0, self.bank)
    }

    /// Boundary height nearest an outside point.
    fn edge_at(&self, x: f32, z: f32) -> f32 {
        self.edge.mean(self.param(x, z).0, 0.)
    }
}

/// A basin carved into the outside terrain with its own flat water level, set
/// just below the lowest point of its rim so the water cannot spill.
struct Lake {
    center: Vec2,
    radius: f32,
    level: f32,
    depth: f32,
    salt: u32,
}

impl Lake {
    /// Irregular shore radius in a direction, between 0.75 and 1.25 radii.
    fn shore(&self, direction: Vec2) -> f32 {
        let wobble = fbm(direction.x * 1.3 + 17., direction.y * 1.3 - 5., self.salt);
        self.radius * (0.75 + 0.5 * wobble)
    }

    /// Distance from the centre relative to the shore, and the shore radius.
    fn reach(&self, x: f32, z: f32) -> (f32, f32) {
        let offset = Vec2::new(x, z) - self.center;
        let r = offset.length();
        if r < 1e-4 {
            return (0., self.radius);
        }
        let shore = self.shore(offset / r);
        (r / shore, shore)
    }

    /// The basin floor, then a gentle bank rising out of it. Lakes sit on
    /// level ground, so the bank meets the terrain well before `LAKE_REACH`
    /// shore radii, where it always exceeds it and the carve ends.
    fn carve(&self, x: f32, z: f32) -> Option<f32> {
        let (rho, shore) = self.reach(x, z);
        if rho <= 1. {
            // A shelving margin around a deep middle.
            Some(self.level - 0.1 - self.depth * smoothstep(1., 0.5, rho))
        } else if rho < LAKE_REACH {
            let bank = 0.5 * (rho - 1.) * shore;
            Some(self.level + bank + 200. * smoothstep(1.9, LAKE_REACH, rho).powi(2))
        } else {
            None
        }
    }
}

/// Forest canopy standing in for the trees of a wooded track: a crown layer
/// at tree height behind a wall of trees, broken by clearings, with lakes in
/// the open.
struct Forest {
    /// Share of the land under canopy.
    share: f32,
    /// Noise level above which land is forest.
    threshold: f32,
    scale: f32,
    /// Canopy height above the ground.
    height: f32,
    /// Distance beyond the edge where the canopy starts rising, close behind
    /// the wall like the track's own woods.
    near: f32,
}

impl Forest {
    /// `share` of the outside land becomes forest; noise beyond the band
    /// sets the threshold.
    fn new(size: f32, share: f32, height: f32, near: f32) -> Self {
        let scale = size * 0.35;
        let mut levels: Vec<f32> = (0..64 * 64)
            .map(|i| {
                let (x, z) = ((i % 64) as f32, (i / 64) as f32);
                fbm(
                    (x / 63. * 5. - 2.) * size / scale,
                    (z / 63. * 5. - 2.) * size / scale,
                    FOREST_SALT,
                )
            })
            .collect();
        levels.sort_by(f32::total_cmp);
        let threshold = levels[((levels.len() - 1) as f32 * (1. - share)) as usize];
        Self {
            share,
            threshold,
            scale,
            height,
            near,
        }
    }
}

/// Outside terrain: the continued boundary with hills, any lakes and where
/// forest canopy stands.
struct Land {
    profile: Profile,
    lakes: Vec<Lake>,
    forest: Option<Forest>,
}

impl Land {
    fn height(&self, x: f32, z: f32) -> f32 {
        self.lakes
            .iter()
            .filter_map(|lake| lake.carve(x, z))
            .fold(self.profile.height(x, z), f32::min)
    }

    /// Forest cover from 0 in the open to 1 under a full canopy. The canopy
    /// keeps clear of the edge band, lakes and continued water.
    fn cover(&self, x: f32, z: f32) -> f32 {
        let Some(forest) = &self.forest else {
            return 0.;
        };
        let size = self.profile.size;
        let d = (x - x.clamp(0., size)).hypot(z - z.clamp(0., size));
        let near = smoothstep(forest.near, forest.near + 10., d);
        if near == 0. {
            return 0.;
        }
        // Crown-sized wiggles keep the outline from looking cut.
        let level = fbm(x / forest.scale, z / forest.scale, FOREST_SALT)
            + 0.05 * (noise(x / 6., z / 6., FOREST_SALT + 1) - 0.5);
        let open = smoothstep(forest.threshold - 0.03, forest.threshold + 0.03, level);
        if open == 0. {
            return 0.;
        }
        open * near * smoothstep(4., 16., self.shore_distance(x, z)) * self.profile.dry(x, z)
    }

    /// Whether a point lies within `margin` shore radii of a lake.
    fn in_lake(&self, x: f32, z: f32, margin: f32) -> bool {
        self.lakes.iter().any(|lake| lake.reach(x, z).0 <= margin)
    }

    /// Distance beyond the nearest shore; negative in the water.
    fn shore_distance(&self, x: f32, z: f32) -> f32 {
        self.lakes
            .iter()
            .map(|lake| {
                let (rho, shore) = lake.reach(x, z);
                (rho - 1.) * shore
            })
            .fold(f32::INFINITY, f32::min)
    }
}

/// Deserts get no lakes: a sand surface, or cacti among the track's plants.
fn arid(asset: &crate::track::Asset, family: usize) -> bool {
    let objects = asset.objects.get(asset.starts.len()..).unwrap_or_default();
    let plants = objects.iter().filter(|o| vegetation(o.kind, 0)).count();
    let cacti = objects.iter().filter(|o| o.kind == 163).count();
    family == 4 || cacti * 10 >= plants.max(1) && cacti > 0
}

/// Scatter a few lakes beyond the track, within the finely meshed band and
/// the outside water depth field, clear of the track, edge-crossing scenery,
/// existing water and each other.
fn place_lakes(
    asset: &crate::track::Asset,
    profile: &Profile,
    water: bool,
    family: usize,
    footprints: &[[f32; 4]],
) -> Vec<Lake> {
    let chance = match family {
        4 => return Vec::new(),
        1 => 0.22,
        5 => 0.2,
        _ => 0.14,
    };
    let size = asset.world_size;
    let cell = size * 0.4;
    let limit = size * 0.9;
    // Each track gets its own layout, stable across loads.
    let track = asset.heights.iter().fold(0x811c_9dc5_u32, |h, &b| {
        (h ^ u32::from(b)).wrapping_mul(0x0100_0193)
    });
    let hash = |x: i32, z: i32, salt: u32| hash(x, z, salt ^ track);
    let mut lakes: Vec<Lake> = Vec::new();
    let span = |v: f32| (v / cell).floor() as i32;
    for iz in span(-limit)..=span(size + limit) {
        for ix in span(-limit)..=span(size + limit) {
            if hash(ix, iz, 21) >= chance {
                continue;
            }
            // At least about five terrain cells across the radius keeps shores
            // round rather than blocky.
            let radius = size * (0.06 + 0.05 * hash(ix, iz, 24));
            // Shores reach 1.25 radii and the carve LAKE_REACH shore radii; the
            // water stays within the depth field and the finely meshed band.
            let zone = LAKE_REACH * 1.25 * radius;
            let salt = (hash(ix, iz, 25) * 16_777_216.) as u32;
            let depth = (radius * 0.15).clamp(2., 5.);
            // Try a grid of sites in the cell and keep the most level one,
            // usually a valley floor between hills.
            let best = (0..25)
                .filter_map(|k| {
                    let center = Vec2::new(
                        (ix as f32 + 0.15 + 0.175 * (k % 5) as f32) * cell,
                        (iz as f32 + 0.15 + 0.175 * (k / 5) as f32) * cell,
                    );
                    let d = (center.x - center.x.clamp(0., size))
                        .hypot(center.y - center.y.clamp(0., size));
                    if d < zone + size * 0.03
                        || d > limit - 1.7 * radius
                        || in_footprint(footprints, center.x, center.y, zone)
                        || lakes.iter().any(|l| {
                            l.center.distance(center)
                                < (l.radius + radius) * 1.25 * (LAKE_REACH + 1.2)
                        })
                    {
                        return None;
                    }
                    let lake = Lake {
                        center,
                        radius,
                        level: 0.,
                        depth,
                        salt,
                    };
                    // Sample the rim and the slope beyond it: a narrow low gap
                    // would let the water run out, and a slope looks unnatural.
                    let (low, high) = (0..48)
                        .flat_map(|k| {
                            let (sin, cos) = (k as f32 * std::f32::consts::TAU / 48.).sin_cos();
                            let direction = Vec2::new(cos, sin);
                            let shore = lake.shore(direction);
                            [1.15, 1.6].map(|r| center + direction * shore * r)
                        })
                        .map(|p| profile.height(p.x, p.y))
                        .fold((f32::INFINITY, f32::NEG_INFINITY), |(lo, hi), h| {
                            (lo.min(h), hi.max(h))
                        });
                    Some((high - low, low, lake))
                })
                .min_by(|a, b| a.0.total_cmp(&b.0));
            let Some((unevenness, low, mut lake)) = best else {
                continue;
            };
            if unevenness > radius * 0.3 {
                continue;
            }
            lake.level = low - 0.15;
            // Keep lakes separate from the track's own sea and rivers.
            if water && lake.level < asset.water_level + 0.3 {
                continue;
            }
            lakes.push(lake);
            if lakes.len() == MAX_LAKES {
                return lakes;
            }
        }
    }
    lakes
}

/// Tensor grid of terrain heights: boundary sample positions inside,
/// geometric rings outside. The rendered mesh keeps the boundary ring whole
/// and drops ring vertices that a straight line between their neighbours
/// already reproduces, up to roughly the ring gap, so distant rings do not
/// become slivers.
struct Grid {
    coords: Vec<f32>,
    first: usize,
    last: usize,
    heights: Vec<f32>,
    /// Per band between ring lines k and k+1, per side (low z, high z, low x,
    /// high x): rungs joining an inner line index to an outer one. Each pair of
    /// consecutive rungs bounds one triangle.
    strips: Vec<[Vec<(u32, u32)>; 4]>,
}

impl Grid {
    fn new(asset: &crate::track::Asset, land: &Land) -> Self {
        let profile = &land.profile;
        let side = height_side(&asset.heights);
        let n = side - 1;
        let size = asset.world_size;
        let extent = MIN_EXTENT.max(size * 8.);
        // Rings stay fine enough for the rolling hills across the visible
        // band, then grow toward the horizon.
        let fine = (size * 0.025).max(profile.step);
        let mut offsets = Vec::new();
        let (mut distance, mut gap) = (profile.step, profile.step);
        while distance < extent {
            offsets.push(distance);
            gap *= RING_GROWTH;
            if distance < size {
                gap = gap.min(fine);
            }
            distance += gap;
        }
        offsets.push(extent);
        // Match the track mesh's own vertex arithmetic so the seam is exact.
        let coords: Vec<f32> = offsets
            .iter()
            .rev()
            .map(|d| -d)
            .chain((0..=n).map(|i| i as f32 / n as f32 * size))
            .chain(offsets.iter().map(|d| size + d))
            .collect();
        let first = offsets.len();
        let last = first + n;
        let scale = height_scale(&asset.heights);
        let len = coords.len();
        let mut heights = vec![0.; len * len];
        for iz in 0..len {
            for ix in 0..len {
                heights[iz * len + ix] =
                    if (first..=last).contains(&ix) && (first..=last).contains(&iz) {
                        height_sample(&asset.heights, (iz - first) * side + ix - first) * scale
                    } else {
                        land.height(coords[ix], coords[iz])
                    };
            }
        }
        let mut grid = Self {
            coords,
            first,
            last,
            heights,
            strips: Vec::new(),
        };
        let lines: Vec<[Vec<usize>; 4]> = (0..=first)
            .map(|k| std::array::from_fn(|side| grid.line(k, side)))
            .collect();
        grid.strips = (0..first)
            .map(|k| {
                std::array::from_fn(|side| {
                    let inner = &lines[k][side];
                    let (lo, hi) = (inner[0], inner[inner.len() - 1]);
                    let outer: Vec<_> = lines[k + 1][side]
                        .iter()
                        .copied()
                        .filter(|t| (lo..=hi).contains(t))
                        .collect();
                    grid.zip(inner, &outer)
                })
            })
            .collect();
        grid
    }

    fn at(&self, ix: usize, iz: usize) -> f32 {
        self.heights[iz * self.coords.len() + ix]
    }

    /// Tensor indices of ring line `k`'s vertex `t` along `side`.
    fn node(&self, side: usize, k: usize, t: usize) -> (usize, usize) {
        match side {
            0 => (t, self.first - k),
            1 => (t, self.last + k),
            2 => (self.first - k, t),
            _ => (self.last + k, t),
        }
    }

    fn node_height(&self, side: usize, k: usize, t: usize) -> f32 {
        let (ix, iz) = self.node(side, k, t);
        self.at(ix, iz)
    }

    /// Kept vertices of one side of ring line `k`. Its ends and their
    /// neighbours stay, since the band corner cells meet the line there.
    fn line(&self, k: usize, side: usize) -> Vec<usize> {
        let (lo, hi) = (self.first - k, self.last + k);
        if k == 0 {
            return (lo..=hi).collect();
        }
        let coords = &self.coords;
        let reach = (coords[lo + 1] - coords[lo]) * 1.0001;
        let h = |t: usize| self.node_height(side, k, t);
        let straight = |a: usize, b: usize| {
            let (ha, hb) = (h(a), h(b));
            (a + 1..b).all(|c| {
                let f = (coords[c] - coords[a]) / (coords[b] - coords[a]);
                (h(c) - (ha + f * (hb - ha))).abs() <= RING_TOLERANCE
            })
        };
        let mut kept = vec![lo, lo + 1];
        let mut a = lo + 1;
        while a < hi - 1 {
            let mut b = a + 1;
            while b < hi - 1 && coords[b + 1] - coords[a] <= reach && straight(a, b + 1) {
                b += 1;
            }
            kept.push(b);
            a = b;
        }
        kept.push(hi);
        kept
    }

    /// Join two sorted index lines sharing their end positions with triangles.
    fn zip(&self, inner: &[usize], outer: &[usize]) -> Vec<(u32, u32)> {
        let (mut i, mut j) = (0, 0);
        let mut rungs = vec![(inner[0] as u32, outer[0] as u32)];
        while i + 1 < inner.len() || j + 1 < outer.len() {
            if j + 1 == outer.len()
                || i + 1 < inner.len() && self.coords[inner[i + 1]] <= self.coords[outer[j + 1]]
            {
                i += 1;
            } else {
                j += 1;
            }
            rungs.push((inner[i] as u32, outer[j] as u32));
        }
        rungs
    }

    fn cell(&self, v: f32) -> (usize, f32) {
        let i = self
            .coords
            .partition_point(|&c| c <= v)
            .saturating_sub(1)
            .min(self.coords.len() - 2);
        let t = ((v - self.coords[i]) / (self.coords[i + 1] - self.coords[i])).clamp(0., 1.);
        (i, t)
    }

    /// Height on a whole tensor cell split along 10-01, as the track interior
    /// and the band corner cells are rendered.
    fn cell_sample(&self, x: f32, z: f32) -> f32 {
        let (ix, a) = self.cell(x);
        let (iz, b) = self.cell(z);
        let (h00, h10) = (self.at(ix, iz), self.at(ix + 1, iz));
        let (h01, h11) = (self.at(ix, iz + 1), self.at(ix + 1, iz + 1));
        if a + b <= 1. {
            h00 + a * (h10 - h00) + b * (h01 - h00)
        } else {
            h11 + (1. - a) * (h01 - h11) + (1. - b) * (h10 - h11)
        }
    }

    /// Height on the rendered triangles.
    fn sample(&self, x: f32, z: f32) -> f32 {
        let (first, size) = (self.first, self.coords[self.last]);
        let extent = -self.coords[0];
        let (x, z) = (
            x.clamp(-extent, size + extent),
            z.clamp(-extent, size + extent),
        );
        let ox = (-x).max(x - size).max(0.);
        let oz = (-z).max(z - size).max(0.);
        let d = ox.max(oz);
        if d <= 0. {
            return self.cell_sample(x, z);
        }
        let k = (first - self.coords[..=first].partition_point(|&c| c < -d)).min(first - 1);
        let (inner, outer) = (-self.coords[first - k], -self.coords[first - k - 1]);
        let (side, t, r) = if ox <= inner {
            (usize::from(z > 0.), x, oz)
        } else if oz <= inner {
            (2 + usize::from(x > 0.), z, ox)
        } else {
            return self.cell_sample(x, z);
        };
        let s = ((r - inner) / (outer - inner)).clamp(0., 1.);
        let rungs = &self.strips[k][side];
        let c = |i: u32| self.coords[i as usize];
        let m = rungs
            .partition_point(|&(a, b)| c(a) + s * (c(b) - c(a)) <= t)
            .saturating_sub(1)
            .min(rungs.len() - 2);
        let ((a0, b0), (a1, b1)) = (rungs[m], rungs[m + 1]);
        let p0 = (c(a0), 0., self.node_height(side, k, a0 as usize));
        let p1 = (c(b0), 1., self.node_height(side, k + 1, b0 as usize));
        let p2 = if a1 != a0 {
            (c(a1), 0., self.node_height(side, k, a1 as usize))
        } else {
            (c(b1), 1., self.node_height(side, k + 1, b1 as usize))
        };
        let det = (p1.0 - p0.0) * (p2.1 - p0.1) - (p2.0 - p0.0) * (p1.1 - p0.1);
        let u = ((t - p0.0) * (p2.1 - p0.1) - (p2.0 - p0.0) * (s - p0.1)) / det;
        let v = ((p1.0 - p0.0) * (s - p0.1) - (t - p0.0) * (p1.1 - p0.1)) / det;
        p0.2 + u * (p1.2 - p0.2) + v * (p2.2 - p0.2)
    }

    fn inner_cell(&self, ix: usize, iz: usize) -> bool {
        (self.first..self.last).contains(&ix) && (self.first..self.last).contains(&iz)
    }

    fn mesh(&self, tile: f32) -> Mesh {
        let len = self.coords.len();
        let mut index = vec![u32::MAX; len * len];
        let mut positions = Vec::new();
        let mut uvs = Vec::new();
        let mut indices = Vec::new();
        let mut vertex = |(ix, iz): (usize, usize)| {
            let slot = &mut index[iz * len + ix];
            if *slot == u32::MAX {
                let (x, z) = (self.coords[ix], self.coords[iz]);
                *slot = positions.len() as u32;
                positions.push([x, self.at(ix, iz), -z]);
                uvs.push([x / tile, z / tile]);
            }
            (*slot, self.coords[ix], self.coords[iz])
        };
        let mut triangle = |nodes: [(usize, usize); 3]| {
            let [a, b, c] = nodes.map(&mut vertex);
            // Counter-clockwise in x/z faces up once z is negated.
            let area = (b.1 - a.1) * (c.2 - a.2) - (c.1 - a.1) * (b.2 - a.2);
            indices.extend_from_slice(&if area >= 0. {
                [a.0, b.0, c.0]
            } else {
                [a.0, c.0, b.0]
            });
        };
        for (k, strips) in self.strips.iter().enumerate() {
            for (side, rungs) in strips.iter().enumerate() {
                for pair in rungs.windows(2) {
                    let ((a0, b0), (a1, b1)) = (pair[0], pair[1]);
                    let third = if a1 != a0 {
                        self.node(side, k, a1 as usize)
                    } else {
                        self.node(side, k + 1, b1 as usize)
                    };
                    triangle([
                        self.node(side, k, a0 as usize),
                        self.node(side, k + 1, b0 as usize),
                        third,
                    ]);
                }
            }
            let (low, high) = (self.first - k - 1, self.last + k);
            for (ix, iz) in [(low, low), (high, low), (low, high), (high, high)] {
                triangle([(ix, iz), (ix + 1, iz), (ix, iz + 1)]);
                triangle([(ix + 1, iz), (ix + 1, iz + 1), (ix, iz + 1)]);
            }
        }
        let mut mesh = Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::default(),
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
        .with_inserted_indices(Indices::U32(indices));
        mesh.compute_smooth_normals();
        mesh
    }
}

fn has_water(asset: &crate::track::Asset) -> bool {
    let scale = height_scale(&asset.heights);
    (0..height_side(&asset.heights).pow(2))
        .any(|i| height_sample(&asset.heights, i) * scale < asset.water_level)
}

/// Dominant dry natural family near the boundary, then over the whole map.
/// Returns the family and the natural dry area in world units squared.
fn classify(asset: &crate::track::Asset, water: bool) -> (usize, f32) {
    let side = surface_side(asset.landmap.len());
    let band = side / 16;
    let stride = (side / 512).max(1);
    let cell = asset.world_size / side as f32;
    let mut edge = [0usize; 6];
    let mut whole = [0usize; 6];
    for z in (0..side).step_by(stride) {
        for x in (0..side).step_by(stride) {
            let family = crate::ground_surface::family(asset.landmap[z * side + x], false) as usize;
            if !(1..=5).contains(&family)
                || water
                    && asset.height((x as f32 + 0.5) * cell, (z as f32 + 0.5) * cell)
                        < asset.water_level
            {
                continue;
            }
            whole[family] += 1;
            if x < band || z < band || x >= side - band || z >= side - band {
                edge[family] += 1;
            }
        }
    }
    let best = |counts: &[usize; 6]| {
        (1..=5)
            .filter(|&f| counts[f] > 0)
            .max_by_key(|&f| (counts[f], std::cmp::Reverse(f)))
    };
    let family = best(&edge).or_else(|| best(&whole)).unwrap_or(1);
    let area = whole.iter().sum::<usize>() as f32 * (cell * stride as f32).powi(2);
    (family, area)
}

/// The material pattern the track would generate for this land, cropped from
/// the interior of a larger map so clamped generator edges never tile.
fn patch(asset: &crate::track::Asset, land: u8) -> Result<Vec<u8>> {
    if asset.landmap.len() == MAX_SURFACE_CELLS {
        return Ok(vec![
            reverserally_engine::physics::land::GR2_MATERIAL
                [usize::from(land)];
            PATCH * PATCH
        ]);
    }
    let (_, state) = reverserally_engine::physics::rng::RandomState::from_seed(SEED);
    let (cells, _) = reverserally_engine::physics::land::generate(&vec![land; 512 * 512], state)?;
    let offset = (512 - PATCH) / 2;
    Ok((0..PATCH)
        .flat_map(|z| {
            cells[(z + offset) * 512 + offset..][..PATCH]
                .iter()
                .copied()
        })
        .collect())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Species {
    kind: u8,
    style: u8,
}

fn stump(kind: u8, style: u8) -> bool {
    let spec = if kind >= 128 {
        reverserally_engine::gr2_objects::get(kind)
    } else if style != 0 {
        reverserally_engine::gr1_objects::source(kind)
            .and_then(reverserally_engine::gr2_objects::source)
    } else {
        None
    };
    spec.and_then(|s| s.styles.get(usize::from(style)))
        .is_some_and(|s| s.name == "Stump")
}

fn vegetation(kind: u8, style: u8) -> bool {
    (matches!(kind, 4 | 5 | 6 | 19 | 20 | 162 | 163)
        || reverserally_engine::gr2_objects::is_tree(kind))
        && !stump(kind, style)
}

/// Species for tracks without vegetation, weighted, and the canopy coverage
/// that sets their density.
fn defaults(family: usize, gr2: bool) -> (&'static [(u8, u8, f32)], f32) {
    match (gr2, family) {
        (true, 5) => (
            &[(159, 4, 3.), (161, 4, 2.), (159, 5, 2.), (160, 4, 1.)],
            0.3,
        ),
        (true, 4) => (
            &[(163, 0, 4.), (164, 0, 1.), (164, 2, 1.), (158, 0, 1.)],
            0.04,
        ),
        (true, 2 | 3) => (
            &[(161, 0, 2.), (159, 2, 1.), (164, 0, 1.), (162, 0, 1.)],
            0.15,
        ),
        (true, _) => (
            &[
                (159, 0, 3.),
                (161, 0, 2.),
                (160, 0, 2.),
                (159, 2, 2.),
                (162, 0, 1.),
            ],
            0.35,
        ),
        (false, 4) => (&[(4, 0, 1.)], 0.04),
        (false, 5) => (&[(19, 0, 1.), (20, 0, 1.)], 0.3),
        (false, 2 | 3) => (&[(19, 0, 1.), (5, 0, 1.)], 0.15),
        (false, _) => (&[(19, 0, 2.), (20, 0, 2.), (5, 0, 3.)], 0.35),
    }
}

/// GR1 recipes sample terrain heights, so they are generated on flat ground
/// here and moved into place; the shared recipe stream still varies them.
const TEMPLATE: [f32; 3] = [100., 0., 100.];

fn flat() -> scenery_native::Terrain {
    scenery_native::Terrain {
        world_size: 200.,
        heights: vec![0; 4096],
        water_level: -1.,
    }
}

struct Template {
    species: Species,
    weight: f32,
    height: f32,
    radius: f32,
    triangles: usize,
    /// Triangles relative to the base with their colour codes, drawn from
    /// above into the canopy texture.
    faces: Vec<([Vec3; 3], u32)>,
}

fn triangles(primitives: &[Primitive]) -> usize {
    primitives
        .iter()
        .map(|p| if p.shape == "triangle" { 1 } else { 12 })
        .sum()
}

fn measure(species: Species, weight: f32) -> Result<Template> {
    let local = species.kind < 128;
    let origin = if local { TEMPLATE } else { [0.; 3] };
    let primitives = scenery_native::generate(
        &flat(),
        &[Object {
            kind: species.kind,
            style: species.style,
            position: origin,
            axis: [1., 0., 0.],
        }],
    )?;
    ensure!(!primitives.is_empty(), "Empty vegetation recipe");
    let faces: Vec<_> = primitives
        .iter()
        .map(|p| {
            (
                p.color,
                reverserally_visual::visual_mesh::scenery_triangles(&p.clone().into()),
            )
        })
        .collect();
    let (mut height, mut radius) = (0_f32, 0_f32);
    for v in faces.iter().flat_map(|(_, f)| f.iter().flatten()) {
        height = height.max(v.y - origin[1]);
        radius = radius.max((v.x - origin[0]).hypot(v.z - origin[2]));
    }
    // Leave room for the renderer's per-tree scale and leaf jitter.
    Ok(Template {
        species,
        weight,
        height: height * 1.08,
        radius: radius * 1.2,
        triangles: triangles(&primitives),
        faces: faces
            .iter()
            .flat_map(|(color, faces)| {
                faces.iter().map(|face| {
                    (
                        face.map(|v| v - Vec3::new(origin[0], origin[1], origin[2])),
                        *color,
                    )
                })
            })
            .collect(),
    })
}

/// The track's vegetation mix and density, shared by trees and canopy.
struct Planting {
    templates: Vec<Template>,
    weights: f32,
    /// Weighted crown radius.
    radius: f32,
    /// Plants per unit area of natural ground.
    density: f32,
    /// The track's own vegetation objects.
    total: usize,
}

impl Planting {
    /// Densely wooded tracks become mostly forest outside, with clearings.
    /// Crown area over the whole square measures this; per natural area it
    /// would make a few trees on a mostly paved track look like woodland.
    fn forest_share(&self, size: f32) -> f32 {
        let crowns = self.total as f32 * std::f32::consts::PI * self.radius * self.radius;
        smoothstep(FOREST_COVER[0], FOREST_COVER[1], crowns / (size * size)) * FOREST_SHARE
    }

    /// Normalised weights of the species lining forest edges, and their mean
    /// crown radius. They are those standing above the canopy roof, three
    /// quarters firs and pines when the track grows both those and leaf
    /// trees. Bushes, palms and dead trees leave gaps; they line only tracks
    /// without other trees above the roof, else the tallest species does.
    fn lining(&self) -> (Vec<f32>, f32) {
        let roof = self.canopy_height();
        let class = |t: &Template| match t.species.kind {
            _ if t.height < roof => None,
            19 | 20 | 159 | 161 => Some(0),
            5 | 160 | 165 => Some(1),
            _ => Some(2),
        };
        let mut sums = [0_f32; 3];
        for t in &self.templates {
            if let Some(c) = class(t) {
                sums[c] += t.weight;
            }
        }
        let shares = match sums.map(|s| s > 0.) {
            [true, true, _] => [0.75, 0.25, 0.],
            [true, false, _] => [1., 0., 0.],
            [false, true, _] => [0., 1., 0.],
            _ => [0., 0., 1.],
        };
        let mut weights: Vec<f32> = self
            .templates
            .iter()
            .map(|t| class(t).map_or(0., |c| t.weight / sums[c].max(1e-6) * shares[c]))
            .collect();
        if weights.iter().sum::<f32>() <= 0. {
            let tallest = (0..weights.len())
                .max_by(|&a, &b| {
                    self.templates[a]
                        .height
                        .total_cmp(&self.templates[b].height)
                })
                .unwrap_or(0);
            weights[tallest] = 1.;
        }
        let crown = self
            .templates
            .iter()
            .zip(&weights)
            .map(|(t, w)| t.radius / 1.2 * w)
            .sum();
        (weights, crown)
    }

    fn mix(&self) -> Vec<f32> {
        self.templates.iter().map(|t| t.weight).collect()
    }

    fn canopy_height(&self) -> f32 {
        self.templates
            .iter()
            .map(|t| t.height * t.weight)
            .sum::<f32>()
            / self.weights
            * 0.9
    }
}

/// The species mix in proportion to the track's own vegetation, or surface
/// defaults, at the track's density over natural ground.
fn planting(
    asset: &crate::track::Asset,
    family: usize,
    natural_area: f32,
) -> Result<Option<Planting>> {
    if asset
        .scenery
        .as_ref()
        .is_none_or(|s| s.status == "disabled")
    {
        return Ok(None);
    }
    let objects = asset.objects.get(asset.starts.len()..).unwrap_or_default();
    // Only GR2 tracks store a style in the auxiliary byte.
    let gr2_track = asset.landmap.len() == MAX_SURFACE_CELLS;
    let mut counts = BTreeMap::<Species, usize>::new();
    for o in objects {
        let style = if gr2_track { o.auxiliary } else { 0 };
        if vegetation(o.kind, style) {
            *counts
                .entry(Species {
                    kind: o.kind,
                    style,
                })
                .or_default() += 1;
        }
    }
    let total: usize = counts.values().sum();
    let gr2_objects =
        objects.iter().any(|o| o.kind >= 128) || objects.iter().all(|o| o.kind == 0) && gr2_track;
    let (mix, coverage) = if total > 0 {
        (
            counts
                .iter()
                .map(|(s, &n)| (s.kind, s.style, n as f32))
                .collect::<Vec<_>>(),
            0.,
        )
    } else {
        let (mix, coverage) = defaults(family, gr2_objects);
        (mix.to_vec(), coverage)
    };
    let templates = mix
        .iter()
        .map(|&(kind, style, weight)| measure(Species { kind, style }, weight))
        .collect::<Result<Vec<_>>>()?;
    let weights: f32 = templates.iter().map(|t| t.weight).sum();
    let radius = templates.iter().map(|t| t.radius * t.weight).sum::<f32>() / weights;
    let cell = (radius * 1.8).max(2.);
    let density = if total > 0 {
        total as f32 / natural_area.max(1.)
    } else {
        coverage / (std::f32::consts::PI * radius * radius)
    }
    .min(1. / (cell * cell));
    Ok(Some(Planting {
        templates,
        weights,
        radius,
        density,
        total,
    }))
}

struct Tree {
    template: usize,
    position: [f32; 3],
    heading: f32,
    distance: f32,
}

/// `ground` is the track-edge level the sight lines must reach, which can lie
/// below a tree standing on an outside hill.
fn occludes(views: &[View], size: f32, tree: &Tree, template: &Template, ground: f32) -> bool {
    let [x, y, z] = tree.position;
    let base = Vec3::new(x, y, -z);
    let top = base + Vec3::Y * template.height;
    let ground = ground.min(y);
    const MARGIN: f32 = 0.5;
    let blocked = |p: Vec3| {
        let (px, pz) = (p.x, -p.z);
        let dx = (MARGIN - px).max(px - (size - MARGIN)).max(0.);
        let dz = (MARGIN - pz).max(pz - (size - MARGIN)).max(0.);
        dx.hypot(dz) < template.radius
    };
    views.iter().any(|view| {
        let hit = match *view {
            View::Eye(eye) => {
                if eye.y <= top.y + 0.01 {
                    return false;
                }
                eye + (top - eye) * ((eye.y - ground) / (eye.y - top.y))
            }
            View::Direction(d) => {
                if d.y > -1e-3 {
                    return false;
                }
                top + d * ((top.y - ground) / -d.y)
            }
        };
        [0.25, 0.5, 0.75, 1.]
            .into_iter()
            .any(|t| blocked(base + (hit - base) * t))
    })
}

fn inside_triangle(p: Vec2, [a, b, c]: [Vec2; 3]) -> bool {
    let denominator = (b - a).perp_dot(c - a);
    if denominator.abs() < 1e-8 {
        return false;
    }
    let u = (p - a).perp_dot(c - a) / denominator;
    let v = (b - a).perp_dot(p - a) / denominator;
    u >= -1e-5 && v >= -1e-5 && u + v <= 1.00001
}

/// Separable box blur, twice, with zero beyond the field.
fn blur(mask: &mut Vec<f32>, side: usize, radius: usize) {
    let diameter = (radius * 2 + 1) as f32;
    for _ in 0..2 {
        for vertical in [false, true] {
            let mut result = vec![0.; mask.len()];
            for row in 0..side {
                let index = |col: usize| {
                    if vertical {
                        col * side + row
                    } else {
                        row * side + col
                    }
                };
                let mut sum = (0..=radius.min(side - 1))
                    .map(|col| mask[index(col)])
                    .sum::<f32>();
                for col in 0..side {
                    result[index(col)] = (sum / diameter).clamp(0., 1.);
                    if col >= radius {
                        sum -= mask[index(col - radius)];
                    }
                    if col + radius + 1 < side {
                        sum += mask[index(col + radius + 1)];
                    }
                }
            }
            *mask = result;
        }
    }
}

/// Soft canopy footprints, projected straight down: contact cues rather than
/// directional shadows, because the shadow map stays fitted to the track.
fn bake_shade(
    chunks: &[crate::scenery::Asset],
    origin: f32,
    extent: f32,
    dry: impl Fn(f32, f32) -> bool,
) -> Shade {
    let side = SHADE_SIDE;
    let texel = extent / side as f32;
    let mut mask = vec![0.; side * side];
    for chunk in chunks {
        for (_, face) in chunk.ground_shadow_faces() {
            let points = face.map(|p| Vec2::new(p.x - origin, p.z - origin) / texel);
            let lo = points[0]
                .min(points[1])
                .min(points[2])
                .floor()
                .max(Vec2::ZERO);
            let hi = points[0]
                .max(points[1])
                .max(points[2])
                .ceil()
                .min(Vec2::splat(side as f32));
            for y in lo.y as usize..hi.y.max(0.) as usize {
                for x in lo.x as usize..hi.x.max(0.) as usize {
                    if inside_triangle(Vec2::new(x as f32 + 0.5, y as f32 + 0.5), points) {
                        mask[y * side + x] = 1.;
                    }
                }
            }
        }
    }
    blur(
        &mut mask,
        side,
        (0.45 / texel).round().clamp(1., 64.) as usize,
    );
    let data = mask
        .iter()
        .enumerate()
        .map(|(i, &m)| {
            if m <= 0. {
                return 0;
            }
            let x = origin + ((i % side) as f32 + 0.5) * texel;
            let z = origin + ((i / side) as f32 + 0.5) * texel;
            (m * SHADE_DARKNESS * f32::from(u8::from(dry(x, z))) * 255.).round() as u8
        })
        .collect();
    Shade {
        data,
        origin,
        extent,
    }
}

fn in_footprint(footprints: &[[f32; 4]], x: f32, z: f32, radius: f32) -> bool {
    footprints.iter().any(|&[x0, z0, x1, z1]| {
        let dx = (x0 - x).max(x - x1).max(0.);
        let dz = (z0 - z).max(z - z1).max(0.);
        dx.hypot(dz) < radius
    })
}

/// Index of the weight a hash in 0..1 falls in, skipping zero weights.
fn pick(weights: &[f32], unit: f32) -> usize {
    let mut left = unit * weights.iter().sum::<f32>();
    weights
        .iter()
        .position(|w| {
            left -= w;
            *w > 0. && left < 0.
        })
        .unwrap_or_else(|| weights.iter().rposition(|w| *w > 0.).unwrap_or(0))
}

/// Points about every `spacing` along the outline with their outward
/// directions, walking edges chained end to start so rows run on unbroken
/// across the canopy cells.
fn along_outline(edges: &[Edge], spacing: f32) -> Vec<(Vec2, Vec2)> {
    // Neighbouring cells compute a shared crossing separately; ends match
    // within a small tolerance.
    let key = |p: Vec2| ((p.x * 64.).round() as i64, (p.y * 64.).round() as i64);
    let mut starts = std::collections::HashMap::<(i64, i64), Vec<usize>>::new();
    for (i, e) in edges.iter().enumerate() {
        starts.entry(key(e.from)).or_default().push(i);
    }
    let next: Vec<Option<usize>> = edges
        .iter()
        .map(|e| {
            let (x, z) = key(e.to);
            (-1..=1)
                .flat_map(|dx| (-1..=1).map(move |dz| (x + dx, z + dz)))
                .filter_map(|k| starts.get(&k))
                .flatten()
                .copied()
                .find(|&j| edges[j].from.distance(e.to) < 1e-2)
        })
        .collect();
    let mut chained = vec![false; edges.len()];
    for &j in next.iter().flatten() {
        chained[j] = true;
    }
    // Open runs from their first edge, then closed loops.
    let mut used = vec![false; edges.len()];
    let mut points = Vec::new();
    for start in (0..edges.len())
        .filter(|&i| !chained[i])
        .chain(0..edges.len())
    {
        let mut carry = spacing * 0.5 * hash(start as i32, 0, 90);
        let mut at = Some(start);
        while let Some(i) = at.filter(|&i| !used[i]) {
            used[i] = true;
            let edge = &edges[i];
            let length = edge.from.distance(edge.to);
            while carry <= length {
                points.push((
                    edge.from.lerp(edge.to, carry / length.max(1e-6)),
                    edge.outward,
                ));
                carry += spacing * (0.8 + 0.4 * hash(points.len() as i32, 0, 91));
            }
            carry -= length;
            at = next[i];
        }
    }
    points
}

/// The ground outside a track that trees and water are planned on.
#[derive(Clone, Copy)]
struct Site<'a> {
    asset: &'a crate::track::Asset,
    land: &'a Land,
    grid: &'a Grid,
    /// The track's sea level floods low ground.
    sea: bool,
}

fn plant(
    site: Site<'_>,
    views: &[View],
    planting: &Planting,
    edges: &[Edge],
    graphics: &crate::graphics::Settings,
    report: &mut serde_json::Value,
) -> Result<(Vec<crate::scenery::Asset>, Option<Shade>)> {
    let Site {
        asset,
        land,
        grid,
        sea: water,
    } = site;
    let Some(scenery) = asset.scenery.as_ref() else {
        return Ok((Vec::new(), None));
    };
    let size = asset.world_size;
    let templates = &planting.templates;
    let cell = (planting.radius * 1.8).max(2.);
    let density = planting.density;
    let band = (size * 0.6).clamp(48., 160.);
    let footprints = scenery.outside_extents(size);
    let profile = &land.profile;
    let level = asset.water_level;
    let wet = |h: f32, margin: f32| water && h < level + margin;
    let mut trees = Vec::new();
    // A tree of `template` at a spot, unless water, scenery or a camera's
    // view of the track rules it out.
    let stand = |template: usize, x: f32, z: f32, d: f32, turn: f32| {
        let t = &templates[template];
        if d < t.radius + 1. {
            return None;
        }
        let y = grid.sample(x, z);
        let r = t.radius * 0.5;
        if wet(y, 0.25)
            || land.shore_distance(x, z) < t.radius + 1.
            || [(r, 0.), (-r, 0.), (0., r), (0., -r)]
                .into_iter()
                .any(|(dx, dz)| wet(land.height(x + dx, z + dz), 0.1))
            || in_footprint(&footprints, x, z, t.radius)
        {
            return None;
        }
        let tree = Tree {
            template,
            position: [x, y - 0.1, z],
            heading: turn * std::f32::consts::TAU,
            distance: d,
        };
        (!occludes(views, size, &tree, t, profile.edge_at(x, z))).then_some(tree)
    };
    // Real trees stand in a closed row just outside the near forest outline,
    // nearest first, hiding the canopy's wall and breaking its edge.
    let (line, crown) = planting.lining();
    let spacing = (crown * 1.3).max(2.);
    let shortest = (0..templates.len())
        .min_by(|&a, &b| templates[a].height.total_cmp(&templates[b].height))
        .unwrap_or(0);
    let mut lining = Vec::new();
    for (k, (p, outward)) in along_outline(edges, spacing).into_iter().enumerate() {
        let h = |s: u32| hash(k as i32, 0, 80 + s);
        // Where sight lines rule out a tall tree, the shortest species
        // still closes the row's foot.
        let tree = [pick(&line, h(0)), shortest]
            .into_iter()
            .find_map(|template| {
                let p = p + outward * templates[template].radius / 1.2 * (0.3 + 0.4 * h(1));
                let d = (p - p.clamp(Vec2::ZERO, Vec2::splat(size))).length();
                (d > 1.)
                    .then(|| stand(template, p.x, p.y, d, h(2)))
                    .flatten()
            });
        lining.extend(tree);
    }
    lining.sort_by(|a, b| a.distance.total_cmp(&b.distance));
    let mut spent = 0;
    lining.retain(|t| {
        spent += templates[t.template].triangles;
        spent <= EDGE_TRIANGLES
    });
    // Other trees keep clear of the row.
    let mut rows = BTreeMap::<(i32, i32), Vec<Vec2>>::new();
    let slot = |p: Vec2| {
        (
            (p.x / spacing).floor() as i32,
            (p.y / spacing).floor() as i32,
        )
    };
    for t in &lining {
        let p = Vec2::new(t.position[0], t.position[2]);
        rows.entry(slot(p)).or_default().push(p);
    }
    let crowded = |p: Vec2| {
        let (x, z) = slot(p);
        (-1..=1)
            .flat_map(|dx| (-1..=1).map(move |dz| (x + dx, z + dz)))
            .filter_map(|k| rows.get(&k))
            .flatten()
            .any(|q| q.distance(p) < spacing)
    };
    let mix = planting.mix();
    let span = |v: f32| (v / cell).floor() as i32;
    for iz in span(-band)..=span(size + band) {
        for ix in span(-band)..=span(size + band) {
            let x = (ix as f32 + 0.15 + 0.7 * hash(ix, iz, 1)) * cell;
            let z = (iz as f32 + 0.15 + 0.7 * hash(ix, iz, 2)) * cell;
            let d = (x - x.clamp(0., size)).hypot(z - z.clamp(0., size));
            if d <= 1. || d > band {
                continue;
            }
            let fade = 1. - smoothstep(band * 0.65, band, d);
            // Forest: whole by the wall and along canopy margins, sparse in
            // clearings. Otherwise noise groups trees into copses.
            let factor = if let Some(forest) = &land.forest {
                let cover = land.cover(x, z);
                if cover > 0.3 {
                    continue;
                }
                if d < forest.near + 4. || cover > 0.02 {
                    1.
                } else {
                    0.15
                }
            } else {
                let scale = size * 0.3;
                2. * smoothstep(0.32, 0.68, fbm(x / scale, z / scale, FOREST_SALT))
            };
            let chance = density * cell * cell * factor * fade;
            if hash(ix, iz, 3) >= chance.min(1.) {
                continue;
            }
            if crowded(Vec2::new(x, z)) {
                continue;
            }
            let template = pick(&mix, hash(ix, iz, 4));
            if let Some(tree) = stand(template, x, z, d, hash(ix, iz, 5)) {
                trees.push(tree);
            }
        }
    }
    let lined = lining.len();
    trees.sort_by(|a, b| a.distance.total_cmp(&b.distance));
    // Over budget, keep the band nearest the edge whole and thin the rest
    // evenly instead of cutting a straight forest line.
    let cost = |t: &Tree| templates[t.template].triangles;
    let wanted: usize = trees.iter().map(cost).sum();
    let near = (band * 0.3).max(16.);
    if wanted > TREE_TRIANGLES {
        let whole: usize = trees.iter().filter(|t| t.distance < near).map(cost).sum();
        let ratio = TREE_TRIANGLES.saturating_sub(whole) as f32 / (wanted - whole).max(1) as f32;
        trees.retain(|t| {
            let [x, _, z] = t.position;
            t.distance < near || hash(x.to_bits() as i32, z.to_bits() as i32, 6) < ratio
        });
    }
    let mut budget = 0;
    let kept = trees
        .iter()
        .take_while(|tree| {
            budget += cost(tree);
            budget <= TREE_TRIANGLES
        })
        .count();
    trees.truncate(kept);
    trees.extend(lining);
    let chunk = (size * 0.5).max(32.);
    let mut chunks = BTreeMap::<(i32, i32), Vec<&Tree>>::new();
    for tree in &trees {
        chunks
            .entry((
                (tree.position[0] / chunk).floor() as i32,
                (tree.position[2] / chunk).floor() as i32,
            ))
            .or_default()
            .push(tree);
    }
    // Chunks are independent, each with its own recipe stream; generate them
    // in parallel on this worker and keep their deterministic order.
    let members: Vec<_> = chunks.into_values().collect();
    let built = reverserally_engine::parallel::indexed(members.len(), |index| {
        build_chunk(&members[index], templates, scenery.palette(), *graphics)
    })
    .into_iter()
    .collect::<Result<Vec<_>>>()?;
    report["trees"] = serde_json::json!({
        "count": trees.len(),
        "edge": lined,
        "triangles": trees.iter().map(|t| templates[t.template].triangles).sum::<usize>(),
        "species": templates.iter().map(|t| [t.species.kind, t.species.style]).collect::<Vec<_>>(),
    });
    let reach = band + 8.;
    let shade = (!built.is_empty()).then(|| {
        bake_shade(&built, -reach, size + 2. * reach, |x, z| {
            !wet(grid.sample(x, z), 0.) && !land.in_lake(x, z, 1.)
        })
    });
    Ok((built, shade))
}

/// Generate and prepare one chunk's vegetation.
fn build_chunk(
    members: &[&Tree],
    templates: &[Template],
    palette: &[[u8; 3]],
    graphics: crate::graphics::Settings,
) -> Result<crate::scenery::Asset> {
    let mut primitives = Vec::new();
    for gr1 in [true, false] {
        let group: Vec<_> = members
            .iter()
            .filter(|t| (templates[t.template].species.kind < 128) == gr1)
            .collect();
        for slice in group.chunks(scenery_native::MAX_OBJECTS / 2) {
            let objects: Vec<_> = slice
                .iter()
                .map(|t| {
                    let species = templates[t.template].species;
                    Object {
                        kind: species.kind,
                        style: species.style,
                        position: if gr1 { TEMPLATE } else { t.position },
                        axis: [t.heading.cos(), 0., t.heading.sin()],
                    }
                })
                .collect();
            let (generated, ranges) = scenery_native::generate_indexed(&flat(), &objects)?;
            for (tree, range) in slice.iter().zip(ranges) {
                let offset = if gr1 {
                    std::array::from_fn(|i| tree.position[i] - TEMPLATE[i])
                } else {
                    [0.; 3]
                };
                primitives.extend(generated[range].iter().cloned().map(|mut p| {
                    // Box axes after the centre are vectors, not points.
                    let points = if p.shape == "triangle" { 3 } else { 1 };
                    for point in p.points.iter_mut().take(points) {
                        for i in 0..3 {
                            point[i] += offset[i];
                        }
                    }
                    p
                }));
            }
        }
    }
    let mut asset = crate::scenery::Asset::native(primitives, palette, "outside");
    asset.prepare_quietly(graphics);
    asset.validate()?;
    Ok(asset)
}

fn plan_water(site: Site<'_>) -> Option<Water> {
    let Site {
        asset,
        land,
        grid,
        sea,
    } = site;
    let len = grid.coords.len();
    let mut surfaces: Vec<(f32, Vec<[f32; 4]>)> = std::iter::once(asset.water_level)
        .filter(|_| sea)
        .chain(land.lakes.iter().map(|lake| lake.level))
        .map(|level| (level, Vec::new()))
        .collect();
    for iz in 0..len - 1 {
        for ix in 0..len - 1 {
            if grid.inner_cell(ix, iz) {
                continue;
            }
            let low = [(0, 0), (1, 0), (0, 1), (1, 1)]
                .into_iter()
                .map(|(dx, dz)| grid.at(ix + dx, iz + dz))
                .fold(f32::INFINITY, f32::min);
            let quad = [
                grid.coords[ix],
                grid.coords[iz],
                grid.coords[ix + 1],
                grid.coords[iz + 1],
            ];
            let middle = Vec2::new(quad[0] + quad[2], quad[1] + quad[3]) * 0.5;
            let lakes = surfaces.len() - land.lakes.len();
            for (index, (level, quads)) in surfaces.iter_mut().enumerate() {
                // Lake surfaces stay within their own basins, and the track's
                // level stays out of them.
                let inside = index.checked_sub(lakes).map_or_else(
                    || !land.in_lake(middle.x, middle.y, LAKE_REACH),
                    |lake| land.lakes[lake].reach(middle.x, middle.y).0 <= 1.3,
                );
                if inside && low < *level {
                    quads.push(quad);
                }
            }
        }
    }
    surfaces.retain(|(_, quads)| !quads.is_empty());
    if surfaces.is_empty() {
        return None;
    }
    let size = asset.world_size;
    let reach = (size * 0.9).max(72.);
    let origin = Vec2::splat(-reach);
    let extent = size + 2. * reach;
    let heights = (0..WATER_SIDE * WATER_SIDE)
        .flat_map(|i| {
            let x = origin.x + extent * (i % WATER_SIDE) as f32 / (WATER_SIDE - 1) as f32;
            let z = origin.y + extent * (i / WATER_SIDE) as f32 / (WATER_SIDE - 1) as f32;
            let h = if asset.contains(x, z) {
                asset.height(x, z)
            } else {
                grid.sample(x, z)
            };
            crate::car_lighting::encode_height(h)
        })
        .collect();
    Some(Water {
        surfaces,
        heights,
        origin,
        extent,
    })
}

/// Worker preparation for a new scene. Deterministic for a track and settings.
pub fn prepare(
    asset: &crate::track::Asset,
    graphics: &crate::graphics::Settings,
    views: &[View],
) -> Result<Prepared> {
    let water = has_water(asset);
    let profile = Profile::new(asset, water, views);
    let (family, natural_area) = classify(asset, water);
    let footprints = asset
        .scenery
        .as_ref()
        .map_or_else(Vec::new, |s| s.outside_extents(asset.world_size));
    let desert = arid(asset, family);
    let lakes = if desert {
        Vec::new()
    } else {
        place_lakes(asset, &profile, water, family, &footprints)
    };
    let planting = planting(asset, family, natural_area)?;
    let forest = planting
        .as_ref()
        .filter(|_| graphics.trees && !desert)
        .and_then(|p| {
            let share = p.forest_share(asset.world_size);
            // The forest starts a lining crown further out, leaving the row
            // room in front of it clear of the track's edge.
            (share >= 0.1).then(|| {
                Forest::new(
                    asset.world_size,
                    share,
                    p.canopy_height(),
                    2. + p.lining().1,
                )
            })
        });
    let terrain = Land {
        profile,
        lakes,
        forest,
    };
    let grid = Grid::new(asset, &terrain);
    let land = FAMILY_LAND[family];
    let mut report = serde_json::json!({
        "surface": FAMILY_NAMES[family],
        "lakes": terrain.lakes.len(),
        "forest": terrain.forest.as_ref().map(|f| serde_json::json!({
            "share": f.share,
            "height": f.height,
            "near": f.near,
        })),
    });
    let (canopy, edges) = match terrain.forest.as_ref().zip(planting.as_ref()) {
        Some((forest, p)) => {
            let (roof, wall, edges) = canopy_geometry(&terrain, forest, -grid.coords[0]);
            let canopy = Canopy {
                roof,
                wall,
                crowns: crown_view(p),
                sides: crown_side(p, forest.height),
            };
            (Some(canopy), edges)
        }
        None => (None, Vec::new()),
    };
    let site = Site {
        asset,
        land: &terrain,
        grid: &grid,
        sea: water,
    };
    let (trees, shade) = match &planting {
        Some(planting) => plant(site, views, planting, &edges, graphics, &mut report)?,
        None => (Vec::new(), None),
    };
    let water = plan_water(site);
    Ok(Prepared {
        patch: patch(asset, land)?,
        grid,
        trees,
        shade,
        canopy,
        water,
        report,
    })
}

/// Triangles in render axes with normals and texture coordinates.
#[derive(Default)]
struct Sheet {
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    uvs: Vec<[f32; 2]>,
    indices: Vec<u32>,
}

impl Sheet {
    /// A fan over `points` (track axes x, height, z), sharing `normal`.
    fn fan(&mut self, points: &[Vec3], normal: Vec3, uv: impl Fn(Vec3) -> [f32; 2]) {
        let first = self.positions.len() as u32;
        for &p in points {
            self.positions.push([p.x, p.y, -p.z]);
            self.normals.push([normal.x, normal.y, -normal.z]);
            self.uvs.push(uv(p));
        }
        for k in 1..points.len().saturating_sub(1) as u32 {
            self.indices
                .extend_from_slice(&[first, first + k, first + k + 1]);
        }
    }

    fn mesh(&self) -> Mesh {
        Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::default(),
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.positions.clone())
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.normals.clone())
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, self.uvs.clone())
        .with_inserted_indices(Indices::U32(self.indices.clone()))
    }
}

/// Forest grid lines on both track axes: even spacing across the visible
/// band, then geometric rings to the horizon.
fn forest_coords(size: f32, extent: f32) -> Vec<f32> {
    let reach = (size * 1.2).max(300.).min(extent);
    let n = ((size + 2. * reach) / FOREST_CELL).ceil() as usize;
    let step = (size + 2. * reach) / n as f32;
    let mut outer = Vec::new();
    let (mut d, mut gap) = (reach, step);
    while d < extent {
        gap *= RING_GROWTH;
        d = (d + gap).min(extent);
        outer.push(d);
    }
    outer
        .iter()
        .rev()
        .map(|d| -d)
        .chain((0..=n).map(|i| -reach + i as f32 * step))
        .chain(outer.iter().map(|d| size + d))
        .collect()
}

/// The canopy top and its tree wall, contoured where forest cover crosses
/// one half. The top follows the land at canopy height under the camera
/// sight lines; the wall stands on the land and rises above the top so
/// crowns break its edge. Runs of whole cells merge while nearly planar.
fn canopy_geometry(land: &Land, forest: &Forest, extent: f32) -> (Sheet, Sheet, Vec<Edge>) {
    /// A cell's forest polygon and its outline edges.
    type Piece = (Vec<Vec2>, Vec<(Vec2, Vec2)>);
    let size = land.profile.size;
    let coords = forest_coords(size, extent);
    let n = coords.len();
    let nodes: Vec<(f32, f32)> = reverserally_engine::parallel::indexed(n, |j| {
        (0..n)
            .map(|i| {
                let (x, z) = (coords[i], coords[j]);
                let cover = land.cover(x, z);
                let top = if cover > 0. {
                    land.profile.height_with(x, z, forest.height)
                } else {
                    land.height(x, z)
                };
                (cover, top)
            })
            .collect::<Vec<_>>()
    })
    .concat();
    let cover = |i: usize, j: usize| nodes[j * n + i].0;
    let top = |i: usize, j: usize| nodes[j * n + i].1;
    let tile = CANOPY_SIDE as f32 / CANOPY_TEXELS;
    let up = Vec3::Y;
    let top_uv = |p: Vec3| [p.x / tile, p.z / tile];
    let (mut roof, mut wall) = (Sheet::default(), Sheet::default());
    let mut outline = Vec::new();
    for j in 0..n - 1 {
        let (z0, z1) = (coords[j], coords[j + 1]);
        let mut i = 0;
        while i < n - 1 {
            let corners = [(i, j), (i + 1, j), (i + 1, j + 1), (i, j + 1)];
            let inside = corners.map(|(a, b)| cover(a, b) >= 0.5);
            if inside.iter().all(|&v| v) {
                // Extend a run of whole cells while its edges stay straight.
                let mut end = i + 1;
                while end < n - 1
                    && end - i < 16
                    && cover(end, j) >= 0.5
                    && cover(end + 1, j) >= 0.5
                    && cover(end, j + 1) >= 0.5
                    && cover(end + 1, j + 1) >= 0.5
                    && [j, j + 1].into_iter().all(|row| {
                        (i + 1..=end).all(|k| {
                            let f = (coords[k] - coords[i]) / (coords[end + 1] - coords[i]);
                            let line = top(i, row) + (top(end + 1, row) - top(i, row)) * f;
                            (top(k, row) - line).abs() <= 0.05
                        })
                    })
                {
                    end += 1;
                }
                let (x0, x1) = (coords[i], coords[end]);
                roof.fan(
                    &[
                        Vec3::new(x0, top(i, j), z0),
                        Vec3::new(x1, top(end, j), z0),
                        Vec3::new(x1, top(end, j + 1), z1),
                        Vec3::new(x0, top(i, j + 1), z1),
                    ],
                    up,
                    top_uv,
                );
                i = end;
                continue;
            }
            if inside.iter().any(|&v| v) {
                let (x0, x1) = (coords[i], coords[i + 1]);
                let at = |x: f32, z: f32| {
                    let (a, b) = ((x - x0) / (x1 - x0), (z - z0) / (z1 - z0));
                    let bottom = top(i, j) + (top(i + 1, j) - top(i, j)) * a;
                    let upper = top(i, j + 1) + (top(i + 1, j + 1) - top(i, j + 1)) * a;
                    bottom + (upper - bottom) * b
                };
                let positions = corners.map(|(a, b)| Vec2::new(coords[a], coords[b]));
                let values = corners.map(|(a, b)| cover(a, b));
                let cross = |k: usize| {
                    let l = (k + 1) % 4;
                    let t = (0.5 - values[k]) / (values[l] - values[k]);
                    positions[k].lerp(positions[l], t)
                };
                // Saddles join across the cell when its middle is forest.
                let saddle = inside[0] == inside[2] && inside[1] == inside[3];
                let joined = !saddle || values.iter().sum::<f32>() * 0.25 >= 0.5;
                let mut polygons: Vec<Piece> = Vec::new();
                if joined {
                    let mut points = Vec::new();
                    let mut edges = Vec::new();
                    let mut exit = None;
                    // Start after an outside corner so each wall edge closes
                    // within the walk.
                    let start = (0..4).find(|&k| !inside[k]).map_or(0, |k| (k + 1) % 4);
                    for step in 0..4 {
                        let k = (start + step) % 4;
                        let l = (k + 1) % 4;
                        if inside[k] {
                            points.push(positions[k]);
                        }
                        if inside[k] != inside[l] {
                            let p = cross(k);
                            points.push(p);
                            if inside[k] {
                                exit = Some(p);
                            } else if let Some(e) = exit.take() {
                                edges.push((e, p));
                            }
                        }
                    }
                    if let Some(e) = exit {
                        // The entry came first in the walk.
                        let entry = (0..4)
                            .map(|s| (start + s) % 4)
                            .find(|&k| !inside[k] && inside[(k + 1) % 4])
                            .map(cross);
                        if let Some(p) = entry {
                            edges.push((e, p));
                        }
                    }
                    polygons.push((points, edges));
                } else {
                    for k in (0..4).filter(|&k| inside[k]) {
                        let previous = (k + 3) % 4;
                        let (exit, entry) = (cross(k), cross(previous));
                        polygons.push((vec![entry, positions[k], exit], vec![(exit, entry)]));
                    }
                }
                for (points, edges) in polygons {
                    let points: Vec<Vec3> = points
                        .iter()
                        .map(|p| Vec3::new(p.x, at(p.x, p.y), p.y))
                        .collect();
                    roof.fan(&points, up, top_uv);
                    for (a, b) in edges {
                        let d = b - a;
                        if d.length() < 1e-4 {
                            continue;
                        }
                        // Counter-clockwise outline: outward is to the right.
                        let outward = Vec2::new(d.y, -d.x).normalize();
                        let middle = (a + b) * 0.5;
                        let distance =
                            (middle - middle.clamp(Vec2::ZERO, Vec2::splat(size))).length();
                        if distance < EDGE_REACH {
                            outline.push(Edge {
                                from: a,
                                to: b,
                                outward,
                            });
                        }
                        let along = |p: Vec2| if d.x.abs() >= d.y.abs() { p.x } else { p.y };
                        let rise = |p: Vec2| {
                            let ground = land.height(p.x, p.y);
                            let roof = at(p.x, p.y);
                            (
                                ground - 0.5,
                                roof + (roof - ground).max(0.) * (SIDE_RISE - 1.),
                            )
                        };
                        // The wall faces outward only; from inside, the canopy
                        // shows instead of its back.
                        let ((ga, ta), (gb, tb)) = (rise(a), rise(b));
                        let mut quad = [
                            Vec3::new(a.x, ga, a.y),
                            Vec3::new(b.x, gb, b.y),
                            Vec3::new(b.x, tb, b.y),
                            Vec3::new(a.x, ta, a.y),
                        ];
                        let mut ends = [a, b, b, a];
                        let render = quad.map(|p| Vec3::new(p.x, p.y, -p.z));
                        let facing = (render[1] - render[0]).cross(render[3] - render[0]);
                        if facing.dot(Vec3::new(outward.x, 0., -outward.y)) < 0. {
                            quad.reverse();
                            ends.reverse();
                        }
                        let v = quad.map(|p| {
                            if p.y < (ga.min(gb) + ta.min(tb)) * 0.5 {
                                1.
                            } else {
                                0.
                            }
                        });
                        let first = wall.positions.len();
                        // Foliage faces every way; lean the wall's light upward.
                        let normal = Vec3::new(outward.x * 0.6, 0.8, outward.y * 0.6);
                        wall.fan(&quad, normal, |_| [0., 0.]);
                        for (k, p) in ends.into_iter().enumerate() {
                            wall.uvs[first + k] = [along(p) / SIDE_TILE, v[k]];
                        }
                    }
                }
            }
            i += 1;
        }
    }
    (roof, wall, outline)
}

/// A piece of the forest outline, in track axes.
struct Edge {
    from: Vec2,
    to: Vec2,
    outward: Vec2,
}

/// Rasterize a triangle given in texel space with a depth per vertex into a
/// tiling `width` x `height` target; nearer (larger) depths win.
fn raster(
    corners: [Vec3; 3],
    width: i32,
    height: i32,
    wrap_rows: bool,
    mut write: impl FnMut(usize, f32),
) {
    let [pa, pb, pc] = corners.map(|v| v.truncate());
    let area = (pb - pa).perp_dot(pc - pa);
    if area.abs() < 1e-6 {
        return;
    }
    let lo = pa.min(pb).min(pc).floor();
    let hi = pa.max(pb).max(pc).ceil();
    for y in lo.y as i32..hi.y as i32 {
        if !wrap_rows && !(0..height).contains(&y) {
            continue;
        }
        for x in lo.x as i32..hi.x as i32 {
            let q = Vec2::new(x as f32 + 0.5, y as f32 + 0.5);
            let u = (pc - pb).perp_dot(q - pb) / area;
            let v = (pa - pc).perp_dot(q - pc) / area;
            let w = 1. - u - v;
            if u < 0. || v < 0. || w < 0. {
                continue;
            }
            let i = (y.rem_euclid(height) * width + x.rem_euclid(width)) as usize;
            write(i, u * corners[0].z + v * corners[1].z + w * corners[2].z);
        }
    }
}

/// Baked shade of a leaf facing `normal` toward a fixed sun, darker low in
/// its tree.
fn leaf_shade(normal: Vec3, sun: Vec3, height: f32) -> u8 {
    let shade = (0.45 + 0.75 * normal.dot(sun).max(0.)) * (0.6 + 0.4 * height.clamp(0., 1.));
    (shade * 100.).round().clamp(0., 255.) as u8
}

/// The track's own trees drawn from above into one canopy tile, closely
/// spaced with random turns and sizes. The top-most triangle of each texel
/// keeps its colour code and shade; `WOOD` marks the dark floor between
/// crowns.
fn crown_view(planting: &Planting) -> Vec<Crown> {
    let side = CANOPY_SIDE as i32;
    let tile = CANOPY_SIDE as f32 / CANOPY_TEXELS;
    let spacing = (planting.radius * 1.2).max(1.5);
    let cells = (tile / spacing).round().max(4.) as i32;
    let step = tile / cells as f32;
    let sun = Vec3::new(-0.45, 0.75, -0.5).normalize();
    let mut depth = vec![f32::NEG_INFINITY; CANOPY_SIDE * CANOPY_SIDE];
    let mut texels = vec![Crown::floor(WOOD); CANOPY_SIDE * CANOPY_SIDE];
    let mix = planting.mix();
    for cy in 0..cells {
        for cx in 0..cells {
            let h = |k: u32| hash(cx, cy, 40 + k);
            let t = &planting.templates[pick(&mix, h(0))];
            let turn = Quat::from_rotation_y(h(1) * std::f32::consts::TAU);
            let scale = 0.85 + 0.3 * h(2);
            let center = Vec3::new(
                (cx as f32 + 0.25 + 0.5 * h(3)) * step,
                (h(4) - 0.5) * t.height * 0.15,
                (cy as f32 + 0.25 + 0.5 * h(5)) * step,
            );
            for (face, code) in &t.faces {
                let [a, b, c] = face.map(|v| turn * v * scale + center);
                let mut normal = (b - a).cross(c - a).normalize_or_zero();
                if normal.y < 0. {
                    normal = -normal;
                }
                let height = ((a.y + b.y + c.y) / 3. - center.y) / (t.height * scale);
                let shade = leaf_shade(normal, sun, height);
                // Seen from above.
                let sine = (1. - normal.y * normal.y).max(0.).sqrt();
                let corners =
                    [a, b, c].map(|v| Vec3::new(v.x * CANOPY_TEXELS, v.z * CANOPY_TEXELS, v.y));
                raster(corners, side, side, true, |i, top| {
                    if top > depth[i] {
                        depth[i] = top;
                        texels[i] = Crown {
                            code: *code,
                            shade,
                            kind: t.species.kind,
                            entry: speckle_entry(sine, i, CANOPY_SIDE, 60),
                        };
                    }
                });
            }
        }
    }
    texels
}

/// The track's own trees side-on in three staggered rows for the tree wall.
/// Below the canopy, gaps show the dark wood behind (`WOOD`); above it they
/// are clear so crowns break the outline.
fn crown_side(planting: &Planting, canopy: f32) -> Vec<Crown> {
    let (width, height) = (SIDE_TEXELS[0] as i32, SIDE_TEXELS[1] as i32);
    let rise = canopy * SIDE_RISE;
    let texel = Vec2::new(width as f32 / SIDE_TILE, height as f32 / rise);
    let spacing = (planting.radius * 0.8).max(1.5);
    let count = (SIDE_TILE / spacing).round().max(4.) as i32;
    let sun = Vec3::new(-0.45, 0.6, 0.65).normalize();
    let mut depth = vec![f32::NEG_INFINITY; SIDE_TEXELS[0] * SIDE_TEXELS[1]];
    let mut texels = vec![Crown::floor(CLEAR); SIDE_TEXELS[0] * SIDE_TEXELS[1]];
    let mix = planting.mix();
    // Three rows of trees, then undergrowth in front: crown tops sunk to
    // the ground close the wood below the canopy, as at a real forest margin.
    for row in 0..4 {
        let undergrowth = row == 3;
        // Rows further back stand in their neighbours' shade.
        let dim = if undergrowth {
            0.85
        } else {
            1. - 0.2 * row as f32
        };
        let count = if undergrowth { count * 3 / 2 } else { count };
        let step = SIDE_TILE / count as f32;
        for k in 0..count {
            let h = |s: u32| hash(k, row, 50 + s);
            let t = &planting.templates[pick(&mix, h(0))];
            let turn = Quat::from_rotation_y(h(1) * std::f32::consts::TAU);
            let scale = 0.9 + 0.25 * h(2);
            let (lift, offset) = if undergrowth {
                let top = canopy * (0.55 + 0.3 * h(4));
                ((top - t.height * scale).min(0.), planting.radius * 0.6)
            } else {
                (0., -(row as f32) * planting.radius * 0.7)
            };
            let center = Vec3::new(
                (k as f32 + 0.37 * row as f32 + 0.3 * h(3)) * step,
                lift,
                offset,
            );
            for (face, code) in &t.faces {
                let [a, b, c] = face.map(|v| turn * v * scale + center);
                let mut normal = (b - a).cross(c - a).normalize_or_zero();
                if normal.z < 0. {
                    normal = -normal;
                }
                let relative = ((a.y + b.y + c.y) / 3. - lift) / (t.height * scale);
                let shade = (f32::from(leaf_shade(normal, sun, relative)) * dim) as u8;
                // Seen side-on.
                let sine = (1. - normal.z * normal.z).max(0.).sqrt();
                let corners =
                    [a, b, c].map(|v| Vec3::new(v.x * texel.x, (rise - v.y) * texel.y, v.z));
                raster(corners, width, height, false, |i, near| {
                    if near > depth[i] {
                        depth[i] = near;
                        texels[i] = Crown {
                            code: *code,
                            shade,
                            kind: t.species.kind,
                            entry: speckle_entry(sine, i, SIDE_TEXELS[0], 61),
                        };
                    }
                });
            }
        }
    }
    let below = ((rise - canopy) * texel.y) as usize;
    for (i, texel) in texels.iter_mut().enumerate() {
        if texel.code == CLEAR && i / SIDE_TEXELS[0] >= below {
            texel.code = WOOD;
        }
    }
    texels
}

/// Linear colours of a crown view, with its clear floor or dark wood. With
/// `classic`, foliage takes its speckle entry as the track's own does.
fn crown_colors(texels: &[Crown], palette: &[[u8; 3]], classic: bool) -> Vec<Vec4> {
    use reverserally_visual::visual_mesh::{Speckled, speckle_colors, speckled};
    // Codes up to 255 are palette entries, above that 24-bit colours.
    let leaf = |t: &Crown| {
        let speckle = classic
            .then(|| speckle_colors(t.kind, t.code, palette))
            .flatten()
            .filter(|_| speckled(t.kind) == Some(Speckled::Foliage));
        let [r, g, b] = if let Some(ramp) = speckle {
            ramp[usize::from(t.entry)]
        } else if t.code <= 255 {
            palette[reverserally_visual::visual_mesh::palette_index(t.code as u8)]
        } else {
            [(t.code >> 16) as u8, (t.code >> 8) as u8, t.code as u8]
        };
        let color = Color::srgb_u8(r, g, b).to_linear();
        Vec3::new(color.red, color.green, color.blue) * (f32::from(t.shade) / 100.)
    };
    let leaves: Vec<Vec3> = texels.iter().filter(|t| t.code < WOOD).map(leaf).collect();
    let mean = leaves.iter().sum::<Vec3>() / leaves.len().max(1) as f32;
    texels
        .iter()
        .map(|t| match t.code {
            CLEAR => (mean * 0.25).extend(0.),
            WOOD => (mean * 0.3).extend(1.),
            _ => leaf(t).extend(1.),
        })
        .collect()
}

/// sRGB bytes with a linear-light mip chain for a power-of-two texture;
/// colours average over covered texels and alpha averages as coverage.
fn rgba_mips(mut pixels: Vec<Vec4>, mut width: usize, mut height: usize) -> (Vec<u8>, u32) {
    let encode = |p: &Vec4| {
        let [r, g, b, _] = Color::linear_rgb(p.x, p.y, p.z).to_srgba().to_u8_array();
        [r, g, b, (p.w * 255.).round() as u8]
    };
    let mut bytes: Vec<u8> = pixels.iter().flat_map(encode).collect();
    let mut levels = 1;
    while width > 1 || height > 1 {
        let (w, h) = ((width / 2).max(1), (height / 2).max(1));
        let mut next = Vec::with_capacity(w * h);
        for y in 0..h {
            for x in 0..w {
                let mut sum = Vec3::ZERO;
                let (mut covered, mut count) = (0., 0.);
                for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                    let (sx, sy) = ((2 * x + dx).min(width - 1), (2 * y + dy).min(height - 1));
                    let p = pixels[sy * width + sx];
                    sum += p.truncate() * p.w.max(1e-3);
                    covered += p.w.max(1e-3);
                    count += p.w;
                }
                next.push((sum / covered).extend(count / 4.));
            }
        }
        bytes.extend(next.iter().flat_map(encode));
        (pixels, width, height) = (next, w, h);
        levels += 1;
    }
    (bytes, levels)
}

/// Pipelines for outside geometry may differ from the track's. Draw it during
/// loading even when out of view, so readiness covers it.
#[derive(Component)]
pub struct Preparing;

pub fn finish_preparation(mut commands: Commands, entities: Query<Entity, With<Preparing>>) {
    for entity in &entities {
        commands
            .entity(entity)
            .remove::<(Preparing, NoFrustumCulling)>();
    }
}

/// The land patch's colours with grain baked in, since the outside shader
/// samples one texture. Classic dithers each texel within the material's
/// palette ramp like the track's ground does per display pixel; other filters
/// lift dark shades like the track's ground and vary brightness gently. Both
/// repeat with the patch.
fn patch_rgba(asset: &crate::track::Asset, patch: &[u8], classic: bool) -> Vec<u8> {
    let colors = crate::track::surface_colors(asset, classic);
    let ramps = asset
        .scenery
        .as_ref()
        .filter(|_| classic && asset.landmap.len() != MAX_SURFACE_CELLS)
        .map(|s| (crate::ground_pattern::ramps(s.palette()), s.palette()));
    let linear = |[r, g, b]: [u8; 3]| {
        let c = Color::srgb_u8(r, g, b).to_linear();
        Vec3::new(c.red, c.green, c.blue)
    };
    // Smooth value noise over 8-texel cells, periodic with the patch.
    let cells = (PATCH / 8) as i32;
    let lattice = |x: i32, y: i32| hash(x.rem_euclid(cells), y.rem_euclid(cells), 61);
    let smooth = |x: f32, y: f32| {
        let (fx, fy) = (x.floor(), y.floor());
        let (tx, ty) = (x - fx, y - fy);
        let (tx, ty) = (tx * tx * (3. - 2. * tx), ty * ty * (3. - 2. * ty));
        let (ix, iy) = (fx as i32, fy as i32);
        let top = lattice(ix, iy) + (lattice(ix + 1, iy) - lattice(ix, iy)) * tx;
        let bottom = lattice(ix, iy + 1) + (lattice(ix + 1, iy + 1) - lattice(ix, iy + 1)) * tx;
        top + (bottom - top) * ty
    };
    patch
        .iter()
        .enumerate()
        .flat_map(|(i, &id)| {
            let (x, y) = ((i % PATCH) as i32, (i / PATCH) as i32);
            let random = hash(x, y, 60);
            let color = match &ramps {
                Some((ramps, palette)) if usize::from(id) < ramps.len() => {
                    let ramp = ramps[usize::from(id)];
                    let (offset, contrast) = if id >= 40 {
                        (random * 3. - 1., 0.5)
                    } else {
                        (random * 1.5 - 0.25, 0.75)
                    };
                    let index = (ramp.w + offset).floor().clamp(0., 255.) as usize;
                    ramp.truncate().lerp(linear(palette[index]), contrast)
                }
                _ => {
                    let broad = smooth(x as f32 / 8., y as f32 / 8.) - 0.5;
                    lift_dark(linear(colors[usize::from(id)]))
                        * (1. + 0.2 * broad + 0.1 * (random - 0.5))
                }
            };
            let [r, g, b, _] = Color::linear_rgb(color.x, color.y, color.z)
                .to_srgba()
                .to_u8_array();
            [r, g, b, 255]
        })
        .collect()
}

/// The track ground's reflectance lift outside Classic: dark palette shades
/// gain headroom for lighting while hue, black and bright paint keep.
fn lift_dark(color: Vec3) -> Vec3 {
    let peak = color.max_element();
    let tone = if peak < 0.04 {
        peak * 3.8
    } else if peak < 0.18 {
        0.152 + (0.21 - 0.152) * (peak - 0.04) / 0.14
    } else if peak < 0.4 {
        0.21 + (0.4 - 0.21) * (peak - 0.18) / 0.22
    } else {
        peak
    };
    color * (tone / peak.max(1e-6))
}

/// R8 image with linear filtering, clamped at its edges.
fn field(images: &mut Assets<Image>, data: Vec<u8>, side: usize) -> Handle<Image> {
    let mut image = Image::new(
        Extent3d {
            width: side as u32,
            height: side as u32,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        data,
        TextureFormat::R8Unorm,
        RenderAssetUsages::default(),
    );
    image.sampler = ImageSampler::linear();
    images.add(image)
}

/// sRGB colour texture with a prepared mip chain, repeating.
fn tiling(
    images: &mut Assets<Image>,
    data: Vec<u8>,
    [width, height]: [usize; 2],
    levels: u32,
    nearest: bool,
    anisotropy: u16,
) -> Handle<Image> {
    let mut texture = Image::new_uninit(
        Extent3d {
            width: width as u32,
            height: height as u32,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    );
    texture.data = Some(data);
    texture.texture_descriptor.mip_level_count = levels;
    let filter = if nearest {
        ImageSamplerDescriptor::nearest()
    } else {
        ImageSamplerDescriptor {
            anisotropy_clamp: anisotropy,
            ..ImageSamplerDescriptor::linear()
        }
    };
    texture.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::Repeat,
        address_mode_v: ImageAddressMode::Repeat,
        ..filter
    });
    images.add(texture)
}

/// Spawn prepared surroundings with the track's current palette and filter.
/// Every entity is palette geometry, rebuilt with the track. Nothing outside
/// casts shadow-map shadows: it lies mostly beyond the track's fitted
/// projection, which would cut them off.
pub fn spawn(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    images: &mut Assets<Image>,
    asset: &crate::track::Asset,
    graphics: &crate::graphics::Settings,
) {
    use crate::outside_material::{Outside, OutsideMaterial, OutsideUniform};
    let Some(outside) = &asset.surroundings else {
        return;
    };
    let side = surface_side(asset.landmap.len());
    let filter = graphics.terrain_filter.for_surface(asset.landmap.len());
    let classic = filter == crate::graphics::TerrainFilter::Classic;
    let nearest = filter == crate::graphics::TerrainFilter::Nearest;
    let rgba = patch_rgba(asset, &outside.patch, classic);
    let (rgba, levels) = if nearest {
        (rgba, 1)
    } else {
        let (bytes, values) = crate::track::mip_chain_values(rgba, PATCH);
        (bytes, values.len() as u32)
    };
    let albedo = tiling(
        images,
        rgba,
        [PATCH; 2],
        levels,
        nearest,
        graphics.anisotropy,
    );
    let palette = asset
        .scenery
        .as_ref()
        .map_or(&[[255; 3]; 256][..], |s| s.palette());
    // Attach any baked contact field even with shadows off, so a live
    // shadow-mode change only toggles its strength.
    let shaded = graphics.shadow_mode != crate::graphics::ShadowMode::Off;
    let (shade, shade_region) = match &outside.shade {
        Some(shade) => (
            Some(field(images, shade.data.clone(), SHADE_SIDE)),
            Vec4::new(
                shade.origin,
                shade.origin,
                shade.extent,
                f32::from(u8::from(shaded)),
            ),
        ),
        None => (None, Vec4::new(0., 0., 1., 0.)),
    };
    let tile = asset.world_size / side as f32 * PATCH as f32;
    let land_mesh = meshes.add(outside.grid.mesh(tile));
    let land = Outside {
        params: OutsideUniform {
            shade: shade_region,
            mode: Vec4::new(1., 0., 0., f32::from(u8::from(classic))),
        },
        shade,
        ramps: None,
        foliage: None,
    };
    // Canopy textures bake their own light and shade among crowns, Simple
    // and Classic foliage alike.
    let classic_foliage = crate::scenery::stand_lighting::classic_foliage(Some(graphics));
    let forest = outside.canopy.as_ref().map(|canopy| {
        let mut bake = |texels: &[Crown], size: [usize; 2]| {
            let [simple, classic] =
                [false, true].map(|classic| crown_colors(texels, palette, classic));
            let identical = simple == classic;
            let mut texture = |colors| {
                let (bytes, levels) = rgba_mips(colors, size[0], size[1]);
                tiling(images, bytes, size, levels, false, graphics.anisotropy)
            };
            let simple = texture(simple);
            let classic = if identical {
                simple.clone()
            } else {
                texture(classic)
            };
            [simple, classic]
        };
        let roof = bake(&canopy.crowns, [CANOPY_SIDE; 2]);
        let wall = bake(&canopy.sides, SIDE_TEXELS);
        (
            (meshes.add(canopy.roof.mesh()), roof),
            (meshes.add(canopy.wall.mesh()), wall),
        )
    });
    let vegetation = |direct: f32, cut: f32| Outside {
        params: OutsideUniform {
            shade: Vec4::new(0., 0., 1., 0.),
            mode: Vec4::new(0., cut, direct, 0.),
        },
        shade: None,
        ramps: None,
        foliage: None,
    };
    let mut ramps = Vec::new();
    let plants: Vec<_> = outside
        .trees
        .iter()
        .flat_map(|chunk| crate::scenery::plain_meshes(chunk, &mut ramps))
        .map(|(mesh, closed)| (meshes.add(mesh), closed))
        .collect();
    // Trees speckle like the track's own with Classic foliage.
    let mut trees = vegetation(VEGETATION_SUN, 0.);
    if !ramps.is_empty() {
        trees.ramps = Some(images.add(crate::outside_material::ramp_image(&ramps)));
        trees.params.mode.w = f32::from(u8::from(crate::scenery::stand_lighting::classic_foliage(
            Some(graphics),
        )));
    }
    commands.queue(move |world: &mut World| {
        world.init_resource::<Assets<OutsideMaterial>>();
        let mut materials = world.resource_mut::<Assets<OutsideMaterial>>();
        let land = materials.add(OutsideMaterial {
            base: StandardMaterial {
                base_color_texture: Some(albedo),
                perceptual_roughness: 1.0,
                reflectance: 0.15,
                ..default()
            },
            extension: land,
        });
        let mut plain = |closed| {
            materials.add(OutsideMaterial {
                base: crate::scenery::scenery_material(closed),
                extension: trees.clone(),
            })
        };
        let (solid, open) = (plain(true), plain(false));
        let forest = forest.map(|((roof, roof_texture), (wall, wall_texture))| {
            // The roof is visible from above only and the wall from outside
            // only, where its texture alpha cuts the crowns above the canopy.
            let mut textured = |[simple, classic]: [Handle<Image>; 2], wall: bool| {
                let texture = if classic_foliage { &classic } else { &simple };
                materials.add(OutsideMaterial {
                    base: StandardMaterial {
                        base_color_texture: Some(texture.clone()),
                        perceptual_roughness: 0.85,
                        reflectance: 0.15,
                        cull_mode: wall.then_some(bevy::render::render_resource::Face::Back),
                        double_sided: !wall,
                        ..default()
                    },
                    extension: Outside {
                        foliage: (simple != classic).then_some([simple, classic]),
                        ..vegetation(1., if wall { 0.5 } else { 0. })
                    },
                })
            };
            [
                (roof, textured(roof_texture, false)),
                (wall, textured(wall_texture, true)),
            ]
        });
        world.spawn((
            crate::track::PaletteGeometry,
            Mesh3d(land_mesh),
            MeshMaterial3d(land),
            NotShadowCaster,
            Preparing,
            NoFrustumCulling,
        ));
        let plants = plants
            .into_iter()
            .map(|(mesh, closed)| (mesh, if closed { solid.clone() } else { open.clone() }))
            .chain(forest.into_iter().flatten());
        for (mesh, material) in plants {
            world.spawn((
                crate::track::PaletteGeometry,
                Mesh3d(mesh),
                MeshMaterial3d(material),
                NotShadowCaster,
                Preparing,
                NoFrustumCulling,
            ));
        }
    });
    if let Some(water) = &outside.water {
        let mut heights = Image::new(
            Extent3d {
                width: WATER_SIDE as u32,
                height: WATER_SIDE as u32,
                depth_or_array_layers: 1,
            },
            TextureDimension::D2,
            water.heights.clone(),
            TextureFormat::Rgba8Unorm,
            RenderAssetUsages::default(),
        );
        heights.sampler = ImageSampler::linear();
        let heights = images.add(heights);
        for (level, quads) in &water.surfaces {
            let level = *level;
            let positions: Vec<[f32; 3]> = quads
                .iter()
                .flat_map(|&[x0, z0, x1, z1]| {
                    [
                        [x0, level, -z0],
                        [x1, level, -z0],
                        [x1, level, -z1],
                        [x0, level, -z1],
                    ]
                })
                .collect();
            let indices = (0..quads.len() as u32)
                .flat_map(|q| [0, 1, 2, 0, 2, 3].map(|k| q * 4 + k))
                .collect();
            let count = positions.len();
            let mesh = Mesh::new(
                PrimitiveTopology::TriangleList,
                RenderAssetUsages::default(),
            )
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0., 1., 0.]; count])
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, vec![[0., 0.]; count])
            .with_inserted_indices(Indices::U32(indices));
            let entity = crate::water_material::spawn_surface(
                commands,
                asset.water_color,
                heights.clone(),
                Vec4::new(water.extent, level, water.origin.x, water.origin.y),
                mesh,
                Transform::IDENTITY,
                crate::water_material::SORT_OUTSIDE,
            );
            commands
                .entity(entity)
                .insert((Preparing, NoFrustumCulling));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use reverserally_engine::assets::{track::Track, visual};

    fn load(name: &str) -> crate::track::Asset {
        try_load(name).unwrap()
    }

    fn try_load(name: &str) -> anyhow::Result<crate::track::Asset> {
        let root = std::path::PathBuf::from(env!("GAME_ROOT")).join("assets");
        let palette = visual::Palette::load(
            Some(root.join("palettes/RR/ReverseRally.pal").to_str().unwrap()),
            &[],
        )?;
        let path = root.join("tracks").join(name);
        let track = Track::decode(&std::fs::read(&path)?)?;
        let mut asset = crate::track::Asset::from_view(visual::track(
            &track,
            &path,
            &palette,
            false,
            visual::TrackUse::Race { cars: 1 },
            0,
            None,
        )?)?;
        asset.validate()?;
        if let Some(scenery) = &mut asset.scenery {
            scenery.prepare(graphics());
        }
        Ok(asset)
    }

    fn graphics() -> crate::graphics::Settings {
        crate::graphics::Settings::from_options(
            crate::graphics::TerrainFilter::Classic,
            false,
            crate::graphics::ShadowMode::Full,
            crate::graphics::Antialiasing::Off,
            2048,
            4,
        )
    }

    #[test]
    fn terrain_meets_the_boundary_exactly_and_settles_away_from_it() {
        for name in ["../../fixtures/oval.trk", "RR/Aragon.track"] {
            let asset = load(name);
            let land = Land {
                profile: Profile::new(&asset, has_water(&asset), &[]),
                lakes: Vec::new(),
                forest: None,
            };
            let grid = Grid::new(&asset, &land);
            let profile = &land.profile;
            let side = height_side(&asset.heights);
            let scale = height_scale(&asset.heights);
            let size = asset.world_size;
            // The first ring shares the track mesh's boundary vertices.
            for i in 0..side {
                let x = i as f32 / (side - 1) as f32 * size;
                assert_eq!(grid.coords[grid.first + i], x);
                assert_eq!(
                    grid.at(grid.first + i, grid.first),
                    height_sample(&asset.heights, i) * scale
                );
                assert_eq!(
                    grid.at(grid.last, grid.first + i),
                    height_sample(&asset.heights, i * side + side - 1) * scale
                );
            }
            // Just outside, terrain continues the boundary profile.
            for i in (0..side).step_by(7) {
                let x = i as f32 / (side - 1) as f32 * size;
                let edge = height_sample(&asset.heights, i) * scale;
                assert!((profile.height(x, -0.01) - edge).abs() < 0.05, "{name} {i}");
            }
            // Far from dry boundary sections it settles on the base height
            // plus bounded hills, which grow from the edge.
            let n = profile.edge.values.len() / 4;
            for j in (0..n).step_by(5) {
                if profile.channel.mean(j as f32, profile.bank) > 0. {
                    continue;
                }
                let far = profile.height(j as f32 * profile.step, -size * 4.);
                let hills = profile.rolling + profile.distant;
                assert!(far >= profile.base && far <= profile.base + hills + 1e-3);
            }
            assert_eq!(grid.coords.len(), grid.last + grid.first + 1);
            assert!(grid.coords.windows(2).all(|w| w[0] < w[1]));
            assert!(*grid.coords.last().unwrap() >= size + MIN_EXTENT);
        }
    }

    #[test]
    fn preparation_is_repeatable_bounded_and_keeps_trees_dry_and_clear_of_the_view() {
        let asset = load("RR/Aragon.track");
        let views = views(&asset, Some((57., 0.)));
        let first = prepare(&asset, &graphics(), &views).unwrap();
        let second = prepare(&asset, &graphics(), &views).unwrap();
        assert_eq!(first.report, second.report);
        assert!(first.report["trees"]["triangles"].as_u64().unwrap() <= TREE_TRIANGLES as u64);
        let water = first.water.as_ref().expect("outside water");
        assert!(water.surfaces.iter().all(|(_, mesh)| !mesh.is_empty()));
        let size = asset.world_size;
        for chunk in &first.trees {
            for p in chunk.primitives_for_tests() {
                if !reverserally_engine::gr2_objects::is_tree(p.kind) {
                    continue;
                }
                let [x, _, z] = p.points[0];
                assert!(!asset.contains(x, z), "tree inside track at {x},{z}");
            }
        }
        let tree = Tree {
            template: 0,
            position: [size * 0.5, asset.height(size * 0.5, 0.), -2.],
            heading: 0.,
            distance: 2.,
        };
        let template = Template {
            species: Species {
                kind: 159,
                style: 0,
            },
            weight: 1.,
            height: 10.,
            radius: 2.,
            triangles: 300,
            faces: Vec::new(),
        };
        // A camera south of the track looks over the z=0 edge.
        let south = [View::Direction(Vec3::new(0., -0.8, -0.6).normalize())];
        let ground = tree.position[1];
        assert!(occludes(&south, size, &tree, &template, ground));
        let north = [View::Direction(Vec3::new(0., -0.8, 0.6).normalize())];
        assert!(!occludes(&north, size, &tree, &template, ground));
        // A tree on a hill hides more of a lower track edge.
        let raised = Tree {
            position: [size * 0.5, ground + 4., -11.],
            ..tree
        };
        assert!(!occludes(&south, size, &raised, &template, ground + 4.));
        assert!(occludes(&south, size, &raised, &template, ground));
    }

    #[test]
    #[ignore = "slow: prepares every bundled track"]
    fn every_bundled_track_prepares() {
        let root = std::path::PathBuf::from(env!("GAME_ROOT")).join("assets/tracks");
        let mut stack = vec![root.clone()];
        let mut failures = Vec::new();
        while let Some(directory) = stack.pop() {
            for entry in std::fs::read_dir(directory).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    stack.push(path);
                    continue;
                }
                if !path.extension().is_some_and(|e| e == "trk" || e == "track") {
                    continue;
                }
                let name = path
                    .strip_prefix(&root)
                    .unwrap()
                    .to_string_lossy()
                    .into_owned();
                let result = try_load(&name).and_then(|asset| {
                    let prepared = prepare(&asset, &graphics(), &views(&asset, Some((57., 0.))))?;
                    let triangles = prepared.report["trees"]["triangles"].as_u64().unwrap_or(0);
                    ensure!(
                        triangles <= (TREE_TRIANGLES + EDGE_TRIANGLES) as u64,
                        "tree budget"
                    );
                    Ok(prepared.report)
                });
                match result {
                    Ok(report) => eprintln!("{name}: {report}"),
                    Err(error) => failures.push(format!("{name}: {error:#}")),
                }
            }
        }
        assert!(failures.is_empty(), "{failures:#?}");
    }
}
