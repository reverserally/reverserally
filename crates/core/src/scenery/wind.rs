//! Travelling gusts, reconstructed from the displayed tick, including seeks.
use bevy::prelude::*;
use std::f32::consts::TAU;

// Batch whole crowns by phase instead of giving each tree its own mesh.
// The lattice repeats every 30 m. Integer wave directions keep it seamless.
const SIDE: f32 = 6.;

#[derive(Component, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub struct Leaves([u8; 2]);

impl Leaves {
    pub(super) fn at(center: Vec3) -> Self {
        // Rotate the grid away from track axes and stagger neighbouring crowns.
        let position = Vec2::new(center.x, -center.z);
        let grid = Vec2::new(0.8, 0.6).rotate(position) / 5.;
        let jitter = Vec2::new(
            position.dot(vec2(7.21, 3.17)),
            position.dot(vec2(2.51, 9.83)),
        );
        Self(
            (grid + jitter.fract_gl())
                .to_array()
                .map(|x| x.floor().rem_euclid(SIDE) as u8),
        )
    }

    fn offset(self, tick: u64, rain: f32) -> Vec3 {
        let phase = Vec2::from_array(self.0.map(f32::from)) * (TAU / SIDE);
        // Fade between overlapping five-second waves. Each has its own heading
        // and speed. Use local time so long races don't lose sub-tick precision.
        let cycle = tick / 500;
        let t = (tick % 500) as f32 / 500.;
        let wave = |id: u64, age: f32| {
            let seed = (id as u32).wrapping_mul(0x9e37_79b9);
            let axis = match seed >> 30 {
                0 => Vec2::X,
                1 => Vec2::Y,
                2 => vec2(1., 1.),
                _ => vec2(-1., 1.),
            };
            let axis = if seed & (1 << 29) == 0 { axis } else { -axis };
            let speed = 7. + (seed & 255) as f32 / 85.;
            let front = age * speed - phase.dot(axis);
            let ripple = (age * 17. + phase.dot(vec2(2., -1.))).sin();
            axis.normalize() * front.sin() + axis.perp() * (0.18 * ripple)
        };
        let local = wave(cycle, t).lerp(wave(cycle + 1, t - 1.), t * t * (3. - 2. * t));
        let wind = vec2(0.8, -0.6).rotate(local) * (0.06 + rain * 0.04);
        Vec3::new(wind.x, 0., wind.y)
    }
}

pub fn sway(
    graphics: Option<Res<crate::graphics::Settings>>,
    sim: Option<NonSend<crate::simulation::Simulation>>,
    mut leaves: Query<(&Leaves, &mut Transform)>,
) {
    let wind = sim
        .as_ref()
        .filter(|_| graphics.as_ref().is_some_and(|g| g.looks.wind));
    for (batch, mut transform) in &mut leaves {
        let offset = wind.map_or(Vec3::ZERO, |s| {
            batch.offset(s.current.source_tick, s.current.weather.rain)
        });
        // Placement is baked into the mesh. Switching wind off restores it exactly.
        if transform.translation != offset {
            transform.translation = offset;
        }
    }
}
