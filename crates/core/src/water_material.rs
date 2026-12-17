//! Renderer-only standing water: procedural sky and sun/moon reflections, wind
//! streaks, swells and rain rings, plus the shading used by boat-like car wakes.
//! Everything reads the observed weather and captured time of day. There is no
//! auxiliary camera, render target or mirrored scene pass, and the native plane
//! and water level remain flat.
use crate::{cloud_shadows::CloudShadows, graphics::Skybox, skybox::OpenSky};
use bevy::{
    asset::{load_internal_asset, uuid_handle},
    mesh::MeshVertexBufferLayoutRef,
    pbr::{ExtendedMaterial, MaterialExtension, MaterialExtensionKey, MaterialExtensionPipeline},
    prelude::*,
    render::render_resource::{
        AsBindGroup, RenderPipelineDescriptor, ShaderType, SpecializedMeshPipelineError,
    },
    shader::ShaderRef,
};
use reverserally_engine::{lighting::Lighting, weather};
use reverserally_visual::visual_lighting::ground_lighting::smooth;

const SKY_SHADER: Handle<Shader> = uuid_handle!("c31e0a75-4b47-40d7-8985-141e1aa8e00f");
const SURFACE_SHADER: Handle<Shader> = uuid_handle!("25e2e891-abb2-45f1-aaa4-d41e8ae343c7");
const WAKE_SHADER: Handle<Shader> = uuid_handle!("3d9d30a3-4599-4c66-8b12-6e8f8eb064bb");
// Also imported by the scene-wide cloud shadow pass, which relies on this plugin
// for it and its pattern texture.
const CLOUD_SHADOW_SHADER: Handle<Shader> = uuid_handle!("5b0f3e9c-6a51-4d7e-9c1b-2f84a7d6e310");
const CLOUDS: Handle<Image> = crate::cloud_shadows::PATTERN;

pub type WaterMaterial = ExtendedMaterial<StandardMaterial, Surface>;
pub type WakeMaterial = ExtendedMaterial<StandardMaterial, Wake>;

/// Transparent draws sort by view depth. The water plane's centre is usually
/// the track centre, so cars' wakes, spray and smoke could otherwise sort behind
/// the water and be veiled by it. This bias only orders the water first; the
/// matching rasterizer depth bias is removed in `specialize`.
const SORT_FIRST: f32 = -1.0e6;
/// Water beyond the track edge usually lies behind the track's own plane.
pub const SORT_OUTSIDE: f32 = SORT_FIRST * 2.;

/// Presentation inputs shared by the surface and wake shaders.
#[derive(Clone, Copy, Debug, Default, PartialEq, Reflect, ShaderType)]
pub struct Sky {
    /// x: presentation seconds; y: observed rain; z: observed cloud cover.
    pub clock: Vec4,
    /// Clear-sky reflection colour (linear).
    pub zenith: Vec4,
    /// Sunlit/moonlit cloud colour (linear).
    pub cloud: Vec4,
    /// Overcast cloud underside (linear); matches the weathered background.
    pub shade: Vec4,
    /// Direction toward the sun or moon in rendering axes; w: glint strength.
    pub sun: Vec4,
    /// Sun or moon glint colour (linear).
    pub glint: Vec4,
    /// Diffuse light on shoreline foam, in display units.
    pub light: Vec4,
    /// Warm horizon glow around sunrise and sunset (linear).
    pub glow: Vec4,
    /// x/y: the sun's horizontal direction, also while it is below the horizon.
    pub azimuth: Vec4,
}

// Neither extension declares bindless resources. ExtendedMaterial then keeps the
// base StandardMaterial on ordinary bindings too, including on devices with
// partial bindless support.
#[derive(Asset, AsBindGroup, Reflect, Debug, Clone, Default)]
pub struct Surface {
    #[uniform(100)]
    pub sky: Sky,
    /// Terrain heights shared with car lighting; depth tints the water body.
    #[texture(101)]
    #[sampler(102)]
    pub heights: Option<Handle<Image>>,
    /// x: extent of `heights`; y: water level; z/w: track-axis origin of
    /// `heights`.
    #[uniform(103)]
    pub ground: Vec4,
    /// Cloud shapes shared with the shadow pass.
    #[texture(104)]
    #[sampler(105)]
    pub clouds: Handle<Image>,
}

#[derive(Asset, AsBindGroup, Reflect, Debug, Clone, Default)]
pub struct Wake {
    #[uniform(100)]
    pub sky: Sky,
    #[texture(101)]
    #[sampler(102)]
    pub clouds: Handle<Image>,
}

impl MaterialExtension for Surface {
    fn fragment_shader() -> ShaderRef {
        SURFACE_SHADER.into()
    }
    fn specialize(
        _: &MaterialExtensionPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        _: &MeshVertexBufferLayoutRef,
        _: MaterialExtensionKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        // Keep the transparent sort bias without moving the plane's depth test.
        if let Some(depth) = &mut descriptor.depth_stencil {
            depth.bias.constant = 0;
        }
        Ok(())
    }
}

