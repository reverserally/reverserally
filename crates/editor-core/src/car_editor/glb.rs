//! GLB output for editor-authored HD bodies and SD reference exports.
//! Imports are validated by [`car_hd::decode_glb`], the same reader the game uses.
use super::{Authored, FaceColor, Mesh, Triangle, record};
use crate::assets::car_hd::{
    self, HeadStyle, Light, Model, Paint, Part, RimStyle, WheelRadius, WheelRim, WheelStyle,
    WheelWidth,
};
use crate::physics::records::Definition;
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;

/// Only GLBs with this generator and consistent metadata reopen as editable.
pub const GENERATOR: &str = car_hd::RECORD_SPACE_GENERATOR;
const REFERENCE_GENERATOR: &str = "ReverseRally car editor SD reference";
const EXPORT_GENERATOR: &str = "ReverseRally car editor HD export";
const HEAD_RADIUS: f32 = 0.30;

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Metadata {
    vertices: Vec<[f32; 3]>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    ordered_faces: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    smooth: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    normals: Vec<[f32; 3]>,
    /// Corner indices in GR record winding, then a palette slot or linear RGB bits.
    triangles: Vec<(u32, u32, u32, FaceColor)>,
    wheel_style: WheelStyle,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    lights: BTreeMap<usize, Light>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    wheel_radius: Option<WheelRadius>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    wheel_width: Option<WheelWidth>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    wheel_rim: Option<WheelRim>,
}

pub fn validate_authored(a: &Authored) -> Result<()> {
    let mesh = &a.mesh;
    ensure!(
        !mesh.triangles.is_empty() && mesh.triangles.len() <= car_hd::MAX_TRIANGLES,
        "HD body must contain 1–{} triangles",
        car_hd::MAX_TRIANGLES
    );
    ensure!(
        matches!(a.wheel_style, WheelStyle::Sphere | WheelStyle::Cylinder),
        "Editor-made HD bodies use sphere or cylinder wheels"
    );
    if let Some(radius) = a.wheel_radius {
        radius.validate("HD wheel radius")?;
    }
    if let Some(width) = a.wheel_width {
        width.validate("HD wheel width")?;
    }
    if let Some(rim) = a.wheel_rim {
        rim.validate()?;
        ensure!(rim.style != RimStyle::None, "An HD rim needs a style");
    }
    ensure!(
        mesh.vertices.iter().flatten().all(|v| v.is_finite()),
        "HD vertex must be finite"
    );
    ensure!(
        a.normals.is_empty()
            || a.normals.len() == mesh.vertices.len()
                && a.normals.iter().flatten().all(|v| v.is_finite()),
        "HD normals must be finite, one per vertex"
    );
    for i in 0..mesh.triangles.len() {
        if let FaceColor::Linear(bits) = mesh.triangles[i].color {
            ensure!(
                bits.into_iter()
                    .map(f32::from_bits)
                    .all(|v| (0. ..=1.).contains(&v)),
                "Invalid HD face colour"
            );
        }
        ensure!(
            mesh.triangles[i]
                .v
                .iter()
                .all(|&v| (v as usize) < mesh.vertices.len()),
            "HD triangle {} refers to a missing vertex",
            i + 1
        );
        ensure!(
            !mesh.degenerate(i),
            "HD triangle {} is degenerate; give its corners distinct positions",
            i + 1
        );
    }
    Ok(())
}

/// Positions and matching normals, three per face.
type Faces = (Vec<[f32; 3]>, Vec<[f32; 3]>);

/// Split at material boundaries. Older editor GLBs group all like faces.
/// Smooth bodies take each corner's vertex normal, as SD records do; other
/// sorted bodies are flat and ordered ones carry no normals.
fn faces(body: &Authored) -> Vec<((FaceColor, Light), Faces)> {
    let mesh = &body.mesh;
    let smooth = if !body.smooth {
        vec![]
    } else if body.normals.is_empty() {
        record::vertex_normals(mesh)
    } else {
        // Kept SD normals may be any length; the original reads it as
        // brightness, HD shading only their direction.
        body.normals
            .iter()
            .map(|&n| glam::Vec3::from(n).normalize_or_zero().to_array())
            .collect()
    };
    let mut triangles: Vec<_> = mesh.triangles.iter().collect();
    if !body.ordered_faces {
        triangles.sort_by_key(|t| (t.color, t.light));
    }
    let mut groups = Vec::new();
    for t in triangles {
        // GR body records use the opposite winding to glTF.
        let corners = [t.v[0], t.v[2], t.v[1]];
        let points = corners.map(|i| mesh.vertices[i as usize]);
        let key = (t.color, t.light);
        if groups.last().is_none_or(|(last, _)| *last != key) {
            groups.push((key, Faces::default()));
        }
        let (_, group) = groups.last_mut().unwrap();
        group.0.extend(points);
        if body.smooth || !body.ordered_faces {
            let [a, b, c] = points.map(|p| p.map(f64::from));
            let n = record::cross(record::sub(b, a), record::sub(c, a));
            let len = record::length(n);
            // validate_authored rejects degenerate faces.
            let flat = n.map(|v| (v / len) as f32);
            group.1.extend(smooth_corners(&smooth, corners, flat));
        }
    }
    groups
}

