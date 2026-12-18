//! Checkpoint recovery and AI stall detection belong to the fixed-step world.
use super::{math::*, records::Vehicle, start_grid::separated, terrain::Heightmap, world::World};
use crate::assets::track::Track;
use anyhow::{Result, ensure};

pub const LIMIT_TICKS: u64 = 300;
pub const AI_STUCK_TICKS: u64 = 300;

#[derive(Clone, Debug, PartialEq)]
pub struct AiStuck {
    pub position: [f32; 3],
    pub since: u64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct CarRecovery {
    pub next_gate: usize,
    pub last_gate: Option<usize>,
    pub direction: i8,
    pub until: Option<u64>,
    pub ghost: bool,
    pub ai_stuck: Option<AiStuck>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Recovery {
    gates: Vec<[f64; 4]>,
    start: [f32; 6],
    pub cars: Vec<CarRecovery>,
}

impl Recovery {
    /// Bit-identical state as far as driving reads it. The stall monitor is
    /// read only by `stalled_ai`, which the session runs between ticks; it
    /// moves on most ticks and must not make two worlds look different to a
    /// forecast.
    pub(crate) fn same_driving_state(&self, other: &Self) -> bool {
        let Self { gates, start, cars } = self;
        let bits64 = |v: &[f64; 4]| v.map(f64::to_bits);
        gates.len() == other.gates.len()
            && gates
                .iter()
                .zip(&other.gates)
                .all(|(a, b)| bits64(a) == bits64(b))
            && start.map(f32::to_bits) == other.start.map(f32::to_bits)
            && cars.len() == other.cars.len()
            && cars.iter().zip(&other.cars).all(|(a, b)| {
                let CarRecovery {
                    next_gate,
                    last_gate,
                    direction,
                    until,
                    ghost,
                    ai_stuck: _,
                } = a;
                (next_gate, last_gate, direction, until, ghost)
                    == (&b.next_gate, &b.last_gate, &b.direction, &b.until, &b.ghost)
            })
    }
    pub fn state_bytes(&self) -> Vec<u8> {
        let mut out = super::state_bytes::Writer::default();
        out.usize(self.gates.len());
        for gate in &self.gates {
            for &value in gate {
                out.f64(value);
            }
        }
        for &value in &self.start {
            out.f32(value);
        }
        out.usize(self.cars.len());
        for car in &self.cars {
            out.usize(car.next_gate);
            out.optional_usize(car.last_gate);
            out.0.push(car.direction as u8);
            out.optional_u64(car.until);
            out.bool(car.ghost);
            out.bool(car.ai_stuck.is_some());
            for value in car.ai_stuck.as_ref().map_or([0.; 3], |s| s.position) {
                out.f32(value);
            }
            out.u64(car.ai_stuck.as_ref().map_or(0, |s| s.since));
        }
        out.0
    }
    pub fn from_state_bytes(bytes: &[u8]) -> Result<Self> {
        let mut input = super::state_bytes::Reader::new(bytes);
        let count = input.count(32)?;
        let gates = (0..count)
            .map(|_| Ok([input.f64()?, input.f64()?, input.f64()?, input.f64()?]))
            .collect::<Result<Vec<_>>>()?;
        let start = [
            input.f32()?,
            input.f32()?,
            input.f32()?,
            input.f32()?,
            input.f32()?,
            input.f32()?,
        ];
        let count = input.count(49)?;
        ensure!(count <= 24, "Invalid recovery roster count");
        let mut cars = Vec::with_capacity(count);
        for _ in 0..count {
            let next_gate = input.usize()?;
            let last_gate = input.optional_usize()?;
            let [direction] = input.bytes()?;
            let until = input.optional_u64()?;
            let ghost = input.bool()?;
            let present = input.bool()?;
            let position = [input.f32()?, input.f32()?, input.f32()?];
            let since = input.u64()?;
            ensure!(
                present || (since == 0 && position.iter().all(|v| v.to_bits() == 0)),
                "Nonzero absent stall monitor"
            );
            cars.push(CarRecovery {
                next_gate,
                last_gate,
                direction: direction as i8,
                until,
                ghost,
                ai_stuck: present.then_some(AiStuck { position, since }),
            });
        }
        input.finish()?;
        Ok(Self { gates, start, cars })
    }

    pub fn new(track: &Track, start: [f32; 6], cars: &[Vehicle]) -> Self {
        let gates = track.checkpoints_world();
        Self {
            gates,
            start,
            cars: vec![
                CarRecovery {
                    next_gate: 0,
                    last_gate: None,
                    direction: 0,
                    until: None,
                    ghost: false,
                    ai_stuck: None,
                };
                cars.len()
            ],
        }
    }

    /// The course's checkpoints, the finish line last.
    pub fn gate_count(&self) -> usize {
        self.gates.len()
    }

    /// The course's checkpoints in world units, the finish line last.
    pub fn gates(&self) -> &[[f64; 4]] {
        &self.gates
    }

    pub fn limited(&self, slot: usize, tick: u64) -> bool {
        self.cars[slot].until.is_some_and(|until| tick < until)
    }

    fn destination(&self, slot: usize) -> ([f32; 3], [f32; 3]) {
        if let Some(gate) = self.cars[slot].last_gate {
            let [x, z, ex, ez] = self.gates[gate];
            let direction = f64::from(self.cars[slot].direction);
            let length = (ex - x).hypot(ez - z);
            (
                [((x + ex) * 0.5) as f32, 0., ((z + ez) * 0.5) as f32],
                [
                    (-(ez - z) / length * direction) as f32,
                    0.,
                    ((ex - x) / length * direction) as f32,
                ],
            )
        } else {
            (
                [self.start[0], self.start[1], self.start[2]],
                [self.start[3], self.start[4], self.start[5]],
            )
        }
    }

    /// Only ordinary movement is observed: teleports occur before this tick's before pose.
    pub fn observe(&mut self, tick: u64, before: &[[f32; 3]], cars: &[Vehicle], waiting: &[bool]) {
        for (slot, car) in cars.iter().enumerate() {
            if waiting[slot] {
                continue;
            }
            let a = before[slot];
            let b = car.state.vec(0x58);
            let mut hits = Vec::new();
            for (i, &[x, z, ex, ez]) in self.gates.iter().enumerate() {
                let (dx, dz) = (ex - x, ez - z);
                let length2 = dx * dx + dz * dz;
                if length2 == 0. {
                    continue;
                }
                let side = |p: [f32; 3]| dx * (f64::from(p[2]) - z) - dz * (f64::from(p[0]) - x);
                let (sa, sb) = (side(a), side(b));
                if !((sa < 0. && sb >= 0.) || (sa > 0. && sb <= 0.)) {
                    continue;
                }
                let t = sa / (sa - sb);
                let hit_x = f64::from(a[0]) + t * (f64::from(b[0]) - f64::from(a[0]));
                let hit_z = f64::from(a[2]) + t * (f64::from(b[2]) - f64::from(a[2]));
                let along = ((hit_x - x) * dx + (hit_z - z) * dz) / length2;
                if (0. ..=1.).contains(&along) {
                    hits.push((t, i, if sa < 0. { 1 } else { -1 }));
                }
            }
            hits.sort_by(|a, b| a.0.total_cmp(&b.0));
            for (_, gate, direction) in hits {
                let state = &mut self.cars[slot];
                if gate != state.next_gate {
                    continue;
                }
                state.last_gate = Some(gate);
                state.direction = direction;
                state.next_gate = (gate + 1) % self.gates.len();
                state.ai_stuck = None;
            }
        }
        for slot in 0..cars.len() {
            if self.cars[slot].ghost
                && !self.limited(slot, tick)
                && cars.iter().enumerate().all(|(other, car)| {
                    slot == other || waiting[other] || separated(&cars[slot], car)
                })
            {
                self.cars[slot].ghost = false;
            }
        }
    }

    pub fn validate(&self, template: &Self, tick: u64) -> Result<()> {
        ensure!(
            self.gates == template.gates && self.start == template.start,
            "Saved recovery geometry differs"
        );
        self.validate_state(template.cars.len(), tick)
    }

    pub fn validate_state(&self, count: usize, tick: u64) -> Result<()> {
        ensure!(
            self.cars.len() == count
                && self.gates.len() <= 255
                && self.gates.iter().flatten().all(|x| x.is_finite())
                && self.start.iter().all(|x| x.is_finite())
                && self
                    .cars
                    .iter()
                    .all(|s| s.next_gate < self.gates.len().max(1)
                        && match s.last_gate {
                            Some(g) =>
                                g < self.gates.len()
                                    && s.next_gate == (g + 1) % self.gates.len()
                                    && matches!(s.direction, -1 | 1),
                            None => s.next_gate == 0 && s.direction == 0,
                        }
                        && s.until
                            .is_none_or(|until| until <= tick.saturating_add(LIMIT_TICKS)
                                && (until <= tick || s.ghost))
                        && (!s.ghost || s.until.is_some())
                        && s.ai_stuck.as_ref().is_none_or(|stuck| stuck
                            .position
                            .iter()
                            .all(|x| x.is_finite())
                            && stuck.since <= tick
                            && tick - stuck.since <= AI_STUCK_TICKS)),
            "Invalid saved recovery state"
        );
        Ok(())
    }
}

fn place(car: &mut Vehicle, heights: &Heightmap, point: [f32; 3], heading: [f32; 3]) -> Result<()> {
    let (ground, up) = heights.query(point)?;
    let right = cross(up, heading);
    let right = divide(right, sqrt(xyz(right, right)) + 0.001);
    let forward = cross(right, up);
    let position = add(ground, scale(up, car.param(0x14)));
    car.state.raw[0x58..0xc0].fill(0);
    car.state.raw[0x18..0x48].fill(255);
    car.state.set_u32(0xc, 0); // Clear rollover righting.
    car.state.raw[1] = 0; // Clear countdown throttle hold.
    car.state.raw[0xd8..0xdb].copy_from_slice(&[0, 255, 255]);
    car.state.set_vec(0x58, position);
    car.state.set_vec(0x7c, right);
    car.state.set_vec(0x88, up);
    car.state.set_vec(0x94, forward);
    for i in 0..4 {
        let local = car.wheel(i);
        let mut p = add(
            add(add(position, scale(right, local[0])), scale(up, local[1])),
            scale(forward, local[2]),
        );
        p[1] = heights.height(p, false);
        car.set_point(i, p);
    }
    Ok(())
}

/// Where a pitting AI resumes its pit route after a stall, instead of the
/// racing line it would otherwise be put back on.
struct PitLane {
    point: [f32; 3],
    heading: [f32; 3],
    /// The lane from its start to `point`, for GR1 limiter lines.
    path: Vec<[f32; 3]>,
    resume: Resume,
}

enum Resume {
    /// Native route byte and pit-line cursor.
    Gr1 {
        route: u8,
        cursor: usize,
    },
    Gr2(super::gr2_ai::pit::State),
}

/// The point on its pit route a pitting AI last reached. GR1 AI takes the
/// pit-line point behind its cursor; GR2 AI its lane progress, a car that had
/// only begun its entry taking the lane start. A car rejoining the racing line
/// after its stop has left the lane and returns to the racing line.
fn pit_lane(world: &World, slot: usize) -> Option<PitLane> {
    use super::gr2_ai::pit::Phase;
    let car = &world.cars[slot];
    if let Some(ai) = &world.gr2_ai {
        let route = ai.pits.get(slot)?;
        let mut state = ai.drivers[slot].pit.clone();
        if matches!(state.phase, Phase::Racing | Phase::Rejoin) {
            return None;
        }
        if state.phase == Phase::Entry {
            state.phase = Phase::Lane;
            state.segment = 0;
            state.progress = 0.;
        }
        let [x, z] = route.lane.position(state.progress);
        let [tx, tz] = route.lane.sample(state.progress).tangent;
        let mut path = route
            .lane
            .samples
            .iter()
            .take_while(|s| s.distance < state.progress)
            .map(|s| [s.position[0], 0., s.position[1]])
            .collect::<Vec<_>>();
        path.push([x, 0., z]);
        return Some(PitLane {
            point: [x, 0., z],
            heading: [tx, 0., tz],
            path,
            resume: Resume::Gr2(state),
        });
    }
    let route = car.state.raw[1];
    let cursor = car.state.u32(0x50) as usize;
    if route == 0 || world.ai_pit.len() < 2 || !(1..world.ai_pit.len()).contains(&cursor) {
        return None;
    }
    let (a, b) = (world.ai_pit[cursor - 1], world.ai_pit[cursor]);
    let heading = [b[0] - a[0], 0., b[2] - a[2]];
    (yxz(heading, heading) > 0.).then(|| PitLane {
        point: [a[0], 0., a[2]],
        heading,
        path: world.ai_pit[..cursor].to_vec(),
        // A car heading for a crew picks one again as the lane takes it there.
        resume: Resume::Gr1 {
            route: if route >= 3 { 1 } else { route },
            cursor,
        },
    })
}

/// GR1 limiter lines toggle the limiter as a car crosses them. A car placed
/// in the pit lane takes the state of driving the lane from its start, where a
/// car on the racing line is unlimited.
fn sweep_limiters(car: &mut Vehicle, lines: &[[f32; 5]], path: &[[f32; 3]]) {
    let placed = car.state.vec(0x58);
    car.state.raw[0xd8] = 0;
    car.state.raw[0xd9] = 255;
    for pair in path.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        let length = (b[0] - a[0]).hypot(b[2] - a[2]);
        // Half-unit steps cannot skip a line's two-unit band.
        let steps = (length / 0.5).ceil().max(1.) as usize;
        for i in 0..steps {
            let t = i as f32 / steps as f32;
            car.state.set_vec(
                0x58,
                [
                    a[0] + (b[0] - a[0]) * t,
                    placed[1],
                    a[2] + (b[2] - a[2]) * t,
                ],
            );
            super::step::limiters(car, lines);
        }
    }
    car.state.set_vec(0x58, placed);
    super::step::limiters(car, lines);
}

pub fn recover(world: &mut World, slots: &[usize]) -> Result<()> {
    for &slot in slots {
        ensure!(
            slot < world.cars.len() && !world.waiting(slot),
            "Recovery requires a released car"
        );
        // A relocated lap is not pace evidence for the in-race trim.
        world.skill_randomisation.trim.spoil(slot);
        let lane = world.skills[slot]
            .is_some()
            .then(|| pit_lane(world, slot))
            .flatten();
        let (point, heading) = lane.as_ref().map_or_else(
            || world.recovery.destination(slot),
            |lane| (lane.point, lane.heading),
        );
        // Placement clears the route byte, which also holds countdown throttle.
        let route = world.cars[slot].state.raw[1];
        place(&mut world.cars[slot], &world.heightmap, point, heading)?;
        if !world.limiter_polygons.is_empty() {
            let p = world.cars[slot].state.vec(0x58);
            world.cars[slot].state.raw[0xd8] = u8::from(crate::pit_limits::active(
                &world.limiter_polygons,
                [p[0], p[2]],
                [p[0], p[2]],
            ));
            world.cars[slot].state.raw[0xd9] = 255;
        } else if let Some(lane) = &lane {
            sweep_limiters(&mut world.cars[slot], &world.limiters, &lane.path);
        }
        world.local_water.contacts[slot] = [0; 4];
        if world.skills[slot].is_some() {
            let car = &mut world.cars[slot];
            match lane.as_ref().map(|lane| &lane.resume) {
                Some(&Resume::Gr1 { route, cursor }) => {
                    car.state.raw[1] = route;
                    car.state.set_u32(0x50, cursor as u32);
                }
                Some(Resume::Gr2(_)) => {
                    // GR2 AI keeps its pit progress and route byte; the
                    // native cursor only has to stay a valid racing index.
                    car.state.raw[1] = route;
                    let cursor = racing_cursor(&world.ai_racing, car.state.vec(0x58));
                    car.state.set_u32(0x50, cursor as u32);
                }
                None => {
                    // The pit route and its old cursor are invalid after
                    // teleportation. Aim at the end of the closest
                    // racing-line segment, including wrap.
                    let cursor = racing_cursor(&world.ai_racing, car.state.vec(0x58));
                    car.state.set_u32(0x50, cursor as u32);
                }
            }
            car.state.set_u32(0x54, 100);
            if let Some(ai) = &mut world.gr2_ai {
                let mut consistency = ai.drivers[slot].consistency.clone();
                consistency.interrupt(world.tick);
                let pit = match lane.as_ref().map(|lane| &lane.resume) {
                    Some(Resume::Gr2(state)) => state.clone(),
                    _ => Default::default(),
                };
                ai.drivers[slot] = crate::physics::gr2_ai::Driver {
                    consistency,
                    aggression: ai.drivers[slot].aggression,
                    pit,
                    ..Default::default()
                };
            }
        }
        let state = &mut world.recovery.cars[slot];
        state.until = Some(world.tick + LIMIT_TICKS);
        state.ghost = true;
        state.ai_stuck = None;
        for crew in &mut world.pits {
            if super::pits::owner(crew) == Some(slot) {
                super::pits::reset(crew);
            }
        }
        // A car back in its lane keeps its crew reservation.
        if let Some(traffic) = &mut world.pit_traffic {
            if lane.is_some() {
                traffic.interrupt(slot);
            } else {
                traffic.cancel(slot);
            }
        }
    }
    Ok(())
}

fn racing_cursor(line: &[[f32; 3]], position: [f32; 3]) -> usize {
    (0..line.len())
        .min_by(|&a, &b| {
            let distance = |end: usize| {
                let start = line[(end + line.len() - 1) % line.len()];
                let delta = [line[end][0] - start[0], 0., line[end][2] - start[2]];
                let offset = [position[0] - start[0], 0., position[2] - start[2]];
                let length2 = yxz(delta, delta);
                let fraction = if length2 > 0. {
                    (yxz(offset, delta) / length2).clamp(0., 1.)
                } else {
                    0.
                };
                let error = sub(offset, scale(delta, fraction));
                yxz(error, error)
            };
            distance(a).total_cmp(&distance(b))
        })
        .unwrap_or(0)
}

/// Fallback after the AI's normal reverse/forward attempts. Small rocking motions
/// do not reset the timer; leaving a car-length radius or passing a gate does.
pub fn stalled_ai(world: &mut World) -> Vec<usize> {
    let mut stalled = Vec::new();
    for slot in 0..world.cars.len() {
        let car = &world.cars[slot];
        let position = car.state.vec(0x58);
        let crew = usize::from(car.state.raw[1]).checked_sub(3);
        let pit_wait = (car.state.raw[1] >= 3
            && world.pit_traffic.as_ref().map_or_else(
                || {
                    world
                        .pits
                        .iter()
                        .any(|p| super::pits::owner(p) == Some(slot))
                },
                |traffic| traffic.service(slot).is_some(),
            ))
            || crew
                .and_then(|c| world.pits.get(c).map(|p| (c, p)))
                .is_some_and(|(c, p)| {
                    let delta = sub(position, p.vec(0x16c));
                    yxz(delta, delta) < 4.
                        && world.pit_traffic.as_ref().map_or_else(
                            || super::pits::owner(p).is_some_and(|owner| owner != slot),
                            |traffic| !traffic.can_claim(slot, c),
                        )
                });
        let gr2_queue = world.gr2_ai.as_ref().is_some_and(|ai| {
            let d = &ai.drivers[slot];
            d.pit.phase == super::gr2_ai::pit::Phase::Approach
                && d.target_speed == 0.
                && crew.and_then(|c| world.pits.get(c)).is_some_and(|p| {
                    let delta = sub(position, p.vec(0x16c));
                    yxz(delta, delta) < 49.
                        && super::pits::owner(p).is_some_and(|owner| owner != slot)
                })
        });
        let eligible = world.skills[slot].is_some()
            && !world.waiting(slot)
            && !world.retired(slot)
            && car.state.raw[2] != 2
            && !pit_wait
            && !gr2_queue
            && !world.recovery.limited(slot, world.tick);
        let monitor = &mut world.recovery.cars[slot].ai_stuck;
        if !eligible {
            *monitor = None;
            continue;
        }
        let radius = (car.param(0x18) * 2.).max(2.);
        let moved = monitor.as_ref().is_none_or(|m| {
            let delta = [position[0] - m.position[0], 0., position[2] - m.position[2]];
            yxz(delta, delta) >= radius * radius
        });
        if moved {
            *monitor = Some(AiStuck {
                position,
                since: world.tick,
            });
        } else if monitor
            .as_ref()
            .is_some_and(|m| world.tick - m.since >= AI_STUCK_TICKS)
        {
            stalled.push(slot);
        }
    }
    stalled
}

#[cfg(test)]
mod tests {
    #[test]
    fn binary_recovery_slots_keep_their_size_and_float_bits() {
        use super::*;
        let mut recovery = Recovery {
            gates: vec![[-0., 1., 2., 3.]],
            start: [-0.; 6],
            cars: vec![
                CarRecovery {
                    next_gate: 0,
                    last_gate: None,
                    direction: -1,
                    until: None,
                    ghost: false,
                    ai_stuck: None
                };
                24
            ],
        };
        let size = recovery.state_bytes().len();
        for slot in 0..24 {
            let car = &mut recovery.cars[slot];
            car.last_gate = Some(0);
            car.until = Some(100_000 + slot as u64);
            car.ghost = true;
            car.ai_stuck = Some(AiStuck {
                position: [-0., 1.25, 2.5],
                since: 99_999,
            });
            let bytes = recovery.state_bytes();
            assert_eq!(bytes.len(), size);
            assert_eq!(
                Recovery::from_state_bytes(&bytes).unwrap().state_bytes(),
                bytes
            );
        }
        for car in &mut recovery.cars {
            car.last_gate = None;
            car.until = None;
            car.ai_stuck = None;
        }
        let bytes = recovery.state_bytes();
        assert_eq!(bytes.len(), size);
        assert_eq!(
            Recovery::from_state_bytes(&bytes).unwrap().state_bytes(),
            bytes
        );
        for end in [0, 7, 40, bytes.len() - 1] {
            assert!(Recovery::from_state_bytes(&bytes[..end]).is_err());
        }
        let mut invalid = bytes;
        invalid[81] = 1; // An absent last-gate payload must be zero.
        assert!(Recovery::from_state_bytes(&invalid).is_err());
    }

