//! GR1 `.trk` authoring. Opening keeps every source byte; saving an edited
//! document writes version 1.20. See TRACK_EDITOR.md.
use super::{Brush, HeightRange, Layer, Record, height_color, preview::Snapshot, stroke};
use crate::assets::{
    cp1252, cp1252_byte,
    track::{Track, calculated_lap_length_meters},
    visual::{self, GR1_OBJECT_NAMES, Palette},
};
use crate::scenery_native::{self, Primitive, Terrain};
use anyhow::{Context, Result, bail, ensure};
use std::sync::Arc;

pub const SURFACE_SIDE: usize = 512;
pub const HEIGHT_SIDE: usize = 64;
/// Kind of a pit crew in the Objects layer. GR1 stores crews in their own list,
/// and kind 0 only marks starting slots, so it is never scenery.
pub const PIT_CREW: u8 = 0;
/// Authored land IDs from 13 up are reserved: kept, never painted.
pub const PAINTABLE: u8 = 13;
pub const SURFACE_NAMES: [&str; 16] = [
    "Tarmac",
    "Tarmac 2",
    "Grass",
    "Dirt",
    "Mud",
    "Loose gravel",
    "Sand",
    "Snow",
    "Ice",
    "White paint",
    "Yellow paint",
    "Red paint",
    "Oil",
    "Reserved 13",
    "Reserved 14",
    "Reserved 15",
];
// Schematic colours by authored land ID, matching the GR2 editor's where
// the surfaces correspond.
pub const SURFACE_COLORS: [[u8; 3]; 16] = [
    [112, 116, 122],
    [91, 95, 101],
    [119, 155, 88],
    [150, 124, 96],
    [125, 91, 65],
    [178, 172, 162],
    [211, 193, 137],
    [234, 239, 244],
    [167, 207, 220],
    [249, 247, 232],
    [238, 201, 57],
    [201, 93, 81],
    [42, 44, 49],
    [140, 112, 88],
    [132, 104, 82],
    [124, 96, 76],
];
const GRID: usize = 6;
/// Crews the game services on a GR1 track.
const PIT_LIMIT: usize = 6;
const VERSION: u16 = 0x0120;
/// Seven 6000 times followed by empty names, cars and dates: the trailer of
/// an original track without stored laps.
const TRAILER_BYTES: usize = 9625;
/// Raw coordinates span the world square in 1024 steps.
const RAW_SIDE: f64 = 1024.;
const ANGLE_TURN: u32 = 62832;
const AUTHOR_BYTES: usize = 30;
const DESCRIPTION_BYTES: usize = 500;

/// Scenery kinds GR1 places; 33 is unused and kinds above 36 do not exist.
pub fn placeable(kind: u8) -> bool {
    matches!(kind, 1..=32 | 34..=36)
}
pub fn object_name(kind: u8) -> String {
    match kind {
        PIT_CREW => "Pit crew".into(),
        kind if placeable(kind) => GR1_OBJECT_NAMES[usize::from(kind - 1)].into(),
        _ => format!("Preserved type {kind}"),
    }
}
/// Pit crew first, then every placeable scenery kind.
pub fn object_kinds() -> impl Iterator<Item = u8> {
    std::iter::once(PIT_CREW).chain((1..=36).filter(|&kind| placeable(kind)))
}

/// Record heading in degrees, 0° along +Z, from a raw angle in 1/10000 rad.
/// Starts then point the way their cars face, as GR2 starts do.
fn heading(angle: u16) -> f32 {
    ((f64::from(angle) / 10000.).to_degrees() + 90.).rem_euclid(360.) as f32
}
fn angle(heading: f32) -> Result<u16> {
    ensure!(heading.is_finite(), "Invalid heading");
    let radians = (f64::from(heading) - 90.).rem_euclid(360.).to_radians();
    Ok(((radians * 10000.).round() as u32 % ANGLE_TURN) as u16)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Placement {
    kind: u8,
    auxiliary: u8,
    x: u16,
    z: u16,
    angle: u16,
}
/// The Objects layer keeps scenery and pit crews in authoring order. The file
/// stores each in its own list, so only the order within each list is saved.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Item {
    Scenery(Placement),
    Pit([u16; 3]),
}
impl Item {
    fn pose(self) -> [u16; 3] {
        match self {
            Self::Scenery(p) => [p.x, p.z, p.angle],
            Self::Pit(p) => p,
        }
    }
    fn is_pit(self) -> bool {
        matches!(self, Self::Pit(_))
    }
}

