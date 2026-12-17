//! Local passing-space selection. All motion remains ordinary vehicle controls.
use super::{Route, Vehicle, World};
use crate::physics::shared::Shared;
use smallvec::SmallVec;

pub(super) const MAX_OFFSET: f32 = 8.;

/// Traffic can request a slight lift, never a convoy speed or a stop.
/// The input road speed already includes corner, grip and steering demand.
/// `lift` is the share of it the driver's aggression keeps.
pub(super) fn racing_speed(road_speed: f32, traffic_cap: f32, lift: f32) -> f32 {
    road_speed.min(traffic_cap.max(road_speed * lift))
}

#[derive(Clone, Copy)]
pub(super) struct Control<'a> {
    pub live: bool,
    pub forecast: Option<(&'a Field, f32)>,
    pub escape: bool,
}

#[derive(Debug, PartialEq)]
pub(super) struct Guidance {
    pub lane: f32,
    pub offset: f32,
    pub speed: f32,
    pub active: bool,
    pub overlap: bool,
    pub target: Option<usize>,
    pub side: f32,
    pub opponent_lane: Option<f32>,
    pub alternatives: [f32; 2],
    pub defending: bool,
    pub single_file: bool,
    pub blocked: bool,
    /// A faster car claims the inside of the next turn; every lane proposal
    /// must leave it room.
    pub yielding: bool,
    /// The road now leaves room to claim the inside of the next turn beside
    /// the target.
    pub claiming: bool,
}

/// Keep a fallback lane's commitment on its actual side of the other car.
/// Otherwise a failed inside proposal can repeatedly cancel a viable outside move.
pub(super) fn passing_side(lane: f32, opponent: Option<f32>, fallback: f32) -> f32 {
    opponent.map_or(0., |line| {
        if (lane - line).abs() > 1. {
            (lane - line).signum()
        } else {
            fallback
        }
    })
}

type Projection = (f32, f32, usize);
type CachedProjection = ([u32; 3], Option<u32>, Projection);
struct CachedRoute {
    // Retaining the Arc prevents pointer reuse and forces COW on route edits.
    route: Shared<Route>,
    nearest: NearestSamples,
    cars: [Option<CachedProjection>; crate::physics::world::MAX_DRIVERS],
}
impl CachedRoute {
    fn new(route: &Shared<Route>) -> Self {
        Self {
            nearest: NearestSamples::new(&route.samples),
            route: route.clone(),
            cars: [None; crate::physics::world::MAX_DRIVERS],
        }
    }

    fn project(&self, position: [f32; 3], progress: Option<f32>) -> Projection {
        let samples = &self.route.samples;
        if let Some(progress) = progress {
            let nearest = self.project(position, None);
            let delta = super::wrap_route_delta(
                samples[nearest.2].distance - progress + self.route.length * 0.5,
                self.route.length,
            ) - self.route.length * 0.5;
            // A forecast may slide or cut a corner beyond the controller's
            // small tracking window. That is still the same local road. Use
            // branch identity only for a topologically distant projection.
            if delta.abs() <= 40. {
                return nearest;
            }
            let mut best = (f32::INFINITY, usize::MAX);
            // Distance is ordered. Only visit the local strip, including its
            // wrapped pieces, instead of scanning every sample at a crossover.
            for center in [
                progress - self.route.length,
                progress,
                progress + self.route.length,
            ] {
                let start = samples.partition_point(|s| s.distance < center - 11.);
                let end = samples.partition_point(|s| s.distance <= center + 21.);
                for (i, s) in samples.iter().enumerate().take(end).skip(start) {
                    // Retain the exact wrap arithmetic at interval boundaries.
                    if !near_progress(&self.route, s.distance, Some(progress)) {
                        continue;
                    }
                    let distance = (s.position[0] - position[0]).powi(2)
                        + (s.position[1] - position[2]).powi(2);
                    if distance < best.0 || (distance == best.0 && i < best.1) {
                        best = (distance, i);
                    }
                }
            }
            // Branch identity resolves overlapping road corridors. A distant
            // linear forecast can be well outside both roads; do not snap that
            // body back onto its old branch and invent a following conflict.
            let point = [position[0], position[2]];
            if self.route.corridor.point_clearance(point, nearest.2) < 0.
                || self.route.corridor.point_clearance(point, best.1) < 0.
            {
                return nearest;
            }
            return project_sample(&self.route, position, best.1);
        }
        let best = self.nearest.find(samples, [position[0], position[2]]);
        project_sample(&self.route, position, best)
    }
}

/// Exact nearest route sample by squared planar distance, lowest index on
/// ties. Each node keeps the actual bounds of its samples. A rounded offset
/// from a bound never exceeds the rounded offset of a sample beyond it, so a
/// node is skipped only when none of its samples can match or beat the best.
struct NearestSamples {
    nodes: Vec<NearestNode>,
    order: Vec<u32>,
}

struct NearestNode {
    lo: [f32; 2],
    hi: [f32; 2],
    samples: std::ops::Range<u32>,
    /// Both children follow their parent; the second starts here.
    split: Option<u32>,
}

impl NearestSamples {
    const LEAF: usize = 8;

    fn new(samples: &[super::Sample]) -> Self {
        let mut tree = Self {
            nodes: Vec::new(),
            order: (0..samples.len() as u32).collect(),
        };
        tree.build(samples, 0..samples.len());
        tree
    }

    fn build(&mut self, samples: &[super::Sample], range: std::ops::Range<usize>) {
        let mut lo = [f32::INFINITY; 2];
        let mut hi = [f32::NEG_INFINITY; 2];
        for &i in &self.order[range.clone()] {
            let p = samples[i as usize].position;
            for axis in 0..2 {
                lo[axis] = lo[axis].min(p[axis]);
                hi[axis] = hi[axis].max(p[axis]);
            }
        }
        let node = self.nodes.len();
        self.nodes.push(NearestNode {
            lo,
            hi,
            samples: range.start as u32..range.end as u32,
            split: None,
        });
        if range.len() <= Self::LEAF {
            return;
        }
        let axis = usize::from(hi[1] - lo[1] > hi[0] - lo[0]);
        let middle = range.start + range.len() / 2;
        self.order[range.clone()].select_nth_unstable_by(middle - range.start, |&a, &b| {
            samples[a as usize].position[axis].total_cmp(&samples[b as usize].position[axis])
        });
        self.build(samples, range.start..middle);
        self.nodes[node].split = Some(self.nodes.len() as u32);
        self.build(samples, middle..range.end);
    }

    fn bound(node: &NearestNode, p: [f32; 2]) -> f32 {
        let gap = |axis: usize| {
            if p[axis] < node.lo[axis] {
                node.lo[axis] - p[axis]
            } else if p[axis] > node.hi[axis] {
                p[axis] - node.hi[axis]
            } else {
                0.
            }
        };
        gap(0).powi(2) + gap(1).powi(2)
    }

    fn find(&self, samples: &[super::Sample], p: [f32; 2]) -> usize {
        let mut best = (f32::INFINITY, usize::MAX);
        let mut stack = SmallVec::<[u32; 32]>::new();
        stack.push(0);
        while let Some(index) = stack.pop() {
            let node = &self.nodes[index as usize];
            // Equal bounds may still hold an equally near lower index.
            if Self::bound(node, p) > best.0 {
                continue;
            }
            let Some(split) = node.split else {
                for &i in &self.order[node.samples.start as usize..node.samples.end as usize] {
                    let s = &samples[i as usize];
                    let i = i as usize;
                    let distance = (s.position[0] - p[0]).powi(2) + (s.position[1] - p[1]).powi(2);
                    if distance < best.0 || (distance == best.0 && i < best.1) {
                        best = (distance, i);
                    }
                }
                continue;
            };
            let (first, second) = (index + 1, split);
            // Visit the nearer child first so the farther one is usually pruned.
            if Self::bound(&self.nodes[first as usize], p)
                <= Self::bound(&self.nodes[second as usize], p)
            {
                stack.extend([second, first]);
            } else {
                stack.extend([first, second]);
            }
        }
        best.1
    }
}

thread_local! {
    static PROJECTIONS: std::cell::RefCell<Vec<CachedRoute>> = const { std::cell::RefCell::new(Vec::new()) };
}

