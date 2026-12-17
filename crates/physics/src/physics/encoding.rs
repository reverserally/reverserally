//! Compiled canonical snapshot field order. Metadata is resolved once per schema.
use super::world::World;
use super::{paged::Paged, shared::Shared, terrain::Heightmap};
use anyhow::{Result, bail, ensure};
use std::{ops::Range, sync::Arc};

/// Byte-patch sink for incremental terrain/state rewind encoding.
pub trait PatchSink {
    fn position(&self) -> usize;
    fn skip(&mut self, len: usize) -> Result<()>;
    fn write(&mut self, bytes: &[u8]) -> Result<()>;
}

/// Terrain identities belonging to one encoded image. Retaining pages also
/// makes every later write observable, including direct indexed writes.
#[derive(Default)]
pub struct TerrainCache(Vec<Option<(Range<usize>, Large)>>);
impl TerrainCache {
    /// Shared pages are charged in full so retaining a capture never hides
    /// memory usage. Immutable heights belong to the session, not this cache.
    pub fn retained_bytes(&self) -> usize {
        std::mem::size_of::<Self>()
            + 2 * std::mem::size_of::<usize>()
            + self.0.capacity() * std::mem::size_of::<Option<(Range<usize>, Large)>>()
            + self
                .0
                .iter()
                .flatten()
                .map(|(_, large)| match large {
                    Large::Bytes(v) => v.retained_bytes(),
                    Large::Words(v) => v.retained_bytes(),
                })
                .sum::<usize>()
    }
}

enum Large {
    Bytes(Paged<u8>),
    Words(Paged<u16>),
}
impl Large {
    fn patch(&self, old: Option<&Self>, patch: &mut impl PatchSink) -> Result<()> {
        match self {
            Self::Bytes(a) => {
                let old = match old {
                    Some(Self::Bytes(b)) => Some(b.pages()),
                    _ => None,
                };
                for (i, page) in a.pages().iter().enumerate() {
                    if old
                        .and_then(|p| p.get(i))
                        .is_some_and(|b| Arc::ptr_eq(page, b))
                    {
                        patch.skip(page.len())?;
                    } else {
                        patch.write(page)?;
                    }
                }
            }
            Self::Words(a) => {
                let old = match old {
                    Some(Self::Words(b)) => Some(b.pages()),
                    _ => None,
                };
                let mut bytes = Vec::new();
                for (i, page) in a.pages().iter().enumerate() {
                    if old
                        .and_then(|p| p.get(i))
                        .is_some_and(|b| Arc::ptr_eq(page, b))
                    {
                        patch.skip(page.len() * 2)?;
                    } else {
                        #[cfg(feature = "ai-profile")]
                        let scope = crate::ai_profile::CpuScope::new("history_state_encode");
                        bytes.clear();
                        for value in page.iter() {
                            bytes.extend(value.to_le_bytes());
                        }
                        #[cfg(feature = "ai-profile")]
                        drop(scope);
                        patch.write(&bytes)?;
                    }
                }
            }
        }
        Ok(())
    }
    fn len(&self) -> usize {
        match self {
            Self::Bytes(v) => v.len(),
            Self::Words(v) => v.len() * 2,
        }
    }
}

#[derive(Clone, PartialEq, Eq)]
struct Shape {
    sizes: [usize; 12],
    modes: [bool; 4],
    skills: Vec<bool>,
    applied: Vec<bool>,
}
impl Shape {
    fn sizes(w: &World) -> [usize; 12] {
        [
            w.cars.len(),
            w.ids.len(),
            w.drawing.rows,
            w.drawing.width,
            w.particles.len(),
            w.limiters.len(),
            w.ai_racing.len(),
            w.ai_pit.len(),
            w.skills.len(),
            w.material.len(),
            w.heightmap.samples.len(),
            w.local_water.cells.len(),
        ]
    }
    fn modes(w: &World) -> [bool; 4] {
        [
            w.hotlap,
            w.start_grid.is_some(),
            w.pit_traffic.is_some(),
            w.gr2_ai.is_some(),
        ]
    }
    fn new(w: &World) -> Self {
        Self {
            sizes: Self::sizes(w),
            modes: Self::modes(w),
            skills: w.skills.iter().map(Option::is_some).collect(),
            applied: w.ai_applied.iter().map(Option::is_some).collect(),
        }
    }
    fn matches(&self, w: &World) -> bool {
        self.sizes == Self::sizes(w)
            && self.modes == Self::modes(w)
            && self
                .skills
                .iter()
                .copied()
                .eq(w.skills.iter().map(Option::is_some))
            && self
                .applied
                .iter()
                .copied()
                .eq(w.ai_applied.iter().map(Option::is_some))
    }
}

