//! Cosmetic road mist, wheel splashes and boat-like wakes. History is transient
//! and read-only with respect to the native world, including its particle pool
//! and RNG.
use crate::{
    bridge::State,
    cloud_material::{CloudClearance, CloudMaterial},
};
#[cfg(feature = "graphics")]
use crate::{
    cloud_material::Clearance,
    render_shared::{Car, ViewState},
    simulation::Simulation,
};
use bevy::{
    asset::RenderAssetUsages,
    camera::visibility::NoFrustumCulling,
    image::ImageSampler,
    light::{NotShadowCaster, NotShadowReceiver},
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};
use reverserally_engine::terrain_data::{
    height_sample, height_scale, height_side, validate_heights,
};
use reverserally_visual::visual_lighting::ground_lighting::smooth;
use std::{collections::VecDeque, sync::Arc};

const CAPACITY: usize = 64; // per car; at most six Modern puffs or 24 Classic motes per emission
const MIST_SECONDS: f32 = 0.45;
const LIFE_TICKS: u64 = 45;
const MIST_INTERVAL_TICKS: u64 = 3;
const WAKE_INTERVAL_TICKS: u64 = 3;
const WAKE_TICKS: u64 = 260;
const WAKE_SECONDS: f32 = WAKE_TICKS as f32 * 0.01;
const CHURN_SECONDS: f32 = 0.9;
const WAKE_CAPACITY: usize = 96; // per car; a continuous wake keeps at most 87
/// Deep-water Kelvin wake half-angle, tan(19.47 degrees).
const KELVIN: f32 = 0.354;

