//! Native presentation imports, shared by sessions and asynchronous previews.
use super::{display_path, records::read_bounded, sha256, track::Track};
use crate::scenery_native::{self, Object, Terrain};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};

// Packed float32 geometry in hexadecimal string chunks, plus bounded terrain,
// placements and metadata. Cache size never limits admission.
pub const MAX_PREVIEW_BYTES: u64 = scenery_native::MAX_PRIMITIVES as u64 * 384 + 4 * 1024 * 1024;

/// A launch's large byte fields: the track's land and height maps, its
/// scenery and the race's starting terrain. They travel beside the launch
/// JSON as bytes. Where a launch is stored or sent, they become its track
/// view's one `payload_hex` field, which replay and network encoders keep as
/// raw bytes.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Payload {
    #[serde(with = "super::bytes")]
    pub landmap: Vec<u8>,
    #[serde(with = "super::bytes")]
    pub heights: Vec<u8>,
    /// Scenery primitives in `scenery_native::codec` form; empty without any.
    #[serde(with = "super::bytes")]
    pub scenery: Vec<u8>,
    /// The race's starting terrain material; empty for previews.
    #[serde(with = "super::bytes")]
    pub material: Vec<u8>,
}

impl Payload {
    pub const KEY: &'static str = "payload_hex";
    const MAGIC: &'static [u8; 4] = b"RRP1";

    pub fn encode(&self) -> Vec<u8> {
        let fields = [&self.landmap, &self.heights, &self.scenery, &self.material];
        let mut bytes =
            Vec::with_capacity(4 + fields.iter().map(|field| 4 + field.len()).sum::<usize>());
        bytes.extend_from_slice(Self::MAGIC);
        for field in fields {
            bytes.extend_from_slice(&(field.len() as u32).to_le_bytes());
            bytes.extend_from_slice(field);
        }
        bytes
    }

    pub fn decode(bytes: &[u8]) -> Result<Self> {
        ensure!(bytes.starts_with(Self::MAGIC), "Invalid launch payload");
        let mut rest = &bytes[4..];
        let mut field = |limit: usize| -> Result<Vec<u8>> {
            ensure!(rest.len() >= 4, "Truncated launch payload");
            let length = u32::from_le_bytes(rest[..4].try_into()?) as usize;
            ensure!(
                length <= limit && length <= rest.len() - 4,
                "Invalid launch payload field"
            );
            let value = rest[4..4 + length].to_vec();
            rest = &rest[4 + length..];
            Ok(value)
        };
        let payload = Self {
            landmap: field(crate::terrain_data::MAX_SURFACE_CELLS)?,
            heights: field(262_144)?,
            scenery: field(scenery_native::codec::MAX_BYTES)?,
            material: field(crate::terrain_data::MAX_SURFACE_CELLS)?,
        };
        ensure!(rest.is_empty(), "Trailing launch payload bytes");
        Ok(payload)
    }

    /// Store in a track view as its binary field.
    pub fn embed(&self, track: &mut Value) {
        track[Self::KEY] = json!(super::hex(&self.encode()));
    }

    /// The payload a stored track view carries, taking it out of the view.
    /// Views stored before it carried JSON arrays and are rejected.
    pub fn take(track: &mut Value) -> Result<Self> {
        let payload = Self::read(track)?;
        track
            .as_object_mut()
            .context("Invalid track view")?
            .remove(Self::KEY);
        Ok(payload)
    }

    /// The payload a stored track view carries, leaving the view as it is.
    pub fn read(track: &Value) -> Result<Self> {
        let encoded = track
            .get(Self::KEY)
            .context("Missing launch payload; recordings made before it cannot be played")?;
        Self::decode(&crate::reference::unhex(
            encoded.as_str().context("Invalid launch payload")?,
        )?)
    }

    /// The scenery primitives, if the track has any.
    pub fn primitives(&self) -> Result<Vec<scenery_native::Primitive>> {
        if self.scenery.is_empty() {
            Ok(Vec::new())
        } else {
            scenery_native::codec::decode(&self.scenery)
        }
    }
}
pub fn read_preview<T: serde::de::DeserializeOwned>(path: &Path) -> Result<T> {
    use std::io::Read;
    let file = std::fs::File::open(path)?;
    ensure!(
        file.metadata()?.len() <= MAX_PREVIEW_BYTES,
        "Visual export exceeds size limit"
    );
    Ok(serde_json::from_reader(std::io::BufReader::new(
        file.take(MAX_PREVIEW_BYTES + 1),
    ))?)
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Palette {
    pub source: String,
    pub sha256: String,
    pub colors: Vec<[u8; 3]>,
}
impl Palette {
    pub fn load(explicit: Option<&str>, selected: &[&Path]) -> Result<Self> {
        Self::load_in_directory(explicit, selected, None)
    }
    pub fn load_in_directory(
        explicit: Option<&str>,
        selected: &[&Path],
        data: Option<&Path>,
    ) -> Result<Self> {
        let mut candidates = Vec::new();
        if let Some(path) = explicit {
            candidates.push(PathBuf::from(path));
        } else {
            candidates.push(
                crate::paths::data_directory(data)?.join("assets/palettes/RR/ReverseRally.pal"),
            );
            if let Some(root) = std::env::var_os("REVERSERALLY_EXTERNAL_ASSETS") {
                candidates.push(PathBuf::from(root).join("palettes/RR/ReverseRally.pal"));
            }
            for selected in selected {
                for parent in selected.ancestors().skip(1).take(6) {
                    candidates.push(parent.join("palettes/RR/ReverseRally.pal"));
                }
            }
            candidates.push(
                crate::paths::executable_directory()?.join("assets/palettes/RR/ReverseRally.pal"),
            );
        }
        let path = candidates
            .into_iter()
            .find(|p| super::files::is_file(p))
            .with_context(|| explicit.map_or_else(
                || "Cannot find palettes/RR/ReverseRally.pal; supply --palette or REVERSERALLY_EXTERNAL_ASSETS".into(),
                |path| format!("Cannot find palette {path}"),
            ))?;
        let path = super::files::canonicalize(path)?;
        let raw = read_bounded(&path, 1024 * 1024)?;
        Ok(Self {
            source: display_path(&path),
            sha256: sha256(&raw),
            colors: super::car::decode_palette(&raw)?,
        })
    }
    pub fn validate(&self) -> Result<()> {
        ensure!(self.colors.len() == 256, "Expected 256 palette entries");
        Ok(())
    }
}
/// One wheel of a car's presentation: its centre and radius.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Wheel {
    pub position: [f32; 3],
    pub radius: f32,
}