/// A face's corner normals: its vertices' smooth normals, or its own `flat`
/// normal without them. A face whose corners together turn away from it
/// stays flat, so the game still lights its side.
fn smooth_corners(smooth: &[[f32; 3]], corners: [u32; 3], flat: [f32; 3]) -> [[f32; 3]; 3] {
    let Some(normals) = corners
        .iter()
        .map(|&v| smooth.get(v as usize).copied())
        .collect::<Option<Vec<_>>>()
    else {
        return [flat; 3];
    };
    let sum = normals.iter().fold([0.; 3], |s, n| {
        std::array::from_fn(|k| s[k] + f64::from(n[k]))
    });
    if record::dot(sum, flat.map(f64::from)) > 0. {
        [normals[0], normals[1], normals[2]]
    } else {
        [flat; 3]
    }
}

/// The presentation model the game would decode from [`encode_body`].
pub fn authored_model(a: &Authored) -> Result<Model> {
    validate_authored(a)?;
    let mut model = Model {
        texture: None,
        texcoords: vec![],
        textured: Default::default(),
        vertices: vec![],
        normals: vec![],
        indices: vec![],
        paints: vec![],
        parts: vec![],
        lights: BTreeMap::new(),
        wheel_style: a.wheel_style,
        head_style: HeadStyle::Sphere,
        wheel_radius: a.wheel_radius,
        wheel_width: a.wheel_width,
        wheel_rim: a.wheel_rim,
    };
    for ((color, light), (positions, normals)) in faces(a) {
        for _ in 0..positions.len() / 3 {
            if light != Light::None {
                model.lights.insert(model.paints.len(), light);
            }
            model.paints.push(match color {
                FaceColor::Palette(c) => Paint::Palette(c),
                FaceColor::Linear(bits) => Paint::Linear(bits.map(f32::from_bits)),
            });
            model.parts.push(Part::Body);
        }
        let base = model.vertices.len() as u32;
        model.indices.extend(base..base + positions.len() as u32);
        model.vertices.extend(positions);
        // As the game reads them: through the record-space root's normal
        // matrix, normalised again in f32.
        let matrix = glam::Mat3::IDENTITY.inverse().transpose();
        model.normals.extend(normals.into_iter().map(|n| {
            (matrix * glam::Vec3::from(n))
                .normalize_or_zero()
                .to_array()
        }));
        model.normals.resize(model.vertices.len(), [0.; 3]);
    }
    model.validate()?;
    Ok(model)
}

fn linear(rgb: [u8; 3]) -> [f64; 3] {
    rgb.map(|v| {
        let x = f64::from(v) / 255.;
        if x <= 0.04045 {
            x / 12.92
        } else {
            ((x + 0.055) / 1.055).powf(2.4)
        }
    })
}