pub struct Surface {
    size: f32,
    level: f32,
    heights: Vec<u8>,
}
impl Surface {
    pub fn from_track(
        track: &reverserally_engine::assets::visual::TrackView,
        heights: &[u8],
    ) -> Option<Arc<Self>> {
        let size = f32::from(track.world_size);
        let level = track.water_level as f32;
        let heights = heights.to_vec();
        (size > 0. && size.is_finite() && level.is_finite() && validate_heights(&heights).is_ok())
            .then(|| {
                Arc::new(Self {
                    size,
                    level,
                    heights,
                })
            })
    }
    fn wet(&self, p: Vec3) -> bool {
        if !(0. ..=self.size).contains(&p.x) || !(0. ..=self.size).contains(&p.z) {
            return false;
        }
        let side = height_side(&self.heights);
        let uv = Vec2::new(p.x, p.z) * ((side - 1) as f32 / self.size);
        let x = (uv.x as usize).min(side - 2);
        let z = (uv.y as usize).min(side - 2);
        let a = uv.x - x as f32;
        let b = uv.y - z as f32;
        let h = |x, z| height_sample(&self.heights, z * side + x) * height_scale(&self.heights);
        let height = (h(x, z) * (1. - a) + h(x + 1, z) * a) * (1. - b)
            + (h(x, z + 1) * (1. - a) + h(x + 1, z + 1) * a) * b;
        // The same dry margin as `DRY_MARGIN` in `water.wgsl`.
        height < self.level - 0.015
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Emission {
    road: bool,
    origin: Vec3, // rendering axes
    velocity: Vec3,
    sweep: Vec3,
    tick: u64,
    strength: f32,
    seed: u32,
}

/// One sample of a car's path through standing water, in rendering axes.
#[derive(Clone, Copy, Debug, PartialEq)]
struct WakePoint {
    bow: Vec3, // front centre, on the water surface
    forward: Vec2,
    tick: u64,
    speed: f32,
    distance: f32, // travelled along this car's wakes; anchors foam detail
    beam: f32,     // half the car's width
    length: f32,   // bow to stern
    strength: f32,
    start: bool, // first sample after entering water; never joins the previous one
}

#[derive(Clone, Default)]
pub struct History {
    surface: Option<Arc<Surface>>,
    radii: [f32; 4],
    wet: [bool; 4],
    standing: [bool; 4],
    last: [u64; 4],
    previous: Option<(u64, Vec3)>,
    emissions: VecDeque<Emission>,
    wake: VecDeque<WakePoint>,
    wake_last: Option<u64>,
    wake_distance: f32,
    bow: f32,
}
impl History {
    pub fn wheel_submerged(&self, wheel: usize) -> bool {
        self.standing[wheel]
    }
    pub fn configure(
        &mut self,
        surface: Option<Arc<Surface>>,
        visual: &reverserally_engine::assets::visual::Car,
    ) {
        self.surface = surface;
        self.radii = std::array::from_fn(|i| visual.wheels.get(i).map_or(0.3, |w| w.radius));
    }
    pub fn clear(&mut self) {
        self.emissions.clear();
        self.previous = None;
        self.wet = [false; 4];
        self.standing = [false; 4];
        self.last = [0; 4];
        self.wake.clear();
        self.wake_last = None;
        self.wake_distance = 0.;
    }
    pub fn observe(&mut self, tick: u64, state: &State, mounts: &[Vec3]) {
        self.observe_weather(tick, state, mounts, Default::default());
    }
    pub fn observe_weather(
        &mut self,
        tick: u64,
        state: &State,
        mounts: &[Vec3],
        water: reverserally_engine::local_water::WheelWater,
    ) {
        let v = &state.values;
        let vec = |i| Vec3::new(v[i] as f32, v[i + 1] as f32, v[i + 2] as f32);
        let pos = vec(0);
        if let Some((seen, old)) = self.previous {
            if tick == seen {
                return; // repeated render frames/pause cannot emit
            }
            if tick != seen + 1 || pos.distance_squared(old) > 9. {
                self.clear(); // seek, teleport or discontinuous observation
            }
        }
        self.previous = Some((tick, pos));
        while self
            .emissions
            .front()
            .is_some_and(|e| tick > e.tick + if e.road { LIFE_TICKS } else { 80 })
        {
            self.emissions.pop_front();
        }
        while self
            .wake
            .front()
            .is_some_and(|w| tick > w.tick + WAKE_TICKS)
        {
            self.wake.pop_front();
        }
        let Some(surface) = self.surface.clone() else {
            return;
        };
        let (velocity, angular, right, up, forward) = (vec(3), vec(6), vec(9), vec(12), vec(15));
        self.observe_wake(tick, &surface, pos, velocity, [right, up, forward], mounts);
        for (wheel, mount) in mounts.iter().take(4).enumerate() {
            let offset = right * mount.x + up * mount.y + forward * mount.z;
            let p = pos + offset;
            let motion = velocity + angular.cross(offset);
            let speed = Vec2::new(motion.x, motion.z).length();
            let radius = self.radii[wheel].max(0.05);
            let wetness = water.wetness[wheel];
            let road = water.paved[wheel]
                && wetness > 0.
                && v[20 + wheel] > 0.001
                && speed > 2.
                && (0. ..=surface.size).contains(&p.x)
                && (0. ..=surface.size).contains(&p.z);
            let standing = surface.wet(p)
                && p.y - radius < surface.level
                && p.y + radius > surface.level
                && speed > 2.;
            let wet = standing || road;
            // Rear tyres feed a continuous road wake without requiring a skid.
            // Standing-water splashes still use all four wheels.
            let interval = if standing { 5 } else { MIST_INTERVAL_TICKS };
            if wet
                && (standing || wheel >= 2)
                && (!self.wet[wheel] || tick >= self.last[wheel] + interval)
            {
                let strength = if standing {
                    ((speed - 2.) / 22.).clamp(0., 1.)
                } else {
                    ((speed - 2.) / 16.).clamp(0., 1.) * wetness
                };
                let side = if mount.x < 0. { -1. } else { 1. };
                let launch = if standing {
                    motion * 0.18 + right * side * (1.5 + strength * 3.5)
                } else {
                    motion * -0.06 + right * side * 0.35
                };
                self.emissions.push_back(Emission {
                    road: !standing,
                    origin: Vec3::new(
                        p.x,
                        if standing {
                            surface.level + 0.035
                        } else {
                            p.y - radius + 0.3
                        },
                        -p.z,
                    ),
                    velocity: Vec3::new(
                        launch.x,
                        if standing {
                            2. + strength * 4.
                        } else {
                            0.8 + strength * 1.2
                        },
                        -launch.z,
                    ),
                    // Fill the travelled segment between emissions, including
                    // at high speed, with the existing bounded puff copies.
                    sweep: if standing {
                        Vec3::ZERO
                    } else {
                        Vec3::new(motion.x, 0., -motion.z) * (interval as f32 * 0.01)
                    },
                    tick,
                    strength,
                    seed: (tick as u32)
                        .wrapping_mul(31)
                        .wrapping_add(wheel as u32 * 739),
                });
                self.last[wheel] = tick;
                if self.emissions.len() > CAPACITY {
                    self.emissions.pop_front();
                }
            }
            self.wet[wheel] = wet;
            self.standing[wheel] = standing;
        }
    }

    // Sample the hull's path while it moves through standing water. Wheels may
    // be fully submerged: a floating or wading car still pushes a wake.
    fn observe_wake(
        &mut self,
        tick: u64,
        surface: &Surface,
        pos: Vec3,
        velocity: Vec3,
        [right, up, forward]: [Vec3; 3],
        mounts: &[Vec3],
    ) {
        let mut wet = false;
        let (mut beam, mut bow, mut stern) = (0.4_f32, 0.5_f32, -0.5_f32);
        for (wheel, mount) in mounts.iter().take(4).enumerate() {
            let radius = self.radii[wheel].max(0.05);
            let p = pos + right * mount.x + up * mount.y + forward * mount.z;
            wet |= surface.wet(p) && p.y - radius < surface.level;
            beam = beam.max(mount.x.abs() + radius * 0.5);
            bow = bow.max(mount.z + radius);
            stern = stern.min(mount.z - radius);
        }
        self.bow = bow;
        let heading = Vec2::new(forward.x, -forward.z);
        let speed = Vec2::new(velocity.x, velocity.z).length();
        if !wet || speed < 1.5 || pos.y < surface.level - 1.5 || heading.length_squared() < 0.01 {
            self.wake_last = None;
            return;
        }
        if self
            .wake_last
            .is_some_and(|last| tick < last + WAKE_INTERVAL_TICKS)
        {
            return;
        }
        let start = self.wake_last.is_none();
        let front = pos + forward * bow;
        let point = Vec3::new(front.x, surface.level + 0.02, -front.z);
        if !start && let Some(previous) = self.wake.back() {
            self.wake_distance += previous.bow.distance(point);
        }
        self.wake.push_back(WakePoint {
            bow: point,
            forward: heading.normalize(),
            tick,
            speed,
            distance: self.wake_distance,
            beam,
            length: bow - stern,
            strength: smooth(1.5, 13.5, speed),
            start,
        });
        self.wake_last = Some(tick);
        if self.wake.len() > WAKE_CAPACITY {
            self.wake.pop_front();
        }
    }
}

/// Vertex indices at one sample: outer/inner arm edges or left/right churn edges.
type Pair = [u32; 2];

#[derive(Default)]
struct WakeStrips {
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    uv: Vec<[f32; 2]>,
    age: Vec<[f32; 2]>,
    colors: Vec<[f32; 4]>,
    indices: Vec<u32>,
}

/// One wake vertex in world space, before it is placed relative to the mesh origin.
struct WakeVertex {
    p: Vec3,
    normal: Vec2,
    uv: [f32; 2],
    age: [f32; 2],
    alpha: f32,
}

impl WakeStrips {
    fn vertex(&mut self, surface: &Surface, origin: Vec3, v: WakeVertex) -> u32 {
        // Vertices over land fade out; ordinary depth testing hides the rest
        // of any strip running beneath the shore.
        let p = v.p;
        let wet = surface.wet(Vec3::new(p.x, p.y, -p.z));
        self.positions.push((p - origin).to_array());
        self.normals.push([v.normal.x, 0., v.normal.y]);
        self.uv.push(v.uv);
        self.age.push(v.age);
        self.colors
            .push([1., 1., 1., if wet { v.alpha } else { 0. }]);
        self.positions.len() as u32 - 1
    }

    fn mesh(mut self) -> Mesh {
        if self.positions.is_empty() {
            // A nonempty degenerate mesh keeps Bevy's upload/slab allocation valid.
            self.positions = vec![[0.; 3]; 3];
            self.normals = vec![[0., 1., 0.]; 3];
            self.uv = vec![[0.; 2]; 3];
            self.age = vec![[0.; 2]; 3];
            self.colors = vec![[0.; 4]; 3];
            self.indices = vec![0, 1, 2];
        }
        Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::default(),
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, self.uv)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_1, self.age)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.colors)
        .with_inserted_indices(Indices::U32(self.indices))
    }
}

