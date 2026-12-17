//! Render-frame observations only; never used by the native simulation.
use bevy::{
    asset::RenderAssetUsages,
    image::ImageSampler,
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};
use reverserally_engine::settings::FpsDisplay;
use std::collections::VecDeque;

const SAMPLES: usize = 120;
const WIDTH: usize = SAMPLES * 2;
const HEIGHT: usize = 64;
const ON_TARGET: [u8; 4] = [83, 218, 174, 255];
const BELOW_TARGET: [u8; 4] = [255, 110, 92, 255];

#[derive(Default)]
pub struct History {
    samples: VecDeque<(u32, f64)>,
    frame_times: VecDeque<f64>,
    seconds: f64,
    frames: u32,
    revision: u64,
}

struct Statistics {
    average: f64,
    p1: f64,
    p99: f64,
    min: f64,
    max: f64,
    seconds: f64,
}

impl History {
    pub fn sample(&mut self, seconds: f64) {
        if !seconds.is_finite() || seconds <= 0. {
            return;
        }
        self.seconds += seconds;
        self.frames += 1;
        self.frame_times.push_back(seconds);
        if self.seconds >= 0.1 {
            if self.samples.len() == SAMPLES {
                let (frames, _) = self.samples.pop_front().unwrap();
                self.frame_times.drain(..frames as usize);
            }
            self.samples.push_back((self.frames, self.seconds));
            self.seconds = 0.;
            self.frames = 0;
            self.revision += 1;
        }
    }

    fn statistics(&self) -> Option<Statistics> {
        // Use exactly the completed buckets shown by the graph. Keep raw frame
        // times so a short stutter is not hidden by a bucket's average FPS.
        let frames = self.frame_times.len() - self.frames as usize;
        if frames == 0 {
            return None;
        }
        let seconds = self.samples.iter().map(|sample| sample.1).sum::<f64>();
        let mut rates: Vec<_> = self
            .frame_times
            .iter()
            .take(frames)
            .map(|s| s.recip())
            .collect();
        rates.sort_unstable_by(f64::total_cmp);
        // Nearest-rank percentiles of per-frame FPS (P1 is the low end).
        let percentile = |percent: usize| rates[(frames * percent).div_ceil(100) - 1];
        Some(Statistics {
            average: frames as f64 / seconds,
            p1: percentile(1),
            p99: percentile(99),
            min: rates[0],
            max: rates[frames - 1],
            seconds,
        })
    }

    pub fn fps(&self) -> Option<f64> {
        let (frames, seconds) = self
            .samples
            .iter()
            .rev()
            .take(5)
            .fold((0, 0.), |(frames, seconds), sample| {
                (frames + sample.0, seconds + sample.1)
            });
        (seconds > 0.).then(|| f64::from(frames) / seconds)
    }

    fn ceiling(&self) -> f64 {
        let max = self.samples.iter().fold(60_f64, |max, &(frames, seconds)| {
            max.max(f64::from(frames) / seconds)
        });
        (max / 60.).ceil() * 60.
    }

    fn paint(&self, data: &mut [u8], target: u32) {
        let ceiling = self.ceiling();
        for pixel in data.as_chunks_mut::<4>().0 {
            pixel.copy_from_slice(&[8, 20, 28, 255]);
        }
        for y in [0, HEIGHT / 2, HEIGHT - 1] {
            for x in 0..WIDTH {
                let index = (y * WIDTH + x) * 4;
                data[index..index + 4].copy_from_slice(&[40, 65, 76, 255]);
            }
        }
        for (i, &(frames, seconds)) in self.samples.iter().enumerate() {
            let fps = f64::from(frames) / seconds;
            // Match the displayed integer FPS so tiny cap-timing differences
            // do not mark a sample displayed as 144 as below a 144 FPS target.
            let color = if fps.round() < f64::from(target) {
                BELOW_TARGET
            } else {
                ON_TARGET
            };
            let height = ((fps / ceiling) * (HEIGHT - 1) as f64)
                .round()
                .clamp(1., (HEIGHT - 1) as f64) as usize;
            // Newest samples stay on the right while the history fills.
            let x = (SAMPLES - self.samples.len() + i) * 2;
            for y in HEIGHT - height..HEIGHT {
                let index = (y * WIDTH + x) * 4;
                data[index..index + 4].copy_from_slice(&color);
            }
        }
    }
}

#[derive(Component)]
pub struct Overlay {
    mode: FpsDisplay,
    revision: u64,
}
#[derive(Component)]
pub struct Counter;
#[derive(Component)]
pub struct Graph;
#[derive(Component)]
pub struct Stats;
type StatsFilter = (With<Stats>, Without<Counter>, Without<Graph>);
type OverlayContent<'a> = (&'a mut Overlay, &'a mut Visibility, &'a mut Node);
type OverlayFilter = (Without<Graph>, Without<Stats>);

