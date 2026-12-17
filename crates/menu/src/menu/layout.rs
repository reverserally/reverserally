//! Main menu layout and shared widgets.
use super::*;

#[derive(Component)]
pub struct Selected;

pub fn label(
    commands: &mut Commands,
    parent: Entity,
    text: impl Into<String>,
    x: f32,
    y: f32,
    size: f32,
    color: Color,
) {
    commands.spawn((
        Text::new(text),
        TextFont {
            font_size: FontSize::Px(size),
            ..default()
        },
        TextColor(color),
        Node {
            position_type: PositionType::Absolute,
            left: px(x),
            top: px(y),
            ..default()
        },
        ChildOf(parent),
    ));
}

pub fn button(
    commands: &mut Commands,
    parent: Entity,
    text: impl Into<String>,
    rect: [f32; 4],
    action: Option<Action>,
    selected: bool,
    outlined: bool,
) -> Entity {
    let color = if selected {
        PAPER
    } else if action.is_some() {
        BLUE
    } else {
        MUTED
    };
    button_colored(
        commands,
        parent,
        text,
        rect,
        action,
        ButtonStyle {
            selected,
            outlined,
            color,
        },
    )
}

/// How a menu button draws: the selected fill, an outline and the text colour.
#[derive(Clone, Copy)]
pub struct ButtonStyle {
    pub selected: bool,
    pub outlined: bool,
    pub color: Color,
}

pub fn button_colored(
    commands: &mut Commands,
    parent: Entity,
    text: impl Into<String>,
    rect: [f32; 4],
    action: Option<Action>,
    style: ButtonStyle,
) -> Entity {
    button_sized(commands, parent, text, rect, action, style, None)
}

/// [`button_colored`] with its label at `font` px instead of the size its
/// height and action choose.
pub fn button_sized(
    commands: &mut Commands,
    parent: Entity,
    text: impl Into<String>,
    rect: [f32; 4],
    action: Option<Action>,
    style: ButtonStyle,
    font: Option<f32>,
) -> Entity {
    let ButtonStyle {
        selected,
        outlined,
        color,
    } = style;
    let [x, y, w, h] = rect;
    let car_picker = matches!(action, Some(Action::OpenCars(_)));
    let mut entity = commands.spawn((
        Node {
            position_type: PositionType::Absolute,
            left: px(x),
            top: px(y),
            width: px(w),
            height: px(h),
            padding: UiRect::horizontal(px(if car_picker {
                3.
            } else if w <= 50. || h == COMPACT_ROW_HEIGHT {
                2.
            } else {
                8.
            })),
            align_items: AlignItems::Center,
            justify_content: if car_picker {
                JustifyContent::FlexStart
            } else {
                JustifyContent::Center
            },
            border: UiRect::all(px(if outlined { 2. } else { 0. })),
            overflow: Overflow::clip(),
            ..default()
        },
        BorderColor::all(if selected && outlined {
            PAPER
        } else if action.is_some() {
            INK
        } else {
            MUTED
        }),
        BackgroundColor(if selected { BLUE } else { PAPER }),
        ChildOf(parent),
    ));
    if let Some(action) = action {
        entity.insert((Button, action));
        if matches!(action, Action::RaceSlider(_)) {
            entity.insert(bevy::ui::RelativeCursorPosition::default());
        }
    }
    if selected {
        entity.insert(Selected);
    }
    entity.with_children(|p| {
        p.spawn((Node {
            min_width: px(0),
            overflow: Overflow::clip(),
            ..default()
        },))
            .with_children(|label| {
                label.spawn((
                    Text::new(text),
                    TextLayout::no_wrap(),
                    TextFont {
                        font_size: FontSize::Px(if let Some(font) = font {
                            font
                        } else if h == COMPACT_ROW_HEIGHT {
                            13.
                        } else if car_picker || h < 25. {
                            15.
                        } else if h >= 100. {
                            32.
                        } else if matches!(action, Some(Action::Track(_))) && h <= 25. {
                            // Track grid cells.
                            14.
                        } else if matches!(action, Some(Action::Track(_))) && w < 160. {
                            16.
                        } else if matches!(
                            action,
                            Some(Action::Distance | Action::QualifyingDistance)
                        ) {
                            18.
                        } else {
                            20.
                        }),
                        ..default()
                    },
                    TextColor(color),
                ));
                if outlined
                    && matches!(
                        action,
                        Some(Action::EditProfile(
                            EditAction::Name | EditAction::ShortName | EditAction::Folder
                        ))
                    )
                {
                    label.spawn((
                        profile_editor::Caret,
                        Node {
                            width: px(2.),
                            height: px(20.),
                            flex_shrink: 0.,
                            align_self: AlignSelf::Center,
                            ..default()
                        },
                        BackgroundColor(color),
                    ));
                }
            });
        if matches!(action, Some(Action::OpenFolders | Action::ChooseCarPack)) {
            // A filled border triangle avoids relying on the menu font's glyphs.
            p.spawn((
                Node {
                    width: px(12.),
                    height: px(8.),
                    flex_shrink: 0.,
                    margin: UiRect::left(px(8.)),
                    border: UiRect {
                        left: px(6.),
                        right: px(6.),
                        top: px(8.),
                        bottom: px(0.),
                    },
                    ..default()
                },
                BorderColor {
                    top: color,
                    ..BorderColor::all(Color::NONE)
                },
            ));
        }
    });
    entity.id()
}

