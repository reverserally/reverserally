//! The editor mode opened over the menu: leaving, quitting and test drives.
use super::session_tests::{Fixture, season_world, test_transition};
use super::*;
use crate::car_editor_ui::{CarEditor, Mode};
use crate::editor::{Leave, Session};
use crate::editor_ui::Editor;
use bevy::ecs::system::RunSystemOnce;

fn editor_world(fixture: &Fixture) -> World {
    // The fixture starts a race; return to its menu first.
    let mut world = season_world(fixture, "rrr");
    world.insert_resource(ReturnToMenu);
    transition(&mut world);
    assert!(session::menu_active(&world));
    world.init_resource::<bevy_egui::EguiUserTextures>();
    world
}

fn open(world: &mut World, target: editing::Target) {
    world.resource_mut::<Menu>().open_editor(target).unwrap();
    transition(world);
    assert!(crate::editor::is_open(world));
}

fn leave(world: &mut World, leave: Leave) {
    world.resource_mut::<Session>().leave = Some(leave);
    crate::editor::finish(world);
}

/// The editor UI camera: active, egui pass skipped, default UI camera.
fn ui_camera(world: &mut World) -> (bool, bool, bool) {
    world
        .query_filtered::<(
            &Camera,
            &bevy_egui::EguiContextSettings,
            Has<IsDefaultUiCamera>,
        ), With<bevy_egui::PrimaryEguiContext>>()
        .single(world)
        .map(|(camera, settings, default)| (camera.is_active, settings.run_manually, default))
        .unwrap()
}

fn menu_cameras(world: &mut World) -> usize {
    world
        .query_filtered::<Entity, With<MenuCamera>>()
        .iter(world)
        .count()
}

#[test]
fn leaving_and_quitting_confirm_the_car_then_the_track() {
    let f = Fixture::new();
    let mut world = editor_world(&f);
    for kind in [Leave::Menu, Leave::Quit] {
        open(&mut world, editing::Target::Blank);
        world.resource_mut::<Editor>().new_document_for_test();
        world.resource_mut::<CarEditor>().new_document_for_test();
        leave(&mut world, kind);
        assert_eq!(*world.resource::<Mode>(), Mode::Car);
        assert_eq!(world.resource::<CarEditor>().pending_leave(), Some(kind));
        assert_eq!(world.resource::<Editor>().pending_leave(), None);
        // Discarding the car hands over to the track's own question.
        let handoff = world.resource_mut::<CarEditor>().discard_for_test();
        assert_eq!(handoff, Some(kind));
        *world.resource_mut::<Mode>() = Mode::Track;
        world.resource_mut::<Editor>().request_leave(kind);
        assert_eq!(world.resource::<Editor>().pending_leave(), Some(kind));
        crate::editor::finish(&mut world);
        assert!(
            crate::editor::is_open(&world),
            "still asking about the track"
        );
        world.resource_mut::<Editor>().discard_for_test();
        crate::editor::finish(&mut world);
        match kind {
            Leave::Menu => assert!(!world.contains_resource::<Session>()),
            Leave::Quit => {
                let exits = world.resource::<Messages<AppExit>>();
                assert_eq!(
                    exits.iter_current_update_messages().last(),
                    Some(&AppExit::Success)
                );
            }
        }
    }
}

#[test]
fn test_drive_runs_untracked_in_this_window_and_returns_to_the_editor() {
    let f = Fixture::new();
    let mut world = editor_world(&f);
    open(&mut world, editing::Target::Blank);
    world.resource_mut::<Editor>().new_document_for_test();
    world.resource_mut::<CarEditor>().new_document_for_test();
    let track = world
        .resource::<Editor>()
        .document_for_test()
        .cloned()
        .unwrap();
    let cars = world
        .resource::<CarEditor>()
        .document_for_test()
        .cloned()
        .unwrap();
    let replays = f.0.join("replays");
    let listing = || -> Vec<_> {
        let mut files: Vec<_> = fs::read_dir(&replays)
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path())
            .collect();
        files.sort();
        files
    };
    let before = listing();
    crate::menu::start_test_drive(
        &mut world,
        f.0.join("test.car"),
        f.0.join("test.trk"),
        [[255, 110, 26], [1, 2, 3]],
    )
    .unwrap();
    crate::editor::suspend(&mut world);
    assert!(crate::editor::suspended(&world));
    test_transition(&mut world);
    assert!(crate::render::active(&world));
    // The race owns the default UI camera; the editor's UI neither renders nor runs.
    assert_eq!(ui_camera(&mut world), (false, true, false));
    {
        let settings = &world
            .non_send::<crate::simulation::Simulation>()
            .log
            .settings;
        assert!(settings.test_drive);
        assert!(settings.statistics_untracked);
        assert_eq!(settings.recording, crate::simulation::Recording::Off);
        assert!(settings.lap_database_path.is_none());
    }
    // Quitting during the drive returns to the editor to confirm documents.
    assert!(crate::editor::intercept_quit(&mut world));
    assert!(world.contains_resource::<ReturnToMenu>());
    transition(&mut world);
    assert!(!crate::render::active(&world));
    assert!(crate::editor::is_open(&world));
    assert_eq!(menu_cameras(&mut world), 0, "the editor keeps the window");
    assert_eq!(ui_camera(&mut world), (true, false, true));
    assert!(
        world
            .resource::<Editor>()
            .document_for_test()
            .unwrap()
            .same_content(&track)
    );
    assert_eq!(
        world.resource::<CarEditor>().document_for_test(),
        Some(&cars)
    );
    assert_eq!(listing(), before, "the drive wrote no replay");
    // The quit confirmation now asks about the unsaved car.
    crate::editor::finish(&mut world);
    assert_eq!(
        world.resource::<CarEditor>().pending_leave(),
        Some(Leave::Quit)
    );
}

#[test]
fn a_test_drive_that_cannot_load_returns_to_the_editor_with_its_error() {
    let f = Fixture::new();
    let mut world = editor_world(&f);
    open(&mut world, editing::Target::Blank);
    world.resource_mut::<CarEditor>().new_document_for_test();
    let cars = world
        .resource::<CarEditor>()
        .document_for_test()
        .cloned()
        .unwrap();
    crate::menu::start_test_drive(
        &mut world,
        f.0.join("test.car"),
        f.0.join("missing.track"),
        [[255, 110, 26], [1, 2, 3]],
    )
    .unwrap();
    crate::editor::suspend(&mut world);
    test_transition(&mut world);
    assert!(!crate::render::active(&world));
    assert!(crate::editor::is_open(&world));
    let error = world.resource::<CarEditor>().error_for_test().unwrap();
    assert!(error.contains("Cannot start the test drive"), "{error}");
    assert_eq!(
        world.resource::<CarEditor>().document_for_test(),
        Some(&cars)
    );
    assert!(world.resource::<Menu>().modals.notices.is_empty());
}
