//! The touch View tray: the desktop's camera, watched-car, card-peek and HUD
//! shortcuts while driving or watching a replay, and the drone's flight
//! while flying it. Buttons feed the shared shortcut actions, as a pad
//! does, so the same code handles them.
use crate::controller_ui::TouchActions;
use bevy::{
    input::touch::{TouchInput, TouchPhase},
    prelude::*,
    ui::FocusPolicy,
};
use reverserally_engine::settings::CameraMode;
use std::collections::BTreeMap;

/// What a button does with its shortcut.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Opens or closes the tray.
    Toggle,
    /// Taps the shortcut on release inside the button.
    Tap(&'static str),
    /// Holds the shortcut while a finger stays on the button.
    Hold(&'static str),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Entry {
    pub label: &'static str,
    pub kind: Kind,
    /// A toggle that is on, such as a shown HUD.
    pub on: bool,
}

const fn entry(label: &'static str, kind: Kind, on: bool) -> Entry {
    Entry { label, kind, on }
}

#[derive(Resource, Default)]
pub struct ViewControls {
    open: bool,
    /// Each finger's position and the button it went down on.
    fingers: BTreeMap<u64, (Vec2, Option<usize>)>,
    /// Buttons and their window rectangles in logical pixels.
    buttons: Vec<(Entry, Rect)>,
}

impl ViewControls {
    pub fn buttons(&self) -> &[(Entry, Rect)] {
        &self.buttons
    }

    /// Whether a finger went down on one of the tray's buttons.
    pub fn owns(&self, finger: u64) -> bool {
        self.fingers
            .get(&finger)
            .is_some_and(|(_, start)| start.is_some())
    }

    fn held(&self, index: usize) -> bool {
        self.fingers.values().any(|&(position, start)| {
            start == Some(index)
                && self
                    .buttons
                    .get(index)
                    .is_some_and(|(_, rect)| rect.contains(position))
        })
    }
}

/// What the screen shows the tray over.
pub struct Context {
    pub replay: bool,
    pub drone: bool,
    pub mode: CameraMode,
    pub dynamic: bool,
    pub dynamic_pan: bool,
    pub hud: bool,
    pub names: bool,
    pub replay_controls: bool,
}

/// The tray's buttons, the View toggle first.
pub fn entries(context: &Context, open: bool) -> Vec<Entry> {
    use Kind::{Hold, Tap};
    let mut entries = vec![entry("View", Kind::Toggle, open)];
    if !open {
        return entries;
    }
    if context.drone {
        entries.extend([
            entry("Forward", Hold("flight_forward"), false),
            entry("Back", Hold("flight_back"), false),
            entry("Left", Hold("flight_left"), false),
            entry("Right", Hold("flight_right"), false),
            entry("Up", Hold("flight_up"), false),
            entry("Down", Hold("flight_down"), false),
            entry("Turn left", Hold("rotate_left"), false),
            entry("Turn right", Hold("rotate_right"), false),
            entry("Tilt up", Hold("tilt_up"), false),
            entry("Tilt down", Hold("tilt_down"), false),
            entry("Slower", Tap("flight_slower"), false),
            entry("Faster", Tap("flight_faster"), false),
            entry("Zoom out", Hold("zoom_out"), false),
            entry("Zoom in", Hold("zoom_in"), false),
            entry("Drone", Tap("free_camera"), true),
            entry("Controls", Tap("replay_controls"), context.replay_controls),
        ]);
        return entries;
    }
    entries.extend([
        entry("Camera", Tap("camera_mode"), false),
        entry("Reset", Tap("camera_reset"), false),
        entry("Zoom out", Hold("zoom_out"), false),
        entry("Zoom in", Hold("zoom_in"), false),
    ]);
    if context.mode == CameraMode::Follow {
        entries.extend([
            entry("Turn left", Hold("rotate_left"), false),
            entry("Turn right", Hold("rotate_right"), false),
            entry("Tilt up", Hold("tilt_up"), false),
            entry("Tilt down", Hold("tilt_down"), false),
            entry("Auto zoom", Tap("dynamic_zoom"), context.dynamic),
            entry("Auto pan", Tap("dynamic_pan"), context.dynamic_pan),
        ]);
    }
    entries.extend([
        entry("Prev car", Tap("focus_previous"), false),
        entry("Next car", Tap("focus"), false),
    ]);
    if !context.replay {
        // Holding shows every car's card, as the desktop key does.
        entries.push(entry("Cards", Hold("peek_all"), false));
    }
    entries.extend([
        entry("HUD", Tap("hud"), context.hud),
        entry("Names", Tap("car_name_labels"), context.names),
    ]);
    if context.replay {
        entries.extend([
            entry("Drone", Tap("free_camera"), false),
            entry("Controls", Tap("replay_controls"), context.replay_controls),
        ]);
    }
    entries
}

const TOP: f32 = 20.;
const TOGGLE: Vec2 = Vec2::new(96., 56.);
const ROW: f32 = 48.;
const GAP: f32 = 8.;
/// Fits the longest label, "Turn right", and eight buttons a row on a
/// 640-pixel-wide phone.
const MIN_WIDTH: f32 = 68.;
const MAX_WIDTH: f32 = 120.;

/// The View toggle at the top centre, clear of the HUD's corners, and the
/// tray in centred rows under it, clear of the pedals and steering. On a
/// narrow phone the toggle moves left of the skip button, beside Recover.
pub fn layout(area: Rect, count: usize) -> Vec<Rect> {
    let top = area.min.y + TOP;
    let drive = super::touch::layout(area);
    let left = drive.recovery.max.x + 12.;
    let right = super::touch::skip_rect(area).min.x - 12.;
    let width = TOGGLE.x.min(right - left).max(MIN_WIDTH);
    let x = (area.center().x - width / 2.).min(right - width).max(left);
    let toggle_min = Vec2::new(x, top);
    let mut rects = vec![Rect::from_corners(
        toggle_min,
        toggle_min + Vec2::new(width, TOGGLE.y),
    )];
    let tray = count.saturating_sub(1);
    if tray == 0 {
        return rects;
    }
    let space = area.width() - 2. * TOP;
    let fit = (((space + GAP) / (MIN_WIDTH + GAP)) as usize).max(1);
    let rows = tray.div_ceil(fit);
    let per_row = tray.div_ceil(rows);
    let width = ((space - GAP * (per_row - 1) as f32) / per_row as f32).min(MAX_WIDTH);
    for index in 0..tray {
        let row = index / per_row;
        let in_row = (tray - row * per_row).min(per_row);
        let span = in_row as f32 * width + (in_row - 1) as f32 * GAP;
        let x = area.center().x - span / 2. + (index % per_row) as f32 * (width + GAP);
        let y = top + TOGGLE.y + GAP + row as f32 * (ROW + GAP);
        rects.push(Rect::new(x, y, x + width, y + ROW));
    }
    rects
}

/// Fingers on the tray hold and tap shortcuts. Runs after input and before
/// the controller resolution that merges them, with every finger tracked
/// so a button works while another thumb steers.
pub fn input(
    mut controls: ResMut<ViewControls>,
    mut actions: ResMut<TouchActions>,
    mut events: MessageReader<TouchInput>,
    window: Single<(Entity, &Window)>,
) {
    actions.0 = default();
    let (entity, window) = *window;
    if controls.buttons.is_empty() || !window.focused {
        controls.fingers.clear();
        events.clear();
        return;
    }
    for event in events.read().filter(|event| event.window == entity) {
        let hit = controls
            .buttons
            .iter()
            .position(|(_, rect)| rect.contains(event.position));
        match event.phase {
            TouchPhase::Started => {
                controls.fingers.insert(event.id, (event.position, hit));
                if let Some((
                    Entry {
                        kind: Kind::Hold(action),
                        ..
                    },
                    _,
                )) = hit.map(|index| controls.buttons[index])
                {
                    actions.0.pressed.insert(action.into());
                }
            }
            TouchPhase::Moved => {
                if let Some((position, _)) = controls.fingers.get_mut(&event.id) {
                    *position = event.position;
                }
            }
            TouchPhase::Ended | TouchPhase::Canceled => {
                let start = controls
                    .fingers
                    .remove(&event.id)
                    .and_then(|(_, start)| start);
                let Some(index) =
                    start.filter(|_| event.phase == TouchPhase::Ended && start == hit)
                else {
                    continue;
                };
                match controls.buttons[index].0.kind {
                    Kind::Toggle => controls.open = !controls.open,
                    Kind::Tap(action) => {
                        actions.0.pressed.insert(action.into());
                    }
                    Kind::Hold(_) => {}
                }
            }
        }
    }
    for index in 0..controls.buttons.len() {
        if let Kind::Hold(action) = controls.buttons[index].0.kind
            && controls.held(index)
        {
            actions.0.held.insert(action.into());
        }
    }
}

#[derive(Component)]
pub struct ViewButton(usize);

// Optional throughout: the tray must clear itself in menus and loading too.
type Session<'w> = (
    Option<NonSend<'w, reverserally_core::simulation::Simulation>>,
    Option<Res<'w, crate::race_ui::Flow>>,
    Option<Res<'w, reverserally_core::loading::Screen>>,
    Option<Res<'w, reverserally_core::render_shared::ViewState>>,
    Option<Res<'w, reverserally_core::free_camera::FreeCamera>>,
    Option<Res<'w, reverserally_core::camera::Rig>>,
    Option<Res<'w, reverserally_core::options_state::Editor>>,
    Option<Res<'w, reverserally_core::quit::Prompt>>,
);

