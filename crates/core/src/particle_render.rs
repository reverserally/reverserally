//! Bounded cloud impostors and analytic visual wakes. Never feed the native session.
use crate::render_shared::Car;
use crate::{
    cloud_material::{
        Clearance,
        sprites::{Frame, SLOTS, SharedSprites, Sprite, SpriteMaterial},
    },
    particle_debug::{DebugControls, MAX_WAKE_SECONDS, SmokeDustStyle, Tuning},
    particles::Particle,
};
#[cfg(feature = "graphics")]
use crate::{render_shared::ViewState, simulation::Simulation};
use bevy::{
    asset::RenderAssetUsages,
    image::ImageSampler,
    light::{NotShadowCaster, NotShadowReceiver},
    mesh::MeshTag,
    prelude::*,
    render::{
        render_resource::{Extent3d, TextureDimension, TextureFormat},
        storage::ShaderBuffer,
    },
};
#[cfg(feature = "graphics")]
use reverserally_engine::recording::view::ImpactFrame;

const DRAW_SLOTS: usize = SLOTS;
const VARIANTS: usize = 8;
const TEXTURE_SIDE: usize = 128;
#[cfg(target_os = "android")]
const MAX_VISIBLE_CLOUDS: usize = 48;
#[cfg(not(target_os = "android"))]
const MAX_VISIBLE_CLOUDS: usize = 96;
#[cfg(target_os = "android")]
const MAX_SCREEN_COVERAGE: f32 = 1.25;
#[cfg(not(target_os = "android"))]
const MAX_SCREEN_COVERAGE: f32 = 4.;
type Appearance = (Vec3, f32, Color, f32);

// The accepted former 300% size is now the 100% reference for motes and grains.
fn classic_particle_scale(percent: u16) -> f32 {
    f32::from(percent) * 3. / 100.
}

#[path = "particle_render/classic.rs"]
pub mod classic;
#[cfg(feature = "graphics")]
#[path = "particle_render/impacts.rs"]
mod impacts;
#[cfg(feature = "graphics")]
pub use impacts::{spawn as spawn_impacts, update as update_impacts};
#[cfg(feature = "graphics")]
#[path = "particle_render/fireworks.rs"]
pub mod fireworks;

// display() just replaced the Projection. Its cached orthographic area/aspect
// is not updated by Bevy until PostUpdate, after this system. Recompute a local
// copy for the current viewport rather than culling against the default 2x2 area.
// A minimised window reports 0x0, which Projection::update rejects with a panic;
// nothing is presented then, so any positive size will do.
pub fn updated_projection(projection: &Projection, viewport: Vec2) -> Mat4 {
    let viewport = viewport.max(Vec2::ONE);
    let mut projection = projection.clone();
    projection.update(viewport.x, viewport.y);
    projection.get_clip_from_view()
}

/// Conservative clipped billboard coverage, in fractions of the viewport.
/// The circumscribed square accounts for rotation and the 1.15 aspect ratio.
fn screen_coverage(clip: Vec4, projection: Mat4, size: f32) -> f32 {
    if clip.w <= 0. {
        return 0.;
    }
    let center = clip.truncate().truncate() / clip.w;
    let radius =
        Vec2::new(projection.x_axis.x.abs(), projection.y_axis.y.abs()) * (size * 0.77 / clip.w);
    let low = (center - radius).max(Vec2::splat(-1.));
    let high = (center + radius).min(Vec2::ONE);
    let extent = (high - low).max(Vec2::ZERO);
    extent.x * extent.y * 0.25
}

#[derive(Component)]
pub struct ParticleSprite(usize);

#[derive(Component)]
pub struct DebrisSprite(usize);

pub fn spawn_debris(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
) {
    let mesh = meshes.add(Cuboid::new(1., 0.7, 0.8));
    let colors = [
        Color::srgb(0.55, 0.43, 0.29),
        Color::srgb(0.72, 0.61, 0.43),
        Color::srgb(0.43, 0.39, 0.32),
    ];
    let materials: Vec<_> = colors
        .into_iter()
        .map(|base_color| {
            materials.add(StandardMaterial {
                base_color,
                unlit: true,
                ..default()
            })
        })
        .collect();
    for slot in 0..256 {
        commands.spawn((
            DebrisSprite(slot),
            Mesh3d(mesh.clone()),
            MeshMaterial3d(materials[slot % materials.len()].clone()),
            Transform::default(),
            Visibility::Hidden,
            NotShadowCaster,
            NotShadowReceiver,
        ));
    }
}

