//! Byte-owning view of one 1,344-byte GR1 car record.
//!
//! The record is the only source of SD truth. Edits patch the affected byte
//! ranges and leave every other byte, including padding, original normals and
//! signed zeros, exactly as loaded.
use super::{Mesh, Triangle};
use crate::physics::records::Definition;
use anyhow::{Result, ensure};

pub const NAME: usize = 0x00;
pub const NAME_BYTES: usize = 16;
/// GR1-era editors write at most twelve characters followed by NUL padding.
pub const MAX_NAME_CHARS: usize = 12;
pub const HITBOX: usize = 0x10;
pub const WHEEL_RADII: usize = 0x1c;
pub const GRIP: usize = 0x2c;
pub const SLOWDOWN: usize = 0x64;
pub const PERFORMANCE: usize = 0x9c;
const BODY_VERTEX_COUNT: usize = 0xbc;
const SHADOW_VERTEX_COUNT: usize = 0xbd;
const BODY_INDEX_COUNT: usize = 0xbe;
const SHADOW_INDEX_COUNT: usize = 0xbf;
const HEAD_HIDDEN: usize = 0xc0;
const BODY_INDICES: usize = 0xc1;
const BODY_COLORS: usize = 0x139;
const SHADOW_INDICES: usize = 0x161;
const BODY_VERTICES: usize = 0x180;
const BODY_NORMALS: usize = 0x2e8;
const SHADOW_VERTICES: usize = 0x450;
pub const WHEEL_POSITIONS: usize = 0x504;
pub const HEAD_POSITION: usize = 0x534;

pub const MAX_BODY_VERTICES: usize = 30;
pub const MAX_BODY_TRIANGLES: usize = 40;
/// Storage admits fifteen shadow vertices. The vehicle model admits at most
/// ten because the count reserves car-state slots before the wheel points;
/// it does not read their positions.
pub const MAX_SHADOW_VERTICES: usize = 15;
pub const MAX_PHYSICS_SHADOW_VERTICES: usize = 10;
pub const MAX_SHADOW_TRIANGLES: usize = 10;

/// Where a record stores one mesh and how much of it the storage admits.
struct MeshLayout {
    vertex_count: usize,
    index_count: usize,
    vertices: usize,
    indices: usize,
    colors: Option<usize>,
    max_vertices: usize,
    max_triangles: usize,
}
const BODY_MESH: MeshLayout = MeshLayout {
    vertex_count: BODY_VERTEX_COUNT,
    index_count: BODY_INDEX_COUNT,
    vertices: BODY_VERTICES,
    indices: BODY_INDICES,
    colors: Some(BODY_COLORS),
    max_vertices: MAX_BODY_VERTICES,
    max_triangles: MAX_BODY_TRIANGLES,
};
const SHADOW_MESH: MeshLayout = MeshLayout {
    vertex_count: SHADOW_VERTEX_COUNT,
    index_count: SHADOW_INDEX_COUNT,
    vertices: SHADOW_VERTICES,
    indices: SHADOW_INDICES,
    colors: None,
    max_vertices: MAX_SHADOW_VERTICES,
    max_triangles: MAX_SHADOW_TRIANGLES,
};

pub const SURFACES: [&str; 14] = [
    "Oil",
    "Tarmac",
    "Tarmac 2",
    "Grass",
    "Mud",
    "Gravel",
    "Gravel 2",
    "Sand",
    "Sand 2",
    "Snow",
    "Ice",
    "Kerb",
    "Kerb 2",
    "Loose gravel",
];
pub const PERFORMANCE_FIELDS: [&str; 8] = [
    "Air resistance",
    "Downforce",
    "Power",
    "Top speed",
    "Sliding",
    "Mass",
    "Balance",
    "AI value",
];
/// Record order: right front, left front, right rear, left rear.
pub const WHEELS: [&str; 4] = ["Right front", "Left front", "Right rear", "Left rear"];

