//! Catastrophe recovery: committed forward attempts, reversing and retargeting.
//! Ordinary displaced driving stays with the smooth merge/racing controller.
//! No path search, traffic veto, teleport or extra physics forecasts run here.
use super::{Driver, Route, corridor, pit, track_position};
use crate::physics::{
    records::Vehicle,
    state_bytes::{Reader, Writer},
    world::World,
};
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};

const STALLED_TICKS: u64 = 200;
const RETRY_TICKS: u64 = 100;
const REVERSE_TICKS: u64 = 80;

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
enum Phase {
    #[default]
    Racing,
    Forward,
    Reverse,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct State {
    phase: Phase,
    stalled: u64,
    progress: f32,
    displaced: u64,
    until: u64,
    target_progress: f32,
    attempt: u64,
    best_distance: f32,
    improved_at: u64,
    settled: u64,
}

impl State {
    pub fn active(&self) -> bool {
        self.phase != Phase::Racing
    }

    pub(super) fn validate(&self) -> Result<()> {
        ensure!(
            self.stalled <= STALLED_TICKS
                && self.displaced <= 100
                && self.attempt < 6
                && self.settled <= 20
                && [self.progress, self.target_progress, self.best_distance]
                    .into_iter()
                    .all(f32::is_finite)
                && self.best_distance >= 0.,
            "Invalid GR2 catastrophe recovery"
        );
        Ok(())
    }

    pub(super) fn write(&self, w: &mut Writer) {
        w.usize(self.phase as usize);
        w.u64(self.stalled);
        w.f32(self.progress);
        w.u64(self.displaced);
        w.u64(self.until);
        w.f32(self.target_progress);
        w.u64(self.attempt);
        w.f32(self.best_distance);
        w.u64(self.improved_at);
        w.u64(self.settled);
    }

