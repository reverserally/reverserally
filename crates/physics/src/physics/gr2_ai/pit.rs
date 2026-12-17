//! Open, authored pit route and deterministic service transitions. Vehicle motion
//! and crew work remain in the ordinary native physics stages.
use super::{Route as DrivingRoute, corridor};
use crate::{
    assets::track::Track,
    physics::{
        pits,
        records::Vehicle,
        state_bytes::{Reader, Writer},
        world::World,
    },
};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Phase {
    #[default]
    Racing,
    Entry,
    Lane,
    Approach,
    Service,
    Exit,
    Rejoin,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct State {
    pub phase: Phase,
    pub segment: usize,
    pub progress: f32,
    pub crew: Option<usize>,
    pub stops: u64,
    pub service_ticks: u64,
    pub queue_ticks: u64,
}
impl State {
    pub(in crate::physics) fn resume_service(&mut self, route: &Route, crew: usize) {
        self.phase = Phase::Service;
        self.crew = Some(crew);
        self.progress = route.crews[crew];
        self.segment = route
            .lane
            .samples
            .partition_point(|s| s.distance <= self.progress)
            .saturating_sub(1)
            .min(route.lane.samples.len() - 2);
    }

    /// A finished human handed to the AI inside the pit lane follows the lane
    /// to its exit, without a crew, instead of steering for the racing line
    /// across the pit wall. `None` when the car is nearer the racing line.
    pub(in crate::physics) fn lane_exit(
        &self,
        route: &Route,
        racing: &DrivingRoute,
        position: [f32; 3],
    ) -> Option<Self> {
        let (lane, segment, progress) = closest_point(&route.lane, position)?;
        let (track, _, _) = closest_point(racing, position)?;
        (lane < track).then(|| Self {
            phase: Phase::Exit,
            segment,
            progress,
            crew: None,
            ..self.clone()
        })
    }

    pub(super) fn write(&self, w: &mut Writer) {
        w.usize(self.phase as usize);
        w.usize(self.segment);
        w.f32(self.progress);
        w.optional_usize(self.crew);
        w.u64(self.stops);
        w.u64(self.service_ticks);
        w.u64(self.queue_ticks);
    }
    pub(super) fn read(r: &mut Reader<'_>) -> Result<Self> {
        let phase = match r.usize()? {
            0 => Phase::Racing,
            1 => Phase::Entry,
            2 => Phase::Lane,
            3 => Phase::Approach,
            4 => Phase::Service,
            5 => Phase::Exit,
            6 => Phase::Rejoin,
            _ => anyhow::bail!("Invalid GR2 pit phase"),
        };
        Ok(Self {
            phase,
            segment: r.usize()?,
            progress: r.f32()?,
            crew: r.optional_usize()?,
            stops: r.u64()?,
            service_ticks: r.u64()?,
            queue_ticks: r.u64()?,
        })
    }
    pub(crate) fn validate(&self, route: Option<&Route>) -> Result<()> {
        ensure!(
            self.progress.is_finite() && self.progress >= 0.,
            "Invalid GR2 pit progress"
        );
        if let Some(r) = route {
            ensure!(
                self.segment < r.lane.samples.len().saturating_sub(1)
                    && self.progress <= r.lane.length
                    && self.crew.is_none_or(|c| c < r.crews.len())
                    && (matches!(self.phase, Phase::Racing | Phase::Exit | Phase::Rejoin)
                        || self.crew.is_some()),
                "Invalid GR2 pit state"
            );
        } else {
            ensure!(
                *self == Self::default(),
                "GR2 pit state without an admitted pit route"
            );
        }
        Ok(())
    }
}

#[derive(Clone, Debug)]
pub struct Route {
    pub lane: DrivingRoute,
    pub entry: f32,
    pub exit: f32,
    pub crews: Vec<f32>,
    limited: Vec<bool>,
    entry_speed: f32,
}
/// The squared plan-view distance from `position` to the route, with the
/// segment and route distance of the nearest point.
fn closest_point(route: &DrivingRoute, position: [f32; 3]) -> Option<(f32, usize, f32)> {
    route
        .samples
        .windows(2)
        .enumerate()
        .map(|(i, pair)| {
            let (a, b) = (&pair[0], &pair[1]);
            let dx = b.position[0] - a.position[0];
            let dz = b.position[1] - a.position[1];
            let t = (((position[0] - a.position[0]) * dx + (position[2] - a.position[1]) * dz)
                / (dx * dx + dz * dz).max(0.0001))
            .clamp(0., 1.);
            let distance = (position[0] - a.position[0] - t * dx).powi(2)
                + (position[2] - a.position[1] - t * dz).powi(2);
            (distance, i, a.distance + t * (b.distance - a.distance))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))
}

fn nearest(route: &DrivingRoute, point: [f32; 2], tangent: [f32; 2]) -> usize {
    route
        .samples
        .iter()
        .enumerate()
        .min_by(|(_, a), (_, b)| {
            let score = |s: &super::Sample| {
                (s.position[0] - point[0]).powi(2)
                    + (s.position[1] - point[1]).powi(2)
                    + 12. * (1. - s.tangent[0] * tangent[0] - s.tangent[1] * tangent[1])
            };
            score(a).total_cmp(&score(b))
        })
        .unwrap()
        .0
}
impl Route {
    // Endpoint crews can be beyond the open line. Continue its endpoint headings
    // for parking and departure, retaining the authored lateral boundaries.
    // The ordinary car/scenery admission below checks the resulting runtime line.
    fn lane(track: &Track, world: &World) -> Result<DrivingRoute> {
        let g = track
            .gr2
            .as_ref()
            .context("GR2 pit driving requires authored guidance")?;
        let lane = DrivingRoute::open(&g.pit_line, &g.pit_guidance)
            .context("Unusable GR2 pit route: provide at least two distinct points, headings and left/right boundaries")?;
        let mut before = 0f32;
        let mut after = 0f32;
        for (i, p) in world.pits.iter().enumerate() {
            let pos = p.vec(0x16c);
            let axis = p.vec(0x178);
            let at = nearest(&lane, [pos[0], pos[2]], [axis[0], axis[2]]);
            let s = &lane.samples[at];
            ensure!(
                (pos[0] - s.position[0]).hypot(pos[2] - s.position[1]) < 12.,
                "GR2 pit crew {i} is too far from the authored pit route"
            );
            let along =
                (pos[0] - s.position[0]) * s.tangent[0] + (pos[2] - s.position[1]) * s.tangent[1];
            if s.distance <= 2. {
                before = before.max(12. - s.distance - along);
            }
            if s.distance >= lane.length - 2. {
                after = after.max(8. - (lane.length - s.distance) + along);
            }
        }
        if before == 0. && after == 0. {
            return Ok(lane);
        }
        let mut points = g.pit_line.clone();
        let mut guidance = g.pit_guidance.clone();
        if before > 0. {
            let s = &lane.samples[0];
            points.insert(
                0,
                [
                    s.position[0] - before * s.tangent[0],
                    s.position[1] - before * s.tangent[1],
                ],
            );
            guidance.insert(0, guidance[0]);
        }
        if after > 0. {
            let s = lane.samples.last().unwrap();
            points.push([
                s.position[0] + after * s.tangent[0],
                s.position[1] + after * s.tangent[1],
            ]);
            guidance.push(*guidance.last().unwrap());
        }
        DrivingRoute::open(&points, &guidance)
    }

    pub(super) fn new(
        track: &Track,
        world: &World,
        slot: usize,
        racing: &DrivingRoute,
    ) -> Result<Self> {
        ensure!(
            !world.pits.is_empty(),
            "GR2 consumables require at least one pit crew"
        );
        let mut lane = Self::lane(track, world)?;
        let car = &world.cars[slot];
        let mut geometry = world.clone();
        geometry.cars.swap(0, slot);
        lane.limits = racing.limits;
        lane.clear_scenery(&geometry);
        // The reference line may touch a narrow side at a junction. Fit the
        // endpoint inside its existing corridor before measuring the final turn.
        for i in [0, lane.samples.len() - 1] {
            let s = &lane.samples[i];
            let clear = |p| {
                lane.corridor.clearance(
                    &corridor::rectangle(p, s.tangent, car.param(0x10), car.param(0x18)),
                    i.min(lane.corridor.sections.len() - 2),
                ) >= 0.4
                    && DrivingRoute::scenery_clear(&geometry, p, s.tangent)
            };
            if clear(s.position) {
                continue;
            }
            if let Some(p) = (1..=100).find_map(|k| {
                [-1., 1.].into_iter().find_map(|sign| {
                    let offset = sign * k as f32 * 0.1;
                    let p = [
                        s.position[0] + offset * s.tangent[1],
                        s.position[1] - offset * s.tangent[0],
                    ];
                    clear(p).then_some(p)
                })
            }) {
                lane.samples[i].position = p;
            }
        }
        lane.remeasure();
        lane.constrain_corridor(&geometry)
            .context("Unusable GR2 pit corridor")?;
        let lane_count = lane.samples.len();
        for (i, s) in lane.samples.iter_mut().enumerate() {
            s.clearance = lane.corridor.clearance(
                &corridor::rectangle(s.position, s.tangent, car.param(0x10), car.param(0x18)),
                i.min(lane.corridor.sections.len() - 2),
            );
            ensure!(
                s.right - s.left >= 2. * car.param(0x10) + 0.7,
                "GR2 pit corridor at sample {i} is too narrow for driver {slot}'s car"
            );
            let admitted_clearance = if i == 0 || i + 1 == lane_count {
                s.clearance.max(racing.corridor.clearance(
                    &corridor::rectangle(s.position, s.tangent, car.param(0x10), car.param(0x18)),
                    nearest(racing, s.position, s.tangent),
                ))
            } else {
                s.clearance
            };
            ensure!(
                admitted_clearance >= 0.3,
                "GR2 pit corridor at X {:.2}, Z {:.2} (sample {i}) leaves driver {slot}'s whole car {admitted_clearance:.2} m clearance; widen its authored boundaries to leave at least 0.30 m",
                s.position[0],
                s.position[1]
            );
            ensure!(
                DrivingRoute::scenery_clear(&geometry, s.position, s.tangent),
                "GR2 pit line at X {:.2}, Z {:.2} (sample {i}) puts driver {slot}'s whole car too close to scenery; move the line or scenery in the editor",
                s.position[0],
                s.position[1]
            );
        }
        let first = &lane.samples[0];
        let last = lane.samples.last().unwrap();
        let entry = racing.samples[nearest(racing, first.position, first.tangent)].distance;
        let incoming = racing.sample(entry).tangent;
        let angle = (incoming[0] * first.tangent[0] + incoming[1] * first.tangent[1])
            .clamp(-1., 1.)
            .acos();
        // The open route has no curvature sample for the turn off the racing
        // line. Budget that junction explicitly, using its actual width.
        let entry_speed = (lane.limits[1] * (2. * first.clearance + 2. * car.param(0x18))
            / angle.max(0.05))
        .sqrt()
        .min(lane.limits[0]);
        let exit = racing.samples[nearest(racing, last.position, last.tangent)].distance;
        let crews = world
            .pits
            .iter()
            .enumerate()
            .map(|(i, p)| {
                let pos = p.vec(0x16c);
                let axis = p.vec(0x178);
                let at = nearest(&lane, [pos[0], pos[2]], [axis[0], axis[2]]);
                let s = &lane.samples[at];
                ensure!(
                    (pos[0] - s.position[0]).hypot(pos[2] - s.position[1]) < 12.,
                    "GR2 pit crew {i} is too far from the authored pit route"
                );
                Ok(s.distance)
            })
            .collect::<Result<_>>()?;
        let limited = lane
            .samples
            .iter()
            .map(|s| {
                world
                    .limiter_polygons
                    .iter()
                    .any(|p| p.contains(s.position))
            })
            .collect();
        Ok(Self {
            lane,
            entry,
            exit,
            crews,
            limited,
            entry_speed,
        })
    }
    pub(super) fn bytes(&self, w: &mut Writer) {
        let b = self.lane.bytes();
        w.usize(b.len());
        w.0.extend(b);
        w.f32(self.entry);
        w.f32(self.exit);
        w.usize(self.crews.len());
        for &c in &self.crews {
            w.f32(c);
        }
        w.usize(self.limited.len());
        for &limited in &self.limited {
            w.bool(limited);
        }
        w.f32(self.entry_speed);
    }
}

// Count each driver once, whether approaching or already being serviced.
// A departing car releases its reservation; physical ownership still counts
// until it clears the crew. This also sees human-owned crews.
fn blocks_crew(w: &World, other: usize, crew: usize) -> bool {
    if pits::owner(&w.pits[crew]) == Some(other) {
        return true;
    }
    let car = &w.cars[other];
    let p = car.state.vec(0x58);
    let c = w.pits[crew].vec(0x16c);
    let velocity = car.state.vec(0x64);
    // The native service owner can be released before the car leaves its box.
    // Do not mistake that transient release (or a parked human) for a free crew.
    !w.ghost(other)
        && (p[0] - c[0]).hypot(p[2] - c[2]) < 5.
        && (p[1] - c[1]).abs() < 3.
        && velocity[0].hypot(velocity[2]) < 8.
}

fn crew_load(w: &World, slot: usize, crew: usize) -> usize {
    let ai = w.gr2_ai.as_ref().unwrap();
    (0..w.cars.len())
        .filter(|&other| {
            other != slot
                && (blocks_crew(w, other, crew)
                    || (ai.drivers[other].pit.crew == Some(crew)
                        && matches!(
                            ai.drivers[other].pit.phase,
                            Phase::Entry | Phase::Lane | Phase::Approach | Phase::Service
                        )))
        })
        .count()
}

fn select_crew(w: &World, slot: usize, route: &Route, progress: f32) -> Option<usize> {
    (0..w.pits.len())
        .filter(|&c| route.crews[c] >= progress - 1.)
        .min_by_key(|&c| {
            (
                (0..w.cars.len()).any(|other| {
                    other != slot && w.skills[other].is_none() && blocks_crew(w, other, c)
                }),
                crew_load(w, slot, c),
                (0..w.cars.len()).any(|other| other != slot && blocks_crew(w, other, c)),
                std::cmp::Reverse((route.crews[c] * 100.) as u32),
                c,
            )
        })
}

fn service_path(
    route: &Route,
    phase: Phase,
    crew: Option<usize>,
    center: [f32; 3],
    distance: f32,
) -> [f32; 2] {
    let mut point = route.lane.position(distance);
    let Some(crew) = crew else {
        return point;
    };
    let at = route.crews[crew];
    let amount = match phase {
        Phase::Approach => ((distance - at + 24.) / 24.).clamp(0., 1.),
        Phase::Exit => {
            (1. - (distance - at) / (route.lane.length - at).clamp(1., 20.)).clamp(0., 1.)
        }
        _ => 0.,
    };
    // Zero slope at both ends lines the car up with the crew and merges it
    // back into the lane instead of accelerating sideways across traffic.
    let blend = amount * amount * (3. - 2. * amount);
    let anchor = route.lane.position(at);
    point[0] += (center[0] - anchor[0]) * blend;
    point[1] += (center[2] - anchor[1]) * blend;
    point
}

pub(super) fn decide(v: &mut Vehicle, slot: usize, w: &mut World) -> Result<Option<(i32, f32)>> {
    let ai = w.gr2_ai.as_ref().unwrap();
    let Some(route) = ai.pits.get(slot).cloned() else {
        return Ok(None);
    };
    let mut state = ai.drivers[slot].pit.clone();
    let racing = if slot == 0 {
        ai.route.clone()
    } else {
        ai.other_routes[slot - 1].clone()
    };
    let p = v.state.vec(0x58);
    let velocity = v.state.vec(0x64);
    let speed = velocity[0].hypot(velocity[2]);
    if state.phase == Phase::Racing {
        if !ai.drivers[slot].initialized || v.state.raw[2] == 2 {
            return Ok(None);
        }
        let ahead = (route.entry - ai.drivers[slot].progress).rem_euclid(racing.length);
        if ahead > 18. {
            return Ok(None);
        }
        let remaining = w.laps.saturating_sub(v.state.u16(0xd4)).saturating_sub(1);
        let free = w.pit_traffic.as_ref().map_or_else(
            || select_crew(w, slot, &route, 0.).is_some_and(|c| crew_load(w, slot, c) == 0),
            |t| t.has_free_crew(),
        );
        let fuel = super::super::ai::fuel_stop(
            v.state.u16(0xe0),
            u32::from(w.settings.fuel_use) * w.track_length,
            remaining,
            super::super::ai::fuel_to_stay_out(w, v.state.u16(0xd4), p),
            free,
        );
        let repair = w.settings.damage_enabled()
            && f32::from(v.state.u16(0xe2)) * f32::from(remaining) * w.track_length as f32
                > 20_000_000.;
        let tyres = w.settings.tyre_wear > 0
            && v.state.u16(0xde) < super::super::tyres::AI_TYRE_STOP
            && remaining > 0;
        if !fuel && !repair && !tyres && !super::super::tyres::weather_check(v, slot, w) {
            return Ok(None);
        }
        state.phase = Phase::Entry;
        state.progress = 0.;
        state.segment = 0;
        state.crew = Some(
            w.pit_traffic
                .as_ref()
                .and_then(|t| t.select())
                .unwrap_or_else(|| select_crew(w, slot, &route, 0.).unwrap()),
        );
        v.state.raw[1] = 1;
    }
    if state.phase == Phase::Entry {
        let progress = w.gr2_ai.as_ref().unwrap().drivers[slot].progress;
        let ahead = (route.entry - progress).rem_euclid(racing.length);
        if ahead > 6. && ahead < racing.length * 0.5 {
            w.gr2_ai.as_mut().unwrap().drivers[slot].pit = state;
            let mut controls = super::decide_racing(v, slot, w, 1., true)?;
            let approach = (route.entry_speed.powi(2) * super::cornering_skill(v.state.u32(0x4c))
                + 2. * route.lane.limits[2] * ahead)
                .sqrt();
            let d = &mut w.gr2_ai.as_mut().unwrap().drivers[slot];
            d.target_speed = d.target_speed.min(approach);
            if speed > d.target_speed + 0.25 {
                controls.0 = 0;
            }
            return Ok(Some(controls));
        }
    }
    if w.pit_traffic.is_none()
        && matches!(state.phase, Phase::Entry | Phase::Lane | Phase::Approach)
    {
        let current = state.crew.unwrap();
        if pits::owner(&w.pits[current]) != Some(slot)
            && crew_load(w, slot, current) > 0
            && let Some(free) =
                select_crew(w, slot, &route, state.progress).filter(|&c| crew_load(w, slot, c) == 0)
        {
            state.crew = Some(free);
            if state.phase == Phase::Approach {
                state.phase = Phase::Lane;
                v.state.raw[1] = 1;
            }
        }
    }
    // Only a lane exit begun after the finish (`State::lane_exit`) has no crew.
    let crew = match state.crew {
        Some(crew) => Some(crew),
        None if matches!(state.phase, Phase::Exit | Phase::Rejoin) => None,
        None => anyhow::bail!("GR2 pit phase has no crew"),
    };
    let center = crew.map_or([0.; 3], |crew| w.pits[crew].vec(0x16c));
    let crew_distance = crew.map_or(f32::INFINITY, |_| {
        (center[0] - p[0]).hypot(center[2] - p[2])
    });
    let record = crew.map(|crew| {
        w.pit_traffic
            .as_ref()
            .and_then(|t| t.service(slot))
            .map_or(&w.pits[crew], |s| &s.record)
    });
    let owner = record.and_then(pits::owner);
    // Contact can move a servicing car outside the crew's capture radius.
    // Reacquire the same reserved crew instead of staying in an orphaned
    // service phase forever or counting an interrupted stop as completed.
    if state.phase == Phase::Service && owner != Some(slot) {
        state.phase = Phase::Approach;
    }
    if matches!(state.phase, Phase::Lane | Phase::Approach | Phase::Service)
        && owner == Some(slot)
        && let (Some(record), Some(crew)) = (record, crew)
    {
        state.phase = Phase::Service;
        state.service_ticks += 1;
        // Fill to the finish, reserve included, or a full tank.
        let need = super::super::ai::fuel_to_fill(w, v.state.u16(0xd4), p);
        if [1, 2, 8].iter().all(|&i| record.raw[i] == 255)
            && (f64::from(v.state.u16(0xe0)) > need || record.raw[7] == 255)
        {
            state.phase = Phase::Exit;
            state.stops += 1;
            v.state.raw[1] = 2;
            let d = &mut w.gr2_ai.as_mut().unwrap().drivers[slot];
            d.traffic_offset = 0.;
            d.traffic_lane = 0.;
        } else {
            v.state.raw[1] = (crew + 3) as u8;
            v.state.set_u32(0xc, 0);
            w.gr2_ai.as_mut().unwrap().drivers[slot].pit = state;
            return Ok(Some((0, 0.)));
        }
    }
    // Local, monotonic branch tracking never jumps to another nearby pit leg.
    if state.phase != Phase::Entry && state.phase != Phase::Rejoin {
        let mut best = (f32::INFINITY, state.segment, state.progress);
        for (i, pair) in route.lane.samples.windows(2).enumerate() {
            let a = &pair[0];
            let b = &pair[1];
            if a.distance < state.progress - 5. || a.distance > state.progress + 12. {
                continue;
            }
            let dx = b.position[0] - a.position[0];
            let dz = b.position[1] - a.position[1];
            let t = (((p[0] - a.position[0]) * dx + (p[2] - a.position[1]) * dz)
                / (dx * dx + dz * dz).max(0.0001))
            .clamp(0., 1.);
            let score =
                (p[0] - a.position[0] - t * dx).powi(2) + (p[2] - a.position[1] - t * dz).powi(2);
            if score < best.0 {
                best = (score, i, a.distance + t * (b.distance - a.distance));
            }
        }
        state.segment = best.1;
        state.progress = state.progress.max(best.2);
    }
    let first = &route.lane.samples[0];
    if state.phase == Phase::Entry
        && ((p[0] - first.position[0]).hypot(p[2] - first.position[1]) < 3.
            || (p[0] - first.position[0]) * first.tangent[0]
                + (p[2] - first.position[1]) * first.tangent[1]
                > 0.)
    {
        state.phase = Phase::Lane;
    }
    if state.phase == Phase::Lane
        && let Some(crew) = crew
        && route.crews[crew] - state.progress < 24.
    {
        state.phase = Phase::Approach;
        v.state.raw[1] = (crew + 3) as u8;
    }
    if state.phase == Phase::Exit && route.lane.length - state.progress < 3. {
        state.phase = Phase::Rejoin;
        let d = &mut w.gr2_ai.as_mut().unwrap().drivers[slot];
        d.progress = route.exit;
        d.segment = racing
            .samples
            .partition_point(|s| s.distance <= route.exit)
            .saturating_sub(1);
        d.traffic_offset = 0.;
        d.traffic_lane = 0.;
        d.traffic_target = None;
        d.passing_side = 0.;
        d.traffic_tracking = false;
        d.traffic_overlap = false;
        d.traffic_attack = false;
        d.defending = false;
        d.free_speed = 0.;
    }
    if state.phase == Phase::Rejoin {
        let d = &mut w.gr2_ai.as_mut().unwrap().drivers[slot];
        super::track_position(v, &racing, d);
        let tangent = racing.samples[d.segment].tangent;
        let forward = v.basis(2);
        if d.lateral_error.abs() < 1.5 && forward[0] * tangent[0] + forward[2] * tangent[1] > 0.9 {
            state.phase = Phase::Racing;
            state.crew = None;
            v.state.raw[1] = 0;
        }
        d.pit = state;
        return super::decide_racing(v, slot, w, 1., true).map(Some);
    }
    let mut target = service_path(
        &route,
        state.phase,
        crew,
        center,
        state.progress + 2.5 + speed * 0.18,
    );
    let mut target_speed = if v.state.raw[0xd8] == 1 {
        15.
    } else {
        route.lane.limits[0]
    };
    if state.phase == Phase::Entry || (state.phase == Phase::Lane && state.progress < 6.) {
        let distance = if state.phase == Phase::Entry {
            ((first.position[0] - p[0]) * first.tangent[0]
                + (first.position[1] - p[2]) * first.tangent[1])
                .max(0.)
        } else {
            state.progress
        };
        target_speed = target_speed.min(
            (route.entry_speed.powi(2) * super::cornering_skill(v.state.u32(0x4c))
                + 2. * route.lane.limits[2] * distance)
                .sqrt(),
        );
    }
    for (s, &limited) in route.lane.samples.iter().zip(&route.limited) {
        let distance = s.distance - state.progress;
        if (0. ..60.).contains(&distance) {
            target_speed = target_speed.min(
                (route.lane.limits[1] * super::cornering_skill(v.state.u32(0x4c))
                    / s.curvature.abs().max(0.001)
                    + 2. * route.lane.limits[2] * distance)
                    .sqrt(),
            );
            if limited {
                target_speed =
                    target_speed.min((15f32.powi(2) + 2. * route.lane.limits[2] * distance).sqrt());
            }
        }
    }
    if state.phase == Phase::Entry {
        let along = (p[0] - first.position[0]) * first.tangent[0]
            + (p[2] - first.position[1]) * first.tangent[1];
        target = route.lane.position((along + 2.5 + speed * 0.18).max(0.));
    }
    if state.phase == Phase::Approach {
        // Once at the box, aim at the actual stop point. An extrapolated
        // alignment target must not lead an overshooting or displaced car
        // farther down the lane without ever capturing its crew.
        if crew.is_some_and(|crew| route.crews[crew] - state.progress < 4.) {
            target = [center[0], center[2]];
        }
        target_speed = target_speed
            .min((2. * route.lane.limits[2] * 0.5 * (crew_distance - 1.2).max(0.)).sqrt());
        if crew_distance < 1.8 {
            target_speed = 0.;
        }
        if owner.is_some_and(|o| o != slot) && w.pit_traffic.is_none() && crew_distance < 7. {
            target_speed = 0.;
            state.queue_ticks += 1;
        }
    }
    if matches!(state.phase, Phase::Lane | Phase::Exit) {
        let sample = route.lane.sample(state.progress + 2.5 + speed * 0.18);
        let tangent = sample.tangent;
        let mut goal = 0.;
        let free_speed = target_speed;
        for (other, car) in w.cars.iter().enumerate() {
            if other == slot || w.ghost(other) || w.ghost(slot) || w.blue_flagged(slot, other) {
                continue;
            }
            let q = car.state.vec(0x58);
            let dx = q[0] - p[0];
            let dz = q[2] - p[2];
            let along = dx * tangent[0] + dz * tangent[1];
            let across = dx * tangent[1] - dz * tangent[0];
            let width = v.param(0x10) + car.param(0x10) + 0.5;
            if along > 0.
                && along < speed + v.param(0x18) + car.param(0x18) + 3.
                && across.abs() < width + 2.
            {
                let previous = w.gr2_ai.as_ref().unwrap().drivers[slot].traffic_lane;
                let candidates = if previous.abs() > 0.1 {
                    [previous, -previous, 0.]
                } else {
                    [-3.5, 3.5, 0.]
                };
                let passing = candidates.into_iter().find(|offset| {
                    let point = [
                        target[0] + tangent[1] * offset,
                        target[1] - tangent[0] * offset,
                    ];
                    (across - offset).abs() > width
                        && route.lane.corridor.clearance(
                            &corridor::rectangle(point, tangent, v.param(0x10), v.param(0x18)),
                            state.segment,
                        ) > 0.4
                        && [0., 4., 8.].iter().all(|extra| {
                            let s = state.progress + 2.5 + speed * 0.18 + extra;
                            let ahead = route.lane.sample(s);
                            let center = service_path(&route, state.phase, crew, center, s);
                            let position = [
                                center[0] + ahead.tangent[1] * offset,
                                center[1] - ahead.tangent[0] * offset,
                            ];
                            DrivingRoute::scenery_clear_for(w, v, position, ahead.tangent)
                        })
                });
                if let Some(offset) = passing {
                    goal = offset;
                } else {
                    let vel = car.state.vec(0x64);
                    target_speed = target_speed.min(super::traffic::racing_speed(
                        free_speed,
                        (vel[0] * tangent[0] + vel[2] * tangent[1]).max(0.),
                        // Pit-lane conduct is the same for every temperament.
                        super::aggression::Rating::default().lift(),
                    ));
                }
            }
        }
        let d = &mut w.gr2_ai.as_mut().unwrap().drivers[slot];
        d.traffic_lane = goal;
        d.traffic_offset += (goal - d.traffic_offset).clamp(-0.05, 0.05);
        d.traffic_active = goal != 0.;
        target[0] += tangent[1] * d.traffic_offset;
        target[1] -= tangent[0] * d.traffic_offset;
    }
    let forward = v.basis(2);
    let right = v.basis(0);
    let up = v.basis(1);
    let omega = v.state.vec(0x70);
    let yaw = omega[0] * up[0] + omega[1] * up[1] + omega[2] * up[2];
    let dx = target[0] - p[0] - velocity[0] * 0.08;
    let dz = target[1] - p[2] - velocity[2] * 0.08;
    let angle = (dx * right[0] + dz * right[2]).atan2(dx * forward[0] + dz * forward[2]);
    let expected_yaw = speed * route.lane.sample(state.progress + speed * 0.15).curvature;
    let error = -angle - (yaw - expected_yaw) * 0.12;
    let steering = if error.abs() < 0.025 {
        0.
    } else {
        error.signum()
    };
    // Service or contact can rotate a parked car. Roll out while turning back
    // toward the lane before using its full speed; do not apply this parking
    // maneuver's allowance to ordinary pit traffic or the on-track approach.
    if state.phase == Phase::Exit && crew_distance < 10. {
        target_speed *= (1. - angle.abs() * 0.5).clamp(0.35, 1.);
    }

    let action = if speed > target_speed + 0.15 || target_speed == 0. {
        0
    } else if speed < target_speed - 0.15 {
        100
    } else {
        1
    };
    let d = &mut w.gr2_ai.as_mut().unwrap().drivers[slot];
    d.target = target;
    d.target_speed = target_speed;
    d.pit = state;
    Ok(Some((action, steering)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::physics::{
        ai_module::{self, AiModule},
        world::{Participant, Settings},
    };

    fn aragon() -> World {
        let track = Track::decode(include_bytes!(
            "../../../../../assets/tracks/RR/Aragon.track"
        ))
        .unwrap();
        let car = crate::assets::car::decode_pack(include_bytes!(
            "../../../../../assets/cars/RR/ReverseRally.car"
        ))
        .unwrap()
        .remove(1);
        let roster: Vec<_> = crate::physics::world::IDS[..8]
            .iter()
            .enumerate()
            .map(|(slot, id)| Participant {
                id: (*id).into(),
                car: car.clone(),
                skill: (slot != 1).then_some(100),
            })
            .collect();
        let mut world = World::construct(
            &track,
            &roster,
            0,
            Settings {
                fuel_use: 60,
                tyre_wear: 20,
                ..Default::default()
            },
            0,
            Some(6),
            false,
        )
        .unwrap();
        ai_module::select(&mut world, &track, AiModule::Gr2).unwrap();
        world
    }

    #[test]
    fn gr2_drying_line_requests_dry_tyres_without_fuel_or_wear() {
        let mut w = aragon();
        w.settings = Settings::default();
        w.tyres[0].wet = true;
        w.wetness = 0.39;
        w.tyre_strategy[0].line_deficit = 0.3;
        // Long enough for wets on the dry line to lose a stop's worth.
        w.laps = 20;
        let ai = w.gr2_ai.as_mut().unwrap();
        ai.drivers[0].initialized = true;
        ai.drivers[0].progress = ai.pits[0].entry;
        let mut v = w.cars[0].clone();
        assert!(decide(&mut v, 0, &mut w).unwrap().is_some());
        assert_ne!(
            w.gr2_ai.as_ref().unwrap().drivers[0].pit.phase,
            Phase::Racing
        );
        assert!(!crate::physics::tyres::service_wet(&w.cars[0], 0, &w));
    }

    #[test]
    fn gr2_fuel_stop_counts_the_distance_from_pit_entry_to_the_finish_line() {
        let mut w = aragon();
        w.laps = 3;
        w.leader_lap = 1;
        let ai = w.gr2_ai.as_mut().unwrap();
        ai.drivers[0].initialized = true;
        ai.drivers[0].progress = ai.pits[0].entry - 10.;
        let at = ai.route.sample(ai.drivers[0].progress).position;
        let mut v = w.cars[0].clone();
        let height = v.state.vec(0x58)[1];
        v.state.set_vec(0x58, [at[0], height, at[1]]);
        v.state.set_u16(0xd4, 1);
        let p = v.state.vec(0x58);
        let laps = crate::physics::ai::laps_to_finish(&w, 1, p);
        assert!(
            (1.05..1.5).contains(&laps),
            "Aragon's pit entry is before the line: {laps}"
        );
        let need = crate::physics::ai::fuel_to_stay_out(&w, 1, p);
        let per_lap = f64::from(w.settings.fuel_use) * f64::from(w.track_length);
        // More than a lap's fuel, but short of the line and the reserve.
        assert!(need - per_lap > per_lap * 0.15);
        v.state.set_u16(0xe0, (need - per_lap * 0.05) as u16);
        let mut short = w.clone();
        assert!(decide(&mut v.clone(), 0, &mut short).unwrap().is_some());
        assert_ne!(
            short.gr2_ai.as_ref().unwrap().drivers[0].pit.phase,
            Phase::Racing
        );
        v.state.set_u16(0xe0, need as u16 + 1);
        assert!(decide(&mut v, 0, &mut w).unwrap().is_none());
    }

    #[test]
    fn gr2_weather_compound_stop_weighs_remaining_laps_without_fuel_or_wear() {
        let mut w = aragon();
        w.settings = Settings::default();
        // Heavy rain washes out the line faster than the field dries it.
        w.wetness = 0.314;
        w.leader_lap = 0;
        w.weather.rain = crate::weather::Rain::Heavy;
        let track = Track::decode(include_bytes!(
            "../../../../../assets/tracks/RR/Aragon.track"
        ))
        .unwrap();
        ai_module::select(&mut w, &track, AiModule::Gr2).unwrap();
        let ai = w.gr2_ai.as_mut().unwrap();
        ai.drivers[0].initialized = true;
        ai.drivers[0].progress = ai.pits[0].entry;
        let mut v = w.cars[0].clone();
        assert!(super::super::super::tyres::weather_stop(&v, 0, &w));
        w.leader_lap = w.laps - 1;
        v.state.set_u16(0xd4, w.laps - 1);
        assert!(
            decide(&mut v, 0, &mut w).unwrap().is_none(),
            "Never on the final lap"
        );
        assert_eq!(
            w.gr2_ai.as_ref().unwrap().drivers[0].pit.phase,
            Phase::Racing
        );
        w.leader_lap = w.laps - 2;
        v.state.set_u16(0xd4, w.laps - 2);
        w.weather.rain = crate::weather::Rain::Light;
        w.wetness = 0.22;
        assert!(
            decide(&mut v, 0, &mut w).unwrap().is_none(),
            "Two damp laps stay out"
        );
        w.wetness = 0.6;
        assert!(
            decide(&mut v, 0, &mut w).unwrap().is_none(),
            "Weather is checked once per lap"
        );
        // The next lap's first approach tick checks again.
        w.tyre_strategy[0].checked = u16::MAX;
        assert!(decide(&mut v, 0, &mut w).unwrap().is_some());
        assert_ne!(
            w.gr2_ai.as_ref().unwrap().drivers[0].pit.phase,
            Phase::Racing
        );
    }

    #[test]
    fn gr2_pit_reservations_include_humans_and_release_departures_without_double_counting() {
        let mut w = aragon();
        let route = w.gr2_ai.as_ref().unwrap().pits[0].clone();
        pits::assign(&mut w.pits[0], 1);
        assert_eq!(select_crew(&w, 0, &route, 0.), Some(1));
        w.cars[1].state.set_vec(0x58, w.pits[0].vec(0x16c));
        w.pits[0].raw[0] = 6;
        assert_eq!(
            select_crew(&w, 0, &route, 0.),
            Some(1),
            "A car still parked in the box occupies it even between service-owner updates"
        );
        let d = &mut w.gr2_ai.as_mut().unwrap().drivers[2];
        d.pit.crew = Some(1);
        d.pit.phase = Phase::Approach;
        assert_eq!(select_crew(&w, 0, &route, 0.), Some(2));
        pits::assign(&mut w.pits[1], 2);
        w.gr2_ai.as_mut().unwrap().drivers[2].pit.phase = Phase::Service;
        assert_eq!(crew_load(&w, 0, 1), 1);
        w.gr2_ai.as_mut().unwrap().drivers[2].pit.phase = Phase::Exit;
        assert_eq!(
            crew_load(&w, 0, 1),
            1,
            "Physical ownership still occupies the box"
        );
        w.pits[1].raw[0] = 6;
        assert_eq!(select_crew(&w, 0, &route, 0.), Some(1));
    }

    #[test]
    fn gr2_pit_retargets_a_crew_occupied_after_entry_without_turning_back() {
        let mut w = aragon();
        let route = w.gr2_ai.as_ref().unwrap().pits[0].clone();
        pits::assign(&mut w.pits[0], 1);
        let d = &mut w.gr2_ai.as_mut().unwrap().drivers[0];
        d.pit.phase = Phase::Approach;
        d.pit.crew = Some(0);
        d.pit.progress = 60.;
        d.pit.segment = route
            .lane
            .samples
            .partition_point(|s| s.distance <= 60.)
            .saturating_sub(1);
        let p = route.lane.position(60.);
        let mut v = w.cars[0].clone();
        v.state.set_vec(0x58, [p[0], 6., p[1]]);
        decide(&mut v, 0, &mut w).unwrap();
        assert_eq!(w.gr2_ai.as_ref().unwrap().drivers[0].pit.crew, Some(1));
        assert!(route.crews[1] > 60.);
        // Only crews already behind the car are free; do not drive backwards
        // into arriving traffic to reach them.
        for c in [0, 1] {
            pits::assign(&mut w.pits[c], c + 1);
        }
        assert!(select_crew(&w, 0, &route, 85.).is_some_and(|c| route.crews[c] >= 84.));
    }

    #[test]
    fn gr2_finish_in_the_pit_lane_follows_it_to_the_exit_without_a_crew() {
        let mut w = aragon();
        // Slot 1 is the human.
        let route = w.gr2_ai.as_ref().unwrap().pits[1].clone();
        let racing = w.gr2_ai.as_ref().unwrap().other_routes[0].clone();
        let height = w.pits[0].vec(0x16c)[1];
        let sample = route
            .lane
            .samples
            .iter()
            .find(|s| {
                let p = [s.position[0], height, s.position[1]];
                closest_point(&racing, p).is_some_and(|(distance, _, _)| distance > 16.)
            })
            .expect("a pit lane point away from the racing line")
            .clone();
        w.cars[1]
            .state
            .set_vec(0x58, [sample.position[0], height, sample.position[1]]);
        w.cars[1].state.set_vec(0x64, [0.; 3]);
        crate::physics::takeover::Takeover::begin_cooldown(&mut w, 1);
        let pit = w.gr2_ai.as_ref().unwrap().drivers[1].pit.clone();
        assert_eq!((pit.phase, pit.crew), (Phase::Exit, None));
        assert!((pit.progress - sample.distance).abs() < 1e-3);
        pit.validate(Some(&route)).unwrap();
        let mut v = w.cars[1].clone();
        assert!(decide(&mut v, 1, &mut w).unwrap().is_some());
        let d = &w.gr2_ai.as_ref().unwrap().drivers[1];
        assert_eq!(d.pit.phase, Phase::Exit);
        let ahead = route.lane.position(d.pit.progress + 2.5);
        assert!(
            (d.target[0] - ahead[0]).hypot(d.target[1] - ahead[1]) < 1e-3,
            "the lane, not a crew or the racing line, leads the car out"
        );

        let mut w = aragon();
        let on_track = racing.samples[racing.samples.len() / 2].position;
        w.cars[1]
            .state
            .set_vec(0x58, [on_track[0], height, on_track[1]]);
        crate::physics::takeover::Takeover::begin_cooldown(&mut w, 1);
        assert_eq!(
            w.gr2_ai.as_ref().unwrap().drivers[1].pit.phase,
            Phase::Racing,
            "a car on track keeps racing"
        );
    }

    #[test]
    fn gr2_pit_alignment_recaptures_the_box_after_an_overshoot() {
        let mut w = aragon();
        let route = w.gr2_ai.as_ref().unwrap().pits[0].clone();
        let center = w.pits[0].vec(0x16c);
        let d = &mut w.gr2_ai.as_mut().unwrap().drivers[0];
        d.pit.phase = Phase::Approach;
        d.pit.crew = Some(0);
        d.pit.progress = route.crews[0] + 5.;
        d.pit.segment = route
            .lane
            .samples
            .partition_point(|s| s.distance <= d.pit.progress)
            .saturating_sub(1);
        let mut v = w.cars[0].clone();
        let tangent = route.lane.sample(route.crews[0]).tangent;
        v.state.set_vec(
            0x58,
            [
                center[0] + 5. * tangent[0],
                center[1],
                center[2] + 5. * tangent[1],
            ],
        );
        decide(&mut v, 0, &mut w).unwrap();
        let d = &w.gr2_ai.as_ref().unwrap().drivers[0];
        assert_eq!(d.pit.phase, Phase::Approach);
        assert_eq!(d.pit.stops, 0);
        assert_eq!(
            d.target,
            [center[0], center[2]],
            "An alignment target beyond the box must not keep leading the car away from service"
        );
    }
}
