//! Persistent names and hold-to-peek car cards. Input and layout never enter the native session.
use super::*;
use bevy::ecs::system::SystemParam;
use reverserally_core::input::ShortcutInput;
use reverserally_engine::settings::HudPositions;

use modern::{DIM, FAINT, SOFT, TIMER, WARNING};
use reverserally_core::ui_theme::ON_YELLOW;

/// Card layout units, before Car HUD scale. The top line holds the name; the
/// second the consumable percentages and, for humans, the last lap.
const HUMAN_WIDTH: f32 = 200.;
/// The accent stripe sits in the left padding, so text keeps its place
/// whether or not the card has one.
const PADDING: [f32; 4] = [8., 6., 4., 5.];
/// AI cards carry no stripe, so their sides stay tight.
const AI_PADDING: [f32; 4] = [4., 4., PADDING[2], PADDING[3]];
const STRIPE: f32 = 3.;
/// Each AI percentage takes room for `100%` in the small font and starts at
/// the same place whatever it shows.
const READING_WIDTH: f32 = 27.;
const READING_GAP: f32 = 5.;
/// Human percentages sit centred on bars a little wider than `100%`.
const BAR_READING_WIDTH: f32 = 33.;
const BAR_READING_GAP: f32 = 4.;
/// AI cards are as wide as three full readings; their lap count follows the
/// name, and their service tag takes its place.
const AI_WIDTH: f32 = AI_PADDING[0] + 3. * READING_WIDTH + 2. * READING_GAP + AI_PADDING[1];
const LINE: f32 = 20.;
const DETAIL_LINE: f32 = 14.;
const LINE_GAP: f32 = 1.;
/// A pit box meter's bar.
pub(super) const METER_BLOCK: f32 = 16.;
/// Cards overlap each other, so they take the glass's colour opaque.
pub(super) const BACKGROUND: Color = reverserally_core::ui_theme::SOLID;
/// The selected driver's frame, hidden until a card or label needs it.
fn selection_outline() -> Outline {
    Outline::new(
        px(0),
        px(0),
        reverserally_core::ui_theme::rgb(reverserally_core::ui_theme::YELLOW),
    )
}
/// Modern's fuel-warning amber, darkened to sit under white text.
const WARNING_BACKGROUND: Color = Color::srgb(88. / 255., 66. / 255., 25. / 255.);

#[derive(Resource)]
pub struct Preferences {
    pub scale: u16,
    pub slow_motion: bool,
    pub pit_meter: bool,
}

impl From<&reverserally_engine::settings::Effects> for Preferences {
    fn from(effects: &reverserally_engine::settings::Effects) -> Self {
        Self {
            scale: effects.car_hud_scale,
            slow_motion: effects.car_hud_slow_motion,
            pit_meter: effects.pit_meter,
        }
    }
}

impl Preferences {
    pub fn simulation_rate(
        &self,
        input: (&ButtonInput<KeyCode>, &reverserally_core::input::Shortcuts),
        sim: &Simulation,
        view: &reverserally_core::render_shared::ViewState,
        flow: &crate::race_ui::Flow,
        focused: bool,
    ) -> f64 {
        let (keys, hotkeys) = input;
        if self.slow_motion
            && available(sim, view, flow, focused)
            && flow.phase == crate::race_ui::Phase::Racing
            && !view.paused
            && sim.playback.is_none()
            && !sim.rewinding()
            && (hotkeys.pressed(keys, "peek_humans") || hotkeys.pressed(keys, "peek_all"))
        {
            0.25
        } else {
            1.
        }
    }
}

fn available(
    sim: &Simulation,
    view: &reverserally_core::render_shared::ViewState,
    flow: &crate::race_ui::Flow,
    focused: bool,
) -> bool {
    focused
        && !view.hud_hidden
        && !sim.failed
        && matches!(
            flow.phase,
            crate::race_ui::Phase::Racing | crate::race_ui::Phase::Countdown
        )
        && flow.save_dialog.is_none()
        && sim.script.is_none()
        && sim.log.settings.benchmark.is_none()
}

/// Name label layout units, before Car HUD scale. Short names are exactly three
/// characters, so every label has the same size and overlap is decided before layout.
const NAME_HEIGHT: f32 = 18.;
/// The badge's inset from the label's left, top and bottom edges, and the
/// space after it; the name's glyphs leave about the same at the right edge.
const NAME_PADDING: [f32; 4] = [3., 3., 0., 0.];
/// The position's yellow badge, fitting "24" in Fira Mono.
const NAME_POSITION: f32 = 14.;
const NAME_GAP: f32 = 3.;
/// Three Fira Mono advances at the name's small size, 19.8 rounded up.
const NAME_WIDTH: f32 = 20.;

fn name_size() -> Vec2 {
    Vec2::new(
        NAME_PADDING[0] + NAME_POSITION + NAME_GAP + NAME_WIDTH + NAME_PADDING[1],
        NAME_HEIGHT,
    )
}

#[derive(Component)]
struct NameTag {
    slot: usize,
    human: bool,
    /// Scale currently applied to `scaled`.
    k: f32,
    scaled: Vec<Entity>,
    position: Entity,
    name: Entity,
}

/// Base geometry of a car overlay part. Sizes and fonts scale directly rather than
/// through a UI transform, so text is rasterized sharply at every Car HUD scale.
#[derive(Component, Clone, Copy, Default)]
pub(super) struct Metric {
    pub width: Option<f32>,
    pub height: Option<f32>,
    /// Left, right, top, bottom.
    pub padding: [f32; 4],
    pub gap: f32,
    pub border: f32,
    pub font: Option<f32>,
}