/// Editable header fields, apart from text and world size.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Properties {
    /// Water level in 0.05 world units.
    pub water: u8,
    pub view_angle: i16,
    pub rotation: i16,
    /// Authored camera zoom in hundredths.
    pub zoom: u8,
    pub finish_line: u8,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Header {
    size: u8,
    properties: Properties,
    author: Vec<u8>,
    description: Vec<u8>,
    /// Two bytes before the author and two after the description.
    opaque: [u8; 4],
    lap_length: u32,
}

#[derive(Clone, PartialEq, Eq)]
struct Content {
    header: Arc<Header>,
    land: Arc<Vec<u8>>,
    heights: Arc<Vec<u8>>,
    starts: Arc<Vec<Placement>>,
    objects: Arc<Vec<Item>>,
    checkpoints: Arc<Vec<[u16; 4]>>,
    limiters: Arc<Vec<[u16; 4]>>,
    racing: Arc<Vec<[u16; 2]>>,
    pit_line: Arc<Vec<[u16; 2]>>,
}

impl Content {
    fn same_terrain(&self, other: &Self) -> bool {
        self.header.size == other.header.size
            && self.header.properties.water == other.header.properties.water
            && self.land == other.land
            && self.heights == other.heights
    }
}

#[derive(Clone)]
pub struct Trk {
    content: Content,
    source: Arc<Source>,
}

/// The opened file; unchanged documents save it unchanged.
struct Source {
    bytes: Vec<u8>,
    content: Content,
    /// Where the stored lap records start.
    trailer: usize,
}

/// Raw author and description bytes, which `Track` only keeps decoded.
fn metadata(track: &Track) -> (Vec<u8>, Vec<u8>, [u8; 4]) {
    let opaque: [u8; 4] = track.reserved[..4].try_into().unwrap();
    if track.version == 0 && opaque != [0xff; 4] {
        // Headerless tracks may omit the block; every original file marks it so.
        return (vec![0; AUTHOR_BYTES], vec![0; DESCRIPTION_BYTES], [0xff; 4]);
    }
    let lap = if track.version == 0 { 2 } else { 4 };
    let end = track.main_end - lap - 2;
    (
        track.raw[end - DESCRIPTION_BYTES - AUTHOR_BYTES..end - DESCRIPTION_BYTES].to_vec(),
        track.raw[end - DESCRIPTION_BYTES..end].to_vec(),
        opaque,
    )
}

/// Fields equal to the current record keep their raw values, so editing one
/// field never requantizes another.
fn kept<const N: usize>(
    old: Option<(&Record, [u16; N])>,
    values: &[f32],
    field: usize,
) -> Option<u16> {
    old.filter(|(r, _)| r.values[field].to_bits() == values[field].to_bits())
        .map(|(_, raw)| raw[field])
}

fn rows<const N: usize>(out: &mut Vec<u8>, rows: &[[u16; N]]) {
    for row in rows {
        for value in row {
            out.extend(value.to_le_bytes());
        }
    }
}

/// Runs of at most 4095 cells, continuing across rows, as the original editor writes.
fn land_runs(land: &[u8]) -> Vec<u16> {
    let mut runs = Vec::new();
    let mut cells = land.iter().copied().peekable();
    while let Some(id) = cells.next() {
        let mut length = 1u16;
        while length < 4095 && cells.peek() == Some(&id) {
            cells.next();
            length += 1;
        }
        runs.push(length << 4 | u16::from(id));
    }
    runs
}

fn encode_text(text: &str, limit: usize, field: &str) -> Result<Vec<u8>> {
    let bytes = text
        .chars()
        .map(|c| cp1252_byte(c).filter(|&b| b != 0))
        .collect::<Option<Vec<_>>>()
        .with_context(|| format!("GR1 {field} uses Western (CP1252) characters only"))?;
    ensure!(
        bytes.len() < limit,
        "GR1 {field} holds at most {} characters",
        limit - 1
    );
    let mut field = vec![0; limit];
    field[..bytes.len()].copy_from_slice(&bytes);
    Ok(field)
}

