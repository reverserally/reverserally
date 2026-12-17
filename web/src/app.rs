//! Browser race presentation. Only Run owns and advances the production world.
use super::spike::{self, Package, Run};
use anyhow::{Context, Result, ensure};
use bevy::{
    asset::RenderAssetUsages,
    core_pipeline::tonemapping::Tonemapping,
    light::{
        CascadeShadowConfig, DirectionalLightShadowMap, ShadowFilteringMethod,
        SimulationLightSystems,
    },
    mesh::PrimitiveTopology,
    prelude::*,
    render::{
        Render, RenderApp, RenderSystems,
        render_resource::{CachedPipelineState, PipelineCache, PipelineDescriptor},
    },
    shader::ShaderCacheError,
    window::PrimaryWindow,
};
use reverserally_game::track_camera::TrackCameraFrame as _;
use reverserally_game::{track_camera::TrackCamera, visual_mesh};
use serde_json::{Value, json};
use std::{
    cell::Cell,
    sync::{
        Arc, Mutex,
        atomic::{AtomicU32, Ordering},
    },
};
use wasm_bindgen::prelude::*;

#[path = "effects.rs"]
mod effects;
#[path = "../../crates/core/src/fps_panel.rs"]
mod fps;
#[path = "ground.rs"]
mod ground;
#[path = "online.rs"]
mod online;
use ground::Ground;
#[path = "hud.rs"]
mod hud;
#[expect(
    dead_code,
    reason = "the browser uses part of this shared desktop module"
)]
#[path = "../../crates/audio/src/audio/observation.rs"]
mod observation;
#[path = "paint.rs"]
mod paint;
#[path = "presentation.rs"]
mod presentation;
#[path = "sound.rs"]
mod sound;

thread_local! {
    static COMMAND: Cell<u8> = const { Cell::new(0) };
    static DISPLAY: Cell<Option<(bool, reverserally_game::settings::FpsDisplay, reverserally_game::settings::HudStyle)>> = const { Cell::new(None) };
}
fn display_setting<T: serde::de::DeserializeOwned>(
    name: &str,
) -> Result<T, serde::de::value::Error> {
    T::deserialize(serde::de::value::StrDeserializer::new(name))
}

#[wasm_bindgen]
pub fn set_display(hud: bool, fps: &str, style: &str) -> std::result::Result<(), JsValue> {
    let fps = display_setting(fps).map_err(|e| JsValue::from_str(&e.to_string()))?;
    let style = display_setting(style).map_err(|e| JsValue::from_str(&e.to_string()))?;
    DISPLAY.set(Some((hud, fps, style)));
    Ok(())
}
#[wasm_bindgen]
pub fn command(value: u8) {
    COMMAND.set(value);
}

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_name = raceDiagnosticsEnabled)]
    fn diagnostics_enabled() -> bool;
    #[wasm_bindgen(js_name = presentRaceResults)]
    fn show_results(json: &str, ended_from_menu: bool);
    #[wasm_bindgen(js_name = presentRaceControls)]
    fn show_controls(phase: &str, on_grid: bool);
}

fn message(id: &str, text: &str) {
    if let Some(element) = web_sys::window()
        .and_then(|w| w.document())
        .and_then(|d| d.get_element_by_id(id))
    {
        if element.text_content().as_deref() != Some(text) {
            element.set_text_content(Some(text));
        }
    }
}
fn status(text: &str) {
    message("status", text);
}

fn report(value: &Value) {
    if let Some(element) = web_sys::window()
        .and_then(|w| w.document())
        .and_then(|d| d.get_element_by_id("evidence"))
    {
        element.set_text_content(Some(&value.to_string()));
    }
}

/// Check the complete scripted solo world with either browser planner.
#[wasm_bindgen]
pub fn verify_solo(grid: &[u8]) -> std::result::Result<String, JsValue> {
    let replay = || -> Result<String> {
        let package = Package::decode(grid)?;
        let mut run = package.run()?;
        online::Role::admit(0, &run, false)?;
        run.step_script()?;
        run.state_digest()
    };
    replay().map_err(|e| JsValue::from_str(&format!("{e:#}")))
}

// Called in a disposable module worker. Only the selected race assets cross
// this boundary. All decoding, roster validation and world setup use Session.
#[wasm_bindgen]
pub fn mount(path: String, bytes: Vec<u8>) -> std::result::Result<(), JsValue> {
    if bytes.len() > 32 * 1024 * 1024 {
        return Err(JsValue::from_str("Bundled asset exceeds size limit"));
    }
    reverserally_game::assets::files::mount(path.into(), bytes);
    Ok(())
}

