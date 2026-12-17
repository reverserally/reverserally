//! RRR v2.0: bounded observations, reversible deltas and indexed playback.
//! Playback never advances the simulation. Only explicit continuation does.
use crate::{
    physics::{records::*, world::World},
    reference::{Field, unhex},
};
use anyhow::{Context, Result, bail, ensure};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::VecDeque,
    fs::{self, File},
    io::{Cursor, Read, Seek, SeekFrom, Write},
    ops::Range,
    path::{Path, PathBuf},
    sync::{
        Arc,
        mpsc::{self, Receiver, SyncSender},
    },
    thread::{self, JoinHandle},
};

/// Diagnostic traces, rewind prefixes and continuations bind to the build
/// that wrote them. Viewing a trace accepts the same sources built for another
/// target; continuing one needs this exact build.
pub use crate::release::IDENTITY as COMPATIBILITY;
mod constants;
mod handoff;
pub use handoff::FinishedRecording;
use handoff::{ClosedRecording, StoredChunk};
#[cfg(test)]
mod export_tests;
pub mod history;
mod queue;
mod restore;
mod typed;
pub mod view;
pub use typed::{
    decode as decode_typed, decode_limited as decode_typed_limited, encode as encode_typed,
    encode_limited as encode_typed_limited,
};
pub mod rewind;
pub mod stored;
const LIMIT: usize = 64 * 1024 * 1024;
// Only the initial embedded assets scale with admitted scenery. Simulation
// states, transitions and all other chunks keep their existing 64 MiB bound.
// A 32-bit target cannot address the native maximum scenery payload.
const INIT_LIMIT: usize = crate::scenery_native::MAX_PRIMITIVES
    .saturating_mul(256)
    .saturating_add(LIMIT);
const INIT_NODES: usize = crate::scenery_native::MAX_PRIMITIVES * 24 + 8_000_000;
fn chunk_limit(kind: &[u8]) -> usize {
    if kind == b"INIT" { INIT_LIMIT } else { LIMIT }
}
const BATCH_TICKS: u32 = 100;
const MAGIC: &[u8; 8] = b"RRR\0\r\n\x1a\n";

pub fn named_path(directory: &Path, name: &str) -> Result<PathBuf> {
    ensure!(
        !name.is_empty() && name.len() <= 120,
        "Replay name is empty or too long"
    );
    ensure!(
        !name
            .chars()
            .any(|c| c.is_control() || "<>:\"/\\|?*".contains(c)),
        "Use a filename without path separators or <>:\"|?*"
    );
    ensure!(
        name == name.trim() && !name.ends_with('.'),
        "Names cannot start or end with spaces, or end with a dot"
    );
    let stem = if name.to_ascii_lowercase().ends_with(".rrr") {
        &name[..name.len() - 4]
    } else {
        name
    };
    ensure!(
        !stem.is_empty() && !stem.starts_with('.') && !stem.ends_with(['.', ' ']),
        "Enter a valid replay name"
    );
    let base = stem.split('.').next().unwrap().to_ascii_uppercase();
    ensure!(
        !stem.eq_ignore_ascii_case("autosave"),
        "Autosave is reserved; choose another replay name"
    );
    ensure!(
        !matches!(
            base.as_str(),
            "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$"
        ) && !["COM", "LPT"]
            .iter()
            .any(|prefix| base.strip_prefix(prefix).is_some_and(|n| matches!(
                n,
                "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "¹" | "²" | "³"
            ))),
        "That filename is reserved; choose another name"
    );
    Ok(directory.join(format!("{stem}.rrr")))
}

fn u32out(out: &mut Vec<u8>, n: usize) -> Result<()> {
    out.extend(u32::try_from(n)?.to_le_bytes());
    Ok(())
}
fn blob(out: &mut Vec<u8>, bytes: &[u8]) -> Result<()> {
    blob_within(out, bytes, LIMIT)
}
/// A blob within the bound of the value it belongs to: a recording header
/// may hold one larger than an ordinary value, such as a checkpoint.
fn blob_within(out: &mut Vec<u8>, bytes: &[u8], limit: usize) -> Result<()> {
    ensure!(bytes.len() <= limit, "Replay value too large");
    u32out(out, bytes.len())?;
    out.extend(bytes);
    Ok(())
}
fn number<const N: usize>(c: &mut Cursor<&[u8]>) -> Result<[u8; N]> {
    let mut b = [0; N];
    c.read_exact(&mut b)?;
    Ok(b)
}
fn count(c: &mut Cursor<&[u8]>) -> Result<usize> {
    Ok(u32::from_le_bytes(number(c)?) as usize)
}
fn slice<'a>(c: &mut Cursor<&'a [u8]>) -> Result<&'a [u8]> {
    slice_within(c, LIMIT)
}
/// A blob within the bound of the value it belongs to, as `blob_within`
/// writes it.
fn slice_within<'a>(c: &mut Cursor<&'a [u8]>, limit: usize) -> Result<&'a [u8]> {
    let n = count(c)?;
    ensure!(
        n <= limit && n <= c.get_ref().len().saturating_sub(c.position() as usize),
        "Invalid replay length"
    );
    let start = c.position() as usize;
    c.set_position((start + n) as u64);
    Ok(&c.get_ref()[start..start + n])
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Material {
    Full(Vec<u8>),
    /// A network or replay image's shared copy-on-write pages. A consumer that kept the
    /// previous pages compares only pages that are not the same allocation.
    Pages(crate::physics::paged::Paged<u8>),
    /// Reversible playback: the consumer must already display from_tick.
    Delta {
        from_tick: u64,
        changes: Vec<(usize, u8)>,
    },
}
/// Small mutable snapshot for the replay AI overlay. Static routes and car
/// definitions are retained by the viewer; no simulation world is restored.
pub struct Gr2DebugFrame {
    pub tick: u64,
    pub cars: Vec<CarRecord>,
    pub drivers: Vec<u8>,
}
pub struct Observation<R = Value> {
    pub local_water: crate::local_water::LocalWater,
    pub frame: crate::session::observation::Frame,
    pub race: R,
    pub scene: crate::session::scene::Scene,
    pub particles: crate::session::particles::Frame,
    pub material: Material,
    pub sound: SoundFrame,
}
pub struct SoundFrame {
    pub cars: Vec<Vehicle>,
    pub water: f32,
    pub cell: f32,
    pub impact: f32,
}
#[derive(Clone)]
pub struct Roster {
    ids: Vec<String>,
    definitions: Vec<Definition>,
}
impl Roster {
    fn from_header(header: &Value) -> Result<Option<Arc<Self>>> {
        if let Some(roster) = header.get("roster") {
            return Ok(Some(Arc::new(Self::parse(roster)?)));
        }
        checkpoint(header)?
            .map(|checkpoint| Self::from_drivers(&checkpoint.metadata.roster).map(Arc::new))
            .transpose()
    }
    /// A playback header's roster: each driver's ID and car record.
    pub fn parse(value: &Value) -> Result<Self> {
        #[derive(serde::Deserialize)]
        struct Row {
            id: String,
            #[serde(rename = "definition_hex", with = "crate::assets::hex_text")]
            definition: Vec<u8>,
        }
        let rows: Vec<Row> =
            serde_json::from_value(value.clone()).context("Invalid replay roster")?;
        Self::new(rows.into_iter().map(|row| (row.id, row.definition)))
    }
    pub fn from_drivers(roster: &[crate::session::Driver]) -> Result<Self> {
        Self::new(
            roster
                .iter()
                .map(|driver| (driver.id.clone(), driver.definition.clone())),
        )
    }
    fn new(rows: impl ExactSizeIterator<Item = (String, Vec<u8>)>) -> Result<Self> {
        ensure!(
            (1..=crate::physics::world::MAX_DRIVERS).contains(&rows.len()),
            "Invalid replay roster"
        );
        let mut ids = Vec::new();
        let mut definitions = Vec::new();
        for (id, definition) in rows {
            let definition = Definition::from_bytes(&definition)?;
            ensure!(
                definition.raw[0xbd] <= 10,
                "Wheel point layout exceeds car record"
            );
            ids.push(id);
            definitions.push(definition);
        }
        Ok(Self { ids, definitions })
    }
}
/// Diagnostic history carries active particles. Ordinary playback only
/// supplies the bursts which start on this tick.
pub use crate::session::particles::Particle as HistoryParticle;
/// Borrow the tick's terrain without flattening a reconstructed map per tick.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HistoryMaterial<'a> {
    Flat(&'a [u8]),
    Pages(&'a crate::physics::paged::Paged<u8>),
}
pub struct HistoryObservation<'a> {
    pub impacts: Option<view::ImpactFrame>,
    pub wheel_water: Vec<crate::local_water::WheelWater>,
    pub wetness: f32,
    pub cars: Vec<[f64; 25]>,
    pub material: HistoryMaterial<'a>,
    pub particles: Vec<HistoryParticle>,
}

pub fn sound_sample_path(directories: &[PathBuf], name: &str) -> PathBuf {
    let filename = format!("{name}.wav");
    directories
        .iter()
        .map(|p| p.join(&filename))
        .find(|p| p.is_file())
        .unwrap_or_else(|| {
            directories
                .first()
                .map_or_else(|| PathBuf::from(&filename), |p| p.join(&filename))
        })
}

/// Typed binary metadata. No JSON text or decimal floating point on disk.
pub fn encode_value(v: &Value) -> Result<Vec<u8>> {
    encode_value_limited(v, LIMIT)
}
fn encode_value_limited(v: &Value, limit: usize) -> Result<Vec<u8>> {
    encode_value_mode(v, limit, false)
}
fn encode_compact_event(v: &Value) -> Result<Vec<u8>> {
    encode_value_mode(v, LIMIT, true)
}
fn encode_value_mode(v: &Value, limit: usize, compact: bool) -> Result<Vec<u8>> {
    fn put(
        v: &Value,
        o: &mut Vec<u8>,
        depth: usize,
        hex: bool,
        limit: usize,
        compact: bool,
    ) -> Result<()> {
        ensure!(depth < 64 && o.len() <= limit, "Replay metadata limit");
        match v {
            Value::Null => o.push(0),
            Value::Bool(false) => o.push(1),
            Value::Bool(true) => o.push(2),
            Value::Number(n) => {
                if let Some(x) = n.as_u64() {
                    o.push(4);
                    o.extend(x.to_le_bytes());
                } else if let Some(x) = n.as_i64() {
                    o.push(3);
                    o.extend(x.to_le_bytes());
                } else {
                    let x = n.as_f64().context("Invalid number")?;
                    if compact && f64::from(x as f32).to_bits() == x.to_bits() {
                        o.push(10);
                        o.extend((x as f32).to_le_bytes());
                    } else {
                        o.push(5);
                        o.extend(x.to_le_bytes());
                    }
                }
            }
            Value::String(s) => {
                if hex {
                    o.push(9);
                    blob_within(o, &unhex(s)?, limit)?;
                } else {
                    o.push(6);
                    blob_within(o, s.as_bytes(), limit)?;
                }
            }
            Value::Array(a) => {
                o.push(7);
                u32out(o, a.len())?;
                for x in a {
                    put(x, o, depth + 1, hex, limit, compact)?;
                }
            }
            Value::Object(m) => {
                o.push(8);
                u32out(
                    o,
                    m.len() - usize::from(compact && depth == 0 && m.contains_key("race")),
                )?;
                for (k, x) in m {
                    if compact && depth == 0 && k == "race" {
                        continue;
                    }
                    blob(o, k.as_bytes())?;
                    put(
                        x,
                        o,
                        depth + 1,
                        k == "hex" || k.ends_with("_hex"),
                        limit,
                        compact,
                    )?;
                }
            }
        }
        Ok(())
    }
    let mut out = Vec::new();
    put(v, &mut out, 0, false, limit, compact)?;
    ensure!(out.len() <= limit, "Replay metadata limit");
    Ok(out)
}
pub fn decode_value(b: &[u8]) -> Result<Value> {
    decode_value_limited(b, LIMIT, 8_000_000)
}
fn decode_value_limited(b: &[u8], limit: usize, nodes: usize) -> Result<Value> {
    fn get(c: &mut Cursor<&[u8]>, depth: usize, budget: &mut usize, limit: usize) -> Result<Value> {
        let bytes = |c: &mut Cursor<&[u8]>| slice_within(c, limit).map(<[u8]>::to_vec);
        ensure!(depth < 64 && *budget > 0, "Replay metadata limit");
        *budget -= 1;
        Ok(match number::<1>(c)?[0] {
            0 => Value::Null,
            1 => json!(false),
            2 => json!(true),
            3 => json!(i64::from_le_bytes(number(c)?)),
            4 => json!(u64::from_le_bytes(number(c)?)),
            5 => {
                let x = f64::from_le_bytes(number(c)?);
                ensure!(x.is_finite(), "Nonfinite metadata");
                json!(x)
            }
            10 => {
                let x = f32::from_le_bytes(number(c)?);
                ensure!(x.is_finite(), "Nonfinite metadata");
                json!(f64::from(x))
            }
            6 => json!(String::from_utf8(bytes(c)?)?),
            9 => json!(crate::assets::hex(&bytes(c)?)),
            7 => {
                let n = count(c)?;
                ensure!(n <= *budget, "Replay array limit");
                let mut a = Vec::with_capacity(n.min(4096));
                for _ in 0..n {
                    a.push(get(c, depth + 1, budget, limit)?);
                }
                Value::Array(a)
            }
            8 => {
                let n = count(c)?;
                ensure!(n <= *budget, "Replay map limit");
                let mut m = serde_json::Map::new();
                for _ in 0..n {
                    let k = String::from_utf8(bytes(c)?)?;
                    ensure!(
                        k.len() <= 1024 && !m.contains_key(&k),
                        "Duplicate or oversized replay key"
                    );
                    m.insert(k, get(c, depth + 1, budget, limit)?);
                }
                Value::Object(m)
            }
            _ => bail!("Unknown binary value tag"),
        })
    }
    ensure!(b.len() <= limit, "Replay metadata limit");
    let mut c = Cursor::new(b);
    let v = get(&mut c, 0, &mut nodes.min(b.len()), limit)?;
    ensure!(c.position() == b.len() as u64, "Trailing binary metadata");
    Ok(v)
}

#[derive(Clone)]
pub struct Schema(
    Vec<(String, String)>,
    std::sync::Arc<std::sync::OnceLock<crate::physics::encoding::Plan>>,
    Arc<constants::Constants>,
);

/// Evidence submitted by live simulation, serialized on the recorder worker.
pub struct NativeEvent {
    pub input: Vec<[u8; 4]>,
    pub applied: crate::session::transport::Applied,
    pub pit_changed: bool,
    pub race: Option<Vec<history::PlayerGateEvent>>,
}

/// A playback recording retains applied controls, not controller memory or RNG writes.
pub struct PlaybackEvent {
    pub input: Vec<[u8; 4]>,
    pub ids: Arc<[String]>,
    pub decisions: Vec<Option<(i32, f64)>>,
    pub contacts: Vec<(usize, usize)>,
    pub recover: Vec<usize>,
    pub auto_recover: Vec<usize>,
    pub pit_changed: bool,
    pub race: Option<Vec<history::PlayerGateEvent>>,
}

