//! Handling multipliers a roster entry applies to its car, such as a career
//! add-on developing a team's car between rounds. A tuned car is a different
//! definition: its SHA-256 keys lap history, records and AI evidence apart
//! from the stock car's. Appearance data is untouched, so HD models still
//! attach.
use super::car::Car;
use super::launch::present;
use anyhow::{Result, ensure};
use serde::Deserialize;

/// Each multiplier's narrowest and widest value.
pub const RANGE: std::ops::RangeInclusive<f64> = 0.5..=2.0;

/// Multipliers on the car's own parameters; a field left out keeps it.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Tuning {
    #[serde(default, deserialize_with = "present")]
    pub air_resistance: Option<f64>,
    #[serde(default, deserialize_with = "present")]
    pub downforce: Option<f64>,
    #[serde(default, deserialize_with = "present")]
    pub power: Option<f64>,
    #[serde(default, deserialize_with = "present")]
    pub top_speed: Option<f64>,
    #[serde(default, deserialize_with = "present")]
    pub sliding: Option<f64>,
    #[serde(default, deserialize_with = "present")]
    pub mass: Option<f64>,
    #[serde(default, deserialize_with = "present")]
    pub balance: Option<f64>,
    #[serde(default, deserialize_with = "present")]
    pub grip: Option<Surfaces>,
    #[serde(default, deserialize_with = "present")]
    pub slowdown: Option<Surfaces>,
}

/// One multiplier per surface, in the record's order.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Surfaces {
    #[serde(default, deserialize_with = "present")]
    pub oil: Option<f64>,
    #[serde(default, deserialize_with = "present")]
    pub tarmac: Option<f64>,
    #[serde(default, deserialize_with = "present")]
    pub tarmac_2: Option<f64>,
    #[serde(default, deserialize_with = "present")]
    pub grass: Option<f64>,
    #[serde(default, deserialize_with = "present")]
    pub mud: Option<f64>,
    #[serde(default, deserialize_with = "present")]
    pub gravel: Option<f64>,
    #[serde(default, deserialize_with = "present")]
    pub gravel_2: Option<f64>,
    #[serde(default, deserialize_with = "present")]
    pub sand: Option<f64>,
    #[serde(default, deserialize_with = "present")]
    pub sand_2: Option<f64>,
    #[serde(default, deserialize_with = "present")]
    pub snow: Option<f64>,
    #[serde(default, deserialize_with = "present")]
    pub ice: Option<f64>,
    #[serde(default, deserialize_with = "present")]
    pub kerb: Option<f64>,
    #[serde(default, deserialize_with = "present")]
    pub kerb_2: Option<f64>,
    #[serde(default, deserialize_with = "present")]
    pub loose_gravel: Option<f64>,
}

impl Surfaces {
    fn factors(&self) -> [Option<f64>; 14] {
        [
            self.oil,
            self.tarmac,
            self.tarmac_2,
            self.grass,
            self.mud,
            self.gravel,
            self.gravel_2,
            self.sand,
            self.sand_2,
            self.snow,
            self.ice,
            self.kerb,
            self.kerb_2,
            self.loose_gravel,
        ]
    }
}

impl Tuning {
    /// Each tuned parameter's record offset and multiplier.
    fn factors(&self) -> impl Iterator<Item = (usize, f64)> {
        let at = |offset: usize, factors: &[Option<f64>]| {
            factors
                .iter()
                .enumerate()
                .filter_map(move |(i, factor)| factor.map(|f| (offset + 4 * i, f)))
                .collect::<Vec<_>>()
        };
        let performance = [
            self.air_resistance,
            self.downforce,
            self.power,
            self.top_speed,
            self.sliding,
            self.mass,
            self.balance,
        ];
        let mut factors = at(0x9c, &performance);
        for (offset, surfaces) in [(0x2c, self.grip), (0x64, self.slowdown)] {
            if let Some(surfaces) = surfaces {
                factors.extend(at(offset, &surfaces.factors()));
            }
        }
        factors.into_iter()
    }

