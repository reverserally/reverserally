//! Optional race-camera effects. Share reduced-resolution passes, then
//! composite at scene resolution before lens water and UI.
mod traffic;
use super::{FollowCamera, RaceSun, Simulation};
use bevy::{
    asset::{load_internal_asset, uuid_handle},
    camera::visibility::VisibilitySystems,
    core_pipeline::{
        Core3d, Core3dSystems, FullscreenShader, fullscreen_material::fullscreen_material_system,
        tonemapping::tonemapping,
    },
    light::Cascades,
    pbr::ViewShadowBindings,
    prelude::*,
    render::{
        Render, RenderApp, RenderStartup, RenderSystems,
        extract_component::{
            ComponentUniforms, DynamicUniformIndex, ExtractComponent, ExtractComponentPlugin,
            UniformComponentPlugin,
        },
        render_resource::{
            binding_types::{
                sampler, texture_2d, texture_2d_array, texture_depth_2d,
                texture_depth_2d_multisampled, uniform_buffer,
            },
            *,
        },
        renderer::{RenderContext, RenderDevice, ViewQuery},
        texture::TextureCache,
        view::{ViewDepthTexture, ViewTarget},
    },
    transform::TransformSystems,
};
use reverserally_core::graphics::Settings as Graphics;
use reverserally_visual::visual_lighting::ground_lighting::smooth;

const SHADER: Handle<Shader> = uuid_handle!("90dd15f1-0c1a-45b8-930b-7ce87b61b3ee");
const SCATTER_FORMAT: TextureFormat = TextureFormat::Rgba8Unorm;
const SURFACE_FORMAT: TextureFormat = TextureFormat::Rgba16Float;

pub fn configure(app: &mut App) {
    load_internal_asset!(app, SHADER, "atmosphere.wgsl", Shader::from_wgsl);
    app.add_plugins((
        ExtractComponentPlugin::<AtmosphereUniform>::default(),
        UniformComponentPlugin::<AtmosphereUniform>::default(),
    ))
    .add_systems(
        PostUpdate,
        reverserally_core::scenery::wind::sway.before(TransformSystems::Propagate),
    )
    .add_systems(
        PostUpdate,
        (update, update_paint)
            .after(super::lighting::stabilize_shadow_cascades)
            .after(VisibilitySystems::CalculateBounds)
            .after(VisibilitySystems::VisibilityPropagate)
            .after(bevy::camera::CameraUpdateSystems)
            .after(TransformSystems::Propagate),
    );
    if let Some(render) = app.get_sub_app_mut(RenderApp) {
        render
            .add_systems(RenderStartup, init)
            .add_systems(Render, prepare.in_set(RenderSystems::PrepareResources))
            .add_systems(
                Core3d,
                draw.in_set(Core3dSystems::PostProcess)
                    .after(super::cloud_shadows::ShadowPass)
                    .before(tonemapping)
                    .before(fullscreen_material_system::<super::lens_drops::LensDrops>),
            );
    }
}

#[derive(Component, Clone, Copy, ExtractComponent, ShaderType)]
struct AtmosphereUniform {
    world_from_clip: Mat4,
    light_from_world: Mat4,
    // xyz: linear scattered light, w: bloom.
    light: Vec4,
    // xy: virtual sun just outside the image, z: transmission.
    solar: Vec4,
    clip_from_world: Mat4,
    // xyz: map width, water level and clock. W follows the road elevation.
    lake: Vec4,
    origins: [Vec4; 24],
    directions: [Vec4; 24],
    masks: traffic::Masks,
    cars: traffic::CarMask,
    view_direction: Vec4,
    // Visible cars, headlight fade, rain and fog.
    traffic: Vec4,
    // Clear sky, overcast, road water, lightning.
    climate: Vec4,
    // Displayed car position and vertical view span at that depth.
    focus: Vec4,
    // Focus UV and chase blur offset in units of image height.
    lens: Vec4,
    tone: Vec4,
    sun_glare: u32,
    lens_flare: u32,
    light_streaks: u32,
    occlusion: u32,
    water_reflections: u32,
    ground_mist: u32,
    particles: u32,
    heat_haze: u32,
    lightning: u32,
    tilt_shift: u32,
    depth_of_field: u32,
    motion_blur: u32,
    sharpen: u32,
    film_grain: u32,
    wet_reflections: u32,
    grade: u32,
    vignette: u32,
    active: u32,
}

