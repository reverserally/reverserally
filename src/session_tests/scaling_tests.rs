use super::*;
use clap::Parser;

#[test]
#[ignore = "opens a native startup menu and requires a GPU"]
fn native_startup_keeps_menu_scale_and_settings_usable() {
    let fixture = session_tests::Fixture::new();
    let mut prepared = menu(&fixture);
    let args = prepared.preferences.as_mut().unwrap();
    let path = fixture.0.join("settings/settings.json");
    args.preferences = reverserally_game::settings::load(&path, true).unwrap();
    args.settings_file = Some(path);
    check_native_startup(prepared);
}

#[cfg(feature = "android-spike")]
#[test]
#[ignore = "opens a native startup menu and requires a GPU"]
fn native_android_empty_collection_menu_and_settings() {
    let fixture = crate::android::tests::Fixture::empty();
    let args = crate::android::app_configuration(fixture.0.clone()).unwrap();
    check_native_startup(launch::prepare_menu(&args).unwrap());
}

fn check_native_startup(mut prepared: Menu) {
    use bevy::{
        render::view::screenshot::{Screenshot, save_to_disk},
        window::PrimaryWindow,
        winit::WinitPlugin,
    };
    use std::sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    };
    prepared.screen = setup::Screen::Home;
    let mut args = prepared.preferences.as_ref().unwrap().clone();
    let stored = args
        .settings_file
        .as_deref()
        .map(|path| std::fs::read(path).unwrap());
    reverserally_game::graphics_plugins::initialize_windows_backend(
        &mut args.preferences.graphics,
        args.settings_file.as_deref(),
    )
    .unwrap();
    // A working GPU keeps Auto and any saved API, so startup writes nothing.
    if let Some(path) = &args.settings_file {
        assert_eq!(std::fs::read(path).ok(), stored);
    }
    prepared.preferences = Some(args.clone());
    let android = args.android_app;
    let output = PathBuf::from(if android {
        "output/android-empty-startup"
    } else {
        "output/menu-startup-scale"
    })
    .join(stamp().to_string());
    fs::create_dir_all(&output).unwrap();
    eprintln!("Startup menu screenshots: {}", output.display());
    let mut app = App::new();
    app.add_plugins(
        reverserally_game::graphics_plugins::GraphicsPlugins
            .with_windows_backend(args.preferences.graphics.windows_backend)
            .set(WinitPlugin {
                run_on_any_thread: true,
            })
            .set(WindowPlugin {
                primary_window: Some(Window {
                    resolution: (1920, 1080).into(),
                    title: "ReverseRally startup scale check".into(),
                    ..default()
                }),
                ..default()
            }),
    )
    .insert_resource(ClearColor(PAPER))
    .insert_resource(Menu::default())
    .insert_resource(crate::options::Editor::new(&args).unwrap())
    .init_resource::<crate::preview::State>()
    .insert_resource(launch::MenuBoot(
        crate::loading::Task::spawn(move || Ok(prepared)).unwrap(),
    ))
    .add_systems(Startup, |mut commands: Commands| {
        commands.spawn((Camera2d, Msaa::Off, IsDefaultUiCamera, MenuCamera));
    })
    .add_systems(Update, (buttons, paint).chain().run_if(menu_active))
    .add_systems(PostUpdate, launch::poll_boot);
    touch::configure(&mut app, android);
    crate::render::configure(&mut app, &crate::PRESENTATION);
    app.add_plugins(crate::ground_material::GroundPlugin)
        .add_plugins(crate::render_warmup::WarmupPlugin(args.graphics_settings()));
    crate::loading::begin(app.world_mut(), "Finding cars, tracks and drivers...");
    let completed = Arc::new(AtomicBool::new(false));
    let result = completed.clone();
    let started = std::time::Instant::now();
    let mut ready_frames = 0;
    let mut settings = false;
    // Settings opens on Graphics; Windows lists its API choice there.
    let graphics_api = Arc::new(AtomicBool::new(false));
    let graphics_api_seen = graphics_api.clone();
    // Inject after native pointer focus updates so the real cursor cannot erase
    // the synthetic Visual-tab press before the Options button handler runs.
    app.add_systems(
        PreUpdate,
        (move |world: &mut World| {
            if android || !world.resource::<crate::options::Editor>().open {
                return;
            }
            let mut texts = world.query::<&Text>();
            if texts.iter(world).any(|text| text.0 == "Graphics API") {
                graphics_api.store(true, Ordering::SeqCst);
            }
            if texts.iter(world).any(|text| text.0 == "GR1 terrain") {
                return;
            }
            let visual_tab = world
                .query::<(&Text, &ChildOf)>()
                .iter(world)
                .find_map(|(text, parent)| (text.0 == "Visual").then_some(parent.parent()));
            if let Some(entity) = visual_tab {
                *world.get_mut::<Interaction>(entity).unwrap() = Interaction::Pressed;
            }
        })
        .after(bevy::ui::UiSystems::Focus),
    );
    app.add_systems(Last, move |world: &mut World| {
        assert!(
            started.elapsed().as_secs() < 60,
            "Startup menu scale QA timed out"
        );
        let window = world
            .query_filtered::<&Window, With<PrimaryWindow>>()
            .single(world)
            .unwrap();
        let expected = (window.width() / 1100.).min(window.height() / 800.);
        assert!((world.resource::<UiScale>().0 - expected).abs() < 1e-6);
        if !crate::loading::idle(world) {
            return;
        }
        if android && !settings && !world.resource::<Menu>().modals.notices.is_empty() {
            world.spawn((
                Action::CloseNotice,
                Interaction::Pressed,
                BackgroundColor(PAPER),
            ));
            return;
        }
        ready_frames += 1;
        let path = output.join(if settings { "settings.png" } else { "home.png" });
        if ready_frames == 10 {
            assert!(world.get_resource::<launch::MenuBoot>().is_none());
            assert!(world.get_resource::<launch::MenuBootError>().is_none());
            if settings {
                assert!(world.resource::<crate::options::Editor>().open);
                if !android {
                    for label in ["GR1 terrain", "GR1 reconstruction"] {
                        assert!(
                            world
                                .query::<&Text>()
                                .iter(world)
                                .any(|text| text.0 == label)
                        );
                    }
                }
                if !android {
                    assert_eq!(
                        graphics_api_seen.load(Ordering::SeqCst),
                        cfg!(target_os = "windows")
                    );
                }
            } else {
                assert!(
                    world
                        .query::<&Action>()
                        .iter(world)
                        .any(|action| matches!(action, Action::Options))
                );
                if android {
                    assert!(
                        world
                            .query::<&Action>()
                            .iter(world)
                            .any(|a| matches!(a, Action::AddAssets))
                    );
                    assert!(world.resource::<Menu>().catalog.cars.is_empty());
                    assert!(world.resource::<Menu>().catalog.tracks.is_empty());
                    assert!(!world.contains_non_send::<crate::simulation::Simulation>());
                }
            }
            world
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(path.clone()));
        }
        if ready_frames <= 10 || !path.exists() {
            return;
        }
        if settings {
            result.store(true, Ordering::SeqCst);
            world.write_message(AppExit::Success);
        } else {
            world.spawn((
                Action::Options,
                Interaction::Pressed,
                BackgroundColor(PAPER),
            ));
            settings = true;
            ready_frames = 0;
            world.insert_resource(WinitSettings::continuous());
        }
    });
    assert!(matches!(app.run(), AppExit::Success));
    assert!(completed.load(Ordering::SeqCst));
}

