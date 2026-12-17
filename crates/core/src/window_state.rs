//! Remember the single native window; geometry never enters the simulation.
use crate::options_state::Editor;
use crate::{Args, Mode};
use bevy::{
    camera::CameraUpdateSystems,
    ecs::system::NonSendMarker,
    input::{InputSystems, keyboard::Key},
    prelude::*,
    render::{Render, RenderApp, RenderSystems, view::ExtractedWindows},
    window::{
        ExitSystems, MonitorSelection, PresentMode, VideoModeSelection, WindowMode, WindowResized,
    },
    winit::WINIT_WINDOWS,
};
use reverserally_engine::settings::WindowMode as ModeSetting;
use serde_json::{Value, json};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

fn native_mode(mode: ModeSetting, monitor: MonitorSelection) -> WindowMode {
    match mode {
        ModeSetting::Windowed => WindowMode::Windowed,
        ModeSetting::WindowedFullscreen => WindowMode::BorderlessFullscreen(monitor),
        ModeSetting::Fullscreen => WindowMode::Fullscreen(monitor, VideoModeSelection::Current),
    }
}

/// Wayland app ID and X11 WM_CLASS, stable for compositor window rules.
pub const APP_ID: &str = "reverserally";

pub fn initial_window(args: &Args, title: &str, present_mode: PresentMode) -> Window {
    let mut window = Window {
        title: title.into(),
        name: Some(APP_ID.into()),
        resolution: (args.window_size[0], args.window_size[1]).into(),
        // Benchmarks use the saved mode like play; scripted captures keep a
        // fixed-size window.
        mode: if args.mode == Mode::Interactive {
            // Creating DX12's first swap chain in exclusive fullscreen can fail.
            // Keep the monitor-sized window borderless until the renderer
            // presents, then apply the saved mode.
            let mode = if cfg!(windows) && args.preferences.window.mode == ModeSetting::Fullscreen {
                ModeSetting::WindowedFullscreen
            } else {
                args.preferences.window.mode
            };
            // A new window has no current monitor yet.
            native_mode(mode, MonitorSelection::Primary)
        } else {
            WindowMode::Windowed
        },
        present_mode,
        ..default()
    };
    window.set_maximized(
        args.mode == Mode::Interactive
            && args.benchmark.is_none()
            && window.mode == WindowMode::Windowed
            && args.preferences.window.maximized,
    );
    window
}