pub enum PendingEvent {
    Diagnostic(Value),
    Native(Box<NativeEvent>),
    Playback(Box<PlaybackEvent>),
}
impl From<PlaybackEvent> for PendingEvent {
    fn from(value: PlaybackEvent) -> Self {
        Self::Playback(Box::new(value))
    }
}
impl From<Value> for PendingEvent {
    fn from(value: Value) -> Self {
        Self::Diagnostic(value)
    }
}
impl From<NativeEvent> for PendingEvent {
    fn from(value: NativeEvent) -> Self {
        Self::Native(Box::new(value))
    }
}
impl PendingEvent {
    fn into_parts(self) -> Result<(Value, Option<Vec<history::PlayerGateEvent>>)> {
        match self {
            Self::Playback(value) => {
                let decisions: serde_json::Map<_, _> = value
                    .ids
                    .iter()
                    .cloned()
                    .zip(value.decisions.iter().map(|d| {
                        d.map_or(
                            Value::Null,
                            |(action, steering)| json!({"action":action,"steering":steering}),
                        )
                    }))
                    .collect();
                let contacts: Vec<_> = value
                    .contacts
                    .iter()
                    .map(|&(a, b)| json!({"participants":[value.ids[a],value.ids[b]]}))
                    .collect();
                Ok((
                    json!({"input":value.input,"applied":{"decisions":decisions,"contacts":contacts,
                    "recover":value.recover.iter().map(|&i|&value.ids[i]).collect::<Vec<_>>(),
                    "auto_recover":value.auto_recover.iter().map(|&i|&value.ids[i]).collect::<Vec<_>>()},
                    "pit_changed":value.pit_changed}),
                    value.race,
                ))
            }
            Self::Diagnostic(mut value) => {
                let race = value
                    .as_object_mut()
                    .context("Invalid recording event")?
                    .remove("race")
                    .unwrap_or(Value::Null);
                Ok((value, serde_json::from_value(race)?))
            }
            Self::Native(value) => Ok((
                json!({"input":value.input,"applied":value.applied,
                "pit_changed":value.pit_changed}),
                value.race,
            )),
        }
    }
    fn allocated_bytes(&self) -> Result<usize> {
        let bytes = match self {
            Self::Playback(value) => {
                std::mem::size_of::<PlaybackEvent>()
                    + value.input.capacity() * 4
                    + value
                        .ids
                        .iter()
                        .map(|s| std::mem::size_of::<String>() + s.capacity())
                        .sum::<usize>()
                    + value.decisions.capacity() * std::mem::size_of::<Option<(i32, f64)>>()
                    + value.contacts.capacity() * std::mem::size_of::<(usize, usize)>()
                    + (value.recover.capacity() + value.auto_recover.capacity())
                        * std::mem::size_of::<usize>()
                    + value.race.as_ref().map_or(0, |v| {
                        v.capacity() * std::mem::size_of::<history::PlayerGateEvent>()
                            + v.iter().map(|e| e.player.capacity()).sum::<usize>()
                    })
            }
            Self::Diagnostic(value) => queue::diagnostic_bytes(value, 0)?,
            Self::Native(value) => {
                std::mem::size_of::<NativeEvent>()
                    + value.input.capacity() * 4
                    + value.applied.allocated_bytes()
                    + value.race.as_ref().map_or(0, |events| {
                        events.capacity() * std::mem::size_of::<history::PlayerGateEvent>()
                            + events.iter().map(|e| e.player.capacity()).sum::<usize>()
                    })
            }
        };
        bytes
            .checked_add(std::mem::size_of::<Self>())
            .context("Replay queue memory limit")
    }
}

impl Schema {
    #[cfg(not(target_arch = "wasm32"))]
    pub fn object_slots(&self) -> &[usize] {
        &self.2.slots
    }
    pub fn fields(&self) -> &[(String, String)] {
        &self.0
    }
    pub fn new(w: &World) -> Self {
        let mut fields: Vec<_> = w
            .field_views()
            .into_iter()
            .filter(|v| crate::physics::persistence::snapshot_mutable(&v.path))
            .map(|v| (v.path, v.layout))
            .collect();
        // Keep large fixed-size rasters before variable AI/particle/race data.
        // A growing recovery path must not relocate megabytes of unchanged
        // terrain and defeat page-identity checks in incremental capture.
        let terrain = |path: &str| {
            matches!(
                path,
                "/drawing/base"
                    | "/drawing/depth"
                    | "/drawing/pixels"
                    | "/world/local_water_cells"
                    | "/world/material"
            )
        };
        fields.sort_by(|a, b| terrain(&b.0).cmp(&terrain(&a.0)).then(a.0.cmp(&b.0)));
        Self(
            fields,
            Default::default(),
            Arc::new(constants::Constants::new(w)),
        )
    }
    pub fn value(&self) -> Value {
        json!({"fields": self.0, "constants": self.2.value()})
    }
    pub fn parse(v: &Value) -> Result<Self> {
        let rows: Vec<(String, String)> = serde_json::from_value(v["fields"].clone())?;
        ensure!(
            !rows.is_empty() && rows.len() <= 4096,
            "Invalid replay schema"
        );
        // The schema explicitly records payload order; uniqueness, rather
        // than lexical ordering, is the required decoding invariant.
        let paths: std::collections::BTreeSet<_> = rows.iter().map(|(path, _)| path).collect();
        ensure!(paths.len() == rows.len(), "Duplicate replay schema field");
        let constants = constants::Constants::parse(&v["constants"])?;
        ensure!(
            rows.iter()
                .all(|(p, _)| p == "/objects" || !constants.fields.contains_key(p)),
            "Duplicate constant and mutable field"
        );
        ensure!(
            !constants.fields.contains_key("/objects")
                || rows.iter().any(|(p, l)| p == "/objects" && l == "bytes"),
            "Missing mutable objects field"
        );
        Ok(Self(rows, Default::default(), Arc::new(constants)))
    }
    pub fn capture(&self, w: &World, race: &impl serde::Serialize) -> Result<Vec<u8>> {
        if self.is_view() {
            return self.capture_view(w, &crate::session::observation::Frame::from_world(w)?, race);
        }
        self.capture_into(w, race, Vec::with_capacity(1_400_000))
    }
    pub fn capture_into(
        &self,
        w: &World,
        race: &impl serde::Serialize,
        mut out: Vec<u8>,
    ) -> Result<Vec<u8>> {
        if self.is_view() {
            return self.capture_view(w, &crate::session::observation::Frame::from_world(w)?, race);
        }
        if self.1.get().is_none() {
            let plan = crate::physics::encoding::Plan::recording(
                &self.0,
                w,
                &self.2.fields,
                &self.2.slots,
            )?;
            let _ = self.1.set(plan);
        }
        out.clear();
        self.1.get().unwrap().append(w, &mut out)?;
        blob(&mut out, &encode_typed(race)?)?;
        Ok(out)
    }
    fn capture_patch(
        &self,
        w: &World,
        race: &impl serde::Serialize,
        before: &[u8],
        cache: Option<&crate::physics::encoding::TerrainCache>,
    ) -> Result<(Vec<u8>, crate::physics::encoding::TerrainCache)> {
        if self.1.get().is_none() {
            let _ = self.1.set(crate::physics::encoding::Plan::recording(
                &self.0,
                w,
                &self.2.fields,
                &self.2.slots,
            )?);
        }
        let mut patch = rewind::PatchBuilder::new(before);
        let terrain = {
            #[cfg(feature = "ai-profile")]
            let _scope = crate::ai_profile::CpuScope::new("history_state_patch");
            self.1
                .get()
                .unwrap()
                .patch_incremental(w, cache, &mut patch)?
        };
        let race = {
            #[cfg(feature = "ai-profile")]
            let _scope = crate::ai_profile::CpuScope::new("history_race_encode");
            encode_typed(race)?
        };
        patch.write(&u32::try_from(race.len())?.to_le_bytes())?;
        patch.write(&race)?;
        Ok((patch.finish()?, terrain))
    }
    pub fn decode(&self, image: &[u8]) -> Result<(Vec<Field>, Value)> {
        let (fields, race) = self.decode_binary(image)?;
        Ok((
            fields
                .into_iter()
                .map(|(path, b)| Field {
                    path,
                    layout: b.layout,
                    hex: crate::assets::hex(&b.data),
                })
                .collect(),
            race,
        ))
    }
    pub fn decode_binary(&self, image: &[u8]) -> Result<(crate::reference::World, Value)> {
        let (fields, race) = restore::fields(&self.0, image)?;
        let mut complete = self.2.fields.clone();
        if let Some(heights) = complete.get("/world/heights") {
            complete.insert("/drawing/heights".into(), heights.clone());
        }
        for (path, field) in fields {
            let data = if path == "/objects" {
                complete.remove(&path);
                self.2
                    .objects(&field.data)?
                    .iter()
                    .flat_map(|o| o.raw)
                    .collect()
            } else {
                field.data.into_owned()
            };
            ensure!(
                complete
                    .insert(
                        path,
                        crate::reference::Bytes {
                            layout: field.layout,
                            data
                        }
                    )
                    .is_none(),
                "Duplicate image field"
            );
        }
        Ok((complete, race))
    }

    /// Restore only changing fields into a world whose session identity matches
    /// this schema. Parsed schemas pay full identity validation once; retained
    /// live schemas normally validate large immutable data by shared identity.
    pub fn restore_world(
        &self,
        template: &World,
        image: &[u8],
        timed: bool,
    ) -> Result<(World, Value)> {
        self.restore_world_with_race(template, image, timed, decode_value)
    }
    pub(crate) fn restore_world_with_race<'a, R>(
        &self,
        template: &World,
        image: &'a [u8],
        timed: bool,
        decode_race: impl FnOnce(&'a [u8]) -> Result<R>,
    ) -> Result<(World, R)> {
        self.restore_world_rasters(template, image, None, timed, decode_race)
    }
    /// An image whose raster fields are empty, restored with the given shared
    /// raster pages instead.
    pub(crate) fn restore_world_paged<'a, R>(
        &self,
        template: &World,
        image: &'a [u8],
        rasters: &crate::physics::rasters::Rasters,
        timed: bool,
        decode_race: impl FnOnce(&'a [u8]) -> Result<R>,
    ) -> Result<(World, R)> {
        self.restore_world_rasters(template, image, Some(rasters), timed, decode_race)
    }
    fn restore_world_rasters<'a, R>(
        &self,
        template: &World,
        image: &'a [u8],
        rasters: Option<&crate::physics::rasters::Rasters>,
        timed: bool,
        decode_race: impl FnOnce(&'a [u8]) -> Result<R>,
    ) -> Result<(World, R)> {
        if self.1.get().is_none() {
            let _ = self.1.set(crate::physics::encoding::Plan::recording(
                &self.0,
                template,
                &self.2.fields,
                &self.2.slots,
            )?);
        }
        self.1.get().unwrap().validate(template)?;
        let (fields, race) = restore::fields_with_race(&self.0, image, decode_race)?;
        let mut timed_template;
        let template = if timed {
            let field = fields
                .get("/world/ai_context/laps")
                .context("Missing timed AI horizon")?;
            timed_template = template.clone();
            timed_template.laps = std::str::from_utf8(&field.data)?.parse()?;
            ensure!(timed_template.laps > 0, "Invalid timed AI horizon");
            &timed_template
        } else {
            template
        };
        let world = match rasters {
            Some(rasters) => crate::physics::persistence::restore_recorded_paged(
                template,
                fields,
                &self.2.slots,
                rasters,
            )?,
            None => crate::physics::persistence::restore_recorded(template, fields, &self.2.slots)?,
        };
        Ok((world, race))
    }

