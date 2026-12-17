//! Bounded, presentation-only GLB extensions. Never passed to vehicle physics.
use super::{
    car::{Car, MAX_PACK_BYTES},
    sha256,
};
use anyhow::{Context, Result, bail, ensure};
use glam::{Mat3, Mat4, Quat, Vec3};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

#[cfg(test)]
mod limits_tests;
#[cfg(test)]
#[path = "../../../../tests/support/hd_pack.rs"]
mod test_pack;
#[cfg(test)]
use test_pack::append;
mod styles;
pub mod texture;
pub use styles::{
    DEFAULT_RIM_COLOR, DEFAULT_RIM_SIZE, HeadStyle, MAX_WHEEL_RADIUS, RimStyle, WheelRadius,
    WheelRim, WheelStyle, WheelValues, WheelWidth,
};

pub const MAGIC: &[u8; 8] = b"RRHDGLB\0";
pub const MAX_TRIANGLES: usize = 128;
/// Whether an HD model may carry a texture. While this is off, packs and the
/// car editor refuse a GLB that holds an image, and a stored model with a
/// texture fails validation. Everything past admission is kept: atlas
/// decoding, storage, drawing and the texture options. Turning this on
/// brings textured cars back.
pub const TEXTURES: bool = false;
/// The reason a textured model is refused while [`TEXTURES`] is off.
const NO_TEXTURES: &str = "HD car models cannot carry a texture";