impl Trk {
    pub fn decode(bytes: &[u8]) -> Result<Self> {
        ensure!(
            !bytes.starts_with(b"GR2TRK"),
            "Choose a GR1 .trk file to keep as GR1"
        );
        let track = Track::decode(bytes)?;
        ensure!(
            track.objects.len() >= GRID && track.objects[..GRID].iter().all(|o| o.kind <= 1),
            "GR1 tracks need six leading starting slots"
        );
        let placement = |o: &crate::assets::track::Object| Placement {
            kind: o.kind,
            auxiliary: o.auxiliary,
            x: o.x,
            z: o.z,
            angle: o.angle,
        };
        let (author, description, opaque) = metadata(&track);
        let objects = track.objects[GRID..]
            .iter()
            .map(|o| Item::Scenery(placement(o)))
            .chain(track.pits.iter().map(|&p| Item::Pit(p)))
            .collect();
        let content = Content {
            header: Arc::new(Header {
                size: track.size,
                properties: Properties {
                    water: track.water,
                    view_angle: track.view_angle,
                    rotation: track.rotation,
                    zoom: track.zoom,
                    finish_line: track.finish_line,
                },
                author,
                description,
                opaque,
                lap_length: track.ai_track_length(),
            }),
            land: Arc::new(track.land.clone()),
            heights: Arc::new(track.heights.clone()),
            starts: Arc::new(track.objects[..GRID].iter().map(placement).collect()),
            objects: Arc::new(objects),
            checkpoints: Arc::new(track.checkpoints.clone()),
            limiters: Arc::new(track.limiters.clone()),
            racing: Arc::new(track.ai_line.clone()),
            pit_line: Arc::new(track.pit_line.clone()),
        };
        let document = Self {
            source: Arc::new(Source {
                bytes: bytes.to_vec(),
                content: content.clone(),
                trailer: track.main_end,
            }),
            content,
        };
        Ok(document)
    }

    fn pit_count(&self) -> usize {
        self.content.objects.iter().filter(|o| o.is_pit()).count()
    }

    /// The version-1.20 main data, ending with its cached lap length.
    fn main_data(&self) -> Result<Vec<u8>> {
        let c = &self.content;
        let h = &c.header;
        let p = h.properties;
        let mut out = Vec::with_capacity(64 * 1024);
        out.extend(VERSION.to_le_bytes());
        out.extend(b"GR");
        out.extend([0; 4]);
        out.extend([h.size, p.water]);
        out.extend(p.view_angle.to_le_bytes());
        out.extend(p.rotation.to_le_bytes());
        out.extend([p.zoom, p.finish_line]);
        let runs = land_runs(&c.land);
        out.extend((runs.len() as u32).to_le_bytes());
        for run in runs {
            out.extend(run.to_le_bytes());
        }
        out.extend((c.heights.len() as u16).to_le_bytes());
        out.extend(c.heights.iter());
        let scenery: Vec<_> = c
            .objects
            .iter()
            .filter_map(|o| match o {
                Item::Scenery(p) => Some(*p),
                Item::Pit(_) => None,
            })
            .collect();
        let pits: Vec<_> = c
            .objects
            .iter()
            .filter_map(|o| match o {
                Item::Pit(p) => Some(*p),
                Item::Scenery(_) => None,
            })
            .collect();
        out.extend(
            u16::try_from(GRID + scenery.len())
                .context("Too many GR1 objects")?
                .to_le_bytes(),
        );
        for o in c.starts.iter().chain(&scenery) {
            out.extend([o.kind, o.auxiliary]);
            rows(&mut out, &[[o.x, o.z, o.angle]]);
        }
        out.push(u8::try_from(pits.len()).context("Too many GR1 pit crews")?);
        rows(&mut out, &pits);
        out.push(u8::try_from(c.checkpoints.len()).context("Too many GR1 checkpoints")?);
        rows(&mut out, &c.checkpoints);
        out.push(u8::try_from(c.limiters.len()).context("Too many GR1 pit limiters")?);
        rows(&mut out, &c.limiters);
        out.extend(
            u16::try_from(c.racing.len())
                .context("Too many GR1 AI line nodes")?
                .to_le_bytes(),
        );
        rows(&mut out, &c.racing);
        out.push(u8::try_from(c.pit_line.len()).context("Too many GR1 pit line nodes")?);
        rows(&mut out, &c.pit_line);
        out.extend(&h.opaque[..2]);
        out.extend(&h.author);
        out.extend(&h.description);
        out.extend(&h.opaque[2..]);
        // The cached length follows the AI line; keep the source's while that
        // line and the world size are unchanged.
        let source = &self.source.content;
        let lap_length = if c.racing == source.racing && h.size == source.header.size {
            h.lap_length
        } else {
            calculated_lap_length_meters(&c.racing, h.size)
        };
        out.extend(lap_length.to_le_bytes());
        let end = out.len() as u32;
        out[4..8].copy_from_slice(&end.to_le_bytes());
        Ok(out)
    }

