//! Car-pack authoring model for the native editor's car mode.
//!
//! SD records stay byte-authoritative (see [`record`]). HD bodies are
//! presentation-only and never reach the vehicle model. Packs are read
//! strictly: a corrupt or stale HD extension rejects the file instead of
//! silently dropping models, unlike the game's display fallback.
use crate::assets::car_hd::{
    self, HeadStyle, Light, Model, RimStyle, WheelRadius, WheelRim, WheelStyle, WheelWidth,
};
use crate::physics::records::Definition;
use anyhow::{Result, bail, ensure};
use std::{
    collections::BTreeMap,
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
};

pub mod glb;
pub mod pack;
pub mod problems;
pub mod record;
#[cfg(test)]
mod tests;

pub use car_hd::MAX_TRIANGLES as MAX_HD_TRIANGLES;
/// Vertex positions snap to this grid when dragged or typed.
pub const SNAP: f32 = 0.005;
/// Bounded like the track editor's history.
pub const HISTORY_LIMIT: usize = 32;
/// Packs admit at most 255 records so indices fit the HD manifest and UI.
pub const MAX_CARS: usize = 255;

pub fn snap(value: f32) -> f32 {
    let snapped = (value / SNAP).round() * SNAP;
    // Round away representation noise so typed values stay readable.
    (snapped * 1000.).round() / 1000.
}

