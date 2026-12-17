//! Scene geometry, materials, lights, camera and HUD setup.
use super::*;

pub type TextureAssets<'w> = (
    ResMut<'w, Assets<Image>>,
    ResMut<'w, Assets<reverserally_core::ground_material::GroundMaterial>>,
    ResMut<'w, Assets<reverserally_core::cloud_material::CloudMaterial>>,
    Res<'w, reverserally_core::particle_render::CloudTextures>,
    ResMut<'w, Assets<reverserally_core::cloud_material::sprites::SpriteMaterial>>,
    ResMut<'w, Assets<bevy::render::storage::ShaderBuffer>>,
);

pub type SceneState<'w> = (
    ResMut<'w, reverserally_core::track::View>,
    NonSend<'w, Simulation>,
    Res<'w, ViewState>,
    Res<'w, reverserally_core::render_shared::CheckpointVisualEnabled>,
    Res<'w, crate::finish_visual::Enabled>,
    Res<'w, crate::grid_visual::Enabled>,
);

pub fn setup(
    mut commands: Commands,
    geometry: (ResMut<Assets<Mesh>>, ResMut<Assets<StandardMaterial>>),
    textures: TextureAssets<'_>,
    visual: Res<reverserally_core::car::Visual>,
    camera_settings: (Res<Rig>, Res<Graphics>),
    scene: SceneState<'_>,
    windows: Query<&Window>,
) {
    let (mut meshes, mut materials) = geometry;
    let (mut images, mut grounds, mut clouds, cloud_textures, mut sprite_materials, mut buffers) =
        textures;
    let (rig, graphics) = camera_settings;
    let (mut track, sim, view, checkpoint_feedback, finish_line, starting_grid) = scene;
    // Loads prepare the ground on their worker; other callers build it here.
    let prepared = track
        .asset
        .as_mut()
        .and_then(|asset| asset.race_surface.take());
    if sim.bridge.world().is_ok_and(|w| w.gr2_ai.is_some()) || sim.playback.is_some() {
        super::gr2_debug::spawn(&mut commands, &mut materials);
    }
    if checkpoint_feedback.0 && sim.race.is_some() {
        crate::checkpoint_visual::spawn(&mut commands, &mut materials, sim.current.count);
    }
    if finish_line.0 {
        crate::finish_visual::spawn(&mut commands, &mut materials, &sim);
    }
    if sim.log.launch.metadata.launch_options.blue_flags {
        super::blue_flags::spawn(
            &mut commands,
            &mut meshes,
            &mut materials,
            sim.current.count,
        );
    }
    reverserally_core::particle_render::fireworks::spawn(
        &mut commands,
        &mut meshes,
        &mut materials,
    );
    if sim.bridge.particles.is_some() {
        reverserally_core::particle_render::spawn(
            &mut commands,
            &mut meshes,
            &mut sprite_materials,
            &mut buffers,
            &cloud_textures,
        );
        reverserally_core::particle_render::spawn_debris(
            &mut commands,
            &mut meshes,
            &mut materials,
        );
        reverserally_core::particle_render::spawn_impacts(
            &mut commands,
            &mut meshes,
            &mut materials,
        );
        reverserally_core::tyre_trails::spawn(
            &mut commands,
            &mut meshes,
            &mut clouds,
            &mut images,
            sim.current.count,
        );
        reverserally_core::water_effects::spawn(
            &mut commands,
            &mut meshes,
            &mut clouds,
            &mut images,
            sim.current.count,
        );
    }
    let ground = materials.add(Color::srgb(0.095, 0.12, 0.14));
    let grid = materials.add(StandardMaterial {
        base_color: Color::srgb(0.17, 0.22, 0.25),
        unlit: true,
        ..default()
    });
    let stripe = materials.add(StandardMaterial {
        base_color: Color::srgb(0.36, 0.65, 0.66),
        unlit: true,
        ..default()
    });
    if let Some(asset) = &track.asset {
        if asset.collision_scenery_visible
            && let Some(scene) = &sim.bridge.scene
        {
            reverserally_core::collision_scene::render::spawn(
                &mut commands,
                &mut meshes,
                &mut materials,
                scene,
                asset,
            );
        }
        reverserally_core::track::spawn(
            &mut commands,
            reverserally_core::track::TrackAssets {
                meshes: &mut meshes,
                materials: &mut materials,
                images: &mut images,
                grounds: &mut grounds,
            },
            asset,
            &graphics,
            reverserally_core::track::GroundSource {
                terrain: sim.bridge.terrain.as_ref(),
                pristine: track.pristine.as_deref(),
                prepared,
            },
        );
        if graphics.car_shadow_mode == reverserally_core::graphics::ShadowMode::Simple {
            reverserally_core::simple_shadows::spawn(
                &mut commands,
                &mut meshes,
                &mut materials,
                asset,
                &visual,
            );
        }
        if starting_grid.0 {
            crate::grid_visual::spawn(&mut commands, &mut meshes, &mut materials, asset);
        }
    } else {
        let height = 6.4;
        commands.spawn((
            Mesh3d(meshes.add(Plane3d::default().mesh().size(5000.0, 5000.0))),
            MeshMaterial3d(ground),
            Transform::from_xyz(0., height, 0.),
        ));
        // World-aligned 10-unit markings make lateral motion and speed easy to see.
        let line_x = meshes.add(Cuboid::new(1600.0, 0.012, 0.035));
        let line_z = meshes.add(Cuboid::new(0.035, 0.012, 1600.0));
        for n in -80..=80 {
            commands.spawn((
                Mesh3d(line_x.clone()),
                MeshMaterial3d(grid.clone()),
                Transform::from_xyz(0.0, height + 0.01, n as f32 * 10.0),
            ));
            commands.spawn((
                Mesh3d(line_z.clone()),
                MeshMaterial3d(grid.clone()),
                Transform::from_xyz(n as f32 * 10.0, height + 0.01, 0.0),
            ));
        }
        for n in -4..=4 {
            commands.spawn((
                Mesh3d(meshes.add(Cuboid::new(0.3, 0.02, 1.4))),
                MeshMaterial3d(stripe.clone()),
                Transform::from_xyz(-4.0, height + 0.025, n as f32 * 1.8),
            ));
        }
    }
    commands.insert_resource(track.asset.as_ref().map_or_else(
        || super::weather::Precipitation::flat(f32::from(sim.log.launch.track.world_size)),
        super::weather::Precipitation::for_track,
    ));
    commands.insert_resource(reverserally_core::rain_lights::Samples::default());
    for (player, asset) in visual.0.iter().enumerate() {
        let entity = reverserally_core::car::spawn_with_material(
            &mut commands,
            &mut meshes,
            &mut materials,
            &mut images,
            asset,
            reverserally_core::car::CarLook {
                shading: graphics.car_shading,
                real_spheres: graphics.real_spheres,
                gr2: sim.log.launch.track.is_gr2(),
            },
            std::convert::identity,
        );
        commands
            .entity(entity)
            .insert((Car(player), pose(&sim.current.cars[player])));
        reverserally_core::car_lighting::attach(&mut commands, entity);
        let positions = asset.headlight_positions();
        reverserally_core::headlights::spawn(&mut commands, entity, positions, graphics.headlights);
        reverserally_core::rain_lights::spawn(
            &mut commands,
            entity,
            player,
            asset.rain_light_position(),
        );
    }
    let lighting = sim.light();
    commands.spawn((
        RaceSun,
        DirectionalLight {
            color: Color::srgb(lighting.color[0], lighting.color[1], lighting.color[2]),
            illuminance: lighting.illuminance,
            shadow_maps_enabled: graphics.shadow_maps(),
            shadow_normal_bias: graphics.shadow_normal_bias,
            shadow_depth_bias: graphics.shadow_depth_bias,
            ..default()
        },
        light_transform(lighting.direction),
        // Tyres and heads cast their shadows through unseen spheres.
        bevy::camera::visibility::RenderLayers::from_layers(&[
            0,
            reverserally_core::car::SHADOW_LAYER,
        ]),
    ));
    let scaled_target = windows.iter().next().and_then(|window| {
        ScaledScene::spawn(
            &mut commands,
            &mut images,
            window,
            graphics.scene_resolution,
        )
    });
    let camera_output_mode = scene_output_mode(scaled_target.is_some());
    let race_camera = commands
        .spawn((
            Camera3d::default(),
            Tonemapping::AcesFitted,
            FollowCamera,
            // Depth slices follow the car lights; see reverserally_core::light_clusters.
            bevy::light::cluster::ClusterConfig::default(),
            super::cloud_shadows::CloudShadows::default(),
            Camera {
                output_mode: camera_output_mode,
                ..default()
            },
            Msaa::from_samples(graphics.msaa_samples),
            graphics.fxaa(),
            ShadowFilteringMethod::Gaussian,
            Projection::Orthographic(OrthographicProjection {
                scaling_mode: ScalingMode::FixedVertical {
                    viewport_height: rig.settings.span,
                },
                ..OrthographicProjection::default_3d()
            }),
            Transform::from_xyz(0.0, 55.0, 36.0).looking_at(Vec3::ZERO, Vec3::Y),
        ))
        .id();
    // Opaque bins are not depth sorted. Desktop GPUs benefit from a depth-only
    // prepass; on mobile GPUs, re-submitting hundreds of thousands of scenery
    // triangles in a second pass costs more than the overdraw it avoids.
    #[cfg(not(target_os = "android"))]
    commands
        .entity(race_camera)
        .insert(bevy::core_pipeline::prepass::DepthPrepass);
    let overlay_clear = overlay_clear_color(scaled_target.is_some());
    if let Some((scaled, target)) = scaled_target {
        commands.entity(race_camera).insert((target, scaled));
    }

    // Share the scene's resolved texture, then draw UI and write the output once.
    // The overlay keeps its full-window viewport without a 2D scene/MSAA pass.
    commands.spawn((
        Camera2d,
        IsDefaultUiCamera,
        SceneOverlay,
        CameraRenderGraph::new(OverlayPass),
        Msaa::from_samples(graphics.msaa_samples),
        Camera {
            order: 1,
            clear_color: overlay_clear,
            output_mode: bevy::camera::CameraOutputMode::Write {
                blend_state: Some(bevy::render::render_resource::BlendState::REPLACE),
                clear_color: ClearColorConfig::Default,
            },
            ..default()
        },
    ));
    reverserally_race_ui::hud::spawn(&mut commands, &mut images, &sim);
    reverserally_race_ui::hud::floating::spawn(&mut commands, &sim);
    reverserally_race_ui::fps::spawn(&mut commands, &mut images);
    let notices = commands
        .spawn((
            reverserally_core::ui_theme::NoticeStack,
            GlobalZIndex(60),
            Node {
                position_type: PositionType::Absolute,
                left: px(12),
                right: px(12),
                top: px(12),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                row_gap: px(8),
                ..default()
            },
        ))
        .id();
    reverserally_race_ui::skill_estimate::spawn(&mut commands, notices);
    let handling = sim.log.launch.metadata.physics.to_string();
    commands
        .spawn((
            Hud,
            DebugPanel,
            GlobalZIndex(16),
            Node {
                position_type: PositionType::Absolute,
                left: px(28),
                top: px(24),
                padding: UiRect::all(px(18)),
                flex_direction: FlexDirection::Column,
                row_gap: px(9),
                ..default()
            },
            BackgroundColor(Color::srgba(0.025, 0.035, 0.045, 0.92)),
        ))
        .with_children(|ui| {
            ui.spawn((
                Text::new("D E B U G  H U D"),
                TextFont {
                    font_size: FontSize::Px(23.0),
                    ..default()
                },
                DebugFont(23.0),
                TextColor(Color::srgb(1.0, 0.51, 0.22)),
            ));
            ui.spawn((
                Text::new(format!(
                    "Build {}  |  Physics {handling}",
                    reverserally_core::BUILD_VERSION
                )),
                TextFont {
                    font_size: FontSize::Px(12.0),
                    ..default()
                },
                DebugFont(12.0),
                TextColor(Color::srgb(0.56, 0.71, 0.73)),
            ));
            ui.spawn((
                Text::new(format!(
                    "{}  /  {}",
                    if sim.current.count > 6 {
                        format!("{} cars", sim.current.count)
                    } else {
                        visual
                            .0
                            .iter()
                            .enumerate()
                            .map(|(i, a)| format!("P{} {}", i + 1, a.name))
                            .collect::<Vec<_>>()
                            .join(" / ")
                    },
                    track
                        .asset
                        .as_ref()
                        .map_or("FLAT TARMAC", |a| a.name.as_str()),
                )),
                TextFont {
                    font_size: FontSize::Px(12.0),
                    ..default()
                },
                DebugFont(12.0),
                TextColor(Color::srgb(0.56, 0.71, 0.73)),
            ));
            ui.spawn((
                Readout,
                DebugFont(if sim.current.count > 6 { 14. } else { 18. }),
                Text::new("Warming up…"),
                TextLayout::no_wrap(),
                TextFont {
                    font_size: FontSize::Px(if sim.current.count > 6 { 14. } else { 18. }),
                    ..default()
                },
                TextColor(Color::srgb(0.89, 0.94, 0.96)),
            ));
        });
    let save_label = if sim.race.is_some() {
        "Race timing"
    } else {
        "F5 Save checkpoint"
    };
    let label = format!(
        "{} | {save_label} | Consumables enabled by settings | Slow down at pits for service",
        sim.log.launch.metadata.car_name
    );
    let track_label = track
        .asset
        .as_ref()
        .map_or(String::new(), |a| format!("\n{}", a.label()));
    let collisions = "collisions enabled";
    let escape = "Pause menu";
    let rewind_hint = if sim.rewind_range().is_some() {
        "Rewind available    "
    } else {
        ""
    };
    let debug_hint = if view.debug_controls {
        "Hold F12: edit car    "
    } else {
        ""
    };
    commands.spawn((Hud, DrivingHints, Text::new(format!("Driving / recovery: profile keys    {debug_hint}{rewind_hint}{escape}\nWHEEL Zoom   Options → Keybinds: camera, HUD, replay and other shortcuts\n{label} / 100 Hz / {collisions}{track_label}")),
        TextFont { font_size: FontSize::Px(15.0), ..default() }, TextColor(Color::srgb(0.70,0.79,0.81)),
        BackgroundColor(Color::srgba(0.025, 0.035, 0.045, 0.92)),
        Node { position_type: PositionType::Absolute, left: px(28), right: px(28), bottom: px(100), padding: UiRect::all(px(12)), ..default() }));
    commands.entity(notices).with_children(|ui| {
        // A notice like every other in-race prompt, titled in yellow while a
        // camera is being adjusted.
        ui.spawn((
            reverserally_core::custom_camera::Hint,
            Visibility::Hidden,
            BackgroundColor(reverserally_core::ui_theme::GLASS),
            Node {
                display: Display::None,
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Stretch,
                ..default()
            },
        ))
        .with_children(|hint| {
            hint.spawn((
                reverserally_core::custom_camera::HintTitle,
                Text::default(),
                TextFont {
                    font_size: FontSize::Px(reverserally_core::ui_theme::FONT_TITLE),
                    ..default()
                },
                TextColor(reverserally_core::ui_theme::rgb(
                    reverserally_core::ui_theme::YELLOW,
                )),
                reverserally_core::ui_theme::SHADOW,
                TextLayout::no_wrap(),
                Node {
                    display: Display::None,
                    align_self: AlignSelf::Center,
                    margin: UiRect::new(px(20), px(20), px(8), px(0)),
                    ..default()
                },
            ));
            hint.spawn((
                reverserally_core::custom_camera::HintBody,
                Text::default(),
                TextLayout::justify(Justify::Center),
                TextFont {
                    font_size: FontSize::Px(reverserally_core::ui_theme::FONT_LARGE),
                    ..default()
                },
                TextColor(reverserally_core::ui_theme::rgb(
                    reverserally_core::ui_theme::TEXT,
                )),
                reverserally_core::ui_theme::SHADOW,
                Node {
                    padding: UiRect::axes(px(14), px(6)),
                    ..default()
                },
            ))
            .with_child((
                reverserally_core::custom_camera::PoseReadout,
                TextSpan::default(),
                TextFont {
                    font_size: FontSize::Px(reverserally_core::ui_theme::FONT_LARGE),
                    ..default()
                },
                TextColor(reverserally_core::ui_theme::rgb(
                    reverserally_core::ui_theme::MUTED,
                )),
            ));
        });
    });
}