    /// The unchanged source bytes, or version 1.20 for any edit. Stored laps
    /// survive edits to text and the camera; once the course changes they no
    /// longer apply, and the trailer becomes that of a track without records.
    pub fn encode(&self) -> Result<Vec<u8>> {
        let source = &self.source;
        if self.content == source.content {
            return Ok(source.bytes.clone());
        }
        let mut bytes = self.main_data()?;
        if self.same_course(&source.content) {
            bytes.extend(&source.bytes[source.trailer..]);
        } else {
            let start = bytes.len();
            bytes.resize(start + TRAILER_BYTES, 0);
            for slot in 0..7 {
                bytes[start + slot * 2..start + slot * 2 + 2]
                    .copy_from_slice(&6000u16.to_le_bytes());
            }
        }
        Ok(bytes)
    }

    pub fn same_content(&self, other: &Self) -> bool {
        self.content == other.content
    }
    pub fn same_terrain(&self, other: &Self) -> bool {
        self.content.same_terrain(&other.content)
    }
    pub fn same_preview(&self, other: &Self) -> bool {
        self.same_terrain(other) && self.content.objects == other.content.objects
    }
    /// Everything a lap drives over or through: all but text, the camera and
    /// the finish-line display flag.
    fn same_course(&self, other: &Content) -> bool {
        let (a, b) = (&self.content, other);
        a.same_terrain(b)
            && a.starts == b.starts
            && a.objects == b.objects
            && a.checkpoints == b.checkpoints
            && a.limiters == b.limiters
            && a.racing == b.racing
            && a.pit_line == b.pit_line
    }

    pub fn size(&self) -> f32 {
        f32::from(self.content.header.size)
    }
    pub fn world_size(&self) -> u8 {
        self.content.header.size
    }
    /// Raw coordinates are fractions of the world square, so placements keep
    /// their map positions and checkpoint widths scale with the terrain.
    pub fn set_world_size(&mut self, size: u8) -> Result<()> {
        ensure!(size > 0, "World size must be between 1 and 255");
        if size != self.content.header.size {
            Arc::make_mut(&mut self.content.header).size = size;
        }
        Ok(())
    }
    pub fn properties(&self) -> Properties {
        self.content.header.properties
    }
    pub fn set_properties(&mut self, properties: Properties) {
        if properties != self.content.header.properties {
            Arc::make_mut(&mut self.content.header).properties = properties;
        }
    }
    pub fn author(&self) -> String {
        cp1252(&self.content.header.author, true).unwrap_or_default()
    }
    /// Line breaks read as `\n`; the file stores them as CR LF.
    pub fn description(&self) -> String {
        cp1252(&self.content.header.description, true)
            .unwrap_or_default()
            .replace("\r\n", "\n")
    }
    /// Unchanged text keeps its original bytes, including any after the NUL.
    pub fn set_author(&mut self, text: &str) -> Result<()> {
        if self.author() != text {
            let bytes = encode_text(text, AUTHOR_BYTES, "author")?;
            Arc::make_mut(&mut self.content.header).author = bytes;
        }
        Ok(())
    }
    pub fn set_description(&mut self, text: &str) -> Result<()> {
        let text = text.replace("\r\n", "\n").replace('\r', "\n");
        if self.description() != text {
            let bytes = encode_text(
                &text.replace('\n', "\r\n"),
                DESCRIPTION_BYTES,
                "description",
            )?;
            Arc::make_mut(&mut self.content.header).description = bytes;
        }
        Ok(())
    }

    fn scale(&self) -> f64 {
        f64::from(self.content.header.size) / RAW_SIDE
    }
    fn world(&self, raw: u16) -> f32 {
        (f64::from(raw) * self.scale()) as f32
    }
    /// A new position inside the world square.
    fn raw(&self, value: f32) -> Result<u16> {
        ensure!(value.is_finite(), "Invalid/nonfinite record");
        let raw = (f64::from(value) / self.scale()).round();
        ensure!(
            (-0.5..=RAW_SIDE + 0.5).contains(&raw),
            "Placement outside track bounds"
        );
        Ok(raw.clamp(0., RAW_SIDE) as u16)
    }

