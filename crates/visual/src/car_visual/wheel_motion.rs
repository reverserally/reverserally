//! Cosmetic rolling angles from the existing 100 Hz observations. No wheel
//! torque/slip simulation, wall-clock integration, or persisted state.
use super::Wheel;
use crate::session::observation::State;
use bevy::math::DVec3;

#[derive(Clone, Default)]
pub struct WheelMotion {
    wheels: Vec<Wheel>,
    tick: Option<u64>,
    angles: [f64; 4],
    steps: [f64; 4],
}

impl WheelMotion {
    pub fn new(wheels: Vec<Wheel>) -> Self {
        Self {
            wheels,
            ..Default::default()
        }
    }

    pub fn clear(&mut self) {
        self.tick = None;
        self.angles = [0.; 4];
        self.steps = [0.; 4];
    }

    pub fn observe(&mut self, tick: u64, state: &State) {
        if self.tick == Some(tick) {
            return;
        }
        let ticks = self.tick.map_or(tick, |last| last.abs_diff(tick));
        // Normal driving/replay supplies every tick. Snapshot clients may have
        // sparse observations; bridge short intervals with the observed speed.
        let continuous = (1..=50).contains(&ticks) && (self.tick.is_some() || tick == 1);
        let direction = if self.tick.is_some_and(|last| tick < last) {
            -1.
        } else {
            1.
        };
        self.tick = Some(tick);
        self.steps = [0.; 4];
        if !continuous {
            self.angles = [0.; 4];
            return;
        }
        let v = &state.values;
        let vec = |i| DVec3::new(v[i], v[i + 1], v[i + 2]);
        let (velocity, angular, right, up, forward) = (vec(3), vec(6), vec(9), vec(12), vec(15));
        for (i, wheel) in self.wheels.iter().take(4).enumerate() {
            if wheel.radius <= 0. {
                continue;
            }
            let [x, y, z] = wheel.position.map(f64::from);
            let offset = right * x + up * y + forward * z;
            let speed = (velocity + angular.cross(offset)).dot(forward);
            let step = direction * speed * ticks as f64 * 0.01 / f64::from(wheel.radius);
            if !step.is_finite() {
                continue;
            }
            self.steps[i] = step;
            self.angles[i] = (self.angles[i] + step).rem_euclid(std::f64::consts::TAU);
        }
    }

    pub fn angle(&self, wheel: usize, alpha: f32) -> f32 {
        ((self.angles[wheel] - self.steps[wheel] * (1. - f64::from(alpha.clamp(0., 1.))))
            .rem_euclid(std::f64::consts::TAU)) as f32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn state(speed: f64, yaw: f64) -> State {
        let mut values = [0.; 25];
        values[5] = speed;
        values[7] = yaw;
        values[9] = 1.;
        values[13] = 1.;
        values[17] = 1.;
        State { values }
    }

    fn motion() -> WheelMotion {
        WheelMotion::new(vec![
            Wheel {
                position: [1., 0., 1.],
                radius: 0.5,
            },
            Wheel {
                position: [-1., 0., 1.],
                radius: 0.25,
            },
            Wheel {
                position: [1., 0., -1.],
                radius: 0.,
            },
        ])
    }

    fn near(a: f32, b: f32) {
        assert!((a - b).abs() < 1e-6, "{a} != {b}");
    }

    #[test]
    fn pause_reverse_transport_gaps_and_reset_do_not_use_wall_time() {
        let mut m = motion();
        for tick in 0..=10 {
            m.observe(tick, &state(10., 0.));
        }
        let held = m.angle(0, 1.);
        m.observe(10, &state(100., 0.));
        near(m.angle(0, 1.), held);
        m.observe(9, &state(10., 0.));
        near(m.angle(0, 1.), held - 0.2);
        m.observe(8, &state(0., 0.));
        near(m.angle(0, 0.), m.angle(0, 1.));
        m.observe(1000, &state(100., 0.));
        near(m.angle(0, 1.), 0.);
        m.clear();
        near(m.angle(0, 1.), 0.);
        m.observe(500, &state(10., 0.));
        near(m.angle(0, 1.), 0.);
    }
}
