//! GR1 AI line to GR2 racing corridor. The GR1 line is one driven path; GR2
//! needs a centre with left/right boundaries. Plan-view geometry only: the
//! surface map and object footprints, no vehicle model. See TRACK_EDITOR.md.
use super::boundaries::{Footprint, footprints};
use super::{Gr2, Layer, Record, Result, SURFACE_SIDE};
use anyhow::ensure;
use std::sync::Arc;

/// Spacing of the dense stations the corridor is measured on, in world units.
const STEP: f32 = 1.;
/// How far pit boundaries reach past the driveable edge over open ground.
pub const PIT_EXTENSION: f32 = 1.;
/// Pull of the pit centre toward the GR1 pit line, which the crews line.
const PIT_PRIOR: f32 = 0.05;
/// Room the pit centre keeps between each car body and scenery: GR2 AI's
/// 0.6 m padding and a margin for the spline between nodes.
const PIT_PAD: f32 = 0.8;
/// Fastest change of a pit boundary per unit of route length.
const PIT_SLOPE: f32 = 0.25;
/// Narrowest racing corridor written, for the widest cars and passing room.
const MIN_WIDTH: f32 = 7.;

/// Narrowest pit corridor written for a car of `half_width`.
pub fn pit_width(half_width: f32) -> f32 {
    (2. * half_width + 1.5).max(5.)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Params {
    /// Room kept between the centre and the driveable edge.
    pub center_margin: f32,
    /// How far boundaries reach past the driveable edge over open ground;
    /// negative values keep them inside it.
    pub extension: f32,
    /// Fastest change of a boundary per unit of route length.
    pub slope: f32,
    /// Keeps the centre near the reference line, the GR1 line or a GR2
    /// track's own; zero is a minimum-curvature line.
    pub prior: f32,
}
impl Default for Params {
    fn default() -> Self {
        Self {
            center_margin: 2.5,
            extension: 1.,
            slope: 0.15,
            prior: 0.,
        }
    }
}

/// A polyline resampled to about `step` spacing by arc length. An open
/// one keeps both endpoints.
fn resample(points: &[[f32; 2]], step: f32, closed: bool) -> Vec<[f32; 2]> {
    let n = points.len();
    let length: f32 = (0..if closed { n } else { n - 1 })
        .map(|i| {
            let (a, b) = (points[i], points[(i + 1) % n]);
            (b[0] - a[0]).hypot(b[1] - a[1])
        })
        .sum();
    let count = ((length / step).round() as usize).max(if closed { 3 } else { 1 });
    super::resample(points, count + usize::from(!closed), closed)
}

/// Taubin smoothing: removes polyline corners without shrinking the loop.
/// An open polyline keeps its endpoints.
fn smooth(points: &mut [[f32; 2]], iterations: usize, closed: bool) {
    let n = points.len();
    let mut next = points.to_vec();
    for _ in 0..iterations {
        for factor in [0.5f32, -0.53] {
            for (i, out) in next.iter_mut().enumerate() {
                if !closed && (i == 0 || i + 1 == n) {
                    continue;
                }
                let (a, b, c) = (points[(i + n - 1) % n], points[i], points[(i + 1) % n]);
                *out = std::array::from_fn(|k| b[k] + factor * ((a[k] + c[k]) * 0.5 - b[k]));
            }
            points.copy_from_slice(&next);
        }
    }
}

/// Unit tangents by central difference, one-sided at open ends.
fn tangents(points: &[[f32; 2]], closed: bool) -> Vec<[f32; 2]> {
    let n = points.len();
    (0..n)
        .map(|i| {
            let (a, b) = if closed {
                (points[(i + n - 1) % n], points[(i + 1) % n])
            } else {
                (points[i.saturating_sub(1)], points[(i + 1).min(n - 1)])
            };
            let d = [b[0] - a[0], b[1] - a[1]];
            let l = d[0].hypot(d[1]).max(1e-6);
            [d[0] / l, d[1] / l]
        })
        .collect()
}

/// Right-hand normal in the corridor convention: offset `o` lies at
/// `p + o * normal`, negative offsets on the left.
fn normal(t: [f32; 2]) -> [f32; 2] {
    [t[1], -t[0]]
}

/// The converted surfaces and scenery, as the corridor sees them.
#[derive(Clone)]
pub struct Ground {
    surface: Arc<Vec<u8>>,
    heights: Arc<Vec<u8>>,
    water: f32,
    scale: f32,
    /// GR2 surface IDs the line is meant to drive on.
    driveable: [bool; 256],
    objects: Vec<Footprint>,
}
impl Ground {
    fn cell(&self, p: [f32; 2]) -> Option<usize> {
        let x = (p[0] * self.scale).floor();
        let z = (p[1] * self.scale).floor();
        (x >= 0. && z >= 0. && x < SURFACE_SIDE as f32 && z < SURFACE_SIDE as f32)
            .then(|| z as usize * SURFACE_SIDE + x as usize)
    }
    pub fn driveable_at(&self, p: [f32; 2]) -> bool {
        self.cell(p)
            .is_some_and(|i| self.driveable[usize::from(self.surface[i])])
    }
    /// Open ground a car may run onto: inside the map and above water.
    fn open_at(&self, p: [f32; 2]) -> bool {
        let Some(i) = self.cell(p) else {
            return false;
        };
        let side = super::super::HEIGHT_SIDE;
        let x = (i % SURFACE_SIDE) * side / SURFACE_SIDE;
        let z = (i / SURFACE_SIDE) * side / SURFACE_SIDE;
        let at = (z * side + x) * 4;
        let height = f32::from_le_bytes(self.heights[at..at + 4].try_into().unwrap());
        height * 255. >= self.water
    }
    /// Distance along `d` while `inside` holds, up to `limit`, in 1/8-cell steps.
    fn run(&self, p: [f32; 2], d: [f32; 2], limit: f32, inside: impl Fn([f32; 2]) -> bool) -> f32 {
        let step = 0.125 / self.scale;
        let mut t = 0.;
        while t < limit {
            if !inside([p[0] + d[0] * (t + step), p[1] + d[1] * (t + step)]) {
                return t;
            }
            t += step;
        }
        limit
    }
    /// Object footprints that may reach within `radius` of `p`.
    fn objects_near(&self, p: [f32; 2], radius: f32) -> Vec<&Footprint> {
        self.objects
            .iter()
            .filter(|o| {
                let (c, r) = o.bounds();
                (c[0] - p[0]).hypot(c[1] - p[1]) < radius + r
            })
            .collect()
    }
    /// Nearest object surface along the ray, ignoring objects containing `p`.
    fn object_hit(&self, p: [f32; 2], d: [f32; 2]) -> f32 {
        self.objects
            .iter()
            .filter_map(|o| o.hit(p, d).0)
            .fold(f32::INFINITY, f32::min)
    }
    /// Signed driveable interval along the normal through `p`, limited by
    /// objects. An off-road `p` uses the nearest driveable interval.
    fn interval(&self, p: [f32; 2], n: [f32; 2], reach: f32) -> Option<[f32; 2]> {
        let left = [-n[0], -n[1]];
        let mut shift = 0.;
        if !self.driveable_at(p) {
            let r = self.run(p, n, reach, |q| !self.driveable_at(q));
            let l = self.run(p, left, reach, |q| !self.driveable_at(q));
            if r >= reach && l >= reach {
                return None;
            }
            shift = if r <= l { r + 0.05 } else { -(l + 0.05) };
        }
        let origin = [p[0] + n[0] * shift, p[1] + n[1] * shift];
        let hi = self
            .run(origin, n, 60., |q| self.driveable_at(q))
            .min(self.object_hit(origin, n));
        let lo = self
            .run(origin, left, 60., |q| self.driveable_at(q))
            .min(self.object_hit(origin, left));
        Some([shift - lo, shift + hi])
    }
}

/// Surface IDs the GR1 line mostly drives on, with every tarmac, paint and
/// oil ID beside tarmac. Shares are over the reference stations.
fn driveable_ids(surface: &[u8], scale: f32, points: &[[f32; 2]]) -> [bool; 256] {
    let mut counts = [0usize; 256];
    for p in points {
        let x = ((p[0] * scale) as usize).min(SURFACE_SIDE - 1);
        let z = ((p[1] * scale) as usize).min(SURFACE_SIDE - 1);
        counts[usize::from(surface[z * SURFACE_SIDE + x])] += 1;
    }
    let mut ids = [false; 256];
    for (id, &count) in counts.iter().enumerate() {
        ids[id] = count * 20 >= points.len();
    }
    if ids[0] || ids[1] {
        for id in [0, 1, 8, 9, 10, 11, 12, 13] {
            ids[id] = true;
        }
    }
    ids
}

/// Minimum curvature (plus a pull toward offset zero) within per-station
/// lateral bounds, by projected accelerated gradient descent. An open
/// route has no curvature term at its ends.
fn fit_offsets(
    reference: &[[f32; 2]],
    normals: &[[f32; 2]],
    bounds: &[[f32; 2]],
    prior: f32,
    closed: bool,
) -> Vec<f32> {
    let n = reference.len();
    let clamp = |i: usize, v: f32| v.clamp(bounds[i][0], bounds[i][1]);
    let mut d: Vec<f32> = (0..n).map(|i| clamp(i, 0.)).collect();
    let mut y = d.clone();
    let mut second = vec![[0f32; 2]; n];
    let rate = 1. / (32. + 2. * prior);
    let mut momentum = 1f32;
    for _ in 0..20_000 {
        for (i, out) in second.iter_mut().enumerate() {
            if !closed && (i == 0 || i + 1 == n) {
                continue;
            }
            let x = |k: usize| {
                let k = k % n;
                [
                    reference[k][0] + y[k] * normals[k][0],
                    reference[k][1] + y[k] * normals[k][1],
                ]
            };
            let (a, b, c) = (x(i + n - 1), x(i), x(i + 1));
            *out = [a[0] - 2. * b[0] + c[0], a[1] - 2. * b[1] + c[1]];
        }
        let next = (1. + (1. + 4. * momentum * momentum).sqrt()) / 2.;
        let beta = (momentum - 1.) / next;
        momentum = next;
        let mut change = 0f32;
        let previous = d.clone();
        for i in 0..n {
            let dot = |v: [f32; 2]| v[0] * normals[i][0] + v[1] * normals[i][1];
            // Open ends keep zero curvature terms, so wrapping reads zeros.
            let g = 2.
                * (dot(second[(i + n - 1) % n]) - 2. * dot(second[i]) + dot(second[(i + 1) % n]))
                + 2. * prior * y[i];
            d[i] = clamp(i, y[i] - rate * g);
            change = change.max((d[i] - previous[i]).abs());
        }
        for i in 0..n {
            y[i] = clamp(i, d[i] + beta * (d[i] - previous[i]));
        }
        if change < 1e-5 {
            break;
        }
    }
    d
}

/// Cone erosion: no boundary grows faster than `slope` per unit length.
fn limit_slope(values: &mut [f32], slope: f32, closed: bool) {
    let n = values.len();
    let step = slope * STEP;
    if !closed {
        for i in 1..n {
            values[i] = values[i].min(values[i - 1] + step);
        }
        for i in (1..n).rev() {
            values[i - 1] = values[i - 1].min(values[i] + step);
        }
        return;
    }
    for _ in 0..2 {
        for i in 0..2 * n {
            let (a, b) = ((i + n - 1) % n, i % n);
            values[b] = values[b].min(values[a] + step);
        }
        for i in (0..2 * n).rev() {
            let (a, b) = ((i + 1) % n, i % n);
            values[b] = values[b].min(values[a] + step);
        }
    }
}

/// Distance along the ray to the nearest crossing of an open polyline.
fn polyline_hit(p: [f32; 2], d: [f32; 2], line: &[[f32; 2]], limit: f32) -> Option<f32> {
    line.windows(2)
        .filter_map(|w| {
            let (a, b) = (w[0], w[1]);
            let e = [b[0] - a[0], b[1] - a[1]];
            let denominator = d[0] * e[1] - d[1] * e[0];
            if denominator.abs() < 1e-9 {
                return None;
            }
            let ap = [a[0] - p[0], a[1] - p[1]];
            let t = (ap[0] * e[1] - ap[1] * e[0]) / denominator;
            let u = (ap[0] * d[1] - ap[1] * d[0]) / denominator;
            ((0. ..=limit).contains(&t) && (0. ..=1.).contains(&u)).then_some(t)
        })
        .reduce(f32::min)
}

/// A corridor at dense, roughly unit spacing.
pub struct Dense {
    pub center: Vec<[f32; 2]>,
    pub tangent: Vec<[f32; 2]>,
    /// Signed left (negative) and right (positive) boundary offsets.
    pub bounds: Vec<[f32; 2]>,
    /// A racing loop; an open pit lane otherwise.
    pub closed: bool,
}

/// The GR1 line measured against the converted ground, independent of the
/// corridor parameters.
pub struct Survey {
    pub ground: Ground,
    reference: Vec<[f32; 2]>,
    normals: Vec<[f32; 2]>,
    intervals: Vec<[f32; 2]>,
    pit: Vec<[f32; 2]>,
}

impl Survey {
    /// `line` and `pit` are world positions; `line` is closed.
    pub fn new(document: &Gr2, line: &[[f32; 2]], pit: &[[f32; 2]]) -> Result<Self> {
        ensure!(line.len() >= 3, "The AI line needs at least three nodes");
        let mut reference = resample(line, STEP, true);
        smooth(&mut reference, 12, true);
        let reference = resample(&reference, STEP, true);
        let scale = SURFACE_SIDE as f32 / document.size();
        let surface = document.sections[7].clone();
        let ground = Ground {
            driveable: driveable_ids(&surface, scale, &reference),
            surface,
            heights: document.sections[8].clone(),
            water: f32::from(document.water()),
            scale,
            objects: footprints(document),
        };
        let normals: Vec<_> = tangents(&reference, true).into_iter().map(normal).collect();
        let measured: Vec<_> = reference
            .iter()
            .zip(&normals)
            .map(|(&p, &n)| ground.interval(p, n, 12.))
            .collect();
        ensure!(
            measured.iter().any(Option::is_some),
            "The AI line does not follow a driveable surface"
        );
        // Stations without driveable ground nearby borrow the nearest measurement.
        let n = reference.len();
        let mut sides: [Vec<f32>; 2] = std::array::from_fn(|side| {
            (0..n)
                .map(|i| {
                    let [lo, hi] = (0..n)
                        .find_map(|k| measured[(i + n - k) % n].or(measured[(i + k) % n]))
                        .unwrap();
                    if side == 0 { -lo } else { hi }
                })
                .collect()
        });
        // A crossing road or junction widens one cross-section abruptly; the
        // centre may only use room that persists along the route.
        for side in &mut sides {
            limit_slope(side, 0.5, true);
        }
        let intervals = (0..n).map(|i| [-sides[0][i], sides[1][i]]).collect();
        Ok(Self {
            ground,
            reference,
            normals,
            intervals,
            pit: pit.to_vec(),
        })
    }

    /// A centre fitted inside the driveable intervals, with boundaries
    /// measured from it along its own normals.
    pub fn corridor(&self, params: &Params) -> Dense {
        let room: Vec<_> = self
            .intervals
            .iter()
            .map(|&[lo, hi]| {
                let (a, b) = (lo + params.center_margin, hi - params.center_margin);
                if a <= b { [a, b] } else { [(lo + hi) * 0.5; 2] }
            })
            .collect();
        let offsets = fit_offsets(&self.reference, &self.normals, &room, params.prior, true);
        let center: Vec<_> = (0..self.reference.len())
            .map(|i| {
                let (p, n) = (self.reference[i], self.normals[i]);
                [p[0] + offsets[i] * n[0], p[1] + offsets[i] * n[1]]
            })
            .collect();
        let mut center = resample(&center, STEP, true);
        smooth(&mut center, 2, true);
        let ground = &self.ground;
        let tangent = tangents(&center, true);
        let mut sides = [Vec::new(), Vec::new()];
        for (&p, &t) in center.iter().zip(&tangent) {
            let n = normal(t);
            for (side, sign) in sides.iter_mut().zip([-1f32, 1.]) {
                let d = [n[0] * sign, n[1] * sign];
                let road = ground.run(p, d, 60., |q| ground.driveable_at(q));
                let mut edge = road + params.extension;
                if params.extension > 0. {
                    // Open ground ends a metre before water, the map edge or
                    // another driveable section of the course.
                    let start = [p[0] + d[0] * road, p[1] + d[1] * road];
                    let open = ground.run(start, d, params.extension + 1., |q| {
                        ground.open_at(q) && !ground.driveable_at(q)
                    });
                    edge = edge.min(road + (open - 1.).max(0.));
                }
                edge = edge.min(ground.object_hit(p, d) - 0.25);
                // Racing cars stay out of a parallel pit lane.
                if let Some(hit) = polyline_hit(p, d, &self.pit, edge + 3.) {
                    edge = edge.min(hit - 3.);
                }
                side.push(edge);
            }
        }
        let floor = (MIN_WIDTH * 0.5).min(params.center_margin + 0.5);
        for side in &mut sides {
            for v in side.iter_mut() {
                *v = v.max(floor);
            }
            limit_slope(side, params.slope, true);
        }
        let bounds = (0..center.len())
            .map(|i| {
                let (mut l, mut r) = (sides[0][i], sides[1][i]);
                let short = MIN_WIDTH - l - r;
                if short > 0. {
                    l += short * 0.5;
                    r += short * 0.5;
                }
                [-l, r]
            })
            .collect();
        Dense {
            center,
            tangent,
            bounds,
            closed: true,
        }
    }

    /// The GR1 pit line as an open corridor for cars of the given half-width
    /// and half-length. The centre is the smoothest line near it that keeps
    /// every car on the course's and the pit lane's own surfaces and its
    /// whole body clear of scenery, with both ends fixed where they join the
    /// racing route. Boundaries reach those surfaces' edges and a unit past
    /// them over open ground, short of object footprints, padded to
    /// `pit_width`; padding goes first to the side with room before scenery.
    pub fn pit_corridor(&self, cars: &[[f32; 2]]) -> Result<Dense> {
        let [half_width, half_length] =
            [0, 1].map(|k| cars.iter().map(|c| c[k]).fold(0., f32::max));
        ensure!(self.pit.len() >= 2, "The GR1 track has no pit line");
        let mut reference = resample(&self.pit, STEP, false);
        smooth(&mut reference, 12, false);
        let reference = resample(&reference, STEP, false);
        ensure!(reference.len() >= 3, "The GR1 pit line is too short");
        let mut ground = self.ground.clone();
        let lane = driveable_ids(&ground.surface, ground.scale, &reference);
        for (id, on_lane) in ground.driveable.iter_mut().zip(lane) {
            *id |= on_lane;
        }
        let along = tangents(&reference, false);
        let normals: Vec<_> = along.iter().copied().map(normal).collect();
        let n = reference.len();
        let mut sides: [Vec<f32>; 2] = [vec![0.; n], vec![0.; n]];
        for (i, (&p, &d)) in reference.iter().zip(&normals).enumerate() {
            // A station off every lane surface keeps the GR1 line.
            if let Some([lo, hi]) = ground.interval(p, d, 6.) {
                sides[0][i] = -lo;
                sides[1][i] = hi;
            }
        }
        for side in &mut sides {
            limit_slope(side, 0.5, false);
        }
        // Room for the centre on the lane, and the scenery near each station.
        let room: Vec<Option<[f32; 2]>> = (0..n)
            .map(|i| {
                let lo = -sides[0][i] + half_width + 0.5;
                let hi = sides[1][i] - half_width - 0.5;
                (lo <= hi).then_some([lo, hi])
            })
            .collect();
        let near: Vec<Vec<&Footprint>> = (0..n)
            .map(|i| {
                let reach = room[i].map_or(0., |[lo, hi]| hi.max(-lo));
                ground.objects_near(reference[i], reach + half_width + half_length + PIT_PAD)
            })
            .collect();
        let at = |i: usize, o: f32| {
            let (p, d) = (reference[i], normals[i]);
            [p[0] + o * d[0], p[1] + o * d[1]]
        };
        // Every car's clearance from the scenery, each body at its own size as
        // GR2 AI checks it.
        let margin = |i: usize, p: [f32; 2], t: [f32; 2]| {
            cars.iter()
                .flat_map(|&car| near[i].iter().map(move |f| f.slack(p, t, car)))
                .fold(f32::INFINITY, f32::min)
        };
        // The stretch of offsets nearest `around` that leaves every car
        // `PIT_PAD` for a body heading along `t`, or else the most clearance.
        let clear_range = |i: usize, t: [f32; 2], around: f32| {
            let Some([lo, hi]) = room[i] else {
                return [(sides[1][i] - sides[0][i]) * 0.5; 2];
            };
            let offsets: Vec<f32> = (0..=((hi - lo) / 0.1) as usize)
                .map(|k| lo + k as f32 * 0.1)
                .collect();
            let margins: Vec<f32> = offsets.iter().map(|&o| margin(i, at(i, o), t)).collect();
            let needed = margins
                .iter()
                .copied()
                .fold(f32::MIN, f32::max)
                .min(PIT_PAD);
            let flags: Vec<bool> = margins.iter().map(|&m| m >= needed).collect();
            let best = (0..offsets.len())
                .filter(|&k| flags[k])
                .min_by(|&a, &b| {
                    (offsets[a] - around)
                        .abs()
                        .total_cmp(&(offsets[b] - around).abs())
                })
                .expect("the largest clearance is among the offsets");
            let (mut a, mut b) = (best, best);
            while a > 0 && flags[a - 1] {
                a -= 1;
            }
            while b + 1 < offsets.len() && flags[b + 1] {
                b += 1;
            }
            [offsets[a], offsets[b]]
        };
        let mut bounds: Vec<_> = (0..n)
            .map(|i| {
                if i == 0 || i + 1 == n {
                    [0.; 2]
                } else {
                    clear_range(i, along[i], 0.)
                }
            })
            .collect();
        let mut offsets = fit_offsets(&reference, &normals, &bounds, PIT_PRIOR, false);
        // The fitted centre turns the body away from the GR1 line's heading,
        // and GR2 AI spreads any shift it makes over 14 m of route. Recheck
        // each station along the centre's own heading.
        for _ in 0..4 {
            let placed: Vec<_> = (0..n).map(|i| at(i, offsets[i])).collect();
            let heading = tangents(&placed, false);
            let mut changed = false;
            for i in 1..n - 1 {
                if room[i].is_some() && margin(i, placed[i], heading[i]) < PIT_PAD {
                    let range = clear_range(i, heading[i], offsets[i]);
                    changed |= range != bounds[i];
                    bounds[i] = range;
                }
            }
            if !changed {
                break;
            }
            offsets = fit_offsets(&reference, &normals, &bounds, PIT_PRIOR, false);
        }
        let center: Vec<_> = (0..n).map(|i| at(i, offsets[i])).collect();
        let mut center = resample(&center, STEP, false);
        smooth(&mut center, 2, false);
        let min_width = pit_width(half_width);
        let tangent = tangents(&center, false);
        let (mut sides, mut walls) = ([Vec::new(), Vec::new()], [Vec::new(), Vec::new()]);
        for (&p, &t) in center.iter().zip(&tangent) {
            let n = normal(t);
            for (side, sign) in [-1f32, 1.].into_iter().enumerate() {
                let d = [n[0] * sign, n[1] * sign];
                let road = ground.run(p, d, 30., |q| ground.driveable_at(q));
                let start = [p[0] + d[0] * road, p[1] + d[1] * road];
                let open = ground.run(start, d, PIT_EXTENSION + 1., |q| {
                    ground.open_at(q) && !ground.driveable_at(q)
                });
                let wall = ground.object_hit(p, d) - 0.25;
                sides[side].push((road + (open - 1.).clamp(0., PIT_EXTENSION)).min(wall));
                walls[side].push(wall);
            }
        }
        for side in &mut sides {
            for v in side.iter_mut() {
                *v = v.max(0.5);
            }
            limit_slope(side, PIT_SLOPE, false);
        }
        let n = center.len();
        let bounds = (0..n)
            .map(|i| {
                let (mut l, mut r) = (sides[0][i], sides[1][i]);
                let short = min_width - l - r;
                if short > 0. {
                    let room = |edge: f32, wall: f32| (wall - edge).max(0.);
                    let (room_l, room_r) = (room(l, walls[0][i]), room(r, walls[1][i]));
                    let mut grow_l = (short * 0.5).min(room_l);
                    let grow_r = (short - grow_l).min(room_r);
                    grow_l = (short - grow_r).min(room_l);
                    let rest = short - grow_l - grow_r;
                    l += grow_l + rest * 0.5;
                    r += grow_r + rest * 0.5;
                }
                // An inside boundary past the bend's radius folds the corridor
                // over itself; its excess moves to the outside.
                let (a, b) = (tangent[i.saturating_sub(2)], tangent[(i + 2).min(n - 1)]);
                let turn = [b[0] - a[0], b[1] - a[1]];
                let span = (i.min(2) + (n - 1 - i).min(2)) as f32 * STEP;
                let curvature = turn[0].hypot(turn[1]) / span.max(STEP);
                let inside_right =
                    turn[0] * normal(tangent[i])[0] + turn[1] * normal(tangent[i])[1] > 0.;
                let cap = 0.7 / curvature.max(1e-3);
                let (inside, outside) = if inside_right {
                    (&mut r, &mut l)
                } else {
                    (&mut l, &mut r)
                };
                if *inside > cap {
                    *outside += *inside - cap;
                    *inside = cap;
                }
                [-l, r]
            })
            .collect();
        Ok(Dense {
            center,
            tangent,
            bounds,
            closed: false,
        })
    }
}

/// Stations about a unit apart along a GR2 route's spline through `nodes`,
/// heading at `headings` degrees; a closed route ends before its first node.
pub fn spline(nodes: &[[f32; 2]], headings: &[f32], closed: bool) -> Vec<[f32; 2]> {
    let n = nodes.len();
    let tangent = |degrees: f32| {
        let (sin, cos) = degrees.to_radians().sin_cos();
        [sin, cos]
    };
    let mut points = Vec::new();
    for i in 0..n - usize::from(!closed) {
        let j = (i + 1) % n;
        let (a, b) = (nodes[i], nodes[j]);
        let chord = (b[0] - a[0]).hypot(b[1] - a[1]);
        let ta = tangent(headings[i]).map(|v| v * chord);
        let tb = tangent(headings[j]).map(|v| v * chord);
        let count = (chord / STEP).ceil().max(1.) as usize;
        points.extend((0..count).map(|k| hermite(a, ta, b, tb, k as f32 / count as f32).0));
    }
    if !closed {
        points.push(nodes[n - 1]);
    }
    points
}

/// The cubic segment the game interpolates between two route nodes.
fn hermite(a: [f32; 2], ta: [f32; 2], b: [f32; 2], tb: [f32; 2], t: f32) -> ([f32; 2], [f32; 2]) {
    let (t2, t3) = (t * t, t * t * t);
    let p = std::array::from_fn(|d| {
        (2. * t3 - 3. * t2 + 1.) * a[d]
            + (t3 - 2. * t2 + t) * ta[d]
            + (-2. * t3 + 3. * t2) * b[d]
            + (t3 - t2) * tb[d]
    });
    let v: [f32; 2] = std::array::from_fn(|d| {
        (6. * t2 - 6. * t) * a[d]
            + (3. * t2 - 4. * t + 1.) * ta[d]
            + (-6. * t2 + 6. * t) * b[d]
            + (3. * t2 - 2. * t) * tb[d]
    });
    let l = v[0].hypot(v[1]).max(1e-6);
    (p, [v[0] / l, v[1] / l])
}

#[derive(Clone, Copy)]
struct Tolerance {
    lateral: f32,
    outward: f32,
    inward: f32,
    spacing: f32,
}

/// Whether one spline segment between stations `i` and `j` reproduces the
/// dense centre and boundaries within tolerance.
fn segment_fits(dense: &Dense, i: usize, j: usize, tol: &Tolerance) -> bool {
    let n = dense.center.len();
    let count = j - i;
    let (a, b) = (dense.center[i], dense.center[j % n]);
    let chord = (b[0] - a[0]).hypot(b[1] - a[1]);
    if chord > tol.spacing {
        return false;
    }
    let ta = dense.tangent[i].map(|v| v * chord);
    let tb = dense.tangent[j % n].map(|v| v * chord);
    let (la, lb) = (dense.bounds[i], dense.bounds[j % n]);
    (1..count).all(|k| {
        let s = (i + k) % n;
        let u = k as f32 / count as f32;
        let (p, t) = hermite(a, ta, b, tb, u);
        let (c, nk) = (dense.center[s], normal(dense.tangent[s]));
        let lateral = |q: [f32; 2]| (q[0] - c[0]) * nk[0] + (q[1] - c[1]) * nk[1];
        if lateral(p).abs() > tol.lateral {
            return false;
        }
        let np = normal(t);
        (0..2).all(|side| {
            let offset = la[side] * (1. - u) + lb[side] * u;
            let actual = lateral([p[0] + np[0] * offset, p[1] + np[1] * offset]);
            let wanted = dense.bounds[s][side];
            let outward = if side == 0 {
                wanted - actual
            } else {
                actual - wanted
            };
            outward <= tol.outward && -outward <= tol.inward
        })
    })
}

/// Greedy sparse nodes reproducing the dense corridor, at most `limit`.
pub fn nodes(dense: &Dense, limit: usize) -> Vec<Record> {
    let n = dense.center.len();
    // An open route ends on its last station instead of wrapping to the first.
    let end = if dense.closed { n } else { n - 1 };
    // A pit lane can be a car width and half a unit between scenery, too
    // tight for the racing line's spline tolerance.
    let mut tol = Tolerance {
        lateral: if dense.closed { 0.2 } else { 0.05 },
        outward: 0.15,
        inward: 1.,
        spacing: if dense.closed { 40. } else { 20. },
    };
    loop {
        let mut chosen = vec![0];
        let mut i = 0;
        while i < end {
            let mut j = i + 1;
            while j < end && segment_fits(dense, i, j + 1, &tol) {
                j += 1;
            }
            if j >= end {
                break;
            }
            chosen.push(j);
            i = j;
        }
        if !dense.closed {
            chosen.push(end);
        }
        if chosen.len() <= limit {
            return chosen
                .into_iter()
                .map(|i| {
                    let (p, t, b) = (dense.center[i], dense.tangent[i], dense.bounds[i]);
                    Record {
                        kind: 0,
                        style: 0,
                        values: vec![
                            p[0],
                            p[1],
                            t[0].atan2(t[1]).to_degrees().rem_euclid(360.),
                            b[0].min(-0.5),
                            b[1].max(0.5),
                        ],
                    }
                })
                .collect();
        }
        tol.lateral *= 1.5;
        tol.outward *= 1.5;
        tol.inward *= 1.5;
    }
}

/// Replace every node of the racing line or pit route.
pub fn write(document: &mut Gr2, layer: Layer, records: &[Record]) -> Result<()> {
    let least = if layer == Layer::Racing { 3 } else { 2 };
    ensure!(
        (least..=layer.limit()).contains(&records.len()),
        "Converted route has an invalid node count"
    );
    let mut bytes = (records.len() as u32).to_le_bytes().to_vec();
    for r in records {
        ensure!(
            r.values.len() == 5 && r.values.iter().all(|v| v.is_finite()),
            "Converted route node is not finite"
        );
        bytes.extend(r.values.iter().flat_map(|v| v.to_le_bytes()));
    }
    document.sections[layer.section()] = Arc::new(bytes);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slope_limit_erodes_a_notch_on_both_sides_and_across_the_seam() {
        let mut values = vec![5.; 12];
        values[0] = 0.;
        let mut open = values.clone();
        limit_slope(&mut values, 1., true);
        assert_eq!(values, [0., 1., 2., 3., 4., 5., 5., 5., 4., 3., 2., 1.]);
        // An open route has no seam: the far end only erodes toward its own notch.
        open[11] = 1.;
        limit_slope(&mut open, 1., false);
        assert_eq!(open, [0., 1., 2., 3., 4., 5., 5., 5., 4., 3., 2., 1.]);
    }

    #[test]
    fn sparse_nodes_reproduce_a_circular_corridor_through_the_game_spline() {
        let n = 314;
        let center: Vec<[f32; 2]> = (0..n)
            .map(|i| {
                let a = i as f32 / n as f32 * std::f32::consts::TAU;
                [100. + 50. * a.cos(), 100. + 50. * a.sin()]
            })
            .collect();
        let dense = Dense {
            tangent: tangents(&center, true),
            center,
            bounds: vec![[-4., 6.]; n],
            closed: true,
        };
        let records = nodes(&dense, 255);
        assert!((3..=12).contains(&records.len()), "{}", records.len());
        for (a, b) in records.iter().zip(records.iter().cycle().skip(1)) {
            let tangent = |r: &Record| {
                let h = r.values[2].to_radians();
                [h.sin(), h.cos()]
            };
            let (pa, pb) = ([a.values[0], a.values[1]], [b.values[0], b.values[1]]);
            let chord = (pb[0] - pa[0]).hypot(pb[1] - pa[1]);
            assert!(chord <= 40.);
            for k in 1..10 {
                let (p, _) = hermite(
                    pa,
                    tangent(a).map(|v| v * chord),
                    pb,
                    tangent(b).map(|v| v * chord),
                    k as f32 / 10.,
                );
                let radius = (p[0] - 100.).hypot(p[1] - 100.);
                assert!((radius - 50.).abs() < 0.25, "{radius}");
            }
            assert_eq!(a.values[3..], [-4., 6.]);
        }
    }

    use super::super::tests::converted;

    #[test]
    fn converted_corridor_stays_on_the_course_and_fits_the_route_limit() {
        let (mut document, line, pit) = converted("kaward");
        let survey = Survey::new(&document, &line, &pit).unwrap();
        let dense = survey.corridor(&Params::default());
        let on_course = dense
            .center
            .iter()
            .filter(|p| survey.ground.driveable_at(**p))
            .count();
        assert!(on_course * 100 >= dense.center.len() * 99);
        for (&p, (&t, &[l, r])) in dense
            .center
            .iter()
            .zip(dense.tangent.iter().zip(&dense.bounds))
        {
            assert!(l < 0. && r > 0. && r - l >= MIN_WIDTH - 1e-3);
            // Only the minimum width may push a boundary into a footprint.
            for (sign, edge) in [(-1f32, -l), (1., r)] {
                let d = normal(t).map(|v| v * sign);
                assert!(edge < survey.ground.object_hit(p, d) || edge <= MIN_WIDTH * 0.5 + 0.5);
            }
        }
        let records = nodes(&dense, Layer::Racing.limit());
        write(&mut document, Layer::Racing, &records).unwrap();
        assert_eq!(document.count(Layer::Racing), records.len());
        document.game_track().unwrap();
        assert!(write(&mut document, Layer::Racing, &records[..2]).is_err());
    }

    #[test]
    fn pit_corridor_keeps_its_ends_and_width_and_writes_an_open_route() {
        let (mut document, line, pit) = converted("kaward");
        let survey = Survey::new(&document, &line, &pit).unwrap();
        let dense = survey.pit_corridor(&[[1.2, 2.4]]).unwrap();
        assert!(!dense.closed);
        // Both ends stay where the GR1 pit line joins the racing route.
        assert_eq!(dense.center[0], pit[0]);
        assert_eq!(dense.center.last(), pit.last());
        for &[l, r] in &dense.bounds {
            assert!(l < 0. && r > 0. && r - l >= pit_width(1.2) - 1e-3);
        }
        let records = nodes(&dense, Layer::PitRoute.limit());
        let position = |r: &Record| [r.values[0], r.values[1]];
        assert_eq!(position(&records[0]), pit[0]);
        assert_eq!(Some(position(records.last().unwrap())), pit.last().copied());
        write(&mut document, Layer::PitRoute, &records).unwrap();
        assert_eq!(document.count(Layer::PitRoute), records.len());
        document.game_track().unwrap();
        assert!(write(&mut document, Layer::PitRoute, &records[..1]).is_err());
        let survey = Survey::new(&document, &line, &[]).unwrap();
        assert!(survey.pit_corridor(&[[1.2, 2.4]]).is_err());
    }
}
