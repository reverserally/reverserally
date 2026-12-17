//! Bounded cosmetic rain and snow, animated on the GPU
//! ([crate::precipitation_material]). Live pre-race animation never advances
//! the native world.
use crate::{
    render_shared::{FollowCamera, ViewState},
    simulation::Simulation,
};
use bevy::prelude::*;
use bevy::{
    asset::RenderAssetUsages,
    camera::visibility::NoFrustumCulling,
    ecs::system::SystemParam,
    light::{NotShadowCaster, NotShadowReceiver},
    mesh::{Indices, PrimitiveTopology},
};

/// The precipitation mesh, rain or snow.
#[derive(Component)]
pub struct Rain;

type WeatherCamera<'a> = (
    Entity,
    &'a Transform,
    Option<&'a Camera>,
    Option<&'a DistanceFog>,
    Option<&'a super::lens_drops::LensDrops>,
);

#[derive(Default)]
pub struct RainTime {
    generation: Option<u64>,
    seconds: f64,
}

impl RainTime {
    fn sample(
        &mut self,
        generation: u64,
        tick: u64,
        phase: crate::race_flow::Phase,
        dt: f64,
    ) -> u64 {
        if self.generation != Some(generation) {
            self.generation = Some(generation);
            self.seconds = 0.;
        }
        if phase.pre_race() {
            self.seconds += dt.clamp(0., 0.1);
        } else if phase != crate::race_flow::Phase::Paused {
            self.seconds = 0.;
        }
        tick.saturating_add((self.seconds * 100.) as u64)
    }
}

/// The clock rain and lens drops animate on, and what pauses it.
#[derive(SystemParam)]
pub struct RainClock<'w, 's> {
    flow: Res<'w, crate::race_flow::Flow>,
    view: Res<'w, ViewState>,
    time: Res<'w, Time<Real>>,
    window: Single<'w, 's, &'static Window>,
    quit: Option<Res<'w, crate::quit::Prompt>>,
    rain_time: Local<'s, RainTime>,
}

impl RainClock<'_, '_> {
    /// The animation tick for this frame.
    fn tick(&mut self, sim: &Simulation) -> u64 {
        // Replays retain their recorded animation time, including while seeking.
        if sim.playback.is_some() {
            return sim.current.source_tick;
        }
        let animate = self.window.focused
            && !self.view.debug_paused
            && !sim.failed
            && !sim.finished
            && self.quit.as_ref().is_none_or(|prompt| !prompt.blocking());
        self.rain_time.sample(
            sim.bridge.generation,
            sim.current.source_tick,
            self.flow.phase,
            if animate {
                self.time.delta_secs_f64()
            } else {
                0.
            },
        )
    }
}

/// What falls on a track and the ground it falls onto, resolved once per scene
/// from the authored track, so a replay shows what its race showed.
#[derive(Resource, Clone, Debug)]
pub struct Precipitation {
    /// Snowflakes instead of rain streaks and lens water.
    pub snow: bool,
    ground: Ground,
}

impl Precipitation {
    pub fn for_track(asset: &crate::track::Asset) -> Self {
        Self {
            snow: snowy(&asset.landmap),
            ground: Ground::sample(asset.world_size, |x, z| asset.height(x, z)),
        }
    }

    /// Rain over level ground, for scenes without a track.
    pub fn flat(size: f32) -> Self {
        Self {
            snow: false,
            ground: Ground::flat(size, 0.),
        }
    }
}

/// Share of the authored land map that snow and ice must cover for snowfall.
const SNOW_SHARE: f32 = 0.25;

/// Whether snow and ice cover a significant share of an authored land map.
pub fn snowy(landmap: &[u8]) -> bool {
    let snow = landmap
        .iter()
        .filter(|&&id| crate::ground_surface::family(id, false) == 5)
        .count();
    snow > 0 && snow as f32 >= landmap.len() as f32 * SNOW_SHARE
}

