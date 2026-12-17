//! Connected presentation trails from existing read-only telemetry. No native session/RNG writes.
use crate::{
    bridge::State,
    cloud_material::{Clearance, CloudClearance, CloudMaterial},
    particle_debug::{DebugControls, MAX_WAKE_SECONDS, Tuning},
};
#[cfg(feature = "graphics")]
use crate::{
    render_shared::{Car, ViewState},
    simulation::Simulation,
};
use bevy::{
    asset::RenderAssetUsages,
    camera::visibility::NoFrustumCulling,
    image::{ImageAddressMode, ImageSampler, ImageSamplerDescriptor},
    light::{NotShadowCaster, NotShadowReceiver},
    mesh::{Indices, PrimitiveTopology, VertexAttributeValues},
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};
use std::collections::VecDeque;

const CAPACITY: usize = 512; // per tyre; independent of frame rate
// Mobile tile GPUs hit heavy alpha-blend overdraw in close Follow camera views;
// keep the strongest youngest trails within a tighter Android screen budget.
#[cfg(target_os = "android")]
const COVERAGE: f32 = 0.75;
#[cfg(not(target_os = "android"))]
const COVERAGE: f32 = 2.; // shared four-screen budget leaves room for wisps
const SMOKE_ONSET_TICKS: u8 = 33; // 330 ms sustained slip before emission
const DUST_SECTION_TICKS: u64 = 15;
const TRAIL_KINDS: [u8; 3] = [3, 5, 7];

fn loose_cloud(kind: u8) -> bool {
    matches!(kind, 5 | 7)
}

fn trail_color(kind: u8) -> LinearRgba {
    match kind {
        3 => Color::srgb(0.80, 0.83, 0.86),
        7 => Color::WHITE,
        _ => Color::srgb(0.84, 0.76, 0.63),
    }
    .to_linear()
}
#[derive(Clone, Copy, Debug, PartialEq)]
struct Node {
    position: Vec3,
    tick: u64,
    kind: u8,
    strength: f32,
    arc: f32,
    chain: u64,
}
#[derive(Clone, Default)]
struct Tyre {
    nodes: VecDeque<Node>,
    active: u8,
    chain: u64,
    head: Option<Node>,
    smoke_ticks: u8,
    dust_contact: Option<(u64, Vec3, u8)>,
    dust_ticks: u8,
}
#[derive(Clone)]
pub struct History {
    pub water: crate::water_effects::History,
    pub wheel_motion: reverserally_visual::car_visual::WheelMotion,
    mounts: Vec<Vec3>,
    world_size: f32,
    tyres: [Tyre; 4],
    tick: u64,
}

impl History {
    pub fn sampled_tick(&self) -> u64 {
        self.tick
    }

    #[cfg(test)]
    pub fn new(visual: &reverserally_engine::assets::visual::Car, world_size: f32) -> Self {
        Self::from_visual(visual, world_size, &Default::default())
    }

    pub fn from_visual(
        visual: &reverserally_engine::assets::visual::Car,
        world_size: f32,
        hd_models: &reverserally_engine::assets::car_hd::storage::Table,
    ) -> Self {
        let radius = match &visual.hd_model_id {
            Some(id) => hd_models.get(id).and_then(|model| model.wheel_radius),
            None => visual
                .hd_model
                .as_ref()
                .and_then(|model| model.wheel_radius),
        };
        let wheels = visual
            .wheels
            .iter()
            .take(4)
            .enumerate()
            .map(|(i, w)| w.with_custom_radius(radius.and_then(|r| r.get(i))))
            .collect();
        let mounts = visual
            .wheels
            .iter()
            .take(4)
            .map(|w| Vec3::from_array(w.position))
            .collect();
        Self {
            water: crate::water_effects::History::default(),
            wheel_motion: reverserally_visual::car_visual::WheelMotion::new(wheels),
            mounts,
            world_size: if world_size.is_finite() && world_size > 0. {
                world_size
            } else {
                255.
            },
            tyres: std::array::from_fn(|_| Tyre::default()),
            tick: 0,
        }
    }
    pub fn clear(&mut self) {
        self.water.clear();
        self.wheel_motion.clear();
        self.tyres = std::array::from_fn(|_| Tyre::default());
        self.tick = 0;
    }
    #[cfg(test)]
    pub fn observe(&mut self, tick: u64, state: &State, material: &[u8]) {
        self.observe_weather(tick, state, material, 0., Default::default());
    }
    #[cfg(any(feature = "graphics", test))]
    pub fn observe_weather(
        &mut self,
        tick: u64,
        state: &State,
        material: &[u8],
        wetness: f32,
        wheel_water: reverserally_engine::local_water::WheelWater,
    ) {
        self.observe_surface(
            tick,
            state,
            (material, material.len().isqrt()),
            wetness,
            wheel_water,
        );
    }
    /// Sample wheel contacts directly from the current raster, including paged simulation maps.
    pub fn observe_surface<M: std::ops::Index<usize, Output = u8> + ?Sized>(
        &mut self,
        tick: u64,
        state: &State,
        (material, side): (&M, usize),
        wetness: f32,
        wheel_water: reverserally_engine::local_water::WheelWater,
    ) {
        self.wheel_motion.observe(tick, state);
        if tick <= self.tick {
            return;
        }
        let continuous = tick == self.tick + 1;
        self.tick = tick;
        self.water
            .observe_weather(tick, state, &self.mounts, wheel_water);
        let v = &state.values;
        let vec = |i| Vec3::new(v[i] as f32, v[i + 1] as f32, v[i + 2] as f32);
        let (pos, velocity, angular, right, up, forward) =
            (vec(0), vec(3), vec(6), vec(9), vec(12), vec(15));
        for (wheel, mount) in self.mounts.iter().enumerate() {
            let offset = right * mount.x + up * mount.y + forward * mount.z;
            let p = pos + offset;
            let motion = velocity + angular.cross(offset);
            let speed = Vec2::new(motion.x, motion.z).length();
            let sideways = motion.dot(right).abs();
            let surface = if side == 0 {
                0
            } else {
                let scale = side as f32 / self.world_size;
                let x = (p.x * scale).clamp(0., (side - 1) as f32) as usize;
                let z = (p.z * scale).clamp(0., (side - 1) as f32) as usize;
                material[z * side + x]
            };
            let tyre = &mut self.tyres[wheel];
            // Qualifying slide duration belongs to the tyre, not its surface.
            // Rolling dust alone must never prime smoke on the next road pixel.
            let sliding = signal(
                1,
                v[20 + wheel] as f32,
                speed,
                sideways,
                wheel >= 2,
                continuous && tyre.smoke_ticks >= SMOKE_ONSET_TICKS,
            )
            .0 == 3;
            tyre.smoke_ticks = if sliding {
                if continuous {
                    tyre.smoke_ticks.saturating_add(1)
                } else {
                    1
                }
            } else {
                0
            };
            // Rear slip-angle proxy, NOT the kernel slip field. Front mounts
            // follow the chassis basis rather than the steered tyre direction,
            // so their lateral velocity must not trigger turn smoke.
            let (mut kind, mut strength) = signal(
                surface,
                v[20 + wheel] as f32,
                speed,
                sideways,
                wheel >= 2,
                tyre.smoke_ticks >= SMOKE_ONSET_TICKS,
            );
            if kind == 3 && tyre.smoke_ticks < SMOKE_ONSET_TICKS {
                kind = 0;
            }
            if self.water.wheel_submerged(wheel) {
                kind = 0;
                tyre.smoke_ticks = 0;
                tyre.dust_contact = None;
                tyre.dust_ticks = 0;
            }
            if !continuous
                || v[20 + wheel] <= 0.001
                || speed <= 3.
                || tyre
                    .dust_contact
                    .is_some_and(|(_, contact, _)| contact.distance(p) > 3.)
            {
                tyre.dust_contact = None;
                tyre.dust_ticks = 0;
            }
            if loose_cloud(kind) {
                // Accumulate actual loose contact, not the carry across road
                // pixels. One grass fleck must not seed a full-sized plume.
                tyre.dust_ticks = tyre.dust_ticks.saturating_add(1).min(24);
                tyre.dust_contact = Some((tick, p, kind));
            } else if kind != 3
                && let Some((_, _, previous_kind)) = tyre
                    .dust_contact
                    .filter(|(seen, contact, _)| tick - seen <= 15 && contact.distance(p) <= 1.5)
            {
                // Gravel is interleaved with exposed base pixels. Carry only a
                // short, distance-bounded cosmetic wake across those holes.
                kind = previous_kind;
                strength = dust_strength(speed);
            }
            if loose_cloud(kind) {
                let contact = (tyre.dust_ticks as f32 / 24.).clamp(0., 1.);
                let slip = (sideways / speed.max(1.) / 0.5).clamp(0., 1.);
                strength *= (0.04 + 0.96 * contact * contact) * (0.55 + 0.45 * slip);
                if let Some((seen, _, _)) = tyre.dust_contact {
                    strength *= (1. - (tick - seen) as f32 / 16.).clamp(0., 1.);
                }
            } else {
                tyre.dust_ticks = 0;
                tyre.dust_contact = None;
            }
            while tyre
                .nodes
                .front()
                .is_some_and(|n| tick > n.tick + ((MAX_WAKE_SECONDS + 1.1) * 100.) as u64)
            {
                tyre.nodes.pop_front();
            }
            strength *= if kind == 3 {
                let local = if wheel_water.paved[wheel] {
                    wheel_water.wetness[wheel]
                } else {
                    wetness
                };
                reverserally_engine::weather::dry_tyre_strength(local)
            } else {
                1. - wetness * 0.95
            };
            if strength <= 0. {
                kind = 0;
            }
            if kind == 0 {
                tyre.active = 0;
                tyre.head = None;
                continue;
            }
            let position = Vec3::new(p.x, p.y + 0.08, -p.z);
            let distance = tyre
                .nodes
                .back()
                .map_or(0., |n| n.position.distance(position));
            if !continuous || tyre.active != kind || distance > 3. {
                tyre.chain += 1;
            }
            tyre.active = kind;
            let last = tyre.nodes.back();
            let connected = last.is_some_and(|n| n.chain == tyre.chain && tick - n.tick <= 5);
            let arc = last
                .filter(|n| n.chain == tyre.chain)
                .map_or(0., |n| n.arc + distance);
            let head = Node {
                position,
                tick,
                kind,
                strength,
                arc,
                chain: tyre.chain,
            };
            tyre.head = Some(head);
            if connected && distance < 0.3 && tick - last.unwrap().tick < 5 {
                continue;
            }
            tyre.nodes.push_back(head);
            if tyre.nodes.len() > CAPACITY {
                tyre.nodes.pop_front();
            }
        }
    }
}

