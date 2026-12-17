//! Stateless wake sampling shared by live cars and native AI forecasts.
use super::{math::*, records::Vehicle, world::World};
use serde::{Deserialize, Serialize};

#[cfg(test)]
mod tests;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Slipstream {
    #[default]
    Off,
    Low,
    Moderate,
    High,
}

fn smooth(value: f32) -> f32 {
    let t = value.clamp(0., 1.);
    t * t * (3. - 2. * t)
}

struct Level {
    /// Fraction of aerodynamic drag removed by a full wake.
    drag: f32,
    /// Fractional rise of the drive-speed limit in a full wake.
    lift: f32,
    /// Clear-body wake length in metres.
    reach: f32,
    /// Wake half-width as a multiple of the leading car's half-width.
    width: f32,
}

impl Slipstream {
    fn level(self) -> Option<Level> {
        let (drag, lift, reach, width) = match self {
            Self::Off => return None,
            Self::Low => (0.15, 0.03, 15., 1.5),
            Self::Moderate => (0.25, 0.05, 25., 2.5),
            Self::High => (0.35, 0.08, 40., 4.),
        };
        Some(Level {
            drag,
            lift,
            reach,
            width,
        })
    }
}

/// Fraction of aerodynamic drag removed. Wakes never stack or reduce downforce.
pub(super) fn reduction(v: &Vehicle, w: &World) -> f32 {
    w.slipstream
        .level()
        .map_or(0., |level| level.drag * wake(v, w, &level))
}

/// Drive-speed limit including the wake's lift. Solo cars run within roughly
/// 2-3% of this limit, so drag reduction alone barely moves their top speed.
pub(super) fn drive_limit(v: &Vehicle, w: &World) -> f32 {
    let limit = v.param(0xa8);
    match w.slipstream.level() {
        Some(level) => limit * (1. + level.lift * wake(v, w, &level)),
        None => limit,
    }
}

/// Strongest current wake on the contact car, from 0 to 1.
fn wake(v: &Vehicle, w: &World, level: &Level) -> f32 {
    let slot = w.contact_car;
    if w.hotlap || w.waiting(slot) || w.ghost(slot) || !racing(v) {
        return 0.;
    }
    let forward = v.basis(2);
    let speed = speed_factor(v);
    if speed == 0. {
        return 0.;
    }
    let position = v.state.vec(0x58);
    let mut best: f32 = 0.;
    for (i, leader) in w.cars.iter().enumerate() {
        if i == slot || w.waiting(i) || w.ghost(i) || !racing(leader) {
            continue;
        }
        let heading = leader.basis(2);
        if xyz(forward, heading) < 0.95 {
            continue;
        }
        let delta = sub(leader.state.vec(0x58), position);
        // Reject bridges, jumps and adjacent traffic rather than projecting
        // every car onto the same road plane.
        if delta[1].abs() > 1. {
            continue;
        }
        let along = delta[0] * heading[0] + delta[2] * heading[2];
        let lengths = leader.param(0x18) + v.param(0x18);
        let gap = along - lengths;
        if along <= 0. || gap >= level.reach {
            continue;
        }
        let lateral = (delta[0] * heading[2] - delta[2] * heading[0]).abs();
        let half_width = leader.param(0x10) * level.width;
        let wake = smooth(1. - gap.max(0.) / level.reach)
            * smooth(along / lengths)
            * smooth(1. - lateral / half_width);
        best = best.max(wake * speed_factor(leader));
    }
    speed * best
}

fn racing(v: &Vehicle) -> bool {
    v.state.raw[2] != 2 && v.state.raw[0xd8] == 0 && v.basis(1)[1] > 0.8
}

fn speed_factor(v: &Vehicle) -> f32 {
    // Fade in near half the car's drive limit, reaching full strength only
    // near top speed. Sideways and reverse motion cannot create a wake.
    let forward = xyz(v.state.vec(0x64), v.basis(2));
    smooth((forward / v.param(0xa8).max(1.) - 0.45) / 0.4)
}