    pub fn observe_gr2_debug(&self, image: &[u8], car_count: usize) -> Result<Gr2DebugFrame> {
        ensure!(
            (1..=crate::physics::world::MAX_DRIVERS).contains(&car_count),
            "Invalid debug roster"
        );
        let mut cursor = Cursor::new(image);
        let mut cars = vec![None; car_count];
        let mut tick = None;
        let mut drivers = None;
        for (path, _) in &self.0 {
            // Borrow and skip unrelated fields, including large terrain buffers.
            let data = slice(&mut cursor)?;
            if path == "/world/tick" {
                let value = i64::from_le_bytes(data.try_into()?);
                ensure!(value >= 0, "Invalid recorded debug tick");
                tick = Some(value as u64);
            } else if path == "/world/gr2_drivers" {
                drivers = Some(data.to_vec());
            } else if let Some(slot) = path.strip_prefix("/cars/") {
                let slot: usize = slot.parse()?;
                ensure!(
                    slot < car_count && cars[slot].is_none(),
                    "Invalid recorded debug car slot"
                );
                cars[slot] = Some(CarRecord::from_bytes(data)?);
            }
        }
        // Validate the final block framing without decoding unrelated race data.
        slice(&mut cursor)?;
        ensure!(
            cursor.position() == image.len() as u64,
            "Trailing state data"
        );
        Ok(Gr2DebugFrame {
            tick: tick.context("Missing recorded debug tick")?,
            cars: cars
                .into_iter()
                .map(|car| car.context("Missing recorded debug car"))
                .collect::<Result<_>>()?,
            drivers: drivers.context("Missing recorded GR2 drivers")?,
        })
    }
    pub fn observe(
        &self,
        image: &[u8],
        roster: &Value,
        tick: u64,
        generation: u64,
    ) -> Result<Observation> {
        self.observe_cached(image, &Roster::parse(roster)?, tick, generation)
    }
    fn material_span(&self, image: &[u8]) -> Result<Option<Range<usize>>> {
        if !self.0.iter().any(|(path, _)| path == "/world/material") {
            return Ok(None);
        }
        let mut cursor = Cursor::new(image);
        for (path, _) in &self.0 {
            let start = cursor.position() as usize + 4;
            let data = slice(&mut cursor)?;
            if path == "/world/material" {
                ensure!(
                    crate::terrain_data::valid_surface_len(data.len()),
                    "Invalid recorded material shape"
                );
                return Ok(Some(start..cursor.position() as usize));
            }
        }
        Ok(None)
    }
    pub fn observe_cached(
        &self,
        image: &[u8],
        roster: &Roster,
        tick: u64,
        generation: u64,
    ) -> Result<Observation> {
        self.observe_material(image, roster, tick, generation, None)
    }
    /// Decode race state directly into the consumer's type, without a JSON tree.
    pub fn observe_typed<R: serde::de::DeserializeOwned>(
        &self,
        image: &[u8],
        roster: &Roster,
        tick: u64,
        generation: u64,
    ) -> Result<Observation<R>> {
        self.observe_material(image, roster, tick, generation, None)
    }
    /// An image whose raster fields are empty, observed with shared raster
    /// pages. The observation keeps the material pages instead of a copy.
    pub fn observe_paged<R: serde::de::DeserializeOwned>(
        &self,
        image: &[u8],
        rasters: &crate::physics::rasters::Rasters,
        roster: &Roster,
        tick: u64,
        generation: u64,
    ) -> Result<Observation<R>> {
        ensure!(!self.is_view(), "Replay views have no shared rasters");
        self.observe_fields(image, roster, tick, generation, None, Some(rasters))
    }
    fn observe_material<R: serde::de::DeserializeOwned>(
        &self,
        image: &[u8],
        roster: &Roster,
        tick: u64,
        generation: u64,
        delta: Option<Material>,
    ) -> Result<Observation<R>> {
        if self.is_view() {
            return self.observe_view(image, roster, tick, generation, delta);
        }
        self.observe_fields(image, roster, tick, generation, delta, None)
    }
    fn observe_fields<R: serde::de::DeserializeOwned>(
        &self,
        image: &[u8],
        roster: &Roster,
        tick: u64,
        generation: u64,
        delta: Option<Material>,
        rasters: Option<&crate::physics::rasters::Rasters>,
    ) -> Result<Observation<R>> {
        // Read only the observation fields; never construct or advance a World.
        let mut c = Cursor::new(image);
        let mut selected: std::collections::BTreeMap<_, _> = self
            .2
            .fields
            .iter()
            .map(|(p, b)| (p.as_str(), b.data.as_slice()))
            .collect();
        for (p, _) in &self.0 {
            let b = slice(&mut c)?;
            if p.starts_with("/cars/")
                || p == "/world/start_grid"
                || p == "/world/pit_traffic"
                || p == "/world/blue_flags"
                || p == "/world/recovery"
                || p == "/world/takeover"
                || p == "/world/wetness"
                || p == "/world/braking"
                || p == "/world/tyres"
                || p.starts_with("/world/local_water_")
                || p == "/drawing/world_size"
                || matches!(
                    p.as_str(),
                    "/pits"
                        | "/objects"
                        | "/world/particles"
                        | "/world/material"
                        | "/world/tick"
                        | "/world/water_height"
                        | "/world/impact_accumulator"
                        | "/drawing/cell_size"
                )
            {
                selected.insert(p.as_str(), b);
            }
        }
        let race = decode_typed(slice(&mut c)?)?;
        ensure!(c.position() == image.len() as u64, "Trailing state data");
        let get = |p: &str| {
            selected
                .get(p)
                .copied()
                .with_context(|| format!("Missing recorded field {p}"))
        };
        let mut cars = Vec::new();
        for (i, definition) in roster.definitions.iter().enumerate() {
            cars.push(Vehicle {
                state: CarRecord::from_bytes(get(&format!("/cars/{i}"))?)?,
                definition: definition.clone(),
            });
        }
        let raw = get("/pits")?;
        ensure!(
            raw.len() % 392 == 0 && raw.len() / 392 <= 255,
            "Invalid recorded pits"
        );
        let pits = raw
            .as_chunks::<392>()
            .0
            .iter()
            .map(|b| PitRecord::from_bytes(b))
            .collect::<Result<Vec<_>>>()?;
        let objects = self.2.objects(get("/objects")?)?;
        let raw = get("/world/particles")?;
        ensure!(raw.len() == 256 * 28, "Invalid particle pool");
        let particles = raw
            .as_chunks::<28>()
            .0
            .iter()
            .map(|b| ParticleRecord::from_bytes(b))
            .collect::<Result<Vec<_>>>()?;
        let source_tick = i64::from_le_bytes(get("/world/tick")?.try_into()?);
        ensure!(source_tick >= 0, "Invalid source tick");
        let mut frame =
            crate::session::observation::Frame::from_records(&cars, &pits, source_tick as u64)?;
        let braking = get("/world/braking")?;
        ensure!(
            braking.len() == cars.len() && braking.iter().all(|v| *v <= 1),
            "Invalid recorded brake demand"
        );
        for (slot, &braking) in braking.iter().enumerate() {
            frame.braking[slot] = braking != 0;
        }
        let mut tyres = vec![crate::physics::tyres::State::default(); cars.len()];
        crate::physics::tyres::restore(&mut tyres, get("/world/tyres")?)?;
        for (slot, tyres) in tyres.iter().enumerate() {
            frame.consumables[slot].wet_tyres = tyres.wet;
        }
        let weather = self
            .2
            .weather
            .as_ref()
            .context("Missing admitted weather")?;
        let schedule = crate::weather::Schedule::new(
            u32::from_le_bytes(get("/world/weather_seed")?.try_into()?),
            u64::from_le_bytes(get("/world/weather_cycle_ticks")?.try_into()?),
            u32::from_le_bytes(get("/world/weather_race_cycles")?.try_into()?),
        );
        frame.weather = weather.sample(
            source_tick as u64,
            f32::from_le_bytes(get("/world/wetness")?.try_into()?),
            schedule,
        );
        frame.weather.validate()?;
        let grid = self
            .2
            .water_grid
            .as_ref()
            .context("Missing admitted water grid")?
            .clone();
        let world_size = f32::from_le_bytes(get("/drawing/world_size")?.try_into()?);
        let local_water = if let Some(rasters) = rasters {
            ensure!(
                get("/world/material")?.is_empty() && get("/world/local_water_cells")?.is_empty(),
                "Raster bytes beside shared pages"
            );
            let water = crate::local_water::LocalWater::from_grid_paged(
                grid,
                rasters.water(),
                get("/world/local_water_rain")?,
                get("/world/local_water_contacts")?,
            )?;
            let material = rasters.material();
            ensure!(
                crate::terrain_data::valid_surface_len(material.len()),
                "Invalid recorded material shape"
            );
            for (slot, car) in cars.iter().enumerate() {
                frame.wheel_water[slot] = water.wheels(
                    car,
                    slot,
                    (material, material.len().isqrt()),
                    world_size,
                    frame.weather.wetness,
                );
            }
            water
        } else {
            let water = crate::local_water::LocalWater::from_grid_state(
                grid,
                get("/world/local_water_cells")?,
                get("/world/local_water_rain")?,
                get("/world/local_water_contacts")?,
            )?;
            let material = get("/world/material")?;
            ensure!(
                crate::terrain_data::valid_surface_len(material.len()),
                "Invalid recorded material shape"
            );
            for (slot, car) in cars.iter().enumerate() {
                frame.wheel_water[slot] = water.wheels(
                    car,
                    slot,
                    (material, material.len().isqrt()),
                    world_size,
                    frame.weather.wetness,
                );
            }
            water
        };
        if let Some(raw) = selected.get("/world/start_grid") {
            let grid = crate::physics::start_grid::StartGrid::from_state_bytes(raw)?;
            ensure!(
                grid.ghost.len() == roster.ids.len() && grid.released <= roster.ids.len(),
                "Invalid recorded departure state"
            );
            grid.validate_recorded_order(roster.ids.len())?;
            grid.validate(&grid, source_tick as u64)?;
            frame.departures(&grid);
        }
        if let Some(raw) = selected.get("/world/pit_traffic") {
            let traffic = crate::physics::pit_traffic::PitTraffic::from_state_bytes(raw)?;
            traffic.validate(roster.ids.len(), &pits)?;
            traffic.validate_cars(&cars, &pits)?;
            traffic.validate_tick(source_tick as u64)?;
            frame.pit_traffic(&traffic);
        }
        if let Some(raw) = selected.get("/world/blue_flags") {
            frame.blue_flags(&crate::physics::blue_flags::BlueFlags::from_state_bytes(
                raw,
                roster.ids.len(),
            )?);
        }
        let recovery =
            crate::physics::recovery::Recovery::from_state_bytes(get("/world/recovery")?)?;
        recovery.validate_state(roster.ids.len(), source_tick as u64)?;
        frame.recovery(&recovery, source_tick as u64);
        frame.takeover(&crate::physics::takeover::Takeover::from_state_bytes(
            get("/world/takeover")?,
            roster.ids.len(),
            source_tick as u64,
        )?);
        frame.tyre_choices(
            &tyres,
            crate::physics::tyres::show_choice_by_default(
                frame.weather.wetness,
                *weather,
                source_tick as u64,
                schedule,
            ),
        );
        let material = get("/world/material")?;
        let material = if let Some(rasters) = rasters {
            Material::Pages(rasters.material().clone())
        } else if let Some(Material::Delta { from_tick, changes }) = delta {
            ensure!(
                tick.abs_diff(from_tick) == 1,
                "Discontinuous recorded material"
            );
            let mut previous = None;
            for &(index, value) in &changes {
                ensure!(
                    index < material.len()
                        && value < 48
                        && material[index] == value
                        && previous.is_none_or(|old| old < index),
                    "Invalid recorded material change"
                );
                previous = Some(index);
            }
            Material::Delta { from_tick, changes }
        } else {
            ensure!(
                material.iter().all(|&value| value < 48),
                "Invalid recorded material"
            );
            Material::Full(material.to_vec())
        };
        let scene =
            crate::session::scene::Scene::from_records(objects.iter(), &pits, generation, tick);
        scene.validate(generation, tick)?;
        let particles =
            crate::session::particles::Frame::from_records(&particles, generation, tick);
        particles.validate(generation, tick)?;
        let float = |p: &str| -> Result<f32> {
            let x = f32::from_le_bytes(get(p)?.try_into()?);
            ensure!(x.is_finite(), "Invalid recorded sound field");
            Ok(x)
        };
        let sound = SoundFrame {
            cars,
            water: float("/world/water_height")?,
            cell: float("/drawing/cell_size")?,
            impact: float("/world/impact_accumulator")?,
        };
        ensure!(sound.cell > 0., "Invalid recorded cell size");
        Ok(Observation {
            local_water,
            material,
            sound,
            frame,
            race,
            scene,
            particles,
        })
    }
    /// Borrow the material image and decode only read-only effects inputs.
    pub fn observe_history<'a>(
        &'a self,
        image: &'a [u8],
        roster: &Roster,
    ) -> Result<HistoryObservation<'a>> {
        self.observe_history_material(image, roster, false)
    }

    fn observe_history_material<'a>(
        &'a self,
        image: &'a [u8],
        roster: &Roster,
        material_validated: bool,
    ) -> Result<HistoryObservation<'a>> {
        if self.is_view() {
            return self.view_history(image, roster);
        }
        let mut cursor = Cursor::new(image);
        let mut fields: std::collections::BTreeMap<_, _> = self
            .2
            .fields
            .iter()
            .map(|(p, b)| (p.as_str(), b.data.as_slice()))
            .collect();
        for (path, _) in &self.0 {
            fields.insert(path.as_str(), slice(&mut cursor)?);
        }
        slice(&mut cursor)?; // Race state is irrelevant to presentation history.
        ensure!(
            cursor.position() == image.len() as u64,
            "Trailing state data"
        );
        let get = |path: &str| {
            fields
                .get(path)
                .copied()
                .with_context(|| format!("Missing recorded field {path}"))
        };
        let source_tick = i64::from_le_bytes(get("/world/tick")?.try_into()?);
        ensure!(source_tick >= 0, "Invalid source tick");
        let cars = roster
            .definitions
            .iter()
            .enumerate()
            .map(|(i, definition)| {
                crate::session::telemetry(
                    &Vehicle {
                        state: CarRecord::from_bytes(get(&format!("/cars/{i}"))?)?,
                        definition: definition.clone(),
                    },
                    source_tick as u64,
                )
            })
            .collect::<Result<Vec<_>>>()?;
        let material = get("/world/material")?;
        ensure!(
            crate::terrain_data::valid_surface_len(material.len())
                && (material_validated || material.iter().all(|v| *v < 48)),
            "Invalid recorded material"
        );
        let raw = get("/world/particles")?;
        ensure!(raw.len() == 256 * 28, "Invalid particle pool");
        let particles = raw
            .as_chunks::<28>()
            .0
            .iter()
            .enumerate()
            .filter(|(_, b)| b[1] != 0)
            .map(|(i, b)| {
                let p = ParticleRecord::from_bytes(b)?;
                let position = p.vec(4).map(f64::from);
                let velocity = p.vec(16).map(f64::from);
                ensure!(
                    p.raw[0] <= 8 && position.iter().chain(&velocity).all(|v| v.is_finite()),
                    "Invalid recorded particle"
                );
                Ok(HistoryParticle {
                    slot: i as u16,
                    kind: p.raw[0],
                    remaining: p.raw[1],
                    position,
                    velocity,
                })
            })
            .collect::<Result<Vec<_>>>()?;
        let local_water = crate::local_water::LocalWater::from_state(
            get("/world/local_water_grid")?,
            get("/world/local_water_cells")?,
            get("/world/local_water_rain")?,
            get("/world/local_water_contacts")?,
        )?;
        let wetness = f32::from_le_bytes(get("/world/wetness")?.try_into()?);
        let size = f32::from_le_bytes(get("/drawing/world_size")?.try_into()?);
        let wheel_water = roster
            .definitions
            .iter()
            .enumerate()
            .map(|(slot, definition)| {
                let car = Vehicle {
                    state: CarRecord::from_bytes(get(&format!("/cars/{slot}"))?)?,
                    definition: definition.clone(),
                };
                Ok(local_water.wheels(
                    &car,
                    slot,
                    (material, material.len().isqrt()),
                    size,
                    wetness,
                ))
            })
            .collect::<Result<Vec<_>>>()?;
        Ok(HistoryObservation {
            impacts: None,
            wheel_water,
            wetness: f32::from_le_bytes(get("/world/wetness")?.try_into()?),
            cars,
            material: HistoryMaterial::Flat(material),
            particles,
        })
    }
}

fn delta(before: &[u8], after: &[u8]) -> Result<Vec<u8>> {
    let mut out = Vec::new();
    u32out(&mut out, after.len())?;
    let mut i = 0;
    while i < after.len() {
        if i + 64 <= before.len().min(after.len()) && before[i..i + 64] == after[i..i + 64] {
            i += 64;
            continue;
        }
        if before.get(i) == Some(&after[i]) {
            i += 1;
            continue;
        }
        let start = i;
        i += 1;
        let mut last = i;
        while i < after.len() {
            if before.get(i) != Some(&after[i]) {
                last = i + 1;
            }
            if i.saturating_sub(last) > 12 {
                break;
            }
            i += 1;
        }
        i = last;
        u32out(&mut out, start)?;
        blob(&mut out, &after[start..i])?;
    }
    Ok(out)
}
fn apply(before: &mut Vec<u8>, patch: &[u8]) -> Result<()> {
    let mut c = Cursor::new(patch);
    let n = count(&mut c)?;
    ensure!(n <= LIMIT, "State exceeds replay limit");
    // Validate the entire patch before modifying anything. Borrowed spans avoid
    // copying the 1.3 MiB world and allocating each replacement for every tick.
    let mut end = 0;
    while c.position() < patch.len() as u64 {
        let start = count(&mut c)?;
        let b = slice(&mut c)?;
        ensure!(
            !b.is_empty() && start >= end && start <= n && b.len() <= n - start,
            "Invalid replay patch"
        );
        end = start + b.len();
    }
    before.resize(n, 0);
    c.set_position(4);
    while c.position() < patch.len() as u64 {
        let start = count(&mut c)?;
        let b = slice(&mut c)?;
        before[start..start + b.len()].copy_from_slice(b);
    }
    Ok(())
}