fn signal(
    surface: u8,
    load: f32,
    speed: f32,
    lateral: f32,
    rear: bool,
    smoking: bool,
) -> (u8, f32) {
    if load <= 0.001 || speed < 1. {
        return (0, 0.);
    }
    if (1..8).contains(&surface) || (28..40).contains(&surface) {
        if !rear || speed < 6. || lateral < 4. {
            return (0, 0.);
        }
        let angle = (lateral / speed).clamp(0., 1.).asin().to_degrees();
        // Entry/exit hysteresis avoids flicker while a sliding tyre recovers.
        // Brake input alone is no longer evidence of smoke-worthy slip.
        if angle < if smoking { 16. } else { 22. } {
            return (0, 0.);
        }
        let strength = ((angle - 14.) / 16.).clamp(0., 1.) * ((lateral - 3.) / 4.).clamp(0., 1.);
        return (3, strength);
    } else if (8..28).contains(&surface) || [41, 43].contains(&surface) {
        let strength = dust_strength(speed);
        if strength > 0. {
            return (if (24..28).contains(&surface) { 7 } else { 5 }, strength);
        }
    }
    (0, 0.)
}

fn dust_strength(speed: f32) -> f32 {
    // Rolling contact raises dust even without slip. Crawling stays clean.
    let t = ((speed - 3.) / 19.).clamp(0., 1.);
    t * t * (3. - 2. * t)
}

#[derive(Component)]
pub struct Ribbon {
    kind: u8,
}
fn placeholder_mesh() -> Mesh {
    // Bevy 0.19 skips zero-size slab allocations but still tries to upload them.
    // Keep a hidden, degenerate triangle until the first real ribbon is ready.
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, vec![[0.; 3]; 3])
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0., 1., 0.]; 3])
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, vec![[0.; 2]; 3])
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_1, vec![[0.; 2]; 3])
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, vec![[0.; 4]; 3])
    .with_inserted_indices(Indices::U32(vec![0, 1, 2]))
}
fn noise_image() -> Image {
    const SIDE: usize = 256;
    let mut pixels = Vec::with_capacity(SIDE * SIDE);
    for y in 0..SIDE {
        for x in 0..SIDE {
            // Signed lattice coordinates keep the original hash around the
            // origin, including the negative positions reached by slow drift.
            let signed = |v: usize| {
                if v < SIDE / 2 {
                    v as f32
                } else {
                    v as f32 - SIDE as f32
                }
            };
            let value = (signed(x) * 127.1 + signed(y) * 311.7).sin() * 43_758.547;
            pixels.push(((value - value.floor()) * 255.).round() as u8);
        }
    }
    let mut image = Image::new(
        Extent3d {
            width: SIDE as u32,
            height: SIDE as u32,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        pixels,
        TextureFormat::R8Unorm,
        RenderAssetUsages::default(),
    );
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::Repeat,
        address_mode_v: ImageAddressMode::Repeat,
        ..ImageSamplerDescriptor::linear()
    });
    image
}

pub fn spawn(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<CloudMaterial>,
    images: &mut Assets<Image>,
    _count: usize,
) {
    let noise = images.add(noise_image());
    // Every tyre uses the same shader inputs and world-space coordinates for a
    // given effect. Batch all ribbons of each effect into one mesh and draw call.
    let shared: [_; TRAIL_KINDS.len()] = std::array::from_fn(|_| {
        materials.add(CloudMaterial {
            base: StandardMaterial {
                unlit: true,
                alpha_mode: AlphaMode::Blend,
                cull_mode: None,
                ..default()
            },
            extension: CloudClearance {
                trail_noise: Some(noise.clone()),
                ..default()
            },
        })
    });
    for (kind, material) in TRAIL_KINDS.into_iter().zip(shared) {
        commands.spawn((
            Ribbon { kind },
            Mesh3d(meshes.add(placeholder_mesh())),
            MeshMaterial3d(material),
            Transform::default(),
            Visibility::Hidden,
            NoFrustumCulling,
            NotShadowCaster,
            NotShadowReceiver,
        ));
    }
}

#[derive(Default, Debug, PartialEq)]
struct Strip {
    positions: Vec<[f32; 3]>,
    uv: Vec<[f32; 2]>,
    age: Vec<[f32; 2]>,
    colors: Vec<[f32; 4]>,
    indices: Vec<u32>,
}
impl Strip {
    fn append(&mut self, other: Self) {
        let base = self.positions.len() as u32;
        self.positions.extend(other.positions);
        self.uv.extend(other.uv);
        self.age.extend(other.age);
        self.colors.extend(other.colors);
        self.indices
            .extend(other.indices.into_iter().map(|i| i + base));
    }

    fn matches_mesh(&self, mesh: &Mesh) -> bool {
        matches!(mesh.attribute(Mesh::ATTRIBUTE_POSITION), Some(VertexAttributeValues::Float32x3(v)) if *v == self.positions)
            && matches!(mesh.attribute(Mesh::ATTRIBUTE_UV_0), Some(VertexAttributeValues::Float32x2(v)) if *v == self.uv)
            && matches!(mesh.attribute(Mesh::ATTRIBUTE_UV_1), Some(VertexAttributeValues::Float32x2(v)) if *v == self.age)
            && matches!(mesh.attribute(Mesh::ATTRIBUTE_COLOR), Some(VertexAttributeValues::Float32x4(v)) if *v == self.colors)
            && matches!(mesh.indices(), Some(Indices::U32(v)) if *v == self.indices)
    }