/// A small visible strip with the wake vertex layout, for pipeline warmup.
#[cfg(feature = "graphics")]
pub fn warmup_wake_mesh() -> Mesh {
    let surface = Surface {
        size: 4.,
        level: 1.,
        heights: vec![0; 4096],
    };
    let mut strips = WakeStrips::default();
    for (i, (x, y)) in [(-0.5, -0.5), (0.5, -0.5), (0.5, 0.5), (-0.5, 0.5)]
        .into_iter()
        .enumerate()
    {
        strips.vertex(
            &surface,
            Vec3::new(2., 0., -2.),
            WakeVertex {
                p: Vec3::new(2. + x, y, -2.),
                normal: Vec2::X,
                uv: [i as f32, (i / 2) as f32],
                age: [0.2, (i % 2) as f32],
                alpha: 1.,
            },
        );
    }
    strips.indices = vec![0, 1, 2, 0, 2, 3];
    strips.mesh()
}

/// Diverging arms spread from the bow at the Kelvin angle, trailing a stern
/// churn. Each sample's arm position is fixed by its own age and speed, so
/// turns bend the wake naturally and pausing redraws identical geometry. The
/// optional head joins the newest sample to the displayed bow between samples.
fn wake_strips(
    points: &VecDeque<WakePoint>,
    head: Option<WakePoint>,
    now: f32,
    surface: &Surface,
    origin: Vec3,
    amount: f32,
) -> WakeStrips {
    let mut strips = WakeStrips::default();
    let scale = (amount / 2.).clamp(0., 2.);
    // Per point: [left arm, right arm] vertex pairs and an optional churn pair.
    let mut previous: Option<([Pair; 2], Option<Pair>)> = None;
    for point in points.iter().copied().chain(head) {
        let age = now - point.tick as f32 * 0.01;
        if point.start {
            previous = None;
        }
        if !(0. ..WAKE_SECONDS).contains(&age) {
            previous = None;
            continue;
        }
        let side = Vec2::new(-point.forward.y, point.forward.x);
        let at = |offset: Vec2, along: f32| {
            point.bow + Vec3::new(offset.x, 0., offset.y)
                - Vec3::new(point.forward.x, 0., point.forward.y) * along
        };
        let spread = point.beam * 0.75 + KELVIN * point.speed * age;
        let width = 0.5 + 0.8 * age;
        let inner = (spread - width * 0.5).max(point.beam * 0.3);
        // Fresh foam brightens briefly, then fades over the wake's life.
        let fade = (0.65 + 0.35 * smooth(0., 0.12, age)) * (1. - age / WAKE_SECONDS).powf(1.3);
        let alpha = (fade * point.strength * scale).min(1.);
        let u = point.distance * 0.5;
        let arms = [-1_f32, 1.].map(|sign| {
            let outward = side * sign;
            let outer = strips.vertex(
                surface,
                origin,
                WakeVertex {
                    p: at(outward * (spread + width * 0.5), 0.),
                    normal: outward,
                    uv: [u, 0.],
                    age: [age / WAKE_SECONDS, 0.],
                    alpha,
                },
            );
            let inside = strips.vertex(
                surface,
                origin,
                WakeVertex {
                    p: at(outward * inner, 0.),
                    normal: outward,
                    uv: [u, 1.],
                    age: [age / WAKE_SECONDS, 0.],
                    alpha,
                },
            );
            [outer, inside]
        });
        let churn = (age < CHURN_SECONDS).then(|| {
            let birth = (age / 0.06).clamp(0., 1.);
            let alpha = (point.strength * scale * birth * (1. - age / CHURN_SECONDS).powf(1.2))
                .min(1.)
                * 0.85;
            let half = point.beam * (0.7 + 0.8 * age);
            [-1_f32, 1.].map(|sign| {
                strips.vertex(
                    surface,
                    origin,
                    WakeVertex {
                        p: at(side * sign * half, point.length * 0.9),
                        normal: side * sign,
                        uv: [u, (sign + 1.) * 0.5],
                        age: [age / CHURN_SECONDS, 1.],
                        alpha,
                    },
                )
            })
        });
        if let Some((old_arms, old_churn)) = previous {
            let pairs = old_arms
                .into_iter()
                .zip(arms)
                .map(|(a, b)| (Some(a), Some(b)));
            for (a, b) in pairs.chain([(old_churn, churn)]) {
                if let (Some(a), Some(b)) = (a, b) {
                    strips
                        .indices
                        .extend_from_slice(&[a[0], a[1], b[1], a[0], b[1], b[0]]);
                }
            }
        }
        previous = Some((arms, churn));
    }
    strips
}