/// The 3D scene's size for a window and a 3D resolution, or None to draw at
/// the window's own size. `lines` caps the shorter edge; 0 is native. Sizes
/// stay even and keep the window's aspect, so HUD and touch coordinates match.
pub fn scaled_target_size(width: u32, height: u32, lines: u32) -> Option<(u32, u32)> {
    let short = width.min(height);
    if lines == 0 || short <= lines {
        return None;
    }
    let scale = |v: u32| -> u32 {
        (((u64::from(v) * u64::from(lines)) / u64::from(short)) as u32 & !1).max(2)
    };
    Some((scale(width), scale(height)))
}

/// The image target's scale factor: it keeps the window's logical size, so
/// cameras, HUD anchors and particle sizes read the same logical pixels.
fn scaled_scale_factor(window_height: u32, window_scale: f32, target_height: u32) -> f32 {
    window_scale * (target_height as f32 / window_height as f32)
}

/// A scaled scene writes its own image, which the UI pass stretches over the
/// window; a native scene shares the window texture with the UI pass.
fn scene_output_mode(scaled: bool) -> bevy::camera::CameraOutputMode {
    if scaled {
        bevy::camera::CameraOutputMode::default()
    } else {
        bevy::camera::CameraOutputMode::Skip
    }
}

/// Over a scaled scene, the UI pass clears the window before drawing the
/// stretched image; over a native scene it keeps what the scene drew.
fn overlay_clear_color(scaled: bool) -> ClearColorConfig {
    if scaled {
        ClearColorConfig::Default
    } else {
        ClearColorConfig::None
    }
}