impl Wheel {
    pub fn with_custom_radius(mut self, radius: Option<f32>) -> Self {
        if let Some(r) = radius
            && self.radius > 0.
        {
            self.position[1] += r - self.radius;
            self.radius = r;
        }
        self
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Size {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Geometry {
    pub body_size: Size,
}

/// The car record's parameters the presentation reads.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SourceParameters {
    pub geometry: Geometry,
}

/// A participant's normalized car presentation: its SD mesh in race colours,
/// wheels, head and look. Launches, replays and network admission carry it
/// with the race; float values are the car file's float32 values.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Car {
    pub schema: u32,
    pub name: String,
    pub index: usize,
    /// The car pack's path as the roster named it.
    #[serde(default)]
    pub source: Option<String>,
    #[serde(default)]
    pub file_sha256: Option<String>,
    pub record_sha256: String,
    pub handling: String,
    pub palette_source: String,
    pub palette_sha256: String,
    /// The race palette with the car's own colours in slots 0-7.
    pub palette: Vec<[u8; 3]>,
    pub primary_color: [u8; 3],
    pub secondary_color: [u8; 3],
    pub vertices: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    pub indices: Vec<u8>,
    pub colors: Vec<u8>,
    pub show_head: bool,
    pub head_position: [f32; 3],
    pub wheels: Vec<Wheel>,
    pub source_parameters: SourceParameters,
    /// The interned HD model the car draws, resolved from the session's table.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hd_model_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hd_model: Option<super::car_hd::Model>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub car_style: Option<crate::settings::CarStyle>,
    /// The driver's helmet paint; without one the helmet shows palette
    /// slot 5, the secondary colour, as in the original.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub helmet_color: Option<[u8; 3]>,
    /// The car record's shadow polygons; replays recover them from the
    /// recorded definition.
    #[serde(default, skip_serializing_if = "Shadow::is_empty")]
    pub shadow: Shadow,
}

/// A car record's shadow in record space: points and the triangles over
/// them. Simple car shadows draw these on the ground. Some points double as
/// physics contacts, which read the raw record, never this copy.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Shadow {
    pub vertices: Vec<[f32; 3]>,
    pub indices: Vec<u8>,
}

impl Shadow {
    /// The shadow of a car whose visual data passed `validate_visual`.
    fn of(source: &super::car::Car) -> Self {
        let d = &source.definition;
        let points = usize::from(d.raw[0xbd]);
        let indices = usize::from(d.raw[0xbf]);
        Self {
            vertices: (0..points).map(|i| d.vec(0x450 + i * 12)).collect(),
            indices: d.raw[0x161..0x161 + indices].to_vec(),
        }
    }

    /// The shadow of a raw car record.
    pub fn from_definition(definition: &[u8]) -> Result<Self> {
        let source = super::car::Car::decode(definition)?;
        source.validate_visual()?;
        Ok(Self::of(&source))
    }

    pub fn is_empty(&self) -> bool {
        self.indices.is_empty()
    }
}

/// A driver's paint: two body colours and an optional helmet colour. Without
/// a helmet colour the helmet shows the secondary colour, as in the original.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Livery {
    pub primary: [u8; 3],
    pub secondary: [u8; 3],
    pub helmet: Option<[u8; 3]>,
}

/// Two body colours with the classic helmet.
impl From<[[u8; 3]; 2]> for Livery {
    fn from([primary, secondary]: [[u8; 3]; 2]) -> Self {
        Self {
            primary,
            secondary,
            helmet: None,
        }
    }
}

impl Livery {
    pub fn of(driver: &crate::profiles::Driver) -> Self {
        Self {
            primary: driver.primary_color,
            secondary: driver.secondary_color,
            helmet: driver.helmet_color,
        }
    }
}

/// GeneRally's eight palette entries for a car's two driver colours. For each
/// colour, per channel: dark ⌊¾c⌋, base c, light ⌊¾c⌋ + 64 and a blue water
/// tint (⌊c/2⌋, ⌊c/2⌋ + 64, ⌊c/2⌋ + 128). Faces name these slots 0–7; the
/// original renderer lifts a slot by up to two entries for faces turned toward
/// the camera.
pub fn paint_slots(primary: [u8; 3], secondary: [u8; 3]) -> [[u8; 3]; 8] {
    let mut slots = [[0; 3]; 8];
    slots[..4].copy_from_slice(&paint_ramp(primary));
    slots[4..].copy_from_slice(&paint_ramp(secondary));
    slots
}

/// One driver colour's four [paint_slots]: dark, the colour, light and water
/// tint. Classic gives every other HD paint its dark shade and water tint.
pub fn paint_ramp(rgb: [u8; 3]) -> [[u8; 3]; 4] {
    let dark = rgb.map(|v| (u16::from(v) * 3 / 4) as u8);
    [
        dark,
        rgb,
        dark.map(|v| v + 64),
        [rgb[0] / 2, rgb[1] / 2 + 64, rgb[2] / 2 + 128],
    ]
}

/// The paint slot Classic and Smooth show for a face's slot: one step up its
/// four-slot ramp, as the original lifts a typically lit face, so slot 0 shows
/// the driver colour itself. Slots 1 and 2 show light, 3 keeps the water tint;
/// fixed palette colours (8 and up) are unchanged.
pub const fn lit_slot(slot: u8) -> u8 {
    if slot >= 8 {
        return slot;
    }
    (slot & 4) + [1, 2, 2, 3][(slot & 3) as usize]
}

/// The base palette with the driver's slots as Classic and Smooth show them.
pub fn lit_palette(colors: &[[u8; 3]], primary: [u8; 3], secondary: [u8; 3]) -> Vec<[u8; 3]> {
    let slots = paint_slots(primary, secondary);
    let mut colors = colors.to_vec();
    for (slot, color) in colors.iter_mut().take(8).enumerate() {
        *color = slots[usize::from(lit_slot(slot as u8))];
    }
    colors
}

/// A car record's SD mesh in record space: body, face colour slots, head and
/// wheels, everything a lap ghost draws of the car. Lap history keeps one
/// copy of each distinct mesh, so a ghost draws its car after the pack
/// changes or goes.
#[derive(Clone, Debug, PartialEq)]
pub struct Mesh {
    pub vertices: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    pub indices: Vec<u8>,
    pub colors: Vec<u8>,
    pub show_head: bool,
    pub head_position: [f32; 3],
    pub wheels: Vec<Wheel>,
}

impl Mesh {
    const MAGIC: &'static [u8; 4] = b"RRM1";
    const MAX_VERTICES: usize = 30;
    const MAX_INDICES: usize = 120;