fn hash(seed: u32, index: u32) -> f32 {
    let mut v = seed.wrapping_add(index.wrapping_mul(374761393));
    v = (v ^ (v >> 13)).wrapping_mul(1274126177);
    (v ^ (v >> 16)) as f32 / u32::MAX as f32
}

// Analytic ballistic motion in simulation time: no per-frame integration.
fn droplet(e: Emission, copy: u32, age: f32) -> Option<(Vec3, Vec3, f32, f32)> {
    if !(0. ..0.8).contains(&age) {
        return None;
    }
    let velocity = e.velocity * (0.7 + hash(e.seed, copy * 3) * 0.6)
        + Vec3::new(
            hash(e.seed, copy * 3 + 1) - 0.5,
            0.,
            hash(e.seed, copy * 3 + 2) - 0.5,
        ) * 2.;
    let position = e.origin + velocity * age - Vec3::Y * (9. * age * age);
    if position.y < e.origin.y - 0.02 {
        return None;
    }
    let alpha = (1. - age / 0.8).powi(2) * (0.45 + e.strength * 0.4);
    Some((
        position,
        velocity - Vec3::Y * (18. * age),
        0.055 + e.strength * 0.075,
        alpha,
    ))
}

// Both styles sample the same tyre path and source clock. Distribute the
// three default samples along each segment, including at high speed.
fn mist_source(e: Emission, copy: u32, age: f32) -> Option<(Vec3, Vec3, f32)> {
    if !(0. ..MIST_SECONDS).contains(&age) || e.strength <= 0. {
        return None;
    }
    let spread = Vec3::new(
        hash(e.seed, copy * 3) - 0.5,
        hash(e.seed, copy * 3 + 1) * 0.6,
        hash(e.seed, copy * 3 + 2) - 0.5,
    );
    let origin = e.origin - e.sweep * ((copy % 3) as f32 / 3.);
    Some((origin, spread, e.strength * smooth(0., 0.045, age)))
}

