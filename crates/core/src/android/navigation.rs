//! Route the NativeActivity Back key into the shared modal/menu/race input.
use bevy::{
    input::{
        ButtonState, InputSystems,
        keyboard::{Key, KeyboardInput},
    },
    prelude::*,
};

pub fn configure(app: &mut App) {
    app.add_systems(PreUpdate, back.after(InputSystems));
}

fn back(
    editor: Option<Res<crate::options_state::Editor>>,
    window: Single<(Entity, &Window)>,
    mut keys: ResMut<ButtonInput<Key>>,
    mut events: MessageReader<KeyboardInput>,
    mut injected: Local<bool>,
) {
    if std::mem::take(&mut *injected) {
        keys.release(Key::Escape);
    }
    if editor.is_none_or(|editor| !editor.android_app()) {
        events.clear();
        return;
    }
    let (entity, window) = *window;
    let mut pressed = false;
    for event in events.read() {
        pressed |= event.window == entity
            && event.state == ButtonState::Pressed
            && !event.repeat
            && matches!(event.logical_key, Key::BrowserBack | Key::GoBack);
    }
    keys.reset(Key::BrowserBack);
    keys.reset(Key::GoBack);
    if window.focused && pressed {
        keys.press(Key::Escape);
        *injected = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::Parser;

    #[test]
    fn back_is_one_fresh_escape_for_the_android_app_only() {
        let mut app = App::new();
        app.init_resource::<ButtonInput<Key>>()
            .add_message::<KeyboardInput>()
            .add_systems(Update, back);
        let window = app.world_mut().spawn(Window::default()).id();
        let mut args = crate::Args::parse_from(["game"]);
        args.android_app = true;
        app.insert_resource(crate::options_state::Editor::new(&args).unwrap());
        let send = |app: &mut App, key, repeat| {
            app.world_mut().write_message(KeyboardInput {
                key_code: KeyCode::BrowserBack,
                logical_key: key,
                state: ButtonState::Pressed,
                text: None,
                repeat,
                window,
            });
            app.update();
        };
        send(&mut app, Key::BrowserBack, false);
        assert!(
            app.world()
                .resource::<ButtonInput<Key>>()
                .just_pressed(Key::Escape)
        );
        app.world_mut().resource_mut::<ButtonInput<Key>>().clear();
        send(&mut app, Key::BrowserBack, true);
        assert!(
            !app.world()
                .resource::<ButtonInput<Key>>()
                .pressed(Key::Escape)
        );
        send(&mut app, Key::GoBack, false);
        assert!(
            app.world()
                .resource::<ButtonInput<Key>>()
                .just_pressed(Key::Escape)
        );
        app.world_mut().resource_mut::<ButtonInput<Key>>().clear();
        app.world_mut().get_mut::<Window>(window).unwrap().focused = false;
        send(&mut app, Key::BrowserBack, false);
        assert!(
            !app.world()
                .resource::<ButtonInput<Key>>()
                .pressed(Key::Escape)
        );
        app.world_mut().get_mut::<Window>(window).unwrap().focused = true;
        app.world_mut()
            .resource_mut::<crate::options_state::Editor>()
            .effective
            .as_mut()
            .unwrap()
            .android_app = false;
        send(&mut app, Key::BrowserBack, false);
        assert!(
            !app.world()
                .resource::<ButtonInput<Key>>()
                .pressed(Key::Escape)
        );
    }
}