struct Builder {
    doc: Value,
    bin: Vec<u8>,
}
impl Builder {
    fn new(asset: Value, root: Value) -> Self {
        Self {
            doc: json!({"asset":asset,"scene":0,"scenes":[{"nodes":[0]}],"nodes":[root],
                "meshes":[],"materials":[],"buffers":[{"byteLength":0}],"bufferViews":[],"accessors":[]}),
            bin: vec![],
        }
    }
    fn array(&mut self, key: &str) -> &mut Vec<Value> {
        self.doc[key].as_array_mut().expect("builder array")
    }
    fn attribute(&mut self, data: &[[f32; 3]]) -> usize {
        let offset = self.bin.len();
        for v in data.iter().flatten() {
            self.bin.extend_from_slice(&v.to_le_bytes());
        }
        let min: Vec<f64> = (0..3)
            .map(|k| {
                data.iter()
                    .map(|p| f64::from(p[k]))
                    .fold(f64::INFINITY, f64::min)
            })
            .collect();
        let max: Vec<f64> = (0..3)
            .map(|k| {
                data.iter()
                    .map(|p| f64::from(p[k]))
                    .fold(f64::NEG_INFINITY, f64::max)
            })
            .collect();
        let view = self.array("bufferViews").len();
        let length = self.bin.len() - offset;
        self.array("bufferViews")
            .push(json!({"buffer":0,"byteOffset":offset,"byteLength":length}));
        let index = self.array("accessors").len();
        self.array("accessors")
            .push(json!({"bufferView":view,"componentType":5126,
            "type":"VEC3","count":data.len(),"min":min,"max":max}));
        index
    }
    fn primitive(
        &mut self,
        positions: &[[f32; 3]],
        normals: &[[f32; 3]],
        material: usize,
    ) -> Value {
        let position = self.attribute(positions);
        let mut attributes = json!({"POSITION":position});
        if !normals.is_empty() {
            attributes["NORMAL"] = json!(self.attribute(normals));
        }
        json!({"attributes":attributes,"material":material,"mode":4})
    }
    fn finish(mut self) -> Vec<u8> {
        self.doc["buffers"][0]["byteLength"] = json!(self.bin.len());
        container(&self.doc, &self.bin)
    }
}

/// Assemble a GLB 2.0 container with space-padded JSON and zero-padded BIN.
pub fn container(doc: &Value, bin: &[u8]) -> Vec<u8> {
    let mut json = serde_json::to_vec(doc).expect("GLB JSON");
    while !json.len().is_multiple_of(4) {
        json.push(b' ');
    }
    let mut bin = bin.to_vec();
    while !bin.len().is_multiple_of(4) {
        bin.push(0);
    }
    let total = 28 + json.len() + bin.len();
    let mut out = Vec::with_capacity(total);
    for v in [
        0x4654_6c67u32,
        2,
        total as u32,
        json.len() as u32,
        0x4e4f_534a,
    ] {
        out.extend_from_slice(&v.to_le_bytes());
    }
    out.extend_from_slice(&json);
    out.extend_from_slice(&(bin.len() as u32).to_le_bytes());
    out.extend_from_slice(&0x004e_4942u32.to_le_bytes());
    out.extend_from_slice(&bin);
    out
}

/// GLB for an editor-authored body. Palette indices are authoritative; the
/// material RGB only helps other tools display it.
pub fn encode_body(a: &Authored, palette: &[[u8; 3]]) -> Result<Vec<u8>> {
    validate_authored(a)?;
    let metadata = Metadata {
        vertices: a.mesh.vertices.clone(),
        ordered_faces: a.ordered_faces,
        smooth: a.smooth,
        normals: a.normals.clone(),
        triangles: a
            .mesh
            .triangles
            .iter()
            .map(|t| (t.v[0], t.v[1], t.v[2], t.color))
            .collect(),
        wheel_style: a.wheel_style,
        lights: a
            .mesh
            .triangles
            .iter()
            .enumerate()
            .filter_map(|(i, t)| (t.light != Light::None).then_some((i, t.light)))
            .collect(),
        wheel_radius: a.wheel_radius,
        wheel_width: a.wheel_width,
        wheel_rim: a.wheel_rim,
    };
    let style = serde_json::to_value(a.wheel_style)?;
    let mut root = json!({"name":"Body","mesh":0,"extras":{"rr_part":"body","rr_wheel_style":style,"rr_head_style":"sphere"}});
    // Shortest f32 decimals, as other tools show the record's radii.
    if let Some(radius) = a.wheel_radius {
        root["extras"]["rr_wheel_radius"] = serde_json::from_str(&serde_json::to_string(&radius)?)?;
    }
    if let Some(width) = a.wheel_width {
        root["extras"]["rr_wheel_width"] = serde_json::from_str(&serde_json::to_string(&width)?)?;
    }
    if let Some(rim) = a.wheel_rim {
        root["extras"]["rr_wheel_rim"] = serde_json::from_str(&serde_json::to_string(&rim)?)?;
    }
    let mut b = Builder::new(
        json!({"version":"2.0","generator":GENERATOR,"extras":{"rr_car_editor":metadata}}),
        root,
    );
    let mut primitives = vec![];
    for ((color, light), (positions, normals)) in faces(a) {
        let material = b.array("materials").len();
        let (name, rgb) = match color {
            FaceColor::Palette(c) => (
                format!("GR palette {c}"),
                linear(palette.get(usize::from(c)).copied().unwrap_or([136; 3])),
            ),
            FaceColor::Linear(bits) => (
                "Body paint".to_owned(),
                bits.map(|v| f64::from(f32::from_bits(v))),
            ),
        };
        let mut paint = json!({"name":name,
            "pbrMetallicRoughness":{"baseColorFactor":[rgb[0],rgb[1],rgb[2],1.0],"metallicFactor":0.0,"roughnessFactor":1.0}});
        if let FaceColor::Palette(c) = color {
            paint["extras"] = json!({"rr_palette_index":c});
        }
        b.array("materials").push(paint);
        let mut primitive = b.primitive(&positions, &normals, material);
        if light != Light::None {
            primitive["extras"] = json!({"rr_light":light});
        }
        primitives.push(primitive);
    }
    b.array("meshes")
        .push(json!({"name":"Body","primitives":primitives}));
    Ok(b.finish())
}

