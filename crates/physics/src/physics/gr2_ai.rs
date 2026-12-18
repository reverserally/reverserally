//! GR2-authored route interpretation and independent deterministic driving state.
use super::{
    records::Vehicle,
    shared::Shared,
    state_bytes::{Reader, Writer},
    world::World,
};
use crate::assets::track::Track;
use anyhow::{Context as _, Result, ensure};
use serde::{Deserialize, Serialize};
pub mod aggression;
#[cfg(test)]
mod aggression_tests;
pub mod consistency;
#[cfg(test)]
mod cooldown_tests;
pub mod corridor;
mod grip;
mod merge;
#[cfg(test)]
mod optimization_tests;
#[cfg(test)]
mod passing_tests;
mod pedals;
pub mod pit;
#[cfg(test)]
mod pit_tests;
mod planner;
/// The browser host starts the workers and supplies their wake hook.
#[cfg(all(target_arch = "wasm32", target_feature = "atomics"))]
pub use planner::workers as forecast_workers;
mod racing_line;
mod rejoin;
mod route_cache;
#[cfg(test)]
mod start_tests;
#[cfg(test)]
mod straight_tests;
mod traffic;

const COOLDOWN_SPEED: f32 = 18.;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, clap::ValueEnum)]
#[serde(rename_all = "lowercase")]
pub enum Planning {
    #[default]
    Full,
    Economy,
}

pub fn configure_planning(world: &mut World, planning: Planning) -> Result<()> {
    ensure!(
        world.tick == 0,
        "AI planning must be captured before driving"
    );
    if let Some(ai) = &mut world.gr2_ai {
        ai.planning = planning;
    }
    Ok(())
}

/// Read-only planner evidence for the native driving assessment tool.
pub fn inspect_planner(world: &World, slot: usize) -> Result<serde_json::Value> {
    ensure!(
        world.gr2_ai.is_some() && slot < world.cars.len(),
        "Invalid GR2 planner inspection"
    );
    Ok(planner::inspect(world, slot))
}

#[cfg(test)]
pub(crate) fn assert_planner_isolated(world: &World, slot: usize) {
    let before = world.fields();
    let steps = planner::count_steps(|| {
        planner::choose(world, slot);
    });
    assert!(steps <= planner::MAX_STEPS);
    assert_eq!(world.fields(), before);
    planner::assert_serial_equivalence(world, slot);
    assert_eq!(world.fields(), before);
}

#[cfg(test)]
pub(crate) fn assert_tick_prediction_budget(f: impl FnOnce()) {
    assert!(
        planner::count_steps(f) <= planner::MAX_STEPS,
        "A tick may forecast at most one car with the fixed candidate budget"
    );
}

#[derive(Clone, Debug)]
pub struct Sample {
    pub position: [f32; 2],
    pub tangent: [f32; 2],
    pub distance: f32,
    pub curvature: f32,
    pub left: f32,
    pub right: f32,
    pub clearance: f32,
    pub crest: f32,
    /// Lateral translation room with a rotation envelope around scenery and
    /// the fixed corridor's 0.5 m margin, indexed left/right. During load-time
    /// line fitting this temporarily measures the aligned footprint instead.
    pub cut_room: [f32; 2],
    /// Passing room tapered before narrow sections so an offset path never
    /// snaps sideways at an apex or a scenery clearance notch.
    pub passing_room: [f32; 2],
}

#[derive(Clone, Debug)]
pub struct Route {
    pub closed: bool,
    pub samples: Vec<Sample>,
    pub length: f32,
    /// Derived from the selected car; stored with immutable route identity.
    pub limits: [f32; 3],
    pub corridor: corridor::Corridor,
}

impl Route {
    fn measure_cut_room(&mut self, world: &World, envelope: bool) {
        for i in 0..self.samples.len() {
            let s = &self.samples[i];
            let room = [-1., 1.].map(|sign| {
                let mut room = 0.;
                for k in 1..=16 {
                    let shift = k as f32 * 0.25;
                    let p = [
                        s.position[0] + sign * shift * s.tangent[1],
                        s.position[1] - sign * shift * s.tangent[0],
                    ];
                    let body = corridor::rectangle(
                        p,
                        s.tangent,
                        world.cars[0].param(0x10),
                        world.cars[0].param(0x18),
                    );
                    if self.corridor.clearance(&body, i) < 0.5
                        || !Route::scenery_clear_shape(
                            world,
                            &world.cars[0],
                            p,
                            s.tangent,
                            envelope,
                        )
                    {
                        break;
                    }
                    room = shift;
                }
                room
            });
            self.samples[i].cut_room = room;
        }
        let measured: Vec<_> = self
            .samples
            .iter()
            .map(|s| (s.distance, s.cut_room))
            .collect();
        for s in &mut self.samples {
            s.passing_room = s.cut_room;
            for &(distance, room) in &measured {
                let delta = (distance - s.distance).abs();
                let delta = if self.closed {
                    delta.min(self.length - delta)
                } else {
                    delta
                };
                for (side, available) in room.into_iter().enumerate() {
                    s.passing_room[side] = s.passing_room[side].min(available + delta * 0.12);
                }
            }
        }
    }

    fn smooth_corners(&mut self, world: &World) {
        // Preserve the established launch/landing trajectory on turning crests.
        // Ground-projected clearance alone cannot validate a different jump.
        if self.samples.iter().any(|s| s.crest > 0.1) {
            return;
        }
        let original = self.samples.clone();
        let n = original.len();
        let mut room: Vec<_> = original
            .iter()
            .map(|s| {
                let tight_distance = original
                    .iter()
                    .filter(|p| p.curvature.abs() > 0.09)
                    .map(|p| {
                        let d = (p.distance - s.distance).abs();
                        d.min(self.length - d)
                    })
                    .fold(f32::INFINITY, f32::min);
                let reserve = 0.25 + 0.75 * ((35. - tight_distance) / 15.).clamp(0., 1.);
                s.cut_room.map(|r| (r - reserve).max(0.))
            })
            .collect();
        // Broad bends can use nearly all measured translation room. Retain a
        // metre around tight turns (radius below about 11 m), easing back over
        // the approach/exit so additional width does not kink a hairpin setup.
        // Changing a tangent can expose a body corner to scenery even when its
        // center fits. Pin that neighborhood and solve again, at most four times.
        for _ in 0..4 {
            for (s, p) in self
                .samples
                .iter_mut()
                .zip(racing_line::smooth(&original, &room))
            {
                s.position = p;
            }
            self.remeasure();
            let invalid: Vec<_> = self
                .samples
                .iter()
                .enumerate()
                .filter_map(|(i, s)| {
                    let clearance = self.corridor.clearance(
                        &corridor::rectangle(
                            s.position,
                            s.tangent,
                            world.cars[0].param(0x10),
                            world.cars[0].param(0x18),
                        ),
                        i,
                    );
                    (clearance < original[i].clearance.min(0.75)
                        || !Self::scenery_clear(world, s.position, s.tangent))
                    .then_some(i)
                })
                .collect();
            if invalid.is_empty() {
                for (s, a) in self.samples.iter_mut().zip(&original) {
                    let offset = (s.position[0] - a.position[0]) * a.tangent[1]
                        - (s.position[1] - a.position[1]) * a.tangent[0];
                    s.left = a.left - offset;
                    s.right = a.right - offset;
                }
                return;
            }
            for i in invalid {
                for k in 0..=8 {
                    room[(i + n + k - 4 % n) % n] = [0.; 2];
                }
            }
        }
        self.samples = original;
        self.remeasure();
    }
    fn scenery_clear(world: &World, position: [f32; 2], tangent: [f32; 2]) -> bool {
        Self::scenery_clear_for(world, &world.cars[0], position, tangent)
    }
    fn scenery_clear_for(
        world: &World,
        car: &Vehicle,
        position: [f32; 2],
        tangent: [f32; 2],
    ) -> bool {
        Self::scenery_clear_shape(world, car, position, tangent, false)
    }
    fn scenery_clear_shape(
        world: &World,
        car: &Vehicle,
        position: [f32; 2],
        tangent: [f32; 2],
        envelope: bool,
    ) -> bool {
        let (center, radius) = Self::scenery_query(world, car, position, tangent);
        let candidates = world.objects.clearance_candidates(center, radius);
        Self::scenery_clear_among(
            world,
            car,
            position,
            tangent,
            envelope,
            center[1],
            &candidates,
        )
    }
    /// Body centre at clearance height and broad-phase radius for one footprint.
    fn scenery_query(
        world: &World,
        car: &Vehicle,
        position: [f32; 2],
        tangent: [f32; 2],
    ) -> ([f32; 3], f32) {
        let [x, z] = position;
        let y = world.heightmap.height([x, 0., z], true) + car.param(0x14);
        // Include the full rotated body and the 0.6 m clearance padding on
        // both object axes, including the more conservative envelope query.
        // Cached local bounds also need the literal vertical clearance extent.
        // Keep the exact ordered narrow phase below for all nearby objects.
        let radius = ((car.param(0x10) + car.param(0x18)) * (tangent[0].abs() + tangent[1].abs())
            + 2.)
            .max(car.param(0x14));
        ([x, y, z], radius)
    }
    /// The exact narrow phase over one footprint's broad-phase candidates.
    fn scenery_clear_among(
        world: &World,
        car: &Vehicle,
        position: [f32; 2],
        tangent: [f32; 2],
        envelope: bool,
        y: f32,
        candidates: &[usize],
    ) -> bool {
        let half_width = car.param(0x10);
        let half_length = car.param(0x18);
        let normal = [tangent[1], -tangent[0]];
        let [x, z] = position;
        #[cfg(test)]
        optimization_tests::count(|work| {
            if optimization_tests::in_merge() {
                work.merge_scenery_candidates += candidates.len() as u64;
            }
        });
        // A box can reject the body only when the body centre lies within its
        // part box, expanded by the rotated body extents plus 0.6 m on both
        // object axes. That expanded box stays within the parts' radius plus
        // the body's half length and width (scaled by the tangent length) and
        // 0.6·√2 m. The margins also cover the index's unit-frame tolerance.
        let tangent_length = tangent[0].hypot(tangent[1]);
        let reach = (half_length + half_width) * tangent_length + 0.85;
        #[cfg(test)]
        let reach = if optimization_tests::reference() {
            f32::INFINITY
        } else {
            reach
        };
        for &id in candidates {
            if let Some([cx, cz, parts]) = world.objects.clearance_reach(id) {
                let limit = (parts + reach) * 1.001 + 0.05;
                if (cx - x).powi(2) + (cz - z).powi(2) >= limit * limit {
                    #[cfg(test)]
                    optimization_tests::count(|work| work.scenery_reach_skips += 1);
                    continue;
                }
            }
            let o = &world.objects[id];
            // GR2 also admits these original point-contact families.
            // Use their physical radii, not a broad-phase bounding box.
            let point = match o.raw[0] {
                10 | 172 => Some((0.7, 0.)),
                9 => Some((1.5, -0.8)),
                24 => Some((0.7, 0.)),
                8 => Some((0.15, 0.)),
                7 if o.raw[2] == 1 => Some((0.15, 0.)),
                26 => Some((0.2, 0.)),
                _ => None,
            };
            if let Some((radius, vertical)) = point {
                let origin = o.vec(4);
                let dx = origin[0] - x;
                let dz = origin[2] - z;
                let along = ((dx * tangent[0] + dz * tangent[1]).abs() - half_length).max(0.);
                let across = ((dx * normal[0] + dz * normal[1]).abs() - half_width).max(0.);
                let height = ((y - origin[1] - vertical).abs() - car.param(0x14)).max(0.);
                if along * along + across * across + height * height < (radius + 0.6f32).powi(2) {
                    return false;
                }
                continue;
            }
            let spec = crate::gr2_objects::get(o.raw[0]);
            if spec.is_some_and(|s| {
                matches!(s.source, 46 | 50) || crate::gr2_objects::crossings::is_crossing(s.source)
            }) || o.raw[2] == 1 && crate::gr1_objects::crossing(o.raw[0])
            {
                continue;
            }
            let parts = if o.raw[2] == 1 {
                crate::gr1_objects::colliders(o.raw[0], o.raw[1])
            } else if let Some(spec) = spec {
                spec.styles[o.raw[1] as usize].colliders()
            } else {
                continue;
            };
            let axis = o.vec(16);
            let origin = o.vec(4);
            // Tilted frames otherwise reconstruct the same three basis vectors
            // for every point/direction transform in every forecast query.
            let axes = (axis[1] != 0.)
                .then(|| world.objects.clearance_axes(id))
                .flatten();
            let to_local = |p: [f32; 3], origin: [f32; 3]| {
                if let Some(axes) = axes {
                    let p: [f32; 3] = std::array::from_fn(|i| p[i] - origin[i]);
                    axes.map(|e| p[0] * e[0] + p[1] * e[1] + p[2] * e[2])
                } else {
                    crate::gr2_objects::local(p, origin, axis)
                }
            };
            let local = to_local([x, y, z], origin);
            let f = to_local([tangent[0], 0., tangent[1]], [0.; 3]);
            let r = to_local([normal[0], 0., normal[1]], [0.; 3]);
            let ex = f[0].abs() * half_length + r[0].abs() * half_width + 0.6;
            let ez = f[2].abs() * half_length + r[2].abs() * half_width + 0.6;
            if let Some(solid) =
                spec.and_then(|s| crate::gr2_objects::round::solid(s.source, o.raw[1]))
            {
                let b = solid.bounds;
                if local[1] + car.param(0x14) < b.min[1]
                    || local[1] - car.param(0x14) > b.max[1]
                    || local[0] <= b.min[0] - ex
                    || local[0] >= b.max[0] + ex
                    || local[2] <= b.min[2] - ez
                    || local[2] >= b.max[2] + ez
                {
                    continue;
                }
                // Test the footprint against each outward edge normal, then
                // the car's own axes. Keep the same clearance as for walls.
                let outline = &solid.footprint;
                let dot = |a: [f32; 3], b: [f32; 3]| a[0] * b[0] + a[2] * b[2];
                let outside = outline
                    .iter()
                    .zip(outline.iter().cycle().skip(1))
                    .any(|(a, b)| {
                        let n = [b[2] - a[2], 0., a[0] - b[0]];
                        dot(local, n) - dot(*a, n)
                            >= dot(f, n).abs() * half_length
                                + dot(r, n).abs() * half_width
                                + 0.6 * dot(n, n).sqrt()
                    });
                if outside {
                    continue;
                }
                if !envelope
                    && [(f, half_length), (r, half_width)]
                        .iter()
                        .any(|&(axis, half)| {
                            [-1., 1.].iter().any(|&sign| {
                                outline.iter().all(|p| {
                                    sign * (dot(*p, axis) - dot(local, axis)) >= half + 0.6
                                })
                            })
                        })
                {
                    continue;
                }
                return false;
            }
            for b in parts {
                if local[1] + car.param(0x14) < b.min[1] || local[1] - car.param(0x14) > b.max[1] {
                    continue;
                }
                if local[0] > b.min[0] - ex
                    && local[0] < b.max[0] + ex
                    && local[2] > b.min[2] - ez
                    && local[2] < b.max[2] + ez
                {
                    // A rotated car's box in object coordinates can overlap an
                    // object corner while the actual footprint clears it. Check
                    // the car's axes too before rejecting that apex.
                    let center = [(b.min[0] + b.max[0]) * 0.5, (b.min[2] + b.max[2]) * 0.5];
                    let half = [(b.max[0] - b.min[0]) * 0.5, (b.max[2] - b.min[2]) * 0.5];
                    let delta = [center[0] - local[0], center[1] - local[2]];
                    let separated =
                        Self::separated_on_car_axes(delta, half, [f, r], [half_length, half_width]);
                    if envelope || !separated {
                        return false;
                    }
                }
            }
        }
        true
    }

