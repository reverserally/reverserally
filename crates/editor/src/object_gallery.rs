//! In-engine review of the exact scenery recipes used by the track importer.
use anyhow::{Context, Result, ensure};
use bevy::{
    camera::{Viewport, visibility::RenderLayers},
    prelude::*,
    render::view::screenshot::{Screenshot, save_to_disk},
    window::PrimaryWindow,
};
use reverserally_engine::{assets, gr2_objects};
use std::sync::{
    Arc,
    atomic::{AtomicU32, Ordering},
};
mod catalog;
mod lighting;
use catalog::{GalleryCategoryExt as _, Selection};
use reverserally_core::GalleryLighting as LightingPreset;

#[derive(Resource)]
struct Gallery {
    palette: Vec<[u8; 3]>,
    selections: [Selection; 2],
    comparing: bool,
    right_initialized: bool,
    active: usize,
    yaw: f32,
    pitch: f32,
    zoom: f32,
    bounds: bool,
    lighting: LightingPreset,
    dirty: bool,
    screenshot: Option<std::path::PathBuf>,
    frames: usize,
    capture_requested: bool,
}
#[derive(Resource, Clone, Default)]
struct CaptureReady(Arc<AtomicU32>);

fn poll_capture_pipelines(
    cache: Res<bevy::render::render_resource::PipelineCache>,
    ready: Res<CaptureReady>,
) {
    if cache.waiting_pipelines().next().is_some() {
        ready.0.store(0, Ordering::Relaxed);
    } else {
        ready.0.fetch_add(1, Ordering::Relaxed);
    }
}
#[derive(Resource)]
struct ReferenceCar(reverserally_core::car::Asset);
#[derive(Component)]
struct Specimen;
#[derive(Component)]
struct Caption(usize);
#[derive(Component)]
struct GalleryCamera(usize);
#[derive(Component)]
struct Instructions;
#[derive(Component)]
struct Divider;
#[derive(Component)]
struct Envelope;
#[derive(Component)]
struct ReferenceModel;

pub fn run(args: &reverserally_core::Args) -> Result<()> {
    reverserally_visual::graphics_plugins::GraphicsPlugins::prepare(
        args.preferences.graphics.windows_backend,
    )?;
    let left = Selection::new(
        args.gallery_category,
        args.gallery_object
            .unwrap_or_else(|| args.gallery_category.default_source()),
        args.gallery_style,
    )?;
    let right_category = args
        .gallery_compare_category
        .unwrap_or(args.gallery_category);
    let right = args
        .gallery_compare_object
        .map(|source| Selection::new(right_category, source, args.gallery_compare_style))
        .transpose()?
        .unwrap_or(left);
    if let Some(path) = &args.screenshot {
        ensure!(!path.exists(), "Screenshot already exists");
        if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
            std::fs::create_dir_all(parent)?;
        }
    }
    let root = std::env::current_exe()?
        .parent()
        .context("Executable directory")?
        .join("assets");
    let car_path = root.join("cars/RR/ReverseRally.car");
    let pack = assets::car::decode_pack(
        &std::fs::read(&car_path)
            .context("Gallery needs the bundled assets/cars/RR/ReverseRally.car")?,
    )?;
    let car_index = assets::car::select(&pack, Some("Marshal"), None)?;
    let palette_path = root.join("palettes/RR/ReverseRally.pal");
    let palette = assets::visual::Palette::load(palette_path.to_str(), &[])?;
    let car = assets::visual::car(
        &reverserally_engine::session::Driver {
            definition: pack[car_index].definition.raw.to_vec(),
            car_index,
            ..Default::default()
        },
        &palette,
        "gallery",
    )?;
    let mut app = App::new();
    app.add_plugins(
        reverserally_visual::graphics_plugins::GraphicsPlugins
            .with_windows_backend(args.preferences.graphics.windows_backend)
            .set(WindowPlugin {
                primary_window: Some(Window {
                    title: "ReverseRally".into(),
                    name: Some(reverserally_core::window_state::APP_ID.into()),
                    resolution: (args.window_size[0], args.window_size[1]).into(),
                    ..default()
                }),
                ..default()
            }),
    );
    reverserally_core::ui_font::configure(&mut app);
    if args.screenshot.is_some() {
        let ready = CaptureReady::default();
        app.insert_resource(ready.clone());
        app.sub_app_mut(bevy::render::RenderApp)
            .insert_resource(ready)
            .add_systems(
                bevy::render::Render,
                poll_capture_pipelines.in_set(bevy::render::RenderSystems::Cleanup),
            );
    }
    app.insert_resource(ReferenceCar(car.into()));
    app.insert_resource(Gallery {
        palette: palette.colors,
        selections: [left, right],
        comparing: args.gallery_compare_object.is_some(),
        right_initialized: args.gallery_compare_object.is_some(),
        active: 0,
        yaw: 0.65,
        pitch: 0.48,
        zoom: 1.,
        bounds: args.gallery_bounds,
        lighting: args.gallery_lighting,
        dirty: true,
        screenshot: args.screenshot.clone(),
        frames: 0,
        capture_requested: false,
    });
    app.insert_resource(ClearColor(Color::srgb(0.075, 0.095, 0.11)));
    app.insert_resource(GlobalAmbientLight {
        color: Color::WHITE,
        brightness: 450.,
        ..default()
    });
    app.add_plugins(reverserally_core::ground_material::GroundPlugin);
    app.add_systems(Startup, setup).add_systems(
        Update,
        (
            input,
            lighting::input,
            rebuild,
            lighting::update,
            labels,
            view,
        )
            .chain(),
    );
    app.run();
    if let Some(path) = &args.screenshot {
        ensure!(
            path.is_file(),
            "Gallery screenshot was not saved: {}",
            path.display()
        );
    }
    Ok(())
}