pub fn roster_car_thumbnail(
    commands: &mut Commands,
    parent: Entity,
    menu: &Menu,
    profile: usize,
    rect: [f32; 4],
) {
    if let Some((_, image)) = menu.roster_car_images.iter().find(|(i, _)| *i == profile) {
        car_picker::thumbnail(commands, parent, image, rect);
    }
}

pub fn line(commands: &mut Commands, parent: Entity, x: f32, y: f32, width: f32) {
    commands.spawn((
        Node {
            position_type: PositionType::Absolute,
            left: px(x),
            top: px(y),
            width: px(width),
            height: px(2),
            ..default()
        },
        BackgroundColor(MUTED),
        ChildOf(parent),
    ));
}

/// Height of the densest setting rows, whose buttons use smaller text.
pub const COMPACT_ROW_HEIGHT: f32 = 22.;

pub fn paint(
    mut commands: Commands,
    mut menu: ResMut<Menu>,
    old: Query<Entity, With<Page>>,
    preview: Res<reverserally_core::preview::State>,
    mut revision: Local<u64>,
    window: Query<&Window>,
    scale: Option<Res<UiScale>>,
) {
    if !menu.dirty && *revision == preview.revision {
        return;
    }
    menu.dirty = false;
    *revision = preview.revision;
    for entity in &old {
        commands.entity(entity).despawn();
    }
    let outer = commands
        .spawn((
            Page,
            Node {
                width: percent(100),
                height: percent(100),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
        ))
        .id();
    if menu.modals.driver_picker.is_some() {
        // Include the margins around the centered menu in outside-click dismissal.
        commands.entity(outer).insert((
            Button,
            Action::DismissDriverPicker,
            BackgroundColor(PAPER),
        ));
    } else if menu.modals.random_tracks.open {
        commands.entity(outer).insert((
            Button,
            Action::RandomTracks(track_picker::Edit::Cancel),
            BackgroundColor(PAPER),
        ));
    }
    let root = commands
        .spawn((
            Node {
                width: px(1040),
                height: px(770),
                ..default()
            },
            ChildOf(outer),
        ))
        .id();
    if menu.android_app() {
        let fallback = Window::default();
        touch::draw(
            &mut commands,
            root,
            &mut menu,
            &preview,
            window.iter().next().unwrap_or(&fallback),
            scale.map_or(1., |s| s.0),
        );
        return;
    }
    if menu.modals.resume_keybinds {
        modals::draw_overlays(&mut commands, root, &menu, &preview);
        modals::draw_notice(&mut commands, root, &menu);
        return;
    }
    if menu.modals.options_open {
        modals::draw_notice(&mut commands, root, &menu);
        return;
    }
    if modals::draw_browser(&mut commands, root, &menu) {
        modals::draw_notice(&mut commands, root, &menu);
        return;
    }
    if menu.discovery.is_some() {
        discovery::draw(&mut commands, root, &menu);
        modals::draw_overlays(&mut commands, root, &menu, &preview);
        modals::draw_notice(&mut commands, root, &menu);
        return;
    }
    if menu.lobby.as_ref().is_some_and(|s| !s.editing) {
        lobby::draw(&mut commands, root, &menu);
        if menu.modals.car_dropdown {
            car_picker::dropdown(&mut commands, root, &menu);
        }
        modals::draw_notice(&mut commands, root, &menu);
        return;
    }
    setup::draw(&mut commands, root, &mut menu);
    modals::draw_overlays(&mut commands, root, &menu, &preview);
    modals::draw_notice(&mut commands, root, &menu);
}