// Keep two distinct roots at the tyres. Let the spray spread behind the
// car, fading as it broadens so overlapping trails still show the road.
fn mist(e: Emission, copy: u32, age: f32) -> Option<(Vec3, f32, f32)> {
    let (origin, spread, birth) = mist_source(e, copy, age)?;
    let drift = e.velocity * Vec3::new(2.8, 0.7, 2.8);
    let p = origin - Vec3::Y * 0.1 + drift * age + spread * (0.24 + age * 2.);
    let size = (0.7 + age * 5.5) * (0.6 + e.strength * 0.4);
    let alpha = 0.22 * birth * (1. - age / MIST_SECONDS).powf(1.35);
    Some((p, size, alpha))
}

// Stretch along the segment as seen by this camera. Looking straight
// down the trail foreshortens it to a round footprint.
fn mist_axes(sweep: Vec3, camera: &Transform) -> (Vec3, Vec3, f32) {
    let back = *camera.back();
    let projected = sweep - back * sweep.dot(back);
    let along = projected.try_normalize().unwrap_or(*camera.right());
    (along, back.cross(along), projected.length())
}

fn mist_billboard_center(center: Vec3, radius: f32, camera: &Transform) -> Vec3 {
    // Draw the cloud's near surface instead of a sheet through its middle.
    // This keeps fresh mist in front of rear tyres rather than slicing through
    // them. Movement along view depth preserves its orthographic footprint;
    // normal depth testing still occludes spray behind foreground scenery.
    center + *camera.back() * radius
}

// Default amount 2 preserves three drops per emission. Fractional final drops
// fade continuously; amount 4 stays bounded at six drops with the same history.
fn droplet_weight(amount: f32, copy: u32) -> f32 {
    (amount.clamp(0., 4.) * 1.5 - copy as f32).clamp(0., 1.)
}

// Classic uses the same transient emissions, with small square motes instead
// of expanding mist, stretched drops or foam. Size never changes their motion.
fn classic_mote(e: Emission, copy: u32, age: f32, size: u16) -> Option<(Vec3, f32, f32)> {
    if size == 0 {
        return None;
    }
    let (mut position, alpha) = if e.road {
        let (origin, spread, birth) = mist_source(e, copy, age)?;
        let position = origin + e.velocity * age + spread * (0.5 + age * 2.5);
        (position, 0.96 * birth * (1. - age / MIST_SECONDS).powf(1.1))
    } else {
        let (position, _, _, alpha) = droplet(e, copy, age)?;
        (position, alpha)
    };
    // Separate newborn drops before their ballistic velocities have diverged.
    // This fixed birth spread is independent of the size preference and camera.
    position += Vec3::new(
        hash(e.seed, copy * 3 + 211) - 0.5,
        hash(e.seed, copy * 3 + 212) * 0.4,
        hash(e.seed, copy * 3 + 213) - 0.5,
    ) * 0.8;
    let half = (0.05 + hash(e.seed, copy + 97) * 0.04) * f32::from(size) / 100.;
    Some((position, half, alpha))
}

#[derive(Component)]
pub struct Spray {
    player: usize,
}

/// One boat-like wake mesh per car, drawn over the water plane.
#[derive(Component)]
pub struct Wake {
    player: usize,
}

#[derive(Default)]
struct Quads {
    positions: Vec<[f32; 3]>,
    uv: Vec<[f32; 2]>,
    colors: Vec<[f32; 4]>,
    indices: Vec<u32>,
}
impl Quads {
    fn push(&mut self, center: Vec3, side: Vec3, up: Vec3, alpha: f32, tile: u8, light: f32) {
        let start = self.positions.len() as u32;
        let u = f32::from(tile) / 2.;
        for (offset, uv) in [
            (-side - up, [u, 1.]),
            (side - up, [u + 0.5, 1.]),
            (side + up, [u + 0.5, 0.]),
            (-side + up, [u, 0.]),
        ] {
            self.positions.push((center + offset).to_array());
            // A constant centre sample leaves Classic squares completely flat,
            // including their edges, while retaining the shared spray material.
            self.uv.push(if tile == 2 { [0.25, 0.5] } else { uv });
            self.colors.push([0.79 * light, 0.91 * light, light, alpha]);
        }
        self.indices
            .extend_from_slice(&[start, start + 1, start + 2, start, start + 2, start + 3]);
    }
    fn mesh(mut self) -> Mesh {
        if self.positions.is_empty() {
            // A nonempty degenerate mesh keeps Bevy's upload/slab allocation valid.
            self.push(Vec3::ZERO, Vec3::ZERO, Vec3::ZERO, 0., 0, 1.);
        }
        let normals = vec![[0., 1., 0.]; self.positions.len()];
        Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::default(),
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, self.uv)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.colors)
        .with_inserted_indices(Indices::U32(self.indices))
    }
    #[cfg(feature = "graphics")]
    fn illuminate(&mut self, light: crate::rain_lights::Sample, origin: Vec3) {
        if light.strength == 0. {
            return;
        }
        // Reuse the existing vertex colors: no extra draw, shader loop or
        // transparent layer. Only this car's short-range lamp lights its wake.
        for (position, color) in self.positions.iter().zip(&mut self.colors) {
            let glow = light.at(origin + Vec3::from_array(*position));
            color[0] += 2.5 * glow;
            color[1] *= 1. - 0.65 * glow;
            color[2] *= 1. - 0.8 * glow;
        }
    }
}