    /// Scale the car's parameters, rounding each product to the record's
    /// float32. A multiplier of exactly 1 leaves its bytes as they were.
    pub fn apply(&self, car: &mut Car) -> Result<()> {
        for (offset, factor) in self.factors() {
            ensure!(
                RANGE.contains(&factor),
                "Car tuning multipliers must be {} to {}",
                RANGE.start(),
                RANGE.end()
            );
            let d = &mut car.definition;
            d.set(offset, (f64::from(d.get(offset)) * factor) as f32);
        }
        car.validate_definition()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assets::{car, car_hd::appearance_hash, sha256};
    use crate::physics::{
        step,
        world::{IDS, Participant, Settings, World},
    };

    fn stock() -> Car {
        car::decode_pack(include_bytes!(
            "../../../../assets/cars/RR/ReverseRally.car"
        ))
        .unwrap()
        .remove(0)
    }

    fn tuned(json: serde_json::Value) -> Result<Car> {
        let mut car = stock();
        serde_json::from_value::<Tuning>(json)?.apply(&mut car)?;
        Ok(car)
    }

    #[test]
    fn multipliers_scale_only_the_named_parameters() {
        let base = stock();
        let car = tuned(serde_json::json!({
            "power": 1.5, "balance": 0.75, "grip": {"tarmac": 2.0}, "slowdown": {"loose_gravel": 0.5}
        }))
        .unwrap();
        let changed = [
            (0xa4, 1.5),
            (0xb4, 0.75),
            (0x2c + 4, 2.0),
            (0x64 + 13 * 4, 0.5),
        ];
        for (offset, factor) in changed {
            let expected = (f64::from(base.definition.get(offset)) * factor) as f32;
            assert_eq!(car.definition.get(offset).to_bits(), expected.to_bits());
        }
        for offset in (0..1344).step_by(4) {
            if !changed.iter().any(|(o, _)| *o == offset) {
                assert_eq!(
                    car.definition.raw[offset..offset + 4],
                    base.definition.raw[offset..offset + 4],
                    "{offset:#x}"
                );
            }
        }
        // A new identity for history, the same look for HD models.
        assert_ne!(sha256(&car.definition.raw), sha256(&base.definition.raw));
        assert_eq!(appearance_hash(&car), appearance_hash(&base));
    }

    #[test]
    fn neutral_tuning_keeps_the_stock_definition() {
        let all = serde_json::json!({
            "oil": 1, "tarmac": 1, "tarmac_2": 1, "grass": 1, "mud": 1, "gravel": 1,
            "gravel_2": 1, "sand": 1, "sand_2": 1, "snow": 1, "ice": 1, "kerb": 1,
            "kerb_2": 1, "loose_gravel": 1
        });
        let car = tuned(serde_json::json!({
            "air_resistance": 1, "downforce": 1, "power": 1, "top_speed": 1, "sliding": 1,
            "mass": 1, "balance": 1, "grip": all, "slowdown": all
        }))
        .unwrap();
        assert_eq!(car.definition, stock().definition);
        assert_eq!(
            tuned(serde_json::json!({})).unwrap().definition,
            stock().definition
        );
    }

    #[test]
    fn out_of_range_and_unknown_fields_are_refused() {
        for json in [
            serde_json::json!({"power": 2.01}),
            serde_json::json!({"mass": 0.49}),
            serde_json::json!({"grip": {"tarmac": 0}}),
            serde_json::json!({"power": null}),
            serde_json::json!({"ai_value": 1.1}),
            serde_json::json!({"grip": {"asphalt": 1.1}}),
        ] {
            assert!(tuned(json.clone()).is_err(), "{json}");
        }
    }

    /// A second and a half of full throttle from the same grid slot, before
    /// the quickest car reaches anything ahead.
    fn launch(car: Car) -> f32 {
        let track = crate::assets::track::Track::decode(include_bytes!(
            "../../../../assets/tracks/RR/kaward.trk"
        ))
        .unwrap();
        let roster = [Participant {
            id: IDS[0].into(),
            car,
            skill: None,
        }];
        let mut w =
            World::construct(&track, &roster, 17, Settings::default(), 0, Some(10), false).unwrap();
        for _ in 0..150 {
            step::advance(&mut w, &[[true, false, false, false]]).unwrap();
        }
        let [x, y, z] = w.cars[0].state.vec(0x64);
        (x * x + y * y + z * z).sqrt()
    }

    #[test]
    fn a_tuned_car_drives_differently_on_the_same_inputs() {
        let stock_speed = launch(stock());
        assert!(stock_speed > 0.);
        assert_eq!(launch(stock()).to_bits(), stock_speed.to_bits());
        let more = launch(tuned(serde_json::json!({"power": 1.5})).unwrap());
        let heavier = launch(tuned(serde_json::json!({"mass": 2.0})).unwrap());
        assert!(more > stock_speed, "{more} <= {stock_speed}");
        assert!(heavier < stock_speed, "{heavier} >= {stock_speed}");
    }
}