// Constants are checked without placing them in tick images. Large immutable
// arrays normally need only pointer checks. The small scalar/config fields are
// validated too, so using a schema with another session cannot lose state.
struct Identity {
    small: Vec<(Source, Vec<u8>)>,
    weather: crate::weather::Weather,
    water_grid: crate::local_water::Grid,
    gr2: Option<super::gr2_ai::Context>,
    heights: Shared<Heightmap>,
    racing: Shared<Vec<super::math::V3>>,
    pit: Shared<Vec<super::math::V3>>,
    limiters: Shared<Vec<[f32; 5]>>,
    limiter_polygons: Shared<Vec<crate::pit_limits::Polygon>>,
    objects: super::spatial::Objects,
    slots: Vec<usize>,
}
impl Identity {
    fn validate(&self, w: &World) -> Result<()> {
        ensure!(self.weather == w.weather, "Session weather changed");
        ensure!(
            self.water_grid.size.to_bits() == w.local_water.grid.size.to_bits(),
            "Session water grid changed"
        );
        ensure!(
            self.heights.ptr_eq(&w.heightmap) || self.heights.samples == w.heightmap.samples,
            "Session height map changed"
        );
        fn same<const N: usize>(a: &Shared<Vec<[f32; N]>>, b: &Shared<Vec<[f32; N]>>) -> bool {
            a.ptr_eq(b)
                || (a.len() == b.len()
                    && a.iter()
                        .flatten()
                        .zip(b.iter().flatten())
                        .all(|(a, b)| a.to_bits() == b.to_bits()))
        }
        ensure!(
            same(&self.racing, &w.ai_racing)
                && same(&self.pit, &w.ai_pit)
                && same(&self.limiters, &w.limiters),
            "Session routes changed"
        );
        ensure!(
            self.limiter_polygons.ptr_eq(&w.limiter_polygons)
                || crate::pit_limits::bytes(&self.limiter_polygons)
                    == crate::pit_limits::bytes(&w.limiter_polygons),
            "Session pit-limit polygons changed"
        );
        ensure!(
            self.objects.len() == w.objects.len(),
            "Session object count changed"
        );
        for (page, (a, b)) in self
            .objects
            .pages()
            .iter()
            .zip(w.objects.pages())
            .enumerate()
        {
            if Arc::ptr_eq(a, b) {
                continue;
            }
            for (index, (a, b)) in a.iter().zip(b.iter()).enumerate() {
                let slot = page * 64 + index;
                if self.slots.binary_search(&slot).is_ok() {
                    ensure!(
                        a.raw[0] == b.raw[0]
                            && a.raw[28] == b.raw[28]
                            && (crate::gr2_objects::get(a.raw[0]).is_none()
                                || a.raw[1] == b.raw[1]),
                        "Session movable object identity changed"
                    );
                } else {
                    ensure!(a == b, "Session static object changed");
                }
            }
        }
        let mut scratch = Vec::new();
        for (source, expected) in &self.small {
            if matches!(source, Source::WorldGr2Route)
                && self
                    .gr2
                    .as_ref()
                    .zip(w.gr2_ai.as_ref())
                    .is_some_and(|(a, b)| a.shares_routes(b))
            {
                continue;
            }
            if let Source::Definition(i) = source {
                ensure!(
                    w.cars[*i].definition.raw.as_slice() == expected,
                    "Session car definition changed"
                );
            } else {
                scratch.clear();
                source.append(w, &mut scratch)?;
                ensure!(&scratch == expected, "Session constant changed");
            }
        }
        Ok(())
    }
}

