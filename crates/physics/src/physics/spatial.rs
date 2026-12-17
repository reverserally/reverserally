//! Derived broad phase for the native scenery dispatch envelopes.
//!
//! These radii are the outer X/Z guards in both generated dispatchers, not
//! visual bounds. They include long/tilted objects and all native contact
//! margins. Indexing that whole envelope also preserves guard-only scratch
//! writes (notably the axis inherited by cactus contacts). Height is unbounded.
use super::{math::V3, records::ObjectRecord};
use std::{
    cell::RefCell,
    collections::HashMap,
    ops::{Deref, DerefMut},
    sync::{Arc, Weak},
};

const CELL: f64 = 8.;
const MAX_CELLS: i64 = 256;
const CLEARANCE_RADIUS: f32 = 8.;
const CLEARANCE_CACHE_CELLS: usize = 1024;
const CLEARANCE_CACHE_ENTRIES: usize = 256 * 1024;

/// Cell lists shared by nearby clearance queries; see `Objects::clearance_region`.
/// Borrowing the objects keeps record edits from replacing the index meanwhile.
pub(crate) struct ClearanceRegion<'a>(Option<RegionCells<'a>>);
struct RegionCells<'a> {
    index: &'a Arc<Index>,
    low: [i32; 2],
    size: [i32; 2],
    // Unvisited, empty or the indexed list for each cell in the region.
    cells: Vec<Option<Option<&'a [usize]>>>,
}

#[derive(Default)]
struct ClearanceCache {
    // A weak reference prevents pointer reuse without retaining an old world.
    index: Weak<Index>,
    cells: HashMap<[i32; 3], Vec<usize>>,
}
thread_local! {
    // Forecast workers share immutable indices, but do not contend on a lock.
    static CLEARANCE_CACHE: RefCell<ClearanceCache> = RefCell::default();
}
fn radius(kind: u8) -> Option<f64> {
    if let Some(spec) = crate::gr2_objects::get(kind) {
        return Some(f64::from(spec.radius()));
    }
    Some(f64::from(match kind {
        1 | 2 | 23 | 29 | 31 => 3_f32,
        3 | 34 => 2.,
        4 | 5 => 4.,
        6 => 2.5,
        7 | 8 => 0.15,
        9 | 32 => 1.5,
        10 | 24 => 0.7,
        11 => 2.25,
        12 => 6.5,
        13 | 27 | 28 => 8.5,
        14 => 9.5,
        15 => 5.5,
        16 => 4.3,
        17 | 18 => 21.,
        19 | 20 => 5.,
        21 => 1.7,
        22 => 9.4,
        25 | 36 => 2.8,
        26 => 0.2,
        30 => 20.5,
        35 => 1.,
        _ => return None,
    }))
}

fn object_radius(o: &ObjectRecord) -> Option<f64> {
    if o.raw[0] == super::gr2_cones::KIND {
        // The tip can swing more than a metre from the base.
        return Some(1.3);
    }
    let base = radius(o.raw[0])?;
    if o.raw[2] != 1 || !crate::gr1_objects::changes_shape(o.raw[0], o.raw[1]) {
        return Some(base);
    }
    let scale = crate::gr1_objects::scale(o.raw[0], o.raw[1])
        .into_iter()
        .fold(1f32, f32::max);
    let extra = crate::gr1_objects::colliders(o.raw[0], o.raw[1])
        .iter()
        .map(|b| {
            (0..3)
                .map(|i| f64::from(b.min[i].abs().max(b.max[i].abs())).powi(2))
                .sum::<f64>()
                .sqrt()
        })
        .fold(base * f64::from(scale), f64::max);
    Some(extra)
}