/// Vsync uses FifoRelaxed where the driver offers it, so a late frame is shown
/// when ready instead of a whole refresh later; elsewhere it falls back to Fifo.
pub fn driving_present_mode(vsync: bool) -> PresentMode {
    if vsync {
        PresentMode::AutoVsync
    } else {
        PresentMode::AutoNoVsync
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Sample {
    resolution: [u32; 2],
    maximized: bool,
    minimized: bool,
}

#[derive(Resource, Default)]
struct Observed(Option<Sample>);

#[derive(Resource, Default)]
struct Restoring(Option<bool>);

#[derive(Resource, Clone, Default)]
struct SurfacePresented(Arc<AtomicBool>);

impl Observed {
    fn update(&mut self, sample: Sample) -> Vec<(&'static str, Value)> {
        if sample.minimized {
            return vec![];
        }
        let previous = self.0.replace(sample);
        let Some(previous) = previous else {
            return vec![];
        };
        let mut edits = Vec::new();
        if previous.maximized != sample.maximized {
            edits.push(("/window/maximized", json!(sample.maximized)));
        }
        if !previous.maximized
            && sample.maximized
            && previous.resolution.iter().all(|v| (320..=7680).contains(v))
        {
            edits.push(("/window/resolution", json!(previous.resolution)));
        }
        if !sample.maximized
            && previous.resolution != sample.resolution
            && sample.resolution.iter().all(|v| (320..=7680).contains(v))
        {
            edits.push(("/window/resolution", json!(sample.resolution)));
        }
        edits
    }
}

pub fn configure(app: &mut App) {
    if cfg!(windows) {
        app.add_systems(Startup, queue_saved_fullscreen);
        let presented = SurfacePresented::default();
        if let Some(render) = app.get_sub_app_mut(RenderApp) {
            render
                .insert_resource(presented.clone())
                .add_systems(Render, surface_presented.in_set(RenderSystems::Cleanup));
            app.insert_resource(presented);
        }
    }
    #[cfg(windows)]
    app.add_systems(PostUpdate, set_window_icon);
    app.init_resource::<Observed>()
        .init_resource::<Restoring>()
        .init_resource::<ButtonInput<KeyCode>>()
        .init_resource::<ButtonInput<Key>>()
        .init_resource::<UiScale>()
        .add_message::<AppExit>()
        .add_message::<WindowResized>()
        // Overlay geometry reads UiScale in Update. Refresh again below after
        // saved window-size edits, before Bevy lays out this frame's UI.
        .add_systems(
            PreUpdate,
            (toggle_fullscreen, scale_ui).chain().after(InputSystems),
        )
        .add_systems(
            PostUpdate,
            (observe.run_if(crate::quit::inactive), apply_mode, scale_ui)
                .chain()
                .before(CameraUpdateSystems)
                .before(bevy::ui::UiSystems::Layout),
        )
        .add_systems(
            Last,
            flush.after(crate::quit::drain_saves).before(ExitSystems),
        );
}

/// Loading, menus and race overlays share one logical canvas, including the
/// first layout beneath the startup loading screen. OS DPI applies separately.
pub fn scale_ui(window: Single<&Window>, mut scale: ResMut<UiScale>) {
    let size = window.size();
    if size.x > 0. && size.y > 0. {
        let next = (size.x / 1100.).min(size.y / 800.);
        if scale.0 != next {
            scale.0 = next;
        }
    }
}

fn queue_saved_fullscreen(mut editor: ResMut<Editor>) {
    if editor.effective.as_ref().is_some_and(|args| {
        args.mode == Mode::Interactive && args.preferences.window.mode == ModeSetting::Fullscreen
    }) {
        editor.window_mode_request = Some(ModeSetting::Fullscreen);
    }
}

fn surface_presented(windows: Res<ExtractedWindows>, presented: Res<SurfacePresented>) {
    if !presented.0.load(Ordering::Acquire)
        && windows
            .primary
            .and_then(|entity| windows.get(&entity))
            .is_some_and(|window| {
                // render_system leaves the acquired view in place after taking
                // and presenting its texture. Offscreen warmup is not enough.
                window.swap_chain_texture_view.is_some() && window.swap_chain_texture.is_none()
            })
    {
        presented.0.store(true, Ordering::Release);
    }
}

pub fn toggle_fullscreen(
    windows: Query<&Window>,
    mut physical: ResMut<ButtonInput<KeyCode>>,
    mut logical: ResMut<ButtonInput<Key>>,
    mut editor: ResMut<Editor>,
    mut consumed: Local<bool>,
) {
    let Some(window) = windows.iter().next() else {
        return;
    };
    if !window.focused
        || !editor
            .effective
            .as_ref()
            .is_some_and(|args| args.mode == Mode::Interactive && args.benchmark.is_none())
    {
        *consumed = false;
        return;
    }
    if physical.any_just_released([KeyCode::Enter, KeyCode::NumpadEnter]) {
        *consumed = false;
    }
    let alt = physical.any_pressed([KeyCode::AltLeft, KeyCode::AltRight]);
    if !editor.android_app()
        && alt
        && physical.any_just_pressed([KeyCode::Enter, KeyCode::NumpadEnter])
    {
        let mode = if window.mode == WindowMode::Windowed {
            ModeSetting::WindowedFullscreen
        } else {
            ModeSetting::Windowed
        };
        editor.window_mode_request = Some(mode);
        editor.remember_window_value("/window/mode", json!(mode));
        *consumed = true;
    }
    // Keep held state for repeat suppression, but reserve Enter for this chord.
    // Continue consuming repeats if Alt is released before Enter.
    if alt || *consumed {
        physical.clear_just_pressed(KeyCode::Enter);
        physical.clear_just_pressed(KeyCode::NumpadEnter);
        logical.clear_just_pressed(Key::Enter);
    }
    if !physical.any_pressed([KeyCode::Enter, KeyCode::NumpadEnter]) {
        *consumed = false;
    }
}

fn apply_mode(
    mut windows: Query<&mut Window>,
    mut editor: ResMut<Editor>,
    mut observed: ResMut<Observed>,
    mut restoring: ResMut<Restoring>,
    presented: Option<Res<SurfacePresented>>,
) {
    let Some(mut window) = windows.iter_mut().next() else {
        return;
    };
    let Some(mode) = editor.window_mode_request else {
        return;
    };
    if mode == ModeSetting::Fullscreen
        && presented.is_some_and(|presented| !presented.0.load(Ordering::Acquire))
    {
        return;
    }
    editor.window_mode_request = None;
    let mode = native_mode(mode, MonitorSelection::Current);
    if window.mode == mode {
        return;
    }
    window.mode = mode;
    // Never compare fullscreen geometry with the last restored window sample.
    observed.0 = None;
    restoring.0 = None;
    if mode == WindowMode::Windowed {
        let maximized = editor.saved.window.maximized;
        window.set_maximized(maximized);
        editor.window_resolution_request = Some(editor.saved.window.resolution);
        restoring.0 = Some(maximized);
    }
}

#[cfg(windows)]
fn set_window_icon(
    windows: Query<Entity, With<Window>>,
    mut configured: Local<std::collections::HashMap<Entity, f64>>,
    _main_thread: NonSendMarker,
) {
    use winit::{
        dpi::PhysicalSize,
        platform::windows::{IconExtWindows, WindowExtWindows},
        window::Icon,
    };

    configured.retain(|entity, _| windows.contains(*entity));
    WINIT_WINDOWS.with_borrow(|native_windows| {
        for entity in &windows {
            let Some(window) = native_windows.get_window(entity) else {
                continue;
            };
            // Resource 1 is the multi-size icon embedded by build.rs. Windows
            // picks the appropriate image for the current display scale.
            let scale = window.scale_factor();
            if configured.get(&entity) == Some(&scale) {
                continue;
            }
            let small = (16.0 * scale).round() as u32;
            let large = (32.0 * scale).round() as u32;
            let title_icon = Icon::from_resource(1, Some(PhysicalSize::new(small, small)))
                .expect("embedded Windows title-bar icon");
            let taskbar_icon = Icon::from_resource(1, Some(PhysicalSize::new(large, large)))
                .expect("embedded Windows taskbar icon");
            window.set_window_icon(Some(title_icon));
            window.set_taskbar_icon(Some(taskbar_icon));
            configured.insert(entity, scale);
        }
    });
}

fn observe(
    mut windows: Query<(Entity, &mut Window)>,
    mut editor: ResMut<Editor>,
    mut observed: ResMut<Observed>,
    mut restoring: ResMut<Restoring>,
    mut resized: MessageWriter<WindowResized>,
    _main_thread: NonSendMarker,
    benchmark: Option<Res<crate::benchmark::Run>>,
) {
    if editor.android_app() {
        return;
    }
    let Some((entity, mut window)) = windows.iter_mut().next() else {
        return;
    };
    if window.mode != WindowMode::Windowed {
        return;
    }
    let sample = WINIT_WINDOWS.with_borrow(|windows| {
        let native = windows.get_window(entity)?;
        if native.fullscreen().is_some() {
            return None;
        }
        let size = native.inner_size();
        let scale = native.scale_factor();
        Some(Sample {
            resolution: [
                (f64::from(size.width) / scale).round() as u32,
                (f64::from(size.height) / scale).round() as u32,
            ],
            maximized: native.is_maximized(),
            minimized: native.is_minimized().unwrap_or(false),
        })
    });
    if let Some(maximized) = restoring.0 {
        if sample.is_some_and(|s| s.minimized || s.maximized != maximized)
            || (sample.is_none() && WINIT_WINDOWS.with_borrow(|w| w.get_window(entity).is_some()))
        {
            return;
        }
        restoring.0 = None;
    }
    // Keep a selected restored size pending while the window is maximised.
    let apply_size = sample.is_none_or(|s| !s.maximized && !s.minimized)
        && editor.window_resolution_request.is_some();
    if apply_size {
        let [width, height] = editor.window_resolution_request.take().unwrap();
        window.resolution.set(width as f32, height as f32);
        // Winit reports programmatic resizes in Last, after camera updates. Notify
        // cameras now so their depth targets match the window extracted this frame.
        resized.write(WindowResized {
            window: entity,
            width: window.width(),
            height: window.height(),
        });
    }
    if editor.remembers_window()
        && let Some(sample) = sample
        && benchmark.is_none()
    {
        for (pointer, value) in observed.update(sample) {
            // Resizing from Save is applied to the backend after this schedule.
            if !(pointer == "/window/resolution"
                && (apply_size || editor.window_resolution_request.is_some()))
            {
                editor.remember_window_value(pointer, value);
            }
        }
    }
    if apply_size {
        // The sample predates the programmatic resize. Retain maximisation edits
        // above, then establish a fresh size baseline after the backend applies it.
        observed.0 = None;
    }
}

fn flush(mut exits: MessageReader<AppExit>, mut editor: ResMut<Editor>) {
    if exits.read().next().is_some() {
        editor.flush_window_state();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn startup_modes_follow_saved_mode_except_scripted_captures() {
        use clap::Parser;
        let mut args = Args::parse_from(["game"]);
        for mode in [
            ModeSetting::Windowed,
            ModeSetting::WindowedFullscreen,
            ModeSetting::Fullscreen,
        ] {
            args.preferences.window.mode = mode;
            args.preferences.window.maximized = true;
            args.mode = Mode::Interactive;
            let mut window = initial_window(&args, "test", PresentMode::Fifo);
            // Compositor rules match the Wayland app ID / X11 WM_CLASS.
            assert_eq!(window.name.as_deref(), Some(APP_ID));
            assert_eq!(
                window.mode,
                match mode {
                    ModeSetting::Windowed => WindowMode::Windowed,
                    ModeSetting::WindowedFullscreen => {
                        WindowMode::BorderlessFullscreen(MonitorSelection::Primary)
                    }
                    ModeSetting::Fullscreen if cfg!(windows) => {
                        WindowMode::BorderlessFullscreen(MonitorSelection::Primary)
                    }
                    ModeSetting::Fullscreen => {
                        native_mode(mode, MonitorSelection::Primary)
                    }
                }
            );
            assert_eq!(
                window.internal.take_maximize_request(),
                Some(mode == ModeSetting::Windowed)
            );
            let interactive = window.mode;
            args.mode = Mode::Scripted;
            let mut window = initial_window(&args, "test", PresentMode::Fifo);
            assert_eq!(window.mode, WindowMode::Windowed);
            assert_eq!(window.internal.take_maximize_request(), Some(false));
            args.mode = Mode::Interactive;
            args.benchmark = Some(6);
            let mut window = initial_window(&args, "test", PresentMode::Fifo);
            // Benchmarks follow the saved mode but never restore maximization.
            assert_eq!(window.mode, interactive);
            assert_eq!(window.internal.take_maximize_request(), Some(false));
            args.benchmark = None;
        }
    }

    #[test]
    fn alt_enter_reserves_confirmation_and_toggles_once_per_press() {
        use bevy::input::{ButtonState, InputPlugin, keyboard::KeyboardInput};
        use clap::Parser;
        let args = Args::parse_from(["game"]);
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, InputPlugin))
            .insert_resource(Editor::new(&args).unwrap());
        configure(&mut app);
        let entity = app.world_mut().spawn(Window::default()).id();
        let send = |app: &mut App, key_code, logical_key, state, repeat| {
            app.world_mut().write_message(KeyboardInput {
                key_code,
                logical_key,
                state,
                repeat,
                text: None,
                window: entity,
            });
        };
        app.update();
        for alt in [KeyCode::AltLeft, KeyCode::AltRight] {
            for enter in [KeyCode::Enter, KeyCode::NumpadEnter] {
                send(&mut app, alt, Key::Alt, ButtonState::Pressed, false);
                send(&mut app, enter, Key::Enter, ButtonState::Pressed, false);
                app.update();
                assert_eq!(
                    app.world().get::<Window>(entity).unwrap().mode,
                    native_mode(ModeSetting::WindowedFullscreen, MonitorSelection::Current)
                );
                assert!(
                    !app.world()
                        .resource::<ButtonInput<Key>>()
                        .just_pressed(Key::Enter)
                );
                assert!(
                    !app.world()
                        .resource::<ButtonInput<KeyCode>>()
                        .just_pressed(enter)
                );
                assert_eq!(
                    app.world().resource::<Editor>().saved.window.resolution,
                    [1280, 800]
                );
                send(&mut app, enter, Key::Enter, ButtonState::Pressed, true);
                app.update();
                assert_ne!(
                    app.world().get::<Window>(entity).unwrap().mode,
                    WindowMode::Windowed
                );
                send(&mut app, enter, Key::Enter, ButtonState::Released, false);
                app.update();
                send(&mut app, enter, Key::Enter, ButtonState::Pressed, false);
                app.update();
                assert_eq!(
                    app.world().get::<Window>(entity).unwrap().mode,
                    WindowMode::Windowed
                );
                send(&mut app, enter, Key::Enter, ButtonState::Released, false);
                send(&mut app, alt, Key::Alt, ButtonState::Released, false);
                app.update();
            }
        }
        // Text editors clear logical state. Repeats still belong to the chord
        // when the modifier is released before Enter.
        send(
            &mut app,
            KeyCode::AltLeft,
            Key::Alt,
            ButtonState::Pressed,
            false,
        );
        send(
            &mut app,
            KeyCode::Enter,
            Key::Enter,
            ButtonState::Pressed,
            false,
        );
        app.update();
        send(
            &mut app,
            KeyCode::AltLeft,
            Key::Alt,
            ButtonState::Released,
            false,
        );
        app.world_mut()
            .resource_mut::<ButtonInput<Key>>()
            .reset_all();
        send(
            &mut app,
            KeyCode::Enter,
            Key::Enter,
            ButtonState::Pressed,
            true,
        );
        app.update();
        assert!(
            !app.world()
                .resource::<ButtonInput<Key>>()
                .just_pressed(Key::Enter)
        );
        send(
            &mut app,
            KeyCode::Enter,
            Key::Enter,
            ButtonState::Released,
            false,
        );
        app.update();
        app.world_mut().resource_mut::<Editor>().window_mode_request = Some(ModeSetting::Windowed);
        app.update();
        // Plain Enter remains available to menus and replay controls.
        send(
            &mut app,
            KeyCode::Enter,
            Key::Enter,
            ButtonState::Pressed,
            false,
        );
        app.update();
        assert!(
            app.world()
                .resource::<ButtonInput<Key>>()
                .just_pressed(Key::Enter)
        );
        send(
            &mut app,
            KeyCode::Enter,
            Key::Enter,
            ButtonState::Released,
            false,
        );
        app.update();
        // The shortcut also leaves exclusive fullscreen for an ordinary window.
        app.world_mut().get_mut::<Window>(entity).unwrap().mode =
            native_mode(ModeSetting::Fullscreen, MonitorSelection::Current);
        send(
            &mut app,
            KeyCode::AltLeft,
            Key::Alt,
            ButtonState::Pressed,
            false,
        );
        send(
            &mut app,
            KeyCode::Enter,
            Key::Enter,
            ButtonState::Pressed,
            false,
        );
        app.update();
        assert_eq!(
            app.world().get::<Window>(entity).unwrap().mode,
            WindowMode::Windowed
        );
        for (mode, focused, benchmark, android) in [
            (Mode::Scripted, true, None, false),
            (Mode::Interactive, false, None, false),
            (Mode::Interactive, true, Some(6), false),
            (Mode::Interactive, true, None, true),
        ] {
            send(
                &mut app,
                KeyCode::Enter,
                Key::Enter,
                ButtonState::Released,
                false,
            );
            app.update();
            {
                let mut editor = app.world_mut().resource_mut::<Editor>();
                let args = editor.effective.as_mut().unwrap();
                args.mode = mode;
                args.benchmark = benchmark;
                args.android_app = android;
            }
            app.world_mut().get_mut::<Window>(entity).unwrap().focused = focused;
            send(
                &mut app,
                KeyCode::Enter,
                Key::Enter,
                ButtonState::Pressed,
                false,
            );
            app.update();
            assert_eq!(
                app.world().get::<Window>(entity).unwrap().mode,
                WindowMode::Windowed
            );
            if android {
                assert!(
                    !app.world()
                        .resource::<ButtonInput<Key>>()
                        .just_pressed(Key::Enter)
                );
                assert!(
                    app.world()
                        .resource::<Editor>()
                        .window_mode_request
                        .is_none()
                );
            }
        }
    }

    #[test]
    #[ignore = "opens a temporary native window and requires a GPU for persistence QA"]
    fn native_maximize_restore_resize_and_exit_remember_state() {
        check_native_window_state(ModeSetting::Windowed);
    }

    #[test]
    #[ignore = "opens a rendered native window in saved exclusive fullscreen"]
    fn native_saved_fullscreen_startup_and_restore_remember_state() {
        check_native_window_state(ModeSetting::Fullscreen);
    }

    #[test]
    #[ignore = "opens a rendered native window in saved borderless fullscreen"]
    fn native_saved_borderless_startup_and_restore_remember_state() {
        check_native_window_state(ModeSetting::WindowedFullscreen);
    }

    fn check_native_window_state(startup_mode: ModeSetting) {
        use bevy::{
            window::{ExitCondition, WindowPlugin},
            winit::{UpdateMode, WinitPlugin, WinitSettings},
        };
        use clap::Parser;
        let root =
            std::path::PathBuf::from(concat!(env!("GAME_ROOT"), "/output/window-state-check"))
                .join(crate::menu_shared::stamp().to_string());
        let path = root.join("settings.json");
        let mut config = reverserally_engine::settings::load(&path, true).unwrap();
        config.window.resolution = [900, 600];
        config.window.maximized = true;
        config.window.mode = startup_mode;
        reverserally_engine::settings::save(&path, &config).unwrap();
        let mut args = Args::parse_from(["game"]);
        args.settings_file = Some(path.clone());
        args.window_size = config.window.resolution.to_vec();
        args.preferences = config;
        let mut app = App::new();
        app.add_plugins(
            reverserally_visual::graphics_plugins::GraphicsPlugins
                .build()
                .set(WindowPlugin {
                    primary_window: Some(initial_window(
                        &args,
                        "ReverseRally window state check",
                        PresentMode::AutoVsync,
                    )),
                    exit_condition: ExitCondition::DontExit,
                    close_when_requested: false,
                    ..default()
                })
                .set(WinitPlugin {
                    run_on_any_thread: true,
                }),
        )
        .insert_resource(WinitSettings {
            focused_mode: UpdateMode::Continuous,
            unfocused_mode: UpdateMode::Continuous,
        })
        .insert_resource(Editor::new(&args).unwrap());
        configure(&mut app);
        app.add_systems(Startup, |mut commands: Commands| {
            commands.spawn((Camera2d, Msaa::Off));
        });
        let started = std::time::Instant::now();
        let startup_path = path.clone();
        app.add_systems(
            Update,
            move |mut editor: ResMut<Editor>,
                  mut phase: Local<u8>,
                  mut startup_checked: Local<bool>,
                  mut windows: Query<(Entity, &mut Window)>,
                  mut exits: MessageWriter<AppExit>,
                  restoring: Res<Restoring>,
                  observed: Res<Observed>,
                  presented: Option<Res<SurfacePresented>>,
                  _main: NonSendMarker| {
                assert!(
                    started.elapsed().as_secs() < 15,
                    "native window state QA timed out in phase {}",
                    *phase
                );
                editor.poll_save();
                let Some((entity, mut window)) = windows.iter_mut().next() else {
                    return;
                };
                WINIT_WINDOWS.with_borrow(|windows| {
                    let Some(native) = windows.get_window(entity) else {
                        return;
                    };
                    if !*startup_checked {
                        let mode_matches = match startup_mode {
                            ModeSetting::Fullscreen => matches!(
                                native.fullscreen(),
                                Some(winit::window::Fullscreen::Exclusive(_))
                            ),
                            ModeSetting::WindowedFullscreen => matches!(
                                native.fullscreen(),
                                Some(winit::window::Fullscreen::Borderless(_))
                            ),
                            ModeSetting::Windowed => native.fullscreen().is_none(),
                        };
                        if !mode_matches
                            || editor.window_mode_request.is_some()
                            || presented
                                .as_ref()
                                .is_some_and(|ready| !ready.0.load(Ordering::Acquire))
                        {
                            return;
                        }
                        assert_eq!(
                            reverserally_engine::settings::read(&startup_path)
                                .unwrap()
                                .window
                                .mode,
                            startup_mode
                        );
                        *startup_checked = true;
                        editor.window_mode_request = Some(ModeSetting::Windowed);
                        editor.remember_window_value("/window/mode", json!("windowed"));
                        return;
                    }
                    let size = native.inner_size();
                    let scale = native.scale_factor();
                    let resolution = [
                        (f64::from(size.width) / scale).round() as u32,
                        (f64::from(size.height) / scale).round() as u32,
                    ];
                    match *phase {
                        0 if native.fullscreen().is_none() && native.is_maximized() => {
                            assert_eq!(editor.saved.window.resolution, [900, 600]);
                            editor
                                .set_value("/window/resolution", json!([1000, 650]))
                                .unwrap();
                            editor.save();
                            *phase = 1;
                        }
                        1 if native.is_maximized()
                            && editor.window_resolution_request == Some([1000, 650]) =>
                        {
                            native.set_maximized(false);
                            *phase = 2;
                        }
                        2 if !native.is_maximized() && resolution == [1000, 650] => {
                            window.resolution.set(1111., 777.);
                            *phase = 3;
                        }
                        3 if resolution == [1111, 777]
                            && editor.saved.window.resolution == [1111, 777]
                            && editor.window_state_saved() =>
                        {
                            native.set_maximized(true);
                            *phase = 4;
                        }
                        4 if native.is_maximized() => {
                            editor.window_mode_request = Some(ModeSetting::WindowedFullscreen);
                            editor.remember_window_value(
                                "/window/mode",
                                json!("windowed_fullscreen"),
                            );
                            *phase = 5;
                        }
                        5 if matches!(
                            native.fullscreen(),
                            Some(winit::window::Fullscreen::Borderless(_))
                        ) =>
                        {
                            assert_eq!(editor.saved.window.resolution, [1111, 777]);
                            assert!(editor.saved.window.maximized);
                            editor.window_mode_request = Some(ModeSetting::Windowed);
                            editor.remember_window_value("/window/mode", json!("windowed"));
                            *phase = 6;
                        }
                        6 if native.fullscreen().is_none()
                            && native.is_maximized()
                            && restoring.0.is_none() =>
                        {
                            assert_eq!(editor.saved.window.resolution, [1111, 777]);
                            native.set_maximized(false);
                            *phase = 7;
                        }
                        7 if native.fullscreen().is_none()
                            && !native.is_maximized()
                            && resolution == [1111, 777]
                            && !editor.saved.window.maximized =>
                        {
                            editor.window_mode_request = Some(ModeSetting::Fullscreen);
                            editor.remember_window_value("/window/mode", json!("fullscreen"));
                            *phase = 8;
                        }
                        8 if matches!(
                            native.fullscreen(),
                            Some(winit::window::Fullscreen::Exclusive(_))
                        ) =>
                        {
                            assert_eq!(editor.saved.window.resolution, [1111, 777]);
                            assert!(!editor.saved.window.maximized);
                            editor
                                .set_value("/window/resolution", json!([1000, 650]))
                                .unwrap();
                            editor.save();
                            *phase = 9;
                        }
                        9 if editor.window_resolution_request == Some([1000, 650]) => {
                            assert!(native.fullscreen().is_some());
                            editor.window_mode_request = Some(ModeSetting::Windowed);
                            editor.remember_window_value("/window/mode", json!("windowed"));
                            *phase = 10;
                        }
                        10 if native.fullscreen().is_none()
                            && resolution == [1000, 650]
                            && observed
                                .0
                                .is_some_and(|s| s.resolution == [1000, 650] && !s.maximized) =>
                        {
                            native.set_maximized(true);
                            *phase = 11;
                        }
                        11 if native.is_maximized() => {
                            // Exit before the debounce expires, exercising the final flush.
                            exits.write(AppExit::Success);
                            *phase = 12;
                        }
                        _ => {}
                    }
                });
            },
        );
        assert!(matches!(app.run(), AppExit::Success));
        let saved = reverserally_engine::settings::read(&path).unwrap();
        assert_eq!(saved.window.resolution, [1000, 650]);
        assert!(saved.window.maximized);
        assert_eq!(saved.window.mode, ModeSetting::Windowed);
        eprintln!("Native window state check: {}", path.display());
    }
}
