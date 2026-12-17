//! Meter geometry is rounded in physical pixels before UI layout, independently of its position.
use super::*;
use bevy::ecs::system::SystemParam;

#[derive(Clone, Copy)]
pub(super) enum Source {
    Classic(usize, usize),
    Pinned(usize, usize),
    Row(usize, usize),
}

impl Source {
    fn index(self) -> usize {
        match self {
            Self::Classic(_, i) | Self::Pinned(_, i) | Self::Row(_, i) => i,
        }
    }

    /// Modern widgets use softer colours over a faint track; Classic keeps the original look.
    fn modern(self) -> bool {
        !matches!(self, Self::Classic(..))
    }

    fn color(self, wet: bool) -> Color {
        let rgb = match (self.modern(), self.index()) {
            (false, 0) if wet => BLUE,
            (false, i) => [GREEN, RED, YELLOW][i],
            (true, 0) if wet => modern::WET,
            (true, i) => modern::METERS[i],
        };
        Color::srgb_u8(rgb[0], rgb[1], rgb[2])
    }
}

pub(super) struct Widget {
    pub source: Source,
    track: Entity,
    fill: Entity,
}

#[derive(Component)]
pub struct Widgets(pub(super) Vec<Widget>);

#[derive(Component)]
struct Part;

pub(super) fn spawn(
    commands: &mut Commands,
    root: Entity,
    sources: impl IntoIterator<Item = Source>,
) {
    let widgets = sources
        .into_iter()
        .map(|source| {
            let track = commands
                .spawn((
                    Part,
                    Node {
                        display: Display::None,
                        position_type: PositionType::Absolute,
                        ..default()
                    },
                    BackgroundColor(if source.modern() {
                        Color::srgba(1., 1., 1., 0.1)
                    } else {
                        Color::srgb_u8(BLACK[0], BLACK[1], BLACK[2])
                    }),
                    bevy::ui::FocusPolicy::Pass,
                    ChildOf(root),
                ))
                .id();
            let fill = commands
                .spawn((
                    Part,
                    Node::default(),
                    BackgroundColor(source.color(false)),
                    bevy::ui::FocusPolicy::Pass,
                    ChildOf(track),
                ))
                .id();
            Widget {
                source,
                track,
                fill,
            }
        })
        .collect();
    commands.entity(root).insert(Widgets(widgets));
}

#[derive(Clone, Copy)]
pub(super) struct Spec {
    bounds: [f32; 4],
    padding: [f32; 4],
    fraction: f32,
    horizontal: bool,
    row: Option<Row>,
}

#[derive(Clone, Copy)]
struct Row {
    index: usize,
    count: usize,
    gap: f32,
    span: Option<f32>,
}

impl Spec {
    pub fn vertical(bounds: [f32; 4], padding: [f32; 4], fraction: f32) -> Self {
        Self {
            bounds,
            padding,
            fraction,
            horizontal: false,
            row: None,
        }
    }

    pub fn horizontal(bounds: [f32; 4], fraction: f32) -> Self {
        Self {
            bounds,
            padding: [1.; 4],
            fraction,
            horizontal: true,
            row: None,
        }
    }

    pub fn padding(mut self, padding: [f32; 4]) -> Self {
        self.padding = padding;
        self
    }

    pub fn in_row(mut self, index: usize, count: usize, gap: f32, span: Option<f32>) -> Self {
        self.row = Some(Row {
            index,
            count,
            gap,
            span,
        });
        self
    }

    pub(super) fn pixels(self, scale: Vec2) -> (Rect, Rect) {
        let [x, y, width, height] = self.bounds;
        let mut origin = (Vec2::new(x, y) * scale).round();
        let mut size = (Vec2::new(width, height) * scale).round().max(Vec2::ONE);
        if let Some(row) = self.row {
            let count = row.count as f32;
            let index = row.index as f32;
            let gap = (row.gap * scale.x).round().max(1.);
            let nominal_span =
                (row.span.unwrap_or(width * count + row.gap * (count - 1.)) * scale.x).round();
            let (offset, span) = if row.span.is_some() {
                let available = (nominal_span - gap * (count - 1.)).max(count);
                let left = (available * index / count).floor();
                let right = (available * (index + 1.) / count).floor();
                size.x = right - left;
                (left + index * gap, available + gap * (count - 1.))
            } else {
                (index * (size.x + gap), count * size.x + (count - 1.) * gap)
            };
            // Preserve the group's right edge if minimum pixel sizes need extra space.
            origin.x += offset - (span - nominal_span).max(0.);
        }
        let padding = self.padding;
        let left = (padding[0] * scale.x)
            .round()
            .min((size.x - 1.) / 2.)
            .floor();
        let top = (padding[1] * scale.y)
            .round()
            .min((size.y - 1.) / 2.)
            .floor();
        let right = (padding[2] * scale.x)
            .round()
            .min((size.x - 1.) / 2.)
            .floor();
        let bottom = (padding[3] * scale.y)
            .round()
            .min((size.y - 1.) / 2.)
            .floor();
        let mut fill_size = size - Vec2::new(left + right, top + bottom);
        let fraction = self.fraction.clamp(0., 1.);
        let mut fill_origin = Vec2::new(left, top);
        if self.horizontal {
            fill_size.x = (fill_size.x * fraction).round();
        } else {
            let height = (fill_size.y * fraction).round();
            fill_origin.y += fill_size.y - height;
            fill_size.y = height;
        }
        (
            Rect::from_corners(origin, origin + size),
            Rect::from_corners(fill_origin, fill_origin + fill_size),
        )
    }
}

#[derive(SystemParam)]
pub struct Ui<'w, 's> {
    nodes: Query<'w, 's, &'static mut Node, MeterFilter>,
    colors: Query<'w, 's, &'static mut BackgroundColor, (With<Part>, Without<modern::Decoration>)>,
}

type MeterFilter = (
    With<Part>,
    Without<modern::Decoration>,
    Without<LabelBox>,
    Without<forecast::Panel>,
    Without<Bar>,
    Without<modern::Leaderboard>,
    Without<modern::CaptionBox>,
);

impl Ui<'_, '_> {
    pub(super) fn compound(&mut self, widget: &Widget, wet: bool) {
        if widget.source.index() == 0 {
            let color = widget.source.color(wet);
            let mut fill = self.colors.get_mut(widget.fill).expect("tyre meter");
            if fill.0 != color {
                fill.0 = color;
            }
        }
    }
    pub(super) fn draw(&mut self, widget: &Widget, spec: Option<Spec>, scale: Vec2, density: f32) {
        let Some(spec) = spec else {
            let mut node = self.nodes.get_mut(widget.track).expect("meter track");
            if node.display != Display::None {
                node.display = Display::None;
            }
            return;
        };
        // Square bars in both styles, like the menus' flat controls.
        let (track, fill) = spec.pixels(scale * density);
        for (entity, rect) in [(widget.track, track), (widget.fill, fill)] {
            let next = Node {
                display: if rect.width() > 0. && rect.height() > 0. {
                    Display::Flex
                } else {
                    Display::None
                },
                position_type: PositionType::Absolute,
                left: px(rect.min.x / density),
                top: px(rect.min.y / density),
                width: px(rect.width() / density),
                height: px(rect.height() / density),
                ..default()
            };
            let mut node = self.nodes.get_mut(entity).expect("meter rectangle");
            if *node != next {
                *node = next;
            }
        }
    }
}
