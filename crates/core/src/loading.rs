//! Responsive loading UI and background preparation shared by all window launches.
use anyhow::{Context, Result};
use bevy::{
    camera::RenderTarget,
    core_pipeline::{prepass::DepthPrepass, tonemapping::Tonemapping},
    input::keyboard::Key,
    light::ShadowFilteringMethod,
    prelude::*,
    render::{Render, RenderApp, RenderSystems, render_resource::PipelineCache},
    window::WindowCloseRequested,
    winit::WinitSettings,
};
use std::{
    sync::{
        Arc, Mutex,
        atomic::{AtomicU32, Ordering},
        mpsc,
    },
    time::{Duration, Instant},
};

const ERROR_TIMEOUT: Duration = Duration::from_secs(10);
const UPSCALING: &str = "Upscaling GR1 terrain for this track\n\
    This one-time setup can take a few minutes.\n\
    Later loads of this track reuse it.";

pub struct Task<T>(Mutex<mpsc::Receiver<Result<T>>>);
impl<T: Send + 'static> Task<T> {
    pub fn spawn(work: impl FnOnce() -> Result<T> + Send + 'static) -> Result<Self> {
        let (send, receive) = mpsc::channel();
        std::thread::Builder::new()
            .name("session-loader".into())
            .spawn(move || {
                let _ = send.send(work());
            })
            .context("Cannot start loading worker")?;
        Ok(Self(Mutex::new(receive)))
    }

    pub fn poll(&self) -> Option<Result<T>> {
        match self.0.lock().unwrap().try_recv() {
            Ok(result) => Some(result),
            Err(mpsc::TryRecvError::Empty) => None,
            Err(mpsc::TryRecvError::Disconnected) => {
                Some(Err(anyhow::anyhow!("Loading worker stopped unexpectedly")))
            }
        }
    }
}

#[derive(Resource, Clone, Default)]
pub struct Ready(Arc<AtomicU32>);

impl Ready {
    /// Start observing the pipelines required by a new scene or replay pose.
    pub fn reset(&self) {
        self.0.store(0, Ordering::Relaxed);
    }

    pub fn idle_frames(&self) -> u32 {
        self.0.load(Ordering::Relaxed)
    }
}

#[derive(Resource)]
struct Joining(reverserally_net::lan::private::Progress);
impl Drop for Joining {
    fn drop(&mut self) {
        self.0.cancel();
    }
}
pub fn joining(world: &mut World, progress: reverserally_net::lan::private::Progress) {
    world.insert_resource(Joining(progress));
}
pub fn join_cancelled(world: &World) -> bool {
    world
        .get_resource::<Joining>()
        .is_some_and(|j| j.0.check().is_err())
}

#[derive(Resource)]
pub struct Screen {
    launched: Instant,
    camera: Entity,
    root: Entity,
    label: Entity,
    indicator: Entity,
    frames: u32,
    settling: bool,
    failed: Option<Instant>,
    started: Instant,
    weather_camera: Option<Entity>,
    /// The label the one-time terrain upscaling message replaced.
    upscaling: Option<String>,
}

pub struct Plugin;
impl bevy::prelude::Plugin for Plugin {
    fn build(&self, app: &mut App) {
        let ready = Ready::default();
        app.insert_resource(ready.clone())
            .add_systems(Update, update)
            .add_systems(PostUpdate, finish);
        if let Some(render) = app.get_sub_app_mut(RenderApp) {
            render
                .insert_resource(ready)
                .add_systems(Render, poll_pipelines.in_set(RenderSystems::Cleanup));
        }
    }
}

fn poll_pipelines(cache: Res<PipelineCache>, ready: Res<Ready>) {
    if cache.waiting_pipelines().next().is_some() {
        ready.reset();
    } else {
        ready.0.fetch_add(1, Ordering::Relaxed);
    }
}

pub fn idle(world: &World) -> bool {
    !world.contains_resource::<Screen>()
}

/// Wait for the loading UI to get a render frame even on an immediate cache hit.
pub fn presented(world: &World) -> bool {
    world
        .get_resource::<Screen>()
        .is_some_and(|screen| screen.frames >= 2)
}

