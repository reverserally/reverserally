//! Multitouch presentation input in window logical pixels.
use bevy::{
    asset::RenderAssetUsages,
    input::touch::{TouchInput, TouchPhase},
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};
use reverserally_engine::physics::controls::with_tap;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Resource, Default)]
pub struct Controls {
    fingers: BTreeMap<u64, Vec2>,
    held: [u8; 4],
    pressed: [u8; 4],
    recovery_fingers: BTreeSet<u64>,
    recovery_pressed: bool,
    layout: Option<Layout>,
}

impl Controls {
    pub fn clear(&mut self) {
        *self = Self::default();
    }

    pub fn merge(
        &self,
        mut held: reverserally_core::bridge::InputFrame,
        mut pressed: reverserally_core::bridge::InputFrame,
    ) -> (
        reverserally_core::bridge::InputFrame,
        reverserally_core::bridge::InputFrame,
    ) {
        for i in 0..4 {
            held[0][i] = with_tap(self.held[i], held[0][i]);
            pressed[0][i] = with_tap(self.pressed[i], pressed[0][i]);
        }
        (held, pressed)
    }

    pub fn recovery_pressed(&self) -> bool {
        self.recovery_pressed
    }

    fn sample(
        &mut self,
        events: impl Iterator<Item = TouchInput>,
        window: Entity,
        enabled: bool,
        bounds: &Layout,
        recovery: bool,
    ) {
        if self.layout.is_some_and(|old| old != *bounds) {
            self.clear();
        }
        self.layout = Some(*bounds);
        self.pressed = [0; 4];
        self.recovery_pressed = false;
        if !recovery {
            self.recovery_fingers.clear();
        }
        if !enabled {
            events.for_each(drop);
            self.clear();
            return;
        }
        for event in events.filter(|event| event.window == window) {
            match event.phase {
                TouchPhase::Started => {
                    self.fingers.insert(event.id, event.position);
                    self.recovery_fingers.remove(&event.id);
                    if recovery && bounds.recovery.contains(event.position) {
                        self.recovery_fingers.insert(event.id);
                    }
                }
                TouchPhase::Moved => {
                    // A finger held through pause/reset must lift and start again.
                    if let Some(position) = self.fingers.get_mut(&event.id) {
                        *position = event.position;
                    }
                    if !bounds.recovery.contains(event.position) {
                        self.recovery_fingers.remove(&event.id);
                    }
                }
                TouchPhase::Ended | TouchPhase::Canceled => {
                    self.fingers.remove(&event.id);
                    let armed = self.recovery_fingers.remove(&event.id);
                    self.recovery_pressed |= recovery
                        && armed
                        && event.phase == TouchPhase::Ended
                        && bounds.recovery.contains(event.position);
                }
            }
            let held = self.hit(bounds);
            for (i, &value) in held.iter().enumerate() {
                self.pressed[i] |= value & (1 - self.held[i]);
            }
            self.held = held;
        }
        self.held = self.hit(bounds);
    }