fn debris_position(c: &Cloud, tick: u64, alpha: f32, ground: f32) -> Option<(Vec3, f32)> {
    if !matches!(c.particle.kind, 4..=6) {
        return None;
    }
    let age = (tick.saturating_sub(c.born) as f32 + alpha - 1.).max(0.) * 0.01;
    if age > 0.65 {
        return None;
    }
    let elapsed = (tick.saturating_sub(c.observed) as f32 + alpha - 1.) * 0.01;
    let p = &c.particle;
    let mut pos = if p.kind == 4 {
        // Grass/mud fragments already receive native gravity.
        if elapsed >= p.remaining as f32 * 0.01 {
            return None;
        }
        Vec3::from_array(p.position.map(|v| v as f32))
            + Vec3::from_array(p.velocity.map(|v| v as f32)) * elapsed
    } else {
        // Source clouds wander without gravity: a short grain follows their
        // launch velocity, with presentation gravity and no world/RNG writes.
        c.origin + c.launch_velocity * ((1. - (-age * 3.).exp()) / 3.) - Vec3::Y * (18. * age * age)
    };
    if pos.y < ground - 0.05 {
        return None;
    }
    pos.y = pos.y.max(ground + 0.05);
    Some((Vec3::new(pos.x, pos.y, -pos.z), age))
}

#[cfg(feature = "graphics")]
pub fn update_debris(
    sim: NonSend<Simulation>,
    view: Res<ViewState>,
    settings: Res<DebugControls>,
    history: Res<CloudHistory>,
    ground: Res<crate::track::View>,
    mut grains: Query<(&DebrisSprite, &mut Transform, &mut Visibility)>,
) {
    #[cfg(feature = "ai-profile")]
    let _profile = reverserally_engine::ai_profile::CpuScope::new("debris");
    let history = if sim.playback.is_some() || sim.rewinding() {
        &sim.replay_clouds
    } else {
        &*history
    };
    for (grain, mut transform, mut visible) in &mut grains {
        *visible = Visibility::Hidden;
        if !settings.dust.enabled
            || settings.dust.amount <= 0.
            || (settings.smoke_dust_style == SmokeDustStyle::Classic && settings.particle_size == 0)
        {
            continue;
        }
        let Some(c) = &history.slots[grain.0] else {
            continue;
        };
        if hash(grain.0 as i32, 0, 831) >= (settings.dust.amount * 0.5).min(1.) {
            continue;
        }
        // Sample at the grain's ballistic position, not the cloud's wandering
        // native position; sloped ground must stop grains at the right place.
        let Some((probe, _)) =
            debris_position(c, sim.bridge.tick, view.render_alpha(&sim), f32::MIN)
        else {
            continue;
        };
        let floor = ground
            .asset
            .as_ref()
            .map_or(6.4, |t| t.height(probe.x, -probe.z));
        let Some((position, age)) =
            debris_position(c, sim.bridge.tick, view.render_alpha(&sim), floor)
        else {
            continue;
        };
        let size = (0.10 + hash(grain.0 as i32, 1, 831) * 0.10)
            * if settings.smoke_dust_style == SmokeDustStyle::Classic {
                classic_particle_scale(settings.particle_size)
            } else {
                1.
            };
        *transform = Transform::from_translation(position)
            .with_scale(Vec3::splat(size))
            .with_rotation(Quat::from_euler(
                EulerRot::XYZ,
                age * 9.,
                grain.0 as f32,
                age * 13.,
            ));
        *visible = Visibility::Visible;
    }
}
#[cfg(feature = "graphics")]
type CameraFilter = (With<Camera3d>, Without<ParticleSprite>, Without<Car>);
#[cfg(feature = "graphics")]
type CarFilter = (With<Car>, Without<ParticleSprite>, Without<Camera3d>);
pub type SpriteFilter = (Without<Camera3d>, Without<Car>);
pub type SpriteData<'a> = (
    &'a ParticleSprite,
    &'a mut Mesh3d,
    &'a mut Transform,
    &'a mut Visibility,
    &'a mut MeshMaterial3d<SpriteMaterial>,
);

#[derive(Clone)]
struct Cloud {
    particle: Particle,
    observed: u64,
    initial_life: f32,
    born: u64,
    origin: Vec3,
    launch_velocity: Vec3,
    previous: Option<(usize, u64)>,
    impact_visible: bool,
}

