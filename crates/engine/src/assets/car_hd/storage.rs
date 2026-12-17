//! Content-addressed geometry shared by roster, preview and replay references.
use super::*;
use crate::assets::sha256;
use crate::physics::world::MAX_DRIVERS;
use anyhow::{Context, Result, ensure};

/// Interned HD models by the SHA-256 of their JSON.
pub type Table = std::collections::BTreeMap<String, Model>;

/// A model's identity: the SHA-256 of its JSON, which replays keep.
pub fn identity(model: &Model) -> Result<String> {
    Ok(sha256(&serde_json::to_vec(&serde_json::to_value(model)?)?))
}

/// Move each distinct normalized model out of the roster exactly once.
pub fn intern(roster: &mut [crate::session::metadata::Driver]) -> Result<Table> {
    ensure!(roster.len() <= MAX_DRIVERS, "Too many HD roster entries");
    let mut models = Table::new();
    for driver in roster {
        if let Some(model) = driver.hd_model.take() {
            model.validate()?;
            let id = identity(&model)?;
            models.entry(id.clone()).or_insert(model);
            driver.hd_model_id = Some(id);
        }
    }
    Ok(models)
}

pub fn validate(roster: &[crate::session::metadata::Driver], models: &Table) -> Result<()> {
    ensure!(models.len() <= MAX_DRIVERS, "Too many shared HD models");
    for (id, model) in models {
        ensure!(identity(model)? == *id, "HD model hash mismatch");
        model.validate()?;
    }
    for driver in roster {
        ensure!(
            driver.hd_model.is_none(),
            "Inline roster HD models are obsolete; recreate this session"
        );
        if let Some(id) = &driver.hd_model_id {
            ensure!(models.contains_key(id), "Missing shared HD model");
        }
    }
    Ok(())
}

/// Expand one visual only when a consumer needs a standalone render asset.
pub fn resolve(
    visual: &crate::assets::visual::Car,
    table: &Table,
) -> Result<crate::assets::visual::Car> {
    let mut result = visual.clone();
    if let Some(id) = result.hd_model_id.take() {
        let model = table.get(&id).context("Missing shared HD model")?;
        model.validate()?;
        result.hd_model = Some(model.clone());
    }
    Ok(result)
}

/// Replays keep which HD model each car drew, not the model. Find each one
/// again in the car pack at its recorded path, where that pack still holds an
/// identical model; any other car draws its SD model.
pub fn restore(launch: &mut crate::session::Launch) -> Result<()> {
    let roster = &launch.metadata.roster;
    ensure!(roster.len() <= MAX_DRIVERS, "Too many HD roster entries");
    let mut models = Table::new();
    let mut packs =
        std::collections::HashMap::<String, Option<Vec<crate::assets::car::Car>>>::new();
    for driver in roster {
        let Some(id) = &driver.hd_model_id else {
            continue;
        };
        if models.contains_key(id) {
            continue;
        }
        let cars = packs.entry(driver.car.clone()).or_insert_with(|| {
            let path = std::path::Path::new(&driver.car);
            crate::assets::records::read_bounded(path, crate::assets::car::MAX_PACK_BYTES)
                .and_then(|bytes| crate::assets::car::decode_pack(&bytes))
                .inspect_err(|error| {
                    // A replay from another machine may name a pack absent here.
                    let absent = error
                        .downcast_ref::<std::io::Error>()
                        .is_some_and(|e| e.kind() == std::io::ErrorKind::NotFound);
                    if !absent {
                        eprintln!(
                            "Replay HD cars from {} draw SD models: {error:#}",
                            path.display()
                        );
                    }
                })
                .ok()
        });
        let model = cars
            .as_ref()
            .and_then(|cars| cars.get(driver.car_index))
            // Handling, such as a roster entry's car tuning, is not appearance.
            .filter(|car| {
                <&[u8; 1344]>::try_from(driver.definition.as_slice())
                    .is_ok_and(|recorded| appearance_hash_raw(recorded) == appearance_hash(car))
            })
            .and_then(|car| car.hd.clone())
            .filter(|model| identity(model).is_ok_and(|identity| identity == *id));
        if let Some(model) = model {
            models.insert(id.clone(), model);
        }
    }
    for driver in &mut launch.metadata.roster {
        if driver
            .hd_model_id
            .as_ref()
            .is_some_and(|id| !models.contains_key(id))
        {
            driver.hd_model_id = None;
        }
    }
    for visual in launch.visuals.values_mut() {
        if visual
            .hd_model_id
            .as_ref()
            .is_some_and(|id| !models.contains_key(id))
        {
            visual.hd_model_id = None;
        }
    }
    launch.metadata.hd_models = models.into();
    Ok(())
}
