use super::*;
use reverserally_engine::settings::FpsDisplay;

#[derive(Component)]
pub(super) struct Panel;

/// Layout units before the fitted factor. A row is one line of body text,
/// and the panel fits the longest one, "PCR 1:23.45*", with a little room.
const WIDTH: f32 = 124.;
const LINE: f32 = 16.;
const GAP: f32 = 4.;
const PADDING: f32 = 8.;

pub(super) fn row(enabled: bool, factor: f32) -> Node {
    Node {
        display: if enabled {
            Display::Flex
        } else {
            Display::None
        },
        height: px(LINE * factor),
        flex_shrink: 0.,
        ..default()
    }
}

/// Fit the references into a free vertical interval at either window edge.
fn place(size: Vec2, rows: usize, requested: f32, obstacles: &[Rect], bottom: f32) -> (Rect, f32) {
    let height = 2. * PADDING + LINE * rows as f32 + GAP * rows.saturating_sub(1) as f32;
    let mut best = (Rect::EMPTY, 0.);
    for right in [true, false] {
        let mut factor = requested.min((size.x - 24.) / WIDTH).max(0.01);
        for _ in 0..3 {
            let x = if right {
                size.x - 12. - WIDTH * factor
            } else {
                12.
            };
            let mut intervals = vec![(12_f32, size.y - 12. - bottom)];
            for obstacle in obstacles
                .iter()
                .filter(|r| r.max.x + 8. > x && r.min.x - 8. < x + WIDTH * factor)
            {
                intervals = intervals
                    .into_iter()
                    .flat_map(|(a, b)| {
                        [
                            (a, b.min(obstacle.min.y - 8.)),
                            (a.max(obstacle.max.y + 8.), b),
                        ]
                        .into_iter()
                        .filter(|(a, b)| b > a)
                    })
                    .collect();
            }
            let mut next = factor;
            for (a, b) in intervals {
                let fitted = factor.min((b - a) / height);
                if fitted > best.1 {
                    let x = if right {
                        size.x - 12. - WIDTH * fitted
                    } else {
                        12.
                    };
                    best = (
                        Rect::from_corners(
                            Vec2::new(x, a),
                            Vec2::new(x + WIDTH * fitted, a + height * fitted),
                        ),
                        fitted,
                    );
                }
                next = next.min((b - a) / height);
            }
            if best.1 >= requested {
                return best;
            }
            factor = next.max(0.01);
        }
    }
    if best.1 == 0. {
        (Rect::default(), 0.)
    } else {
        best
    }
}

pub(super) fn layout(
    window: &Window,
    ui_scale: f32,
    preferences: reverserally_race_ui::hud::modern::Preferences,
    fps: FpsDisplay,
    count: (usize, usize, usize),
    rows: usize,
    rewinding: bool,
) -> (Node, f32) {
    let reserved = if rewinding { 180. * ui_scale } else { 0. };
    let mut obstacles = Vec::new();
    if let Some(bounds) = preferences.bounds(window, ui_scale, count, reserved) {
        obstacles.push(bounds);
    }
    if fps != FpsDisplay::Off {
        // Reserve the full graph including its two lines of statistics. Number
        // mode needs only one line. Bounds include a little font-height slack.
        let size = Vec2::new(
            if fps == FpsDisplay::Graph { 272. } else { 100. },
            if fps == FpsDisplay::Graph { 160. } else { 44. },
        ) * ui_scale;
        let x = if preferences.occupies_top_right() {
            16. * ui_scale
        } else {
            window.width() - 16. * ui_scale - size.x
        };
        let min = Vec2::new(x, 16. * ui_scale);
        obstacles.push(Rect::from_corners(min, min + size));
    }
    let bottom = if preferences.is_modern() {
        reserved
    } else {
        reverserally_race_ui::hud::height(window) + reserved
    };
    let (rect, factor) = place(
        Vec2::new(window.width(), window.height()),
        rows,
        preferences.overlay_scale(),
        &obstacles,
        bottom,
    );
    let factor = factor / ui_scale.max(0.01);
    (
        Node {
            display: if factor == 0. {
                Display::None
            } else {
                Display::Flex
            },
            position_type: PositionType::Absolute,
            left: px(rect.min.x / ui_scale),
            top: px(rect.min.y / ui_scale),
            width: px(rect.width() / ui_scale),
            height: px(rect.height() / ui_scale),
            padding: UiRect::all(px(PADDING * factor)),
            row_gap: px(GAP * factor),
            flex_direction: FlexDirection::Column,
            ..default()
        },
        factor,
    )
}
