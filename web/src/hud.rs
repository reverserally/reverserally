//! Classic driver strip. Reads race observations; never advances the session.
use super::*;
use bevy::{
    image::ImageSampler,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};
use reverserally_game::{
    car_raster::{Canvas, Icon},
    settings::HudPositions,
};
#[path = "../../crates/race-ui/src/hud/classic_layout.rs"]
mod classic_layout;
use super::presentation::clock;
use classic_layout::Slot;

const WIDTH: f32 = classic_layout::WIDTH as f32;
const HEIGHT: f32 = 64.;
const TEAL: [u8; 3] = [0, 100, 140];
const BLACK: [u8; 3] = [0, 24, 32];
const WHITE: [u8; 3] = [238, 246, 249];
const YELLOW: [u8; 3] = [255, 242, 0];
const GREEN: [u8; 3] = [0, 235, 0];
const RED: [u8; 3] = [255, 24, 12];
const PURPLE: [u8; 3] = [215, 140, 255];

#[derive(Component)]
pub(super) struct Bar;
#[derive(Resource)]
pub(super) struct Strip {
    image: Handle<Image>,
    icons: Vec<Icon>,
    slots: Vec<Slot>,
    finished: Vec<bool>,
}
#[derive(Clone, Copy)]
enum Field {
    Name,
    Record,
    Progress,
    Distance,
    Countdown,
    Position(usize),
    Laps(usize),
    Last(usize),
    Service(usize),
}
#[derive(Component)]
pub(super) struct Label {
    field: Field,
    size: f32,
    width: f32,
}
#[derive(Component)]
pub(super) struct Meter {
    driver: usize,
    index: usize,
}
#[derive(Component)]
pub(super) struct Fill;

fn rect(commands: &mut Commands, parent: Entity, [x, y, w, h]: [f32; 4], color: [u8; 3]) -> Entity {
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                left: percent(x / WIDTH * 100.),
                top: percent(y / HEIGHT * 100.),
                width: percent(w / WIDTH * 100.),
                height: percent(h / HEIGHT * 100.),
                ..default()
            },
            BackgroundColor(rgb(color)),
            ChildOf(parent),
            bevy::ui::FocusPolicy::Pass,
        ))
        .id()
}
fn label(
    commands: &mut Commands,
    parent: Entity,
    field: Field,
    bounds: [f32; 4],
    size: f32,
    right: bool,
) {
    let [x, y, w, h] = bounds;
    let container = commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                left: percent(x / WIDTH * 100.),
                top: percent(y / HEIGHT * 100.),
                width: percent(w / WIDTH * 100.),
                height: percent(h / HEIGHT * 100.),
                justify_content: if right {
                    JustifyContent::End
                } else {
                    JustifyContent::Start
                },
                align_items: AlignItems::Center,
                overflow: Overflow::clip(),
                ..default()
            },
            ChildOf(parent),
            bevy::ui::FocusPolicy::Pass,
        ))
        .id();
    commands.spawn((
        Label {
            field,
            size,
            width: w,
        },
        Text::default(),
        TextFont {
            font_size: size.into(),
            ..default()
        },
        TextColor(rgb(WHITE)),
        TextLayout::no_wrap(),
        Node {
            flex_shrink: 0.,
            ..default()
        },
        ChildOf(container),
    ));
}