/// Only the most recent sample for each validated pool slot is retained. An
/// expired sample leaves a tunable analytic wake, evaluated in simulation time.
/// No per-frame integration, random emission, unbounded queues or world writes.
#[derive(Clone, Resource)]
pub struct CloudHistory {
    generation: u64,
    tick: Option<u64>,
    #[cfg(feature = "graphics")]
    impacts: Option<ImpactFrame>,
    // Fixed native pool, allocated directly on the heap so parked copies stay small.
    slots: Box<[Option<Cloud>]>,
}
impl Default for CloudHistory {
    fn default() -> Self {
        Self {
            generation: 0,
            tick: None,
            #[cfg(feature = "graphics")]
            impacts: None,
            slots: vec![None; 256].into_boxed_slice(),
        }
    }
}
impl CloudHistory {
    /// Full traces supply updated native positions. Ordinary observations
    /// supply births only, so carry those forward once per replay tick.
    #[cfg(feature = "graphics")]
    pub(crate) fn observe_replay(
        &mut self,
        generation: u64,
        tick: u64,
        particles: &[Particle],
        impacts: Option<ImpactFrame>,
    ) {
        let mut births;
        let mut particles = particles;
        if let Some(frame) = &impacts
            && self.generation == generation
        {
            if self.tick == Some(tick) {
                return;
            }
            if self.tick.and_then(|t| t.checked_add(1)) == Some(tick)
                && let Some(previous) = &self.impacts
                && let Some(hit) = frame.burst(previous, tick)
            {
                births = particles.to_vec();
                births.push(hit);
                particles = &births;
            }
            for c in self.slots.iter_mut().flatten() {
                let p = &mut c.particle;
                if p.remaining <= 1 || c.observed.checked_add(1) != Some(tick) {
                    continue;
                }
                // Approximate native drag, gravity and cloud drift without
                // reading the simulation RNG. Grains for dust use their own
                // ballistic path from the retained launch velocity.
                if p.kind == 4 {
                    p.velocity = p.velocity.map(|v| v * 0.95);
                    p.velocity[1] -= 0.2;
                } else {
                    let noise = |axis| f64::from(hash(tick as i32, p.slot.into(), axis));
                    let rise = match p.kind {
                        0 => 0.2,
                        3 => 0.3,
                        _ => 0.5,
                    };
                    p.velocity = p.velocity.map(|v| v * if p.kind == 7 { 0.9 } else { 0.95 });
                    p.velocity[0] += noise(1) * 2. - 1.;
                    p.velocity[1] += noise(2) - rise;
                    p.velocity[2] += noise(3) * 2. - 1.;
                }
                for (x, v) in p.position.iter_mut().zip(p.velocity) {
                    *x += v * 0.01;
                }
                p.remaining -= 1;
                c.observed = tick;
            }
            // A sparse birth reusing a slot is never a continuation.
            for p in particles {
                self.slots[usize::from(p.slot)] = None;
            }
        }
        self.observe(generation, tick, particles);
        self.impacts = impacts;
    }

    pub fn observe(&mut self, generation: u64, tick: u64, particles: &[Particle]) {
        if self.generation != generation {
            *self = Self {
                generation,
                ..default()
            };
        }
        if self.tick == Some(tick) {
            return;
        }
        self.tick = Some(tick);
        for slot in self.slots.iter_mut() {
            if slot.as_ref().is_some_and(|c| {
                tick > c.observed + c.particle.remaining as u64 + (MAX_WAKE_SECONDS * 100.) as u64
            }) {
                *slot = None;
            }
        }
        let mut births = Vec::new();
        for p in particles {
            // Pair contacts can emit twice at the same point, and resting
            // contacts can repeat every tick. Keep accepted bursts sparse.
            let impact_visible = p.kind == 2
                && p.remaining > 12
                && !self.slots.iter().flatten().any(|c| {
                    c.impact_visible
                        && tick.saturating_sub(c.born) <= 8
                        && c.origin
                            .distance_squared(Vec3::from_array(p.position.map(|v| v as f32)))
                            < 1.44
                });
            let slot = &mut self.slots[p.slot as usize];
            let continuing = slot.as_ref().filter(|c| {
                c.particle.kind == p.kind
                    && p.remaining < c.particle.remaining
                    && tick < c.observed + c.particle.remaining as u64
            });
            let origin = Vec3::from_array(p.position.map(|v| v as f32));
            let launch_velocity = continuing
                .map_or(Vec3::from_array(p.velocity.map(|v| v as f32)), |c| {
                    c.launch_velocity
                });
            let impact_visible = continuing.map_or(impact_visible, |c| c.impact_visible);
            let (initial_life, born, origin, previous) = continuing.map_or_else(
                || {
                    births.push(p.slot as usize);
                    (
                        if p.kind == 2 {
                            p.remaining as f32
                        } else {
                            (p.remaining as f32).max(if p.kind == 3 { 110. } else { 85. })
                        },
                        tick,
                        origin,
                        None,
                    )
                },
                |c| (c.initial_life, c.born, c.origin, c.previous),
            );
            *slot = Some(Cloud {
                particle: p.clone(),
                observed: tick,
                initial_life,
                born,
                origin,
                launch_velocity,
                previous,
                impact_visible,
            });
        }
        // Link only on source births, never once per rendered frame. A nearby
        // recent same-kind emission supplies the other end of a visual bridge.
        // Time/distance limits prevent joining across coasting or teleports.
        for index in births {
            let c = self.slots[index].as_ref().unwrap();
            let previous = self
                .slots
                .iter()
                .enumerate()
                .filter_map(|(i, other)| {
                    let other = other.as_ref()?;
                    let gap = c.born.saturating_sub(other.born);
                    let distance = c.origin.distance_squared(other.origin);
                    (other.particle.kind == c.particle.kind
                        && (1..=20).contains(&gap)
                        && distance <= 36.)
                        .then_some((i, other.born, distance + gap as f32 * 0.05))
                })
                .min_by(|a, b| a.2.total_cmp(&b.2).then(a.0.cmp(&b.0)))
                .map(|(i, born, _)| (i, born));
            self.slots[index].as_mut().unwrap().previous = previous;
        }
    }