fn cached_project(
    route: &Shared<Route>,
    slot: usize,
    position: [f32; 3],
    progress: Option<f32>,
) -> Projection {
    PROJECTIONS.with_borrow_mut(|cache| {
        let index = if let Some(index) = cache.iter().position(|entry| entry.route.ptr_eq(route)) {
            index
        } else {
            if cache.len() == crate::physics::world::MAX_DRIVERS {
                cache.remove(0);
            }
            cache.push(CachedRoute::new(route));
            cache.len() - 1
        };
        let bits = position.map(f32::to_bits);
        let hint = progress.map(f32::to_bits);
        if let Some((previous, previous_hint, projection)) = cache[index].cars[slot]
            && previous == bits
            && previous_hint == hint
        {
            return projection;
        }
        let result = cache[index].project(position, progress);
        cache[index].cars[slot] = Some((bits, hint, result));
        result
    })
}

fn body_extent(
    width: f32,
    length: f32,
    right: [f32; 3],
    forward: [f32; 3],
    tangent: [f32; 2],
) -> [f32; 2] {
    [
        width * (right[0] * tangent[1] - right[2] * tangent[0]).abs()
            + length * (forward[0] * tangent[1] - forward[2] * tangent[0]).abs(),
        width * (right[0] * tangent[0] + right[2] * tangent[1]).abs()
            + length * (forward[0] * tangent[0] + forward[2] * tangent[1]).abs(),
    ]
}

struct Neighbor {
    slot: usize,
    along: f32,
    lateral: f32,
    reservation: f32,
    yields: bool,
    speed: f32,
    width: f32,
    length: f32,
    departing: bool,
    /// A faster car tucked behind our tail on the inside of the next turn.
    claims_inside: bool,
}
impl Neighbor {
    fn blocks(&self, lateral: f32) -> bool {
        !self.departing
            && self.speed < 3.
            && self.along > -self.length * 0.5
            && self.along < self.length + 12.
            && (self.lateral - lateral).abs() < self.width + 1.
    }
    fn alongside(&self, lateral: f32) -> bool {
        self.along.abs() < self.length - 0.1 && (lateral - self.lateral).abs() > self.width * 0.3
    }
    fn approaching(&self, speed: f32) -> bool {
        self.along > 0. && self.along < self.length + 2. + (speed - self.speed).max(0.) * 1.2
    }
    /// Its nose is within `reach` of our tail (1.5 m at aggression 5), at
    /// least half a passing width toward `side`, and it is closing or
    /// targeting us. With 3 m wide cars an inside line rarely leaves full
    /// width beside a car that holds the racing line, so the leader concedes
    /// before the bodies overlap.
    fn claims(&self, lateral: f32, side: f32, speed: f32, targeting: bool, reach: f32) -> bool {
        self.along <= -(self.length - 0.1)
            && self.along > -(self.length + reach)
            && (self.lateral - lateral) * side > self.width * 0.5
            && (targeting || self.speed > speed + 0.3)
    }
    fn beside(&self, lateral: f32) -> bool {
        self.alongside(lateral) || self.claims_inside
    }
    fn needs_attention(&self, speed: f32, lateral: f32) -> bool {
        // A close follower must not disable the leader's clear-road guidance.
        // Rear traffic needs lateral overlap or a separate defensive threat.
        self.alongside(lateral) || self.approaching(speed)
    }
}

fn departing(world: &World, slot: usize) -> bool {
    let released = world
        .start_grid
        .as_ref()
        .and_then(|g| g.released_at[slot])
        .unwrap_or(0);
    world.skills[slot].is_some() && world.tick.saturating_sub(released) < 50
}

struct HeightCheck<'a> {
    world: &'a World,
    car: &'a Vehicle,
    above_ground: Option<f32>,
}
impl<'a> HeightCheck<'a> {
    fn new(world: &'a World, car: &'a Vehicle) -> Self {
        Self {
            world,
            car,
            above_ground: None,
        }
    }

    fn above_ground(&self, car: &Vehicle) -> f32 {
        #[cfg(test)]
        super::optimization_tests::count(|work| work.height_samples += 1);
        let p = car.state.vec(0x58);
        p[1] - self.world.heightmap.height(p, true)
    }

    fn separated(&mut self, other: &Vehicle) -> bool {
        let p = self.car.state.vec(0x58);
        let q = other.state.vec(0x58);
        let margin = self.car.param(0x14) + other.param(0x14) + 0.8;
        if (p[1] - q[1]).abs() <= margin {
            return false;
        }
        // Compare clearance above the terrain too, so banking stays visible
        // while separate bridge levels remain separate. This cache belongs to
        // one query; vehicle motion and terrain edits cannot leave stale data.
        #[cfg(test)]
        if super::optimization_tests::reference() {
            return (self.above_ground(self.car) - self.above_ground(other)).abs() > margin;
        }
        let own = match self.above_ground {
            Some(value) => value,
            None => {
                let value = self.above_ground(self.car);
                self.above_ground = Some(value);
                value
            }
        };
        (own - self.above_ground(other)).abs() > margin
    }
}

/// A stopped queue needs a direction even when no lane is completely clear.
/// Prefer empty space, then a shallow rub, and avoid crossing an adjacent car.
/// The bounded native forecasts decide whether each proposal makes progress.
fn escape_lane(
    neighbors: &[Neighbor],
    bounds: [f32; 2],
    lateral: f32,
    previous: f32,
    side: f32,
) -> f32 {
    let mut lanes = vec![bounds[0], bounds[1]];
    for n in neighbors
        .iter()
        .filter(|n| n.along > -n.length && n.along < n.length + 15.)
    {
        lanes.extend([n.lateral - n.width - 0.25, n.lateral + n.width + 0.25]);
    }
    let cost = |lane: f32| {
        let mut cost = (lane - lateral).abs() * 0.2 + (lane - previous).abs() * 0.15;
        cost += if lane * side < 0. { 0.4 } else { 0. };
        for n in neighbors {
            if n.along < -n.length || n.along > n.length + 15. {
                continue;
            }
            let intrusion = (n.width + 0.1 - (lane - n.lateral).abs()).max(0.);
            cost += intrusion * 8.;
            if n.alongside(lateral) && (lateral - n.lateral) * (lane - n.lateral) < 0. {
                cost += 20.;
            }
        }
        cost
    };
    lanes
        .into_iter()
        .map(|l| l.clamp(bounds[0], bounds[1]))
        .min_by(|a, b| cost(*a).total_cmp(&cost(*b)))
        .unwrap()
}

/// What one driver asks of a lane choice: the car it is passing, the road it
/// may use, where it is and which side it prefers.
#[derive(Clone, Copy, Default)]
struct LaneRequest {
    /// The opponent being passed.
    target: Option<usize>,
    /// Usable lateral offsets, lowest first.
    bounds: [f32; 2],
    /// The lane the driver is already committed to.
    previous: f32,
    /// The car's current lateral offset.
    lateral: f32,
    /// The preferred passing side: -1, 0 or 1.
    inside: f32,
    /// Whether leaving the preferred side of the target costs extra.
    committed: bool,
    /// The direction of the next turn: -1, 0 or 1.
    turn: f32,
    /// Defaults to rating 5, the unrated controller.
    aggression: super::aggression::Rating,
}