    use super::super::records::{CarRecord, Definition};
    use super::*;

    fn fixture() -> (Recovery, Vec<Vehicle>) {
        let car = || {
            let mut v = Vehicle {
                state: CarRecord::default(),
                definition: Definition::default(),
            };
            v.definition.set_vec(0x10, [1., 1., 2.]);
            v.state.set_vec(0x7c, [1., 0., 0.]);
            v.state.set_vec(0x88, [0., 1., 0.]);
            v.state.set_vec(0x94, [0., 0., 1.]);
            v
        };
        (
            Recovery {
                gates: vec![[0., 10., 20., 10.], [0., 20., 20., 20.], [0., 5., 20., 5.]],
                start: [10., 0., 0., 0., 0., 1.],
                cars: vec![
                    CarRecovery {
                        next_gate: 0,
                        last_gate: None,
                        direction: 0,
                        until: None,
                        ghost: false,
                        ai_stuck: None,
                    };
                    2
                ],
            },
            vec![car(), car()],
        )
    }

    #[test]
    fn recovery_tracks_ordered_swept_gates_and_keeps_finish_after_lap_wrap() {
        let (mut recovery, mut cars) = fixture();
        recovery.cars[0].ai_stuck = Some(AiStuck {
            position: [10., 0., 0.],
            since: 0,
        });
        assert_eq!(recovery.destination(0), ([10., 0., 0.], [0., 0., 1.]));
        cars[0].state.set_vec(0x58, [10., 0., 25.]);
        recovery.observe(1, &[[10., 0., 0.]; 2], &cars, &[false; 2]);
        assert_eq!(recovery.cars[0].last_gate, Some(1));
        assert!(
            recovery.cars[0].ai_stuck.is_none(),
            "Passing a checkpoint resets the stall window"
        );
        assert_eq!(recovery.cars[0].next_gate, 2);
        assert_eq!(recovery.destination(0), ([10., 0., 20.], [-0., 0., 1.]));
        cars[0].state.set_vec(0x58, [10., 0., 0.]);
        recovery.observe(2, &[[10., 0., 25.]; 2], &cars, &[false; 2]);
        assert_eq!(
            recovery.cars[0].last_gate,
            Some(2),
            "Either finish direction wraps ordered checkpoint progress"
        );
        cars[0].state.set_vec(0x58, [10., 0., 6.]);
        recovery.observe(3, &[[10., 0., 0.]; 2], &cars, &[false; 2]);
        assert_eq!(recovery.cars[0].last_gate, Some(2));
        assert_eq!(recovery.cars[0].next_gate, 0);
        assert_eq!(recovery.destination(0).0, [10., 0., 5.]);
    }