fn setup(
    mut commands: Commands,
    mut images: ResMut<Assets<Image>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    car: Res<ReferenceCar>,
) {
    for side in 0..2 {
        commands.spawn((
            Camera3d::default(),
            Camera {
                order: side as isize,
                output_mode: bevy::camera::CameraOutputMode::Write {
                    blend_state: Some(bevy::render::render_resource::BlendState::REPLACE),
                    clear_color: if side == 0 {
                        ClearColorConfig::Default
                    } else {
                        ClearColorConfig::None
                    },
                },
                ..default()
            },
            Msaa::Sample4,
            bevy::core_pipeline::tonemapping::Tonemapping::AcesFitted,
            Transform::default(),
            RenderLayers::layer(side),
            GalleryCamera(side),
        ));
    }
    let ui_camera = commands
        .spawn((
            Camera2d,
            Camera {
                order: 2,
                clear_color: ClearColorConfig::Custom(Color::NONE),
                output_mode: bevy::camera::CameraOutputMode::Write {
                    blend_state: Some(bevy::render::render_resource::BlendState::ALPHA_BLENDING),
                    clear_color: ClearColorConfig::None,
                },
                ..default()
            },
            // A separate intermediate texture keeps the UI's full-window output
            // from copying the last 3D viewport over the other one.
            Msaa::Off,
            RenderLayers::layer(2),
            IsDefaultUiCamera,
        ))
        .id();
    let ui_root = commands
        .spawn((
            Node {
                width: percent(100),
                height: percent(100),
                ..default()
            },
            UiTargetCamera(ui_camera),
            GlobalZIndex(100),
        ))
        .id();
    let mut grid = Vec::new();
    for i in -12..=12 {
        grid.extend([
            [i as f32, -0.04, -12.],
            [i as f32, -0.04, 12.],
            [-12., -0.04, i as f32],
            [12., -0.04, i as f32],
        ]);
    }
    commands.spawn((
        Mesh3d(meshes.add(lines(grid))),
        MeshMaterial3d(materials.add(StandardMaterial {
            base_color: Color::srgb(0.34, 0.4, 0.35),
            unlit: true,
            ..default()
        })),
        RenderLayers::from_layers(&[0, 1]),
    ));
    // Separate lights keep each object's shadow out of the other view.
    for side in 0..2 {
        commands.spawn((
            DirectionalLight {
                illuminance: 9000.,
                shadow_maps_enabled: true,
                ..default()
            },
            Transform::from_xyz(5., 12., 8.).looking_at(Vec3::ZERO, Vec3::Y),
            // The reference car's tyres and head cast through unseen spheres.
            if side == 0 {
                RenderLayers::from_layers(&[0, reverserally_core::car::SHADOW_LAYER])
            } else {
                RenderLayers::layer(side)
            },
        ));
    }
    let id = reverserally_core::car::spawn(
        &mut commands,
        &mut meshes,
        &mut materials,
        &mut images,
        &car.0,
        (reverserally_core::graphics::CarShading::Simple, true),
    );
    commands
        .entity(id)
        .insert((Transform::from_xyz(5., 0., 0.), ReferenceModel));
    for side in 0..2 {
        commands.spawn((
            Text::new(""),
            TextFont {
                font_size: 16.0.into(),
                ..default()
            },
            TextColor(Color::srgb(0.92, 0.94, 0.9)),
            Node {
                position_type: PositionType::Absolute,
                left: px(24),
                top: px(20),
                ..default()
            },
            Caption(side),
            ChildOf(ui_root),
        ));
    }
    commands.spawn((
        Text::new(""),
        TextFont {
            font_size: 16.0.into(),
            ..default()
        },
        TextColor(Color::srgb(0.85, 0.89, 0.86)),
        Node {
            position_type: PositionType::Absolute,
            left: px(24),
            right: px(24),
            bottom: px(20),
            ..default()
        },
        Instructions,
        ChildOf(ui_root),
    ));
    commands.spawn((
        Node {
            position_type: PositionType::Absolute,
            left: percent(50),
            top: px(170),
            bottom: px(120),
            width: px(1),
            ..default()
        },
        BackgroundColor(Color::srgb(0.34, 0.4, 0.42)),
        Divider,
        ChildOf(ui_root),
    ));
    lighting::controls(&mut commands, ui_root);
}