/// Horizontal circle around the solid parts that AI clearance tests for an
/// upright box with a unit frame. Point families, tilted or scaled frames and
/// parts the narrow phase never tests have no reach; they keep the full test.
fn reach(o: &ObjectRecord) -> Option<[f32; 3]> {
    let axis = o.vec(16);
    if matches!(o.raw[0], 7..=10 | 24 | 26 | 172)
        || axis[1] != 0.
        || (axis[0].hypot(axis[2]) - 1.).abs() > 0.0001
    {
        return None;
    }
    if crate::gr2_objects::get(o.raw[0])
        .is_some_and(|s| crate::gr2_objects::round::solid(s.source, o.raw[1]).is_some())
    {
        return None;
    }
    let parts = if o.raw[2] == 1 {
        crate::gr1_objects::colliders(o.raw[0], o.raw[1])
    } else {
        crate::gr2_objects::get(o.raw[0])?
            .styles
            .get(usize::from(o.raw[1]))?
            .colliders()
    };
    let first = parts.first()?;
    let (mut low, mut high) = ([first.min[0], first.min[2]], [first.max[0], first.max[2]]);
    for part in parts {
        for (i, axis) in [0, 2].into_iter().enumerate() {
            low[i] = low[i].min(part.min[axis]);
            high[i] = high[i].max(part.max[axis]);
        }
    }
    let center = crate::gr2_objects::point(
        [(low[0] + high[0]) * 0.5, 0., (low[1] + high[1]) * 0.5],
        o.vec(4),
        axis,
    );
    let radius = ((high[0] - low[0]) * 0.5).hypot((high[1] - low[1]) * 0.5);
    (center.iter().all(|v| v.is_finite()) && radius.is_finite())
        .then_some([center[0], center[2], radius])
}

#[derive(Clone, Copy, Debug)]
struct Bounds {
    low: [f64; 2],
    high: [f64; 2],
}
impl Bounds {
    fn around(position: V3, radius: f64) -> Self {
        let center = [f64::from(position[0]), f64::from(position[2])];
        // Outward padding covers the original f32 addition/subtraction and
        // squared-distance rounding, including large off-terrain coordinates.
        let margin = (1. + center[0].abs().max(center[1].abs()) + radius.abs()) * 1e-6;
        let extent = radius.abs() + margin;
        Self {
            low: center.map(|p| p - extent),
            high: center.map(|p| p + extent),
        }
    }
    fn overlaps(self, other: Self) -> bool {
        if self.low.iter().chain(&self.high).any(|p| !p.is_finite()) {
            return true;
        }
        (0..2).all(|i| self.low[i] <= other.high[i] && self.high[i] >= other.low[i])
    }
    fn cells(self) -> Option<([i32; 2], [i32; 2])> {
        if self
            .low
            .iter()
            .chain(&self.high)
            .any(|p| !p.is_finite() || p.abs() > 1e8)
        {
            return None;
        }
        let low = self.low.map(|p| (p / CELL).floor() as i32);
        let high = self.high.map(|p| (p / CELL).floor() as i32);
        let count = (i64::from(high[0]) - i64::from(low[0]) + 1)
            * (i64::from(high[1]) - i64::from(low[1]) + 1);
        (count <= MAX_CELLS).then_some((low, high))
    }
}

#[cfg(test)]
pub(super) mod tests;