struct ChunkWriter {
    file: File,
    sequence: u32,
    bookmarks: Vec<u64>,
    contact: bool,
    entries: Vec<Entry>,
    startup: Vec<StoredChunk>,
}
fn create_recording(path: &Path) -> Result<File> {
    ensure!(!path.exists(), "Replay destination already exists");
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    Ok(File::options()
        .write(true)
        .read(true)
        .create_new(true)
        .open(path.with_extension("rrr.partial"))?)
}
fn publish_recording(path: &Path) -> Result<()> {
    let partial = path.with_extension("rrr.partial");
    fs::hard_link(&partial, path).context("Cannot publish replay without overwriting")?;
    fs::remove_file(partial)?;
    Ok(())
}
fn is_autosave(path: &Path) -> bool {
    path.file_name()
        .is_some_and(|name| name.to_string_lossy().eq_ignore_ascii_case("autosave.rrr"))
}
fn preserve_interrupted_autosave(path: &Path) -> Result<()> {
    let partial = path.with_extension("rrr.partial");
    if !partial.exists() {
        return Ok(());
    }
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)?
        .as_nanos();
    let parent = path.parent().context("Missing autosave directory")?;
    for suffix in 0..100 {
        let recovered = parent.join(format!("interrupted-autosave-{stamp}-{suffix}.rrr.partial"));
        match fs::hard_link(&partial, &recovered) {
            Ok(()) => {
                fs::remove_file(&partial)?;
                return Ok(());
            }
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(error).context("Cannot preserve interrupted autosave"),
        }
    }
    bail!("Cannot allocate an interrupted autosave name")
}
impl ChunkWriter {
    fn complete(
        &mut self,
        tick: u64,
        index: &[Value],
        reason: &str,
        image: &[u8],
        history: &history::History,
    ) -> Result<()> {
        let index = json!({"keyframes":index,"bookmarks":self.bookmarks});
        let ix = self.chunk(b"INDX", tick, 0, &encode_value(&index)?)?;
        let done = self.chunk(
            b"DONE",
            tick,
            0,
            &encode_value(&json!({
                "ticks":tick, "reason":reason, "state_sha256":crate::assets::sha256(image), "history_sha256":crate::assets::sha256(&encode_typed(history)?)
            }))?,
        )?;
        let length = self.file.stream_position()? + 32;
        self.file.write_all(b"RRREND01")?;
        self.file.write_all(&ix.to_le_bytes())?;
        self.file.write_all(&done.to_le_bytes())?;
        self.file.write_all(&length.to_le_bytes())?;
        self.file.sync_all()?;
        Ok(())
    }
    fn snapshot(
        &mut self,
        path: &Path,
        tick: u64,
        index: &[Value],
        image: &[u8],
        history: &history::History,
    ) -> Result<()> {
        ensure!(
            !is_autosave(path),
            "Autosave is reserved; choose another replay name"
        );
        let mut file = create_recording(path)?;
        self.file.flush()?;
        let end = self.file.stream_position()?;
        self.file.rewind()?;
        let copied = std::io::copy(&mut (&mut self.file).take(end), &mut file);
        // Always restore the live writer, even after a failed destination write.
        self.file.seek(SeekFrom::Start(end))?;
        ensure!(copied? == end, "Incomplete replay snapshot");
        let mut snapshot = Self {
            file,
            sequence: self.sequence,
            bookmarks: self.bookmarks.clone(),
            contact: self.contact,
            entries: self.entries.clone(),
            startup: self.startup.clone(),
        };
        snapshot.complete(tick, index, "manual save", image, history)?;
        drop(snapshot);
        publish_recording(path)
    }
    fn chunk(&mut self, kind: &[u8; 4], tick: u64, count: u32, data: &[u8]) -> Result<u64> {
        ensure!(data.len() <= chunk_limit(kind), "Replay chunk limit");
        let compressed = {
            #[cfg(feature = "ai-profile")]
            let _scope = crate::ai_profile::RecordingScope::new(tick, "compression");
            compress_chunk(data)?
        };
        #[cfg(feature = "ai-profile")]
        let _scope = crate::ai_profile::RecordingScope::new(tick, "checksum_write");
        let (codec, stored) = if compressed.len() < data.len() {
            (3, compressed.as_slice())
        } else {
            (0, data)
        };
        let mut h = Vec::with_capacity(72);
        h.extend(kind);
        h.extend(chunk_version(kind).to_le_bytes());
        h.push(codec);
        h.push(1);
        h.extend(self.sequence.to_le_bytes());
        h.extend(count.to_le_bytes());
        h.extend(tick.to_le_bytes());
        h.extend((stored.len() as u64).to_le_bytes());
        h.extend((data.len() as u64).to_le_bytes());
        let mut hash = Sha256::new();
        hash.update(&h);
        hash.update(data);
        h.extend(hash.finalize());
        let offset = self.file.stream_position()?;
        self.file.write_all(&h)?;
        self.file.write_all(stored)?;
        if self.sequence < 2 {
            self.startup
                .push(StoredChunk::new(offset, h.as_slice().try_into()?, stored));
        }
        self.entries.push(Entry {
            offset,
            kind: *kind,
            tick,
            sequence: self.sequence,
            count,
        });
        self.sequence = self
            .sequence
            .checked_add(1)
            .context("Replay sequence overflow")?;
        Ok(offset)
    }
}
enum Message {
    Frame(queue::Frame),
    Finish(String, Option<SyncSender<ClosedRecording>>),
    Save(PathBuf, SyncSender<Result<()>>),
    View(SyncSender<Result<Reader>>),
    #[cfg(test)]
    Barrier(SyncSender<()>, std::sync::Mutex<Receiver<()>>),
}
/// One reversible patch shared by recording and rewind, without a new full image.
pub struct Captured {
    before: crate::physics::shared::Shared<Vec<u8>>,
    // Private lineage tokens prove that independently owned images have received
    // the same transitions. They avoid comparing the entire terrain each tick.
    // Seeks and independently captured worlds invalidate the history's token.
    base: Arc<()>,
    next: Arc<()>,
    patch: Arc<Vec<u8>>,
    terrain: Option<Arc<crate::physics::encoding::TerrainCache>>,
}
impl Captured {
    fn new(before: crate::physics::shared::Shared<Vec<u8>>, image: Vec<u8>) -> Result<Self> {
        let patch = Arc::new(rewind::xor_patch(&before, &image)?);
        Ok(Self {
            before,
            base: Arc::new(()),
            next: Arc::new(()),
            patch,
            terrain: None,
        })
    }
    fn matches(&self, image: &crate::physics::shared::Shared<Vec<u8>>, identity: &Arc<()>) -> bool {
        Arc::ptr_eq(&self.base, identity) || self.before.ptr_eq(image) || self.before == *image
    }
}
pub struct Writer {
    header: CachedHeader,
    sender: Option<SyncSender<Message>>,
    thread: Option<JoinHandle<Result<()>>>,
    pub path: PathBuf,
    // A persistent lock file prevents another process from treating a live partial as stale.
    _lock: Option<File>,
    previous: crate::physics::shared::Shared<Vec<u8>>,
    identity: Arc<()>,
    terrain: Option<Arc<crate::physics::encoding::TerrainCache>>,
    tick: u64,
    budget: Arc<queue::Budget>,
}

/// Immutable metadata bound to its encoded bytes. Only writers/readers that
/// admitted those bytes can construct this cache; disk checksums still apply.
#[derive(Clone)]
pub struct CachedHeader {
    value: Arc<Value>,
    digest: [u8; 32],
    context: Option<Arc<SessionContext>>,
}
impl CachedHeader {
    pub fn value(&self) -> &Value {
        &self.value
    }
}

/// Bound to the header by Writer::session, never supplied independently on resume.
struct SessionContext {
    schema: Schema,
    checkpoint: Option<Arc<crate::session::Checkpoint>>,
}

/// The header key of a diagnostic recording's encoded checkpoint, which the
/// recording stores as one raw blob.
const CHECKPOINT_KEY: &str = "checkpoint_hex";

/// A diagnostic recording's checkpoint, decoded from its header.
fn checkpoint(header: &Value) -> Result<Option<crate::session::Checkpoint>> {
    header
        .get(CHECKPOINT_KEY)
        .map(|encoded| {
            crate::session::Checkpoint::decode(&unhex(
                encoded.as_str().context("Invalid recorded checkpoint")?,
            )?)
        })
        .transpose()
}

/// A retained prefix of a recording finalized by the current session.
/// Whole chunks keep their compressed bytes; only the cut batch is rewritten.
pub struct Prefix {
    file: File,
    header: Arc<Value>,
    header_digest: [u8; 32],
    context: Option<Arc<SessionContext>>,
    initial: Arc<Vec<u8>>,
    image: Vec<u8>,
    pub tick: u64,
    pub history: history::History,
    end: u64,
    sequence: u32,
    index: Vec<Value>,
    tail: Option<(u64, u32, Vec<u8>)>,
    bookmarks: Vec<u64>,
    contact: bool,
    entries: Vec<Entry>,
    startup: Vec<StoredChunk>,
}

impl Prefix {
    pub fn header(&self) -> &Value {
        &self.header
    }

    pub fn checkpoint(&self) -> Result<Arc<crate::session::Checkpoint>> {
        match self.context.as_ref().and_then(|c| c.checkpoint.as_ref()) {
            Some(checkpoint) => Ok(Arc::clone(checkpoint)),
            None => Ok(Arc::new(
                checkpoint(&self.header)?.context("Missing recorded checkpoint")?,
            )),
        }
    }

    /// Keep the source schema's original object records while validating the
    /// complete branch join. Movable objects may have changed since tick zero.
    /// `capture` records the continuing state as the schema does: an ordinary
    /// replay stores its race differently from a complete trace.
    pub fn continuation_schema(
        &self,
        capture: impl FnOnce(&Schema) -> Result<Vec<u8>>,
    ) -> Result<Schema> {
        let schema = match &self.context {
            Some(context) => context.schema.clone(),
            None => Schema::parse(&self.header["schema"])?,
        };
        ensure!(
            capture(&schema)? == self.image,
            "Continuation state differs from recording prefix"
        );
        Ok(schema)
    }

    pub fn open(path: &Path, target: u64, image: Vec<u8>) -> Result<Self> {
        Self::open_cached(path, target, image, None)
    }

    pub fn open_cached(
        path: &Path,
        target: u64,
        image: Vec<u8>,
        cached: Option<&CachedHeader>,
    ) -> Result<Self> {
        let file = File::open(path)?;
        Self::open_file(file, target, image, cached, None)
    }

    fn open_file(
        file: File,
        target: u64,
        image: Vec<u8>,
        cached: Option<&CachedHeader>,
        retained: Option<&ClosedRecording>,
    ) -> Result<Self> {
        let length = file.metadata()?.len();
        if let Some(retained) = retained {
            ensure!(
                length == retained.length,
                "Finalized recording length changed"
            );
        }
        let mut fixed = [0; 64];
        read_exact_at(&file, &mut fixed, 0)?;
        validate_container_header(&fixed)?;
        let mut at = 64;
        let mut sequence = 0;
        let mut tick = 0;
        let mut header = None;
        let mut header_digest = None;
        let mut initial = None;
        let mut anchor = None;
        let mut index = Vec::new();
        let mut tail = None;
        let mut entries = Vec::new();
        let mut startup = Vec::new();
        while sequence < 2 || tick < target {
            let mut h = [0; 72];
            read_exact_at(&file, &mut h, at)?;
            let stored = u64::from_le_bytes(h[24..32].try_into()?);
            ensure!(
                stored <= chunk_limit(&h[..4]) as u64
                    && at + 72 + stored <= length
                    && valid_chunk_header(&h)
                    && u32::from_le_bytes(h[8..12].try_into()?) == sequence,
                "Invalid replay prefix chunk"
            );
            let start = u64::from_le_bytes(h[16..24].try_into()?);
            let count = u32::from_le_bytes(h[12..16].try_into()?);
            if let Some(retained) = retained {
                ensure!(
                    retained
                        .entries
                        .get(sequence as usize)
                        .is_some_and(|entry| entry.offset == at
                            && entry.sequence == sequence
                            && entry.tick == start
                            && entry.count == count
                            && entry.kind == h[..4]),
                    "Finalized recording directory changed"
                );
            }
            match &h[..4] {
                b"INIT" => {
                    ensure!(
                        sequence == 0 && start == 0 && count == 0,
                        "Invalid prefix metadata"
                    );
                    let (metadata, digest) = if let Some(retained) = retained {
                        let admission = retained
                            .startup
                            .first()
                            .context("Missing retained metadata")?;
                        admission.verify(&file, at)?;
                        startup.push(admission.clone());
                        let cached = cached.context("Missing retained header")?;
                        (cached.value.clone(), cached.digest)
                    } else {
                        let (data, admission) = StoredChunk::admit(&file, at)?;
                        startup.push(admission);
                        let digest: [u8; 32] = Sha256::digest(&data).into();
                        let metadata = if let Some(cached) = cached {
                            ensure!(
                                cached.digest == digest,
                                "Recording metadata differs from cached header"
                            );
                            cached.value.clone()
                        } else {
                            Arc::new(decode_value_limited(&data, INIT_LIMIT, INIT_NODES)?)
                        };
                        (metadata, digest)
                    };
                    validate_header(&metadata)?;
                    header = Some(metadata);
                    header_digest = Some(digest);
                }
                b"KEYF" => {
                    ensure!(
                        start == tick && count == 0 && sequence > 0,
                        "Invalid prefix keyframe"
                    );
                    if sequence == 1 {
                        ensure!(tick == 0, "Missing initial prefix state");
                        initial = Some(if let Some(retained) = retained {
                            let admission = retained
                                .startup
                                .get(1)
                                .context("Missing retained initial state")?;
                            admission.verify(&file, at)?;
                            startup.push(admission.clone());
                            retained.initial.clone()
                        } else {
                            let (data, admission) = StoredChunk::admit(&file, at)?;
                            startup.push(admission);
                            Arc::new(data)
                        });
                    } else {
                        index.push(json!([tick, at]));
                    }
                    anchor = Some((tick, at));
                }
                b"TICK" => {
                    ensure!(
                        initial.is_some() && start == tick && (1..=BATCH_TICKS).contains(&count),
                        "Invalid prefix transitions"
                    );
                    if target - tick < u64::from(count) {
                        let data = read_chunk(&file, at)?.1;
                        let frames = transitions(&data, count)?;
                        let kept = (target - tick) as usize;
                        tail = Some((
                            tick,
                            kept as u32,
                            data[..frames[kept - 1].race.end].to_vec(),
                        ));
                        break;
                    }
                    tick += u64::from(count);
                }
                _ => bail!("Rewind point is outside the recording"),
            }
            entries.push(Entry {
                offset: at,
                kind: h[..4].try_into()?,
                tick: start,
                sequence,
                count,
            });
            at += 72 + stored;
            sequence += 1;
        }
        let header = header.context("Missing prefix metadata")?;
        ensure!(
            header["compatibility"] == COMPATIBILITY,
            "Incompatible replay prefix"
        );
        let initial = initial.context("Missing prefix state")?;
        // Validate the branch join from the nearest keyframe, without replaying
        // the whole race or advancing physics. Earlier chunks retain checksums.
        let (mut restored_tick, mut offset) = anchor.context("Missing prefix keyframe")?;
        let (h, mut restored, mut history) = if restored_tick == 0 {
            (
                startup[1].header,
                (*initial).clone(),
                history::History::from_header(&header)?,
            )
        } else {
            let (h, state) = read_chunk(&file, offset)?;
            let (image, history) = history::restore(&initial, &state)?;
            (h, image, history)
        };
        offset += 72 + u64::from_le_bytes(h[24..32].try_into()?);
        let mut contact = false;
        while restored_tick < target {
            let (h, data) = read_chunk(&file, offset)?;
            ensure!(&h[..4] == b"TICK", "Invalid prefix join");
            for frame in transitions(&data, u32::from_le_bytes(h[12..16].try_into()?))?
                .into_iter()
                .take((target - restored_tick) as usize)
            {
                rewind::apply_xor(&mut restored, &data[frame.patch], true)?;
                let event = decode_value(&data[frame.event])?;
                history.append(&history::decode_events(&data[frame.race])?)?;
                contact = event["applied"]["contacts"]
                    .as_array()
                    .is_some_and(|a| !a.is_empty());
                restored_tick += 1;
            }
            offset += 72 + u64::from_le_bytes(h[24..32].try_into()?);
        }
        ensure!(
            restored == image,
            "Rewind state differs from recording prefix"
        );
        if target > 0 && restored_tick == anchor.unwrap().0 {
            let entry = entries
                .iter()
                .rev()
                .find(|e| e.kind == *b"TICK" && e.tick < target)
                .context("Missing prefix contact state")?;
            let data = read_chunk(&file, entry.offset)?.1;
            let frames = transitions(&data, entry.count)?;
            let frame = &frames[(target - 1 - entry.tick) as usize];
            contact = decode_value(&data[frame.event.clone()])?["applied"]["contacts"]
                .as_array()
                .is_some_and(|a| !a.is_empty());
        }
        let mut footer = [0; 32];
        read_exact_at(&file, &mut footer, length - 32)?;
        ensure!(&footer[..8] == b"RRREND01", "Invalid prefix footer");
        let saved_index =
            decode_value(&read_chunk(&file, u64::from_le_bytes(footer[8..16].try_into()?))?.1)?;
        if let Some(retained) = retained {
            retained.validate_index(&footer, &saved_index)?;
        }
        let bookmarks = saved_index["bookmarks"]
            .as_array()
            .context("Missing prefix bookmarks")?
            .iter()
            .map(|v| v.as_u64().context("Invalid bookmark"))
            .collect::<Result<Vec<_>>>()?
            .into_iter()
            .filter(|t| *t <= target)
            .collect();
        Ok(Self {
            file,
            header,
            header_digest: header_digest.context("Missing prefix metadata digest")?,
            context: cached.and_then(|header| header.context.clone()),
            initial,
            image,
            tick: target,
            history,
            end: at,
            sequence,
            index,
            tail,
            bookmarks,
            contact,
            entries,
            startup,
        })
    }