    fn predecessor(&self, c: &Cloud) -> Option<&Cloud> {
        let (slot, born) = c.previous?;
        self.slots[slot]
            .as_ref()
            .filter(|p| p.born == born && p.particle.kind == c.particle.kind)
    }
}

// Stateless presentation hash for repeatable masks/rotation; no RNG cursor.
fn hash(x: i32, y: i32, seed: u32) -> f32 {
    let mut h = (x as u32)
        .wrapping_mul(374761393)
        .wrapping_add((y as u32).wrapping_mul(668265263))
        .wrapping_add(seed.wrapping_mul(144269));
    h = (h ^ (h >> 13)).wrapping_mul(1274126177);
    (h ^ (h >> 16)) as f32 / u32::MAX as f32
}
fn noise(p: Vec2, seed: u32) -> f32 {
    let i = p.floor();
    let f = p - i;
    let u = f * f * (Vec2::splat(3.) - 2. * f);
    let (x, y) = (i.x as i32, i.y as i32);
    let a = hash(x, y, seed);
    let b = hash(x + 1, y, seed);
    let c = hash(x, y + 1, seed);
    let d = hash(x + 1, y + 1, seed);
    (a + (b - a) * u.x) * (1. - u.y) + (c + (d - c) * u.x) * u.y
}
fn density(p: Vec2, seed: u32) -> f32 {
    let coarse = noise(p * 3.5 + Vec2::splat(5.), seed);
    let billows = noise(p * 8. + Vec2::splat(9.), seed + 31);
    let wisps = noise(p * 19. + Vec2::splat(20.), seed + 71);
    let edge = (1. - p.length_squared()).max(0.);
    (edge * edge * (0.35 + coarse * 0.95 + billows * 0.4 + wisps * 0.12) - 0.04).max(0.)
}
fn cloud_pixels(seed: u32) -> Vec<u8> {
    let mut pixels = Vec::with_capacity(TEXTURE_SIDE * TEXTURE_SIDE * 4);
    for y in 0..TEXTURE_SIDE {
        for x in 0..TEXTURE_SIDE {
            let p =
                Vec2::new(x as f32 + 0.5, y as f32 + 0.5) / (TEXTURE_SIDE as f32 * 0.5) - Vec2::ONE;
            let d = density(p, seed);
            let light_slope = density(p + Vec2::new(-0.035, -0.045), seed)
                - density(p + Vec2::new(0.035, 0.045), seed);
            let light = (0.72 + d * 0.20 + light_slope * 1.1 - p.y * 0.08).clamp(0.42, 1.);
            let shade = (light * 255.) as u8;
            pixels.extend_from_slice(&[shade, shade, shade, (d.min(1.) * 255.) as u8]);
        }
    }
    pixels
}

// Alpha-weighted linear-light mipmaps keep distant wisps stable without dark
// fringes around the transparent boundary.
fn cloud_image(seed: u32) -> Image {
    let mut data = cloud_pixels(seed);
    let mut level = data.clone();
    let mut side = TEXTURE_SIDE;
    let mut levels = 1;
    while side > 1 {
        let mut next = Vec::with_capacity(side * side);
        for y in 0..side / 2 {
            for x in 0..side / 2 {
                let mut rgb = Vec3::ZERO;
                let mut alpha = 0.;
                for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                    let i = ((y * 2 + dy) * side + x * 2 + dx) * 4;
                    let c = Color::srgba_u8(level[i], level[i + 1], level[i + 2], level[i + 3])
                        .to_linear();
                    rgb += Vec3::new(c.red, c.green, c.blue) * c.alpha;
                    alpha += c.alpha;
                }
                rgb /= alpha.max(0.0001);
                next.extend_from_slice(
                    &Color::linear_rgba(rgb.x, rgb.y, rgb.z, alpha * 0.25)
                        .to_srgba()
                        .to_u8_array(),
                );
            }
        }
        data.extend_from_slice(&next);
        level = next;
        side /= 2;
        levels += 1;
    }
    let mut image = Image::new_uninit(
        Extent3d {
            width: TEXTURE_SIDE as u32,
            height: TEXTURE_SIDE as u32,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    );
    image.data = Some(data);
    image.texture_descriptor.mip_level_count = levels;
    image.sampler = ImageSampler::linear();
    image
}

