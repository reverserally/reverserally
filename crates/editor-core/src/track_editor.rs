//! Lossless revision-8 authoring; deliberately independent of gameplay normalization.
use crate::assets::{Reader, gr2::unpack, records::read_bounded, track::MAX_SIZE};
use anyhow::{Context, Result, bail, ensure};
use std::{io::Cursor, path::Path, sync::Arc};
pub mod gr1;
pub mod maps;
pub mod optimize;
pub mod preview;
pub mod simulation;
pub mod trk;
pub use crate::assets::gr2::conditions::{Defaults, RainProbability};
use trk::Trk;

/// Normalized height ramp: green at 0, yellow at 0.5, red at 1.
pub fn height_color(height: f32) -> [u8; 3] {
    let h = height.clamp(0., 1.);
    [
        ((2. * h).min(1.) * 255.).round() as u8,
        ((2. * (1. - h)).min(1.) * 255.).round() as u8,
        0,
    ]
}

/// Current document's 2nd/98th percentiles across all native height samples.
#[derive(Clone, Copy, Debug)]
pub struct HeightRange {
    pub low: f32,
    pub high: f32,
}
impl HeightRange {
    /// The 2nd and 98th percentiles of normalized height samples.
    fn of(mut samples: Vec<f32>) -> Self {
        samples.sort_unstable_by(f32::total_cmp);
        let percentile = |p: f64| {
            let rank = (samples.len() - 1) as f64 * p;
            let i = rank.floor() as usize;
            let a = samples[i];
            a + (samples[rank.ceil() as usize] - a) * (rank - i as f64) as f32
        };
        Self {
            low: percentile(0.02),
            high: percentile(0.98),
        }
    }
    pub fn inverse_span(self) -> f32 {
        if self.high > self.low {
            (self.high - self.low).recip()
        } else {
            0.
        }
    }
    pub fn normalize(self, height: f32) -> f32 {
        if self.high > self.low {
            ((height - self.low) * self.inverse_span()).clamp(0., 1.)
        } else {
            0.5
        }
    }
}

/// Relative heading drag in native X/Z axes (0° points along positive Z).
/// Keeps the grab offset, wraps through north, and leaves no-op headings intact.
pub struct HeadingDrag {
    original: f32,
    start: f32,
    pub heading: f32,
}
impl HeadingDrag {
    pub fn new(original: f32, direction: [f32; 2]) -> Option<Self> {
        let start = Self::angle(direction)?;
        Some(Self {
            original,
            start,
            heading: original,
        })
    }
    fn angle([x, z]: [f32; 2]) -> Option<f32> {
        (x.is_finite() && z.is_finite() && x.hypot(z) > 0.0001).then(|| x.atan2(z).to_degrees())
    }
    pub fn update(&mut self, direction: [f32; 2]) {
        if let Some(angle) = Self::angle(direction) {
            let delta = (angle - self.start + 180.).rem_euclid(360.) - 180.;
            self.heading = if delta.abs() < 0.0001 {
                self.original
            } else {
                (self.original + delta).rem_euclid(360.)
            };
        }
    }
}