fn parse(bytes: &[u8]) -> Option<(Value, &[u8])> {
    let u32_at =
        |p: usize| Some(u32::from_le_bytes(bytes.get(p..p + 4)?.try_into().ok()?) as usize);
    if bytes.get(..4)? != b"glTF" || u32_at(4)? != 2 || u32_at(8)? != bytes.len() {
        return None;
    }
    let json_len = u32_at(12)?;
    let doc = serde_json::from_slice(bytes.get(20..20 + json_len)?).ok()?;
    Some((doc, bytes.get(28 + json_len..)?))
}

/// Recover an editable body from a GLB written by [`encode_body`]. Any other
/// GLB, or one whose geometry no longer matches its metadata, stays imported.
pub fn editable(bytes: &[u8]) -> Option<Authored> {
    let (doc, bin) = parse(bytes)?;
    if doc["asset"]["generator"] != GENERATOR {
        return None;
    }
    if doc
        .get("textures")
        .is_some_and(|v| v.as_array().is_none_or(|a| !a.is_empty()))
    {
        return None;
    }
    let metadata: Metadata =
        serde_json::from_value(doc["asset"]["extras"]["rr_car_editor"].clone()).ok()?;
    let authored = Authored {
        ordered_faces: metadata.ordered_faces,
        smooth: metadata.smooth,
        normals: metadata.normals,
        mesh: Mesh {
            vertices: metadata.vertices,
            triangles: metadata
                .triangles
                .iter()
                .enumerate()
                .map(|(i, t)| Triangle {
                    v: [t.0, t.1, t.2],
                    color: t.3,
                    light: metadata.lights.get(&i).copied().unwrap_or_default(),
                })
                .collect(),
        },
        wheel_style: metadata.wheel_style,
        wheel_radius: metadata.wheel_radius,
        wheel_width: metadata.wheel_width,
        wheel_rim: metadata.wheel_rim,
    };
    if metadata
        .lights
        .keys()
        .any(|&t| t >= authored.mesh.triangles.len())
    {
        return None;
    }
    let generated = encode_body(&authored, &[]).ok()?;
    let (expected, expected_bin) = parse(&generated)?;
    // Palette material RGB is only an export preview. For a fixed colour the
    // baseColorFactor itself is the paint, so it must agree with the metadata.
    let materials = doc["materials"].as_array()?;
    let expected_materials = expected["materials"].as_array()?;
    let paints_match = materials.len() == expected_materials.len()
        && materials.iter().zip(expected_materials).all(|(m, e)| {
            let slot = &e["extras"]["rr_palette_index"];
            m["extras"]["rr_palette_index"] == *slot
                && (!slot.is_null()
                    || m["pbrMetallicRoughness"]["baseColorFactor"]
                        == e["pbrMetallicRoughness"]["baseColorFactor"])
        });
    let same = [
        "scene",
        "scenes",
        "nodes",
        "meshes",
        "accessors",
        "bufferViews",
        "buffers",
    ]
    .iter()
    .all(|k| doc.get(*k) == expected.get(*k))
        && bin == expected_bin
        && paints_match;
    same.then_some(authored)
}