/// Immutable images shared by every race, prepared before menu interaction.
#[derive(Resource)]
pub struct CloudTextures(pub Vec<Handle<Image>>);

impl FromWorld for CloudTextures {
    fn from_world(world: &mut World) -> Self {
        let mut images = world.resource_mut::<Assets<Image>>();
        Self(
            (0..VARIANTS)
                .map(|variant| images.add(cloud_image(variant as u32 + 17)))
                .collect(),
        )
    }
}

pub fn spawn(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<SpriteMaterial>,
    buffers: &mut Assets<ShaderBuffer>,
    textures: &CloudTextures,
) {
    let mesh = meshes.add(Rectangle::new(1., 1.));
    commands.insert_resource(classic::Geometry::new(meshes, mesh.clone()));
    let shared = SharedSprites::new(materials, buffers, &textures.0);
    for slot in 0..DRAW_SLOTS {
        commands.spawn((
            ParticleSprite(slot),
            MeshTag(slot as u32),
            Mesh3d(mesh.clone()),
            MeshMaterial3d(shared.material(slot, false).clone()),
            Transform::default(),
            Visibility::Hidden,
            NotShadowCaster,
            NotShadowReceiver,
        ));
    }
    commands.insert_resource(shared);
}

fn tuned_appearance(c: &Cloud, tick: u64, alpha: f32, tuning: Tuning) -> Appearance {
    let p = &c.particle;
    let elapsed = (tick.saturating_sub(c.observed) as f32 + alpha - 1.) * 0.01;
    let life = p.remaining as f32 * 0.01;
    let tail = (elapsed - life).max(0.);
    let age = ((c.initial_life - p.remaining as f32) * 0.01 + elapsed).max(0.);
    let smoke = matches!(p.kind, 0 | 3);
    let splash = p.kind == 1;
    let crew = p.kind == 8;
    let size = if splash || crew {
        0.45 + age.min(0.45) * 1.5
    } else if smoke {
        1.0 + age.min(1.1) * 2.6 + tail * 1.7
    } else {
        0.9 + age.min(0.85) * 2.9 + tail * 2.0
    } * tuning.size;
    let velocity = Vec3::from_array(p.velocity.map(|v| v as f32));
    // A wake drifts and rises analytically with damping. This visual trajectory
    // ends with the cache entry; it is not part of saved or authoritative state.
    let drift = if elapsed < 0. {
        elapsed
    } else {
        (1. - (-elapsed * 2.).exp()) * 0.5
    };
    let pos = Vec3::from_array(p.position.map(|v| v as f32)) + velocity * drift;
    let center = Vec3::new(
        pos.x,
        (if splash || crew || p.kind == 0 {
            pos.y
        } else {
            pos.y.max(6.4)
        }) + (size * 0.20 + tail * 0.25) * tuning.lift,
        -pos.z,
    );
    let wake_seconds = if splash {
        0.35
    } else if crew {
        0.2
    } else {
        tuning.wake_seconds
    };
    let fade = if wake_seconds <= f32::EPSILON {
        if elapsed < life { 1. } else { 0. }
    } else {
        (1. - tail / wake_seconds).clamp(0., 1.).powi(2)
    };
    let birth = (age / 0.12).clamp(0., 1.);
    let color = if splash {
        Color::srgba(
            0.65,
            0.79,
            0.94,
            (fade * birth * 0.56 * tuning.opacity).min(0.98),
        )
    } else if crew {
        Color::srgba(
            0.82,
            0.73,
            0.64,
            (fade * birth * 0.42 * tuning.opacity).min(0.98),
        )
    } else if smoke {
        Color::srgba(
            0.80,
            0.83,
            0.86,
            (fade * birth * 0.46 * tuning.opacity).min(0.98),
        )
    } else {
        let rgb = if p.kind == 7 {
            [1., 1., 1.]
        } else {
            [0.84, 0.76, 0.63]
        };
        Color::srgba(
            rgb[0],
            rgb[1],
            rgb[2],
            (fade * birth * 0.53 * tuning.opacity).min(0.98),
        )
    };
    let rotation = hash(p.slot as i32, p.kind as i32, 97) * std::f32::consts::TAU + age * 0.12;
    (center, size, color, rotation)
}

#[cfg(test)]
fn appearance(c: &Cloud, tick: u64, alpha: f32) -> Appearance {
    tuned_appearance(c, tick, alpha, Tuning::default())
}