/// Coarse terrain heights the precipitation band rests on. Outside the track
/// the edge height continues, as the surroundings continue the boundary.
#[derive(Clone, Debug)]
struct Ground {
    size: f32,
    side: usize,
    /// `(side + 1)²` heights in track axes, x fastest.
    heights: Vec<f32>,
    low: f32,
    high: f32,
}

impl Ground {
    fn flat(size: f32, height: f32) -> Self {
        Self {
            size,
            side: 1,
            heights: vec![height; 4],
            low: height,
            high: height,
        }
    }

    fn sample(size: f32, height: impl Fn(f32, f32) -> f32) -> Self {
        const SIDE: usize = 32;
        let n = SIDE + 1;
        let heights: Vec<f32> = (0..n * n)
            .map(|i| {
                let step = size / SIDE as f32;
                height((i % n) as f32 * step, (i / n) as f32 * step)
            })
            .collect();
        Self {
            size,
            side: SIDE,
            low: heights.iter().copied().fold(f32::INFINITY, f32::min),
            high: heights.iter().copied().fold(f32::NEG_INFINITY, f32::max),
            heights,
        }
    }

    /// Streak and flake width unit: narrow views of large tracks keep the
    /// width rain always had.
    fn width(&self) -> f32 {
        (self.size / 2300.).max(0.035)
    }

    /// Heights packed four per vector for the shader.
    fn uniform(&self) -> [Vec4; crate::precipitation_material::HEIGHT_VECTORS] {
        let mut packed = [Vec4::ZERO; crate::precipitation_material::HEIGHT_VECTORS];
        for (i, height) in self.heights.iter().enumerate() {
            packed[i / 4][i % 4] = *height;
        }
        packed
    }

    /// Height under a render-space point, whose Z is minus the track's, as
    /// the shader reads it.
    #[cfg(test)]
    fn height(&self, x: f32, z: f32) -> f32 {
        let side = self.side as f32;
        let u = (x * side / self.size).clamp(0., side);
        let v = (-z * side / self.size).clamp(0., side);
        let (ix, iz) = (
            (u as usize).min(self.side - 1),
            (v as usize).min(self.side - 1),
        );
        let (a, b) = (u - ix as f32, v - iz as f32);
        let h = |x: usize, z: usize| self.heights[z * (self.side + 1) + x];
        (h(ix, iz) * (1. - a) + h(ix + 1, iz) * a) * (1. - b)
            + (h(ix, iz + 1) * (1. - a) + h(ix + 1, iz + 1) * a) * b
    }
}

/// Height of the falling band above the ground.
const BAND: f32 = 24.;
/// Side of the world-anchored squares that each hold their own drops.
const TILE: f32 = 32.;
/// Drops held at most, whatever the view, car count or frame rate.
const BUDGET: usize = 8192;
/// Farthest a view ray reaches for ground, and the widest half-span covered.
const REACH: f32 = 600.;
const MAX_HALF: f32 = 512.;
/// Drops per square unit at full intensity: heavy rain keeps the density it
/// had when 6144 streaks covered a 256-unit track.
const RAIN_DENSITY: f32 = 6144. / 65536.;
const SNOW_DENSITY: f32 = 0.2;

/// Ground rectangle, in render X and Z, where falling drops can be seen.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Area {
    min: Vec2,
    max: Vec2,
}

impl Area {
    fn track(size: f32) -> Self {
        Self {
            min: Vec2::new(0., -size),
            max: Vec2::new(size, 0.),
        }
    }

    fn union(self, other: Self) -> Self {
        Self {
            min: self.min.min(other.min),
            max: self.max.max(other.max),
        }
    }