fn input(
    keys: Res<ButtonInput<KeyCode>>,
    time: Res<Time>,
    mut g: ResMut<Gallery>,
    mut exit: MessageWriter<AppExit>,
) {
    if keys.just_pressed(KeyCode::Escape) {
        exit.write(AppExit::Success);
    }
    if keys.just_pressed(KeyCode::KeyC) {
        g.comparing = !g.comparing;
        if g.comparing && !g.right_initialized {
            g.selections[1] = g.selections[0];
            g.right_initialized = true;
        }
        g.active = usize::from(g.comparing);
        g.dirty = true;
    }
    if g.comparing && keys.just_pressed(KeyCode::Tab) {
        g.active = 1 - g.active;
    }
    let active = g.active;
    if keys.just_pressed(KeyCode::PageUp) || keys.just_pressed(KeyCode::PageDown) {
        g.selections[active].change_category(keys.just_pressed(KeyCode::PageUp));
        g.dirty = true;
    }
    for (key, forward) in [(KeyCode::ArrowRight, true), (KeyCode::ArrowLeft, false)] {
        if keys.just_pressed(key) {
            g.selections[active].change_object(forward);
            g.dirty = true;
        }
    }
    for (key, forward) in [(KeyCode::ArrowUp, true), (KeyCode::ArrowDown, false)] {
        if keys.just_pressed(key) {
            g.selections[active].change_style(forward);
            g.dirty = true;
        }
    }
    if keys.just_pressed(KeyCode::KeyB) {
        g.bounds = !g.bounds;
    }
    let dt = time.delta_secs().min(0.05);
    for (key, sign) in [(KeyCode::KeyA, -1.), (KeyCode::KeyD, 1.)] {
        if keys.pressed(key) {
            g.yaw += sign * dt;
        }
    }
    for (key, sign) in [(KeyCode::KeyW, 1.), (KeyCode::KeyS, -1.)] {
        if keys.pressed(key) {
            g.pitch = (g.pitch + sign * dt).clamp(0.08, 1.5);
        }
    }
    for (key, sign) in [(KeyCode::Equal, -1.), (KeyCode::Minus, 1.)] {
        if keys.pressed(key) {
            g.zoom = (g.zoom * (sign * dt).exp()).clamp(0.2, 5.);
        }
    }
    if keys.just_pressed(KeyCode::Home) {
        g.yaw = 0.65;
        g.pitch = 0.48;
        g.zoom = 1.;
    }
}

