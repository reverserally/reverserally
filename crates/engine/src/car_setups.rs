//! One saved look per car on this installation, shared by every driver.
use crate::settings::CarStyle;
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

pub const MAX_CARS: usize = 1024;
pub const MAX_BYTES: usize = 1024 * 1024;

/// Add or edit only the step for the release under development.
pub const FORMAT: crate::data_migration::Format = crate::data_migration::Format {
    name: "car setups",
    field: "schema_version",
    steps: &[],
};

/// Keyed by pack path and car index, like a profile's assigned car.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct CarSetup {
    pub car: PathBuf,
    pub car_index: u32,
    pub style: CarStyle,
}

/// Most recently changed last. Cars left on the defaults are not listed.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct CarSetups {
    pub schema_version: crate::release::Version,
    pub cars: Vec<CarSetup>,
}

impl Default for CarSetups {
    fn default() -> Self {
        Self {
            schema_version: FORMAT.stamp(),
            cars: Vec::new(),
        }
    }
}

impl CarSetups {
    pub fn validate(&self) -> Result<()> {
        ensure!(
            self.schema_version == FORMAT.stamp(),
            "Unsupported car setup schema"
        );
        ensure!(self.cars.len() <= MAX_CARS, "Too many saved car setups");
        for (i, setup) in self.cars.iter().enumerate() {
            ensure!(
                !setup.car.as_os_str().is_empty() && !setup.style.is_default(),
                "Car setups need a car and at least one choice"
            );
            ensure!(
                !self.cars[..i]
                    .iter()
                    .any(|other| other.car == setup.car && other.car_index == setup.car_index),
                "Duplicate car setup"
            );
        }
        Ok(())
    }

    /// A missing file means no car has been set up yet.
    pub fn load(path: &Path) -> Result<Self> {
        if !path.try_exists()? {
            return Ok(Self::default());
        }
        (|| -> Result<Self> {
            let bytes = crate::assets::records::read_bounded(path, MAX_BYTES)?;
            Self::decode(FORMAT.read(&bytes)?)
        })()
        .with_context(|| format!("Cannot read car setups {}", path.display()))
    }

    /// Decode an upgraded document.
    pub fn decode(document: serde_json::Value) -> Result<Self> {
        let setups: Self = serde_json::from_value(document)?;
        setups.validate()?;
        Ok(setups)
    }

    pub fn save(&self, path: &Path) -> Result<()> {
        self.validate()?;
        if let Some(directory) = path.parent() {
            std::fs::create_dir_all(directory)?;
        }
        let bytes = serde_json::to_vec_pretty(self)?;
        if std::fs::read(path).is_ok_and(|previous| previous == bytes) {
            return Ok(());
        }
        crate::profiles::publish(path, &bytes, !path.exists())
    }

    /// The saved look for a car, or all defaults.
    pub fn style(&self, car: &Path, index: u32) -> CarStyle {
        self.cars
            .iter()
            .find(|setup| setup.car == car && setup.car_index == index)
            .map(|setup| setup.style)
            .unwrap_or_default()
    }

    /// Returning a car to the defaults forgets it; the oldest setup makes room.
    pub fn set(&mut self, car: &Path, index: u32, style: CarStyle) {
        self.cars
            .retain(|setup| setup.car != car || setup.car_index != index);
        if style.is_default() || car.as_os_str().is_empty() {
            return;
        }
        if self.cars.len() >= MAX_CARS {
            self.cars.remove(0);
        }
        self.cars.push(CarSetup {
            car: car.to_owned(),
            car_index: index,
            style,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::WheelOverride;

    #[test]
    fn setups_are_kept_per_car_bounded_and_survive_a_reload() {
        let directory = std::env::temp_dir().join(format!(
            "rr-car-setups-{}-{}",
            std::process::id(),
            crate::profiles::new_id()
        ));
        let path = directory.join("settings/car-setups.json");
        assert_eq!(CarSetups::load(&path).unwrap(), CarSetups::default());
        assert!(!directory.exists());
        let car = Path::new("cars/RR/ReverseRally.car");
        let sd = CarStyle {
            hd_model: Some(false),
            ..Default::default()
        };
        let cylinders = CarStyle {
            wheels: Some(WheelOverride::Cylinder),
            ..Default::default()
        };
        let mut setups = CarSetups::default();
        setups.set(car, 1, sd);
        setups.set(car, 2, cylinders);
        setups.set(Path::new("cars/Other.car"), 1, cylinders);
        assert_eq!(setups.style(car, 1), sd);
        assert_eq!(setups.style(car, 2), cylinders);
        assert_eq!(setups.style(car, 3), CarStyle::default());
        setups.save(&path).unwrap();
        assert_eq!(CarSetups::load(&path).unwrap(), setups);
        assert_eq!(
            serde_json::to_value(&setups).unwrap()["cars"][0],
            serde_json::json!({"car":"cars/RR/ReverseRally.car","car_index":1,"style":{"hd_model":false}})
        );
        // Changing a car replaces its setup; the defaults forget it.
        setups.set(car, 1, cylinders);
        assert_eq!(setups.cars.len(), 3);
        assert_eq!(setups.cars[2].car_index, 1);
        setups.set(car, 1, CarStyle::default());
        setups.set(Path::new(""), 0, sd);
        assert_eq!(setups.cars.len(), 2);
        // The oldest setup makes room once the list is full.
        for index in 0..MAX_CARS as u32 + 5 {
            setups.set(Path::new("cars/Many.car"), index, sd);
        }
        assert_eq!(setups.cars.len(), MAX_CARS);
        assert_eq!(setups.cars[0].car_index, 5);
        setups.save(&path).unwrap();
        let saved = std::fs::read(&path).unwrap();
        // Invalid lists are neither saved nor silently replaced when read.
        for broken in [
            |s: &mut CarSetups| s.cars.push(s.cars[0].clone()),
            |s: &mut CarSetups| s.cars[0].style = CarStyle::default(),
            |s: &mut CarSetups| s.cars[0].car = PathBuf::new(),
            |s: &mut CarSetups| s.schema_version = crate::release::Version::parse("9.0.0").unwrap(),
        ] {
            let mut invalid = setups.clone();
            broken(&mut invalid);
            assert!(invalid.save(&path).is_err());
            assert_eq!(std::fs::read(&path).unwrap(), saved);
        }
        let mut unknown = serde_json::to_value(&setups).unwrap();
        unknown["cars"][0]["style"]["paint"] = serde_json::json!("red");
        std::fs::write(&path, serde_json::to_vec(&unknown).unwrap()).unwrap();
        let error = CarSetups::load(&path).unwrap_err();
        assert!(format!("{error:#}").contains("car-setups.json"));
        std::fs::remove_dir_all(directory).unwrap();
    }
}