pub const SURFACE_SIDE: usize = 2048;
pub const HEIGHT_SIDE: usize = 256;
// Display order differs from GR2's serialized enum (StreetCircuit was appended).
pub const TRACK_TYPES: [(u32, &str); 7] = [
    (1, "Circuit"),
    (6, "StreetCircuit"),
    (2, "RoadCourse"),
    (3, "Oval"),
    (4, "Stunt"),
    (5, "OffRoad"),
    (0, "Other"),
];
const PREVIEW_LIMIT: usize = 8 * 1024 * 1024;
pub const SURFACE_NAMES: [&str; 14] = [
    "Tarmac",
    "Tarmac 2",
    "Grass",
    "Gravel",
    "Sand",
    "Mud",
    "Snow",
    "Ice",
    "Oil",
    "White line",
    "Red line / kerb",
    "Yellow line",
    "Green tarmac",
    "Blue tarmac",
];
// Original RR schematic colours. Native source surface IDs, without gameplay remapping.
pub const SURFACE_COLORS: [[u8; 3]; 14] = [
    [112, 116, 122],
    [91, 95, 101],
    [119, 155, 88],
    [166, 155, 137],
    [211, 193, 137],
    [125, 91, 65],
    [234, 239, 244],
    [167, 207, 220],
    [42, 44, 49],
    [249, 247, 232],
    [201, 93, 81],
    [238, 201, 57],
    crate::terrain_data::GR2_TARMAC_COLORS[0],
    crate::terrain_data::GR2_TARMAC_COLORS[1],
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layer {
    Starts,
    Objects,
    Checkpoints,
    Racing,
    PitRoute,
    /// GR1 pit-limiter gates. GR2 documents use limiter polygons instead.
    Limiters,
}
/// GR2 record layout; GR1 documents describe theirs with `Document::fields`/`limit`.
impl Layer {
    pub fn section(self) -> usize {
        match self {
            Self::Starts => 1,
            Self::Objects => 2,
            Self::Checkpoints => 3,
            Self::Limiters => 4,
            Self::Racing => 5,
            Self::PitRoute => 6,
        }
    }
    pub fn stride(self) -> usize {
        match self {
            Self::Starts => 12,
            Self::Objects => 14,
            Self::Checkpoints | Self::Limiters => 16,
            Self::Racing | Self::PitRoute => 20,
        }
    }
    pub fn fields(self) -> usize {
        if self == Self::Objects {
            3
        } else {
            self.stride() / 4
        }
    }
    pub fn limit(self) -> usize {
        match self {
            Self::Starts => 8,
            Self::Objects => 65527,
            Self::Limiters => 0,
            _ => 255,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Record {
    pub kind: u8,
    pub style: u8,
    pub values: Vec<f32>,
}

impl Record {
    /// Authored AI boundary handle in native X/Z coordinates.
    pub fn offset_position(&self, field: usize) -> [f32; 2] {
        let v = &self.values;
        let (sin, cos) = v[2].to_radians().sin_cos();
        [v[0] + cos * v[field], v[1] - sin * v[field]]
    }

    /// Move a boundary freely. GR2 stores signed widths and a shared heading,
    /// so the opposite boundary rotates while retaining its width.
    pub fn drag_offset(&mut self, field: usize, delta: [f32; 2]) {
        if delta == [0., 0.] {
            return;
        }
        let origin = self.offset_position(field);
        let x = origin[0] + delta[0] - self.values[0];
        let z = origin[1] + delta[1] - self.values[1];
        let sign = if field == 3 { -1. } else { 1. };
        let distance = x.hypot(z);
        self.values[field] = sign * distance;
        if distance > 0.0001 {
            self.values[2] = (-z * sign).atan2(x * sign).to_degrees().rem_euclid(360.);
        }
    }
}

#[derive(Clone, Copy, Default)]
pub struct Snap {
    pub grid: f32,
    pub angle: f32,
}
impl Snap {
    pub fn position(self, p: [f32; 2], size: f32) -> [f32; 2] {
        p.map(|v| {
            if self.grid > 0. {
                ((v / self.grid).round() * self.grid).clamp(0., size)
            } else {
                v.clamp(0., size)
            }
        })
    }
    pub fn heading(self, degrees: f32) -> f32 {
        if self.angle > 0. {
            ((degrees / self.angle).round() * self.angle).rem_euclid(360.)
        } else {
            degrees
        }
    }
}
#[derive(Clone)]
struct Source {
    encoded: [Arc<Vec<u8>>; 10],
    decoded: [Arc<Vec<u8>>; 10],
}
#[derive(Clone)]
pub struct Gr2 {
    sections: [Arc<Vec<u8>>; 10],
    source: Arc<Source>,
}

#[derive(Clone)]
pub struct NewTrack {
    pub name: String,
    pub author: String,
    pub size: u8,
    pub surface: u8,
    pub height: f32,
}
impl Default for NewTrack {
    fn default() -> Self {
        Self {
            name: "Untitled".into(),
            author: String::new(),
            size: 140,
            surface: 2,
            height: 0.35,
        }
    }
}

fn container_sections(data: &[u8]) -> Result<[Arc<Vec<u8>>; 10]> {
    ensure!(
        (95..=MAX_SIZE).contains(&data.len()),
        "Invalid GR2 file size"
    );
    ensure!(
        &data[..7] == b"GR2TRK\x08",
        "Only GR2 revision 8 .track files can be edited"
    );
    ensure!(
        u64::from_le_bytes(data[7..15].try_into()?) == 80,
        "Invalid GR2 section table"
    );
    let mut sections = std::array::from_fn(|_| Arc::new(Vec::new()));
    let mut offset = 95usize;
    for (i, section) in sections.iter_mut().enumerate() {
        let len = usize::try_from(u64::from_le_bytes(data[15 + i * 8..23 + i * 8].try_into()?))?;
        let end = offset
            .checked_add(len)
            .context("GR2 section length overflow")?;
        ensure!(end <= data.len(), "Truncated GR2 section {i}");
        *section = Arc::new(data[offset..end].to_vec());
        offset = end;
    }
    ensure!(offset == data.len(), "Trailing GR2 container data");
    Ok(sections)
}
fn assemble(sections: &[Arc<Vec<u8>>; 10]) -> Vec<u8> {
    let mut bytes = b"GR2TRK\x08".to_vec();
    bytes.extend(80u64.to_le_bytes());
    for section in sections {
        bytes.extend((section.len() as u64).to_le_bytes());
    }
    for section in sections {
        bytes.extend(section.as_slice());
    }
    bytes
}
fn compress(bytes: &[u8]) -> Result<Vec<u8>> {
    let mut out = Vec::new();
    lzma_rs::lzma_compress_with_options(
        &mut Cursor::new(bytes),
        &mut out,
        &lzma_rs::compress::Options {
            unpacked_size: lzma_rs::compress::UnpackedSize::WriteToHeader(Some(bytes.len() as u64)),
        },
    )?;
    // Encoder dictionary is 8 MiB. Inputs here are <=4 MiB, so no match can
    // exceed GR2's 4 MiB dictionary. Preview generation is only 512 square.
    ensure!(
        bytes.len() <= 4 * 1024 * 1024,
        "Compressed section exceeds GR2 dictionary"
    );
    out[1..5].copy_from_slice(&(4u32 * 1024 * 1024).to_le_bytes());
    Ok(out)
}
fn string_span(r: &mut Reader<'_>) -> Result<std::ops::Range<usize>> {
    let start = r.pos;
    let mut n = 0usize;
    for shift in (0..35).step_by(7) {
        let b = r.u8()?;
        n |= usize::from(b & 127) << shift;
        ensure!(n <= 65536, "GR2 string exceeds 64 KiB");
        if b & 128 == 0 {
            std::str::from_utf8(r.take(n)?)?;
            return Ok(start..r.pos);
        }
    }
    bail!("Invalid GR2 string length")
}
fn strings(bytes: &[u8]) -> Result<[std::ops::Range<usize>; 3]> {
    let mut r = Reader::new(bytes, 7, bytes.len())?;
    let spans = [
        string_span(&mut r)?,
        string_span(&mut r)?,
        string_span(&mut r)?,
    ];
    r.take(14)?;
    Defaults::decode(&bytes[r.pos..])?;
    Ok(spans)
}
fn float(bytes: &[u8], offset: usize) -> f32 {
    f32::from_le_bytes(bytes[offset..offset + 4].try_into().unwrap())
}

impl Gr2 {
    /// Construct a revision-8 document without a template or source asset.
    pub fn create(options: &NewTrack) -> Result<Self> {
        ensure!(options.size > 0, "World size must be between 1 and 255");
        ensure!(options.surface < 14, "Unknown surface material");
        ensure!(
            options.height.is_finite() && (0.0..=1.0).contains(&options.height),
            "Height must be between 0 and 1"
        );
        ensure!(!options.name.trim().is_empty(), "Enter a track name");
        let mut sections = std::array::from_fn(|_| Arc::new(0u32.to_le_bytes().to_vec()));
        // Camera defaults follow the supported revision-8 fields. The opaque
        // metadata tail is zero-initialized; original-game acceptance is unverified.
        sections[0] = Arc::new([vec![0, 57, 0, 0, 100, 23, options.size], vec![0; 17]].concat());
        sections[7] = Arc::new(vec![options.surface; SURFACE_SIDE * SURFACE_SIDE]);
        sections[8] = Arc::new(
            options
                .height
                .to_le_bytes()
                .repeat(HEIGHT_SIDE * HEIGHT_SIDE),
        );
        let mut document = Self {
            source: Arc::new(Source {
                encoded: sections.clone(),
                decoded: sections.clone(),
            }),
            sections,
        };
        document.set_text(0, &options.name)?;
        document.set_text(1, &options.author)?;
        let size = f32::from(options.size);
        let spacing = (size * 0.1).min(4.);
        for i in 0..Layer::Starts.limit() {
            document.put_record(
                Layer::Starts,
                i,
                &Record {
                    kind: 0,
                    style: 0,
                    values: vec![
                        size * 0.5 + (i % 2) as f32 * spacing - spacing * 0.5,
                        size * 0.5 - (i / 2) as f32 * spacing,
                        0.,
                    ],
                },
            )?;
        }
        document.validate()?;
        let mut encoded = document.sections.clone();
        for (i, section) in encoded.iter_mut().enumerate().take(9).skip(7) {
            *section = Arc::new(compress(&document.sections[i])?);
        }
        encoded[9] = Arc::new(document.encoded_thumbnail()?);
        Self::decode(&assemble(&encoded))
    }
    pub fn open(path: &Path) -> Result<Self> {
        Self::decode(&read_bounded(path, MAX_SIZE)?)
    }
    pub fn decode(bytes: &[u8]) -> Result<Self> {
        let encoded = container_sections(bytes)?;
        let mut sections = encoded.clone();
        sections[7] = Arc::new(unpack(&encoded[7], SURFACE_SIDE * SURFACE_SIDE)?);
        sections[8] = Arc::new(unpack(&encoded[8], HEIGHT_SIDE * HEIGHT_SIDE * 4)?);
        ensure!(encoded[9].len() >= 13, "Truncated GR2 preview stream");
        let preview_len = usize::try_from(u64::from_le_bytes(encoded[9][5..13].try_into()?))?;
        ensure!(preview_len <= PREVIEW_LIMIT, "GR2 preview exceeds 8 MiB");
        let jpeg = unpack(&encoded[9], preview_len)?;
        let mut image_reader =
            image::ImageReader::with_format(Cursor::new(&jpeg), image::ImageFormat::Jpeg);
        let mut limits = image::Limits::default();
        limits.max_image_width = Some(4096);
        limits.max_image_height = Some(4096);
        limits.max_alloc = Some(64 * 1024 * 1024);
        image_reader.limits(limits);
        image_reader
            .decode()
            .context("Invalid embedded JPEG preview")?;
        let doc = Self {
            source: Arc::new(Source {
                encoded,
                decoded: sections.clone(),
            }),
            sections,
        };
        doc.validate()?;
        Ok(doc)
    }
    pub fn validate(&self) -> Result<()> {
        let props = &self.sections[0];
        ensure!(
            props.len() >= 24 && props[6] != 0,
            "Invalid GR2 properties/world size"
        );
        ensure!(
            u16::from_le_bytes([props[2], props[3]]) <= 360,
            "Invalid camera rotation"
        );
        strings(props)?;
        for layer in [
            Layer::Starts,
            Layer::Objects,
            Layer::Checkpoints,
            Layer::Racing,
            Layer::PitRoute,
        ] {
            let bytes = &self.sections[layer.section()];
            ensure!(bytes.len() >= 4, "Missing record count");
            let n = self.count(layer);
            ensure!(
                n <= layer.limit() && bytes.len() == 4 + n * layer.stride(),
                "Invalid record count/section length"
            );
            for i in 0..n {
                self.validate_record(layer, &self.record(layer, i))?;
            }
        }
        self.polygons()?;
        ensure!(
            self.sections[7].len() == SURFACE_SIDE * SURFACE_SIDE
                && self.sections[7].iter().all(|v| *v < 14),
            "Invalid surface data"
        );
        ensure!(
            self.sections[8].len() == HEIGHT_SIDE * HEIGHT_SIDE * 4,
            "Invalid height dimensions"
        );
        crate::terrain_data::validate_heights(&self.sections[8])?;
        Ok(())
    }
    fn validate_record(&self, layer: Layer, r: &Record) -> Result<()> {
        ensure!(
            r.values.len() == layer.fields() && r.values.iter().all(|f| f.is_finite()),
            "Invalid/nonfinite record"
        );
        let v = &r.values;
        ensure!(
            (-0.001..=self.size() + 0.001).contains(&v[0])
                && (-0.001..=self.size() + 0.001).contains(&v[1])
                && v[2].abs() <= 3600.,
            "Placement outside track bounds or invalid heading"
        );
        if layer == Layer::Checkpoints {
            ensure!(
                v[3] > 0. && v[3] <= self.size() * 2.,
                "Checkpoint width must be positive and at most twice world size"
            );
        }
        // Native styles and signed route offsets are preserved, even when RR
        // cannot render them. Only creation/type changes require known styles.
        Ok(())
    }
    pub fn size(&self) -> f32 {
        f32::from(self.sections[0][6])
    }
    pub fn water(&self) -> u8 {
        self.sections[0][0]
    }
    pub fn property(&self, i: usize) -> u8 {
        self.sections[0][i]
    }
    pub fn set_property(&mut self, i: usize, v: u8) -> Result<()> {
        ensure!(
            matches!(i, 0 | 1 | 4 | 5),
            "Only water, view angle, zoom and camera height are byte properties"
        );
        Arc::make_mut(&mut self.sections[0])[i] = v;
        Ok(())
    }
    pub fn rotation(&self) -> u16 {
        u16::from_le_bytes([self.property(2), self.property(3)])
    }
    pub fn set_rotation(&mut self, degrees: u16) -> Result<()> {
        ensure!(degrees <= 360, "Track rotation must be 0..360 degrees");
        Arc::make_mut(&mut self.sections[0])[2..4].copy_from_slice(&degrees.to_le_bytes());
        Ok(())
    }
    /// String spans of properties that decoding, creation and edits validated.
    fn spans(&self) -> [std::ops::Range<usize>; 3] {
        strings(&self.sections[0]).expect("validated document properties")
    }
    pub fn real_world(&self) -> bool {
        self.sections[0][self.spans()[2].end] != 0
    }
    pub fn set_real_world(&mut self, value: bool) {
        let offset = self.spans()[2].end;
        Arc::make_mut(&mut self.sections[0])[offset] = u8::from(value);
    }
    pub fn track_type(&self) -> u32 {
        let offset = self.spans()[2].end + 1;
        u32::from_le_bytes(self.sections[0][offset..offset + 4].try_into().unwrap())
    }
    pub fn set_track_type(&mut self, value: u32) -> Result<()> {
        ensure!(
            TRACK_TYPES.iter().any(|(id, _)| *id == value),
            "Unknown track type"
        );
        let offset = strings(&self.sections[0])?[2].end + 1;
        Arc::make_mut(&mut self.sections[0])[offset..offset + 4]
            .copy_from_slice(&value.to_le_bytes());
        Ok(())
    }
    /// Resize the terrain footprint and keep all course data at the same map positions.
    /// Terrain samples/heights and fixed-size scenery meshes retain their native data.
    pub fn set_world_size(&mut self, size: u8) -> Result<()> {
        ensure!(size > 0, "World size must be between 1 and 255");
        if self.property(6) == size {
            return Ok(());
        }
        let scale = f32::from(size) / self.size();
        let mut next = self.clone();
        Arc::make_mut(&mut next.sections[0])[6] = size;
        for layer in [
            Layer::Starts,
            Layer::Objects,
            Layer::Checkpoints,
            Layer::Racing,
            Layer::PitRoute,
        ] {
            // Only spatial fields scale: headings and object kind/style stay unchanged.
            let fields: &[usize] = match layer {
                Layer::Checkpoints => &[0, 1, 3],
                Layer::Racing | Layer::PitRoute => &[0, 1, 3, 4],
                _ => &[0, 1],
            };
            let count = next.count(layer);
            let bytes = Arc::make_mut(&mut next.sections[layer.section()]);
            for index in 0..count {
                for field in fields {
                    let offset = 4
                        + index * layer.stride()
                        + usize::from(layer == Layer::Objects)
                        + field * 4;
                    let value = float(bytes, offset) * scale;
                    bytes[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
                }
            }
        }
        let polygons = self.polygons()?;
        let mut bytes = (polygons.len() as u32).to_le_bytes().to_vec();
        for polygon in polygons {
            bytes.push(polygon.len() as u8);
            for point in polygon {
                for coordinate in point {
                    bytes.extend((coordinate * scale).to_le_bytes());
                }
            }
        }
        next.sections[4] = Arc::new(bytes);
        next.validate()?;
        *self = next;
        Ok(())
    }
    pub fn text(&self, i: usize) -> String {
        let span = self.spans()[i].clone();
        let bytes = &self.sections[0][span];
        let prefix = bytes
            .iter()
            .position(|b| b & 128 == 0)
            .expect("validated string length")
            + 1;
        String::from_utf8(bytes[prefix..].to_vec()).expect("validated UTF-8 string")
    }
    pub fn set_text(&mut self, i: usize, text: &str) -> Result<()> {
        ensure!(
            i < 3 && text.len() <= 65536,
            "Invalid metadata field or string length"
        );
        let span = strings(&self.sections[0])?[i].clone();
        let mut bytes = Vec::new();
        let mut n = text.len();
        while n >= 128 {
            bytes.push((n as u8 & 127) | 128);
            n >>= 7;
        }
        bytes.push(n as u8);
        bytes.extend(text.as_bytes());
        Arc::make_mut(&mut self.sections[0]).splice(span, bytes);
        Ok(())
    }
    pub fn defaults(&self) -> Defaults {
        let end = self.spans()[2].end + 14;
        Defaults::decode(&self.sections[0][end..]).expect("validated document defaults")
    }
    pub fn set_defaults(&mut self, defaults: Defaults) -> Result<()> {
        if self.defaults() == defaults {
            return Ok(());
        }
        let end = strings(&self.sections[0])?[2].end + 14;
        let extension = defaults.encode()?;
        let bytes = Arc::make_mut(&mut self.sections[0]);
        bytes.truncate(end);
        bytes.extend(extension);
        Ok(())
    }
    pub fn count(&self, layer: Layer) -> usize {
        if layer == Layer::Limiters {
            return 0;
        }
        u32::from_le_bytes(self.sections[layer.section()][..4].try_into().unwrap()) as usize
    }
    pub fn record(&self, layer: Layer, index: usize) -> Record {
        let bytes = &self.sections[layer.section()];
        let offset = 4 + index * layer.stride();
        let object = layer == Layer::Objects;
        Record {
            kind: if object { bytes[offset] } else { 0 },
            style: if object { bytes[offset + 13] } else { 0 },
            values: (0..layer.fields())
                .map(|i| float(bytes, offset + usize::from(object) + i * 4))
                .collect(),
        }
    }
    pub fn put_record(&mut self, layer: Layer, index: usize, record: &Record) -> Result<()> {
        ensure!(
            layer != Layer::Limiters,
            "GR2 pit limits are polygons; use the polygon tool"
        );
        self.validate_record(layer, record)?;
        let count = self.count(layer);
        ensure!(
            index <= count && (index < count || count < layer.limit()),
            "Record limit reached"
        );
        if matches!(layer, Layer::Racing | Layer::PitRoute)
            && (index == count || self.record(layer, index).values[3..] != record.values[3..])
        {
            let v = &record.values;
            ensure!(
                v[3] <= 0. && v[4] >= 0. && v[3] < v[4] && v[3].abs().max(v[4].abs()) <= 1024.,
                "Route offsets require left <= 0, right >= 0 and a positive corridor width (maximum 1024)"
            );
        }
        if layer == Layer::Objects
            && record.kind == 1
            && (index == count || self.record(layer, index).kind != 1)
        {
            ensure!(
                (0..count)
                    .filter(|i| self.record(layer, *i).kind == 1)
                    .count()
                    < 8,
                "At most eight pit crews are supported"
            );
        }
        if layer == Layer::Objects
            && (index == count || {
                let old = self.record(layer, index);
                old.kind != record.kind || old.style != record.style
            })
        {
            let valid = crate::gr2_objects::source(record.kind).map_or(
                matches!(record.kind, 1 | 2 | 14 | 16 | 17 | 41 | 42 | 43 | 45 | 102)
                    && record.style == 0,
                |s| (record.style as usize) < s.styles.len(),
            );
            ensure!(valid, "Unsupported object type/style for placement");
        }
        let bytes = Arc::make_mut(&mut self.sections[layer.section()]);
        if index == count {
            bytes.resize(bytes.len() + layer.stride(), 0);
            bytes[..4].copy_from_slice(&((count + 1) as u32).to_le_bytes());
        }
        let offset = 4 + index * layer.stride();
        let object = layer == Layer::Objects;
        if object {
            bytes[offset] = record.kind;
            bytes[offset + 13] = record.style;
        }
        for (i, f) in record.values.iter().enumerate() {
            let p = offset + usize::from(object) + i * 4;
            bytes[p..p + 4].copy_from_slice(&f.to_le_bytes());
        }
        Ok(())
    }
    /// Choose the closed racing line's first node without changing its geometry.
    pub fn set_first_ai_node(&mut self, index: usize) -> Result<()> {
        ensure!(
            index < self.count(Layer::Racing),
            "AI line node no longer exists"
        );
        if index != 0 {
            let bytes = Arc::make_mut(&mut self.sections[Layer::Racing.section()]);
            bytes[4..].rotate_left(index * Layer::Racing.stride());
        }
        Ok(())
    }
    pub fn delete_record(&mut self, layer: Layer, index: usize) -> Result<()> {
        let count = self.count(layer);
        ensure!(index < count, "No selected record");
        ensure!(
            layer != Layer::Starts,
            "GR2 starting positions can be moved, but not deleted; keep all eight slots"
        );
        let bytes = Arc::make_mut(&mut self.sections[layer.section()]);
        bytes.drain(4 + index * layer.stride()..4 + (index + 1) * layer.stride());
        bytes[..4].copy_from_slice(&((count - 1) as u32).to_le_bytes());
        Ok(())
    }
    pub fn polygons(&self) -> Result<Vec<Vec<[f32; 2]>>> {
        let b = &self.sections[4];
        let mut r = Reader::new(b, 0, b.len())?;
        let count = r.u32()?;
        ensure!(count <= 255, "Too many limiter polygons");
        let mut out = Vec::new();
        for _ in 0..count {
            let n = r.u8()?;
            ensure!(n >= 3, "Invalid limiter polygon");
            let mut points = Vec::new();
            for _ in 0..n {
                let x = float(r.take(4)?, 0);
                let z = float(r.take(4)?, 0);
                ensure!(x.is_finite() && z.is_finite(), "Nonfinite limiter vertex");
                points.push([x, z]);
            }
            out.push(points);
        }
        ensure!(r.pos == b.len(), "Invalid limiter section length");
        Ok(out)
    }
    /// Replace authorable pit-limit areas atomically, preserving every other section.
    pub fn set_polygons(&mut self, polygons: &[Vec<[f32; 2]>]) -> Result<()> {
        ensure!(
            polygons.len() <= 255,
            "At most 255 limiter polygons are supported"
        );
        let mut bytes = (polygons.len() as u32).to_le_bytes().to_vec();
        for vertices in polygons {
            crate::pit_limits::Polygon::new(vertices.clone())?;
            bytes.push(vertices.len() as u8);
            bytes.extend(vertices.iter().flatten().flat_map(|v| v.to_le_bytes()));
        }
        self.sections[4] = Arc::new(bytes);
        Ok(())
    }
    pub fn surface(&self, x: usize, z: usize) -> u8 {
        self.sections[7][z * SURFACE_SIDE + x]
    }
    pub fn height(&self, x: usize, z: usize) -> f32 {
        float(&self.sections[8], (z * HEIGHT_SIDE + x) * 4)
    }
    pub fn same_content(&self, other: &Self) -> bool {
        self.sections == other.sections
    }
    /// The authored race camera. The game reads GR2 rotation with the opposite sign.
    pub fn camera(&self) -> crate::track_camera::TrackCamera {
        let middle = HEIGHT_SIDE / 2;
        crate::track_camera::TrackCamera {
            size: self.size(),
            angle: f32::from(self.property(1)),
            rotation: -f32::from(self.rotation()),
            zoom: f32::from(self.property(4)) * 0.01,
            height: self.property(5),
            framing: crate::track_camera::Framing::Gr2 {
                center_height: self.height(middle, middle) * 18.,
            },
        }
    }
    pub fn brush(&mut self, from: [f32; 2], to: [f32; 2], radius: f32, brush: Brush) {
        let size = self.size();
        if let Brush::Surface(v) = brush {
            let bytes = Arc::make_mut(&mut self.sections[7]);
            let steps = (SURFACE_SIDE - 1) as f32;
            stroke(SURFACE_SIDE, steps, 0., size, [from, to], radius, |i, _| {
                bytes[i] = v
            });
            return;
        }
        let old = matches!(brush, Brush::Smooth).then(|| self.sections[8].clone());
        let bytes = Arc::make_mut(&mut self.sections[8]);
        let steps = (HEIGHT_SIDE - 1) as f32;
        stroke(
            HEIGHT_SIDE,
            steps,
            0.,
            size,
            [from, to],
            radius,
            |i, falloff| {
                let value = match brush {
                    Brush::Height(v) => v,
                    Brush::Raise(v) => (float(bytes, i * 4) + v * (1. - falloff)).clamp(0., 1.),
                    _ => {
                        let old = old.as_ref().unwrap();
                        let (x, z) = (i % HEIGHT_SIDE, i / HEIGHT_SIDE);
                        let mut sum = 0.;
                        let mut n = 0.;
                        for zz in z.saturating_sub(1)..=(z + 1).min(HEIGHT_SIDE - 1) {
                            for xx in x.saturating_sub(1)..=(x + 1).min(HEIGHT_SIDE - 1) {
                                sum += float(old, (zz * HEIGHT_SIDE + xx) * 4);
                                n += 1.;
                            }
                        }
                        sum / n
                    }
                };
                bytes[i * 4..i * 4 + 4].copy_from_slice(&value.to_le_bytes());
            },
        );
    }
    pub fn flatten(&mut self, value: f32) {
        for b in Arc::make_mut(&mut self.sections[8]).as_chunks_mut::<4>().0 {
            b.copy_from_slice(&value.to_le_bytes());
        }
    }
    pub fn height_range(&self) -> HeightRange {
        HeightRange::of(
            self.sections[8]
                .as_chunks::<4>()
                .0
                .iter()
                .map(|&bytes| f32::from_le_bytes(bytes))
                .collect(),
        )
    }
    pub fn rgb(&self, side: usize, heights: bool) -> Vec<u8> {
        let range = heights.then(|| self.height_range());
        let mut out = Vec::with_capacity(side * side * 3);
        for z in 0..side {
            for x in 0..side {
                let color = if let Some(range) = range {
                    let h = self.height(x * 255 / (side - 1), z * 255 / (side - 1));
                    height_color(range.normalize(h))
                } else {
                    SURFACE_COLORS
                        [self.surface(x * 2047 / (side - 1), z * 2047 / (side - 1)) as usize]
                };
                out.extend(color);
            }
        }
        out
    }
    fn thumbnail(&self) -> Vec<u8> {
        const SIDE: usize = 512;
        let mut pixels = self.rgb(SIDE, false);
        for z in 0..SIDE {
            for x in 0..SIDE {
                let hx = x * 255 / (SIDE - 1);
                let hz = z * 255 / (SIDE - 1);
                let h = self.height(hx, hz);
                let slope = self.height((hx + 1).min(255), hz)
                    - self.height(hx.saturating_sub(1), hz)
                    + self.height(hx, (hz + 1).min(255))
                    - self.height(hx, hz.saturating_sub(1));
                let shade = (1. - slope * 8.).clamp(0.65, 1.25);
                let p = &mut pixels[(z * SIDE + x) * 3..(z * SIDE + x) * 3 + 3];
                if h < f32::from(self.water()) / 255. {
                    p.copy_from_slice(&[66, 127, 169]);
                } else {
                    for c in p {
                        *c = (f32::from(*c) * shade).min(255.) as u8;
                    }
                }
            }
        }
        // A schematic thumbnail reflects placements as well as terrain without
        // pretending to reproduce the GR2 perspective renderer.
        for layer in [Layer::Objects, Layer::Starts] {
            for i in 0..self.count(layer) {
                let r = self.record(layer, i);
                let x = (r.values[0] / self.size() * 511.).round() as i32;
                let z = (r.values[1] / self.size() * 511.).round() as i32;
                let color = if layer == Layer::Starts {
                    [250, 250, 240]
                } else if r.kind == 1 {
                    [235, 136, 70]
                } else {
                    [50, 67, 48]
                };
                for zz in (z - 2).max(0)..=(z + 2).min(511) {
                    for xx in (x - 2).max(0)..=(x + 2).min(511) {
                        let p = (zz as usize * SIDE + xx as usize) * 3;
                        pixels[p..p + 3].copy_from_slice(&color);
                    }
                }
            }
        }
        pixels
    }
    fn encoded_thumbnail(&self) -> Result<Vec<u8>> {
        let mut jpeg = Vec::new();
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg, 85).encode(
            &self.thumbnail(),
            512,
            512,
            image::ExtendedColorType::Rgb8,
        )?;
        compress(&jpeg)
    }
    pub fn encode(&self) -> Result<Vec<u8>> {
        self.validate()?;
        let mut sections = self.sections.clone();
        for (i, section) in sections.iter_mut().enumerate().take(9).skip(7) {
            *section = if self.sections[i] == self.source.decoded[i] {
                self.source.encoded[i].clone()
            } else {
                Arc::new(compress(&self.sections[i])?)
            };
        }
        let visual_change = (1..9).any(|i| self.sections[i] != self.source.decoded[i])
            || self.sections[0][0] != self.source.decoded[0][0];
        if visual_change {
            sections[9] = Arc::new(self.encoded_thumbnail()?);
        }
        let bytes = assemble(&sections);
        ensure!(
            bytes.len() <= MAX_SIZE,
            "Saved track exceeds file size limit"
        );
        Ok(bytes)
    }
}

/// The object set a document places: names, catalogue models and outlines.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Objects {
    #[default]
    Gr2,
    /// A GR2 track whose matching objects use GR1 models.
    Gr2WithGr1Models,
    Gr1,
}

#[derive(Clone)]
enum Format {
    Gr2(Gr2),
    Gr1(Trk),
}

/// The open track: a GR2 `.track`, or a GR1 `.trk` kept in its own format.
#[derive(Clone)]
pub struct Document(Format);

impl From<Gr2> for Document {
    fn from(document: Gr2) -> Self {
        Self(Format::Gr2(document))
    }
}
impl From<Trk> for Document {
    fn from(document: Trk) -> Self {
        Self(Format::Gr1(document))
    }
}

/// GR2 tests reach the open document's sections directly.
#[cfg(test)]
impl std::ops::Deref for Document {
    type Target = Gr2;
    fn deref(&self) -> &Gr2 {
        self.gr2().expect("a GR2 document")
    }
}
#[cfg(test)]
impl std::ops::DerefMut for Document {
    fn deref_mut(&mut self) -> &mut Gr2 {
        self.gr2_mut().expect("a GR2 document")
    }
}

macro_rules! each {
    ($document:expr, $d:ident => $body:expr) => {
        match $document {
            Format::Gr2($d) => $body,
            Format::Gr1($d) => $body,
        }
    };
}

impl Document {
    pub fn create(options: &NewTrack) -> Result<Self> {
        Gr2::create(options).map(Self::from)
    }
    pub fn open(path: &Path) -> Result<Self> {
        Gr2::open(path).map(Self::from)
    }
    pub fn decode(bytes: &[u8]) -> Result<Self> {
        Gr2::decode(bytes).map(Self::from)
    }
    pub fn decode_trk(bytes: &[u8]) -> Result<Self> {
        Trk::decode(bytes).map(Self::from)
    }
    pub fn is_gr1(&self) -> bool {
        matches!(self.0, Format::Gr1(_))
    }
    pub fn extension(&self) -> &'static str {
        if self.is_gr1() { "trk" } else { "track" }
    }
    fn gr2(&self) -> Option<&Gr2> {
        match &self.0 {
            Format::Gr2(d) => Some(d),
            Format::Gr1(_) => None,
        }
    }
    fn gr2_mut(&mut self) -> Option<&mut Gr2> {
        match &mut self.0 {
            Format::Gr2(d) => Some(d),
            Format::Gr1(_) => None,
        }
    }
    fn gr2_only(&mut self) -> Result<&mut Gr2> {
        self.gr2_mut()
            .context("GR1 .trk files do not store this GR2 property")
    }
    pub fn objects(&self) -> Objects {
        match &self.0 {
            Format::Gr1(_) => Objects::Gr1,
            Format::Gr2(d) if d.defaults().use_gr1_objects => Objects::Gr2WithGr1Models,
            Format::Gr2(_) => Objects::Gr2,
        }
    }
    pub fn encode(&self) -> Result<Vec<u8>> {
        each!(&self.0, d => d.encode())
    }
    pub fn same_content(&self, other: &Self) -> bool {
        match (&self.0, &other.0) {
            (Format::Gr2(a), Format::Gr2(b)) => a.same_content(b),
            (Format::Gr1(a), Format::Gr1(b)) => a.same_content(b),
            _ => false,
        }
    }
    /// The ground, water and heights are unchanged; only objects may differ.
    pub fn same_terrain(&self, other: &Self) -> bool {
        match (&self.0, &other.0) {
            (Format::Gr2(a), Format::Gr2(b)) => a.same_terrain(b),
            (Format::Gr1(a), Format::Gr1(b)) => a.same_terrain(b),
            _ => false,
        }
    }
    /// Changes to routes and metadata do not invalidate the rendered scene.
    pub fn same_preview(&self, other: &Self) -> bool {
        match (&self.0, &other.0) {
            (Format::Gr2(a), Format::Gr2(b)) => a.same_preview(b),
            (Format::Gr1(a), Format::Gr1(b)) => a.same_preview(b),
            _ => false,
        }
    }
    pub fn preview(&self, palette: &crate::assets::visual::Palette) -> Result<preview::Snapshot> {
        each!(&self.0, d => d.preview(palette))
    }
    /// The game's decoded track, as the game would read this document once saved.
    pub fn game_track(&self) -> Result<crate::assets::track::Track> {
        each!(&self.0, d => d.game_track())
    }
    /// The authored race camera, in the game's frame.
    pub fn camera(&self) -> crate::track_camera::TrackCamera {
        each!(&self.0, d => d.camera())
    }

    pub fn size(&self) -> f32 {
        each!(&self.0, d => d.size())
    }
    pub fn world_size(&self) -> u8 {
        match &self.0 {
            Format::Gr2(d) => d.property(6),
            Format::Gr1(d) => d.world_size(),
        }
    }
    pub fn set_world_size(&mut self, size: u8) -> Result<()> {
        each!(&mut self.0, d => d.set_world_size(size))
    }
    /// GR2 header bytes; GR1 documents use `trk_properties`.
    pub fn property(&self, i: usize) -> u8 {
        self.gr2().map_or(0, |d| d.property(i))
    }
    pub fn set_property(&mut self, i: usize, v: u8) -> Result<()> {
        self.gr2_only()?.set_property(i, v)
    }
    pub fn rotation(&self) -> u16 {
        self.gr2().map_or(0, Gr2::rotation)
    }
    pub fn set_rotation(&mut self, degrees: u16) -> Result<()> {
        self.gr2_only()?.set_rotation(degrees)
    }
    /// The GR1 header fields, which have their own ranges and units.
    pub fn trk_properties(&self) -> Option<trk::Properties> {
        match &self.0 {
            Format::Gr1(d) => Some(d.properties()),
            Format::Gr2(_) => None,
        }
    }
    pub fn set_trk_properties(&mut self, properties: trk::Properties) -> Result<()> {
        match &mut self.0 {
            Format::Gr1(d) => {
                d.set_properties(properties);
                Ok(())
            }
            Format::Gr2(_) => bail!("GR2 tracks do not use GR1 header fields"),
        }
    }
    pub fn real_world(&self) -> bool {
        self.gr2().is_some_and(Gr2::real_world)
    }
    pub fn set_real_world(&mut self, value: bool) -> Result<()> {
        self.gr2_only()?.set_real_world(value);
        Ok(())
    }
    pub fn track_type(&self) -> u32 {
        self.gr2().map_or(0, Gr2::track_type)
    }
    pub fn set_track_type(&mut self, value: u32) -> Result<()> {
        self.gr2_only()?.set_track_type(value)
    }
    /// Name (0), author (1) and description (2). GR1 tracks have no stored name.
    pub fn text(&self, i: usize) -> String {
        match &self.0 {
            Format::Gr2(d) => d.text(i),
            Format::Gr1(d) => match i {
                1 => d.author(),
                2 => d.description(),
                _ => String::new(),
            },
        }
    }
    pub fn set_text(&mut self, i: usize, text: &str) -> Result<()> {
        match &mut self.0 {
            Format::Gr2(d) => d.set_text(i, text),
            Format::Gr1(d) => match i {
                1 => d.set_author(text),
                2 => d.set_description(text),
                _ => bail!("GR1 tracks take their name from the file name"),
            },
        }
    }
    /// GR1 tracks always use GR1 objects and store no race defaults.
    pub fn defaults(&self) -> Defaults {
        self.gr2().map_or(
            Defaults {
                use_gr1_objects: true,
                ..Defaults::default()
            },
            Gr2::defaults,
        )
    }
    pub fn set_defaults(&mut self, defaults: Defaults) -> Result<()> {
        self.gr2_only()?.set_defaults(defaults)
    }

    /// Values per record: GR1 starts and objects keep [x, z, heading],
    /// gates [x, z, heading, width] and line nodes [x, z].
    pub fn fields(&self, layer: Layer) -> usize {
        if self.is_gr1() {
            Trk::fields(layer)
        } else {
            layer.fields()
        }
    }
    pub fn count(&self, layer: Layer) -> usize {
        each!(&self.0, d => d.count(layer))
    }
    pub fn record(&self, layer: Layer, index: usize) -> Record {
        each!(&self.0, d => d.record(layer, index))
    }
    pub fn put_record(&mut self, layer: Layer, index: usize, record: &Record) -> Result<()> {
        each!(&mut self.0, d => d.put_record(layer, index, record))
    }
    pub fn delete_record(&mut self, layer: Layer, index: usize) -> Result<()> {
        each!(&mut self.0, d => d.delete_record(layer, index))
    }
    /// Choose the closed racing line's first node without changing its geometry.
    pub fn set_first_ai_node(&mut self, index: usize) -> Result<()> {
        each!(&mut self.0, d => d.set_first_ai_node(index))
    }
    /// Atomic rigid transform; reject a rotation that would move any origin off-track.
    pub fn transform_objects(
        &mut self,
        indices: &[usize],
        pivot: [f32; 2],
        delta: [f32; 2],
        degrees: f32,
    ) -> Result<()> {
        let mut next = self.clone();
        let (sin, cos) = degrees.to_radians().sin_cos();
        for &index in indices {
            ensure!(
                index < self.count(Layer::Objects),
                "Object no longer exists"
            );
            let mut r = self.record(Layer::Objects, index);
            let x = r.values[0] - pivot[0];
            let z = r.values[1] - pivot[1];
            if degrees == 0. {
                r.values[0] += delta[0];
                r.values[1] += delta[1];
            } else {
                r.values[0] = pivot[0] + x * cos + z * sin + delta[0];
                r.values[1] = pivot[1] - x * sin + z * cos + delta[1];
                r.values[2] = (r.values[2] + degrees).rem_euclid(360.);
            }
            ensure!(
                r.values[..2]
                    .iter()
                    .all(|v| (0. ..=self.size()).contains(v)),
                "Group would extend beyond the track edge"
            );
            next.put_record(Layer::Objects, index, &r)?;
        }
        *self = next;
        Ok(())
    }
    /// Put a decoded track's first start on an AI line node, for a one-car simulation.
    pub fn start_on_node(
        &self,
        track: &mut crate::assets::track::Track,
        index: usize,
    ) -> Result<()> {
        match &self.0 {
            Format::Gr1(d) => d.start_on_node(track, index),
            Format::Gr2(d) => {
                ensure!(
                    index < d.count(Layer::Racing),
                    "Reset node no longer exists; choose another node or double-click Reset"
                );
                let r = d.record(Layer::Racing, index);
                // GR2 starts use a 90-degree native-to-RR heading adjustment.
                track.gr2.as_mut().context("Expected a GR2 track")?.objects[0] = [
                    r.values[0],
                    r.values[1],
                    (r.values[2] - 90.).rem_euclid(360.).to_radians(),
                ];
                Ok(())
            }
        }
    }
    /// GR2 pit-limit areas; GR1 limiters are gates in `Layer::Limiters`.
    pub fn polygons(&self) -> Result<Vec<Vec<[f32; 2]>>> {
        self.gr2().map_or(Ok(Vec::new()), Gr2::polygons)
    }
    pub fn set_polygons(&mut self, polygons: &[Vec<[f32; 2]>]) -> Result<()> {
        self.gr2_only()?.set_polygons(polygons)
    }

    pub fn surface_side(&self) -> usize {
        if self.is_gr1() {
            trk::SURFACE_SIDE
        } else {
            SURFACE_SIDE
        }
    }
    pub fn height_side(&self) -> usize {
        if self.is_gr1() {
            trk::HEIGHT_SIDE
        } else {
            HEIGHT_SIDE
        }
    }
    /// Names of the stored surface IDs, including ones that cannot be painted.
    pub fn surface_names(&self) -> &'static [&'static str] {
        if self.is_gr1() {
            &trk::SURFACE_NAMES
        } else {
            &SURFACE_NAMES
        }
    }
    pub fn surface_colors(&self) -> &'static [[u8; 3]] {
        if self.is_gr1() {
            &trk::SURFACE_COLORS
        } else {
            &SURFACE_COLORS
        }
    }
    /// Surface IDs the brush and new tracks may use.
    pub fn paintable_surfaces(&self) -> u8 {
        if self.is_gr1() { trk::PAINTABLE } else { 14 }
    }
    pub fn surface(&self, x: usize, z: usize) -> u8 {
        each!(&self.0, d => d.surface(x, z))
    }
    /// Normalized 0..1 height sample.
    pub fn height(&self, x: usize, z: usize) -> f32 {
        each!(&self.0, d => d.height(x, z))
    }
    /// Bilinear terrain height in world units.
    pub fn terrain_height(&self, position: [f32; 2]) -> f32 {
        let side = self.height_side();
        let [x, z] = position.map(|v| v.clamp(0., self.size()) / self.size() * (side - 1) as f32);
        let ix = (x as usize).min(side - 2);
        let iz = (z as usize).min(side - 2);
        let u = x - ix as f32;
        let v = z - iz as f32;
        // World units for a normalized height of 1.
        let scale = if self.is_gr1() { 255. * 0.05 } else { 18. };
        ((self.height(ix, iz) * (1. - u) + self.height(ix + 1, iz) * u) * (1. - v)
            + (self.height(ix, iz + 1) * (1. - u) + self.height(ix + 1, iz + 1) * u) * v)
            * scale
    }
    pub fn brush(&mut self, from: [f32; 2], to: [f32; 2], radius: f32, brush: Brush) -> Result<()> {
        let size = self.size();
        ensure!(
            from.iter().chain(to.iter()).all(|v| v.is_finite())
                && radius.is_finite()
                && radius > 0.
                && radius <= size,
            "Invalid brush bounds"
        );
        ensure!(
            from.iter()
                .chain(to.iter())
                .all(|v| (0.0..=size).contains(v)),
            "Brush position outside track"
        );
        match brush {
            Brush::Surface(v) => ensure!(v < self.paintable_surfaces(), "Unknown surface"),
            Brush::Height(v) => ensure!(
                v.is_finite() && (0.0..=1.0).contains(&v),
                "Height must be 0..1"
            ),
            Brush::Raise(v) => ensure!(v.is_finite() && v.abs() <= 1., "Invalid height increment"),
            Brush::Smooth => {}
        }
        each!(&mut self.0, d => d.brush(from, to, radius, brush));
        Ok(())
    }
    pub fn flatten(&mut self, value: f32) -> Result<()> {
        ensure!(
            value.is_finite() && (0.0..=1.0).contains(&value),
            "Height must be 0..1"
        );
        each!(&mut self.0, d => d.flatten(value));
        Ok(())
    }
    pub fn height_range(&self) -> HeightRange {
        each!(&self.0, d => d.height_range())
    }
    pub fn rgb(&self, side: usize, heights: bool) -> Vec<u8> {
        each!(&self.0, d => d.rgb(side, heights))
    }
}