fn rebuild(
    mut commands: Commands,
    mut g: ResMut<Gallery>,
    old: Query<Entity, With<Specimen>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut reference: Query<(&mut Transform, &mut Visibility), With<ReferenceModel>>,
) {
    if !g.dirty {
        return;
    }
    g.dirty = false;
    for entity in &old {
        commands.entity(entity).despawn();
    }
    g.zoom = 1.;
    let left = g.selections[0];
    for (mut car, mut visibility) in &mut reference {
        car.translation.x = reference_x(left);
        *visibility = if g.comparing {
            Visibility::Hidden
        } else {
            Visibility::Inherited
        };
    }
    for side in 0..if g.comparing { 2 } else { 1 } {
        spawn_specimen(
            &mut commands,
            &mut meshes,
            &mut materials,
            &g.palette,
            g.selections[side],
            side,
        );
    }
    let strength = g.lighting.sample().headlights;
    commands.queue(move |world: &mut World| {
        reverserally_core::scenery::gallery::illuminate(world, strength)
    });
}

fn reference_x(selection: Selection) -> f32 {
    (selection.visual_bounds().map_or(0., |b| b.max[0]) + 3.).max(5.)
}

fn spawn_specimen(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    palette: &[[u8; 3]],
    selection: Selection,
    side: usize,
) {
    let primitives = selection.primitives();
    let has_geometry = !primitives.is_empty();
    let asset = reverserally_core::scenery::gallery_asset(primitives, palette);
    let floor = reverserally_core::scenery::gallery::floor(commands, meshes, &asset);
    commands
        .entity(floor)
        .insert((Specimen, RenderLayers::layer(side)));
    if has_geometry {
        for entity in reverserally_core::scenery::spawn(commands, meshes, materials, &asset) {
            commands
                .entity(entity)
                .insert((Specimen, RenderLayers::layer(side)));
        }
    }
    let spec = selection.gr2_spec();
    let round = spec.and_then(|s| gr2_objects::round::solid(s.source, selection.style));
    let colliders = spec
        .filter(|_| round.is_none())
        .filter(|s| !gr2_objects::crossings::is_crossing(s.source))
        .map(|s| s.styles[selection.style as usize].colliders())
        .unwrap_or(&[]);
    for (bounds, color) in selection
        .visual_bounds()
        .into_iter()
        .map(|b| (b, Color::srgb(0.3, 0.9, 1.)))
        .chain(
            colliders
                .iter()
                .copied()
                .map(|b| (b, Color::srgb(1., 0.65, 0.2))),
        )
    {
        let mut vertices = Vec::new();
        for axis in 0..3 {
            for a in [false, true] {
                for b in [false, true] {
                    for end in [false, true] {
                        let mut p = bounds.min;
                        p[axis] = if end {
                            bounds.max[axis]
                        } else {
                            bounds.min[axis]
                        };
                        for (i, high) in [((axis + 1) % 3, a), ((axis + 2) % 3, b)] {
                            if high {
                                p[i] = bounds.max[i];
                            }
                        }
                        p[2] = -p[2];
                        vertices.push(p);
                    }
                }
            }
        }
        commands.spawn((
            Mesh3d(meshes.add(lines(vertices))),
            MeshMaterial3d(materials.add(StandardMaterial {
                base_color: color,
                unlit: true,
                ..default()
            })),
            Visibility::Hidden,
            Specimen,
            Envelope,
            RenderLayers::layer(side),
        ));
    }
    let faces = if let Some(round) = round {
        round
            .faces
            .iter()
            .flat_map(|face| (0..3).flat_map(move |i| [face[i], face[(i + 1) % 3]]))
            .collect::<Vec<_>>()
    } else if let Some(spec) = spec.filter(|s| gr2_objects::crossings::is_crossing(s.source)) {
        gr2_objects::crossings::solids(spec.source, selection.style)
            .iter()
            .flat_map(|s| s.faces())
            .flat_map(|face| (0..4).flat_map(move |i| [face[i], face[(i + 1) % 4]]))
            .collect()
    } else {
        Vec::new()
    };
    if !faces.is_empty() {
        let vertices = faces.into_iter().map(|[x, y, z]| [x, y, -z]).collect();
        commands.spawn((
            Mesh3d(meshes.add(lines(vertices))),
            MeshMaterial3d(materials.add(StandardMaterial {
                base_color: Color::srgb(1., 0.65, 0.2),
                unlit: true,
                ..default()
            })),
            Visibility::Hidden,
            Specimen,
            Envelope,
            RenderLayers::layer(side),
        ));
    }
}

