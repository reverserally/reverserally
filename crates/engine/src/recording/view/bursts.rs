//! Ordinary replays have wheel samples and damage, but no particle pool,
//! emission counters or RNG. Estimate births, never an entire cloud at each
//! wheel. A seek visits the same source ticks as forward play.
use super::{Frame, Vehicle};
use crate::session::particles::Particle;
use glam::Vec3;

// Keep the last 16 slots for impacts so dense wheel spray cannot displace
// sparks and bouncing fragments on the next tick.
const WHEEL_SLOTS: usize = 240;

#[derive(Clone)]
struct Body {
    velocity: Vec3,
    position: Vec3,
    right: Vec3,
    forward: Vec3,
    half_width: f32,
    half_length: f32,
    mass: f32,
    waiting: bool,
}

/// A replay records the field's cumulative impact, not individual collision
/// points. Retain one sample with the transient history, including on seeks.
#[derive(Clone, Default)]
pub struct ImpactFrame {
    total: f32,
    bodies: Vec<Body>,
}

impl ImpactFrame {
    pub fn new(frame: &Frame, sound: &super::SoundFrame) -> Self {
        let bodies = sound
            .cars
            .iter()
            .enumerate()
            .map(|(i, car)| Body {
                velocity: Vec3::from_array(car.state.vec(0x64)),
                position: Vec3::from_array(car.state.vec(0x58)),
                right: Vec3::from_array(car.basis(0)),
                forward: Vec3::from_array(car.basis(2)),
                half_width: car.param(0x10),
                half_length: car.param(0x18),
                mass: frame.consumables[i].runtime_mass as f32,
                waiting: frame.consumables[i].waiting,
            })
            .collect();
        Self {
            total: sound.impact,
            bodies,
        }
    }

    pub fn burst(&self, before: &Self, tick: u64) -> Option<Particle> {
        let delta = self.total - before.total;
        if delta <= 0. {
            return None;
        }
        // Same evidence as spatial impact audio. Use the strongest velocity
        // jump, so a car pair produces one burst rather than two.
        let (old, car, change) = before
            .bodies
            .iter()
            .zip(&self.bodies)
            .filter(|(a, b)| !a.waiting && !b.waiting)
            .map(|(a, b)| (a, b, a.velocity - b.velocity))
            .max_by(|a, b| a.2.length_squared().total_cmp(&b.2.length_squared()))?;
        // Invert vehicle::impact_with_damage's mass-weighted accumulator.
        let strength = 50. + delta / (10_000. * car.mass.max(1.));
        let remaining = 50 - (5000. / (strength + 50.)) as u8;
        if remaining <= 12 {
            return None;
        }
        // Project the incoming direction onto the pre-impact car outline.
        let x = change.dot(old.right);
        let z = change.dot(old.forward);
        let scale = (x.abs() / old.half_width.max(0.01)).max(z.abs() / old.half_length.max(0.01));
        let mut point = car.position;
        if scale > 0. {
            point += (old.right * x + old.forward * z) / scale;
        }
        point.is_finite().then(|| Particle {
            slot: WHEEL_SLOTS as u16 + (tick % 16) as u16,
            kind: 2,
            remaining,
            position: point.to_array().map(f64::from),
            velocity: car.velocity.to_array().map(f64::from),
        })
    }
}

pub(super) fn sample(mut key: u32) -> f32 {
    key = (key ^ (key >> 16)).wrapping_mul(0x7feb_352d);
    key = (key ^ (key >> 15)).wrapping_mul(0x846c_a68b);
    (key ^ (key >> 16)) as f32 / u32::MAX as f32
}

// wheel::update adds a slip-dependent gain to a decaying counter for
// each cell covered by the tyre. Estimate the number of cells to reach
// 151 from zero under constant contact. Weak slip never crosses it.
fn frequency(gain: f32, retention: f32) -> f32 {
    let threshold = 151. * (1. - retention);
    if gain <= threshold {
        return 0.;
    }
    retention.ln() / (-threshold / gain).ln_1p()
}