    #[test]
    fn recovery_does_not_credit_missed_gates_or_waiting_cars() {
        let (mut recovery, mut cars) = fixture();
        for car in &mut cars {
            car.state.set_vec(0x58, [21., 0., 25.]);
        }
        recovery.observe(1, &[[21., 0., 0.]; 2], &cars, &[false; 2]);
        assert!(recovery.cars.iter().all(|s| s.last_gate.is_none()));
        for car in &mut cars {
            car.state.set_vec(0x58, [10., 0., 25.]);
        }
        recovery.observe(2, &[[10., 0., 0.]; 2], &cars, &[true, false]);
        assert!(recovery.cars[0].last_gate.is_none());
        assert_eq!(recovery.cars[1].last_gate, Some(1));
    }

    #[test]
    fn recovery_accepts_both_finish_directions_and_preserves_recovery_heading() {
        let (mut recovery, mut cars) = fixture();
        for state in &mut recovery.cars {
            state.next_gate = 2;
            state.last_gate = Some(1);
            state.direction = 1;
        }
        cars[0].state.set_vec(0x58, [10., 0., 6.]);
        cars[1].state.set_vec(0x58, [10., 0., 4.]);
        recovery.observe(1, &[[10., 0., 4.], [10., 0., 6.]], &cars, &[false; 2]);
        assert_eq!(recovery.cars[0].last_gate, Some(2));
        assert_eq!(recovery.cars[1].last_gate, Some(2));
        assert!(recovery.cars.iter().all(|state| state.next_gate == 0));
        assert_eq!(recovery.cars[0].direction, 1);
        assert_eq!(recovery.cars[1].direction, -1);
        assert_eq!(recovery.destination(0), ([10., 0., 5.], [-0., 0., 1.]));
        assert_eq!(recovery.destination(1), ([10., 0., 5.], [0., 0., -1.]));
    }