/// Runs on the menu worker and never constructs a world or a renderer.
#[wasm_bindgen]
pub fn preview_car(
    pack: &[u8],
    index: u32,
    slot: usize,
    hd: bool,
    textures: bool,
) -> std::result::Result<Vec<u8>, JsValue> {
    let preview = || -> Result<Vec<u8>> {
        use reverserally_game::assets::{car, launch, visual::Palette};
        let cars = car::decode_pack(pack)?;
        let car = cars
            .get(index as usize)
            .context("Car index outside preview pack")?;
        car.validate_visual()?;
        let palette = Palette::load(Some("/assets/palettes/RR/ReverseRally.pal"), &[])?;
        let mut asset = reverserally_game::car_visual::Asset::from_definition(
            car,
            &palette,
            index,
            [launch::roster_color(slot), [230, 235, 240]].into(),
        )?;
        let graphics = reverserally_game::settings::Graphics::default();
        asset.apply_style((
            hd,
            graphics.default_wheel_style,
            !graphics.default_sd_head,
            textures,
        ));
        asset
            .preview_image()
            .data
            .context("Missing car preview pixels")
    };
    preview().map_err(|e| JsValue::from_str(&format!("{e:#}")))
}

#[wasm_bindgen]
pub fn preview_record(record: &str) -> std::result::Result<Vec<u8>, JsValue> {
    let preview = || -> Result<Vec<u8>> {
        let palette = reverserally_game::assets::visual::Palette::load(
            Some("/assets/palettes/RR/ReverseRally.pal"),
            &[],
        )?;
        reverserally_game::car_visual::Asset::record_mesh_preview(
            &serde_json::from_str(record)?,
            palette,
        )?
        .data
        .context("Missing record preview pixels")
    };
    preview().map_err(|e| JsValue::from_str(&format!("{e:#}")))
}

#[wasm_bindgen]
pub fn prepare(options: &str, settings: &str) -> std::result::Result<Vec<u8>, JsValue> {
    let prepare = || -> Result<Vec<u8>> {
        let options: Value = serde_json::from_str(options)?;
        let settings: reverserally_game::settings::GameSettings = serde_json::from_str(settings)?;
        let ai_seed = (options["network_controllers"] == true).then_some(0);
        let awards = settings.points;
        let session = reverserally_game::session::Session::with_settings_and_ai_seed(
            &options,
            std::path::Path::new("/"),
            settings,
            ai_seed,
        )?;
        let (mut launch, payload) = session.launch(&options)?;
        if options["ai_probe"] == true && (launch.track.reversed || launch.track.is_gr2()) {
            launch.track.records = reverserally_game::browser_history::query(
                "records",
                json!([launch.track.course_sha256, launch.track.reversed]),
            )?;
        }
        let package = Package {
            model: reverserally_game::release::SOURCES.into(),
            launch,
            payload,
            awards,
            checkpoint: session.checkpoint()?,
            expected: None,
        };
        package.encode()
    };
    prepare().map_err(|e| JsValue::from_str(&format!("{e:#}")))
}