    fn write_mesh(self, mesh: &mut Mesh) {
        // Keep the CPU-side attribute allocations as trails grow and shrink.
        // Changed meshes still need Bevy's normal GPU upload.
        let count = self.positions.len();
        for (attribute, values) in [
            (
                Mesh::ATTRIBUTE_POSITION,
                VertexAttributeValues::Float32x3(self.positions),
            ),
            (
                Mesh::ATTRIBUTE_UV_0,
                VertexAttributeValues::Float32x2(self.uv),
            ),
            (
                Mesh::ATTRIBUTE_UV_1,
                VertexAttributeValues::Float32x2(self.age),
            ),
            (
                Mesh::ATTRIBUTE_COLOR,
                VertexAttributeValues::Float32x4(self.colors),
            ),
        ] {
            match (mesh.attribute_mut(attribute), values) {
                (
                    Some(VertexAttributeValues::Float32x3(dst)),
                    VertexAttributeValues::Float32x3(src),
                ) => dst.clone_from(&src),
                (
                    Some(VertexAttributeValues::Float32x2(dst)),
                    VertexAttributeValues::Float32x2(src),
                ) => dst.clone_from(&src),
                (
                    Some(VertexAttributeValues::Float32x4(dst)),
                    VertexAttributeValues::Float32x4(src),
                ) => dst.clone_from(&src),
                (_, values) => mesh.insert_attribute(attribute, values),
            }
        }
        if let Some(VertexAttributeValues::Float32x3(normals)) =
            mesh.attribute_mut(Mesh::ATTRIBUTE_NORMAL)
        {
            normals.resize(count, [0., 1., 0.]);
        } else {
            mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0., 1., 0.]; count]);
        }
        if let Some(Indices::U32(indices)) = mesh.indices_mut() {
            indices.clone_from(&self.indices);
        } else {
            mesh.insert_indices(Indices::U32(self.indices));
        }
    }
}
fn center(n: &Node, now: f32, tuning: Tuning) -> (Vec3, f32, f32) {
    let age = (now - n.tick as f32 * 0.01).max(0.);
    let life = tuning.wake_seconds + if n.kind == 3 { 1.1 } else { 0.85 };
    let (width, fade) = if n.kind == 3 {
        // Narrow root, accelerating expansion, then progressively diffuse decay.
        let t = ((age - 0.08) / 0.85).clamp(0., 1.);
        let billow = t * t * (3. - 2. * t);
        let decay = ((age - 0.25) / (life - 0.25)).clamp(0., 1.);
        (
            (0.06 + 5.0 * billow + 0.6 * (age - 0.93).max(0.)) * tuning.size * 0.7,
            (1. - decay).powi(2) / (1. + billow * 0.5),
        )
    } else {
        let t = ((age - 0.06) / 1.05).clamp(0., 1.);
        let billow = t * t * (3. - 2. * t);
        let expansion = 0.5 + 8. * n.strength.sqrt();
        let decay = ((age - 0.4) / (life - 0.4)).clamp(0., 1.);
        (
            (0.12 + expansion * billow + 0.5 * age) * tuning.size * 0.7,
            (1. - decay).powf(1.5) / (1. + billow * 0.35),
        )
    };
    let drift = Vec3::new(
        (n.arc * 0.7).sin() * 0.10,
        if n.kind == 3 { 0.65 } else { 0.5 },
        (n.arc * 0.9).cos() * 0.08,
    );
    (
        n.position + drift * age * tuning.lift,
        width,
        fade * n.strength * tuning.opacity * tuning.amount * 0.5,
    )
}

// Clip in homogeneous space before measuring actual rasterized triangle area.
// Segment AABBs count the empty space beside a diagonal ribbon hundreds of times.
fn triangle_coverage(vertices: [Vec3; 3], clip: Mat4) -> f32 {
    let mut polygon = [Vec4::ZERO; 12];
    for (dst, vertex) in polygon.iter_mut().zip(vertices) {
        *dst = clip * vertex.extend(1.);
        if !dst.is_finite() {
            return 0.;
        }
    }
    let mut count = 3;
    // Most race-camera quads are entirely onscreen. In that case clipping
    // would copy the same three vertices through six temporary polygons.
    // Keep the same area arithmetic, and reserve clipping for crossing edges.
    // Bevy uses 0..w clip-space depth (including reverse-Z projections).
    let planes = [
        Vec4::new(1., 0., 0., 1.),
        Vec4::new(-1., 0., 0., 1.),
        Vec4::new(0., 1., 0., 1.),
        Vec4::new(0., -1., 0., 1.),
        Vec4::new(0., 0., 1., 0.),
        Vec4::new(0., 0., -1., 1.),
    ];
    let mut inside = true;
    for plane in planes {
        let distances = [
            polygon[0].dot(plane),
            polygon[1].dot(plane),
            polygon[2].dot(plane),
        ];
        if distances.iter().all(|&d| d < 0.) {
            return 0.;
        }
        inside &= distances.iter().all(|&d| d >= 0.);
    }
    for plane in planes.into_iter().take(if inside { 0 } else { 6 }) {
        if count < 3 {
            return 0.;
        }
        let mut output = [Vec4::ZERO; 12];
        let mut next_count = 0;
        let mut before = polygon[count - 1];
        let mut before_d = before.dot(plane);
        for current in &polygon[..count] {
            let current_d = current.dot(plane);
            if (before_d >= 0.) != (current_d >= 0.) {
                output[next_count] = before.lerp(*current, before_d / (before_d - current_d));
                next_count += 1;
            }
            if current_d >= 0. {
                output[next_count] = *current;
                next_count += 1;
            }
            before = *current;
            before_d = current_d;
        }
        polygon = output;
        count = next_count;
    }
    if count < 3 || polygon[..count].iter().any(|p| p.w <= 0.) {
        return 0.;
    }
    let xy = |p: Vec4| p.truncate().truncate() / p.w;
    let mut twice_area = 0.;
    let mut before = xy(polygon[count - 1]);
    for p in &polygon[..count] {
        let current = xy(*p);
        twice_area += before.perp_dot(current);
        before = current;
    }
    (twice_area.abs() * 0.125).min(1.)
}

/// Borrowed validated terrain. Both renderers sample without virtual dispatch.
#[derive(Clone, Copy)]
pub struct GroundHeight<'a> {
    pub heights: &'a [u8],
    pub size: f32,
}
impl GroundHeight<'_> {
    pub fn height(&self, x: f32, z: f32) -> f32 {
        use reverserally_engine::terrain_data::{height_sample, height_scale, height_side};
        let side = height_side(self.heights);
        let u = (x / self.size).clamp(0., 1.) * (side - 1) as f32;
        let v = (z / self.size).clamp(0., 1.) * (side - 1) as f32;
        let ix = (u.floor() as usize).min(side - 2);
        let iz = (v.floor() as usize).min(side - 2);
        let a = u - ix as f32;
        let b = v - iz as f32;
        let h = |x, z| height_sample(self.heights, z * side + x) * height_scale(self.heights);
        (h(ix, iz) * (1. - a) + h(ix + 1, iz) * a) * (1. - b)
            + (h(ix, iz + 1) * (1. - a) + h(ix + 1, iz + 1) * a) * b
    }
}
pub struct View<'a> {
    pub tick: u64,
    pub alpha: f32,
    pub camera: &'a Transform,
    pub projection: &'a Projection,
    pub viewport: Vec2,
    pub cars: &'a [(usize, Transform)],
    pub ai: &'a [bool],
    pub ground: Option<GroundHeight<'a>>,
}
struct TrailView<'a> {
    camera: &'a Transform,
    clip: Mat4,
    ground: Option<GroundHeight<'a>>,
}
impl TrailView<'_> {
    fn above_ground(&self, mut point: Vec3) -> Vec3 {
        let height = self
            .ground
            .map_or(6.4, |ground| ground.height(point.x, -point.z));
        point.y = point.y.max(height + 0.02);
        point
    }
}

fn strip(
    nodes: &VecDeque<Node>,
    kind: u8,
    now: f32,
    tuning: Tuning,
    view: &TrailView,
    allowance: f32,
) -> (Strip, f32, bool) {
    let life = tuning.wake_seconds + if kind == 3 { 1.1 } else { 0.85 };
    // A gravel-only tyre has no smoke geometry; expired history is retained for
    // replay/settings, but cannot contribute to this frame. Avoid constructing
    // and discarding a full second strip for every tyre on loose surfaces.
    if !nodes
        .iter()
        .any(|n| n.kind == kind && now - n.tick as f32 * 0.01 < life)
    {
        return (Strip::default(), 0., false);
    }
    // Crossfade only below normal racing angles. Camera-facing ribbons turn
    // their full lateral width into height at grazing angles; shallow puffs
    // retain volume without tall sheets or unstable projected path tangents.
    blended_strip(
        low_angle_blend(view.camera),
        allowance,
        |budget| low_clouds(nodes, kind, now, tuning, view, budget),
        |budget| racing_strip(nodes, kind, now, tuning, view, budget),
    )
}