    pub fn fields(layer: Layer) -> usize {
        match layer {
            Layer::Starts | Layer::Objects => 3,
            Layer::Checkpoints | Layer::Limiters => 4,
            Layer::Racing | Layer::PitRoute => 2,
        }
    }
    fn limit(layer: Layer) -> usize {
        match layer {
            Layer::Starts => GRID,
            Layer::Objects => usize::from(u16::MAX) - GRID,
            Layer::Racing => usize::from(u16::MAX),
            _ => usize::from(u8::MAX),
        }
    }
    pub fn count(&self, layer: Layer) -> usize {
        let c = &self.content;
        match layer {
            Layer::Starts => c.starts.len(),
            Layer::Objects => c.objects.len(),
            Layer::Checkpoints => c.checkpoints.len(),
            Layer::Limiters => c.limiters.len(),
            Layer::Racing => c.racing.len(),
            Layer::PitRoute => c.pit_line.len(),
        }
    }
    fn gates(&self, layer: Layer) -> &[[u16; 4]] {
        if layer == Layer::Limiters {
            &self.content.limiters
        } else {
            &self.content.checkpoints
        }
    }
    fn line(&self, layer: Layer) -> &[[u16; 2]] {
        if layer == Layer::PitRoute {
            &self.content.pit_line
        } else {
            &self.content.racing
        }
    }
    fn pose_record(&self, kind: u8, [x, z, angle]: [u16; 3]) -> Record {
        Record {
            kind,
            style: 0,
            values: vec![self.world(x), self.world(z), heading(angle)],
        }
    }
    /// Gate records use the GR2 editor's centre, heading along the gate and width.
    fn gate_record(&self, gate: [u16; 4]) -> Record {
        let [x0, z0, x1, z1] = gate.map(|v| f64::from(v) * self.scale());
        let (dx, dz) = (x1 - x0, z1 - z0);
        Record {
            kind: 0,
            style: 0,
            values: vec![
                ((x0 + x1) * 0.5) as f32,
                ((z0 + z1) * 0.5) as f32,
                dx.atan2(dz).to_degrees().rem_euclid(360.) as f32,
                dx.hypot(dz) as f32,
            ],
        }
    }
    pub fn record(&self, layer: Layer, index: usize) -> Record {
        let c = &self.content;
        match layer {
            Layer::Starts => {
                let s = c.starts[index];
                self.pose_record(0, [s.x, s.z, s.angle])
            }
            Layer::Objects => match c.objects[index] {
                Item::Scenery(p) => self.pose_record(p.kind, [p.x, p.z, p.angle]),
                Item::Pit(p) => self.pose_record(PIT_CREW, p),
            },
            Layer::Checkpoints | Layer::Limiters => self.gate_record(self.gates(layer)[index]),
            Layer::Racing | Layer::PitRoute => {
                let [x, z] = self.line(layer)[index];
                Record {
                    kind: 0,
                    style: 0,
                    values: vec![self.world(x), self.world(z)],
                }
            }
        }
    }

    fn pose(&self, old: Option<(&Record, [u16; 3])>, values: &[f32]) -> Result<[u16; 3]> {
        Ok([
            kept(old, values, 0).map_or_else(|| self.raw(values[0]), Ok)?,
            kept(old, values, 1).map_or_else(|| self.raw(values[1]), Ok)?,
            kept(old, values, 2).map_or_else(|| angle(values[2]), Ok)?,
        ])
    }
    fn gate(&self, old: Option<(&Record, [u16; 4])>, v: &[f32]) -> Result<[u16; 4]> {
        let same = |field: usize| {
            old.is_some_and(|(r, _)| r.values[field].to_bits() == v[field].to_bits())
        };
        if let Some((record, raw)) = old
            && same(2)
            && same(3)
        {
            // A moved gate keeps its exact raw shape.
            let delta = |field: usize| {
                ((f64::from(v[field]) - f64::from(record.values[field])) / self.scale()).round()
            };
            let (dx, dz) = (delta(0), delta(1));
            let shifted = [
                f64::from(raw[0]) + dx,
                f64::from(raw[1]) + dz,
                f64::from(raw[2]) + dx,
                f64::from(raw[3]) + dz,
            ];
            ensure!(
                shifted.iter().all(|v| (0. ..=65535.).contains(v)),
                "Checkpoint would extend beyond raw track coordinates"
            );
            return Ok(shifted.map(|v| v as u16));
        }
        ensure!(
            v[3] > 0. && v[3] <= self.size() * 2.,
            "Checkpoint width must be positive and at most twice world size"
        );
        let (sin, cos) = f64::from(v[2]).to_radians().sin_cos();
        let half = f64::from(v[3]) * 0.5;
        let (x, z) = (f64::from(v[0]), f64::from(v[1]));
        let ends = [
            x - sin * half,
            z - cos * half,
            x + sin * half,
            z + cos * half,
        ]
        .map(|w| (w / self.scale()).round());
        ensure!(
            ends.iter().all(|v| (0. ..=65535.).contains(v)),
            "Checkpoint would extend beyond raw track coordinates"
        );
        ensure!(
            ends[..2] != ends[2..],
            "Checkpoint width rounds to zero at GR1 precision"
        );
        Ok(ends.map(|v| v as u16))
    }

