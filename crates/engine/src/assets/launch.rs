//! File configuration independent of rendering and process transport.
use super::{car, records::read_bounded, sha256};
use crate::physics::world::{IDS, MAX_DRIVERS, Participant};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Deserializer};
use std::path::Path;
pub(super) fn present<'de, D: Deserializer<'de>, T: Deserialize<'de>>(
    d: D,
) -> Result<Option<T>, D::Error> {
    T::deserialize(d).map(Some)
}
pub fn roster_color(slot: usize) -> [u8; 3] {
    [
        [255, 110, 26],
        [30, 180, 255],
        [160, 230, 40],
        [210, 80, 230],
        [255, 210, 40],
        [30, 210, 180],
    ][slot % 6]
}

#[derive(Deserialize)]
#[serde(untagged)]
pub enum Paint {
    Hex(String),
    Rgb([u8; 3]),
}
impl Paint {
    pub fn rgb(&self) -> Result<[u8; 3]> {
        match self {
            Self::Rgb(v) => Ok(*v),
            Self::Hex(s) => {
                let s = s.strip_prefix('#').unwrap_or(s);
                ensure!(
                    s.len() == 6 && s.bytes().all(|b| b.is_ascii_hexdigit()),
                    "Paint must be RRGGBB hexadecimal"
                );
                Ok([
                    u8::from_str_radix(&s[..2], 16)?,
                    u8::from_str_radix(&s[2..4], 16)?,
                    u8::from_str_radix(&s[4..], 16)?,
                ])
            }
        }
    }
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Entry {
    pub car: String,
    #[serde(default, deserialize_with = "present")]
    pub name: Option<String>,
    #[serde(default, deserialize_with = "present")]
    pub short_name: Option<String>,
    #[serde(default, deserialize_with = "present")]
    pub input_slot: Option<u8>,
    #[serde(default, deserialize_with = "present")]
    pub grid_slot: Option<u8>,
    #[serde(default, deserialize_with = "present")]
    pub bindings: Option<[String; 4]>,
    #[serde(default)]
    pub recovery_binding: Option<String>,
    #[serde(default, deserialize_with = "present")]
    pub profile_id: Option<String>,
    #[serde(default, deserialize_with = "present")]
    pub statistics_epoch: Option<u64>,
    #[serde(default, deserialize_with = "present")]
    pub car_name: Option<String>,
    #[serde(default, deserialize_with = "present")]
    pub car_index: Option<usize>,
    #[serde(default, deserialize_with = "present")]
    pub primary_color: Option<Paint>,
    #[serde(default, deserialize_with = "present")]
    pub secondary_color: Option<Paint>,
    /// Drawn on the helmet instead of the secondary paint.
    #[serde(default, deserialize_with = "present")]
    pub helmet_color: Option<Paint>,
    /// This car's look; absent choices follow the viewer's options.
    #[serde(default, deserialize_with = "present")]
    pub car_style: Option<crate::settings::CarStyle>,
    #[serde(default, deserialize_with = "present")]
    pub controller: Option<String>,
    #[serde(default, deserialize_with = "present")]
    pub skill: Option<u8>,
    #[serde(default, deserialize_with = "present")]
    pub pace: Option<u8>,
    #[serde(default, deserialize_with = "present")]
    pub consistency: Option<u8>,
    #[serde(default, deserialize_with = "present")]
    pub aggression: Option<u8>,
    /// Damage, fuel and tyre wear carried in from an earlier event.
    #[serde(default, deserialize_with = "present")]
    pub start_condition: Option<crate::physics::world::Condition>,
    /// Handling multipliers on this driver's car.
    #[serde(default, deserialize_with = "present")]
    pub car_tuning: Option<super::car_tuning::Tuning>,
}
pub fn roster(
    entries: &[Entry],
    base: &Path,
    game_root: Option<&Path>,
    external: bool,
    start: usize,
) -> Result<(Vec<Participant>, Vec<crate::session::metadata::Driver>)> {
    ensure!(
        (1..=MAX_DRIVERS).contains(&entries.len()),
        "Roster requires one to twenty-four drivers"
    );
    ensure!(
        start <= 7 && (entries.len() == 1 || start == 0),
        "Invalid starting slot"
    );
    let mut participants = Vec::new();
    let mut normalized = Vec::new();
    let mut packs = std::collections::HashMap::new();
    let mut profile_ids = std::collections::HashSet::new();
    for (slot, e) in entries.iter().enumerate() {
        let selectors = usize::from(e.car_name.is_some()) + usize::from(e.car_index.is_some());
        ensure!(
            selectors <= 1 && (!external || selectors == 1),
            "Select exactly one car name or index"
        );
        ensure!(
            e.car_name.as_ref().is_none_or(|s| !s.is_empty()),
            "Empty car name"
        );
        let controller = e.controller.as_deref().unwrap_or("human");
        ensure!(
            controller == "human" || controller == "ai",
            "Invalid controller"
        );
        ensure!(
            controller == "ai" || e.skill.is_none(),
            "Skill belongs to AI drivers only"
        );
        let skill = if controller == "ai" {
            Some(e.skill.unwrap_or(100))
        } else {
            None
        };
        ensure!(skill.is_none_or(|s| s <= 200), "AI skill must be 0..200");
        let consistency = e.consistency.unwrap_or(10);
        let pace = e.pace.unwrap_or(5);
        ensure!((1..=10).contains(&pace), "AI pace must be 1..10");
        ensure!(consistency <= 10, "AI consistency must be 0..10");
        let aggression = e.aggression.unwrap_or(5);
        ensure!(
            (1..=10).contains(&aggression),
            "AI aggression must be 1..10"
        );
        if let Some(short_name) = &e.short_name {
            crate::profiles::validate_short_name(short_name)?;
        }
        ensure!(
            e.name.as_ref().is_none_or(|name| !name.trim().is_empty()
                && name.chars().count() <= 40
                && !name.chars().any(char::is_control)),
            "Driver name must be 1..40 printable characters"
        );
        ensure!(
            e.input_slot
                .is_none_or(|slot| usize::from(slot) < MAX_DRIVERS)
                && (controller == "human" || e.input_slot.is_none()),
            "Input slot must be 0..11 and belongs to human drivers"
        );
        ensure!(
            controller == "ai" || slot < 3 || e.input_slot.is_some(),
            "Human drivers in grid slots 4..12 require input_slot 0..11"
        );
        let suffix = e
            .car
            .strip_prefix("${REVERSERALLY_EXTERNAL_ASSETS}/")
            .or_else(|| e.car.strip_prefix("${REVERSERALLY_EXTERNAL_ASSETS}\\"));
        let path = if let Some(suffix) = suffix {
            game_root
                .ok_or_else(|| {
                    anyhow::anyhow!("Set REVERSERALLY_EXTERNAL_ASSETS or use explicit car paths")
                })?
                .join(suffix)
        } else {
            base.join(&e.car)
        };
        let path = super::files::canonicalize(path)?;
        // A field often shares one pack: read, decode and check it once.
        let (pack_sha256, cars) = match packs.entry(path.clone()) {
            std::collections::hash_map::Entry::Occupied(pack) => pack.into_mut(),
            std::collections::hash_map::Entry::Vacant(slot) => {
                let bytes = read_bounded(&path, car::MAX_PACK_BYTES)?;
                let cars = car::decode_pack(&bytes)?;
                for c in &cars {
                    c.validate_visual()?;
                }
                slot.insert((sha256(&bytes), cars))
            }
        };
        let index = car::select(cars, e.car_name.as_deref(), e.car_index)?;
        let mut c = cars[index].clone();
        if let Some(tuning) = &e.car_tuning {
            tuning
                .apply(&mut c)
                .with_context(|| format!("Driver {}: car_tuning", slot + 1))?;
        }
        c.validate_definition()?;
        let mut item = crate::session::metadata::Driver {
            id: IDS[slot].into(),
            label: e.name.clone().unwrap_or_else(|| {
                if controller == "ai" {
                    format!("AI {}", slot + 1)
                } else {
                    IDS[slot].into()
                }
            }),
            car: super::display_path(&path),
            car_index: index,
            car_name: c.name.clone(),
            definition: c.definition.raw.to_vec(),
            definition_sha256: sha256(&c.definition.raw),
            pack_sha256: Some(pack_sha256.clone()),
            controller: if controller == "ai" {
                crate::session::metadata::Controller::Ai
            } else {
                crate::session::metadata::Controller::Human
            },
            skill,
            consistency,
            aggression,
            pace,
            hd_model: c.hd.clone(),
            car_style: e.car_style.filter(|style| !style.is_default()),
            hd_warning: c.hd_warning.clone(),
            short_name: e.short_name.clone().unwrap_or_else(|| {
                format!(
                    "{}{:02}",
                    if controller == "ai" { "A" } else { "P" },
                    slot + 1
                )
            }),
            input_slot: e.input_slot,
            start_condition: e
                .start_condition
                .map(crate::physics::world::Condition::validate)
                .transpose()?,
            ..Default::default()
        };
        if let Some(warning) = &c.hd_warning {
            eprintln!("{} / {}: {warning}", path.display(), c.name);
        }
        ensure!(
            e.statistics_epoch.is_none() || e.profile_id.is_some(),
            "Statistics epoch requires a profile ID"
        );
        if let Some(profile_id) = &e.profile_id {
            ensure!(
                crate::profiles::valid_id(profile_id) && profile_ids.insert(profile_id),
                "Invalid or duplicate profile ID"
            );
            item.profile_id = Some(profile_id.clone());
            item.statistics_epoch = Some(e.statistics_epoch.unwrap_or(0));
        }
        if let Some(bindings) = &e.bindings {
            ensure!(
                controller == "human",
                "Driving bindings belong to human drivers"
            );
            crate::profiles::validate_bindings(bindings)?;
            item.bindings = Some(bindings.clone());
        }
        if let Some(key) = &e.recovery_binding {
            ensure!(
                controller == "human",
                "Recovery bindings belong to human drivers"
            );
            ensure!(
                crate::profiles::driving_binding_allowed(key),
                "Unsupported or reserved recovery binding: {key}"
            );
            if let Some(bindings) = &e.bindings {
                crate::profiles::validate_profile_keys(bindings, Some(key))?;
            }
            item.recovery_binding = Some(key.clone());
        }
        if let Some(grid_slot) = e.grid_slot {
            ensure!(
                usize::from(grid_slot) < entries.len(),
                "Grid slot outside roster"
            );
            item.grid_slot = Some(grid_slot);
        }
        for (color, paint, default) in [
            (
                &mut item.primary_color,
                &e.primary_color,
                roster_color(slot),
            ),
            (
                &mut item.secondary_color,
                &e.secondary_color,
                [230, 235, 240],
            ),
        ] {
            if let Some(paint) = paint {
                *color = Some(paint.rgb()?);
            } else if entries.len() > 1 {
                *color = Some(default);
            }
        }
        if let Some(paint) = &e.helmet_color {
            item.helmet_color = Some(paint.rgb()?);
        }
        participants.push(Participant {
            id: IDS[slot].into(),
            car: c,
            skill,
        });
        normalized.push(item);
    }
    Ok((participants, normalized))
}
pub fn roster_file(
    path: &Path,
    game_root: Option<&Path>,
    start: usize,
) -> Result<(Vec<Participant>, Vec<crate::session::metadata::Driver>)> {
    let path = super::files::canonicalize(path)?;
    let entries: Vec<Entry> = serde_json::from_slice(&read_bounded(&path, 65536)?)?;
    roster(&entries, path.parent().unwrap(), game_root, true, start)
}
