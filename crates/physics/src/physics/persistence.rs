//! Versioned lossless field snapshots, restored against a constructor-owned shape.
use super::world::World;
use crate::{
    assets::hex,
    reference::{Bytes, Field, World as Fields, unhex},
};
use anyhow::{Result, ensure};
use std::{borrow::Cow, collections::BTreeMap};

mod fingerprint;
pub use fingerprint::fingerprint;

/// Recorded state borrows its large fields from the retained image. Checkpoint
/// imports and canonical integer text can supply owned buffers to the same checks.
pub struct RestoreField<'a> {
    pub layout: String,
    pub data: Cow<'a, [u8]>,
}
pub type RestoreFields<'a> = BTreeMap<String, RestoreField<'a>>;

/// Timed races update their AI lap horizon. Checkpoint restoration validates it
/// against a specially prepared template; replay capture must retain each value.
pub fn snapshot_mutable(path: &str) -> bool {
    mutable(path) || path == "/world/ai_context/laps"
}

pub fn mutable(path: &str) -> bool {
    path.starts_with("/cars/")
        || path.starts_with("/world/ai_applied/")
        || path == "/world/start_grid"
        || path == "/world/pit_traffic"
        || path == "/world/blue_flags"
        || path == "/world/recovery"
        || path == "/world/takeover"
        || path == "/world/skill_randomisation"
        || path == "/world/gr2_drivers"
        || path == "/world/wetness"
        || path == "/world/bollard_wheels"
        || path == "/world/scenery_penalty_ticks"
        || path == "/world/retired_at"
        || path == "/world/braking"
        || path == "/world/tyres"
        || path == "/world/tyre_strategy"
        || matches!(
            path,
            "/world/local_water_cells" | "/world/local_water_rain" | "/world/local_water_contacts"
        )
        || matches!(
            path,
            "/objects"
                | "/pits"
                | "/drawing/base"
                | "/drawing/pixels"
                | "/drawing/depth"
                | "/rng/cursor"
                | "/world/acceleration"
                | "/world/impact_accumulator"
                | "/world/counters"
                | "/world/material"
                | "/world/particles"
                | "/world/ring"
                | "/world/tick"
                | "/world/ai_context/tick"
                | "/world/ai_context/leader_lap"
        )
}

pub fn capture(world: &World) -> Vec<Field> {
    world
        .fields()
        .into_iter()
        .map(|(path, b)| Field {
            path,
            layout: b.layout,
            hex: hex(&b.data),
        })
        .collect()
}
pub fn restore(template: &World, fields: Vec<Field>) -> Result<World> {
    let mut saved = Fields::new();
    for f in fields {
        ensure!(
            !saved.contains_key(&f.path),
            "Duplicate saved field {}",
            f.path
        );
        saved.insert(
            f.path,
            Bytes {
                layout: f.layout,
                data: unhex(&f.hex)?,
            },
        );
    }
    restore_binary(template, saved)
}

/// Same admission/transactional checks as checkpoints, without hex serialization.
pub fn restore_binary(template: &World, saved: Fields) -> Result<World> {
    let fields = saved
        .into_iter()
        .map(|(path, field)| {
            (
                path,
                RestoreField {
                    layout: field.layout,
                    data: Cow::Owned(field.data),
                },
            )
        })
        .collect();
    restore_fields(template, fields, None, None)
}

/// The recording schema must validate the template's immutable identity first.
/// Static objects and terrain remain shared with that admitted template.
pub fn restore_recorded(
    template: &World,
    saved: RestoreFields<'_>,
    slots: &[usize],
) -> Result<World> {
    restore_fields(template, saved, Some(slots), None)
}

/// A recorded image whose raster fields are empty, with the rasters given as
/// shared pages. Their material was validated as each page was written.
pub fn restore_recorded_paged(
    template: &World,
    saved: RestoreFields<'_>,
    slots: &[usize],
    rasters: &super::rasters::Rasters,
) -> Result<World> {
    restore_fields(template, saved, Some(slots), Some(rasters))
}

