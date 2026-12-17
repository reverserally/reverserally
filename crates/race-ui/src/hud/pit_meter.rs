//! Pit boxes beside local human cars in service: the session's meters and the
//! open compound choice. Layout reads observations only and never enters the
//! native session.
use super::*;

use super::floating::{
    BACKGROUND, BAR_TRACK, BarReading, METER_BLOCK, Metric, bar_fill, card_box, card_text,
};
use super::modern::{DIM, METERS, WET};
use reverserally_engine::physics::tyres::Choice;

/// Layout units, before HUD scale.
const PADDING: f32 = 4.;
const METER_WIDTH: f32 = 38.;
const METER_GAP: f32 = 5.;
const CHOICE_WIDTH: f32 = 124.;
const CHOICE_HEIGHT: f32 = 20.;
/// Screen pixels between the car's side and the box.
const GAP: f32 = 8.;
/// Half a car's width in world units, measured across its heading.
const CAR_HALF_WIDTH: f32 = 1.25;
/// Opacity while another local human car is under the box.
const FADED: f32 = 0.3;
/// Seconds a box takes to fade fully out or back in.
const FADE_SECONDS: f32 = 0.25;
/// The car card's tyre colours: dry uses the tyre meter, wet Modern's rain blue.
const COMPOUNDS: [[u8; 3]; 2] = [METERS[0], WET];
/// A recessed slot in the glass.
const IDLE: Color = Color::srgb(26. / 255., 30. / 255., 33. / 255.);

#[derive(Component)]
struct PitBox {
    slot: usize,
    /// Scale currently applied to `scaled`.
    k: f32,
    scaled: Vec<Entity>,
    /// The car's side the box keeps while it stays open: +1 right, -1 left.
    side: Option<f32>,
    /// Opacity shown last frame, easing toward its target.
    opacity: Option<f32>,
    meter_row: Entity,
    meters: [BarReading; 3],
    choice_row: Entity,
    choices: [Entity; 2],
    labels: [Entity; 2],
    fills: [Entity; 2],
}

pub(super) fn configure(app: &mut App) {
    app.add_systems(
        PostUpdate,
        update
            .after(bevy::camera::CameraUpdateSystems)
            .before(bevy::ui::UiSystems::Prepare)
            .run_if(reverserally_core::render_shared::active)
            .run_if(reverserally_core::loading::idle),
    );
}

fn rgb(color: [u8; 3]) -> Color {
    Color::srgb_u8(color[0], color[1], color[2])
}

/// The compound colour over the panel, opaque like the car cards.
fn selected_background(compound: [u8; 3]) -> Color {
    BACKGROUND.mix(&rgb(compound), 0.28)
}

/// Confirmation progress behind a segment's label: brighter than the selected
/// tint, dark enough to keep the label readable.
fn progress_fill(compound: [u8; 3]) -> Color {
    BACKGROUND.mix(&rgb(compound), 0.6)
}

/// Pit boxes belong to drivers controlled here: every human offline, this
/// connection's own driver over LAN, and the followed driver in a replay.
fn local(sim: &Simulation, followed: usize, slot: usize) -> bool {
    sim.current.ai_skills[slot].is_none()
        && if sim.playback.is_some() {
            slot == followed
        } else if let Some(network) = &sim.network {
            network.slot() == Some(slot)
        } else {
            true
        }
}

/// The meters and choice a slot's pit box shows, or `None` when it has none.
fn content(
    sim: &Simulation,
    followed: usize,
    pit_meter: bool,
    slot: usize,
) -> Option<([bool; 3], Option<Choice>)> {
    if !sim.current.servicing[slot] || !local(sim, followed, slot) {
        return None;
    }
    let meters = if pit_meter {
        modern::session_meters(sim)
    } else {
        [false; 3]
    };
    let choice = sim.current.consumables[slot].tyre_choice;
    (meters.contains(&true) || choice.is_some()).then_some((meters, choice))
}

/// Whether the slot's car has a pit box, which replaces its name and card.
pub(super) fn shows(sim: &Simulation, followed: usize, pit_meter: bool, slot: usize) -> bool {
    content(sim, followed, pit_meter, slot).is_some()
}