/// Reference GLB of the SD car for modelling in Blender: the body grouped
/// by palette index, wheel spheres at the original centres/radii and the
/// head when visible. The spheres are guides: as custom parts they alone
/// exceed [`car_hd::MAX_TRIANGLES`], so they are removed before attaching.
pub fn reference(record: &Definition, index: usize, palette: &[[u8; 3]]) -> Result<Vec<u8>> {
    let body = record::body(record);
    let name = record::name(record);
    let raw = &record.raw;
    let mut b = Builder::new(
        json!({"version":"2.0","generator":REFERENCE_GENERATOR}),
        json!({"name":name,"children":[],"extras":{"reference_only":true,"rr_wheel_style":"sphere",
            "rr_head_style":"sphere","gr1_car_index":index,
            "gr1_appearance_sha256":car_hd::appearance_hash_raw(raw),
            "gr1_record_sha256":crate::assets::sha256(raw)}}),
    );
    let mut materials: BTreeMap<Option<u8>, usize> = BTreeMap::new();
    let mut material = |b: &mut Builder, color: Option<u8>| {
        *materials.entry(color).or_insert_with(|| {
            let index = b.array("materials").len();
            let value = match color {
                None => json!({"name":"Wheel_Reference_DarkRubber",
                    "pbrMetallicRoughness":{"baseColorFactor":[0.0016,0.0018,0.0021,1.0],"metallicFactor":0.0,"roughnessFactor":0.85}}),
                Some(c) => {
                    let rgb = linear(palette.get(usize::from(c)).copied().unwrap_or([136; 3]));
                    json!({"name":format!("GR palette {c}"),"extras":{"rr_palette_index":c},
                        "pbrMetallicRoughness":{"baseColorFactor":[rgb[0],rgb[1],rgb[2],1.0],"metallicFactor":0.0,"roughnessFactor":0.85}})
                }
            };
            b.array("materials").push(value);
            index
        })
    };
    type Groups = BTreeMap<Option<u8>, Faces>;
    let mut node = |b: &mut Builder,
                    name: &str,
                    part: &str,
                    translation: [f32; 3],
                    groups: Groups,
                    extras: Value| {
        let mut n = json!({"name":name,"translation":translation,"extras":{"rr_part":part,"reference_only":true}});
        for (k, v) in extras.as_object().into_iter().flatten() {
            n["extras"][k] = v.clone();
        }
        let mut primitives = vec![];
        for (color, (positions, normals)) in groups {
            if !positions.is_empty() {
                let m = material(b, color);
                primitives.push(b.primitive(&positions, &normals, m));
            }
        }
        if !primitives.is_empty() {
            n["mesh"] = json!(b.array("meshes").len());
            b.array("meshes")
                .push(json!({"name":name,"primitives":primitives}));
        }
        let child = b.array("nodes").len();
        b.doc["nodes"][0]["children"]
            .as_array_mut()
            .expect("children")
            .push(json!(child));
        b.array("nodes").push(n);
    };
    fn face(
        group: &mut (Vec<[f32; 3]>, Vec<[f32; 3]>),
        mut points: [[f64; 3]; 3],
        outward: [f64; 3],
        smooth: bool,
    ) {
        let mut n = record::cross(
            record::sub(points[1], points[0]),
            record::sub(points[2], points[0]),
        );
        if n.iter().zip(outward).map(|(a, b)| a * b).sum::<f64>() < 0. {
            points.swap(1, 2);
            n = n.map(|v| -v);
        }
        let len = record::length(n);
        let flat = if len > 0. {
            n.map(|v| v / len)
        } else {
            [0., 1., 0.]
        };
        for p in points {
            let l = record::length(p);
            let normal = if smooth && l > 0. {
                p.map(|v| v / l)
            } else {
                flat
            };
            group.0.push(p.map(|v| v as f32));
            group.1.push(normal.map(|v| v as f32));
        }
    }
    let mut groups = Groups::new();
    for t in &body.triangles {
        let points = t.v.map(|i| body.vertices[i as usize].map(f64::from));
        let outward = t.v.iter().fold([0.; 3], |acc, &i| {
            let n = record.vec(0x2e8 + 12 * i as usize).map(f64::from);
            std::array::from_fn(|k| acc[k] + if n[k].is_finite() { n[k] } else { 0. })
        });
        face(
            groups.entry(t.color.palette()).or_default(),
            points,
            outward,
            false,
        );
    }
    node(
        &mut b,
        "Body_Original_LowPoly",
        "body",
        [0.; 3],
        groups,
        json!({"gr1_body_triangles":body.triangles.len()}),
    );
    let mut sphere = |b: &mut Builder,
                      name: &str,
                      part: &str,
                      center: [f32; 3],
                      radius: f32,
                      color: Option<u8>|
     -> Result<()> {
        ensure!(radius.is_finite() && radius >= 0., "Invalid {name} radius");
        let mut group = (vec![], vec![]);
        let r = f64::from(radius);
        let p = |row: usize, segment: usize| {
            let t = std::f64::consts::PI * row as f64 / 6.;
            let f = std::f64::consts::TAU * segment as f64 / 10.;
            [t.sin() * f.cos() * r, t.cos() * r, t.sin() * f.sin() * r]
        };
        if radius > 0. {
            for row in 0..6 {
                for s in 0..10 {
                    let (a, bb, c, d) =
                        (p(row, s), p(row, s + 1), p(row + 1, s), p(row + 1, s + 1));
                    let mut tris = vec![];
                    if row > 0 {
                        tris.push([a, bb, c]);
                    }
                    if row < 5 {
                        tris.push([bb, d, c]);
                    }
                    for pts in tris {
                        let outward = std::array::from_fn(|k| pts[0][k] + pts[1][k] + pts[2][k]);
                        face(&mut group, pts, outward, true);
                    }
                }
            }
        }
        node(
            b,
            name,
            part,
            center,
            Groups::from([(color, group)]),
            json!({"gr1_radius":radius,"gr1_position":center}),
        );
        Ok(())
    };
    for (i, label) in ["RightFront", "LeftFront", "RightRear", "LeftRear"]
        .iter()
        .enumerate()
    {
        let w = record::wheel(record, i);
        sphere(
            &mut b,
            &format!("Wheel_{label}"),
            "wheels",
            w.position,
            w.radius,
            None,
        )?;
    }
    if record::head_visible(record) {
        sphere(
            &mut b,
            "Head_Reference",
            "head",
            record::head_position(record),
            HEAD_RADIUS,
            Some(4),
        )?;
    }
    ensure!(
        !b.bin.is_empty(),
        "This car has no visible geometry to export"
    );
    for_gltf_tools(&b.finish(), REFERENCE_GENERATOR)
}