    /// The mesh of a car whose visual data passed `validate_visual`.
    fn of(source: &super::car::Car) -> Self {
        let d = &source.definition;
        let body = usize::from(d.raw[0xbc]);
        let indices = usize::from(d.raw[0xbe]);
        Self {
            vertices: (0..body).map(|i| d.vec(0x180 + i * 12)).collect(),
            // A zero presentation normal selects the renderer's per-face
            // fallback. Keep nonfinite authored values in the raw definition
            // and its identity.
            normals: (0..body)
                .map(|i| {
                    let normal = d.vec(0x2e8 + i * 12);
                    if normal.iter().all(|v| v.is_finite()) {
                        normal
                    } else {
                        [0.; 3]
                    }
                })
                .collect(),
            indices: d.raw[0xc1..0xc1 + indices].to_vec(),
            colors: d.raw[0x139..0x139 + indices / 3].to_vec(),
            show_head: d.raw[0xc0] == 0,
            head_position: d.vec(0x534),
            wheels: (0..4)
                .map(|i| Wheel {
                    position: d.vec(0x504 + i * 12),
                    radius: d.get(0x1c + i * 4),
                })
                .collect(),
        }
    }

    /// The mesh of a raw car record.
    pub fn from_definition(definition: &[u8]) -> Result<Self> {
        let source = super::car::Car::decode(definition)?;
        source.validate_visual()?;
        Ok(Self::of(&source))
    }

    /// Little-endian counts and float32 values; equal meshes encode equal.
    pub fn encode(&self) -> Vec<u8> {
        let mut bytes = Vec::with_capacity(
            4 + 1 + self.vertices.len() * 24 + 1 + self.indices.len() * 4 / 3 + 1 + 12 + 4 * 16,
        );
        fn floats(bytes: &mut Vec<u8>, values: &[f32]) {
            for value in values {
                bytes.extend_from_slice(&value.to_le_bytes());
            }
        }
        bytes.extend_from_slice(Self::MAGIC);
        bytes.push(self.vertices.len() as u8);
        for list in [&self.vertices, &self.normals] {
            for vertex in list {
                floats(&mut bytes, vertex);
            }
        }
        bytes.push(self.indices.len() as u8);
        bytes.extend_from_slice(&self.indices);
        bytes.extend_from_slice(&self.colors);
        bytes.push(u8::from(self.show_head));
        floats(&mut bytes, &self.head_position);
        for wheel in &self.wheels {
            floats(&mut bytes, &wheel.position);
            floats(&mut bytes, &[wheel.radius]);
        }
        bytes
    }

    /// Admits only what a valid car record yields: counts within the
    /// record's limits, indices on active vertices, finite body geometry,
    /// four wheels with nonnegative radii and no trailing bytes.
    pub fn decode(bytes: &[u8]) -> Result<Self> {
        ensure!(bytes.starts_with(Self::MAGIC), "Invalid car mesh");
        let mut rest = &bytes[4..];
        fn take<'a>(rest: &mut &'a [u8], length: usize) -> Result<&'a [u8]> {
            ensure!(rest.len() >= length, "Truncated car mesh");
            let (taken, after) = rest.split_at(length);
            *rest = after;
            Ok(taken)
        }
        fn floats<const N: usize>(bytes: &[u8]) -> [f32; N] {
            std::array::from_fn(|i| f32::from_le_bytes(bytes[i * 4..i * 4 + 4].try_into().unwrap()))
        }
        let body = usize::from(take(&mut rest, 1)?[0]);
        ensure!(body <= Self::MAX_VERTICES, "Too many car mesh vertices");
        let vertices = take(&mut rest, body * 12)?
            .chunks(12)
            .map(floats::<3>)
            .collect();
        let normals = take(&mut rest, body * 12)?
            .chunks(12)
            .map(floats::<3>)
            .collect();
        let count = usize::from(take(&mut rest, 1)?[0]);
        ensure!(
            count <= Self::MAX_INDICES && count.is_multiple_of(3),
            "Invalid car mesh index count"
        );
        let indices = take(&mut rest, count)?.to_vec();
        let colors = take(&mut rest, count / 3)?.to_vec();
        let show_head = match take(&mut rest, 1)?[0] {
            0 => false,
            1 => true,
            _ => anyhow::bail!("Invalid car mesh head flag"),
        };
        let head_position = floats::<3>(take(&mut rest, 12)?);
        let wheels = take(&mut rest, 64)?
            .chunks(16)
            .map(|wheel| {
                let [x, y, z, radius] = floats::<4>(wheel);
                Wheel {
                    position: [x, y, z],
                    radius,
                }
            })
            .collect::<Vec<_>>();
        ensure!(rest.is_empty(), "Trailing car mesh bytes");
        let mesh = Self {
            vertices,
            normals,
            indices,
            colors,
            show_head,
            head_position,
            wheels,
        };
        ensure!(
            mesh.indices.iter().all(|&i| usize::from(i) < body),
            "Car mesh index outside active vertices"
        );
        ensure!(
            mesh.vertices
                .iter()
                .chain(&mesh.normals)
                .flatten()
                .all(|v| v.is_finite()),
            "Nonfinite car mesh"
        );
        ensure!(
            mesh.wheels.iter().all(|wheel| wheel.radius >= 0.),
            "Negative car mesh wheel radius"
        );
        Ok(mesh)
    }
}