fn blended_strip(
    blend: f32,
    allowance: f32,
    low: impl FnOnce(f32) -> (Strip, f32, bool),
    racing: impl FnOnce(f32) -> (Strip, f32, bool),
) -> (Strip, f32, bool) {
    if blend == 0. {
        return racing(allowance);
    }
    let (mut clouds, mut area, mut limited) = low(allowance * blend);
    for color in &mut clouds.colors {
        color[3] *= blend;
    }
    if blend < 1. {
        let (mut racing, racing_area, racing_limited) = racing(allowance - area);
        for color in &mut racing.colors {
            color[3] *= 1. - blend;
        }
        clouds.append(racing);
        area += racing_area;
        limited |= racing_limited;
    }
    (clouds, area, limited)
}

fn low_angle_blend(camera: &Transform) -> f32 {
    let t = ((0.65 - camera.forward().y.abs()) / 0.30).clamp(0., 1.);
    t * t * (3. - 2. * t)
}

struct SmokeGeometry {
    geometry: Strip,
    points: Vec<(Vec3, f32, f32)>,
    areas: Vec<Option<f32>>,
}

impl SmokeGeometry {
    fn prepare(
        nodes: &VecDeque<Node>,
        kind: u8,
        now: f32,
        tuning: Tuning,
        view: &TrailView,
    ) -> Self {
        let camera = view.camera;
        let mut out = Strip {
            positions: Vec::new(),
            uv: Vec::new(),
            age: Vec::new(),
            colors: Vec::new(),
            indices: Vec::new(),
        };
        let rgb = if kind == 3 {
            Color::srgb(0.80, 0.83, 0.86)
        } else {
            Color::srgb(0.75, 0.69, 0.58)
        }
        .to_linear();
        let points: Vec<_> = nodes.iter().map(|n| center(n, now, tuning)).collect();
        for (i, n) in nodes.iter().enumerate() {
            let (p, width, alpha) = points[i];
            let before = i
                .checked_sub(1)
                .filter(|j| nodes[*j].chain == n.chain)
                .map_or(p, |j| points[j].0);
            let after = nodes
                .get(i + 1)
                .filter(|a| a.chain == n.chain)
                .map_or(p, |_| points[i + 1].0);
            let side = camera
                .forward()
                .cross(after - before)
                .try_normalize()
                .unwrap_or(*camera.right());
            // A wide strip can fold over itself on the inside of a tight donut,
            // exposing thin triangle seams. Bound only the inner width by curvature;
            // the outside of the plume remains free to billow outwards.
            let view_axis = *camera.forward();
            let incoming = p - before;
            let outgoing = after - p;
            let incoming = incoming - view_axis * incoming.dot(view_axis);
            let outgoing = outgoing - view_axis * outgoing.dot(view_axis);
            let bend = outgoing.normalize_or_zero() - incoming.normalize_or_zero();
            let radius = if incoming.length_squared() > 0.000001
                && outgoing.length_squared() > 0.000001
                && bend.length() > 0.001
            {
                0.5 * (incoming.length() + outgoing.length()) / bend.length()
            } else {
                f32::INFINITY
            };
            for (sign, v) in [(-1., 0.), (1., 1.)] {
                let extent = if side.dot(bend) * sign > 0. {
                    width.min(radius * 0.8)
                } else {
                    width
                };
                let vertex = view.above_ground(p + side * extent * sign);
                out.positions.push(vertex.to_array());
                out.uv.push([n.arc * 0.55, v]);
                let life = tuning.wake_seconds + if kind == 3 { 1.1 } else { 0.85 };
                out.age
                    .push([((now - n.tick as f32 * 0.01) / life).clamp(0., 1.), 0.]);
                out.colors
                    .push([rgb.red, rgb.green, rgb.blue, alpha.min(0.9)]);
            }
        }
        let mut areas = vec![None];
        for i in 1..nodes.len() {
            let (a, b) = (&nodes[i - 1], &nodes[i]);
            if a.kind != kind
                || b.kind != kind
                || a.chain != b.chain
                || points[i].2 < 0.003
                || points[i - 1].2 < 0.003
            {
                areas.push(None);
                continue;
            }
            let vertices = &out.positions[(i - 1) * 2..(i + 1) * 2];
            let area = [[0, 1, 2], [2, 1, 3]]
                .into_iter()
                .map(|ids| triangle_coverage(ids.map(|j| Vec3::from_array(vertices[j])), view.clip))
                .sum::<f32>();
            areas.push(Some(area));
        }
        Self {
            geometry: out,
            points,
            areas,
        }
    }

    fn fit_into(
        &self,
        nodes: &VecDeque<Node>,
        now: f32,
        view: &TrailView,
        allowance: f32,
        mut out: Strip,
    ) -> (Strip, f32, bool) {
        let camera = view.camera;
        let clip = view.clip;
        let points = &self.points;
        out.positions.clone_from(&self.geometry.positions);
        out.uv.clone_from(&self.geometry.uv);
        out.age.clone_from(&self.geometry.age);
        out.colors.clone_from(&self.geometry.colors);
        out.indices.clear();
        let mut coverage = 0.;
        let mut limited = false;
        // Keep the youngest connected portion when the transparency budget fills.
        let mut drawn = vec![false; nodes.len()];
        for i in (1..nodes.len()).rev() {
            let Some(area) = self.areas[i] else {
                continue;
            };
            // Keep offscreen geometry connected. GPU clipping must not create a
            // new tail fade that moves through the world when the camera zooms.
            if coverage + area > allowance {
                limited = true;
                break;
            }
            coverage += area;
            drawn[i] = true;
            let j = (i * 2) as u32;
            out.indices
                .extend_from_slice(&[j - 2, j - 1, j, j, j - 1, j + 1]);
        }
        // Fade the old rendered edge, including budget cuts. The newest retained
        // samples keep their age-based opacity after emission stops. A soft cap
        // extends beyond them instead of erasing an expanding length of the trail.
        let mut runs = Vec::new();
        let mut i = 1;
        while i < nodes.len() {
            if !drawn[i] {
                i += 1;
                continue;
            }
            let first = i - 1;
            while i + 1 < nodes.len() && drawn[i + 1] {
                i += 1;
            }
            let last = i;
            runs.push((first, last));
            i += 1;
        }
        // Spend any remaining cap allowance on the youngest run first as well.
        for (first, last) in runs.into_iter().rev() {
            let tail_span = (points[first].1 * 2.)
                .max(2.)
                .min(((nodes[last].arc - nodes[first].arc) * 0.5).max(0.001));
            for j in first..=last {
                let tail = ((nodes[j].arc - nodes[first].arc) / tail_span).clamp(0., 1.);
                let fade = tail * tail * (3. - 2. * tail);
                out.colors[j * 2][3] *= fade;
                out.colors[j * 2 + 1][3] *= fade;
            }
            if now - nodes[last].tick as f32 * 0.01 > 0.05 {
                let delta = points[last].0 - points[last - 1].0;
                let forward = *camera.forward();
                let direction = (delta - forward * delta.dot(forward)).normalize_or_zero();
                let length = points[last].1 * 0.7;
                let a = Vec3::from_array(out.positions[last * 2]);
                let b = Vec3::from_array(out.positions[last * 2 + 1]);
                let c = view.above_ground(a + direction * length);
                let d = view.above_ground(b + direction * length);
                let area = triangle_coverage([a, b, c], clip) + triangle_coverage([c, b, d], clip);
                if coverage + area <= allowance {
                    coverage += area;
                    let cap = out.positions.len() as u32;
                    for (vertex, v) in [(c, 0.), (d, 1.)] {
                        out.positions.push(vertex.to_array());
                        out.uv.push([(nodes[last].arc + length) * 0.55, v]);
                        out.age.push(out.age[last * 2]);
                        let mut color = out.colors[last * 2];
                        color[3] = 0.;
                        out.colors.push(color);
                    }
                    let start = (last * 2) as u32;
                    out.indices.extend_from_slice(&[
                        start,
                        start + 1,
                        cap,
                        cap,
                        start + 1,
                        cap + 1,
                    ]);
                } else {
                    limited = true;
                }
            }
        }
        (out, coverage, limited)
    }
}