/// Cheap rejection for frames whose clearance extends outside native guards.
/// Keep the local transform, including non-unit axes, used by the exact test.
#[derive(Debug)]
struct ClearanceEnvelope {
    origin: V3,
    axes: [V3; 3],
    bounds: crate::gr2_objects::Bounds,
}
impl ClearanceEnvelope {
    fn new(object: &ObjectRecord) -> Option<Self> {
        let kind = object.raw[0];
        let point = match kind {
            10 | 172 | 24 => Some((0.7, 0.)),
            9 => Some((1.5, -0.8)),
            8 => Some((0.15, 0.)),
            7 if object.raw[2] == 1 => Some((0.15, 0.)),
            26 => Some((0.2, 0.)),
            _ => None,
        };
        let (axes, parts) = if let Some((radius, vertical)) = point {
            let mut origin = object.vec(4);
            origin[1] += vertical;
            return Some(Self {
                origin,
                axes: [[1., 0., 0.], [0., 1., 0.], [0., 0., 1.]],
                bounds: crate::gr2_objects::Bounds {
                    min: [-radius; 3],
                    max: [radius; 3],
                },
            });
        } else {
            let parts = if object.raw[2] == 1 {
                crate::gr1_objects::colliders(kind, object.raw[1])
            } else {
                crate::gr2_objects::get(kind)?.styles[object.raw[1] as usize].colliders()
            };
            let axes = std::array::from_fn(|i| {
                let mut unit = [0.; 3];
                unit[i] = 1.;
                crate::gr2_objects::vector(unit, object.vec(16))
            });
            (axes, parts)
        };
        if let Some(solid) = crate::gr2_objects::get(kind)
            .and_then(|s| crate::gr2_objects::round::solid(s.source, object.raw[1]))
        {
            return Some(Self {
                origin: object.vec(4),
                axes,
                bounds: solid.bounds,
            });
        }
        let mut bounds = *parts.first()?;
        for part in &parts[1..] {
            for i in 0..3 {
                bounds.min[i] = bounds.min[i].min(part.min[i]);
                bounds.max[i] = bounds.max[i].max(part.max[i]);
            }
        }
        Some(Self {
            origin: object.vec(4),
            axes,
            bounds,
        })
    }
    fn overlaps(&self, position: V3, radius: f32, half_extent: f32) -> bool {
        #[cfg(test)]
        tests::CLEARANCE_CHECKS.set(tests::CLEARANCE_CHECKS.get() + 1);
        let p: V3 = std::array::from_fn(|i| position[i] - self.origin[i]);
        for (i, axis) in self.axes.iter().enumerate() {
            let local = p[0] * axis[0] + p[1] * axis[1] + p[2] * axis[2];
            // Exact clearance expands local X/Z by the horizontal footprint
            // projections plus 0.6 m, and local Y by the car's half height.
            let padding = if i == 1 {
                radius + 0.6
            } else {
                radius * (axis[0].abs() + axis[2].abs()) + 0.6
            } + half_extent * axis.iter().map(|v| v.abs()).sum::<f32>();
            let rounding = (1.
                + local.abs()
                + padding
                + self.bounds.min[i].abs().max(self.bounds.max[i].abs()))
                * 1e-5;
            if local < self.bounds.min[i] - padding - rounding
                || local > self.bounds.max[i] + padding + rounding
            {
                return false;
            }
        }
        true
    }
}