    pub(super) fn read(r: &mut Reader<'_>) -> Result<Self> {
        let s = Self {
            phase: match r.usize()? {
                0 => Phase::Racing,
                1 => Phase::Forward,
                2 => Phase::Reverse,
                _ => anyhow::bail!("Invalid catastrophe phase"),
            },
            stalled: r.u64()?,
            progress: r.f32()?,
            displaced: r.u64()?,
            until: r.u64()?,
            target_progress: r.f32()?,
            attempt: r.u64()?,
            best_distance: r.f32()?,
            improved_at: r.u64()?,
            settled: r.u64()?,
        };
        s.validate()?;
        Ok(s)
    }
}

fn distance(a: [f32; 2], b: [f32; 2]) -> f32 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}
fn heading(car: &Vehicle) -> f32 {
    car.basis(2)[0].atan2(car.basis(2)[2])
}
fn angle(a: f32) -> f32 {
    (a + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI
}

fn retarget(d: &mut Driver, route: &Route, p: [f32; 2], tick: u64) {
    // The offsets are along the retained route branch, never the spatially
    // nearest unrelated branch at a crossover. Alternate around an obstruction.
    let ahead = [8., -12., 24., -24., 40., -40.][d.rejoin.attempt as usize];
    d.rejoin.target_progress = route.distance(d.progress + ahead);
    d.target = route.position(d.rejoin.target_progress);
    d.rejoin.best_distance = distance(p, d.target);
    d.rejoin.improved_at = tick;
    d.rejoin.phase = Phase::Forward;
    d.rejoin.settled = 0;
}

pub(super) fn decide(car: &Vehicle, slot: usize, world: &mut World) -> Option<(i32, f32)> {
    #[cfg(feature = "ai-profile")]
    let _profile = crate::ai_profile::Scope::new(crate::ai_profile::Stage::Rejoin);
    let ai = world.gr2_ai.as_ref()?;
    if world.waiting(slot)
        || car.state.raw[2] == 2
        || ai.drivers[slot].pit.phase != pit::Phase::Racing
        || world.recovery.cars[slot].ghost
        || world.recovery.limited(slot, world.tick)
    {
        world.gr2_ai.as_mut()?.drivers[slot].rejoin = State::default();
        return None;
    }
    let route = if slot == 0 {
        ai.route.clone()
    } else {
        ai.other_routes[slot - 1].clone()
    };
    let mut d = ai.drivers[slot].clone();
    let position = car.state.vec(0x58);
    let p = [position[0], position[2]];
    let velocity = car.state.vec(0x64);
    let speed = velocity[0].hypot(velocity[2]);
    if !d.initialized {
        track_position(car, &route, &mut d);
        d.rejoin.progress = d.progress;
    }
    let delta = super::wrap_route_delta(
        d.progress - d.rejoin.progress + route.length * 0.5,
        route.length,
    ) - route.length * 0.5;
    if delta > 2. {
        d.rejoin.progress = d.progress;
        d.rejoin.stalled = 0;
    } else {
        d.rejoin.stalled = (d.rejoin.stalled + 1).min(STALLED_TICKS);
    }
    // Cheap monitoring on ordinary racing ticks; only a major displacement
    // needs an exact corridor query. A brief scripted error keeps its smooth line.
    let sample = &route.samples[d.segment];
    let far = distance(p, sample.position)
        > sample.left.abs().max(sample.right.abs()) + car.param(0x10) + 2.;
    let outside = far
        && route
            .corridor
            .clearance(&corridor::footprint(car), d.segment)
            < -car.param(0x10);
    d.rejoin.displaced = if outside {
        (d.rejoin.displaced + 1).min(100)
    } else {
        0
    };
    let airborne = car.basis(1)[1] < 0.5
        || position[1] - car.param(0x14) > world.heightmap.height(position, false) + 1.;
    if !d.rejoin.active() {
        let scripted = d.consistency.active(world.tick) != super::consistency::Mistake::None
            || d.consistency.cooling_down(world.tick);
        if airborne || (d.rejoin.stalled < STALLED_TICKS && (scripted || d.rejoin.displaced < 50)) {
            world.gr2_ai.as_mut()?.drivers[slot].rejoin = d.rejoin;
            return None;
        }
        track_position(car, &route, &mut d);
        retarget(&mut d, &route, p, world.tick);
        d.traffic_offset = 0.;
        d.traffic_lane = 0.;
        d.traffic_tracking = false;
        d.traffic_target = None;
        d.traffic_attack = false;
        d.defending = false;
    }
    let target_progress = d.rejoin.target_progress;
    let target_delta = |progress| {
        let delta = target_progress - progress;
        if route.closed {
            super::wrap_route_delta(delta + route.length * 0.5, route.length) - route.length * 0.5
        } else {
            delta
        }
    };
    let previous_target_delta = target_delta(d.progress);
    track_position(car, &route, &mut d);
    // Passage is route-relative, independent of heading, speed and lateral
    // distance: contacts can push a car past the target before it settles.
    // Require a forward crossing so deliberately selected rear escape targets
    // remain usable, and retain track_position's branch identity at crossovers.
    let passed_target = previous_target_delta >= 0. && target_delta(d.progress) < 0.;
    d.consistency.interrupt(world.tick);
    // Finish only after the body is back on the same route branch and points
    // along it. Crossing the other straight must not end a recovery early.
    let tangent = route.sample(d.progress).tangent;
    let aligned = angle(tangent[0].atan2(tangent[1]) - heading(car)).abs() < 0.8;
    let on_line = d.lateral_error.abs() < 4.
        && route
            .corridor
            .clearance_capped(&corridor::footprint(car), d.segment, 0.2)
            > -0.5;
    let racing_velocity = velocity[0] * tangent[0] + velocity[2] * tangent[1];
    d.rejoin.settled = if on_line && aligned && racing_velocity > 5. {
        (d.rejoin.settled + 1).min(20)
    } else {
        0
    };
    if d.rejoin.settled == 20 {
        d.rejoin = State {
            progress: d.progress,
            ..State::default()
        };
        d.traffic_settled = 0;
        world.gr2_ai.as_mut()?.drivers[slot] = d;
        return None;
    }
    if passed_target {
        d.rejoin.phase = Phase::Forward;
    }
    if d.rejoin.phase == Phase::Reverse && world.tick >= d.rejoin.until {
        d.rejoin.attempt = (d.rejoin.attempt + 1) % 6;
        retarget(&mut d, &route, p, world.tick);
    }
    if d.rejoin.phase == Phase::Forward {
        d.target = route.position(d.rejoin.target_progress);
        let remaining = distance(p, d.target);
        if passed_target || remaining < 4. || (on_line && aligned && racing_velocity > 5.) {
            let next = route.distance(d.progress + (speed * 0.45).clamp(8., 16.));
            let advance = super::wrap_route_delta(
                next - d.rejoin.target_progress + route.length * 0.5,
                route.length,
            ) - route.length * 0.5;
            if passed_target || advance.abs() > 2. {
                d.rejoin.target_progress = next;
                d.target = route.position(next);
                d.rejoin.best_distance = distance(p, d.target);
                d.rejoin.improved_at = world.tick;
            }
        }
        if distance(p, d.target) < d.rejoin.best_distance - 0.75 {
            d.rejoin.best_distance = distance(p, d.target);
            d.rejoin.improved_at = world.tick;
        }
        if world.tick.saturating_sub(d.rejoin.improved_at) >= RETRY_TICKS {
            d.rejoin.phase = Phase::Reverse;
            d.rejoin.until = world.tick + REVERSE_TICKS + d.rejoin.attempt * 20;
        }
    }
    let reverse = d.rejoin.phase == Phase::Reverse;
    let error = angle((d.target[0] - p[0]).atan2(d.target[1] - p[1]) - heading(car));
    let steer = if reverse {
        [-1., 0., 1.][d.rejoin.attempt as usize % 3]
    } else {
        let demand = -error - car.state.vec(0x70)[1] * 0.25;
        if demand.abs() < 0.08 {
            0.
        } else {
            demand.signum()
        }
    };
    let gear = if reverse { -1 } else { 1 };
    let forward = car.basis(2);
    let along = velocity[0] * forward[0] + velocity[2] * forward[2];
    d.target_speed = if reverse {
        8.
    } else if error.abs() > 1.6 {
        12.
    } else {
        route.limits[0]
    };
    // Brake to change direction or make a tight turn, never to wait for a gap.
    // A stationary car always attempts movement; native contacts decide where
    // it can go. On a direct return, use full throttle without a safety veto.
    let turning_too_fast = !reverse && error.abs() > 1.6 && speed > d.target_speed;
    let action = if along * (gear as f32) < -0.5 || turning_too_fast {
        0
    } else {
        gear * 100
    };
    world.gr2_ai.as_mut()?.drivers[slot] = d;
    Some((action, steer))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        assets::{car, track::Track},
        physics::{ai_module, world::Participant},
    };
    fn stranded() -> World {
        let track = Track::decode(include_bytes!(
            "../../../../../assets/tracks/RR/Mandalika.track"
        ))
        .unwrap();
        let car = car::decode_pack(include_bytes!(
            "../../../../../assets/cars/RR/ReverseRally.car"
        ))
        .unwrap()
        .remove(1);
        let mut w = World::construct(
            &track,
            &[Participant {
                id: "Player".into(),
                car,
                skill: Some(100),
            }],
            0,
            Default::default(),
            0,
            None,
            false,
        )
        .unwrap();
        ai_module::select(&mut w, &track, ai_module::AiModule::Gr2).unwrap();
        w.tick = 5000;
        w
    }

    #[test]
    fn catastrophe_never_waits_for_traffic_and_retargets_after_a_blockage() {
        let mut w = stranded();
        let mut car = w.cars[0].clone();
        car.state.set_vec(0x64, [0.; 3]);
        w.cars[0] = car.clone();
        w.cars.push(car.clone()); // overlapping traffic must not veto the maneuver
        let route = w.gr2_ai.as_ref().unwrap().route.clone();
        let p = car.state.vec(0x58);
        let tick = w.tick;
        let d = &mut w.gr2_ai.as_mut().unwrap().drivers[0];
        retarget(d, &route, [p[0], p[2]], tick);
        let first = d.rejoin.target_progress;
        let before = crate::physics::gr2_ai::planner::count_steps(|| {
            assert_eq!(decide(&car, 0, &mut w).unwrap().0, 100);
        });
        assert_eq!(
            before, 0,
            "Catastrophe controls must not run native forecasts"
        );
        w.tick += RETRY_TICKS;
        assert_eq!(decide(&car, 0, &mut w).unwrap().0, -100);
        w.tick += REVERSE_TICKS;
        assert_eq!(decide(&car, 0, &mut w).unwrap().0, 100);
        assert_ne!(
            w.gr2_ai.as_ref().unwrap().drivers[0].rejoin.target_progress,
            first
        );
    }

    #[test]
    fn catastrophe_on_line_blockage_still_reverses_instead_of_refreshing_target() {
        let mut w = stranded();
        let route = w.gr2_ai.as_ref().unwrap().route.clone();
        let progress = w.gr2_ai.as_ref().unwrap().drivers[0].progress;
        let sample = route.sample(progress);
        let mut car = w.cars[0].clone();
        let p = route.position(progress);
        car.state
            .set_vec(0x58, [p[0], car.state.vec(0x58)[1], p[1]]);
        car.state.set_vec(0x64, [0.; 3]);
        car.state
            .set_vec(0x7c, [sample.tangent[1], 0., -sample.tangent[0]]);
        car.state.set_vec(0x88, [0., 1., 0.]);
        car.state
            .set_vec(0x94, [sample.tangent[0], 0., sample.tangent[1]]);
        w.cars[0] = car.clone();
        retarget(
            &mut w.gr2_ai.as_mut().unwrap().drivers[0],
            &route,
            p,
            w.tick,
        );
        let start = w.tick;
        for _ in 0..RETRY_TICKS {
            assert_eq!(decide(&car, 0, &mut w).unwrap().0, 100);
            w.tick += 1;
        }
        assert_eq!(w.tick - start, RETRY_TICKS);
        assert_eq!(decide(&car, 0, &mut w).unwrap().0, -100);
    }

    #[test]
    fn catastrophe_advances_a_passed_target_even_when_pushed_slowly_or_sideways() {
        let base = stranded();
        let route = base.gr2_ai.as_ref().unwrap().route.clone();
        for target in [30., route.length - 2.] {
            for phase in [Phase::Forward, Phase::Reverse] {
                for sideways in [false, true] {
                    let mut w = base.clone();
                    let before = route.distance(target - 1.);
                    let after = route.distance(target + 6.);
                    let p = route.position(after);
                    let tangent = route.sample(after).tangent;
                    let forward = if sideways {
                        [tangent[1], -tangent[0]]
                    } else {
                        tangent
                    };
                    let mut car = w.cars[0].clone();
                    let y = w.heightmap.height([p[0], 0., p[1]], false) + car.param(0x14);
                    car.state.set_vec(0x58, [p[0], y, p[1]]);
                    car.state.set_vec(0x64, [0.; 3]);
                    car.state.set_vec(0x7c, [forward[1], 0., -forward[0]]);
                    car.state.set_vec(0x88, [0., 1., 0.]);
                    car.state.set_vec(0x94, [forward[0], 0., forward[1]]);
                    w.cars[0] = car.clone();
                    let d = &mut w.gr2_ai.as_mut().unwrap().drivers[0];
                    d.initialized = true;
                    d.progress = before;
                    d.segment = route.samples.partition_point(|s| s.distance <= before) - 1;
                    d.target = route.position(target);
                    assert!(distance(p, d.target) > 4.);
                    d.rejoin = State {
                        phase,
                        progress: before,
                        target_progress: target,
                        best_distance: 1.,
                        improved_at: w.tick - RETRY_TICKS,
                        until: w.tick + REVERSE_TICKS,
                        ..State::default()
                    };
                    assert_eq!(decide(&car, 0, &mut w).unwrap().0, 100);
                    let d = &w.gr2_ai.as_ref().unwrap().drivers[0];
                    assert_eq!(d.rejoin.phase, Phase::Forward);
                    let ahead = (d.rejoin.target_progress - d.progress).rem_euclid(route.length);
                    assert!((7.9..=16.1).contains(&ahead), "Stale target: {d:?}");
                    assert_eq!(d.rejoin.improved_at, w.tick);
                    assert_eq!(d.rejoin.settled, 0, "Still needs to align before racing");
                    // Retargeting must not keep postponing escape from a new blockage.
                    w.tick += RETRY_TICKS;
                    assert_eq!(decide(&car, 0, &mut w).unwrap().0, -100);
                }
            }
        }
    }

    #[test]
    fn catastrophe_excludes_waiting_finished_pit_and_teleport_limited_drivers() {
        let base = stranded();
        for mode in 0..5 {
            let mut w = base.clone();
            match mode {
                0 => w.cars[0].state.raw[2] = 2,
                1 => w.gr2_ai.as_mut().unwrap().drivers[0].pit.phase = pit::Phase::Service,
                2 => w.recovery.cars[0].until = Some(w.tick + 300),
                3 => w.recovery.cars[0].ghost = true,
                _ => {
                    w.start_grid = Some(crate::physics::start_grid::StartGrid::new(
                        &[1, 0],
                        1,
                        Default::default(),
                    ))
                }
            }
            w.gr2_ai.as_mut().unwrap().drivers[0].rejoin.phase = Phase::Forward;
            let car = w.cars[0].clone();
            assert!(decide(&car, 0, &mut w).is_none());
            assert_eq!(
                w.gr2_ai.as_ref().unwrap().drivers[0].rejoin,
                State::default()
            );
        }
        for state in [
            State {
                stalled: STALLED_TICKS + 1,
                ..State::default()
            },
            State {
                attempt: 6,
                ..State::default()
            },
            State {
                best_distance: f32::NAN,
                ..State::default()
            },
        ] {
            assert!(state.validate().is_err());
        }
    }
}
