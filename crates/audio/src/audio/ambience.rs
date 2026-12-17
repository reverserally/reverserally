//! The trackside mix: how loud each bed is in each ear, how the crowds take
//! what they see and how the air rushes as things go past. Presentation
//! state only; it never reaches the world.
use super::{
    soundscape::{Bed, Soundscape, proximity},
    spatial::{Emitter, Listener},
};
use bevy::math::Vec3;

/// A car this far from a crowd stirs it half as much as one in front of it.
const SIGHT: f32 = 40.;
/// A car at this speed or faster stirs a crowd fully. Parked cars do not.
const EXCITING: f32 = 25.;
/// How quickly one passing car fills a crowd's excitement.
const STIR: f32 = 1.7;
/// Seconds for a crowd to rise to a passing car, and to settle after it.
const RISE: f32 = 0.35;
const SETTLE: f32 = 2.5;
/// The cars passing leave this much of a crowd's voice for the big moments.
const PASSING: f32 = 0.9;
/// Seconds for the roar at the start or the finish to swell, and to die away.
const SWELL: f32 = 0.2;
const ROAR: f32 = 4.;
/// The start lights bring every crowd up as far as a car passing does,
/// within about this many seconds.
const LIGHTS: f32 = 0.8;
const LIGHTS_RISE: f32 = 0.6;
/// An excited crowd talks this much less.
const HUSH: f32 = 0.7;
/// A crowd this far from a crash still gasps, half as loud.
const SHOCK: f32 = 50.;
const SHOCK_LIMIT: f32 = 90.;
/// Someone in a stand sounds an air horn now and then: in this share of
/// slots this many seconds long, never in a session's first.
const HORN_SLOT: f64 = 6.;
const HORN_SHARE: f32 = 0.3;
/// Only a crowd at least this large brings a horn, and it sounds only where
/// a microphone hears that crowd at least this well.
const HORN_CROWD: f32 = 0.5;
const HORN_HEARD: f32 = 0.05;
/// How loud a horn is and how fast it plays, lowest to highest.
const HORN_LEVELS: [f32; 2] = [0.3, 0.6];
const HORN_PITCHES: [f32; 2] = [0.88, 1.18];
/// Rain thins the talk in the stands by this much at its heaviest.
const SHELTER: f32 = 0.3;
/// Nothing rushes below the first speed, in metres per second. At the second
/// it rushes fully, and faster still a little more.
const RUSH_SPEEDS: [f32; 2] = [4., 36.];
const RUSH_LIMIT: f32 = 1.3;
/// A car this far from a microphone riding on another car, and from the
/// drone's, is a quarter of the rush of one brushing past.
const CAR_NEAR: f32 = 3.;
const DRONE_NEAR: f32 = 6.;
/// Seconds for the ear to get used to a steady rush, which is then silent.
const ACCUSTOM: f32 = 0.45;
/// The rush plays between these speeds, lowest standing still.
const RUSH_PITCH: [f32; 2] = [0.7, 1.1];
/// Wildlife and water fill the quiet. A microphone moving slower than the
/// first speed, in metres per second, hears them fully; at the second or
/// faster it hears this much of them.
const HURRY: [f32; 2] = [6., 22.];
const HURRIED: f32 = 0.15;
/// Seconds for them to give way as the pace rises, and to come back.
const GIVE_WAY: f32 = 0.6;
const COME_BACK: f32 = 3.;
/// A car this far from the drone's microphone hurries it half as much as one
/// beside it.
const PASSING_BY: f32 = 30.;

/// What the mix follows besides the sources themselves.
pub struct Moment<'a> {
    pub listener: &'a Listener,
    /// The cars on the track.
    pub cars: &'a [Emitter],
    /// How high the flying microphone is above the ground, in metres.
    pub drone_height: f32,
    /// Session seconds since the previous moment; zero while it stands still.
    pub seconds: f32,
    /// Seconds spent waiting for the start since the previous moment, when
    /// no session time passes. Only the swell under the lights goes by them.
    pub waiting: f32,
    /// Whether the field is still held before its start. The stands are
    /// silent then, but for what the lights bring up.
    pub held: bool,
    pub rain: f32,
    /// From 0 in daylight to 1 in the dark.
    pub night: f32,
    /// Whether start lights are lit.
    pub lights: bool,
}