fn spray_image() -> Image {
    let mut pixels = Vec::with_capacity(64 * 32 * 4);
    for y in 0..32 {
        for x in 0..64 {
            let p = Vec2::new((x % 32) as f32 + 0.5, y as f32 + 0.5) / 16. - Vec2::ONE;
            let r = p.length();
            // Atlas tiles: droplet, mist elongated along the tyre path.
            let alpha = if x < 32 {
                ((1. - r * r).max(0.)).powi(2)
            } else {
                (1. - r * r).max(0.).powi(2) * (0.85 + 0.15 * (p.x * 2. + p.y * 12.).sin())
            };
            pixels.extend_from_slice(&[255, 255, 255, (alpha * 255.) as u8]);
        }
    }
    let mut image = Image::new(
        Extent3d {
            width: 64,
            height: 32,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        pixels,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    );
    image.sampler = ImageSampler::linear();
    image
}

pub fn spawn(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<CloudMaterial>,
    images: &mut Assets<Image>,
    count: usize,
) {
    let texture = images.add(spray_image());
    let material = materials.add(CloudMaterial {
        base: StandardMaterial {
            base_color_texture: Some(texture),
            alpha_mode: AlphaMode::Blend,
            unlit: true,
            cull_mode: None,
            ..default()
        },
        extension: CloudClearance::default(),
    });
    for player in 0..count {
        commands.spawn((
            Spray { player },
            Mesh3d(meshes.add(Quads::default().mesh())),
            MeshMaterial3d(material.clone()),
            Transform::default(),
            Visibility::Hidden,
            NoFrustumCulling,
            NotShadowCaster,
            NotShadowReceiver,
        ));
    }
    #[cfg(feature = "graphics")]
    {
        let wakes: Vec<_> = (0..count)
            .map(|_| meshes.add(WakeStrips::default().mesh()))
            .collect();
        commands.queue(move |world: &mut World| {
            world.init_resource::<Assets<crate::water_material::WakeMaterial>>();
            let material = world
                .resource_mut::<Assets<crate::water_material::WakeMaterial>>()
                .add(crate::water_material::wake_material());
            for (player, mesh) in wakes.into_iter().enumerate() {
                // Foam receives the scene's shadows like the water beneath it.
                world.spawn((
                    Wake { player },
                    Mesh3d(mesh),
                    MeshMaterial3d(material.clone()),
                    Transform::default(),
                    Visibility::Hidden,
                    NoFrustumCulling,
                    NotShadowCaster,
                ));
            }
        });
    }
}

type SprayData<'a> = (
    &'a Spray,
    &'a Mesh3d,
    &'a MeshMaterial3d<CloudMaterial>,
    &'a mut Transform,
    &'a mut Visibility,
);
#[cfg(feature = "graphics")]
type WakeData<'a> = (&'a Wake, &'a Mesh3d, &'a mut Transform, &'a mut Visibility);
type ViewOnly = (With<Camera3d>, Without<Spray>, Without<Wake>);
type CarOnly = (Without<Spray>, Without<Wake>);
#[cfg(feature = "graphics")]
type WakeOnly = (Without<Camera3d>, Without<Spray>, Without<Car>);
#[cfg(feature = "graphics")]
type Presentation<'w> = (
    Res<'w, ViewState>,
    Res<'w, crate::particle_debug::DebugControls>,
    Res<'w, crate::track::View>,
    Option<Res<'w, crate::rain_lights::Samples>>,
    Option<Res<'w, crate::weather::Precipitation>>,
    Option<Res<'w, crate::loading::Screen>>,
);

/// The spray and wake entities and the mesh and material assets they draw from.
#[cfg(feature = "graphics")]
#[derive(bevy::ecs::system::SystemParam)]
pub struct Drawn<'w, 's> {
    sprites: Query<'w, 's, SprayData<'static>, (Without<Camera3d>, Without<Wake>)>,
    wakes: Query<'w, 's, WakeData<'static>, WakeOnly>,
    meshes: ResMut<'w, Assets<Mesh>>,
    materials: ResMut<'w, Assets<CloudMaterial>>,
}