    pub fn put_record(&mut self, layer: Layer, index: usize, record: &Record) -> Result<()> {
        ensure!(
            record.values.len() == Self::fields(layer)
                && record.values.iter().all(|v| v.is_finite()),
            "Invalid/nonfinite record"
        );
        let count = self.count(layer);
        ensure!(
            index < count || (index == count && count < Self::limit(layer)),
            "Record limit reached"
        );
        let old = (index < count).then(|| self.record(layer, index));
        let values = &record.values;
        match layer {
            Layer::Starts => {
                ensure!(index < count, "GR1 tracks have exactly six starting slots");
                let start = self.content.starts[index];
                let [x, z, angle] = self.pose(
                    old.as_ref().map(|r| (r, [start.x, start.z, start.angle])),
                    values,
                )?;
                Arc::make_mut(&mut self.content.starts)[index] = Placement {
                    x,
                    z,
                    angle,
                    ..start
                };
            }
            Layer::Objects => {
                let previous = (index < count).then(|| self.content.objects[index]);
                let same_kind = old
                    .as_ref()
                    .is_some_and(|o| o.kind == record.kind && o.style == record.style);
                if !same_kind {
                    ensure!(
                        record.style == 0 && (record.kind == PIT_CREW || placeable(record.kind)),
                        "Unsupported object type/style for placement"
                    );
                    if record.kind == PIT_CREW && !previous.is_some_and(Item::is_pit) {
                        ensure!(
                            self.pit_count() < PIT_LIMIT,
                            "At most six pit crews are supported"
                        );
                    }
                }
                let pose = self.pose(old.as_ref().zip(previous.map(Item::pose)), values)?;
                let item = if record.kind == PIT_CREW {
                    Item::Pit(pose)
                } else {
                    let auxiliary = match previous {
                        Some(Item::Scenery(p)) if same_kind => p.auxiliary,
                        _ => 0,
                    };
                    Item::Scenery(Placement {
                        kind: record.kind,
                        auxiliary,
                        x: pose[0],
                        z: pose[1],
                        angle: pose[2],
                    })
                };
                let objects = Arc::make_mut(&mut self.content.objects);
                if index == count {
                    objects.push(item);
                } else {
                    objects[index] = item;
                }
            }
            Layer::Checkpoints | Layer::Limiters => {
                let previous = (index < count).then(|| self.gates(layer)[index]);
                let gate = self.gate(old.as_ref().zip(previous), values)?;
                let gates = Arc::make_mut(if layer == Layer::Limiters {
                    &mut self.content.limiters
                } else {
                    &mut self.content.checkpoints
                });
                if index == count {
                    gates.push(gate);
                } else {
                    gates[index] = gate;
                }
            }
            Layer::Racing | Layer::PitRoute => {
                let previous = (index < count).then(|| self.line(layer)[index]);
                let old = old.as_ref().zip(previous);
                let point = [
                    kept(old, values, 0).map_or_else(|| self.raw(values[0]), Ok)?,
                    kept(old, values, 1).map_or_else(|| self.raw(values[1]), Ok)?,
                ];
                let line = Arc::make_mut(if layer == Layer::PitRoute {
                    &mut self.content.pit_line
                } else {
                    &mut self.content.racing
                });
                if index == count {
                    line.push(point);
                } else {
                    line[index] = point;
                }
            }
        }
        Ok(())
    }