impl Metric {
    fn apply(&self, k: f32, node: &mut Node, font: Option<Mut<TextFont>>) {
        if let Some(width) = self.width {
            node.width = px(width * k);
        }
        if let Some(height) = self.height {
            node.height = px(height * k);
        }
        let [left, right, top, bottom] = self.padding.map(|v| px(v * k));
        node.padding = UiRect::new(left, right, top, bottom);
        node.column_gap = px(self.gap * k);
        node.row_gap = px(self.gap * k);
        node.border = UiRect::all(px(self.border * k));
        if let (Some(size), Some(mut font)) = (self.font, font) {
            font.font_size = FontSize::Px(size * k);
        }
    }
}

/// Restyles `parts` only when Car HUD or UI scale changes.
pub(super) fn rescale(
    k: f32,
    current: &mut f32,
    parts: &[Entity],
    nodes: &mut Query<&mut Node>,
    metrics: &Query<&Metric>,
    fonts: &mut Query<&mut TextFont>,
) {
    if *current == k {
        return;
    }
    *current = k;
    for &part in parts {
        let metric = *metrics.get(part).unwrap();
        metric.apply(
            k,
            &mut nodes.get_mut(part).unwrap(),
            fonts.get_mut(part).ok(),
        );
    }
}

/// A percentage drawn over its own bar: the slot is the empty track, the fill
/// grows from the left in the meter colour darkened under white text.
#[derive(Clone, Copy)]
pub(super) struct BarReading {
    pub slot: Entity,
    pub fill: Entity,
    pub value: Entity,
}

/// How far the fill leans from the card's background toward the meter colour.
pub(super) const BAR_FILL_MIX: f32 = 0.6;
/// The empty part of a bar reading.
pub(super) const BAR_TRACK: Color = Color::srgb(40. / 255., 46. / 255., 51. / 255.);

pub(super) fn bar_fill(rgb: [u8; 3]) -> Color {
    BACKGROUND.mix(&reverserally_core::ui_theme::rgb(rgb), BAR_FILL_MIX)
}

pub(super) fn spawn_bar_reading(
    commands: &mut Commands,
    parts: &mut Vec<Entity>,
    parent: Entity,
    width: Option<f32>,
    height: f32,
) -> BarReading {
    let slot = card_box(
        commands,
        parts,
        parent,
        Node {
            flex_shrink: 0.,
            flex_grow: if width.is_none() { 1. } else { 0. },
            flex_basis: if width.is_none() { px(0) } else { Val::Auto },
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            overflow: Overflow::clip(),
            ..default()
        },
        Metric {
            width,
            height: Some(height),
            ..default()
        },
    );
    commands.entity(slot).insert(BackgroundColor(BAR_TRACK));
    // Spawned before the value so the value draws over it.
    let fill = card_box(
        commands,
        parts,
        slot,
        Node {
            position_type: PositionType::Absolute,
            left: px(0),
            top: px(0),
            bottom: px(0),
            width: percent(0),
            ..default()
        },
        Metric::default(),
    );
    commands.entity(fill).insert(BackgroundColor::default());
    let value = card_text(
        commands,
        parts,
        slot,
        reverserally_core::ui_theme::FONT_SMALL,
        WHITE,
    );
    BarReading { slot, fill, value }
}

/// Percentage and bar colour per meter: tyres, damage, fuel. Tyres turn
/// Modern's rain blue on wets.
pub(super) fn meter_readings(consumables: &Consumables) -> [(u32, [u8; 3]); 3] {
    let values = [
        percentage(consumables.tyre_condition_raw),
        percentage(consumables.damage_raw),
        percentage(consumables.fuel_raw),
    ];
    std::array::from_fn(|i| {
        let rgb = if i == 0 && consumables.wet_tyres {
            modern::WET
        } else {
            modern::METERS[i]
        };
        (values[i], rgb)
    })
}

/// Entities the per-frame update writes.
#[derive(Clone, Copy)]
struct Parts {
    stripe: Entity,
    /// The stripe's bottom half, in the car's secondary colour.
    stripe_lower: Entity,
    position: Entity,
    name: Entity,
    tag: Entity,
    tag_text: Entity,
    lap_group: Entity,
    lap: Entity,
    time: Option<Entity>,
    last: Option<Entity>,
    detail: Entity,
    /// Tyre, damage and fuel percentages.
    readings: [Reading; 3],
}

/// A card percentage: humans read it over its bar, AI as coloured text alone.
#[derive(Clone, Copy)]
struct Reading {
    slot: Entity,
    value: Entity,
    fill: Option<Entity>,
}

#[derive(Component)]
struct Card {
    slot: usize,
    short_name: String,
    human: bool,
    /// Primary and secondary car colours for the accent stripe.
    livery: [[u8; 3]; 2],
    /// Scale currently applied to `scaled`.
    k: f32,
    scaled: Vec<Entity>,
    parts: Parts,
}

/// Humans always keep the detail line for their last lap; AI drop it when the
/// rules enable no consumables.
fn card_size(human: bool, meters: bool) -> Vec2 {
    let mut height = PADDING[2] + PADDING[3] + LINE;
    if human || meters {
        height += LINE_GAP + DETAIL_LINE;
    }
    Vec2::new(if human { HUMAN_WIDTH } else { AI_WIDTH }, height)
}

fn priority(human: bool) -> i32 {
    if human { 30 } else { 20 }
}