pub fn car(
    driver: &crate::session::metadata::Driver,
    palette: &Palette,
    model: &str,
) -> Result<Car> {
    palette.validate()?;
    let source = super::car::Car::decode(&driver.definition)?;
    source.validate_visual()?;
    let d = &source.definition;
    let primary = driver.primary_color.unwrap_or([255, 110, 26]);
    let secondary = driver.secondary_color.unwrap_or([230, 235, 240]);
    let mut colors = palette.colors.clone();
    colors[..8].copy_from_slice(&paint_slots(primary, secondary));
    if let Some(hd) = &driver.hd_model {
        hd.validate()?;
    }
    let [x, y, z] = d.vec(0x10);
    let mesh = Mesh::of(&source);
    Ok(Car {
        schema: 1,
        name: source.name.clone(),
        index: driver.car_index,
        source: (!driver.car.is_empty()).then(|| driver.car.clone()),
        file_sha256: driver.pack_sha256.clone(),
        record_sha256: sha256(&d.raw),
        handling: model.into(),
        palette_source: palette.source.clone(),
        palette_sha256: palette.sha256.clone(),
        palette: colors,
        primary_color: primary,
        secondary_color: secondary,
        vertices: mesh.vertices,
        normals: mesh.normals,
        indices: mesh.indices,
        colors: mesh.colors,
        show_head: mesh.show_head,
        head_position: mesh.head_position,
        wheels: mesh.wheels,
        source_parameters: SourceParameters {
            geometry: Geometry {
                body_size: Size { x, y, z },
            },
        },
        hd_model_id: driver.hd_model_id.clone(),
        hd_model: driver.hd_model.clone(),
        car_style: driver.car_style,
        helmet_color: driver.helmet_color,
        shadow: Shadow::of(&source),
    })
}
/// Names indexed by GR1 object type minus one, including the unused type 33 slot.
pub const GR1_OBJECT_NAMES: [&str; 36] = [
    "Concrete wall",
    "Soft wall",
    "Hay bale",
    "Palm tree",
    "Leaf tree",
    "Bush",
    "Traffic sign",
    "Light",
    "Stone",
    "Sunk tyre",
    "Booth",
    "House",
    "Office block",
    "Stand",
    "Boat",
    "Pier",
    "Bridge",
    "Flat bridge",
    "Fir tree",
    "Pine tree",
    "Cactus",
    "Gate",
    "Fence",
    "Concrete post",
    "Road cone",
    "Telephone pole",
    "Office block (short)",
    "Office block (small)",
    "Armco barrier",
    "Pedestrian bridge",
    "Invisible wall",
    "Person",
    "Unused",
    "Hedge",
    "Hedge (short)",
    "Road cone (moveable)",
];
pub fn cache_directory_for(config: Option<&str>) -> Option<PathBuf> {
    match std::env::var_os("REVERSERALLY_SCENERY_CACHE") {
        Some(v) if v == "off" => None,
        Some(v) => Some(v.into()),
        None => match config {
            Some("off") => None,
            Some(path) => Some(path.into()),
            None => Some(std::env::temp_dir().join("reverserally/scenery-native-v3")),
        },
    }
}
/// Shared initial grounding and native GR2 crossing placement for visual scenes.
pub fn place_object(
    terrain: &Terrain,
    gr2_heights: Option<&crate::physics::terrain::Heightmap>,
    kind: u8,
    style: u8,
    position: [f64; 2],
    heading: f64,
) -> Object {
    let [x, z] = position;
    // Preserve the importer's double-precision initial grounding. Long objects
    // subsequently use the native float32 terrain sampler in their recipes.
    let side = crate::terrain_data::height_side(&terrain.heights);
    let u = (x / f64::from(terrain.world_size)).clamp(0., 1.) * (side - 1) as f64;
    let v = (z / f64::from(terrain.world_size)).clamp(0., 1.) * (side - 1) as f64;
    let ix = (u as usize).min(side - 2);
    let iz = (v as usize).min(side - 2);
    let a = u - ix as f64;
    let b = v - iz as f64;
    let h = |dx, dz| {
        f64::from(crate::terrain_data::height_sample(
            &terrain.heights,
            (iz + dz) * side + ix + dx,
        ))
    };
    let y = if side == 64 { 0.05 } else { 18.0 }
        * ((h(0, 0) * (1. - a) + h(1, 0) * a) * (1. - b) + (h(0, 1) * (1. - a) + h(1, 1) * a) * b);
    let mut placed = Object {
        kind,
        style,
        position: [x as f32, y as f32, z as f32],
        axis: [heading.cos() as f32, 0., heading.sin() as f32],
    };
    if let (Some(spec), Some(h)) = (crate::gr2_objects::get(kind), gr2_heights) {
        // Use the same float32 heading and sampler as the native session.
        let a = heading as f32;
        placed.axis = [a.cos(), 0., a.sin()];
        (placed.position, placed.axis) = crate::gr2_objects::crossings::place(
            spec.source,
            placed.position,
            placed.axis,
            terrain.water_level,
            |q| h.height(q, false),
        );
    }
    placed
}

/// What a track view is for: a preview without cars, or a race with them.
#[derive(Clone, Copy)]
pub enum TrackUse {
    Preview,
    Race { cars: usize },
}

/// One authored object: a grid slot or scenery.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct TrackObject {
    pub kind: u8,
    #[serde(default)]
    pub auxiliary: u8,
    pub raw_position: [u16; 2],
    pub raw_angle: u16,
    pub position: [f64; 2],
    pub heading: f64,
}

/// A track view's scenery summary. The primitives travel in the payload.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SceneryView {
    pub schema: u32,
    pub source: Option<String>,
    pub generator: String,
    pub seed: u64,
    pub palette: Vec<[u8; 3]>,
    pub rendered_objects: BTreeMap<String, usize>,
    pub approximate_objects: BTreeMap<String, usize>,
    pub invisible_objects: BTreeMap<String, usize>,
    pub omitted_objects: BTreeMap<String, usize>,
    pub names: BTreeMap<String, String>,
    pub status: String,
    pub cache_status: String,
}

/// A track's presentation and race geometry, as launches, replays and
/// previews carry it. Its land and height maps, scenery primitives and
/// starting terrain travel beside it in the payload.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct TrackView {
    pub schema: u32,
    pub name: String,
    pub source: String,
    pub source_format: String,
    pub file_sha256: String,
    pub course_sha256: String,
    pub format_version: u16,
    pub reversed: bool,
    pub world_size: u16,
    pub water_level: f64,
    pub view_angle: i16,
    pub view_rotation: i16,
    pub original_zoom: u8,
    pub camera_height: u8,
    pub finish_line_flag: u8,
    /// Grid slots first, as in the track file.
    pub objects: Vec<TrackObject>,
    pub starts: Vec<TrackObject>,
    pub pits: Vec<[u16; 3]>,
    /// Timing lines in raw 1024-unit track coordinates.
    pub checkpoints: Vec<[f64; 4]>,
    pub limiters: Vec<[u16; 4]>,
    pub ai_line: Vec<[u16; 2]>,
    pub pit_line: Vec<[u16; 2]>,
    pub author: String,
    pub description: String,
    pub lap_length_meters: u32,
    pub calculated_lap_length_meters: u32,
    /// The record table the race shows, replaced from SQLite where the
    /// track file has none.
    pub records: crate::track_records::Records,
    pub omitted_objects: BTreeMap<String, usize>,
    pub unknown_land_ids: Vec<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub import_notice: Option<String>,
    pub handling_scope: String,
    pub limitations: Vec<String>,
    /// GR1 moving-object styles by object index, for GR2 tracks that use them.
    #[serde(default)]
    pub gr1_moving_styles: BTreeMap<usize, u8>,
    pub palette_source: String,
    pub palette_sha256: String,
    pub land_colors: Vec<[u8; 3]>,
    pub runtime_colors: Vec<[u8; 3]>,
    pub runtime_mark_colors: Vec<[u8; 3]>,
    pub runtime_palette_schema: String,
    pub water_color: [u8; 3],
    pub scenery: SceneryView,
    pub selected_start: Option<usize>,
    pub collision_scenery_visible: bool,
}