pub struct Plan {
    shape: Shape,
    fields: Vec<Source>,
    identity: Option<Identity>,
}
impl Plan {
    pub fn selected(rows: &[(String, String)], w: &World) -> Result<Self> {
        let views = w.field_views();
        ensure!(
            rows.iter()
                .all(|(p, l)| views.iter().any(|v| &v.path == p && &v.layout == l)),
            "Unknown network field"
        );
        Ok(Self {
            shape: Shape::new(w),
            identity: None,
            fields: rows
                .iter()
                .map(|(p, _)| Source::parse(p))
                .collect::<Result<_>>()?,
        })
    }
    pub fn recording(
        rows: &[(String, String)],
        w: &World,
        constants: &crate::reference::World,
        slots: &[usize],
    ) -> Result<Self> {
        let mut plan = Self::selected(rows, w)?;
        let views = w.fields();
        ensure!(
            views.len()
                == rows.len()
                    + constants.len()
                    + usize::from(constants.contains_key("/world/heights"))
                    - usize::from(constants.contains_key("/objects")),
            "Incomplete session schema"
        );
        let mut small = Vec::new();
        for (path, value) in constants {
            ensure!(
                path == "/objects" || views.get(path) == Some(value),
                "Session constant differs: {path}"
            );
            if matches!(
                path.as_str(),
                "/objects"
                    | "/drawing/heights"
                    | "/world/heights"
                    | "/world/ai_racing"
                    | "/world/ai_pit"
                    | "/world/limiter_lines"
                    | "/world/limiter_polygons"
                    | "/world/weather"
                    | "/world/local_water_grid"
            ) {
                continue;
            }
            let source = Source::parse(path)?;
            let mut encoded = Vec::new();
            source.append(w, &mut encoded)?;
            small.push((source, encoded));
        }
        let initial_objects = constants
            .get("/objects")
            .map(|b| {
                b.data
                    .as_chunks::<52>()
                    .0
                    .iter()
                    .map(|raw| super::records::ObjectRecord { raw: *raw })
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        ensure!(
            initial_objects.len() == w.objects.len(),
            "Session object count differs"
        );
        for source in &mut plan.fields {
            if matches!(source, Source::Objects) {
                *source = Source::ObjectSlots(slots.to_vec());
            }
        }
        plan.identity = Some(Identity {
            small,
            weather: w.weather,
            water_grid: w.local_water.grid.clone(),
            gr2: w.gr2_ai.clone(),
            heights: w.heightmap.clone(),
            racing: w.ai_racing.clone(),
            pit: w.ai_pit.clone(),
            limiters: w.limiters.clone(),
            limiter_polygons: w.limiter_polygons.clone(),
            objects: initial_objects.into(),
            slots: slots.to_vec(),
        });
        plan.identity.as_ref().unwrap().validate(w)?;
        // Use the live pages after validating parsed constants, so static pages
        // can be checked by identity during ordinary capture.
        plan.identity.as_mut().unwrap().objects = w.objects.clone();
        Ok(plan)
    }
    pub fn validate(&self, w: &World) -> Result<()> {
        ensure!(self.shape.matches(w), "Changed world schema");
        if let Some(identity) = &self.identity {
            identity.validate(w)?;
        }
        Ok(())
    }
    pub fn append(&self, w: &World, out: &mut Vec<u8>) -> Result<()> {
        self.validate(w)?;
        for field in &self.fields {
            let start = out.len();
            out.extend([0; 4]);
            field.append(w, out)?;
            let len = out.len() - start - 4;
            ensure!(len <= 64 * 1024 * 1024, "Replay value too large");
            out[start..start + 4].copy_from_slice(&u32::try_from(len)?.to_le_bytes());
        }
        Ok(())
    }
    /// Emit only reversible changes against the retained image,
    /// retaining the same field order and full validation as ordinary capture.
    pub fn patch_incremental(
        &self,
        w: &World,
        cache: Option<&TerrainCache>,
        patch: &mut impl PatchSink,
    ) -> Result<TerrainCache> {
        self.validate(w)?;
        let mut next = Vec::with_capacity(self.fields.len());
        let mut bytes = Vec::new();
        for (index, field) in self.fields.iter().enumerate() {
            let large = field.large(w);
            if let Some(large) = large {
                patch.write(&u32::try_from(large.len())?.to_le_bytes())?;
                let span = patch.position()..patch.position() + large.len();
                let old = cache
                    .and_then(|c| c.0.get(index))
                    .and_then(Option::as_ref)
                    .filter(|(old_span, _)| *old_span == span)
                    .map(|(_, old)| old);
                large.patch(old, patch)?;
                next.push(Some((span, large)));
            } else {
                #[cfg(feature = "ai-profile")]
                let scope = crate::ai_profile::CpuScope::new("history_state_encode");
                bytes.clear();
                field.append(w, &mut bytes)?;
                #[cfg(feature = "ai-profile")]
                drop(scope);
                patch.write(&u32::try_from(bytes.len())?.to_le_bytes())?;
                patch.write(&bytes)?;
                next.push(None);
            }
        }
        Ok(TerrainCache(next))
    }
}
fn integer(out: &mut Vec<u8>, n: impl TryInto<i64>) -> Result<()> {
    let n = n
        .try_into()
        .map_err(|_| anyhow::anyhow!("Replay integer overflow"))?;
    out.extend(n.to_le_bytes());
    Ok(())
}
fn floats<'a>(out: &mut Vec<u8>, values: impl Iterator<Item = &'a f32>) {
    for n in values {
        out.extend(n.to_le_bytes());
    }
}
enum Source {
    Car(usize),
    Definition(usize),
    Id(usize),
    Skill(usize),
    Applied(usize),
    Action(usize),
    Steering(usize),
    Root,
    Drawing,
    Rng,
    World,
    WorldAiContext,
    WorldSettings,
    Cars,
    Definitions,
    WorldExtendedStartingGrid,
    WorldSceneryPenalty,
    WorldSlipstream,
    WorldStartGrid,
    WorldPitTraffic,
    WorldBlueFlags,
    DrawingBase,
    DrawingPixels,
    DrawingLight,
    DrawingDark,
    DrawingDepth,
    DrawingHeights,
    WorldHeights,
    Objects,
    ObjectSlots(Vec<usize>),
    Pits,
    RngCursor,
    RngTable,
    WorldAcceleration,
    WorldImpactAccumulator,
    WorldWaterHeight,
    WorldRecovery,
    WorldTakeover,
    WorldSkillRandomisation,
    WorldGr2Route,
    WorldGr2Drivers,
    WorldWeather,
    WorldWeatherSeed,
    WorldWeatherCycleTicks,
    WorldWeatherRaceCycles,
    WorldWetness,
    BollardWheels,
    SceneryPenaltyTicks,
    RetiredAt,
    Braking,
    Tyres,
    TyreStrategy,
    WaterGrid,
    WaterRain,
    WaterContacts,
    WaterCells,
    WorldHotlap,
    WorldInactiveCars,
    WorldCounters,
    WorldMaterial,
    WorldParticles,
    WorldLimiterLines,
    WorldLimiterPolygons,
    WorldAiRacing,
    WorldAiPit,
    WorldParticipantIds,
    WorldAiSkills,
    WorldAiApplied,
    DrawingCamera,
    DrawingDepthAxis,
    DrawingHorizontal,
    DrawingVertical,
    DrawingAspect,
    DrawingCellSize,
    DrawingDepthScale,
    DrawingHeight,
    DrawingScale,
    DrawingWorldSize,
    WorldAiEntry,
    WorldAiExit,
    WorldAiTrackLength,
    WorldRing,
    WorldTick,
    WorldPlayerCount,
    WorldAiContextLaps,
    WorldAiContextLeaderLap,
    WorldAiContextTick,
    WorldSettingsTyreWear,
    WorldSettingsFuelUse,
    WorldSettingsDamage,
    WorldSettingsFuelMass,
    WorldSettingsCarCollisionDamage,
    WorldSettingsSceneryCollisionDamage,
    WorldSettingsTerminalDamage,
}
impl Source {
    fn large(&self, w: &World) -> Option<Large> {
        match self {
            Self::DrawingPixels => Some(Large::Bytes(w.drawing.pixels.clone())),
            Self::WorldMaterial => Some(Large::Bytes(w.material.clone())),
            Self::WaterCells => Some(Large::Bytes(w.local_water.cells.clone())),
            Self::DrawingDepth => Some(Large::Words(w.drawing.depth.clone())),
            Self::DrawingBase => Some(Large::Bytes(w.drawing.base.clone())),
            _ => None,
        }
    }
    fn parse(path: &str) -> Result<Self> {
        Ok(match path {
            "/" => Self::Root,
            "/drawing" => Self::Drawing,
            "/rng" => Self::Rng,
            "/world" => Self::World,
            "/world/ai_context" => Self::WorldAiContext,
            "/world/settings" => Self::WorldSettings,
            "/cars" => Self::Cars,
            "/definitions" => Self::Definitions,
            "/world/extended_starting_grid" => Self::WorldExtendedStartingGrid,
            "/world/scenery_penalty" => Self::WorldSceneryPenalty,
            "/world/slipstream" => Self::WorldSlipstream,
            "/world/start_grid" => Self::WorldStartGrid,
            "/world/pit_traffic" => Self::WorldPitTraffic,
            "/world/blue_flags" => Self::WorldBlueFlags,
            "/drawing/base" => Self::DrawingBase,
            "/drawing/pixels" => Self::DrawingPixels,
            "/drawing/light" => Self::DrawingLight,
            "/drawing/dark" => Self::DrawingDark,
            "/drawing/depth" => Self::DrawingDepth,
            "/drawing/heights" => Self::DrawingHeights,
            "/world/heights" => Self::WorldHeights,
            "/objects" => Self::Objects,
            "/pits" => Self::Pits,
            "/rng/cursor" => Self::RngCursor,
            "/rng/table" => Self::RngTable,
            "/world/acceleration" => Self::WorldAcceleration,
            "/world/impact_accumulator" => Self::WorldImpactAccumulator,
            "/world/water_height" => Self::WorldWaterHeight,
            "/world/recovery" => Self::WorldRecovery,
            "/world/takeover" => Self::WorldTakeover,
            "/world/skill_randomisation" => Self::WorldSkillRandomisation,
            "/world/gr2_route" => Self::WorldGr2Route,
            "/world/gr2_drivers" => Self::WorldGr2Drivers,
            "/world/weather" => Self::WorldWeather,
            "/world/weather_seed" => Self::WorldWeatherSeed,
            "/world/weather_cycle_ticks" => Self::WorldWeatherCycleTicks,
            "/world/weather_race_cycles" => Self::WorldWeatherRaceCycles,
            "/world/wetness" => Self::WorldWetness,
            "/world/bollard_wheels" => Self::BollardWheels,
            "/world/scenery_penalty_ticks" => Self::SceneryPenaltyTicks,
            "/world/retired_at" => Self::RetiredAt,
            "/world/braking" => Self::Braking,
            "/world/tyres" => Self::Tyres,
            "/world/tyre_strategy" => Self::TyreStrategy,
            "/world/local_water_grid" => Self::WaterGrid,
            "/world/local_water_rain" => Self::WaterRain,
            "/world/local_water_contacts" => Self::WaterContacts,
            "/world/local_water_cells" => Self::WaterCells,
            "/world/hotlap" => Self::WorldHotlap,
            "/world/inactive_cars" => Self::WorldInactiveCars,
            "/world/counters" => Self::WorldCounters,
            "/world/material" => Self::WorldMaterial,
            "/world/particles" => Self::WorldParticles,
            "/world/limiter_lines" => Self::WorldLimiterLines,
            "/world/limiter_polygons" => Self::WorldLimiterPolygons,
            "/world/ai_racing" => Self::WorldAiRacing,
            "/world/ai_pit" => Self::WorldAiPit,
            "/world/participant_ids" => Self::WorldParticipantIds,
            "/world/ai_skills" => Self::WorldAiSkills,
            "/world/ai_applied" => Self::WorldAiApplied,
            "/drawing/camera" => Self::DrawingCamera,
            "/drawing/depth_axis" => Self::DrawingDepthAxis,
            "/drawing/horizontal" => Self::DrawingHorizontal,
            "/drawing/vertical" => Self::DrawingVertical,
            "/drawing/aspect" => Self::DrawingAspect,
            "/drawing/cell_size" => Self::DrawingCellSize,
            "/drawing/depth_scale" => Self::DrawingDepthScale,
            "/drawing/height" => Self::DrawingHeight,
            "/drawing/scale" => Self::DrawingScale,
            "/drawing/world_size" => Self::DrawingWorldSize,
            "/world/ai_entry" => Self::WorldAiEntry,
            "/world/ai_exit" => Self::WorldAiExit,
            "/world/ai_track_length" => Self::WorldAiTrackLength,
            "/world/ring" => Self::WorldRing,
            "/world/tick" => Self::WorldTick,
            "/world/player_count" => Self::WorldPlayerCount,
            "/world/ai_context/laps" => Self::WorldAiContextLaps,
            "/world/ai_context/leader_lap" => Self::WorldAiContextLeaderLap,
            "/world/ai_context/tick" => Self::WorldAiContextTick,
            "/world/settings/tyre_wear" => Self::WorldSettingsTyreWear,
            "/world/settings/fuel_use" => Self::WorldSettingsFuelUse,
            "/world/settings/damage" => Self::WorldSettingsDamage,
            "/world/settings/fuel_mass" => Self::WorldSettingsFuelMass,
            "/world/settings/car_collision_damage" => Self::WorldSettingsCarCollisionDamage,
            "/world/settings/scenery_collision_damage" => Self::WorldSettingsSceneryCollisionDamage,
            "/world/settings/terminal_damage" => Self::WorldSettingsTerminalDamage,
            _ => {
                let parts: Vec<_> = path.split('/').collect();
                match parts.as_slice() {
                    ["", "cars", i] => Self::Car(i.parse()?),
                    ["", "definitions", i] => Self::Definition(i.parse()?),
                    ["", "world", "participant_ids", i] => Self::Id(i.parse()?),
                    ["", "world", "ai_skills", i] => Self::Skill(i.parse()?),
                    ["", "world", "ai_applied", i] => Self::Applied(i.parse()?),
                    ["", "world", "ai_applied", i, "0"] => Self::Action(i.parse()?),
                    ["", "world", "ai_applied", i, "1"] => Self::Steering(i.parse()?),
                    _ => bail!("Unknown world field {path}"),
                }
            }
        })
    }
    fn append(&self, w: &World, out: &mut Vec<u8>) -> Result<()> {
        match *self {
            Self::Car(i) => out.extend_from_slice(&w.cars[i].state.raw),
            Self::Definition(i) => out.extend_from_slice(&w.cars[i].definition.raw),
            Self::Id(i) => out.extend_from_slice(w.ids[i].as_bytes()),
            Self::Skill(i) => {
                if let Some(n) = w.skills[i] {
                    integer(out, n)?;
                }
            }
            Self::Applied(i) => {
                if w.ai_applied[i].is_some() {
                    integer(out, 2)?;
                }
            }
            Self::Action(i) => integer(out, w.ai_applied[i].unwrap().0)?,
            Self::Steering(i) => out.extend(w.ai_applied[i].unwrap().1.to_le_bytes()),
            Self::WorldTakeover => out.extend(w.takeover.state_bytes()),
            Self::Root => {}
            Self::Drawing => {}
            Self::Rng => {}
            Self::World => {}
            Self::WorldAiContext => {}
            Self::WorldSettings => {}
            Self::Cars => {
                integer(out, w.cars.len())?;
            }
            Self::Definitions => {
                integer(out, w.cars.len())?;
            }
            Self::WorldExtendedStartingGrid => {
                integer(out, u8::from(w.extended_starting_grid))?;
            }
            Self::WorldSceneryPenalty => integer(out, w.scenery_penalty as u8)?,
            Self::WorldSlipstream => integer(out, w.slipstream as u8)?,
            Self::WorldStartGrid => {
                out.extend(w.start_grid.as_ref().unwrap().state_bytes());
            }
            Self::WorldPitTraffic => {
                out.extend(w.pit_traffic.as_ref().unwrap().state_bytes());
            }
            Self::WorldBlueFlags => {
                out.extend(w.blue_flags.as_ref().unwrap().state_bytes());
            }
            Self::DrawingBase => {
                for page in w.drawing.base.pages() {
                    out.extend_from_slice(page);
                }
            }
            Self::DrawingPixels => {
                for page in w.drawing.pixels.pages() {
                    out.extend_from_slice(page);
                }
            }
            Self::DrawingLight => {
                out.extend_from_slice(&w.drawing.light);
            }
            Self::DrawingDark => {
                out.extend_from_slice(&w.drawing.dark);
            }
            Self::DrawingDepth => {
                // Reserve once so this large raster is a contiguous endian
                // conversion, rather than millions of tiny Vec extensions.
                let start = out.len();
                out.resize(start + w.drawing.depth.len() * 2, 0);
                for (bytes, value) in out[start..]
                    .as_chunks_mut::<2>()
                    .0
                    .iter_mut()
                    .zip(w.drawing.depth.iter())
                {
                    *bytes = value.to_le_bytes();
                }
            }
            Self::DrawingHeights => {
                out.extend_from_slice(&w.heightmap.samples);
            }
            Self::WorldHeights => {
                out.extend_from_slice(&w.heightmap.samples);
            }
            Self::ObjectSlots(ref slots) => {
                for &slot in slots {
                    out.extend(w.objects[slot].raw);
                }
            }
            Self::Objects => {
                for v in w.objects.iter() {
                    out.extend(v.raw);
                }
            }
            Self::Pits => {
                for v in &w.pits {
                    out.extend(v.raw);
                }
            }
            Self::RngCursor => {
                integer(out, w.rng.cursor)?;
            }
            Self::RngTable => {
                floats(out, w.rng.table.iter());
            }
            Self::WorldAcceleration => {
                floats(out, w.acceleration.iter());
            }
            Self::WorldImpactAccumulator => {
                out.extend(w.impact.to_le_bytes());
            }
            Self::WorldWaterHeight => {
                out.extend(w.water.to_le_bytes());
            }
            Self::WorldRecovery => {
                out.extend(w.recovery.state_bytes());
            }
            Self::WorldSkillRandomisation => out.extend(w.skill_randomisation.state_bytes()),
            Self::WorldGr2Route => out.extend(w.gr2_ai.as_ref().unwrap().route_bytes()),
            Self::WorldGr2Drivers => out.extend(w.gr2_ai.as_ref().unwrap().state_bytes()),
            Self::WorldWeather => {
                out.extend(serde_json::to_vec(&w.weather)?);
            }
            Self::WaterGrid => out.extend(serde_json::to_vec(&w.local_water.grid)?),
            Self::WaterRain => out.extend(w.local_water.rain.to_le_bytes()),
            Self::WaterContacts => out.extend(w.local_water.contact_bytes()),
            Self::BollardWheels => out.extend_from_slice(&w.bollard_wheels),
            Self::SceneryPenaltyTicks => out.extend_from_slice(&w.scenery_penalty_ticks),
            Self::RetiredAt => out.extend(super::world::retired_at_bytes(&w.retired_at)),
            Self::Braking => out.extend_from_slice(&w.braking),
            Self::Tyres => out.extend(super::tyres::bytes(&w.tyres)),
            Self::TyreStrategy => out.extend(super::tyres::strategy_bytes(&w.tyre_strategy)),
            Self::WaterCells => {
                for page in w.local_water.cells.pages() {
                    out.extend_from_slice(page);
                }
            }
            Self::WorldWetness => {
                out.extend(w.wetness.to_le_bytes());
            }
            Self::WorldWeatherSeed => {
                out.extend(w.weather_seed.to_le_bytes());
            }
            Self::WorldWeatherCycleTicks => out.extend(w.weather_cycle_ticks.to_le_bytes()),
            Self::WorldWeatherRaceCycles => out.extend(w.weather_race_cycles.to_le_bytes()),
            Self::WorldHotlap => {
                out.push(1);
            }
            Self::WorldInactiveCars => out.extend(w.inactive_cars.to_le_bytes()),
            Self::WorldCounters => {
                out.extend_from_slice(&w.counters);
            }
            Self::WorldMaterial => {
                for page in w.material.pages() {
                    out.extend_from_slice(page);
                }
            }
            Self::WorldParticles => {
                for v in &w.particles {
                    out.extend(v.raw);
                }
            }
            Self::WorldLimiterLines => {
                floats(out, w.limiters.iter().flatten());
            }
            Self::WorldLimiterPolygons => out.extend(crate::pit_limits::bytes(&w.limiter_polygons)),
            Self::WorldAiRacing => {
                floats(out, w.ai_racing.iter().flatten());
            }
            Self::WorldAiPit => {
                floats(out, w.ai_pit.iter().flatten());
            }
            Self::WorldParticipantIds => {
                integer(out, w.ids.len())?;
            }
            Self::WorldAiSkills => {
                integer(out, w.skills.len())?;
            }
            Self::WorldAiApplied => {
                integer(out, w.ai_applied.len())?;
            }
            Self::DrawingCamera => {
                floats(out, w.drawing.camera.iter());
            }
            Self::DrawingDepthAxis => {
                floats(out, w.drawing.depth_axis.iter());
            }
            Self::DrawingHorizontal => {
                floats(out, w.drawing.horizontal.iter());
            }
            Self::DrawingVertical => {
                floats(out, w.drawing.vertical.iter());
            }
            Self::DrawingAspect => {
                out.extend(w.drawing.aspect.to_le_bytes());
            }
            Self::DrawingCellSize => {
                out.extend(w.drawing.cell.to_le_bytes());
            }
            Self::DrawingDepthScale => {
                out.extend(w.drawing.depth_scale.to_le_bytes());
            }
            Self::DrawingHeight => {
                out.extend(w.drawing.height.to_le_bytes());
            }
            Self::DrawingScale => {
                out.extend(w.drawing.scale.to_le_bytes());
            }
            Self::DrawingWorldSize => {
                out.extend(w.drawing.size.to_le_bytes());
            }
            Self::WorldAiEntry => {
                integer(out, w.ai_entry)?;
            }
            Self::WorldAiExit => {
                integer(out, w.ai_exit)?;
            }
            Self::WorldAiTrackLength => {
                integer(out, w.track_length)?;
            }
            Self::WorldRing => {
                integer(out, w.ring)?;
            }
            Self::WorldTick => {
                integer(out, w.tick)?;
            }
            Self::WorldPlayerCount => {
                integer(out, w.cars.len())?;
            }
            Self::WorldAiContextLaps => {
                integer(out, w.laps)?;
            }
            Self::WorldAiContextLeaderLap => {
                integer(out, w.leader_lap)?;
            }
            Self::WorldAiContextTick => {
                integer(out, w.ai_tick)?;
            }
            Self::WorldSettingsTyreWear => {
                integer(out, w.settings.tyre_wear)?;
            }
            Self::WorldSettingsFuelUse => {
                integer(out, w.settings.fuel_use)?;
            }
            Self::WorldSettingsDamage => {
                integer(out, w.settings.damage)?;
            }
            Self::WorldSettingsFuelMass => {
                integer(out, w.settings.fuel_mass)?;
            }
            Self::WorldSettingsCarCollisionDamage => {
                integer(out, w.settings.car_collision_damage)?;
            }
            Self::WorldSettingsSceneryCollisionDamage => {
                integer(out, w.settings.scenery_collision_damage)?;
            }
            Self::WorldSettingsTerminalDamage => {
                integer(out, u8::from(w.settings.terminal_damage))?;
            }
        }
        Ok(())
    }
}