/// Unit tests admit textures whatever [`TEXTURES`] says, so the kept texture
/// code stays tested. Process tests see the game's answer: they check the
/// refusal, and those that need a textured car return early.
fn textures_admitted() -> bool {
    TEXTURES || crate::test_mode::enabled()
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum Paint {
    Palette(u8),
    /// glTF baseColorFactor is linear, not sRGB.
    Linear([f32; 3]),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Part {
    Body,
    Wheels,
    Head,
}

/// Switchable luminous surfaces, independent of paint and optional car parts.
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum Light {
    #[default]
    None,
    Headlight,
    BrakeLight,
}

impl Light {
    pub fn label(self) -> &'static str {
        match self {
            Self::None => "None",
            Self::Headlight => "Headlight",
            Self::BrakeLight => "Brake light",
        }
    }
}

impl Part {
    pub fn enabled(self, wheels: bool, head: bool) -> bool {
        match self {
            Self::Body => true,
            Self::Wheels => wheels,
            Self::Head => head,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Model {
    pub vertices: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    pub indices: Vec<u32>,
    pub paints: Vec<Paint>,
    pub parts: Vec<Part>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub texture: Option<texture::Texture>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub texcoords: Vec<[f32; 2]>,
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub textured: BTreeSet<usize>,
    /// Sparse triangle assignments. Omitted for older observation replays.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub lights: BTreeMap<usize, Light>,
    pub wheel_style: WheelStyle,
    /// Drawn and rolling radius of the wheels, custom or standard, measured
    /// from the SD contact plane. Absent wheels keep their SD radius.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wheel_radius: Option<WheelRadius>,
    /// Drawn width of standard cylinder wheels, centred on the wheel point.
    /// Absent wheels are as wide as their drawn radius.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wheel_width: Option<WheelWidth>,
    /// Rim on the outer face of standard cylinder wheels; never
    /// [RimStyle::None] here.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wheel_rim: Option<WheelRim>,
    pub head_style: HeadStyle,
}

impl Model {
    /// Strip optional triangles before mesh/preview creation; physics is untouched.
    pub fn select_parts(&mut self, wheels: bool, head: bool) {
        self.wheel_style = self.effective_wheel_style(wheels);
        self.head_style = self.effective_head_style(head);
        let wheels = self.wheel_style == WheelStyle::Custom;
        let head = self.head_style == HeadStyle::Custom;
        let mut indices = Vec::new();
        let mut paints = Vec::new();
        let mut parts = Vec::new();
        let mut lights = BTreeMap::new();
        let mut textured = BTreeSet::new();
        for (i, ((triangle, paint), &part)) in self
            .indices
            .as_chunks::<3>()
            .0
            .iter()
            .zip(&self.paints)
            .zip(&self.parts)
            .enumerate()
        {
            if part.enabled(wheels, head) {
                if self.textured.contains(&i) {
                    textured.insert(paints.len());
                }
                if let Some(&light) = self.lights.get(&i) {
                    lights.insert(paints.len(), light);
                }
                indices.extend_from_slice(triangle);
                paints.push(paint.clone());
                parts.push(part);
            }
        }
        self.indices = indices;
        self.paints = paints;
        self.parts = parts;
        self.lights = lights;
        self.textured = textured;
    }
    /// Flattens textured faces: plain paint takes the atlas colour averaged over
    /// each face, while palette paint keeps its live role without the atlas.
    pub fn remove_texture(&mut self) {
        let Some(texture) = self.texture.take() else {
            return;
        };
        let triangles = self.indices.as_chunks::<3>().0;
        for &face in &self.textured {
            let Paint::Linear(rgb) = &mut self.paints[face] else {
                continue;
            };
            let corners = triangles[face].map(|i| self.texcoords[i as usize]);
            let centre: [f32; 2] =
                std::array::from_fn(|c| corners.iter().map(|uv| uv[c]).sum::<f32>() / 3.);
            // The centre and the points halfway to each corner.
            let mut sum = texture.sample(centre);
            for corner in corners {
                let rgb = texture.sample(std::array::from_fn(|c| (centre[c] + corner[c]) * 0.5));
                sum = std::array::from_fn(|c| sum[c] + rgb[c]);
            }
            *rgb = std::array::from_fn(|c| (rgb[c] * sum[c] * 0.25).clamp(0., 1.));
        }
        self.texcoords.clear();
        self.textured.clear();
    }
    /// The HD radius of record wheel `wheel`, if the model sets one.
    pub fn wheel_radius(&self, wheel: usize) -> Option<f32> {
        self.wheel_radius.and_then(|r| r.get(wheel))
    }
    /// The HD width of record wheel `wheel`'s standard cylinder, if the model sets one.
    pub fn wheel_width(&self, wheel: usize) -> Option<f32> {
        self.wheel_width.and_then(|w| w.get(wheel))
    }
    pub fn effective_wheel_style(&self, enabled: bool) -> WheelStyle {
        if !enabled
            || (self.wheel_style == WheelStyle::Custom && !self.parts.contains(&Part::Wheels))
        {
            WheelStyle::Sphere
        } else {
            self.wheel_style
        }
    }
    pub fn effective_head_style(&self, enabled: bool) -> HeadStyle {
        if !enabled || (self.head_style == HeadStyle::Custom && !self.parts.contains(&Part::Head)) {
            HeadStyle::Sphere
        } else {
            self.head_style
        }
    }
    pub fn validate(&self) -> Result<()> {
        if let Some(radius) = self.wheel_radius {
            radius.validate("HD wheel radius")?;
        }
        if let Some(width) = self.wheel_width {
            width.validate("HD wheel width")?;
        }
        if let Some(rim) = self.wheel_rim {
            rim.validate()?;
            ensure!(rim.style != RimStyle::None, "Stored HD rims have a style");
        }
        if let Some(texture) = &self.texture {
            ensure!(textures_admitted(), NO_TEXTURES);
            texture.validate()?;
            ensure!(
                self.texcoords.len() == self.vertices.len(),
                "HD UV count differs"
            );
            ensure!(
                self.texcoords
                    .iter()
                    .flatten()
                    .all(|v| v.is_finite() && v.abs() <= 65536.),
                "Invalid HD UV coordinates"
            );
            ensure!(
                self.textured.iter().all(|&i| i < self.paints.len()),
                "HD texture triangle outside model"
            );
        } else {
            ensure!(
                self.texcoords.is_empty() && self.textured.is_empty(),
                "HD UVs require a texture"
            );
        }
        ensure!(
            self.lights.keys().all(|&i| i < self.paints.len()),
            "HD light triangle outside model"
        );
        ensure!(!self.vertices.is_empty(), "HD model has no vertices");
        ensure!(
            self.normals.len() == self.vertices.len(),
            "HD normal count differs"
        );
        ensure!(
            !self.indices.is_empty()
                && self.indices.len() <= MAX_TRIANGLES * 3
                && self.indices.len().is_multiple_of(3),
            "HD triangle budget/count invalid"
        );
        ensure!(
            self.paints.len() == self.indices.len() / 3,
            "HD paint count differs"
        );
        ensure!(
            self.parts.len() == self.paints.len() && self.parts.contains(&Part::Body),
            "HD parts must identify every triangle and include a body"
        );
        ensure!(
            self.indices
                .iter()
                .all(|&i| (i as usize) < self.vertices.len()),
            "HD index outside vertices"
        );
        ensure!(
            self.vertices.iter().flatten().all(|v| v.is_finite()),
            "Nonfinite HD vertex"
        );
        ensure!(
            self.normals
                .iter()
                .flatten()
                .all(|v| v.is_finite() && v.abs() <= 1.001),
            "Invalid HD normal"
        );
        ensure!(
            self.paints.iter().all(|p| match p {
                Paint::Palette(_) => true,
                Paint::Linear(rgb) => rgb.iter().all(|v| v.is_finite() && (0. ..=1.).contains(v)),
            }),
            "Invalid HD colour"
        );
        Ok(())
    }
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    pub models: Vec<Entry>,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Entry {
    pub car_index: usize,
    pub appearance_sha256: String,
    pub payload_offset: usize,
    pub payload_length: usize,
    pub payload_sha256: String,
    #[serde(default)]
    pub palette_materials: BTreeMap<usize, u8>,
    /// Overrides in normalized scene traversal/primitive/triangle order.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub triangle_lights: BTreeMap<usize, Light>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wheel_style: Option<WheelStyle>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub head_style: Option<HeadStyle>,
    /// Replaces the GLB's `rr_wheel_radius` as a whole.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wheel_radius: Option<WheelRadius>,
    /// Replaces the GLB's `rr_wheel_width` as a whole.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wheel_width: Option<WheelWidth>,
    /// Replaces the GLB's `rr_wheel_rim` as a whole; style `none` removes it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wheel_rim: Option<WheelRim>,
    // Preserve the appearance of existing packs without style properties.
    #[serde(default)]
    pub replace_wheels: bool,
    #[serde(default)]
    pub replace_head: bool,
}

/// Hash only appearance data, excluding name, handling and collision dimensions.
/// Wheel geometry and contact/shadow geometry remain part of the source binding.
pub fn appearance_hash(car: &Car) -> String {
    appearance_hash_raw(&car.definition.raw)
}
pub fn appearance_hash_raw(record: &[u8; 1344]) -> String {
    let mut bytes = record[0x1c..0x2c].to_vec();
    bytes.extend_from_slice(&record[0xbc..0x540]);
    sha256(&bytes)
}

/// Unknown trailing data retains original loader semantics. Recognized invalid
/// extensions fall back visibly; the valid legacy pack is always authoritative.
pub(super) fn attach(cars: &mut [Car], trailer: &[u8]) {
    if !trailer.starts_with(MAGIC) {
        return;
    }
    if let Err(error) = attach_inner(cars, trailer) {
        for car in cars {
            car.hd = None;
            car.hd_warning = Some(format!("HD extension ignored: {error:#}"));
        }
    }
}

fn attach_inner(cars: &mut [Car], trailer: &[u8]) -> Result<()> {
    let (manifest, payload, _) = envelope(trailer)?;
    attach_models(cars, manifest, payload)
}

/// Split an `RRHDGLB` trailer into manifest, payload and any following bytes.
pub fn envelope(trailer: &[u8]) -> Result<(Manifest, &[u8], &[u8])> {
    ensure!(
        trailer.len() >= 24 && trailer.starts_with(MAGIC),
        "Invalid HD extension size"
    );
    ensure!(
        u32::from_le_bytes(trailer[8..12].try_into()?) == 1,
        "Unsupported HD extension version"
    );
    let json_len = u32::from_le_bytes(trailer[12..16].try_into()?) as usize;
    let data_len = usize::try_from(u64::from_le_bytes(trailer[16..24].try_into()?))?;
    ensure!(json_len <= trailer.len() - 24, "Invalid HD manifest length");
    ensure!(
        data_len <= trailer.len() - 24 - json_len,
        "Invalid HD payload length"
    );
    let manifest: Manifest = serde_json::from_slice(&trailer[24..24 + json_len])?;
    let end = 24 + json_len + data_len;
    Ok((manifest, &trailer[24 + json_len..end], &trailer[end..]))
}

fn attach_models(cars: &mut [Car], manifest: Manifest, payload: &[u8]) -> Result<()> {
    ensure!(
        !manifest.models.is_empty() && manifest.models.len() <= cars.len(),
        "Invalid HD model count"
    );
    let mut seen = BTreeSet::new();
    for entry in &manifest.models {
        ensure!(
            entry.car_index < cars.len() && seen.insert(entry.car_index),
            "Duplicate/out-of-range HD car index"
        );
    }
    for entry in manifest.models {
        let car = &mut cars[entry.car_index];
        let result = (|| {
            ensure!(
                appearance_hash(car) == entry.appearance_sha256,
                "Legacy appearance changed; re-export the HD model"
            );
            let end = entry
                .payload_offset
                .checked_add(entry.payload_length)
                .context("HD payload range overflow")?;
            let bytes = payload
                .get(entry.payload_offset..end)
                .context("HD payload outside extension")?;
            ensure!(
                sha256(bytes) == entry.payload_sha256,
                "HD payload checksum differs"
            );
            decode_glb(bytes, &entry)
        })();
        match result {
            Ok(model) => car.hd = Some(model),
            Err(error) => car.hd_warning = Some(format!("HD model ignored: {error:#}")),
        }
    }
    Ok(())
}

fn number(v: &Value) -> Result<usize> {
    usize::try_from(v.as_u64().context("Expected unsigned integer")?).context("Integer overflow")
}
fn array<'a>(doc: &'a Value, name: &str) -> Result<&'a Vec<Value>> {
    doc[name]
        .as_array()
        .with_context(|| format!("Missing {name} array"))
}
fn at<'a>(doc: &'a Value, name: &str, index: usize) -> Result<&'a Value> {
    array(doc, name)?
        .get(index)
        .with_context(|| format!("{name} index outside array"))
}

struct Glb<'a> {
    doc: Value,
    bin: &'a [u8],
}
impl Glb<'_> {
    fn values(&self, index: usize, width: usize, indices: bool) -> Result<Vec<Vec<f32>>> {
        let a = at(&self.doc, "accessors", index)?;
        ensure!(
            a.get("sparse").is_none() && a.get("normalized").is_none_or(|v| v == false),
            "Sparse/normalized accessors unsupported"
        );
        ensure!(
            a["type"]
                == match width {
                    1 => "SCALAR",
                    2 => "VEC2",
                    _ => "VEC3",
                },
            "Unexpected accessor type"
        );
        let count = number(&a["count"])?;
        ensure!(count > 0, "Empty accessor");
        ensure!(
            !indices || count <= MAX_TRIANGLES * 3,
            "HD model has more than {MAX_TRIANGLES} triangles"
        );
        let component = number(&a["componentType"])?;
        let size = match (indices, component) {
            (false, 5126) => 4,
            (true, 5121) => 1,
            (true, 5123) => 2,
            (true, 5125) => 4,
            _ => bail!("Unsupported accessor component type"),
        };
        let view = at(&self.doc, "bufferViews", number(&a["bufferView"])?)?;
        ensure!(
            number(&view["buffer"])? == 0,
            "External buffers unsupported"
        );
        let offset = view.get("byteOffset").map(number).transpose()?.unwrap_or(0);
        let length = number(&view["byteLength"])?;
        let end = offset
            .checked_add(length)
            .context("Buffer range overflow")?;
        let data = self
            .bin
            .get(offset..end)
            .context("Buffer view outside GLB")?;
        let start = a.get("byteOffset").map(number).transpose()?.unwrap_or(0);
        let stride = view
            .get("byteStride")
            .map(number)
            .transpose()?
            .unwrap_or(width * size);
        ensure!(
            stride >= width * size && stride <= 252 && stride.is_multiple_of(size),
            "Invalid accessor stride"
        );
        let end = start
            .checked_add(
                (count - 1)
                    .checked_mul(stride)
                    .context("Accessor overflow")?,
            )
            .and_then(|n| n.checked_add(width * size))
            .context("Accessor overflow")?;
        ensure!(end <= data.len(), "Accessor outside buffer view");
        let mut result = Vec::with_capacity(count);
        for i in 0..count {
            let mut row = Vec::with_capacity(width);
            for j in 0..width {
                let p = start + i * stride + j * size;
                let value = match component {
                    5126 => f32::from_le_bytes(data[p..p + 4].try_into()?),
                    5121 => f32::from(data[p]),
                    5123 => f32::from(u16::from_le_bytes(data[p..p + 2].try_into()?)),
                    5125 => {
                        let n = u32::from_le_bytes(data[p..p + 4].try_into()?);
                        n as f32
                    }
                    _ => unreachable!(),
                };
                ensure!(value.is_finite(), "Nonfinite accessor");
                row.push(value);
            }
            result.push(row);
        }
        Ok(result)
    }

    fn visit(
        &self,
        index: usize,
        (parent, inherited_part): (Mat4, Part),
        entry: &Entry,
        seen: &mut BTreeSet<usize>,
        output: &mut Model,
        pending: &mut Vec<(usize, (Mat4, Part))>,
    ) -> Result<()> {
        ensure!(seen.insert(index), "Cyclic/shared nodes");
        let node = at(&self.doc, "nodes", index)?;
        let part = node["extras"]
            .get("rr_part")
            .map(|value| serde_json::from_value::<Part>(value.clone()))
            .transpose()
            .context("Invalid rr_part; expected body, wheels or head")?
            .unwrap_or(inherited_part);
        ensure!(
            node.get("skin").is_none()
                && node.get("weights").is_none()
                && node.get("extensions").is_none(),
            "Skinned/morphed nodes unsupported"
        );
        let local = if let Some(matrix) = node.get("matrix") {
            ensure!(
                ["translation", "rotation", "scale"]
                    .iter()
                    .all(|k| node.get(*k).is_none()),
                "Mixed matrix/TRS transform"
            );
            Mat4::from_cols_array(&serde_json::from_value::<[f32; 16]>(matrix.clone())?)
        } else {
            let read = |k: &str, default: Value| node.get(k).cloned().unwrap_or(default);
            let translation: [f32; 3] =
                serde_json::from_value(read("translation", serde_json::json!([0, 0, 0])))?;
            let rotation: [f32; 4] =
                serde_json::from_value(read("rotation", serde_json::json!([0, 0, 0, 1])))?;
            let scale: [f32; 3] =
                serde_json::from_value(read("scale", serde_json::json!([1, 1, 1])))?;
            let q = Quat::from_array(rotation);
            ensure!(
                q.is_finite() && (q.length_squared() - 1.).abs() < 0.001,
                "Invalid node rotation"
            );
            Mat4::from_scale_rotation_translation(Vec3::from(scale), q, Vec3::from(translation))
        };
        ensure!(
            local.is_finite()
                && local.w_axis.w == 1.
                && local.x_axis.w == 0.
                && local.y_axis.w == 0.
                && local.z_axis.w == 0.,
            "Non-affine node transform"
        );
        let matrix = parent * local;
        let linear = Mat3::from_mat4(matrix);
        let determinant = linear.determinant();
        ensure!(
            matrix.is_finite() && determinant.is_finite() && determinant.abs() > 1e-10,
            "Singular/nonfinite node transform"
        );
        let normal_matrix = linear.inverse().transpose();
        if let Some(mesh) = node.get("mesh") {
            let mesh = at(&self.doc, "meshes", number(mesh)?)?;
            ensure!(mesh.get("weights").is_none(), "Morph weights unsupported");
            let primitives = array(mesh, "primitives")?;
            for primitive in primitives {
                ensure!(
                    primitive.get("mode").is_none_or(|v| v == 4)
                        && primitive.get("targets").is_none()
                        && primitive.get("extensions").is_none(),
                    "Only static triangle primitives supported"
                );
                let attrs = primitive["attributes"]
                    .as_object()
                    .context("Missing primitive attributes")?;
                ensure!(
                    attrs
                        .keys()
                        .all(|k| matches!(k.as_str(), "POSITION" | "NORMAL" | "TEXCOORD_0")),
                    "Unsupported vertex attributes"
                );
                let positions =
                    self.values(number(&primitive["attributes"]["POSITION"])?, 3, false)?;
                let normals = primitive["attributes"]
                    .get("NORMAL")
                    .map(|n| self.values(number(n)?, 3, false))
                    .transpose()?;
                ensure!(
                    normals.as_ref().is_none_or(|n| n.len() == positions.len()),
                    "Normal count differs"
                );
                let indices = if let Some(i) = primitive.get("indices") {
                    self.values(number(i)?, 1, true)?
                        .into_iter()
                        .map(|v| v[0] as u32)
                        .collect::<Vec<_>>()
                } else {
                    (0..positions.len() as u32).collect()
                };
                ensure!(
                    indices.len().is_multiple_of(3)
                        && indices.iter().all(|&i| (i as usize) < positions.len()),
                    "Invalid triangle indices"
                );
                ensure!(
                    output.indices.len() + indices.len() <= MAX_TRIANGLES * 3,
                    "HD model has more than {MAX_TRIANGLES} triangles"
                );
                let material = primitive.get("material").map(number).transpose()?;
                let paint = self.paint(material, entry)?;
                let texture = material
                    .map(|i| self.texture(i, output))
                    .transpose()?
                    .unwrap_or(false);
                let uv = if texture {
                    if output.texcoords.is_empty() {
                        output.texcoords.resize(output.vertices.len(), [0.; 2]);
                    }
                    let uv = self.values(
                        number(
                            attrs
                                .get("TEXCOORD_0")
                                .context("Textured HD faces require TEXCOORD_0")?,
                        )?,
                        2,
                        false,
                    )?;
                    ensure!(uv.len() == positions.len(), "HD UV count differs");
                    Some(uv)
                } else {
                    None
                };
                let light: Light = primitive["extras"]
                    .get("rr_light")
                    .or_else(|| {
                        primitive.get("material").and_then(|i| {
                            self.doc["materials"][i.as_u64()? as usize]["extras"].get("rr_light")
                        })
                    })
                    .map(|v| serde_json::from_value(v.clone()))
                    .transpose()?
                    .unwrap_or_default();
                // Retain only referenced vertices. The triangle cap naturally
                // bounds rendered/stored vertices without an authoring cap.
                let mut remap = BTreeMap::new();
                for i in indices.iter().copied().collect::<BTreeSet<_>>() {
                    remap.insert(i, output.vertices.len() as u32);
                    let i = i as usize;
                    let p = &positions[i];
                    output.vertices.push(
                        matrix
                            .transform_point3(Vec3::new(p[0], p[1], p[2]))
                            .to_array(),
                    );
                    let n = normals
                        .as_ref()
                        .map(|n| normal_matrix * Vec3::new(n[i][0], n[i][1], n[i][2]))
                        .unwrap_or(Vec3::ZERO)
                        .normalize_or_zero();
                    output.normals.push(n.to_array());
                    if output.texture.is_some() {
                        output
                            .texcoords
                            .push(uv.as_ref().map_or([0.; 2], |uv| [uv[i][0], uv[i][1]]));
                    }
                }
                for triangle in indices.as_chunks::<3>().0 {
                    let mut t = triangle.map(|i| remap[&i]);
                    if determinant < 0. {
                        t.swap(1, 2);
                    }
                    output.indices.extend(t);
                    if uv.is_some() {
                        output.textured.insert(output.paints.len());
                    }
                    if light != Light::None {
                        output.lights.insert(output.paints.len(), light);
                    }
                    output.paints.push(paint.clone());
                    output.parts.push(part);
                }
            }
        }
        if let Some(children) = node.get("children") {
            for child in children
                .as_array()
                .context("Invalid children")?
                .iter()
                .rev()
            {
                pending.push((number(child)?, (matrix, part)));
            }
        }
        Ok(())
    }

    fn paint(&self, index: Option<usize>, entry: &Entry) -> Result<Paint> {
        let Some(index) = index else {
            return Ok(Paint::Linear([1.; 3]));
        };
        let mat = at(&self.doc, "materials", index)?;
        ensure!(
            mat.get("alphaMode").is_none_or(|v| v == "OPAQUE"),
            "Transparent materials unsupported"
        );
        ensure!(
            [
                "extensions",
                "normalTexture",
                "occlusionTexture",
                "emissiveTexture"
            ]
            .iter()
            .all(|k| mat.get(*k).is_none()),
            "Unsupported material feature"
        );
        let pbr = &mat["pbrMetallicRoughness"];
        ensure!(
            pbr.get("metallicRoughnessTexture").is_none(),
            "Metallic/roughness textures unsupported"
        );
        if let Some(&palette) = entry.palette_materials.get(&index) {
            return Ok(Paint::Palette(palette));
        }
        if let Some(palette) = mat["extras"].get("rr_palette_index") {
            return Ok(Paint::Palette(u8::try_from(number(palette)?)?));
        }
        let rgba: [f32; 4] = serde_json::from_value(
            pbr.get("baseColorFactor")
                .cloned()
                .unwrap_or(serde_json::json!([1, 1, 1, 1])),
        )?;
        ensure!(rgba[3] == 1., "Transparent base colour unsupported");
        Ok(Paint::Linear([rgba[0], rgba[1], rgba[2]]))
    }

    fn texture(&self, material: usize, output: &mut Model) -> Result<bool> {
        let mat = at(&self.doc, "materials", material)?;
        let Some(info) = mat["pbrMetallicRoughness"].get("baseColorTexture") else {
            return Ok(false);
        };
        ensure!(
            info.get("extensions").is_none() && info.get("texCoord").is_none_or(|v| v == 0),
            "Only HD TEXCOORD_0 without texture transforms is supported"
        );
        let texture = at(&self.doc, "textures", number(&info["index"])?)?;
        if output.texture.is_some() {
            return Ok(true);
        }
        ensure!(
            texture.get("extensions").is_none(),
            "Texture extensions unsupported"
        );
        let image = at(&self.doc, "images", number(&texture["source"])?)?;
        ensure!(
            image.get("uri").is_none()
                && image.get("extensions").is_none()
                && image["mimeType"] == "image/png",
            "HD textures require an embedded PNG buffer view"
        );
        let view = at(&self.doc, "bufferViews", number(&image["bufferView"])?)?;
        ensure!(
            view["buffer"] == 0 && view.get("byteStride").is_none(),
            "Invalid HD image buffer view"
        );
        let start = view.get("byteOffset").map(number).transpose()?.unwrap_or(0);
        let end = start
            .checked_add(number(&view["byteLength"])?)
            .context("HD image range overflow")?;
        let bytes = self
            .bin
            .get(start..end)
            .context("HD image outside GLB buffer")?;
        let mut sampler = texture::Sampler::default();
        if let Some(index) = texture.get("sampler") {
            let s = at(&self.doc, "samplers", number(index)?)?;
            ensure!(
                s.is_object() && s.get("extensions").is_none(),
                "Invalid HD texture sampler"
            );
            for (key, target) in [
                ("wrapS", &mut sampler.wrap_s),
                ("wrapT", &mut sampler.wrap_t),
                ("magFilter", &mut sampler.mag_filter),
                ("minFilter", &mut sampler.min_filter),
            ] {
                if let Some(value) = s.get(key) {
                    *target = u32::try_from(number(value)?)?;
                }
            }
        } else {
            ensure!(
                self.doc
                    .get("samplers")
                    .is_none_or(|v| v.as_array().is_some_and(Vec::is_empty)),
                "Unused HD sampler unsupported"
            );
        }
        sampler.validate()?;
        output.texture = Some(texture::Texture::decode_png(bytes, sampler)?);
        Ok(true)
    }
}