#[wasm_bindgen]
pub fn launch(
    bytes: &[u8],
    verify: bool,
    hud: bool,
    fps: &str,
    hud_style: &str,
    graphics: &str,
    room_role: u8,
) -> std::result::Result<(), JsValue> {
    start(bytes, verify, hud, fps, hud_style, graphics, room_role)
        .map_err(|e| JsValue::from_str(&format!("{e:#}")))
}
fn start(
    bytes: &[u8],
    verify: bool,
    hud: bool,
    fps: &str,
    hud_style: &str,
    graphics: &str,
    room_role: u8,
) -> Result<()> {
    let graphics: reverserally_game::settings::Graphics = serde_json::from_str(graphics)?;
    ensure!(
        bytes.len() <= spike::PACKAGE_LIMIT,
        "Browser fixture exceeds size limit"
    );
    let mut package = Package::decode(bytes).context("Decode browser fixture")?;
    ensure!(
        package.model == reverserally_game::release::SOURCES,
        "Fixture was built from other sources; rebuild the package"
    );
    // The verification fixture's checkpoint comes from the host packager:
    // same sources and compiler, another target. Comparing the two targets is
    // the check's purpose. Saved checkpoints still resume only in their build.
    if verify && package.expected.is_some() {
        package.checkpoint.build = reverserally_game::release::IDENTITY.into();
    }
    let mut run = package.run()?;
    if !verify && room_role == 0 && run.session.metadata.roster[0].profile_id.is_some() {
        run.laps = Some(crate::laps::Collector::new(&run, &package.launch.track)?);
    }
    let room = online::Role::admit(room_role, &run, verify)?;
    let ready = GraphicsReady::default();
    let mut app = App::new();
    app.add_plugins(DefaultPlugins.set(WindowPlugin {
        primary_window: Some(Window {
            title: "ReverseRally".into(),
            canvas: Some("#game".into()),
            fit_canvas_to_parent: true,
            prevent_default_event_handling: true,
            ..default()
        }),
        ..default()
    }));
    app.world_mut()
        .resource_mut::<Assets<Font>>()
        .insert(
            bevy::asset::AssetId::default(),
            Font::from_bytes(include_bytes!("../../resources/fonts/FiraMono-Medium.ttf").to_vec()),
        )
        .expect("default UI font");
    app.add_plugins((
        paint::Plugin,
        crate::cloud_material::CloudPlugin,
        reverserally_game::car_visual::StandardPartsPlugin,
    ));
    crate::terrain_upload::configure(&mut app);
    app.init_resource::<crate::particle_debug::DebugControls>();
    app.init_resource::<crate::particle_render::CloudTextures>();
    app.insert_resource(DirectionalLightShadowMap {
        size: reverserally_game::settings::Graphics::default().shadow_map_size as usize,
    });
    app.add_systems(
        PostUpdate,
        stabilize_shadows
            .after(SimulationLightSystems::UpdateDirectionalLightCascades)
            .before(SimulationLightSystems::UpdateLightFrusta),
    );
    let lighting = run.session.metadata.lighting.clone();
    app.insert_resource(ready.clone())
        .insert_resource(Game {
            run,
            hud,
            hud_style: display_setting(hud_style)?,
            fps: display_setting(fps)?,
            graphics,
            lighting,
            room,
            finish_digest: None,
            awards: package.awards,
            package,
            paused: true,
            results_shown: false,
            controls: None,
            countdown: 2.1,
            accumulator: 0.,
            discarded: 0.,
            latch: [0; 4],
            error: None,
            verify,
            qa: verify,
            diagnostics: verify || diagnostics_enabled(),
            check_render: false,
            view_checks: 0,
        })
        .add_systems(Startup, (setup, effects::setup, effects::warmup).chain())
        .add_systems(
            Update,
            (
                update_camera,
                update_fps,
                drive,
                sound::present,
                spin_wheels,
                update_light,
                update_shadows,
                effects::update,
                hud::update,
                presentation::update_hud,
            )
                .chain(),
        );
    if let Some(render) = app.get_sub_app_mut(RenderApp) {
        render
            .insert_resource(ready)
            .add_systems(Render, pipelines.in_set(RenderSystems::Cleanup));
    }
    app.run();
    Ok(())
}

