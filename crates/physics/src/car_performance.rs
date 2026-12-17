//! Instant car-parameter estimates calibrated against offline native benchmarks.
use crate::assets::car::Car;
use serde::{Deserialize, Serialize};
/// Standing-start distance of the sprint measure, in metres.
pub const SPRINT_METRES: f64 = 100.;
/// Lateral acceleration follows from the benchmark circle's radius.
pub const CORNER_RADIUS: f64 = 20.;
/// Fixed bar ranges in metres per second for top speed, sprint average speed
/// and both cornering speeds. Stock cars sit in the lower half, leaving room
/// for faster mods.
pub const BAR_RANGES: [[f64; 2]; 4] = [[20., 100.], [15., 55.], [8., 32.], [8., 32.]];

/// Speeds in metres per second, mass in kilograms.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Measurements {
    /// Average speed over the standing-start sprint; zero when the distance
    /// is not covered within 60 seconds.
    pub acceleration: f64,
    pub top_speed: f64,
    pub tarmac_cornering: f64,
    pub offroad_cornering: f64,
    pub mass: f64,
}

/// One displayed statistic: a real-unit value and an optional 0..1 bar level.
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub name: &'static str,
    pub short_name: &'static str,
    pub value: String,
    pub level: Option<f32>,
}

impl Measurements {
    pub fn values(self) -> [f64; 5] {
        [
            self.top_speed,
            self.acceleration,
            self.tarmac_cornering,
            self.offroad_cornering,
            self.mass,
        ]
    }

    /// Seconds over the standing-start sprint, when it is covered at all.
    pub fn sprint_seconds(self) -> Option<f64> {
        (self.acceleration > 0.).then(|| SPRINT_METRES / self.acceleration)
    }

    /// Display rows on fixed scales. Values stay unclamped; only bars saturate.
    pub fn rows(self) -> Option<[Row; 5]> {
        let values = self.values();
        if values.iter().any(|x| !x.is_finite() || *x < 0.) || self.mass <= 0. {
            return None;
        }
        let level = |i: usize| {
            let [low, high] = BAR_RANGES[i];
            Some(((values[i] - low) / (high - low)).clamp(0., 1.) as f32)
        };
        let lateral = |speed: f64| format!("{:.1} g", speed * speed / (CORNER_RADIUS * 9.80665));
        Some([
            Row {
                name: "Top speed",
                short_name: "Top speed",
                value: format!("{:.0} km/h", self.top_speed * 3.6),
                level: level(0),
            },
            Row {
                name: "100 m sprint",
                short_name: "100 m sprint",
                value: self
                    .sprint_seconds()
                    .map_or_else(|| "--".into(), |seconds| format!("{seconds:.2} s")),
                level: level(1),
            },
            Row {
                name: "Tarmac cornering",
                short_name: "Tarmac",
                value: lateral(self.tarmac_cornering),
                level: level(2),
            },
            Row {
                name: "Offroad cornering",
                short_name: "Offroad",
                value: lateral(self.offroad_cornering),
                level: level(3),
            },
            Row {
                name: "Weight",
                short_name: "Weight",
                value: format!("{:.0} kg", self.mass),
                level: None,
            },
        ])
    }
}

/// Static inputs to the fitted formulas. Surface averages match the offline course.
#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
pub struct Parameters {
    pub power: f64,
    pub mass: f64,
    pub air_resistance: f64,
    pub downforce: f64,
    pub top_speed: f64,
    pub sliding: f64,
    pub balance: f64,
    pub tarmac_grip: f64,
    pub tarmac_corner_grip: f64,
    pub tarmac_slowdown: f64,
    pub tarmac_corner_slowdown: f64,
    pub offroad_grip: f64,
    pub offroad_slowdown: f64,
}

pub const TOP_COEFFICIENTS: [f64; 3] = [800.0104373360159, 19.97012946413959, 0.38733366181268203];
/// Launch model: grip budget per unit tarmac grip, its gain per unit of
/// downforce/mass and speed, and rolling loss per unit slowdown, all per tick.
pub const SPRINT_COEFFICIENTS: [f64; 3] = [0.182, 0.04, 0.2];
pub const TARMAC_COEFFICIENTS: [f64; 10] = [
    3.062790764602214,
    0.013682564749238303,
    0.03382092680822493,
    -0.019659167657972966,
    0.2481032754108278,
    0.25968564218331963,
    -0.028784480265228164,
    -0.5435499317458593,
    0.12188978316418322,
    -0.09502931365208744,
];
pub const OFFROAD_COEFFICIENTS: [f64; 10] = [
    2.943898460507132,
    0.008392878891177407,
    -0.03633195223682267,
    0.02291476194517254,
    -0.3278094245642986,
    0.6811434715129643,
    -0.3323608616584955,
    -0.42547837130105753,
    0.014038970393975087,
    -0.06728943654183825,
];