/// GLBs this generator writes hold car-record coordinates: the car editor's own
/// bodies, saved in packs and read back as written.
pub const RECORD_SPACE_GENERATOR: &str = "ReverseRally car editor";
/// glTF faces +Z with +X on the model's left; GeneRally car records put +X on
/// the car's right. Every other GLB is mirrored into record space on import.
pub const GLTF_TO_RECORD: Mat4 = Mat4::from_cols(
    glam::Vec4::new(-1., 0., 0., 0.),
    glam::Vec4::Y,
    glam::Vec4::Z,
    glam::Vec4::W,
);

pub fn decode_glb(bytes: &[u8], entry: &Entry) -> Result<Model> {
    decode_glb_with_styles(bytes, entry).map(|(model, _)| model)
}

/// The GLB's own choices, before manifest overrides.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SourceStyles {
    pub wheels: WheelStyle,
    pub head: HeadStyle,
    pub wheel_radius: Option<WheelRadius>,
    pub wheel_width: Option<WheelWidth>,
    /// May be [RimStyle::None], which the model stores as no rim.
    pub wheel_rim: Option<WheelRim>,
}

pub fn decode_glb_with_styles(bytes: &[u8], entry: &Entry) -> Result<(Model, SourceStyles)> {
    ensure!(
        bytes.len() >= 28 && bytes.len() <= MAX_PACK_BYTES && &bytes[..4] == b"glTF",
        "Invalid GLB header"
    );
    let u32_at = |p: usize| u32::from_le_bytes(bytes[p..p + 4].try_into().unwrap()) as usize;
    ensure!(
        u32_at(4) == 2 && u32_at(8) == bytes.len(),
        "GLB version/length differs"
    );
    let json_len = u32_at(12);
    ensure!(
        json_len.is_multiple_of(4) && json_len <= bytes.len() - 28 && &bytes[16..20] == b"JSON",
        "Invalid GLB JSON chunk"
    );
    let bin_header = 20 + json_len;
    ensure!(
        &bytes[bin_header + 4..bin_header + 8] == b"BIN\0"
            && u32_at(bin_header) == bytes.len() - bin_header - 8,
        "Invalid GLB BIN chunk"
    );
    let doc: Value = serde_json::from_slice(&bytes[20..20 + json_len])?;
    ensure!(doc["asset"]["version"] == "2.0", "Unsupported glTF version");
    for key in [
        "extensionsRequired",
        "extensionsUsed",
        "animations",
        "skins",
    ] {
        ensure!(
            doc.get(key)
                .is_none_or(|v| v.as_array().is_some_and(Vec::is_empty)),
            "Unsupported glTF {key}"
        );
    }
    for key in ["nodes", "meshes", "accessors", "bufferViews", "scenes"] {
        array(&doc, key)?;
    }
    for key in ["images", "textures", "samplers"] {
        if let Some(value) = doc.get(key) {
            ensure!(
                value.as_array().is_some_and(|a| a.len() <= 1),
                "HD cars support one texture atlas and sampler"
            );
            ensure!(
                textures_admitted() || value.as_array().is_some_and(Vec::is_empty),
                NO_TEXTURES
            );
        }
    }
    if let Some(materials) = doc.get("materials") {
        ensure!(materials.is_array(), "Invalid materials array");
    }
    let buffers = array(&doc, "buffers")?;
    ensure!(
        buffers.len() == 1 && buffers[0].get("uri").is_none(),
        "Only embedded GLB buffers supported"
    );
    let bin = &bytes[bin_header + 8..];
    let length = number(&buffers[0]["byteLength"])?;
    ensure!(
        length <= bin.len() && bin.len() - length <= 3,
        "Invalid GLB buffer length"
    );
    let glb = Glb {
        doc,
        bin: &bin[..length],
    };
    for &material in entry.palette_materials.keys() {
        at(&glb.doc, "materials", material)?;
    }
    let scene = glb.doc.get("scene").map(number).transpose()?.unwrap_or(0);
    let roots = array(at(&glb.doc, "scenes", scene)?, "nodes")?;
    let mut output = Model {
        vertices: vec![],
        normals: vec![],
        indices: vec![],
        paints: vec![],
        parts: vec![],
        texture: None,
        texcoords: vec![],
        textured: BTreeSet::new(),
        lights: BTreeMap::new(),
        wheel_style: WheelStyle::Sphere,
        wheel_radius: None,
        wheel_width: None,
        wheel_rim: None,
        head_style: HeadStyle::Sphere,
    };
    let mut seen = BTreeSet::new();
    let root = if glb.doc["asset"]["generator"] == RECORD_SPACE_GENERATOR {
        Mat4::IDENTITY
    } else {
        GLTF_TO_RECORD
    };
    let mut pending = roots
        .iter()
        .rev()
        .map(|node| Ok((number(node)?, (root, Part::Body))))
        .collect::<Result<Vec<_>>>()?;
    while let Some((node, transform)) = pending.pop() {
        glb.visit(node, transform, entry, &mut seen, &mut output, &mut pending)?;
    }
    ensure!(
        output.texture.is_some()
            || ["images", "textures", "samplers"].iter().all(|key| glb
                .doc
                .get(*key)
                .is_none_or(|v| v.as_array().is_some_and(Vec::is_empty))),
        "Unused HD texture resources unsupported"
    );
    let styles::Preferences {
        wheels,
        head,
        wheel_radius: radius,
        wheel_width: width,
        wheel_rim: rim,
    } = styles::preferences(&glb.doc, roots, &seen)?;
    if let Some(radius) = radius {
        radius
            .validate("HD wheel radius")
            .context("Invalid rr_wheel_radius")?;
    }
    if let Some(width) = width {
        width
            .validate("HD wheel width")
            .context("Invalid rr_wheel_width")?;
    }
    if let Some(rim) = rim {
        rim.validate().context("Invalid rr_wheel_rim")?;
    }
    if let Some(rim) = entry.wheel_rim {
        rim.validate().context("Invalid manifest wheel_rim")?;
    }
    output.wheel_radius = entry.wheel_radius.or(radius);
    output.wheel_width = entry.wheel_width.or(width);
    output.wheel_rim = entry.wheel_rim.or(rim).and_then(WheelRim::shown);
    let source_wheels = wheels.unwrap_or(if entry.replace_wheels {
        WheelStyle::Custom
    } else {
        WheelStyle::Sphere
    });
    let source_head = head.unwrap_or(if entry.replace_head {
        HeadStyle::Custom
    } else {
        HeadStyle::Sphere
    });
    output.wheel_style = entry.wheel_style.unwrap_or(source_wheels);
    output.head_style = entry.head_style.unwrap_or(source_head);
    for (&triangle, &light) in &entry.triangle_lights {
        ensure!(
            triangle < output.paints.len(),
            "HD light triangle outside model"
        );
        if light == Light::None {
            output.lights.remove(&triangle);
        } else {
            output.lights.insert(triangle, light);
        }
    }
    output.validate()?;
    Ok((
        output,
        SourceStyles {
            wheels: source_wheels,
            head: source_head,
            wheel_radius: radius,
            wheel_width: width,
            wheel_rim: rim,
        },
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assets::car::decode_pack;
    pub(super) const GLB: &[u8] = include_bytes!("../../../../fixtures/hd-car-synthetic.glb");

    /// Triangles each part keeps in a model built from several copies of
    /// the fixture mesh, so body, wheels and head fit one model together.
    pub(super) const PART: usize = 40;

    /// Shorten the fixture mesh to [`PART`] triangles.
    pub(super) fn shorten(doc: &mut Value) {
        for accessor in 0..2 {
            doc["accessors"][accessor]["count"] = (PART * 3).into();
        }
    }

    pub(super) fn fixture() -> (Vec<u8>, Entry) {
        let pack = include_bytes!("../../../../assets/cars/RR/Aeon Cars.car").to_vec();
        let car = decode_pack(&pack).unwrap().remove(0);
        let entry = Entry {
            car_index: 0,
            appearance_sha256: appearance_hash(&car),
            payload_offset: 0,
            payload_length: GLB.len(),
            payload_sha256: sha256(GLB),
            palette_materials: BTreeMap::new(),
            triangle_lights: Default::default(),
            wheel_style: None,
            head_style: None,
            wheel_radius: None,
            wheel_width: None,
            wheel_rim: None,
            replace_wheels: false,
            replace_head: false,
        };
        (pack, entry)
    }

    fn glb_container(doc: &Value, bin: &[u8]) -> Vec<u8> {
        let mut json = serde_json::to_vec(doc).unwrap();
        while !json.len().is_multiple_of(4) {
            json.push(b' ');
        }
        let mut padded_bin = bin.to_vec();
        while !padded_bin.len().is_multiple_of(4) {
            padded_bin.push(0);
        }
        let total = 12 + 8 + json.len() + 8 + padded_bin.len();
        let mut out = Vec::with_capacity(total);
        out.extend_from_slice(b"glTF");
        out.extend_from_slice(&2u32.to_le_bytes());
        out.extend_from_slice(&(total as u32).to_le_bytes());
        out.extend_from_slice(&(json.len() as u32).to_le_bytes());
        out.extend_from_slice(&0x4E4F534Au32.to_le_bytes());
        out.extend_from_slice(&json);
        out.extend_from_slice(&(padded_bin.len() as u32).to_le_bytes());
        out.extend_from_slice(&0x004E4942u32.to_le_bytes());
        out.extend_from_slice(&padded_bin);
        out
    }

    #[test]
    fn light_tags_overrides_and_optional_part_filtering_keep_face_identity() {
        let (_, mut entry) = fixture();
        let json_len = u32::from_le_bytes(GLB[12..16].try_into().unwrap()) as usize;
        let mut doc: Value = serde_json::from_slice(&GLB[20..20 + json_len]).unwrap();
        let bin = &GLB[28 + json_len..];
        shorten(&mut doc);
        doc["materials"][0]["extras"]["rr_light"] = serde_json::json!("brake_light");
        let source = doc["nodes"][0].clone();
        doc["nodes"] = serde_json::json!([
            {"extras":{"rr_part":"wheels"}, "children":[1]}, source, source
        ]);
        doc["scenes"][0]["nodes"] = serde_json::json!([0, 2]);
        entry.triangle_lights = [(PART, Light::Headlight), (PART + 1, Light::None)].into();
        let mut model = decode_glb(&glb_container(&doc, bin), &entry).unwrap();
        assert_eq!(model.lights[&PART], Light::Headlight);
        assert!(!model.lights.contains_key(&(PART + 1)));
        assert_eq!(model.lights[&(PART + 2)], Light::BrakeLight);
        model.select_parts(false, false);
        assert_eq!(model.paints.len(), PART);
        assert_eq!(model.lights[&0], Light::Headlight);
        assert!(!model.lights.contains_key(&1));
        assert_eq!(model.lights[&2], Light::BrakeLight);
        model.validate().unwrap();
        entry.triangle_lights.clear();
        doc["meshes"][0]["primitives"][0]["extras"]["rr_light"] = serde_json::json!("headlight");
        assert!(
            decode_glb(&glb_container(&doc, bin), &entry)
                .unwrap()
                .lights
                .values()
                .all(|&l| l == Light::Headlight)
        );
        doc["meshes"][0]["primitives"][0]["extras"]["rr_light"] = serde_json::json!("tail");
        assert!(decode_glb(&glb_container(&doc, bin), &entry).is_err());
        entry.triangle_lights.insert(100, Light::BrakeLight);
        assert!(decode_glb(GLB, &entry).is_err());
        let old = decode_glb(GLB, &fixture().1).unwrap();
        assert!(serde_json::to_value(&old).unwrap().get("lights").is_none());
    }

    #[test]
    fn hd_car_parts_inherit_tags_and_select_independently() {
        let (_, mut entry) = fixture();
        let json_len = u32::from_le_bytes(GLB[12..16].try_into().unwrap()) as usize;
        let mut doc: Value = serde_json::from_slice(&GLB[20..20 + json_len]).unwrap();
        shorten(&mut doc);
        let body = doc["nodes"][0].clone();
        let mut head = body.clone();
        head["extras"] = serde_json::json!({"rr_part":"head"});
        doc["nodes"] = serde_json::json!([
            body,
            {"extras":{"rr_part":"wheels"}, "children":[2,3]},
            body,
            head
        ]);
        doc["scenes"][0]["nodes"] = serde_json::json!([0, 1]);
        let encode = |doc: &Value| {
            let mut json = serde_json::to_vec(doc).unwrap();
            while !json.len().is_multiple_of(4) {
                json.push(b' ');
            }
            let bin = &GLB[28 + json_len..];
            let mut glb = b"glTF".to_vec();
            glb.extend(2u32.to_le_bytes());
            glb.extend(((28 + json.len() + bin.len()) as u32).to_le_bytes());
            glb.extend((json.len() as u32).to_le_bytes());
            glb.extend(b"JSON");
            glb.extend(json);
            glb.extend((bin.len() as u32).to_le_bytes());
            glb.extend(b"BIN\0");
            glb.extend(bin);
            glb
        };
        entry.replace_wheels = true;
        entry.replace_head = true;
        let fallback = decode_glb(GLB, &entry).unwrap();
        assert_eq!(fallback.effective_wheel_style(true), WheelStyle::Sphere);
        assert_eq!(fallback.effective_head_style(true), HeadStyle::Sphere);
        let model = decode_glb(&encode(&doc), &entry).unwrap();
        assert_eq!(model.parts.len(), PART * 3);
        for wheels in [false, true] {
            for head in [false, true] {
                let mut selected = model.clone();
                selected.select_parts(wheels, head);
                selected.validate().unwrap();
                assert_eq!(
                    selected.paints.len(),
                    PART * (1 + usize::from(wheels) + usize::from(head))
                );
                assert_eq!(selected.parts.contains(&Part::Wheels), wheels);
                assert_eq!(selected.parts.contains(&Part::Head), head);
                assert_eq!(&selected.indices[..PART * 3], &model.indices[..PART * 3]);
                assert_eq!(&selected.paints[..PART], &model.paints[..PART]);
            }
        }
        entry.replace_wheels = false;
        assert_eq!(
            decode_glb(&encode(&doc), &entry).unwrap().wheel_style,
            WheelStyle::Sphere
        );
        entry.replace_wheels = true;
        entry.replace_head = false;
        assert_eq!(
            decode_glb(&encode(&doc), &entry).unwrap().head_style,
            HeadStyle::Sphere
        );
        entry.replace_head = true;
        doc["nodes"][1]["extras"]["rr_part"] = serde_json::json!("tyres");
        assert!(decode_glb(&encode(&doc), &entry).is_err());
        let mut broken = model.clone();
        broken.parts.pop();
        assert!(broken.validate().is_err());
        let mut serialized = serde_json::to_value(model).unwrap();
        serialized.as_object_mut().unwrap().remove("parts");
        assert!(serde_json::from_value::<Model>(serialized).is_err());
    }

    #[test]
    fn hd_car_pack_retains_definitions_and_partial_coverage() {
        let (pack, entry) = fixture();
        let output = append(
            &pack,
            &Manifest {
                models: vec![entry],
            },
            GLB,
        )
        .unwrap();
        assert_eq!(&output[..pack.len()], pack);
        let old = decode_pack(&pack).unwrap();
        let cars = decode_pack(&output).unwrap();
        for (a, b) in old.iter().zip(&cars) {
            assert_eq!(a.definition, b.definition);
            assert_eq!(a.name, b.name);
        }
        assert!(cars[0].hd.is_some());
        assert!(
            cars[1..]
                .iter()
                .all(|c| c.hd.is_none() && c.hd_warning.is_none())
        );
        let model = cars[0].hd.as_ref().unwrap();
        assert_eq!(model.vertices.len(), 300);
        assert!(model.indices.iter().any(|&i| i > 255));
        // The fixture's negative X scale cancels the glTF-to-record mirror.
        assert_eq!(model.vertices[0], [-1., 2., 3.]);
        assert_eq!(model.vertices[1], [-0.5, 2., 3.]);
        assert_eq!(&model.indices[..3], &[0, 1, 2]);
        assert_eq!(model.normals[0], [0., -1., 0.]);
        assert!(matches!(model.paints[0], Paint::Linear([0.25, 0.5, 0.75])));
    }

    #[test]
    fn hd_car_binding_ignores_handling_edits_but_detects_model_changes() {
        let (pack, mut entry) = fixture();
        entry.palette_materials.insert(0, 4);
        let mut output = append(
            &pack,
            &Manifest {
                models: vec![entry],
            },
            GLB,
        )
        .unwrap();
        output[8 + 0xa4..8 + 0xa8].copy_from_slice(&123f32.to_le_bytes());
        assert!(matches!(
            decode_pack(&output).unwrap()[0].hd.as_ref().unwrap().paints[0],
            Paint::Palette(4)
        ));
        output[8 + 0x504] ^= 1;
        let cars = decode_pack(&output).unwrap();
        assert!(cars[0].hd.is_none());
        assert!(
            cars[0]
                .hd_warning
                .as_ref()
                .unwrap()
                .contains("appearance changed")
        );
        assert!(cars[1].hd_warning.is_none());
    }

    #[test]
    fn hd_car_truncation_corruption_and_unknown_trailers_fall_back_without_panics() {
        let (pack, entry) = fixture();
        let output = append(
            &pack,
            &Manifest {
                models: vec![entry],
            },
            GLB,
        )
        .unwrap();
        for end in pack.len()..output.len() {
            let cars = decode_pack(&output[..end]).unwrap();
            assert!(cars.iter().all(|c| c.hd.is_none()));
        }
        for offset in [
            pack.len() + 8,
            pack.len() + 12,
            pack.len() + 16,
            output.len() - 1,
        ] {
            let mut broken = output.clone();
            broken[offset] ^= 255;
            let cars = decode_pack(&broken).unwrap();
            assert!(cars[0].hd.is_none() && cars[0].hd_warning.is_some());
        }
        let mut unknown = pack.clone();
        unknown.extend_from_slice(b"unrelated original trailer");
        assert!(
            decode_pack(&unknown)
                .unwrap()
                .iter()
                .all(|c| c.hd.is_none() && c.hd_warning.is_none())
        );
    }

    #[test]
    fn hd_glb_rejects_truncation_bad_counts_cycles_and_external_resources() {
        let (_, entry) = fixture();
        for end in 0..GLB.len() {
            assert!(decode_glb(&GLB[..end], &entry).is_err());
        }
        let json_len = u32::from_le_bytes(GLB[12..16].try_into().unwrap()) as usize;
        let doc: Value = serde_json::from_slice(&GLB[20..20 + json_len]).unwrap();
        let bin = &GLB[28 + json_len..];
        for variant in 0..9 {
            let mut d = doc.clone();
            match variant {
                0 => d["accessors"][0]["count"] = serde_json::json!(u32::MAX),
                1 => d["nodes"][0]["children"] = serde_json::json!([0]),
                2 => d["buffers"][0]["uri"] = serde_json::json!("file:///not-allowed"),
                3 => d["bufferViews"][0]["byteOffset"] = serde_json::json!(u64::MAX),
                4 => d["nodes"][0]["scale"] = serde_json::json!([0, 1, 1]),
                5 => d["textures"] = serde_json::json!([{}]),
                6 => d["meshes"][0]["primitives"][0]["targets"] = serde_json::json!([]),
                7 => d["nodes"][0]["extensions"] = serde_json::json!({"unknown": {}}),
                _ => {
                    d["materials"][0]["pbrMetallicRoughness"]["baseColorFactor"] =
                        serde_json::json!([2, 0, 0, 1])
                }
            }
            let mut j = serde_json::to_vec(&d).unwrap();
            while !j.len().is_multiple_of(4) {
                j.push(b' ');
            }
            let mut glb = b"glTF".to_vec();
            glb.extend(2u32.to_le_bytes());
            glb.extend(((28 + j.len() + bin.len()) as u32).to_le_bytes());
            glb.extend((j.len() as u32).to_le_bytes());
            glb.extend(b"JSON");
            glb.extend(j);
            glb.extend((bin.len() as u32).to_le_bytes());
            glb.extend(b"BIN\0");
            glb.extend(bin);
            assert!(decode_glb(&glb, &entry).is_err(), "variant {variant}");
        }
    }
}
