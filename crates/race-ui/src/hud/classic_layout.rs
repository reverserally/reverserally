//! Geometry and roster paint for the Classic strip.
use bevy::prelude::Window;
use reverserally_visual::car_raster::{Canvas, Icon};

pub(super) const WIDTH: usize = 1280;
pub(super) const HEIGHT: usize = 64;
pub(super) const INFO_WIDTH: usize = 320;
pub(super) const COMPACT_INFO_WIDTH: usize = 96;
pub(super) const TEAL: [u8; 3] = [0, 100, 140];
pub(super) const BLACK: [u8; 3] = [0, 24, 32];

/// Keep the reference proportions, including on small and wide windows.
pub fn height(window: &Window) -> f32 {
    (window.width() * HEIGHT as f32 / WIDTH as f32).min(window.height() * 0.15)
}

pub(super) fn info_width(count: usize) -> usize {
    if count <= 6 {
        INFO_WIDTH
    } else {
        COMPACT_INFO_WIDTH
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Slot {
    pub(super) left: f32,
    pub(super) right: f32,
    pub(super) top: f32,
    pub(super) x_scale: f32,
    pub(super) y_scale: f32,
}

impl Slot {
    fn new(left: f32, right: f32, top: f32, y_scale: f32) -> Self {
        Self {
            left,
            right,
            top,
            x_scale: ((right - left) / 160.).min(y_scale),
            y_scale,
        }
    }

    pub(super) fn x(self, offset: f32) -> f32 {
        self.right + offset * self.x_scale
    }
    pub(super) fn y(self, offset: f32) -> f32 {
        self.top + offset * self.y_scale
    }
}

/// Indexed by roster identity; presentation order never reassigns observations.
pub(super) fn slots(ai: &[bool]) -> Vec<Slot> {
    let count = ai.len();
    let info = info_width(count) as f32;
    if count <= 12 {
        let columns = count.clamp(6, 12);
        return (0..count)
            .map(|i| {
                Slot::new(
                    info + (i * (WIDTH - info as usize) / columns) as f32,
                    info + ((i + 1) * (WIDTH - info as usize) / columns) as f32,
                    0.,
                    1.,
                )
            })
            .collect();
    }

    let humans = ai.iter().filter(|&&ai| !ai).count();
    let ai_count = count - humans;
    let columns = ai_count.div_ceil(2);
    let available = WIDTH as f32 - info;
    // Reserve readable AI columns when unusually many humans need the same strip.
    let human_width = if humans == 0 {
        0.
    } else {
        160_f32.min((available - columns as f32 * 64.) / humans as f32)
    };
    let ai_left = info + humans as f32 * human_width;
    let ai_width = (WIDTH as f32 - ai_left) / columns.max(1) as f32;
    let mut human_index = 0;
    let mut ai_index = 0;
    ai.iter()
        .map(|&is_ai| {
            if !is_ai {
                let left = info + human_index as f32 * human_width;
                human_index += 1;
                Slot::new(left, left + human_width, 0., 1.)
            } else {
                let column = ai_index % columns;
                let top = (ai_index / columns * HEIGHT / 2) as f32;
                ai_index += 1;
                let left = ai_left + column as f32 * ai_width;
                Slot::new(left, left + ai_width, top, 0.5)
            }
        })
        .collect()
}

/// `flags` marks finishers whose status corner shows the chequered flag.
pub(super) fn paint(c: &mut Canvas, icons: &[Icon], slots: &[Slot], flags: &[bool]) {
    c.clear(TEAL);
    for (i, slot) in slots.iter().copied().enumerate() {
        let x = |offset: f32| slot.x(offset).round() as i32;
        let y = |offset: f32| slot.y(offset).round() as i32;
        let icon = &icons[i];
        c.blit_scaled(x(-130.), y(0.), &icon.canvas, slot.x_scale);
        let mut rect = |left, top, right, bottom, color| {
            c.rect(
                x(left),
                y(top),
                x(right) - x(left),
                y(bottom) - y(top),
                color,
            );
        };
        rect(-88., 4., -10., 60., icon.primary);
        rect(-85., 7., -13., 30., BLACK);
        rect(-85., 33., -13., 57., BLACK);
        rect(-62., 4., -37., 7., icon.secondary);
        rect(-62., 57., -37., 60., icon.secondary);
        if flags[i] {
            c.chequered_flag([
                (slot.left + 2. * slot.x_scale).round() as i32,
                y(47.),
                (18. * slot.x_scale).round() as i32,
                y(59.) - y(47.),
            ]);
        }
    }
}