pub fn configure(app: &mut App) {
    super::pit_meter::configure(app);
    // The race camera and car roots have no parents. Their current local transforms
    // avoid waiting for global propagation, which runs after UI layout.
    app.add_systems(
        PostUpdate,
        update
            .after(bevy::camera::CameraUpdateSystems)
            .before(bevy::ui::UiSystems::Prepare)
            .run_if(reverserally_core::render_shared::active)
            .run_if(reverserally_core::loading::idle),
    );
}

pub fn spawn(commands: &mut Commands, sim: &Simulation) {
    let liveries = modern::liveries(sim);
    for (slot, &livery) in liveries.iter().enumerate().take(sim.current.count) {
        super::pit_meter::spawn(commands, slot);
        let human = !sim.bridge.ai[slot];
        let name = sim
            .log
            .launch
            .metadata
            .roster
            .get(slot)
            .map_or("???", |driver| driver.short_name.as_str());
        spawn_name(commands, slot, human, name);
        spawn_card(commands, slot, human, name, livery);
    }
}

/// Leaderboard-style label: the position on a yellow badge, then the short
/// name in the driver's local accent.
fn spawn_name(commands: &mut Commands, slot: usize, human: bool, name: &str) {
    let mut parts = Vec::new();
    let root = commands
        .spawn((
            reverserally_core::render_shared::Hud,
            Node {
                position_type: PositionType::Absolute,
                display: Display::None,
                align_items: AlignItems::Center,
                ..default()
            },
            Metric {
                width: Some(name_size().x),
                height: Some(NAME_HEIGHT),
                padding: NAME_PADDING,
                gap: NAME_GAP,
                ..default()
            },
            // Opaque like the cards: labels overlap too.
            BackgroundColor(BACKGROUND),
            selection_outline(),
            GlobalZIndex(priority(human)),
            bevy::ui::FocusPolicy::Pass,
        ))
        .id();
    parts.push(root);
    let column = |commands: &mut Commands, parts: &mut Vec<Entity>, width, justify| {
        card_box(
            commands,
            parts,
            root,
            Node {
                justify_content: justify,
                flex_shrink: 0.,
                ..default()
            },
            Metric {
                width: Some(width),
                ..default()
            },
        )
    };
    let position_box = card_box(
        commands,
        &mut parts,
        root,
        Node {
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            flex_shrink: 0.,
            ..default()
        },
        Metric {
            width: Some(NAME_POSITION),
            height: Some(NAME_HEIGHT - 2. * NAME_PADDING[0]),
            ..default()
        },
    );
    commands
        .entity(position_box)
        .insert(BackgroundColor(reverserally_core::ui_theme::rgb(
            reverserally_core::ui_theme::YELLOW,
        )));
    let position = card_text(
        commands,
        &mut parts,
        position_box,
        reverserally_core::ui_theme::FONT_LABEL,
        ON_YELLOW,
    );
    let name_box = column(commands, &mut parts, NAME_WIDTH, JustifyContent::Center);
    let name_text = card_text(
        commands,
        &mut parts,
        name_box,
        reverserally_core::ui_theme::FONT_SMALL,
        WHITE,
    );
    commands.entity(name_text).insert(Text::new(name));
    commands.entity(root).insert(NameTag {
        slot,
        human,
        k: 0.,
        scaled: parts,
        position,
        name: name_text,
    });
}

pub(super) fn card_text(
    commands: &mut Commands,
    parts: &mut Vec<Entity>,
    parent: Entity,
    size: f32,
    color: [u8; 3],
) -> Entity {
    let mut child = commands.spawn((
        Text::default(),
        TextFont {
            font_size: FontSize::Px(size),
            ..default()
        },
        TextColor(reverserally_core::ui_theme::rgb(color)),
        TextLayout::no_wrap(),
        Node::default(),
        Metric {
            font: Some(size),
            ..default()
        },
        ChildOf(parent),
    ));
    // Text on a yellow badge goes without the shadow and centres on the badge.
    if color == ON_YELLOW {
        child.insert(reverserally_core::ui_theme::BadgeText);
    } else {
        child.insert(reverserally_core::ui_theme::SHADOW);
    }
    let child = child.id();
    parts.push(child);
    child
}

pub(super) fn card_box(
    commands: &mut Commands,
    parts: &mut Vec<Entity>,
    parent: Entity,
    node: Node,
    metric: Metric,
) -> Entity {
    let child = commands.spawn((node, metric, ChildOf(parent))).id();
    parts.push(child);
    child
}

pub(super) fn caption(
    commands: &mut Commands,
    parts: &mut Vec<Entity>,
    parent: Entity,
    value: &str,
) -> Entity {
    let text = card_text(
        commands,
        parts,
        parent,
        reverserally_core::ui_theme::FONT_LABEL,
        FAINT,
    );
    commands.entity(text).insert(Text::new(value));
    text
}

/// Equal bars in `row`, one per consumable in the card's order, each with its
/// percentage on top.
pub(super) fn spawn_meters(
    commands: &mut Commands,
    parts: &mut Vec<Entity>,
    row: Entity,
) -> [BarReading; 3] {
    std::array::from_fn(|_| spawn_bar_reading(commands, parts, row, None, METER_BLOCK))
}