#[derive(Debug)]
struct Index {
    cells: HashMap<[i32; 2], Vec<usize>>,
    bounds: Vec<Option<Bounds>>,
    moving: Vec<usize>,
    bollards: Vec<usize>,
    scene_objects: Vec<usize>,
    global: Vec<usize>,
    clearance_unbounded: Vec<(usize, Option<ClearanceEnvelope>)>,
    /// Horizontal centre and radius enclosing the solid parts of static,
    /// upright unit-frame boxes. Other objects keep the full narrow phase.
    reach: Vec<Option<[f32; 3]>>,
}
impl Index {
    fn clearance_entries(&self, position: V3, radius: f32, half_extent: f32) -> Vec<usize> {
        self.clearance_unbounded
            .iter()
            .enumerate()
            .filter_map(|(entry, (id, envelope))| {
                (*id >= 6
                    && envelope
                        .as_ref()
                        .is_none_or(|e| e.overlaps(position, radius, half_extent)))
                .then_some(entry)
            })
            .collect()
    }
    fn extend_clearance(self: &Arc<Self>, position: V3, radius: f32, result: &mut Vec<usize>) {
        if !(0. ..=CLEARANCE_RADIUS).contains(&radius)
            || position.iter().any(|p| !p.is_finite() || p.abs() > 1e8)
        {
            result.extend(
                self.clearance_entries(position, radius, 0.)
                    .into_iter()
                    .map(|entry| self.clearance_unbounded[entry].0),
            );
            return;
        }
        let cell = position.map(|p| (f64::from(p) / CELL).floor() as i32);
        CLEARANCE_CACHE.with_borrow_mut(|cache| {
            if cache.index.as_ptr() != Arc::as_ptr(self) {
                cache.index = Arc::downgrade(self);
                cache.cells.clear();
            }
            // Bound retained IDs as well as cells, even when every placement
            // has a degenerate frame and belongs to every shortlist.
            let cell_limit = CLEARANCE_CACHE_CELLS
                .min((CLEARANCE_CACHE_ENTRIES / self.clearance_unbounded.len().max(1)).max(1));
            if cache.cells.len() == cell_limit && !cache.cells.contains_key(&cell) {
                cache.cells.clear();
            }
            let ids = cache.cells.entry(cell).or_insert_with(|| {
                let center = cell.map(|i| ((f64::from(i) + 0.5) * CELL) as f32);
                // Cover every query center in this cube, including f32 rounding
                // at distant coordinates, and every supported query radius.
                let half_extent = CELL as f32 * 0.5
                    + center.iter().map(|p| p.abs()).fold(1f32, f32::max) * f32::EPSILON;
                self.clearance_entries(center, CLEARANCE_RADIUS, half_extent)
            });
            result.extend(ids.iter().filter_map(|&entry| {
                let (id, envelope) = &self.clearance_unbounded[entry];
                envelope
                    .as_ref()
                    .is_none_or(|e| e.overlaps(position, radius, 0.))
                    .then_some(*id)
            }));
        });
    }
    fn new(records: &super::paged::Paged<ObjectRecord, 64>) -> Self {
        let mut index = Self {
            cells: HashMap::new(),
            bounds: vec![None; records.len()],
            moving: Vec::new(),
            bollards: Vec::new(),
            scene_objects: Vec::new(),
            global: Vec::new(),
            clearance_unbounded: Vec::new(),
            reach: vec![None; records.len()],
        };
        for (id, object) in records.iter().enumerate().filter(|(_, o)| o.raw[0] != 0) {
            if matches!(object.raw[0], 36 | 174 | 178) {
                index.scene_objects.push(id);
            }
            if object.raw[0] == super::bollards::KIND {
                index.bollards.push(id);
            }
            // AI clearance transforms whole boxes, unlike native dispatch's
            // radius guards. Keep tilted/non-unit frames in its fallback list.
            let axis = object.vec(16);
            // Recovery also checks three points up a person's body. Those
            // extend beyond the native dispatch radius when tilted, so keep
            // tilted people in the exact fallback. Upright bodies stay within
            // the native radius. Sunk tyres use point clearance regardless of
            // their visual axis, so they also retain their indexed envelope.
            if (object.raw[0] == 32 && axis[1] != 0.)
                || ((crate::gr2_objects::get(object.raw[0]).is_some() || object.raw[2] == 1)
                    && !matches!(object.raw[0], 172 | 174)
                    && (axis[1] != 0. || (axis[0].hypot(axis[2]) - 1.).abs() > 0.0001))
            {
                index
                    .clearance_unbounded
                    .push((id, ClearanceEnvelope::new(object)));
            }
            // Movable entries are read at their current position on every query.
            // A small separate list avoids stale cells and static-index rebuilds
            // during the original per-car cone movement/contact cadence.
            if object.raw[28] == 1 || matches!(object.raw[0], 36 | 174) {
                index.moving.push(id);
                continue;
            }
            index.reach[id] = reach(object);
            let Some(radius) = object_radius(object) else {
                index.global.push(id);
                continue;
            };
            let bounds = Bounds::around(object.vec(4), radius);
            let Some((low, high)) = bounds.cells() else {
                index.global.push(id);
                continue;
            };
            index.bounds[id] = Some(bounds);
            for x in low[0]..=high[0] {
                for z in low[1]..=high[1] {
                    index.cells.entry([x, z]).or_default().push(id);
                }
            }
        }
        index
    }
}

