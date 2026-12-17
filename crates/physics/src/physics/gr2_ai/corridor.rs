//! Fixed authored boundaries, independent of the adjustable reference path.
use super::Sample;
use crate::physics::records::Vehicle;
use serde::Serialize;
use smallvec::SmallVec;

pub type Point = [f32; 2];
// Eight projected box vertices need at most sixteen temporary hull entries.
pub type Footprint = SmallVec<[Point; 16]>;
fn sub(a: Point, b: Point) -> Point {
    [a[0] - b[0], a[1] - b[1]]
}
fn dot(a: Point, b: Point) -> f32 {
    a[0] * b[0] + a[1] * b[1]
}
fn cross(a: Point, b: Point) -> f32 {
    a[0] * b[1] - a[1] * b[0]
}
#[inline]
pub(super) fn norm(a: Point) -> f32 {
    // glibc's finite hypotf path uses double products and a double sqrt.
    // Inline the same arithmetic for the many tiny GR2 geometry queries.
    // Keep other libm implementations and non-finite handling unchanged.
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    if a[0].is_finite() && a[1].is_finite() {
        let [x, y] = a.map(f64::from);
        return (x * x + y * y).sqrt() as f32;
    }
    a[0].hypot(a[1])
}
pub fn interpolate(a: Point, b: Point, t: f32) -> Point {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]
}
fn projection(p: Point, a: Point, b: Point) -> (Point, f32) {
    let d = sub(b, a);
    let t = (dot(sub(p, a), d) / dot(d, d).max(1e-8)).clamp(0., 1.);
    (interpolate(a, b, t), t)
}

fn closer_distance(p: Point, start: Point, end: Point, nearest: f32) -> f32 {
    // Bound rounded interpolation, including t=1, to preserve original bits.
    let endpoint = interpolate(start, end, 1.);
    if (0..2).any(|axis| {
        start[axis].min(endpoint[axis]) - p[axis] >= nearest
            || p[axis] - start[axis].max(endpoint[axis]) >= nearest
    }) {
        return nearest;
    }
    let (q, _) = projection(p, start, end);
    let delta = sub(p, q);
    if delta[0].abs() < nearest && delta[1].abs() < nearest {
        nearest.min(norm(delta))
    } else {
        nearest
    }
}