/// Compare a fixed set of passing lanes against the nearby cars. This performs
/// no physics steps or world copies. Retaining a safe previous lane avoids
/// switching sides while the car is still moving into a gap.
fn choose_lane(neighbors: &[Neighbor], request: LaneRequest) -> f32 {
    let LaneRequest {
        target,
        bounds,
        previous,
        lateral,
        inside,
        committed,
        turn,
        aggression,
    } = request;
    let crowding = 3. * aggression.contact_cost();
    let lunge = aggression.lunge();
    let opponent = target.and_then(|slot| neighbors.iter().find(|n| n.slot == slot));
    let mut lanes = vec![previous, 0., lateral];
    if let Some(n) = opponent {
        let line = if n.along > n.length {
            n.reservation
        } else {
            n.lateral
        };
        lanes.extend([line - n.width - 0.15, line + n.width + 0.15]);
        if bounds[1] - bounds[0] > n.width + 0.2 {
            lanes.extend(bounds);
        }
        lanes.extend([line - n.width * 0.7, line + n.width * 0.7]);
    }
    for n in neighbors.iter().filter(|n| n.beside(lateral)) {
        let lateral = n.reservation.clamp(bounds[0], bounds[1]);
        lanes.extend([lateral - n.width - 0.15, lateral + n.width + 0.15]);
    }
    let cost = |lane: f32| {
        let mut cost = lane.abs() * 0.1 + (lane - previous).abs() * 0.3;
        if opponent.is_some() {
            cost += if lane * inside > 0. { -1.5 } else { 0. };
        } else {
            cost += lane.abs();
        }
        for n in neighbors {
            let alongside = n.beside(lateral);
            let in_exit =
                opponent.is_some_and(|o| n.along > 0. && n.along < o.along + n.length + 5.);
            if Some(n.slot) != target && !alongside && !in_exit {
                continue;
            }
            let line = if alongside {
                n.reservation.clamp(bounds[0], bounds[1])
            } else if n.along <= n.length {
                n.lateral
            } else {
                n.reservation
            };
            // Close behind the target and far enough toward the inside of the
            // next turn to claim it, the target concedes the inside once our
            // nose reaches its tail. Price that lane against the yielded line
            // when the road leaves the target room outside.
            let yielded = lane - turn * n.width;
            let line = if Some(n.slot) == target
                && !alongside
                && turn != 0.
                && n.along < n.length + lunge
                && lane * turn > 0.
                && (lane - line) * turn >= n.width * 0.55
                && (bounds[0]..=bounds[1]).contains(&yielded)
            {
                if turn > 0. {
                    line.min(yielded)
                } else {
                    line.max(yielded)
                }
            } else {
                line
            };
            // Space is a preference, not a veto. The native forecast decides
            // whether squeezing through carries more speed than the detour.
            cost += (n.width - (lane - line).abs()).max(0.) * crowding;
            if alongside && (lateral - line) * (lane - line) < 0. {
                cost += 12.;
            }
            if Some(n.slot) == target && committed && (lane - line) * inside < 0. {
                cost += 1.;
            }
        }
        cost
    };
    lanes
        .into_iter()
        .map(|lane| lane.clamp(bounds[0], bounds[1]))
        .min_by(|a, b| cost(*a).total_cmp(&cost(*b)))
        .unwrap()
}

fn near_progress(route: &Route, distance: f32, progress: Option<f32>) -> bool {
    progress.is_none_or(|p| {
        let delta = super::wrap_route_delta(distance - p + route.length * 0.5, route.length)
            - route.length * 0.5;
        (-10. ..=20.).contains(&delta)
    })
}

/// Car-specific racing lines retain the authored sample indices, but smoothing
/// changes their arc lengths. Transfer the cursor by sample, never by metres.
fn opponent_progress(driver: &super::Driver, route: &Route) -> Option<f32> {
    driver
        .initialized
        .then(|| route.samples[driver.segment].distance)
}

/// Forecast cars outside the coupled pair move without running their AI.
/// Advance their branch cursor too; a frozen hint becomes stale within a
/// horizon and would incorrectly pin a moving car behind its predicted pose.
pub(super) fn track_extrapolated(world: &mut World, slot: usize) {
    let ai = world.gr2_ai.as_mut().unwrap();
    let route = if slot == 0 {
        &ai.route
    } else {
        &ai.other_routes[slot - 1]
    };
    let driver = &mut ai.drivers[slot];
    track_predicted_position(route, slot, world.cars[slot].state.vec(0x58), driver);
}

fn track_predicted_position(
    route: &Shared<Route>,
    slot: usize,
    position: [f32; 3],
    driver: &mut super::Driver,
) {
    let (progress, lateral, segment) =
        cached_project(route, slot, position, opponent_progress(driver, route));
    driver.progress = progress;
    driver.segment = segment;
    driver.lateral_error = lateral;
    driver.initialized = true;
}

fn project(route: &Route, position: [f32; 3], progress: Option<f32>) -> (f32, f32, usize) {
    let (index, _) = route
        .local_candidates(progress, -10., 20.)
        .filter(|(_, s)| near_progress(route, s.distance, progress))
        .min_by(|(_, a), (_, b)| {
            let distance = |s: &super::Sample| {
                (s.position[0] - position[0]).powi(2) + (s.position[1] - position[2]).powi(2)
            };
            distance(a).total_cmp(&distance(b))
        })
        .expect("nonempty route");
    project_sample(route, position, index)
}

fn project_sample(route: &Route, position: [f32; 3], index: usize) -> Projection {
    let sample = &route.samples[index];
    let dx = position[0] - sample.position[0];
    let dz = position[2] - sample.position[1];
    (
        super::wrapped_distance(
            sample.distance + dx * sample.tangent[0] + dz * sample.tangent[1],
            route.length,
        ),
        dx * sample.tangent[1] - dz * sample.tangent[0],
        index,
    )
}