fn restore_fields(
    template: &World,
    saved: RestoreFields<'_>,
    slots: Option<&[usize]>,
    rasters: Option<&super::rasters::Rasters>,
) -> Result<World> {
    fn views<'a>(w: &'a World, slots: Option<&[usize]>) -> Vec<super::fields::View<'a>> {
        match slots {
            Some(slots) => w.recording_views(slots),
            None => w.field_views(),
        }
    }
    let original = views(template, slots);
    ensure!(
        original.iter().map(|v| &v.path).eq(saved.keys()),
        "Saved world field set differs"
    );
    for before in &original {
        let path = &before.path;
        let after = &saved[path];
        ensure!(
            after.layout == before.layout,
            "Saved field type differs: {path}"
        );
        if rasters.is_some() && super::rasters::PATHS.contains(&path.as_str()) {
            ensure!(
                after.data.is_empty(),
                "Raster bytes beside shared pages: {path}"
            );
            continue;
        }
        if after.layout == "integer" {
            let text = std::str::from_utf8(&after.data)?;
            let value: i128 = text.parse()?;
            ensure!(
                value.to_string() == text,
                "Noncanonical saved integer: {path}"
            );
        } else {
            ensure!(
                after.data.len() == before.data.len(),
                "Saved field shape differs: {path}"
            );
        }
        if !mutable(path) {
            ensure!(
                before.data.matches(&after.data),
                "Saved immutable identity differs: {path}"
            );
        }
        if mutable(path) && (after.layout.contains("<f4") || after.layout == "f64") {
            let finite = if after.layout == "f64" {
                f64::from_le_bytes(after.data[..].try_into()?).is_finite()
            } else {
                after
                    .data
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .all(|b| f32::from_le_bytes(*b).is_finite())
            };
            ensure!(
                finite || before.data.matches(&after.data),
                "Nonfinite saved field: {path}"
            );
        }
    }
    let bytes = |path: &str| saved[path].data.as_ref();
    let integer = |path: &str| -> Result<u64> { Ok(std::str::from_utf8(bytes(path))?.parse()?) };
    let scalar = |path: &str| {
        f32::from_le_bytes(
            bytes(path)
                .try_into()
                .expect("saved shape matches the template"),
        )
    };
    let mut w = template.clone();
    if let Some(ai) = &mut w.gr2_ai {
        ai.restore(bytes("/world/gr2_drivers"))?;
    }
    w.wetness = scalar("/world/wetness");
    super::tyres::restore(&mut w.tyres, bytes("/world/tyres"))?;
    super::tyres::restore_strategy(&mut w.tyre_strategy, bytes("/world/tyre_strategy"))?;
    w.braking.copy_from_slice(bytes("/world/braking"));
    w.scenery_penalty_ticks
        .copy_from_slice(bytes("/world/scenery_penalty_ticks"));
    ensure!(
        w.scenery_penalty_ticks.iter().all(|&ticks| {
            ticks == 0
                || (ticks <= super::scenery_penalty::TICKS
                    && w.hotlap
                    && w.scenery_penalty != super::scenery_penalty::SceneryPenalty::Off)
        }),
        "Invalid saved scenery penalty"
    );
    if w.settings.terminal_damage {
        for (at, raw) in w
            .retired_at
            .iter_mut()
            .zip(bytes("/world/retired_at").as_chunks::<8>().0)
        {
            *at = Some(u64::from_le_bytes(*raw)).filter(|&tick| tick != u64::MAX);
        }
    }
    let tick = integer("/world/tick")?;
    ensure!(
        w.retired_at.iter().all(|at| at.is_none_or(|at| at <= tick)),
        "Invalid saved retirement"
    );
    ensure!(
        w.braking.iter().all(|value| *value <= 1),
        "Invalid saved brake demand"
    );
    w.bollard_wheels
        .copy_from_slice(bytes("/world/bollard_wheels"));
    ensure!(
        w.bollard_wheels.iter().all(|mask| *mask < 16),
        "Invalid saved bollard wheel mask"
    );
    if let Some(rasters) = rasters {
        ensure!(rasters.same_shape(template), "Shared raster shape differs");
        w.local_water.restore_paged(
            rasters.water(),
            bytes("/world/local_water_rain"),
            bytes("/world/local_water_contacts"),
        )?;
    } else {
        w.local_water.restore(
            bytes("/world/local_water_cells"),
            bytes("/world/local_water_rain"),
            bytes("/world/local_water_contacts"),
        )?;
    }
    ensure!(
        w.wetness.is_finite() && (0. ..=1.).contains(&w.wetness),
        "Invalid saved wetness"
    );
    for (i, car) in w.cars.iter_mut().enumerate() {
        car.state.raw.copy_from_slice(bytes(&format!("/cars/{i}")));
    }
    for (packed, raw) in bytes("/objects").as_chunks::<52>().0.iter().enumerate() {
        let i = slots.map_or(packed, |slots| slots[packed]);
        let mut o = template.objects[i].clone();
        o.raw.copy_from_slice(raw);
        ensure!(
            o.raw[0] == template.objects[i].raw[0],
            "Saved object kind changed"
        );
        ensure!(
            o.raw[2] == template.objects[i].raw[2],
            "Saved object representation changed"
        );
        if crate::gr2_objects::get(o.raw[0]).is_some() || template.objects[i].raw[2] == 1 {
            ensure!(
                o.raw[1] == template.objects[i].raw[1],
                "Saved GR2 object style changed"
            );
        }
        ensure!(
            o.vec(4).iter().chain(&o.vec(16)).all(|v| v.is_finite()),
            "Nonfinite saved object"
        );
        if o.raw[0] == super::gr2_cones::KIND {
            ensure!(
                super::gr2_cones::valid(&o, &template.objects[i]),
                "Invalid saved GR2 cone motion"
            );
        }
        if o.raw[0] == 178 {
            ensure!(
                (32..48).step_by(4).all(|offset| o.get(offset).is_finite()),
                "Nonfinite saved bollard spring"
            );
        }
        if slots.is_some() {
            ensure!(
                o.raw[28] == template.objects[i].raw[28],
                "Saved object movement kind changed"
            );
        }
        if o != template.objects[i] {
            w.objects[i] = o;
        }
    }
    for (i, p) in w.pits.iter_mut().enumerate() {
        p.raw
            .copy_from_slice(&bytes("/pits")[i * 392..(i + 1) * 392]);
        ensure!(
            super::pits::owner(p).is_none_or(|owner| owner < w.cars.len()),
            "Invalid saved pit owner"
        );
    }
    for (i, p) in w.particles.iter_mut().enumerate() {
        p.raw
            .copy_from_slice(&bytes("/world/particles")[i * 28..(i + 1) * 28]);
        ensure!(p.raw[0] <= 8, "Invalid saved particle kind");
    }
    if let Some(rasters) = rasters {
        let (base, pixels, depth) = rasters.drawing();
        w.drawing.base = base.clone();
        w.drawing.pixels = pixels.clone();
        w.drawing.depth = depth.clone();
        w.material = rasters.material().clone();
    } else {
        w.drawing.base.restore_slice(bytes("/drawing/base"));
        w.drawing.pixels.restore_slice(bytes("/drawing/pixels"));
        w.drawing.depth.restore_le_bytes(bytes("/drawing/depth"));
        w.material.restore_slice(bytes("/world/material"));
        ensure!(
            w.material.iter().all(|v| *v < 48),
            "Invalid saved material code"
        );
    }
    w.counters.copy_from_slice(bytes("/world/counters"));
    for (i, a) in w.acceleration.iter_mut().enumerate() {
        *a = f32::from_le_bytes(
            bytes("/world/acceleration")[i * 4..i * 4 + 4]
                .try_into()
                .expect("four-byte chunk"),
        );
    }
    w.impact = scalar("/world/impact_accumulator");
    w.rng.cursor = integer("/rng/cursor")?.try_into()?;
    w.ring = integer("/world/ring")?.try_into()?;
    w.tick = integer("/world/tick")?;
    w.takeover = super::takeover::Takeover::from_state_bytes(
        bytes("/world/takeover"),
        w.cars.len(),
        w.tick,
    )?;
    w.takeover.validate(&w)?;
    w.skill_randomisation
        .restore(bytes("/world/skill_randomisation"), w.tick)?;
    if let Some(template_grid) = &template.start_grid {
        let grid = super::start_grid::StartGrid::from_state_bytes(bytes("/world/start_grid"))?;
        grid.validate(template_grid, w.tick)?;
        w.start_grid = Some(grid);
    }
    if let Some(template_traffic) = &template.pit_traffic {
        let traffic =
            super::pit_traffic::PitTraffic::from_state_bytes(bytes("/world/pit_traffic"))?;
        traffic.validate_current(template_traffic, &w.pits, w.tick)?;
        traffic.validate_cars(&w.cars, &w.pits)?;
        ensure!(
            traffic
                .services
                .iter()
                .enumerate()
                .all(|(slot, service)| service.as_ref().is_none_or(|s| {
                    !w.waiting(slot)
                        && (traffic.targets[slot] == Some(s.crew)
                            || match (w.skills[slot], &w.takeover.0[slot]) {
                                (Some(_), _) => Some(w.cars[slot].state.raw[1]),
                                (None, driver)
                                    if driver.mode != 0
                                        || super::takeover::cooling_down(&w, slot) =>
                                {
                                    Some(driver.route)
                                }
                                _ => None,
                            }
                            .is_some_and(|route| {
                                route == 2
                                    || (route == 0
                                        && [1, 2, 8].iter().all(|&i| s.record.raw[i] == 255))
                            }))
                })),
            "Saved service has no reservation or departure"
        );
        ensure!(
            (0..w.cars.len()).all(|s| !w.waiting(s) || traffic.targets[s].is_none()),
            "Unreleased car is reserved for pits"
        );
        w.pit_traffic = Some(traffic);
    }
    if template.blue_flags.is_some() {
        w.blue_flags = Some(super::blue_flags::BlueFlags::from_state_bytes(
            bytes("/world/blue_flags"),
            w.cars.len(),
        )?);
    }
    w.ai_tick = integer("/world/ai_context/tick")?;
    w.recovery = super::recovery::Recovery::from_state_bytes(bytes("/world/recovery"))?;
    w.recovery.validate(&template.recovery, w.tick)?;
    w.leader_lap = integer("/world/ai_context/leader_lap")?.try_into()?;
    ensure!(
        w.ring < 256 && w.tick < (1 << 53) && w.ai_tick <= w.tick && w.leader_lap <= w.laps,
        "Invalid saved counters"
    );
    for (i, applied) in w.ai_applied.iter_mut().enumerate() {
        if let Some((a, s)) = applied {
            let p = format!("/world/ai_applied/{i}");
            *a = std::str::from_utf8(bytes(&format!("{p}/0")))?.parse()?;
            *s = f64::from_le_bytes(bytes(&format!("{p}/1")).try_into()?);
            ensure!(
                matches!(*a, -100 | 0 | 1 | 100) && matches!(*s, -1.0 | 0.0 | 1.0),
                "Invalid saved AI controls"
            );
        }
    }
    for (i, car) in w.cars.iter().enumerate() {
        ensure!(car.state.raw[0xd8] <= 1, "Invalid saved limiter state");
        if let Some(skill) = w.skills[i] {
            ensure!(
                car.state.u32(0x48) == 0
                    && car.state.u32(0x4c) == u32::from(w.skill_randomisation.effective(i, skill)),
                "Saved AI identity differs"
            );
            let route = usize::from(car.state.raw[1]);
            let cursor = car.state.u32(0x50) as usize;
            let count = if route == 0 {
                w.ai_racing.len()
            } else {
                w.ai_pit.len()
            };
            ensure!(
                route <= w.pits.len() + 2 && cursor < count && car.state.raw[2] <= 2,
                "Invalid saved AI route/cursor"
            );
        } else {
            ensure!(
                w.recovery.cars[i].ai_stuck.is_none(),
                "Human car has an AI stall timer"
            );
            ensure!(
                car.state.raw[0x48..0x58] == template.cars[i].state.raw[0x48..0x58],
                "Saved human bindings differ"
            );
        }
    }
    let restored = views(&w, slots);
    // Shared raster pages are the world's own pages, so only the other
    // fields can differ from what was saved.
    let shared = |path: &str| rasters.is_some() && super::rasters::PATHS.contains(&path);
    ensure!(
        restored.len() == saved.len()
            && restored.iter().all(|v| saved.get(&v.path).is_some_and(|b| {
                b.layout == v.layout && (shared(&v.path) || v.data.matches(&b.data))
            })),
        "Saved state contains unrestored fields"
    );
    Ok(w)
}