// Reconstruct each storm from the source tick, including seeks. Keep
// flashes well separated and taper the second pulse.
fn flash(tick: u64, rain: f32) -> f32 {
    let cycle = tick / 1700;
    let start = 80 + (cycle.wrapping_mul(739) % 970);
    let t = (tick % 1700) as f32 - start as f32;
    let pulse = |offset: f32, width: f32| (1. - ((t - offset) / width).abs()).max(0.);
    smooth(0.56, 0.9, rain) * (pulse(10., 9.) + 0.48 * pulse(33., 12.))
}

fn strength(elevation: f32, cloud: f32, fog: f32) -> f32 {
    let low = 1. - smooth(0.24, 0.74, elevation);
    smooth(0., 0.17, elevation)
        * (0.042 + 0.098 * low)
        * (1. - smooth(0.3, 0.95, cloud))
        * (1. - fog)
}

// Perspective views can put the car outside the frame or behind the
// camera. Never focus the entire scene on an invisible subject.
fn lens_focus(clip: Vec4, vertical_scale: f32) -> Option<(Vec2, f32)> {
    if clip.w <= 0. || clip.xy().abs().max_element() > clip.w || !(0.0..=clip.w).contains(&clip.z) {
        return None;
    }
    let uv = clip.xy() / clip.w * vec2(0.5, -0.5) + Vec2::splat(0.5);
    Some((uv, 2. * clip.w / vertical_scale))
}

fn chase_blur(velocity: Vec3, rotation: Quat, span: f32) -> Vec2 {
    // Ground speed controls the shutter. A jump alone cannot trigger blur.
    let ground = Vec3::new(velocity.x, 0., velocity.z);
    let speed = smooth(15., 32., ground.length());
    let screen = (rotation.inverse() * ground).xy() * vec2(1., -1.);
    (screen * (0.006 / span)).clamp_length_max(0.0038) * speed
}

#[derive(bevy::ecs::system::SystemParam)]
struct WaterPlanes<'w, 's> {
    meshes:
        Query<'w, 's, &'static MeshMaterial3d<reverserally_core::water_material::WaterMaterial>>,
    materials: Res<'w, Assets<reverserally_core::water_material::WaterMaterial>>,
}

#[derive(bevy::ecs::system::SystemParam)]
struct Vehicles<'w, 's> {
    meshes: traffic::CarMeshes<'w, 's>,
    view: Option<Res<'w, super::ViewState>>,
    rig: Option<Res<'w, reverserally_core::camera::Rig>>,
    free: Option<Res<'w, reverserally_core::free_camera::FreeCamera>>,
    cars: Query<
        'w,
        's,
        (
            &'static super::Car,
            &'static GlobalTransform,
            &'static InheritedVisibility,
        ),
    >,
    precipitation: Option<Res<'w, super::weather::Precipitation>>,
}