    /// What a view sees between heights `low` and `high`, bounded around its
    /// centre. None until the camera has a usable projection.
    fn view(world_from_clip: Mat4, low: f32, high: f32) -> Option<Self> {
        if !world_from_clip.is_finite() {
            return None;
        }
        let (mut min, mut max) = (Vec2::INFINITY, Vec2::NEG_INFINITY);
        for (x, y) in [(-1., -1.), (1., -1.), (1., 1.), (-1., 1.)] {
            // Reversed depth: 1 is the near plane, smaller values lie deeper.
            let near = world_from_clip.project_point3(Vec3::new(x, y, 1.));
            let deeper = world_from_clip.project_point3(Vec3::new(x, y, 0.5));
            let direction = (deeper - near).normalize_or_zero();
            if !near.is_finite() || direction == Vec3::ZERO {
                return None;
            }
            for height in [low, high] {
                let t = if direction.y < -1e-4 {
                    ((height - near.y) / direction.y).clamp(0., REACH)
                } else {
                    REACH
                };
                let p = near + direction * t;
                min = min.min(p.xz());
                max = max.max(p.xz());
            }
        }
        Some(Self { min, max }.bounded())
    }

    fn bounded(self) -> Self {
        let center = (self.min + self.max) * 0.5;
        let half = ((self.max - self.min) * 0.5).min(Vec2::splat(MAX_HALF));
        Self {
            min: center - half,
            max: center + half,
        }
    }
}

/// Inclusive range of squares covering an area.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Tiles {
    x: [i32; 2],
    z: [i32; 2],
}

impl Tiles {
    fn cover(area: Area) -> Self {
        // A square only touched along its edge stays out.
        let span = |min: f32, max: f32| {
            let first = (min / TILE).floor() as i32;
            [first, ((max / TILE).ceil() as i32 - 1).max(first)]
        };
        Self {
            x: span(area.min.x, area.max.x),
            z: span(area.min.y, area.max.y),
        }
    }

    fn count(self) -> usize {
        ((self.x[1] - self.x[0] + 1) * (self.z[1] - self.z[0] + 1)) as usize
    }

    fn contains(self, other: Self) -> bool {
        self.x[0] <= other.x[0]
            && self.z[0] <= other.z[0]
            && self.x[1] >= other.x[1]
            && self.z[1] >= other.z[1]
    }

    fn expanded(self, n: i32) -> Self {
        Self {
            x: [self.x[0] - n, self.x[1] + n],
            z: [self.z[0] - n, self.z[1] + n],
        }
    }

    fn iter(self) -> impl Iterator<Item = (i32, i32)> {
        (self.z[0]..=self.z[1]).flat_map(move |z| (self.x[0]..=self.x[1]).map(move |x| (x, z)))
    }
}

/// What the precipitation mesh holds. Intensity and time change only the
/// material's uniform, so the mesh is rebuilt only when the view needs other
/// squares or the track changes between rain and snow.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Layout {
    snow: bool,
    /// None while nothing falls: one hidden drop keeps the pipeline prepared.
    tiles: Option<Tiles>,
}

impl Layout {
    /// Drops per square at full intensity, and how many the mesh holds once
    /// its squares share the budget.
    fn per_tile(self) -> (f32, f32) {
        let density = if self.snow {
            SNOW_DENSITY
        } else {
            RAIN_DENSITY
        };
        let full = density * TILE * TILE;
        match self.tiles {
            Some(tiles) => (full, full.min(BUDGET as f32 / tiles.count() as f32)),
            None => (full, 1.),
        }
    }

    /// Drops shown per square: a drop draws while its rank is below this.
    fn shown(self, intensity: f32) -> f32 {
        let (full, held) = self.per_tile();
        if self.tiles.is_some() && intensity > 0. {
            held.min(full * intensity * intensity)
        } else {
            0.
        }
    }

    /// Keep the squares while they still cover the view and are not far more
    /// than it needs; otherwise cover it with a square to spare on each side,
    /// so ordinary panning rarely rebuilds the mesh.
    fn next(self, snow: bool, needed: Option<Tiles>) -> Self {
        let tiles = needed.map(|needed| match self.tiles {
            Some(tiles)
                if self.snow == snow
                    && tiles.contains(needed)
                    && tiles.count() <= needed.expanded(2).count() =>
            {
                tiles
            }
            _ => needed.expanded(1),
        });
        Self { snow, tiles }
    }
}