impl TrackView {
    pub fn is_gr2(&self) -> bool {
        self.source_format == "gr2-track-v8"
    }

    /// The track file's own fields, without presentation or scenery.
    pub fn geometry(track: &Track) -> Self {
        let gr2 = track.gr2.as_ref();
        let objects: Vec<TrackObject> = track
            .objects
            .iter()
            .enumerate()
            .map(|(i, o)| {
                let (position, heading) = match gr2.and_then(|g| g.objects.get(i)) {
                    Some(p) => ([f64::from(p[0]), f64::from(p[1])], -f64::from(p[2])),
                    None => (
                        [
                            f64::from(o.x) * f64::from(track.size) / 1024.0,
                            f64::from(o.z) * f64::from(track.size) / 1024.0,
                        ],
                        -f64::from(o.angle) / 10000.0,
                    ),
                };
                TrackObject {
                    kind: o.kind,
                    auxiliary: o.auxiliary,
                    raw_position: [o.x, o.z],
                    raw_angle: o.angle,
                    position,
                    heading,
                }
            })
            .collect();
        Self {
            schema: 1,
            source_format: if gr2.is_some() {
                "gr2-track-v8"
            } else {
                "gr1-trk"
            }
            .into(),
            file_sha256: sha256(&track.raw),
            course_sha256: track.course_sha256(),
            format_version: track.version,
            reversed: track.reversed,
            world_size: u16::from(track.size),
            water_level: if gr2.is_some() {
                f64::from(track.water_level())
            } else {
                f64::from(track.water) * 0.05
            },
            view_angle: track.view_angle,
            view_rotation: track.rotation,
            original_zoom: track.zoom,
            camera_height: track.camera_height,
            finish_line_flag: track.finish_line,
            starts: objects.iter().take(track.grid_slots()).copied().collect(),
            objects,
            pits: track.pits.clone(),
            checkpoints: match gr2 {
                Some(g) => g
                    .gates
                    .iter()
                    .map(|gate| gate.map(|v| v * 1024. / f64::from(track.size)))
                    .collect(),
                None => track.checkpoints.iter().map(|c| c.map(f64::from)).collect(),
            },
            limiters: track.limiters.clone(),
            ai_line: track.ai_line.clone(),
            pit_line: track.pit_line.clone(),
            author: track.author.clone(),
            description: track.description.clone(),
            lap_length_meters: track.ai_track_length(),
            calculated_lap_length_meters: track.calculated_lap_length_meters(),
            records: track.records(),
            unknown_land_ids: (16..=u8::MAX).filter(|v| track.land.contains(v)).collect(),
            ..Default::default()
        }
    }
}

/// A track view carrying its own payload as one binary field, for previews
/// written by another process.
pub fn track(
    track: &Track,
    path: &Path,
    palette: &Palette,
    no_scenery: bool,
    view: TrackUse,
    start: usize,
    cache: Option<&str>,
) -> Result<Value> {
    let (view, payload) = track_parts(track, path, palette, no_scenery, view, start, cache)?;
    let mut value = serde_json::to_value(view)?;
    payload.embed(&mut value);
    Ok(value)
}

/// A track view and, beside it, its payload without starting terrain.
pub fn track_parts(
    track: &Track,
    path: &Path,
    palette: &Palette,
    no_scenery: bool,
    view: TrackUse,
    start: usize,
    cache: Option<&str>,
) -> Result<(TrackView, Payload)> {
    palette.validate()?;
    let gr2 = track.gr2.as_ref();
    let world_size = f32::from(track.size);
    let terrain = Terrain {
        world_size,
        water_level: if gr2.is_some() {
            track.water_level()
        } else {
            (f64::from(track.water) * 0.05) as f32
        },
        heights: track.heights.clone(),
    };
    let geometry = TrackView::geometry(track);
    let objects = &geometry.objects;
    let gr1_moving_styles = track
        .objects
        .iter()
        .enumerate()
        .skip(track.grid_slots())
        .filter(|(_, o)| o.kind == 36 && gr2.is_some_and(|g| g.defaults.use_gr1_objects))
        .map(|(i, o)| (i, o.auxiliary))
        .collect();
    let gr2_heights = gr2
        .map(|_| crate::physics::terrain::Heightmap::new(&track.heights, world_size))
        .transpose()?;
    let mut counts = BTreeMap::<String, usize>::new();
    let mut native = Vec::new();
    // GR1 starts occupy the first six records even when tagged as kind 1.
    for object in objects.iter().skip(track.grid_slots()) {
        let kind = object.kind;
        if kind == 0 || (matches!(view, TrackUse::Race { .. }) && matches!(kind, 36 | 174 | 178)) {
            continue;
        }
        *counts.entry(kind.to_string()).or_default() += 1;
        if kind == 31 || kind == 33 || (kind > 36 && crate::gr2_objects::get(kind).is_none()) {
            continue;
        }
        native.push(place_object(
            &terrain,
            gr2_heights.as_ref(),
            kind,
            if gr2.is_some() { object.auxiliary } else { 0 },
            object.position,
            object.heading,
        ));
    }
    let (mut primitives, cache_status) = if no_scenery {
        (Vec::new(), "disabled")
    } else {
        scenery_native::cached(&terrain, &native, cache_directory_for(cache).as_deref())?
    };
    // Occupancy belongs to this session, not the shared terrain/object cache.
    if !no_scenery && matches!(view, TrackUse::Race { cars } if cars > 1) {
        crate::gr2_objects::populate_stands(&native, &mut primitives)?;
    }
    if gr2.is_some_and(|g| g.defaults.use_gr1_objects) {
        crate::gr1_objects::default_paints(&mut primitives);
    }
    let mut rendered = BTreeMap::new();
    let mut approximate = BTreeMap::new();
    let mut invisible = BTreeMap::new();
    let mut omitted = counts.clone();
    if !no_scenery {
        for (kind, &count) in &counts {
            let k: u8 = kind.parse()?;
            if k == 31 {
                invisible.insert(kind.clone(), count);
            } else if k == 36 || crate::gr2_objects::get(k).is_some() {
                approximate.insert(kind.clone(), count);
            } else if matches!(k,1..=30|32|34..=35) {
                rendered.insert(kind.clone(), count);
            } else {
                continue;
            }
            omitted.remove(kind);
        }
    }
    let mut names: BTreeMap<String, String> = GR1_OBJECT_NAMES
        .iter()
        .enumerate()
        .filter(|(i, _)| *i != 32)
        .map(|(i, s)| ((i + 1).to_string(), (*s).to_owned()))
        .collect();
    for spec in crate::gr2_objects::SPECS {
        names.insert(spec.kind().to_string(), spec.name.into());
    }
    let (land_colors, runtime_colors, runtime_mark_colors) =
        terrain_colors(palette, gr2.is_some())?;
    let scenery = if primitives.is_empty() {
        Vec::new()
    } else {
        scenery_native::codec::encode(&primitives)?
    };
    let stem = path.file_stem().unwrap_or_default().to_string_lossy();
    let import_notice = gr2.map(|g| {
        format!(
            "Experimental GR2: full terrain; authored starts; RR handling and scenery; {} pit-limit polygons use RR's GR1 limiter",
            g.limiter_polygons.len()
        )
    });
    let view = TrackView {
        name: if track.reversed {
            format!("{stem} (Reverse)")
        } else {
            stem.into_owned()
        },
        source: display_path(path),
        omitted_objects: omitted.clone(),
        handling_scope: import_notice.clone().unwrap_or_else(|| {
            "Native consumables, active service and one to twenty-four human/AI drivers".into()
        }),
        import_notice,
        limitations: vec![
            "Fixed 100 Hz model; complete original-engine parity is unverified".into(),
        ],
        gr1_moving_styles,
        palette_source: palette.source.clone(),
        palette_sha256: palette.sha256.clone(),
        land_colors,
        runtime_colors,
        runtime_mark_colors,
        runtime_palette_schema: "combined-material-palette-v1".into(),
        water_color: palette.colors[122],
        scenery: SceneryView {
            schema: 3,
            source: None,
            generator: "native-scenery-v1".into(),
            seed: 1,
            palette: palette.colors.clone(),
            rendered_objects: rendered,
            approximate_objects: approximate,
            invisible_objects: invisible,
            omitted_objects: omitted,
            names,
            status: if no_scenery {
                "disabled"
            } else if counts.is_empty() {
                "empty"
            } else {
                "native-procedural"
            }
            .into(),
            cache_status: cache_status.into(),
        },
        selected_start: Some(start),
        collision_scenery_visible: !no_scenery,
        ..geometry
    };
    Ok((
        view,
        Payload {
            landmap: track.land.clone(),
            heights: track.heights.clone(),
            scenery,
            material: Vec::new(),
        },
    ))
}