#[derive(Resource, Clone, Default)]
struct GraphicsReady {
    frames: Arc<AtomicU32>,
    queued: Arc<AtomicU32>,
    error: Arc<Mutex<Option<String>>>,
    pending: Arc<Mutex<String>>,
}
fn pipelines(cache: Res<PipelineCache>, ready: Res<GraphicsReady>) {
    let mut pending = Vec::new();
    let mut error = None;
    for pipeline in cache.pipelines() {
        let label = match &pipeline.descriptor {
            PipelineDescriptor::ComputePipelineDescriptor(p) => p.label.as_deref(),
            PipelineDescriptor::RenderPipelineDescriptor(p) => p.label.as_deref(),
        }
        .unwrap_or("unnamed pipeline");
        match &pipeline.state {
            CachedPipelineState::Ok(_) => (),
            CachedPipelineState::Err(
                ShaderCacheError::ShaderNotLoaded(_)
                | ShaderCacheError::ShaderImportNotYetAvailable,
            )
            | CachedPipelineState::Queued
            | CachedPipelineState::Creating(_) => pending.push(label.to_string()),
            CachedPipelineState::Err(fault) => {
                error = Some(format!(
                    "Browser shader compilation failed ({label}): {fault}"
                ))
            }
        }
    }
    ready.queued.store(pending.len() as u32, Ordering::Relaxed);
    *ready.pending.lock().unwrap() = pending.join(", ");
    if error.is_some() || !pending.is_empty() {
        ready.frames.store(0, Ordering::Relaxed);
    } else {
        ready.frames.fetch_add(1, Ordering::Relaxed);
    }
    *ready.error.lock().unwrap() = error;
}
#[derive(Resource)]
struct Game {
    room: online::Role,
    finish_digest: Option<String>,
    awards: reverserally_game::settings::Points,
    hud: bool,
    hud_style: reverserally_game::settings::HudStyle,
    fps: reverserally_game::settings::FpsDisplay,
    graphics: reverserally_game::settings::Graphics,
    lighting: reverserally_game::lighting::Lighting,
    run: Run,
    package: Package,
    paused: bool,
    results_shown: bool,
    controls: Option<(&'static str, bool)>,
    countdown: f64,
    accumulator: f64,
    discarded: f64,
    latch: [u8; 4],
    error: Option<String>,
    verify: bool,
    qa: bool,
    diagnostics: bool,
    check_render: bool,
    view_checks: u32,
}
#[derive(Component)]
pub(crate) struct Car(pub(crate) usize);
#[derive(Component)]
struct Camera;
#[derive(Resource)]
struct AuthoredCamera(TrackCamera);

fn update_camera(
    authored: Option<Res<AuthoredCamera>>,
    windows: Query<&Window, With<PrimaryWindow>>,
    mut cameras: Query<(&mut Transform, &mut Projection), With<Camera>>,
    mut previous: Local<Option<f32>>,
) {
    let (Some(authored), Ok(window)) = (authored, windows.single()) else {
        return;
    };
    if window.width() <= 0. || window.height() <= 0. {
        return;
    }
    let aspect = window.width() / window.height();
    if *previous == Some(aspect) {
        return;
    }
    for (mut pose, mut projection) in &mut cameras {
        let (next_pose, next_projection) = authored.0.frame(aspect, 1.);
        if let Projection::Perspective(p) = &next_projection
            && let Some(element) = web_sys::window()
                .and_then(|w| w.document())
                .and_then(|d| d.get_element_by_id("camera"))
        {
            element.set_text_content(Some(&json!({"aspect":aspect,"position":next_pose.translation.to_array(),"rotation":next_pose.rotation.to_array(),"fov":p.fov,"authored":authored.0}).to_string()));
        }
        *pose = next_pose;
        *projection = next_projection;
    }
    *previous = Some(aspect);
}

fn update_fps(
    time: Res<Time<Real>>,
    ready: Res<GraphicsReady>,
    game: Res<Game>,
    mut history: Local<fps::History>,
    mut panel: fps::Panel,
    mut sampled: Local<bool>,
) {
    // Race overlays receive keyboard focus inside the same visible game window.
    let active = ready.frames.load(Ordering::Relaxed) >= 3
        && web_sys::window()
            .and_then(|window| window.document())
            .is_some_and(|document| !document.hidden() && document.has_focus().unwrap_or(false));
    if active {
        history.sample(time.delta_secs_f64());
        if !*sampled && history.fps().is_some() {
            if let Some(state) = web_sys::window()
                .and_then(|w| w.document())
                .and_then(|d| d.get_element_by_id("state"))
            {
                let _ = state.set_attribute("data-fps-updated", "true");
            }
            *sampled = true;
        }
    } else if *sampled {
        *history = fps::History::default();
        *sampled = false;
    }
    panel.draw(&history, game.fps, game.graphics.render_fps, false);
}

fn rgb([r, g, b]: [u8; 3]) -> Color {
    Color::srgb_u8(r, g, b)
}

fn mesh(triangles: impl IntoIterator<Item = ([[f32; 3]; 3], [u8; 3])>) -> Mesh {
    let mut positions = Vec::new();
    let mut colors = Vec::new();
    for (points, color) in triangles {
        positions.extend(points);
        colors.extend([rgb(color).to_linear().to_f32_array(); 3]);
    }
    let mut mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors);
    mesh.compute_flat_normals();
    mesh
}

fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut paints: ResMut<Assets<paint::Material>>,
    mut images: ResMut<Assets<Image>>,
    mut game: ResMut<Game>,
) {
    if let Err(error) = build_scene(
        &mut commands,
        &mut meshes,
        &mut materials,
        &mut paints,
        &mut images,
        &game,
    ) {
        game.error = Some(format!("Prepare browser scene: {error:#}"));
    }
}
fn build_scene(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    paints: &mut Assets<paint::Material>,
    images: &mut Assets<Image>,
    game: &Game,
) -> Result<()> {
    let track = &game.package.launch.track;
    let payload = &game.package.payload;
    let heights = &payload.heights;
    let size = game.run.session.world.drawing.size;
    let primitives = payload.primitives()?;
    let ground = Ground::new(
        track,
        payload.landmap.clone(),
        &game.run.session.world.material,
        &game.graphics,
        images,
    )?;
    commands.spawn((
        Mesh3d(meshes.add(visual_mesh::terrain_mesh(size, heights))),
        MeshMaterial3d(materials.add(StandardMaterial {
            base_color_texture: Some(ground.texture.clone()),
            perceptual_roughness: 1.,
            ..default()
        })),
    ));
    commands.insert_resource(ground);
    let palette = &track.scenery.palette;
    let mut shadow_bounds = reverserally_game::visual_shadows::Bounds(
        Vec3::splat(f32::INFINITY),
        Vec3::splat(f32::NEG_INFINITY),
    );
    use reverserally_game::terrain_data::{height_sample, height_scale, height_side};
    let height_side = height_side(heights);
    for z in 0..height_side {
        for x in 0..height_side {
            shadow_bounds.include(Vec3::new(
                x as f32 / (height_side - 1) as f32 * size,
                height_sample(heights, z * height_side + x) * height_scale(heights),
                -(z as f32) / (height_side - 1) as f32 * size,
            ));
        }
    }
    for p in &primitives {
        for face in visual_mesh::triangles(&p.points, p.shape == "box") {
            for v in face {
                shadow_bounds.include(Vec3::new(v.x, v.y, -v.z));
            }
        }
    }
    commands.insert_resource(shadow_bounds);
    let scenery = mesh(primitives.iter().flat_map(|p| {
        let color = if p.color <= 255 {
            palette[visual_mesh::palette_index(p.color as u8)]
        } else {
            [(p.color >> 16) as u8, (p.color >> 8) as u8, p.color as u8]
        };
        visual_mesh::triangles(&p.points, p.shape == "box")
            .into_iter()
            .map(move |face| ([face[0], face[2], face[1]].map(|v| [v.x, v.y, -v.z]), color))
    }));
    commands.spawn((
        Mesh3d(meshes.add(scenery)),
        MeshMaterial3d(materials.add(StandardMaterial {
            perceptual_roughness: 0.85,
            reflectance: 0.15,
            cull_mode: None,
            double_sided: true,
            ..default()
        })),
    ));
    let mut cars = Vec::new();
    for (slot, id) in game.run.session.world.ids.iter().enumerate() {
        let mut asset: reverserally_game::car_visual::Asset =
            reverserally_game::assets::car_hd::storage::resolve(
                game.package.launch.visual(id)?,
                &game.package.launch.metadata.hd_models,
            )?
            .into();
        let graphics = &game.graphics;
        asset.apply_style((
            graphics.hd_cars,
            graphics.default_wheel_style,
            !graphics.default_sd_head,
            graphics.hd_car_textures,
        ));
        let car = reverserally_game::car_visual::spawn_with_material(
            commands,
            meshes,
            paints,
            images,
            &asset,
            reverserally_game::car_visual::CarLook {
                shading: graphics.car_shading,
                real_spheres: graphics.real_spheres,
                gr2: track.is_gr2(),
            },
            paint::material,
        );
        commands
            .entity(car)
            .insert((Car(slot), visual_mesh::car_pose(&game.run.frame.cars[slot])));
        cars.push(asset);
    }
    let water = game.run.session.world.water;
    commands.spawn((
        Mesh3d(meshes.add(Plane3d::default().mesh().size(size, size))),
        MeshMaterial3d(materials.add(StandardMaterial {
            base_color: rgb(track.water_color),
            perceptual_roughness: 0.8,
            ..default()
        })),
        Transform::from_xyz(size / 2., water, -size / 2.),
    ));
    commands.spawn((
        Sun,
        ShadowCoverage(None),
        DirectionalLight {
            shadow_maps_enabled: true,
            shadow_depth_bias: reverserally_game::lighting::SHADOW_DEPTH_BIAS,
            shadow_normal_bias: reverserally_game::lighting::SHADOW_NORMAL_BIAS,
            ..default()
        },
        Transform::default(),
        // Tyres and heads cast their shadows through unseen spheres.
        bevy::camera::visibility::RenderLayers::from_layers(&[
            0,
            reverserally_game::car_visual::SHADOW_LAYER,
        ]),
    ));
    reverserally_game::terrain_data::validate_heights(heights)?;
    commands.insert_resource(AuthoredCamera(TrackCamera::new(
        size,
        track.view_angle,
        track.view_rotation,
        track.original_zoom,
        track.camera_height,
        heights,
    )));
    let camera = commands
        .spawn((
            Camera3d::default(),
            Camera,
            Tonemapping::AcesFitted,
            ShadowFilteringMethod::Gaussian,
        ))
        .id();
    fps::spawn(commands, images);
    presentation::prepare(game, &cars);
    hud::spawn(
        commands,
        images,
        &cars,
        camera,
        &game.run.session.world.skills,
    )?;

    Ok(())
}

/// The frame time, window focus and keys the player drives with.
#[derive(bevy::ecs::system::SystemParam)]
struct PlayerInput<'w, 's> {
    time: Res<'w, Time<Real>>,
    windows: Query<'w, 's, &'static Window, With<PrimaryWindow>>,
    keys: ResMut<'w, ButtonInput<KeyCode>>,
}

/// The drawn terrain and the image uploads its paint changes go through.
#[derive(bevy::ecs::system::SystemParam)]
struct TerrainPaint<'w> {
    ground: Option<ResMut<'w, Ground>>,
    uploads: Res<'w, crate::terrain_upload::Uploads>,
    images: ResMut<'w, Assets<Image>>,
}