/// Mirror partner for each wheel in record order.
pub fn wheel_pair(index: usize) -> usize {
    index ^ 1
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wheel {
    pub position: [f32; 3],
    pub radius: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Field {
    Performance(usize),
    Grip(usize),
    Slowdown(usize),
}
impl Field {
    pub fn offset(self) -> usize {
        match self {
            Self::Performance(i) => PERFORMANCE + 4 * i,
            Self::Grip(i) => GRIP + 4 * i,
            Self::Slowdown(i) => SLOWDOWN + 4 * i,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Performance(i) => PERFORMANCE_FIELDS[i],
            Self::Grip(i) | Self::Slowdown(i) => SURFACES[i],
        }
    }
    pub fn all() -> impl Iterator<Item = Self> {
        (0..8)
            .map(Self::Performance)
            .chain((0..14).map(Self::Grip))
            .chain((0..14).map(Self::Slowdown))
    }
}

pub fn name(record: &Definition) -> String {
    crate::assets::cp1252(&record.raw[NAME..NAME + NAME_BYTES], true).unwrap_or_default()
}

/// Encode a CP1252 name. Unchanged names keep their original bytes, including
/// any bytes after the terminating NUL.
pub fn set_name(record: &mut Definition, value: &str) -> Result<()> {
    if name(record) == value {
        return Ok(());
    }
    let bytes = encode_name(value)?;
    record.raw[NAME..NAME + NAME_BYTES].fill(0);
    record.raw[NAME..NAME + bytes.len()].copy_from_slice(&bytes);
    Ok(())
}

pub fn encode_name(value: &str) -> Result<Vec<u8>> {
    ensure!(!value.trim().is_empty(), "Car name cannot be empty");
    let bytes = value
        .chars()
        .map(crate::assets::cp1252_byte)
        .collect::<Option<Vec<u8>>>()
        .ok_or_else(|| anyhow::anyhow!("Car names must use Western (CP1252) characters"))?;
    ensure!(
        bytes.len() <= MAX_NAME_CHARS,
        "Car names have at most {MAX_NAME_CHARS} characters"
    );
    ensure!(!bytes.contains(&0), "Car names cannot contain NUL");
    Ok(bytes)
}

pub fn hitbox(record: &Definition) -> [f32; 3] {
    record.vec(HITBOX)
}
pub fn set_hitbox(record: &mut Definition, value: [f32; 3]) {
    set_vec_if_changed(record, HITBOX, value);
}
/// The car origin's height above level ground once it has settled at rest,
/// or none while the collision box has no valid height.
pub fn rest_height(record: &Definition) -> Option<f32> {
    let half = hitbox(record)[1];
    (half.is_finite() && half > 0.).then_some(half - crate::physics::vehicle::REST_SINK)
}
/// A collision box that encloses the SD body and wheels across (X) and along
/// (Z), with a half-height (Y) that rests the car on its tyres: on level ground
/// at rest the lowest tyre just touches. Without wheels the body's lowest point
/// touches instead. The box is centred on the origin, so Y also sets its top.
pub fn fitted_hitbox(record: &Definition) -> Result<[f32; 3]> {
    let vertices = body(record).vertices;
    let wheels: Vec<_> = (0..4)
        .map(|i| wheel(record, i))
        .filter(|w| w.radius > 0.)
        .collect();
    ensure!(
        !vertices.is_empty() || !wheels.is_empty(),
        "The car has no body or wheels"
    );
    let mut half = [0f32; 3];
    for k in [0, 2] {
        let body = vertices.iter().map(|p| p[k].abs());
        let tyres = wheels.iter().map(|w| w.position[k].abs() + w.radius);
        half[k] = body.chain(tyres).fold(0., f32::max);
    }
    let lowest = if wheels.is_empty() {
        vertices.iter().map(|p| p[1]).fold(f32::INFINITY, f32::min)
    } else {
        wheels
            .iter()
            .map(|w| w.position[1] - w.radius)
            .fold(f32::INFINITY, f32::min)
    };
    half[1] = crate::physics::vehicle::REST_SINK - lowest;
    ensure!(
        half.iter().all(|v| v.is_finite() && *v > 0.),
        "The wheels or body must reach below the car's origin, with some width and length"
    );
    Ok(half)
}

pub fn field(record: &Definition, field: Field) -> f32 {
    record.get(field.offset())
}
pub fn set_field(record: &mut Definition, field: Field, value: f32) {
    set_if_changed(record, field.offset(), value);
}

pub fn wheel(record: &Definition, index: usize) -> Wheel {
    Wheel {
        position: record.vec(WHEEL_POSITIONS + 12 * index),
        radius: record.get(WHEEL_RADII + 4 * index),
    }
}
pub fn set_wheel(record: &mut Definition, index: usize, wheel: Wheel) {
    set_vec_if_changed(record, WHEEL_POSITIONS + 12 * index, wheel.position);
    set_if_changed(record, WHEEL_RADII + 4 * index, wheel.radius);
}

pub fn head_visible(record: &Definition) -> bool {
    record.raw[HEAD_HIDDEN] == 0
}
pub fn set_head_visible(record: &mut Definition, visible: bool) {
    record.raw[HEAD_HIDDEN] = u8::from(!visible);
}
pub fn head_position(record: &Definition) -> [f32; 3] {
    record.vec(HEAD_POSITION)
}
pub fn set_head_position(record: &mut Definition, value: [f32; 3]) {
    set_vec_if_changed(record, HEAD_POSITION, value);
}

/// Active body mesh, clamped to storage limits so malformed counts never panic.
pub fn body(record: &Definition) -> Mesh {
    read_mesh(record, &BODY_MESH)
}
pub fn shadow(record: &Definition) -> Mesh {
    read_mesh(record, &SHADOW_MESH)
}

fn read_mesh(record: &Definition, layout: &MeshLayout) -> Mesh {
    let nv = usize::from(record.raw[layout.vertex_count]).min(layout.max_vertices);
    let nt = (usize::from(record.raw[layout.index_count]) / 3).min(layout.max_triangles);
    Mesh {
        vertices: (0..nv)
            .map(|i| record.vec(layout.vertices + 12 * i))
            .collect(),
        triangles: (0..nt)
            .map(|t| Triangle {
                v: std::array::from_fn(|k| u32::from(record.raw[layout.indices + 3 * t + k])),
                color: layout.colors.map_or(0, |c| record.raw[c + t]).into(),
                light: Default::default(),
            })
            .collect(),
    }
}

/// Replace the body. Unchanged meshes leave the record untouched; changed
/// geometry recomputes the presentation normals from the new faces.
pub fn set_body(record: &mut Definition, mesh: &Mesh) -> Result<()> {
    check_limits(mesh, MAX_BODY_VERTICES, MAX_BODY_TRIANGLES, "SD body")?;
    ensure!(
        mesh.triangles.iter().all(|t| t.color.palette().is_some()),
        "SD bodies require palette colours"
    );
    let old = body(record);
    if &old == mesh {
        return Ok(());
    }
    let geometry_changed = old.vertices != mesh.vertices
        || old.triangles.len() != mesh.triangles.len()
        || old
            .triangles
            .iter()
            .zip(&mesh.triangles)
            .any(|(a, b)| a.v != b.v);
    write_mesh(record, mesh, &BODY_MESH);
    if geometry_changed {
        for (i, normal) in vertex_normals(mesh).into_iter().enumerate() {
            set_vec_if_changed(record, BODY_NORMALS + 12 * i, normal);
        }
    }
    Ok(())
}
pub fn set_shadow(record: &mut Definition, mesh: &Mesh) -> Result<()> {
    check_limits(mesh, MAX_SHADOW_VERTICES, MAX_SHADOW_TRIANGLES, "Shadow")?;
    if &shadow(record) == mesh {
        return Ok(());
    }
    write_mesh(record, mesh, &SHADOW_MESH);
    Ok(())
}

fn check_limits(mesh: &Mesh, vertices: usize, triangles: usize, what: &str) -> Result<()> {
    ensure!(
        mesh.vertices.len() <= vertices,
        "{what} has at most {vertices} vertices"
    );
    ensure!(
        mesh.triangles.len() <= triangles,
        "{what} has at most {triangles} triangles"
    );
    ensure!(
        mesh.triangles
            .iter()
            .flat_map(|t| t.v)
            .all(|i| (i as usize) < mesh.vertices.len()),
        "{what} triangle refers to a missing vertex"
    );
    ensure!(
        mesh.vertices.iter().flatten().all(|v| v.is_finite()),
        "{what} vertex must be finite"
    );
    Ok(())
}

fn write_mesh(record: &mut Definition, mesh: &Mesh, layout: &MeshLayout) {
    record.raw[layout.vertex_count] = mesh.vertices.len() as u8;
    record.raw[layout.index_count] = (mesh.triangles.len() * 3) as u8;
    for (i, v) in mesh.vertices.iter().enumerate() {
        set_vec_if_changed(record, layout.vertices + 12 * i, *v);
    }
    for (t, triangle) in mesh.triangles.iter().enumerate() {
        for k in 0..3 {
            record.raw[layout.indices + 3 * t + k] = triangle.v[k] as u8;
        }
        if let Some(colors) = layout.colors {
            record.raw[colors + t] = triangle.color.palette().expect("validated SD paint");
        }
    }
}

/// The body's stored vertex normals, as the original shades with them.
pub fn body_normals(record: &Definition) -> Vec<[f32; 3]> {
    (0..body(record).vertices.len())
        .map(|i| record.vec(BODY_NORMALS + 12 * i))
        .collect()
}

/// GR stores outward unit normals as the negated average of each vertex's
/// face normals computed with record winding (a, b, c).
pub fn vertex_normals(mesh: &Mesh) -> Vec<[f32; 3]> {
    let mut sum = vec![[0f64; 3]; mesh.vertices.len()];
    for t in &mesh.triangles {
        let [a, b, c] = t.v.map(|i| mesh.vertices[i as usize].map(f64::from));
        let n = cross(sub(b, a), sub(c, a));
        let len = length(n);
        if len < 1e-10 {
            continue;
        }
        for &i in &t.v {
            for k in 0..3 {
                sum[i as usize][k] += n[k] / len;
            }
        }
    }
    sum.into_iter()
        .map(|n| {
            let len = length(n);
            if len < 1e-10 {
                [0.; 3]
            } else {
                n.map(|v| (-v / len) as f32)
            }
        })
        .collect()
}

fn set_if_changed(record: &mut Definition, offset: usize, value: f32) {
    // Bit comparison keeps signed zeros and NaN payloads unless edited.
    if record.get(offset).to_bits() != value.to_bits() {
        record.set(offset, value);
    }
}
fn set_vec_if_changed(record: &mut Definition, offset: usize, value: [f32; 3]) {
    for (i, v) in value.into_iter().enumerate() {
        set_if_changed(record, offset + 4 * i, v);
    }
}

pub(super) fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
pub(super) fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
pub(super) fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
pub(super) fn length(a: [f64; 3]) -> f64 {
    (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt()
}

/// A zeroed record with the classic editor defaults: positive dimensions and
/// mass, four 0.3 m wheels and an empty body.
pub fn blank(name: &str) -> Result<Definition> {
    let mut record = Definition::default();
    set_name(&mut record, name)?;
    set_hitbox(&mut record, [1., 0.6, 2.]);
    for i in 0..14 {
        set_field(&mut record, Field::Grip(i), 1.5);
        set_field(&mut record, Field::Slowdown(i), 0.1);
    }
    for (i, value) in [1., 100., 500., 52.8, 0., 500., 0.5, 5.]
        .into_iter()
        .enumerate()
    {
        set_field(&mut record, Field::Performance(i), value);
    }
    for i in 0..4 {
        let x = if i % 2 == 0 { 0.8 } else { -0.8 };
        let z = if i < 2 { 1.2 } else { -1.2 };
        set_wheel(
            &mut record,
            i,
            Wheel {
                position: [x, 0.3, z],
                radius: 0.3,
            },
        );
    }
    set_head_position(&mut record, [0., 0.62, 0.12]);
    Ok(record)
}