fn menu(fixture: &session_tests::Fixture) -> Menu {
    let mut args = Args::parse_from(["game"]);
    args.data_dir = Some(fixture.0.clone());
    Menu {
        screen: setup::Screen::Race,
        preferences: Some(args),
        drivers: default_drivers(None),
        roster: vec![0],
        selected_tracks: vec![0],
        track: Some(0),
        groups: vec!["Default".into()],
        catalog: Catalog {
            tracks: vec![Entry {
                lap_length: 0,
                path: "test.trk".into(),
                name: "Test".into(),
                group: "Default".into(),
                index: 0,
                error: None,
                stats: None,
                grid_slots: 6,
                hd: false,
                hd_wheels: false,
                hd_head: false,
                hd_texture: false,
                gr2: false,
                ai_route: true,
                pit_crews: true,
            }],
            ..default()
        },
        laps: 3,
        dirty: true,
        ..default()
    }
}

#[test]
fn eos_invitation_joins_online_without_a_direct_address() {
    let fixture = session_tests::Fixture::new();
    let mut menu = menu(&fixture);
    let invitation = format!("rreos1://{}#{}", "1".repeat(32), "2".repeat(32));
    menu.modals.lan_open = true;
    menu.modals.lan_address = invitation.clone();
    let mut app = App::new();
    app.insert_resource(menu)
        .init_resource::<crate::preview::State>()
        .init_resource::<ButtonInput<Key>>()
        .add_message::<AppExit>()
        .add_systems(Update, keyboard);
    app.world_mut().spawn(Window {
        focused: true,
        ..default()
    });
    app.world_mut()
        .resource_mut::<ButtonInput<Key>>()
        .press(Key::Space);
    app.update();
    let menu = app.world().resource::<Menu>();
    assert!(!menu.modals.lan_open);
    let pending = menu.pending.as_ref().unwrap();
    assert_eq!(pending.eos_join.as_ref().unwrap().encode(), invitation);
    assert!(pending.lan_join.is_none() && pending.lan_host.is_none());
    assert!(!pending.lan_private && !pending.eos_host);
}