impl MaterialExtension for Wake {
    fn fragment_shader() -> ShaderRef {
        WAKE_SHADER.into()
    }
}

pub struct WaterPlugin;
impl Plugin for WaterPlugin {
    fn build(&self, app: &mut App) {
        load_internal_asset!(
            app,
            CLOUD_SHADOW_SHADER,
            "cloud_shadow.wgsl",
            Shader::from_wgsl
        );
        app.world_mut()
            .resource_mut::<Assets<Image>>()
            .insert(&CLOUDS, crate::cloud_shadows::pattern())
            .unwrap();
        load_internal_asset!(app, SKY_SHADER, "water_sky.wgsl", Shader::from_wgsl);
        crate::skybox::configure(app);
        load_internal_asset!(app, SURFACE_SHADER, "water.wgsl", Shader::from_wgsl);
        load_internal_asset!(app, WAKE_SHADER, "wake.wgsl", Shader::from_wgsl);
        app.add_plugins(MaterialPlugin::<WaterMaterial>::default());
        app.add_plugins(MaterialPlugin::<WakeMaterial>::default());
    }
}

/// Spawn the water plane over the whole track at `level`. Static menu previews
/// keep the fixed noon sky and phase from `material`.
pub fn spawn(
    commands: &mut Commands,
    color: [u8; 3],
    heights: Handle<Image>,
    size: f32,
    level: f32,
) {
    spawn_surface(
        commands,
        color,
        heights,
        Vec4::new(size, level, 0., 0.),
        Plane3d::default().mesh().size(size, size).build(),
        Transform::from_xyz(size / 2., level, -size / 2.),
        SORT_FIRST,
    );
}

/// Spawn standing water whose depth samples `heights` over `ground`'s region.
pub fn spawn_surface(
    commands: &mut Commands,
    color: [u8; 3],
    heights: Handle<Image>,
    ground: Vec4,
    mesh: Mesh,
    transform: Transform,
    sort: f32,
) -> Entity {
    let entity = commands.spawn_empty().id();
    commands.queue(move |world: &mut World| {
        world.init_resource::<Assets<WaterMaterial>>();
        let mut material = material(color);
        material.base.depth_bias = sort;
        material.extension.heights = Some(heights);
        material.extension.ground = ground;
        let material = world.resource_mut::<Assets<WaterMaterial>>().add(material);
        let mesh = world.resource_mut::<Assets<Mesh>>().add(mesh);
        world.entity_mut(entity).insert((
            crate::track::PaletteGeometry,
            Mesh3d(mesh),
            MeshMaterial3d(material),
            bevy::light::NotShadowCaster,
            transform,
        ));
    });
    entity
}

pub fn material([r, g, b]: [u8; 3]) -> WaterMaterial {
    WaterMaterial {
        base: StandardMaterial {
            // The authored palette tint remains the water body colour.
            base_color: Color::srgba_u8(r, g, b, 200),
            alpha_mode: AlphaMode::Blend,
            // Reflections are procedural; keep the PBR highlight restrained.
            perceptual_roughness: 0.6,
            reflectance: 0.1,
            cull_mode: None,
            depth_bias: SORT_FIRST,
            ..default()
        },
        extension: Surface {
            sky: sky(Lighting::default(), 0, weather::Sample::default(), 0.),
            clouds: CLOUDS,
            ..default()
        },
    }
}

pub fn wake_material() -> WakeMaterial {
    WakeMaterial {
        base: StandardMaterial {
            alpha_mode: AlphaMode::Blend,
            perceptual_roughness: 1.0,
            reflectance: 0.1,
            cull_mode: None,
            ..default()
        },
        extension: Wake {
            sky: sky(Lighting::default(), 0, weather::Sample::default(), 0.),
            clouds: CLOUDS,
        },
    }
}

fn linear(srgb: [f32; 3]) -> Vec4 {
    let [r, g, b, _] = Color::srgb(srgb[0], srgb[1], srgb[2])
        .to_linear()
        .to_f32_array();
    Vec4::new(r, g, b, 1.)
}

fn lerp3(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t)
}