/// Modern-style card: position chip, name, service tag and lap on top, with the
/// running lap for humans. Below, the last lap for humans and coloured
/// percentages for only the consumables the session's rules enable.
fn spawn_card(commands: &mut Commands, slot: usize, human: bool, name: &str, livery: [[u8; 3]; 2]) {
    let mut parts = Vec::new();
    let root = commands
        .spawn((
            reverserally_core::render_shared::Hud,
            Node {
                position_type: PositionType::Absolute,
                display: Display::None,
                overflow: Overflow::clip(),
                ..default()
            },
            Metric {
                padding: if human { PADDING } else { AI_PADDING },
                ..default()
            },
            BackgroundColor(BACKGROUND),
            selection_outline(),
            GlobalZIndex(priority(human)),
            ZIndex::default(),
            bevy::ui::FocusPolicy::Pass,
        ))
        .id();
    parts.push(root);
    let stripe = card_box(
        commands,
        &mut parts,
        root,
        Node {
            position_type: PositionType::Absolute,
            left: px(0),
            top: px(0),
            bottom: px(0),
            ..default()
        },
        Metric {
            width: Some(STRIPE),
            ..default()
        },
    );
    commands.entity(stripe).insert(BackgroundColor::default());
    let stripe_lower = commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                left: px(0),
                bottom: px(0),
                width: percent(100),
                height: percent(50),
                ..default()
            },
            BackgroundColor::default(),
            ChildOf(stripe),
        ))
        .id();
    let body = card_box(
        commands,
        &mut parts,
        root,
        Node {
            flex_direction: FlexDirection::Column,
            flex_grow: 1.,
            min_width: px(0),
            ..default()
        },
        Metric {
            gap: LINE_GAP,
            ..default()
        },
    );
    let line = |commands: &mut Commands, parts: &mut Vec<Entity>, height: f32| {
        card_box(
            commands,
            parts,
            body,
            Node {
                align_items: AlignItems::Center,
                flex_shrink: 0.,
                ..default()
            },
            Metric {
                height: Some(height),
                gap: 5.,
                ..default()
            },
        )
    };
    let header = line(commands, &mut parts, LINE);
    let chip = card_box(
        commands,
        &mut parts,
        header,
        Node {
            align_items: AlignItems::Center,
            flex_shrink: 0.,
            ..default()
        },
        Metric {
            height: Some(16.),
            padding: [3., 3., 0., 0.],
            ..default()
        },
    );
    // A yellow badge, like the results screen's positions.
    commands
        .entity(chip)
        .insert(BackgroundColor(reverserally_core::ui_theme::rgb(
            reverserally_core::ui_theme::YELLOW,
        )));
    let position = card_text(
        commands,
        &mut parts,
        chip,
        reverserally_core::ui_theme::FONT_SMALL,
        ON_YELLOW,
    );
    let name_text = card_text(
        commands,
        &mut parts,
        header,
        reverserally_core::ui_theme::FONT_LARGE,
        WHITE,
    );
    commands.entity(name_text).insert(Text::new(name));
    let tag = card_box(
        commands,
        &mut parts,
        header,
        Node {
            display: Display::None,
            align_items: AlignItems::Center,
            flex_shrink: 0.,
            ..default()
        },
        Metric {
            padding: [3., 3., 1., 1.],
            border: 1.,
            ..default()
        },
    );
    commands.entity(tag).insert((
        BackgroundColor(reverserally_core::ui_theme::SOLID),
        BorderColor::all(Color::srgb_u8(DIM[0], DIM[1], DIM[2])),
    ));
    let tag_text = card_text(
        commands,
        &mut parts,
        tag,
        reverserally_core::ui_theme::FONT_LABEL,
        WHITE,
    );
    // Humans read their running lap beside the name, ahead of the lap count.
    let time = human.then(|| {
        let time = card_text(
            commands,
            &mut parts,
            header,
            reverserally_core::ui_theme::FONT_BODY,
            TIMER,
        );
        commands.entity(time).insert((
            reverserally_core::ui_theme::SharedBaseline(name_text),
            Node {
                margin: UiRect::left(Val::Auto),
                flex_shrink: 0.,
                ..default()
            },
        ));
        time
    });
    let lap_group = card_box(
        commands,
        &mut parts,
        header,
        Node {
            align_items: AlignItems::Center,
            flex_shrink: 0.,
            ..default()
        },
        Metric {
            gap: 3.,
            ..default()
        },
    );
    let lap_label = caption(commands, &mut parts, lap_group, "LAP");
    let lap = card_text(
        commands,
        &mut parts,
        lap_group,
        reverserally_core::ui_theme::FONT_SMALL,
        SOFT,
    );
    // Each line reads on one baseline.
    commands
        .entity(lap_label)
        .insert(reverserally_core::ui_theme::SharedBaseline(lap));
    commands
        .entity(lap)
        .insert(reverserally_core::ui_theme::SharedBaseline(name_text));
    let detail = line(commands, &mut parts, DETAIL_LINE);
    let last = human.then(|| {
        let last_group = card_box(
            commands,
            &mut parts,
            detail,
            Node {
                align_items: AlignItems::Center,
                flex_shrink: 0.,
                ..default()
            },
            Metric {
                gap: 3.,
                ..default()
            },
        );
        let last_label = caption(commands, &mut parts, last_group, "LAST");
        let last = card_text(
            commands,
            &mut parts,
            last_group,
            reverserally_core::ui_theme::FONT_SMALL,
            SOFT,
        );
        commands
            .entity(last_label)
            .insert(reverserally_core::ui_theme::SharedBaseline(last));
        last
    });
    // Percentages in tyre, damage, fuel order; disabled ones collapse. Humans
    // read them over bars, AI as coloured text in the card's narrow width.
    let readings_group = card_box(
        commands,
        &mut parts,
        detail,
        Node {
            align_items: AlignItems::Center,
            margin: if human {
                UiRect::left(Val::Auto)
            } else {
                UiRect::ZERO
            },
            flex_shrink: 0.,
            ..default()
        },
        Metric {
            gap: if human { BAR_READING_GAP } else { READING_GAP },
            ..default()
        },
    );
    let readings = std::array::from_fn(|_| {
        if human {
            let bar = spawn_bar_reading(
                commands,
                &mut parts,
                readings_group,
                Some(BAR_READING_WIDTH),
                DETAIL_LINE,
            );
            return Reading {
                slot: bar.slot,
                value: bar.value,
                fill: Some(bar.fill),
            };
        }
        let value = card_text(
            commands,
            &mut parts,
            readings_group,
            reverserally_core::ui_theme::FONT_SMALL,
            SOFT,
        );
        commands.entity(value).insert((
            Node {
                flex_shrink: 0.,
                ..default()
            },
            Metric {
                width: Some(READING_WIDTH),
                font: Some(reverserally_core::ui_theme::FONT_SMALL),
                ..default()
            },
        ));
        Reading {
            slot: value,
            value,
            fill: None,
        }
    });
    commands.entity(root).insert(Card {
        slot,
        short_name: name.to_owned(),
        human,
        livery,
        k: 0.,
        scaled: parts,
        parts: Parts {
            stripe,
            stripe_lower,
            position,
            name: name_text,
            tag,
            tag_text,
            lap_group,
            lap,
            time,
            last,
            detail,
            readings,
        },
    });
}