pub(super) fn guide(
    v: &Vehicle,
    slot: usize,
    world: &World,
    propose: bool,
    escape: bool,
) -> Guidance {
    let ai = world.gr2_ai.as_ref().unwrap();
    let shared_route = if slot == 0 {
        &ai.route
    } else {
        &ai.other_routes[slot - 1]
    };
    let route = &**shared_route;
    let driver = &ai.drivers[slot];
    let p = v.state.vec(0x58);
    let velocity = v.state.vec(0x64);
    let speed = super::corridor::norm([velocity[0], velocity[2]]);
    let (progress, lateral, index) =
        project(route, p, driver.initialized.then_some(driver.progress));
    let mut neighbors = Vec::new();
    let mut heights = HeightCheck::new(world, v);
    for (other, car) in world.cars.iter().enumerate() {
        if other == slot
            || world.ghost(other)
            || world.ghost(slot)
            || world.hotlap
            || world.blue_flagged(slot, other)
        {
            continue;
        }
        let q = car.state.vec(0x58);
        if super::corridor::norm([p[0] - q[0], p[2] - q[2]]) > 65. || heights.separated(car) {
            continue;
        }
        let (s, offset, i) = cached_project(
            shared_route,
            other,
            q,
            opponent_progress(&ai.drivers[other], route),
        );
        let along = super::wrap_route_delta(s - progress + route.length * 0.5, route.length)
            - route.length * 0.5;
        let tangent = route.samples[i].tangent;
        let vel = car.state.vec(0x64);
        let other_speed = (vel[0] * tangent[0] + vel[2] * tangent[1]).max(0.);
        let [width, length] = body_extent(
            car.param(0x10),
            car.param(0x18),
            car.basis(0),
            car.basis(2),
            tangent,
        );
        if along > -(length + v.param(0x18) + 4.)
            && along < (speed * 1.8 + 12.).max(if other_speed < 2. { 60. } else { 25. })
        {
            neighbors.push(Neighbor {
                slot: other,
                along,
                lateral: offset,
                reservation: if world.skills[other].is_some() && ai.drivers[other].traffic_tracking
                {
                    ai.drivers[other].traffic_lane
                } else {
                    offset
                },
                yields: world.skills[other].is_some(),
                speed: other_speed,
                width: width + v.param(0x10) + 0.15,
                length: length + v.param(0x18) + 0.6,
                departing: departing(world, other),
                claims_inside: false,
            });
        }
    }
    let blocked = escape && neighbors.iter().any(|n| n.blocks(lateral));
    let threatened = neighbors.iter().any(|n| {
        n.along < -n.length
            && -n.along < n.length + 2. + (n.speed - speed).max(0.) * 1.2
            && (n.speed > speed + 0.3 || ai.drivers[n.slot].traffic_target == Some(slot))
    });
    let overlap = neighbors.iter().any(|n| n.alongside(lateral));
    if !propose {
        // Ordinary control ticks use the committed policy. Proposing alternate
        // lanes and scanning upcoming turns here cannot change that policy.
        let claimed = neighbors.iter().any(|n| {
            let side = (n.lateral - lateral).signum();
            n.claims(
                lateral,
                side,
                speed,
                ai.drivers[n.slot].traffic_target == Some(slot),
                driver.aggression.concession(),
            ) && (driver.traffic_lane - lateral) * side <= 0.
        });
        let active = blocked
            || claimed
            || neighbors.iter().any(|n| n.needs_attention(speed, lateral))
            || (driver.defending && threatened);
        let entering = active
            && !driver.traffic_active
            && !driver.traffic_tracking
            && driver.traffic_lane.abs() < 0.1;
        let lane = if entering {
            lane_at(&route.samples[index], lateral).clamp(-MAX_OFFSET, MAX_OFFSET)
        } else if active {
            driver.traffic_lane
        } else {
            0.
        };
        // An old lane is not an opponent. Once the exchange ends, the road
        // controller plans a gradual return from the actual body position.
        let offset = if entering {
            lane
        } else if active {
            approach(driver.traffic_offset, lane)
        } else {
            0.
        };
        return Guidance {
            lane,
            offset,
            speed: speed_cap(
                &neighbors,
                lateral,
                lane,
                speed,
                route.limits[2] * 0.65,
                driver.aggression.standoff(),
            ),
            active,
            overlap: neighbors.iter().any(|n| {
                n.along.abs() < n.length - 0.1 && (lateral - n.lateral).abs() > n.width * 0.3
            }),
            target: driver.traffic_target.filter(|_| active),
            side: if active { driver.passing_side } else { 0. },
            opponent_lane: None,
            alternatives: [lane; 2],
            defending: driver.defending && active,
            single_file: false,
            blocked,
            yielding: false,
            claiming: false,
        };
    }
    // An offset launch/landing has little steering authority to resolve a
    // squeeze. Settle back before a crest, but never merge through a car
    // already alongside. Flat-road overtaking is unchanged.
    let single_file =
        !blocked && near_crest(route, progress) && !neighbors.iter().any(|n| n.alongside(lateral));
    // Intent uses unobstructed pace, not the speed after following has already
    // slowed us down. Commit until fully ahead; matching speed isn't giving up.
    let mut target = driver.traffic_target.filter(|slot| {
        !single_file
            && neighbors.iter().any(|n| {
                n.slot == *slot
                    && n.along > -n.length - 2.
                    && n.needs_attention(driver.free_speed.max(speed), lateral)
            })
    });
    if target.is_none() && (driver.traffic_settled == 50 || blocked) && !single_file {
        target = neighbors
            .iter()
            .filter(|n| {
                n.along > 0.
                    && (blocked || !n.yields || ai.drivers[n.slot].traffic_settled == 50)
                    && n.approaching(driver.free_speed.max(speed))
                    && (n.lateral - lateral).abs() < n.width + 0.5
                    && (driver.free_speed.max(speed)
                        > n.speed + driver.aggression.passing_advantage()
                        || n.along < n.length + driver.aggression.close_range())
            })
            .min_by(|a, b| a.along.total_cmp(&b.along))
            .map(|n| n.slot);
    }
    let mut room = route.samples[index].passing_room;
    let ahead = (speed * 0.3).max(6.);
    let mut turn = 0.;
    let mut corner_room = room;
    let mut turn_weight = 0.;
    let mut apex = index;
    let mut apex_curvature = 0.;
    // Every test below is bounded by the longest lookahead. Keep authored order
    // and the exact distance tests, including samples across the lap seam.
    for (i, sample) in route.forward_candidates(progress, (speed * 2.).max(25.)) {
        let distance = super::wrap_route_delta(sample.distance - progress, route.length);
        if distance <= ahead {
            room[0] = room[0].min(sample.passing_room[0]);
            room[1] = room[1].min(sample.passing_room[1]);
        }
        if distance < (speed * 0.9).max(12.) {
            corner_room[0] = corner_room[0].min(sample.passing_room[0]);
            corner_room[1] = corner_room[1].min(sample.passing_room[1]);
        }
        if distance < (speed * 2.).max(25.)
            && sample.curvature.abs() > 0.015
            && sample.curvature.abs() / (1. + distance / 15.) > turn_weight
        {
            turn = -sample.curvature.signum();
            turn_weight = sample.curvature.abs() / (1. + distance / 15.);
        }
        if distance < (speed * 1.5).max(20.) && sample.curvature.abs() > apex_curvature {
            apex = i;
            apex_curvature = sample.curvature.abs();
        }
    }
    let bounds = [-(room[0] - 0.5).max(0.), (room[1] - 0.5).max(0.)];
    // A car width of verge is preferable to stopping when the road is blocked.
    // Ordinary overtaking retains the authored road bounds.
    let escape_bounds = [
        (bounds[0] - v.param(0x10) * 2.).max(-MAX_OFFSET),
        (bounds[1] + v.param(0x10) * 2.).min(MAX_OFFSET),
    ];
    // The inside car must fit at the apex, not only at turn-in. Once it has
    // overlap, reserve its narrowing corridor and let the outside car arc wide.
    for n in &mut neighbors {
        n.claims_inside = turn != 0.
            && !single_file
            && n.claims(
                lateral,
                turn,
                speed,
                ai.drivers[n.slot].traffic_target == Some(slot),
                driver.aggression.concession(),
            );
        if n.along < n.length - 0.1 || n.claims_inside {
            n.reservation = n.lateral;
        }
        if n.claims_inside || n.alongside(lateral) && n.lateral * turn > 0. {
            n.reservation = n.reservation.clamp(
                -(corner_room[0] - 0.5).max(0.),
                (corner_room[1] - 0.5).max(0.),
            );
        }
    }
    let commitment = if driver.traffic_offset.abs() > 0.5 {
        driver.traffic_offset
    } else {
        driver.traffic_lane
    };
    // Hold the target until the road planner can assess the new transition.
    // Reconsidering it between forecasts invalidates their scenery clearance.
    let yielding = neighbors.iter().any(|n| n.claims_inside);
    let defending = !single_file
        && target.is_none()
        && driver.traffic_settled == 50
        && threatened
        && !overlap
        && !yielding
        && turn != 0.
        && (driver.defending || driver.aggression.defends(apex + slot * 17));
    // Once the road leaves room to claim the inside of the next turn beside
    // the target, take it: an earlier outside commitment usually came from a
    // narrow straight before the braking zone opened up.
    let claimable = turn != 0.
        && target
            .and_then(|slot| neighbors.iter().find(|n| n.slot == slot))
            .is_some_and(|n| {
                let line = if n.along > n.length {
                    n.reservation
                } else {
                    n.lateral
                };
                let lane = line + turn * n.width * 0.55;
                n.along > 0.
                    && n.along < n.length + driver.aggression.lunge()
                    && lane * turn > 0.
                    && (bounds[0]..=bounds[1]).contains(&lane)
                    && (bounds[0]..=bounds[1]).contains(&(lane - turn * n.width))
            });
    let side = if target.is_none() {
        0.
    } else if claimable {
        turn
    } else if target == driver.traffic_target && driver.passing_side != 0. {
        driver.passing_side
    } else if turn != 0. {
        turn
    } else if slot.is_multiple_of(2) {
        -1.
    } else {
        1.
    };
    let active = target.is_some()
        || defending
        || blocked
        || yielding
        || neighbors.iter().any(|n| n.needs_attention(speed, lateral));
    let request = LaneRequest {
        target,
        bounds,
        previous: commitment,
        lateral,
        inside: side,
        committed: target.is_some(),
        turn,
        aggression: driver.aggression,
    };
    let goal = if !active {
        0.
    } else if blocked {
        escape_lane(&neighbors, escape_bounds, lateral, commitment, side)
    } else if propose && defending {
        (turn * 1.5).clamp(bounds[0], bounds[1])
    } else if propose {
        choose_lane(&neighbors, request)
    } else {
        driver.traffic_lane
    };
    let offset = if active {
        approach(driver.traffic_offset, goal)
    } else {
        0.
    };
    let cap = speed_cap(
        &neighbors,
        lateral,
        goal,
        speed,
        route.limits[2] * 0.65,
        driver.aggression.standoff(),
    );
    let split = target
        .and_then(|slot| neighbors.iter().find(|n| n.slot == slot))
        .map_or(0., |n| n.lateral)
        .clamp(escape_bounds[0], escape_bounds[1]);
    let opposite_bounds = if goal < split {
        [split, escape_bounds[1]]
    } else {
        [escape_bounds[0], split]
    };
    Guidance {
        lane: goal,
        offset,
        speed: cap,
        active,
        overlap: neighbors
            .iter()
            .any(|n| n.along.abs() < n.length - 0.1 && (lateral - n.lateral).abs() > n.width * 0.3),
        side,
        opponent_lane: target
            .and_then(|slot| neighbors.iter().find(|n| n.slot == slot))
            .map(|n| {
                if n.along > n.length {
                    n.reservation
                } else {
                    n.lateral
                }
            }),
        target: if propose {
            target
        } else {
            driver.traffic_target
        },
        defending: if propose { defending } else { driver.defending },
        single_file,
        blocked,
        yielding,
        claiming: claimable,
        alternatives: if blocked {
            // Compare the clean road proposal as well as the opposite escape.
            [
                escape_lane(&neighbors, opposite_bounds, lateral, commitment, -side),
                choose_lane(
                    &neighbors,
                    LaneRequest {
                        committed: false,
                        ..request
                    },
                ),
            ]
        } else {
            [
                choose_lane(
                    &neighbors,
                    LaneRequest {
                        inside: -side,
                        ..request
                    },
                ),
                choose_lane(
                    &neighbors,
                    LaneRequest {
                        target: None,
                        inside: 0.,
                        committed: false,
                        ..request
                    },
                ),
            ]
        },
    }
}