pub fn begin(world: &mut World, label: &str) {
    clear(world);
    world.init_resource::<Ready>();
    world.insert_resource(WinitSettings::continuous());
    let camera = world
        .spawn((
            Camera2d,
            Msaa::Off,
            Camera {
                order: 100,
                clear_color: ClearColorConfig::None,
                ..default()
            },
        ))
        .id();
    let root = world
        .spawn((
            Node {
                width: percent(100),
                height: percent(100),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                flex_direction: FlexDirection::Column,
                row_gap: px(18),
                ..default()
            },
            BackgroundColor(Color::srgb_u8(220, 230, 238)),
            UiTargetCamera(camera),
            GlobalZIndex(10000),
        ))
        .id();
    world.spawn((
        Text::new("ReverseRally"),
        TextFont {
            font_size: 34.0.into(),
            ..default()
        },
        TextColor(Color::srgb_u8(0, 55, 76)),
        ChildOf(root),
    ));
    let label = world
        .spawn((
            Text::new(label),
            TextLayout::justify(Justify::Center),
            TextFont {
                font_size: 22.0.into(),
                ..default()
            },
            TextColor(Color::srgb_u8(0, 55, 76)),
            Node {
                max_width: percent(85),
                ..default()
            },
            ChildOf(root),
        ))
        .id();
    let indicator = world
        .spawn((
            Text::new("Loading"),
            TextLayout::justify(Justify::Center),
            TextFont {
                font_size: 18.0.into(),
                ..default()
            },
            TextColor(Color::srgb_u8(0, 108, 150)),
            ChildOf(root),
        ))
        .id();
    world.insert_resource(Screen {
        launched: Instant::now(),
        camera,
        root,
        label,
        indicator,
        frames: 0,
        settling: false,
        failed: None,
        started: Instant::now(),
        weather_camera: None,
        upscaling: None,
    });
    reset_keys(world);
}

pub fn scene_ready(world: &mut World) {
    world.remove_resource::<Joining>();
    world.resource::<Ready>().reset();
    let label = {
        let mut screen = world.resource_mut::<Screen>();
        screen.frames = 0;
        screen.settling = true;
        screen.started = Instant::now();
        screen.label
    };
    world.get_mut::<Text>(label).unwrap().0 = "Preparing graphics...".into();
    // Cameras sharing a target must agree on its multisampled attachments.
    if crate::render_shared::active(world) {
        let camera = world.resource::<Screen>().camera;
        let samples = world.resource::<crate::graphics::Settings>().msaa_samples;
        world.entity_mut(camera).insert(Msaa::from_samples(samples));
    }
}

/// Queue both fog specializations using the actual scene and render target.
/// The normal camera overwrites this earlier view behind the loading overlay.
pub fn prepare_weather(world: &mut World) {
    let Some(existing) = world.get_resource::<Screen>().map(|s| s.weather_camera) else {
        return;
    };
    let Ok((
        (camera, target, transform, projection, tonemapping, msaa, fxaa, filtering),
        fog,
        prepass,
    )) = world
        .query_filtered::<(
            &Camera,
            &RenderTarget,
            &Transform,
            &Projection,
            &Tonemapping,
            &Msaa,
            &bevy_anti_alias::fxaa::Fxaa,
            &ShadowFilteringMethod,
            Has<DistanceFog>,
            Has<DepthPrepass>,
        ), With<crate::render_shared::FollowCamera>>()
        .single(world)
        .map(
            |(camera, target, transform, projection, tone, msaa, fxaa, filtering, fog, prepass)| {
                let mut camera = camera.clone();
                camera.order = camera.order.saturating_sub(1);
                (
                    (
                        camera,
                        target.clone(),
                        *transform,
                        projection.clone(),
                        *tone,
                        *msaa,
                        fxaa.clone(),
                        *filtering,
                    ),
                    fog,
                    prepass,
                )
            },
        )
    else {
        return;
    };
    let entity = existing.unwrap_or_else(|| {
        let entity = world.spawn(Camera3d::default()).id();
        world.resource_mut::<Screen>().weather_camera = Some(entity);
        entity
    });
    let mut view = world.entity_mut(entity);
    view.insert((
        camera,
        target,
        transform,
        projection,
        tonemapping,
        msaa,
        fxaa,
        filtering,
    ));
    if fog {
        view.remove::<DistanceFog>();
    } else {
        view.insert(DistanceFog::default());
    }
    // The prepass changes main-pass specializations too; warm the same variant.
    if prepass {
        view.insert(DepthPrepass);
    } else {
        view.remove::<DepthPrepass>();
    }
}