    fn separated_on_car_axes(
        delta: [f32; 2],
        box_half: [f32; 2],
        axes: [[f32; 3]; 2],
        extents: [f32; 2],
    ) -> bool {
        axes.into_iter().zip(extents).any(|(axis, extent)| {
            (delta[0] * axis[0] + delta[1] * axis[2]).abs()
                > extent + 0.6 + box_half[0] * axis[0].abs() + box_half[1] * axis[2].abs()
        })
    }

    fn constrain_corridor(&mut self, world: &World) -> Result<()> {
        let car = &world.cars[0];
        let width = car.param(0x10);
        let length = car.param(0x18);
        for (i, s) in self.corridor.sections.iter().enumerate() {
            ensure!(
                (s.right[0] - s.left[0]).hypot(s.right[1] - s.left[1]) >= 2. * width + 0.7,
                "GR2 corridor at sample {i} is too narrow for this car and its 0.35 m safety margin"
            );
        }
        for _ in 0..6 {
            let mut changed = false;
            for i in 0..self.samples.len() {
                let s = &self.samples[i];
                let clearance = |p| {
                    self.corridor
                        .clearance(&corridor::rectangle(p, s.tangent, width, length), i)
                };
                if clearance(s.position) >= 0.35 {
                    continue;
                }
                // The pit/racing union admits the preserved open endpoints.
                if !self.closed && (i == 0 || i + 1 == self.samples.len()) {
                    continue;
                }
                let fixed = &self.corridor.sections[i];
                let dx = fixed.right[0] - fixed.left[0];
                let dz = fixed.right[1] - fixed.left[1];
                let span = dx.hypot(dz);
                let candidate = (1..=(span * 10.).ceil() as usize).find_map(|k| {
                    [-1., 1.].into_iter().find_map(|sign| {
                        let distance = sign * k as f32 * 0.1;
                        let p = [
                            s.position[0] + distance * dx / span,
                            s.position[1] + distance * dz / span,
                        ];
                        (clearance(p) >= 0.4 && Self::scenery_clear(world, p, s.tangent))
                            .then_some(p)
                    })
                });
                let p = candidate.with_context(|| {
                    format!("No whole-car path fits GR2 corridor near sample {i}")
                })?;
                self.samples[i].position = p;
                changed = true;
            }
            if !changed {
                break;
            }
            self.remeasure();
        }
        for (i, s) in self.samples.iter_mut().enumerate() {
            s.clearance = self.corridor.clearance(
                &corridor::rectangle(s.position, s.tangent, width, length),
                i,
            );
            ensure!(
                s.clearance >= 0.3
                    || (!self.closed && (i == 0 || i + 1 == self.corridor.sections.len())),
                "GR2 corridor cannot accommodate the planned whole-car path at sample {i}"
            );
        }
        // Preview landing direction while tyres still have steering authority.
        // Estimate crest curvature over a four-metre support span; do not assume
        // every authored jump should be driven as a grounded terrain contour.
        let mut turn_risks = Vec::with_capacity(self.samples.len());
        for i in 0..self.samples.len() {
            let s = &self.samples[i];
            let height = |distance| {
                let p = self.position(distance);
                world.heightmap.height([p[0], 0., p[1]], true)
            };
            let h = height(s.distance);
            let before = height(s.distance - 2.);
            let after = height(s.distance + 2.);
            let grade = (after - before) / 4.;
            let crest = ((2. * h - before - after) / 4. / (1. + grade * grade).powf(1.5)).max(0.);
            let turn_risk = (1..=12)
                .map(|k| {
                    let ahead = self.position(s.distance + k as f32 * 2.);
                    ((ahead[0] - s.position[0]) * s.tangent[1]
                        - (ahead[1] - s.position[1]) * s.tangent[0])
                        .abs()
                })
                .fold(0., f32::max)
                > s.clearance;
            turn_risks.push(turn_risk);
            self.samples[i].crest = crest;
        }
        for i in 0..self.samples.len() {
            let needs_steering = self.samples.iter().zip(&turn_risks).any(|(s, &risk)| {
                let d = (s.distance - self.samples[i].distance + self.length * 0.5)
                    .rem_euclid(self.length)
                    - self.length * 0.5;
                risk && d.abs() <= 6.
            });
            if !needs_steering {
                self.samples[i].crest = 0.;
            }
        }
        // Front/rear wheels meet a crest before/after the centre. Keep its
        // preview across that support span instead of a single sample.
        let crests: Vec<_> = self.samples.iter().map(|s| s.crest).collect();
        for i in 0..self.samples.len() {
            self.samples[i].crest = self
                .samples
                .iter()
                .zip(&crests)
                .filter_map(|(s, &c)| {
                    let d = (s.distance - self.samples[i].distance + self.length * 0.5)
                        .rem_euclid(self.length)
                        - self.length * 0.5;
                    (d.abs() <= length + 1.).then_some(c)
                })
                .fold(0., f32::max);
        }
        Ok(())
    }
    /// Start from a path clear of the rotation envelope around solid GR2 boxes.
    /// Subsequent line fitting can tighten this seed using the aligned footprint.
    fn clear_scenery(&mut self, world: &World) {
        let car = &world.cars[0];
        let half_width = car.param(0x10);
        let n = self.samples.len();
        let mut offsets = vec![0f32; n];
        for (i, s) in self.samples.iter().enumerate() {
            let normal = [s.tangent[1], -s.tangent[0]];
            let clear = |offset: f32| {
                Self::scenery_clear_shape(
                    world,
                    car,
                    [
                        s.position[0] + normal[0] * offset,
                        s.position[1] + normal[1] * offset,
                    ],
                    s.tangent,
                    true,
                )
            };
            if clear(0.) {
                continue;
            }
            for k in 1..=40 {
                let distance = k as f32 * 0.25;
                if let Some(offset) = [-distance, distance].into_iter().find(|&o| {
                    o >= s.left + half_width + 0.3 && o <= s.right - half_width - 0.3 && clear(o)
                }) {
                    offsets[i] = offset;
                    break;
                }
            }
        }
        // Extend each required displacement smoothly along the route. Choosing
        // the strongest envelope prevents alternating sides around one object.
        let mut smooth = offsets.clone();
        for (i, s) in self.samples.iter().enumerate() {
            for (j, &offset) in offsets.iter().enumerate().filter(|(_, o)| o.abs() > 0.01) {
                let delta = if self.closed {
                    ((s.distance - self.samples[j].distance + self.length * 0.5)
                        .rem_euclid(self.length)
                        - self.length * 0.5)
                        .abs()
                } else {
                    (s.distance - self.samples[j].distance).abs()
                };
                let weight = if delta < 14. {
                    0.5 + 0.5 * (std::f32::consts::PI * delta / 14.).cos()
                } else {
                    0.
                };
                let candidate = offset * weight;
                if candidate.abs() > smooth[i].abs() {
                    smooth[i] = candidate;
                }
            }
        }
        if smooth.iter().all(|s| s.abs() < 0.001) {
            return;
        }
        // Remove quarter-unit clearance quantization before measuring curvature.
        // The margin above leaves room for this short, symmetric smoothing.
        for _ in 0..8 {
            let previous = smooth.clone();
            for i in 0..n {
                let before = if self.closed {
                    (i + n - 1) % n
                } else {
                    i.saturating_sub(1)
                };
                let after = if self.closed {
                    (i + 1) % n
                } else {
                    (i + 1).min(n - 1)
                };
                smooth[i] = (previous[before] + 2. * previous[i] + previous[after]) * 0.25;
            }
        }
        for (s, offset) in self.samples.iter_mut().zip(smooth) {
            let low = s.left + half_width + 0.3;
            let high = s.right - half_width - 0.3;
            let mut offset = if low <= high {
                offset.clamp(low, high)
            } else {
                0.
            };
            if !self.closed {
                offset *= (s.distance.min(self.length - s.distance) / 5.).clamp(0., 1.);
            }
            s.position[0] += s.tangent[1] * offset;
            s.position[1] -= s.tangent[0] * offset;
            s.left -= offset;
            s.right -= offset;
        }
        self.remeasure();
    }
    fn remeasure(&mut self) {
        let n = self.samples.len();
        let positions: Vec<_> = self.samples.iter().map(|s| s.position).collect();
        let mut distance = 0.;
        for i in 0..n {
            let previous = positions[(i + n - 1) % n];
            let span = 3.min((n - 1) / 2);
            let a = positions[if self.closed {
                (i + n - span) % n
            } else {
                i.saturating_sub(span)
            }];
            let b = positions[i];
            let c = positions[if self.closed {
                (i + span) % n
            } else {
                (i + span).min(n - 1)
            }];
            if i > 0 {
                distance += (b[0] - previous[0]).hypot(b[1] - previous[1]);
            }
            self.samples[i].distance = distance;
            let ab = [b[0] - a[0], b[1] - a[1]];
            let bc = [c[0] - b[0], c[1] - b[1]];
            let ac = [c[0] - a[0], c[1] - a[1]];
            let norm = ac[0].hypot(ac[1]).max(0.001);
            if self.closed || (i > 0 && i + 1 < n) {
                self.samples[i].tangent = ac.map(|x| x / norm);
            }
            self.samples[i].curvature = 2. * (ab[0] * bc[1] - ab[1] * bc[0])
                / (ab[0].hypot(ab[1]) * bc[0].hypot(bc[1]) * norm).max(0.0001);
        }
        self.length = distance
            + if self.closed {
                (positions[n - 1][0] - positions[0][0]).hypot(positions[n - 1][1] - positions[0][1])
            } else {
                0.
            };
    }
    pub fn new(points: &[[f32; 2]], guidance: &[[f32; 3]]) -> Result<Self> {
        Self::build(points, guidance, true)
    }
    pub fn open(points: &[[f32; 2]], guidance: &[[f32; 3]]) -> Result<Self> {
        Self::build(points, guidance, false)
    }
    fn build(points: &[[f32; 2]], guidance: &[[f32; 3]], closed: bool) -> Result<Self> {
        ensure!(
            points.len() >= if closed { 3 } else { 2 } && points.len() == guidance.len(),
            "GR2 controller requires positions and authored guidance for at least three nodes"
        );
        let mut samples: Vec<Sample> = Vec::new();
        let mut distance = 0.;
        for i in 0..points.len() - usize::from(!closed) {
            let j = (i + 1) % points.len();
            let a = points[i];
            let b = points[j];
            let chord = (b[0] - a[0]).hypot(b[1] - a[1]);
            ensure!(
                chord > 0.01 && chord.is_finite(),
                "Degenerate GR2 route segment"
            );
            for g in [guidance[i], guidance[j]] {
                ensure!(
                    g.iter().all(|v| v.is_finite())
                        && g[1] <= 0.
                        && g[2] >= 0.
                        && g[1] < g[2]
                        && g[1].abs().max(g[2].abs()) <= 1024.,
                    "Invalid GR2 guidance corridor"
                );
            }
            let tangent = |heading: f32| {
                let h = heading.to_radians();
                [h.sin() * chord, h.cos() * chord]
            };
            let ta = tangent(guidance[i][0]);
            let tb = tangent(guidance[j][0]);
            let count = (chord / 1.0).ceil() as usize;
            for k in 0..count + usize::from(!closed && j == points.len() - 1) {
                let t = k as f32 / count as f32;
                let t2 = t * t;
                let t3 = t2 * t;
                let position = std::array::from_fn(|d| {
                    (2. * t3 - 3. * t2 + 1.) * a[d]
                        + (t3 - 2. * t2 + t) * ta[d]
                        + (-2. * t3 + 3. * t2) * b[d]
                        + (t3 - t2) * tb[d]
                });
                let derivative: [f32; 2] = std::array::from_fn(|d| {
                    (6. * t2 - 6. * t) * a[d]
                        + (3. * t2 - 4. * t + 1.) * ta[d]
                        + (-6. * t2 + 6. * t) * b[d]
                        + (3. * t2 - 2. * t) * tb[d]
                });
                let second: [f32; 2] = std::array::from_fn(|d| {
                    (12. * t - 6.) * a[d]
                        + (6. * t - 4.) * ta[d]
                        + (-12. * t + 6.) * b[d]
                        + (6. * t - 2.) * tb[d]
                });
                let norm = derivative[0].hypot(derivative[1]);
                ensure!(norm > 0.001, "GR2 route contains a cusp");
                if let Some(prev) = samples.last() {
                    distance +=
                        (position[0] - prev.position[0]).hypot(position[1] - prev.position[1]);
                }
                samples.push(Sample {
                    position,
                    tangent: derivative.map(|v| v / norm),
                    distance,
                    curvature: (derivative[0] * second[1] - derivative[1] * second[0])
                        / (norm * norm * norm),
                    left: guidance[i][1] * (1. - t) + guidance[j][1] * t,
                    right: guidance[i][2] * (1. - t) + guidance[j][2] * t,
                    clearance: 0.,
                    crest: 0.,
                    cut_room: [0.; 2],
                    passing_room: [0.; 2],
                });
            }
        }
        let a = &samples[0];
        let b = samples.last().unwrap();
        let length = distance
            + if closed {
                (a.position[0] - b.position[0]).hypot(a.position[1] - b.position[1])
            } else {
                0.
            };
        ensure!(
            length.is_finite() && length > 1.,
            "Invalid GR2 route length"
        );
        Ok(Self {
            closed,
            corridor: corridor::Corridor::with_topology(&samples, length, closed),
            samples,
            length,
            limits: [34., 22., 18.],
        })
    }
    pub fn sample(&self, distance: f32) -> &Sample {
        let s = self.distance(distance);
        let i = self
            .samples
            .partition_point(|p| p.distance <= s)
            .saturating_sub(1);
        &self.samples[i]
    }
    // Preserve authored sample order while skipping the part of the lap beyond
    // the lookahead. Using the original wrapped subtraction in the binary
    // searches also preserves inclusion at floating-point boundary values.
    fn forward_candidates(
        &self,
        progress: f32,
        horizon: f32,
    ) -> impl Iterator<Item = (usize, &Sample)> {
        let ranges =
            if self.closed && (0. ..=self.length).contains(&progress) && horizon.is_finite() {
                let split = self.samples.partition_point(|s| s.distance < progress);
                let nearby =
                    |s: &Sample| wrap_route_delta(s.distance - progress, self.length) <= horizon;
                let before = self.samples[..split].partition_point(nearby);
                let after = self.samples[split..].partition_point(nearby);
                [0..before, split..split + after]
            } else {
                [0..self.samples.len(), 0..0]
            };
        ranges.into_iter().flatten().map(|i| (i, &self.samples[i]))
    }

