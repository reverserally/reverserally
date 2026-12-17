//! Shared logical-pixel widgets for the mobile menus.
use bevy::prelude::*;

pub const BACKGROUND: Color = Color::srgb_u8(13, 22, 33);
pub const PANEL: Color = Color::srgb_u8(24, 38, 53);
pub const RAISED: Color = Color::srgb_u8(34, 52, 70);
pub const BORDER: Color = Color::srgb_u8(51, 73, 92);
pub const TEXT: Color = Color::srgb_u8(237, 243, 246);
pub const MUTED: Color = Color::srgb_u8(153, 175, 193);
pub const ACCENT: Color = Color::srgb_u8(109, 220, 207);
pub const DANGER: Color = Color::srgb_u8(255, 149, 139);

#[derive(Clone, Copy)]
pub enum Tone {
    Primary,
    Secondary,
    Quiet,
    Danger,
    Selected,
}
#[derive(Component)]
pub struct DragControl;
#[derive(Component)]
pub struct ButtonColors {
    normal: Color,
    hover: Color,
}

pub fn paint_buttons(mut buttons: Query<(&Interaction, &ButtonColors, &mut BackgroundColor)>) {
    for (interaction, colors, mut background) in &mut buttons {
        background.0 = if *interaction == Interaction::None {
            colors.normal
        } else {
            colors.hover
        };
    }
}