pub(super) fn observe(
    frame: &Frame,
    slot: usize,
    car: &Vehicle,
    surfaces: [u8; 4],
    cell: f32,
    items: &mut Vec<Particle>,
) {
    let tick = frame.source_tick;
    let condition = frame.consumables[slot];
    if tick == 0 || condition.waiting {
        return;
    }
    let velocity = Vec3::from_array(car.state.vec(0x64));
    let forward = Vec3::from_array(car.basis(2));
    let drive = car.state.get(0xa0);
    // Disjoint slots within a tick, even with 24 cars. Rotate the range
    // between ticks so subsequent bursts can outlive their source.
    let per_car = WHEEL_SLOTS / frame.count;
    let per_wheel = ((per_car - 1) / 4).min(6);
    let source = |index: usize| (slot * per_car + index) as u32;
    let key = |index| (tick as u32).wrapping_mul(257).wrapping_add(source(index));
    let base = ((tick as u32).wrapping_mul(0x9e37_79b9) >> 24) as u8;
    let mut emit = |index, kind, remaining, point: Vec3, motion: Vec3| {
        if remaining > 0 && point.is_finite() && motion.is_finite() {
            items.push(Particle {
                slot: (u16::from(base) + source(index) as u16) % WHEEL_SLOTS as u16,
                kind,
                remaining,
                position: point.to_array().map(f64::from),
                velocity: motion.to_array().map(f64::from),
            });
        }
    };

    // Mean interval from vehicle::feedback, including idling damaged cars.
    if condition.damage_raw >= 5000 {
        let rate = (50. + drive.abs() * 4.) / car.param(0xa8).max(1.);
        let chance = f32::from(condition.damage_raw) * rate / (4. * 655350.);
        // A low-discrepancy sequence (sqrt(2) - 1 per tick) spaces puffs
        // like the live countdown without needing its state after a seek.
        let phase = (tick as u32).wrapping_mul(0x6a09_e667) as f32 / u32::MAX as f32;
        if (phase + sample(slot as u32)).fract() < chance {
            let rear = Vec3::from_array(car.state.vec(0x58)) - forward * car.param(0x18);
            emit(0, 0, 100, rear, velocity);
        }
    }

    let speed = velocity.length();
    let footprint = std::f32::consts::PI * (0.2 / cell).powi(2);
    for (wheel, surface) in surfaces.into_iter().enumerate() {
        let load = frame.cars[slot].values[20 + wheel] as f32;
        if load <= 0.001 {
            continue;
        }
        let slip = car.state.get(0xbc + 4 * (wheel / 2)).max(0.);
        // Match the material bands and load response in wheel::update. A
        // bridge overrides the land below it. Water spray belongs exclusively
        // to the tyre history, even on a wet, sliding wheel.
        let flag = car.state.raw[0xe4 + wheel];
        let (kind, amount) = match (flag, surface) {
            (2, _) | (0..=1, 1..=7 | 28..=39) => (3, slip * load),
            (0..=1, 8..=11) => (4, slip * load),
            (0..=1, 12..=15) => (4, 3. * slip * load),
            (0..=1, 16..=27) => (5 + (surface - 16) / 4, (slip * 0.5 + speed * 0.25) * load),
            _ => continue,
        };
        let fraction = 1. - 1. / (1. + amount);
        let water = frame.wheel_water[slot].wetness[wheel];
        let rate = match kind {
            3 => {
                let damping = (drive.abs() + 40.) * 0.0001 * (speed + 10.);
                let retention = 1. / (1. + damping);
                frequency((fraction * 75.).floor() * retention, retention)
                    * crate::weather::dry_tyre_strength(water)
            }
            4 => frequency((fraction * 25.).floor() * 0.95, 0.95),
            _ => frequency((fraction * 30.).floor() * 0.95, 0.95),
        };
        if rate <= 0. {
            continue;
        }
        let expected = rate * if flag == 2 { 1. } else { footprint };
        let lifetime = fraction * if kind == 4 { 50. } else { 200. };
        for copy in 0..per_wheel {
            let index = 1 + wheel * per_wheel + copy;
            if copy as f32 + sample(key(index)) >= expected {
                break;
            }
            let motion = if kind == 3 {
                velocity
            } else {
                let lift = 10. * sample(key(index) ^ 0x9e37_79b9);
                velocity
                    + (velocity - forward * drive) * 0.5
                    + Vec3::from_array(car.basis(1)) * lift
            };
            emit(
                index,
                kind,
                lifetime as u8,
                Vec3::from_array(car.point(wheel)),
                motion,
            );
        }
    }
}