fn drive(
    ready: Res<GraphicsReady>,
    input: PlayerInput,
    mut game: ResMut<Game>,
    terrain: TerrainPaint,
    mut cars: Query<(&Car, &mut Transform)>,
    mut commands: Commands,
) {
    let PlayerInput {
        time,
        windows,
        mut keys,
    } = input;
    let TerrainPaint {
        mut ground,
        uploads,
        mut images,
    } = terrain;
    if let Some(error) = &game.error {
        message("error", error);
        if game.room.active() {
            online::fail(error);
        }
        return;
    }
    if let Some(element) = web_sys::window()
        .and_then(|w| w.document())
        .and_then(|d| d.get_element_by_id("status"))
    {
        let _ = element.set_attribute("data-pending-labels", &ready.pending.lock().unwrap());
        let _ = element.set_attribute(
            "data-ready-frames",
            &ready.frames.load(Ordering::Relaxed).to_string(),
        );
        let _ = element.set_attribute(
            "data-pending-pipelines",
            &ready.queued.load(Ordering::Relaxed).to_string(),
        );
    }
    if let Some(error) = ready.error.lock().unwrap().as_ref() {
        message("error", error);
        if game.room.active() {
            online::fail(error);
        }
        return;
    }
    if ready.frames.load(Ordering::Relaxed) < 3 {
        status("Preparing graphics…");
        return;
    }
    if game.verify {
        let result = (|| -> Result<Value> {
            let before = game.run.state_digest()?;
            let mut probe = game.package.run()?;
            probe.step_script()?;
            let actual = probe.state_digest()?;
            // Compare every persistent byte, including signed zeros, and race state.
            ensure!(
                Some(actual) == game.package.expected,
                "Native/WASM full-state comparison differs"
            );
            ensure!(
                game.run.state_digest()? == before,
                "Verification advanced the playable session"
            );
            Ok(
                json!({"parity": "passed", "ticks": spike::PARITY_TICKS, "world": "identical complete persistent fields", "race": "identical", "play_tick": game.run.session.tick}),
            )
        })();
        game.verify = false;
        match result {
            Ok(evidence) => report(&evidence),
            Err(e) => {
                game.error = Some(format!("Verification failed: {e:#}"));
                return;
            }
        }
    }
    if game.check_render {
        if game
            .run
            .state_digest()
            .is_ok_and(|state| Some(state) == game.package.expected)
        {
            game.view_checks += 1;
            report(
                &json!({"parity": "passed", "ticks": spike::PARITY_TICKS, "world": "identical complete persistent fields", "race": "identical", "render_preserved_state": true,"view_checks": game.view_checks}),
            );
        } else {
            game.error = Some("Rendering changed the scripted world or race state".into());
            return;
        }
        game.check_render = false;
    }
    let focused = windows.single().is_ok_and(|window| window.focused);
    if let Some((hud, fps, style)) = DISPLAY.replace(None) {
        game.hud = hud;
        game.fps = fps;
        game.hud_style = style;
        presentation::display(&game);
    }
    let command = COMMAND.replace(0);
    if command == 4 && game.qa {
        let result = (|| -> Result<()> {
            game.run = game.package.run()?;
            game.run.step_script()?;
            ensure!(
                Some(game.run.state_digest()?) == game.package.expected,
                "Scripted rendered session differs from native reference"
            );
            Ok(())
        })();
        if let Err(e) = result {
            game.error = Some(format!("Scripted render check: {e:#}"));
            return;
        }
        game.paused = true;
        game.accumulator = 0.;
        game.check_render = true;
        game.countdown = 0.;
    }
    if command == 6 && game.qa {
        game.check_render = true;
    }
    if command == 5 && game.qa {
        use bevy::render::view::screenshot::{Screenshot, ScreenshotCaptured};
        commands
            .spawn(Screenshot::primary_window())
            .observe(|event: On<ScreenshotCaptured>| {
                let result = (|| -> Result<Vec<u8>> {
                    let image = event
                        .image
                        .clone()
                        .try_into_dynamic()
                        .map_err(|e| anyhow::anyhow!("Screenshot image: {e}"))?;
                    let mut bytes = std::io::Cursor::new(Vec::new());
                    image::DynamicImage::ImageRgb8(image.to_rgb8())
                        .write_to(&mut bytes, image::ImageFormat::Png)?;
                    Ok(bytes.into_inner())
                })();
                match result {
                    Ok(bytes) => {
                        if let Some(element) = web_sys::window()
                            .and_then(|w| w.document())
                            .and_then(|d| d.get_element_by_id("capture"))
                        {
                            element.set_text_content(Some(&reverserally_game::assets::hex(&bytes)));
                        }
                    }
                    Err(e) => status(&format!("Screenshot: {e:#}")),
                }
            });
    }
    let early = if game.room.active() {
        match online::drive(&mut game, time.delta_secs_f64()) {
            Ok(early) => early,
            Err(error) => {
                online::fail(&error.to_string());
                game.error = Some(error.to_string());
                return;
            }
        }
    } else {
        if command == 7
            && let Err(e) = game.run.race.end_session()
        {
            game.error = Some(e.to_string());
            return;
        }
        if command == 3 {
            show_results("", false);
            game.results_shown = false;
            match game.package.run() {
                Ok(mut run) => {
                    if game.run.laps.is_some() {
                        match crate::laps::Collector::new(&run, &game.package.launch.track) {
                            Ok(laps) => run.laps = Some(laps),
                            Err(error) => {
                                game.error = Some(error.to_string());
                                return;
                            }
                        }
                    }
                    game.run = run;
                    game.accumulator = 0.;
                    game.latch = [0; 4];
                    game.paused = true;
                    game.countdown = 2.1;
                    keys.reset_all();
                    if let Some(ground) = ground.as_deref_mut() {
                        let material = &game.run.session.world.material;
                        let changed = ground
                            .cells
                            .iter()
                            .zip(material.iter())
                            .enumerate()
                            .filter_map(|(index, (old, new))| (old != new).then_some(index))
                            .collect();
                        ground.update(material, changed, &mut images, &uploads);
                    }
                }
                Err(e) => game.error = Some(format!("Restart: {e:#}")),
            }
        }
        if !focused || command == 2 {
            game.paused = true;
        } else if command == 1 || keys.just_pressed(KeyCode::Escape) {
            game.paused = command != 1 && !game.paused;
            keys.reset_all();
            game.latch = [0; 4];
        }
        if game.paused || game.run.race.complete() {
            game.accumulator = 0.;
            game.latch = [0; 4];
            keys.reset_all();
        } else if game.countdown > 0. {
            game.countdown = (game.countdown - time.delta_secs_f64()).max(0.);
            game.accumulator = 0.;
            game.latch = [0; 4];
            keys.reset_all();
        } else {
            let mapping = [
                [KeyCode::ArrowUp, KeyCode::KeyW],
                [KeyCode::ArrowDown, KeyCode::KeyS],
                [KeyCode::ArrowLeft, KeyCode::KeyA],
                [KeyCode::ArrowRight, KeyCode::KeyD],
            ];
            let held = mapping.map(|pair| u8::from(pair.iter().any(|k| keys.pressed(*k))));
            for (i, pair) in mapping.iter().enumerate() {
                game.latch[i] |= u8::from(pair.iter().any(|k| keys.just_pressed(*k)));
            }
            let elapsed = time.delta_secs_f64();
            game.accumulator += elapsed;
            let ticks = ((game.accumulator / 0.01).floor() as usize).min(8);
            for _ in 0..ticks {
                let controls = std::array::from_fn(|i| held[i] | game.latch[i]);
                game.latch = [0; 4];
                if let Err(e) = game.run.step(controls) {
                    game.error = Some(format!("Simulation: {e:#}"));
                    return;
                }
                game.accumulator -= 0.01;
                if game.run.race.complete() {
                    game.accumulator = 0.;
                    break;
                }
            }
            if game.accumulator >= 0.01 {
                let remainder = game.accumulator % 0.01;
                game.discarded += game.accumulator - remainder;
                game.accumulator = remainder;
            }
        }
        command == 7
    };
    for (car, mut transform) in &mut cars {
        *transform = visual_mesh::car_pose(&game.run.frame.cars[car.0]);
    }
    if !game.run.terrain_changes.is_empty() {
        if let Some(ground) = ground.as_deref_mut() {
            let mut changed: Vec<_> = game
                .run
                .terrain_changes
                .iter()
                .map(|delta| delta[1] as usize)
                .collect();
            changed.sort_unstable();
            changed.dedup();
            ground.update(
                &game.run.session.world.material,
                changed,
                &mut images,
                &uploads,
            );
        }
        game.run.terrain_changes.clear();
    }
    if game.run.race.complete() && !game.results_shown {
        let confirmed = if game.room.active() {
            match online::confirm(&mut game, early) {
                Ok(confirmed) => confirmed,
                Err(error) => {
                    online::fail(&error.to_string());
                    game.error = Some(error.to_string());
                    return;
                }
            }
        } else {
            true
        };
        if confirmed {
            show_results(&presentation::results(&game).to_string(), early);
            game.results_shown = true;
        }
    }
    let phase = if game.run.race.complete() {
        "Finished"
    } else if game.paused {
        "Paused"
    } else if game.countdown > 0. {
        "Countdown"
    } else {
        "Racing"
    };
    let controls = (phase, game.paused && game.countdown == 2.1);
    if game.controls != Some(controls) {
        show_controls(controls.0, controls.1);
        game.controls = Some(controls);
    }
    if game.diagnostics
        && let Some(element) = web_sys::window()
            .and_then(|w| w.document())
            .and_then(|d| d.get_element_by_id("state"))
    {
        element.set_text_content(Some(&json!({"tick":game.run.session.tick,"paused":game.paused,"human":game.run.frame.cars[game.room.slot()].values[..3],"slot":game.room.slot(),"complete":game.run.race.complete()}).to_string()));
    }
    let racer = &game.run.race.racers[game.room.slot()];
    let progress = if let Some(minutes) = game.run.race.minutes {
        format!("{} / {} min", game.run.session.tick / 6000, minutes)
    } else {
        format!(
            "lap {}/{}",
            (racer.lap_ticks.len() + 1).min(racer.target_laps as usize),
            racer.target_laps
        )
    };
    let name = &game.package.launch.track.name;
    let mut summary = format!("{phase} · {name} · {progress}");
    use std::fmt::Write;
    if !game.run.race.complete()
        && let Some(remaining) = game.run.race.finish_time_remaining()
        && let Some(&winner) = game.run.race.finish_order.first()
    {
        let driver = &game.run.session.metadata.roster[winner].label;
        let _ = write!(
            summary,
            " · {driver} finished first · {} s to finish",
            remaining.div_ceil(100)
        );
    }
    if game.qa {
        let _ = write!(
            summary,
            " · tick {} · discarded wall time {:.2}s",
            game.run.session.tick, game.discarded
        );
    }
    status(&summary);
}

