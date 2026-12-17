//! Desktop editor mode: track and car authoring in the game window.
//!
//! The menu stays loaded underneath and keeps its selection. A test drive is
//! an ordinary untracked Hotlap session that returns here with the documents,
//! undo histories, selection and camera intact. Only desktop graphics builds
//! include this crate, so it needs no `cfg(editor)` gates.
use bevy::prelude::*;
use std::path::PathBuf;

#[path = "editor_file_dialog.rs"]
pub mod file_dialog;

pub use reverserally_core::editor_handoff::{Leave, Request, Session};

/// What the menu and quit prompt call in this crate.
pub const HOOKS: reverserally_core::hooks::EditorHooks = reverserally_core::hooks::EditorHooks {
    open,
    resume,
    suspended,
    driving,
    intercept_quit,
};

/// The menu underneath, which inserts its hooks before the editor opens.
fn menu(world: &World) -> reverserally_core::hooks::MenuHooks {
    reverserally_core::hooks::MenuHooks::get(world).expect("the editor opens from the menu")
}

/// The editor owns the window and is not suspended for a test drive.
pub fn is_open(world: &World) -> bool {
    world
        .get_resource::<Session>()
        .is_some_and(|session| !session.suspended)
}

/// A test drive started from the editor is loading or running.
pub fn suspended(world: &World) -> bool {
    world
        .get_resource::<Session>()
        .is_some_and(|session| session.suspended)
}

/// Quitting during a test drive returns to the editor first, so unsaved
/// documents are confirmed there. Returns true when the request was taken.
pub fn intercept_quit(world: &mut World) -> bool {
    let Some(mut session) = world.get_resource_mut::<Session>() else {
        return false;
    };
    if !session.suspended {
        // The editor's own close handling owns window close requests.
        return true;
    }
    session.quit_after_drive = true;
    if reverserally_core::render_shared::active(world) {
        world.insert_resource(reverserally_core::menu_shared::ReturnToMenu);
    }
    true
}

pub use mode::*;

mod mode {
    use super::*;
    use crate::car_editor_ui::{self, CarEditor, Mode};
    use crate::editor_preview::{self, Preview};
    use crate::editor_ui::Editor;
    use bevy::{
        input::keyboard::Key,
        window::{WindowCloseRequested, WindowMode},
        winit::WinitSettings,
    };
    use bevy_egui::{
        EguiContextSettings, EguiGlobalSettings, EguiInput, EguiPlugin, EguiPrimaryContextPass,
        PrimaryEguiContext,
    };
    use reverserally_engine::settings::WindowMode as ModeSetting;

    pub fn configure(app: &mut App) {
        app.insert_resource(HOOKS);
        app.add_plugins(EguiPlugin {
            // Egui texture arrays lose the DX12 device at first presentation on
            // RX 6800. Use ordinary UI texture bindings across supported backends.
            bindless_mode_array_size: None,
        })
        .insert_resource(EguiGlobalSettings {
            auto_create_primary_context: false,
            ..default()
        })
        .add_plugins(editor_preview::overlay::Plugin)
        .add_systems(
            Update,
            (
                close_requests,
                file_dialog::poll,
                suspend_track_preview,
                editor_preview::update,
                car_editor_ui::preview::update,
            )
                .chain()
                .run_if(active),
        )
        .add_systems(PostUpdate, finish.run_if(resource_exists::<Session>))
        .add_systems(
            EguiPrimaryContextPass,
            (
                crate::editor_ui::ui.run_if(car_editor_ui::track_mode),
                car_editor_ui::ui.run_if(car_editor_ui::car_mode),
            )
                .run_if(active),
        );
    }

    /// Editor systems run only while it owns the window and nothing loads.
    pub fn active(world: &World) -> bool {
        is_open(world)
            && !reverserally_core::render_shared::active(world)
            && reverserally_core::loading::idle(world)
    }

