//! Shared sampling and live paint deltas for prepared 4× terrain.
use bevy::prelude::{Vec2, Vec4};

pub const SCALE: usize = 4;

pub fn sample(values: &[Vec4], side: usize, x: usize, y: usize) -> Vec4 {
    let p = (Vec2::new(x as f32, y as f32) + 0.5) / SCALE as f32 - 0.5;
    let f = p - p.floor();
    let ix = p.x.floor() as isize;
    let iy = p.y.floor() as isize;
    let at = |x: isize, y: isize| {
        values
            [y.clamp(0, side as isize - 1) as usize * side + x.clamp(0, side as isize - 1) as usize]
    };
    at(ix, iy)
        .lerp(at(ix + 1, iy), f.x)
        .lerp(at(ix, iy + 1).lerp(at(ix + 1, iy + 1), f.x), f.y)
}

pub fn ground(values: &[Vec4], side: usize) -> Vec<Vec4> {
    let target = side * SCALE;
    (0..target * target)
        .map(|i| sample(values, side, i % target, i / target))
        .collect()
}

/// A byte-exact zero with room for both negative and positive paint changes.
pub fn delta(current: Vec4, authored: Vec4) -> Vec4 {
    Vec4::splat(128. / 255.) + (current - authored) * (127. / 255.)
}