fn labels(
    g: Res<Gallery>,
    window: Single<&Window, With<PrimaryWindow>>,
    mut caption: Query<(&Caption, &mut Text, &mut TextColor, &mut Node)>,
    mut instructions: Query<&mut Text, (With<Instructions>, Without<Caption>)>,
    mut divider: Query<&mut Node, (With<Divider>, Without<Caption>)>,
    mut previous: Local<Option<LabelState>>,
) {
    let state = LabelState {
        selections: g.selections,
        comparing: g.comparing,
        active: g.active,
        width: window.width(),
    };
    if previous.as_ref() == Some(&state) {
        return;
    }
    *previous = Some(state);
    for (side, mut text, mut color, mut node) in &mut caption {
        let selection = g.selections[side.0];
        let heading = if g.comparing {
            format!(
                "{} · {}{}",
                if side.0 == 0 { "LEFT" } else { "RIGHT" },
                selection.category.name(),
                if side.0 == g.active {
                    " · editing"
                } else {
                    ""
                }
            )
        } else {
            format!("{} SCENERY", selection.category.name())
        };
        let visual = selection.visual_bounds().map_or_else(
            || "No visible mesh (invisible wall)".to_string(),
            |bounds| {
                let [x, y, z] = bounds.size();
                format!("Visual: {x:.2} m wide × {z:.2} m long × {y:.2} m high")
            },
        );
        let collision = selection.gr2_spec().map_or_else(
            || "Collision overlay unavailable for GR1".to_string(),
            |spec| {
                let bounds = gr2_objects::round::solid(spec.source, selection.style)
                    .map_or(spec.styles[selection.style as usize].collision, |s| {
                        s.bounds
                    });
                let [x, y, z] = bounds.size();
                format!("Solid: {x:.2} × {z:.2} × {y:.2} m")
            },
        );
        **text = format!(
            "{}  ·  {} / {}\n{}   |   {}  (style {})\n{}\n{}  ·  {} type {}",
            heading,
            selection.index + 1,
            selection.category.count(),
            selection.name(),
            selection.style_name(),
            selection.style,
            visual,
            collision,
            selection.category.name(),
            selection.source()
        );
        color.0 = if g.comparing && side.0 == g.active {
            Color::srgb(0.3, 0.9, 1.)
        } else {
            Color::srgb(0.92, 0.94, 0.9)
        };
        node.display = if side.0 == 0 || g.comparing {
            Display::Flex
        } else {
            Display::None
        };
        let width = window.width() / if g.comparing { 2. } else { 1. };
        node.left = px(if side.0 == 1 { width + 24. } else { 24. });
        node.width = px((width - 48.).max(1.));
    }
    for mut node in &mut divider {
        node.display = if g.comparing {
            Display::Flex
        } else {
            Display::None
        };
    }
    for mut text in &mut instructions {
        **text = format!(
            "Page Up / Down: category     C: {}     {}\nLeft / Right: object     Up / Down: style     A / D: rotate     W / S: elevation\n+ / -: zoom     Home: reset     Esc: close     B: visual bounds / GR2 collision\n{}  |  Grid: 1 metre",
            if g.comparing {
                "close comparison"
            } else {
                "compare objects"
            },
            if g.comparing {
                "Tab: edit other side"
            } else {
                ""
            },
            if g.comparing {
                "Synchronized views · same scale"
            } else {
                "Marshal for scale"
            }
        );
    }
}

#[derive(PartialEq)]
struct LabelState {
    selections: [Selection; 2],
    comparing: bool,
    active: usize,
    width: f32,
}

// Both views use the same target, distance and viewport size, so a metre has
// the same projected size on each side, even when comparing very different objects.
fn framing(g: &Gallery, aspect: f32) -> (Vec3, f32) {
    let mut min = Vec3::splat(f32::INFINITY);
    let mut max = Vec3::splat(f32::NEG_INFINITY);
    for selection in &g.selections[..if g.comparing { 2 } else { 1 }] {
        let bounds = selection.visual_bounds().unwrap_or(gr2_objects::Bounds {
            min: [-1., 0., -1.],
            max: [1., 2., 1.],
        });
        min = min.min(Vec3::new(bounds.min[0], bounds.min[1], -bounds.max[2]));
        max = max.max(Vec3::new(bounds.max[0], bounds.max[1], -bounds.min[2]));
    }
    if !g.comparing {
        let x = reference_x(g.selections[0]);
        min = min.min(Vec3::new(x - 2., 0., -3.));
        max = max.max(Vec3::new(x + 2., 2., 3.));
    }
    let target = (min + max) * 0.5;
    let radius = ((max - min) * 0.5).length().max(1.);
    let half_fov = std::f32::consts::FRAC_PI_8;
    let angle = half_fov.min((half_fov.tan() * aspect).atan());
    (target, radius / angle.sin() * 1.1 * g.zoom)
}

