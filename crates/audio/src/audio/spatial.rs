//! Where a sound sits for the microphones on the viewed car and the replay
//! drone. Read-only presentation maths in renderer coordinates (physics Z
//! reflected).
use bevy::math::Vec3;

/// A car this share of the picture's half-diagonal from the microphone's car
/// is half as loud as that car.
const REACH: f32 = 0.25;
/// True distance quietens a sound as well, whatever the picture shows. At
/// this many metres it has lost a further half of its level, and well beyond
/// it the loss grows with the square of the distance.
const FAR: f32 = 150.;
/// Cars fade out between these multiples of the half-diagonal. Two cars in
/// opposite corners of the picture are two apart, so every car in a picture
/// of the whole track is heard.
const FADE: [f32; 2] = [2., 4.];
/// The half-diagonal counts between these, in metres.
const SEEN: [f32; 2] = [16., 2000.];
/// The replay drone's own microphone halves a car's level at this distance.
const DRONE_REACH: f32 = 30.;
/// Below the first height above the ground, in metres, only the drone's own
/// microphone is heard. Above the second only the one riding on the cars is.
const DRONE_HEIGHTS: [f32; 2] = [15., 100.];
/// A car this share of the reach straight to one side sits at 0.7 of the
/// stereo width. Closer cars move to the middle.
const CENTRE: f32 = 0.5;
/// Doppler shift takes the microphone to be this far from a passing car at
/// least, so the pitch glides instead of jumping.
const HEIGHT: f32 = 3.;
/// World units are metres.
const SPEED_OF_SOUND: f32 = 343.;
/// Driving alone changes a car's velocity by less than this in one tick.
const DRIVING_CHANGE: f32 = 0.5;

/// The player's choices for placed sound.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Taste {
    /// How far to one side a car can sit, from 0 to 1.
    pub width: f32,
    /// How many times further away every car sounds than it is. One is the
    /// drop-off as designed, and zero plays every car at full level.
    pub falloff: f32,
    /// How much of the Doppler shift is heard, from 0 to 1.
    pub doppler: f32,
}

/// Something that makes or hears sound.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Emitter {
    pub position: Vec3,
    pub velocity: Vec3,
}

/// How a microphone hears one emitter.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Heard {
    pub gain: f32,
    /// -1 is fully left, 1 fully right.
    pub pan: f32,
    /// Doppler playback-speed multiplier.
    pub pitch: f32,
}

impl Heard {
    /// The unplaced sound: full level, centred, unshifted.
    pub const DIRECT: Self = Self {
        gain: 1.,
        pan: 0.,
        pitch: 1.,
    };

    /// Left and right amplitudes. Constant power across the field, and exactly
    /// one each for a centred sound, so it matches the unplaced level.
    pub fn channels(self) -> [f32; 2] {
        let pan = self.pan.clamp(-1., 1.);
        [1. - pan, 1. + pan].map(|power| self.gain * power.sqrt())
    }

    /// One voice heard by two microphones, with `share` of it from `other`.
    /// Each ear's level crosses over, and the pitch follows whichever
    /// microphone gives the voice more of its level.
    fn blend(self, other: Self, share: f32) -> Self {
        if share.is_nan() || share <= 0. {
            return self;
        }
        if share >= 1. {
            return other;
        }
        let (ours, theirs) = (self.channels(), other.channels());
        let [left, right] = [0, 1].map(|ear| ours[ear] * (1. - share) + theirs[ear] * share);
        let power = left * left + right * right;
        let (ours, theirs) = (self.gain * (1. - share), other.gain * share);
        if power <= 0. || ours + theirs <= 0. {
            return Self {
                gain: 0.,
                pan: 0.,
                pitch: self.pitch + (other.pitch - self.pitch) * share,
            };
        }
        Self {
            gain: (0.5 * power).sqrt(),
            pan: (right * right - left * left) / power,
            pitch: (self.pitch * ours + other.pitch * theirs) / (ours + theirs),
        }
    }
}