    #[test]
    fn limiter_expires_at_three_seconds_but_overlapping_ghosts_wait_for_clearance() {
        let (mut recovery, mut cars) = fixture();
        for s in &mut recovery.cars {
            s.until = Some(310);
            s.ghost = true;
        }
        let before = [[0.; 3]; 2];
        recovery.observe(309, &before, &cars, &[false; 2]);
        assert!(recovery.limited(0, 309) && recovery.cars[0].ghost);
        recovery.observe(310, &before, &cars, &[false; 2]);
        assert!(!recovery.limited(0, 310) && recovery.cars[0].ghost);
        assert!(recovery.cars[1].ghost);
        cars[1].state.set_vec(0x58, [2.5, 0., 0.]);
        recovery.observe(311, &before, &cars, &[false; 2]);
        assert!(recovery.cars.iter().all(|s| !s.ghost));
    }

    #[test]
    fn terrain_spawn_resets_motion_and_wheels_without_repairing_consumables() {
        let (_, mut cars) = fixture();
        let car = &mut cars[0];
        car.state.set_vec(0x64, [20., -10., 30.]);
        car.state.set_vec(0x70, [2., 3., 4.]);
        car.state.set_u32(0xc, 1000);
        car.state.set_u16(0xde, 10000);
        car.state.set_u16(0xe0, 20000);
        car.state.set_u16(0xe2, 30000);
        car.state.set_u16(0xd4, 5);
        let heights = Heightmap::new(&[128; 4096], 100.).unwrap();
        place(car, &heights, [10., 0., 20.], [0., 0., 1.]).unwrap();
        assert_eq!(car.state.vec(0x58), [10., 7.4, 20.]);
        assert_eq!(car.state.vec(0x64), [0.; 3]);
        assert_eq!(car.state.vec(0x70), [0.; 3]);
        assert_eq!(car.state.u32(0xc), 0);
        assert_eq!(
            (
                car.state.u16(0xde),
                car.state.u16(0xe0),
                car.state.u16(0xe2),
                car.state.u16(0xd4)
            ),
            (10000, 20000, 30000, 5)
        );
        for wheel in 0..4 {
            assert_eq!(car.point(wheel)[1], 6.4);
        }
    }