/// Palette slots follow the active palette and driver. Fixed glTF colours
/// retain their linear f32 bits across mesh tools, material grouping and undo.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize, serde::Deserialize,
)]
#[serde(untagged)]
pub enum FaceColor {
    Palette(u8),
    Linear([u32; 3]),
}
impl FaceColor {
    pub fn palette(self) -> Option<u8> {
        match self {
            Self::Palette(c) => Some(c),
            Self::Linear(_) => None,
        }
    }
    pub fn rgb(self, palette: &[[u8; 3]]) -> [u8; 3] {
        match self {
            Self::Palette(c) => palette[usize::from(c)],
            Self::Linear(rgb) => rgb.map(|bits| car_hd::texture::srgb(f32::from_bits(bits))),
        }
    }
}
impl From<u8> for FaceColor {
    fn from(index: u8) -> Self {
        Self::Palette(index)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Triangle {
    /// Corner indices in GR record winding (opposite to glTF).
    pub v: [u32; 3],
    /// Shadow triangles ignore paint.
    pub color: FaceColor,
    pub light: Light,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Mesh {
    pub vertices: Vec<[f32; 3]>,
    pub triangles: Vec<Triangle>,
}

/// Which mesh the 2D/3D tools edit.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Layer {
    Body,
    Shadow,
    Hd,
}
impl Layer {
    pub fn limits(self) -> (usize, usize) {
        match self {
            Self::Body => (record::MAX_BODY_VERTICES, record::MAX_BODY_TRIANGLES),
            Self::Shadow => (record::MAX_SHADOW_VERTICES, record::MAX_SHADOW_TRIANGLES),
            Self::Hd => (usize::MAX, MAX_HD_TRIANGLES),
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Body => "SD body",
            Self::Shadow => "Shadow",
            Self::Hd => "HD body",
        }
    }
}

impl Mesh {
    pub fn triangle_points(&self, index: usize) -> [[f32; 3]; 3] {
        self.triangles[index].v.map(|i| self.vertices[i as usize])
    }
    pub fn degenerate(&self, index: usize) -> bool {
        let t = self.triangles[index];
        if t.v[0] == t.v[1] || t.v[1] == t.v[2] || t.v[0] == t.v[2] {
            return true;
        }
        let [a, b, c] = self.triangle_points(index).map(|p| p.map(f64::from));
        record::length(record::cross(record::sub(b, a), record::sub(c, a))) <= 1e-12
    }
    pub fn used_vertices(&self) -> Vec<bool> {
        let mut used = vec![false; self.vertices.len()];
        for t in &self.triangles {
            for i in t.v {
                if let Some(u) = used.get_mut(i as usize) {
                    *u = true;
                }
            }
        }
        used
    }
    /// Remove vertices no triangle uses. Returns old→new indices.
    pub fn compact(&mut self) -> Vec<Option<u32>> {
        let used = self.used_vertices();
        let mut map = vec![None; self.vertices.len()];
        let mut vertices = Vec::new();
        for (i, v) in self.vertices.iter().enumerate() {
            if used[i] {
                map[i] = Some(vertices.len() as u32);
                vertices.push(*v);
            }
        }
        self.vertices = vertices;
        for t in &mut self.triangles {
            t.v = t.v.map(|i| map[i as usize].expect("used vertex"));
        }
        map
    }
    /// Add a triangle like the classic editor: a seed on an empty mesh,
    /// otherwise three selected vertices or a reversed copy of the active
    /// triangle's corners. Returns the new triangle's index.
    pub fn add_triangle(
        &mut self,
        layer: Layer,
        selected: &[u32],
        active: Option<usize>,
        color: u8,
    ) -> Result<usize> {
        let (_, max_triangles) = layer.limits();
        ensure!(
            self.triangles.len() < max_triangles,
            "{} has at most {max_triangles} triangles",
            layer.label()
        );
        let color = if layer == Layer::Shadow { 0 } else { color };
        if self.vertices.is_empty() {
            self.vertices = if layer == Layer::Shadow {
                vec![[-0.4, 0., 0.5], [0.4, 0., 0.5], [0., 0., -0.4]]
            } else {
                vec![[-0.35, 0.08, 0.55], [0.35, 0.08, 0.55], [0., 0.42, 0.55]]
            };
            self.triangles.push(Triangle {
                v: [0, 2, 1],
                color: color.into(),
                light: Default::default(),
            });
            return Ok(self.triangles.len() - 1);
        }
        let corners = if selected.len() == 3 {
            [selected[0], selected[1], selected[2]]
        } else if let Some(t) = active.and_then(|i| self.triangles.get(i)) {
            t.v
        } else if self.vertices.len() >= 3 {
            [0, 1, 2]
        } else {
            bail!("Select three vertices first");
        };
        ensure!(
            corners.iter().all(|&i| (i as usize) < self.vertices.len()),
            "Selected vertex no longer exists"
        );
        self.triangles.push(Triangle {
            v: [corners[0], corners[2], corners[1]],
            color: color.into(),
            light: Default::default(),
        });
        Ok(self.triangles.len() - 1)
    }
    pub fn duplicate_triangle(&mut self, layer: Layer, index: usize) -> Result<usize> {
        let (_, max_triangles) = layer.limits();
        ensure!(
            self.triangles.len() < max_triangles,
            "{} has at most {max_triangles} triangles",
            layer.label()
        );
        let t = *self
            .triangles
            .get(index)
            .ok_or_else(|| anyhow::anyhow!("No triangle"))?;
        self.triangles.push(t);
        Ok(self.triangles.len() - 1)
    }
    pub fn flip(&mut self, ids: &[usize]) {
        for &i in ids {
            if let Some(t) = self.triangles.get_mut(i) {
                t.v.swap(1, 2);
            }
        }
    }
    /// Delete triangles and any vertices left unused.
    pub fn delete_triangles(&mut self, ids: &[usize]) -> Vec<Option<u32>> {
        let mut i = 0;
        self.triangles.retain(|_| {
            i += 1;
            !ids.contains(&(i - 1))
        });
        self.compact()
    }
    /// Delete vertices, every triangle that uses them and any vertices left
    /// unused. Returns old→new indices.
    pub fn delete_vertices(&mut self, ids: &[u32]) -> Vec<Option<u32>> {
        self.triangles
            .retain(|t| !t.v.iter().any(|v| ids.contains(v)));
        self.compact()
    }
    /// The vertex at this vertex's X mirror: same Y/Z, opposite non-zero X.
    pub fn mirror_of(&self, v: u32) -> Option<u32> {
        let p = *self.vertices.get(v as usize)?;
        if p[0].abs() < MIRROR_EPSILON {
            return None;
        }
        self.find_vertex([-p[0], p[1], p[2]])
    }
    fn find_vertex(&self, p: [f32; 3]) -> Option<u32> {
        self.vertices
            .iter()
            .position(|q| (0..3).all(|k| (q[k] - p[k]).abs() < MIRROR_EPSILON))
            .map(|i| i as u32)
    }
    /// Add a triangle through three corners, creating vertices for new points
    /// (snapped; a point on an existing vertex reuses it). `toward` is the
    /// direction the face should face: toward the viewer of the view it was
    /// drawn in, or away from the body for typed corners. With `mirror`, the X-mirrored triangle is added too, reusing
    /// mirrored vertices, unless it would be the same triangle. Returns the
    /// new triangle indices; nothing changes on error.
    pub fn draw_triangle(
        &mut self,
        layer: Layer,
        corners: [Corner; 3],
        toward: Option<[f32; 3]>,
        mirror: bool,
        color: u8,
    ) -> Result<Vec<usize>> {
        let mut next = self.clone();
        let added = next.draw_triangle_in_place(layer, corners, toward, mirror, color)?;
        *self = next;
        Ok(added)
    }
    fn draw_triangle_in_place(
        &mut self,
        layer: Layer,
        corners: [Corner; 3],
        toward: Option<[f32; 3]>,
        mirror: bool,
        color: u8,
    ) -> Result<Vec<usize>> {
        let mut v = [0u32; 3];
        for (slot, corner) in v.iter_mut().zip(corners) {
            *slot = match corner {
                Corner::Vertex(i) => {
                    ensure!(
                        (i as usize) < self.vertices.len(),
                        "Vertex {} no longer exists",
                        i + 1
                    );
                    i
                }
                Corner::Point(p) => self.vertex_at(p.map(snap))?,
            };
        }
        ensure!(
            v[0] != v[1] && v[1] != v[2] && v[0] != v[2],
            "A triangle needs three different corners"
        );
        let [a, b, c] = v.map(|i| self.vertices[i as usize].map(f64::from));
        let outward = record::cross(record::sub(b, a), record::sub(c, a)).map(|x| -x);
        ensure!(
            record::length(outward) > 1e-12,
            "The three corners lie on one line"
        );
        if toward.is_some_and(|d| record::dot(outward, d.map(f64::from)) < 0.) {
            v.swap(1, 2);
        }
        let color = if layer == Layer::Shadow { 0 } else { color };
        let mut faces = vec![v];
        if mirror
            && v.iter()
                .any(|&i| self.vertices[i as usize][0].abs() >= MIRROR_EPSILON)
        {
            let mut m = [0u32; 3];
            for (slot, &i) in m.iter_mut().zip(&v) {
                let [x, y, z] = self.vertices[i as usize];
                *slot = if x.abs() < MIRROR_EPSILON {
                    i
                } else {
                    self.vertex_at([-x, y, z])?
                };
            }
            let mut same = m;
            same.sort_unstable();
            let mut original = v;
            original.sort_unstable();
            if same != original {
                faces.push([m[0], m[2], m[1]]);
            }
        }
        let (max_vertices, max_triangles) = layer.limits();
        ensure!(
            self.vertices.len() <= max_vertices,
            "{} has at most {max_vertices} vertices",
            layer.label()
        );
        ensure!(
            self.triangles.len() + faces.len() <= max_triangles,
            "{} has at most {max_triangles} triangles",
            layer.label()
        );
        let first = self.triangles.len();
        self.triangles.extend(faces.into_iter().map(|v| Triangle {
            v,
            color: color.into(),
            light: Default::default(),
        }));
        Ok((first..self.triangles.len()).collect())
    }
    /// Where a corner is: its vertex's position or its point.
    pub fn corner_position(&self, corner: &Corner) -> Option<[f32; 3]> {
        match *corner {
            Corner::Vertex(v) => self.vertices.get(v as usize).copied(),
            Corner::Point(p) => Some(p),
        }
    }
    /// The direction from the middle of the mesh's bounds (the car's origin
    /// when it has no vertices) to the middle of `corners`: the outside for a
    /// face drawn on the body's surface. `None` at the middle itself.
    pub fn away_from_middle(&self, corners: &[[f32; 3]; 3]) -> Option<[f32; 3]> {
        let mut middle = [0f32; 3];
        if !self.vertices.is_empty() {
            for (k, m) in middle.iter_mut().enumerate() {
                let (lo, hi) = self
                    .vertices
                    .iter()
                    .fold((f32::INFINITY, f32::NEG_INFINITY), |(lo, hi), p| {
                        (lo.min(p[k]), hi.max(p[k]))
                    });
                *m = (lo + hi) / 2.;
            }
        }
        let d: [f32; 3] =
            std::array::from_fn(|k| corners.iter().map(|p| p[k]).sum::<f32>() / 3. - middle[k]);
        (d.iter().all(|v| v.is_finite()) && d.iter().any(|v| v.abs() > 1e-6)).then_some(d)
    }
    /// An existing vertex at `p`, or a new one.
    fn vertex_at(&mut self, p: [f32; 3]) -> Result<u32> {
        ensure!(p.iter().all(|v| v.is_finite()), "Vertex must be finite");
        Ok(self.find_vertex(p).unwrap_or_else(|| {
            self.vertices.push(p);
            (self.vertices.len() - 1) as u32
        }))
    }
    /// Insert a vertex at the middle of edge (a, b), splitting every triangle
    /// that uses the edge into two with the same winding, colour and light.
    /// The halves stay together in draw order. Returns the new vertex.
    pub fn split_edge(&mut self, layer: Layer, a: u32, b: u32) -> Result<u32> {
        let n = self.vertices.len();
        ensure!(
            a != b && (a as usize) < n && (b as usize) < n,
            "Edge no longer exists"
        );
        let uses = |t: &Triangle| t.v.contains(&a) && t.v.contains(&b);
        let count = self.triangles.iter().filter(|t| uses(t)).count();
        ensure!(count > 0, "No triangle uses this edge");
        let (max_vertices, max_triangles) = layer.limits();
        ensure!(
            n < max_vertices,
            "{} has at most {max_vertices} vertices",
            layer.label()
        );
        ensure!(
            self.triangles.len() + count <= max_triangles,
            "{} has at most {max_triangles} triangles",
            layer.label()
        );
        let (pa, pb) = (self.vertices[a as usize], self.vertices[b as usize]);
        let mid: [f32; 3] = std::array::from_fn(|k| snap((pa[k] + pb[k]) / 2.));
        ensure!(
            mid != pa && mid != pb && self.find_vertex(mid).is_none(),
            "This edge is too short to split"
        );
        self.vertices.push(mid);
        let m = n as u32;
        let mut triangles = Vec::with_capacity(self.triangles.len() + count);
        for t in &self.triangles {
            if !uses(t) {
                triangles.push(*t);
                continue;
            }
            // Rotate so the split edge runs from corner 0 to corner 1.
            let k = (0..3)
                .find(|&k| {
                    let (p, q) = (t.v[k], t.v[(k + 1) % 3]);
                    (p == a && q == b) || (p == b && q == a)
                })
                .expect("triangle uses the edge");
            let [p, q, r] = [t.v[k], t.v[(k + 1) % 3], t.v[(k + 2) % 3]];
            triangles.push(Triangle { v: [p, m, r], ..*t });
            triangles.push(Triangle { v: [m, q, r], ..*t });
        }
        self.triangles = triangles;
        Ok(m)
    }
    /// Replace one corner with a new vertex mirrored across the opposite
    /// edge, so the triangle "unfolds" next to its old position.
    pub fn new_vertex_at_corner(
        &mut self,
        layer: Layer,
        triangle: usize,
        corner: usize,
    ) -> Result<u32> {
        let (max_vertices, _) = layer.limits();
        ensure!(
            self.vertices.len() < max_vertices,
            "{} has at most {max_vertices} vertices",
            layer.label()
        );
        ensure!(
            triangle < self.triangles.len() && corner < 3,
            "Triangle no longer exists"
        );
        let t = self.triangles[triangle];
        let [a, b, c] = [corner, (corner + 1) % 3, (corner + 2) % 3]
            .map(|k| self.vertices[t.v[k] as usize].map(f64::from));
        let edge = record::sub(c, b);
        let len2 = edge.iter().map(|v| v * v).sum::<f64>();
        let point = if len2 < 1e-16 {
            std::array::from_fn(|k| (b[k] + c[k]) / 2.)
        } else {
            let s = record::sub(a, b)
                .iter()
                .zip(edge)
                .map(|(x, e)| x * e)
                .sum::<f64>()
                / len2;
            std::array::from_fn(|k| 2. * (b[k] + s * edge[k]) - a[k])
        };
        let point = point.map(|v| snap(v as f32));
        self.vertices.push(point);
        let index = (self.vertices.len() - 1) as u32;
        self.triangles[triangle].v[corner] = index;
        let map = self.compact();
        Ok(map[index as usize].expect("new corner is used"))
    }
    /// Point one corner at another existing vertex. Duplicate corners are refused.
    pub fn set_corner(&mut self, triangle: usize, corner: usize, vertex: u32) -> Result<()> {
        ensure!(
            triangle < self.triangles.len() && corner < 3,
            "Triangle no longer exists"
        );
        let t = self.triangles[triangle];
        ensure!(
            (vertex as usize) < self.vertices.len(),
            "Vertex does not exist"
        );
        ensure!(
            (0..3).all(|k| k == corner || t.v[k] != vertex),
            "A triangle needs three different corners"
        );
        self.triangles[triangle].v[corner] = vertex;
        self.compact();
        Ok(())
    }
    /// Swap draw order; GR1 paints triangles in record order.
    pub fn move_triangle(&mut self, index: usize, up: bool) -> Option<usize> {
        let other = if up { index.checked_sub(1)? } else { index + 1 };
        if other >= self.triangles.len() {
            return None;
        }
        self.triangles.swap(index, other);
        Some(other)
    }
    /// Sort by centroid height so lower faces draw first in GR1. Returns old→new.
    pub fn autosort_by_height(&mut self) -> Vec<usize> {
        let mut order: Vec<usize> = (0..self.triangles.len()).collect();
        let centroid = |i: usize| {
            let p = self.triangle_points(i);
            [1, 0, 2].map(|k| (p[0][k] + p[1][k] + p[2][k]) / 3.)
        };
        order.sort_by(|&a, &b| {
            let (ca, cb) = (centroid(a), centroid(b));
            ca.iter()
                .zip(cb)
                .map(|(x, y)| x.total_cmp(&y))
                .find(|o| o.is_ne())
                .unwrap_or(a.cmp(&b))
        });
        let mut map = vec![0; order.len()];
        for (new, &old) in order.iter().enumerate() {
            map[old] = new;
        }
        self.triangles = order.iter().map(|&i| self.triangles[i]).collect();
        map
    }
    /// Move vertex `a` to the X-mirror of vertex `b`.
    pub fn mirror_onto(&mut self, a: u32, b: u32) -> Result<()> {
        let n = self.vertices.len();
        ensure!(
            (a as usize) < n && (b as usize) < n,
            "Vertex no longer exists"
        );
        let [x, y, z] = self.vertices[b as usize];
        self.vertices[a as usize] = [snap(-x), snap(y), snap(z)];
        Ok(())
    }
}

/// Vertices closer than this count as the same position.
const MIRROR_EPSILON: f32 = 1e-4;

/// One corner of a triangle drawn in a 2D view.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Corner {
    Vertex(u32),
    Point([f32; 3]),
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Overrides {
    pub palette_materials: BTreeMap<usize, u8>,
    pub triangle_lights: BTreeMap<usize, Light>,
    pub wheel_style: Option<WheelStyle>,
    pub head_style: Option<HeadStyle>,
    /// Replaces the GLB's HD wheel radii as a whole.
    pub wheel_radius: Option<WheelRadius>,
    /// Replaces the GLB's HD wheel widths as a whole.
    pub wheel_width: Option<WheelWidth>,
    /// Replaces the GLB's rim as a whole; [RimStyle::None] removes it.
    pub wheel_rim: Option<WheelRim>,
    pub replace_wheels: bool,
    pub replace_head: bool,
}
impl Overrides {
    pub fn from_entry(entry: &car_hd::Entry) -> Self {
        Self {
            palette_materials: entry.palette_materials.clone(),
            triangle_lights: entry.triangle_lights.clone(),
            wheel_style: entry.wheel_style,
            head_style: entry.head_style,
            wheel_radius: entry.wheel_radius,
            wheel_width: entry.wheel_width,
            wheel_rim: entry.wheel_rim,
            replace_wheels: entry.replace_wheels,
            replace_head: entry.replace_head,
        }
    }
    pub fn entry(&self) -> car_hd::Entry {
        car_hd::Entry {
            car_index: 0,
            appearance_sha256: String::new(),
            payload_offset: 0,
            payload_length: 0,
            payload_sha256: String::new(),
            palette_materials: self.palette_materials.clone(),
            triangle_lights: self.triangle_lights.clone(),
            wheel_style: self.wheel_style,
            head_style: self.head_style,
            wheel_radius: self.wheel_radius,
            wheel_width: self.wheel_width,
            wheel_rim: self.wheel_rim,
            replace_wheels: self.replace_wheels,
            replace_head: self.replace_head,
        }
    }
}

/// HD body drawn in this editor; saved as a generated GLB.
#[derive(Clone, Debug, PartialEq)]
pub struct Authored {
    pub mesh: Mesh,
    /// Keep converted faces in draw order. Unless smooth, they carry no
    /// normals, so they are drawn with their geometric ones.
    pub ordered_faces: bool,
    /// Shade across edges with vertex normals, as SD records do, instead of
    /// one flat normal per face. Classic and Smooth car shading read them;
    /// Simple stays flat.
    pub smooth: bool,
    /// Smooth vertex normals kept from the SD record it copies, one per
    /// vertex, until its geometry changes. Empty averages them from the faces
    /// like [record::vertex_normals].
    pub normals: Vec<[f32; 3]>,
    /// Sphere or cylinder; authored bodies have no custom wheel geometry.
    pub wheel_style: WheelStyle,
    /// Drawn wheel radii when HD shows; `None` keeps the SD radii.
    pub wheel_radius: Option<WheelRadius>,
    /// Drawn widths of standard cylinder wheels; `None` keeps each as wide as
    /// its drawn radius.
    pub wheel_width: Option<WheelWidth>,
    /// Rim on standard cylinder wheels; never [RimStyle::None].
    pub wheel_rim: Option<WheelRim>,
}

/// An external GLB. Keep its source and overrides until the mesh changes.
#[derive(Clone, Debug)]
pub struct Imported {
    pub bytes: Arc<[u8]>,
    pub overrides: Overrides,
    /// SD appearance hash this model is bound to. Saving refuses a mismatch.
    pub binding: String,
    pub model: Arc<Model>,
    /// File name for display; not stored in the pack.
    pub source: Option<String>,
    // Keep an immutable identity for derived style defaults. Replacing/mutating
    // the public bytes invalidates reuse, including Arc::make_mut edits.
    source_bytes: Arc<[u8]>,
    source_styles: car_hd::SourceStyles,
    mesh: Arc<Mesh>,
    geometry_limit: Option<&'static str>,
    /// Shades with vertex normals; editing averages new ones from the faces.
    smooth: bool,
}
impl PartialEq for Imported {
    fn eq(&self, other: &Self) -> bool {
        self.bytes == other.bytes
            && self.overrides == other.overrides
            && self.binding == other.binding
    }
}
impl Imported {
    /// Preserve the face order of the decoded GLB. Material boundaries can
    /// split a physical corner between primitives, so weld exact positions.
    fn editor_mesh(model: &Model) -> Mesh {
        let mut mesh = Mesh::default();
        let mut by_position = BTreeMap::new();
        for (face, &[a, b, c]) in model.indices.as_chunks::<3>().0.iter().enumerate() {
            let v = [a, c, b].map(|index| {
                let p = model.vertices[index as usize];
                let key = p.map(|x| if x == 0. { 0 } else { x.to_bits() });
                *by_position.entry(key).or_insert_with(|| {
                    let index = mesh.vertices.len() as u32;
                    mesh.vertices.push(p);
                    index
                })
            });
            let color = match model.paints[face] {
                car_hd::Paint::Palette(c) => FaceColor::Palette(c),
                car_hd::Paint::Linear(rgb) => FaceColor::Linear(rgb.map(f32::to_bits)),
            };
            mesh.triangles.push(Triangle {
                v,
                color,
                light: model.lights.get(&face).copied().unwrap_or_default(),
            });
        }
        mesh
    }

    /// Why the mesh cannot be edited, and whether it shades smoothly: some
    /// corners share their position's vertex normal rather than the face's.
    fn geometry_limit(model: &Model, mesh: &Mesh) -> (Option<&'static str>, bool) {
        if model.texture.is_some() {
            return (Some("This mesh uses a texture"), false);
        }
        if model.parts.iter().any(|&p| p != car_hd::Part::Body) {
            return (
                Some("This mesh includes custom wheels or a custom head"),
                false,
            );
        }
        // Editing can keep one normal per position, as smooth bodies have,
        // where a face's corner does not simply take the face's own normal.
        let mut shared: Vec<Option<glam::Vec3>> = vec![None; mesh.vertices.len()];
        let mut smooth = false;
        for (face, indices) in model.indices.as_chunks::<3>().0.iter().enumerate() {
            if mesh.degenerate(face) {
                return (Some("This mesh contains a degenerate triangle"), false);
            }
            let [a, b, c] =
                indices.map(|i| glam::DVec3::from_array(model.vertices[i as usize].map(f64::from)));
            let flat = (b - a).cross(c - a).normalize().as_vec3();
            // The editor mesh lists each face's corners as (a, c, b).
            let [va, vc, vb] = mesh.triangles[face].v;
            for (&i, v) in indices.iter().zip([va, vb, vc]) {
                let normal = glam::Vec3::from_array(model.normals[i as usize]);
                if normal == glam::Vec3::ZERO || normal.abs_diff_eq(flat, 1e-6) {
                    continue;
                }
                smooth = true;
                match &mut shared[v as usize] {
                    slot @ None => *slot = Some(normal),
                    Some(n) if n.abs_diff_eq(normal, 1e-5) => {}
                    Some(_) => return (Some("This mesh uses custom vertex normals"), false),
                }
            }
        }
        (None, smooth)
    }

    pub fn new(
        bytes: Arc<[u8]>,
        overrides: Overrides,
        binding: String,
        source: Option<String>,
    ) -> Result<Self> {
        let (model, source_styles) = car_hd::decode_glb_with_styles(&bytes, &overrides.entry())?;
        let mesh = Self::editor_mesh(&model);
        let (geometry_limit, smooth) = Self::geometry_limit(&model, &mesh);
        Ok(Self {
            geometry_limit,
            smooth,
            mesh: Arc::new(mesh),
            source_bytes: bytes.clone(),
            source_styles,
            bytes,
            overrides,
            binding,
            model: Arc::new(model),
            source,
        })
    }
    pub fn with_overrides(&self, overrides: Overrides) -> Result<Self> {
        if Arc::ptr_eq(&self.bytes, &self.source_bytes)
            && overrides.palette_materials == self.overrides.palette_materials
            && overrides.triangle_lights == self.overrides.triangle_lights
            && overrides.replace_wheels == self.overrides.replace_wheels
            && overrides.replace_head == self.overrides.replace_head
        {
            let mut updated = self.clone();
            let model = Arc::make_mut(&mut updated.model);
            model.wheel_style = overrides.wheel_style.unwrap_or(self.source_styles.wheels);
            model.head_style = overrides.head_style.unwrap_or(self.source_styles.head);
            model.wheel_radius = overrides.wheel_radius.or(self.source_styles.wheel_radius);
            model.wheel_width = overrides.wheel_width.or(self.source_styles.wheel_width);
            model.wheel_rim = overrides
                .wheel_rim
                .or(self.source_styles.wheel_rim)
                .and_then(WheelRim::shown);
            updated.overrides = overrides;
            return Ok(updated);
        }
        Self::new(
            self.bytes.clone(),
            overrides,
            self.binding.clone(),
            self.source.clone(),
        )
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Hd {
    Authored(Authored),
    Imported(Imported),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Car {
    /// Stable within this editor session; never saved.
    pub id: u64,
    pub record: Definition,
    pub hd: Option<Hd>,
}

pub fn next_id() -> u64 {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    NEXT.fetch_add(1, Ordering::Relaxed)
}

impl Car {
    pub fn new(record: Definition) -> Self {
        Self {
            id: next_id(),
            record,
            hd: None,
        }
    }
    pub fn name(&self) -> String {
        record::name(&self.record)
    }
    /// A copy with a fresh identity.
    pub fn duplicate(&self) -> Self {
        Self {
            id: next_id(),
            ..self.clone()
        }
    }
    pub fn appearance(&self) -> String {
        car_hd::appearance_hash_raw(&self.record.raw)
    }
    pub fn mesh(&self, layer: Layer) -> Option<Mesh> {
        match layer {
            Layer::Body => Some(record::body(&self.record)),
            Layer::Shadow => Some(record::shadow(&self.record)),
            Layer::Hd => match &self.hd {
                Some(Hd::Authored(a)) => Some(a.mesh.clone()),
                Some(Hd::Imported(i)) => Some((*i.mesh).clone()),
                _ => None,
            },
        }
    }
    pub fn set_mesh(&mut self, layer: Layer, mesh: &Mesh) -> Result<()> {
        match layer {
            Layer::Body => record::set_body(&mut self.record, mesh),
            Layer::Shadow => record::set_shadow(&mut self.record, mesh),
            Layer::Hd => {
                ensure!(
                    mesh.triangles.len() <= MAX_HD_TRIANGLES,
                    "HD body has at most {MAX_HD_TRIANGLES} triangles"
                );
                if let Some(reason) = self.hd_read_only_reason() {
                    bail!("{reason}");
                }
                match &mut self.hd {
                    Some(Hd::Authored(a)) => {
                        // Like the SD body: new geometry averages new normals.
                        if a.mesh.vertices != mesh.vertices
                            || a.mesh.triangles.len() != mesh.triangles.len()
                            || a.mesh
                                .triangles
                                .iter()
                                .zip(&mesh.triangles)
                                .any(|(a, b)| a.v != b.v)
                        {
                            a.normals.clear();
                        }
                        a.mesh = mesh.clone();
                    }
                    Some(Hd::Imported(i)) if *i.mesh == *mesh => {}
                    Some(Hd::Imported(i)) => {
                        self.hd = Some(Hd::Authored(Authored {
                            mesh: mesh.clone(),
                            ordered_faces: true,
                            smooth: i.smooth,
                            normals: vec![],
                            wheel_style: i.model.wheel_style,
                            wheel_radius: i.model.wheel_radius,
                            wheel_width: i.model.wheel_width,
                            wheel_rim: i.model.wheel_rim,
                        }));
                    }
                    None => bail!("This car has no HD body"),
                }
                Ok(())
            }
        }
    }
    /// Assign selected HD faces without changing imported geometry or source bytes.
    pub fn set_lights(&mut self, triangles: &[usize], light: Light) -> Result<()> {
        match &mut self.hd {
            Some(Hd::Authored(a)) => {
                ensure!(
                    triangles.iter().all(|&t| t < a.mesh.triangles.len()),
                    "Missing HD triangle"
                );
                for &t in triangles {
                    a.mesh.triangles[t].light = light;
                }
            }
            Some(Hd::Imported(i)) => {
                ensure!(
                    triangles.iter().all(|&t| t < i.model.paints.len()),
                    "Missing HD triangle"
                );
                let model = Arc::make_mut(&mut i.model);
                let mesh = Arc::make_mut(&mut i.mesh);
                for &t in triangles {
                    mesh.triangles[t].light = light;
                    i.overrides.triangle_lights.insert(t, light);
                    if light == Light::None {
                        model.lights.remove(&t);
                    } else {
                        model.lights.insert(t, light);
                    }
                }
            }
            None => bail!("Create or attach an HD body to assign lights"),
        }
        Ok(())
    }
    /// Start an editable HD body from the current SD body.
    pub fn create_hd(&mut self) -> Result<()> {
        ensure!(self.hd.is_none(), "This car already has an HD model");
        let mesh = record::body(&self.record);
        ensure!(
            !mesh.triangles.is_empty(),
            "Create or load an SD body first"
        );
        self.hd = Some(Hd::Authored(Authored {
            mesh,
            ordered_faces: false,
            // Shade like the SD body it copies.
            smooth: true,
            normals: record::body_normals(&self.record),
            wheel_style: WheelStyle::Sphere,
            wheel_radius: None,
            wheel_width: None,
            wheel_rim: None,
        }));
        Ok(())
    }
    /// A compatible import exposes its editor mesh while retaining the GLB.
    pub fn hd_read_only_reason(&self) -> Option<&'static str> {
        let Some(Hd::Imported(i)) = &self.hd else {
            return None;
        };
        if i.geometry_limit.is_some() {
            return i.geometry_limit;
        }
        if i.model.head_style != HeadStyle::Sphere
            || !matches!(
                i.model.wheel_style,
                WheelStyle::Sphere | WheelStyle::Cylinder
            )
        {
            return Some("Geometry editing requires standard wheels and head");
        }
        (i.binding != self.appearance())
            .then_some("The SD appearance changed. Undo the change or attach the GLB again")
    }
    /// HD wheel radii per record wheel; `None` draws that wheel at its SD radius.
    pub fn hd_wheel_radii(&self) -> [Option<f32>; 4] {
        let radius = match &self.hd {
            Some(Hd::Authored(a)) => a.wheel_radius,
            Some(Hd::Imported(i)) => i.model.wheel_radius,
            None => None,
        };
        radius.map_or([None; 4], WheelRadius::each)
    }
    /// Set the HD wheel radii, written to an editor-made body's GLB or to an
    /// imported GLB's manifest override. Physics keeps the SD radii.
    pub fn set_hd_wheel_radii(&mut self, each: [Option<f32>; 4]) -> Result<()> {
        let mut radius = WheelRadius::from_each(each);
        if let Some(radius) = radius {
            radius.validate("HD wheel radius")?;
        }
        match &mut self.hd {
            Some(Hd::Authored(a)) => a.wheel_radius = radius,
            Some(Hd::Imported(i)) => {
                // No override would restore the GLB's own radii, not the SD ones.
                if radius.is_none() && i.source_styles.wheel_radius.is_some() {
                    radius = WheelRadius::from_each(std::array::from_fn(|w| {
                        Some(record::wheel(&self.record, w).radius).filter(|&r| r > 0.)
                    }));
                    ensure!(radius.is_some(), "This car has no SD wheels");
                }
                if i.model.wheel_radius != radius {
                    let overrides = Overrides {
                        wheel_radius: radius,
                        ..i.overrides.clone()
                    };
                    *i = i.with_overrides(overrides)?;
                }
            }
            None => bail!("Create or attach an HD body to set HD wheel radii"),
        }
        Ok(())
    }
    /// Use the imported GLB's own HD wheel radii again.
    pub fn reset_hd_wheel_radii(&mut self) -> Result<()> {
        match &mut self.hd {
            Some(Hd::Authored(a)) => a.wheel_radius = None,
            Some(Hd::Imported(i)) => {
                let overrides = Overrides {
                    wheel_radius: None,
                    ..i.overrides.clone()
                };
                *i = i.with_overrides(overrides)?;
            }
            None => {}
        }
        Ok(())
    }
    /// HD standard cylinder widths per record wheel; `None` draws that wheel
    /// as wide as its drawn radius.
    pub fn hd_wheel_widths(&self) -> [Option<f32>; 4] {
        let width = match &self.hd {
            Some(Hd::Authored(a)) => a.wheel_width,
            Some(Hd::Imported(i)) => i.model.wheel_width,
            None => None,
        };
        width.map_or([None; 4], WheelWidth::each)
    }
    /// Set the HD standard cylinder widths, written as the radii are.
    pub fn set_hd_wheel_widths(&mut self, each: [Option<f32>; 4]) -> Result<()> {
        let mut width = WheelWidth::from_each(each);
        if let Some(width) = width {
            width.validate("HD wheel width")?;
        }
        let radii = self.hd_wheel_radii();
        match &mut self.hd {
            Some(Hd::Authored(a)) => a.wheel_width = width,
            Some(Hd::Imported(i)) => {
                // No override would restore the GLB's own widths, not the
                // default of each wheel's drawn radius.
                if width.is_none() && i.source_styles.wheel_width.is_some() {
                    width = WheelWidth::from_each(std::array::from_fn(|w| {
                        let sd = record::wheel(&self.record, w).radius;
                        (sd > 0.).then(|| radii[w].unwrap_or(sd))
                    }));
                    ensure!(width.is_some(), "This car has no SD wheels");
                }
                if i.model.wheel_width != width {
                    let overrides = Overrides {
                        wheel_width: width,
                        ..i.overrides.clone()
                    };
                    *i = i.with_overrides(overrides)?;
                }
            }
            None => bail!("Create or attach an HD body to set HD wheel widths"),
        }
        Ok(())
    }
    /// Use the imported GLB's own HD wheel widths again.
    pub fn reset_hd_wheel_widths(&mut self) -> Result<()> {
        match &mut self.hd {
            Some(Hd::Authored(a)) => a.wheel_width = None,
            Some(Hd::Imported(i)) => {
                let overrides = Overrides {
                    wheel_width: None,
                    ..i.overrides.clone()
                };
                *i = i.with_overrides(overrides)?;
            }
            None => {}
        }
        Ok(())
    }
    /// The rim the HD model draws on standard cylinder wheels, if any.
    pub fn hd_wheel_rim(&self) -> Option<WheelRim> {
        match &self.hd {
            Some(Hd::Authored(a)) => a.wheel_rim,
            Some(Hd::Imported(i)) => i.model.wheel_rim,
            None => None,
        }
    }
    /// Set or remove the standard cylinder rim, written to an editor-made
    /// body's GLB or to an imported GLB's manifest override.
    pub fn set_hd_wheel_rim(&mut self, rim: Option<WheelRim>) -> Result<()> {
        let rim = rim.and_then(WheelRim::shown);
        if let Some(rim) = rim {
            rim.validate()?;
        }
        match &mut self.hd {
            Some(Hd::Authored(a)) => a.wheel_rim = rim,
            Some(Hd::Imported(i)) => {
                if i.model.wheel_rim != rim {
                    // A GLB rim needs an explicit none to take it away.
                    let glb = i.source_styles.wheel_rim.and_then(WheelRim::shown);
                    let wheel_rim = match rim {
                        None if glb.is_some() => Some(WheelRim {
                            style: RimStyle::None,
                            ..WheelRim::default()
                        }),
                        rim => rim,
                    };
                    let overrides = Overrides {
                        wheel_rim,
                        ..i.overrides.clone()
                    };
                    *i = i.with_overrides(overrides)?;
                }
            }
            None => bail!("Create or attach an HD body to set an HD rim"),
        }
        Ok(())
    }
    /// Use the imported GLB's own rim (or none) again.
    pub fn reset_hd_wheel_rim(&mut self) -> Result<()> {
        match &mut self.hd {
            Some(Hd::Authored(a)) => a.wheel_rim = None,
            Some(Hd::Imported(i)) => {
                let overrides = Overrides {
                    wheel_rim: None,
                    ..i.overrides.clone()
                };
                *i = i.with_overrides(overrides)?;
            }
            None => {}
        }
        Ok(())
    }
    /// Presentation model for previews.
    pub fn hd_model(&self) -> Option<Arc<Model>> {
        match &self.hd {
            Some(Hd::Authored(a)) => glb::authored_model(a).ok().map(Arc::new),
            Some(Hd::Imported(i)) => Some(i.model.clone()),
            None => None,
        }
    }
}

/// Unknown bytes after the records/HD extension, kept with one car.
#[derive(Clone, Debug, PartialEq)]
pub struct Trailer {
    pub owner: u64,
    pub bytes: Arc<[u8]>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Document {
    pub cars: Vec<Car>,
    pub trailer: Option<Trailer>,
}
impl Document {
    pub fn new() -> Result<Self> {
        Ok(Self {
            cars: vec![Car::new(record::blank("Car 1")?)],
            trailer: None,
        })
    }
    pub fn index_of(&self, id: u64) -> Option<usize> {
        self.cars.iter().position(|c| c.id == id)
    }
    pub fn car(&self, id: u64) -> Option<&Car> {
        self.cars.iter().find(|c| c.id == id)
    }
    pub fn car_mut(&mut self, id: u64) -> Option<&mut Car> {
        self.cars.iter_mut().find(|c| c.id == id)
    }
    /// Move cars before `before` (or to the end), keeping their relative order.
    pub fn move_cars(&mut self, ids: &[u64], before: Option<u64>) {
        let (moving, mut rest): (Vec<_>, Vec<_>) =
            self.cars.drain(..).partition(|c| ids.contains(&c.id));
        let at = before
            .and_then(|id| rest.iter().position(|c| c.id == id))
            .unwrap_or(rest.len());
        rest.splice(at..at, moving);
        self.cars = rest;
    }
    pub fn delete_cars(&mut self, ids: &[u64]) -> Result<()> {
        ensure!(
            self.cars.iter().any(|c| !ids.contains(&c.id)),
            "A pack needs at least one car"
        );
        self.cars.retain(|c| !ids.contains(&c.id));
        Ok(())
    }
    pub fn insert_cars(&mut self, at: usize, cars: Vec<Car>) -> Result<()> {
        ensure!(
            self.cars.len() + cars.len() <= MAX_CARS,
            "A pack has at most {MAX_CARS} cars"
        );
        let at = at.min(self.cars.len());
        self.cars.splice(at..at, cars);
        Ok(())
    }
}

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
    pub fn saved(&self) -> Option<&Document> {
        self.saved.as_ref()
    }
    pub fn dirty(&self) -> bool {
        self.saved.as_ref() != Some(&self.document)
    }
    pub fn mark_saved(&mut self) {
        self.saved = Some(self.document.clone());
    }
    /// Record `before` as one undo step if the document changed.
    pub fn commit(&mut self, before: Document) {
        if self.document != before {
            self.undo.push(before);
            if self.undo.len() > HISTORY_LIMIT {
                self.undo.remove(0);
            }
            self.redo.clear();
        }
    }
    /// Apply an edit as one undo step; failed edits leave the document unchanged.
    pub fn edit<T>(&mut self, f: impl FnOnce(&mut Document) -> Result<T>) -> Result<T> {
        let before = self.document.clone();
        match f(&mut self.document) {
            Ok(value) => {
                self.commit(before);
                Ok(value)
            }
            Err(error) => {
                self.document = before;
                Err(error)
            }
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