/// How much of the world the camera shows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Lens {
    /// Parallel rays show this many metres from top to bottom at any distance.
    Parallel(f32),
    /// Rays from the eye show this many metres for each metre of distance.
    Spreading(f32),
}

/// The picture, as far as sound needs it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Picture {
    pub eye: Vec3,
    pub right: Vec3,
    /// Width over height.
    pub aspect: f32,
    pub lens: Lens,
}

impl Picture {
    /// The default chase view, for a session without a camera.
    pub const CHASE: Self = Self {
        eye: Vec3::ZERO,
        right: Vec3::X,
        aspect: 16. / 9.,
        lens: Lens::Parallel(48.),
    };

    /// Half the diagonal of what the picture shows around `point`. Distance
    /// from the eye stands in for depth, so the measure holds wherever the
    /// camera looks.
    fn seen(&self, point: Vec3) -> f32 {
        let height = match self.lens {
            Lens::Parallel(height) => height,
            Lens::Spreading(spread) => spread * self.eye.distance(point),
        };
        let seen = 0.5 * height * self.aspect.hypot(1.);
        // A tiny view or a nonsense lens hears the least.
        if seen >= SEEN[0] {
            seen.min(SEEN[1])
        } else {
            SEEN[0]
        }
    }
}

/// Where one microphone is and how far it hears. Orientation always follows
/// the camera, so the stereo field stays aligned with the picture when a car
/// turns.
pub struct Microphone {
    ears: Vec<Emitter>,
    right: Vec3,
    /// A source this far away is half as loud as one at the microphone.
    reach: f32,
    /// Sources fade from full at the first distance to silent at the second.
    fade: [f32; 2],
    taste: Taste,
}

impl Microphone {
    fn new(ears: Vec<Emitter>, right: Vec3, reach: f32, fade: [f32; 2], taste: Taste) -> Self {
        let right = Vec3::new(right.x, 0., right.z);
        let Taste {
            width,
            falloff,
            doppler,
        } = taste;
        Self {
            ears,
            right: right.try_normalize().unwrap_or(Vec3::X),
            reach,
            fade,
            taste: Taste {
                width: if width > 0. { width.min(1.) } else { 0. },
                falloff: if falloff > 0. { falloff } else { 0. },
                doppler: if doppler > 0. { doppler.min(1.) } else { 0. },
            },
        }
    }

    /// Rides on `cars` and hears about as far as the picture shows around
    /// them: every car in a view of the whole track, only the nearby ones in
    /// a close chase view.
    fn riding(cars: Vec<Emitter>, picture: &Picture, taste: Taste) -> Self {
        let centre = cars.iter().map(|car| car.position).sum::<Vec3>() / cars.len().max(1) as f32;
        let seen = picture.seen(centre);
        Self::new(
            cars,
            picture.right,
            REACH * seen,
            FADE.map(|edge| edge * seen),
            taste,
        )
    }

    /// Flies with the camera and hears every car by its true distance, so
    /// cars pass by a camera at the trackside.
    fn flying(picture: &Picture, velocity: Vec3, taste: Taste) -> Self {
        let ear = Emitter {
            position: picture.eye,
            velocity,
        };
        Self::new(
            vec![ear],
            picture.right,
            DRONE_REACH,
            [f32::INFINITY; 2],
            taste,
        )
    }

    fn nearest(&self, position: Vec3) -> Option<&Emitter> {
        self.ears.iter().min_by(|a, b| {
            a.position
                .distance_squared(position)
                .total_cmp(&b.position.distance_squared(position))
        })
    }