fn viewport(size: UVec2, scale: f32, comparing: bool, side: usize) -> Viewport {
    // Reserve room for captions and controls without covering the models.
    let top = (170. * scale).min(size.y as f32 * 0.25) as u32;
    let bottom = (120. * scale).min(size.y as f32 * 0.25) as u32;
    Viewport {
        physical_position: UVec2::new(if side == 1 { size.x.div_ceil(2) } else { 0 }, top),
        physical_size: UVec2::new(
            (size.x / if comparing { 2 } else { 1 }).max(1),
            (size.y - top - bottom).max(1),
        ),
        ..default()
    }
}

fn view(
    mut commands: Commands,
    mut g: ResMut<Gallery>,
    window: Single<&Window, With<PrimaryWindow>>,
    mut cameras: Query<(&GalleryCamera, &mut Camera, &mut Transform, &mut Projection)>,
    mut bounds: Query<&mut Visibility, With<Envelope>>,
    mut exit: MessageWriter<AppExit>,
    ready: Option<Res<CaptureReady>>,
) {
    let size = UVec2::new(window.physical_width(), window.physical_height());
    if size.x < 2 || size.y < 2 {
        return;
    }
    let left_view = viewport(size, window.scale_factor(), g.comparing, 0);
    let (target, distance) = framing(
        &g,
        left_view.physical_size.x as f32 / left_view.physical_size.y as f32,
    );
    for (side, mut camera, mut transform, mut projection) in &mut cameras {
        camera.is_active = side.0 == 0 || g.comparing;
        camera.viewport = Some(viewport(size, window.scale_factor(), g.comparing, side.0));
        if let Projection::Perspective(p) = &mut *projection {
            p.far = distance * 3. + 100.;
        }
        *transform = Transform::from_translation(
            target
                + Vec3::new(
                    g.yaw.sin() * g.pitch.cos(),
                    g.pitch.sin(),
                    g.yaw.cos() * g.pitch.cos(),
                ) * distance,
        )
        .looking_at(target, Vec3::Y);
    }
    for mut visibility in &mut bounds {
        *visibility = if g.bounds {
            Visibility::Visible
        } else {
            Visibility::Hidden
        };
    }
    g.frames += 1;
    if g.frames >= 120
        && !g.capture_requested
        && ready.is_some_and(|r| r.0.load(Ordering::Relaxed) >= 20)
        && let Some(path) = &g.screenshot
    {
        commands
            .spawn(Screenshot::primary_window())
            .observe(save_to_disk(path.clone()));
        g.capture_requested = true;
    }
    if g.frames > 1200 && g.screenshot.is_some() {
        exit.write(AppExit::Success);
    }
    if g.frames > 120
        && let Some(path) = &g.screenshot
        && path.is_file()
    {
        exit.write(AppExit::Success);
    }
}

fn lines(vertices: Vec<[f32; 3]>) -> Mesh {
    let count = vertices.len();
    Mesh::new(
        bevy::mesh::PrimitiveTopology::LineList,
        bevy::asset::RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, vertices)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0., 1., 0.]; count])
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::Parser;
    use reverserally_core::GalleryCategory;

    #[test]
    fn comparison_arguments_require_gallery_and_validate_both_objects() {
        assert!(
            reverserally_core::Args::try_parse_from(["game", "--gallery-compare-object", "105"])
                .is_err()
        );
        assert!(
            reverserally_core::Args::try_parse_from([
                "game",
                "--object-gallery",
                "--gallery-compare-style",
                "1"
            ])
            .is_err()
        );
        let args = reverserally_core::Args::try_parse_from([
            "game",
            "--object-gallery",
            "--gallery-compare-object",
            "105",
            "--gallery-compare-style",
            "1",
        ])
        .unwrap();
        assert_eq!(args.gallery_compare_object, Some(105));
        assert_eq!(args.gallery_compare_style, 1);
        assert!(Selection::new(GalleryCategory::Gr2, 105, 1).is_ok());
        assert!(Selection::new(GalleryCategory::Gr2, 255, 0).is_err());
        assert!(Selection::new(GalleryCategory::Gr2, 105, 255).is_err());
    }
}
