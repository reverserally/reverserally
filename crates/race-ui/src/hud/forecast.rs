//! Forecast presentation reads the captured schedule and the native source clock.
use super::*;
use bevy::ecs::system::SystemParam;
use reverserally_engine::weather::{Mode, Preset};

/// Modern footer height in leaderboard units.
pub(super) const HEIGHT: usize = 24;

pub(super) fn visible(sim: &Simulation, enabled: bool) -> bool {
    enabled && sim.weather.mode != Mode::Fixed
}

mod pictogram;
use pictogram::{icon, texture};

pub fn entries(sim: &Simulation) -> [Preset; 3] {
    let physics = &sim.log.launch.metadata;
    let seed = physics.weather_seed;
    let cycle = physics.weather_cycle_ticks.max(3000);
    let schedule = reverserally_engine::weather::Schedule {
        seed,
        cycle_ticks: cycle,
        race_cycles: physics.weather_race_cycles,
    };
    let tick = sim.current.source_tick;
    std::array::from_fn(|i| {
        if i == 0 {
            icon(sim.current.weather)
        } else {
            let target = (tick / cycle + i as u64) * cycle;
            icon(sim.weather.sample(target, 0., schedule))
        }
    })
}

#[derive(Component)]
pub struct Panel {
    pub root: Entity,
    icons: [Handle<Image>; 7],
}

#[derive(Component)]
pub struct Entry {
    pub root: Entity,
    index: usize,
}

pub(super) enum Layout {
    Classic {
        factor: f32,
    },
    Modern {
        width: f32,
        factor: f32,
        hairline: f32,
    },
}

pub(super) fn spawn(
    commands: &mut Commands,
    images: &mut Assets<Image>,
    root: Entity,
    classic: Option<usize>,
) {
    let modern = classic.is_none();
    let labelled = classic.is_none_or(|count| count <= 6);
    let icons = Preset::ALL.map(|preset| images.add(texture(preset)));
    let panel = commands
        .spawn((
            Panel { root, icons },
            Node {
                position_type: PositionType::Absolute,
                display: Display::None,
                bottom: px(0),
                left: px(0),
                ..default()
            },
            bevy::ui::FocusPolicy::Pass,
            ChildOf(root),
        ))
        .id();
    if modern {
        commands.entity(panel).insert((
            BackgroundColor(Color::srgba(0., 0., 0., 0.18)),
            BorderColor::all(reverserally_core::ui_theme::RULE),
        ));
    }
    for index in 0..3 {
        // Modern reads as a single footer line: label, then icon.
        let cell = commands
            .spawn((
                Node {
                    width: percent(100. / 3.),
                    height: percent(100),
                    flex_direction: if modern {
                        FlexDirection::RowReverse
                    } else {
                        FlexDirection::Column
                    },
                    align_items: AlignItems::Center,
                    justify_content: JustifyContent::Center,
                    ..default()
                },
                bevy::ui::FocusPolicy::Pass,
                ChildOf(panel),
            ))
            .id();
        commands.spawn((
            Entry { root, index },
            ImageNode::default(),
            Node {
                height: percent(if modern {
                    75.
                } else if labelled {
                    62.5
                } else {
                    100.
                }),
                max_width: percent(90),
                aspect_ratio: Some(1.),
                ..default()
            },
            bevy::ui::FocusPolicy::Pass,
            ChildOf(cell),
        ));
        if !labelled {
            continue;
        }
        let label = ["Now", "Next", "Later"][index];
        let mut text = commands.spawn((
            Entry { root, index },
            TextLayout::no_wrap(),
            bevy::ui::FocusPolicy::Pass,
            ChildOf(cell),
        ));
        if modern {
            let [r, g, b] = modern::FAINT;
            text.insert((
                Text::new(label.to_uppercase()),
                TextColor(Color::srgb_u8(r, g, b)),
                reverserally_core::ui_theme::SHADOW,
                Node {
                    margin: UiRect::right(percent(5)),
                    ..default()
                },
            ));
        } else {
            text.insert((Text::new(label), TextColor(Color::WHITE)));
        }
    }
}

type PanelFilter = (
    Without<Bar>,
    Without<modern::Decoration>,
    Without<modern::Leaderboard>,
    Without<modern::CaptionBox>,
);
type ForecastFont = (&'static Entry, &'static mut TextFont);

#[derive(SystemParam)]
pub struct Ui<'w, 's> {
    panels: Query<'w, 's, (&'static Panel, &'static mut Node), PanelFilter>,
    icons: Query<'w, 's, (&'static Entry, &'static mut ImageNode), Without<modern::Decoration>>,
    labels: Query<'w, 's, ForecastFont, (Without<Label>, Without<modern::Caption>)>,
}

impl Ui<'_, '_> {
    pub(super) fn draw(&mut self, root: Entity, sim: &Simulation, enabled: bool, layout: Layout) {
        for (panel, mut node) in &mut self.panels {
            if panel.root != root {
                continue;
            }
            let show = visible(sim, enabled);
            let display = if show { Display::Flex } else { Display::None };
            if node.display != display {
                node.display = display;
            }
            if !show {
                continue;
            }
            let factor = match layout {
                Layout::Classic { factor } => {
                    let compact = sim.current.count > 6;
                    let left = percent(if compact { 8. } else { 120. } * 100. / WIDTH as f32);
                    let top = percent(if compact { 32. } else { 4. } * 100. / super::HEIGHT as f32);
                    let bottom = Val::Auto;
                    let width = percent(if compact { 80. } else { 120. } * 100. / WIDTH as f32);
                    let height =
                        percent(if compact { 32. } else { 56. } * 100. / super::HEIGHT as f32);
                    if (node.left, node.top, node.bottom, node.width, node.height)
                        != (left, top, bottom, width, height)
                    {
                        node.left = left;
                        node.top = top;
                        node.bottom = bottom;
                        node.width = width;
                        node.height = height;
                    }
                    factor
                }
                Layout::Modern {
                    width,
                    factor,
                    hairline,
                } => {
                    let width = px(width * factor);
                    let height = px(HEIGHT as f32 * factor);
                    let border = UiRect::top(px(hairline));
                    if (node.width, node.height, node.border) != (width, height, border) {
                        node.width = width;
                        node.height = height;
                        node.border = border;
                    }
                    factor
                }
            };
            let values = entries(sim);
            for (entry, mut image) in &mut self.icons {
                if entry.root != root {
                    continue;
                }
                let preset = values[entry.index];
                let handle = &panel.icons[Preset::ALL.iter().position(|&p| p == preset).unwrap()];
                if image.image != *handle {
                    image.image = handle.clone();
                }
            }
            for (entry, mut font) in &mut self.labels {
                if entry.root != root {
                    continue;
                }
                let size = FontSize::Px(
                    if matches!(layout, Layout::Modern { .. }) {
                        reverserally_core::ui_theme::FONT_LABEL
                    } else {
                        10.
                    } * factor,
                );
                if font.font_size != size {
                    font.font_size = size;
                }
            }
        }
    }
}