pub fn spawn(commands: &mut Commands, images: &mut Assets<Image>) {
    let mut image = Image::new_fill(
        Extent3d {
            width: WIDTH as u32,
            height: HEIGHT as u32,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        &[8, 20, 28, 255],
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
    );
    image.sampler = ImageSampler::nearest();
    let image = images.add(image);
    commands
        .spawn((
            Overlay {
                mode: FpsDisplay::Off,
                revision: u64::MAX,
            },
            Node {
                position_type: PositionType::Absolute,
                right: px(16),
                top: px(16),
                padding: UiRect::all(px(8)),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::FlexEnd,
                row_gap: px(6),
                ..default()
            },
            Visibility::Hidden,
            GlobalZIndex(100),
            BackgroundColor(crate::ui_theme::GLASS),
        ))
        .with_children(|ui| {
            ui.spawn((
                Counter,
                Text::new("—"),
                TextFont {
                    font_size: FontSize::Px(crate::ui_theme::FONT_LARGE),
                    ..default()
                },
                TextColor(Color::srgb_u8(238, 246, 249)),
                crate::ui_theme::SHADOW,
            ));
            ui.spawn((
                Graph,
                ImageNode::new(image),
                Node {
                    width: px(WIDTH as f32),
                    height: px(HEIGHT as f32),
                    ..default()
                },
            ));
            ui.spawn((
                Stats,
                Text::new("Collecting frames…"),
                TextFont {
                    font_size: FontSize::Px(crate::ui_theme::FONT_SMALL),
                    ..default()
                },
                TextColor(Color::srgb_u8(195, 215, 224)),
                crate::ui_theme::SHADOW,
                Node {
                    width: px(WIDTH as f32),
                    ..default()
                },
            ));
        });
}

#[derive(bevy::ecs::system::SystemParam)]
pub struct Panel<'w, 's> {
    overlay: Single<'w, 's, OverlayContent<'static>, OverlayFilter>,
    counter: Single<'w, 's, &'static mut Text, With<Counter>>,
    stats: Single<'w, 's, (&'static mut Text, &'static mut Node), StatsFilter>,
    graph: Single<'w, 's, (&'static ImageNode, &'static mut Node), With<Graph>>,
    images: ResMut<'w, Assets<Image>>,
}
impl Panel<'_, '_> {
    pub fn draw(&mut self, history: &History, mode: FpsDisplay, target: u32, left: bool) {
        let Self {
            overlay,
            counter,
            stats,
            graph,
            images,
        } = self;
        let (state, visibility, node) = &mut **overlay;
        let want_left = if left { px(16) } else { Val::Auto };
        let want_right = if left { Val::Auto } else { px(16) };
        if node.left != want_left || node.right != want_right {
            node.left = want_left;
            node.right = want_right;
        }
        let want_vis = if mode == FpsDisplay::Off {
            Visibility::Hidden
        } else {
            Visibility::Inherited
        };
        if **visibility != want_vis {
            **visibility = want_vis;
        }
        if mode == FpsDisplay::Off || (state.mode == mode && state.revision == history.revision) {
            return;
        }
        state.mode = mode;
        state.revision = history.revision;
        let number = history
            .fps()
            .map_or_else(|| "0".into(), |fps| format!("{fps:.0}"));
        counter.0 = if mode == FpsDisplay::Graph {
            format!("{number} FPS  |  0-{:.0}", history.ceiling())
        } else {
            number
        };
        graph.1.display = if mode == FpsDisplay::Graph {
            Display::Flex
        } else {
            Display::None
        };
        stats.1.display = graph.1.display;
        if mode == FpsDisplay::Graph {
            stats.0.0 = history.statistics().map_or_else(
                || "Collecting frames…".into(),
                |s| {
                    format!(
                        "AVG {:.0}  |  P1 {:.0}  |  P99 {:.0}\nMIN {:.0}  |  MAX {:.0}  |  {:.1}s",
                        s.average, s.p1, s.p99, s.min, s.max, s.seconds
                    )
                },
            );
        }
        if mode == FpsDisplay::Graph
            && let Some(mut image) = images.get_mut(&graph.0.image)
            && let Some(data) = &mut image.data
        {
            history.paint(data, target);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn measures_render_frames_and_retains_stalls_with_bounded_history() {
        for fps in [30, 60, 144, 360] {
            let mut history = History::default();
            for _ in 0..fps * 20 {
                history.sample(1. / f64::from(fps));
            }
            assert!((history.fps().unwrap() - f64::from(fps)).abs() < 1e-9);
            assert_eq!(history.samples.len(), SAMPLES);
            history.sample(1.);
            assert!(history.fps().unwrap() < f64::from(fps) / 2.);
            let before = history.revision;
            for invalid in [0., -1., f64::NAN, f64::INFINITY] {
                history.sample(invalid);
            }
            assert_eq!(history.revision, before);
            let mut data = vec![0; WIDTH * HEIGHT * 4];
            history.paint(&mut data, fps);
            assert!(data.as_chunks::<4>().0.contains(&ON_TARGET));
            assert!(data.as_chunks::<4>().0.contains(&BELOW_TARGET));
        }
    }
}