impl Parameters {
    pub fn from_car(car: &Car) -> Self {
        Self::from_definition(&car.definition)
    }
    pub fn from_definition(definition: &crate::physics::records::Definition) -> Self {
        let get = |offset| f64::from(definition.get(offset));
        let average = |base, indices: &[usize]| {
            indices.iter().map(|i| get(base + i * 4)).sum::<f64>() / indices.len() as f64
        };
        Self {
            power: get(0xa4),
            mass: get(0xb0),
            air_resistance: get(0x9c),
            downforce: get(0xa0),
            top_speed: get(0xa8),
            sliding: get(0xac),
            balance: get(0xb4),
            tarmac_grip: get(0x30),
            tarmac_corner_grip: average(0x2c, &[1, 2]),
            tarmac_slowdown: get(0x68),
            tarmac_corner_slowdown: average(0x64, &[1, 2]),
            offroad_grip: average(0x2c, &[3, 5, 7]),
            offroad_slowdown: average(0x64, &[3, 5, 7]),
        }
    }

    /// No I/O, allocation, threads or world construction; the sprint is a
    /// bounded scalar recurrence, not a physics step.
    pub fn estimate(self) -> Option<Measurements> {
        let inputs = [
            self.power,
            self.mass,
            self.air_resistance,
            self.downforce,
            self.top_speed,
            self.sliding,
            self.balance,
            self.tarmac_grip,
            self.tarmac_corner_grip,
            self.tarmac_slowdown,
            self.tarmac_corner_slowdown,
            self.offroad_grip,
            self.offroad_slowdown,
        ];
        if self.mass <= 0. || inputs.iter().any(|v| !v.is_finite()) {
            return None;
        }
        let power = self.power.max(0.);
        let drag = self.air_resistance.max(0.) / self.mass;
        let down = self.downforce.max(0.) / self.mass;
        let [drive_coefficient, rolling_coefficient, drag_coefficient] = TOP_COEFFICIENTS;
        let rolling = rolling_coefficient * self.tarmac_slowdown.max(0.);
        let drive = drive_coefficient * power / self.mass;
        let cap = (self.top_speed.max(0.) - rolling / 10.).max(0.);
        let cap_limit = 2. * cap / (1. + (1. + drag_coefficient * drag * cap).sqrt());
        let power_limit = if drag <= 1e-12 {
            if rolling > 0. { drive / rolling } else { cap }
        } else {
            // Positive root of drag*v^3 + rolling*v = drive. The rational form
            // avoids subtracting nearly equal cube roots for low-powered cars.
            let half = drive / (2. * drag);
            let q = rolling / (3. * drag);
            let u = (half + (half * half + q * q * q).sqrt()).cbrt();
            if u > 0. {
                drive / (drag * (u * u + q + q * q / (u * u)))
            } else {
                0.
            }
        };
        let top_speed = if self.tarmac_grip > 0. && power > 0. {
            cap_limit.min(power_limit).max(0.)
        } else {
            0.
        };
        let acceleration = if top_speed > 0. { self.sprint() } else { 0. };
        let cornering = |grip: f64, slowdown: f64, coefficients: [f64; 10]| {
            if grip <= 0. || top_speed <= 0. {
                return 0.;
            }
            let features = [
                1.,
                (power / self.mass).max(0.001).ln(),
                (self.mass / 650.).ln(),
                self.air_resistance.max(0.).ln_1p(),
                down.ln_1p(),
                grip.max(0.01).ln(),
                slowdown.max(0.).ln_1p(),
                self.sliding.max(0.).ln_1p(),
                self.balance.max(0.01).ln(),
                (top_speed.max(0.01) / 50.).ln(),
            ];
            let fitted: f64 = features
                .iter()
                .zip(coefficients)
                .map(|(x, coefficient)| x * coefficient)
                .sum();
            fitted.clamp(-40., 40.).exp().min(top_speed)
        };
        let result = Measurements {
            acceleration,
            top_speed,
            tarmac_cornering: cornering(
                self.tarmac_corner_grip,
                self.tarmac_corner_slowdown,
                TARMAC_COEFFICIENTS,
            ),
            offroad_cornering: cornering(
                self.offroad_grip,
                self.offroad_slowdown,
                OFFROAD_COEFFICIENTS,
            ),
            mass: self.mass,
        };
        result.rows().map(|_| result)
    }