fn racing_strip(
    nodes: &VecDeque<Node>,
    kind: u8,
    now: f32,
    tuning: Tuning,
    view: &TrailView,
    allowance: f32,
) -> (Strip, f32, bool) {
    if loose_cloud(kind) {
        return dust_strip(nodes, kind, now, tuning, view, allowance);
    }
    SmokeGeometry::prepare(nodes, kind, now, tuning, view).fit_into(
        nodes,
        now,
        view,
        allowance,
        Strip::default(),
    )
}

// Broad dust uses overlapping planar sections instead of a twisting ribbon.
// Each section has one side direction and transparent boundaries, so short
// contact intervals and sharp turns cannot expose folded triangle fans.
#[derive(Clone, Copy, Debug, PartialEq)]
struct DustPoint {
    position: Vec3,
    width: f32,
    alpha: f32,
    age: f32,
    arc: f32,
}
impl DustPoint {
    fn interpolate(self, other: Self, arc: f32) -> Self {
        let t = ((arc - self.arc) / (other.arc - self.arc).max(0.00001)).clamp(0., 1.);
        let blend = |a: f32, b: f32| a + (b - a) * t;
        Self {
            position: self.position.lerp(other.position, t),
            width: blend(self.width, other.width),
            alpha: blend(self.alpha, other.alpha),
            age: blend(self.age, other.age),
            arc,
        }
    }
}

// Keep section anchors in emission time. Walking backwards from the moving head
// with age-dependent widths amplifies tiny head changes into large rearrangements
// of old clouds. Interpolate the recorded path at fixed simulation-time anchors;
// only the newest, still-emitting section follows the head.
fn dust_sections(
    nodes: &VecDeque<Node>,
    points: &mut CloudPoints,
    first: usize,
    last: usize,
) -> Vec<DustPoint> {
    let mut sections = vec![points.at(first)];
    let mut cursor = first;
    let mut tick = (nodes[first].tick / DUST_SECTION_TICKS + 1) * DUST_SECTION_TICKS;
    while tick < nodes[last].tick {
        while cursor < last && nodes[cursor + 1].tick < tick {
            cursor += 1;
        }
        let fraction = (tick - nodes[cursor].tick) as f32
            / (nodes[cursor + 1].tick - nodes[cursor].tick) as f32;
        let a = points.at(cursor);
        let b = points.at(cursor + 1);
        let arc = a.arc + (b.arc - a.arc) * fraction;
        sections.push(a.interpolate(b, arc));
        tick += DUST_SECTION_TICKS;
    }
    if first != last {
        sections.push(points.at(last));
    } else {
        // A single recorded contact still has a billowing cloud footprint.
        sections.push(points.at(first));
    }
    sections
}

fn low_smoke_sections(points: &mut CloudPoints, first: usize, last: usize) -> Vec<DustPoint> {
    let mut sections = vec![points.at(last)];
    let mut cursor = last;
    let mut b = points.at(last);
    let first_point = points.at(first);
    loop {
        let arc = (b.arc - (b.width * 0.8).max(0.6)).max(first_point.arc);
        while cursor > first && points.nodes[cursor - 1].arc >= arc {
            cursor -= 1;
        }
        let a = if cursor == first {
            first_point
        } else {
            points.at(cursor - 1).interpolate(points.at(cursor), arc)
        };
        sections.push(a);
        if arc <= first_point.arc || arc >= b.arc {
            break;
        }
        b = a;
    }
    sections.reverse();
    sections
}

struct CloudPoints<'a> {
    nodes: &'a VecDeque<Node>,
    now: f32,
    tuning: Tuning,
    life: f32,
    values: Vec<Option<DustPoint>>,
}

impl<'a> CloudPoints<'a> {
    fn new(nodes: &'a VecDeque<Node>, now: f32, tuning: Tuning, kind: u8) -> Self {
        Self {
            nodes,
            now,
            tuning,
            life: tuning.wake_seconds + if kind == 3 { 1.1 } else { 0.85 },
            values: vec![None; nodes.len()],
        }
    }

    fn at(&mut self, index: usize) -> DustPoint {
        // Dust is drawn at fixed section anchors, not at every stored sample.
        // Evaluate only the endpoints those anchors actually interpolate. Keep
        // every original sample/operation, including the old end of a section.
        *self.values[index].get_or_insert_with(|| {
            let n = &self.nodes[index];
            let (position, width, alpha) = center(n, self.now, self.tuning);
            DustPoint {
                position,
                width,
                alpha,
                age: ((self.now - n.tick as f32 * 0.01) / self.life).clamp(0., 1.),
                arc: n.arc,
            }
        })
    }
}

fn dust_density(a: DustPoint, b: DustPoint, first: bool) -> f32 {
    // A brief contact remains one full cloud. Keep its first section at the
    // same density when subsequent emission creates another section.
    if first {
        1.
    } else {
        ((b.arc - a.arc) / ((a.width + b.width) * 0.4).max(0.6)).clamp(0., 1.)
    }
}

fn quad_coverage(vertices: [Vec3; 4], clip: Mat4) -> f32 {
    triangle_coverage([vertices[0], vertices[1], vertices[2]], clip)
        + triangle_coverage([vertices[2], vertices[1], vertices[3]], clip)
}

// Keep the young end of a budget-boundary section. Rejecting the entire quad
// makes an old cloud blink whenever growing/repartitioned sections cross the
// allowance. The clipped quad's ordinary fragment cap feathers its new tail.
fn clip_dust_section(vertices: [Vec3; 4], clip: Mat4, remaining: f32) -> ([Vec3; 4], f32, f32) {
    let crop = |fraction: f32| {
        [
            vertices[2].lerp(vertices[0], fraction),
            vertices[3].lerp(vertices[1], fraction),
            vertices[2],
            vertices[3],
        ]
    };
    let (mut low, mut high) = (0., 1.);
    // Measuring clipped raster area also handles partially offscreen sections
    // and perspective cameras. Ten steps bound cost at sub-percent precision.
    for _ in 0..10 {
        let middle = (low + high) * 0.5;
        if quad_coverage(crop(middle), clip) <= remaining {
            low = middle;
        } else {
            high = middle;
        }
    }
    let clipped = crop(low);
    (clipped, low, quad_coverage(clipped, clip))
}

// Each low-angle puff is an independent quad. Cache the measured prefix once
// so shared-budget fitting does not repeat sampling, terrain lookup or clipping.
struct LowGeometry {
    geometry: Strip,
    areas: Vec<f32>,
    limited: bool,
}

impl LowGeometry {
    fn fit(&self, allowance: f32) -> (Strip, f32, bool) {
        let mut coverage = 0.;
        let mut count = 0;
        for &area in &self.areas {
            if coverage + area > allowance {
                break;
            }
            coverage += area;
            count += 1;
        }
        let vertices = count * 4;
        (
            Strip {
                positions: self.geometry.positions[..vertices].to_vec(),
                uv: self.geometry.uv[..vertices].to_vec(),
                age: self.geometry.age[..vertices].to_vec(),
                colors: self.geometry.colors[..vertices].to_vec(),
                indices: self.geometry.indices[..count * 6].to_vec(),
            },
            coverage,
            count < self.areas.len() || self.limited,
        )
    }

