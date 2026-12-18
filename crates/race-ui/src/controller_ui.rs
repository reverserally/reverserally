//! Resolve application actions independently of the raw driving keyboard.
use bevy::{
    input::{
        ButtonState, InputSystems,
        keyboard::{Key, KeyboardInput, NativeKeyCode},
    },
    prelude::*,
};
use reverserally_core::input::{ControllerActions, ShortcutInput, ShortcutKey};
use reverserally_engine::keybinds::SHORTCUTS;
use reverserally_visual::gamepad::Gamepads;

#[derive(Resource, Default)]
pub struct Navigation {
    focused: Option<Entity>,
    position: Option<Vec2>,
    used: bool,
    pub replay_focus: bool,
    results_focus: bool,
    injected: Vec<Key>,
    direction: Vec2,
    repeat_at: Option<std::time::Instant>,
    chord_pending: std::collections::HashSet<String>,
    chord_used: std::collections::HashSet<String>,
}
#[cfg(feature = "android-spike")]
impl Navigation {
    pub fn used(&self) -> bool {
        self.used
    }
}
#[derive(Component)]
struct TextKeyboard;
#[derive(Component, Clone)]
struct TextKey(Key);

#[derive(Component)]
pub struct DefaultFocus;

/// Shortcuts held or tapped on on-screen touch controls this frame. They
/// join the controllers' actions, so every shortcut reader sees them as it
/// sees a pad, Tab-like keys included.
#[derive(Resource, Default)]
pub struct TouchActions(pub ControllerActions);

pub fn configure(app: &mut App) {
    if !app.is_plugin_added::<bevy::input::InputPlugin>() {
        return;
    }
    app.init_resource::<Navigation>()
        .init_resource::<reverserally_core::input::PromptDevice>()
        .init_resource::<TouchActions>()
        .add_systems(First, inject_text)
        .add_systems(
            PreUpdate,
            sync_stick_deadzone.before(reverserally_visual::gamepad::Collect),
        )
        .add_systems(
            PreUpdate,
            resolve
                .after(InputSystems)
                .after(reverserally_visual::gamepad::Collect)
                .after(bevy::ui::UiSystems::Focus)
                .after(reverserally_core::window_state::toggle_fullscreen),
        );
}
fn sync_stick_deadzone(
    editor: Option<Res<reverserally_core::options_state::Editor>>,
    pads: Option<ResMut<Gamepads>>,
) {
    if let (Some(editor), Some(mut pads)) = (editor, pads) {
        pads.set_stick_deadzone(editor.saved.stick_deadzone);
    }
}