    /// Average speed over the standing-start sprint. Mirrors the native drive
    /// train in one dimension: a constant-power wheel that drags the car along
    /// within its grip budget, against air resistance and rolling loss.
    fn sprint(self) -> f64 {
        let [grip_budget, downforce_gain, rolling] = SPRINT_COEFFICIENTS;
        let gain = 147.1 * self.power.max(0.) / self.mass;
        let cap = self.top_speed.max(0.);
        let grip = grip_budget * self.tarmac_grip.max(0.);
        let down = downforce_gain * self.downforce.max(0.) / self.mass;
        let drag = self.air_resistance.max(0.) / (self.mass * 100.);
        let rolling = rolling * self.tarmac_slowdown.max(0.);
        let (mut speed, mut wheel, mut distance) = (0_f64, 0_f64, 0_f64);
        for tick in 1..=6000 {
            wheel = (wheel * wheel + gain).sqrt().min(cap);
            let push = ((wheel - speed) / 10.).min(grip * (1. + down * speed));
            wheel -= 9. * push;
            speed += push;
            speed -= drag * speed * speed.abs();
            speed -= rolling * speed / (speed + 3.);
            if !speed.is_finite() || speed <= 0. {
                speed = 0.;
            }
            let step = speed * 0.01;
            if distance + step >= SPRINT_METRES {
                let seconds = (f64::from(tick) - 1. + (SPRINT_METRES - distance) / step) * 0.01;
                return SPRINT_METRES / seconds;
            }
            distance += step;
        }
        0.
    }
}

pub fn estimate(car: &Car) -> Option<Measurements> {
    car.validate_handling().ok()?;
    Parameters::from_car(car).estimate()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn estimates_respond_to_power_drag_grip_and_mass_and_handle_stationary_cars() {
        let pack = crate::assets::car::decode_pack(include_bytes!(
            "../../../assets/cars/RR/ReverseRally.car"
        ))
        .unwrap();
        let baseline = Parameters::from_car(&pack[0]);
        let expected = baseline.estimate().unwrap();
        let mut changed = baseline;
        changed.power /= 4.;
        assert!(changed.estimate().unwrap().top_speed < expected.top_speed);
        assert!(changed.estimate().unwrap().acceleration < expected.acceleration);
        changed = baseline;
        changed.air_resistance *= 4.;
        assert!(changed.estimate().unwrap().top_speed < expected.top_speed);
        assert!(changed.estimate().unwrap().acceleration < expected.acceleration);
        changed = baseline;
        changed.tarmac_grip /= 2.;
        changed.tarmac_corner_grip /= 2.;
        changed.offroad_grip /= 2.;
        let slippery = changed.estimate().unwrap();
        assert!(slippery.acceleration < expected.acceleration);
        assert!(slippery.tarmac_cornering < expected.tarmac_cornering);
        assert!(slippery.offroad_cornering < expected.offroad_cornering);
        changed = baseline;
        changed.mass *= 2.;
        let heavy = changed.estimate().unwrap();
        assert!(heavy.acceleration < expected.acceleration);
        assert_eq!(heavy.mass, expected.mass * 2.);
        changed = baseline;
        changed.air_resistance = 0.;
        assert!(
            changed
                .estimate()
                .unwrap()
                .values()
                .iter()
                .all(|x| x.is_finite())
        );
        changed.power = 0.;
        let stationary = changed.estimate().unwrap();
        assert_eq!(stationary.values()[..4], [0.; 4]);
        assert_eq!(stationary.sprint_seconds(), None);
        assert_eq!(stationary.rows().unwrap()[1].value, "--");
        changed.mass = 0.;
        assert!(changed.estimate().is_none());
        changed.mass = f64::NAN;
        assert!(changed.estimate().is_none());
    }

    #[test]
    fn rows_show_real_units_and_only_bars_saturate() {
        let stock = Measurements {
            top_speed: 62.,
            acceleration: 100. / 2.62,
            tarmac_cornering: 24.2,
            offroad_cornering: 17.7,
            mass: 800.,
        };
        let rows = stock.rows().unwrap();
        assert_eq!(
            rows.each_ref().map(|row| (row.name, row.value.as_str())),
            [
                ("Top speed", "223 km/h"),
                ("100 m sprint", "2.62 s"),
                ("Tarmac cornering", "3.0 g"),
                ("Offroad cornering", "1.6 g"),
                ("Weight", "800 kg"),
            ]
        );
        assert!(
            rows[..4]
                .iter()
                .all(|row| row.level.is_some_and(|level| (0.2..0.7).contains(&level)))
        );
        assert_eq!(rows[4].level, None);
        // Faster than any bar range: the bar is full, the number keeps growing.
        let mut fast = stock;
        fast.top_speed = 150.;
        let mut faster = fast;
        faster.top_speed = 240.;
        let (fast, faster) = (fast.rows().unwrap(), faster.rows().unwrap());
        assert_eq!((fast[0].level, faster[0].level), (Some(1.), Some(1.)));
        assert_eq!(
            (fast[0].value.as_str(), faster[0].value.as_str()),
            ("540 km/h", "864 km/h")
        );
        let mut slow = stock;
        slow.top_speed = 5.;
        assert_eq!(slow.rows().unwrap()[0].level, Some(0.));
        for invalid in [f64::NAN, f64::INFINITY, -1.] {
            let mut broken = stock;
            broken.tarmac_cornering = invalid;
            assert_eq!(broken.rows(), None);
        }
        let mut massless = stock;
        massless.mass = 0.;
        assert_eq!(massless.rows(), None);
    }
}