/// The UI camera that draws HUD, menus and the scaled scene over the window.
#[derive(Component)]
pub struct SceneOverlay;

/// The race camera's reduced-resolution target and the UI image showing it.
#[derive(Component)]
pub struct ScaledScene {
    handle: Handle<Image>,
    backdrop: Entity,
    window_size: [u32; 2],
    window_scale: f32,
    lines: u32,
}

impl ScaledScene {
    /// Create the target and its full-window UI image, or None when the
    /// window is already within `lines`.
    fn spawn(
        commands: &mut Commands,
        images: &mut Assets<Image>,
        window: &Window,
        lines: u32,
    ) -> Option<(Self, bevy::camera::RenderTarget)> {
        let (w, h) = (window.physical_width(), window.physical_height());
        let (tw, th) = scaled_target_size(w, h, lines)?;
        let mut image = Image::new_target_texture(
            tw,
            th,
            bevy::render::render_resource::TextureFormat::Rgba8UnormSrgb,
            None,
        );
        image.sampler = bevy::image::ImageSampler::linear();
        let handle = images.add(image);
        let backdrop = commands
            .spawn((
                GlobalZIndex(-1000),
                Node {
                    position_type: PositionType::Absolute,
                    left: px(0),
                    top: px(0),
                    width: percent(100),
                    height: percent(100),
                    ..default()
                },
                ImageNode::new(handle.clone()),
            ))
            .id();
        let target = bevy::camera::RenderTarget::Image(bevy::camera::ImageRenderTarget {
            handle: handle.clone(),
            scale_factor: scaled_scale_factor(h, window.scale_factor(), th),
        });
        Some((
            Self {
                handle,
                backdrop,
                window_size: [w, h],
                window_scale: window.scale_factor(),
                lines,
            },
            target,
        ))
    }
}