#[cfg(feature = "graphics")]
pub fn update(
    sim: NonSend<Simulation>,
    presentation: Presentation<'_>,
    camera: Single<&Transform, ViewOnly>,
    cars: Query<(&Car, &Transform), CarOnly>,
    drawn: Drawn<'_, '_>,
) {
    let (view, settings, ground, rain_lights, precipitation, loading) = presentation;
    let Drawn {
        mut sprites,
        mut wakes,
        mut meshes,
        mut materials,
    } = drawn;
    let classic = settings.smoke_dust_style == crate::particle_debug::SmokeDustStyle::Classic;
    #[cfg(feature = "ai-profile")]
    let _profile = reverserally_engine::ai_profile::CpuScope::new("water_effects");
    let clearance = Clearance {
        cars: crate::cloud_material::human_car_positions(
            cars.iter().map(|(car, transform)| (car.0, transform)),
            &sim.bridge.ai,
        ),
        right: (*camera.right()).extend(0.),
        up: (*camera.up()).extend(0.),
        stream: Vec4::new(0., 0., 9., 0.),
        ..default()
    };
    // All spray meshes share this material; update it once, after cars and
    // camera have taken their displayed poses, even when simulation is paused.
    if let Some((_, _, handle, _, _)) = sprites.iter().next()
        && let Some(mut material) = materials.get_mut(&handle.0)
        && material.extension.clearance != clearance
    {
        material.extension.clearance = clearance;
    }
    let tick = sim
        .network
        .as_ref()
        .and_then(|n| n.presentation_tick())
        .unwrap_or(sim.bridge.tick);
    let now = (tick as f32 + view.render_alpha(&sim) - 1.).max(0.) * 0.01;
    // Reversing deliberately shows no forward-age history, like tyre streams.
    let hidden = sim.reverse_playback() || sim.replay_seeking() || settings.water.amount <= 0.;
    for (wake, mesh, mut transform, mut visibility) in &mut wakes {
        *visibility = Visibility::Hidden;
        // Classic keeps its flat motes without foam, like its other water.
        if hidden || classic {
            continue;
        }
        let Some(history) = sim.trails.get(wake.player).map(|t| &t.water) else {
            continue;
        };
        let Some(surface) = &history.surface else {
            continue;
        };
        let v = &sim.current.cars[wake.player].values;
        let origin = Vec3::new(v[0] as f32, surface.level, -v[2] as f32);
        *transform = Transform::from_translation(origin);
        // Join the newest sample to the displayed bow while still afloat.
        let head = history.wake.back().and_then(|last| {
            let pose = cars.iter().find(|(car, _)| car.0 == wake.player)?.1;
            let forward = pose.rotation * Vec3::Z;
            let heading = Vec2::new(forward.x, forward.z).try_normalize()?;
            let bow = pose.translation + forward * history.bow;
            let bow = Vec3::new(bow.x, last.bow.y, bow.z);
            (history.wake_last.is_some() && now - last.tick as f32 * 0.01 < 0.08).then(|| {
                WakePoint {
                    bow,
                    forward: heading,
                    tick: last.tick.max((now * 100.).floor() as u64),
                    distance: last.distance + last.bow.distance(bow),
                    start: false,
                    ..*last
                }
            })
        });
        let strips = wake_strips(
            &history.wake,
            head,
            now,
            surface,
            origin,
            settings.water.amount,
        );
        // While loading, the first car's zero-area strip prepares the wake
        // pipeline, including the loading camera's fog variant.
        if !strips.indices.is_empty() || (loading.is_some() && wake.player == 0) {
            *meshes.get_mut(&mesh.0).unwrap() = strips.mesh();
            *visibility = Visibility::Visible;
        }
    }
    // The road stays wet after a shower. Fade the unlit mist with twilight
    // even then, before adding the light from each car's rain lamp.
    let road_light = if precipitation.is_some_and(|p| p.snow) {
        1.
    } else {
        crate::weather::rain_light(&sim)
    };
    for (sprite, mesh, _, mut transform, mut visibility) in &mut sprites {
        *visibility = Visibility::Hidden;
        if hidden || (classic && settings.particle_size == 0) {
            continue;
        }
        let Some(history) = sim.trails.get(sprite.player).map(|t| &t.water) else {
            continue;
        };
        let v = &sim.current.cars[sprite.player].values;
        let origin = Vec3::new(
            v[0] as f32,
            history.surface.as_ref().map_or(0., |s| s.level),
            -v[2] as f32,
        );
        *transform = Transform::from_translation(origin);
        let mut quads = Quads::default();
        for e in &history.emissions {
            let age = now - e.tick as f32 * 0.01;
            if classic {
                // At most 24 motes per emission within the fixed history cap.
                for copy in 0..24 {
                    let weight =
                        (settings.water.amount.clamp(0., 4.) * 6. - copy as f32).clamp(0., 1.);
                    if weight <= 0. {
                        continue;
                    }
                    let Some((p, half, alpha)) =
                        classic_mote(*e, copy, age, settings.particle_size)
                    else {
                        continue;
                    };
                    if ground
                        .asset
                        .as_ref()
                        .is_some_and(|t| !t.contains(p.x, -p.z) || p.y < t.height(p.x, -p.z) + 0.02)
                    {
                        continue;
                    }
                    quads.push(
                        p - origin,
                        *camera.right() * half,
                        *camera.up() * half,
                        alpha * weight,
                        2,
                        if e.road { road_light } else { 1. },
                    );
                }
                continue;
            }
            if e.road {
                let (along, across, length) = mist_axes(e.sweep, &camera);
                for copy in 0..6 {
                    let weight = droplet_weight(settings.water.amount, copy);
                    if weight <= 0. {
                        continue;
                    }
                    let Some((mut p, size, alpha)) = mist(*e, copy, age) else {
                        continue;
                    };
                    if let Some(t) = &ground.asset {
                        if !t.contains(p.x, -p.z) {
                            continue;
                        }
                        p.y = p.y.max(t.height(p.x, -p.z) + size * 0.35);
                    }
                    quads.push(
                        mist_billboard_center(p, size, &camera) - origin,
                        along * (size + length * 0.8),
                        across * size,
                        alpha * weight,
                        1,
                        road_light,
                    );
                }
                continue;
            }
            for copy in 0..6 {
                let weight = droplet_weight(settings.water.amount, copy);
                if weight <= 0. {
                    continue;
                }
                let Some((p, velocity, size, alpha)) = droplet(*e, copy, age) else {
                    continue;
                };
                if ground
                    .asset
                    .as_ref()
                    .is_some_and(|t| !t.contains(p.x, -p.z) || p.y < t.height(p.x, -p.z) + 0.02)
                {
                    continue;
                }
                let forward = *camera.forward();
                let up = (velocity - forward * velocity.dot(forward))
                    .try_normalize()
                    .unwrap_or(*camera.up());
                let side = forward.cross(up).normalize_or_zero();
                quads.push(
                    p - origin,
                    side * size,
                    up * size * 1.9,
                    alpha * weight,
                    0,
                    1.,
                );
            }
        }
        if !quads.positions.is_empty() {
            if let Some(lights) = &rain_lights {
                quads.illuminate(lights.0[sprite.player], origin);
            }
            *meshes.get_mut(&mesh.0).unwrap() = quads.mesh();
            *visibility = Visibility::Visible;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn setup() -> (History, State, Vec<Vec3>) {
        let mut h = History {
            surface: Some(Arc::new(Surface {
                size: 100.,
                level: 6.6,
                heights: vec![128; 4096],
            })),
            radii: [0.3; 4],
            ..default()
        };
        h.clear();
        let mut s = State { values: [0.; 25] };
        s.values[..6].copy_from_slice(&[50., 6.7, 50., 0., 0., 20.]);
        s.values[9] = 1.;
        s.values[13] = 1.;
        s.values[17] = 1.;
        (
            h,
            s,
            vec![
                Vec3::new(-1., 0., 1.),
                Vec3::new(1., 0., 1.),
                Vec3::new(-1., 0., -1.),
                Vec3::new(1., 0., -1.),
            ],
        )
    }
    #[test]
    fn shallow_contact_emits_outward_spray_without_changing_state_and_pause_does_not_emit() {
        let (mut h, s, mounts) = setup();
        let original = s;
        h.observe(1, &s, &mounts);
        assert_eq!(h.emissions.len(), 4);
        assert!(h.emissions[0].velocity.x < 0. && h.emissions[1].velocity.x > 0.);
        let saved = h.emissions.clone();
        h.observe(1, &s, &mounts);
        assert_eq!(h.emissions, saved);
        assert_eq!(s, original);
        let p = droplet(h.emissions[0], 0, 0.2).unwrap().0;
        assert!(p.y > 6.6);
        assert!(droplet(h.emissions[0], 0, 0.9).is_none());
    }
    #[test]
    fn dry_stationary_airborne_submerged_and_outside_wheels_do_not_spray() {
        for (y, speed, x, level) in [
            (6.7, 0., 50., 6.6),
            (8., 20., 50., 6.6),
            (5., 20., 50., 6.6),
            (6.7, 20., -5., 6.6),
            (6.7, 20., 50., 6.3),
        ] {
            let (mut h, mut s, mounts) = setup();
            s.values[0] = x;
            s.values[1] = y;
            s.values[5] = speed;
            Arc::get_mut(h.surface.as_mut().unwrap()).unwrap().level = level;
            h.observe(1, &s, &mounts);
            assert!(
                h.emissions.is_empty(),
                "y={y}, speed={speed}, x={x}, water={level}"
            );
        }
    }
    #[test]
    fn history_is_bounded_expires_and_clears_on_seek_teleport_and_reset() {
        let (mut h, mut s, mounts) = setup();
        for tick in 1..400 {
            h.observe(tick, &s, &mounts);
            assert!(h.emissions.len() <= CAPACITY);
        }
        h.observe(10, &s, &mounts);
        assert!(h.emissions.iter().all(|e| e.tick == 10));
        s.values[0] += 10.;
        h.observe(11, &s, &mounts);
        assert!(h.emissions.iter().all(|e| e.tick == 11));
        s.values[5] = 0.;
        for tick in 12..100 {
            h.observe(tick, &s, &mounts);
        }
        assert!(h.emissions.is_empty());
        h.clear();
        assert!(h.previous.is_none() && h.emissions.is_empty());
        assert!(h.surface.is_some());
    }
}