fn winding_edge(p: Point, a: Point, b: Point) -> i32 {
    let side = cross(sub(b, a), sub(p, a));
    if a[1] <= p[1] && b[1] > p[1] && side > 0. {
        1
    } else if a[1] > p[1] && b[1] <= p[1] && side < 0. {
        -1
    } else {
        0
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct Section {
    pub center: Point,
    pub left: Point,
    pub right: Point,
    pub distance: f32,
}
#[derive(Clone, Debug, Serialize)]
pub struct Corridor {
    pub closed: bool,
    pub sections: Vec<Section>,
    pub length: f32,
}
impl Corridor {
    pub fn new(samples: &[Sample], length: f32) -> Self {
        Self::with_topology(samples, length, true)
    }
    pub fn with_topology(samples: &[Sample], length: f32, closed: bool) -> Self {
        Self {
            closed,
            sections: samples
                .iter()
                .map(|s| Section {
                    center: s.position,
                    left: [
                        s.position[0] + s.tangent[1] * s.left,
                        s.position[1] - s.tangent[0] * s.left,
                    ],
                    right: [
                        s.position[0] + s.tangent[1] * s.right,
                        s.position[1] - s.tangent[0] * s.right,
                    ],
                    distance: s.distance,
                })
                .collect(),
            length,
        }
    }
    fn nearby(&self, hint: usize) -> impl Iterator<Item = usize> + Clone + '_ {
        let hint = if self.closed {
            hint
        } else {
            hint.min(self.sections.len() - 2)
        };
        let origin = self.sections[hint].distance;
        let n = self.sections.len();
        let mut first = hint;
        let mut count = 1;
        while count < n {
            if !self.closed && first == 0 {
                break;
            }
            let previous = if first == 0 { n - 1 } else { first - 1 };
            if super::wrap_route_delta(origin - self.sections[previous].distance, self.length) > 16.
            {
                break;
            }
            first = previous;
            count += 1;
        }
        let mut last = hint;
        while count < n {
            if !self.closed && last + 2 >= n {
                break;
            }
            let next = self.next(last);
            if super::wrap_route_delta(self.sections[next].distance - origin, self.length) > 16. {
                break;
            }
            last = next;
            count += 1;
        }
        // Consecutive local strip, including the start/finish seam. Never join
        // spatially close sections from a different branch of a crossing.
        (first..n).chain(0..first).take(count)
    }
    fn next(&self, index: usize) -> usize {
        if index + 1 == self.sections.len() {
            0
        } else {
            index + 1
        }
    }
    /// Signed distance to the two local boundary polylines; positive is inside.
    pub fn point_clearance(&self, p: Point, hint: usize) -> f32 {
        self.point_clearance_capped(p, f32::INFINITY, self.nearby(hint))
    }
    fn point_clearance_capped(
        &self,
        p: Point,
        ceiling: f32,
        nearby: impl Iterator<Item = usize> + Clone,
    ) -> f32 {
        let mut nearest = ceiling;
        let mut winding = 0;
        let mut first = None;
        let mut end = None;
        for i in nearby.clone() {
            let last = self.next(i);
            let mut a = self.sections[i].clone();
            let mut b = self.sections[last].clone();
            // Open endpoints connect to the approach/rejoin, not a wall across
            // the lane. Extend only their side edges for whole-body clearance.
            if !self.closed {
                let delta = sub(b.center, a.center);
                let extension = delta.map(|v| v * 16. / norm(delta).max(0.001));
                if i == 0 {
                    for (d, offset) in extension.iter().enumerate() {
                        a.left[d] -= offset;
                        a.right[d] -= offset;
                    }
                }
                if last + 1 == self.sections.len() {
                    for (d, offset) in extension.iter().enumerate() {
                        b.left[d] += offset;
                        b.right[d] += offset;
                    }
                }
            }
            first.get_or_insert((a.left, a.right));
            end = Some((b.left, b.right));
            winding += winding_edge(p, a.left, b.left) + winding_edge(p, b.right, a.right);
            for (start, end) in [(a.left, b.left), (a.right, b.right)] {
                nearest = closer_distance(p, start, end, nearest);
            }
        }
        let (left, right) = first.unwrap();
        let (end_left, end_right) = end.unwrap();
        winding += winding_edge(p, right, left) + winding_edge(p, end_left, end_right);
        if winding != 0 {
            nearest
        } else if ceiling.is_finite() && nearest == ceiling {
            // Outside distances still feed the braking response; only clamp
            // positive clearance, never the depth of an existing excursion.
            self.point_clearance_capped(p, f32::INFINITY, nearby)
        } else {
            -nearest
        }
    }
    /// True only when the convex body has no overlap with the authored racing
    /// corridor. Touching the boundary still counts as overlap. Route-local
    /// edges keep an unrelated branch at a crossover from masking an excursion.
    pub fn fully_outside(&self, footprint: &[Point], hint: usize) -> bool {
        debug_assert!(self.closed);
        let nearby = self.nearby(hint);
        if footprint
            .iter()
            .any(|&p| self.point_clearance_capped(p, f32::INFINITY, nearby.clone()) >= 0.)
        {
            return false;
        }
        // All corners can be outside while the body straddles a narrow strip
        // or overlaps a bend. Clip each boundary segment against the body too;
        // this also detects boundary vertices completely enclosed by the body.
        for i in nearby {
            let a = &self.sections[i];
            let b = &self.sections[self.next(i)];
            for (start, end) in [(a.left, b.left), (a.right, b.right)] {
                let mut enter = 0f32;
                let mut exit = 1f32;
                for j in 0..footprint.len() {
                    let origin = footprint[j];
                    let edge = sub(footprint[(j + 1) % footprint.len()], origin);
                    let from = cross(edge, sub(start, origin));
                    let to = cross(edge, sub(end, origin));
                    if from < 0. && to < 0. {
                        exit = -1.;
                        break;
                    }
                    if from < 0. {
                        enter = enter.max(from / (from - to));
                    } else if to < 0. {
                        exit = exit.min(from / (from - to));
                    }
                }
                if enter <= exit {
                    return false;
                }
            }
        }
        true
    }
    /// Check vertices AND boundary notches penetrating an edge of the convex hull.
    pub fn clearance(&self, footprint: &[Point], hint: usize) -> f32 {
        self.clearance_capped(footprint, hint, f32::INFINITY)
    }
    /// Driving reserve permits a shallow body overlap, while keeping the centre
    /// on the road. This is not the measured footprint clearance or track limits.
    /// The native forecast still checks actual scenery contacts separately.
    /// `strip` may hold the edges already selected for the measured body.
    pub(super) fn racing_reserve(
        &self,
        body: f32,
        center: Point,
        half_width: f32,
        hint: usize,
        ceiling: f32,
        strip: Option<&LocalStrip>,
    ) -> f32 {
        if body >= ceiling || half_width <= 0. {
            return body.min(ceiling);
        }
        let allowance = (half_width * 0.75).min(0.75);
        let nearby = self.nearby(hint);
        let center = match strip.filter(|s| s.covers(hint, center, ceiling)) {
            Some(strip) => strip.point(self, center, ceiling, nearby),
            None => self.point_clearance_capped(center, ceiling, nearby),
        };
        (body + allowance).min(center).min(ceiling)
    }
    /// Identical to clearance().min(ceiling), avoiding irrelevant long distances.
    pub(super) fn clearance_capped(&self, footprint: &[Point], hint: usize, ceiling: f32) -> f32 {
        self.clearance_local(footprint, hint, ceiling).0
    }

    /// `clearance_capped`, with the edges selected for its corners when the
    /// body needed exact corner distances on a closed strip.
    pub(super) fn clearance_local(
        &self,
        footprint: &[Point],
        hint: usize,
        ceiling: f32,
    ) -> (f32, Option<LocalStrip>) {
        debug_assert!(ceiling > 0.);
        // Every corner uses the same local road strip. Locate it once while
        // preserving its original order and exact distance boundaries.
        let nearby = self.nearby(hint);
        if !self.closed
            || footprint.is_empty()
            || !footprint.iter().flatten().all(|v| v.is_finite())
        {
            if ceiling.is_finite() && self.clears_box_in(footprint, ceiling, nearby.clone()) {
                return (ceiling, None);
            }
            let result = footprint
                .iter()
                .map(|&p| self.point_clearance_capped(p, ceiling, nearby.clone()))
                .fold(f32::INFINITY, f32::min);
            return (self.notch_clearance(footprint, nearby, result), None);
        }
        let strip = LocalStrip::new(self, footprint, hint, nearby.clone(), ceiling);
        // The same proof as clears_box_in, from the same pass over the strip.
        if ceiling.is_finite() && strip.far && strip.winding_at(footprint[0]) != 0 {
            return (ceiling, None);
        }
        let result = footprint
            .iter()
            .map(|&p| strip.point(self, p, ceiling, nearby.clone()))
            .fold(f32::INFINITY, f32::min);
        (self.notch_clearance(footprint, nearby, result), Some(strip))
    }

    fn notch_clearance(
        &self,
        footprint: &[Point],
        nearby: impl Iterator<Item = usize>,
        mut result: f32,
    ) -> f32 {
        if footprint.is_empty() {
            return f32::NEG_INFINITY;
        }
        // Consecutive vertices on each boundary often lie beyond the same
        // face of the hull. Try that separating face first on the next vertex.
        let mut separating = [0; 2];
        for i in nearby {
            for (side, p) in [self.sections[i].left, self.sections[i].right]
                .into_iter()
                .enumerate()
            {
                let outside = |j: usize| {
                    let a = footprint[j];
                    let b = footprint[(j + 1) % footprint.len()];
                    cross(sub(b, a), sub(p, a)) < -1e-5
                };
                if outside(separating[side]) {
                    continue;
                }
                if let Some(j) = (0..footprint.len()).find(|&j| outside(j)) {
                    separating[side] = j;
                } else {
                    // Most boundary vertices lie outside the body. Only measure
                    // penetration depth after all separating edges pass.
                    let mut depth = f32::INFINITY;
                    for j in 0..footprint.len() {
                        let a = footprint[j];
                        let b = footprint[(j + 1) % footprint.len()];
                        depth = depth.min(norm(sub(p, projection(p, a, b).0)));
                    }
                    result = result.min(-depth);
                }
            }
        }
        result
    }
    /// Prove a positive capped clearance without measuring every corner-to-edge
    /// distance. Any edge near the expanded body box falls back to exact geometry.
    /// The end caps are included for winding, so crossings and local strip ends
    /// cannot turn an outside body into an inside one.
    #[cfg(test)]
    fn clears_box(&self, footprint: &[Point], hint: usize, ceiling: f32) -> bool {
        self.clears_box_in(footprint, ceiling, self.nearby(hint))
    }
    fn clears_box_in(
        &self,
        footprint: &[Point],
        ceiling: f32,
        nearby: impl Iterator<Item = usize>,
    ) -> bool {
        if !self.closed || footprint.is_empty() {
            return false;
        }
        let mut lo = [f32::INFINITY; 2];
        let mut hi = [f32::NEG_INFINITY; 2];
        for p in footprint {
            for axis in 0..2 {
                lo[axis] = lo[axis].min(p[axis]);
                hi[axis] = hi[axis].max(p[axis]);
            }
        }
        // Conservative padding also covers the rounded projection endpoint.
        let padding = ceiling + 0.001;
        let p = footprint[0];
        let mut winding = 0;
        let mut edge = |a: Point, b: Point| {
            if !(0..2).any(|i| a[i].max(b[i]) < lo[i] - padding || a[i].min(b[i]) > hi[i] + padding)
            {
                return false;
            }
            let side = cross(sub(b, a), sub(p, a));
            if a[1] <= p[1] && b[1] > p[1] && side > 0. {
                winding += 1;
            } else if a[1] > p[1] && b[1] <= p[1] && side < 0. {
                winding -= 1;
            }
            true
        };
        let mut first = None;
        let mut last = None;
        for i in nearby {
            let a = &self.sections[i];
            let b = &self.sections[self.next(i)];
            first.get_or_insert((a.left, a.right));
            last = Some((b.left, b.right));
            if !edge(a.left, b.left) || !edge(b.right, a.right) {
                return false;
            }
        }
        let (left, right) = first.unwrap();
        let (end_left, end_right) = last.unwrap();
        edge(right, left) && edge(end_left, end_right) && winding != 0
    }
    pub(super) fn bytes(&self, w: &mut crate::physics::state_bytes::Writer) {
        w.bool(self.closed);
        w.f32(self.length);
        w.usize(self.sections.len());
        for s in &self.sections {
            for v in s
                .center
                .into_iter()
                .chain(s.left)
                .chain(s.right)
                .chain([s.distance])
            {
                w.f32(v);
            }
        }
    }
}

/// A strip side with the rounded bounds `closer_distance` tests first.
#[derive(Clone, Copy)]
struct Side {
    start: Point,
    end: Point,
    lo: Point,
    hi: Point,
}

impl Side {
    fn new(start: Point, end: Point) -> Self {
        let endpoint = interpolate(start, end, 1.);
        Self {
            start,
            end,
            lo: [0, 1].map(|i| start[i].min(endpoint[i])),
            hi: [0, 1].map(|i| start[i].max(endpoint[i])),
        }
    }

    /// `closer_distance` with its bounds already rounded.
    fn closer(&self, p: Point, nearest: f32) -> f32 {
        if (0..2)
            .any(|axis| self.lo[axis] - p[axis] >= nearest || p[axis] - self.hi[axis] >= nearest)
        {
            return nearest;
        }
        let (q, _) = projection(p, self.start, self.end);
        let delta = sub(p, q);
        if delta[0].abs() < nearest && delta[1].abs() < nearest {
            nearest.min(norm(delta))
        } else {
            nearest
        }
    }
}

/// The edges of one closed local strip that can change a capped point
/// clearance anywhere in a box of finite points. The minimum and the winding
/// sum do not depend on edge order. The rounded cross product is monotone in
/// each coordinate, so its extremes over the box lie at two corners. An edge
/// whose winding is the same throughout the box adds it once. An edge whose
/// rounded bounds are at least the ceiling from the box never lowers a capped
/// distance. A point outside the strip still measures every edge, uncapped,
/// unless a selected edge is nearer than the ceiling.
pub(super) struct LocalStrip {
    hint: usize,
    lo: Point,
    hi: Point,
    ceiling: f32,
    winding: i32,
    crossings: SmallVec<[(Point, Point); 16]>,
    sides: SmallVec<[Side; 16]>,
    /// Every edge and end cap misses the box padded as clears_box_in pads it.
    far: bool,
}

impl LocalStrip {
    fn new(
        c: &Corridor,
        footprint: &[Point],
        hint: usize,
        nearby: impl Iterator<Item = usize>,
        ceiling: f32,
    ) -> Self {
        debug_assert!(c.closed);
        let mut lo = [f32::INFINITY; 2];
        let mut hi = [f32::NEG_INFINITY; 2];
        for p in footprint {
            for axis in 0..2 {
                lo[axis] = lo[axis].min(p[axis]);
                hi[axis] = hi[axis].max(p[axis]);
            }
        }
        let mut strip = Self {
            hint,
            lo,
            hi,
            ceiling,
            winding: 0,
            crossings: SmallVec::new(),
            sides: SmallVec::new(),
            far: true,
        };
        let padding = ceiling + 0.001;
        let boundary = |strip: &mut Self, a: Point, b: Point| {
            strip.far &= (0..2)
                .any(|i| a[i].max(b[i]) < lo[i] - padding || a[i].min(b[i]) > hi[i] + padding);
            if a[1].min(b[1]) > hi[1] || a[1].max(b[1]) <= lo[1] {
                return;
            }
            let d = sub(b, a);
            let (x0, x1) = if d[1] > 0. {
                (hi[0], lo[0])
            } else {
                (lo[0], hi[0])
            };
            let (y0, y1) = if d[0] < 0. {
                (hi[1], lo[1])
            } else {
                (lo[1], hi[1])
            };
            let min = cross(d, sub([x0, y0], a));
            let max = cross(d, sub([x1, y1], a));
            let up = b[1] > a[1];
            if (up && max <= 0.) || (!up && min >= 0.) {
                return;
            }
            if a[1].min(b[1]) <= lo[1]
                && a[1].max(b[1]) > hi[1]
                && ((up && min > 0.) || (!up && max < 0.))
            {
                strip.winding += if up { 1 } else { -1 };
            } else {
                strip.crossings.push((a, b));
            }
        };
        let mut first = None;
        let mut end = None;
        for i in nearby {
            let a = &c.sections[i];
            let b = &c.sections[c.next(i)];
            first.get_or_insert((a.left, a.right));
            end = Some((b.left, b.right));
            boundary(&mut strip, a.left, b.left);
            boundary(&mut strip, b.right, a.right);
            for side in [Side::new(a.left, b.left), Side::new(a.right, b.right)] {
                if !(0..2).any(|i| side.lo[i] - hi[i] >= ceiling || lo[i] - side.hi[i] >= ceiling) {
                    strip.sides.push(side);
                }
            }
        }
        let (left, right) = first.unwrap();
        let (end_left, end_right) = end.unwrap();
        boundary(&mut strip, right, left);
        boundary(&mut strip, end_left, end_right);
        strip
    }

    fn winding_at(&self, p: Point) -> i32 {
        self.winding
            + self
                .crossings
                .iter()
                .map(|&(a, b)| winding_edge(p, a, b))
                .sum::<i32>()
    }

    fn covers(&self, hint: usize, p: Point, ceiling: f32) -> bool {
        hint == self.hint
            && ceiling <= self.ceiling
            && (0..2).all(|i| self.lo[i] <= p[i] && p[i] <= self.hi[i])
    }

    /// `point_clearance_capped` for a point inside the box, up to its ceiling.
    fn point(
        &self,
        c: &Corridor,
        p: Point,
        ceiling: f32,
        nearby: impl Iterator<Item = usize> + Clone,
    ) -> f32 {
        let nearest = self
            .sides
            .iter()
            .fold(ceiling, |nearest, side| side.closer(p, nearest));
        if self.winding_at(p) != 0 {
            nearest
        } else if nearest < ceiling {
            // Every other edge is at least the ceiling away, so this is also
            // the uncapped distance of an outside point.
            -nearest
        } else {
            // Outside distances still feed the braking response.
            c.point_clearance_capped(p, f32::INFINITY, nearby)
        }
    }
}

pub fn hull(mut points: Footprint) -> Footprint {
    points.sort_by(|a, b| a[0].total_cmp(&b[0]).then(a[1].total_cmp(&b[1])));
    points.dedup();
    let mut result = Footprint::new();
    for p in &points {
        while result.len() >= 2
            && cross(
                sub(result[result.len() - 1], result[result.len() - 2]),
                sub(*p, result[result.len() - 1]),
            ) <= 0.
        {
            result.pop();
        }
        result.push(*p);
    }
    let lower = result.len();
    for p in points.iter().rev().skip(1) {
        while result.len() > lower
            && cross(
                sub(result[result.len() - 1], result[result.len() - 2]),
                sub(*p, result[result.len() - 1]),
            ) <= 0.
        {
            result.pop();
        }
        result.push(*p);
    }
    result.pop();
    result
}
pub fn rectangle(center: Point, forward: Point, half_width: f32, half_length: f32) -> Footprint {
    let normal = [forward[1], -forward[0]];
    hull(
        [-1., 1.]
            .into_iter()
            .flat_map(|x| {
                [-1., 1.].map(|z| {
                    [
                        center[0] + x * normal[0] * half_width + z * forward[0] * half_length,
                        center[1] + x * normal[1] * half_width + z * forward[1] * half_length,
                    ]
                })
            })
            .collect(),
    )
}
/// Projection of all eight physical box vertices, including pitch/roll extent.
pub fn footprint(v: &Vehicle) -> Footprint {
    let p = v.state.vec(0x58);
    let r = v.basis(0);
    let u = v.basis(1);
    let f = v.basis(2);
    let mut points = Footprint::new();
    for x in [-v.param(0x10), v.param(0x10)] {
        for y in [-v.param(0x14), v.param(0x14)] {
            for z in [-v.param(0x18), v.param(0x18)] {
                points.push([
                    p[0] + x * r[0] + y * u[0] + z * f[0],
                    p[2] + x * r[2] + y * u[2] + z * f[2],
                ]);
            }
        }
    }
    hull(points)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn inline_norm_matches_libm_bits_across_float_exponents() {
        for x in [
            0.,
            -0.,
            f32::MIN_POSITIVE,
            f32::MAX,
            f32::INFINITY,
            f32::NEG_INFINITY,
        ] {
            for y in [
                0.,
                -0.,
                f32::MIN_POSITIVE,
                f32::MAX,
                f32::INFINITY,
                f32::NEG_INFINITY,
            ] {
                assert_eq!(norm([x, y]).to_bits(), x.hypot(y).to_bits());
            }
        }
        let mut seed = 1u32;
        let mut next = || {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            f32::from_bits(seed)
        };
        for _ in 0..2_000_000 {
            let [x, y] = [next(), next()];
            if x.is_finite() && y.is_finite() {
                assert_eq!(norm([x, y]).to_bits(), x.hypot(y).to_bits(), "{x:?}, {y:?}");
            }
        }
        assert!(norm([f32::NAN, 1.]).is_nan());
    }
    #[test]
    fn segment_bounds_preserve_unpruned_projection_distance_bits() {
        let mut seed = 1u32;
        let mut coordinate = || {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            (seed as i32 as f32) / 8_000_000.
        };
        for _ in 0..10_000 {
            let p = [coordinate(), coordinate()];
            let a = [coordinate(), coordinate()];
            let b = [coordinate(), coordinate()];
            for ceiling in [0.2, 1., 10., f32::INFINITY] {
                assert_eq!(
                    closer_distance(p, a, b, ceiling).to_bits(),
                    ceiling.min(norm(sub(p, projection(p, a, b).0))).to_bits()
                );
            }
        }
    }
    fn straight() -> Corridor {
        Corridor {
            closed: true,
            length: 200.,
            sections: (0..101)
                .map(|i| Section {
                    center: [0., i as f32],
                    left: [-3., i as f32],
                    right: [5., i as f32],
                    distance: i as f32,
                })
                .collect(),
        }
    }
    #[test]
    fn signed_world_units_and_whole_body_clearance() {
        let c = straight();
        assert!((c.point_clearance([0., 50.], 50) - 3.).abs() < 1e-5);
        assert!((c.point_clearance([6., 50.], 50) + 1.).abs() < 1e-5);
        let p = hull(vec![[-1., 48.], [1., 48.], [1., 52.], [-1., 52.]].into());
        assert!((c.clearance(&p, 50) - 2.).abs() < 1e-5);
    }
    #[test]
    fn racing_reserve_allows_two_wheel_clips_but_not_deep_departures() {
        let c = straight();
        for (x, safe) in [
            (-2.4, true),
            (4.4, true),
            (-3.1, false),
            (5.1, false),
            (6.2, false),
        ] {
            let body = rectangle([x, 50.], [0., 1.], 1., 2.);
            assert!(c.clearance(&body, 50) < 0.);
            assert_eq!(
                c.racing_reserve(c.clearance(&body, 50), [x, 50.], 1., 50, 1., None) >= 0.2,
                safe
            );
        }
        // A small car does not inherit a large car's permitted overlap.
        let body = rectangle([4.95, 50.], [0., 1.], 0.1, 0.2);
        assert!(c.racing_reserve(c.clearance(&body, 50), [4.95, 50.], 0.1, 50, 1., None) < 0.2);
    }
    #[test]
    fn excursions_require_the_entire_body_outside_including_rotated_and_touching_bodies() {
        let c = straight();
        for (x, outside) in [
            (0., false),
            (-3., false),
            (5., false),
            (-4., false),
            (6., false),
            (-4.01, true),
            (6.01, true),
        ] {
            assert_eq!(
                c.fully_outside(&rectangle([x, 50.], [0., 1.], 1., 2.), 50),
                outside,
                "x={x}"
            );
        }
        let diagonal = [std::f32::consts::FRAC_1_SQRT_2; 2];
        assert!(!c.fully_outside(&rectangle([6., 50.], diagonal, 1., 2.), 50));
        assert!(c.fully_outside(&rectangle([8., 50.], diagonal, 1., 2.), 50));
        let spanning = rectangle([1., 50.], [0., 1.], 5., 2.);
        assert!(spanning.iter().all(|&p| c.point_clearance(p, 50) < 0.));
        assert!(!c.fully_outside(&spanning, 50));
    }

    #[test]
    fn boundary_crossings_and_enclosed_bends_prevent_false_excursions() {
        let mut c = straight();
        c.sections[50].right = [8., 50.];
        for body in [
            rectangle([7., 50.], [0., 1.], 0.5, 2.),
            rectangle([8., 50.], [0., 1.], 1., 0.5),
        ] {
            assert!(body.iter().all(|&p| c.point_clearance(p, 50) < 0.));
            assert!(!c.fully_outside(&body, 50));
        }
    }

    #[test]
    fn capped_clearance_preserves_inside_outside_and_notch_distances() {
        let mut c = straight();
        for notch in [5., 0.5, -0.5] {
            c.sections[50].right = [notch, 50.];
            for x in -40..=60 {
                for hint in [0, 49, 50, 51, 100] {
                    let body = rectangle([x as f32 * 0.2, hint as f32], [0., 1.], 1., 2.);
                    let full = c.clearance(&body, hint);
                    for ceiling in [0.2, 1.] {
                        assert_eq!(
                            c.clearance_capped(&body, hint, ceiling).to_bits(),
                            full.min(ceiling).to_bits()
                        );
                    }
                }
            }
        }
    }
    #[test]
    fn box_clearance_matches_exact_geometry_for_rotated_bodies_and_route_seams() {
        let straight = straight();
        assert!(straight.clears_box(&rectangle([0., 50.], [0., 1.], 1., 2.), 50, 0.1));
        let mut notched = straight.clone();
        notched.sections[50].right = [0.5, 50.];
        assert!(!notched.clears_box(&rectangle([0., 50.], [0., 1.], 1., 2.), 50, 0.1));
        let mut open = straight.clone();
        open.closed = false;
        let looped = super::super::Route::new(
            &[[0., 0.], [20., 0.], [20., 20.], [0., 20.]],
            &[
                [135., -3., 3.],
                [45., -3., 3.],
                [315., -3., 3.],
                [225., -3., 3.],
            ],
        )
        .unwrap()
        .corridor;
        let mut seed = 17u32;
        let mut random = || {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            seed as f32 / u32::MAX as f32
        };
        for c in [straight, notched, open, looped] {
            for _ in 0..2000 {
                let hint = (random() * (c.sections.len() - 1) as f32) as usize;
                let center = c.sections[hint].center;
                let angle = random() * std::f32::consts::TAU;
                let body = rectangle(
                    [
                        center[0] + random() * 16. - 8.,
                        center[1] + random() * 8. - 4.,
                    ],
                    [angle.cos(), angle.sin()],
                    0.1 + random() * 2.,
                    0.1 + random() * 4.,
                );
                let full = c.clearance(&body, hint);
                assert_eq!(
                    full.to_bits(),
                    reference_clearance(&c, &body, hint, f32::INFINITY).to_bits(),
                    "hint={hint}, body={body:?}"
                );
                for ceiling in [0.1, 0.2, 1., 3.] {
                    let capped = c.clearance_capped(&body, hint, ceiling);
                    assert_eq!(
                        capped.to_bits(),
                        full.min(ceiling).to_bits(),
                        "hint={hint}, ceiling={ceiling}, body={body:?}"
                    );
                    assert_eq!(
                        capped.to_bits(),
                        reference_clearance(&c, &body, hint, ceiling).to_bits(),
                        "hint={hint}, ceiling={ceiling}, body={body:?}"
                    );
                }
            }
        }
    }
    /// Every corner measured against the whole local strip, as before the
    /// corner edge filter.
    fn reference_clearance(c: &Corridor, body: &[Point], hint: usize, ceiling: f32) -> f32 {
        let nearby = c.nearby(hint);
        if ceiling.is_finite() && c.clears_box_in(body, ceiling, nearby.clone()) {
            return ceiling;
        }
        let corners = body
            .iter()
            .map(|&p| c.point_clearance_capped(p, ceiling, nearby.clone()))
            .fold(f32::INFINITY, f32::min);
        c.notch_clearance(body, nearby, corners)
    }

    #[test]
    fn concave_boundary_notch_is_detected_even_with_all_corners_inside() {
        let mut c = straight();
        c.sections[50].right = [0.5, 50.];
        let p = hull(vec![[-1., 48.], [1., 48.], [1., 52.], [-1., 52.]].into());
        assert!(p.iter().all(|&p| c.point_clearance(p, 50) > 0.));
        assert!(c.clearance(&p, 50) < -0.4);
    }
    #[test]
    fn crossing_uses_route_progress_not_the_nearest_other_branch() {
        let mut c = straight();
        c.length = 350.;
        for i in 0..101 {
            c.sections.push(Section {
                center: [i as f32 - 50., 50.],
                left: [i as f32 - 50., 55.],
                right: [i as f32 - 50., 45.],
                distance: 150. + i as f32,
            });
        }
        assert!((c.point_clearance([6., 50.], 50) + 1.).abs() < 1e-5);
        assert!((c.point_clearance([6., 50.], 157) - 5.).abs() < 1e-5);
        let body = rectangle([6., 50.], [0., 1.], 0.25, 0.25);
        assert!(c.fully_outside(&body, 50));
        assert!(!c.fully_outside(&body, 157));
    }
    #[test]
    fn folded_boundary_does_not_invert_inside_and_closed_seam_is_continuous() {
        let mut c = straight();
        c.sections[50].right = [5., 48.9];
        assert!(c.point_clearance([0., 49.5], 50) > 2.9);
        let r = super::super::Route::new(
            &[[0., 0.], [20., 0.], [20., 20.], [0., 20.]],
            &[
                [135., -3., 3.],
                [45., -3., 3.],
                [315., -3., 3.],
                [225., -3., 3.],
            ],
        )
        .unwrap();
        assert!(r.corridor.point_clearance([0., 0.], 0) > 2.);
        assert!(r.corridor.point_clearance([0., 0.], r.samples.len() - 1) > 2.);
    }
}