pub type TerrainColors = (Vec<[u8; 3]>, Vec<[u8; 3]>, Vec<[u8; 3]>);

// Undo the dark-colour lift in ground.wgsl before storing GR1 soil albedo.
// That lift helps asphalt, but compresses the authored mud/gravel contrast.
// Work in linear light and scale all channels together to retain palette hue.
fn soil_albedo(rgb: [u8; 3]) -> [u8; 3] {
    let linear = rgb.map(|v| {
        let v = f64::from(v) / 255.;
        if v <= 0.04045 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    });
    let peak = linear.into_iter().fold(0., f64::max);
    let source = if peak < 0.152 {
        peak / 3.8
    } else if peak < 0.21 {
        0.04 + (peak - 0.152) * (0.14 / 0.058)
    } else if peak < 0.4 {
        0.18 + (peak - 0.21) * (0.22 / 0.19)
    } else {
        peak
    };
    linear.map(|v| {
        let v = v * source / peak.max(f64::EPSILON);
        let srgb = if v <= 0.0031308 {
            v * 12.92
        } else {
            1.055 * v.powf(1. / 2.4) - 0.055
        };
        (srgb * 255.).round().clamp(0., 255.) as u8
    })
}

pub fn terrain_colors(palette: &Palette, gr2: bool) -> Result<TerrainColors> {
    palette.validate()?;
    let mut land: Vec<_> = super::track::LAND_PALETTE
        .iter()
        .map(|i| palette.colors[usize::from(*i)])
        .collect();
    if gr2 {
        land[13..15].copy_from_slice(&crate::terrain_data::GR2_TARMAC_COLORS);
    }
    // Native light/dark indices for materials 0..47. Loose material 40..47 has
    // its own grey ramp over every surface, the same one Classic dithers.
    let table: Value = serde_json::from_str(include_str!(
        "../../../../resources/terrain/material-ramps.json"
    ))?;
    let codes: Vec<usize> = serde_json::from_value(table["light"].clone())?;
    anyhow::ensure!(codes.len() == 48, "Material palette needs 48 light indices");
    let mut runtime: Vec<_> = codes.iter().map(|i| palette.colors[*i]).collect();
    let dark: Vec<usize> = serde_json::from_value(table["dark"].clone())?;
    let mut runtime_marks = runtime.clone();
    // Lit grass/sand endpoints repeat; shaded endpoints carry the wear ramp.
    // Transfer that ramp onto the existing ground albedo rather than using an
    // already-lit display color as PBR albedo (which would make tracks pale).
    for id in 8..28 {
        let base = id & !3;
        runtime_marks[id] = std::array::from_fn(|channel| {
            let reference = f32::from(palette.colors[dark[base]][channel]).max(1.);
            let ratio = (f32::from(palette.colors[dark[id]][channel]) / reference).min(1.);
            (f32::from(runtime[base][channel]) * ratio).round() as u8
        });
    }
    if !gr2 {
        // GR1 seeds grass 8..10 and sand 20..22 at loading. Each family's light
        // endpoints coincide, but its original shaded endpoints differ.
        // Reuse the wear ramps' relative shades without changing either base
        // color or adding randomness. Native GR2 retains its authored colors.
        for base in [8, 20] {
            runtime[base + 1..base + 4].copy_from_slice(&runtime_marks[base + 1..base + 4]);
        }
        // Wear must use the same transfer, otherwise a tyre can brighten the soil.
        for id in 12..20 {
            runtime[id] = soil_albedo(runtime[id]);
            runtime_marks[id] = soil_albedo(runtime_marks[id]);
        }
    } else {
        // Native GR2 roads keep oil and both tarmacs apart; tyre marks darken tarmac.
        let roads = &crate::terrain_data::GR2_ROAD_SHADES;
        runtime[..8].copy_from_slice(roads);
        runtime_marks[..8].copy_from_slice(roads);
    }
    Ok((land, runtime, runtime_marks))
}
pub fn preview(options: &Value) -> Result<Value> {
    let path =
        Path::new(options["track"].as_str().context("Missing track path")?).canonicalize()?;
    let track = Track::decode_with_object_style(
        &read_bounded(&path, super::track::MAX_SIZE)?,
        options
            .get("force_object_style")
            .filter(|v| !v.is_null())
            .map(|v| serde_json::from_value(v.clone()))
            .transpose()?
            .unwrap_or_default(),
    )?;
    let palette = Palette::load_in_directory(
        options["palette"].as_str(),
        &[&path],
        options["data_directory"].as_str().map(Path::new),
    )?;
    let (mut view, payload) = self::track_parts(
        &track,
        &path,
        &palette,
        options["no_scenery"].as_bool().unwrap_or(false),
        TrackUse::Preview,
        0,
        options["scenery_cache"].as_str(),
    )?;
    view.handling_scope = "visual-preview".into();
    view.selected_start = None;
    let mut visual = serde_json::to_value(view)?;
    payload.embed(&mut visual);
    Ok(
        json!({"track":visual,"author":track.author.trim(),"lap_length_meters":track.ai_track_length(),"records":track.records(),"source_sha256":sha256(&track.raw),"course_sha256":track.course_sha256()}),
    )
}