pub fn fail(world: &mut World, error: &str) {
    let (label, indicator) = {
        let mut screen = world.resource_mut::<Screen>();
        screen.failed = Some(Instant::now());
        (screen.label, screen.indicator)
    };
    world.get_mut::<Text>(label).unwrap().0 = error.into();
    world.get_mut::<Text>(indicator).unwrap().0 =
        "Closes automatically after 10 seconds. Press Escape to close now.".into();
}

fn update(world: &mut World) {
    update_at(world, Instant::now());
}

fn update_at(world: &mut World, now: Instant) {
    let Some(mut screen) = world.get_resource_mut::<Screen>() else {
        return;
    };
    screen.frames += 1;
    let failed = screen.failed.is_some();
    let expired = screen
        .failed
        .is_some_and(|at| now.saturating_duration_since(at) >= ERROR_TIMEOUT);
    let indicator = screen.indicator;
    let label = screen.label;
    let dots = (screen.started.elapsed().as_millis() / 300 % 4) as usize;
    if !failed {
        // The AI probe is the one long step that would otherwise look like
        // a stall.
        let step = if reverserally_engine::ai_probe::running() {
            "Calibrating AI"
        } else {
            "Loading"
        };
        world.get_mut::<Text>(indicator).unwrap().0 = format!("{step}{}", ".".repeat(dots));
    }
    let upscaling = (!failed)
        .then(reverserally_engine::terrain_materials::loading_progress)
        .flatten();
    let shown = world.resource::<Screen>().upscaling.is_some();
    if let Some(progress) = upscaling {
        if !shown {
            let previous = std::mem::replace(
                &mut world.get_mut::<Text>(label).unwrap().0,
                UPSCALING.into(),
            );
            world.resource_mut::<Screen>().upscaling = Some(previous);
        }
        if world
            .get_resource::<ButtonInput<Key>>()
            .is_some_and(|keys| keys.just_pressed(Key::Escape))
        {
            reverserally_engine::terrain_materials::skip_loading_preparation(Duration::ZERO);
        }
        world.get_mut::<Text>(indicator).unwrap().0 =
            format!("{progress}\nEsc: skip upscaling for this session");
    } else if shown && !failed {
        let previous = world.resource_mut::<Screen>().upscaling.take().unwrap();
        world.get_mut::<Text>(label).unwrap().0 = previous;
    } else if let Some(joining) = world.get_resource::<Joining>() {
        if world
            .get_resource::<ButtonInput<Key>>()
            .is_some_and(|keys| keys.just_pressed(Key::Escape))
        {
            joining.0.cancel();
        }
        let text = joining.0.label();
        world.get_mut::<Text>(label).unwrap().0 = text.into();
        world.get_mut::<Text>(indicator).unwrap().0 = "Esc: cancel and return to menu".into();
    }
    let closes = world
        .get_resource_mut::<Messages<WindowCloseRequested>>()
        .is_some_and(|mut messages| messages.drain().next().is_some());
    let escape = failed
        && world
            .get_resource::<ButtonInput<Key>>()
            .is_some_and(|keys| keys.just_pressed(Key::Escape));
    if closes || escape || expired {
        // Kill a running upscaler before the process exits under it.
        reverserally_engine::terrain_materials::skip_loading_preparation(Duration::from_secs(2));
        world
            .resource_mut::<Messages<AppExit>>()
            .write(AppExit::Success);
    }
    reset_keys(world);
}