/// Run real input/layout systems while physical pixels and logical size diverge.
#[test]
fn resizing_at_different_dpi_keeps_modal_input_isolated_and_menu_selection() {
    let mut app = App::new();
    let fixture = session_tests::Fixture::new();
    app.insert_resource(menu(&fixture))
        .init_resource::<crate::preview::State>()
        .init_resource::<UiScale>()
        .init_resource::<ButtonInput<Key>>()
        .add_message::<AppExit>()
        .add_systems(Update, (keyboard, buttons, paint, resize).chain());
    let window = app
        .world_mut()
        .spawn(Window {
            focused: true,
            ..default()
        })
        .id();
    // Paint the initial page before injecting changed pointer interactions.
    app.update();
    let drivers = serde_json::to_value(&app.world().resource::<Menu>().drivers).unwrap();
    for (physical, dpi, expected_scale) in [
        ([1100, 800], 1., 1.),
        ([1375, 1000], 1.25, 1.),
        ([1650, 1200], 1.5, 1.),
        ([2200, 1600], 2., 1.),
        ([1280, 800], 2., 0.5),
        ([1920, 1080], 1.5, 0.9),
    ] {
        {
            let mut window = app.world_mut().get_mut::<Window>(window).unwrap();
            window.resolution.set_scale_factor_override(Some(dpi));
            window
                .resolution
                .set_physical_resolution(physical[0], physical[1]);
        }
        for (index, action) in [Action::OpenFolders, Action::DriverStats(0), Action::Replays]
            .into_iter()
            .enumerate()
        {
            let button = app
                .world_mut()
                .spawn((action, Interaction::Pressed, BackgroundColor(PAPER)))
                .id();
            app.update();
            app.world_mut().despawn(button);
            let menu = app.world().resource::<Menu>();
            assert!(
                match index {
                    0 => menu.modals.folder_dropdown,
                    1 => menu.modals.driver_stats.is_some(),
                    _ => menu.modals.replay_files.is_some(),
                },
                "modal {index} did not open at DPI {dpi}"
            );
            assert!((app.world().resource::<UiScale>().0 - expected_scale).abs() < 1e-6);
            assert_eq!(
                app.world_mut()
                    .query_filtered::<Entity, With<Page>>()
                    .iter(app.world())
                    .count(),
                1
            );
            // These would alter the race length/roster if the background menu received them.
            app.world_mut()
                .resource_mut::<ButtonInput<Key>>()
                .press(Key::Character("-".into()));
            app.world_mut()
                .resource_mut::<ButtonInput<Key>>()
                .press(Key::Enter);
            app.update();
            assert_eq!(app.world().resource::<Menu>().laps, 3);
            assert_eq!(app.world().resource::<Menu>().roster, [0]);
            app.world_mut()
                .resource_mut::<ButtonInput<Key>>()
                .press(Key::Escape);
            app.update();
            let menu = app.world().resource::<Menu>();
            assert!(!menu.modals.folder_dropdown);
            assert!(menu.modals.driver_stats.is_none());
            assert!(menu.modals.replay_files.is_none());
            assert_eq!(menu.selected_tracks, [0]);
            assert_eq!(menu.track, Some(0));
            assert!(menu.pending.is_none());
            assert_eq!(serde_json::to_value(&menu.drivers).unwrap(), drivers);
            assert_eq!(app.world().resource::<Messages<AppExit>>().len(), 0);
        }
    }
}