    /// Open the editor over the menu, which keeps its state for the return.
    /// The editor reads the game's palette, folders and graphics settings.
    pub fn open(world: &mut World, request: Request, args: &reverserally_core::Args) {
        let car_pack = request
            .file
            .as_ref()
            .is_some_and(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("car")));
        let data = reverserally_engine::paths::data_directory(args.data_dir.as_deref())
            .inspect_err(|error| eprintln!("Editor cannot locate the data folder: {error:#}"))
            .unwrap_or_default();
        // Like the game, fall back to the shipped default palette.
        let palette = args
            .preview_palette()
            .or_else(|| {
                // This fails only without a data folder, which is reported above.
                args.palette_directories()
                    .ok()?
                    .into_iter()
                    .map(|root| root.join("RR/ReverseRally.pal"))
                    .find(|path| path.is_file())
            })
            .map(|p| p.to_string_lossy().into_owned());
        let folder = |primary: &PathBuf, others: &[PathBuf]| {
            std::iter::once(primary)
                .chain(others)
                .find(|path| path.is_dir())
                .cloned()
        };
        let (track, car) = if car_pack {
            (None, request.file)
        } else {
            (request.file, None)
        };
        let mut cars = CarEditor::new(
            palette.clone(),
            folder(&args.cars_dir, &args.additional_cars_dirs),
        );
        if let Some(path) = car {
            cars.open(path, request.car);
        }
        let mut session = Session::default();
        // Native file dialogs cannot appear over exclusive fullscreen.
        let exclusive = world
            .query::<&Window>()
            .iter(world)
            .next()
            .is_some_and(|w| matches!(w.mode, WindowMode::Fullscreen(..)));
        if exclusive
            && let Some(mut options) =
                world.get_resource_mut::<reverserally_core::options_state::Editor>()
        {
            options.window_mode_request = Some(ModeSetting::WindowedFullscreen);
            session.restore_fullscreen = true;
        }
        world.insert_resource(session);
        world.insert_resource(if car_pack { Mode::Car } else { Mode::Track });
        let mut editor = Editor::new(
            track,
            data,
            folder(&args.tracks_dir, &args.additional_tracks_dirs),
        );
        editor.car_dirs = std::iter::once(&args.cars_dir)
            .chain(&args.additional_cars_dirs)
            .filter(|path| path.is_dir())
            .cloned()
            .collect();
        world.insert_resource(editor);
        world.insert_resource(Preview::with_graphics(palette, args.graphics_settings()));
        world.insert_resource(cars);
        world.init_resource::<car_editor_ui::preview::CarPreview>();
        // Like the menu camera: the game's 2D passes expect single-sample targets.
        world.spawn((
            Camera2d,
            Msaa::Off,
            IsDefaultUiCamera,
            PrimaryEguiContext,
            EguiContextSettings::default(),
        ));
        setup_previews(world);
        enter_window(world);
    }

    fn setup_previews(world: &mut World) {
        use bevy::ecs::system::RunSystemOnce;
        editor_preview::setup(world);
        world
            .run_system_once(car_editor_ui::preview::setup)
            .expect("car preview resources");
    }

    fn enter_window(world: &mut World) {
        // A finished test drive leaves its track's car fill; previews have none.
        world.remove_resource::<reverserally_core::car_lighting::Cache>();
        world.insert_resource(ClearColor(Color::srgb_u8(22, 27, 33)));
        world.insert_resource(WinitSettings::game());
        world.resource_mut::<ButtonInput<KeyCode>>().reset_all();
        world.resource_mut::<ButtonInput<Key>>().reset_all();
    }

    /// Despawn editor-owned scenes; documents, histories, selection and camera
    /// poses stay in their resources.
    fn teardown_previews(world: &mut World) {
        world.resource_scope(|world, mut preview: Mut<Preview>| preview.teardown(world));
        world.resource_scope(
            |world, mut preview: Mut<car_editor_ui::preview::CarPreview>| preview.teardown(world),
        );
    }

    /// Close the editor and show the menu again, with its previous selection.
    fn close(world: &mut World) {
        teardown_previews(world);
        let wrote = world.resource::<Editor>().wrote || world.resource::<CarEditor>().wrote;
        let session = world.remove_resource::<Session>().unwrap_or_default();
        world.remove_resource::<Editor>();
        world.remove_resource::<CarEditor>();
        world.remove_resource::<Preview>();
        world.remove_resource::<car_editor_ui::preview::CarPreview>();
        world.remove_resource::<Mode>();
        let ui: Vec<_> = world
            .query_filtered::<Entity, With<PrimaryEguiContext>>()
            .iter(world)
            .collect();
        for entity in ui {
            world.despawn(entity);
        }
        // Restore only the borderless mode the editor chose; a player's own
        // Alt+Enter toggle meanwhile stands.
        let borderless = world
            .query::<&Window>()
            .iter(world)
            .next()
            .is_some_and(|w| matches!(w.mode, WindowMode::BorderlessFullscreen(_)));
        if session.restore_fullscreen
            && borderless
            && let Some(mut options) =
                world.get_resource_mut::<reverserally_core::options_state::Editor>()
        {
            options.window_mode_request = Some(ModeSetting::Fullscreen);
        }
        (menu(world).show)(world, wrote);
    }

    /// Hide the editor while a test drive loads and runs.
    pub fn suspend(world: &mut World) {
        teardown_previews(world);
        world.resource_mut::<Session>().suspended = true;
    }

    /// The test drive's race scene is ready: stop drawing and running the
    /// editor's UI, and leave the default UI camera to the race.
    pub fn driving(world: &mut World) {
        set_ui_camera(world, false);
        // The window was closed while the drive loaded: return at once.
        if world.resource::<Session>().quit_after_drive {
            world.insert_resource(reverserally_core::menu_shared::ReturnToMenu);
        }
    }

    fn set_ui_camera(world: &mut World, active: bool) {
        let cameras: Vec<_> = world
            .query_filtered::<Entity, With<PrimaryEguiContext>>()
            .iter(world)
            .collect();
        for entity in cameras {
            world.get_mut::<Camera>(entity).unwrap().is_active = active;
            // A skipped context runs no egui pass while driving.
            if let Some(mut settings) = world.get_mut::<EguiContextSettings>(entity) {
                settings.run_manually = !active;
            }
            if active {
                // Drop input queued while the context did not run.
                if let Some(mut input) = world.get_mut::<EguiInput>(entity) {
                    input.0 = default();
                }
                world.entity_mut(entity).insert(IsDefaultUiCamera);
            } else {
                world.entity_mut(entity).remove::<IsDefaultUiCamera>();
            }
        }
    }

    /// Return from a test drive, showing any loading, admission or driving error.
    pub fn resume(world: &mut World, error: Option<String>) {
        world.resource_mut::<Session>().suspended = false;
        set_ui_camera(world, true);
        setup_previews(world);
        enter_window(world);
        if let Some(message) = error {
            world.resource_mut::<CarEditor>().test_drive_failed(message);
        }
        if std::mem::take(&mut world.resource_mut::<Session>().quit_after_drive) {
            world.resource_mut::<Session>().leave = Some(Leave::Quit);
        }
    }

    /// Window close asks to quit through the editor's unsaved-change checks.
    fn close_requests(
        mut events: MessageReader<WindowCloseRequested>,
        mut session: ResMut<Session>,
    ) {
        if events.read().next().is_some() {
            session.leave = Some(Leave::Quit);
        }
    }

    /// Car mode shows its own offscreen preview; stop drawing the track scene.
    fn suspend_track_preview(mode: Res<Mode>, mut preview: ResMut<Preview>) {
        preview.suspended = *mode == Mode::Car;
    }

    /// Start leave requests, act on settled ones and start prepared test drives.
    pub fn finish(world: &mut World) {
        if !is_open(world) {
            return;
        }
        let busy = world.resource::<Editor>().busy() || world.resource::<CarEditor>().busy();
        if let Some(leave) = world.resource_mut::<Session>().leave.take()
            && !busy
        {
            // Car changes are confirmed first, then the track's.
            if world.resource_mut::<CarEditor>().request_leave(leave) {
                *world.resource_mut::<Mode>() = Mode::Track;
                world.resource_mut::<Editor>().request_leave(leave);
            } else {
                *world.resource_mut::<Mode>() = Mode::Car;
            }
        }
        if let Some(leave) = world.resource_mut::<Editor>().left.take() {
            match leave {
                Leave::Menu => close(world),
                Leave::Quit => {
                    if let Some(mut prompt) =
                        world.get_resource_mut::<reverserally_core::quit::Prompt>()
                    {
                        prompt.confirm();
                    } else {
                        world.write_message(AppExit::Success);
                    }
                }
            }
            return;
        }
        if busy {
            return;
        }
        let drive = world.resource_mut::<CarEditor>().take_test_drive();
        if let Some(drive) = drive {
            match (menu(world).start_test_drive)(world, drive.car, drive.track, drive.colors) {
                Ok(()) => suspend(world),
                Err(error) => world
                    .resource_mut::<CarEditor>()
                    .test_drive_failed(format!("Cannot start the test drive: {error:#}")),
            }
        }
    }
}