fn cloud_copies(
    c: &Cloud,
    previous: Option<&Cloud>,
    tick: u64,
    alpha: f32,
    tuning: Tuning,
) -> [Option<(usize, Appearance)>; 2] {
    if c.particle.kind == 2 || !tuning.enabled || tuning.amount <= 0. || tuning.opacity <= 0. {
        return [None; 2];
    }
    let base = tuned_appearance(c, tick, alpha, tuning);
    std::array::from_fn(|copy| {
        let fraction = (tuning.amount - copy as f32).clamp(0., 1.);
        if fraction <= 0.
            || (fraction < 1. && hash(c.particle.slot as i32, copy as i32, 391) >= fraction)
        {
            return None;
        }
        let mut appearance = base;
        if copy > 0 {
            // A second render-only lobe increases density without additional
            // native session particles or per-frame random emission. Budget it normally.
            appearance.0 += Vec3::new(
                hash(c.particle.slot as i32, 0, 719) - 0.5,
                0.12,
                hash(c.particle.slot as i32, 1, 719) - 0.5,
            ) * base.1
                * 0.5;
            appearance.3 += 1.7;
            if tuning.flow
                && let Some(previous) = previous
            {
                let other = tuned_appearance(previous, tick, alpha, tuning);
                // Fill the path between emissions instead of doubling the same
                // puff. Blend size and use the weaker endpoint's opacity to
                // avoid a bright seam or a bridge preceding a newborn puff.
                appearance.0 = base.0.lerp(other.0, 0.5);
                appearance.1 = (base.1 + other.1) * 0.5;
                appearance.2.set_alpha(base.2.alpha().min(other.2.alpha()));
            }
        }
        // Interleave lobes so equal-opacity budget ties cannot discard all
        // bridges while retaining every original puff.
        // Above the old maximum, increase density within the same bounded
        // two-lobe geometry. Defaults and amounts below two stay unchanged.
        appearance
            .2
            .set_alpha((appearance.2.alpha() * (tuning.amount / 2.).max(1.)).min(0.98));
        Some((c.particle.slot as usize * 2 + copy, appearance))
    })
}

fn select_budgeted_clouds(
    mut candidates: Vec<(usize, Appearance, f32)>,
    allowance: f32,
    limit: usize,
) -> [Option<Appearance>; DRAW_SLOTS] {
    // Keep the strongest clouds first. Thin old wisps are shed before fresh
    // wheel spray; both draw count and transparent screen coverage are bounded.
    candidates.sort_by(|a, b| b.1.2.alpha().total_cmp(&a.1.2.alpha()).then(a.0.cmp(&b.0)));
    let mut selected: [Option<Appearance>; DRAW_SLOTS] = [None; DRAW_SLOTS];
    let (mut count, mut coverage) = (0, 0.);
    for (slot, appearance, area) in candidates {
        if count == limit {
            break;
        }
        if coverage + area > allowance {
            continue;
        }
        selected[slot] = Some(appearance);
        coverage += area;
        count += 1;
    }
    selected
}

#[cfg(feature = "graphics")]
type Presentation<'w> = (
    Res<'w, ViewState>,
    ResMut<'w, DebugControls>,
    Res<'w, crate::track::View>,
    ResMut<'w, SharedSprites>,
    ResMut<'w, classic::Geometry>,
);