    #[test]
    fn saved_recovery_requires_valid_geometry_progress_and_timing() {
        let (template, _) = fixture();
        let mut recovery = template.clone();
        recovery.cars[0].until = Some(300);
        assert!(recovery.validate(&template, 0).is_err());
        recovery.cars[0].ghost = true;
        recovery.validate(&template, 0).unwrap();
        recovery.cars[0].until = Some(301);
        assert!(recovery.validate(&template, 0).is_err());
        recovery.cars[0].until = Some(300);
        recovery.cars[0].last_gate = Some(3);
        assert!(recovery.validate(&template, 0).is_err());
        recovery = template.clone();
        recovery.start[0] += 1.;
        assert!(recovery.validate(&template, 0).is_err());
        recovery = template.clone();
        recovery.cars[1].ai_stuck = Some(AiStuck {
            position: [0.; 3],
            since: 10,
        });
        assert!(recovery.validate(&template, 9).is_err());
        recovery.validate(&template, 10 + AI_STUCK_TICKS).unwrap();
        assert!(recovery.validate(&template, 11 + AI_STUCK_TICKS).is_err());
        recovery.cars[1].ai_stuck.as_mut().unwrap().position[0] = f32::NAN;
        assert!(recovery.validate(&template, 10).is_err());
    }