/// The precipitation's entity, the assets it draws with and the layout its
/// mesh holds.
#[derive(SystemParam)]
pub struct RainDrawing<'w, 's> {
    rain: Query<
        'w,
        's,
        (
            &'static Mesh3d,
            &'static MeshMaterial3d<crate::precipitation_material::PrecipitationMaterial>,
        ),
        With<Rain>,
    >,
    meshes: ResMut<'w, Assets<Mesh>>,
    materials: ResMut<'w, Assets<crate::precipitation_material::PrecipitationMaterial>>,
    precipitation: Option<Res<'w, Precipitation>>,
    layout: Local<'s, Option<Layout>>,
}

// Rain is unlit. Follow the actual twilight, which lasts past the point
// where headlights reach full power. The moon must not relight the drops.
fn rain_brightness(elevation: f32) -> f32 {
    0.3 + 0.7
        * reverserally_visual::visual_lighting::ground_lighting::smooth(-0.15, 0.18, elevation)
}

pub fn rain_light(sim: &Simulation) -> f32 {
    rain_brightness(sim.scene_lighting().sun(sim.current.source_tick, 0.)[1])
}

pub fn update(
    mut commands: Commands,
    sim: NonSend<Simulation>,
    mut clock: RainClock,
    graphics: Option<Res<crate::graphics::Settings>>,
    cameras: Query<WeatherCamera<'_>, With<FollowCamera>>,
    mut ground: ResMut<Assets<crate::ground_material::GroundMaterial>>,
    drawing: RainDrawing,
) {
    let RainDrawing {
        rain,
        mut meshes,
        mut materials,
        precipitation,
        mut layout,
    } = drawing;
    let tick = clock.tick(&sim);
    let weather = sim.current.weather;
    let lighting = sim.light().weather(weather);
    let snow = precipitation.as_ref().is_some_and(|p| p.snow);
    let brightness = if snow {
        1. - 0.6 * lighting.headlights.clamp(0., 1.)
    } else {
        rain_light(&sim)
    };
    let looks = graphics.as_ref().map(|g| g.looks).unwrap_or_default();
    let mut surface = Vec4::ZERO;
    if looks.wet_reflections && weather.wetness > 0. {
        surface.x = 1.;
        surface.w = 1. - lighting.headlights;
    }
    if looks.splashes && weather.rain > 0. && !snow {
        surface.y = weather.rain * brightness;
        surface.z = (sim.current.source_tick % 100_000) as f32 * 0.01;
    }
    let changed: Vec<_> = ground
        .iter()
        .filter(|(_, m)| {
            m.extension.wetness.x != weather.wetness || m.extension.atmosphere != surface
        })
        .map(|(id, _)| id)
        .collect();
    for id in changed {
        let mut material = ground.get_mut(id).unwrap();
        material.extension.wetness.x = weather.wetness;
        material.extension.atmosphere = surface;
    }
    let size = f32::from(sim.log.launch.track.world_size);
    let fallback;
    let precipitation = match &precipitation {
        Some(precipitation) => &**precipitation,
        None => {
            fallback = Precipitation::flat(size);
            &fallback
        }
    };
    let terrain = &precipitation.ground;
    let mut area: Option<Area> = None;
    for (entity, camera, view, fog, lens) in &cameras {
        let seen = view
            .and_then(|view| {
                Area::view(
                    camera.to_matrix() * view.clip_from_view().inverse(),
                    terrain.low - 1.,
                    terrain.high + BAND,
                )
            })
            .unwrap_or_else(|| Area::track(size));
        area = Some(area.map_or(seen, |area| area.union(seen)));
        // Snow does not run down the lens.
        if let Some(drops) = super::lens_drops::LensDrops::at(tick, weather.rain).filter(|_| !snow)
        {
            commands.entity(entity).insert(drops);
        } else if lens.is_some() {
            commands
                .entity(entity)
                .remove::<super::lens_drops::LensDrops>();
        }
        if let Some(distance_fog) = self::fog(lighting.sky, weather, size, camera.translation) {
            commands.entity(entity).insert(distance_fog);
        } else if fog.is_some() {
            commands.entity(entity).remove::<DistanceFog>();
        }
    }
    let needed = (weather.rain > 0.)
        .then(|| Tiles::cover(area.unwrap_or_else(|| Area::track(size)).bounded()));
    let previous = *layout;
    let next = previous
        .unwrap_or(Layout { snow, tiles: None })
        .next(snow, needed);
    let params = crate::precipitation_material::FallUniform {
        motion: Vec4::new(
            (tick % 100000) as f32 * 0.01,
            weather.rain,
            next.shown(weather.rain),
            f32::from(u8::from(snow)),
        ),
        look: Vec4::new(
            terrain.width(),
            brightness,
            terrain.side as f32,
            terrain.size,
        ),
        heights: terrain.uniform(),
    };
    let Ok((mesh, material)) = rain.single() else {
        // Always present, even while dry, so loading prepares its pipeline.
        *layout = Some(next);
        commands.spawn((
            Rain,
            Mesh3d(meshes.add(precipitation_mesh(next))),
            MeshMaterial3d(
                materials.add(crate::precipitation_material::PrecipitationMaterial {
                    base: StandardMaterial {
                        base_color: Color::WHITE,
                        unlit: true,
                        alpha_mode: AlphaMode::Blend,
                        cull_mode: None,
                        ..default()
                    },
                    extension: crate::precipitation_material::Fall { params },
                }),
            ),
            Transform::default(),
            Visibility::Visible,
            NoFrustumCulling,
            NotShadowCaster,
            NotShadowReceiver,
        ));
        return;
    };
    if previous != Some(next)
        && let Some(mut mesh) = meshes.get_mut(&mesh.0)
    {
        *mesh = precipitation_mesh(next);
        *layout = Some(next);
    }
    if materials
        .get(&material.0)
        .is_some_and(|m| m.extension.params != params)
    {
        materials.get_mut(&material.0).unwrap().extension.params = params;
    }
}