    /// A sound that stays in its place, such as the crowd in a stand. True
    /// distance alone sets its level, so a car passes it whatever the
    /// picture shows: half at `reach` metres, falling as sound does in the
    /// open and fading smoothly to silence at `limit`.
    fn hear_place(&self, position: Vec3, [reach, limit]: [f32; 2]) -> Heard {
        let silent = Heard {
            gain: 0.,
            ..Heard::DIRECT
        };
        let Some(nearest) = self.nearest(position) else {
            return silent;
        };
        let offset = position - nearest.position;
        let distance = offset.length();
        if !distance.is_finite() {
            return silent;
        }
        let far = distance * self.taste.falloff;
        let fade = (1. - (far / limit).powi(2)).max(0.).powi(2);
        // Amplitude falls with distance, scaled to be half at the reach,
        // which the limit is at least twice.
        let open = 1. - (reach / limit).powi(2);
        let steep = (4. * open.powi(4) - 1.).sqrt() / reach;
        Heard {
            gain: fade / (steep * far).hypot(1.),
            pan: self.taste.width * offset.dot(self.right) / distance.hypot(CENTRE * reach),
            pitch: 1.,
        }
    }

    /// Each sound belongs to its nearest ear, so every driver sharing a
    /// screen hears their own car at full level.
    fn hear(&self, source: Emitter) -> Heard {
        let Some(nearest) = self.nearest(source.position) else {
            return Heard::DIRECT;
        };
        let offset = source.position - nearest.position;
        let distance = offset.length();
        if !distance.is_finite() {
            return Heard::DIRECT;
        }
        // The player's drop-off stretches every distance a level depends on.
        // Stereo position and pitch keep to the true one.
        let heard = distance * self.taste.falloff;
        let [full, silent] = self.fade;
        let fade = if heard <= full {
            1.
        } else if heard >= silent {
            0.
        } else {
            let left = (silent - heard) / (silent - full);
            left * left * (3. - 2. * left)
        };
        let air = 1. / (1. + (heard / FAR).powi(2));
        let raised = distance.hypot(HEIGHT);
        // Speed along the line from the source to the raised microphone, as
        // far as the player wants it heard.
        let closing = |velocity: Vec3| {
            let speed = self.taste.doppler * velocity.dot(-offset) / raised;
            if speed.is_finite() {
                speed.clamp(-SPEED_OF_SOUND * 0.5, SPEED_OF_SOUND * 0.5)
            } else {
                0.
            }
        };
        Heard {
            gain: fade * air * self.reach / (self.reach + heard),
            pan: self.taste.width * offset.dot(self.right) / distance.hypot(CENTRE * self.reach),
            pitch: (SPEED_OF_SOUND - closing(nearest.velocity))
                / (SPEED_OF_SOUND - closing(source.velocity)),
        }
    }
}

/// Every microphone in use. The replay drone carries its own and shares the
/// sound with the ones riding on the cars by its height.
pub struct Listener {
    riding: Microphone,
    /// The drone's microphone and its share of what is heard.
    flying: Option<(Microphone, f32)>,
}

impl Listener {
    /// Microphones riding on `cars` alone.
    pub fn riding(cars: Vec<Emitter>, picture: &Picture, taste: Taste) -> Self {
        Self {
            riding: Microphone::riding(cars, picture, taste),
            flying: None,
        }
    }

    /// A camera flying at `velocity`, `height` metres above the ground. Low
    /// down, only its own microphone is heard. High up, the ones riding on
    /// `cars` take over and hear as far as the picture shows around them, as
    /// in a view of the whole track.
    pub fn flying(
        cars: Vec<Emitter>,
        picture: &Picture,
        velocity: Vec3,
        height: f32,
        taste: Taste,
    ) -> Self {
        let [low, high] = DRONE_HEIGHTS;
        let climbed = ((height - low) / (high - low)).clamp(0., 1.);
        Self {
            riding: Microphone::riding(cars, picture, taste),
            flying: Some((
                Microphone::flying(picture, velocity, taste),
                1. - climbed * climbed * (3. - 2. * climbed),
            )),
        }
    }

    pub fn hear(&self, source: Emitter) -> Heard {
        let riding = self.riding.hear(source);
        match &self.flying {
            Some((flying, share)) => riding.blend(flying.hear(source), *share),
            None => riding,
        }
    }