fn near_crest(route: &Route, progress: f32) -> bool {
    route.samples.iter().any(|s| {
        let ahead = super::wrap_route_delta(s.distance - progress, route.length);
        s.crest > 0.1 && (ahead < route.limits[0] * 2. || route.length - ahead < 30.)
    })
}

fn speed_cap(
    neighbors: &[Neighbor],
    lateral: f32,
    goal: f32,
    speed: f32,
    braking: f32,
    standoff: f32,
) -> f32 {
    let mut cap = f32::INFINITY;
    for n in neighbors {
        if n.along < -n.length {
            continue;
        }
        // Soften the closing speed until the physical body has cleared the
        // other car; a selected passing target is not itself a completed pass.
        let gap = (n.along - n.length).max(0.);
        let crossing = (lateral - n.lateral).abs() < n.width - 0.2;
        let beside = n.along < n.length * 0.8 && (lateral - n.lateral).abs() > n.width * 0.5;
        let passing = (goal - n.lateral).abs() >= n.width;
        let time = gap / (speed - n.speed).max(0.5);
        // Yield only to a body in our path. Once alongside, use the road pace
        // and lateral separation, not the lead car's speed as a convoy cap.
        let clear_time = ((n.width - (lateral - n.lateral).abs()).max(0.) / 3.).max(0.15);
        if crossing && !beside && n.along > 0. && (!passing || time < clear_time + 0.3) {
            let crawl = if passing { 3. } else { 0. };
            // The obstacle is moving: shed closing speed, not our absolute
            // speed over its current location. The latter makes the entire
            // field brake when a leader reaches a corner 40 metres ahead.
            let closing = (2. * braking * gap)
                .sqrt()
                .min((gap - standoff).max(0.) / 0.5);
            cap = cap.min((n.speed + closing).max(crawl));
        }
    }
    cap
}

pub(super) fn approach(offset: f32, lane: f32) -> f32 {
    offset + (lane - offset).clamp(-0.08, 0.08)
}

pub(super) fn lane_at(sample: &super::Sample, lane: f32) -> f32 {
    lane.clamp(
        -(sample.passing_room[0] - 0.5).max(0.),
        (sample.passing_room[1] - 0.5).max(0.),
    )
}

/// Score current overlap without building the speed, reservation and opponent
/// data needed by a complete traffic forecast. Keep the field's projection,
/// filtering and summation order so policy rankings remain bit-identical.
pub(super) fn overlap(world: &World, slot: usize, d: &super::Driver) -> f32 {
    #[cfg(test)]
    {
        super::optimization_tests::count(|work| work.overlap_queries += 1);
        if super::optimization_tests::reference() {
            return Field::new(world, slot).overlap(d);
        }
    }
    if world.ghost(slot) || world.hotlap {
        return 0.;
    }
    let ai = world.gr2_ai.as_ref().unwrap();
    let route = if slot == 0 {
        &ai.route
    } else {
        &ai.other_routes[slot - 1]
    };
    let v = &world.cars[slot];
    let (start, _, _) = project(
        route,
        v.state.vec(0x58),
        ai.drivers[slot]
            .initialized
            .then_some(ai.drivers[slot].progress),
    );
    let travelled = super::wrap_route_delta(d.progress - start + route.length * 0.5, route.length)
        - route.length * 0.5;
    let mut heights = HeightCheck::new(world, v);
    let mut result = 0.;
    for (other, car) in world.cars.iter().enumerate() {
        if other == slot || world.ghost(other) || world.blue_flagged(slot, other) {
            continue;
        }
        let (s, lateral, i) = cached_project(
            route,
            other,
            car.state.vec(0x58),
            opponent_progress(&ai.drivers[other], route),
        );
        let along = super::wrap_route_delta(s - start + route.length * 0.5, route.length)
            - route.length * 0.5;
        if !(-12. ..80.).contains(&along) && ai.drivers[slot].traffic_target != Some(other) {
            continue;
        }
        let [width, length] = body_extent(
            car.param(0x10),
            car.param(0x18),
            car.basis(0),
            car.basis(2),
            route.samples[i].tangent,
        );
        let width = v.param(0x10) + width + 0.15;
        let length = v.param(0x18) + length + 0.6;
        let separation = (d.lateral_error - lateral).abs();
        if separation < width - 0.2 && (along - travelled).abs() < length && !heights.separated(car)
        {
            result += (0.85 - separation / width).max(0.);
        }
    }
    result
}

/// Nearby bodies used to select the bounded interactive forecast and score its
/// result. The planner advances at most two opponents with native vehicle steps.
pub(super) struct Field {
    start: f32,
    length: f32,
    braking: f32,
    cars: Vec<Neighbor>,
}
impl Field {
    pub fn new(world: &World, slot: usize) -> Self {
        #[cfg(test)]
        super::optimization_tests::count(|work| work.fields += 1);
        let ai = world.gr2_ai.as_ref().unwrap();
        let route = if slot == 0 {
            &ai.route
        } else {
            &ai.other_routes[slot - 1]
        };
        let v = &world.cars[slot];
        let (start, _, _) = project(
            route,
            v.state.vec(0x58),
            ai.drivers[slot]
                .initialized
                .then_some(ai.drivers[slot].progress),
        );
        let mut cars = Vec::new();
        let mut heights = HeightCheck::new(world, v);
        for (other, car) in world.cars.iter().enumerate() {
            if other == slot
                || world.ghost(other)
                || world.ghost(slot)
                || world.hotlap
                || world.blue_flagged(slot, other)
            {
                continue;
            }
            let p = car.state.vec(0x58);
            if heights.separated(car) {
                continue;
            }
            let (s, lateral, i) = cached_project(
                route,
                other,
                p,
                opponent_progress(&ai.drivers[other], route),
            );
            let along = super::wrap_route_delta(s - start + route.length * 0.5, route.length)
                - route.length * 0.5;
            // A completed pass must keep its reward even when the target
            // falls beyond the ordinary neighborhood behind the candidate.
            if !(-12. ..80.).contains(&along) && ai.drivers[slot].traffic_target != Some(other) {
                continue;
            }
            let tangent = route.samples[i].tangent;
            let vel = car.state.vec(0x64);
            let [width, length] = body_extent(
                car.param(0x10),
                car.param(0x18),
                car.basis(0),
                car.basis(2),
                tangent,
            );
            cars.push(Neighbor {
                slot: other,
                along,
                lateral,
                reservation: if world.skills[other].is_some() && ai.drivers[other].traffic_tracking
                {
                    ai.drivers[other].traffic_lane
                } else {
                    lateral
                },
                yields: world.skills[other].is_some(),
                speed: (vel[0] * tangent[0] + vel[2] * tangent[1]).max(0.),
                width: v.param(0x10) + width + 0.15,
                length: v.param(0x18) + length + 0.6,
                departing: departing(world, other),
                claims_inside: false,
            });
        }
        Self {
            start,
            length: route.length,
            braking: route.limits[2] * 0.65,
            cars,
        }
    }
    #[cfg(test)]
    pub fn overlap(&self, d: &super::Driver) -> f32 {
        let travelled =
            super::wrap_route_delta(d.progress - self.start + self.length * 0.5, self.length)
                - self.length * 0.5;
        let mut overlap = 0.;
        for n in &self.cars {
            let along = n.along - travelled;
            let separation = (d.lateral_error - n.lateral).abs();
            if separation < n.width - 0.2 && along.abs() < n.length {
                // A light rub costs little; deep body overlap discourages
                // gaining a place by driving through the opponent.
                overlap += (0.85 - separation / n.width).max(0.);
            }
        }
        overlap
    }