/// Camera-relative haze for fog and rain over a track of `size`, shared by
/// races and the editor's preview. None when the air is clear.
pub fn fog(
    sky: [f32; 3],
    weather: reverserally_engine::weather::Sample,
    size: f32,
    camera: Vec3,
) -> Option<DistanceFog> {
    if weather.fog <= 0. && weather.rain <= 0. {
        return None;
    }
    let center = Vec3::new(size * 0.5, 0., -size * 0.5);
    let distance = camera.distance(center);
    let density = (weather.fog * 0.8 + weather.rain * 0.2).min(1.);
    Some(DistanceFog {
        // The distance falloff alone is already visible at zero
        // density. Fade it in up to the ordinary overcast haze level
        // so the first nonzero scenario tick cannot switch it on fully.
        color: Color::srgba(sky[0], sky[1], sky[2], (density / 0.064).min(1.)),
        falloff: FogFalloff::Linear {
            start: (distance - size * 0.75).max(0.),
            end: distance + size * (2.5 - 2.1 * density),
        },
        ..default()
    })
}

fn hash(i: u32, salt: u32) -> f32 {
    // The shader's hash, for the per-square rank offset.
    let mut v = i.wrapping_mul(374761393) ^ salt.wrapping_mul(668265263);
    v = (v ^ (v >> 13)).wrapping_mul(1274126177);
    (v ^ (v >> 16)) as f32 / u32::MAX as f32
}

fn tile_seed(x: i32, z: i32) -> u32 {
    let mut v = (x as u32).wrapping_mul(0x9e37_79b1) ^ (z as u32).wrapping_mul(0x85eb_ca77);
    v = (v ^ (v >> 15)).wrapping_mul(0x2c1b_3c6d);
    v ^ (v >> 12)
}