type RaceTarget = (
    Entity,
    &'static mut Camera,
    &'static mut bevy::camera::RenderTarget,
    Option<&'static mut ScaledScene>,
);

/// Follow window resizes and the 3D resolution setting, switching the race
/// camera between the window and a reduced image without a new scene.
pub fn sync_scene_target(
    mut commands: Commands,
    graphics: Option<Res<Graphics>>,
    windows: Query<&Window>,
    mut images: ResMut<Assets<Image>>,
    mut cameras: Query<RaceTarget, (With<FollowCamera>, Without<SceneOverlay>)>,
    mut overlays: Query<&mut Camera, With<SceneOverlay>>,
) {
    let (Some(graphics), Some(window)) = (graphics, windows.iter().next()) else {
        return;
    };
    let (w, h) = (window.physical_width(), window.physical_height());
    let sf = window.scale_factor();
    if w == 0 || h == 0 {
        return;
    }
    let lines = graphics.scene_resolution;
    let wanted = scaled_target_size(w, h, lines);
    for (entity, mut camera, mut target, state) in &mut cameras {
        let scaled = match (state, wanted) {
            (Some(state), _)
                if state.window_size == [w, h]
                    && state.window_scale == sf
                    && state.lines == lines =>
            {
                continue;
            }
            (Some(mut state), Some((tw, th))) => {
                if let Some(mut image) = images.get_mut(&state.handle) {
                    image.resize(bevy::render::render_resource::Extent3d {
                        width: tw,
                        height: th,
                        depth_or_array_layers: 1,
                    });
                }
                if let bevy::camera::RenderTarget::Image(ref mut image_target) = *target {
                    image_target.scale_factor = scaled_scale_factor(h, sf, th);
                }
                state.window_size = [w, h];
                state.window_scale = sf;
                state.lines = lines;
                continue;
            }
            (Some(state), None) => {
                commands.entity(state.backdrop).despawn();
                commands.entity(entity).remove::<ScaledScene>();
                images.remove(&state.handle);
                *target = bevy::camera::RenderTarget::default();
                false
            }
            (None, Some(_)) => {
                let Some((state, image_target)) =
                    ScaledScene::spawn(&mut commands, &mut images, window, lines)
                else {
                    continue;
                };
                *target = image_target;
                commands.entity(entity).insert(state);
                true
            }
            (None, None) => continue,
        };
        camera.output_mode = scene_output_mode(scaled);
        for mut overlay in &mut overlays {
            overlay.clear_color = overlay_clear_color(scaled);
        }
    }
}