    /// A sound that stays in its place, heard by true distance: half as loud
    /// `range[0]` metres from the nearest microphone and silent at `range[1]`.
    pub fn hear_place(&self, position: Vec3, range: [f32; 2]) -> Heard {
        let riding = self.riding.hear_place(position, range);
        match &self.flying {
            Some((flying, share)) => riding.blend(flying.hear_place(position, range), *share),
            None => riding,
        }
    }

    /// Every microphone with its share of what is heard, and whether it
    /// flies with the camera.
    pub fn ears(&self) -> impl Iterator<Item = (Emitter, f32, bool)> + '_ {
        let flying = self.flying.as_ref().map_or(0., |(_, share)| *share);
        let riders = self
            .riding
            .ears
            .iter()
            .map(move |ear| (*ear, 1. - flying, false));
        let drone = self
            .flying
            .iter()
            .flat_map(|(drone, share)| drone.ears.iter().map(|ear| (*ear, *share, true)));
        riders.chain(drone).filter(|(_, share, _)| *share > 0.)
    }

    /// Screen right on the ground, and how far to one side a sound can sit.
    pub fn stereo(&self) -> (Vec3, f32) {
        (self.riding.right, self.riding.taste.width)
    }
}

/// Where the impacts since the previous update happened. The world reports one
/// summed impact strength, so place it at the cars whose velocity jumped by
/// more than `ticks` of driving explains.
pub fn impact_position(
    cars: impl Iterator<Item = (Vec3, Emitter)> + Clone,
    ticks: u64,
) -> Option<Vec3> {
    let change = |(before, car): (Vec3, Emitter)| (car.velocity - before).length();
    let (mut position, mut weight) = (Vec3::ZERO, 0.);
    for (before, car) in cars.clone() {
        let jump = (change((before, car)) - DRIVING_CHANGE * ticks as f32).max(0.);
        if jump.is_finite() {
            position += car.position * jump * jump;
            weight += jump * jump;
        }
    }
    if weight > 0. {
        return Some(position / weight);
    }
    cars.filter(|&car| change(car).is_finite())
        .max_by(|&a, &b| change(a).total_cmp(&change(b)))
        .map(|(_, car)| car.position)
}

#[cfg(test)]
mod tests {
    use super::*;

    const WIDTH: f32 = 0.6;
    /// The drop-off as designed, at a width that halves the far ear.
    const TASTE: Taste = Taste {
        width: WIDTH,
        falloff: 1.,
        doppler: 1.,
    };

    fn at(x: f32, z: f32) -> Emitter {
        Emitter {
            position: Vec3::new(x, 0., z),
            velocity: Vec3::ZERO,
        }
    }

    fn moving(x: f32, z: f32, velocity: Vec3) -> Emitter {
        Emitter {
            velocity,
            ..at(x, z)
        }
    }

    /// Halves a car's level at 8 m and fades it out between 64 m and 128 m.
    fn ranged(cars: &[Emitter], right: Vec3, width: f32) -> Microphone {
        let taste = Taste { width, ..TASTE };
        Microphone::new(cars.to_vec(), right, 8., [64., 128.], taste)
    }

    fn microphone(cars: &[Emitter]) -> Microphone {
        ranged(cars, Vec3::X, WIDTH)
    }

    /// The level before any fade: the reach, then true distance.
    fn level(reach: f32, distance: f32) -> f32 {
        reach / (reach + distance) / (1. + (distance / 150.).powi(2))
    }

    fn close(actual: f32, expected: f32) -> bool {
        (actual - expected).abs() <= 1e-6 * expected.abs().max(1.)
    }