/// Size before HUD scale. Meters are fixed-width columns; the choice keeps its
/// own width; absent parts take no space.
fn size(meters: usize, choice: bool) -> Vec2 {
    let meter_width = if meters == 0 {
        0.
    } else {
        meters as f32 * METER_WIDTH + (meters - 1) as f32 * METER_GAP
    };
    let width = meter_width.max(if choice { CHOICE_WIDTH } else { 0. });
    let height = match (meters > 0, choice) {
        (true, true) => METER_BLOCK + PADDING + CHOICE_HEIGHT,
        (true, false) => METER_BLOCK,
        (false, true) => CHOICE_HEIGHT,
        (false, false) => 0.,
    };
    Vec2::new(width, height) + 2. * PADDING
}

/// Meters over two Modern-style choice segments: the fitted request is tinted in
/// its compound colour and confirmation fills a segment toward its arrow.
pub(super) fn spawn(commands: &mut Commands, slot: usize) {
    let mut scaled = Vec::new();
    let root = commands
        .spawn((
            reverserally_core::render_shared::Hud,
            Node {
                position_type: PositionType::Absolute,
                display: Display::None,
                flex_direction: FlexDirection::Column,
                overflow: Overflow::clip(),
                ..default()
            },
            Metric {
                padding: [PADDING; 4],
                gap: PADDING,
                ..default()
            },
            BackgroundColor(BACKGROUND),
            GlobalZIndex(40),
            ZIndex::default(),
            bevy::ui::FocusPolicy::Pass,
        ))
        .id();
    scaled.push(root);
    let meter_row = card_box(
        commands,
        &mut scaled,
        root,
        Node {
            flex_shrink: 0.,
            ..default()
        },
        Metric {
            height: Some(METER_BLOCK),
            gap: METER_GAP,
            ..default()
        },
    );
    let meters = super::floating::spawn_meters(commands, &mut scaled, meter_row);
    let choice_row = card_box(
        commands,
        &mut scaled,
        root,
        Node {
            flex_shrink: 0.,
            ..default()
        },
        Metric {
            height: Some(CHOICE_HEIGHT),
            gap: PADDING,
            ..default()
        },
    );
    let mut choices = [Entity::PLACEHOLDER; 2];
    let mut labels = [Entity::PLACEHOLDER; 2];
    let fills = std::array::from_fn(|i| {
        let choice = card_box(
            commands,
            &mut scaled,
            choice_row,
            Node {
                flex_grow: 1.,
                flex_basis: px(0),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                overflow: Overflow::clip(),
                ..default()
            },
            Metric {
                border: 1.,
                ..default()
            },
        );
        commands
            .entity(choice)
            .insert((BackgroundColor(IDLE), BorderColor::all(IDLE)));
        // Spawned before the label so the label draws over it.
        let fill = card_box(
            commands,
            &mut scaled,
            choice,
            Node {
                position_type: PositionType::Absolute,
                left: if i == 0 { Val::Auto } else { px(0.) },
                right: if i == 0 { px(0.) } else { Val::Auto },
                top: px(0.),
                bottom: px(0.),
                width: percent(0),
                ..default()
            },
            Metric::default(),
        );
        commands
            .entity(fill)
            .insert(BackgroundColor(progress_fill(COMPOUNDS[i])));
        labels[i] = card_text(
            commands,
            &mut scaled,
            choice,
            reverserally_core::ui_theme::FONT_SMALL,
            DIM,
        );
        commands
            .entity(labels[i])
            .insert(Text::new(if i == 0 { "‹ DRY" } else { "WET ›" }));
        choices[i] = choice;
        fill
    });
    commands.entity(root).insert(PitBox {
        slot,
        k: 0.,
        scaled,
        side: None,
        opacity: None,
        meter_row,
        meters,
        choice_row,
        choices,
        labels,
        fills,
    });
}