fn update(
    vehicles: Vehicles,
    water: WaterPlanes,
    mut commands: Commands,
    graphics: Option<Res<Graphics>>,
    sim: Option<NonSend<Simulation>>,
    cameras: Query<(Entity, &Camera, &GlobalTransform), With<FollowCamera>>,
    suns: Query<(&DirectionalLight, &Cascades), With<RaceSun>>,
) {
    let (Some(sim), Some(graphics)) = (sim, graphics) else {
        return;
    };
    let looks = graphics.looks;
    let mut origins = [Vec4::ZERO; 24];
    let mut directions = [Vec4::ZERO; 24];
    let mut count = 0;
    let lamps = if graphics.headlights {
        sim.light().headlights
    } else {
        0.
    };
    if looks.headlight_beams && lamps > 0. {
        for (car, pose, visibility) in &vehicles.cars {
            if !visibility.get() || car.0 >= sim.current.count || count == origins.len() {
                continue;
            }
            origins[count] = pose.translation().extend(0.);
            directions[count] = (pose.rotation() * Vec3::Z).extend(0.);
            count += 1;
        }
    }
    let sun = Vec3::from_array(sim.scene_lighting().sun(sim.current.source_tick, 0.));
    let weather = sim.current.weather;
    let low = 1. - smooth(0.18, 0.7, sun.y);
    let day = smooth(-0.15, 0.24, sun.y);
    let followed = vehicles.view.as_ref().map_or(0, |v| v.follow_player);
    let chase = vehicles
        .rig
        .as_ref()
        .is_some_and(|rig| rig.settings.mode == reverserally_core::CameraMode::Follow)
        && !vehicles.free.as_ref().is_some_and(|free| free.enabled());
    let center = (followed < sim.current.count).then(|| {
        let alpha = vehicles.view.as_ref().map_or(1., |v| v.render_alpha(&sim));
        super::cars::displayed_pose(&sim, followed, alpha).translation
    });

    for (entity, camera, transform) in &cameras {
        let cascade = suns
            .iter()
            .find(|(light, _)| light.shadow_maps_enabled)
            .and_then(|(_, maps)| maps.cascades.get(&entity)?.first());
        let rays = if looks.god_rays && cascade.is_some() {
            strength(sun.y, weather.cloud, weather.fog)
        } else {
            0.
        };
        let tint = Vec3::new(1., 0.9, 0.72).lerp(Vec3::new(1., 0.51, 0.18), low);
        let forward = transform.forward().dot(sun).max(0.);
        // The orthographic race view has no horizon. Project the light onto
        // the top edge of the lens, fading as the camera turns away.
        let sun_x = 0.5 + 0.84 * transform.right().dot(sun);
        let sun_y = -0.035 - 0.32 * sun.y.max(0.);
        let transmission = smooth(0.01, 0.16, sun.y)
            * low
            * smooth(0.05, 0.62, forward)
            * (1. - smooth(0.25, 0.96, weather.cloud))
            * (1. - weather.fog);
        let plane = water
            .meshes
            .iter()
            .filter_map(|m| water.materials.get(m))
            .map(|m| m.extension.ground)
            .find(|g| g.z == 0. && g.w == 0. && g.x > 0.)
            .unwrap_or_default();
        let seconds = (sim.current.source_tick % 10_000_000) as f32 * 0.01;
        let rain = if vehicles.precipitation.as_ref().is_some_and(|p| p.snow) {
            0.
        } else {
            weather.rain
        };
        let clip_from_world = camera.clip_from_view() * transform.to_matrix().inverse();
        let focus = center.and_then(|car| {
            lens_focus(
                clip_from_world * car.extend(1.),
                camera.clip_from_view().y_axis.y,
            )
        });
        let tilt_shift = looks.tilt_shift && focus.is_some();
        let depth_of_field = looks.depth_of_field && focus.is_some();
        let (uv, span) = focus.unwrap_or_default();
        let center = center.unwrap_or_default();
        let blur = if looks.motion_blur && chase && focus.is_some() {
            let v = sim.current.cars[followed].values();
            chase_blur(
                Vec3::new(v[3] as f32, v[4] as f32, -v[5] as f32),
                transform.rotation(),
                span,
            )
        } else {
            Vec2::ZERO
        };
        let masks = traffic::project(clip_from_world, &origins[..count], &directions[..count]);
        let wet_reflections = looks.wet_reflections && weather.wetness > 0.;
        let active = looks.sun_glare
            || looks.lens_flare
            || looks.light_streaks
            || looks.occlusion
            || looks.water_reflections
            || count != 0
            || looks.ground_mist
            || looks.particles
            || looks.heat_haze
            || looks.lightning
            || tilt_shift
            || depth_of_field
            || blur != Vec2::ZERO
            || looks.sharpen
            || looks.film_grain
            || wet_reflections
            || rays > 0.
            || looks.bloom
            || looks.grade as u32 != 0
            || looks.vignette;
        commands.entity(entity).insert(AtmosphereUniform {
            active: u32::from(active),
            grade: looks.grade as u32,
            vignette: u32::from(looks.vignette),
            world_from_clip: transform.to_matrix() * camera.clip_from_view().inverse(),
            light_from_world: cascade.map_or(Mat4::IDENTITY, |c| c.clip_from_world),
            light: (tint * rays).extend(if looks.bloom { 1. } else { 0. }),
            solar: Vec4::new(sun_x, sun_y, transmission, 0.),
            clip_from_world,
            lake: Vec4::new(plane.x, plane.y, seconds, center.y),
            origins,
            directions,
            masks,
            cars: if looks.light_streaks {
                vehicles.meshes.project(
                    clip_from_world,
                    camera.physical_target_size().unwrap_or(UVec2::ONE),
                )
            } else {
                default()
            },
            view_direction: transform.forward().as_vec3().extend(0.),
            traffic: Vec4::new(count as f32, lamps, rain, weather.fog),
            climate: Vec4::new(
                day * (1. - weather.cloud),
                weather.cloud,
                weather.wetness,
                flash(sim.current.source_tick, rain),
            ),
            focus: center.extend(span),
            lens: vec4(uv.x, uv.y, blur.x, blur.y),
            sun_glare: u32::from(looks.sun_glare),
            lens_flare: u32::from(looks.lens_flare),
            light_streaks: u32::from(looks.light_streaks),
            occlusion: u32::from(looks.occlusion),
            water_reflections: u32::from(looks.water_reflections),
            ground_mist: u32::from(looks.ground_mist),
            particles: u32::from(looks.particles),
            heat_haze: u32::from(looks.heat_haze),
            lightning: u32::from(looks.lightning),
            tilt_shift: u32::from(tilt_shift),
            depth_of_field: u32::from(depth_of_field),
            motion_blur: u32::from(blur != Vec2::ZERO),
            sharpen: u32::from(looks.sharpen),
            film_grain: u32::from(looks.film_grain),
            wet_reflections: u32::from(wet_reflections),
            tone: Vec4::new(day, low * day, forward, 0.),
        });
    }
}