/// Visit grid samples within `radius` of the segment `from`..`to`. Samples sit
/// at `offset + i` grid steps, each step `size / steps` world units.
fn stroke(
    side: usize,
    steps: f32,
    offset: f32,
    size: f32,
    [from, to]: [[f32; 2]; 2],
    radius: f32,
    mut visit: impl FnMut(usize, f32),
) {
    let scale = steps / size;
    let a = from.map(|v| v * scale - offset);
    let b = to.map(|v| v * scale - offset);
    let rad = (radius * scale).max(0.5);
    let last = (side - 1) as f32;
    let min_x = (a[0].min(b[0]) - rad).floor().clamp(0., last) as usize;
    let max_x = (a[0].max(b[0]) + rad).ceil().clamp(0., last) as usize;
    let min_z = (a[1].min(b[1]) - rad).floor().clamp(0., last) as usize;
    let max_z = (a[1].max(b[1]) + rad).ceil().clamp(0., last) as usize;
    let d = [b[0] - a[0], b[1] - a[1]];
    let len = d[0] * d[0] + d[1] * d[1];
    for z in min_z..=max_z {
        for x in min_x..=max_x {
            let t = if len > 0. {
                (((x as f32 - a[0]) * d[0] + (z as f32 - a[1]) * d[1]) / len).clamp(0., 1.)
            } else {
                0.
            };
            let distance = (x as f32 - a[0] - t * d[0]).hypot(z as f32 - a[1] - t * d[1]);
            if distance <= rad {
                visit(z * side + x, distance / rad);
            }
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub enum Brush {
    Surface(u8),
    Height(f32),
    Raise(f32),
    Smooth,
}

/// COW sections make history independent of the terrain dimensions. A complete
/// gesture takes one history slot; unchanged gestures do not dirty the document.
pub struct History {
    pub document: Document,
    saved: Option<Document>,
    undo: Vec<Document>,
    redo: Vec<Document>,
}
impl History {
    pub fn new(document: Document) -> Self {
        Self {
            saved: Some(document.clone()),
            document,
            undo: vec![],
            redo: vec![],
        }
    }
    pub fn unsaved(document: Document) -> Self {
        Self {
            saved: None,
            ..Self::new(document)
        }
    }
    pub fn dirty(&self) -> bool {
        self.saved
            .as_ref()
            .is_none_or(|saved| !self.document.same_content(saved))
    }
    pub fn mark_saved(&mut self) {
        self.saved = Some(self.document.clone());
    }
    pub fn commit(&mut self, before: Document) {
        if !self.document.same_content(&before) {
            self.undo.push(before);
            if self.undo.len() > 32 {
                self.undo.remove(0);
            }
            self.redo.clear();
        }
    }
    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }
    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }
    pub fn undo(&mut self) {
        if let Some(d) = self.undo.pop() {
            self.redo.push(std::mem::replace(&mut self.document, d));
        }
    }
    pub fn redo(&mut self) {
        if let Some(d) = self.redo.pop() {
            self.undo.push(std::mem::replace(&mut self.document, d));
        }
    }
}

/// Expected destination bytes are captured when the user chooses a path. A
/// concurrent modification fails before publication, retaining both files.
pub fn save_as(document: &Document, path: &Path, expected: Option<&[u8]>) -> Result<Vec<u8>> {
    let extension = document.extension();
    ensure!(
        path.extension()
            .is_some_and(|s| s.eq_ignore_ascii_case(extension)),
        "Save with a .{extension} extension"
    );
    let bytes = document.encode()?;
    // Reopen the complete staged representation before any filesystem mutation.
    if document.is_gr1() {
        Document::decode_trk(&bytes)?;
    } else {
        Document::decode(&bytes)?;
    }
    publish_bytes(path, &bytes, expected, MAX_SIZE)?;
    Ok(bytes)
}

fn publish_bytes(path: &Path, bytes: &[u8], expected: Option<&[u8]>, limit: usize) -> Result<()> {
    crate::file_publish::publish_checked(path, bytes, expected, limit, "track")
}

#[cfg(test)]
mod tests;