    #[test]
    fn ai_recovery_rejoins_the_closest_racing_segment_including_wrap() {
        let line = [[0., 0., 0.], [10., 0., 0.], [10., 0., 10.], [0., 0., 10.]];
        assert_eq!(racing_cursor(&line, [5., 100., 1.]), 1);
        assert_eq!(racing_cursor(&line, [9., 0., 5.]), 2);
        assert_eq!(racing_cursor(&line, [1., 0., 5.]), 0);
    }

    #[test]
    fn stalled_pitting_gr1_ai_recovers_into_the_pit_lane_and_completes_the_stop() {
        use crate::physics::{step, world::Participant};
        let track =
            Track::decode(include_bytes!("../../../../assets/tracks/RR/kaward.trk")).unwrap();
        let car = crate::assets::car::decode_pack(include_bytes!(
            "../../../../assets/cars/RR/ReverseRally.car"
        ))
        .unwrap()
        .remove(0);
        let roster = [Participant {
            id: crate::physics::world::IDS[0].into(),
            car,
            skill: Some(90),
        }];
        let settings = super::super::world::Settings {
            fuel_use: 30,
            ..Default::default()
        };
        let mut world =
            World::construct(&track, &roster, 17, settings, 0, Some(10), false).unwrap();
        // Kaward has no speed limiters. Span the entry straight and the exit
        // after the pit boxes, then stall between the entry and the first box.
        world.limiters = vec![[0., 62., 1., 0., 35.], [68., 0., 0., 1., 28.]].into();
        let cursor = 8;
        for route in [1, 3] {
            let mut w = world.clone();
            // Stuck beside the pit line with the cursor midway along it.
            let (a, b) = (w.ai_pit[cursor - 1], w.ai_pit[cursor]);
            let car = &mut w.cars[0];
            car.state.set_vec(
                0x58,
                [(a[0] + b[0]) * 0.5 + 6., a[1], (a[2] + b[2]) * 0.5 + 6.],
            );
            car.state.raw[1] = route;
            car.state.set_u32(0x50, cursor as u32);
            car.state.set_u16(0xe0, 1000);
            recover(&mut w, &[0]).unwrap();
            let car = &w.cars[0];
            let p = car.state.vec(0x58);
            assert!(
                (p[0] - a[0]).hypot(p[2] - a[2]) < 1.,
                "route {route}: recovered at {p:?}, pit point {a:?}"
            );
            assert_eq!(car.state.raw[1], 1, "route {route} keeps pitting");
            assert_eq!(car.state.u32(0x50) as usize, cursor);
            // The limiter is what driving the lane from its start gives.
            let mut driven = car.clone();
            sweep_limiters(&mut driven, &w.limiters, &w.ai_pit[..cursor]);
            let limited = driven.state.raw[0xd8];
            assert_eq!(limited, 1, "the route crosses the entry limiter");
            assert_eq!(car.state.raw[0xd8], limited);
            let mut served = false;
            for _ in 0..6000 {
                step::advance(&mut w, &[[false; 4]]).unwrap();
                let car = &w.cars[0];
                served |= car.state.raw[1] == 2;
                if served && car.state.raw[1] == 0 && car.state.raw[0xd8] == 0 {
                    break;
                }
            }
            let car = &w.cars[0];
            assert!(
                served && car.state.raw[1] == 0,
                "route {route}: position {:?}, route byte {}",
                car.state.vec(0x58),
                car.state.raw[1]
            );
            assert!(car.state.u16(0xe0) > 30000, "route {route} must refuel");
            assert_eq!(
                car.state.raw[0xd8], 0,
                "route {route} leaves the limiter in the lane"
            );
        }
    }
}