#[cfg(feature = "graphics")]
pub fn update(
    sim: NonSend<Simulation>,
    presentation: Presentation<'_>,
    camera: Single<(&Transform, &Projection, &Camera), CameraFilter>,
    cars: Query<(&Car, &Transform), CarFilter>,
    mut history: ResMut<CloudHistory>,
    mut sprites: Query<SpriteData<'_>, SpriteFilter>,
    assets: (ResMut<Assets<ShaderBuffer>>, ResMut<Assets<Mesh>>),
) {
    let (mut buffers, mut meshes) = assets;
    let (view, mut settings, ground, mut shared, mut geometry) = presentation;
    let Some(particles) = sim
        .network
        .as_ref()
        .and_then(|n| n.predicted_particles())
        .or_else(|| sim.bridge.particles.as_ref().map(|p| &p.frame))
    else {
        return;
    };
    history.observe(particles.generation, particles.tick, &particles.items);
    let history = if sim.playback.is_some() || sim.rewinding() {
        &sim.replay_clouds
    } else {
        &*history
    };
    let (camera, projection, info) = *camera;
    let Some(viewport) = info.logical_viewport_size() else {
        return;
    };
    let cars: smallvec::SmallVec<[_; crate::bridge::MAX_PLAYERS]> =
        cars.iter().map(|(car, pose)| (car.0, *pose)).collect();
    draw(
        history,
        &crate::tyre_trails::View {
            tick: sim.bridge.tick,
            alpha: view.render_alpha(&sim),
            camera,
            projection,
            viewport,
            cars: &cars,
            ai: &sim.bridge.ai,
            ground: ground
                .asset
                .as_ref()
                .map(|t| crate::tyre_trails::GroundHeight {
                    heights: &t.heights,
                    size: t.world_size,
                }),
        },
        (sim.current.weather.wetness, sim.bridge.local_water()),
        &mut settings,
        &mut sprites,
        (&mut shared, &mut geometry, &mut buffers, &mut meshes),
    );
}
pub type DrawAssets<'a> = (
    &'a mut SharedSprites,
    &'a mut classic::Geometry,
    &'a mut Assets<ShaderBuffer>,
    &'a mut Assets<Mesh>,
);
pub fn draw(
    history: &CloudHistory,
    view: &crate::tyre_trails::View,
    weather: (f32, Option<&reverserally_engine::local_water::LocalWater>),
    settings: &mut DebugControls,
    sprites: &mut Query<SpriteData<'_>, SpriteFilter>,
    assets: DrawAssets<'_>,
) {
    let (shared, geometry, buffers, meshes) = assets;
    let (wetness, local_water) = weather;
    if settings.smoke_dust_style == SmokeDustStyle::Classic {
        geometry.resize(meshes, settings.particle_size);
    }
    let camera = view.camera;
    let alpha = view.alpha;
    let projection = updated_projection(view.projection, view.viewport);
    let clip_from_world = projection * camera.to_matrix().inverse();
    let candidates: Vec<_> = history
        .slots
        .iter()
        .flatten()
        .flat_map(|c| {
            if matches!(c.particle.kind, 2 | 4) {
                return [None; 2];
            }
            let mut tuning = settings.tuning(c.particle.kind);
            if c.particle.kind == 3 {
                let global = wetness;
                // Legacy puffs have an origin but no wheel identity. Sample
                // ground water only near the terrain; elevated deck puffs use
                // the global value. Modern smoke records per-wheel wetness.
                let near_ground = view
                    .ground
                    .is_some_and(|track| c.origin.y <= track.height(c.origin.x, c.origin.z) + 0.75);
                let water = if near_ground {
                    local_water.map_or(global, |water| water.sample(0, c.origin.to_array(), global))
                } else {
                    global
                };
                tuning.opacity *= reverserally_engine::weather::dry_tyre_strength(water);
            }
            if matches!(c.particle.kind, 5 | 7) {
                tuning.opacity *= 1. - wetness * 0.95;
            }
            if settings.smoke_dust_style == SmokeDustStyle::Classic
                && classic::supports(c.particle.kind)
            {
                if settings.particle_size == 0 {
                    return [None; 2];
                }
                return classic::copies(c, view.tick, alpha, tuning);
            }
            if tuning.stream && matches!(c.particle.kind, 3 | 5 | 6 | 7) {
                // Source particles lack wheel identity. Rear-only smoke comes
                // entirely from tyre trails; legacy mode keeps original puffs.
                tuning.opacity *= if c.particle.kind == 3 { 0. } else { 0.04 };
            }
            cloud_copies(c, history.predecessor(c), view.tick, alpha, tuning)
        })
        .flatten()
        .filter_map(|(slot, appearance)| {
            let area = screen_coverage(
                clip_from_world * appearance.0.extend(1.),
                projection,
                appearance.1,
            );
            (appearance.2.alpha() > 0.008 && area > 0.).then_some((slot, appearance, area))
        })
        .collect();
    let requested = candidates.len();
    let selected = select_budgeted_clouds(
        candidates,
        MAX_SCREEN_COVERAGE - settings.trail_coverage,
        if settings.smoke_dust_style == SmokeDustStyle::Classic {
            DRAW_SLOTS
        } else {
            MAX_VISIBLE_CLOUDS
        },
    );
    settings.drawn = selected.iter().flatten().count();
    settings.limited = settings.drawn < requested || settings.trail_limited;
    let clearance = Clearance {
        car: Vec4::ZERO,
        cars: crate::cloud_material::human_car_positions(
            view.cars.iter().map(|(slot, transform)| (*slot, transform)),
            view.ai,
        ),
        right: (*camera.right()).extend(0.),
        up: (*camera.up()).extend(0.),
        stream: Vec4::ZERO,
    };
    let mut frame = Frame {
        clearance,
        ..default()
    };
    for (slot, mut mesh, mut transform, mut visible, mut material) in &mut *sprites {
        let Some((center, size, color, rotation)) = selected[slot.0] else {
            *visible = Visibility::Hidden;
            continue;
        };
        *visible = Visibility::Visible;
        *transform = Transform::from_translation(center)
            .with_rotation(camera.rotation * Quat::from_rotation_z(rotation))
            .with_scale(Vec3::new(size * 1.15, size, 1.));
        let classic = settings.smoke_dust_style == SmokeDustStyle::Classic
            && history.slots[slot.0 / 2]
                .as_ref()
                .is_some_and(|c| classic::supports(c.particle.kind));
        let selected_mesh = geometry.mesh(slot.0, classic);
        if mesh.0 != selected_mesh {
            mesh.0 = selected_mesh;
        }
        let selected_material = shared.material(slot.0, classic);
        if material.0 != *selected_material {
            material.0 = selected_material.clone();
        }
        frame.slots[slot.0] = Sprite {
            color: Vec4::from_array(color.to_linear().to_f32_array()),
            parameters: Vec4::new(
                view.ground
                    .map_or(6.4, |track| track.height(center.x, -center.z)),
                history.slots[slot.0 / 2]
                    .as_ref()
                    .map_or(0., |c| c.particle.kind as f32),
                if classic { -1. } else { 0. },
                0.,
            ),
        };
    }
    shared.upload(frame, buffers);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(feature = "graphics")]
    #[test]
    fn replay_bursts_age_once_across_pause_seek_and_slot_reuse() {
        let births: Vec<_> = [0, 3, 4, 5, 6, 7]
            .into_iter()
            .enumerate()
            .map(|(slot, kind)| Particle {
                slot: slot as u16,
                kind,
                ..particle(40)
            })
            .collect();
        let mut history = CloudHistory::default();
        history.observe_replay(3, 10, &births, Some(ImpactFrame::default()));
        for tick in 11..=20 {
            history.observe_replay(3, tick, &[], Some(ImpactFrame::default()));
        }
        let mut cached = history.clone();
        let mut seek = CloudHistory::default();
        seek.observe_replay(3, 10, &births, Some(ImpactFrame::default()));
        for tick in 11..=35 {
            seek.observe_replay(3, tick, &[], Some(ImpactFrame::default()));
            if tick > 20 {
                cached.observe_replay(3, tick, &[], Some(ImpactFrame::default()));
                cached.observe_replay(3, tick, &[], Some(ImpactFrame::default()));
            }
        }
        for p in &births {
            let slot = usize::from(p.slot);
            let c = cached.slots[slot].as_ref().unwrap();
            assert_eq!(c.particle, seek.slots[slot].as_ref().unwrap().particle);
            assert_eq!(c.particle.remaining, 15);
            assert_ne!(c.particle.position, p.position);
            if p.kind == 4 {
                assert!(c.particle.velocity[1] < 0.);
            } else {
                assert!(classic::copies(c, 35, 1., Tuning::default())[0].is_some());
                assert!(classic::copies(c, 50, 1., Tuning::default())[0].is_none());
            }
        }
        let mut replacement = births[0].clone();
        replacement.remaining = 10;
        cached.observe_replay(3, 36, &[replacement], Some(ImpactFrame::default()));
        assert_eq!(cached.slots[0].as_ref().unwrap().born, 36);
        cached.observe_replay(4, 0, &[], Some(ImpactFrame::default()));
        assert!(cached.slots.iter().all(Option::is_none));

        let mut diagnostic = CloudHistory::default();
        diagnostic.observe_replay(0, 10, &births, None);
        diagnostic.observe_replay(0, 11, &[], None);
        assert_eq!(diagnostic.slots[0].as_ref().unwrap().particle, births[0]);
    }

    pub(super) fn particle(life: u8) -> Particle {
        Particle {
            slot: 0,
            kind: 5,
            remaining: life,
            position: [10., 7., 20.],
            velocity: [2., 3., 4.],
        }
    }

    #[test]
    fn wakes_use_simulation_time_and_reset_or_slot_reuse_clears_old_clouds() {
        let mut h = CloudHistory::default();
        h.observe(0, 10, &[particle(30)]);
        h.observe(0, 40, &[]);
        let c = h.slots[0].as_ref().unwrap();
        let at_expiry = appearance(c, 40, 1.);
        let late = appearance(c, 140, 1.);
        assert!(late.1 > at_expiry.1 && late.2.alpha() < at_expiry.2.alpha());
        assert!(late.2.alpha() > 0.);
        assert_eq!(late, appearance(c, 140, 1.)); // paused/repeated renders do not age
        h.observe(0, 150, &[particle(85)]);
        assert_eq!(h.slots[0].as_ref().unwrap().observed, 150);
        h.observe(1, 0, &[]);
        assert!(h.slots.iter().all(Option::is_none));
        h.observe(1, 1, &[particle(5)]);
        h.observe(1, 807, &[]);
        assert!(h.slots[0].is_none());
    }
}