#[cfg(test)]
mod paint_slot_tests {
    use super::*;

    #[test]
    fn classic_and_smooth_show_each_slot_one_step_up_its_ramp() {
        let lit: Vec<_> = (0..10).map(lit_slot).collect();
        assert_eq!(lit, [1, 2, 2, 3, 5, 6, 6, 7, 8, 9]);
        assert_eq!(lit_slot(255), 255);
        let palette = lit_palette(&[[9; 3]; 256], [200, 100, 40], [10, 20, 30]);
        assert_eq!(palette[0], [200, 100, 40]);
        assert_eq!(palette[4], [10, 20, 30]);
        assert_eq!(palette[1], [150 + 64, 75 + 64, 30 + 64]);
        assert_eq!(&palette[8..], &[[9; 3]; 248]);
    }
}

#[cfg(test)]
mod terrain_color_tests {
    use super::*;

    #[test]
    fn gr1_grass_and_sand_use_original_relative_shades_and_preserve_gr2_and_wear() {
        let mut palette = Palette {
            source: "test palette".into(),
            sha256: String::new(),
            colors: vec![[100, 120, 140]; 256],
        };
        palette.colors[30] = [80, 120, 160];
        palette.colors[44] = [100, 200, 100];
        palette.colors[42] = [80, 100, 50];
        palette.colors[40] = [50, 50, 25];
        palette.colors[38] = [25, 25, 10];
        palette.colors[75] = [200, 160, 80];
        palette.colors[89] = [100, 200, 100];
        palette.colors[87] = [80, 100, 50];
        palette.colors[85] = [50, 50, 25];
        palette.colors[83] = [25, 25, 10];
        let original = palette.colors.clone();
        let (_, gr1, gr1_marks) = terrain_colors(&palette, false).unwrap();
        let (_, gr2, gr2_marks) = terrain_colors(&palette, true).unwrap();
        assert_eq!(
            gr1[8..12],
            [[80, 120, 160], [64, 60, 80], [40, 30, 40], [20, 15, 16]]
        );
        assert_eq!(gr2[8..12], [[80, 120, 160]; 4]);
        assert_eq!(
            gr1[20..24],
            [[200, 160, 80], [160, 80, 40], [100, 40, 20], [50, 20, 8]]
        );
        assert_eq!(gr2[20..24], [[200, 160, 80]; 4]);
        assert_eq!(gr1_marks[8..12], gr2_marks[8..12]);
        assert_eq!(gr1_marks[20..], gr2_marks[20..]);
        assert_eq!(gr1[9..12], gr1_marks[9..12]);
        assert_eq!(gr1[21..24], gr1_marks[21..24]);
        assert_eq!(gr1[20], gr2[20]);
        assert_eq!(gr1[24..], gr2[24..]);
        assert_eq!(palette.colors, original);

        palette.colors[44] = [0, 200, 0];
        palette.colors[89] = [0, 200, 0];
        let (_, runtime, _) = terrain_colors(&palette, false).unwrap();
        assert_eq!(runtime[8], palette.colors[30]);
        assert_eq!(runtime[20], palette.colors[75]);

        // A flat or black user palette must stay flat/black and remain bounded.
        for color in [[0, 0, 0], [20, 120, 200]] {
            palette.colors.fill(color);
            let (_, runtime, _) = terrain_colors(&palette, false).unwrap();
            assert_eq!(runtime[8..12], [color; 4]);
            assert_eq!(runtime[20..24], [color; 4]);
        }
    }

    #[test]
    fn gr2_roads_separate_both_tarmacs_while_gr1_keeps_palette_shades() {
        let mut palette = Palette {
            source: "bundled RR palette".into(),
            sha256: String::new(),
            colors: crate::assets::car::decode_palette(include_bytes!(
                "../../../../assets/palettes/RR/ReverseRally.pal"
            ))
            .unwrap(),
        };
        let roads = crate::terrain_data::GR2_ROAD_SHADES;
        let luma = |c: [u8; 3]| c.map(u32::from).iter().sum::<u32>();
        // Tarmac 2 (1) is lighter than Tarmac 1 (2); tyre marks only darken.
        for shade in roads[1..].windows(2) {
            assert!(luma(shade[0]) > luma(shade[1]));
        }
        assert!(luma(roads[1]) * 4 >= luma(roads[2]) * 5);
        assert_eq!(roads[0], [0; 3]);
        for _ in 0..2 {
            let (_, gr1, gr1_marks) = terrain_colors(&palette, false).unwrap();
            let (_, gr2, gr2_marks) = terrain_colors(&palette, true).unwrap();
            assert_eq!(gr2[..8], roads);
            assert_eq!(gr2_marks[..8], roads);
            // GR1 keeps its own shade ramp, palette indices 8 down to 2.
            for (id, index) in (1..8).zip((2..=8).rev()) {
                assert_eq!(gr1[id], palette.colors[index]);
                assert_eq!(gr1_marks[id], palette.colors[index]);
            }
            // GR1 oil keeps its palette entry; every other material is shared.
            assert_eq!(gr1[0], palette.colors[1]);
            assert_eq!(gr1[24..], gr2[24..]);
            palette.colors[2..=8].fill([90, 10, 10]);
        }
    }