    #[test]
    fn the_microphone_car_is_unplaced_and_distance_quietens_to_silence() {
        let mic = microphone(&[moving(50., 50., Vec3::new(30., 0., 10.))]);
        let own = mic.hear(moving(50., 50., Vec3::new(30., 0., 10.)));
        assert_eq!(own, Heard::DIRECT);
        assert_eq!(own.channels(), [1., 1.]);
        let mut previous = 1.;
        for distance in [1., 3., 8., 24., 64., 90., 127.] {
            let heard = mic.hear(at(50., 50. + distance));
            assert!(heard.gain < previous && heard.gain > 0.);
            assert_eq!(heard.pan, 0., "straight ahead on screen stays centred");
            previous = heard.gain;
        }
        // Near the microphone the reach sets the level. True distance takes
        // more and more of it further out, and the fade takes the rest.
        let near = mic.hear(at(50., 58.)).gain;
        assert!(near > 0.495 && close(near, level(8., 8.)), "{near}");
        let far = mic.hear(at(50., 114.)).gain;
        assert!(far < 0.85 * 8. / 72. && close(far, level(8., 64.)), "{far}");
        assert!(close(mic.hear(at(50., 146.)).gain, 0.5 * level(8., 96.)));
        for distance in [128., 500.] {
            assert_eq!(mic.hear(at(50., 50. + distance)).gain, 0.);
        }
        // No car, including one in the same place, is louder than the microphone's.
        assert!(mic.hear(at(50.5, 50.)).gain < 1.);
    }

    #[test]
    fn pan_follows_screen_right_within_the_stereo_width_at_constant_power() {
        let mic = microphone(&[at(0., 0.)]);
        let mut previous = 0.;
        for x in [1., 3., 10., 40., 60.] {
            let (right, left) = (mic.hear(at(x, 5.)), mic.hear(at(-x, 5.)));
            assert!(right.pan > previous && right.pan <= WIDTH);
            assert_eq!(left.pan, -right.pan);
            assert_eq!(left.gain, right.gain);
            let [l, r] = right.channels();
            assert!(r > l && l > 0.);
            assert_eq!(left.channels(), [r, l]);
            let power = l * l + r * r;
            assert!((power - 2. * right.gain * right.gain).abs() < 1e-6 * power.max(1e-6));
            previous = right.pan;
        }
        // A car alongside leans to its side. At this width the far ear keeps
        // half the near ear's level even for a car far out to one side.
        assert!((mic.hear(at(3., 0.)).pan - 0.36).abs() < 1e-6);
        let far = mic.hear(at(60., 0.));
        let [l, r] = far.channels();
        assert!(far.pan > 0.59 && l > 0.5 * r, "{far:?}");
        // The width setting scales the field, from one point to a far ear
        // left silent.
        let mono = ranged(&[at(0., 0.)], Vec3::X, 0.).hear(at(30., 0.));
        assert_eq!(mono.pan, 0.);
        assert_eq!(mono.channels()[0], mono.channels()[1]);
        assert!(ranged(&[at(0., 0.)], Vec3::X, 1.).hear(at(60., 0.)).pan > 0.99);
        for (width, pan) in [(f32::NAN, 0.), (-3., 0.), (7., 1.)] {
            let heard = ranged(&[at(0., 0.)], Vec3::X, width).hear(at(1e6, 0.));
            assert!((heard.pan - pan).abs() < 1e-6, "{width}: {heard:?}");
        }
        // A microphone that hears further keeps the same car nearer the middle.
        let overview = Microphone::new(vec![at(0., 0.)], Vec3::X, 80., [640., 1280.], TASTE);
        assert!(overview.hear(at(3., 0.)).pan < 0.05);
        // The field turns with the camera, not with the car.
        let turned = ranged(&[at(0., 0.)], Vec3::new(0., 0.4, 1.), WIDTH);
        assert!(turned.hear(at(0., 10.)).pan > 0.5);
        assert_eq!(turned.hear(at(10., 0.)).pan, 0.);
        let degenerate = ranged(&[at(0., 0.)], Vec3::Y, WIDTH);
        assert!(degenerate.hear(at(10., 0.)).pan > 0.5);
    }
}
