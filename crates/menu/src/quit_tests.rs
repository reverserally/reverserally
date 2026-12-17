//! The quit prompt with the Options plugin: cancelling keeps edits and
//! confirming flushes them before the application exits.
use crate::options::EditorUi as _;
use bevy::{input::keyboard::Key, prelude::*, window::WindowCloseRequested};
use clap::Parser;
use reverserally_core::quit::{Answer, Prompt};

#[test]
fn window_quit_cancel_preserves_edits_and_confirmation_flushes_them_on_exit() {
    for confirm in [Key::Enter, Key::Space] {
        let fixture = reverserally_core::test_fixture::Fixture::new();
        let path = fixture.0.join("settings.json");
        reverserally_engine::settings::load(&path, true).unwrap();
        let mut args = reverserally_core::Args::parse_from(["game"]);
        args.settings_file = Some(path.clone());
        let mut editor = crate::options::Editor::new(&args).unwrap();
        editor.show();
        editor
            .set_value("/sound/volume", serde_json::json!(41))
            .unwrap();
        let mut app = App::new();
        app.insert_resource(reverserally_core::hooks::RenderHooks::NONE);
        reverserally_core::quit::configure(&mut app);
        crate::options::configure(&mut app);
        app.insert_resource(editor);
        let window = app
            .world_mut()
            .spawn(Window {
                focused: true,
                ..default()
            })
            .id();
        app.world_mut()
            .write_message(WindowCloseRequested { window });
        app.update();
        assert!(app.world().resource::<Prompt>().is_open());
        let no = app
            .world_mut()
            .query::<(Entity, &Answer, &BorderColor)>()
            .iter(app.world())
            .find(|(_, answer, _)| !answer.0)
            .unwrap();
        assert_eq!(*no.2, BorderColor::all(Color::NONE));
        let no = no.0;
        *app.world_mut().get_mut::<Interaction>(no).unwrap() = Interaction::Pressed;
        app.update();
        assert!(!app.world().resource::<Prompt>().is_open());
        assert!(app.world().resource::<crate::options::Editor>().open);
        assert!(app.world().resource::<Messages<AppExit>>().is_empty());
        app.world_mut()
            .resource_mut::<crate::options::Editor>()
            .flush_window_state();
        assert_eq!(
            reverserally_engine::settings::read(&path)
                .unwrap()
                .sound
                .volume,
            41
        );
        app.world_mut()
            .resource_mut::<crate::options::Editor>()
            .set_value("/sound/volume", serde_json::json!(42))
            .unwrap();
        app.world_mut()
            .write_message(WindowCloseRequested { window });
        app.update();
        app.world_mut()
            .resource_mut::<ButtonInput<Key>>()
            .press(Key::Escape);
        app.update();
        assert!(!app.world().resource::<Prompt>().is_open());
        assert!(app.world().resource::<crate::options::Editor>().open);
        app.world_mut()
            .write_message(WindowCloseRequested { window });
        app.update();
        app.world_mut()
            .resource_mut::<ButtonInput<Key>>()
            .press(confirm);
        app.update();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(7);
        while app.world().resource::<Prompt>().is_saving() {
            assert!(std::time::Instant::now() < deadline);
            std::thread::sleep(std::time::Duration::from_millis(1));
            app.update();
        }
        assert_eq!(app.world().resource::<Messages<AppExit>>().len(), 1);
        assert_eq!(
            reverserally_engine::settings::read(&path)
                .unwrap()
                .sound
                .volume,
            42
        );
        assert_eq!(
            app.world()
                .resource::<crate::options::Editor>()
                .saved
                .sound
                .volume,
            42
        );
    }
}
