//! Confirmation for user-requested application exit.
mod touch;
use bevy::{input::keyboard::Key, prelude::*, window::WindowCloseRequested};

const PAPER: Color = Color::srgb_u8(220, 230, 238);
const INK: Color = Color::srgb_u8(0, 55, 76);
const BLUE: Color = Color::srgb_u8(0, 108, 150);

#[derive(Resource, Default)]
pub struct Prompt {
    open: bool,
    block_frame: bool,
    saving: bool,
    begin_save: bool,
    pub prior_paused: Option<bool>,
}
impl Prompt {
    pub fn request(&mut self) {
        if !self.saving {
            self.open = true;
        }
    }
    pub fn is_open(&self) -> bool {
        self.open
    }
    /// Saving before exit after the player confirmed.
    pub fn is_saving(&self) -> bool {
        self.saving
    }
    pub fn blocking(&self) -> bool {
        self.open || self.block_frame || self.saving
    }
    pub fn begin_frame(&mut self) {
        self.block_frame = false;
    }
    pub fn cancel(&mut self) {
        self.open = false;
        self.block_frame = true;
    }
    fn answer(&mut self, yes: bool) {
        self.cancel();
        if yes {
            self.confirm();
        }
    }

    pub fn confirm(&mut self) {
        self.saving = true;
        self.begin_save = true;
    }
}

pub fn inactive(world: &World) -> bool {
    world
        .get_resource::<Prompt>()
        .is_none_or(|prompt| !prompt.blocking())
}

pub fn request(commands: &mut Commands) {
    commands.queue(|world: &mut World| {
        // The editor confirms unsaved documents before the application exits.
        if crate::hooks::EditorHooks::get(world)
            .is_some_and(|editor| (editor.intercept_quit)(world))
        {
            return;
        }
        world.init_resource::<Prompt>();
        world.resource_mut::<Prompt>().request();
    });
}

#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct Input;
#[derive(Component)]
struct Overlay;
/// A prompt button: `true` quits.
#[derive(Component)]
pub struct Answer(pub bool);

pub fn configure(app: &mut App) {
    app.init_resource::<Prompt>()
        .init_resource::<ButtonInput<Key>>()
        .add_message::<WindowCloseRequested>()
        .add_message::<AppExit>()
        .add_systems(
            Update,
            (window_requests, input)
                .chain()
                .in_set(Input)
                .before(crate::options_state::Input),
        )
        .add_systems(PostUpdate, (menu_requests, paint).chain())
        .add_systems(Last, drain_saves.before(bevy::window::ExitSystems));
}

pub fn drain_saves(world: &mut World) {
    let begin = {
        let mut prompt = world.resource_mut::<Prompt>();
        if !prompt.saving {
            return;
        }
        std::mem::take(&mut prompt.begin_save)
    };
    let menu = crate::hooks::MenuHooks::get(world);
    let menu_saved = menu.map_or(Some(true), |menu| (menu.poll_quit_save)(world, begin));
    let options = world
        .get_resource_mut::<crate::options_state::Editor>()
        .map_or(Some(Ok(())), |mut editor| {
            editor
                .poll_quit_save(begin)
                .map(|res| res.map_err(str::to_owned))
        });
    if let (Some(menu_saved), Some(options_saved)) = (menu_saved, options) {
        world.resource_mut::<Prompt>().saving = false;
        if menu_saved && options_saved.is_ok() {
            world.write_message(AppExit::Success);
        } else if let Err(error) = options_saved
            && let Some(menu) = menu
        {
            (menu.report_error)(world, &error);
        }
    }
}

fn window_requests(
    mut commands: Commands,
    mut prompt: ResMut<Prompt>,
    mut closes: MessageReader<WindowCloseRequested>,
    benchmark: Option<Res<crate::benchmark::Run>>,
) {
    prompt.begin_frame();
    if closes.read().count() > 0 && benchmark.is_none() {
        request(&mut commands);
    }
}

fn menu_requests(world: &mut World) {
    if crate::hooks::MenuHooks::get(world).is_some_and(|menu| (menu.take_quit_request)(world)) {
        world.resource_mut::<Prompt>().request();
    }
}

fn input(
    mut prompt: ResMut<Prompt>,
    mut keys: ResMut<ButtonInput<Key>>,
    buttons: Query<(&Interaction, &Answer), Changed<Interaction>>,
    window: Single<&Window>,
) {
    if !prompt.open {
        return;
    }
    if !window.focused {
        keys.reset_all();
        return;
    }
    if keys.just_pressed(Key::Escape) {
        prompt.answer(false);
    } else if crate::input::confirm_pressed(&keys) {
        prompt.answer(true);
    } else {
        for (interaction, answer) in &buttons {
            if *interaction == Interaction::Pressed {
                prompt.answer(answer.0);
                break;
            }
        }
    }
    keys.reset_all();
}