/// A rain streak's corners: across the camera's right axis at its head
/// (Y 0) and its tail (Y 1), which the shader stretches downwind.
const RAIN_CORNERS: [[f32; 2]; 4] = [[-0.35, 0.], [0.35, 0.], [1., 1.], [-1., 1.]];
const RAIN_TRIANGLES: [u32; 6] = [0, 1, 2, 0, 2, 3];
/// A flake's centre and a unit hexagon in the camera's right/up plane. A soft
/// hexagon reads as a round flake; a diamond reads as a star.
const SNOW_CORNERS: [[f32; 2]; 7] = [
    [0., 0.],
    [1., 0.],
    [0.5, 0.866_025_4],
    [-0.5, 0.866_025_4],
    [-1., 0.],
    [-0.5, -0.866_025_4],
    [0.5, -0.866_025_4],
];
const SNOW_TRIANGLES: [u32; 18] = [0, 1, 2, 0, 2, 3, 0, 3, 4, 0, 4, 5, 0, 5, 6, 0, 6, 1];

/// The static drops of a layout. Each square holds its own, so panning
/// reveals new ones without moving those already seen. Position carries the
/// square's X/Z origin and the drop's rank, UV its corner, and colour R its
/// 24-bit seed, exact in f32; the shader animates them.
fn precipitation_mesh(layout: Layout) -> Mesh {
    let (corners, triangles): (&[[f32; 2]], &[u32]) = if layout.snow {
        (&SNOW_CORNERS, &SNOW_TRIANGLES)
    } else {
        (&RAIN_CORNERS, &RAIN_TRIANGLES)
    };
    let (_, held) = layout.per_tile();
    let tiles: Vec<_> = layout
        .tiles
        .map_or_else(|| vec![(0, 0)], |tiles| tiles.iter().collect());
    let capacity = ((held.ceil() as usize) * tiles.len()).min(BUDGET);
    let mut positions = Vec::with_capacity(capacity * corners.len());
    let mut uvs = Vec::with_capacity(capacity * corners.len());
    let mut colors = Vec::with_capacity(capacity * corners.len());
    let mut indices = Vec::with_capacity(capacity * triangles.len());
    let mut drawn = 0;
    for (tx, tz) in tiles {
        let seed = tile_seed(tx, tz);
        // Ranks start at a per-square offset, so fractional counts average out.
        let offset = hash(seed, 0x51a7);
        let count = (held - offset).ceil().max(0.) as usize;
        let origin = [tx as f32 * TILE, tz as f32 * TILE];
        for i in 0..count.min(BUDGET - drawn) {
            let key = seed.wrapping_add(i as u32) & 0xff_ffff;
            let n = positions.len() as u32;
            for corner in corners {
                positions.push([origin[0], origin[1], i as f32 + offset]);
                uvs.push(*corner);
                colors.push([key as f32, 0., 0., 1.]);
            }
            indices.extend(triangles.iter().map(|t| n + t));
            drawn += 1;
        }
    }
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
    .with_inserted_indices(Indices::U32(indices))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pre_race_rain_clock_freezes_on_pause_and_returns_to_recorded_time_on_go_or_reset() {
        use crate::race_flow::Phase;
        let mut clock = RainTime::default();
        assert_eq!(clock.sample(1, 0, Phase::Briefing, 0.05), 5);
        assert_eq!(clock.sample(1, 0, Phase::Countdown, 0.05), 10);
        assert_eq!(clock.sample(1, 0, Phase::Paused, 1.), 10);
        assert_eq!(clock.sample(1, 0, Phase::Briefing, 0.), 10);
        assert_eq!(clock.sample(1, 0, Phase::Preparing, 0.05), 15);
        assert_eq!(clock.sample(1, 37, Phase::Racing, 1.), 37);
        assert_eq!(clock.sample(1, 37, Phase::Paused, 1.), 37);
        assert_eq!(clock.sample(1, 37, Phase::Results, 1.), 37);
        assert_eq!(clock.sample(2, 0, Phase::Briefing, 0.05), 5);
    }

    use bevy::mesh::VertexAttributeValues;

    fn layout(snow: bool, area: Area) -> Layout {
        Layout {
            snow,
            tiles: Some(Tiles::cover(area)),
        }
    }

    fn positions(mesh: &Mesh) -> &[[f32; 3]] {
        let Some(VertexAttributeValues::Float32x3(p)) = mesh.attribute(Mesh::ATTRIBUTE_POSITION)
        else {
            panic!("precipitation positions missing");
        };
        p
    }

    /// Every vertex's square origin, rank, corner and seed, bit for bit.
    fn drops(mesh: &Mesh) -> std::collections::HashSet<[u32; 9]> {
        let (Some(VertexAttributeValues::Float32x2(uv)), Some(VertexAttributeValues::Float32x4(c))) = (
            mesh.attribute(Mesh::ATTRIBUTE_UV_0),
            mesh.attribute(Mesh::ATTRIBUTE_COLOR),
        ) else {
            panic!("precipitation attributes missing");
        };
        positions(mesh)
            .iter()
            .zip(uv)
            .zip(c)
            .map(|((p, uv), c)| {
                [p[0], p[1], p[2], uv[0], uv[1], c[0], c[1], c[2], c[3]].map(f32::to_bits)
            })
            .collect()
    }

    #[test]
    fn precipitation_is_bounded_repeatable_and_nonempty_even_when_dry() {
        let huge = Area {
            min: Vec2::splat(-5000.),
            max: Vec2::splat(5000.),
        }
        .bounded();
        for snow in [false, true] {
            let corners = if snow { 7 } else { 4 };
            for area in [Area::track(255.), huge] {
                let a = precipitation_mesh(layout(snow, area));
                let b = precipitation_mesh(layout(snow, area));
                assert!((corners..=BUDGET * corners).contains(&a.count_vertices()));
                assert_eq!(a.count_vertices() % corners, 0);
                assert_eq!(positions(&a), positions(&b));
            }
            // Dry, one drop keeps the pipeline prepared and none is shown.
            let dry = Layout { snow, tiles: None };
            assert_eq!(precipitation_mesh(dry).count_vertices(), corners);
            assert_eq!(dry.shown(1.), 0.);
        }
        // The widest view stays within the drop budget.
        assert!(Tiles::cover(huge).count() < BUDGET);
    }

    #[test]
    fn intensity_changes_only_how_many_held_drops_are_shown() {
        let track = layout(false, Area::track(256.));
        assert_eq!(track.shown(0.), 0.);
        let shown = [0.2, 0.55, 1.].map(|rain| track.shown(rain));
        assert!(shown[1] > shown[0] * 5. && shown[2] > shown[1] * 3.);
        // Heavy rain keeps 6144 streaks over a 256-unit track.
        let mesh = precipitation_mesh(track);
        let held = positions(&mesh).len() / 4;
        assert!((6080..=6208).contains(&held), "{held}");
        assert!(shown[2] >= 96.);
        // Snow is denser; a wide view shares the budget and thins both.
        assert!(layout(true, Area::track(256.)).shown(1.) > shown[2]);
        let wide = layout(true, Area::track(1000.).bounded());
        assert_eq!(wide.shown(1.), wide.per_tile().1);
        assert!(wide.per_tile().1 < wide.per_tile().0);
    }

    #[test]
    fn panning_keeps_the_drops_already_in_view() {
        let area = |x: f32| Area {
            min: Vec2::new(x, -64.),
            max: Vec2::new(x + 96., 0.),
        };
        for snow in [false, true] {
            let shared = drops(&precipitation_mesh(layout(snow, area(32.))));
            for x in [0., 64.] {
                let moved = drops(&precipitation_mesh(layout(snow, area(x))));
                // Two of the three squares overlap; their drops stay put.
                let kept = shared.intersection(&moved).count() as f32;
                let ratio = kept / shared.len() as f32;
                assert!((0.55..0.8).contains(&ratio), "{ratio}");
            }
        }
    }

    #[test]
    fn the_mesh_is_rebuilt_only_when_the_view_leaves_its_squares() {
        let needed = |x: f32| {
            Tiles::cover(Area {
                min: Vec2::new(x, -64.),
                max: Vec2::new(x + 96., 0.),
            })
        };
        let first = Layout {
            snow: false,
            tiles: None,
        }
        .next(false, Some(needed(0.)));
        assert_eq!(first.tiles, Some(needed(0.).expanded(1)));
        // A small pan stays inside the spare squares.
        assert_eq!(first.next(false, Some(needed(20.))), first);
        // Leaving them, zooming far in, turning to snow or drying rebuilds.
        assert_ne!(first.next(false, Some(needed(80.))), first);
        let close = Tiles {
            x: [1, 1],
            z: [-1, -1],
        };
        let wide = first.next(
            false,
            Some(Tiles {
                x: [-10, 10],
                z: [-10, 10],
            }),
        );
        assert_ne!(wide.next(false, Some(close)), wide);
        assert_ne!(first.next(true, Some(needed(0.))), first);
        assert_eq!(first.next(false, None).tiles, None);
    }

    #[test]
    fn a_view_beyond_the_track_edge_gets_precipitation_there() {
        // The race camera's orthographic view, centred on the track corner.
        let target = Vec3::ZERO;
        let eye = Vec3::new(0., 100., 60.);
        let camera = Transform::from_translation(eye).looking_at(target, Vec3::NEG_Z);
        use bevy::camera::CameraProjection;
        let mut projection = OrthographicProjection {
            scaling_mode: bevy::camera::ScalingMode::FixedVertical {
                viewport_height: 80.,
            },
            ..OrthographicProjection::default_3d()
        };
        projection.update(1920., 1080.);
        let clip = projection.get_clip_from_view();
        let area = Area::view(camera.to_matrix() * clip.inverse(), -1., BAND).unwrap();
        // About 142 units wide; the band's top lies nearer the camera.
        assert!(area.min.x < -60. && area.max.x > 60., "{area:?}");
        assert!(area.min.y < -40. && area.max.y > 40., "{area:?}");
        let mesh = precipitation_mesh(layout(false, area));
        // Square origins: X below zero or track Z below zero lie outside.
        let outside = positions(&mesh)
            .iter()
            .filter(|p| p[0] < 0. || p[1] >= 0.)
            .count();
        assert!(outside > positions(&mesh).len() / 2, "{outside}");
        // A projection not yet computed falls back to the track.
        assert!(Area::view(Mat4::ZERO.inverse(), -1., BAND).is_none());
    }

    #[test]
    fn the_shader_reads_the_terrain_and_continues_its_edge_outside() {
        let ground = Ground::sample(100., |x, z| x * 0.1 + z * 0.2);
        assert_eq!((ground.low, ground.high), (0., 30.));
        assert!((ground.height(50., -50.) - 15.).abs() < 1e-4);
        // Render Z is minus track Z; beyond the edge the edge height holds.
        assert!((ground.height(-40., 0.) - 0.).abs() < 1e-4);
        assert!((ground.height(140., -140.) - 30.).abs() < 1e-4);
        // Packed four per vector, x fastest, as precipitation.wgsl indexes it.
        let packed = ground.uniform();
        let n = ground.side + 1;
        for (i, height) in ground.heights.iter().enumerate() {
            assert_eq!(packed[i / 4][i % 4], *height);
        }
        assert!((packed[(n + 1) / 4][(n + 1) % 4] - 0.3 * 100. / 32.).abs() < 1e-5);
        assert!(n * n <= crate::precipitation_material::HEIGHT_VECTORS * 4);
        assert_eq!(Ground::flat(255., 0.).width(), 255. / 2300.);
    }

    #[test]
    fn snowfall_needs_a_significant_share_of_snow_or_ice() {
        // Normalized land IDs 7 and 8 are snow and ice; 2 is grass.
        let map = |snow: usize, ice: usize| {
            let mut map = vec![2_u8; 1000];
            map[..snow].fill(7);
            map[snow..snow + ice].fill(8);
            map
        };
        assert!(!snowy(&map(0, 0)));
        assert!(!snowy(&map(100, 100)));
        assert!(snowy(&map(150, 100)));
        assert!(snowy(&map(0, 1000)));
    }
}