    fn copy_into(&self, writer: &mut ChunkWriter) -> Result<Vec<Value>> {
        writer.bookmarks = self.bookmarks.clone();
        writer.contact = self.contact;
        writer.entries = self.entries.clone();
        writer.startup = self.startup.clone();
        let mut offset = 64;
        let mut buffer = vec![0; 64 * 1024];
        while offset < self.end {
            let count = (self.end - offset).min(buffer.len() as u64) as usize;
            read_exact_at(&self.file, &mut buffer[..count], offset)?;
            writer.file.write_all(&buffer[..count])?;
            offset += count as u64;
        }
        writer.sequence = self.sequence;
        let mut index = self.index.clone();
        if let Some((tick, count, data)) = &self.tail {
            writer.chunk(b"TICK", *tick, *count, data)?;
        }
        if self.tick != 0 {
            let offset = writer.chunk(
                b"KEYF",
                self.tick,
                0,
                &history::keyframe(&self.initial, &self.image, &self.history)?,
            )?;
            index.push(json!([self.tick, offset]));
        }
        Ok(index)
    }
}

#[derive(Default)]
struct Batch {
    data: Vec<u8>,
    count: u32,
    tick: u64,
}
impl Batch {
    fn flush(&mut self, writer: &mut ChunkWriter) -> Result<()> {
        if self.count != 0 {
            writer.chunk(b"TICK", self.tick, self.count, &self.data)?;
            self.data.clear();
            self.count = 0;
        }
        Ok(())
    }
    fn push(&mut self, writer: &mut ChunkWriter, tick: u64, payload: &[u8]) -> Result<()> {
        ensure!(
            payload.len() <= LIMIT,
            "Replay transition exceeds chunk limit"
        );
        if self.data.len() + payload.len() > LIMIT {
            self.flush(writer)?;
        }
        if self.count == 0 {
            self.tick = tick;
        }
        self.data.extend_from_slice(payload);
        self.count += 1;
        if self.count == BATCH_TICKS {
            self.flush(writer)?;
        }
        Ok(())
    }
}
impl Writer {
    pub fn playback_session(
        path: &Path,
        mut header: Value,
        image: Vec<u8>,
        schema: Schema,
        autosave: bool,
    ) -> Result<Self> {
        ensure!(schema.is_view(), "Expected playback schema");
        header["view_schema"] = json!(view::FORMAT.stamp());
        header["schema"] = schema.value();
        let mut writer = if autosave {
            Self::autosave(
                path.parent().context("Missing replay directory")?,
                header,
                image,
            )?
        } else {
            Self::new(path, header, image)?
        };
        writer.header.context = Some(Arc::new(SessionContext {
            schema,
            checkpoint: None,
        }));
        Ok(writer)
    }
    /// Build the persisted header and retained context from the same inputs.
    /// Cloned schemas share their validated encoding plan and immutable constants.
    pub fn session(
        path: &Path,
        mut header: Value,
        initial: Vec<u8>,
        schema: Schema,
        checkpoint: Arc<crate::session::Checkpoint>,
        autosave: bool,
    ) -> Result<Self> {
        header["schema"] = schema.value();
        header[CHECKPOINT_KEY] = json!(crate::assets::hex(&checkpoint.encode()?));
        let mut writer = if autosave {
            Self::autosave(
                path.parent().context("Missing autosave directory")?,
                header,
                initial,
            )?
        } else {
            Self::new(path, header, initial)?
        };
        writer.header.context = Some(Arc::new(SessionContext {
            schema,
            checkpoint: Some(checkpoint),
        }));
        Ok(writer)
    }