    pub fn opponents(&self) -> Vec<usize> {
        let mut nearest: Vec<_> = self.cars.iter().collect();
        nearest.sort_by(|a, b| a.along.abs().total_cmp(&b.along.abs()));
        nearest.into_iter().take(2).map(|n| n.slot).collect()
    }

    fn relative(&self, n: &Neighbor, d: &super::Driver, seconds: f32) -> (f32, f32) {
        let travelled =
            super::wrap_route_delta(d.progress - self.start + self.length * 0.5, self.length)
                - self.length * 0.5;
        (
            n.along + n.speed * seconds - travelled,
            n.lateral + (n.reservation - n.lateral).clamp(-3. * seconds, 3. * seconds),
        )
    }

    pub fn alongside(&self, d: &super::Driver, seconds: f32) -> bool {
        self.cars.iter().any(|n| {
            let (along, lateral) = self.relative(n, d, seconds);
            along.abs() < n.length - 0.1 && (d.lateral_error - lateral).abs() > n.width * 0.3
        })
    }

    pub fn completed(&self, d: &super::Driver, seconds: f32) -> bool {
        d.traffic_target
            .and_then(|slot| self.cars.iter().find(|n| n.slot == slot))
            .is_some_and(|n| self.relative(n, d, seconds).0 < -n.length - 2.)
    }

    pub fn cap(&self, d: &super::Driver, speed: f32, seconds: f32) -> f32 {
        let mut cap = f32::INFINITY;
        for n in &self.cars {
            let (along, lateral) = self.relative(n, d, seconds);
            let separation = (d.lateral_error - lateral).abs();
            if along <= 0.
                || separation >= n.width - 0.2
                || (along < n.length * 0.8 && separation > n.width * 0.5)
            {
                continue;
            }
            let gap = (along - n.length).max(0.);
            let passing = (d.traffic_lane - lateral).abs() >= n.width;
            let clear_time = ((n.width - separation).max(0.) / 3.).max(0.15);
            if !passing || gap / (speed - n.speed).max(0.5) < clear_time + 0.3 {
                let closing = (2. * self.braking * gap)
                    .sqrt()
                    .min((gap - d.aggression.standoff()).max(0.) / 0.5);
                cap = cap.min((n.speed + closing).max(if passing { 3. } else { 0. }));
            }
        }
        cap
    }

    pub fn blocked(&self, d: &super::Driver, seconds: f32) -> bool {
        self.cars.iter().any(|n| {
            let (along, lateral) = self.relative(n, d, seconds);
            !n.departing
                && n.speed < 3.
                && along > -n.length * 0.5
                && along < n.length + 12.
                && (d.lateral_error - lateral).abs() < n.width + 1.
        })
    }

    pub fn opportunity(&self, d: &super::Driver, target: Option<usize>, seconds: f32) -> f32 {
        let Some(n) = target.and_then(|slot| self.cars.iter().find(|n| n.slot == slot)) else {
            return 0.;
        };
        let (along, lateral) = self.relative(n, d, seconds);
        passing_reward(along, (d.lateral_error - lateral).abs(), n.width, n.length)
    }
}