    pub fn delete_record(&mut self, layer: Layer, index: usize) -> Result<()> {
        ensure!(index < self.count(layer), "No selected record");
        let c = &mut self.content;
        match layer {
            Layer::Starts => {
                bail!("GR1 starting positions can be moved, but not deleted; keep all six slots")
            }
            Layer::Objects => {
                Arc::make_mut(&mut c.objects).remove(index);
            }
            Layer::Checkpoints => {
                Arc::make_mut(&mut c.checkpoints).remove(index);
            }
            Layer::Limiters => {
                Arc::make_mut(&mut c.limiters).remove(index);
            }
            Layer::Racing => {
                Arc::make_mut(&mut c.racing).remove(index);
            }
            Layer::PitRoute => {
                Arc::make_mut(&mut c.pit_line).remove(index);
            }
        }
        Ok(())
    }

    pub fn set_first_ai_node(&mut self, index: usize) -> Result<()> {
        ensure!(
            index < self.content.racing.len(),
            "AI line node no longer exists"
        );
        if index != 0 {
            Arc::make_mut(&mut self.content.racing).rotate_left(index);
        }
        Ok(())
    }

    pub fn surface(&self, x: usize, z: usize) -> u8 {
        self.content.land[z * SURFACE_SIDE + x]
    }
    /// Normalized 0..1 over the byte range.
    pub fn height(&self, x: usize, z: usize) -> f32 {
        f32::from(self.content.heights[z * HEIGHT_SIDE + x]) / 255.
    }
    pub fn heights(&self) -> &[u8] {
        &self.content.heights
    }
    pub fn land(&self) -> &[u8] {
        &self.content.land
    }
    /// A decoded surface map: 512² IDs below 16.
    pub(super) fn set_land(&mut self, land: Vec<u8>) {
        debug_assert!(land.len() == SURFACE_SIDE * SURFACE_SIDE && land.iter().all(|&id| id < 16));
        self.content.land = Arc::new(land);
    }
    /// A decoded heightmap: 64² bytes.
    pub(super) fn set_heights(&mut self, heights: Vec<u8>) {
        debug_assert_eq!(heights.len(), HEIGHT_SIDE * HEIGHT_SIDE);
        self.content.heights = Arc::new(heights);
    }

    /// Land cells span the world square; height samples include both edges.
    /// Heights stay whole bytes: each brush sample rounds its change.
    pub fn brush(&mut self, from: [f32; 2], to: [f32; 2], radius: f32, brush: Brush) {
        let size = self.size();
        if let Brush::Surface(id) = brush {
            let land = Arc::make_mut(&mut self.content.land);
            stroke(
                SURFACE_SIDE,
                SURFACE_SIDE as f32,
                0.5,
                size,
                [from, to],
                radius,
                |i, _| land[i] = id,
            );
            return;
        }
        let old = self.content.heights.clone();
        let heights = Arc::make_mut(&mut self.content.heights);
        stroke(
            HEIGHT_SIDE,
            (HEIGHT_SIDE - 1) as f32,
            0.,
            size,
            [from, to],
            radius,
            |i, falloff| {
                let value = match brush {
                    Brush::Height(v) => v * 255.,
                    Brush::Raise(v) => f32::from(old[i]) + v * 255. * (1. - falloff),
                    _ => {
                        let (x, z) = (i % HEIGHT_SIDE, i / HEIGHT_SIDE);
                        let mut sum = 0.;
                        let mut n = 0.;
                        for zz in z.saturating_sub(1)..=(z + 1).min(HEIGHT_SIDE - 1) {
                            for xx in x.saturating_sub(1)..=(x + 1).min(HEIGHT_SIDE - 1) {
                                sum += f32::from(old[zz * HEIGHT_SIDE + xx]);
                                n += 1.;
                            }
                        }
                        sum / n
                    }
                };
                heights[i] = value.round().clamp(0., 255.) as u8;
            },
        );
    }
    pub fn flatten(&mut self, value: f32) {
        let byte = (value * 255.).round() as u8;
        Arc::make_mut(&mut self.content.heights).fill(byte);
    }
    pub fn height_range(&self) -> HeightRange {
        HeightRange::of(
            self.content
                .heights
                .iter()
                .map(|&h| f32::from(h) / 255.)
                .collect(),
        )
    }
    pub fn rgb(&self, side: usize, heights: bool) -> Vec<u8> {
        let range = heights.then(|| self.height_range());
        let mut out = Vec::with_capacity(side * side * 3);
        for z in 0..side {
            for x in 0..side {
                let color = if let Some(range) = range {
                    let h = self.height(
                        x * (HEIGHT_SIDE - 1) / (side - 1),
                        z * (HEIGHT_SIDE - 1) / (side - 1),
                    );
                    height_color(range.normalize(h))
                } else {
                    SURFACE_COLORS[usize::from(
                        self.surface(x * SURFACE_SIDE / side, z * SURFACE_SIDE / side),
                    )]
                };
                out.extend(color);
            }
        }
        out
    }