pub(super) fn spawn(
    commands: &mut Commands,
    images: &mut Assets<Image>,
    cars: &[reverserally_game::car_visual::Asset],
    camera: Entity,
    skills: &[Option<u8>],
) -> Result<()> {
    let mut canvas = Canvas::new(WIDTH as usize, HEIGHT as usize, TEAL);
    let ai: Vec<_> = skills.iter().map(Option::is_some).collect();
    let slots = classic_layout::slots(&ai);
    let icons: Vec<_> = cars.iter().map(|car| car.hud_icon()).collect();
    let finished = vec![false; cars.len()];
    classic_layout::paint(&mut canvas, &icons, &slots, &finished);
    let mut image = Image::new(
        Extent3d {
            width: WIDTH as u32,
            height: HEIGHT as u32,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        canvas.pixels,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    );
    image.sampler = ImageSampler::nearest();
    let texture = images.add(image);
    let root = commands
        .spawn((
            Bar,
            ImageNode::new(texture.clone()).with_mode(bevy::ui::widget::NodeImageMode::Stretch),
            GlobalZIndex(10),
            UiTargetCamera(camera),
            Node {
                position_type: PositionType::Absolute,
                left: px(0),
                bottom: px(0),
                width: percent(100),
                height: px(HEIGHT),
                ..default()
            },
            bevy::ui::FocusPolicy::Pass,
        ))
        .id();
    if cars.len() <= 6 {
        label(commands, root, Field::Name, [8., 4., 212., 24.], 20., false);
        label(
            commands,
            root,
            Field::Record,
            [8., 38., 176., 24.],
            18.,
            false,
        );
        label(
            commands,
            root,
            Field::Progress,
            [192., 38., 120., 24.],
            18.,
            true,
        );
        label(
            commands,
            root,
            Field::Distance,
            [192., 26., 120., 13.],
            11.,
            true,
        );
        label(
            commands,
            root,
            Field::Countdown,
            [220., 4., 92., 24.],
            20.,
            true,
        );
    } else {
        label(
            commands,
            root,
            Field::Progress,
            [8., 28., 80., 24.],
            18.,
            true,
        );
        label(
            commands,
            root,
            Field::Countdown,
            [8., 4., 80., 24.],
            18.,
            true,
        );
        label(
            commands,
            root,
            Field::Distance,
            [8., 51., 80., 13.],
            11.,
            true,
        );
    }
    for (i, slot) in slots.iter().enumerate() {
        let w = slot.x_scale;
        let font = 18. * w.max(0.65);
        label(
            commands,
            root,
            Field::Position(i),
            [slot.x(-82.), 7., 32. * w, 23.],
            font,
            false,
        );
        label(
            commands,
            root,
            Field::Laps(i),
            [slot.x(-48.), 7., 32. * w, 23.],
            font,
            true,
        );
        label(
            commands,
            root,
            Field::Last(i),
            [slot.x(-82.), 33., 66. * w, 24.],
            font,
            true,
        );
        label(
            commands,
            root,
            Field::Service(i),
            [
                slot.left + 2. * w,
                47.,
                (slot.x(-88.) - slot.left - 4. * w).max(1.),
                14.,
            ],
            11. * w,
            false,
        );
        for index in 0..3 {
            let track = rect(
                commands,
                root,
                [slot.x(-124.) + index as f32 * 10. * w, 39., 9. * w, 21.],
                BLACK,
            );
            commands.entity(track).insert(Meter { driver: i, index });
            commands.spawn((
                Fill,
                Node {
                    position_type: PositionType::Absolute,
                    ..default()
                },
                BackgroundColor(rgb([GREEN, RED, YELLOW][index])),
                ChildOf(track),
            ));
        }
    }
    commands.insert_resource(Strip {
        image: texture,
        icons,
        slots,
        finished,
    });
    Ok(())
}

type Bars<'w, 's> = Query<'w, 's, &'static mut Node, (With<Bar>, Without<Meter>, Without<Fill>)>;
type Meters<'w, 's> = Query<
    'w,
    's,
    (&'static Meter, &'static mut Node, &'static Children),
    (Without<Bar>, Without<Fill>),
>;
type Fills<'w, 's> = Query<
    'w,
    's,
    (&'static mut Node, &'static mut BackgroundColor),
    (With<Fill>, Without<Bar>, Without<Meter>),
>;

pub(super) fn update(
    game: Res<Game>,
    windows: Query<&Window, With<PrimaryWindow>>,
    strip: Option<ResMut<Strip>>,
    mut images: ResMut<Assets<Image>>,
    mut bars: Bars,
    mut labels: Query<(&Label, &mut Text, &mut TextFont, &mut TextColor)>,
    mut meters: Meters,
    mut fills: Fills,
) {
    let Ok(window) = windows.single() else { return };
    let Some(mut strip) = strip else { return };
    let visible = game.hud && !presentation::modern(&game);
    for mut bar in &mut bars {
        bar.display = if visible {
            Display::Flex
        } else {
            Display::None
        };
    }
    if !visible {
        return;
    }
    let height = classic_layout::height(window);
    let finished: Vec<_> = game.run.race.racers.iter().map(|r| r.complete()).collect();
    if strip.finished != finished {
        let mut canvas = Canvas::new(WIDTH as usize, HEIGHT as usize, TEAL);
        classic_layout::paint(&mut canvas, &strip.icons, &strip.slots, &finished);
        if let Some(mut image) = images.get_mut(&strip.image) {
            image.data = Some(canvas.pixels);
        }
        strip.finished = finished;
    }
    let scale = height / HEIGHT;
    for mut node in &mut bars {
        node.height = px(height);
    }
    let race = &game.run.race;
    let racers = &race.racers;
    let mut positions = [0; crate::bridge::MAX_PLAYERS];
    for (rank, i) in presentation::race_order(&game, HudPositions::Lap)
        .into_iter()
        .enumerate()
    {
        positions[i] = rank + 1;
    }
    let records = &game.package.launch.track.records;
    let saved_record = records
        .best()
        .filter(|_| records.available)
        .map(|record| record.centiseconds)
        .filter(|&t| t > 0);
    let (fastest, record) = presentation::best_times(&game);
    let warnings = presentation::fuel::fuel_warnings(
        Some(race),
        &game.run.frame,
        game.run.session.world.settings.fuel_use,
        game.package.launch.track.lap_length_meters,
    );
    for (label, mut text, mut font, mut color) in &mut labels {
        let (value, tint) = match label.field {
            Field::Name => (game.package.launch.track.name.clone(), WHITE),
            Field::Record => (
                saved_record.map_or_else(
                    || "TR: --.--s".into(),
                    |t| format!("TR: {}s", clock::time(t)),
                ),
                WHITE,
            ),
            Field::Progress => (clock::progress(race), WHITE),
            Field::Distance => (clock::distance_progress(race), WHITE),
            Field::Countdown => (clock::session_countdown(race).unwrap_or_default(), WHITE),
            Field::Position(i) if racers[i].dnf => ("DNF".into(), RED),
            Field::Position(i) if warnings[i] => ("F".into(), RED),
            Field::Position(i) => {
                let r = &racers[i];
                let tint = if record.is_some() && r.best_record_lap() == record {
                    RED
                } else if fastest.is_some() && r.best_lap() == fastest {
                    PURPLE
                } else {
                    YELLOW
                };
                (positions[i].to_string(), tint)
            }
            Field::Laps(i) => (racers[i].lap_ticks.len().to_string(), WHITE),
            Field::Last(i) => {
                let r = &racers[i];
                let last = r.lap_ticks.last().copied();
                let index = r.lap_ticks.len().checked_sub(1);
                let first = r.first_timed_lap();
                let valid = index.zip(first).is_some_and(|(i, first)| i >= first)
                    && last.is_some_and(|t| t > 0);
                let tint = if r.complete() {
                    YELLOW
                } else if !valid {
                    WHITE
                } else if index.is_some_and(|i| i > 0 && !r.boosted(i))
                    && record.is_some()
                    && last == record
                {
                    RED
                } else if fastest.is_some() && last == fastest {
                    PURPLE
                } else if index.zip(first).is_some_and(|(i, first)| i > first)
                    && last == r.best_lap()
                {
                    GREEN
                } else {
                    WHITE
                };
                (last.map_or_else(|| "--.--".into(), clock::time), tint)
            }
            Field::Service(i) => (
                (if racers[i].complete() {
                    ""
                } else if game.run.frame.servicing[i] {
                    "PIT"
                } else if game.run.frame.consumables[i].pit_limiter {
                    "LIM"
                } else {
                    ""
                })
                .into(),
                WHITE,
            ),
        };
        let size = label
            .size
            .min(label.width / (value.chars().count().max(1) as f32 * 0.6))
            * scale;
        if text.0 != value {
            text.0 = value;
        }
        let next = FontSize::Px(size);
        if font.font_size != next {
            font.font_size = next;
        }
        let next = rgb(tint);
        if color.0 != next {
            color.0 = next;
        }
    }
    // Round equal tracks/fills in physical pixels before placing them, like the desktop HUD.
    let dpi = window.scale_factor();
    let snap = |v: f32| (v * dpi).round() / dpi;
    let xscale = window.width() / WIDTH;
    let spacing = strip.slots.iter().map(|s| s.x_scale).fold(1., f32::min);
    let width = snap(9. * xscale * spacing).max(3. / dpi);
    let padding = snap(2. * xscale * spacing).max(1. / dpi);
    let gap = snap(xscale).max(1. / dpi);
    let track_height = snap(21. * scale).max(3. / dpi);
    let inset = snap(2. * scale).max(1. / dpi);
    for (meter, mut node, children) in &mut meters {
        let value = game.run.frame.consumables[meter.driver];
        let raw = [value.tyre_condition_raw, value.damage_raw, value.fuel_raw][meter.index];
        node.left =
            px(snap(strip.slots[meter.driver].x(-124.) * xscale)
                + meter.index as f32 * (width + gap));
        node.top = px(snap(39. * scale));
        node.width = px(width);
        node.height = px(track_height);
        for child in children.iter() {
            if let Ok((mut node, mut color)) = fills.get_mut(child) {
                node.left = px(padding);
                node.bottom = px(inset);
                node.width = px((width - 2. * padding).max(1. / dpi));
                node.height = px(snap(
                    (track_height - 2. * inset).max(1. / dpi) * f32::from(raw) / 65535.,
                ));
                color.0 = rgb(if meter.index == 0 && value.wet_tyres {
                    [40, 155, 255]
                } else {
                    [GREEN, RED, YELLOW][meter.index]
                });
            }
        }
    }
}