fn passing_reward(along: f32, separation: f32, width: f32, length: f32) -> f32 {
    if along < -length - 2. {
        return 6.;
    }
    if along > length + 20. {
        return 0.;
    }
    // Keep the positional gain after clearing the car. Removing the lane
    // reward at completion would prefer hovering alongside to finishing.
    let progress = ((length + 6. - along) / (2. * length + 8.)).clamp(0., 1.);
    // A passing lane is worth something only once overlap is within reach.
    // Sitting offset several lengths behind gains no position and leaves the
    // car off the line when the leader exits the corner.
    let reach = ((length + 3. - along) / 3.).clamp(0., 1.);
    4. * progress + 1.5 * (separation / width).clamp(0., 1.) * reach
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn traffic_allows_only_a_slight_lift_and_preserves_corner_speed_limits() {
        for road in [4., 10., 25., 50.] {
            for cap in [0., 3., 12., 40., f32::INFINITY] {
                for rating in 1..=10 {
                    let lift = super::super::aggression::Rating::new(rating)
                        .unwrap()
                        .lift();
                    let target = racing_speed(road, cap, lift);
                    assert!(target >= road * lift && target <= road);
                    assert!((0.849..=0.971).contains(&lift));
                }
            }
            assert_eq!(racing_speed(road, f32::INFINITY, 0.92), road);
        }
    }

    #[test]
    fn crest_setup_is_local_and_flat_roads_keep_passing() {
        let mut route = Route::new(
            &[[0., 0.], [100., 0.], [100., 100.], [0., 100.]],
            &[
                [135., -4., 4.],
                [45., -4., 4.],
                [315., -4., 4.],
                [225., -4., 4.],
            ],
        )
        .unwrap();
        route.limits[0] = 20.;
        assert!(!near_crest(&route, 0.));
        route.samples[0].crest = 0.3;
        assert!(
            near_crest(&route, route.length - 20.),
            "Prepare before launch across the route seam"
        );
        assert!(near_crest(&route, 20.), "Retain the landing approach");
        assert!(
            !near_crest(&route, 60.),
            "Racing resumes away from the landing"
        );
    }

    #[test]
    fn passing_commitment_follows_the_selected_lane_relative_to_the_opponent() {
        assert_eq!(passing_side(0., Some(3.), 1.), -1.);
        assert_eq!(passing_side(2., Some(-1.), -1.), 1.);
        assert_eq!(passing_side(0.2, Some(0.), -1.), -1.);
        assert_eq!(passing_side(2., None, -1.), 0.);
    }

    #[test]
    fn sorted_projection_preserves_full_scan_bits_and_ties() {
        let route: Shared<Route> = Route::new(
            &[[0., 0.], [20., 20.], [0., 20.], [20., 0.]],
            &[
                [45., -3., 3.],
                [225., -3., 3.],
                [135., -3., 3.],
                [315., -3., 3.],
            ],
        )
        .unwrap()
        .into();
        let cache = CachedRoute::new(&route);
        for x in -20..=40 {
            for z in -20..=40 {
                let p = [x as f32 * 0.71, 0., z as f32 * 0.63];
                let a = cache.project(p, None);
                let b = project(&route, p, None);
                assert_eq!(
                    (a.0.to_bits(), a.1.to_bits(), a.2),
                    (b.0.to_bits(), b.1.to_bits(), b.2)
                );
            }
        }
        for p in [[0.; 3], [-0., 0., -0.], [10., 0., 10.], [20., 0., 20.]] {
            assert_eq!(cache.project(p, None), project(&route, p, None));
        }
        // Many equidistant samples on a long circuit, including far points.
        let circle: Vec<_> = (0..64)
            .map(|i| {
                let angle = i as f32 * std::f32::consts::TAU / 64.;
                [100. * angle.cos(), 100. * angle.sin()]
            })
            .collect();
        let widths: Vec<_> = circle
            .iter()
            .enumerate()
            .map(|(i, _)| [i as f32 * 360. / 64. + 90., -3., 3.])
            .collect();
        let route: Shared<Route> = Route::new(&circle, &widths).unwrap().into();
        let cache = CachedRoute::new(&route);
        for x in -30..=30 {
            for z in -30..=30 {
                let p = [x as f32 * 7.3, 0., z as f32 * 6.1];
                let a = cache.project(p, None);
                let b = project(&route, p, None);
                assert_eq!(
                    (a.0.to_bits(), a.1.to_bits(), a.2),
                    (b.0.to_bits(), b.1.to_bits(), b.2),
                    "{p:?}"
                );
            }
        }
    }

    #[test]
    fn local_projection_preserves_full_scan_bits_at_crossings() {
        let route = Route::new(
            &[[0., 0.], [20., 20.], [0., 20.], [20., 0.]],
            &[
                [45., -3., 3.],
                [225., -3., 3.],
                [135., -3., 3.],
                [315., -3., 3.],
            ],
        )
        .unwrap();
        for x in -20..40 {
            for z in -20..40 {
                let p = [x as f32 * 0.71, 0., z as f32 * 0.63];
                for progress in [
                    None,
                    Some(0.),
                    Some(route.length * 0.5),
                    Some(route.length.next_down()),
                ] {
                    let a = project(&route, p, progress);
                    let b = original_project(&route, p, progress);
                    assert_eq!(
                        (a.0.to_bits(), a.1.to_bits(), a.2),
                        (b.0.to_bits(), b.1.to_bits(), b.2)
                    );
                }
            }
        }
    }

    fn original_project(
        route: &Route,
        position: [f32; 3],
        progress: Option<f32>,
    ) -> (f32, f32, usize) {
        let (index, _) = route
            .samples
            .iter()
            .enumerate()
            .filter(|(_, s)| near_progress(route, s.distance, progress))
            .min_by(|(_, a), (_, b)| {
                let distance = |s: &super::super::Sample| {
                    (s.position[0] - position[0]).powi(2) + (s.position[1] - position[2]).powi(2)
                };
                distance(a).total_cmp(&distance(b))
            })
            .expect("nonempty route");
        project_sample(route, position, index)
    }

    #[test]
    fn projection_cache_invalidates_positions_and_copy_on_write_routes() {
        let mut route: Shared<Route> = Route::new(
            &[[0., 0.], [20., 0.], [20., 20.], [0., 20.]],
            &[
                [135., -3., 3.],
                [45., -3., 3.],
                [315., -3., 3.],
                [225., -3., 3.],
            ],
        )
        .unwrap()
        .into();
        for position in [[0., 0., 0.], [15., 0., 17.], [-0., 0., 0.], [20., 1., 20.]] {
            let expected = project(&route, position, None);
            assert_eq!(cached_project(&route, 2, position, None), expected);
            assert_eq!(cached_project(&route, 2, position, None), expected);
        }
        let previous = route.clone();
        route.samples[0].position = [100., 100.];
        assert!(!route.ptr_eq(&previous));
        for r in [&route, &previous] {
            assert_eq!(
                cached_project(r, 2, [0.; 3], None),
                project(r, [0.; 3], None)
            );
        }
        // Fresh/restored and mixed-car routes never reuse another route's answer.
        let other: Shared<Route> = (*previous).clone().into();
        assert_eq!(
            cached_project(&other, 2, [0.; 3], None),
            project(&other, [0.; 3], None)
        );
    }

    #[test]
    fn crossover_projection_keeps_each_branch_and_invalidates_cached_hints() {
        let mut route = Route::new(
            &[[0., 0.], [100., 0.], [100., 100.], [0., 100.]],
            &[
                [135., -4., 4.],
                [45., -4., 4.],
                [315., -4., 4.],
                [225., -4., 4.],
            ],
        )
        .unwrap();
        // Two perpendicular arms occupy the same 2D position, half a lap apart.
        route.samples.truncate(202);
        for (i, s) in route.samples.iter_mut().enumerate() {
            s.distance = if i <= 100 {
                i as f32
            } else {
                150. + (i - 101) as f32
            };
            s.position = if i <= 100 {
                [0., i as f32 - 50.]
            } else {
                [(i - 101) as f32 - 50., 0.]
            };
            s.tangent = if i <= 100 { [0., 1.] } else { [1., 0.] };
        }
        route.length = 300.;
        route.corridor = super::super::corridor::Corridor::new(&route.samples, route.length);
        let route: Shared<Route> = route.into();
        let p = [1., 0., 0.];
        assert_eq!(cached_project(&route, 2, p, None).2, 152);
        assert_eq!(cached_project(&route, 2, p, Some(50.)).2, 50);
        assert_eq!(cached_project(&route, 2, p, Some(200.)).2, 152);
        assert_eq!(cached_project(&route, 2, p, Some(50.)).2, 50);
        for hint in [50., 200.] {
            for x in -3..=3 {
                let p = [x as f32, 0., 2.];
                assert_eq!(
                    cached_project(&route, 2, p, Some(hint)),
                    project(&route, p, Some(hint))
                );
            }
        }
        let off_road = [13., 0., 12.];
        assert_eq!(
            cached_project(&route, 2, off_road, Some(50.)),
            project(&route, off_road, None),
            "Off-road forecasts must not be snapped onto a different road by stale branch identity"
        );
        let driver = super::super::Driver {
            initialized: true,
            segment: 151,
            progress: 170.,
            ..Default::default()
        };
        assert_eq!(
            opponent_progress(&driver, &route),
            Some(200.),
            "Mixed-car arc lengths must map through the authored sample index"
        );
        assert_eq!(
            opponent_progress(&super::super::Driver::default(), &route),
            None
        );

        let mut human = Vehicle {
            state: Default::default(),
            definition: Default::default(),
        };
        human.state.set_vec(0x58, [-3., 0., 0.]);
        human.state.set_vec(0x94, [1., 0., 0.]);
        let mut cursor = super::super::Driver::default();
        super::super::track_position(&human, &route, &mut cursor);
        assert!((cursor.progress - 197.).abs() < 0.01);
        // Even a sideways slide at the crossing retains the established arm.
        human.state.set_vec(0x58, [0., 0., 1.]);
        human.state.set_vec(0x94, [0., 0., 1.]);
        super::super::track_position(&human, &route, &mut cursor);
        assert_eq!(cursor.progress, 200.);
        assert_eq!(
            cached_project(
                &route,
                2,
                human.state.vec(0x58),
                opponent_progress(&cursor, &route)
            )
            .2,
            151
        );
        let mut predicted = super::super::Driver {
            initialized: true,
            segment: 10,
            progress: 10.,
            ..Default::default()
        };
        for z in -40..=40 {
            track_predicted_position(&route, 3, [0., 0., z as f32], &mut predicted);
        }
        assert_eq!(
            predicted.progress, 90.,
            "Extrapolated traffic must advance its hint beyond the original search window"
        );
        assert_eq!(predicted.segment, 90);
        assert_eq!(
            cached_project(&route, 2, [0., 0., -15.], Some(10.)).2,
            35,
            "A nearby projection beyond the steering window is still the same road"
        );
    }

    fn parked(lateral: f32) -> Neighbor {
        Neighbor {
            slot: 0,
            along: 12.,
            lateral,
            reservation: lateral,
            yields: false,
            speed: 0.,
            width: 3.,
            length: 5.,
            departing: false,
            claims_inside: false,
        }
    }

    #[test]
    fn stopped_neighbors_choose_their_own_outside_gap_instead_of_waiting() {
        for side in [-1., 1.] {
            let alongside = Neighbor {
                slot: 1,
                along: 0.,
                ..parked(-side * 1.5)
            };
            let lane = escape_lane(&[parked(0.), alongside], [-5., 5.], side * 1.5, 0., -side);
            assert!(
                lane * side >= 3.,
                "Do not cross the car alongside to escape"
            );
        }
        let lane = escape_lane(&[parked(0.)], [-1., 1.], 0., 0., 1.);
        assert!(
            lane.abs() > 0.5,
            "Still attempt a pass when no clean gap fits"
        );
        let lane = escape_lane(&[parked(0.)], [-5., 5.], 0., 0., -1.);
        assert!(
            (lane.abs() - 3.25).abs() < 0.01,
            "Use the nearest clean gap before a wide excursion"
        );
    }

    #[test]
    fn completed_pass_keeps_its_reward_after_rejoining() {
        let completed = passing_reward(-8., 0., 3., 5.);
        for along in [-7., -5., 0., 5., 10.] {
            assert!(
                completed >= passing_reward(along, 3., 3., 5.),
                "Do not prefer remaining alongside to completing a pass"
            );
        }
        assert!(passing_reward(-5., 3., 3., 5.) > passing_reward(5., 3., 3., 5.));
    }

    #[test]
    fn passing_lane_reward_waits_until_overlap_is_within_reach() {
        // Offset lanes several metres behind gain no position; alongside and
        // just behind the car, the separated lane keeps its reward.
        for along in [8., 12., 20.] {
            assert_eq!(
                passing_reward(along, 3., 3., 5.),
                passing_reward(along, 0., 3., 5.)
            );
        }
        for along in [-4., 0., 5.] {
            assert!(passing_reward(along, 3., 3., 5.) >= passing_reward(along, 0., 3., 5.) + 1.5);
        }
        assert!(passing_reward(6.5, 3., 3., 5.) > passing_reward(6.5, 0., 3., 5.));
    }

    #[test]
    fn passing_uses_partial_space_instead_of_waiting_for_a_perfect_gap() {
        let mut car = Neighbor {
            yields: true,
            ..parked(0.)
        };
        let lane = choose_lane(
            &[car],
            LaneRequest {
                target: Some(0),
                bounds: [-2.3, 0.5],
                inside: -1.,
                committed: true,
                ..Default::default()
            },
        );
        assert!((-2.3..-1.).contains(&lane), "Prepare while still behind");
        car = Neighbor {
            yields: true,
            along: 4.,
            ..parked(0.)
        };
        assert!(
            choose_lane(
                &[car],
                LaneRequest {
                    target: Some(0),
                    bounds: [-2.3, 0.5],
                    inside: -1.,
                    committed: true,
                    ..Default::default()
                }
            ) < -1.,
            "Attempt the wider side even when a rub is possible"
        );
    }

    #[test]
    fn passing_uses_clear_side_and_keeps_it_until_obstruction_clears() {
        let cars = [parked(0.)];
        let lane = choose_lane(
            &cars,
            LaneRequest {
                target: Some(0),
                bounds: [-3.75, 3.75],
                inside: -1.,
                ..Default::default()
            },
        );
        assert!(lane.abs() >= cars[0].width);
        assert_eq!(
            choose_lane(
                &cars,
                LaneRequest {
                    target: Some(0),
                    bounds: [-3.75, 3.75],
                    previous: lane,
                    lateral: lane,
                    inside: -1.,
                    ..Default::default()
                }
            ),
            lane
        );
        assert_eq!(
            choose_lane(
                &[],
                LaneRequest {
                    bounds: [-3.75, 3.75],
                    previous: lane,
                    lateral: lane,
                    ..Default::default()
                }
            ),
            0.
        );
        let other = || Neighbor {
            slot: 1,
            ..parked(-3.)
        };
        let lane = choose_lane(
            &[parked(0.), other()],
            LaneRequest {
                target: Some(0),
                bounds: [-3.75, 3.75],
                previous: -3.25,
                ..Default::default()
            },
        );
        assert!(
            lane > 3.,
            "A blocked inside attempt may cross over while still behind"
        );
        assert!(
            choose_lane(
                &[parked(0.), other()],
                LaneRequest {
                    target: Some(0),
                    bounds: [-3.75, 3.75],
                    inside: -1.,
                    ..Default::default()
                }
            ) >= 3.
        );
    }

    #[test]
    fn passing_never_exceeds_available_body_clearance() {
        for previous in [-3.75, 0., 3.75] {
            assert_eq!(
                choose_lane(
                    &[parked(0.)],
                    LaneRequest {
                        target: Some(0),
                        bounds: [0., 0.],
                        previous,
                        ..Default::default()
                    }
                ),
                0.
            );
            let lane = choose_lane(
                &[parked(-1.)],
                LaneRequest {
                    target: Some(0),
                    bounds: [-0.5, 1.],
                    previous,
                    ..Default::default()
                },
            );
            assert!((-0.5..=1.).contains(&lane));
        }
    }

    #[test]
    fn passing_prefers_inside_and_does_not_merge_through_an_overlap() {
        for inside in [-1., 1.] {
            let lane = choose_lane(
                &[parked(0.)],
                LaneRequest {
                    target: Some(0),
                    bounds: [-3.75, 3.75],
                    inside,
                    ..Default::default()
                },
            );
            assert!(lane * inside >= 3.);
            let alongside = Neighbor {
                along: -1.,
                ..parked(0.)
            };
            let merge = choose_lane(
                &[alongside],
                LaneRequest {
                    bounds: [-3.75, 3.75],
                    previous: lane,
                    lateral: lane,
                    ..Default::default()
                },
            );
            assert!(merge * inside >= 3., "Leave racing room until fully ahead");
        }
    }

    #[test]
    fn a_close_follower_is_not_an_inside_overlap() {
        let follower = Neighbor {
            along: -4.,
            ..parked(0.)
        };
        assert!(!follower.approaching(30.));
        assert!(!follower.needs_attention(30., 0.));
        assert_eq!(
            choose_lane(
                &[follower],
                LaneRequest {
                    bounds: [-3.5, 3.5],
                    inside: 1.,
                    ..Default::default()
                }
            ),
            0.
        );
        let inside = Neighbor {
            along: -1.,
            reservation: 0.75,
            ..parked(2.5)
        };
        assert!(inside.needs_attention(30., 0.));
        let outside = choose_lane(
            &[inside],
            LaneRequest {
                bounds: [-3.5, 3.5],
                inside: 1.,
                ..Default::default()
            },
        );
        assert!(outside < -2., "An established inside car gets apex room");
    }

    #[test]
    fn a_closing_nose_claims_the_inside_before_overlap() {
        let claimant = |along, claims_inside| Neighbor {
            along,
            speed: 31.,
            reservation: 0.75,
            claims_inside,
            ..parked(2.)
        };
        assert!(claimant(-5.5, false).claims(0., 1., 30., false, 1.5));
        let opposite = claimant(-5.5, false).claims(0., -1., 30., false, 1.5);
        assert!(!opposite, "Only toward its side");
        let dropping = claimant(-5.5, false).claims(0., 1., 32., false, 1.5);
        assert!(!dropping, "Not while dropping back");
        let targeting = claimant(-5.5, false).claims(0., 1., 32., true, 1.5);
        assert!(targeting, "A targeting car still claims");
        let behind = claimant(-7., false).claims(0., 1., 30., false, 1.5);
        assert!(!behind, "Its nose must reach our tail");
        assert_eq!(
            choose_lane(
                &[claimant(-5.5, false)],
                LaneRequest {
                    bounds: [-3.5, 3.5],
                    inside: 1.,
                    turn: 1.,
                    ..Default::default()
                }
            ),
            0.,
            "No room is reserved before the claim is recognised"
        );
        let lane = choose_lane(
            &[claimant(-5.5, true)],
            LaneRequest {
                bounds: [-3.5, 3.5],
                inside: 1.,
                turn: 1.,
                ..Default::default()
            },
        );
        assert!(lane < -2., "The leader concedes the claimed inside: {lane}");
    }

    #[test]
    fn a_narrow_inside_is_priced_against_the_conceded_line() {
        // The inside leaves less than a full width beside a leader on its line,
        // but enough once the leader concedes it.
        let leader = |along| Neighbor {
            along,
            speed: 25.,
            ..parked(0.)
        };
        let bounds = [-3.5, 2.];
        let lane = |along, turn| {
            choose_lane(
                &[leader(along)],
                LaneRequest {
                    target: Some(0),
                    bounds,
                    inside: 1.,
                    turn,
                    ..Default::default()
                },
            )
        };
        let (straight, turning) = (lane(7., 0.), lane(7., 1.));
        assert!(turning > 1., "Claim the inside of the next turn: {turning}");
        assert!(straight < turning, "{straight} vs {turning}");
        assert_eq!(
            lane(12., 1.),
            lane(12., 0.),
            "Only a car close enough to claim prices the conceded line"
        );
    }

    #[test]
    fn traffic_attention_requires_overlap_or_an_approaching_body() {
        let mut car = Neighbor {
            along: 25.,
            speed: 30.,
            ..parked(0.)
        };
        assert!(
            !car.approaching(30.),
            "A stable gap does not need traffic mode"
        );
        car.speed = 10.;
        assert!(
            car.approaching(30.),
            "Prepare a pass before catching a slower car"
        );
        car.along = -7.;
        car.lateral = 2.;
        assert!(!car.alongside(0.), "A car behind has no inside overlap yet");
        car.along = -4.;
        assert!(car.alongside(0.), "Actual overlap still gets racing room");
    }
}