    fn prepare(
        nodes: &VecDeque<Node>,
        kind: u8,
        now: f32,
        tuning: Tuning,
        view: &TrailView,
        allowance: f32,
    ) -> Self {
        let rgb = trail_color(kind);
        let mut out = Strip {
            positions: vec![],
            uv: vec![],
            age: vec![],
            colors: vec![],
            indices: vec![],
        };
        let mut points = CloudPoints::new(nodes, now, tuning, kind);
        let right = *view.camera.right();
        let up = *view.camera.up();
        let mut areas = Vec::new();
        let mut coverage = 0.;
        let mut end = nodes.len();
        while end > 0 {
            let last = end - 1;
            if nodes[last].kind != kind || (!loose_cloud(kind) && points.at(last).alpha < 0.003) {
                end -= 1;
                continue;
            }
            let mut first = last;
            while first > 0
                && nodes[first - 1].kind == kind
                && nodes[first - 1].chain == nodes[last].chain
                && (loose_cloud(kind) || points.at(first - 1).alpha >= 0.003)
            {
                first -= 1;
            }
            let sections = if loose_cloud(kind) {
                dust_sections(nodes, &mut points, first, last)
            } else {
                low_smoke_sections(&mut points, first, last)
            };
            for (section, pair) in sections.windows(2).enumerate().rev() {
                let [a, b] = [pair[0], pair[1]];
                if loose_cloud(kind) && a.alpha.max(b.alpha) < 0.003 {
                    continue;
                }
                let density = if loose_cloud(kind) {
                    dust_density(a, b, section == 0)
                } else {
                    let remainder = if section == 0 && b.arc < points.at(last).arc {
                        ((b.arc - a.arc) / (b.width * 0.8).max(0.6)).clamp(0., 1.)
                    } else {
                        1.
                    };
                    remainder * remainder * (3. - 2. * remainder)
                };
                let width = (a.width + b.width) * 0.5;
                let delta = b.position - a.position;
                let middle = a.position.lerp(b.position, 0.5);
                // A flattened cloud cross-section. No normalization of the path's
                // screen projection: looking straight down a wake stays stable.
                let horizontal = right * (width + delta.dot(right).abs() * 0.5);
                let vertical = up * (width * 0.28 + delta.dot(up).abs() * 0.5);
                let vertices = [
                    middle - horizontal - vertical,
                    middle + horizontal - vertical,
                    middle - horizontal + vertical,
                    middle + horizontal + vertical,
                ]
                .map(|p| view.above_ground(p));
                let area = quad_coverage(vertices, view.clip);
                if coverage + area > allowance {
                    return Self {
                        geometry: out,
                        areas,
                        limited: true,
                    };
                }
                coverage += area;
                areas.push(area);
                let base = out.positions.len() as u32;
                let alpha = ((a.alpha + b.alpha) * 0.5 * 0.7 * density).min(0.9);
                for (j, vertex) in vertices.into_iter().enumerate() {
                    out.positions.push(vertex.to_array());
                    out.uv.push([(j % 2) as f32, (j / 2) as f32]);
                    // Negative along-coordinate selects the soft two-dimensional
                    // puff mask; ordinary ribbon age/caps keep their old meaning.
                    out.age.push([(a.age + b.age) * 0.5, -1.]);
                    out.colors.push([rgb.red, rgb.green, rgb.blue, alpha]);
                }
                out.indices.extend_from_slice(&[
                    base,
                    base + 1,
                    base + 2,
                    base + 2,
                    base + 1,
                    base + 3,
                ]);
            }
            end = first;
        }
        Self {
            geometry: out,
            areas,
            limited: false,
        }
    }
}

fn low_clouds(
    nodes: &VecDeque<Node>,
    kind: u8,
    now: f32,
    tuning: Tuning,
    view: &TrailView,
    allowance: f32,
) -> (Strip, f32, bool) {
    LowGeometry::prepare(nodes, kind, now, tuning, view, allowance).fit(allowance)
}

fn dust_strip(
    nodes: &VecDeque<Node>,
    kind: u8,
    now: f32,
    tuning: Tuning,
    view: &TrailView,
    allowance: f32,
) -> (Strip, f32, bool) {
    DustGeometry::prepare(nodes, kind, now, tuning, view, allowance).fit(view.clip, allowance)
}

struct DustSection {
    a: DustPoint,
    b: DustPoint,
    density: f32,
    vertices: [Vec3; 4],
    area: f32,
    kind: u8,
}

#[derive(Default)]
struct DustGeometry {
    sections: Vec<DustSection>,
}

impl DustGeometry {
    // Keep the full first over-budget section: a smaller shared allowance must
    // crop the original quad, not a quad already cropped by the per-tyre cap.
    fn prepare(
        nodes: &VecDeque<Node>,
        kind: u8,
        now: f32,
        tuning: Tuning,
        view: &TrailView,
        allowance: f32,
    ) -> Self {
        let camera = view.camera;
        let clip = view.clip;
        let mut out = Self::default();
        let mut points = CloudPoints::new(nodes, now, tuning, kind);
        let mut coverage = 0.;
        let mut end = nodes.len();
        'runs: while end > 0 {
            let last = end - 1;
            if nodes[last].kind != kind {
                end -= 1;
                continue;
            }
            let mut first = last;
            while first > 0 {
                let a = nodes[first - 1];
                if a.kind != nodes[last].kind || a.chain != nodes[last].chain {
                    break;
                }
                first -= 1;
            }
            let sections = dust_sections(nodes, &mut points, first, last);
            for (section, pair) in sections.windows(2).enumerate().rev() {
                let [a, b] = [pair[0], pair[1]];
                if a.alpha.max(b.alpha) < 0.003 {
                    continue;
                }
                // Normalize the overlap as the same fixed sections expand. Brief
                // detached emissions still form one full cloud.
                let density = dust_density(a, b, section == 0);
                let forward = *camera.forward();
                let delta = b.position - a.position;
                let direction = (delta - forward * delta.dot(forward))
                    .try_normalize()
                    .unwrap_or(*camera.up());
                let side = forward.cross(direction).normalize_or_zero();
                let start = a.position - direction * a.width;
                let finish = b.position + direction * b.width;
                let mut vertices = [
                    start - side * a.width,
                    start + side * a.width,
                    finish - side * b.width,
                    finish + side * b.width,
                ];
                for vertex in &mut vertices {
                    *vertex = view.above_ground(*vertex);
                }
                let area = quad_coverage(vertices, clip);
                out.sections.push(DustSection {
                    a,
                    b,
                    density,
                    vertices,
                    area,
                    kind: nodes[last].kind,
                });
                coverage += area;
                if coverage > allowance {
                    break 'runs;
                }
            }
            end = first;
        }
        out
    }

    fn fit(&self, clip: Mat4, allowance: f32) -> (Strip, f32, bool) {
        self.fit_into(clip, allowance, Strip::default())
    }

    fn fit_into(&self, clip: Mat4, allowance: f32, mut out: Strip) -> (Strip, f32, bool) {
        out.positions.clear();
        out.uv.clear();
        out.age.clear();
        out.colors.clear();
        out.indices.clear();
        let mut coverage = 0.;
        let mut limited = false;
        for section in &self.sections {
            let DustSection {
                a,
                b,
                density,
                mut vertices,
                mut area,
                kind,
            } = *section;
            let rgb = trail_color(kind);
            let mut tail = a;
            let cut = coverage + area > allowance;
            if cut {
                limited = true;
                let remaining = allowance - coverage;
                if remaining <= 0. {
                    break;
                }
                let (clipped, fraction, clipped_area) =
                    clip_dust_section(vertices, clip, remaining);
                vertices = clipped;
                area = clipped_area;
                tail = a.interpolate(b, b.arc - (b.arc - a.arc) * fraction);
            }
            coverage += area;
            let base = out.positions.len() as u32;
            for (j, vertex) in vertices.into_iter().enumerate() {
                let (n, arc, along) = if j < 2 {
                    (tail, tail.arc - tail.width, 0.)
                } else {
                    (b, b.arc + b.width, 1.)
                };
                out.positions.push(vertex.to_array());
                out.uv.push([arc * 0.55, (j % 2) as f32]);
                out.age.push([n.age, along]);
                // Sections overlap to make one cloud, rather than adding full
                // independent opacity at every historical sample.
                out.colors.push([
                    rgb.red,
                    rgb.green,
                    rgb.blue,
                    (n.alpha * 0.7 * density).min(0.9),
                ]);
            }
            out.indices.extend_from_slice(&[
                base,
                base + 1,
                base + 2,
                base + 2,
                base + 1,
                base + 3,
            ]);
            if cut {
                break;
            }
        }
        (out, coverage, limited)
    }
}