/// An editor-authored body for modelling in other tools. Unlike the pack's
/// record-space copy, it carries glTF's axes, so attaching it back (or a model
/// built from it) reads it into record space again.
pub fn export_body(a: &Authored, palette: &[[u8; 3]]) -> Result<Vec<u8>> {
    for_gltf_tools(&encode_body(a, palette)?, EXPORT_GENERATOR)
}

/// Put record-space scene roots under one node that mirrors X, so glTF tools
/// show the car's right on its right; import undoes it with
/// [`car_hd::GLTF_TO_RECORD`]. Model-wide preferences move to the new root.
fn for_gltf_tools(bytes: &[u8], generator: &str) -> Result<Vec<u8>> {
    let (mut doc, bin) = parse(bytes).context("Unreadable generated GLB")?;
    let bin = bin.to_vec();
    let scene = doc["scene"].as_u64().unwrap_or(0) as usize;
    let roots = doc["scenes"][scene]["nodes"].clone();
    let mut extras = serde_json::Map::new();
    for root in roots.as_array().context("Missing scene roots")? {
        let i = root.as_u64().context("Invalid scene root")? as usize;
        if let Some(own) = doc["nodes"][i]["extras"].as_object_mut() {
            for key in [
                "rr_wheel_style",
                "rr_head_style",
                "rr_wheel_radius",
                "rr_wheel_width",
                "rr_wheel_rim",
            ] {
                if let Some(value) = own.remove(key) {
                    extras.insert(key.into(), value);
                }
            }
        }
    }
    let nodes = doc["nodes"].as_array_mut().context("Missing nodes")?;
    nodes.push(json!({"name":"glTF axes",
        "matrix":[-1.0,0.0,0.0,0.0, 0.0,1.0,0.0,0.0, 0.0,0.0,1.0,0.0, 0.0,0.0,0.0,1.0],
        "children":roots,"extras":extras}));
    doc["scenes"][scene]["nodes"] = json!([nodes.len() - 1]);
    doc["asset"]["generator"] = json!(generator);
    Ok(container(&doc, &bin))
}

/// Validate an external GLB exactly as the game will, for attachment.
pub fn import(bytes: &[u8], overrides: &super::Overrides) -> Result<Model> {
    ensure!(
        bytes.len() <= crate::assets::car::MAX_PACK_BYTES,
        "GLB must fit within the 16 MiB car-file limit"
    );
    car_hd::decode_glb(bytes, &overrides.entry()).context("GLB is not a valid RR HD car model")
}