    pub fn cached_header(&self) -> CachedHeader {
        self.header.clone()
    }
    pub fn new(path: &Path, header: Value, initial: Vec<u8>) -> Result<Self> {
        ensure!(
            !is_autosave(path),
            "Autosave is reserved; choose another replay name"
        );
        Self::start(path, Arc::new(header), Arc::new(initial), None, None)
    }
    pub fn autosave(directory: &Path, header: Value, initial: Vec<u8>) -> Result<Self> {
        Self::start_autosave(directory, Arc::new(header), Arc::new(initial), None)
    }
    pub fn from_prefix(path: &Path, prefix: Prefix, autosave: bool) -> Result<Self> {
        let header = prefix.header.clone();
        let initial = prefix.initial.clone();
        if autosave {
            Self::start_autosave(
                path.parent().context("Missing autosave directory")?,
                header,
                initial,
                Some(prefix),
            )
        } else {
            ensure!(
                !is_autosave(path),
                "Autosave is reserved; choose another replay name"
            );
            Self::start(path, header, initial, None, Some(prefix))
        }
    }
    fn start_autosave(
        directory: &Path,
        header: Arc<Value>,
        initial: Arc<Vec<u8>>,
        prefix: Option<Prefix>,
    ) -> Result<Self> {
        validate_header(&header)?;
        fs::create_dir_all(directory)?;
        let lock = File::options()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(directory.join("autosave.lock"))?;
        lock.try_lock()
            .context("Another session is using the autosave")?;
        let path = directory.join("autosave.rrr");
        preserve_interrupted_autosave(&path)?;
        Self::start(&path, header, initial, Some(lock), prefix)
    }
    fn start(
        path: &Path,
        header: Arc<Value>,
        initial: Arc<Vec<u8>>,
        lock: Option<File>,
        prefix: Option<Prefix>,
    ) -> Result<Self> {
        validate_header(&header)?;
        let replace = lock.is_some();
        let mut file = if replace {
            File::options()
                .write(true)
                .read(true)
                .create_new(true)
                .open(path.with_extension("rrr.partial"))?
        } else {
            create_recording(path)?
        };
        let mut h = Vec::new();
        h.extend(MAGIC);
        h.extend(2u16.to_le_bytes());
        h.extend(0u16.to_le_bytes());
        h.extend(0u32.to_le_bytes());
        h.extend(64u32.to_le_bytes());
        h.extend(1u32.to_le_bytes());
        h.extend(100u32.to_le_bytes());
        h.extend(0u32.to_le_bytes());
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)?
            .as_nanos();
        h.extend(now.to_le_bytes());
        h.extend(((now / 1_000_000) as u64).to_le_bytes());
        h.extend([0; 8]);
        file.write_all(&h)?;
        let mut writer = ChunkWriter {
            file,
            sequence: 0,
            bookmarks: Vec::new(),
            contact: false,
            entries: Vec::new(),
            startup: Vec::new(),
        };
        let mut history = history::History::from_header(&header)?;
        let header_digest;
        let (previous, tick, index, pending_prefix) = if let Some(prefix) = prefix {
            header_digest = prefix.header_digest;
            history = prefix.history.clone();
            (prefix.image.clone(), prefix.tick, Vec::new(), Some(prefix))
        } else {
            let encoded = encode_value_limited(&header, INIT_LIMIT)?;
            header_digest = Sha256::digest(&encoded).into();
            writer.chunk(b"INIT", 0, 0, &encoded)?;
            writer.chunk(b"KEYF", 0, 0, &initial)?;
            ((*initial).clone(), 0, Vec::new(), None)
        };
        writer.file.flush()?;
        let (tx, rx) = mpsc::sync_channel(4096);
        let budget = Arc::new(queue::Budget::new(LIMIT));
        let worker_budget = budget.clone();
        let producer_image = previous.clone();
        let cached_header = CachedHeader {
            value: header.clone(),
            digest: header_digest,
            context: pending_prefix
                .as_ref()
                .and_then(|prefix| prefix.context.clone()),
        };
        let destination = path.to_owned();
        let thread = thread::spawn(move || -> Result<()> {
            let _stop = queue::Stop(worker_budget);
            let mut previous = previous;
            let mut tick = tick;
            let mut index = index;
            if let Some(prefix) = pending_prefix {
                index = prefix.copy_into(&mut writer)?;
                previous = prefix.image;
                writer.file.flush()?;
            }
            let mut batch = Batch::default();
            while let Ok(message) = rx.recv() {
                match message {
                    Message::Frame(frame) => {
                        #[cfg(feature = "ai-profile")]
                        let _scope = crate::ai_profile::RecordingScope::new(frame.tick, "frame");
                        ensure!(frame.tick == tick + 1, "Replay tick discontinuity");
                        #[cfg(feature = "ai-profile")]
                        let event_scope =
                            crate::ai_profile::RecordingScope::new(frame.tick, "event_encode");
                        let (event, race) = frame.event.into_parts()?;
                        #[cfg(feature = "ai-profile")]
                        drop(event_scope);
                        history.append(race.as_deref().unwrap_or_default())?;
                        let hit = event["applied"]["contacts"]
                            .as_array()
                            .is_some_and(|a| !a.is_empty());
                        if (hit && !writer.contact)
                            || race.as_ref().is_some_and(|a| !a.is_empty())
                            || event["pit_changed"].as_bool().unwrap_or(false)
                        {
                            writer.bookmarks.push(frame.tick);
                        }
                        writer.contact = hit;
                        rewind::apply_xor(&mut previous, &frame.patch, true)?;
                        let mut payload = Vec::new();
                        blob(&mut payload, &frame.patch)?;
                        blob(&mut payload, &encode_compact_event(&event)?)?;
                        blob(&mut payload, &encode_typed(&race)?)?;
                        batch.push(&mut writer, tick, &payload)?;
                        tick = frame.tick;
                        if tick.is_multiple_of(500) {
                            #[cfg(feature = "ai-profile")]
                            let _scope = crate::ai_profile::RecordingScope::new(tick, "keyframe");
                            batch.flush(&mut writer)?;
                            let offset = writer.chunk(
                                b"KEYF",
                                tick,
                                0,
                                &history::keyframe(&initial, &previous, &history)?,
                            )?;
                            index.push(json!([tick, offset]));
                        }
                        if tick.is_multiple_of(100) {
                            #[cfg(feature = "ai-profile")]
                            let _scope = crate::ai_profile::RecordingScope::new(tick, "flush");
                            batch.flush(&mut writer)?;
                            writer.file.flush()?;
                        }
                    }
                    Message::Save(path, reply) => {
                        // FIFO ordering includes every submitted tick, including a short block.
                        batch.flush(&mut writer)?;
                        let result = writer.snapshot(&path, tick, &index, &previous, &history);
                        let _ = reply.send(result);
                    }
                    Message::View(reply) => {
                        batch.flush(&mut writer)?;
                        writer.file.flush()?;
                        let result = (|| -> Result<Reader> {
                            let entries = writer.entries.clone();
                            let batches = entries
                                .iter()
                                .enumerate()
                                .filter(|(_, e)| e.kind == *b"TICK")
                                .map(|(i, _)| i)
                                .collect();
                            Ok(Reader {
                                file: reader_handle(&writer.file)?,
                                header: header.clone(),
                                schema: Schema::parse(&header["schema"])?,
                                roster: Roster::from_header(&header)?,
                                ticks: tick,
                                incomplete: false,
                                path: destination.clone(),
                                entries,
                                image: (*initial).clone(),
                                tick: 0,
                                bookmarks: writer.bookmarks.clone(),
                                history: history::History::from_header(&header)?,
                                initial: (*initial).clone(),
                                batches,
                                cache: VecDeque::new(),
                                material_delta: None,
                                tyre_marks: None,
                            })
                        })();
                        let _ = reply.send(result);
                    }
                    #[cfg(test)]
                    Message::Barrier(ready, release) => {
                        let _ = ready.send(());
                        let _ = release.lock().unwrap().recv();
                    }
                    Message::Finish(reason, retain) => {
                        batch.flush(&mut writer)?;
                        writer.complete(tick, &index, &reason, &previous, &history)?;
                        let closed = retain
                            .as_ref()
                            .map(|_| ClosedRecording::new(&writer, initial.clone()))
                            .transpose()?;
                        drop(writer.file);
                        if replace {
                            fs::rename(destination.with_extension("rrr.partial"), &destination)
                                .context("Cannot replace the completed autosave")?;
                        } else {
                            publish_recording(&destination)?;
                        }
                        if let (Some(reply), Some(closed)) = (retain, closed) {
                            let _ = reply.send(closed);
                        }
                        return Ok(());
                    }
                }
            }
            batch.flush(&mut writer)?;
            writer.file.flush()?;
            Ok(()) // disconnected writer leaves an explicitly partial recording
        });
        Ok(Self {
            header: cached_header,
            sender: Some(tx),
            thread: Some(thread),
            path: path.to_owned(),
            _lock: lock,
            previous: producer_image.into(),
            identity: Arc::new(()),
            terrain: None,
            tick,
            budget,
        })
    }
    /// Save a complete independent prefix without stopping this recorder.
    pub fn save(&mut self, path: &Path) -> Result<Receiver<Result<()>>> {
        let (tx, rx) = mpsc::sync_channel(1);
        self.sender
            .as_ref()
            .context("Replay recorder stopped")?
            .send(Message::Save(path.to_owned(), tx))
            .context("Replay writer stopped before saving")?;
        Ok(rx)
    }
    /// Pin the flushed prefix without copying the recording. Later writes and
    /// autosave replacement cannot extend or replace this reader's cursor range.
    pub fn view(&mut self) -> Result<Receiver<Result<Reader>>> {
        let (tx, rx) = mpsc::sync_channel(1);
        self.sender
            .as_ref()
            .context("Replay recorder stopped")?
            .send(Message::View(tx))
            .context("Replay writer stopped")?;
        Ok(rx)
    }
    pub fn push(&mut self, tick: u64, image: Vec<u8>, event: Value) -> Result<()> {
        self.enqueue(tick, image, event, false)
    }
    pub fn push_blocking(&mut self, tick: u64, image: Vec<u8>, event: Value) -> Result<()> {
        self.enqueue(tick, image, event, true)
    }
    pub fn queue_memory(&self) -> (usize, usize) {
        self.budget.memory()
    }
    /// Producer allocations; worker, queue and rewind charges are separate.
    pub fn capture_memory(&self) -> usize {
        self.previous.capacity() + self.terrain.as_ref().map_or(0, |t| t.retained_bytes())
    }
    /// Capture once for both disk recording and live rewind.
    pub fn capture_world(
        &mut self,
        schema: &Schema,
        world: &World,
        race: &impl serde::Serialize,
    ) -> Result<Captured> {
        if schema.is_view() {
            return self.prepare(schema.capture(world, race)?);
        }
        let (patch, terrain) =
            schema.capture_patch(world, race, &self.previous, self.terrain.as_deref())?;
        Ok(Captured {
            before: self.previous.clone(),
            base: self.identity.clone(),
            next: Arc::new(()),
            patch: Arc::new(patch),
            terrain: Some(Arc::new(terrain)),
        })
    }
    pub fn prepare(&self, image: Vec<u8>) -> Result<Captured> {
        let mut captured = Captured::new(self.previous.clone(), image)?;
        captured.base = self.identity.clone();
        Ok(captured)
    }
    fn enqueue(&mut self, tick: u64, image: Vec<u8>, event: Value, blocking: bool) -> Result<()> {
        let captured = self.prepare(image)?;
        self.push_prepared(tick, captured, event, blocking)
    }
    pub fn push_prepared(
        &mut self,
        tick: u64,
        captured: Captured,
        event: impl Into<PendingEvent>,
        blocking: bool,
    ) -> Result<()> {
        ensure!(
            self.tick.checked_add(1) == Some(tick),
            "Replay tick discontinuity"
        );
        ensure!(
            captured.matches(&self.previous, &self.identity),
            "Replay capture base differs"
        );
        let Captured {
            before,
            base: _,
            next,
            patch,
            terrain,
        } = captured;
        drop(before);
        let event = event.into();
        #[cfg(feature = "ai-profile")]
        let queue_scope = crate::ai_profile::CpuScope::new("recording_queue_submit");
        let charged = patch
            .capacity()
            .checked_add(event.allocated_bytes()?)
            .context("Replay queue memory limit")?;
        let permit = self.budget.reserve(charged, blocking)?;
        let frame = queue::Frame {
            tick,
            patch: patch.clone(),
            event,
            _permit: permit,
        };
        let sender = self.sender.as_ref().context("Replay recorder stopped")?;
        if blocking {
            sender
                .send(Message::Frame(frame))
                .context("Replay writer failed")?;
        } else {
            match sender.try_send(Message::Frame(frame)) {
                Ok(()) => (),
                Err(mpsc::TrySendError::Full(_)) => {
                    bail!("Replay recording queue full: writer could not keep up")
                }
                Err(mpsc::TrySendError::Disconnected(_)) => bail!("Replay writer stopped"),
            }
        }
        #[cfg(feature = "ai-profile")]
        drop(queue_scope);
        rewind::apply_reserved(&mut self.previous, &patch, LIMIT)?;
        self.identity = next;
        self.terrain = terrain;
        self.tick = tick;
        Ok(())
    }
    pub fn finish(mut self, reason: &str) -> Result<()> {
        self.finish_worker(reason, None)
    }

    pub fn finish_retained(mut self, reason: &str) -> Result<FinishedRecording> {
        let (reply, receive) = mpsc::sync_channel(1);
        self.finish_worker(reason, Some(reply))?;
        Ok(FinishedRecording::new(
            receive
                .recv()
                .context("Missing finalized recorder handoff")?,
            self.header.clone(),
        ))
    }

    fn finish_worker(
        &mut self,
        reason: &str,
        retain: Option<SyncSender<ClosedRecording>>,
    ) -> Result<()> {
        if let Some(tx) = self.sender.take() {
            let _ = tx.send(Message::Finish(reason.into(), retain));
        }
        self.thread
            .take()
            .unwrap()
            .join()
            .map_err(|_| anyhow::anyhow!("Replay writer panicked"))??;
        Ok(())
    }
}
impl Drop for Writer {
    fn drop(&mut self) {
        self.sender.take();
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

#[derive(Clone)]
struct Entry {
    offset: u64,
    kind: [u8; 4],
    tick: u64,
    sequence: u32,
    count: u32,
}

struct Transition {
    patch: Range<usize>,
    event: Range<usize>,
    race: Range<usize>,
}
fn transitions(data: &[u8], count: u32) -> Result<Vec<Transition>> {
    ensure!(
        (1..=BATCH_TICKS).contains(&count),
        "Invalid transition count"
    );
    let mut cursor = Cursor::new(data);
    let mut frames = Vec::with_capacity(count as usize);
    for _ in 0..count {
        let start = cursor.position() as usize + 4;
        slice(&mut cursor)?;
        let patch = start..cursor.position() as usize;
        let start = cursor.position() as usize + 4;
        slice(&mut cursor)?;
        let event = start..cursor.position() as usize;
        let start = cursor.position() as usize + 4;
        slice(&mut cursor)?;
        frames.push(Transition {
            patch,
            event,
            race: start..cursor.position() as usize,
        });
    }
    ensure!(
        cursor.position() == data.len() as u64,
        "Trailing transition data"
    );
    Ok(frames)
}
fn decode_transition(data: &[u8], frame: &Transition) -> Result<Value> {
    let mut event = decode_value(&data[frame.event.clone()])?;
    let race = decode_value(&data[frame.race.clone()])?;
    if !race.is_null() {
        event["race"] = race;
    }
    Ok(event)
}
struct CachedBatch {
    entry: usize,
    data: Vec<u8>,
    frames: Vec<Transition>,
}
pub struct Reader {
    file: File,
    pub header: Arc<Value>,
    pub schema: Schema,
    roster: Option<Arc<Roster>>,
    pub ticks: u64,
    pub incomplete: bool,
    pub path: PathBuf,
    entries: Vec<Entry>,
    pub image: Vec<u8>,
    pub tick: u64,
    pub bookmarks: Vec<u64>,
    pub history: history::History,
    initial: Vec<u8>,
    batches: Vec<usize>,
    cache: VecDeque<CachedBatch>,
    material_delta: Option<(u64, Vec<(usize, u8)>)>,
    tyre_marks: Option<Box<view::TyreMarks>>,
}
// Windows seek_read changes a shared file cursor. ReOpenFile pins the same
// object with an independent cursor, so reading a live prefix cannot move the
// recorder's append position, even after an autosave is renamed/replaced.
#[cfg(windows)]
fn reader_handle(file: &File) -> Result<File> {
    use std::{
        ffi::c_void,
        os::windows::io::{AsRawHandle, FromRawHandle},
    };
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn ReOpenFile(file: *mut c_void, access: u32, share: u32, flags: u32) -> *mut c_void;
    }
    // GENERIC_READ; FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE.
    // Safety: the source owns a valid synchronous filesystem handle. Success
    // returns a distinct owned handle, transferred exactly once into File.
    let handle = unsafe { ReOpenFile(file.as_raw_handle(), 0x8000_0000, 7, 0) };
    if handle == (-1isize) as *mut c_void || handle.is_null() {
        return Err(std::io::Error::last_os_error()).context("Cannot pin live replay handle");
    }
    Ok(unsafe { File::from_raw_handle(handle) })
}
#[cfg(unix)]
fn reader_handle(file: &File) -> Result<File> {
    Ok(file.try_clone()?)
}
#[cfg(target_arch = "wasm32")]
fn reader_handle(_: &File) -> Result<File> {
    bail!("Replay files are unavailable in the browser spike")
}
#[cfg(target_arch = "wasm32")]
fn read_exact_at(_: &File, _: &mut [u8], _: u64) -> Result<()> {
    bail!("Replay files are unavailable in the browser spike")
}
// Every read carries an explicit offset, so cloned read-only cursors remain safe.
#[cfg(any(unix, windows))]
fn read_exact_at(file: &File, mut data: &mut [u8], mut offset: u64) -> Result<()> {
    while !data.is_empty() {
        #[cfg(windows)]
        let count = {
            use std::os::windows::fs::FileExt;
            file.seek_read(data, offset)?
        };
        #[cfg(unix)]
        let count = {
            use std::os::unix::fs::FileExt;
            file.read_at(data, offset)?
        };
        ensure!(count != 0, "Unexpected end of replay");
        offset += count as u64;
        data = &mut data[count..];
    }
    Ok(())
}
fn validate_header(header: &Value) -> Result<()> {
    if header.get("view_schema").is_some() {
        view::FORMAT.version(header)?;
        ensure!(
            header.get(CHECKPOINT_KEY).is_none() && header.get("checkpoint").is_none(),
            "Playback replay contains a simulation checkpoint"
        );
        ensure!(
            Schema::parse(&header["schema"])?.is_view(),
            "Invalid playback schema"
        );
        return Ok(());
    }
    ensure!(
        header["compatibility"]
            .as_str()
            .and_then(|id| id.rsplit_once('/'))
            .zip(COMPATIBILITY.rsplit_once('/'))
            .is_some_and(|((sources, target), (ours, _))| sources == ours && !target.is_empty()),
        "Unsupported diagnostic recording from another build; open it with the build that wrote it"
    );
    ensure!(
        header["observation_schema"] == 5,
        "Unsupported observation schema"
    );
    // Earlier builds kept a diagnostic recording's checkpoint as JSON text.
    ensure!(
        header.get("checkpoint").is_none(),
        "Unsupported diagnostic recording from an earlier build: its checkpoint is not binary; recreate it with this build"
    );
    Ok(())
}
fn validate_container_header(h: &[u8; 64]) -> Result<()> {
    ensure!(
        &h[..8] == MAGIC
            && h[8..12] == [2, 0, 0, 0]
            && h[12..16] == [0; 4]
            && h[16..20] == 64u32.to_le_bytes()
            && h[20..24] == 1u32.to_le_bytes()
            && h[24..28] == 100u32.to_le_bytes()
            && h[28..32] == [0; 4]
            && h[56..64] == [0; 8],
        "Unsupported RRR header; container v2.0 required"
    );
    Ok(())
}
fn chunk_version(kind: &[u8]) -> u16 {
    match kind {
        b"TICK" => 3,
        b"KEYF" => 2,
        _ => 1,
    }
}
fn valid_chunk_header(h: &[u8; 72]) -> bool {
    h[4..6] == chunk_version(&h[..4]).to_le_bytes() && h[7] == 1 && matches!(h[6], 0 | 3)
}
fn read_chunk(file: &File, offset: u64) -> Result<([u8; 72], Vec<u8>)> {
    let (h, data) = read_stored_chunk(file, offset)?;
    let decoded = decode_chunk(&h, data)?;
    Ok((h, decoded))
}

fn read_stored_chunk(file: &File, offset: u64) -> Result<([u8; 72], Vec<u8>)> {
    let mut h = [0; 72];
    read_exact_at(file, &mut h, offset)?;
    ensure!(valid_chunk_header(&h), "Unsupported replay chunk");
    let stored = u64::from_le_bytes(h[24..32].try_into()?);
    let raw = u64::from_le_bytes(h[32..40].try_into()?);
    ensure!(
        stored <= chunk_limit(&h[..4]) as u64 && raw <= chunk_limit(&h[..4]) as u64,
        "Replay chunk exceeds limit"
    );
    let mut data = vec![0; stored as usize];
    read_exact_at(file, &mut data, offset + 72)?;
    Ok((h, data))
}

fn decode_chunk(h: &[u8; 72], data: Vec<u8>) -> Result<Vec<u8>> {
    let raw = u64::from_le_bytes(h[32..40].try_into()?);
    let decoded = match h[6] {
        0 => data,
        3 => decompress_chunk(&data, raw as usize)?,
        _ => bail!("Unknown replay compression"),
    };
    ensure!(decoded.len() == raw as usize, "Invalid decompressed length");
    let mut hash = Sha256::new();
    hash.update(&h[..40]);
    hash.update(&decoded);
    ensure!(
        hash.finalize().as_slice() == &h[40..72],
        "Replay chunk checksum differs"
    );
    Ok(decoded)
}
impl Reader {
    pub fn fork(&self) -> Result<Self> {
        Ok(Self {
            file: self.file.try_clone()?,
            header: self.header.clone(),
            schema: self.schema.clone(),
            roster: self.roster.clone(),
            ticks: self.ticks,
            incomplete: self.incomplete,
            path: self.path.clone(),
            entries: self.entries.clone(),
            image: self.image.clone(),
            tick: self.tick,
            bookmarks: self.bookmarks.clone(),
            history: self.history.clone(),
            initial: self.initial.clone(),
            batches: self.batches.clone(),
            cache: VecDeque::new(),
            material_delta: None,
            tyre_marks: self.tyre_marks.clone(),
        })
    }
    /// Export every available tick, independently of the viewer's cursor.
    /// Use the open source handle so replacing an autosave cannot change the export.
    pub fn save(&self, path: &Path) -> Result<Receiver<Result<()>>> {
        ensure!(
            !is_autosave(path),
            "Autosave is reserved; choose another replay name"
        );
        let file = self.file.try_clone()?;
        // A live view is marked playable, but has no DONE chunk yet. Do not use
        // `incomplete` to distinguish it from a finalized recording.
        let complete = self.entries.last().filter(|e| e.kind == *b"DONE").cloned();
        let prefix = if complete.is_none() {
            Some(self.fork()?)
        } else {
            None
        };
        let destination = path.to_owned();
        let (tx, rx) = mpsc::sync_channel(1);
        thread::spawn(move || {
            let result = (|| -> Result<()> {
                let mut output = create_recording(&destination)?;
                if let Some(done) = complete {
                    // Includes the original index, completion hashes and footer.
                    copy_recording_prefix(
                        &file,
                        &mut output,
                        recorded_chunk_end(&file, &done)? + 32,
                    )?;
                    output.sync_all()?;
                    drop(output);
                } else {
                    let mut reader = prefix.context("Missing replay export prefix")?;
                    // An interrupted file may contain an index without a complete
                    // footer. Replace that index rather than appending a second one.
                    reader
                        .entries
                        .retain(|e| matches!(&e.kind, b"INIT" | b"KEYF" | b"TICK"));
                    let last = reader.entries.last().context("Missing replay data")?;
                    let end = recorded_chunk_end(&file, last)?;
                    let sequence = last
                        .sequence
                        .checked_add(1)
                        .context("Replay sequence overflow")?;
                    copy_recording_prefix(&file, &mut output, end)?;
                    let index: Vec<Value> = reader
                        .entries
                        .iter()
                        .filter(|e| e.kind == *b"KEYF" && e.tick != 0)
                        .map(|e| json!([e.tick, e.offset]))
                        .collect();
                    // Restore just the final keyframe and its bounded tail, instead
                    // of decoding and re-encoding the whole recording tick by tick.
                    reader.seek_image(reader.ticks)?;
                    let mut writer = ChunkWriter {
                        file: output,
                        sequence,
                        bookmarks: reader.bookmarks,
                        contact: false,
                        entries: reader.entries,
                        startup: Vec::new(),
                    };
                    writer.complete(
                        reader.ticks,
                        &index,
                        "manual-save",
                        &reader.image,
                        &reader.history,
                    )?;
                    drop(writer);
                }
                publish_recording(&destination)
            })();
            let _ = tx.send(result);
        });
        Ok(rx)
    }
    pub fn open(path: &Path) -> Result<Self> {
        Self::open_impl(path, false)
    }
    /// Audit every payload, keyframe/transition join and final state hash.
    pub fn open_verified(path: &Path) -> Result<Self> {
        Self::open_impl(path, true)
    }
    fn open_impl(path: &Path, verify: bool) -> Result<Self> {
        let mut file = File::open(path)?;
        let len = file.metadata()?.len();
        let mut h = [0; 64];
        file.read_exact(&mut h)?;
        validate_container_header(&h)?;
        let verify = verify || path.extension().is_some_and(|e| e == "partial");
        let mut entries = Vec::new();
        let mut batches = Vec::new();
        let mut at = 64;
        let mut sequence = 0;
        let mut ticks = 0;
        let mut complete = false;
        let mut init = None;
        let mut initial = None;
        let mut verified = Vec::new();
        let mut verified_history = history::History::default();
        let mut keyframes = Vec::new();
        let mut index_offset = None;
        let mut bookmarks = Vec::new();
        let mut contact = false;
        while at + 72 <= len {
            // Verify each chunk while scanning. A truncated tail is recoverable only in .partial.
            file.seek(SeekFrom::Start(at))?;
            let mut ch = [0; 72];
            file.read_exact(&mut ch)?;
            let n = u64::from_le_bytes(ch[24..32].try_into()?);
            ensure!(
                n <= chunk_limit(&ch[..4]) as u64,
                "Replay chunk exceeds limit"
            );
            if n > len.saturating_sub(at + 72) {
                break;
            }
            ensure!(
                valid_chunk_header(&ch)
                    && u64::from_le_bytes(ch[32..40].try_into()?) <= chunk_limit(&ch[..4]) as u64,
                "Unsupported replay chunk"
            );
            let lazy = !verify && (&ch[..4] == b"TICK" || (&ch[..4] == b"KEYF" && sequence > 1));
            let data = if lazy {
                Vec::new()
            } else {
                read_chunk(&file, at)?.1
            };
            ensure!(
                u32::from_le_bytes(ch[8..12].try_into()?) == sequence,
                "Replay sequence discontinuity"
            );
            let kind: [u8; 4] = ch[..4].try_into()?;
            let tick = u64::from_le_bytes(ch[16..24].try_into()?);
            let count = u32::from_le_bytes(ch[12..16].try_into()?);
            match &kind {
                b"INIT" => {
                    ensure!(
                        sequence == 0 && count == 0 && tick == 0,
                        "Misplaced replay metadata"
                    );
                    let header = decode_value_limited(&data, INIT_LIMIT, INIT_NODES)?;
                    validate_header(&header)?;
                    // Older playback headers take this build's form in memory;
                    // `recorded_view_schema` keeps the stamp the file carries.
                    let header = match header.get("view_schema").cloned() {
                        Some(recorded) => {
                            let mut upgraded = view::FORMAT.upgrade(header)?;
                            if upgraded["view_schema"] != recorded {
                                upgraded["recorded_view_schema"] = recorded;
                            }
                            upgraded
                        }
                        None => header,
                    };
                    verified_history = history::History::from_header(&header)?;
                    init = Some(header);
                }
                b"KEYF" => {
                    ensure!(
                        tick == ticks && count == 0 && index_offset.is_none(),
                        "Invalid keyframe tick"
                    );
                    if tick == 0 {
                        ensure!(sequence == 1, "Missing initial keyframe");
                        verified = data.clone();
                        initial = Some(data);
                    } else {
                        if verify {
                            let (restored, history) = history::restore(
                                initial.as_ref().context("Missing initial keyframe")?,
                                &data,
                            )?;
                            ensure!(
                                history == verified_history,
                                "Keyframe journal differs from transitions"
                            );
                            ensure!(
                                verified == restored,
                                "Keyframe differs from recorded transitions"
                            );
                        }
                        keyframes.push(json!([tick, at]));
                    }
                }
                b"TICK" => {
                    ensure!(
                        initial.is_some() && tick == ticks && index_offset.is_none(),
                        "Replay frame gap"
                    );
                    ensure!(
                        (1..=BATCH_TICKS).contains(&count),
                        "Invalid transition count"
                    );
                    if verify {
                        for frame in transitions(&data, count)? {
                            rewind::apply_xor(&mut verified, &data[frame.patch], true)?;
                            let event = decode_value(&data[frame.event])?;
                            let events = history::decode_events(&data[frame.race])?;
                            ensure!(
                                event.get("race").is_none(),
                                "Race history must use the journal slot"
                            );
                            verified_history.append(&events)?;
                            let hit = event["applied"]["contacts"]
                                .as_array()
                                .is_some_and(|a| !a.is_empty());
                            let race_event = !events.is_empty();
                            let pit = event["pit_changed"].as_bool().unwrap_or(false);
                            if (hit && !contact) || race_event || pit {
                                bookmarks.push(ticks + 1);
                            }
                            contact = hit;
                            ticks += 1;
                        }
                    } else {
                        ticks = ticks
                            .checked_add(u64::from(count))
                            .context("Replay tick overflow")?;
                    }
                    batches.push(entries.len());
                }
                b"INDX" => {
                    ensure!(
                        initial.is_some() && tick == ticks && count == 0 && index_offset.is_none(),
                        "Invalid index tick"
                    );
                    let index = decode_value(&data)?;
                    ensure!(
                        index["keyframes"] == json!(keyframes),
                        "Replay index differs from chunks"
                    );
                    let saved = index["bookmarks"]
                        .as_array()
                        .context("Missing bookmarks")?
                        .iter()
                        .map(|v| v.as_u64().context("Invalid bookmark"))
                        .collect::<Result<Vec<_>>>()?;
                    ensure!(
                        saved.windows(2).all(|w| w[0] < w[1])
                            && saved.iter().all(|t| *t > 0 && *t <= ticks),
                        "Invalid bookmarks"
                    );
                    // Prefix joins may preserve a contact onset at the cut.
                    if verify {
                        ensure!(saved == bookmarks, "Replay bookmarks differ from events");
                    }
                    bookmarks = saved;
                    index_offset = Some(at);
                }
                b"DONE" => {
                    let done = decode_value(&data)?;
                    ensure!(
                        done["ticks"] == ticks
                            && tick == ticks
                            && count == 0
                            && index_offset.is_some(),
                        "Invalid replay end"
                    );
                    if verify {
                        ensure!(
                            done["state_sha256"] == crate::assets::sha256(&verified),
                            "Final recorded state checksum differs"
                        );
                        ensure!(
                            done["history_sha256"]
                                == crate::assets::sha256(&encode_typed(&verified_history)?),
                            "Final race journal checksum differs"
                        );
                    }
                    let end = at + 72 + n;
                    if end <= len
                        && len < end + 32
                        && path.extension().is_some_and(|e| e == "partial")
                    {
                        break;
                    }
                    ensure!(end + 32 == len, "Invalid replay footer position");
                    file.seek(SeekFrom::Start(end))?;
                    let mut footer = [0; 32];
                    file.read_exact(&mut footer)?;
                    ensure!(
                        &footer[..8] == b"RRREND01"
                            && Some(u64::from_le_bytes(footer[8..16].try_into()?)) == index_offset
                            && u64::from_le_bytes(footer[16..24].try_into()?) == at
                            && u64::from_le_bytes(footer[24..32].try_into()?) == len,
                        "Invalid replay footer"
                    );
                    complete = true;
                }
                _ => bail!("Unknown required replay chunk"),
            }
            entries.push(Entry {
                offset: at,
                kind,
                tick,
                sequence,
                count,
            });
            sequence += 1;
            at += 72 + n;
            if complete {
                break;
            }
            ensure!(entries.len() <= 4_000_000, "Replay index too large");
        }
        ensure!(
            complete || path.extension().is_some_and(|e| e == "partial"),
            "Replay is truncated; only .partial files permit prefix recovery"
        );
        let header = init.context("Missing replay metadata")?;
        let schema = Schema::parse(&header["schema"])?;
        let roster = Roster::from_header(&header)?;
        let image = initial.context("Missing initial keyframe")?;
        let history = history::History::from_header(&header)?;
        Ok(Self {
            file,
            header: Arc::new(header),
            schema,
            roster,
            ticks,
            incomplete: !complete,
            path: path.to_owned(),
            entries,
            initial: image.clone(),
            image,
            tick: 0,
            bookmarks,
            history,
            batches,
            cache: VecDeque::new(),
            material_delta: None,
            tyre_marks: None,
        })
    }
    pub fn seek(&mut self, target: u64) -> Result<()> {
        ensure!(target <= self.ticks, "Replay tick outside recording");
        if target == self.tick {
            return Ok(());
        }
        let from = self.tick;
        self.material_delta = None;
        let selected = if from.abs_diff(target) == 1 {
            if let Some(span) = self.schema.material_span(&self.image)? {
                let frame = self.cache_transition(from.min(target))?;
                let cache = self.cache.back().unwrap();
                let indices =
                    rewind::changed_indices(&cache.data[cache.frames[frame].patch.clone()], &span)?;
                Some((span, indices))
            } else {
                None
            }
        } else {
            None
        };
        self.seek_image(target)?;
        if let Some((span, indices)) = selected
            && self.schema.material_span(&self.image)? == Some(span.clone())
        {
            self.material_delta = Some((
                from,
                indices
                    .into_iter()
                    .map(|index| (index, self.image[span.start + index]))
                    .collect(),
            ));
        }
        Ok(())
    }
    fn seek_image(&mut self, target: u64) -> Result<()> {
        ensure!(target <= self.ticks, "Replay tick outside recording");
        // Reversible blocks traverse in either direction without rebuilding
        // a 500-tick chain or allocating inverse patches.
        if target < self.tick && self.tick - target <= 500 {
            while self.tick > target {
                let frame = self.cache_transition(self.tick - 1)?;
                let cache = self.cache.back().unwrap();
                rewind::apply_xor(
                    &mut self.image,
                    &cache.data[cache.frames[frame].patch.clone()],
                    false,
                )?;
                let events = history::decode_events(&cache.data[cache.frames[frame].race.clone()])?;
                self.history.undo(&events)?;
                self.tick -= 1;
            }
            return Ok(());
        }
        if target < self.tick || target > self.tick + 500 {
            let e = self
                .entries
                .iter()
                .rev()
                .find(|e| e.kind == *b"KEYF" && e.tick <= target)
                .context("Missing seek keyframe")?;
            let (_, data) = read_chunk(&self.file, e.offset)?;
            if e.tick == 0 {
                self.image = self.initial.clone();
                self.history = history::History::from_header(&self.header)?;
            } else {
                (self.image, self.history) = history::restore(&self.initial, &data)?;
            }
            self.tick = e.tick;
        }
        while self.tick < target {
            let frame = self.cache_transition(self.tick)?;
            let cache = self.cache.back().unwrap();
            let patch = &cache.data[cache.frames[frame].patch.clone()];
            rewind::apply_xor(&mut self.image, patch, true)?;
            let events = history::decode_events(&cache.data[cache.frames[frame].race.clone()])?;
            self.history.append(&events)?;
            self.tick += 1;
        }
        Ok(())
    }
    /// Consecutive playback can reuse a consumer's already validated material map.
    pub fn observation_since(&self, generation: u64, from_tick: u64) -> Result<Observation> {
        if self.schema.is_view() {
            let (material, water) = self.view_surface().unzip();
            let mut observed = self.schema.observe_view(
                &self.image,
                self.roster.as_deref().context("Missing replay roster")?,
                self.tick,
                generation,
                material
                    .map(|cells| Material::Pages(cells.clone()))
                    .or_else(|| {
                        (self.tick.abs_diff(from_tick) == 1).then_some(Material::Delta {
                            from_tick,
                            changes: Vec::new(),
                        })
                    }),
            )?;
            if let Some(water) = water {
                observed.local_water = water.clone();
            }
            return Ok(observed);
        }
        let material = self
            .material_delta
            .as_ref()
            .filter(|(from, _)| *from == from_tick)
            .map(|(from, changes)| Material::Delta {
                from_tick: *from,
                changes: changes.clone(),
            });
        self.schema.observe_material(
            &self.image,
            self.roster
                .as_deref()
                .context("Missing native replay roster")?,
            self.tick,
            generation,
            material,
        )
    }
    pub fn observation(&self, generation: u64) -> Result<Observation> {
        if self.schema.is_view() {
            return self.observation_since(generation, self.tick);
        }
        self.schema.observe_cached(
            &self.image,
            self.roster
                .as_deref()
                .context("Missing native replay roster")?,
            self.tick,
            generation,
        )
    }
    pub fn history_observation(&self) -> Result<HistoryObservation<'_>> {
        let mut observation = self.schema.observe_history(
            &self.image,
            self.roster
                .as_deref()
                .context("Missing native replay roster")?,
        )?;
        if let Some((cells, _)) = self.view_surface() {
            observation.material = HistoryMaterial::Pages(cells);
        }
        Ok(observation)
    }
    /// Rebuild the ground in lockstep with wheel trails. A raw history lookup
    /// alone only has the starting map in an ordinary replay.
    pub fn visit_playback_history(
        &mut self,
        range: Range<u64>,
        water_rate: f32,
        cancelled: &dyn Fn() -> bool,
        mut visit: impl FnMut(u64, HistoryObservation<'_>),
    ) -> Result<bool> {
        if !self.schema.is_view() {
            return self.visit_history(range, cancelled, visit);
        }
        for tick in range {
            if cancelled() || !self.seek_playback(tick, water_rate, cancelled)? {
                return Ok(false);
            }
            visit(tick, self.history_observation()?);
        }
        Ok(true)
    }
    /// Visit consecutive effects states while keeping material validation local
    /// to this exclusive reader borrow. Validate the first complete map, then
    /// every changed byte. A changed layout falls back to complete validation.
    /// Callers cannot mutate the image between visits or retain validation across
    /// unrelated seeks. Cancellation leaves the cursor at its last visited tick.
    pub fn visit_history(
        &mut self,
        range: Range<u64>,
        cancelled: &dyn Fn() -> bool,
        mut visit: impl FnMut(u64, HistoryObservation<'_>),
    ) -> Result<bool> {
        let mut previous = None;
        for tick in range {
            if cancelled() {
                return Ok(false);
            }
            self.seek(tick)?;
            let validated = if let Some((from, changes)) = self
                .material_delta
                .as_ref()
                .filter(|(from, _)| Some(*from) == previous)
            {
                ensure!(tick == from + 1, "Discontinuous effects history");
                ensure!(
                    changes.iter().all(|&(_, value)| value < 48),
                    "Invalid recorded material"
                );
                true
            } else {
                false
            };
            let observation = self.schema.observe_history_material(
                &self.image,
                self.roster
                    .as_deref()
                    .context("Missing native replay roster")?,
                validated,
            )?;
            visit(tick, observation);
            previous = Some(tick);
        }
        Ok(true)
    }
    pub fn transition(&mut self, tick: u64) -> Result<Value> {
        let frame = self.cache_transition(tick)?;
        let cache = self.cache.back().unwrap();
        decode_transition(&cache.data, &cache.frames[frame])
    }
    fn cache_transition(&mut self, tick: u64) -> Result<usize> {
        ensure!(tick < self.ticks, "Missing transition");
        let end = self
            .batches
            .partition_point(|&i| self.entries[i].tick <= tick);
        let index = *self
            .batches
            .get(end.checked_sub(1).context("Missing transition")?)
            .context("Missing transition")?;
        let entry = &self.entries[index];
        ensure!(
            tick - entry.tick < u64::from(entry.count),
            "Missing transition"
        );
        if let Some(position) = self.cache.iter().position(|cache| cache.entry == index) {
            let batch = self.cache.remove(position).unwrap();
            self.cache.push_back(batch);
        } else {
            let (h, data) = read_chunk(&self.file, entry.offset)?;
            ensure!(
                h[..4] == *b"TICK"
                    && u32::from_le_bytes(h[8..12].try_into()?) == entry.sequence
                    && u32::from_le_bytes(h[12..16].try_into()?) == entry.count
                    && u64::from_le_bytes(h[16..24].try_into()?) == entry.tick,
                "Invalid indexed frame"
            );
            let frames = transitions(&data, entry.count)?;
            self.cache.push_back(CachedBatch {
                entry: index,
                data,
                frames,
            });
            while self.cache.len() > 1
                && (self.cache.len() > 8
                    || self
                        .cache
                        .iter()
                        .map(|b| {
                            b.data.capacity()
                                + b.frames.capacity() * std::mem::size_of::<Transition>()
                        })
                        .sum::<usize>()
                        > LIMIT)
            {
                self.cache.pop_front();
            }
        }
        Ok((tick - entry.tick) as usize)
    }
    /// A diagnostic recording's checkpoint at its first tick.
    pub fn checkpoint(&self) -> Result<Option<crate::session::Checkpoint>> {
        checkpoint(&self.header)
    }
    pub fn continuation(&self) -> Result<crate::session::Checkpoint> {
        ensure!(
            !self.schema.is_view(),
            "Playback replays cannot resume a simulation; use a checkpoint or explicit diagnostic recording"
        );
        ensure!(
            self.header["compatibility"] == COMPATIBILITY,
            "Unsupported diagnostic recording from another build; continue it with the build that wrote it"
        );
        continuation(
            &self.schema,
            &checkpoint(&self.header)?.context("Missing recorded checkpoint")?,
            &self.image,
        )
    }
}

// Explicit offsets keep background exports independent of playback and of the
// suspended writer. Never reopen by pathname or copy beyond the pinned entries.
fn recorded_chunk_end(file: &File, entry: &Entry) -> Result<u64> {
    let mut header = [0; 72];
    read_exact_at(file, &mut header, entry.offset)?;
    let stored = u64::from_le_bytes(header[24..32].try_into()?);
    ensure!(
        stored <= chunk_limit(&entry.kind) as u64,
        "Replay chunk exceeds limit"
    );
    entry
        .offset
        .checked_add(72)
        .and_then(|offset| offset.checked_add(stored))
        .context("Replay chunk offset overflow")
}

fn copy_recording_prefix(source: &File, destination: &mut File, end: u64) -> Result<()> {
    let mut offset = 0;
    let mut buffer = vec![0; 1024 * 1024];
    while offset < end {
        let count = (end - offset).min(buffer.len() as u64) as usize;
        read_exact_at(source, &mut buffer[..count], offset)?;
        destination.write_all(&buffer[..count])?;
        offset += count as u64;
    }
    Ok(())
}

/// Rebuild a validated native checkpoint from an exact recorded or live-history image.
pub fn continuation(
    schema: &Schema,
    checkpoint: &crate::session::Checkpoint,
    image: &[u8],
) -> Result<crate::session::Checkpoint> {
    let (fields, _) = schema.decode_binary(image)?;
    checkpoint.with_world(fields)
}

// The browser spike has no replay-file workflow or native zstd library.
#[cfg(not(target_arch = "wasm32"))]
fn compress_chunk(data: &[u8]) -> Result<Vec<u8>> {
    Ok(zstd::bulk::compress(data, 1)?)
}
#[cfg(not(target_arch = "wasm32"))]
fn decompress_chunk(data: &[u8], size: usize) -> Result<Vec<u8>> {
    Ok(zstd::bulk::decompress(data, size)?)
}
#[cfg(target_arch = "wasm32")]
fn compress_chunk(_: &[u8]) -> Result<Vec<u8>> {
    bail!("Replay-file compression is unavailable in the browser spike")
}
#[cfg(target_arch = "wasm32")]
fn decompress_chunk(_: &[u8], _: usize) -> Result<Vec<u8>> {
    bail!("Replay-file decompression is unavailable in the browser spike")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn obsolete_replay_formats_are_rejected_before_playback_or_rewind() {
        let directory = std::env::temp_dir().join(format!(
            "current-replay-format-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&directory).unwrap();
        let path = directory.join("current.rrr");
        let header = json!({"compatibility":COMPATIBILITY,"observation_schema":5,
            "schema":{"fields":[["/test","raw"]],"constants":[]}});
        let mut writer = Writer::new(&path, header.clone(), vec![0]).unwrap();
        for tick in 1..=501 {
            writer
                .push_blocking(tick, vec![(tick % 256) as u8], json!({}))
                .unwrap();
        }
        writer.finish("completed").unwrap();
        let mut reader = Reader::open_verified(&path).unwrap();
        reader.seek(501).unwrap();
        let last = reader.image.clone();
        reader.seek(1).unwrap();
        assert_eq!(reader.image, [1]);
        reader.seek(0).unwrap();
        assert_eq!(reader.image, [0]);
        drop(reader);

        // Recorded-state viewing is independent of the simulation's numeric target.
        let foreign = directory.join("other-target.rrr");
        let mut foreign_header = header.clone();
        foreign_header["compatibility"] = json!(format!(
            "{}/other-target",
            COMPATIBILITY.rsplit_once('/').unwrap().0
        ));
        Writer::new(&foreign, foreign_header, vec![0])
            .unwrap()
            .finish("completed")
            .unwrap();
        let reader = Reader::open_verified(&foreign).unwrap();
        assert!(reader.continuation().is_err());
        drop(reader);

        let current = fs::read(&path).unwrap();
        let obsolete = directory.join("obsolete.rrr");
        let mut offset = 64;
        let mut tick = None;
        while offset + 72 <= current.len() {
            if &current[offset..offset + 4] == b"TICK" {
                tick = Some(offset);
                break;
            }
            offset += 72
                + u64::from_le_bytes(current[offset + 24..offset + 32].try_into().unwrap())
                    as usize;
        }
        for (offset, value) in [
            (8, 1),
            (10, 1),
            (10, 2),
            (10, 3),
            (64 + 6, 2),
            (tick.unwrap() + 4, 1),
            (tick.unwrap() + 4, 2),
            (tick.unwrap() + 6, 2),
        ] {
            let mut bytes = current.clone();
            bytes[offset] = value;
            fs::write(&obsolete, &bytes).unwrap();
            for verify in [false, true] {
                let error = Reader::open_impl(&obsolete, verify).err().unwrap();
                assert!(error.to_string().contains("Unsupported"), "{error}");
            }
            // Reject old encodings even before the keyframe used to restore the join.
            assert!(Prefix::open(&obsolete, 501, last.clone()).is_err());
            assert_eq!(fs::read(&obsolete).unwrap(), bytes);
        }

        // A valid checksum must not admit another build's trace or an old
        // observation schema.
        let partial = directory.join("obsolete.rrr.partial");
        let (_, target) = COMPATIBILITY.rsplit_once('/').unwrap();
        for (key, value) in [
            (
                "compatibility",
                json!(format!(
                    "{}/{}/{target}",
                    "0".repeat(64),
                    env!("GAME_RUSTC")
                )),
            ),
            (
                "compatibility",
                json!(format!(
                    "native-physical-ai-v148/race-v23/lighting-v3/scenery-v3/course-v2/{target}"
                )),
            ),
            ("compatibility", json!("")),
            ("observation_schema", json!(0)),
            ("observation_schema", json!(1)),
            // An earlier build's JSON checkpoint.
            ("checkpoint", json!({"schema": 1, "world": {}})),
        ] {
            let mut old = header.clone();
            old[key] = value;
            let destination = directory.join("rejected.rrr");
            assert!(Writer::new(&destination, old.clone(), vec![0]).is_err());
            assert!(!destination.exists());
            assert!(!destination.with_extension("rrr.partial").exists());
            fs::write(&partial, &current[..64]).unwrap();
            let file = File::options()
                .read(true)
                .append(true)
                .open(&partial)
                .unwrap();
            let mut chunks = ChunkWriter {
                file,
                sequence: 0,
                bookmarks: Vec::new(),
                contact: false,
                entries: Vec::new(),
                startup: Vec::new(),
            };
            chunks
                .chunk(b"INIT", 0, 0, &encode_value(&old).unwrap())
                .unwrap();
            drop(chunks);
            let error = Reader::open(&partial).err().unwrap();
            assert!(error.to_string().contains("Unsupported"), "{error}");
            let error = Prefix::open(&partial, 0, vec![0]).err().unwrap();
            assert!(error.to_string().contains("Unsupported"), "{error}");
        }
        assert_eq!(fs::read(&path).unwrap(), current);
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn stalled_writer_buffers_a_thousand_ticks_as_compact_patches() {
        let path = std::env::temp_dir().join(format!(
            "replay-stall-{}-{}.rrr",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let header = json!({"compatibility":COMPATIBILITY,"observation_schema":5,"schema":{"fields":[["/test","raw"]],"constants":[]},
            "roster":[{"id":"driver","definition_hex":crate::assets::hex(&[0;1344])}]});
        let mut image = vec![0; 1_300_000];
        let mut writer = Writer::new(&path, header, image.clone()).unwrap();
        let (ready, pending) = mpsc::sync_channel(1);
        let (release, blocked) = mpsc::sync_channel(1);
        writer
            .sender
            .as_ref()
            .unwrap()
            .send(Message::Barrier(ready, std::sync::Mutex::new(blocked)))
            .unwrap();
        pending.recv().unwrap();
        // Release even on a test failure so the writer can drain on Drop.
        struct Release(SyncSender<()>);
        impl Drop for Release {
            fn drop(&mut self) {
                let _ = self.0.send(());
            }
        }
        let release = Release(release);
        for tick in 1..=1000u64 {
            image[..8].copy_from_slice(&tick.to_le_bytes());
            writer
                .push(tick, image.clone(), json!({"tick":tick}))
                .unwrap();
        }
        let (used, peak) = writer.queue_memory();
        assert_eq!(used, peak);
        assert!(peak < 1024 * 1024, "compact buffers: {peak}");
        drop(release);
        let mut pinned = writer.view().unwrap().recv().unwrap().unwrap();
        pinned.seek(1000).unwrap();
        assert_eq!(pinned.image, image);
        // Reading KEYF(0) must not move the live append cursor on Windows.
        pinned.seek(0).unwrap();
        let retained = image.clone();
        image[..8].copy_from_slice(&1001u64.to_le_bytes());
        writer
            .push(1001, image.clone(), json!({"tick":1001}))
            .unwrap();
        writer.finish("stalled writer test").unwrap();
        let mut reader = Reader::open_verified(&path).unwrap();
        assert_eq!(reader.ticks, 1001);
        reader.seek(1001).unwrap();
        assert_eq!(reader.image, image);
        assert_eq!(pinned.ticks, 1000);
        pinned.seek(1000).unwrap();
        assert_eq!(pinned.image, retained);
        drop(pinned);
        drop(reader);
        fs::remove_file(path).unwrap();
    }
    #[test]
    fn rejected_prepared_patch_keeps_producer_state_and_can_be_retried() {
        let path =
            std::env::temp_dir().join(format!("rejected-patch-{}.rrr", crate::profiles::new_id()));
        let header = json!({"compatibility":COMPATIBILITY,"observation_schema":5,"schema":{"fields":[["/test","raw"]],"constants":[]}});
        let initial = vec![0; 4096];
        let mut writer = Writer::new(&path, header, initial.clone()).unwrap();
        let budget = writer.budget.clone();
        writer.budget = Arc::new(queue::Budget::new(0));
        let next = vec![1; 4100];
        let captured = writer.prepare(next.clone()).unwrap();
        assert!(writer.push_prepared(1, captured, json!({}), false).is_err());
        assert_eq!(*writer.previous, initial);
        assert_eq!(writer.tick, 0);
        writer.budget = budget;
        let captured = writer.prepare(next.clone()).unwrap();
        writer.push_prepared(1, captured, json!({}), true).unwrap();
        assert_eq!(*writer.previous, next);
        writer.finish("completed").unwrap();
        let mut reader = Reader::open_verified(&path).unwrap();
        reader.seek(1).unwrap();
        assert_eq!(reader.image, next);
        drop(reader);
        fs::remove_file(path).unwrap();
    }
    #[test]
    fn manual_names_stay_in_the_replay_directory() {
        let directory = Path::new("replays");
        for name in [
            "",
            "../race",
            "..\\race",
            "C:\\race",
            "/race",
            "race:stream",
            "race.",
            " race",
            "race ",
            ".rrr",
            "CON",
            "nul.RRR",
            "LPT1.recording",
            "COM¹",
            "test\nname",
            "autosave",
            "AUTOSAVE.RRR",
        ] {
            assert!(named_path(directory, name).is_err(), "{name:?}");
        }
        assert_eq!(
            named_path(directory, "Surkit pit incident").unwrap(),
            directory.join("Surkit pit incident.rrr")
        );
        assert_eq!(
            named_path(directory, "Surkit.RRR").unwrap(),
            directory.join("Surkit.rrr")
        );
    }
    #[test]
    fn transition_batches_reject_invalid_counts_lengths_and_trailing_data() {
        let mut data = Vec::new();
        blob(&mut data, &[1, 2]).unwrap();
        blob(&mut data, &[3]).unwrap();
        blob(&mut data, &[0]).unwrap();
        let frames = transitions(&data, 1).unwrap();
        assert_eq!(&data[frames[0].patch.clone()], &[1, 2]);
        assert_eq!(&data[frames[0].event.clone()], &[3]);
        assert_eq!(&data[frames[0].race.clone()], &[0]);
        for count in [0, 2, 101, u32::MAX] {
            assert!(transitions(&data, count).is_err());
        }
        for len in 0..data.len() {
            assert!(transitions(&data[..len], 1).is_err());
        }
        data.push(0);
        assert!(transitions(&data, 1).is_err());
    }
    #[test]
    fn binary_values_preserve_bits_and_reject_garbage() {
        let v = json!({"zero":-0.0,"hex":"00ff","n":u64::MAX,"a":[true,null,-2,1.25]});
        let b = encode_value(&v).unwrap();
        let d = decode_value(&b).unwrap();
        assert_eq!(d["zero"].as_f64().unwrap().to_bits(), (-0.0f64).to_bits());
        assert_eq!(v, d);
        for n in 0..b.len() {
            assert!(decode_value(&b[..n]).is_err());
        }
        let mut extra = b;
        extra.push(0);
        assert!(decode_value(&extra).is_err());
        let floats = json!([
            -0.0,
            0.0,
            f64::from(f32::MIN_POSITIVE),
            f64::from(f32::from_bits(1)),
            0.1,
            f64::MAX
        ]);
        let compact = encode_compact_event(&floats).unwrap();
        let decoded = decode_value(&compact).unwrap();
        for (old, new) in floats
            .as_array()
            .unwrap()
            .iter()
            .zip(decoded.as_array().unwrap())
        {
            assert_eq!(
                old.as_f64().unwrap().to_bits(),
                new.as_f64().unwrap().to_bits()
            );
        }
        assert!(compact.len() < encode_value(&floats).unwrap().len());
    }
    #[test]
    fn dense_initial_assets_round_trip_above_regular_chunk_and_node_limits() {
        let value = Value::Array(vec![json!(0); 8_000_001]);
        assert!(encode_value(&value).is_err());
        let encoded = encode_value_limited(&value, INIT_LIMIT).unwrap();
        assert!(encoded.len() > LIMIT);
        assert!(decode_value(&encoded).is_err());
        let decoded = decode_value_limited(&encoded, INIT_LIMIT, INIT_NODES).unwrap();
        assert_eq!(decoded, value);
        drop(decoded);
        let path =
            std::env::temp_dir().join(format!("dense-replay-assets-{}.bin", std::process::id()));
        let file = File::options()
            .create_new(true)
            .write(true)
            .read(true)
            .open(&path)
            .unwrap();
        let mut writer = ChunkWriter {
            file,
            sequence: 0,
            bookmarks: Vec::new(),
            contact: false,
            entries: Vec::new(),
            startup: Vec::new(),
        };
        assert!(writer.chunk(b"TICK", 0, 1, &encoded).is_err());
        let offset = writer.chunk(b"INIT", 0, 0, &encoded).unwrap();
        let (header, loaded) = read_chunk(&writer.file, offset).unwrap();
        assert_eq!(&header[..4], b"INIT");
        assert_eq!(loaded, encoded);
        drop(writer);
        fs::remove_file(path).unwrap();
    }
    #[test]
    fn patches_grow_shrink_and_preserve_unchanged_bytes() {
        let mut previous = vec![0; 10000];
        for n in [10000, 12300, 50, 0, 8000] {
            let mut next = vec![0; n];
            for i in (0..n).step_by(23) {
                next[i] = (i % 255) as u8;
            }
            let p = delta(&previous, &next).unwrap();
            apply(&mut previous, &p).unwrap();
            assert_eq!(previous, next);
        }
        let mut invalid = Vec::new();
        u32out(&mut invalid, 4).unwrap();
        u32out(&mut invalid, 3).unwrap();
        blob(&mut invalid, &[1, 2]).unwrap();
        assert!(apply(&mut previous, &invalid).is_err());
        // A valid first span followed by a malformed span must not commit.
        let original = previous.clone();
        let mut invalid = Vec::new();
        u32out(&mut invalid, previous.len()).unwrap();
        u32out(&mut invalid, 0).unwrap();
        blob(&mut invalid, &[99]).unwrap();
        u32out(&mut invalid, previous.len()).unwrap();
        blob(&mut invalid, &[1]).unwrap();
        assert!(apply(&mut previous, &invalid).is_err());
        assert_eq!(previous, original);
    }
}