fn spin_wheels(
    game: Res<Game>,
    cars: Query<&Car>,
    mut wheels: Query<(
        &reverserally_game::car_visual::SpinningWheel,
        &ChildOf,
        &mut Transform,
    )>,
) {
    for (wheel, parent, mut pose) in &mut wheels {
        if let Ok(car) = cars.get(parent.parent()) {
            pose.rotation =
                Quat::from_rotation_x(game.run.trails[car.0].wheel_motion.angle(wheel.0, 1.));
        }
    }
}

#[derive(Component)]
struct Sun;
#[derive(Component)]
struct ShadowCoverage(Option<reverserally_game::visual_shadows::Bounds>);
fn update_light(
    game: Res<Game>,
    mut last: Local<Option<reverserally_game::lighting::Sample>>,
    mut sun: Single<(&mut DirectionalLight, &mut Transform), With<Sun>>,
    mut ambient: ResMut<GlobalAmbientLight>,
    mut sky: ResMut<ClearColor>,
) {
    let sample = game
        .lighting
        .sample(game.run.session.tick, 0.)
        .weather(game.run.frame.weather);
    if *last == Some(sample) {
        return;
    }
    *last = Some(sample);
    let color = |[r, g, b]: [f32; 3]| Color::srgb(r, g, b);
    sun.0.color = color(sample.color);
    sun.0.illuminance = sample.illuminance;
    *sun.1 = Transform::from_translation(Vec3::from_array(sample.direction))
        .looking_at(Vec3::ZERO, Vec3::Y);
    ambient.color = color(sample.ambient_color);
    ambient.brightness = sample.ambient;
    sky.0 = color(sample.sky);
}