fn finish(world: &mut World) {
    let Some(screen) = world.get_resource::<Screen>() else {
        return;
    };
    if !screen.settling || screen.failed.is_some() {
        return;
    }
    // Slow shader compilation must never release the race or reveal missing terrain.
    if screen.frames >= 8 && world.resource::<Ready>().idle_frames() >= 3 {
        eprintln!(
            "Loading ready in {:.3} seconds",
            screen.launched.elapsed().as_secs_f64()
        );
        clear(world);
        (crate::hooks::RenderHooks::get(world).reset_loading_clock)(world);
        if !crate::render_shared::active(world) {
            world.insert_resource(crate::menu_shared::idle_updates());
        }
    }
}

fn reset_keys(world: &mut World) {
    if let Some(mut keys) = world.get_resource_mut::<ButtonInput<Key>>() {
        keys.reset_all();
    }
    if let Some(mut keys) = world.get_resource_mut::<ButtonInput<KeyCode>>() {
        keys.reset_all();
    }
    if let Some(mut keys) = world.get_resource_mut::<ButtonInput<MouseButton>>() {
        keys.reset_all();
    }
}

pub fn clear(world: &mut World) {
    world.remove_resource::<Joining>();
    if let Some(screen) = world.remove_resource::<Screen>() {
        if let Some(camera) = screen.weather_camera {
            world.despawn(camera);
        }
        world.despawn(screen.root);
        world.despawn(screen.camera);
    }
    reset_keys(world);
}