fn selected_with_bindings(
    keys: &ButtonInput<KeyCode>,
    count: usize,
    local_humans: impl Iterator<Item = usize>,
    followed: usize,
    hotkeys: &impl reverserally_core::input::ShortcutInput,
) -> Vec<usize> {
    if hotkeys.pressed(keys, "peek_all") {
        return (0..count).collect();
    }
    if hotkeys.pressed(keys, "peek_humans") {
        let humans: Vec<_> = local_humans.collect();
        return if humans.is_empty() {
            vec![followed.min(count.saturating_sub(1))]
        } else {
            humans
        };
    }
    Vec::new()
}

fn clock(ticks: u64) -> String {
    format!(
        "{}:{:02}.{:02}",
        ticks / 6000,
        ticks / 100 % 60,
        ticks % 100
    )
}

/// Running lap (or final status) and last completed lap.
fn timing(racer: Option<&reverserally_core::race::Race>) -> [String; 2] {
    let Some(racer) = racer else {
        return ["--:--.--".into(), "--:--.--".into()];
    };
    [
        if racer.dnf {
            "DNF".into()
        } else if racer.complete() {
            "FINISHED".into()
        } else {
            clock(racer.current_lap_ticks())
        },
        racer
            .lap_ticks
            .last()
            .map_or_else(|| "--:--.--".into(), |&ticks| clock(ticks)),
    ]
}

fn percentage(raw: u16) -> u32 {
    (u32::from(raw) * 100 + 32767) / 65535
}

fn current_lap(completed: u32, racer: Option<&reverserally_core::race::Race>) -> u32 {
    (completed + u32::from(racer.is_none_or(|r| !r.ended()))).max(1)
}

/// Centered above the car.
fn place(anchor: Vec2, size: Vec2) -> Vec2 {
    anchor - Vec2::new(size.x / 2., size.y + 8.)
}

/// Cards stay above their car but slide sideways to remain inside the viewport,
/// so a car near the left or right edge keeps a readable card. They never move
/// below their own car; the top edge may still clip.
fn card_place(anchor: Vec2, size: Vec2, viewport: Vec2) -> Vec2 {
    let centered = place(anchor, size);
    Vec2::new(
        centered.x.clamp(0., (viewport.x - size.x).max(0.)),
        centered.y,
    )
}

#[derive(SystemParam)]
struct Context<'w, 's> {
    keys: Res<'w, ButtonInput<KeyCode>>,
    window: Single<'w, 's, &'static Window>,
    scale: Res<'w, UiScale>,
    preferences: Res<'w, Preferences>,
    view: Res<'w, reverserally_core::render_shared::ViewState>,
    flow: Res<'w, crate::race_ui::Flow>,
    editor: Option<Res<'w, reverserally_core::options_state::Editor>>,
    quit: Option<Res<'w, reverserally_core::quit::Prompt>>,
    custom: Option<Res<'w, reverserally_core::custom_camera::CustomCamera>>,
    camera: Single<
        'w,
        's,
        (&'static Camera, &'static Transform),
        With<reverserally_core::render_shared::FollowCamera>,
    >,
    cars: Query<
        'w,
        's,
        (
            &'static reverserally_core::render_shared::Car,
            &'static Transform,
        ),
    >,
}