fn update_paint(
    graphics: Option<Res<Graphics>>,
    mut materials: ResMut<Assets<reverserally_core::car_lighting::Material>>,
) {
    let reflective = graphics.is_some_and(|g| g.looks.car_reflections);
    let stale: Vec<_> = materials
        .iter()
        .filter(|(_, car)| car.extension.reflective != reflective)
        .map(|(id, _)| id)
        .collect();
    for id in stale {
        materials.get_mut(id).unwrap().extension.reflective = reflective;
    }
}

#[derive(Resource)]
struct Pipelines {
    sampler: Sampler,
    gather: [BindGroupLayoutDescriptor; 2],
    composite: [BindGroupLayoutDescriptor; 2],
}

fn init(mut commands: Commands, device: Res<RenderDevice>) {
    let color = || texture_2d(TextureSampleType::Float { filterable: true });
    let filter = || sampler(SamplerBindingType::Filtering);
    let settings = || uniform_buffer::<AtmosphereUniform>(true);
    let gather = |depth| {
        BindGroupLayoutDescriptor::new(
            "atmosphere_gather",
            &BindGroupLayoutEntries::sequential(
                ShaderStages::FRAGMENT,
                (
                    color(),
                    filter(),
                    settings(),
                    depth,
                    texture_2d_array(TextureSampleType::Depth),
                ),
            ),
        )
    };
    let composite = |depth| {
        BindGroupLayoutDescriptor::new(
            "atmosphere_composite",
            &BindGroupLayoutEntries::sequential(
                ShaderStages::FRAGMENT,
                (
                    color(),
                    filter(),
                    settings(),
                    color(),
                    depth,
                    color(),
                    color(),
                    color(),
                    color(),
                ),
            ),
        )
    };
    commands.insert_resource(Pipelines {
        sampler: device.create_sampler(&SamplerDescriptor {
            mag_filter: FilterMode::Linear,
            min_filter: FilterMode::Linear,
            ..default()
        }),
        gather: [
            gather(texture_depth_2d()),
            gather(texture_depth_2d_multisampled()),
        ],
        composite: [
            composite(texture_depth_2d()),
            composite(texture_depth_2d_multisampled()),
        ],
    });
}

#[derive(Component)]
struct Passes {
    gather: CachedRenderPipelineId,
    flare_source: CachedRenderPipelineId,
    blur: CachedRenderPipelineId,
    streaks: CachedRenderPipelineId,
    surface: CachedRenderPipelineId,
    aperture: CachedRenderPipelineId,
    road: CachedRenderPipelineId,
    composite: CachedRenderPipelineId,
    scatter: Option<(TextureView, TextureView)>,
    flare_blur: Option<TextureView>,
    surface_map: Option<TextureView>,
    defocus: Option<TextureView>,
    road_map: Option<TextureView>,
}

#[derive(Default)]
struct PipelineIds {
    gather: [Option<CachedRenderPipelineId>; 2],
    flare_source: [Option<CachedRenderPipelineId>; 2],
    blur: [Option<CachedRenderPipelineId>; 2],
    streaks: [Option<CachedRenderPipelineId>; 2],
    surface: [Option<CachedRenderPipelineId>; 2],
    aperture: [Option<CachedRenderPipelineId>; 2],
    road: [Option<CachedRenderPipelineId>; 2],
    composite: std::collections::HashMap<(TextureFormat, bool), CachedRenderPipelineId>,
}