/// What the tray offers now, or None while it has nothing to offer: menus,
/// dialogs, pause, results and an unfocused window.
fn context(session: &Session<'_>, focused: bool) -> Option<Context> {
    let (sim, flow, loading, view, free, rig, editor, quit) = session;
    let (sim, flow) = (sim.as_ref()?, flow.as_ref()?);
    let replay = sim.playback.is_some();
    let race = sim.playback.is_none()
        && !sim.rewinding()
        && !sim.rewind_resume_pending()
        && !sim.failed
        && matches!(
            flow.phase,
            crate::race_ui::Phase::Countdown | crate::race_ui::Phase::Racing
        );
    let shown = sim.is_android()
        && sim.script.is_none()
        && focused
        && loading.is_none()
        && (replay || race)
        && flow.save_dialog.is_none()
        && flow.confirmation.is_none()
        && editor.as_ref().is_none_or(|editor| !editor.open)
        && quit.as_ref().is_none_or(|quit| !quit.blocking());
    shown.then(|| Context {
        replay,
        drone: replay && free.as_ref().is_some_and(|free| free.enabled()),
        mode: rig
            .as_ref()
            .map_or(CameraMode::Track, |rig| rig.settings.mode),
        dynamic: rig.as_ref().is_some_and(|rig| rig.settings.dynamic),
        dynamic_pan: rig.as_ref().is_some_and(|rig| rig.settings.dynamic_pan),
        hud: view.as_ref().is_none_or(|view| !view.hud_hidden),
        names: view.as_ref().is_none_or(|view| !view.car_names_hidden),
        replay_controls: view
            .as_ref()
            .is_none_or(|view| !view.replay_controls_hidden),
    })
}