    fn hit(&self, bounds: &Layout) -> [u8; 4] {
        bounds
            .hit_arrows
            .map(|rect| u8::from(self.fingers.values().any(|&point| rect.contains(point))))
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Layout {
    pub arrows: [Rect; 4],
    hit_arrows: [Rect; 4],
    pub recovery: Rect,
}

impl Layout {
    #[cfg(test)]
    pub fn hit_arrows(&self) -> [Rect; 4] {
        self.hit_arrows
    }
}

/// Move the thumb groups away from the gesture edges, leaving room for the HUD.
/// Invisible targets extend beyond the arrows, with a gap between controls.
pub fn layout(area: Rect) -> Layout {
    let side = (area.height() * 0.20)
        .min(area.width() * 0.14)
        .clamp(64., 112.);
    let gap = 12.;
    let margin = 36.;
    let y = (area.max.y - 56. - side).max(area.min.y + 12.);
    let arrows = [
        Vec2::new(area.max.x - margin - side, y),
        Vec2::new(area.max.x - margin - 2. * side - gap, y),
        Vec2::new(area.min.x + margin, y),
        Vec2::new(area.min.x + margin + side + gap, y),
    ]
    .map(|min| Rect::from_corners(min, min + Vec2::splat(side)));
    let recovery_min = area.min + Vec2::splat(20.);
    let recovery = Rect::from_corners(recovery_min, recovery_min + Vec2::splat(56.));
    let hit_arrows = arrows.map(|rect| {
        let mut hit = Rect::from_corners(rect.min - Vec2::splat(24.), rect.max + Vec2::splat(24.))
            .intersect(area);
        // Split the space between arrows, leaving two pixels of neutral space.
        for other in arrows {
            if other.max.x <= rect.min.x {
                hit.min.x = hit.min.x.max((other.max.x + rect.min.x) * 0.5 + 1.);
            } else if rect.max.x <= other.min.x {
                hit.max.x = hit.max.x.min((rect.max.x + other.min.x) * 0.5 - 1.);
            }
        }
        hit
    });
    Layout {
        arrows,
        hit_arrows,
        recovery,
    }
}

#[derive(Component)]
pub struct DriveControl(usize);

#[derive(Component)]
pub struct DriveCaption;

#[derive(Component)]
pub struct RecoveryIcon;

// Rasterize the loop and arrowhead once, without depending on system-font glyphs.
fn recovery_icon() -> Image {
    let mut pixels = Vec::with_capacity(64 * 64 * 4);
    for y in 0..64 {
        for x in 0..64 {
            let mut coverage = 0;
            for sy in 0..4 {
                for sx in 0..4 {
                    let p = Vec2::new(
                        x as f32 + (sx as f32 + 0.5) / 4. - 32.,
                        y as f32 + (sy as f32 + 0.5) / 4. - 32.,
                    );
                    let arc = (p.length() - 19.).abs() <= 2.5 && (p.x >= 0. || p.y >= 0.);
                    let head =
                        (-10. ..=4.).contains(&p.x) && (p.y + 19.).abs() <= (p.x + 10.) * 8. / 14.;
                    coverage += u8::from(arc || head);
                }
            }
            pixels.extend_from_slice(&[255, 255, 255, (u16::from(coverage) * 255 / 16) as u8]);
        }
    }
    Image::new(
        Extent3d {
            width: 64,
            height: 64,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        pixels,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
    )
}

#[cfg(test)]
pub(super) use crate::android::content_rect;
pub use crate::android::usable_rect;

type Session<'w> = (
    NonSend<'w, reverserally_core::simulation::Simulation>,
    Res<'w, crate::race_ui::Flow>,
    Option<Res<'w, reverserally_core::options_state::Editor>>,
    Option<Res<'w, reverserally_core::quit::Prompt>>,
    Option<Res<'w, super::view_controls::ViewControls>>,
);

pub fn update(
    mut commands: Commands,
    mut events: MessageReader<TouchInput>,
    mut controls: ResMut<Controls>,
    window: Single<(Entity, &Window)>,
    presentation: (Res<UiScale>, ResMut<Assets<Image>>),
    session: Session,
    mut arrows: Query<(
        &DriveControl,
        &mut Node,
        &mut BackgroundColor,
        &mut Visibility,
    )>,
) {
    let (entity, window) = *window;
    let (scale, mut images) = presentation;
    let (sim, flow, options, quit, tray) = session;
    let spike = sim.is_android() && sim.playback.is_none() && sim.script.is_none();
    let enabled = spike
        && window.focused
        && !sim.failed
        && matches!(
            flow.phase,
            crate::race_ui::Phase::Countdown | crate::race_ui::Phase::Racing
        )
        && options.is_none_or(|editor| !editor.open)
        && quit.is_none_or(|prompt| !prompt.blocking());
    let bounds = layout(usable_rect(window));
    let recovery = enabled
        && flow.phase == crate::race_ui::Phase::Racing
        && sim.bridge.recovery_enabled
        && (0..sim.current.count).any(|i| !sim.bridge.ai[i] && sim.bridge.input_slots[i] == 0);
    // Always consume messages, including while paused, so old presses cannot replay.
    // A finger that went down on the View tray belongs to it, even if it
    // slides over an arrow.
    let ours = |event: &TouchInput| tray.as_ref().is_none_or(|tray| !tray.owns(event.id));
    controls.sample(
        events.read().copied().filter(ours),
        entity,
        enabled,
        &bounds,
        recovery,
    );
    let node = |rect: Rect| Node {
        position_type: PositionType::Absolute,
        left: px(rect.min.x / scale.0),
        top: px(rect.min.y / scale.0),
        width: px(rect.width() / scale.0),
        height: px(rect.height() / scale.0),
        justify_content: JustifyContent::Center,
        align_items: AlignItems::Center,
        border: if rect == bounds.recovery {
            UiRect::ZERO
        } else {
            UiRect::all(px(2))
        },
        ..default()
    };
    let color = |i| {
        BackgroundColor(if i == 4 {
            Color::NONE
        } else if controls.held[i] != 0 {
            Color::srgba(0.03, 0.55, 0.72, 0.92)
        } else {
            Color::srgba(0.025, 0.06, 0.08, 0.72)
        })
    };
    let visibility = |i| {
        if enabled && (i != 4 || recovery) {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        }
    };
    if arrows.is_empty() && spike {
        let recovery_image = images.add(recovery_icon());
        for (i, label) in ["↑", "↓", "←", "→", ""].into_iter().enumerate() {
            commands
                .spawn((
                    DriveControl(i),
                    node(if i == 4 {
                        bounds.recovery
                    } else {
                        bounds.arrows[i]
                    }),
                    color(i),
                    visibility(i),
                    BorderColor::all(Color::srgba(0.8, 0.92, 1., 0.8)),
                    GlobalZIndex(100),
                    bevy::ui::FocusPolicy::Pass,
                ))
                .with_children(|button| {
                    if i == 4 {
                        button.spawn((
                            RecoveryIcon,
                            ImageNode {
                                color: Color::srgba(1., 1., 1., 0.6),
                                ..ImageNode::new(recovery_image.clone())
                            },
                            Node {
                                width: percent(72),
                                height: percent(72),
                                ..default()
                            },
                        ));
                        return;
                    }
                    button.spawn((
                        Text::new(label),
                        DriveCaption,
                        TextFont {
                            font_size: FontSize::Px(32. / scale.0),
                            ..default()
                        },
                    ));
                });
        }
    }
    for (arrow, mut geometry, mut background, mut visible) in &mut arrows {
        geometry.set_if_neq(node(if arrow.0 == 4 {
            bounds.recovery
        } else {
            bounds.arrows[arrow.0]
        }));
        background.set_if_neq(color(arrow.0));
        visible.set_if_neq(visibility(arrow.0));
    }
}

pub fn update_captions(
    scale: Res<UiScale>,
    mut captions: Query<&mut TextFont, With<DriveCaption>>,
) {
    let size = FontSize::Px(32. / scale.0);
    for mut font in &mut captions {
        if font.font_size != size {
            font.font_size = size;
        }
    }
}

#[derive(Component)]
pub struct MenuButton;

#[derive(Component)]
pub struct MenuButtonCaption;

#[derive(Component)]
pub struct PauseIcon;

type MenuButtons<'w, 's> = Query<
    'w,
    's,
    (
        Ref<'static, Interaction>,
        &'static mut Node,
        &'static mut Visibility,
        &'static mut BackgroundColor,
    ),
    (With<MenuButton>, Without<PauseIcon>),
>;
type PauseIcons<'w, 's> = Query<
    'w,
    's,
    (&'static mut Node, &'static mut Visibility),
    (With<PauseIcon>, Without<MenuButton>),
>;

/// The live driving overlay opens pause or completed-race results.
pub fn menu_controls(
    mut commands: Commands,
    window: Single<&Window>,
    session: (
        NonSendMut<reverserally_core::simulation::Simulation>,
        ResMut<crate::race_ui::Flow>,
        ResMut<Controls>,
        Res<UiScale>,
    ),
    mut buttons: MenuButtons,
    mut captions: Query<(&mut Text, &mut TextFont), With<MenuButtonCaption>>,
    mut icons: PauseIcons,
) {
    use crate::race_ui::{Action, Phase};
    let (mut sim, mut flow, mut controls, scale) = session;
    if !sim.is_android_app() {
        return;
    }
    let complete = sim.race.as_ref().is_some_and(|race| race.complete());
    let shown =
        window.focused && !sim.failed && matches!(flow.phase, Phase::Countdown | Phase::Racing);
    let pause = !complete;
    let caption = if complete { "Results" } else { "" };
    let area = usable_rect(&window);
    let bounds = Node {
        position_type: PositionType::Absolute,
        left: px((area.max.x - if pause { 76. } else { 140. }) / scale.0),
        top: px((area.min.y + 20.) / scale.0),
        width: px(if pause { 56. } else { 120. } / scale.0),
        height: px(if pause { 56. } else { 52. } / scale.0),
        align_items: AlignItems::Center,
        justify_content: JustifyContent::Center,
        ..default()
    };
    let background = BackgroundColor(if pause {
        Color::NONE
    } else {
        Color::srgb_u8(0, 55, 76)
    });
    let icon_node = Node {
        width: px(24. / scale.0),
        height: px(28. / scale.0),
        justify_content: JustifyContent::SpaceBetween,
        ..default()
    };
    let icon_visibility = if pause {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    };
    if buttons.is_empty() {
        commands
            .spawn((
                MenuButton,
                Button,
                bounds,
                background,
                if shown {
                    Visibility::Inherited
                } else {
                    Visibility::Hidden
                },
                GlobalZIndex(100),
            ))
            .with_children(|button| {
                button
                    .spawn((PauseIcon, icon_node.clone(), icon_visibility))
                    .with_children(|icon| {
                        for _ in 0..2 {
                            icon.spawn((
                                Node {
                                    width: percent(25),
                                    height: percent(100),
                                    ..default()
                                },
                                BackgroundColor(Color::srgba(1., 1., 1., 0.6)),
                            ));
                        }
                    });
                button.spawn((
                    MenuButtonCaption,
                    Text::new(caption),
                    TextFont {
                        font: reverserally_core::ui_font::LABEL.into(),
                        font_size: FontSize::Px(20. / scale.0),
                        ..default()
                    },
                    TextLayout::no_wrap(),
                ));
            });
        return;
    }
    let button_visibility = if shown {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    };
    let caption_size = FontSize::Px(20. / scale.0);
    for (interaction, mut node, mut visibility, mut color) in &mut buttons {
        if *node != bounds {
            *node = bounds.clone();
        }
        color.set_if_neq(background);
        visibility.set_if_neq(button_visibility);
        if shown && interaction.is_changed() && *interaction == Interaction::Pressed {
            if complete {
                flow.action = Some(Action::RaceResults);
            } else {
                flow.pause();
                controls.clear();
                sim.clock.clear();
            }
        }
    }
    for (mut node, mut visibility) in &mut icons {
        if *node != icon_node {
            *node = icon_node.clone();
        }
        visibility.set_if_neq(icon_visibility);
    }
    for (mut text, mut font) in &mut captions {
        if text.0 != caption {
            text.0 = caption.into();
        }
        if font.font_size != caption_size {
            font.font_size = caption_size;
        }
    }
}

#[derive(Component)]
pub struct SkipButton;

#[derive(Component)]
pub struct SkipCaption;

/// What the skip button says: Confirm's skip of a rally wait or of the AI's
/// remaining laps after every player finished, or the cancel of a skip
/// under way. None while there is nothing to skip.
/// The skip button's caption and the request it sends where desktop Confirm
/// acts: skip a wait or the rest of the race, cancel a skip, or leave a
/// completed calibration once nothing is left to skip.
pub fn skip_button(
    sim: &reverserally_core::simulation::Simulation,
    flow: &crate::race_ui::Flow,
    estimate: Option<&crate::skill_estimate::Estimate>,
) -> Option<(&'static str, crate::race_ui::Action)> {
    use crate::race_ui::Action::{Leave, SkipWait};
    if flow.phase != crate::race_ui::Phase::Racing || sim.failed {
        return None;
    }
    if flow.race_skip.is_some() {
        return Some(("Cancel", SkipWait));
    }
    if sim.skip_target().is_none() {
        return crate::skill_estimate::confirmed(estimate, flow, true)
            .then_some(("Continue", Leave));
    }
    let individual = sim
        .race
        .as_ref()
        .is_some_and(|race| race.individual_starts());
    Some((
        if individual {
            "Skip wait"
        } else {
            "Skip to results"
        },
        SkipWait,
    ))
}

/// The skip button, left of Pause.
pub(super) fn skip_rect(area: Rect) -> Rect {
    let min = Vec2::new(area.max.x - 76. - 12. - 220., area.min.y + 20.);
    Rect::from_corners(min, min + Vec2::new(220., 56.))
}

/// The button beside pause that acts where Enter does on desktop.
pub fn skip_control(
    mut commands: Commands,
    window: Single<&Window>,
    session: (
        NonSend<reverserally_core::simulation::Simulation>,
        ResMut<crate::race_ui::Flow>,
        Res<UiScale>,
        Option<Res<crate::skill_estimate::Estimate>>,
    ),
    mut buttons: Query<(Ref<Interaction>, &mut Node, &mut Visibility), With<SkipButton>>,
    mut captions: Query<(&mut Text, &mut TextFont), With<SkipCaption>>,
) {
    let (sim, mut flow, scale, estimate) = session;
    if !sim.is_android_app() {
        return;
    }
    let button = skip_button(&sim, &flow, estimate.as_deref()).filter(|_| window.focused);
    let caption = button.map(|(caption, _)| caption);
    let rect = skip_rect(usable_rect(&window));
    let bounds = Node {
        position_type: PositionType::Absolute,
        left: px(rect.min.x / scale.0),
        top: px(rect.min.y / scale.0),
        width: px(rect.width() / scale.0),
        height: px(rect.height() / scale.0),
        align_items: AlignItems::Center,
        justify_content: JustifyContent::Center,
        border_radius: BorderRadius::all(px(8. / scale.0)),
        ..default()
    };
    let visibility = if caption.is_some() {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    };
    let font = FontSize::Px(20. / scale.0);
    if buttons.is_empty() {
        commands
            .spawn((
                SkipButton,
                Button,
                bounds,
                BackgroundColor(Color::srgb_u8(0, 55, 76)),
                visibility,
                GlobalZIndex(100),
            ))
            .with_children(|button| {
                button.spawn((
                    SkipCaption,
                    Text::new(caption.unwrap_or_default()),
                    TextFont {
                        font: reverserally_core::ui_font::LABEL.into(),
                        font_size: font,
                        ..default()
                    },
                    TextLayout::no_wrap(),
                ));
            });
        return;
    }
    for (interaction, mut node, mut shown) in &mut buttons {
        if *node != bounds {
            *node = bounds.clone();
        }
        shown.set_if_neq(visibility);
        if let Some((_, action)) = button
            && interaction.is_changed()
            && *interaction == Interaction::Pressed
        {
            flow.action = Some(action);
        }
    }
    let next_caption = caption.unwrap_or_default();
    for (mut text, mut text_font) in &mut captions {
        if text.0 != next_caption {
            text.0 = next_caption.into();
        }
        if text_font.font_size != font {
            text_font.font_size = font;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layout_respects_reported_content_and_keeps_large_targets_separate() {
        for size in [
            Vec2::new(480., 320.),
            Vec2::new(780., 360.),
            Vec2::new(873., 393.),
            Vec2::new(1280., 720.),
        ] {
            let full = Rect::from_corners(Vec2::ZERO, size);
            let area = content_rect(
                full,
                2.,
                [
                    48,
                    16,
                    (size.x * 2. - 32.) as i32,
                    (size.y * 2. - 24.) as i32,
                ],
            );
            let bounds = layout(area);
            assert_eq!(bounds.recovery.min, area.min + Vec2::splat(20.));
            assert_eq!(bounds.recovery.size(), Vec2::splat(56.));
            let controls: Vec<_> = bounds
                .hit_arrows
                .into_iter()
                .chain([bounds.recovery])
                .collect();
            for (i, rect) in controls.iter().enumerate() {
                assert!(rect.width() >= 52. && rect.height() >= 52.);
                assert!(area.contains(rect.min) && area.contains(rect.max));
                for other in &controls[i + 1..] {
                    let overlap = rect.intersect(*other);
                    assert!(overlap.width() <= 0. || overlap.height() <= 0.);
                }
            }
            for (visual, hit) in bounds.arrows.into_iter().zip(bounds.hit_arrows) {
                assert!(hit.contains(visual.min) && hit.contains(visual.max));
                assert!(hit.width() > visual.width() && hit.height() > visual.height());
                assert_eq!(hit.max.y, visual.max.y + 24.);
            }
            assert!(bounds.arrows.iter().all(|rect| rect.width() >= 64.));
            assert!(bounds.arrows[2].min.x >= area.min.x + 36.);
            assert!(bounds.arrows[0].max.x <= area.max.x - 36.);
            assert_eq!(content_rect(full, 2., [0; 4]), full);
            assert_eq!(content_rect(full, 2., [100, 0, 20, 50]), full);
        }
    }

    #[test]
    fn recovery_needs_a_completed_tap_and_resize_discards_held_controls() {
        let window = Entity::PLACEHOLDER;
        let bounds = layout(Rect::from_corners(Vec2::ZERO, Vec2::new(780., 360.)));
        let event = |phase, position| TouchInput {
            window,
            id: 1,
            phase,
            position,
            force: None,
        };
        let point = bounds.recovery.center();
        let mut controls = Controls::default();
        controls.sample(
            [
                event(TouchPhase::Started, point),
                event(TouchPhase::Ended, point),
            ]
            .into_iter(),
            window,
            true,
            &bounds,
            true,
        );
        assert!(controls.recovery_pressed());
        controls.sample(std::iter::empty(), window, true, &bounds, true);
        assert!(!controls.recovery_pressed());
        for (phase, position) in [
            (TouchPhase::Canceled, point),
            (TouchPhase::Moved, Vec2::ZERO),
        ] {
            controls.sample(
                [
                    event(TouchPhase::Started, point),
                    event(phase, position),
                    event(TouchPhase::Ended, point),
                ]
                .into_iter(),
                window,
                true,
                &bounds,
                true,
            );
            assert!(!controls.recovery_pressed());
        }
        controls.sample(
            [
                event(TouchPhase::Started, point),
                event(TouchPhase::Ended, point),
            ]
            .into_iter(),
            window,
            true,
            &bounds,
            false,
        );
        assert!(!controls.recovery_pressed());
        controls.sample(
            [event(TouchPhase::Started, bounds.arrows[0].center())].into_iter(),
            window,
            true,
            &bounds,
            true,
        );
        assert_eq!(controls.held[0], 1);
        let resized = layout(Rect::from_corners(Vec2::ZERO, Vec2::new(873., 393.)));
        controls.sample(
            [event(TouchPhase::Moved, resized.arrows[0].center())].into_iter(),
            window,
            true,
            &resized,
            true,
        );
        assert_eq!(controls.held, [0; 4]);
    }

    #[test]
    fn multitouch_release_slide_cancel_and_short_taps_use_the_live_input_queue() {
        let window = Entity::PLACEHOLDER;
        let bounds = layout(Rect::from_corners(Vec2::ZERO, Vec2::new(960., 540.)));
        let event = |id, phase, key: usize| TouchInput {
            id,
            phase,
            position: Vec2::new(
                bounds.arrows[key].center().x,
                bounds.arrows[key].max.y + 20.,
            ),
            window,
            force: None,
        };
        let mut touch = Controls::default();
        let mut queue = reverserally_core::input::PlayersInput::default();
        let neutral = [[0; 4]; reverserally_core::bridge::MAX_PLAYERS];
        touch.sample(
            [
                event(1, TouchPhase::Started, 0),
                event(2, TouchPhase::Started, 2),
            ]
            .into_iter(),
            window,
            true,
            &bounds,
            false,
        );
        let (held, pressed) = touch.merge(neutral, neutral);
        assert_eq!(held[0], [1, 0, 1, 0]);
        queue.observe(held, pressed);
        assert_eq!(queue.take(held)[0], [1, 0, 1, 0]);
        touch.sample(
            [
                event(2, TouchPhase::Moved, 3),
                event(1, TouchPhase::Ended, 0),
            ]
            .into_iter(),
            window,
            true,
            &bounds,
            false,
        );
        assert_eq!(touch.held, [0, 0, 0, 1]);
        touch.sample(
            [event(2, TouchPhase::Canceled, 3)].into_iter(),
            window,
            true,
            &bounds,
            false,
        );
        assert_eq!(touch.held, [0; 4]);
        touch.sample(
            [
                event(3, TouchPhase::Started, 1),
                event(3, TouchPhase::Ended, 1),
            ]
            .into_iter(),
            window,
            true,
            &bounds,
            false,
        );
        let (held, pressed) = touch.merge(neutral, neutral);
        queue.observe(held, pressed);
        assert_eq!(queue.take(held)[0], [0, 1, 0, 0]);
        assert_eq!(queue.take(held)[0], [0; 4]);
        touch.sample(
            [event(4, TouchPhase::Started, 0)].into_iter(),
            window,
            false,
            &bounds,
            false,
        );
        touch.sample(
            [event(4, TouchPhase::Moved, 0)].into_iter(),
            window,
            true,
            &bounds,
            false,
        );
        assert_eq!(touch.held, [0; 4]);
        touch.sample(
            [event(5, TouchPhase::Started, 0)].into_iter(),
            window,
            true,
            &bounds,
            false,
        );
        touch.clear();
        touch.sample(
            [event(5, TouchPhase::Moved, 0)].into_iter(),
            window,
            true,
            &bounds,
            false,
        );
        assert_eq!(touch.held, [0; 4]);
    }
}