/// The car's centre on screen, lifted like the car cards, and the screen offset
/// of its side `CAR_HALF_WIDTH` to the right across its heading.
fn footprint(
    camera: &Camera,
    camera_transform: &GlobalTransform,
    car: &Transform,
) -> Option<(Vec2, Vec2)> {
    let center = car.translation + Vec3::Y * 1.2;
    let anchor = camera.world_to_viewport(camera_transform, center).ok()?;
    let right = (car.rotation * Vec3::X).with_y(0.).normalize_or_zero();
    let side = camera
        .world_to_viewport(camera_transform, center + right * CAR_HALF_WIDTH)
        .ok()?
        - anchor;
    (anchor.is_finite() && side.is_finite()).then_some((anchor, side))
}

/// The side of the car higher on screen, else the right. A car seen end-on
/// across its width has no side, so its box goes above it.
fn preferred_side(side: Vec2) -> f32 {
    let level = 1e-3 * side.length();
    if side.y < -level || (side.y <= level && side.x >= 0.) {
        1.
    } else {
        -1.
    }
}

/// Beside the car across its heading, so the neighbouring pit boxes along the
/// lane and the way out stay clear.
fn beside(anchor: Vec2, side: Vec2, chosen: f32, size: Vec2) -> Vec2 {
    let reach = side.length();
    let direction = if reach > 0.5 {
        side / reach * chosen
    } else {
        Vec2::NEG_Y
    };
    let extent = (direction.x.abs() * size.x + direction.y.abs() * size.y) / 2.;
    let center = anchor + direction * (reach + GAP + extent);
    center - size / 2.
}

/// Beside the car, kept inside the viewport.
fn place(anchor: Vec2, side: Vec2, chosen: f32, size: Vec2, viewport: Vec2) -> Vec2 {
    beside(anchor, side, chosen, size).clamp(Vec2::ZERO, (viewport - size).max(Vec2::ZERO))
}

/// Whether the box fits on screen on that side without clamping.
fn fits(anchor: Vec2, side: Vec2, chosen: f32, size: Vec2, viewport: Vec2) -> bool {
    let position = beside(anchor, side, chosen, size);
    position.cmpge(Vec2::ZERO).all() && (position + size).cmple(viewport).all()
}

/// The side a box opens on: the preferred one unless the other fits on screen
/// when it does not, or, both fitting alike, misses boxes it would overlap.
fn open_side(anchor: Vec2, side: Vec2, size: Vec2, viewport: Vec2, placed: &[Rect]) -> f32 {
    let score = |chosen: f32| {
        let position = beside(anchor, side, chosen, size);
        let rect = Rect::from_corners(position, position + size);
        let free = placed.iter().all(|other| rect.intersect(*other).is_empty());
        (fits(anchor, side, chosen, size, viewport), free)
    };
    let preferred = preferred_side(side);
    if score(-preferred) > score(preferred) {
        -preferred
    } else {
        preferred
    }
}

/// Whether another local human car sits under the box.
fn covers(rect: Rect, cars: &[(usize, Vec2)], slot: usize, margin: f32) -> bool {
    let rect = rect.inflate(margin);
    cars.iter()
        .any(|&(other, anchor)| other != slot && rect.contains(anchor))
}

/// A newly opened box starts at its target; an open one moves toward it at
/// a steady rate instead of jumping.
fn ease(current: Option<f32>, target: f32, seconds: f32) -> f32 {
    let Some(current) = current else {
        return target;
    };
    let step = seconds / FADE_SECONDS * (1. - FADED);
    current + (target - current).clamp(-step, step)
}

fn fade(color: Color, opacity: f32) -> Color {
    color.with_alpha(color.alpha() * opacity)
}

fn progress(choice: Choice, i: usize) -> f32 {
    if (i == 0 && choice.hold < 0) || (i == 1 && choice.hold > 0) {
        f32::from(choice.hold.unsigned_abs())
    } else {
        0.
    }
}

/// The fitted request's label, and one filling under a hold, read white.
fn label_color(choice: Choice, i: usize) -> [u8; 3] {
    if choice.wet == (i == 1) || progress(choice, i) > 0. {
        WHITE
    } else {
        DIM
    }
}