fn prepare(
    mut commands: Commands,
    views: Query<(Entity, &ViewTarget, &Msaa, &AtmosphereUniform)>,
    layouts: Res<Pipelines>,
    fullscreen: Res<FullscreenShader>,
    cache: Res<PipelineCache>,
    targets: (Res<RenderDevice>, ResMut<TextureCache>),
    mut ids: Local<PipelineIds>,
) {
    let (device, mut textures) = targets;
    for (entity, target, msaa, settings) in &views {
        let multi = msaa.samples() > 1;
        let pipeline = |layout: &BindGroupLayoutDescriptor, format, name: &'static str| {
            cache.queue_render_pipeline(RenderPipelineDescriptor {
                label: Some(name.into()),
                layout: vec![layout.clone()],
                vertex: fullscreen.to_vertex_state(),
                fragment: Some(FragmentState {
                    shader: SHADER,
                    entry_point: Some(name.into()),
                    shader_defs: {
                        let mut defs = Vec::new();
                        if name != "gather_light" {
                            defs.push("COMPOSITE".into());
                        }
                        if multi {
                            defs.push("MULTISAMPLED".into());
                        }
                        defs
                    },
                    targets: vec![Some(ColorTargetState {
                        format,
                        blend: None,
                        write_mask: ColorWrites::ALL,
                    })],
                }),
                ..default()
            })
        };
        let size = target.main_texture().size();
        let mut texture = |label: &'static str, divisor: u32, format| {
            textures
                .get(
                    &device,
                    TextureDescriptor {
                        label: Some(label),
                        size: Extent3d {
                            width: size.width.div_ceil(divisor),
                            height: size.height.div_ceil(divisor),
                            depth_or_array_layers: 1,
                        },
                        mip_level_count: 1,
                        sample_count: 1,
                        dimension: TextureDimension::D2,
                        format,
                        usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING,
                        view_formats: &[],
                    },
                )
                .default_view
        };
        let m = usize::from(multi);
        let post = |name, format| pipeline(&layouts.composite[m], format, name);
        commands.entity(entity).insert(Passes {
            gather: *ids.gather[m].get_or_insert_with(|| {
                pipeline(&layouts.gather[m], SCATTER_FORMAT, "gather_light")
            }),
            composite: *ids
                .composite
                .entry((target.main_texture_format(), multi))
                .or_insert_with(|| post("composite", target.main_texture_format())),
            blur: *ids.blur[m].get_or_insert_with(|| post("blur", SCATTER_FORMAT)),
            flare_source: *ids.flare_source[m]
                .get_or_insert_with(|| post("flare_source", SCATTER_FORMAT)),
            streaks: *ids.streaks[m].get_or_insert_with(|| post("streaks", SCATTER_FORMAT)),
            surface: *ids.surface[m].get_or_insert_with(|| post("surface_effects", SURFACE_FORMAT)),
            aperture: *ids.aperture[m].get_or_insert_with(|| post("aperture", SURFACE_FORMAT)),
            road: *ids.road[m].get_or_insert_with(|| post("wet_road", SURFACE_FORMAT)),
            scatter: (settings.light != Vec4::ZERO || settings.light_streaks != 0).then(|| {
                (
                    texture("atmosphere_scatter", 4, SCATTER_FORMAT),
                    texture("atmosphere_filtered", 4, SCATTER_FORMAT),
                )
            }),
            flare_blur: (settings.light.w > 0. && settings.light_streaks != 0)
                .then(|| texture("atmosphere_flare_blur", 4, SCATTER_FORMAT)),
            surface_map: (settings.occlusion != 0 || settings.ground_mist != 0)
                .then(|| texture("atmosphere_surface", 2, SURFACE_FORMAT)),
            defocus: (settings.tilt_shift != 0 || settings.depth_of_field != 0)
                .then(|| texture("atmosphere_defocus", 2, SURFACE_FORMAT)),
            road_map: (settings.wet_reflections != 0)
                .then(|| texture("atmosphere_road", 2, SURFACE_FORMAT)),
        });
    }
}

type AtmosphereView<'a> = (
    &'a ViewTarget,
    &'a ViewDepthTexture,
    &'a ViewShadowBindings,
    &'a Msaa,
    &'a AtmosphereUniform,
    &'a DynamicUniformIndex<AtmosphereUniform>,
    &'a Passes,
);