#[derive(SystemParam)]
struct Widgets<'w, 's> {
    cards: Query<'w, 's, (Entity, &'static mut Card)>,
    names: Query<'w, 's, (Entity, &'static mut NameTag)>,
    nodes: Query<'w, 's, &'static mut Node>,
    metrics: Query<'w, 's, &'static Metric>,
    fonts: Query<'w, 's, &'static mut TextFont>,
    text: Query<'w, 's, &'static mut Text>,
    text_colors: Query<'w, 's, &'static mut TextColor>,
    colors: Query<'w, 's, &'static mut BackgroundColor>,
    outlines: Query<'w, 's, &'static mut Outline>,
    z: Query<'w, 's, &'static mut ZIndex>,
}

impl Widgets<'_, '_> {
    fn set_text(&mut self, entity: Entity, value: &str, color: [u8; 3]) {
        let mut text = self.text.get_mut(entity).unwrap();
        if text.0 != value {
            value.clone_into(&mut text.0);
        }
        self.set_color(entity, color);
    }

    fn set_color(&mut self, entity: Entity, color: [u8; 3]) {
        let color = Color::srgb_u8(color[0], color[1], color[2]);
        let mut current = self.text_colors.get_mut(entity).unwrap();
        if current.0 != color {
            current.0 = color;
        }
    }

    fn set_background(&mut self, entity: Entity, color: Color) {
        let mut current = self.colors.get_mut(entity).unwrap();
        if current.0 != color {
            current.0 = color;
        }
    }

    /// Frames the selected driver's card or label in yellow, outside its
    /// box so the layout stays put.
    fn set_selected(&mut self, entity: Entity, selected: bool, k: f32) {
        let width = if selected {
            px(modern::SELECTED_FRAME * k)
        } else {
            px(0)
        };
        let mut outline = self.outlines.get_mut(entity).unwrap();
        if outline.width != width {
            outline.width = width;
        }
    }

    fn set_width(&mut self, entity: Entity, width: Val) {
        let mut node = self.nodes.get_mut(entity).unwrap();
        if node.width != width {
            node.width = width;
        }
    }

    fn set_display(&mut self, entity: Entity, shown: bool) {
        let display = if shown { Display::Flex } else { Display::None };
        let mut node = self.nodes.get_mut(entity).unwrap();
        if node.display != display {
            node.display = display;
        }
    }
}

// Recomputed from displayed poses on every frame, including seeks. Never move a
// name away from its car to resolve overlap: suppress the lower-priority label.
fn name_rect(anchor: Vec2, size: Vec2, viewport: Vec2, occupied: &mut Vec<Rect>) -> Option<Vec2> {
    let position = place(anchor, size);
    let rect = Rect::from_corners(position, position + size);
    if !anchor.is_finite()
        || rect.min.cmplt(Vec2::ZERO).any()
        || rect.max.cmpgt(viewport).any()
        || occupied
            .iter()
            .any(|other| !rect.intersect(*other).is_empty())
    {
        return None;
    }
    occupied.push(rect);
    Some(position)
}

fn update_names(
    sim: &Simulation,
    ctx: &Context,
    ui: &mut Widgets,
    active: bool,
    cards: &[usize],
    standings: &[Standing],
) {
    for (entity, _) in &ui.names {
        ui.nodes.get_mut(entity).unwrap().display = Display::None;
    }
    if !active || ctx.view.car_names_hidden {
        return;
    }
    let (camera, transform) = *ctx.camera;
    let transform = GlobalTransform::from(*transform);
    let viewport = camera
        .logical_viewport_size()
        .unwrap_or(Vec2::new(ctx.window.width(), ctx.window.height()));
    let anchor = |slot| {
        let (_, car) = ctx.cars.iter().find(|(car, _)| car.0 == slot)?;
        camera
            .world_to_viewport(&transform, car.translation + Vec3::Y * 1.2)
            .ok()
    };
    let factor = f32::from(ctx.preferences.scale) / 100.;
    let scale = ctx.scale.0.max(0.01);
    let meters = modern::session_meters(sim).contains(&true);
    let mut occupied = Vec::new();
    for (_, card) in &ui.cards {
        if cards.contains(&card.slot)
            && let Some(anchor) = anchor(card.slot)
        {
            let size = card_size(card.human, meters) * factor;
            let position = card_place(anchor, size, viewport);
            occupied.push(Rect::from_corners(position, position + size));
        }
    }
    let accents = modern::session_accents(sim);
    let viewed = ctx
        .view
        .follow_player
        .min(sim.current.count.saturating_sub(1));
    let k = factor / scale;
    let base_size = name_size();
    let size = base_size * factor;
    let mut names: Vec<_> = ui
        .names
        .iter()
        .map(|(entity, tag)| (entity, tag.slot, tag.human))
        .collect();
    names.sort_by_key(|&(_, slot, human)| (slot != ctx.view.follow_player, !human, slot));
    for (entity, slot, _) in names {
        if sim.prequalified(slot)
            || sim.left_track(slot)
            || cards.contains(&slot)
            || super::pit_meter::shows(sim, viewed, ctx.preferences.pit_meter, slot)
            || (sim.race.as_ref().is_some_and(|r| r.rally)
                && reverserally_core::render_shared::car_opacity(sim, slot, f32::INFINITY) == 0.)
        {
            continue;
        }
        let Some(anchor) = anchor(slot) else {
            continue;
        };
        let Some(position) = name_rect(anchor, size, viewport, &mut occupied) else {
            continue;
        };
        let mut tag = ui.names.get_mut(entity).unwrap().1;
        let tag = &mut *tag;
        rescale(
            k,
            &mut tag.k,
            &tag.scaled,
            &mut ui.nodes,
            &ui.metrics,
            &mut ui.fonts,
        );
        let (position_text, name_text) = (tag.position, tag.name);
        let mut node = ui.nodes.get_mut(entity).unwrap();
        node.display = Display::Flex;
        node.width = px(base_size.x * k);
        node.height = px(base_size.y * k);
        node.left = px(position.x / scale);
        node.top = px(position.y / scale);
        let accent = modern::accent(&accents, slot);
        ui.set_selected(entity, modern::selected(&accents, slot, viewed), k);
        ui.set_text(
            position_text,
            &standings[slot].position.to_string(),
            ON_YELLOW,
        );
        ui.set_color(name_text, accent.map_or(WHITE, modern::readable));
    }
}

pub fn car_standings(sim: &Simulation) -> Vec<Standing> {
    let mut standings: Vec<_> = if sim.race.is_none() {
        driving_standings(sim)
    } else {
        (0..sim.current.count)
            .map(|i| Standing::new(i + 1, sim.lap_observers().get(i), false))
            .collect()
    };
    for (i, standing) in standings.iter_mut().enumerate() {
        if standing.laps == 0 {
            standing.position = sim
                .log
                .launch
                .metadata
                .roster
                .get(i)
                .and_then(|driver| driver.grid_slot)
                .map_or(i + 1, |s| usize::from(s) + 1);
        }
    }
    let order = modern::ordered(sim.race.as_ref(), &standings, HudPositions::Checkpoint);
    for (rank, &slot) in order.iter().enumerate() {
        standings[slot].position = rank + 1;
    }
    standings
}

fn update(sim: NonSend<Simulation>, ctx: Context, mut ui: Widgets) {
    let hotkeys = reverserally_core::input::shortcuts(ctx.editor.as_deref());
    let active = available(&sim, &ctx.view, &ctx.flow, ctx.view.attended(&ctx.window))
        && ctx.editor.as_ref().is_none_or(|e| !e.open)
        && ctx.quit.as_ref().is_none_or(|q| !q.blocking())
        && ctx.custom.as_ref().is_none_or(|c| !c.editing());
    let slots = if active {
        selected_with_bindings(
            &ctx.keys,
            sim.current.count,
            sim.local_humans(),
            ctx.view.follow_player,
            &hotkeys,
        )
    } else {
        Vec::new()
    };
    for (entity, _) in &ui.cards {
        let mut node = ui.nodes.get_mut(entity).unwrap();
        if node.display != Display::None {
            node.display = Display::None;
        }
    }
    if !active || (slots.is_empty() && ctx.view.car_names_hidden) {
        update_names(&sim, &ctx, &mut ui, active, &slots, &[]);
        return;
    }
    let standings = car_standings(&sim);
    update_names(&sim, &ctx, &mut ui, active, &slots, &standings);
    if slots.is_empty() {
        return;
    }
    let (camera, transform) = *ctx.camera;
    let camera_transform = GlobalTransform::from(*transform);
    let viewport = camera
        .logical_viewport_size()
        .unwrap_or(Vec2::new(ctx.window.width(), ctx.window.height()));
    let scale = ctx.scale.0.max(0.01);
    let factor = f32::from(ctx.preferences.scale) / 100.;
    let meters = modern::session_meters(&sim);
    let any_meter = meters.contains(&true);
    let accents = modern::session_accents(&sim);
    let warnings = session_fuel_warnings(&sim);
    let viewed = ctx
        .view
        .follow_player
        .min(sim.current.count.saturating_sub(1));
    for slot in slots {
        // The pit box carries the meters during service.
        if super::pit_meter::shows(&sim, viewed, ctx.preferences.pit_meter, slot) {
            continue;
        }
        if sim.left_track(slot)
            || (sim.race.as_ref().is_some_and(|r| r.rally)
                && reverserally_core::render_shared::car_opacity(&sim, slot, f32::INFINITY) == 0.)
        {
            continue;
        }
        let Some((_, car_transform)) = ctx.cars.iter().find(|(car, _)| car.0 == slot) else {
            continue;
        };
        let Ok(anchor) =
            camera.world_to_viewport(&camera_transform, car_transform.translation + Vec3::Y * 1.2)
        else {
            continue;
        };
        if !anchor.is_finite() || anchor.cmplt(Vec2::ZERO).any() || anchor.cmpgt(viewport).any() {
            continue;
        }
        let Some(entity) = ui
            .cards
            .iter()
            .find_map(|(entity, c)| (c.slot == slot).then_some(entity))
        else {
            continue;
        };
        let k = factor / scale;
        let mut card = ui.cards.get_mut(entity).unwrap().1;
        let card = &mut *card;
        let (human, parts, name, livery) =
            (card.human, card.parts, card.short_name.clone(), card.livery);
        rescale(
            k,
            &mut card.k,
            &card.scaled,
            &mut ui.nodes,
            &ui.metrics,
            &mut ui.fonts,
        );
        let base_size = card_size(human, any_meter);
        let size = base_size * factor;
        let position = card_place(anchor, size, viewport);
        {
            let mut node = ui.nodes.get_mut(entity).unwrap();
            node.display = Display::Flex;
            node.width = px(base_size.x * k);
            node.height = px(base_size.y * k);
            node.left = px(position.x / scale);
            node.top = px(position.y / scale);
        }
        // Within the human/AI tiers, the car nearer the bottom of the screen draws on top.
        let order = ZIndex(anchor.y.round() as i32);
        if let Ok(mut z) = ui.z.get_mut(entity)
            && *z != order
        {
            *z = order;
        }

        let mut driving = if human && sim.race.is_none() {
            sim.lap_observers().get(slot).cloned()
        } else {
            None
        };
        if let Some(racer) = &mut driving {
            racer.truncate_observations(sim.current.source_tick);
        }
        let observer = driving.as_ref().or_else(|| sim.lap_observers().get(slot));
        let consumables = sim.current.consumables[slot];
        let warning = warnings.get(slot).copied().unwrap_or(false);
        let accent = modern::accent(&accents, slot);
        ui.set_selected(entity, modern::selected(&accents, slot, viewed), k);

        // Fuel warning tints the whole card amber, as Modern tints the row.
        ui.set_background(
            entity,
            if warning {
                WARNING_BACKGROUND
            } else {
                BACKGROUND
            },
        );
        // Only human cards carry a stripe; an AI's fuel warning is the tint alone.
        // A local driver's stripe shows the car's colours, primary over secondary.
        let stripe_colors = if !human {
            None
        } else if warning {
            Some([WARNING; 2])
        } else {
            accent.map(|_| livery)
        };
        ui.set_display(parts.stripe, stripe_colors.is_some());
        if let Some([upper, lower]) = stripe_colors {
            ui.set_background(parts.stripe, Color::srgb_u8(upper[0], upper[1], upper[2]));
            ui.set_background(
                parts.stripe_lower,
                Color::srgb_u8(lower[0], lower[1], lower[2]),
            );
        }

        let finished = observer.is_some_and(|r| r.complete());
        ui.set_text(
            parts.position,
            &format!("P{}", standings[slot].position),
            ON_YELLOW,
        );
        ui.set_text(
            parts.name,
            &name,
            if warning {
                WHITE
            } else {
                accent.map_or(WHITE, modern::readable)
            },
        );
        let service = if finished {
            ""
        } else if sim.current.servicing[slot] {
            "PIT"
        } else if consumables.pit_limiter {
            "LIM"
        } else {
            ""
        };
        ui.set_display(parts.tag, !service.is_empty());
        ui.set_display(parts.lap_group, human || service.is_empty());
        ui.set_text(parts.tag_text, service, WHITE);
        let lap = current_lap(standings[slot].laps, observer);
        ui.set_text(parts.lap, &lap.to_string(), SOFT);
        if let (Some(time_text), Some(last_text)) = (parts.time, parts.last) {
            let [running, last] = timing(observer);
            // A penalised missed checkpoint invalidates the lap: amber until the line.
            let penalised =
                |lap: Option<usize>| observer.zip(lap).is_some_and(|(r, lap)| r.penalised(lap));
            let color = if observer.is_some_and(|r| r.dnf) {
                DIM
            } else if finished {
                YELLOW
            } else if penalised(observer.map(|r| r.lap_ticks.len())) {
                PENALTY
            } else {
                TIMER
            };
            ui.set_text(time_text, &running, color);
            let last_lap = observer.and_then(|r| r.lap_ticks.len().checked_sub(1));
            ui.set_text(
                last_text,
                &last,
                if penalised(last_lap) { PENALTY } else { SOFT },
            );
        }

        ui.set_display(parts.detail, human || any_meter);
        for (i, (reading, (value, rgb))) in parts
            .readings
            .into_iter()
            .zip(meter_readings(&consumables))
            .enumerate()
        {
            ui.set_display(reading.slot, meters[i]);
            let text = format!("{value}%");
            if let Some(fill) = reading.fill {
                ui.set_text(reading.value, &text, WHITE);
                ui.set_background(fill, bar_fill(rgb));
                ui.set_width(fill, percent(value as f32));
            } else {
                ui.set_text(reading.value, &text, rgb);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn held_keys_select_local_drivers_or_whole_field_and_release_immediately() {
        let mut keys = ButtonInput::default();
        let bindings = reverserally_core::input::Keybinds::default();
        let selected = |keys: &ButtonInput<KeyCode>, locals: &[usize]| {
            selected_with_bindings(keys, 4, locals.iter().copied(), 0, &bindings)
        };
        assert!(selected(&keys, &[1, 3]).is_empty());
        keys.press(KeyCode::ShiftLeft);
        assert!(selected(&keys, &[1, 3]).is_empty());
        keys.press(KeyCode::KeyM);
        assert_eq!(selected(&keys, &[1, 3]), [1, 3]);
        assert_eq!(selected(&keys, &[3]), [3]);
        assert_eq!(selected(&keys, &[]), [0]);
        keys.press(KeyCode::KeyN);
        assert_eq!(selected(&keys, &[3]), [0, 1, 2, 3]);
        keys.release(KeyCode::KeyN);
        assert_eq!(selected(&keys, &[3]), [3]);
        keys.release(KeyCode::KeyM);
        assert!(selected(&keys, &[3]).is_empty());
        keys.press(KeyCode::KeyM);
        assert_eq!(
            selected_with_bindings(&keys, 24, std::iter::empty(), 23, &bindings),
            [23]
        );
    }

    #[test]
    fn running_lap_last_lap_finish_and_rewind_use_observed_race_clock() {
        assert_eq!(timing(None), ["--:--.--", "--:--.--"]);
        let mut race = super::super::tests::race(3);
        assert_eq!(timing(Some(&race.racers[0])), ["0:00.00", "--:--.--"]);
        super::super::tests::lap(&mut race, 0, 1234, 0.5);
        race.racers[0].elapsed_ticks = 1500;
        assert_eq!(timing(Some(&race.racers[0])), ["0:02.66", "0:12.34"]);
        let saved = race.racers[0].clone();
        race.racers[0].dnf = true;
        assert_eq!(timing(Some(&race.racers[0]))[0], "DNF");
        race.racers[0].dnf = false;
        race.racers[0].flagged = true;
        assert_eq!(timing(Some(&race.racers[0]))[0], "FINISHED");
        race.racers[0] = saved;
        assert_eq!(timing(Some(&race.racers[0]))[0], "0:02.66");
        race.reset();
        assert_eq!(timing(Some(&race.racers[0])), ["0:00.00", "--:--.--"]);
        assert_eq!(clock(61234), "10:12.34");
        assert_eq!(
            [percentage(0), percentage(32768), percentage(65535)],
            [0, 50, 100]
        );
    }
}