    /// The game's GR1 scenery for this document, with source-record indices.
    pub fn preview(&self, palette: &Palette) -> Result<Snapshot> {
        palette.validate()?;
        let terrain = Terrain {
            world_size: self.size(),
            heights: self.content.heights.as_ref().clone(),
            water_level: f32::from(self.content.header.properties.water) * 0.05,
        };
        let (colors, _, _) = visual::terrain_colors(palette, false)?;
        let rgba = self
            .content
            .land
            .iter()
            .flat_map(|&id| {
                let [r, g, b] = colors[usize::from(id)];
                [r, g, b, 255]
            })
            .collect();
        let mut objects = Vec::new();
        let mut object_indices = Vec::new();
        let mut omitted = std::collections::BTreeMap::new();
        for (i, item) in self.content.objects.iter().enumerate() {
            let Item::Scenery(p) = item else { continue };
            // Invisible walls have no mesh; unknown kinds are only preserved.
            if p.kind == 31 {
                continue;
            }
            if !placeable(p.kind) {
                *omitted.entry((p.kind, 0)).or_insert(0) += 1;
                continue;
            }
            objects.push(visual::place_object(
                &terrain,
                None,
                p.kind,
                0,
                [f64::from(p.x) * self.scale(), f64::from(p.z) * self.scale()],
                -f64::from(p.angle) / 10000.,
            ));
            object_indices.push(i);
        }
        let (primitives, primitive_ranges) = scenery_native::generate_indexed(&terrain, &objects)?;
        Ok(Snapshot {
            terrain,
            rgba,
            water_color: palette.colors[122],
            objects,
            object_indices,
            primitive_ranges,
            omitted: omitted
                .into_iter()
                .map(|((kind, style), count)| (kind, style, count))
                .collect(),
            primitives,
        })
    }
    /// The game's decoded track, as it would read this document once saved.
    pub fn game_track(&self) -> Result<Track> {
        Track::decode(&self.main_data()?)
    }
    /// The authored race camera.
    pub fn camera(&self) -> crate::track_camera::TrackCamera {
        let p = self.properties();
        crate::track_camera::TrackCamera::new(
            self.size(),
            p.view_angle,
            p.rotation,
            p.zoom,
            100,
            &self.content.heights,
        )
    }
    /// Put the single-car simulation start on an AI line node, facing the next node.
    pub fn start_on_node(&self, track: &mut Track, index: usize) -> Result<()> {
        let line = &self.content.racing;
        ensure!(
            index < line.len(),
            "Reset node no longer exists; choose another node or double-click Reset"
        );
        let [x, z] = line[index];
        let [nx, nz] = line[(index + 1) % line.len()];
        let (dx, dz) = (f32::from(nx) - f32::from(x), f32::from(nz) - f32::from(z));
        let start = &mut track.objects[0];
        start.x = x;
        start.z = z;
        if dx != 0. || dz != 0. {
            start.angle = angle(dx.atan2(dz).to_degrees())?;
        }
        Ok(())
    }
}

/// A placeable GR1 kind in a flat local frame at record heading 0.
pub fn catalogue_geometry(kind: u8) -> Result<Vec<Primitive>> {
    if matches!(kind, PIT_CREW | 31) {
        return Ok(Vec::new());
    }
    ensure!(placeable(kind), "Unsupported GR1 object type {kind}");
    let terrain = Terrain {
        world_size: 200.,
        heights: vec![0; HEIGHT_SIDE * HEIGHT_SIDE],
        water_level: 0.,
    };
    let object = visual::place_object(
        &terrain,
        None,
        kind,
        0,
        [100., 100.],
        -f64::from(angle(0.)?) / 10000.,
    );
    scenery_native::generate(&terrain, &[object])
}

#[cfg(test)]
mod tests;