fn update_shadows(
    scene: Res<reverserally_game::visual_shadows::Bounds>,
    camera: Single<&Transform, With<Camera>>,
    cars: Query<&Transform, With<Car>>,
    mut sun: Single<(&mut CascadeShadowConfig, &mut ShadowCoverage), With<Sun>>,
) {
    let mut bounds = scene.padded(16.);
    for car in &cars {
        bounds.include(car.translation - Vec3::splat(4.));
        bounds.include(car.translation + Vec3::splat(4.));
    }
    *sun.0 = bounds.shadows(&camera);
    sun.1.0 = Some(bounds);
}
fn stabilize_shadows(
    map: Res<DirectionalLightShadowMap>,
    camera: Single<Entity, With<Camera>>,
    game: Res<Game>,
    mut suns: Query<
        (
            &GlobalTransform,
            &ShadowCoverage,
            &mut bevy::light::Cascades,
        ),
        With<Sun>,
    >,
) {
    for (pose, coverage, mut cascades) in &mut suns {
        if let Some(bounds) = coverage.0 {
            let cascade = bounds.cascade(pose.rotation(), map.size);
            if game.qa
                && let Some(element) = web_sys::window()
                    .and_then(|w| w.document())
                    .and_then(|d| d.get_element_by_id("state"))
            {
                let _ = element.set_attribute(
                    "data-shadow-projection",
                    &json!(cascade.clip_from_world.to_cols_array()).to_string(),
                );
                let _ = element.set_attribute("data-shadow-map-size", &map.size.to_string());
            }
            cascades.cascades.insert(*camera, vec![cascade]);
        }
    }
}