/// Reflection inputs for one displayed source tick. Reads only the observed
/// weather sample, never forecast targets, and no simulation RNG.
pub fn sky(lighting: Lighting, tick: u64, observed: weather::Sample, seconds: f32) -> Sky {
    let clear = lighting.sample(tick, 0.);
    let lit = clear.weather(observed);
    let overcast = clear
        .weather(weather::Sample {
            cloud: 1.,
            fog: 0.,
            ..observed
        })
        .sky;
    let day = 1. - clear.headlights;
    let cover = observed.cloud.clamp(0., 1.);
    let [dx, dy, dz] = clear.direction;
    // Matches the lighting's twilight band either side of the horizon.
    let twilight = 1. - smooth(0., 0.35, dy.abs());
    // Cloud tops take the sun's colour: white by day, glowing warm at dusk
    // and dawn and dim blue-grey under the moon. Thick cover becomes the
    // overcast grey of the weathered background.
    let tint = clear.color;
    let sunlit = lerp3(
        [0.12, 0.13, 0.17],
        [0.97 * tint[0], 0.97 * tint[1], 0.99 * tint[2]],
        day,
    );
    let sunlit = lerp3(sunlit, [0.98, 0.62, 0.48], twilight * 0.75);
    let cloud = lerp3(sunlit, overcast.map(|v| v * 1.25), cover * cover);
    let glow = (twilight * (1. - 0.85 * cover)).max(0.);
    // Glints fade with the horizon crossing, the moon's lower illuminance and
    // cloud cover; overcast skies leave no sun or moon reflection.
    let glint = lit.illuminance / 10000. * (1. - cover).max(0.).sqrt();
    let noon = 10000. * 6. / 7. + 1800.;
    // Roughly follows the scene's tone curve, which compresses bright light.
    let light: [f32; 3] = std::array::from_fn(|i| {
        ((lit.color[i] * lit.illuminance * dy.max(0.) + lit.ambient_color[i] * lit.ambient) / noon)
            .clamp(0., 1.1)
            .powf(0.75)
    });
    Sky {
        clock: Vec4::new(seconds, observed.rain.clamp(0., 1.), cover, 0.),
        zenith: linear(clear.sky),
        cloud: linear(cloud),
        shade: linear(overcast),
        sun: Vec3::new(dx, dy, dz).normalize_or(Vec3::Y).extend(glint),
        glint: linear(clear.color),
        light: Vec3::from_array(light).extend(1.),
        glow: linear([1., 0.52, 0.28]) * glow,
        azimuth: {
            let [x, _, z] = lighting.sun(tick, 0.);
            Vec2::new(x, z).normalize_or(Vec2::Y).extend(0.).extend(0.)
        },
    }
}

/// Follows the displayed tick, so pause holds the animation phase and replay
/// seeking or checkpoint continuation restores it.
#[cfg(feature = "graphics")]
pub fn update(
    mut commands: Commands,
    sim: NonSend<crate::simulation::Simulation>,
    view: Res<crate::render_shared::ViewState>,
    graphics: Res<crate::graphics::Settings>,
    mut surfaces: ResMut<Assets<WaterMaterial>>,
    mut wakes: ResMut<Assets<WakeMaterial>>,
    mut cameras: Query<
        (Entity, &mut CloudShadows, Option<&mut OpenSky>),
        With<crate::render_shared::FollowCamera>,
    >,
) {
    let tick = sim
        .network
        .as_ref()
        .and_then(|n| n.presentation_tick())
        .unwrap_or(sim.current.source_tick);
    let seconds =
        ((tick as f64 + f64::from(view.render_alpha(&sim)) - 1.).max(0.) * 0.01 % 100_000.) as f32;
    let lighting = sim.scene_lighting();
    let source_tick = sim.current.source_tick;
    let value = sky(lighting, source_tick, sim.current.weather, seconds);
    apply_sky(value, &mut surfaces, &mut wakes);
    let next = CloudShadows::at(lighting, source_tick, &value);
    let background = (graphics.skybox == Skybox::Enhanced).then(|| {
        OpenSky::new(
            &value,
            lighting.sun(source_tick, 0.)[1],
            sim.current.weather.fog,
        )
    });
    for (entity, mut shadows, sky) in &mut cameras {
        shadows.set_if_neq(next);
        match (sky, background) {
            (Some(mut sky), Some(current)) => {
                sky.set_if_neq(current);
            }
            (None, Some(current)) => {
                commands.entity(entity).insert(current);
            }
            (Some(_), None) => {
                commands.entity(entity).remove::<OpenSky>();
            }
            (None, None) => {}
        }
    }
}

/// Give every water surface and wake one sky, shared by races and the editor.
#[cfg(feature = "graphics")]
pub fn apply_sky(
    value: Sky,
    surfaces: &mut Assets<WaterMaterial>,
    wakes: &mut Assets<WakeMaterial>,
) {
    // Unchanged (paused) frames leave the bind groups alone.
    let changed: Vec<_> = surfaces
        .iter()
        .filter(|(_, m)| m.extension.sky != value)
        .map(|(id, _)| id)
        .collect();
    for id in changed {
        surfaces.get_mut(id).unwrap().extension.sky = value;
    }
    let changed: Vec<_> = wakes
        .iter()
        .filter(|(_, m)| m.extension.sky != value)
        .map(|(id, _)| id)
        .collect();
    for id in changed {
        wakes.get_mut(id).unwrap().extension.sky = value;
    }
}