fn inject_text(world: &mut World) {
    let pending = std::mem::take(&mut world.resource_mut::<Navigation>().injected);
    let Some(window) = world
        .query_filtered::<Entity, With<Window>>()
        .iter(world)
        .next()
    else {
        return;
    };
    for key in pending {
        for state in [ButtonState::Pressed, ButtonState::Released] {
            world.write_message(KeyboardInput {
                key_code: KeyCode::Unidentified(NativeKeyCode::Unidentified),
                text: match &key {
                    Key::Character(text) => Some(text.clone()),
                    Key::Space => Some(" ".into()),
                    _ => None,
                },
                logical_key: key.clone(),
                state,
                repeat: false,
                window,
            });
        }
    }
}
pub fn resolve(world: &mut World) {
    let focused = world.query::<&Window>().iter(world).all(|w| w.focused);
    if focused {
        if world
            .get_resource::<ButtonInput<KeyCode>>()
            .is_some_and(|keys| {
                keys.get_just_pressed()
                    .any(|key| !matches!(key, KeyCode::Unidentified(_)))
            })
        {
            world
                .resource_mut::<reverserally_core::input::PromptDevice>()
                .0 = None;
        } else if let Some(slot) = world
            .get_resource::<Gamepads>()
            .and_then(|pads| pads.capture())
            .and_then(|binding| {
                reverserally_engine::profiles::gamepad_binding(&binding).map(|p| p.0)
            })
        {
            world
                .resource_mut::<reverserally_core::input::PromptDevice>()
                .0 = Some(slot);
        } else if world
            .resource::<reverserally_core::input::PromptDevice>()
            .0
            .is_some_and(|slot| {
                world
                    .get_resource::<Gamepads>()
                    .is_none_or(|pads| !pads.connected(slot))
            })
        {
            world
                .resource_mut::<reverserally_core::input::PromptDevice>()
                .0 = None;
        }
    }
    let (menu, profile_capture, menu_typing, car_picker) =
        reverserally_core::hooks::MenuHooks::get(world)
            .map_or((false, false, false, false), |menu| {
                (menu.controller_context)(world)
            });
    let Some(editor) = world.get_resource::<reverserally_core::options_state::Editor>() else {
        return;
    };
    let captured_controller = editor.capturing_controller();
    let capture = profile_capture || (editor.open && editor.driving.capturing);
    let typing = menu_typing
        || editor.typing()
        || world
            .get_resource::<crate::race_ui::Flow>()
            .is_some_and(|flow| flow.save_dialog.is_some());
    let bindings = editor.saved.keybinds.clone();
    let options = editor.open;
    let results = !options
        && !typing
        && reverserally_core::quit::inactive(world)
        && world
            .get_resource::<crate::race_ui::Flow>()
            .is_some_and(|flow| {
                // The standings over the results take keys as over the pause menu.
                flow.phase == crate::race_ui::Phase::Results
                    && flow.confirmation.is_none()
                    && flow.standings.is_none()
            })
        && world
            .get_non_send::<reverserally_core::simulation::Simulation>()
            .is_none_or(|sim| sim.playback.is_none() && !sim.rewinding());
    let mut controllers = ControllerActions::default();
    if focused && !capture {
        let mut pending = std::mem::take(&mut world.resource_mut::<Navigation>().chord_pending);
        let mut used = std::mem::take(&mut world.resource_mut::<Navigation>().chord_used);
        if let Some(pads) = world.get_resource::<Gamepads>() {
            for slot in 0..reverserally_engine::physics::world::MAX_DRIVERS {
                if !pads.connected(slot) || captured_controller == Some(slot) {
                    pending.retain(|b| !b.starts_with(&format!("Pad{}:", slot + 1)));
                    used.retain(|b| !b.starts_with(&format!("Pad{}:", slot + 1)));
                    continue;
                }
                let profile = bindings.controller(slot);
                let parsed: Vec<_> = profile
                    .values()
                    .flatten()
                    .map(|binding| reverserally_engine::keybinds::binding_parts(binding))
                    .collect();
                for (action, tokens) in profile {
                    for binding in tokens {
                        let parts = reverserally_engine::keybinds::binding_parts(binding);
                        let held = parts.iter().all(|p| pads.held(p));
                        let active = parts.iter().all(|p| pads.held(p) || pads.pressed(p));
                        let edge = active && parts.last().is_some_and(|p| pads.pressed(p));
                        let mut suppressed = false;
                        let mut prefix = false;
                        for other in &parsed {
                            if other.len() <= parts.len()
                                || !parts.iter().all(|p| other.contains(p))
                            {
                                continue;
                            }
                            suppressed |= other.iter().all(|p| pads.held(p) || pads.pressed(p));
                            prefix |= parts.iter().all(|p| other[..other.len() - 1].contains(p));
                        }
                        if held && !suppressed {
                            controllers.held.insert(action.clone());
                        }
                        if prefix {
                            if edge {
                                pending.insert(binding.clone());
                            }
                            if suppressed && pending.contains(binding) {
                                used.insert(binding.clone());
                            }
                            if !parts.iter().any(|p| pads.held(p))
                                && pending.remove(binding)
                                && !used.remove(binding)
                            {
                                controllers.pressed.insert(action.clone());
                            }
                        } else if edge && !suppressed {
                            controllers.pressed.insert(action.clone());
                        }
                    }
                }
            }
        }
        pending.retain(|binding| {
            reverserally_engine::keybinds::binding_parts(binding)
                .first()
                .and_then(|part| reverserally_engine::profiles::gamepad_binding(part))
                .is_some_and(|(slot, _)| {
                    bindings
                        .controller(slot)
                        .values()
                        .flatten()
                        .any(|token| token == binding)
                })
        });
        used.retain(|binding| pending.contains(binding));
        world.resource_mut::<Navigation>().chord_pending = pending;
        world.resource_mut::<Navigation>().chord_used = used;
    } else {
        world.resource_mut::<Navigation>().chord_pending.clear();
        world.resource_mut::<Navigation>().chord_used.clear();
    }
    // Touch buttons act as shortcuts, not as a pad: they never show focus.
    let mut touch = ControllerActions::default();
    if focused
        && !capture
        && let Some(actions) = world.get_resource::<TouchActions>()
    {
        touch = actions.0.clone();
    }
    let mut shortcuts = controllers.clone();
    shortcuts.held.extend(touch.held.iter().cloned());
    shortcuts.pressed.extend(touch.pressed.iter().cloned());
    world
        .resource_mut::<reverserally_core::options_state::Editor>()
        .controller_actions = shortcuts;
    if !focused || capture || !reverserally_core::loading::idle(world) {
        clear_focus(world);
        return;
    }
    if results != world.resource::<Navigation>().results_focus {
        clear_focus(world);
        let mut navigation = world.resource_mut::<Navigation>();
        navigation.results_focus = results;
        navigation.position = None;
        navigation.used = results;
    }
    let mut navigation_actions = controllers.clone();
    if results && let Some(keys) = world.get_resource::<ButtonInput<KeyCode>>() {
        for action in [
            "select",
            "confirm",
            "up",
            "down",
            "left",
            "right",
            "focus",
            "focus_previous",
        ] {
            if bindings.pressed(keys, action) {
                navigation_actions.held.insert(action.into());
            }
            if bindings.just_pressed(keys, action) {
                navigation_actions.pressed.insert(action.into());
            }
        }
    }
    let keyboard_navigation = results && navigation_actions.pressed != controllers.pressed;
    if results && navigation_actions.pressed.contains("confirm") {
        navigation_actions.pressed.insert("select".into());
    }
    if !keyboard_navigation
        && world
            .get_resource::<ButtonInput<KeyCode>>()
            .is_some_and(|keys| {
                keys.get_just_pressed()
                    .any(|key| !matches!(key, KeyCode::Unidentified(_)))
            })
    {
        world.resource_mut::<Navigation>().used = false;
        clear_focus(world);
    }
    if !controllers.pressed.is_empty() || keyboard_navigation {
        world.resource_mut::<Navigation>().used = true;
    }
    controllers.held.extend(touch.held);
    controllers.pressed.extend(touch.pressed);
    let text_open = world
        .query_filtered::<Entity, With<TextKeyboard>>()
        .iter(world)
        .next();
    if typing && world.resource::<Navigation>().used && text_open.is_none() {
        text_keyboard(world);
    } else if (!typing || !world.resource::<Navigation>().used)
        && let Some(entity) = text_open
    {
        world.despawn(entity);
    }
    let playback = world
        .get_non_send::<reverserally_core::simulation::Simulation>()
        .is_some_and(|sim| sim.playback.is_some() || sim.rewinding());
    if playback
        && !options
        && !typing
        && reverserally_core::quit::inactive(world)
        && (controllers.pressed.contains("replay_focus")
            || world
                .get_resource::<ButtonInput<KeyCode>>()
                .is_some_and(|keys| bindings.just_pressed(keys, "replay_focus")))
    {
        let mut navigation = world.resource_mut::<Navigation>();
        navigation.replay_focus = !navigation.replay_focus;
    } else if !playback {
        world.resource_mut::<Navigation>().replay_focus = false;
    }
    let ui = !reverserally_core::quit::inactive(world)
        || menu
        || options
        || typing
        || (playback && world.resource::<Navigation>().replay_focus)
        || world
            .get_resource::<crate::race_ui::Flow>()
            .is_some_and(|flow| {
                (!playback
                    && matches!(
                        flow.phase,
                        crate::race_ui::Phase::Paused | crate::race_ui::Phase::Results
                    ))
                    || flow.confirmation.is_some()
            });
    if ui {
        world
            .resource_mut::<reverserally_core::options_state::Editor>()
            .controller_actions = ControllerActions::default();
    }
    let drone = playback
        && world
            .get_resource::<reverserally_core::free_camera::FreeCamera>()
            .is_some_and(|camera| camera.enabled());
    let consumed = ui && navigate(world, &navigation_actions);
    world
        .resource_mut::<reverserally_core::options_state::Editor>()
        .controller_navigation = consumed;
    if !ui {
        clear_focus(world);
    }
    let Some(raw) = world.get_resource::<ButtonInput<Key>>() else {
        return;
    };
    let raw = raw.clone();
    let physical = world.get_resource::<ButtonInput<KeyCode>>().cloned();
    static CANONICAL: std::sync::LazyLock<Vec<Key>> = std::sync::LazyLock::new(|| {
        SHORTCUTS
            .iter()
            .flat_map(|s| reverserally_engine::keybinds::action_controls(s.id))
            .filter_map(|t| Key::from_token(t))
            .collect()
    });
    let keep = |k: &&Key| {
        if matches!(k, Key::Shift | Key::Control | Key::Alt | Key::Super) {
            return physical.is_none();
        }
        typing || !CANONICAL.iter().any(|c| c.matches(k) || k.matches(c))
    };
    let mut held: Vec<Key> = raw.get_pressed().filter(keep).cloned().collect();
    let mut pressed: Vec<Key> = raw.get_just_pressed().filter(keep).cloned().collect();
    if typing && let Some(physical) = physical.as_ref() {
        for token in [
            "ShiftLeft",
            "ShiftRight",
            "ControlLeft",
            "ControlRight",
            "AltLeft",
            "AltRight",
            "SuperLeft",
            "SuperRight",
        ] {
            if let (Some(code), Some(key)) = (
                reverserally_core::input::physical_key(token),
                Key::from_token(token),
            ) {
                if physical.pressed(code) {
                    held.push(key.clone());
                }
                if physical.just_pressed(code) {
                    pressed.push(key);
                }
            }
        }
    }
    let menus = menu
        || options
        || (!playback
            && world
                .get_resource::<crate::race_ui::Flow>()
                .is_some_and(|flow| flow.phase != crate::race_ui::Phase::Racing));
    // Back belongs to dialogs and playback. Live driving has its own menu binding.
    let race_menu =
        !ui && !playback && !typing && world.contains_resource::<crate::race_ui::Flow>();
    for shortcut in SHORTCUTS {
        if (shortcut.id == "pause_menu" && !race_menu) || (shortcut.id == "back" && race_menu) {
            continue;
        }
        let allowed = matches!(
            shortcut.id,
            "select"
                | "pause_menu"
                | "back"
                | "confirm"
                | "up"
                | "down"
                | "left"
                | "right"
                | "focus"
                | "focus_previous"
                | "checkpoint"
                | "debug_hud"
                | "debug_edit"
                | "replay_controls"
        ) || (menus
            && shortcut.category == "Menus"
            && (car_picker || !matches!(shortcut.id, "previous_pack_page" | "next_pack_page")))
            || (playback && shortcut.category == "Replay");
        if !allowed {
            continue;
        }
        let navigation_shortcut = matches!(
            shortcut.id,
            "select" | "up" | "down" | "left" | "right" | "focus" | "focus_previous"
        ) || (results && shortcut.id == "confirm");
        let controller_allowed =
            !(drone && !ui && matches!(shortcut.id, "up" | "down" | "left" | "right"))
                && (!typing || matches!(shortcut.id, "back" | "confirm"))
                && !(consumed && navigation_shortcut);
        let pad_held = controller_allowed && controllers.held.contains(shortcut.id);
        let pad_pressed = controller_allowed && controllers.pressed.contains(shortcut.id);
        let keyboard_held = !typing
            && !(results && consumed && navigation_shortcut)
            && physical.as_ref().map_or_else(
                || bindings.pressed(&raw, shortcut.id),
                |keys| bindings.pressed(keys, shortcut.id),
            );
        let keyboard_pressed = !typing
            && !(results && consumed && navigation_shortcut)
            && physical.as_ref().map_or_else(
                || bindings.just_pressed(&raw, shortcut.id),
                |keys| bindings.just_pressed(keys, shortcut.id),
            );
        for token in reverserally_engine::keybinds::action_controls(shortcut.id) {
            if let Some(key) = Key::from_token(token) {
                // A chord whose last control is tapped within one frame still
                // holds its modifier on that frame, so Shift+Space stays one.
                let modifier = matches!(key, Key::Shift | Key::Control | Key::Alt | Key::Super);
                if pad_held || keyboard_held || (modifier && (pad_pressed || keyboard_pressed)) {
                    held.push(key.clone());
                }
                if pad_pressed || keyboard_pressed {
                    pressed.push(key);
                }
            }
        }
    }
    *world.resource_mut::<ButtonInput<Key>>() = reverserally_core::input::buttons(held, pressed);
}
fn clear_focus(world: &mut World) {
    if let Some(entity) = world.resource_mut::<Navigation>().focused.take()
        && let Ok(mut entity) = world.get_entity_mut(entity)
    {
        entity.remove::<Outline>();
    }
}
fn layer(world: &World, mut entity: Entity) -> i32 {
    let mut layer = 0;
    loop {
        if let Some(z) = world.get::<GlobalZIndex>(entity) {
            layer = layer.max(z.0);
        }
        let Some(parent) = world.get::<ChildOf>(entity) else {
            break;
        };
        entity = parent.parent();
    }
    layer
}
fn navigate(world: &mut World, actions: &ControllerActions) -> bool {
    if !world.resource::<Navigation>().used {
        return false;
    }
    let mut candidates: Vec<_> = world
        .query_filtered::<(Entity, &ComputedNode, &UiGlobalTransform), With<Button>>()
        .iter(world)
        .filter(|(_, n, _)| n.size().min_element() > 0.)
        .filter(|(e, _, _)| world.get::<InheritedVisibility>(*e).is_none_or(|v| v.get()))
        .filter(|(_, n, _)| n.size().x * n.size().y < 400_000.)
        .map(|(e, n, t)| (e, t.affine().translation, layer(world, e), n.size()))
        .collect();
    let Some(top) = candidates.iter().map(|c| c.2).max() else {
        clear_focus(world);
        return false;
    };
    candidates.retain(|c| c.2 == top);
    candidates.sort_by(|a, b| {
        a.1.y
            .total_cmp(&b.1.y)
            .then_with(|| a.1.x.total_cmp(&b.1.x))
            .then_with(|| a.0.cmp(&b.0))
    });
    let previous = world.resource::<Navigation>().focused;
    let position = world.resource::<Navigation>().position;
    let current = previous
        .and_then(|e| candidates.iter().position(|c| c.0 == e))
        .unwrap_or_else(|| {
            position
                .and_then(|p| {
                    candidates
                        .iter()
                        .enumerate()
                        .min_by(|(_, a), (_, b)| {
                            a.1.distance_squared(p).total_cmp(&b.1.distance_squared(p))
                        })
                        .map(|(i, _)| i)
                })
                .unwrap_or_else(|| {
                    candidates
                        .iter()
                        .position(|c| world.get::<DefaultFocus>(c.0).is_some())
                        .unwrap_or(0)
                })
        });
    let mut direction = Vec2::new(
        i32::from(actions.pressed.contains("right")) as f32
            - i32::from(actions.pressed.contains("left")) as f32,
        i32::from(actions.pressed.contains("down")) as f32
            - i32::from(actions.pressed.contains("up")) as f32,
    );
    let held_direction = Vec2::new(
        i32::from(actions.held.contains("right")) as f32
            - i32::from(actions.held.contains("left")) as f32,
        i32::from(actions.held.contains("down")) as f32
            - i32::from(actions.held.contains("up")) as f32,
    );
    let now = std::time::Instant::now();
    let mut navigation = world.resource_mut::<Navigation>();
    if direction != Vec2::ZERO || held_direction != navigation.direction {
        navigation.repeat_at = Some(now + std::time::Duration::from_millis(350));
    } else if held_direction != Vec2::ZERO && navigation.repeat_at.is_some_and(|at| now >= at) {
        direction = held_direction;
        navigation.repeat_at = Some(now + std::time::Duration::from_millis(100));
    }
    navigation.direction = held_direction;
    let target = if actions.pressed.contains("focus_previous") {
        (current + candidates.len() - 1) % candidates.len()
    } else if actions.pressed.contains("focus") {
        (current + 1) % candidates.len()
    } else if direction != Vec2::ZERO {
        let p = candidates[current].1;
        candidates
            .iter()
            .enumerate()
            .filter_map(|(i, c)| {
                let delta = c.1 - p;
                let along = delta.dot(direction);
                (along > 1.).then_some((i, along + delta.perp_dot(direction).abs() * 4.))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map_or(current, |c| c.0)
    } else {
        current
    };
    let (entity, position, _, _) = candidates[target];
    if previous != Some(entity) {
        clear_focus(world);
    }
    world
        .entity_mut(entity)
        .insert(Outline::new(px(3), px(2), Color::srgb_u8(255, 166, 0)));
    let mut navigation = world.resource_mut::<Navigation>();
    navigation.focused = Some(entity);
    navigation.position = Some(position);
    if actions.pressed.contains("select") {
        if let Some(key) = world.get::<TextKey>(entity).cloned() {
            world.resource_mut::<Navigation>().injected.push(key.0);
        } else if let Some(mut interaction) = world.get_mut::<Interaction>(entity) {
            *interaction = Interaction::Pressed;
        }
    }
    true
}
fn text_keyboard(world: &mut World) {
    let root = world
        .spawn((
            TextKeyboard,
            GlobalZIndex(10000),
            Node {
                position_type: PositionType::Absolute,
                left: percent(8),
                bottom: px(8),
                width: percent(84),
                padding: UiRect::all(px(12)),
                flex_direction: FlexDirection::Column,
                row_gap: px(5),
                ..default()
            },
            BackgroundColor(Color::srgb_u8(0, 55, 76)),
        ))
        .id();
    for row in [
        "1234567890-_.",
        ":/\\@+#%[]{}",
        "ABCDEFGHIJKLM",
        "NOPQRSTUVWXYZ",
        "abcdefghijklm",
        "nopqrstuvwxyz",
    ] {
        let parent = world
            .spawn((
                Node {
                    column_gap: px(4),
                    ..default()
                },
                ChildOf(root),
            ))
            .id();
        for c in row.chars() {
            text_button(
                world,
                parent,
                &c.to_string(),
                Key::Character(c.to_string().into()),
            );
        }
    }
    let parent = world
        .spawn((
            Node {
                column_gap: px(4),
                ..default()
            },
            ChildOf(root),
        ))
        .id();
    for (label, key) in [
        ("Space", Key::Space),
        ("Delete", Key::Backspace),
        ("Done", Key::Enter),
        ("Cancel", Key::Escape),
    ] {
        text_button(world, parent, label, key);
    }
}
fn text_button(world: &mut World, parent: Entity, label: &str, key: Key) {
    let entity = world
        .spawn((
            Button,
            TextKey(key),
            Node {
                min_width: px(36),
                height: px(30),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            BackgroundColor(Color::srgb_u8(220, 230, 238)),
            ChildOf(parent),
        ))
        .id();
    world.spawn((
        Text::new(label),
        TextFont {
            font_size: bevy::text::FontSize::Px(18.),
            ..default()
        },
        TextColor(Color::srgb_u8(0, 55, 76)),
        ChildOf(entity),
    ));
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::input::{InputPlugin, gamepad::*};
    fn app() -> (App, Entity) {
        let mut app = App::new();
        app.add_plugins((
            MinimalPlugins,
            InputPlugin,
            reverserally_visual::gamepad::ControllerPlugin,
        ));
        app.init_resource::<reverserally_core::options_state::Editor>();
        configure(&mut app);
        app.world_mut().spawn(Window::default());
        let pad = app.world_mut().spawn_empty().id();
        app.world_mut().write_message(GamepadConnectionEvent::new(
            pad,
            GamepadConnection::Connected {
                name: "Test pad".into(),
                vendor_id: None,
                product_id: None,
            },
        ));
        app.update();
        (app, pad)
    }
    #[test]
    fn stick_deadzone_rearms_drifting_pad_and_preserves_full_travel_and_triggers() {
        use reverserally_core::options_state::Editor;
        use reverserally_engine::physics::controls::encode;
        let (mut app, pad) = app();
        let stick =
            |app: &mut App, value| {
                app.world_mut().write_message(RawGamepadEvent::Axis(
                    RawGamepadAxisChangedEvent::new(pad, GamepadAxis::LeftStickX, value),
                ));
                app.update();
            };
        let read = |app: &App| {
            let pads = app.world().resource::<Gamepads>();
            ["Pad1:LeftStickX-", "Pad1:LeftStickX+", "Pad1:RightTrigger2"]
                .map(|name| pads.driving_now(name))
        };
        app.world_mut()
            .resource_mut::<Editor>()
            .draft
            .stick_deadzone = 10;
        button(&mut app, pad, GamepadButton::RightTrigger2, 0.05);
        stick(&mut app, -0.08);
        assert_eq!(read(&app), [8, 0, 5].map(encode));
        // The saved change must take effect even if the pad stays still.
        app.world_mut()
            .resource_mut::<Editor>()
            .saved
            .stick_deadzone = 10;
        app.update();
        assert_eq!(read(&app), [0, 0, 5].map(encode));
        for (value, left, right) in [
            (0.1, 0, 0),
            (-0.55, 50, 0),
            (0.55, 0, 50),
            (-1., 100, 0),
            (1., 0, 100),
        ] {
            stick(&mut app, value);
            assert_eq!(read(&app), [left, right, 5].map(encode));
        }
        app.world_mut()
            .query::<&mut Window>()
            .single_mut(app.world_mut())
            .unwrap()
            .focused = false;
        stick(&mut app, -0.3);
        app.world_mut()
            .query::<&mut Window>()
            .single_mut(app.world_mut())
            .unwrap()
            .focused = true;
        stick(&mut app, -0.08);
        stick(&mut app, -0.55);
        assert_eq!(read(&app)[0], encode(50));
    }

    fn button(app: &mut App, pad: Entity, button: GamepadButton, value: f32) {
        app.world_mut()
            .write_message(RawGamepadEvent::Button(RawGamepadButtonChangedEvent::new(
                pad, button, value,
            )));
    }

    #[test]
    fn results_buttons_keyboard_and_controller_share_focus_and_activate_without_key_leaks() {
        use crate::race_ui::{Action, Flow, Phase};
        for (controller, activation_key, activation_code, activation_button) in [
            (false, Key::Space, KeyCode::Space, GamepadButton::South),
            (false, Key::Enter, KeyCode::Enter, GamepadButton::Start),
            (true, Key::Space, KeyCode::Space, GamepadButton::South),
            (true, Key::Enter, KeyCode::Enter, GamepadButton::Start),
        ] {
            for paging_action in [Action::NextDrivers, Action::PreviousDrivers] {
                let (mut app, pad) = app();
                let mut flow = Flow::new(true);
                flow.phase = Phase::Results;
                app.insert_resource(flow)
                    .add_systems(Update, crate::race_ui::buttons);
                let buttons = [
                    Action::Restart,
                    Action::OpenReplay,
                    Action::Continue,
                    paging_action,
                ]
                .map(|action| {
                    let position = match action {
                        Action::Restart => Vec2::new(20., 400.),
                        Action::OpenReplay => Vec2::new(150., 400.),
                        Action::Continue => Vec2::new(600., 400.),
                        _ => Vec2::new(20., 340.),
                    };
                    app.world_mut()
                        .spawn((
                            Button,
                            action,
                            ComputedNode {
                                size: Vec2::new(100., 30.),
                                ..default()
                            },
                            UiGlobalTransform::from_translation(position),
                            InheritedVisibility::VISIBLE,
                            BackgroundColor(Color::srgb_u8(255, 235, 25)),
                        ))
                        .id()
                });
                app.world_mut().entity_mut(buttons[2]).insert(DefaultFocus);
                app.update();
                assert_eq!(
                    app.world().resource::<Navigation>().focused,
                    Some(buttons[2])
                );
                let window = app
                    .world_mut()
                    .query_filtered::<Entity, With<Window>>()
                    .single(app.world())
                    .unwrap();
                let send = |app: &mut App, key: Key, code: KeyCode, pad_button: GamepadButton| {
                    if controller {
                        button(app, pad, pad_button, 1.);
                        button(app, pad, pad_button, 0.);
                    } else {
                        for state in [ButtonState::Pressed, ButtonState::Released] {
                            app.world_mut().write_message(KeyboardInput {
                                key_code: code,
                                logical_key: key.clone(),
                                state,
                                text: None,
                                repeat: false,
                                window,
                            });
                        }
                    }
                    app.update();
                };
                send(
                    &mut app,
                    activation_key.clone(),
                    activation_code,
                    activation_button,
                );
                assert_eq!(
                    app.world().resource::<Flow>().action,
                    Some(Action::Continue)
                );
                app.world_mut().resource_mut::<Flow>().action = None;
                *app.world_mut().get_mut::<Interaction>(buttons[2]).unwrap() = Interaction::None;
                for (key, code, pad_button, expected) in [
                    (
                        Key::ArrowLeft,
                        KeyCode::ArrowLeft,
                        GamepadButton::DPadLeft,
                        buttons[1],
                    ),
                    (
                        Key::ArrowLeft,
                        KeyCode::ArrowLeft,
                        GamepadButton::DPadLeft,
                        buttons[0],
                    ),
                    (
                        Key::ArrowRight,
                        KeyCode::ArrowRight,
                        GamepadButton::DPadRight,
                        buttons[1],
                    ),
                    (
                        Key::ArrowRight,
                        KeyCode::ArrowRight,
                        GamepadButton::DPadRight,
                        buttons[2],
                    ),
                    (
                        Key::ArrowLeft,
                        KeyCode::ArrowLeft,
                        GamepadButton::DPadLeft,
                        buttons[1],
                    ),
                ] {
                    send(&mut app, key.clone(), code, pad_button);
                    assert_eq!(app.world().resource::<Navigation>().focused, Some(expected));
                    assert!(app.world().get::<Outline>(expected).is_some());
                    assert!(!app.world().resource::<ButtonInput<Key>>().just_pressed(key));
                    assert!(
                        app.world()
                            .resource::<reverserally_core::options_state::Editor>()
                            .controller_navigation
                    );
                    assert_eq!(app.world().resource::<Flow>().action, None);
                }
                send(
                    &mut app,
                    activation_key.clone(),
                    activation_code,
                    activation_button,
                );
                assert_eq!(
                    app.world().resource::<Flow>().action,
                    Some(Action::OpenReplay)
                );
                assert!(
                    !app.world()
                        .resource::<ButtonInput<Key>>()
                        .just_pressed(activation_key.clone())
                );
                app.world_mut().resource_mut::<Flow>().action = None;
                *app.world_mut().get_mut::<Interaction>(buttons[1]).unwrap() = Interaction::None;
                send(
                    &mut app,
                    Key::ArrowUp,
                    KeyCode::ArrowUp,
                    GamepadButton::DPadUp,
                );
                assert_eq!(
                    app.world().resource::<Navigation>().focused,
                    Some(buttons[3])
                );
                send(
                    &mut app,
                    activation_key.clone(),
                    activation_code,
                    activation_button,
                );
                assert_eq!(app.world().resource::<Flow>().action, Some(paging_action));
                assert!(
                    !app.world()
                        .resource::<ButtonInput<Key>>()
                        .just_pressed(activation_key.clone())
                );
                if !controller {
                    app.world_mut().resource_mut::<Flow>().action = None;
                    *app.world_mut().get_mut::<Interaction>(buttons[3]).unwrap() =
                        Interaction::None;
                    send(
                        &mut app,
                        Key::Tab,
                        KeyCode::Tab,
                        GamepadButton::RightTrigger,
                    );
                    assert_eq!(
                        app.world().resource::<Navigation>().focused,
                        Some(buttons[0])
                    );
                    assert!(
                        !app.world()
                            .resource::<ButtonInput<Key>>()
                            .just_pressed(Key::Tab)
                    );
                }
                // Keyboard navigation is confined to results. Other screens retain their own handlers.
                app.world_mut().resource_mut::<Flow>().phase = Phase::Briefing;
                if !controller {
                    send(
                        &mut app,
                        Key::ArrowRight,
                        KeyCode::ArrowRight,
                        GamepadButton::DPadRight,
                    );
                    assert!(
                        app.world()
                            .resource::<ButtonInput<Key>>()
                            .just_pressed(Key::ArrowRight)
                    );
                    assert!(app.world().resource::<Navigation>().focused.is_none());
                }
            }
        }
    }
    #[test]
    fn controller_short_taps_resolve_without_synthetic_driving_keys_and_disconnect_clears() {
        let (mut app, pad) = app();
        button(&mut app, pad, GamepadButton::East, 1.);
        button(&mut app, pad, GamepadButton::East, 0.);
        app.update();
        assert!(
            app.world()
                .resource::<ButtonInput<Key>>()
                .just_pressed(Key::Escape)
        );
        assert!(
            !app.world()
                .resource::<ButtonInput<Key>>()
                .pressed(Key::Escape)
        );
        assert!(
            app.world()
                .resource::<ButtonInput<KeyCode>>()
                .get_pressed()
                .next()
                .is_none()
        );
        let mut editor = app
            .world_mut()
            .resource_mut::<reverserally_core::options_state::Editor>();
        let mut profile = reverserally_engine::keybinds::controller_defaults(0);
        profile.insert("confirm".into(), vec!["Pad1:West".into()]);
        std::sync::Arc::make_mut(&mut editor.saved.keybinds.1).insert(1, profile);
        button(&mut app, pad, GamepadButton::West, 1.);
        app.update();
        assert!(
            app.world()
                .resource::<ButtonInput<Key>>()
                .just_pressed(Key::Enter)
        );
        app.world_mut().write_message(GamepadConnectionEvent::new(
            pad,
            GamepadConnection::Disconnected,
        ));
        app.update();
        assert!(
            !app.world()
                .resource::<ButtonInput<Key>>()
                .pressed(Key::Enter)
        );
        assert!(
            app.world()
                .resource::<reverserally_core::options_state::Editor>()
                .controller_actions
                .held
                .is_empty()
        );
    }
    #[test]
    fn pause_menu_binding_is_independent_of_back_and_only_opens_during_driving() {
        use crate::race_ui::{Flow, Phase};
        let (mut app, pad) = app();
        let mut flow = Flow::new(false);
        flow.phase = Phase::Racing;
        app.insert_resource(flow);
        let tap = |app: &mut App, key| {
            button(app, pad, key, 1.);
            button(app, pad, key, 0.);
            app.update();
            app.world()
                .resource::<ButtonInput<Key>>()
                .just_pressed(Key::Escape)
        };
        assert!(!tap(&mut app, GamepadButton::East));
        assert!(tap(&mut app, GamepadButton::Start));
        // Keyboard opening also follows pause_menu, independently of Back.
        std::sync::Arc::make_mut(
            &mut app
                .world_mut()
                .resource_mut::<reverserally_core::options_state::Editor>()
                .saved
                .keybinds
                .0,
        )
        .insert("pause_menu".into(), vec!["KeyP".into()]);
        app.update();
        for (code, opens) in [(KeyCode::Escape, false), (KeyCode::KeyP, true)] {
            app.world_mut()
                .resource_mut::<ButtonInput<KeyCode>>()
                .press(code);
            resolve(app.world_mut());
            assert_eq!(
                app.world()
                    .resource::<ButtonInput<Key>>()
                    .just_pressed(Key::Escape),
                opens
            );
            app.world_mut()
                .resource_mut::<ButtonInput<KeyCode>>()
                .reset_all();
        }
        let mut profile = reverserally_engine::keybinds::controller_defaults(0);
        profile.insert("pause_menu".into(), vec!["Pad1:West".into()]);
        std::sync::Arc::make_mut(
            &mut app
                .world_mut()
                .resource_mut::<reverserally_core::options_state::Editor>()
                .saved
                .keybinds
                .1,
        )
        .insert(1, profile.clone());
        assert!(!tap(&mut app, GamepadButton::Start));
        assert!(tap(&mut app, GamepadButton::West));
        profile.insert("pause_menu".into(), vec![]);
        std::sync::Arc::make_mut(
            &mut app
                .world_mut()
                .resource_mut::<reverserally_core::options_state::Editor>()
                .saved
                .keybinds
                .1,
        )
        .insert(1, profile);
        assert!(!tap(&mut app, GamepadButton::West));
        app.world_mut()
            .resource_mut::<reverserally_core::options_state::Editor>()
            .open = true;
        assert!(tap(&mut app, GamepadButton::East));
        app.world_mut()
            .resource_mut::<reverserally_core::options_state::Editor>()
            .open = false;
        app.world_mut().resource_mut::<Flow>().phase = Phase::Paused;
        assert!(tap(&mut app, GamepadButton::East));
    }

    #[test]
    fn remapped_keyboard_actions_replace_fixed_menu_keys_and_leave_raw_driving_intact() {
        let (mut app, _) = app();
        std::sync::Arc::make_mut(
            &mut app
                .world_mut()
                .resource_mut::<reverserally_core::options_state::Editor>()
                .saved
                .keybinds
                .0,
        )
        .insert("back".into(), vec!["KeyB".into()]);
        let window = app
            .world_mut()
            .query_filtered::<Entity, With<Window>>()
            .single(app.world())
            .unwrap();
        for (code, key) in [
            (KeyCode::Escape, Key::Escape),
            (KeyCode::KeyB, Key::Character("b".into())),
        ] {
            app.world_mut().write_message(KeyboardInput {
                key_code: code,
                logical_key: key,
                state: ButtonState::Pressed,
                text: None,
                repeat: false,
                window,
            });
            app.update();
            assert_eq!(
                app.world()
                    .resource::<ButtonInput<Key>>()
                    .just_pressed(Key::Escape),
                code == KeyCode::KeyB
            );
            assert!(app.world().resource::<ButtonInput<KeyCode>>().pressed(code));
        }
    }
    /// Space pressed and released within one frame under a held Shift is
    /// still Shift+Space, as a quick real tap or a UI script's tap can be.
    #[test]
    fn a_chord_tapped_within_one_frame_keeps_its_modifier() {
        let (mut app, _) = app();
        app.world_mut()
            .resource_mut::<reverserally_core::options_state::Editor>()
            .open = true;
        let window = app
            .world_mut()
            .query_filtered::<Entity, With<Window>>()
            .single(app.world())
            .unwrap();
        let send = |app: &mut App, code, key, state| {
            app.world_mut().write_message(KeyboardInput {
                key_code: code,
                logical_key: key,
                state,
                text: None,
                repeat: false,
                window,
            });
        };
        send(
            &mut app,
            KeyCode::ShiftLeft,
            Key::Shift,
            ButtonState::Pressed,
        );
        app.update();
        for state in [ButtonState::Pressed, ButtonState::Released] {
            send(&mut app, KeyCode::Space, Key::Space, state);
        }
        app.update();
        let keys = app.world().resource::<ButtonInput<Key>>();
        assert!(keys.just_pressed(Key::Space));
        assert!(keys.pressed(Key::Shift));
        app.update();
        let keys = app.world().resource::<ButtonInput<Key>>();
        assert!(!keys.just_pressed(Key::Space) && !keys.pressed(Key::Shift));
    }
    #[test]
    fn focus_uses_top_modal_and_select_never_leaks_to_background_keyboard() {
        let (mut app, pad) = app();
        app.world_mut()
            .resource_mut::<reverserally_core::options_state::Editor>()
            .open = true;
        let spawn = |world: &mut World, x, y, z| {
            world
                .spawn((
                    Button,
                    ComputedNode {
                        size: Vec2::new(100., 30.),
                        ..default()
                    },
                    UiGlobalTransform::from_translation(Vec2::new(x, y)),
                    InheritedVisibility::VISIBLE,
                    GlobalZIndex(z),
                ))
                .id()
        };
        let background = spawn(app.world_mut(), 10., 10., 0);
        let top = spawn(app.world_mut(), 20., 20., 20);
        let next = spawn(app.world_mut(), 20., 70., 20);
        button(&mut app, pad, GamepadButton::South, 1.);
        app.update();
        assert_eq!(
            *app.world().get::<Interaction>(top).unwrap(),
            Interaction::Pressed
        );
        assert_ne!(
            *app.world().get::<Interaction>(background).unwrap(),
            Interaction::Pressed
        );
        assert!(
            !app.world()
                .resource::<ButtonInput<Key>>()
                .just_pressed(Key::Space)
        );
        button(&mut app, pad, GamepadButton::South, 0.);
        button(&mut app, pad, GamepadButton::DPadDown, 1.);
        app.update();
        assert_eq!(app.world().resource::<Navigation>().focused, Some(next));
        // UI redraws replace entities. Keep the same spatial selection.
        app.world_mut().despawn(next);
        let replacement = spawn(app.world_mut(), 20., 70., 20);
        button(&mut app, pad, GamepadButton::DPadDown, 0.);
        app.update();
        assert_eq!(
            app.world().resource::<Navigation>().focused,
            Some(replacement)
        );
    }
}