/// Record ownership invalidates derived static bounds on any external edit.
/// World clones share the immutable index; it is never serialized or observed.
#[derive(Clone, Debug, Default)]
pub struct Objects {
    records: super::paged::Paged<ObjectRecord, 64>,
    index: Option<Arc<Index>>,
    /// Tests set this to check the index against a full scan; only the
    /// engine's session tests need it outside this crate. The game never sets it.
    #[doc(hidden)]
    pub exhaustive: bool,
    #[cfg(test)]
    pub(super) clearance_exhaustive: bool,
}
impl Objects {
    /// Same records; the shared index is derived from them.
    pub(crate) fn same_records(&self, other: &Self) -> bool {
        self.records == other.records
    }
    /// Pre-indexed scene-visible dynamic objects (hay bales, flexible bollards,
    /// movable cones) when the static index is warmed; `None` falls back to a scan.
    pub fn scene_indices(&self) -> Option<&[usize]> {
        self.index.as_deref().map(|i| i.scene_objects.as_slice())
    }
}
impl From<Vec<ObjectRecord>> for Objects {
    fn from(records: Vec<ObjectRecord>) -> Self {
        Self {
            records: records.into(),
            ..Self::default()
        }
    }
}
impl Deref for Objects {
    type Target = super::paged::Paged<ObjectRecord, 64>;
    fn deref(&self) -> &Self::Target {
        &self.records
    }
}
impl DerefMut for Objects {
    fn deref_mut(&mut self) -> &mut Self::Target {
        self.index = None;
        &mut self.records
    }
}
impl Objects {
    pub(super) fn exhaustive(&self) -> bool {
        self.exhaustive
    }
    fn index(&mut self) -> &Index {
        self.index
            .get_or_insert_with(|| Arc::new(Index::new(&self.records)))
    }
    /// Native contact code only changes velocity/active bytes and movable
    /// positions. All other callers use DerefMut and invalidate static bounds.
    pub(super) fn contact_records(&mut self) -> &mut super::paged::Paged<ObjectRecord, 64> {
        &mut self.records
    }
    pub(super) fn bollards(&mut self) -> Vec<usize> {
        self.index().bollards.clone()
    }
    pub(super) fn moving(&mut self) -> Vec<usize> {
        if self.exhaustive() {
            return (6..self.len()).collect();
        }
        self.index().moving.clone()
    }
    pub(super) fn candidates(
        &mut self,
        position: V3,
        query_radius: f32,
        first: usize,
    ) -> Vec<usize> {
        self.index();
        self.candidates_cached(position, query_radius, first)
    }
    /// Read-only broad phase for AI forecasts. Native contact dispatch warms
    /// the shared index; construction and invalidated records fall back to the
    /// full ordered list rather than mutating or trusting stale bounds.
    fn candidates_cached(&self, position: V3, query_radius: f32, first: usize) -> Vec<usize> {
        if self.exhaustive() {
            return (first..self.len()).collect();
        }
        let Some(index) = &self.index else {
            return (first..self.len()).collect();
        };
        let query = Bounds::around(position, f64::from(query_radius));
        let Some((low, high)) = query.cells() else {
            return (first..self.len()).collect();
        };
        let mut result = Vec::new();
        for x in low[0]..=high[0] {
            for z in low[1]..=high[1] {
                if let Some(ids) = index.cells.get(&[x, z]) {
                    result.extend(
                        ids.iter()
                            .copied()
                            .filter(|&id| id >= first && index.bounds[id].unwrap().overlaps(query)),
                    );
                }
            }
        }
        result.extend(index.global.iter().copied().filter(|&id| id >= first));
        let moving = index.moving.clone();
        result.extend(moving.into_iter().filter(|&id| {
            id >= first
                && object_radius(&self.records[id])
                    .is_none_or(|r| Bounds::around(self.records[id].vec(4), r).overlaps(query))
        }));
        result.sort_unstable();
        result.dedup();
        result
    }
    /// Cell lists for a group of nearby clearance queries, such as the
    /// footprints along one short path. Overlapping queries share cells, so
    /// each list is looked up at most once instead of once per query.
    pub(super) fn clearance_region(
        &self,
        queries: impl IntoIterator<Item = (V3, f32)>,
    ) -> ClearanceRegion<'_> {
        ClearanceRegion(self.region(queries))
    }
    fn region(&self, queries: impl IntoIterator<Item = (V3, f32)>) -> Option<RegionCells<'_>> {
        #[cfg(test)]
        if self.clearance_exhaustive {
            return None;
        }
        if self.exhaustive() {
            return None;
        }
        let index = self.index.as_ref()?;
        let mut range: Option<([i32; 2], [i32; 2])> = None;
        for (position, radius) in queries {
            // A query without cells uses the complete list on its own path.
            let (low, high) = Bounds::around(position, f64::from(radius)).cells()?;
            range = Some(range.map_or((low, high), |(l, h)| {
                (
                    std::array::from_fn(|i| l[i].min(low[i])),
                    std::array::from_fn(|i| h[i].max(high[i])),
                )
            }));
        }
        let (low, high) = range?;
        let size = [0, 1].map(|i| i64::from(high[i]) - i64::from(low[i]) + 1);
        if size[0] * size[1] > MAX_CELLS {
            return None;
        }
        Some(RegionCells {
            index,
            low,
            size: size.map(|s| s as i32),
            cells: vec![None; (size[0] * size[1]) as usize],
        })
    }
    /// The same sorted list as `clearance_candidates`, scanning the same cells
    /// with the same filter. Queries outside the region use their own lookup.
    pub(super) fn clearance_candidates_in(
        &self,
        region: &mut ClearanceRegion<'_>,
        position: V3,
        radius: f32,
        result: &mut Vec<usize>,
    ) {
        result.clear();
        #[cfg(test)]
        if self.clearance_exhaustive {
            result.extend(self.clearance_candidates(position, radius));
            return;
        }
        let query = Bounds::around(position, f64::from(radius));
        let cells = query.cells();
        let Some((region, (low, high))) =
            region
                .0
                .as_mut()
                .zip(cells)
                .filter(|(region, (low, high))| {
                    !self.exhaustive()
                        && self
                            .index
                            .as_ref()
                            .is_some_and(|own| Arc::ptr_eq(own, region.index))
                        && (0..2).all(|i| {
                            low[i] >= region.low[i] && high[i] < region.low[i] + region.size[i]
                        })
                })
        else {
            result.extend(self.clearance_candidates(position, radius));
            return;
        };
        let index = region.index;
        for x in low[0]..=high[0] {
            for z in low[1]..=high[1] {
                let slot = (x - region.low[0]) * region.size[1] + z - region.low[1];
                let ids = *region.cells[slot as usize]
                    .get_or_insert_with(|| index.cells.get(&[x, z]).map(Vec::as_slice));
                if let Some(ids) = ids {
                    result.extend(
                        ids.iter()
                            .copied()
                            .filter(|&id| id >= 6 && index.bounds[id].unwrap().overlaps(query)),
                    );
                }
            }
        }
        // Continue exactly as candidates_cached and clearance_candidates do.
        result.extend(index.global.iter().copied().filter(|&id| id >= 6));
        result.extend(index.moving.iter().copied().filter(|&id| {
            id >= 6
                && object_radius(&self.records[id])
                    .is_none_or(|r| Bounds::around(self.records[id].vec(4), r).overlaps(query))
        }));
        result.sort_unstable();
        result.dedup();
        if !index.clearance_unbounded.is_empty() || !index.moving.is_empty() {
            index.extend_clearance(position, radius, result);
            result.extend(index.moving.iter().copied().filter(|&id| id >= 6));
            result.sort_unstable();
            result.dedup();
        }
    }
    pub(super) fn clearance_candidates(&self, position: V3, radius: f32) -> Vec<usize> {
        #[cfg(test)]
        if self.clearance_exhaustive {
            return (6..self.len()).collect();
        }
        let mut result = self.candidates_cached(position, radius, 6);
        if let Some(index) = &self.index
            && (!index.clearance_unbounded.is_empty() || !index.moving.is_empty())
        {
            index.extend_clearance(position, radius, &mut result);
            result.extend(index.moving.iter().copied().filter(|&id| id >= 6));
            result.sort_unstable();
            result.dedup();
        }
        result
    }
    /// Horizontal reach of a static object's solid parts from the current
    /// index: centre x, centre z and radius. None requires the full test.
    pub(super) fn clearance_reach(&self, id: usize) -> Option<[f32; 3]> {
        #[cfg(test)]
        if self.clearance_exhaustive {
            return None;
        }
        self.index.as_ref()?.reach.get(id).copied().flatten()
    }
    pub(super) fn clearance_axes(&self, id: usize) -> Option<[V3; 3]> {
        #[cfg(test)]
        if self.clearance_exhaustive {
            return None;
        }
        let entries = &self.index.as_ref()?.clearance_unbounded;
        let i = entries.binary_search_by_key(&id, |entry| entry.0).ok()?;
        entries[i].1.as_ref().map(|envelope| envelope.axes)
    }
}