#[cfg(feature = "graphics")]
type CameraOnly = (With<Camera3d>, Without<Car>, Without<Ribbon>);
// A render-only endpoint follows the same interpolated pose as the visible car.
// Stored trail samples remain simulation-tick based, including when paused.
fn render_nodes_into(
    tyre: &Tyre,
    mount: Vec3,
    car: &Transform,
    now: f32,
    mut nodes: VecDeque<Node>,
) -> VecDeque<Node> {
    nodes.clear();
    nodes.reserve(tyre.nodes.len() + usize::from(tyre.head.is_some()));
    nodes.extend(
        tyre.nodes
            .iter()
            .filter(|n| n.tick as f32 * 0.01 <= now + 0.00001)
            .copied(),
    );
    if let Some(mut head) = tyre.head {
        // Mesh-local X is reflected relative to the physical right basis.
        head.position = car.transform_point(Vec3::new(-mount.x, mount.y, mount.z));
        head.position.y += 0.08;
        if let Some(last) = nodes.back().filter(|n| n.chain == head.chain) {
            let distance = last.position.distance(head.position);
            head.arc = last.arc + distance;
            if distance < 0.0001 {
                nodes.pop_back();
            }
        }
        nodes.push_back(head);
    }
    nodes
}
#[cfg(feature = "graphics")]
type CarOnly = (With<Car>, Without<Camera3d>, Without<Ribbon>);
// One reusable history copy per ribbon; bounded by the supported race roster.
// These buffers contain presentation samples only, never authoritative history.
pub struct NodeBuffers(Vec<VecDeque<Node>>);
impl Default for NodeBuffers {
    fn default() -> Self {
        Self(vec![
            VecDeque::new();
            crate::bridge::MAX_PLAYERS * 4 * TRAIL_KINDS.len()
        ])
    }
}
fn node_buffer(key: (usize, usize, u8)) -> usize {
    (key.0 * 4 + key.1) * TRAIL_KINDS.len() + (key.2 as usize - 3) / 2
}
pub type Ribbons<'a> = (
    &'a Ribbon,
    &'a Mesh3d,
    &'a MeshMaterial3d<CloudMaterial>,
    &'a mut Visibility,
);

struct PreparedTrail {
    key: (usize, usize, u8),
    nodes: VecDeque<Node>,
    tuning: Tuning,
    geometry: Strip,
    coverage: f32,
    limited: bool,
    dust: Option<DustGeometry>,
    low: Option<LowGeometry>,
    smoke: Option<SmokeGeometry>,
}

struct TrailInput {
    key: (usize, usize, u8),
    nodes: VecDeque<Node>,
    tuning: Tuning,
}

fn prepare_trails(
    mut inputs: Vec<TrailInput>,
    now: f32,
    view: &TrailView,
    pool: &bevy::tasks::TaskPool,
) -> Vec<PreparedTrail> {
    #[cfg(feature = "ai-profile")]
    let _profile = reverserally_engine::ai_profile::CpuScope::new("trails_prepare");
    let prepare = |input: &mut TrailInput| {
        PreparedTrail::new(
            input.key,
            std::mem::take(&mut input.nodes),
            input.tuning,
            now,
            view,
        )
    };
    // Short/sparse fields are cheaper on the caller. On Android big.LITTLE SoCs,
    // waking separate trail threads risks stragglers on efficiency cores.
    if cfg!(target_os = "android")
        || inputs.len() <= 16
        || pool.thread_num() <= 1
        || inputs.iter().map(|input| input.nodes.len()).sum::<usize>() <= 512
    {
        return inputs.iter_mut().map(prepare).collect();
    }
    // TaskPool::scope preserves spawn order when all tasks originate here.
    // Keep query order for the subsequent, intentionally serial coverage fit.
    pool.scope(|scope| {
        for chunk in inputs.chunks_mut(16) {
            scope.spawn(async move { chunk.iter_mut().map(prepare).collect::<Vec<_>>() });
        }
    })
    .into_iter()
    .flatten()
    .collect()
}

impl PreparedTrail {
    fn new(
        key: (usize, usize, u8),
        nodes: VecDeque<Node>,
        tuning: Tuning,
        now: f32,
        view: &TrailView,
    ) -> Self {
        // Prepare the original geometry once, then retain it while the field
        // apportions its coverage budget. Both passes use the same endpoints,
        // measured areas and young-to-old ordering.
        let active = nodes.iter().any(|n| {
            n.kind == key.2
                && now - n.tick as f32 * 0.01
                    < tuning.wake_seconds + if key.2 == 3 { 1.1 } else { 0.85 }
        });
        let blend = low_angle_blend(view.camera);
        let dust = (active && loose_cloud(key.2) && blend < 1.)
            .then(|| DustGeometry::prepare(&nodes, key.2, now, tuning, view, COVERAGE));
        let smoke = (active && key.2 == 3 && blend < 1.)
            .then(|| SmokeGeometry::prepare(&nodes, key.2, now, tuning, view));
        let low = (active && blend > 0.)
            .then(|| LowGeometry::prepare(&nodes, key.2, now, tuning, view, COVERAGE * blend));
        let mut prepared = Self {
            key,
            nodes,
            tuning,
            geometry: Strip::default(),
            coverage: 0.,
            limited: false,
            dust,
            low,
            smoke,
        };
        prepared.fit(now, view, COVERAGE);
        prepared
    }

    fn fit(&mut self, now: f32, view: &TrailView, allowance: f32) {
        if self.low.is_none() && self.dust.is_none() && self.smoke.is_none() {
            (self.geometry, self.coverage, self.limited) =
                strip(&self.nodes, self.key.2, now, self.tuning, view, allowance);
            return;
        }
        let storage = std::mem::take(&mut self.geometry);
        (self.geometry, self.coverage, self.limited) = blended_strip(
            low_angle_blend(view.camera),
            allowance,
            |budget| {
                self.low.as_ref().map_or_else(
                    || low_clouds(&self.nodes, self.key.2, now, self.tuning, view, budget),
                    |low| low.fit(budget),
                )
            },
            |budget| {
                if let Some(dust) = &self.dust {
                    dust.fit_into(view.clip, budget, storage)
                } else if let Some(smoke) = &self.smoke {
                    smoke.fit_into(&self.nodes, now, view, budget, storage)
                } else {
                    racing_strip(&self.nodes, self.key.2, now, self.tuning, view, budget)
                }
            },
        );
    }
}

/// Trail preparation owns its workers. A scope on Bevy's shared compute pool
/// lets the waiting main thread run unrelated system/renderer tasks, which can
/// return milliseconds late; this pool's executor holds only trail tasks.
fn trail_pool() -> &'static bevy::tasks::TaskPool {
    static POOL: std::sync::OnceLock<bevy::tasks::TaskPool> = std::sync::OnceLock::new();
    POOL.get_or_init(|| {
        let threads = std::thread::available_parallelism()
            .map_or(1, |n| n.get())
            .saturating_sub(2)
            .clamp(1, 4);
        bevy::tasks::TaskPoolBuilder::new()
            .num_threads(threads)
            .thread_name("rr-trails".into())
            .build()
    })
}

fn fit_trail_budget(trails: &mut [PreparedTrail], now: f32, view: &TrailView) {
    #[cfg(feature = "ai-profile")]
    let _profile = reverserally_engine::ai_profile::CpuScope::new("trails_fit");
    let requested: f32 = trails.iter().map(|t| t.coverage).sum();
    let scale = COVERAGE / requested.max(COVERAGE);
    let mut remaining = COVERAGE;
    for trail in trails {
        let allowance = (trail.coverage * scale).min(remaining).max(0.);
        if trail.coverage > allowance {
            #[cfg(feature = "ai-profile")]
            let _profile =
                reverserally_engine::ai_profile::CpuScope::new(if loose_cloud(trail.key.2) {
                    "trails_refit_dust"
                } else {
                    "trails_refit_smoke"
                });
            trail.fit(now, view, allowance);
        }
        remaining = (remaining - trail.coverage).max(0.);
    }
}