pub struct Ui<'a, 'w, 's> {
    pub commands: &'a mut Commands<'w, 's>,
    pub unit: f32,
}
impl<'a, 'w, 's> Ui<'a, 'w, 's> {
    pub fn new(commands: &'a mut Commands<'w, 's>, scale: f32) -> Self {
        Self {
            commands,
            unit: 1. / scale.max(0.01),
        }
    }
    pub fn p(&self, value: f32) -> Val {
        px(value * self.unit)
    }
    pub fn column(&mut self, parent: Entity, gap: f32) -> Entity {
        self.commands
            .spawn((
                Node {
                    flex_direction: FlexDirection::Column,
                    row_gap: self.p(gap),
                    min_width: px(0),
                    ..default()
                },
                ChildOf(parent),
            ))
            .id()
    }
    pub fn row(&mut self, parent: Entity, gap: f32) -> Entity {
        self.commands
            .spawn((
                Node {
                    column_gap: self.p(gap),
                    align_items: AlignItems::Center,
                    min_width: px(0),
                    flex_shrink: 0.,
                    ..default()
                },
                ChildOf(parent),
            ))
            .id()
    }
    /// A row whose children wrap onto more lines when they do not fit.
    pub fn wrap(&mut self, parent: Entity, gap: f32) -> Entity {
        let row = self.row(parent, gap);
        let gap = self.p(gap);
        self.commands
            .entity(row)
            .entry::<Node>()
            .and_modify(move |mut node| {
                node.flex_wrap = FlexWrap::Wrap;
                node.row_gap = gap;
            });
        row
    }
    pub fn grow(&mut self, entity: Entity) {
        self.commands
            .entity(entity)
            .entry::<Node>()
            .and_modify(|mut node| {
                node.flex_grow = 1.;
                node.flex_basis = px(0);
                node.min_width = px(0);
            });
    }
    pub fn text(
        &mut self,
        parent: Entity,
        value: impl Into<String>,
        size: f32,
        color: Color,
    ) -> Entity {
        let value = value.into();
        let font = if crate::ui_font::label_covers(&value) {
            crate::ui_font::LABEL
        } else {
            default()
        };
        self.commands
            .spawn((
                Text::new(value),
                TextFont {
                    font: font.into(),
                    font_size: FontSize::Px(size * self.unit),
                    ..default()
                },
                TextColor(color),
                Node::default(),
                ChildOf(parent),
            ))
            .id()
    }
    pub fn title(&mut self, parent: Entity, value: impl Into<String>) {
        self.text(parent, value, 24., TEXT);
    }
    pub fn note(&mut self, parent: Entity, value: impl Into<String>) {
        self.text(parent, value, 16., MUTED);
    }
    pub fn card(&mut self, parent: Entity) -> Entity {
        self.commands
            .spawn((
                Node {
                    width: percent(100),
                    flex_direction: FlexDirection::Column,
                    row_gap: self.p(12.),
                    padding: UiRect::all(self.p(16.)),
                    flex_shrink: 0.,
                    min_width: px(0),
                    border: UiRect::all(self.p(1.)),
                    border_radius: BorderRadius::all(self.p(12.)),
                    ..default()
                },
                BackgroundColor(PANEL),
                BorderColor::all(BORDER),
                ChildOf(parent),
            ))
            .id()
    }
    pub fn button<A: Component>(
        &mut self,
        parent: Entity,
        value: &str,
        action: Option<A>,
        tone: Tone,
    ) -> Entity {
        let enabled = action.is_some();
        let (background, foreground, border) = match tone {
            Tone::Primary => (ACCENT, BACKGROUND, ACCENT),
            Tone::Selected => (RAISED, ACCENT, ACCENT),
            Tone::Danger => (PANEL, DANGER, BORDER),
            Tone::Quiet => (BACKGROUND, TEXT, BACKGROUND),
            Tone::Secondary => (PANEL, TEXT, BORDER),
        };
        let (background, foreground, border) = if enabled {
            (background, foreground, border)
        } else {
            (PANEL, MUTED, BORDER)
        };
        let entity = self
            .commands
            .spawn((
                Node {
                    min_height: self.p(48.),
                    min_width: self.p(48.),
                    padding: UiRect::axes(self.p(16.), self.p(10.)),
                    align_items: AlignItems::Center,
                    justify_content: JustifyContent::Center,
                    flex_shrink: 0.,
                    border: UiRect::all(self.p(1.)),
                    border_radius: BorderRadius::all(self.p(8.)),
                    ..default()
                },
                BackgroundColor(background),
                BorderColor::all(border),
                ButtonColors {
                    normal: background,
                    hover: if matches!(tone, Tone::Primary) {
                        Color::srgb_u8(148, 238, 227)
                    } else {
                        RAISED
                    },
                },
                ChildOf(parent),
            ))
            .id();
        if let Some(action) = action {
            self.commands.entity(entity).insert((Button, action));
        }
        if !value.is_empty() {
            let label = self.text(entity, value, 19., if enabled { foreground } else { MUTED });
            self.commands
                .entity(label)
                .insert(TextLayout::no_wrap())
                .entry::<Node>()
                .and_modify(|mut node| node.flex_shrink = 0.);
        }
        entity
    }
    /// Makes a card a button that lights up under the finger.
    pub fn tappable<A: Component>(&mut self, card: Entity, action: A) {
        self.commands.entity(card).insert((
            Button,
            action,
            ButtonColors {
                normal: PANEL,
                hover: RAISED,
            },
        ));
    }
    pub fn swatch<A: Component>(&mut self, parent: Entity, rgb: [u8; 3], action: A) {
        let color = Color::srgb_u8(rgb[0], rgb[1], rgb[2]);
        let entity = self.button(parent, "", Some(action), Tone::Secondary);
        let size = self.p(48.);
        self.commands
            .entity(entity)
            .insert((
                BackgroundColor(color),
                ButtonColors {
                    normal: color,
                    hover: color,
                },
            ))
            .entry::<Node>()
            .and_modify(move |mut node| {
                node.width = size;
                node.height = size;
                node.padding = UiRect::ZERO;
            });
    }
    pub fn choice<A: Component>(
        &mut self,
        parent: Entity,
        title: &str,
        detail: &str,
        action: Option<A>,
        selected: bool,
    ) -> Entity {
        let entity = self.button(
            parent,
            "",
            action,
            if selected {
                Tone::Selected
            } else {
                Tone::Secondary
            },
        );
        let column = self.column(entity, 3.);
        self.grow(column);
        self.text(column, title, 21., if selected { ACCENT } else { TEXT });
        if !detail.is_empty() {
            self.note(column, detail);
        }
        entity
    }
    pub fn stepper<A: Component>(
        &mut self,
        parent: Entity,
        value: &str,
        minus: Option<A>,
        plus: Option<A>,
    ) {
        self.stepper_sized(parent, value, 82., minus, plus);
    }
    /// A stepper whose value takes `width` logical pixels.
    pub fn stepper_sized<A: Component>(
        &mut self,
        parent: Entity,
        value: &str,
        width: f32,
        minus: Option<A>,
        plus: Option<A>,
    ) {
        self.button(parent, "-", minus, Tone::Secondary);
        let caption = self.text(parent, value, 21., TEXT);
        let width = self.p(width);
        self.commands.entity(caption).insert((
            TextLayout::justify(Justify::Center),
            Node {
                width,
                min_width: width,
                justify_self: JustifySelf::Center,
                ..default()
            },
        ));
        self.button(parent, "+", plus, Tone::Secondary);
    }
    /// A screen laid out for a phone held sideways: a rail down the left
    /// edge with Back, the title and the screen's actions, and the content
    /// beside it using the full height. Returns the content column and the
    /// action column. Actions gather at the rail's foot, under the thumb; a
    /// growing child pushes the actions after it down there and keeps the
    /// ones before it under the title. The rail scrolls when a short screen
    /// cannot fit all of it.
    pub fn screen<A: Component>(
        &mut self,
        root: Entity,
        title: &str,
        context: &str,
        back: Option<A>,
    ) -> (Entity, Entity) {
        let unit = self.unit;
        self.commands
            .entity(root)
            .insert(BackgroundColor(BACKGROUND))
            .entry::<Node>()
            .and_modify(move |mut node| {
                node.padding = UiRect::all(px(12. * unit));
                node.flex_direction = FlexDirection::Row;
                node.column_gap = px(12. * unit);
                node.justify_content = JustifyContent::Start;
                node.align_items = AlignItems::Stretch;
            });
        let rail = self.column(root, 10.);
        let (min, max) = (self.p(RAIL_MIN), self.p(RAIL_MAX));
        self.commands
            .entity(rail)
            .insert(ScrollPosition::default())
            .entry::<Node>()
            .and_modify(move |mut node| {
                node.width = percent(26);
                node.min_width = min;
                node.max_width = max;
                node.flex_shrink = 0.;
                node.min_height = px(0);
                node.overflow = Overflow::scroll_y();
            });
        scroll(self.commands, rail, &format!("rail-{title}"));
        if back.is_some() {
            let button = self.button(rail, "Back", back, Tone::Secondary);
            self.commands
                .entity(button)
                .entry::<Node>()
                .and_modify(|mut node| node.align_self = AlignSelf::Start);
        }
        let titles = self.column(rail, 2.);
        if !context.is_empty() {
            self.text(titles, context, 13., ACCENT);
        }
        self.text(titles, title, 24., TEXT);
        let footer = self.column(rail, 8.);
        self.commands
            .entity(footer)
            .entry::<Node>()
            .and_modify(|mut node| {
                node.flex_grow = 1.;
                node.flex_shrink = 0.;
                node.justify_content = JustifyContent::End;
                node.align_items = AlignItems::Stretch;
            });
        let body = self.column(root, 12.);
        self.commands
            .entity(body)
            .insert(ScrollPosition::default())
            .entry::<Node>()
            .and_modify(|mut node| {
                node.flex_grow = 1.;
                node.flex_basis = px(0);
                node.min_height = px(0);
                node.overflow = Overflow::scroll_y();
            });
        (body, footer)
    }
    /// A row of buttons sharing its width equally, such as a pair in the rail.
    pub fn split(&mut self, parent: Entity, buttons: Vec<Entity>) {
        let row = self.row(parent, 8.);
        self.commands.entity(row).add_children(&buttons);
        for button in buttons {
            self.grow(button);
        }
    }
    /// A grid of equal columns at least `min` logical pixels wide, as many as
    /// fit across, for lists of tracks or drivers on a wide screen.
    pub fn grid(&mut self, parent: Entity, min: f32, gap: f32) -> Entity {
        let (min, gap) = (min * self.unit, self.p(gap));
        self.commands
            .spawn((
                Node {
                    display: Display::Grid,
                    width: percent(100),
                    grid_template_columns: vec![RepeatedGridTrack::minmax(
                        GridTrackRepetition::AutoFill,
                        MinTrackSizingFunction::Px(min),
                        MaxTrackSizingFunction::Fraction(1.),
                    )],
                    column_gap: gap,
                    row_gap: gap,
                    flex_shrink: 0.,
                    min_width: px(0),
                    ..default()
                },
                ChildOf(parent),
            ))
            .id()
    }
}

/// The side rail's width, logical pixels, within which it takes a quarter of
/// the screen.
const RAIL_MIN: f32 = 168.;
const RAIL_MAX: f32 = 240.;

#[derive(Component)]
pub struct ScrollKey(pub String);

pub fn scroll(commands: &mut Commands, entity: Entity, key: &str) {
    commands.entity(entity).insert(ScrollKey(key.into()));
}

pub fn image(ui: &mut Ui, parent: Entity, handle: &Handle<Image>, size: f32) {
    ui.commands.spawn((
        ImageNode::new(handle.clone()),
        Node {
            width: ui.p(size),
            height: ui.p(size),
            align_self: AlignSelf::Center,
            ..default()
        },
        ChildOf(parent),
    ));
}

pub fn usable_rect(window: &Window) -> Rect {
    #[cfg(feature = "android-spike")]
    {
        crate::android::usable_rect(window)
    }
    #[cfg(not(feature = "android-spike"))]
    {
        Rect::from_corners(Vec2::ZERO, window.size())
    }
}