    #[test]
    fn bundled_palette_distinguishes_generated_grass_and_sand_without_changing_anchors() {
        let palette = Palette {
            source: "bundled RR palette".into(),
            sha256: String::new(),
            colors: crate::assets::car::decode_palette(include_bytes!(
                "../../../../assets/palettes/RR/ReverseRally.pal"
            ))
            .unwrap(),
        };
        let (_, runtime, _) = terrain_colors(&palette, false).unwrap();
        for (base, anchor) in [(8, 30), (20, 75)] {
            assert_eq!(runtime[base], palette.colors[anchor]);
            assert!(runtime[base][1] > runtime[base + 1][1]);
            assert!(runtime[base + 1][1] > runtime[base + 2][1]);
        }
    }

    #[test]
    fn gr1_soil_preserves_dark_contrast_and_wear_with_grey_loose_gravel_and_gr2_unchanged() {
        let palette = Palette {
            source: "bundled RR palette".into(),
            sha256: String::new(),
            colors: crate::assets::car::decode_palette(include_bytes!(
                "../../../../assets/palettes/RR/ReverseRally.pal"
            ))
            .unwrap(),
        };
        let (_, gr1, marks) = terrain_colors(&palette, false).unwrap();
        let (_, gr2, _) = terrain_colors(&palette, true).unwrap();
        for base in [12, 16] {
            assert!(gr1[base].iter().zip(gr2[base]).all(|(&a, b)| a < b));
            assert_eq!(marks[base], gr1[base]);
            for shade in base..base + 3 {
                assert!(gr1[shade][0] > gr1[shade + 1][0]);
            }
        }
        // GR1 draws loose material grey over every surface, never as the
        // gravel, grass or paint beneath it.
        for loose in 40..48 {
            assert_eq!(gr1[loose], palette.colors[18]);
            assert_eq!(marks[loose], palette.colors[18]);
            assert_eq!(gr2[loose], palette.colors[18]);
        }
        assert_ne!(gr1[43], gr1[16]);
        assert_eq!(gr2[12], palette.colors[48]);
        assert_eq!(gr2[16], palette.colors[63]);
        let mut previous = 0;
        for value in 0..=255 {
            let rgb = soil_albedo([value; 3]);
            assert_eq!(rgb, [rgb[0]; 3]);
            assert!(rgb[0] >= previous && rgb[0] <= value);
            previous = rgb[0];
        }
        assert_eq!(soil_albedo([0; 3]), [0; 3]);
        assert_eq!(soil_albedo([255; 3]), [255; 3]);
    }
}

#[cfg(test)]
mod payload_tests {
    use super::*;

    #[test]
    fn stored_views_keep_their_payload_as_bytes_and_reject_views_without_it() {
        let track =
            Track::decode(include_bytes!("../../../../assets/tracks/RR/kaward.trk")).unwrap();
        let palette = Palette::load(
            Some(concat!(
                env!("GAME_ROOT"),
                "/assets/palettes/RR/ReverseRally.pal"
            )),
            &[],
        )
        .unwrap();
        let (view, mut payload) = track_parts(
            &track,
            Path::new("kaward.trk"),
            &palette,
            false,
            TrackUse::Preview,
            0,
            Some("off"),
        )
        .unwrap();
        payload.material = vec![8; payload.landmap.len()];
        let view = serde_json::to_value(view).unwrap();
        // The view leaves the maps and scenery to the payload.
        assert!(view.get("landmap").is_none() && view.get("heights").is_none());
        assert!(view["scenery"].get("packed_primitives_hex").is_none());
        assert_eq!(payload.landmap, track.land);
        assert!(!payload.primitives().unwrap().is_empty());
        // Stored as one field, which the replay encoding keeps as raw bytes.
        let mut stored = view.clone();
        payload.embed(&mut stored);
        let added = crate::recording::encode_value(&stored).unwrap().len()
            - crate::recording::encode_value(&view).unwrap().len();
        assert!(added <= payload.encode().len() + 64, "{added}");
        assert_eq!(Payload::take(&mut stored).unwrap(), payload);
        assert_eq!(stored, view);
        // Views stored before the payload carried JSON arrays: rejected.
        let mut old = view.clone();
        old["landmap"] = json!(payload.landmap);
        old["heights"] = json!(payload.heights);
        assert!(Payload::take(&mut old).is_err());
        // Truncated or padded bytes are rejected.
        let bytes = payload.encode();
        assert!(Payload::decode(&bytes[..bytes.len() - 1]).is_err());
        assert!(Payload::decode(&[bytes.as_slice(), &[0]].concat()).is_err());
    }
}

#[cfg(test)]
mod mesh_tests {
    use super::*;

    #[test]
    fn stored_meshes_round_trip_every_bundled_car_and_reject_damage() {
        let pack = include_bytes!("../../../../assets/cars/RR/ReverseRally.car");
        let palette = Palette {
            source: "bundled RR palette".into(),
            sha256: String::new(),
            colors: crate::assets::car::decode_palette(include_bytes!(
                "../../../../assets/palettes/RR/ReverseRally.pal"
            ))
            .unwrap(),
        };
        for source in crate::assets::car::decode_pack(pack).unwrap() {
            let definition = source.definition.raw.to_vec();
            let mesh = Mesh::from_definition(&definition).unwrap();
            let bytes = mesh.encode();
            assert_eq!(Mesh::decode(&bytes).unwrap(), mesh);
            assert_eq!(Mesh::decode(&bytes).unwrap().encode(), bytes);
            // The stored mesh is the geometry a launched car draws.
            let car = car(
                &crate::session::metadata::Driver {
                    definition,
                    ..Default::default()
                },
                &palette,
                "ghost",
            )
            .unwrap();
            assert_eq!(
                (
                    &car.vertices,
                    &car.normals,
                    &car.indices,
                    &car.colors,
                    car.show_head,
                    car.head_position,
                    &car.wheels
                ),
                (
                    &mesh.vertices,
                    &mesh.normals,
                    &mesh.indices,
                    &mesh.colors,
                    mesh.show_head,
                    mesh.head_position,
                    &mesh.wheels
                )
            );
            assert!(Mesh::decode(&bytes[..bytes.len() - 1]).is_err());
            assert!(Mesh::decode(&[bytes.as_slice(), &[0]].concat()).is_err());
            let mut outside = mesh.clone();
            outside.indices[0] = outside.vertices.len() as u8;
            assert!(Mesh::decode(&outside.encode()).is_err());
            let mut nonfinite = mesh.clone();
            nonfinite.vertices[0][1] = f32::NAN;
            assert!(Mesh::decode(&nonfinite.encode()).is_err());
        }
    }
}