pub fn complete_for_test(world: &mut World) {
    if let Some(mut screen) = world.get_resource_mut::<Screen>() {
        screen.frames = 2;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escape_cancels_join_and_screen_cleanup_cancels_detached_worker() {
        let mut world = world();
        begin(&mut world, "Joining");
        let progress = reverserally_net::lan::private::Progress::default();
        joining(&mut world, progress.clone());
        progress.set(1);
        update(&mut world);
        let label = world.resource::<Screen>().label;
        assert_eq!(world.get::<Text>(label).unwrap().0, progress.label());
        world.resource_mut::<ButtonInput<Key>>().press(Key::Escape);
        update(&mut world);
        assert!(join_cancelled(&world));
        assert!(world.resource::<Messages<AppExit>>().is_empty());
        clear(&mut world);
        let another = reverserally_net::lan::private::Progress::default();
        joining(&mut world, another.clone());
        clear(&mut world);
        assert!(another.check().is_err());
    }

    fn world() -> World {
        let mut world = World::new();
        world.init_resource::<ButtonInput<Key>>();
        world.init_resource::<ButtonInput<KeyCode>>();
        world.init_resource::<ButtonInput<MouseButton>>();
        world.init_resource::<Messages<WindowCloseRequested>>();
        world.init_resource::<Messages<AppExit>>();
        world.insert_resource(crate::hooks::RenderHooks::NONE);
        world
    }

    #[test]
    fn worker_wait_does_not_block_input_or_window_close() {
        let (release, wait) = mpsc::channel();
        let task = Task::spawn(move || {
            wait.recv()?;
            Ok(42)
        })
        .unwrap();
        let mut world = world();
        let underlying = world.spawn_empty().id();
        begin(&mut world, "Preparing track and drivers...");
        world.resource_mut::<ButtonInput<Key>>().press(Key::Enter);
        world
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::ArrowUp);
        world
            .resource_mut::<ButtonInput<MouseButton>>()
            .press(MouseButton::Left);
        update(&mut world);
        assert!(task.poll().is_none());
        assert!(!idle(&world));
        assert!(
            world
                .resource::<ButtonInput<Key>>()
                .get_pressed()
                .next()
                .is_none()
        );
        assert!(
            world
                .resource::<ButtonInput<KeyCode>>()
                .get_pressed()
                .next()
                .is_none()
        );
        assert!(
            world
                .resource::<ButtonInput<MouseButton>>()
                .get_pressed()
                .next()
                .is_none()
        );
        world
            .resource_mut::<Messages<WindowCloseRequested>>()
            .write(WindowCloseRequested { window: underlying });
        update(&mut world);
        assert!(!world.resource::<Messages<AppExit>>().is_empty());
        release.send(()).unwrap();
        let deadline = Instant::now() + std::time::Duration::from_secs(5);
        loop {
            if let Some(result) = task.poll() {
                assert_eq!(result.unwrap(), 42);
                break;
            }
            assert!(Instant::now() < deadline);
            std::thread::yield_now();
        }
        clear(&mut world);
        assert!(idle(&world));
        assert_eq!(
            world
                .query::<Entity>()
                .iter(&world)
                .filter(|&entity| world
                    .get::<bevy::ecs::resource::IsResource>(entity)
                    .is_none())
                .count(),
            1
        );
        assert!(world.get_entity(underlying).is_ok());
    }

    #[test]
    fn failed_direct_load_keeps_error_visible_and_allows_early_escape() {
        let mut world = world();
        begin(&mut world, "Opening replay...");
        fail(&mut world, "Cannot open replay: missing file");
        world.resource::<Ready>().0.store(100, Ordering::Relaxed);
        for _ in 0..10 {
            update(&mut world);
            finish(&mut world);
        }
        assert!(!idle(&world));
        assert!(
            world
                .query::<&Text>()
                .iter(&world)
                .any(|text| text.0.contains("missing file"))
        );
        world.resource_mut::<ButtonInput<Key>>().press(Key::Escape);
        update(&mut world);
        assert!(!world.resource::<Messages<AppExit>>().is_empty());
    }

    #[test]
    #[ignore = "requires a GPU; captures the startup error and checks its timeout"]
    fn offscreen_loading_error_timeout() {
        use bevy::render::{
            render_resource::TextureFormat,
            view::screenshot::{Screenshot, save_to_disk},
        };
        let output = std::path::PathBuf::from(
            std::env::var_os("REVERSERALLY_LOADING_ERROR_QA_OUTPUT")
                .expect("set a fresh error capture directory"),
        );
        std::fs::create_dir_all(&output).unwrap();
        let path = output.join("startup-error.png");
        assert!(!path.exists());
        let mut app = App::new();
        app.add_plugins(
            reverserally_visual::graphics_plugins::GraphicsPlugins
                .build()
                .disable::<bevy::winit::WinitPlugin>()
                .disable::<bevy::render::pipelined_rendering::PipelinedRenderingPlugin>()
                .set(WindowPlugin {
                    primary_window: None,
                    ..default()
                }),
        );
        crate::ui_font::configure(&mut app);
        app.add_plugins(Plugin);
        app.world_mut().spawn(Window {
            resolution: (1280, 800).into(),
            ..default()
        });
        app.finish();
        app.cleanup();
        begin(app.world_mut(), "Preparing track and drivers...");
        let image = app
            .world_mut()
            .resource_mut::<Assets<Image>>()
            .add(Image::new_target_texture(
                1280,
                800,
                TextureFormat::Rgba8UnormSrgb,
                None,
            ));
        let camera = app.world().resource::<Screen>().camera;
        app.world_mut()
            .entity_mut(camera)
            .insert(RenderTarget::Image(image.clone().into()));
        for _ in 0..30 {
            app.update();
        }
        fail(
            app.world_mut(),
            "Cannot start driving: Scripted mode requires --scenario or --resume-checkpoint",
        );
        app.world_mut()
            .spawn(Screenshot::image(image))
            .observe(save_to_disk(path.clone()));
        for _ in 0..100 {
            app.update();
            if path.exists() {
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(path.exists());
        app.world_mut().resource_mut::<Messages<AppExit>>().clear();
        let at = app.world().resource::<Screen>().failed.unwrap();
        update_at(app.world_mut(), at + ERROR_TIMEOUT);
        assert!(!app.world().resource::<Messages<AppExit>>().is_empty());
        assert!(
            !app.world()
                .contains_non_send::<crate::simulation::Simulation>()
        );
        eprintln!("Startup error capture: {}", path.display());
    }
}