fn text(commands: &mut Commands, parent: Entity, value: &str, size: f32, color: Color) {
    commands.spawn((
        Text::new(value),
        TextFont {
            font_size: FontSize::Px(size),
            ..default()
        },
        TextColor(color),
        ChildOf(parent),
    ));
}

fn paint(
    mut commands: Commands,
    prompt: Res<Prompt>,
    old: Query<Entity, With<Overlay>>,
    editor: Option<Res<crate::options_state::Editor>>,
    scale: Option<Res<UiScale>>,
    mut previous: Local<Option<(bool, bool, u32)>>,
) {
    let android = editor.is_some_and(|editor| editor.android_app());
    let factor = if android {
        1. / scale.map_or(1., |scale| scale.0)
    } else {
        1.
    };
    let state = (prompt.open, android, factor.to_bits());
    if *previous == Some(state) {
        return;
    }
    *previous = Some(state);
    for entity in &old {
        commands.entity(entity).despawn();
    }
    if !prompt.open {
        return;
    }
    let overlay = commands
        .spawn((
            Overlay,
            GlobalZIndex(20000),
            Interaction::default(),
            bevy::ui::FocusPolicy::Block,
            Node {
                position_type: PositionType::Absolute,
                width: percent(100),
                height: percent(100),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            BackgroundColor(Color::srgba(0., 0.03, 0.05, 0.8)),
        ))
        .id();
    if android {
        touch::draw(&mut commands, overlay, factor);
        return;
    }
    let panel = commands
        .spawn((
            Node {
                width: percent(90),
                max_width: px(if android { 480. } else { 680. } * factor),
                padding: UiRect::all(px(if android { 16. } else { 30. } * factor)),
                flex_direction: FlexDirection::Column,
                row_gap: px(18. * factor),
                ..default()
            },
            BackgroundColor(PAPER),
            ChildOf(overlay),
        ))
        .id();
    text(&mut commands, panel, "Quit game?", 26. * factor, BLUE);
    text(
        &mut commands,
        panel,
        "Do you want to quit the game?",
        20. * factor,
        INK,
    );
    let actions = commands
        .spawn((
            Node {
                column_gap: px(14. * factor),
                justify_content: JustifyContent::End,
                ..default()
            },
            ChildOf(panel),
        ))
        .id();
    for (value, yes) in [("Yes", true), ("No", false)] {
        let value = if android {
            if yes { "Quit" } else { "Keep playing" }
        } else {
            value
        };
        let button = commands
            .spawn((
                Button,
                Answer(yes),
                Node {
                    width: px(if android {
                        if yes { 104. } else { 160. }
                    } else {
                        110.
                    } * factor),
                    height: px(if android { 52. } else { 36. } * factor),
                    border: UiRect::all(px(2)),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    ..default()
                },
                BorderColor::all(Color::NONE),
                BackgroundColor(INK),
                ChildOf(actions),
            ))
            .id();
        text(&mut commands, button, value, 18. * factor, PAPER);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn yes_button_exits_and_navigation_keys_do_not_answer_repeated_quit_requests() {
        let mut app = App::new();
        configure(&mut app);
        let window = app
            .world_mut()
            .spawn(Window {
                focused: true,
                ..default()
            })
            .id();
        for _ in 0..2 {
            app.world_mut()
                .write_message(WindowCloseRequested { window });
            app.update();
            assert!(app.world().resource::<Prompt>().open);
            assert!(app.world().resource::<Messages<AppExit>>().is_empty());
        }
        for key in [
            Key::ArrowLeft,
            Key::ArrowRight,
            Key::ArrowUp,
            Key::ArrowDown,
            Key::Tab,
        ] {
            app.world_mut()
                .resource_mut::<ButtonInput<Key>>()
                .press(key);
            app.update();
            assert!(app.world().resource::<Prompt>().open);
            assert!(app.world().resource::<Messages<AppExit>>().is_empty());
            for (_, border) in app
                .world_mut()
                .query::<(&Answer, &BorderColor)>()
                .iter(app.world())
            {
                assert_eq!(*border, BorderColor::all(Color::NONE));
            }
        }
        let yes = app
            .world_mut()
            .query::<(Entity, &Answer)>()
            .iter(app.world())
            .find(|(_, answer)| answer.0)
            .unwrap()
            .0;
        *app.world_mut().get_mut::<Interaction>(yes).unwrap() = Interaction::Pressed;
        app.update();
        assert_eq!(app.world().resource::<Messages<AppExit>>().len(), 1);
    }
}