const SURFACE: Color = Color::srgba(0.05, 0.09, 0.13, 0.82);
const HELD: Color = Color::srgba(0.2, 0.3, 0.4, 0.92);

/// Draws the toggle and tray where `input` hit-tests them. An open tray
/// takes the replay transport's place, which a small phone has no room for
/// beside it; closing the tray brings the transport back.
pub fn paint(
    mut commands: Commands,
    window: Single<&Window>,
    session: Session<'_>,
    presentation: (Res<UiScale>, Option<ResMut<crate::replay_ui::Controls>>),
    mut controls: ResMut<ViewControls>,
    mut buttons: Query<(Entity, &ViewButton, &mut BackgroundColor)>,
) {
    let (scale, transport) = presentation;
    let context = context(&session, window.focused);
    let covered = controls.open && context.as_ref().is_some_and(|context| context.replay);
    if let Some(mut transport) = transport
        && transport.covered != covered
    {
        transport.covered = covered;
    }
    let entries = context
        .map(|context| entries(&context, controls.open))
        .unwrap_or_default();
    let area = crate::android::touch::usable_rect(&window);
    let rects = layout(area, entries.len());
    let next: Vec<_> = entries.into_iter().zip(rects).collect();
    let scale = scale.0.max(0.01);
    if next != controls.buttons || buttons.iter().count() != next.len() {
        for (entity, ..) in &buttons {
            commands.entity(entity).despawn();
        }
        for (index, (entry, rect)) in next.iter().enumerate() {
            let accent = reverserally_core::touch_ui::ACCENT;
            commands
                .spawn((
                    ViewButton(index),
                    Node {
                        position_type: PositionType::Absolute,
                        left: px(rect.min.x / scale),
                        top: px(rect.min.y / scale),
                        width: px(rect.width() / scale),
                        height: px(rect.height() / scale),
                        align_items: AlignItems::Center,
                        justify_content: JustifyContent::Center,
                        border: UiRect::all(px(1. / scale)),
                        border_radius: BorderRadius::all(px(8. / scale)),
                        ..default()
                    },
                    BackgroundColor(SURFACE),
                    BorderColor::all(if entry.on {
                        accent
                    } else {
                        reverserally_core::touch_ui::BORDER
                    }),
                    // Transport buttons under an open tray stay untouched.
                    FocusPolicy::Block,
                    GlobalZIndex(110),
                ))
                .with_children(|button| {
                    button.spawn((
                        Text::new(entry.label),
                        TextFont {
                            font: reverserally_core::ui_font::LABEL.into(),
                            // Narrow buttons on narrow phones keep a margin.
                            font_size: FontSize::Px((rect.width() / 4.6).min(17.) / scale),
                            ..default()
                        },
                        TextColor(if entry.on {
                            accent
                        } else {
                            reverserally_core::touch_ui::TEXT
                        }),
                        TextLayout::no_wrap(),
                    ));
                });
        }
        controls.buttons = next;
        return;
    }
    for (_, button, mut background) in &mut buttons {
        let color = if controls.held(button.0) {
            HELD
        } else {
            SURFACE
        };
        background.set_if_neq(BackgroundColor(color));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn context() -> Context {
        Context {
            replay: false,
            drone: false,
            mode: CameraMode::Follow,
            dynamic: true,
            dynamic_pan: false,
            hud: true,
            names: false,
            replay_controls: true,
        }
    }

    #[test]
    fn the_largest_trays_fit_two_rows_clear_of_the_driving_controls_on_phones() {
        for size in [
            Vec2::new(640., 360.),
            Vec2::new(780., 360.),
            Vec2::new(873., 393.),
            Vec2::new(1280., 720.),
        ] {
            let area = Rect::from_corners(Vec2::ZERO, size);
            let drive = crate::android::touch::layout(area);
            let pause = Rect::new(size.x - 76., 20., size.x - 20., 76.);
            let fixed: Vec<_> = drive
                .hit_arrows()
                .into_iter()
                .chain([
                    drive.recovery,
                    pause,
                    crate::android::touch::skip_rect(area),
                ])
                .collect();
            for context in [
                context(),
                Context {
                    replay: true,
                    mode: CameraMode::Track,
                    ..context()
                },
                Context {
                    replay: true,
                    drone: true,
                    ..context()
                },
            ] {
                let entries = entries(&context, true);
                let rects = layout(area, entries.len());
                assert_eq!(rects.len(), entries.len());
                let bottom = rects.iter().map(|rect| rect.max.y).fold(0., f32::max);
                assert!(
                    bottom <= TOP + TOGGLE.y + GAP + 2. * ROW + GAP,
                    "{size}: two rows"
                );
                for (index, rect) in rects.iter().enumerate() {
                    assert!(area.contains(rect.min) && area.contains(rect.max));
                    assert!(rect.width() >= MIN_WIDTH && rect.height() >= 48.);
                    for control in &fixed {
                        assert!(
                            rect.intersect(*control).is_empty(),
                            "{size}: {} covers {control:?}",
                            entries[index].label
                        );
                    }
                    for other in &rects[index + 1..] {
                        assert!(
                            rect.intersect(*other).is_empty(),
                            "{size}: {index} overlaps"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn the_tray_offers_each_mode_its_own_controls() {
        let labels = |context: &Context| {
            entries(context, true)
                .iter()
                .map(|entry| entry.label)
                .collect::<Vec<_>>()
        };
        assert_eq!(entries(&context(), false).len(), 1, "closed: the toggle");
        let follow = labels(&context());
        for label in ["Turn left", "Auto zoom", "Cards", "Prev car", "HUD"] {
            assert!(follow.contains(&label), "{label}");
        }
        let track = labels(&Context {
            mode: CameraMode::Track,
            ..context()
        });
        assert!(!track.contains(&"Turn left") && !track.contains(&"Auto pan"));
        let replay = labels(&Context {
            replay: true,
            ..context()
        });
        assert!(replay.contains(&"Drone") && replay.contains(&"Controls"));
        assert!(!replay.contains(&"Cards"), "card peeks belong to the race");
        let drone = labels(&Context {
            replay: true,
            drone: true,
            ..context()
        });
        for label in ["Forward", "Up", "Turn right", "Faster", "Drone"] {
            assert!(drone.contains(&label), "{label}");
        }
        assert!(!drone.contains(&"Camera"));
        let on: Vec<_> = entries(&context(), true)
            .into_iter()
            .filter(|entry| entry.on)
            .map(|entry| entry.label)
            .collect();
        assert_eq!(on, ["View", "Auto zoom", "HUD"]);
    }
}