#[cfg(feature = "graphics")]
pub fn update(
    sim: NonSend<Simulation>,
    presentation: (
        Res<ViewState>,
        ResMut<DebugControls>,
        Res<crate::track::View>,
        Local<NodeBuffers>,
    ),
    camera: Single<(&Transform, &Projection, &Camera), CameraOnly>,
    cars: Query<(&Car, &Transform), CarOnly>,
    mut ribbons: Query<Ribbons<'_>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<CloudMaterial>>,
) {
    let (view, mut settings, ground, mut node_buffers) = presentation;
    settings.trail_segments = 0;
    settings.trail_coverage = 0.;
    settings.trail_limited = false;
    if sim.reverse_playback() {
        for (_, _, _, mut visible) in &mut ribbons {
            visible.set_if_neq(Visibility::Hidden);
        }
        return;
    }
    let (camera, projection, info) = *camera;
    let Some(viewport) = info.logical_viewport_size() else {
        return;
    };
    let cars: smallvec::SmallVec<[_; crate::bridge::MAX_PLAYERS]> =
        cars.iter().map(|(car, pose)| (car.0, *pose)).collect();
    let tick = sim
        .network
        .as_ref()
        .and_then(|n| n.presentation_tick())
        .unwrap_or(sim.bridge.tick);
    draw(
        &sim.trails,
        &View {
            tick,
            alpha: view.render_alpha(&sim),
            camera,
            projection,
            viewport,
            cars: &cars,
            ai: &sim.bridge.ai,
            ground: ground.asset.as_ref().map(|t| GroundHeight {
                heights: &t.heights,
                size: t.world_size,
            }),
        },
        &mut settings,
        &mut node_buffers,
        &mut ribbons,
        &mut meshes,
        &mut materials,
    );
}
// Both platform adapters supply read-only observations to this rendering path.
pub fn draw(
    histories: &[History],
    view: &View,
    settings: &mut DebugControls,
    node_buffers: &mut NodeBuffers,
    ribbons: &mut Query<Ribbons<'_>>,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<CloudMaterial>,
) {
    settings.trail_segments = 0;
    settings.trail_coverage = 0.;
    settings.trail_limited = false;
    let camera = view.camera;
    let clip = crate::particle_render::updated_projection(view.projection, view.viewport)
        * camera.to_matrix().inverse();
    let now = (view.tick as f32 + view.alpha - 1.).max(0.) * 0.01;
    let trail_view = TrailView {
        camera,
        clip,
        ground: view.ground,
    };
    let mut inputs = Vec::new();
    {
        #[cfg(feature = "ai-profile")]
        let _collect_profile = reverserally_engine::ai_profile::CpuScope::new("trails_collect");
        // Measure actual clipped coverage first. Offscreen wakes must not reserve
        // shares of the budget and make the player's cloud flicker unnecessarily.
        for &(player, car) in view.cars {
            let Some(history) = histories.get(player) else {
                continue;
            };
            for wheel in 0..4 {
                for kind in TRAIL_KINDS {
                    let tuning = settings.tuning(kind);
                    if !tuning.enabled
                        || !tuning.stream
                        || tuning.amount <= 0.
                        || tuning.opacity <= 0.
                    {
                        continue;
                    }
                    let key = (player, wheel, kind);
                    let nodes = render_nodes_into(
                        &history.tyres[wheel],
                        history.mounts.get(wheel).copied().unwrap_or(Vec3::ZERO),
                        &car,
                        now,
                        std::mem::take(&mut node_buffers.0[node_buffer(key)]),
                    );
                    inputs.push(TrailInput { key, nodes, tuning });
                }
            }
        }
    }
    let mut prepared = prepare_trails(inputs, now, &trail_view, trail_pool());
    fit_trail_budget(&mut prepared, now, &trail_view);
    #[cfg(feature = "ai-profile")]
    let _upload_profile = reverserally_engine::ai_profile::CpuScope::new("trails_upload");
    let car_positions = crate::cloud_material::human_car_positions(
        view.cars.iter().map(|(slot, transform)| (*slot, transform)),
        view.ai,
    );
    let mut combined: [Strip; TRAIL_KINDS.len()] = Default::default();
    let mut tunings: [Option<Tuning>; TRAIL_KINDS.len()] = [None; TRAIL_KINDS.len()];
    for PreparedTrail {
        key,
        nodes,
        tuning,
        geometry,
        coverage,
        limited,
        ..
    } in prepared
    {
        node_buffers.0[node_buffer(key)] = nodes;
        let segments = geometry.indices.len() / 6;
        settings.trail_segments += segments;
        settings.trail_coverage += coverage;
        settings.trail_limited |= limited;
        if segments > 0 {
            let kind_index = (key.2 as usize - 3) / 2;
            combined[kind_index].append(geometry);
            tunings[kind_index] = Some(tuning);
        }
    }
    for (ribbon, mesh, material, mut visible) in &mut *ribbons {
        let kind_index = (ribbon.kind as usize - 3) / 2;
        let geometry = std::mem::take(&mut combined[kind_index]);
        let has_segments = !geometry.indices.is_empty();
        visible.set_if_neq(if has_segments {
            Visibility::Visible
        } else {
            Visibility::Hidden
        });
        if has_segments {
            if !geometry.matches_mesh(meshes.get(&mesh.0).unwrap()) {
                #[cfg(feature = "ai-profile")]
                let _mesh_profile =
                    reverserally_engine::ai_profile::CpuScope::new("trails_mesh_write");
                geometry.write_mesh(&mut meshes.get_mut(&mesh.0).unwrap());
            }
            let tuning = tunings[kind_index].unwrap();
            let clearance = Clearance {
                car: Vec3::ZERO.extend(6.4),
                cars: car_positions,
                right: (*camera.right()).extend(0.),
                up: (*camera.up()).extend(0.),
                stream: Vec4::new(
                    1.,
                    now,
                    ribbon.kind as f32,
                    tuning.wake_seconds + if ribbon.kind == 3 { 1.1 } else { 0.85 },
                ),
            };
            if materials.get(&material.0).unwrap().extension.clearance != clearance {
                materials.get_mut(&material.0).unwrap().extension.clearance = clearance;
            }
        }
    }
}

/// A car presentation with only these wheel mounts. Their radius is the
/// water effects' default for a wheel without one.
#[cfg(test)]
fn test_wheels(positions: &[[f32; 3]]) -> reverserally_engine::assets::visual::Car {
    reverserally_engine::assets::visual::Car {
        wheels: positions
            .iter()
            .map(|&position| reverserally_engine::assets::visual::Wheel {
                position,
                radius: 0.3,
            })
            .collect(),
        ..Default::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flat_view(camera: &Transform, clip: Mat4) -> TrailView<'_> {
        TrailView {
            camera,
            clip,
            ground: None,
        }
    }

    #[test]
    fn absent_and_expired_effects_do_not_build_geometry() {
        let camera = Transform::from_xyz(0., 30., 0.).looking_at(Vec3::ZERO, Vec3::Z);
        let view = flat_view(&camera, Mat4::IDENTITY);
        let nodes = VecDeque::from([Node {
            position: Vec3::new(0., 6.5, 0.),
            tick: 100,
            kind: 5,
            strength: 1.,
            arc: 0.,
            chain: 1,
        }]);
        for (kind, now) in [(3, 1.1), (5, 10.)] {
            let (geometry, coverage, limited) =
                strip(&nodes, kind, now, Tuning::default(), &view, 2.);
            assert!(geometry.positions.is_empty() && geometry.indices.is_empty());
            assert_eq!(coverage, 0.);
            assert!(!limited);
        }
    }

    #[test]
    fn history_is_tick_driven_and_breaks_on_stop_teleport_and_reset() {
        let mut h = History::new(&test_wheels(&[[0.; 3]]), 255.);
        let grid = vec![8; 512 * 512];
        let mut v = [0.; 25];
        v[1] = 7.;
        v[3] = 4.;
        v[5] = 10.;
        v[9] = 1.;
        v[13] = 1.;
        v[17] = 1.;
        v[20] = 1.;
        for tick in 1..=1000 {
            v[0] = 10. + tick as f64 * 0.05;
            v[2] = 10. + tick as f64 * 0.1;
            h.observe(tick, &State { values: v }, &grid);
        }
        assert!(h.tyres[0].nodes.len() > 100 && h.tyres[0].nodes.len() <= CAPACITY);
        let count = h.tyres[0].nodes.len();
        let chain = h.tyres[0].chain;
        h.observe(1000, &State { values: v }, &grid);
        assert_eq!(h.tyres[0].nodes.len(), count);
        v[3] = 0.;
        v[5] = 0.;
        h.observe(1001, &State { values: v }, &grid);
        v[3] = 4.;
        v[5] = 10.;
        h.observe(1002, &State { values: v }, &grid);
        assert!(h.tyres[0].chain > chain);
        let chain = h.tyres[0].chain;
        v[0] += 50.;
        h.observe(1003, &State { values: v }, &grid);
        assert!(h.tyres[0].chain > chain);
        h.clear();
        assert!(h.tyres.iter().all(|t| t.nodes.is_empty()));
    }

    #[test]
    fn visual_signals_require_contact_motion_and_suitable_surface() {
        assert_eq!(signal(1, 1., 12., 8., true, false), (3, 1.));
        assert_eq!(signal(1, 1., 12., 0., true, false), (0, 0.));
        assert_eq!(
            signal(41, 1., 12., 0., false, false),
            (5, dust_strength(12.))
        );
        assert_eq!(signal(41, 0., 12., 4., true, false), (0, 0.));
        assert_eq!(signal(41, 1., 0., 0., false, false), (0, 0.));
        assert_eq!(signal(0, 1., 12., 4., true, false), (0, 0.));
    }
}