#[derive(bevy::ecs::system::SystemParam)]
struct Context<'w, 's> {
    window: Single<'w, 's, &'static Window>,
    scale: Res<'w, UiScale>,
    preferences: Res<'w, super::modern::Preferences>,
    car_hud: Res<'w, super::floating::Preferences>,
    view: Res<'w, reverserally_core::render_shared::ViewState>,
    flow: Res<'w, crate::race_ui::Flow>,
    editor: Option<Res<'w, reverserally_core::options_state::Editor>>,
    quit: Option<Res<'w, reverserally_core::quit::Prompt>>,
    custom: Option<Res<'w, reverserally_core::custom_camera::CustomCamera>>,
    time: Res<'w, Time<Real>>,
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

#[derive(bevy::ecs::system::SystemParam)]
struct Parts<'w, 's> {
    nodes: Query<'w, 's, &'static mut Node>,
    metrics: Query<'w, 's, &'static Metric>,
    fonts: Query<'w, 's, &'static mut TextFont>,
    text: Query<'w, 's, &'static mut Text>,
    text_colors: Query<'w, 's, &'static mut TextColor>,
    shadows: Query<'w, 's, &'static mut TextShadow>,
    backgrounds: Query<'w, 's, &'static mut BackgroundColor>,
    borders: Query<'w, 's, &'static mut BorderColor>,
    z: Query<'w, 's, &'static mut ZIndex>,
}

impl Parts<'_, '_> {
    fn display(&mut self, entity: Entity, shown: bool) {
        let display = if shown { Display::Flex } else { Display::None };
        let mut node = self.nodes.get_mut(entity).unwrap();
        if node.display != display {
            node.display = display;
        }
    }

    fn text(&mut self, entity: Entity, value: &str, color: Color) {
        let mut text = self.text.get_mut(entity).unwrap();
        if text.0 != value {
            value.clone_into(&mut text.0);
        }
        self.text_color(entity, color);
    }

    /// The text's shadow fades with it.
    fn text_color(&mut self, entity: Entity, color: Color) {
        let mut current = self.text_colors.get_mut(entity).unwrap();
        if current.0 != color {
            current.0 = color;
        }
        if let Ok(mut shadow) = self.shadows.get_mut(entity) {
            let next = reverserally_core::ui_theme::SHADOW.color;
            let next = next.with_alpha(next.alpha() * color.alpha());
            if shadow.color != next {
                shadow.color = next;
            }
        }
    }

    fn background(&mut self, entity: Entity, color: Color) {
        let mut current = self.backgrounds.get_mut(entity).unwrap();
        if current.0 != color {
            current.0 = color;
        }
    }