fn draw(
    view: ViewQuery<AtmosphereView>,
    layouts: Res<Pipelines>,
    cache: Res<PipelineCache>,
    uniforms: Res<ComponentUniforms<AtmosphereUniform>>,
    mut ctx: RenderContext,
) {
    let (target, depth, shadows, msaa, settings, index, passes) = view.into_inner();
    if settings.active == 0
        || !depth
            .texture
            .usage()
            .contains(TextureUsages::TEXTURE_BINDING)
    {
        return;
    }
    let (
        Some(gather),
        Some(flare_source),
        Some(blur),
        Some(streaks),
        Some(surface),
        Some(aperture),
        Some(road),
        Some(composite),
        Some(binding),
    ) = (
        cache.get_render_pipeline(passes.gather),
        cache.get_render_pipeline(passes.flare_source),
        cache.get_render_pipeline(passes.blur),
        cache.get_render_pipeline(passes.streaks),
        cache.get_render_pipeline(passes.surface),
        cache.get_render_pipeline(passes.aperture),
        cache.get_render_pipeline(passes.road),
        cache.get_render_pipeline(passes.composite),
        uniforms.uniforms().binding(),
    )
    else {
        return;
    };
    // Warm every pipeline for live toggles. Flip the view only once.
    let output = target.post_process_write();
    let device = ctx.render_device().clone();
    let group = |texture: &TextureView,
                 surface: &TextureView,
                 defocus: &TextureView,
                 streak: &TextureView,
                 road: &TextureView| {
        device.create_bind_group(
            "atmosphere_composite",
            &cache.get_bind_group_layout(&layouts.composite[usize::from(msaa.samples() > 1)]),
            &BindGroupEntries::sequential((
                output.source,
                &layouts.sampler,
                binding.clone(),
                texture,
                depth.view(),
                surface,
                defocus,
                streak,
                road,
            )),
        )
    };
    let mut run = |label: &'static str,
                   pipeline: &RenderPipeline,
                   group: BindGroup,
                   destination: &TextureView| {
        let mut pass = ctx
            .command_encoder()
            .begin_render_pass(&RenderPassDescriptor {
                label: Some(label),
                color_attachments: &[Some(RenderPassColorAttachment {
                    view: destination,
                    depth_slice: None,
                    resolve_target: None,
                    ops: Operations::default(),
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, &group, &[index.index()]);
        pass.draw(0..3, 0..1);
    };
    // Unused slots reference the source, never the active render attachment.
    let src = output.source;
    let auxiliary = |input: &TextureView| group(input, src, src, src, src);
    let mut flare = src;
    let filtered = if let Some((scatter, filtered)) = &passes.scatter {
        let gather_group = device.create_bind_group(
            "atmosphere_gather",
            &cache.get_bind_group_layout(&layouts.gather[usize::from(msaa.samples() > 1)]),
            &BindGroupEntries::sequential((
                output.source,
                &layouts.sampler,
                binding.clone(),
                depth.view(),
                &shadows.directional_light_depth_texture_view,
            )),
        );
        run("atmosphere_gather", gather, gather_group, scatter);
        run("atmosphere_blur", blur, auxiliary(scatter), filtered);
        if settings.light_streaks != 0 {
            // Bloom needs the original highlights. Only in that case, gather
            // again without the cars before the blur can spread their colour.
            let input = if let Some(masked) = &passes.flare_blur {
                run(
                    "atmosphere_flare_source",
                    flare_source,
                    auxiliary(src),
                    scatter,
                );
                run("atmosphere_flare_blur", blur, auxiliary(scatter), masked);
                masked
            } else {
                filtered
            };
            run("atmosphere_streaks", streaks, auxiliary(input), scatter);
            flare = scatter;
        }
        filtered
    } else {
        output.source
    };
    if let Some(map) = &passes.surface_map {
        run("atmosphere_surface", surface, auxiliary(src), map);
    }
    if let Some(map) = &passes.defocus {
        run("atmosphere_aperture", aperture, auxiliary(src), map);
    }
    if let Some(map) = &passes.road_map {
        run("atmosphere_road", road, auxiliary(src), map);
    }
    run(
        "atmosphere_composite",
        composite,
        group(
            filtered,
            passes.surface_map.as_ref().unwrap_or(src),
            passes.defocus.as_ref().unwrap_or(src),
            flare,
            passes.road_map.as_ref().unwrap_or(src),
        ),
        output.destination,
    );
}