/// Left and right amplitudes of every bed and of the rush, and its speed.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Mixed {
    pub beds: [[f32; 2]; Bed::ALL.len()],
    pub rush: [f32; 2],
    pub rush_speed: f32,
    /// An air horn sounding now: its place, level and playback speed.
    pub horn: Option<(Vec3, f32, f32)>,
}

pub struct Ambience {
    scape: Soundscape,
    /// How much each crowd is on its feet for the cars passing it, 0 to 1.
    stirred: Vec<f32>,
    /// Every crowd's answer to the start and the finish, dying away, and
    /// how much of it has swelled so far.
    roar: f32,
    roaring: f32,
    /// How far the lit start lights have brought the crowds up.
    expecting: f32,
    /// The rush the ear has got used to.
    accustomed: f32,
    /// How quiet it is around the microphones, from 0 at racing pace to 1.
    /// Unknown until first heard.
    calm: Option<f32>,
    /// Seconds heard so far, the last slot whose horn was settled, and what
    /// makes one session's horns differ from the next.
    clock: f64,
    horned: u64,
    seed: u64,
}

/// SplitMix64: one well-mixed number per slot.
fn scramble(value: u64) -> u64 {
    let mut z = value.wrapping_add(0x9e37_79b9_7f4a_7c15);
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

/// A share from 0 to 1; nonsense is none.
fn unit(value: f32) -> f32 {
    if value.is_finite() {
        value.clamp(0., 1.)
    } else {
        0.
    }
}

fn smooth(value: f32) -> f32 {
    let value = value.clamp(0., 1.);
    value * value * (3. - 2. * value)
}

/// How much of a change `seconds` at a time constant of `time` covers.
fn covered(seconds: f32, time: f32) -> f32 {
    if seconds > 0. {
        1. - (-seconds / time).exp()
    } else {
        0.
    }
}

/// Summed sound energy as an amplitude that approaches one.
fn level(energy: f32) -> f32 {
    if energy > 0. {
        (energy / (1. + energy)).sqrt()
    } else {
        0.
    }
}

/// How much something passing at `speed` rushes.
fn rushing(speed: f32) -> f32 {
    let [still, full] = RUSH_SPEEDS;
    ((speed - still) / (full - still))
        .clamp(0., RUSH_LIMIT)
        .powi(2)
}

impl Ambience {
    /// `seed` gives the session its own horns. They are the listener's
    /// alone: no recording holds them.
    pub fn new(scape: Soundscape, seed: u64) -> Self {
        Self {
            stirred: vec![0.; scape.sources(Bed::Murmur).len()],
            scape,
            roar: 0.,
            roaring: 0.,
            expecting: 0.,
            accustomed: 0.,
            calm: None,
            clock: 0.,
            horned: 0,
            seed,
        }
    }

    /// Whether the track has anything that sounds like `bed`.
    pub fn has(&self, bed: Bed) -> bool {
        !self.scape.sources(bed).is_empty()
    }

    /// Forget what happened, as after a seek or a restart.
    pub fn reset(&mut self) {
        self.stirred.fill(0.);
        self.roar = 0.;
        self.roaring = 0.;
        self.expecting = 0.;
        self.accustomed = 0.;
        self.calm = None;
        self.clock = 0.;
        self.horned = 0;
    }

    /// The start or the finish: every crowd is on its feet.
    pub fn roar(&mut self) {
        self.roar = 1.;
    }

    /// The crowd a listener hears best, where the cheer at a start comes from.
    pub fn loudest(&self, listener: &Listener) -> Option<Vec3> {
        let heard = |crowd: &super::soundscape::Source| {
            let gain = listener.hear_place(crowd.position, Bed::Cheer.reach()).gain;
            crowd.weight.min(1.) * gain * gain
        };
        self.scape
            .sources(Bed::Murmur)
            .iter()
            .filter(|crowd| heard(crowd) > 0.)
            .max_by(|a, b| heard(a).total_cmp(&heard(b)))
            .map(|crowd| crowd.position)
    }

    /// A crash at `position`. The crowd that saw it best gasps: its place
    /// and how loud, from 0 to 1.
    pub fn gasp(&mut self, position: Vec3) -> Option<(Vec3, f32)> {
        let crowds = self.scape.sources(Bed::Murmur);
        let seen = |crowd: usize| {
            let distance = crowds[crowd].position.distance(position);
            if distance < SHOCK_LIMIT {
                crowds[crowd].weight.min(1.) / (1. + (distance / SHOCK).powi(2))
            } else {
                0.
            }
        };
        let crowd = (0..crowds.len()).max_by(|&a, &b| seen(a).total_cmp(&seen(b)))?;
        let loud = seen(crowd).sqrt();
        if loud.is_nan() || loud <= 0. {
            return None;
        }
        self.stirred[crowd] = self.stirred[crowd].max(PASSING * loud);
        Some((crowds[crowd].position, loud))
    }

    pub fn hear(&mut self, moment: &Moment) -> Mixed {
        let Moment {
            listener,
            cars,
            seconds,
            ..
        } = *moment;
        let rain = unit(moment.rain);
        let night = unit(moment.night);
        let day = 1. - night;
        let mut mixed = Mixed::default();

        // Crowds rise to the cars in front of them and settle slowly.
        let crowds = self.scape.sources(Bed::Murmur);
        self.roar *= 1. - covered(seconds, ROAR);
        self.roaring = if self.roar > self.roaring {
            self.roaring + (self.roar - self.roaring) * covered(seconds, SWELL)
        } else {
            self.roar
        };
        // Lit start lights bring the crowds up while the field still waits,
        // so they go by the wait as well as by session time.
        let lit = if moment.lights { LIGHTS } else { 0. };
        let time = if lit > self.expecting {
            LIGHTS_RISE
        } else {
            SETTLE
        };
        self.expecting += (lit - self.expecting) * covered(seconds + moment.waiting, time);
        let everyone = self.roaring.max(self.expecting);
        // A held field hears no talk but what comes up with the lights.
        let talking = if moment.held {
            unit(self.expecting / LIGHTS)
        } else {
            1.
        };
        let mut energy = [[0.; 2]; 2];
        for (crowd, stirred) in crowds.iter().zip(&mut self.stirred) {
            let passing: f32 = cars
                .iter()
                .map(|car| {
                    let near = 1. / (1. + (car.position.distance(crowd.position) / SIGHT).powi(2));
                    let speed = (car.velocity.length() / EXCITING).min(1.);
                    if near.is_finite() && speed.is_finite() {
                        near * speed
                    } else {
                        0.
                    }
                })
                .sum();
            let target = 1. - (-STIR * passing).exp();
            let time = if target > *stirred { RISE } else { SETTLE };
            *stirred += (target - *stirred) * covered(seconds, time);
            let excited = (PASSING * *stirred).max(everyone);
            for (bed, share) in [
                (Bed::Murmur, talking * (1. - HUSH * excited).powi(2)),
                (Bed::Cheer, excited * excited.sqrt()),
            ] {
                let heard = listener.hear_place(crowd.position, bed.reach()).channels();
                for (ear, gain) in energy[bed as usize].iter_mut().zip(heard) {
                    *ear += crowd.weight * share * gain * gain;
                }
            }
        }
        mixed.beds[Bed::Murmur as usize] = energy[0].map(|ear| level(ear) * (1. - SHELTER * rain));
        mixed.beds[Bed::Cheer as usize] = energy[1].map(level);

        // Now and then someone in a stand within earshot sounds a horn, once
        // the session is under way.
        if !moment.held {
            self.clock += f64::from(seconds);
        }
        let slot = (self.clock / HORN_SLOT) as u64;
        if slot > self.horned {
            let roll = scramble(self.seed ^ slot);
            let chance = |shift: u32| ((roll >> shift) & 0xffff) as f32 / 65536.;
            // Anywhere in the first four fifths of its slot.
            if self.clock >= (slot as f64 + 0.8 * f64::from(chance(0))) * HORN_SLOT {
                self.horned = slot;
                let stands: Vec<_> = crowds
                    .iter()
                    .filter(|crowd| {
                        crowd.weight >= HORN_CROWD
                            && listener.hear_place(crowd.position, Bed::Cheer.reach()).gain
                                >= HORN_HEARD
                    })
                    .collect();
                if chance(16) < HORN_SHARE && !stands.is_empty() {
                    let stand = stands[(chance(32) * stands.len() as f32) as usize % stands.len()];
                    let between = |[low, high]: [f32; 2], share: f32| low + (high - low) * share;
                    mixed.horn = Some((
                        stand.position,
                        between(HORN_LEVELS, chance(48)),
                        between(HORN_PITCHES, chance(8)),
                    ));
                }
            }
        }

        // Wildlife and water give way to a microphone at racing pace: one on
        // a car by that car's speed, the drone's by the cars passing it.
        let pace = |speed: f32| smooth((speed - HURRY[0]) / (HURRY[1] - HURRY[0]));
        let mut hurry = 0.;
        let mut shares = 0.;
        for (ear, share, flying) in listener.ears() {
            let hurried = if flying {
                cars.iter()
                    .map(|car| {
                        let far = car.position.distance(ear.position) / PASSING_BY;
                        pace(car.velocity.length()) / (1. + far * far)
                    })
                    .fold(0., f32::max)
            } else {
                pace(ear.velocity.length())
            };
            if hurried.is_finite() && share.is_finite() {
                hurry += share * hurried;
                shares += share;
            }
        }
        let quiet = if shares > 0. { 1. - hurry / shares } else { 1. };
        let calm = self.calm.map_or(quiet, |calm| {
            let time = if quiet < calm { GIVE_WAY } else { COME_BACK };
            calm + (quiet - calm) * covered(seconds, time)
        });
        self.calm = Some(calm);
        let filling = HURRIED + (1. - HURRIED) * calm;

        // Birds and cicadas keep to dry daylight, crickets to dry nights.
        for (bed, weather) in [
            (Bed::Birds, day * day * (1. - smooth(rain / 0.4))),
            (Bed::Leaves, 1. - 0.5 * rain),
            (Bed::Crickets, night * (1. - smooth(rain / 0.5))),
            (Bed::Cicadas, day * day * (1. - smooth(rain / 0.25))),
            (Bed::Water, 1.),
        ] {
            if weather <= 0. {
                continue;
            }
            let mut energy = [0.; 2];
            for source in self.scape.sources(bed) {
                let heard = listener.hear_place(source.position, bed.reach()).channels();
                for (ear, gain) in energy.iter_mut().zip(heard) {
                    *ear += source.weight * gain * gain;
                }
            }
            mixed.beds[bed as usize] = energy.map(|ear| level(ear) * weather * filling);
        }

        // Air rushes as a microphone passes something close, and as a car
        // passes a microphone.
        let (right, width) = listener.stereo();
        let mut rush = [0.; 2];
        let mut pace = 0.;
        for (ear, share, flying) in listener.ears() {
            let height = if flying { moment.drone_height } else { 0. };
            let speed = ear.velocity.length();
            let mut add = |heard: [f32; 2], speed: f32| {
                let rushing = share * rushing(speed);
                if rushing.is_finite() && heard.iter().all(|ear| ear.is_finite()) {
                    for (ear, heard) in rush.iter_mut().zip(heard) {
                        *ear += rushing * heard;
                    }
                    pace += rushing * (heard[0] + heard[1]) * speed;
                }
            };
            add(
                self.scape.solids.around(ear.position, height, right, width),
                speed,
            );
            for car in cars {
                let offset = car.position - ear.position;
                let distance = offset.length();
                let near = proximity(distance, if flying { DRONE_NEAR } else { CAR_NEAR });
                let side = width * offset.dot(right) / distance.hypot(1.);
                add(
                    [near * (1. - side), near * (1. + side)],
                    (car.velocity - ear.velocity).length(),
                );
            }
        }
        let total = rush[0] + rush[1];
        if total > 0. {
            // Only what is new rushes: along one long wall the ear gets used
            // to it and hears nothing until the next thing comes.
            let fresh = ((total - self.accustomed) / total).clamp(0., 1.);
            // Both ears together set the level and each keeps its share of
            // it, so a wall on one side stays on that side however loud.
            let loud = level(0.5 * total) * fresh;
            mixed.rush = rush.map(|ear| loud * (2. * ear / total).sqrt());
            let [slow, fast] = RUSH_PITCH;
            mixed.rush_speed = slow + (fast - slow) * (pace / total / RUSH_SPEEDS[1]).min(1.);
        } else {
            mixed.rush_speed = RUSH_PITCH[0];
        }
        self.accustomed += (total - self.accustomed) * covered(seconds, ACCUSTOM);
        mixed
    }
}