#[cfg(test)]
mod scene_target_tests {
    use super::{scaled_scale_factor, scaled_target_size};
    use bevy::prelude::*;

    /// Render the same view to the window and to each scaled target: a
    /// projected point lands within one scene pixel of the native position.
    /// Only the even rounding of the target's width moves it.
    #[test]
    fn scaled_targets_keep_world_to_viewport_coordinates() {
        use bevy::{
            camera::{ImageRenderTarget, RenderTarget, ScalingMode},
            window::{PrimaryWindow, WindowResolution},
        };
        for (w, h, sf) in [(2340, 1080, 2.6), (1080, 2340, 2.6), (3840, 2160, 1.5)] {
            let mut app = App::new();
            app.add_plugins((
                MinimalPlugins,
                WindowPlugin {
                    primary_window: None,
                    exit_condition: bevy::window::ExitCondition::DontExit,
                    ..default()
                },
                AssetPlugin::default(),
                bevy::image::ImagePlugin::default(),
            ))
            .init_resource::<bevy::render::texture::ManualTextureViews>()
            .add_systems(PostUpdate, bevy::render::camera::camera_system);
            app.world_mut().spawn((
                PrimaryWindow,
                Window {
                    resolution: WindowResolution::new(w, h).with_scale_factor_override(sf),
                    ..default()
                },
            ));
            let transform = Transform::from_xyz(0.0, 55.0, 36.0).looking_at(Vec3::ZERO, Vec3::Y);
            let projection = Projection::Orthographic(OrthographicProjection {
                scaling_mode: ScalingMode::FixedVertical {
                    viewport_height: 60.0,
                },
                ..OrthographicProjection::default_3d()
            });
            let spawn = |app: &mut App, target: RenderTarget| {
                app.world_mut()
                    .spawn((
                        Camera3d::default(),
                        target,
                        projection.clone(),
                        transform,
                        GlobalTransform::from(transform),
                    ))
                    .id()
            };
            let native = spawn(&mut app, RenderTarget::default());
            let scaled: Vec<_> = reverserally_engine::settings::SCENE_RESOLUTIONS
                .into_iter()
                .filter_map(|lines| scaled_target_size(w, h, lines))
                .map(|(tw, th)| {
                    let handle = app.world_mut().resource_mut::<Assets<Image>>().add(
                        Image::new_target_texture(
                            tw,
                            th,
                            bevy::render::render_resource::TextureFormat::Rgba8UnormSrgb,
                            None,
                        ),
                    );
                    let camera = spawn(
                        &mut app,
                        RenderTarget::Image(ImageRenderTarget {
                            handle,
                            scale_factor: scaled_scale_factor(h, sf, th),
                        }),
                    );
                    (camera, th)
                })
                .collect();
            assert!(!scaled.is_empty());
            app.update();
            let world = app.world();
            let project = |camera: Entity, point: Vec3| {
                world
                    .get::<Camera>(camera)
                    .unwrap()
                    .world_to_viewport(&GlobalTransform::from(transform), point)
                    .unwrap()
            };
            let expected = world
                .get::<Camera>(native)
                .unwrap()
                .logical_viewport_size()
                .unwrap();
            assert!((expected - Vec2::new(w as f32, h as f32) / sf).length() < 0.01);
            for (camera, th) in scaled {
                let size = world
                    .get::<Camera>(camera)
                    .unwrap()
                    .logical_viewport_size()
                    .unwrap();
                // Height is exact; width loses under two target pixels to
                // the even rounding.
                let target_pixel = h as f32 / (sf * th as f32);
                assert!((size.y - expected.y).abs() < 0.01, "{size} vs {expected}");
                assert!(
                    (size.x - expected.x).abs() < 2.0 * target_pixel,
                    "{size} vs {expected}"
                );
                for point in [
                    Vec3::ZERO,
                    Vec3::new(12.0, 0.0, -8.0),
                    Vec3::new(-20.0, 1.2, 15.0),
                ] {
                    let (a, b) = (project(native, point), project(camera, point));
                    assert!((a - b).length() < target_pixel, "{point}: {a} vs {b}");
                }
            }
        }
    }
}