    // Split the centered wrap into monotone sections, then locate the exact
    // interval in each section. Iteration stays in authored order, including
    // ties at crossings and all floating-point wrap boundaries.
    fn local_candidates(
        &self,
        progress: Option<f32>,
        low: f32,
        high: f32,
    ) -> impl Iterator<Item = (usize, &Sample)> {
        let ranges = if let Some(progress) = progress.filter(|p| (0. ..=self.length).contains(p)) {
            let raw = |s: &Sample| s.distance - progress + self.length * 0.5;
            let along = |s: &Sample| wrap_route_delta(raw(s), self.length) - self.length * 0.5;
            let negative = self.samples.partition_point(|s| raw(s) < 0.);
            let positive = self.samples.partition_point(|s| raw(s) < self.length);
            [
                0..negative,
                negative..positive,
                positive..self.samples.len(),
            ]
            .map(|range| {
                let samples = &self.samples[range.clone()];
                let start = samples.partition_point(|s| along(s) < low);
                let end = samples.partition_point(|s| along(s) <= high);
                range.start + start..range.start + end
            })
        } else {
            [0..self.samples.len(), 0..0, 0..0]
        };
        ranges.into_iter().flatten().map(|i| (i, &self.samples[i]))
    }

    pub fn bytes(&self) -> Vec<u8> {
        let mut w = Writer::default();
        w.bool(self.closed);
        w.f32(self.length);
        self.corridor.bytes(&mut w);
        for v in self.limits {
            w.f32(v);
        }
        w.usize(self.samples.len());
        for p in &self.samples {
            for f in [
                p.position[0],
                p.position[1],
                p.tangent[0],
                p.tangent[1],
                p.distance,
                p.curvature,
                p.left,
                p.right,
                p.clearance,
                p.crest,
                p.cut_room[0],
                p.cut_room[1],
                p.passing_room[0],
                p.passing_room[1],
            ] {
                w.f32(f);
            }
        }
        w.0
    }
    pub fn position(&self, distance: f32) -> [f32; 2] {
        let s = self.distance(distance);
        let i = self
            .samples
            .partition_point(|p| p.distance <= s)
            .saturating_sub(1);
        let a = &self.samples[i];
        if !self.closed && i + 1 == self.samples.len() {
            return a.position;
        }
        let b = &self.samples[(i + 1) % self.samples.len()];
        let end = if i + 1 == self.samples.len() {
            self.length
        } else {
            b.distance
        };
        let t = (s - a.distance) / (end - a.distance).max(0.0001);
        std::array::from_fn(|j| a.position[j] + t * (b.position[j] - a.position[j]))
    }
    fn passing_curvature(&self, index: usize, lane: f32) -> f32 {
        if lane.abs() < 0.001 {
            return self.samples[index].curvature;
        }
        let n = self.samples.len();
        let point = |i: usize| {
            let s = &self.samples[i];
            let offset = traffic::lane_at(s, lane);
            [
                s.position[0] + s.tangent[1] * offset,
                s.position[1] - s.tangent[0] * offset,
            ]
        };
        let a = point((index + n - 2) % n);
        let b = point(index);
        let c = point((index + 2) % n);
        let ab = [b[0] - a[0], b[1] - a[1]];
        let bc = [c[0] - b[0], c[1] - b[1]];
        2. * (ab[0] * bc[1] - ab[1] * bc[0])
            / (corridor::norm(ab) * corridor::norm(bc) * corridor::norm([c[0] - a[0], c[1] - a[1]]))
                .max(0.001)
    }
    fn inside_notch(&self, sample: &Sample) -> bool {
        if sample.curvature.abs() < 0.015 {
            return false;
        }
        let side = usize::from(sample.curvature < 0.);
        let room = sample.cut_room[side];
        room < 1.
            && self.sample(sample.distance - 5.).cut_room[side] > room + 1.5
            && self.sample(sample.distance + 5.).cut_room[side] > room + 1.5
    }
    fn distance(&self, distance: f32) -> f32 {
        if self.closed {
            wrapped_distance(distance, self.length)
        } else {
            distance.clamp(0., self.length)
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Driver {
    pub pit: pit::State,
    pub pedals: pedals::State,
    pub consistency: consistency::State,
    pub aggression: aggression::Rating,
    pub rejoin: rejoin::State,
    pub initialized: bool,
    pub segment: usize,
    pub progress: f32,
    pub target_speed: f32,
    /// Road pace before traffic braking; following must not erase passing intent.
    pub free_speed: f32,
    pub target: [f32; 2],
    pub lateral_error: f32,
    pub boundary_active: bool,
    pub pace: f32,
    pub precise: bool,
    /// Committed passing displacement, ramped rather than switching sides each tick.
    pub traffic_offset: f32,
    pub traffic_lane: f32,
    pub traffic_active: bool,
    pub traffic_tracking: bool,
    pub traffic_overlap: bool,
    pub traffic_attack: bool,
    pub traffic_settled: usize,
    pub traffic_target: Option<usize>,
    pub passing_side: f32,
    pub defending: bool,
    /// Ticks of the latest full scenery and corridor validation of a gradual
    /// return and of its latest use. Continuous use reuses it briefly.
    pub return_checked: Option<[u64; 2]>,
}
impl Driver {
    pub fn validate(&self, route: &Route) -> Result<()> {
        self.consistency.validate()?;
        self.aggression.validate()?;
        self.rejoin.validate()?;
        ensure!(
            self.segment < route.samples.len()
                && [
                    self.progress,
                    self.target_speed,
                    self.free_speed,
                    self.target[0],
                    self.target[1],
                    self.lateral_error,
                    self.traffic_offset,
                    self.traffic_lane,
                ]
                .iter()
                .all(|v| v.is_finite())
                && self.progress >= 0.
                && self.progress < route.length
                && self.target_speed >= 0.
                && self.free_speed >= 0.
                && self
                    .traffic_target
                    .is_none_or(|slot| slot < crate::physics::world::MAX_DRIVERS)
                && self.pace.is_finite()
                && (0. ..=1.).contains(&self.pace)
                && self.traffic_offset.abs() <= traffic::MAX_OFFSET
                && self.traffic_lane.abs() <= traffic::MAX_OFFSET,
            "Invalid GR2 driver state"
        );
        ensure!(
            [-1., 0., 1.].contains(&self.passing_side),
            "Invalid passing side"
        );
        ensure!(self.traffic_settled <= 50, "Invalid traffic settling state");
        ensure!(
            self.return_checked.is_none_or(
                |[checked, used]| checked <= used && used - checked < merge::RECHECK_TICKS
            ),
            "Invalid return validation state"
        );
        Ok(())
    }
}
#[derive(Clone, Debug)]
pub struct Context {
    pub planning: Planning,
    pub pits: Vec<Shared<pit::Route>>,
    pub route: Shared<Route>,
    pub other_routes: Vec<Shared<Route>>,
    pub drivers: Vec<Driver>,
    /// Planning requests in progress. Derived, never part of saved state.
    pub plans: planner::Plans,
}
impl Context {
    pub fn new(track: &Track, world: &World) -> Result<Self> {
        planner::prepare();
        // Cars sharing a definition share the route of the first of them.
        let first: Vec<usize> = (0..world.cars.len())
            .map(|slot| {
                (0..slot)
                    .find(|&i| world.cars[i].definition.raw == world.cars[slot].definition.raw)
                    .unwrap_or(slot)
            })
            .collect();
        let distinct: Vec<usize> = (0..world.cars.len())
            .filter(|&slot| first[slot] == slot)
            .collect();
        // Each distinct car fits its own route independently: build them side
        // by side, then report the first failure in slot order.
        let mut built = crate::parallel::indexed(distinct.len(), |index| {
            let slot = distinct[index];
            if slot == 0 {
                Self::build_route(track, world)
            } else {
                let mut geometry = world.clone();
                geometry.cars.swap(0, slot);
                Self::build_route(track, &geometry)
            }
        })
        .into_iter();
        let mut routes = Vec::with_capacity(world.cars.len());
        for slot in 0..world.cars.len() {
            let route: Shared<Route> = if first[slot] == slot {
                built.next().context("Missing GR2 route")??.into()
            } else {
                Shared::clone(&routes[first[slot]])
            };
            routes.push(route);
        }
        let mut routes = routes.into_iter();
        let route = routes.next().context("GR2 AI needs a car")?;
        let other_routes: Vec<Shared<Route>> = routes.collect();
        Ok(Self {
            planning: Planning::Full,
            pits: if !world.pits.is_empty()
                && track.gr2.as_ref().is_some_and(|g| g.pit_line.len() >= 2)
                && (world.settings.fuel_use > 0
                    || world.settings.damage_enabled()
                    || world.settings.tyre_wear > 0
                    || world.weather.can_wet())
            {
                (0..world.cars.len())
                    .map(|slot| {
                        let racing = if slot == 0 {
                            &route
                        } else {
                            &other_routes[slot - 1]
                        };
                        pit::Route::new(track, world, slot, racing).map(Into::into)
                    })
                    .collect::<Result<_>>()?
            } else {
                Vec::new()
            },
            route,
            other_routes,
            drivers: vec![Driver::default(); world.cars.len()],
            plans: Default::default(),
        })
    }
    /// A copy for forecasts and comparisons, without requests in progress.
    pub(crate) fn without_plans(&self) -> Self {
        Self {
            planning: self.planning,
            pits: self.pits.clone(),
            route: self.route.clone(),
            other_routes: self.other_routes.clone(),
            drivers: self.drivers.clone(),
            plans: Default::default(),
        }
    }
    fn build_route(track: &Track, world: &World) -> Result<Route> {
        let g = track
            .gr2
            .as_ref()
            .context("GR2 controller requires GR2 guidance data")?;
        let mut route = Route::new(&g.racing, &g.racing_guidance)?;
        route.clear_scenery(world);
        route.remeasure();
        route.constrain_corridor(world)?;
        // Fit the aligned body accurately, then restore a rotation reserve for
        // live arc steering, obstacle setup and passing-lane transitions. Using
        // aligned room for both hides steering pinch points near building corners.
        route.measure_cut_room(world, false);
        route.smooth_corners(world);
        route.constrain_corridor(world)?;
        route.measure_cut_room(world, true);
        let estimates =
            crate::car_performance::Parameters::from_definition(&world.cars[0].definition)
                .estimate()
                .context("Cannot estimate GR2 driving limits for car")?;
        let lateral = (estimates.tarmac_cornering.powi(2) / 20.) as f32;
        route.limits = [
            estimates.top_speed as f32 * 0.98,
            lateral * 0.95,
            lateral * 1.1,
        ];
        Ok(route)
    }
    pub fn route_for(&self, slot: usize) -> &Route {
        if slot == 0 {
            &self.route
        } else {
            &self.other_routes[slot - 1]
        }
    }
    /// Clearance against the active authored route. During a transition both
    /// adjoining corridors are legal; route hints keep crossing branches local.
    pub fn clearance(&self, slot: usize, body: &[[f32; 2]]) -> f32 {
        let d = &self.drivers[slot];
        let racing = self.route_for(slot);
        let race = racing.corridor.clearance(body, d.segment);
        let Some(pit) = self.pits.get(slot) else {
            return race;
        };
        let lane = pit.lane.corridor.clearance(body, d.pit.segment);
        match d.pit.phase {
            pit::Phase::Racing => race,
            pit::Phase::Entry => race.max(lane),
            pit::Phase::Rejoin => {
                let i = racing
                    .samples
                    .partition_point(|s| s.distance <= pit.exit)
                    .saturating_sub(1);
                lane.max(racing.corridor.clearance(body, i))
            }
            _ => lane,
        }
    }
    pub fn route_bytes(&self) -> Vec<u8> {
        let mut bytes = Writer::default();
        bytes.bool(self.planning == Planning::Economy);
        bytes.usize(self.drivers.len());
        for slot in 0..self.drivers.len() {
            let route = self.route_for(slot).bytes();
            bytes.usize(route.len());
            bytes.0.extend(route);
        }
        bytes.usize(self.pits.len());
        for pit in &self.pits {
            pit.bytes(&mut bytes);
        }
        bytes.0
    }
    /// Shared routes are immutable until a copy-on-write edit detaches them.
    /// Driver state is deliberately excluded from the recording identity.
    pub(crate) fn shares_routes(&self, other: &Self) -> bool {
        self.planning == other.planning
            && self.drivers.len() == other.drivers.len()
            && self.route.ptr_eq(&other.route)
            && self.other_routes.len() == other.other_routes.len()
            && self
                .other_routes
                .iter()
                .zip(&other.other_routes)
                .all(|(a, b)| a.ptr_eq(b))
            && self.pits.len() == other.pits.len()
            && self.pits.iter().zip(&other.pits).all(|(a, b)| a.ptr_eq(b))
    }
    pub fn state_bytes(&self) -> Vec<u8> {
        let mut w = Writer::default();
        w.usize(self.drivers.len());
        for d in &self.drivers {
            d.pit.write(&mut w);
            d.consistency.write(&mut w);
            w.0.push(d.aggression.get());
            w.bool(d.initialized);
            w.usize(d.segment);
            for f in [
                d.progress,
                d.target_speed,
                d.target[0],
                d.target[1],
                d.lateral_error,
            ] {
                w.f32(f);
            }
            w.bool(d.boundary_active);
            w.f32(d.pace);
            w.bool(d.precise);
            w.f32(d.traffic_offset);
            w.f32(d.traffic_lane);
            w.bool(d.traffic_active);
            w.bool(d.traffic_tracking);
            w.bool(d.traffic_overlap);
            w.bool(d.traffic_attack);
            w.usize(d.traffic_settled);
            w.f32(d.free_speed);
            w.optional_usize(d.traffic_target);
            w.f32(d.passing_side);
            w.bool(d.defending);
            d.rejoin.write(&mut w);
            d.pedals.write(&mut w);
            w.optional_u64(d.return_checked.map(|[checked, _]| checked));
            w.u64(d.return_checked.map_or(0, |[_, used]| used));
        }
        w.0
    }
    pub fn restore(&mut self, bytes: &[u8]) -> Result<()> {
        let mut r = Reader::new(bytes);
        let n = r.count(53)?;
        ensure!(n == self.drivers.len(), "GR2 driver roster differs");
        let mut drivers = Vec::new();
        for slot in 0..n {
            let d = Driver {
                pit: pit::State::read(&mut r)?,
                consistency: consistency::State::read(&mut r)?,
                aggression: {
                    let [rating] = r.bytes()?;
                    aggression::Rating::new(rating)?
                },
                initialized: r.bool()?,
                segment: r.usize()?,
                progress: r.f32()?,
                target_speed: r.f32()?,
                target: [r.f32()?, r.f32()?],
                lateral_error: r.f32()?,
                boundary_active: r.bool()?,
                pace: r.f32()?,
                precise: r.bool()?,
                traffic_offset: r.f32()?,
                traffic_lane: r.f32()?,
                traffic_active: r.bool()?,
                traffic_tracking: r.bool()?,
                traffic_overlap: r.bool()?,
                traffic_attack: r.bool()?,
                traffic_settled: r.usize()?,
                free_speed: r.f32()?,
                traffic_target: r.optional_usize()?,
                passing_side: r.f32()?,
                defending: r.bool()?,
                rejoin: rejoin::State::read(&mut r)?,
                pedals: pedals::State::read(&mut r)?,
                return_checked: {
                    let checked = r.optional_u64()?;
                    let used = r.u64()?;
                    ensure!(checked.is_some() || used == 0, "Nonzero absent state value");
                    checked.map(|checked| [checked, used])
                },
            };
            d.validate(self.route_for(slot))?;
            ensure!(
                d.consistency.rating == self.drivers[slot].consistency.rating,
                "Saved AI consistency differs"
            );
            ensure!(
                d.aggression == self.drivers[slot].aggression,
                "Saved AI aggression differs"
            );
            ensure!(
                d.traffic_target.is_none_or(|i| i < n && i != slot),
                "Invalid passing opponent"
            );
            d.pit.validate(self.pits.get(slot).map(|p| &**p))?;
            drivers.push(d);
        }
        r.finish()?;
        self.drivers = drivers;
        Ok(())
    }
}

struct PlanarMotion {
    delta: [f32; 2],
    sin: f32,
    cos: f32,
}
impl PlanarMotion {
    fn new(velocity: [f32; 2], yaw: f32, seconds: f32) -> Self {
        let (sin, cos) = (yaw * seconds).sin_cos();
        // Native positive yaw rotates +Z towards -X. The body's rotation and
        // the velocity arc must use that same convention.
        let delta = if yaw.abs() > 0.02 {
            [
                (velocity[0] * sin - velocity[1] * (1. - cos)) / yaw,
                (velocity[1] * sin + velocity[0] * (1. - cos)) / yaw,
            ]
        } else {
            velocity.map(|v| v * seconds)
        };
        Self { delta, sin, cos }
    }
    fn body_point(&self, center: [f32; 2], point: [f32; 2]) -> [f32; 2] {
        let x = point[0] - center[0];
        let z = point[1] - center[1];
        [
            center[0] + self.delta[0] + x * self.cos - z * self.sin,
            center[1] + self.delta[1] + z * self.cos + x * self.sin,
        ]
    }
}

struct SteeringPreview {
    arc_weight: f32,
    seconds: f32,
}
impl SteeringPreview {
    fn new(grip: f32, authority: f32, reserve: f32) -> Self {
        // On ice, body yaw changes before the tyres can turn the velocity.
        // Retain the established arc predictor above 80% of tarmac grip,
        // and use velocity-led travel below 50%, blending through mixed contact.
        let arc_weight = ((grip - 0.5) / 0.3).clamp(0., 1.);
        let response_authority = authority * arc_weight + reserve * (1. - arc_weight);
        let seconds = (2.5 / (response_authority * 100.).max(1.).sqrt()).clamp(0.15, 0.6);
        Self {
            arc_weight,
            seconds,
        }
    }
}

fn planning_interval(world: &World) -> usize {
    12.max(world.cars.len()) * planning_stride(world)
}

fn planning_stride(world: &World) -> usize {
    if world.cars.len() > 1 && world.gr2_ai.as_ref().unwrap().planning == Planning::Economy {
        2
    } else {
        1
    }
}

fn planning_tick(world: &World, slot: usize) -> bool {
    world.tick % planning_interval(world) as u64 == (slot * planning_stride(world)) as u64
}

/// Route sample differences span at most one lap in either direction. Avoid
/// a floating-point remainder in every sample of every forecast tick.
fn wrap_route_delta(value: f32, length: f32) -> f32 {
    debug_assert!(value >= -length && value < length * 2.);
    if value < 0. {
        if value == -length {
            -0.
        } else {
            value + length
        }
    } else if value >= length {
        value - length
    } else {
        value
    }
}

/// Forecasts usually stay on the current lap. Displaced cars and long
/// previews on short circuits can still span several laps.
fn wrapped_distance(value: f32, length: f32) -> f32 {
    if (-length..length * 2.).contains(&value) {
        wrap_route_delta(value, length)
    } else {
        value.rem_euclid(length)
    }
}

pub fn decide(v: &mut Vehicle, slot: usize, world: &mut World) -> Result<(i32, f32)> {
    #[cfg(feature = "ai-profile")]
    let _profile = crate::ai_profile::Batch::new(world, slot, false);
    if v.state.raw[2] == 2 {
        return decide_cooldown(v, slot, world);
    }
    if let Some(controls) = pit::decide(v, slot, world)? {
        world.gr2_ai.as_mut().unwrap().drivers[slot].pedals = pedals::State::default();
        world.gr2_ai.as_mut().unwrap().drivers[slot].rejoin = rejoin::State::default();
        world.gr2_ai.as_mut().unwrap().drivers[slot]
            .consistency
            .interrupt(world.tick);
        return Ok(controls);
    }
    if let Some(controls) = rejoin::decide(v, slot, world) {
        world.gr2_ai.as_mut().unwrap().drivers[slot].pedals = pedals::State::default();
        return Ok(controls);
    }
    let eligible = consistency::prepare(v, slot, world);
    // A brief lapse keeps the committed policy. Replanning during the lapse
    // would immediately compensate for the deliberate error in its forecast.
    if planning_tick(world, slot)
        && world.gr2_ai.as_ref().unwrap().drivers[slot]
            .consistency
            .active(world.tick)
            == consistency::Mistake::None
    {
        #[cfg(feature = "ai-profile")]
        let _profile = crate::ai_profile::Scope::new(crate::ai_profile::Stage::Planner);
        let choice = planner::plan(world, slot);
        let d = &mut world.gr2_ai.as_mut().unwrap().drivers[slot];
        d.pace = choice.pace;
        d.precise = choice.precise;
        if let Some(lane) = choice.lane {
            d.traffic_lane = lane;
        }
        d.traffic_target = choice.target;
        d.passing_side = choice.side;
        d.traffic_attack = choice.attack;
        d.defending = choice.defending;
    }
    let d = &world.gr2_ai.as_ref().unwrap().drivers[slot];
    let decision = racing_policy::<true>(
        v,
        slot,
        world,
        if d.pace == 0. { 1. } else { d.pace },
        d.precise,
        traffic::Control {
            live: true,
            forecast: None,
            escape: true,
        },
        None,
    )?;
    let state = &mut world.gr2_ai.as_mut().unwrap().drivers[slot].consistency;
    state.late_braking(
        world.tick,
        eligible,
        decision.slowdown_approach,
        decision.ordinary_action,
    );
    let controls = state.controls(world.tick, decision.controls.0, decision.controls.1);
    world.gr2_ai.as_mut().unwrap().drivers[slot]
        .pedals
        .set(world.tick, controls.0 > 1);
    Ok(controls)
}

fn decide_cooldown(v: &mut Vehicle, slot: usize, world: &mut World) -> Result<(i32, f32)> {
    // The race-owned finish flag is already saved in car state. Keep following
    // the route, without retaining a racing mistake, attack or escape maneuver.
    let d = &mut world.gr2_ai.as_mut().unwrap().drivers[slot];
    d.consistency.interrupt(world.tick);
    d.rejoin = rejoin::State::default();
    d.pace = 1.;
    d.precise = true;
    d.traffic_lane = 0.;
    d.traffic_target = None;
    d.passing_side = 0.;
    d.traffic_attack = false;
    d.defending = false;
    // A car already in the pits must finish its service/exit route safely.
    // Finished cars cannot initiate another stop.
    if let Some(controls) = pit::decide(v, slot, world)? {
        world.gr2_ai.as_mut().unwrap().drivers[slot].pedals = pedals::State::default();
        return Ok(controls);
    }
    racing_policy::<true>(
        v,
        slot,
        world,
        1.,
        true,
        traffic::Control {
            live: true,
            forecast: None,
            escape: false,
        },
        None,
    )
    .map(|decision| decision.controls)
}

fn decide_racing(
    v: &mut Vehicle,
    slot: usize,
    world: &mut World,
    pace: f32,
    precise: bool,
) -> Result<(i32, f32)> {
    racing_policy::<true>(
        v,
        slot,
        world,
        pace,
        precise,
        traffic::Control {
            live: true,
            forecast: None,
            escape: true,
        },
        None,
    )
    .map(|decision| decision.controls)
}

/// Update route identity without issuing controls. Human cars need the same
/// persistent branch cursor so traffic does not move them onto the other arm
/// of a crossover. This state is included in checkpoints and rewind.
fn track_position(v: &Vehicle, route: &Route, d: &mut Driver) {
    #[cfg(test)]
    optimization_tests::count(|work| work.projections += 1);
    #[cfg(feature = "ai-profile")]
    let _profile = crate::ai_profile::Scope::new(crate::ai_profile::Stage::TrackPosition);
    let p = v.state.vec(0x58);
    let forward = v.basis(2);
    let mut best = (f32::INFINITY, 0usize, 0f32, [0f32; 2], 0f32);
    let along = |index: usize| {
        wrap_route_delta(
            route.samples[index].distance - d.progress + route.length * 0.5,
            route.length,
        ) - route.length * 0.5
    };
    let within = |index| (-8. ..=15.).contains(&along(index));
    let mut consider = |i: usize| {
        let a = &route.samples[i];
        let b = &route.samples[(i + 1) % route.samples.len()];
        let dx = b.position[0] - a.position[0];
        let dz = b.position[1] - a.position[1];
        let norm = dx * dx + dz * dz;
        let t = (((p[0] - a.position[0]) * dx + (p[2] - a.position[1]) * dz) / norm.max(0.0001))
            .clamp(0., 1.);
        let q = [a.position[0] + t * dx, a.position[1] + t * dz];
        let mut score = (p[0] - q[0]).powi(2) + (p[2] - q[1]).powi(2);
        if !d.initialized {
            score += (1. - (a.tangent[0] * forward[0] + a.tangent[1] * forward[2])).max(0.) * 12.;
        }
        if score < best.0 {
            best = (score, i, t, q, norm);
        }
    };
    let n = route.samples.len();
    if d.initialized && d.segment < n && within(d.segment) {
        // The tracking window is contiguous around the circuit. Walk from
        // the known segment, retaining authored order for equal distances.
        let mut start = d.segment;
        let mut count = 1;
        while count < n {
            let previous = if start == 0 { n - 1 } else { start - 1 };
            if !within(previous) {
                break;
            }
            start = previous;
            count += 1;
        }
        let mut last = d.segment;
        while count < n {
            let next = if last + 1 == n { 0 } else { last + 1 };
            if !within(next) {
                break;
            }
            last = next;
            count += 1;
        }
        let end = start + count;
        (0..end.saturating_sub(n))
            .chain(start..end.min(n))
            .for_each(consider);
    } else {
        for (i, _) in route.local_candidates(d.initialized.then_some(d.progress), -8., 15.) {
            if !d.initialized || within(i) {
                consider(i);
            }
        }
    }
    if !d.initialized
        && route.corridor.point_clearance([p[0], p[2]], best.1) < 0.
        && let Some(progress) = forward_join(v, route)
    {
        // A separate starting straight can lie nearer another part of the
        // circuit. Acquire the branch ahead of the grid heading, then project
        // locally just as on subsequent ticks. Keep this cursor in saved state.
        d.initialized = true;
        d.progress = progress;
        track_position(v, route, d);
        return;
    }
    d.segment = best.1;
    d.progress = wrapped_distance(
        route.samples[best.1].distance + best.2 * best.4.sqrt(),
        route.length,
    );
    d.initialized = true;
    let nearest = &route.samples[d.segment];
    d.lateral_error =
        (p[0] - best.3[0]) * nearest.tangent[1] - (p[2] - best.3[1]) * nearest.tangent[0];
}

/// First crossing of the fitted line ahead of an off-corridor starting pose.
/// A crossing against race direction cannot be the starting straight's join.
fn forward_join(v: &Vehicle, route: &Route) -> Option<f32> {
    let p = v.state.vec(0x58);
    let f = v.basis(2);
    let cross = |a: [f32; 2], b: [f32; 2]| a[0] * b[1] - a[1] * b[0];
    let forward = [f[0], f[2]];
    let mut nearest = f32::INFINITY;
    let mut progress = None;
    for (i, a) in route.samples.iter().enumerate() {
        if !route.closed && i + 1 == route.samples.len() {
            break;
        }
        let b = &route.samples[(i + 1) % route.samples.len()];
        let delta = [b.position[0] - a.position[0], b.position[1] - a.position[1]];
        if delta[0] * forward[0] + delta[1] * forward[1] <= 0. {
            continue;
        }
        let denominator = cross(forward, delta);
        if denominator.abs() < 1e-6 {
            continue;
        }
        let offset = [a.position[0] - p[0], a.position[1] - p[2]];
        let ahead = cross(offset, delta) / denominator;
        let t = cross(offset, forward) / denominator;
        if ahead >= 0. && ahead < nearest && (0. ..=1.).contains(&t) {
            nearest = ahead;
            progress = Some(route.distance(a.distance + t * corridor::norm(delta)));
        }
    }
    progress
}

/// Called before a tick moves any car, and after it has moved them all.
pub(super) fn begin_tick(world: &mut World, recorded: bool) {
    planner::begin_tick(world, recorded);
}
pub(super) fn end_tick(world: &mut World, recorded: bool) {
    planner::end_tick(world, recorded);
}

pub(super) fn track_humans(world: &mut World) {
    let Some(ai) = &mut world.gr2_ai else { return };
    for (slot, car) in world.cars.iter().enumerate() {
        if world.skills[slot].is_none() {
            let route = if slot == 0 {
                &ai.route
            } else {
                &ai.other_routes[slot - 1]
            };
            track_position(car, route, &mut ai.drivers[slot]);
        }
    }
}

struct RacingDecision {
    controls: (i32, f32),
    ordinary_action: i32,
    slowdown_approach: bool,
}

/// The candidate's pose after all physics and pair contacts of a forecast
/// tick. No vehicle stage changes that pose before its next control decision.
struct ForecastBody {
    hull: corridor::Footprint,
    segment: usize,
    clearance: f32,
    ceiling: f32,
    strip: Option<corridor::LocalStrip>,
}

fn racing_policy<const OBSERVE_APPROACH: bool>(
    v: &mut Vehicle,
    slot: usize,
    world: &mut World,
    pace: f32,
    precise: bool,
    traffic_control: traffic::Control<'_>,
    previous: Option<&ForecastBody>,
) -> Result<RacingDecision> {
    #[cfg(feature = "ai-profile")]
    let _profile = crate::ai_profile::Scope::new(crate::ai_profile::Stage::Policy);
    let traffic::Control {
        live: traffic_enabled,
        forecast,
        escape,
    } = traffic_control;
    let traffic = (traffic_enabled && world.cars.len() > 1)
        .then(|| traffic::guide(v, slot, world, false, escape));
    {
        let d = &mut world.gr2_ai.as_mut().expect("selected GR2 module").drivers[slot];
        if let Some(t) = &traffic {
            d.traffic_lane = t.lane;
            d.traffic_offset = t.offset;
            d.traffic_active = t.active;
            d.traffic_overlap = t.overlap;
            d.traffic_target = t.target;
            d.defending = t.defending;
            if !t.active {
                d.traffic_attack = false;
                d.traffic_tracking = false;
                d.passing_side = 0.;
            }
        } else if !traffic_enabled {
            // Predict the same committed lane transition as the live controller.
            d.traffic_offset = traffic::approach(d.traffic_offset, d.traffic_lane);
        }
    }
    // These traffic states reject the merge below regardless of its geometry.
    // Avoid building and checking twelve speculative merge footprints first.
    let merge_allowed = !traffic
        .as_ref()
        .is_some_and(|t| t.active || (escape && t.blocked));
    #[cfg(test)]
    let reference_merge = if optimization_tests::reference() && merge_allowed {
        merge::proposal(v, slot, world)
    } else {
        None
    };
    {
        let ai = world.gr2_ai.as_mut().expect("selected GR2 module");
        let route = if slot == 0 {
            &ai.route
        } else {
            &ai.other_routes[slot - 1]
        };
        track_position(v, route, &mut ai.drivers[slot]);
    }
    let tick = world.tick;
    // Both the return proposal and steering use this same vehicle pose. Share
    // its projection rather than cloning and tracking the driver twice.
    let merge = merge_allowed
        .then(|| {
            #[cfg(test)]
            if optimization_tests::reference() {
                return reference_merge;
            }
            merge::proposal_tracked(v, slot, world)
        })
        .flatten();
    let draft_limit = super::slipstream::drive_limit(v, world);
    let ai = world.gr2_ai.as_mut().expect("selected GR2 module");
    let route = if slot == 0 {
        &ai.route
    } else {
        &ai.other_routes[slot - 1]
    };
    let d = &mut ai.drivers[slot];
    let p = v.state.vec(0x58);
    let velocity = v.state.vec(0x64);
    let speed = corridor::norm([velocity[0], velocity[2]]);
    let forward = v.basis(2);
    let right = v.basis(0);
    let blocked = escape
        && (traffic.as_ref().is_some_and(|t| t.blocked)
            || forecast.is_some_and(|(field, seconds)| field.blocked(d, seconds)));
    let nearest = &route.samples[d.segment];
    if let Some((field, seconds)) = forecast {
        d.traffic_overlap = field.alongside(d, seconds);
    }
    if d.traffic_settled < 50 {
        d.traffic_settled = if d.lateral_error.abs() < 1.
            && forward[0] * nearest.tangent[0] + forward[2] * nearest.tangent[1] > 0.95
            && speed > 12.
        {
            d.traffic_settled + 1
        } else {
            0
        };
    }
    if d.traffic_overlap && !d.traffic_tracking && d.traffic_offset.abs() <= 0.1 {
        // Begin side-by-side tracking where the car already is. Starting the
        // offset at zero would steer across the occupied lane before the next
        // forecast can choose a passing line.
        d.traffic_offset = traffic::lane_at(nearest, d.lateral_error)
            .clamp(-traffic::MAX_OFFSET, traffic::MAX_OFFSET);
    }
    if d.traffic_offset.abs() > 0.1 || d.traffic_overlap || d.traffic_attack {
        d.traffic_tracking = true;
    } else if d.lateral_error.abs() < 0.75 && !d.traffic_overlap && !d.traffic_attack {
        d.traffic_tracking = false;
    }
    // Set up a close-reference approach before the launch, not after steering
    // authority has been lost in flight. Keep it through the landing bend.
    let (crest_approach, approaching_crest, nearby_notch) =
        route_cache::near(route, d.progress, speed);
    let precise = precise || crest_approach;
    let up = v.basis(1);
    let omega = v.state.vec(0x70);
    let yaw = omega[0] * up[0] + omega[1] * up[1] + omega[2] * up[2];
    #[cfg(feature = "ai-profile")]
    let boundary_profile = crate::ai_profile::Scope::new(crate::ai_profile::Stage::PolicyBoundary);
    let computed;
    let body = if let Some(previous) = previous {
        &previous.hull
    } else {
        computed = corridor::footprint(v);
        &computed
    };
    let traffic_margin = d.traffic_tracking || d.traffic_overlap || d.traffic_attack;
    let merge = merge.filter(|_| !traffic_margin && !d.traffic_active && !blocked);
    // Only an uninterrupted return may reuse its last full validation.
    d.return_checked = merge.as_ref().map(|m| [m.checked, tick]);
    let edge_margin = if traffic_margin { 2. } else { 1. };
    let measured;
    let (body_clearance, body_strip) = if let Some(p) = previous
        .filter(|p| p.segment == d.segment && (p.ceiling >= edge_margin || p.clearance < p.ceiling))
    {
        (p.clearance.min(edge_margin), p.strip.as_ref())
    } else {
        measured = route.corridor.clearance_local(body, d.segment, edge_margin);
        (measured.0, measured.1.as_ref())
    };
    // Short inertial prediction catches outward drift before the footprint
    // crosses a line. Braking remains ordinary controls through fixed physics.
    let motion = PlanarMotion::new(
        [velocity[0], velocity[2]],
        yaw,
        if traffic_margin { 0.45 } else { 0.25 },
    );
    let (future_body_clearance, future_strip) = if body_clearance < edge_margin {
        let predicted: corridor::Footprint = body
            .iter()
            .map(|&q| motion.body_point([p[0], p[2]], q))
            .collect();
        route
            .corridor
            .clearance_local(&predicted, d.segment, edge_margin)
    } else {
        (edge_margin, None)
    };
    // A shallow clip while following the bend is different from sliding across
    // its edge. Withdraw the allowance as the predicted outward motion grows.
    let recovering = d.consistency.active(world.tick) != consistency::Mistake::None
        || d.consistency.cooling_down(world.tick);
    let overlap_width = if recovering
        || crest_approach
        || route.inside_notch(nearest)
        || d.lateral_error * nearest.curvature >= -0.01
    {
        0.
    } else {
        v.param(0x10)
            * (1. - (body_clearance - future_body_clearance - 0.25).max(0.) / 0.5).clamp(0., 1.)
    };
    let clearance = route.corridor.racing_reserve(
        body_clearance,
        [p[0], p[2]],
        overlap_width,
        d.segment,
        edge_margin,
        body_strip,
    );
    let future_clearance = if body_clearance < edge_margin {
        route.corridor.racing_reserve(
            future_body_clearance,
            [p[0] + motion.delta[0], p[2] + motion.delta[1]],
            overlap_width,
            d.segment,
            edge_margin,
            future_strip.as_ref(),
        )
    } else {
        edge_margin
    };
    d.boundary_active = body_clearance < edge_margin && future_clearance < 0.2;
    #[cfg(feature = "ai-profile")]
    drop(boundary_profile);
    // Traffic keeps its return guidance and corner-room reserve. Grip preview
    // follows the same tyre contacts and observed water in every race mode.
    let interacting = !world.hotlap && world.cars.len() > 1;
    let side = crate::terrain_data::surface_side(world.material.len());
    // Both supported grids fit in 16 bits. Converting bounded coordinates
    // directly avoids emulating an unsigned pointer-sized float conversion
    // for all four tyres at every preview point on 64-bit machines.
    let last_cell = (side - 1) as u16;
    let cell_at = |position: [f32; 2]| {
        let [x, z] =
            position.map(|v| (v / world.drawing.cell).clamp(0., f32::from(last_cell)) as u16);
        usize::from(z) * side + usize::from(x)
    };
    let material_at = |position: [f32; 2]| world.material[cell_at(position)];
    let lane_position = |position: [f32; 2], sample: &Sample| {
        let offset = traffic::lane_at(sample, d.traffic_offset);
        [
            position[0] + sample.tangent[1] * offset,
            position[1] - sample.tangent[0] * offset,
        ]
    };
    let water = grip::WaterPreview::new(world.wetness, |distance| {
        let position = if distance == 0. {
            [p[0], p[2]]
        } else {
            merge.as_ref().map_or_else(
                || {
                    let ahead = d.progress + distance;
                    lane_position(route.position(ahead), route.sample(ahead))
                },
                |m| m.position(route, distance),
            )
        };
        grip::ground_water(
            &world.local_water,
            // Observe pavement drying once; loose tyre contacts use global water.
            1,
            position,
            world.wetness,
        )
    });
    let grip = grip::parameters(v);
    let grip_ratio = |position, tangent, distance| {
        if world.wetness == 0. {
            grip.dry_footprint_ratio(position, tangent, world.tyres[slot].wet, material_at)
        } else {
            grip.footprint_ratio(
                position,
                tangent,
                world.tyres[slot].wet,
                [water.at(distance), world.wetness],
                material_at,
            )
        }
    };
    // On a settled lane the tyre contacts of every route sample fall on
    // fixed material cells. Remember the cells and read their materials each
    // time, because wheels and effects change the ground during a forecast.
    let reference_contacts =
        merge.is_none() && (d.traffic_offset == 0. || d.traffic_offset == d.traffic_lane);
    #[cfg(test)]
    let reference_contacts = reference_contacts && !optimization_tests::reference();
    let reference_ratio = |cells: &mut [u32; 4], sample: &Sample, distance| {
        if *cells == route_cache::UNKNOWN_CELLS {
            *cells = grip
                .contacts(lane_position(sample.position, sample), sample.tangent)
                .map(|contact| cell_at(contact) as u32);
        }
        let materials = cells.map(|cell| world.material[cell as usize]);
        if world.wetness == 0. {
            grip.dry_contact_ratio(materials, world.tyres[slot].wet)
        } else {
            grip.contact_ratio(
                materials,
                world.tyres[slot].wet,
                [water.at(distance), world.wetness],
            )
        }
    };
    let tyre = v.state.u16(0xde) as f32 * 0.36 / 65536. + 0.64;
    let budget = (v.state.get(0xa4)
        + v.state.get(0xa8)
        + v.state.get(0xac)
        + v.state.get(0xb0)
        + v.state.get(0xb4))
        * tyre;
    // before_world has already weighted v's loads by wheel material. The
    // stored world car still has the unweighted support loads from this tick.
    // Their ratio measures actual contact grip, including mixed wheel surfaces,
    // without switching models whenever the body crosses one slippery pixel.
    let support: f32 = (0..5)
        .map(|i| world.cars[slot].state.get(0xa4 + 4 * i))
        .sum();
    let contact_grip = (budget / (support * v.param(0x34) * tyre).max(0.001)).clamp(0.15, 1.2);
    let current_grip = contact_grip;
    let response_authority = v
        .state
        .get(0xcc)
        .min(budget.max(v.state.get(0xcc) * current_grip));
    let preview = SteeringPreview::new(contact_grip, v.state.get(0xcc), response_authority);
    let path_weight = preview.arc_weight;
    let response = preview.seconds;
    // A short obstacle notch needs an earlier accurate line; a uniformly
    // narrow road does not. Otherwise a long arc cuts toward the obstacle
    // and the only remaining response is a large late slowdown.
    let precise = precise || nearby_notch;
    let lane_weight = if precise || d.traffic_tracking {
        1.
    } else {
        0.
    };
    // Lead broad bends early enough to reach the apex instead of chasing it
    // from outside. Tight bends and narrow apexes need the shorter target:
    // a long chord cuts the road edge before the car can change direction.
    // Keep the established preview during passing, on ice and near jumps.
    let anticipation = if lane_weight > 0. && !approaching_crest {
        let bend = [0., 0.4, 0.8]
            .into_iter()
            .map(|seconds| route.sample(d.progress + speed * seconds).curvature.abs())
            .fold(0., f32::max);
        let tight = if crest_approach || contact_grip < 0.8 || traffic_margin {
            ((bend - 0.09) / 0.03).clamp(0., 1.)
        } else {
            let clearance = [0., 0.2, 0.4]
                .into_iter()
                .map(|seconds| route.sample(d.progress + speed * seconds).clearance)
                .fold(f32::INFINITY, f32::min);
            ((bend - 0.09) / 0.01)
                .clamp(0., 1.)
                .max((2. - clearance).clamp(0., 1.))
        };
        0.35 - 0.17 * tight
    } else {
        0.18
    };
    let lookahead = if approaching_crest {
        2.5 + speed * 0.6
    } else {
        (2.5 + speed * anticipation) * lane_weight + (speed * response + 5.) * (1. - lane_weight)
    };
    let lookahead = d
        .consistency
        .turn_in_lookahead(world.tick, speed, lookahead);
    let mut target = route.position(d.progress + lookahead);
    if d.traffic_offset != 0. {
        let sample = route.sample(d.progress + lookahead);
        let offset = if blocked {
            d.traffic_offset
        } else {
            traffic::lane_at(sample, d.traffic_offset)
        };
        target[0] += sample.tangent[1] * offset;
        target[1] -= sample.tangent[0] * offset;
    }
    if let Some(merge) = &merge {
        target = merge.target(route);
    }
    d.target = target;
    // Native lateral impulse divides sideways speed by (lam + sliding).
    // At steady forward speed the authored slide term alone gives a lag of
    // |speed * sliding| ticks. Lead the nose by the velocity error over the
    // lag beyond our 0.2 s tracking allowance. Ice already uses velocity-led
    // steering, so scale this correction by the remaining body-arc weight.
    let forward_speed = velocity[0] * forward[0] + velocity[2] * forward[2];
    let slide_lead =
        (forward_speed * v.param(0xac).abs() * 0.01 - 0.2).clamp(0., 0.6) * path_weight;
    if slide_lead > 0. && !approaching_crest {
        let tangent = if let Some(merge) = &merge {
            let previous = merge.position(route, merge.preview - 1.);
            let delta = [target[0] - previous[0], target[1] - previous[1]];
            let length = corridor::norm(delta).max(0.001);
            delta.map(|x| x / length)
        } else {
            route.sample(d.progress + lookahead).tangent
        };
        target[0] += slide_lead * (speed * tangent[0] - velocity[0]);
        target[1] += slide_lead * (speed * tangent[1] - velocity[2]);
    }
    let dx = target[0] - p[0] - velocity[0] * 0.08;
    let dz = target[1] - p[2] - velocity[2] * 0.08;
    let angle = (dx * right[0] + dz * right[2]).atan2(dx * forward[0] + dz * forward[2]);
    let motion = PlanarMotion::new([velocity[0], velocity[2]], yaw, response);
    let travel = PlanarMotion::new([velocity[0], velocity[2]], yaw * path_weight, response);
    // The body's steering point rotates with native yaw even when low grip
    // keeps the car travelling along its existing velocity.
    let projected = [
        p[0] + (travel.delta[0] + velocity[0] * response) * 0.5
            + v.param(0xb8) * (forward[0] * motion.cos - right[0] * motion.sin),
        p[2] + (travel.delta[1] + velocity[2] * response) * 0.5
            + v.param(0xb8) * (forward[2] * motion.cos - right[2] * motion.sin),
    ];
    let mut ahead = nearest.cut_room;
    for (_, sample) in route.forward_candidates(d.progress, lookahead) {
        if wrap_route_delta(sample.distance - d.progress, route.length) <= lookahead {
            ahead[0] = ahead[0].min(sample.cut_room[0]);
            ahead[1] = ahead[1].min(sample.cut_room[1]);
        }
    }
    // A sliding car needs time to return from its current legal offset.
    let room: [f32; 2] = std::array::from_fn(|side| {
        ahead[side] * path_weight + nearest.cut_room[side] * (1. - path_weight)
    });
    let allowed = room.map(|r| (r - 0.75).max(0.));
    let excess = d.lateral_error - d.lateral_error.clamp(-allowed[0], allowed[1]);
    // Damp departures from the turn rate the line requires, rather than fighting
    // the turn itself. Anticipating the nearby curvature reduces the wide apex
    // and corrective braking caused by damping all yaw in precise tracking.
    let expected_yaw = speed * route.sample(d.progress + speed * 0.15).curvature;
    let mut error = if approaching_crest {
        (-angle - yaw * 0.12) * 10.
    } else {
        (-angle - (yaw - expected_yaw) * 0.12) * 10. * lane_weight
            - ((target[0] - projected[0]) * right[0] + (target[1] - projected[1]) * right[2])
                * (1. - lane_weight)
    };
    if !traffic_margin
        && !d.traffic_active
        && !blocked
        && merge.is_none()
        && !recovering
        && contact_grip >= 0.8
        && !crest_approach
        && nearest.curvature.abs() < 0.02
    {
        // A body can point along a gentle bend while its velocity still carries
        // it sideways. Damp that motion over two steering-response intervals
        // before the road-edge guard has to brake. Keep the existing traffic,
        // low-grip, crest and recovery guidance; this adds no forecasts.
        let lateral_rate = velocity[0] * nearest.tangent[1] - velocity[2] * nearest.tangent[0];
        error += 2.
            * lateral_rate
            * response
            * ((1. - lane_weight) + lane_weight * 10. / lookahead.max(1.));
    }
    let steering = if error.abs() < 0.1 + 0.15 * lane_weight {
        0.
    } else {
        error.signum()
    };
    // Close-reference steering is a line choice, not a lower grip estimate.
    // A launch/landing approach still needs its reserve: current grounded
    // support cannot predict the steering authority lost during flight.
    // The fitted solo terminal speed must not make AI lift away native drafting
    // gains, including the wake's raised drive limit. Corner/crest/traffic
    // limits below still bound the approach.
    let cruise_limit = if draft_limit > v.param(0xa8) {
        draft_limit.max(route.limits[0])
    } else {
        route.limits[0]
    };
    let mut target_speed = cruise_limit * if crest_approach { 0.82 / 0.98 } else { 1. };
    // The picker estimate comes from a low-speed human circle test. The
    // vehicle stage exposes its smoothed current tyre/steering authority,
    // including contact load and downforce, in velocity units per 100 Hz step.
    // The steering estimate includes yaw authority that remains on ice even
    // when tyre force falls. Reserve that extra authority as grip decreases.
    let authority = v.state.get(0xcc);
    let authority = authority.min(budget.max(authority * current_grip));
    let lateral = (authority * 100. / current_grip).clamp(route.limits[1], route.limits[1] * 4.5);
    let lateral = if crest_approach {
        route.limits[1]
    } else {
        lateral
    };
    let braking = (lateral * 0.75).max(route.limits[2]);
    let skill = cornering_skill(v.state.u32(0x4c));
    let attack_braking = d.aggression.attack_braking();
    let error = if d.traffic_tracking {
        // Passing uses the available road width. Starting overlap must not
        // turn a legal offset into a speed penalty just because the committed
        // lane has not caught up with the body yet. A body outside the room
        // around its own route segment pays for that departure. Narrower room
        // ahead, such as a single pinched hairpin sample, counts only beyond
        // the committed lane's usual tolerance.
        let next = &route.samples[(d.segment + 1) % route.samples.len()];
        let here =
            [0, 1].map(|side| (nearest.cut_room[side].max(next.cut_room[side]) - 0.75).max(0.));
        let current = d.lateral_error - d.lateral_error.clamp(-here[0], here[1]);
        let lane =
            ((d.lateral_error - traffic::lane_at(nearest, d.traffic_offset)).abs() - 1.5).max(0.);
        current.abs().max(excess.abs().min(lane))
    } else if precise {
        ((d.lateral_error - d.traffic_offset).abs() - 0.5).max(0.)
    } else {
        excess.abs()
    };
    let speed_factor = if merge.is_some() {
        pace
    } else {
        (1. - error * 0.15).clamp(0.3, 1.) * pace
    };
    let cruise_speed = target_speed * speed_factor;
    let mut slowdown_approach = false;
    #[cfg(feature = "ai-profile")]
    let corner_profile = crate::ai_profile::Scope::new(crate::ai_profile::Stage::CornerSpeed);
    // The speed limit is the smallest braking envelope ahead. Square roots
    // keep order, so take one root of the smallest squared envelope.
    let mut envelope2 = None::<f32>;
    let mut scan = |curvatures: &mut route_cache::Curvatures<'_>,
                    mut reference_cells: Option<&mut [[u32; 4]]>| {
        // The merge preview points advance with the samples below. Follow them
        // from nearby sample indices rather than searching the lap for each.
        let mut merge_cursors = [d.segment.saturating_sub(8), d.segment, d.segment + 8];
        for (sample_index, sample) in route.forward_candidates(d.progress, 80.) {
            let distance = wrap_route_delta(sample.distance - d.progress, route.length);
            if distance > 80. {
                continue;
            }
            // A parallel inside path has a smaller radius. Budget its extra
            // cornering demand instead of forbidding overtakes through every bend.
            // A merge uses its own curvature and grip at its own path points.
            let (corner, merge_position) = match &merge {
                Some(m) if distance < m.length => {
                    let (curvature, middle) = m.curvature_near(route, distance, &mut merge_cursors);
                    (curvature.max(0.0001), Some(middle))
                }
                _ => (
                    curvatures.at(sample_index).abs().max(0.0001),
                    merge
                        .as_ref()
                        .map(|m| m.position_near(route, distance, &mut merge_cursors[1])),
                ),
            };
            // The reference calculation locates the grip point separately.
            #[cfg(test)]
            let merge_position = if optimization_tests::reference() {
                merge.as_ref().map(|m| m.position(route, distance))
            } else {
                merge_position
            };
            let ratio = match &mut reference_cells {
                Some(cells) => reference_ratio(&mut cells[sample_index], sample, distance),
                None => grip_ratio(
                    merge_position.unwrap_or_else(|| lane_position(sample.position, sample)),
                    sample.tangent,
                    distance,
                ),
            };
            // Reserve room for 0.2 s of steering response in a narrowing corner:
            // lateral displacement is approximately 0.5 * v^2 * curvature * t^2.
            // On a grippy solo line, steering lag drifts toward the outside of
            // the bend. An inside-edge pinch does not consume that outer room.
            // Precise, slippery and traffic guidance retain their full reserve.
            let tracking_room = if !interacting
                && !precise
                && !crest_approach
                && d.lateral_error * nearest.curvature < -0.01
                && sample.curvature * nearest.curvature > 0.
                && contact_grip >= 0.8
                && ratio >= 0.8
            {
                sample
                    .clearance
                    .max(sample.cut_room[usize::from(sample.curvature > 0.)])
            } else {
                sample.clearance
            };
            let tracking_budget = (tracking_room - 0.2).max(0.1);
            let inside_room = sample.cut_room[usize::from(sample.curvature < 0.)];
            let cornering = lateral * if precise { 1. } else { 1.25 };
            let mut corner_speed2 = cornering * ratio * skill / corner;
            if merge.is_none() {
                corner_speed2 = corner_speed2.min(2. * tracking_budget / (corner * 0.2f32.powi(2)));
            }
            if !precise && merge.is_none() {
                corner_speed2 =
                    corner_speed2.min(12. * (inside_room + 0.5) / (corner * response.powi(2)));
            }
            // A committed inside move can use a later braking point. The bounded
            // native forecasts compare progress and exit speed at this pace;
            // this changes the braking approach, not tyre grip or corner speed.
            let attack = d.traffic_target.is_some()
                && d.traffic_lane * sample.curvature < -0.01
                && d.traffic_offset.abs() > 0.5;
            let brake_demand = braking * if attack { attack_braking } else { 1. };
            // Look for a substantial speed reduction in the next 1.5 seconds.
            // The first lift can be prompted by the broader entry before the
            // tightest sample's braking envelope becomes active. Use the ordinary
            // approach target below to detect that initial release.

            slowdown_approach = slowdown_approach
                || OBSERVE_APPROACH
                    && sample.crest < 0.1
                    && consistency::slowdown_approach(speed, distance, || {
                        corner_speed2.sqrt() * speed_factor
                    });
            let corner_speed2 = d.consistency.corner_speed2(world.tick, corner_speed2);
            let limit2 = corner_speed2 + 2. * brake_demand * ratio * distance;
            #[cfg(test)]
            if optimization_tests::reference() {
                target_speed = target_speed.min(limit2.sqrt());
                continue;
            }
            // A negative or undefined envelope has no root and never limited.
            if limit2 >= 0. {
                envelope2 = Some(envelope2.map_or(limit2, |least| least.min(limit2)));
            }
        }
    };
    route_cache::with_curvatures(route, d.traffic_offset, |curvatures| {
        if reference_contacts {
            route_cache::with_reference_cells(
                route,
                grip.wheel_bits(),
                d.traffic_offset,
                world.drawing.cell,
                side,
                |cells| scan(curvatures, Some(cells)),
            );
        } else {
            scan(curvatures, None);
        }
    });
    if let Some(least) = envelope2 {
        target_speed = target_speed.min(least.sqrt());
    }
    target_speed *= speed_factor;
    #[cfg(feature = "ai-profile")]
    drop(corner_profile);
    slowdown_approach &= target_speed < cruise_speed - 0.25 && speed >= target_speed - 0.15;
    if d.boundary_active && future_clearance < clearance - 0.025 {
        let fraction = ((clearance - 0.15).max(0.) / (clearance - future_clearance + 0.35))
            .sqrt()
            .clamp(0.2, 1.);
        let boundary_speed = speed * fraction;
        // In a traffic squeeze the road edge is a finite risk, not a reason
        // to crawl. Keep the ordinary corner-speed budget and steer out of
        // the squeeze; the native forecasts can prefer a small excursion.
        // A clear, gradual merge has its own curvature budget. Avoid repeatedly
        // multiplying the current speed down just because it starts off-line.
        let deep_departure = future_body_clearance < -v.param(0x10);
        target_speed = target_speed.min(if merge.is_some() && (recovering || !deep_departure) {
            boundary_speed.max(target_speed * 0.8)
        } else if traffic_margin {
            boundary_speed.max(target_speed * 0.92)
        } else {
            boundary_speed
        });
    }
    target_speed = target_speed.max(4.);
    let cooldown = v.state.raw[2] == 2;
    if cooldown {
        target_speed = target_speed.min(COOLDOWN_SPEED);
    }
    d.free_speed = target_speed;
    if let Some(t) = traffic {
        target_speed = traffic::racing_speed(target_speed, t.speed, d.aggression.lift());
    }
    if let Some((field, seconds)) = forecast {
        target_speed = traffic::racing_speed(
            target_speed,
            field.cap(d, speed, seconds),
            d.aggression.lift(),
        );
    }
    // Interrupt a sustained pedal when a falling braking envelope consumes the
    // available grip reserve. Lower skills already leave a cornering reserve;
    // tiny changes to their slower target do not require emergency pedal changes.
    let braking_approach =
        target_speed < d.target_speed - 0.15 && speed >= target_speed / skill.sqrt() - 0.15;
    d.pedals.retarget(world.tick, d.target_speed, target_speed);
    d.target_speed = target_speed;
    // Retain coasting for a slide whose forward speed is already low enough.
    let wheel_brake =
        !cooldown && (precise || d.boundary_active || forward_speed > target_speed + 0.25);
    let urgent = d.boundary_active
        || approaching_crest
        || braking_approach
        || recovering
        || target_speed < d.free_speed - 0.25
        || cooldown;
    // Mistake scheduling observes unsmoothed intent: holding a pedal must not
    // itself postpone the start of a deliberately late-braking error.
    let ordinary_action = if speed > target_speed + 0.25 {
        if wheel_brake { 0 } else { 1 }
    } else if speed < target_speed - 0.15 {
        100
    } else {
        1
    };
    let action = if recovering {
        ordinary_action
    } else {
        d.pedals
            .action(world.tick, speed, target_speed, wheel_brake, urgent)
    };
    let controls = d.consistency.controls(world.tick, action, steering);
    d.pedals.set(world.tick, controls.0 > 1);
    Ok(RacingDecision {
        controls,
        ordinary_action,
        slowdown_approach: slowdown_approach
            && ordinary_action != 100
            && !d.boundary_active
            && !approaching_crest
            && target_speed >= d.free_speed - 0.25,
    })
}

/// Map displayed skill to cornering demand. Calibrated against the GR1 solo
/// skill curve; retaining a positive budget lets beginners keep circulating.
/// Every step through 0..100 changes the demand. Above about 0.8, tarmac lap
/// times barely improve, so skills 75..95 stay below that plateau and only the
/// last points approach full demand. Above 100 the shared vehicle authority
/// boost continues to apply, without changing this factor.
fn cornering_skill(skill: u32) -> f32 {
    let skill = skill.min(100);
    let points = [
        (0, 0.37),
        (20, 0.42),
        (50, 0.48),
        (75, 0.61),
        (90, 0.71),
        (95, 0.77),
        (100, 1.),
    ];
    for [(start, low), (end, high)] in points.windows(2).map(|w| [w[0], w[1]]) {
        if skill < end {
            return low + (high - low) * (skill - start) as f32 / (end - start) as f32;
        }
    }
    1.
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn route_delta_fast_wrap_preserves_remainder_bits() {
        for length in [0.125, 1., 73.125, 1200., 100_000.] {
            for k in 0..10_000 {
                let value = (k as f32 / 10_000. * 3. - 1.) * length;
                assert_eq!(
                    wrap_route_delta(value, length).to_bits(),
                    value.rem_euclid(length).to_bits()
                );
            }
            for value in [-0., 0., -length, length] {
                assert_eq!(
                    wrap_route_delta(value, length).to_bits(),
                    value.rem_euclid(length).to_bits()
                );
            }
        }
    }

    #[test]
    fn pack_grip_envelope_matches_hotlap_on_mixed_and_wet_surfaces() {
        use crate::{
            assets::car,
            physics::{ai_module, math::*, world::Participant},
        };
        let track =
            Track::decode(include_bytes!("../../../../assets/tracks/RR/Aragon.track")).unwrap();
        let car = car::decode_pack(include_bytes!(
            "../../../../assets/cars/RR/ReverseRally.car"
        ))
        .unwrap()
        .remove(1);
        let roster = [
            Participant {
                id: "Player".into(),
                car: car.clone(),
                skill: Some(100),
            },
            Participant {
                id: "Jukka da Kre".into(),
                car,
                skill: None,
            },
        ];
        let mut template =
            World::construct(&track, &roster, 0, Default::default(), 0, None, false).unwrap();
        ai_module::select(&mut template, &track, ai_module::AiModule::Gr2).unwrap();
        template.material.fill(2);
        // A narrow loose stripe between the tyres must not supply the whole
        // car's grip. Keep some actual mixed tyre contacts around bends.
        let side = template.surface_side();
        let cell = template.drawing.cell;
        for sample in &template.gr2_ai.as_ref().unwrap().route.samples {
            let [x, z] = sample
                .position
                .map(|p| (p / cell).clamp(0., (side - 1) as f32) as usize);
            template.material[z * side + x] = 0;
        }
        let distances = [10., 275., 310., 386., 424.];
        let mut dry_speeds = [0.; 5];
        let mut wet_slows_approach = false;
        for wet_tyres in [false, true] {
            for water in [0., 0.6] {
                for (index, distance) in distances.into_iter().enumerate() {
                    let sample = template
                        .gr2_ai
                        .as_ref()
                        .unwrap()
                        .route
                        .sample(distance)
                        .clone();
                    let mut posed = template.clone();
                    posed.wetness = water;
                    posed.tyres[0].wet = wet_tyres;
                    let (ground, up) = posed
                        .heightmap
                        .query([sample.position[0], 0., sample.position[1]])
                        .unwrap();
                    let right = cross(up, [sample.tangent[0], 0., sample.tangent[1]]);
                    let right = divide(right, sqrt(xyz(right, right)));
                    let forward = cross(right, up);
                    let car = &mut posed.cars[0];
                    let position = add(ground, scale(up, car.param(0x14)));
                    car.state.set_vec(0x58, position);
                    car.state.set_vec(0x64, scale(forward, 35.));
                    car.state.set_vec(0x7c, right);
                    car.state.set_vec(0x88, up);
                    car.state.set_vec(0x94, forward);
                    car.state.raw[0xe4..0xe8].fill(0);
                    car.state.set(0xb4, 0.);
                    for wheel in 0..4 {
                        let local = car.wheel(wheel);
                        let mut point = add(
                            add(add(position, scale(right, local[0])), scale(up, local[1])),
                            scale(forward, local[2]),
                        );
                        point[1] = posed.heightmap.height(point, false);
                        car.set_point(wheel, point);
                        car.state.set(0xa4 + wheel * 4, 0.25);
                    }
                    let mut speeds = [0.; 2];
                    for (mode, hotlap) in [true, false].into_iter().enumerate() {
                        let mut world = posed.clone();
                        world.hotlap = hotlap;
                        let mut car = world.cars[0].clone();
                        crate::physics::vehicle::before_world(
                            &mut car,
                            &mut world,
                            [false; 4],
                            |car, world| {
                                racing_policy::<true>(
                                    car,
                                    0,
                                    world,
                                    1.,
                                    true,
                                    traffic::Control {
                                        live: false,
                                        forecast: None,
                                        escape: false,
                                    },
                                    None,
                                )
                                .map(|d| d.controls)
                            },
                        )
                        .unwrap();
                        speeds[mode] = world.gr2_ai.as_ref().unwrap().drivers[0].free_speed;
                    }
                    assert_eq!(
                        speeds[0].to_bits(),
                        speeds[1].to_bits(),
                        "same contact/line grip in hotlap and pack: distance {distance}, wet tyres {wet_tyres}, water {water}: {speeds:?}"
                    );
                    if !wet_tyres && water == 0. {
                        dry_speeds[index] = speeds[1];
                    }
                    if !wet_tyres && water > 0. {
                        wet_slows_approach |= speeds[1] < dry_speeds[index] - 0.1;
                    }
                }
            }
        }
        assert!(
            wet_slows_approach,
            "pack preview must account for observed wet ground"
        );
    }

    #[test]
    fn skill_demand_increases_across_entire_beginner_range_and_preserves_expert() {
        let mut previous = super::cornering_skill(0);
        assert!(previous > 0. && previous < 1.);
        for skill in 1..=100 {
            let current = super::cornering_skill(skill);
            assert!(current > previous && current <= 1.);
            previous = current;
        }
        for skill in 100..=200 {
            assert_eq!(super::cornering_skill(skill), 1.);
        }
    }
    #[test]
    fn high_grip_preserves_preview_and_ice_separates_travel_from_body_yaw() {
        for authority in [0., 0.1, 0.3, 2., 10.] {
            let dry = SteeringPreview::new(1., authority, authority * 0.4);
            assert_eq!(dry.arc_weight, 1.);
            assert_eq!(
                dry.seconds,
                (2.5 / (authority * 100.).max(1.).sqrt()).clamp(0.15, 0.6)
            );
            let ice = SteeringPreview::new(0.4, authority, authority * 0.4);
            assert_eq!(ice.arc_weight, 0.);
            assert!(ice.seconds.is_finite() && ice.seconds >= dry.seconds && ice.seconds <= 0.6);
            let travel = PlanarMotion::new([12., 3.], 2. * ice.arc_weight, ice.seconds);
            assert_eq!(travel.delta, [12. * ice.seconds, 3. * ice.seconds]);
            let body = PlanarMotion::new([0., 0.], 2., ice.seconds);
            assert!(body.body_point([0., 0.], [0., 4.2])[0] < 0.);
        }
    }
    #[test]
    fn mixed_contact_blends_without_shortening_low_grip_response() {
        let mut previous = SteeringPreview::new(0.4, 0.3, 0.12);
        for grip in [0.5, 0.6, 0.7, 0.8, 1.] {
            let next = SteeringPreview::new(grip, 0.3, 0.12);
            assert!(next.arc_weight >= previous.arc_weight);
            assert!(next.seconds <= previous.seconds);
            previous = next;
        }
    }
    #[test]
    fn prediction_turns_in_the_same_direction_as_native_integration() {
        for yaw in [-1., 1.] {
            let mut car = Vehicle {
                state: Default::default(),
                definition: Default::default(),
            };
            car.state.set_vec(0x7c, [1., 0., 0.]);
            car.state.set_vec(0x88, [0., 1., 0.]);
            car.state.set_vec(0x94, [0., 0., 1.]);
            car.state.set_vec(0x70, [0., yaw, 0.]);
            for _ in 0..10 {
                super::super::vehicle::integrate_rotate(&mut car);
            }
            let projected = PlanarMotion::new([0., 0.], yaw, 0.1).body_point([0., 0.], [0., 1.]);
            assert!((projected[0] - car.basis(2)[0]).abs() < 1e-6);
            assert!((projected[1] - car.basis(2)[2]).abs() < 1e-6);
            let delta = PlanarMotion::new([0., 10.], yaw, 0.1).delta;
            assert!(delta[0] * yaw < 0.);
            assert!((delta[1] - 0.9983342).abs() < 1e-6);
        }
        assert_eq!(PlanarMotion::new([12., 3.], 0., 0.5).delta, [6., 1.5]);
    }
    fn route() -> Route {
        Route::new(
            &[[0., 0.], [20., 20.], [40., 0.]],
            &[[0., -4., 5.], [90., -4., 5.], [180., -4., 5.]],
        )
        .unwrap()
    }
    #[test]
    fn indexed_lookahead_preserves_full_scan_order_and_float_boundaries() {
        for scale in [0.1, 1., 12.] {
            let mut r = route();
            r.length *= scale;
            for sample in &mut r.samples {
                sample.distance *= scale;
            }
            let progress_values: Vec<_> = (0..=200)
                .map(|i| r.length * (i as f32 / 200.))
                .chain(r.samples.iter().flat_map(|s| {
                    [
                        s.distance.next_down().max(0.),
                        s.distance,
                        s.distance.next_up().min(r.length),
                    ]
                }))
                .collect();
            for closed in [true, false] {
                r.closed = closed;
                for &progress in &progress_values {
                    let boundary = wrap_route_delta(
                        r.samples[r.samples.len() / 2].distance - progress,
                        r.length,
                    );
                    for horizon in [
                        0.,
                        1.,
                        5.,
                        80.,
                        r.length,
                        r.length + 1.,
                        boundary.next_down(),
                        boundary,
                        boundary.next_up(),
                    ] {
                        let expected: Vec<_> = r
                            .samples
                            .iter()
                            .enumerate()
                            .filter(|(_, s)| {
                                wrap_route_delta(s.distance - progress, r.length) <= horizon
                            })
                            .map(|(i, _)| i)
                            .collect();
                        let actual: Vec<_> = r
                            .forward_candidates(progress, horizon)
                            .filter(|(_, s)| {
                                wrap_route_delta(s.distance - progress, r.length) <= horizon
                            })
                            .map(|(i, _)| i)
                            .collect();
                        assert_eq!(
                            actual, expected,
                            "progress={progress}, horizon={horizon}, closed={closed}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn indexed_local_windows_preserve_wrap_boundaries_and_sample_order() {
        for scale in [0.1, 1., 12.] {
            let mut r = route();
            r.length *= scale;
            for s in &mut r.samples {
                s.distance *= scale;
            }
            for i in 0..=400 {
                let progress = r.length * (i as f32 / 400.);
                let boundary = wrap_route_delta(
                    r.samples[r.samples.len() / 2].distance - progress + r.length * 0.5,
                    r.length,
                ) - r.length * 0.5;
                for (low, high) in [
                    (-8., 15.),
                    (-10., 20.),
                    (-r.length, r.length),
                    (boundary.next_down(), boundary),
                    (boundary, boundary.next_up()),
                ] {
                    let expected: Vec<_> = r
                        .samples
                        .iter()
                        .enumerate()
                        .filter(|(_, s)| {
                            let along =
                                wrap_route_delta(s.distance - progress + r.length * 0.5, r.length)
                                    - r.length * 0.5;
                            (low..=high).contains(&along)
                        })
                        .map(|(i, _)| i)
                        .collect();
                    let actual: Vec<_> = r
                        .local_candidates(Some(progress), low, high)
                        .map(|(i, _)| i)
                        .collect();
                    assert_eq!(actual, expected);
                }
            }
        }
    }

    #[test]
    fn rotated_footprint_clears_a_box_corner_but_keeps_contact_margin() {
        let q = std::f32::consts::FRAC_1_SQRT_2;
        let axes = [[q, 0., -q], [-q, 0., -q]];
        // A 6-by-2 car beside a 2-by-2 box. Their object-axis bounding boxes
        // overlap, but the actual rotated footprint has more than 0.6 m room.
        assert!(3. < 1. + 4. * q + 0.6);
        assert!(Route::separated_on_car_axes(
            [-3., -3.],
            [1.; 2],
            axes,
            [3., 1.]
        ));
        assert!(Route::separated_on_car_axes(
            [3., 3.],
            [1.; 2],
            axes,
            [3., 1.]
        ));
        // Geometrically separate at 2 m, but within the retained margin.
        assert!(!Route::separated_on_car_axes(
            [-2., -2.],
            [1.; 2],
            axes,
            [3., 1.]
        ));
        assert!(!Route::separated_on_car_axes(
            [-1.5, -1.5],
            [1.; 2],
            axes,
            [3., 1.]
        ));
        assert!(!Route::separated_on_car_axes(
            [0.; 2],
            [1.; 2],
            axes,
            [3., 1.]
        ));
    }

    #[test]
    fn scenery_clearance_follows_gr1_booth_size_and_round_gr2_walls() {
        use crate::{
            assets::{car, track::Track},
            physics::{
                records::ObjectRecord,
                world::{IDS, Participant},
            },
        };
        let track =
            Track::decode(include_bytes!("../../../../assets/tracks/RR/kaward.trk")).unwrap();
        let car = car::decode_pack(include_bytes!(
            "../../../../assets/cars/RR/ReverseRally.car"
        ))
        .unwrap()
        .remove(0);
        let mut world = World::construct(
            &track,
            &[Participant {
                id: IDS[0].into(),
                car,
                skill: None,
            }],
            0,
            Default::default(),
            0,
            None,
            false,
        )
        .unwrap();
        world.heightmap = crate::physics::terrain::Heightmap::new(&vec![0; 4096], 200.)
            .unwrap()
            .into();
        let mut booth = ObjectRecord::default();
        booth.raw[0] = 11;
        booth.raw[2] = 1;
        booth.set_vec(4, [100., 0., 100.]);
        booth.set_vec(16, [0., 0., 1.]);
        let mut objects = vec![ObjectRecord::default(); 6];
        objects.push(booth);
        world.objects = objects.into();
        assert!(!Route::scenery_clear(&world, [100., 100.], [0., 1.]));
        let beside = [100. + 1.75 + world.cars[0].param(0x10) + 0.6, 100.];
        assert!(Route::scenery_clear(&world, beside, [0., 1.]));
        world.objects[6].raw[0] = 201;
        world.objects[6].raw[2] = 0;
        assert!(!Route::scenery_clear(&world, beside, [0., 1.]));
        for (kind, radius) in [(207, 8.5), (209, 3.52565)] {
            world.objects[6].raw[0] = kind;
            let x = 100. + radius * 0.92 + world.cars[0].param(0x10);
            let z = 100. + radius * 0.92 + world.cars[0].param(0x18);
            assert!(!Route::scenery_clear(&world, [x, 100.], [0., 1.]));
            assert!(Route::scenery_clear(&world, [x, z], [0., 1.]));
        }
        world.objects[6].raw[0] = 7;
        world.objects[6].raw[2] = 1;
        assert!(!Route::scenery_clear(&world, [100., 100.], [0., 1.]));
    }

    #[test]
    fn inside_notch_distinguishes_a_local_obstacle_from_a_narrow_road() {
        let mut r = route();
        for s in &mut r.samples {
            s.cut_room = [0.5; 2];
        }
        let mut pinch = r.samples[r.samples.len() / 2].clone();
        pinch.curvature = 0.05;
        assert!(!r.inside_notch(&pinch));
        for distance in [pinch.distance - 5., pinch.distance + 5.] {
            let target = r.sample(distance).distance;
            let s = r.samples.iter_mut().find(|s| s.distance == target).unwrap();
            s.cut_room = [3.; 2];
        }
        assert!(r.inside_notch(&pinch));
        pinch.curvature = -0.05;
        assert!(r.inside_notch(&pinch));
        pinch.curvature = 0.;
        assert!(!r.inside_notch(&pinch));
    }

    #[test]
    fn authored_headings_curve_between_nodes_and_wrap() {
        let r = route();
        assert_eq!(r.samples[0].tangent, [0., 1.]);
        assert!(r.sample(10.).position[1] > r.sample(10.).position[0] + 1.);
        assert_eq!(r.sample(r.length).position, r.samples[0].position);
        assert!(r.samples.windows(2).all(|p| p[1].distance > p[0].distance));
        assert!(Route::new(&[[0., 0.]; 3], &[[0., -4., 5.]; 3]).is_err());
    }
    #[test]
    fn open_pit_route_preserves_endpoints_and_does_not_wrap_at_crossing() {
        let r = Route::open(
            &[[0., 0.], [0., 40.], [20., 40.], [20., 0.]],
            &[
                [0., -5., 5.],
                [90., -5., 5.],
                [180., -5., 5.],
                [180., -5., 5.],
            ],
        )
        .unwrap();
        assert!(!r.closed);
        assert_eq!(r.position(-20.), [0., 0.]);
        assert_eq!(r.position(r.length + 20.), [20., 0.]);
        assert_eq!(r.samples.last().unwrap().position, [20., 0.]);
        assert!(r.samples.windows(2).all(|s| s[0].distance < s[1].distance));
        assert!(r.corridor.point_clearance([0., -1.], 0) > 0.);
        assert!(r.corridor.point_clearance([20., -1.], r.samples.len() - 2) > 0.);
        assert!(r.corridor.point_clearance([20., 2.], 0) < 0.);
        assert!(Route::open(&[[0., 0.], [0., 0.]], &[[0., -5., 5.]; 2]).is_err());
        assert!(Route::open(&[[0., 0.], [0., 20.]], &[[0., 5., -5.]; 2]).is_err());
    }
    #[test]
    fn state_roundtrip_rejects_nonfinite_and_wrong_roster() {
        let mut c = Context {
            planning: Planning::Full,
            pits: Vec::new(),
            route: route().into(),
            other_routes: Vec::new(),
            drivers: vec![Driver::default()],
            plans: Default::default(),
        };
        c.drivers[0].initialized = true;
        c.drivers[0].pace = 0.8;
        c.drivers[0].precise = true;
        c.drivers[0].progress = 12.5;
        c.drivers[0].pedals.set(100, true);
        let bytes = c.state_bytes();
        let expected = c.drivers.clone();
        c.drivers[0].progress = 0.;
        c.drivers[0].pedals = pedals::State::default();
        c.restore(&bytes).unwrap();
        assert_eq!(c.drivers, expected);
        c.drivers[0].pace = f32::NAN;
        assert!(c.drivers[0].validate(&c.route).is_err());
        c.restore(&bytes).unwrap();
        let mut bad = bytes.clone();
        bad[17..21].copy_from_slice(&f32::NAN.to_le_bytes());
        assert!(c.restore(&bad).is_err());
        let mut bad = bytes;
        bad[0] = 2;
        assert!(c.restore(&bad).is_err());
    }
}