    fn width(&mut self, entity: Entity, width: Val) {
        let mut node = self.nodes.get_mut(entity).unwrap();
        if node.width != width {
            node.width = width;
        }
    }
}

fn update(
    sim: NonSend<Simulation>,
    ctx: Context,
    mut boxes: Query<(Entity, &mut PitBox)>,
    mut parts: Parts,
) {
    let active = !ctx.view.hud_hidden
        && !sim.failed
        && ctx.view.attended(&ctx.window)
        && matches!(
            ctx.flow.phase,
            crate::race_ui::Phase::Racing | crate::race_ui::Phase::Countdown
        )
        && ctx.editor.as_ref().is_none_or(|e| !e.open)
        && ctx.quit.as_ref().is_none_or(|q| !q.blocking())
        && ctx.custom.as_ref().is_none_or(|c| !c.editing());
    let (camera, camera_transform) = *ctx.camera;
    let camera_transform = GlobalTransform::from(*camera_transform);
    let viewport = camera
        .logical_viewport_size()
        .unwrap_or(Vec2::new(ctx.window.width(), ctx.window.height()));
    let scale = ctx.scale.0.max(0.01);
    let factor = f32::from(ctx.preferences.scale) / 100.;
    let k = factor / scale;
    let followed = ctx
        .view
        .follow_player
        .min(sim.current.count.saturating_sub(1));
    let footprints: Vec<_> = ctx
        .cars
        .iter()
        .filter(|(car, _)| car.0 < sim.current.count)
        .filter_map(|(car, transform)| {
            footprint(camera, &camera_transform, transform).map(|f| (car.0, f))
        })
        .collect();
    let locals: Vec<_> = footprints
        .iter()
        .filter(|(slot, _)| local(&sim, followed, *slot))
        .map(|&(slot, (anchor, _))| (slot, anchor))
        .collect();
    let mut order: Vec<_> = boxes.iter().map(|(e, b)| (b.slot, e)).collect();
    order.sort_unstable();
    let mut placed: Vec<Rect> = Vec::new();
    for (slot, entity) in order {
        let mut pit_box = boxes.get_mut(entity).unwrap().1;
        let shown = active
            .then(|| content(&sim, followed, ctx.car_hud.pit_meter, slot))
            .flatten()
            .zip(
                footprints
                    .iter()
                    .find(|(car, _)| *car == slot)
                    .map(|&(_, f)| f),
            )
            .filter(|(_, (anchor, _))| {
                anchor.cmpge(Vec2::ZERO).all() && anchor.cmple(viewport).all()
            });
        let Some(((meters, choice), (anchor, side))) = shown else {
            pit_box.side = None;
            pit_box.opacity = None;
            parts.display(entity, false);
            continue;
        };
        let pit_box = &mut *pit_box;
        super::floating::rescale(
            k,
            &mut pit_box.k,
            &pit_box.scaled,
            &mut parts.nodes,
            &parts.metrics,
            &mut parts.fonts,
        );
        let count = meters.iter().filter(|&&m| m).count();
        let base = size(count, choice.is_some());
        let size = base * factor;
        // Choose a side when the box opens and keep it while it stays open,
        // unless a resize or zoom leaves it off screen where the other fits.
        let chosen = match pit_box.side {
            Some(kept)
                if fits(anchor, side, kept, size, viewport)
                    || !fits(anchor, side, -kept, size, viewport) =>
            {
                kept
            }
            _ => open_side(anchor, side, size, viewport, &placed),
        };
        pit_box.side = Some(chosen);
        let position = place(anchor, side, chosen, size, viewport);
        let rect = Rect::from_corners(position, position + size);
        placed.push(rect);
        {
            let mut node = parts.nodes.get_mut(entity).unwrap();
            node.display = Display::Flex;
            node.width = px(base.x * k);
            node.height = px(base.y * k);
            node.left = px(position.x / scale);
            node.top = px(position.y / scale);
        }
        let order = ZIndex(anchor.y.round() as i32);
        if let Ok(mut z) = parts.z.get_mut(entity)
            && *z != order
        {
            *z = order;
        }
        let target = if covers(rect, &locals, slot, GAP * factor) {
            FADED
        } else {
            1.
        };
        let opacity = ease(pit_box.opacity, target, ctx.time.delta_secs());
        pit_box.opacity = Some(opacity);
        parts.background(entity, fade(BACKGROUND, opacity));

        parts.display(pit_box.meter_row, count > 0);
        let readings = super::floating::meter_readings(&sim.current.consumables[slot]);
        for (i, (meter, (value, color))) in pit_box.meters.into_iter().zip(readings).enumerate() {
            parts.display(meter.slot, meters[i]);
            parts.text(
                meter.value,
                &format!("{value}%"),
                fade(Color::WHITE, opacity),
            );
            parts.background(meter.slot, fade(BAR_TRACK, opacity));
            parts.background(meter.fill, fade(bar_fill(color), opacity));
            parts.width(meter.fill, percent(value as f32));
        }

        parts.display(pit_box.choice_row, choice.is_some());
        let Some(choice) = choice else { continue };
        for (i, compound) in COMPOUNDS.into_iter().enumerate() {
            let selected = choice.wet == (i == 1);
            let fill = if selected {
                selected_background(compound)
            } else {
                IDLE
            };
            parts.background(pit_box.choices[i], fade(fill, opacity));
            let border =
                BorderColor::all(fade(if selected { rgb(compound) } else { IDLE }, opacity));
            let mut current = parts.borders.get_mut(pit_box.choices[i]).unwrap();
            if *current != border {
                *current = border;
            }
            parts.text_color(
                pit_box.labels[i],
                fade(rgb(label_color(choice, i)), opacity),
            );
            parts.background(pit_box.fills[i], fade(progress_fill(compound), opacity));
            parts.width(pit_box.fills[i], percent(progress(choice, i)));
        }
    }
}
