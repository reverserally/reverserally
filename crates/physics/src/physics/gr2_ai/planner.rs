//! Bounded, staggered forecasts using the existing native vehicle stages.
//! Five policies each drive the candidate and at most two nearby opponents.
//! A plan reads the world as it stood before its tick moved any car, so its
//! forecasts can start as soon as the previous tick completes.
use super::{World, corridor, racing_policy};
use crate::physics::{objects, vehicle};
use anyhow::{Result, ensure};
use std::sync::{
    Arc, Condvar, Mutex,
    atomic::{AtomicUsize, Ordering},
};

const HORIZON: usize = 120;
const POLICIES: [(f32, bool); 5] = [
    (1., false),
    (0.95, false),
    (0.8, false),
    (1., true),
    (0.6, false),
];
// Road drift needs a longer horizon than the rapidly changing traffic exchange.
const INTERACTION_STEPS: usize = 120;
const ECONOMY_HORIZON: usize = 48;
pub(super) const MAX_STEPS: usize = (HORIZON + INTERACTION_STEPS) * POLICIES.len();

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Policy {
    /// Zero holds the existing policy during an unplanned airborne section.
    horizon: usize,
    pub pace: f32,
    pub precise: bool,
    pub lane: Option<f32>,
    pub target: Option<usize>,
    pub side: f32,
    pub attack: bool,
    pub defending: bool,
    traffic: bool,
    escape: bool,
    /// Moves to a claimable inside of the next turn; not a side flip-flop.
    claim: bool,
    /// Gives up an inside claim already committed to.
    abandon: bool,
}

#[cfg(test)]
thread_local! {
    static STEPS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

#[cfg(test)]
pub(super) fn count_steps(f: impl FnOnce()) -> usize {
    let before = STEPS.get();
    f();
    STEPS.get() - before
}

fn advance(
    w: &mut World,
    slot: usize,
    pace: f32,
    precise: bool,
    traffic: super::traffic::Control<'_>,
    previous: Option<&super::ForecastBody>,
) -> Result<()> {
    #[cfg(feature = "ai-profile")]
    let _profile = crate::ai_profile::Scope::new(crate::ai_profile::Stage::ForecastPhysics);
    if let Some((field, seconds)) = traffic.forecast {
        let d = &mut w.gr2_ai.as_mut().unwrap().drivers[slot];
        if field.completed(d, seconds) {
            d.traffic_target = None;
            d.traffic_lane = 0.;
            d.passing_side = 0.;
            d.traffic_attack = false;
        }
    }
    advance_controlled(w, slot, |v, w| {
        // Nearby catastrophically displaced opponents keep their committed
        // recovery controls in forecasts instead of being modeled as racers.
        if w.gr2_ai.as_ref().unwrap().drivers[slot].rejoin.active()
            && let Some(controls) = super::rejoin::decide(v, slot, w)
        {
            return Ok(controls);
        }
        racing_policy::<false>(v, slot, w, pace, precise, traffic, previous)
            .map(|decision| decision.controls)
    })
}

/// Native vehicle stages shared by racing and catastrophe forecasts.
fn advance_controlled(
    w: &mut World,
    slot: usize,
    controller: impl FnMut(&mut crate::physics::records::Vehicle, &mut World) -> Result<(i32, f32)>,
) -> Result<()> {
    #[cfg(test)]
    super::optimization_tests::count(|work| work.forecast_steps += 1);
    let mut v = w.cars[slot].clone();
    let before = v.state.vec(0x58);
    w.contact_car = slot;
    super::super::scenery_penalty::cap(&mut v, w.scenery_penalty_ticks[slot]);
    w.counters.copy_from_slice(&v.state.raw[4..8]);
    let output = vehicle::before_world(&mut v, w, [false; 4], controller)?;
    v.state.raw[4..8].copy_from_slice(&w.counters);
    super::super::scenery_penalty::cap(&mut v, w.scenery_penalty_ticks[slot]);
    vehicle::integrate_rotate(&mut v);
    w.local_water.contacts[slot] = [0; 4];
    vehicle::aero_points(&mut v, w, output.speed)?;
    let p = v.state.vec(0x58);
    let x = (p[0] / w.drawing.cell) as i32;
    let z = (p[2] / w.drawing.cell) as i32;
    ensure!(
        (0..w.surface_side() as i32).contains(&x) && (0..w.surface_side() as i32).contains(&z),
        "Forecast outside material map"
    );
    let slowdown = crate::physics::surfaces::coefficient(
        &v.definition,
        w.material[z as usize * w.surface_side() + x as usize],
        0x64,
    )?;
    vehicle::contact(&mut v, w, slowdown)?;
    w.scenery_contacts.clear();
    objects::car_dispatch(&mut v, w);
    super::super::gr2_cones::update(w);
    super::super::scenery_penalty::serve(&mut v, &mut w.scenery_penalty_ticks[slot]);
    if w.limiter_polygons.is_empty() {
        crate::physics::step::limiters(&mut v, &w.limiters);
    } else {
        let after = v.state.vec(0x58);
        v.state.raw[0xd8] = u8::from(crate::pit_limits::active(
            &w.limiter_polygons,
            [before[0], before[2]],
            [after[0], after[2]],
        ));
        v.state.raw[0xd9] = 255;
    }
    w.cars[slot] = v;
    Ok(())
}

fn extrapolate(car: &mut crate::physics::records::Vehicle) {
    let velocity = car.state.vec(0x64);
    let mut p = car.state.vec(0x58);
    for axis in 0..3 {
        p[axis] += velocity[axis] * 0.01;
    }
    car.state.set_vec(0x58, p);
}

fn clearance(w: &World, slot: usize, body: &[corridor::Point], margin: f32) -> f32 {
    let ai = w.gr2_ai.as_ref().unwrap();
    ai.route_for(slot)
        .corridor
        .clearance_capped(body, ai.drivers[slot].segment, margin)
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Evaluation {
    safe_ticks: usize,
    distance: f32,
    steps: usize,
}
impl Evaluation {
    fn score(self) -> (usize, f32) {
        (self.safe_ticks, self.distance)
    }
}

fn evaluate_vehicle(
    mut w: World,
    slot: usize,
    policy: Policy,
    minimum_safe: usize,
    bounds: Option<(&Job, usize)>,
    forecast: Option<&super::traffic::Field>,
) -> Evaluation {
    #[cfg(feature = "ai-profile")]
    let _profile = crate::ai_profile::Batch::new(&w, slot, true);
    let Policy {
        pace,
        precise,
        lane,
        ..
    } = policy;
    let traffic = policy.traffic.then_some(forecast).flatten();
    let blocked = policy.escape;
    let margin = if policy.traffic { 0.65 } else { 0.2 };
    // Aggression reweights what a traffic forecast gains and risks. The
    // forecast itself still runs the same native steps for every rating.
    let aggression = w.gr2_ai.as_ref().unwrap().drivers[slot].aggression;
    w.observe_scenery = true;
    let switching = {
        let d = &w.gr2_ai.as_ref().unwrap().drivers[slot];
        d.passing_side != 0.
            && d.passing_side != policy.side
            && d.traffic_target == policy.target
            && !policy.claim
    };
    if let Some(lane) = lane {
        let d = &mut w.gr2_ai.as_mut().unwrap().drivers[slot];
        d.traffic_lane = lane;
        d.traffic_target = policy.target;
        d.passing_side = policy.side;
        d.traffic_attack = policy.attack;
    }
    if !policy.traffic {
        // Match the live release of a completed exchange before forecasting
        // clear-road steering and its return from the actual displacement.
        let d = &mut w.gr2_ai.as_mut().unwrap().drivers[slot];
        d.traffic_offset = 0.;
        d.traffic_active = false;
        d.traffic_tracking = false;
        d.traffic_overlap = false;
    }
    let mut result = Evaluation {
        safe_ticks: policy.horizon,
        // Near-equal forecasts must not flip a committed inside claim on every
        // planning tick; it holds until alongside or no longer claimable.
        distance: if switching { -1.5 } else { 0. } - if policy.abandon { 2. } else { 0. },
        steps: 0,
    };
    let opponents = traffic.map_or_else(Vec::new, |f| f.opponents());
    let mut active = opponents.clone();
    active.push(slot);
    active.sort_unstable();
    let mut impacted = vec![false; w.cars.len()];
    let interaction_budget = if w.gr2_ai.as_ref().unwrap().planning == super::Planning::Economy {
        ECONOMY_HORIZON
    } else if w.cars.len() > 12 {
        INTERACTION_STEPS / 2
    } else {
        INTERACTION_STEPS
    };
    let interaction_ticks = (interaction_budget / opponents.len().max(1)).min(policy.horizon);
    let mut continuation = None;
    let mut previous = None;
    for tick in 0..policy.horizon {
        let interacting = traffic.is_some() && tick < interaction_ticks;
        let before_progress = w.gr2_ai.as_ref().unwrap().drivers[slot].progress;
        let mut failed = false;
        let mut hit_scenery = false;
        // Nearby drivers respond to the candidate's occupied lane. They never
        // invoke the planner recursively, and all cars use native controls.
        for &other in &opponents {
            if interacting && w.skills[other].is_some() && super::planning_tick(&w, other) {
                let g = super::traffic::guide(&w.cars[other], other, &w, true, blocked);
                let d = &mut w.gr2_ai.as_mut().unwrap().drivers[other];
                d.traffic_lane = g.lane;
                d.traffic_target = g.target;
                d.passing_side = super::traffic::passing_side(g.lane, g.opponent_lane, g.side);
                d.defending = g.defending;
                d.traffic_attack = g
                    .opponent_lane
                    .is_some_and(|line| (g.lane - line).abs() > 1.);
            }
        }
        for &car in &active {
            if car != slot && !interacting {
                continue;
            }
            if car != slot && w.skills[car].is_none() {
                extrapolate(&mut w.cars[car]);
                super::traffic::track_extrapolated(&mut w, car);
                continue;
            }
            let d = &w.gr2_ai.as_ref().unwrap().drivers[car];
            let (car_pace, car_precise) = if car == slot {
                (pace, precise)
            } else {
                (if d.pace == 0. { 1. } else { d.pace }, d.precise)
            };
            result.steps += 1;
            let future = continuation
                .as_ref()
                .map(|field| (field, tick.saturating_sub(interaction_ticks) as f32 * 0.01));
            // Constant-velocity tails can make departing/distant cars appear
            // stationary later in the horizon. Escape only blockages observed
            // in the live planning snapshot; a new real queue is picked up at
            // the next planning tick, not invented by an extrapolated body.
            let controls = super::traffic::Control {
                live: interacting,
                forecast: future,
                escape: blocked,
            };
            let body = if car == slot { previous.as_ref() } else { None };
            if advance(&mut w, car, car_pace, car_precise, controls, body).is_err() {
                failed = true;
                break;
            }
            hit_scenery |= (car == slot || impacted[car]) && !w.scenery_contacts.is_empty();
        }
        if failed {
            result.safe_ticks = result.safe_ticks.min(tick);
            if policy.traffic {
                result.distance = f32::NEG_INFINITY;
            }
            break;
        }
        if interacting {
            let mut cars = std::mem::take(&mut w.cars);
            for (i, &a) in active.iter().enumerate() {
                for &b in &active[i + 1..] {
                    let (left, right) = cars.split_at_mut(b);
                    if crate::physics::pair_generated::pair(&mut left[a], &mut right[0], &mut w) {
                        if a == slot {
                            impacted[b] = true;
                        }
                        if b == slot {
                            impacted[a] = true;
                        }
                    }
                }
            }
            w.cars = cars;
            // Distant bodies have measured-velocity forecasts. Only the two
            // nearest opponents consume native vehicle steps.
            for i in 0..w.cars.len() {
                if active.contains(&i) {
                    continue;
                }
                extrapolate(&mut w.cars[i]);
                super::traffic::track_extrapolated(&mut w, i);
            }
        }
        if !interacting && w.slipstream != super::super::slipstream::Slipstream::Off {
            // Non-interacting forecasts still need moving wake sources. Keep
            // their measured-velocity tails instead of drafting parked copies.
            for i in 0..w.cars.len() {
                if i != slot {
                    extrapolate(&mut w.cars[i]);
                }
            }
        }
        w.wetness = w
            .weather
            .advance_wetness(w.tick, w.wetness, w.weather_schedule());
        w.tick += 1;
        let v = &w.cars[slot];
        let body = corridor::footprint(v);
        let next_tick = tick + 1;
        let reuse = next_tick < policy.horizon;
        let ceiling = if !reuse {
            margin
        } else if policy.traffic {
            2.
        } else {
            1.
        };
        let ai = w.gr2_ai.as_ref().unwrap();
        let d = &ai.drivers[slot];
        let (measured, strip) = ai
            .route_for(slot)
            .corridor
            .clearance_local(&body, d.segment, ceiling);
        let road_clearance = measured.min(margin);
        let position = v.state.vec(0x58);
        let road_reserve = ai.route_for(slot).corridor.racing_reserve(
            road_clearance,
            [position[0], position[2]],
            if d.consistency.active(w.tick) != super::consistency::Mistake::None
                || d.consistency.cooling_down(w.tick)
                || ai
                    .route_for(slot)
                    .inside_notch(&ai.route_for(slot).samples[d.segment])
                || d.lateral_error * ai.route_for(slot).samples[d.segment].curvature >= -0.01
            {
                0.
            } else {
                v.param(0x10)
            },
            d.segment,
            margin,
            strip.as_ref(),
        );
        previous = reuse.then_some(super::ForecastBody {
            hull: body,
            segment: d.segment,
            clearance: measured,
            ceiling,
            strip,
        });
        let length = ai.route_for(slot).length;
        let delta = super::wrap_route_delta(d.progress - before_progress + length * 0.5, length)
            - length * 0.5;
        result.distance += delta;
        if traffic.is_some() {
            let overlap = if interacting {
                super::traffic::overlap(&w, slot, d)
            } else {
                0.
            };
            result.distance -= overlap * 0.015 * aggression.contact_cost();
        }
        let pushed_out = opponents.iter().any(|&other| {
            interacting && impacted[other] && {
                let body = corridor::footprint(&w.cars[other]);
                clearance(&w, other, &body, 0.2) < 0.2
            }
        });
        if interacting && tick + 1 == interaction_ticks {
            continuation = Some(super::traffic::Field::new(&w, slot));
        }
        // A shallow clip has a finite line-quality cost, not an unsafe-plan
        // veto. Keep deep departures and solid obstacles in the safety ranking.
        if !policy.traffic && !d.consistency.cooling_down(w.tick) {
            result.distance -= (margin - road_clearance).clamp(0., 3.) * 0.002;
        }
        if road_reserve < margin || hit_scenery || pushed_out {
            result.safe_ticks = result.safe_ticks.min(tick);
            // Traffic ranks lap progress, including the speed lost to native
            // collisions. A rub or excursion is a finite cost, not a veto.
            if policy.traffic {
                let road_cost = (margin - road_clearance).clamp(0., 3.) * 0.02;
                result.distance -= road_cost
                    + if hit_scenery { 0.1 } else { 0. }
                    + if pushed_out {
                        0.03 * aggression.contact_cost()
                    } else {
                        0.
                    };
            }
            if !policy.traffic && result.safe_ticks < minimum_safe {
                break;
            }
        }
        if let Some((job, index)) = bounds
            && (tick + 1).is_multiple_of(8)
            && job.road_decided(index, tick + 1, result.safe_ticks.min(tick + 1))
        {
            break;
        }
    }
    {
        let ai = w.gr2_ai.as_ref().unwrap();
        let tangent = ai.route_for(slot).samples[ai.drivers[slot].segment].tangent;
        let velocity = w.cars[slot].state.vec(0x64);
        // Price the next short stretch too: carrying exit speed beats gaining
        // a few metres only to finish the horizon nearly stationary.
        result.distance += (velocity[0] * tangent[0] + velocity[2] * tangent[1]).max(0.) * 0.35;
    }
    if policy.defending {
        let d = &w.gr2_ai.as_ref().unwrap().drivers[slot];
        result.distance +=
            0.5 * (d.lateral_error * policy.lane.unwrap_or(0.).signum() / 1.5).clamp(0., 1.);
    }
    if let Some(field) = continuation {
        result.distance += field.opportunity(
            &w.gr2_ai.as_ref().unwrap().drivers[slot],
            policy.target,
            (policy.horizon - interaction_ticks) as f32 * 0.01,
        ) * aggression.passing_reward();
    }
    result
}

#[cfg(not(test))]
use evaluate_vehicle as evaluate;

#[cfg(test)]
fn evaluate(
    w: World,
    slot: usize,
    policy: Policy,
    minimum_safe: usize,
    bounds: Option<(&Job, usize)>,
    forecast: Option<&super::traffic::Field>,
) -> Evaluation {
    let mut result = None;
    let world_steps = crate::physics::step::count_steps(|| {
        result = Some(evaluate_vehicle(
            w,
            slot,
            policy,
            minimum_safe,
            bounds,
            forecast,
        ));
    });
    assert_eq!(
        world_steps, 0,
        "Forecast workers must never advance a complete world"
    );
    result.unwrap()
}

/// One planning request. Its forecasts all read the same immutable world, so
/// the result does not depend on which threads run them or when.
pub(super) struct Job {
    world: Arc<World>,
    slot: usize,
    pooled: bool,
    choices: [Policy; 5],
    forecast: Option<super::traffic::Field>,
    /// Index of the first identical candidate; only that one is forecast.
    first: [usize; 5],
    longest_safe: AtomicUsize,
    first_unsafe: [AtomicUsize; 5],
    progress: Mutex<Progress>,
    finished: Condvar,
}

#[derive(Default)]
struct Progress {
    next: usize,
    unfinished: usize,
    results: [Option<Evaluation>; 5],
    panic: Option<Box<dyn std::any::Any + Send>>,
    panicked: bool,
}

impl Progress {
    fn claim(&mut self, first: &[usize; 5]) -> Option<usize> {
        while self.next < first.len() {
            let policy = self.next;
            self.next += 1;
            if first[policy] == policy {
                return Some(policy);
            }
        }
        None
    }
}

impl Job {
    fn launch(world: &World, slot: usize) -> Arc<Self> {
        #[cfg(feature = "ai-profile")]
        let _profile = crate::ai_profile::CpuScope::new("plan_launch");
        let world = Arc::new(world.road_forecast_snapshot());
        let choices = choices(&world, slot);
        let forecast = choices
            .iter()
            .any(|p| p.traffic && p.horizon > 0)
            .then(|| super::traffic::Field::new(&world, slot));
        let first: [usize; 5] = std::array::from_fn(|i| {
            choices[..i]
                .iter()
                .position(|p| *p == choices[i])
                .unwrap_or(i)
        });
        let pool = workers::pool();
        let job = Arc::new(Self {
            slot,
            pooled: pool.is_some(),
            choices,
            forecast,
            first,
            longest_safe: AtomicUsize::new(0),
            first_unsafe: std::array::from_fn(|_| AtomicUsize::new(usize::MAX)),
            progress: Mutex::new(Progress {
                unfinished: if choices[0].horizon == 0 {
                    0
                } else {
                    (0..5).filter(|&i| first[i] == i).count()
                },
                ..Default::default()
            }),
            finished: Condvar::new(),
            world,
        });
        if let Some(pool) = pool
            && choices[0].horizon != 0
        {
            pool.submit(&job);
        }
        job
    }

    /// The request was made from exactly this world for this driver.
    fn serves(&self, world: &World, slot: usize) -> bool {
        self.slot == slot
            && self.pooled == workers::pool().is_some()
            && world.same_forecast_inputs(&self.world)
    }

    fn claim(&self) -> Option<usize> {
        if self.choices[0].horizon == 0 {
            return None;
        }
        self.progress.lock().unwrap().claim(&self.first)
    }

    /// Clear-road plans rank the safe prefix before distance. An observed
    /// longer safe prefix rules out a rival that already went off. When
    /// every rival has gone off earlier, even the winner can stop. Tied
    /// prefixes still run through the finish to compare their distances.
    fn road_decided(&self, policy: usize, elapsed: usize, safe: usize) -> bool {
        if safe < elapsed {
            self.first_unsafe[policy].store(safe, Ordering::Relaxed);
            return safe < self.longest_safe.load(Ordering::Relaxed);
        }
        self.longest_safe.fetch_max(safe, Ordering::Relaxed);
        self.first.iter().enumerate().all(|(i, &first)| {
            i != first || i == policy || self.first_unsafe[i].load(Ordering::Relaxed) < safe
        })
    }

    fn evaluate(&self, policy: usize, minimum_safe: usize) -> Evaluation {
        evaluate(
            (*self.world).clone(),
            self.slot,
            self.choices[policy],
            minimum_safe,
            (self.pooled && !self.choices[policy].traffic).then_some((self, policy)),
            self.forecast.as_ref(),
        )
    }

    fn run(&self, policy: usize) {
        let result =
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| self.evaluate(policy, 0)));
        let mut progress = self.progress.lock().unwrap();
        match result {
            Ok(result) => progress.results[policy] = Some(result),
            Err(payload) => {
                progress.panic = Some(payload);
                progress.panicked = true;
            }
        }
        progress.unfinished -= 1;
        if progress.unfinished == 0 {
            self.finished.notify_all();
        }
    }

    #[cfg(not(all(target_arch = "wasm32", target_feature = "atomics")))]
    fn work(&self) {
        while let Some(policy) = self.claim() {
            self.run(policy);
        }
    }

    /// Workers started when the request was made. The caller runs whatever is
    /// still unclaimed and joins the rest, so no forecast outlives the answer.
    #[cfg(not(all(target_arch = "wasm32", target_feature = "atomics")))]
    fn pooled_results(&self) -> [Evaluation; 5] {
        self.work();
        let mut progress = self.progress.lock().unwrap();
        while progress.unfinished > 0 {
            progress = self.finished.wait(progress).unwrap();
        }
        if let Some(payload) = progress.panic.take() {
            drop(progress);
            std::panic::resume_unwind(payload);
        }
        assert!(!progress.panicked, "GR2 forecast worker panicked");
        std::array::from_fn(|i| {
            let first = progress.results[self.first[i]].expect("GR2 forecast result missing");
            if self.first[i] == i {
                first
            } else {
                Evaluation { steps: 0, ..first }
            }
        })
    }

    fn serial_results(&self) -> [Evaluation; 5] {
        let first = self.evaluate(0, 0);
        let mut results = [Evaluation { steps: 0, ..first }; 5];
        results[0] = first;
        let mut best = first.score();
        for i in 1..results.len() {
            if self.first[i] != i {
                results[i] = Evaluation {
                    steps: 0,
                    ..results[self.first[i]]
                };
                continue;
            }
            let result = self.evaluate(i, best.0);
            if result.score() > best {
                best = result.score();
            }
            results[i] = result;
        }
        results
    }

    fn result(&self) -> Policy {
        if self.choices[0].horizon == 0 {
            return self.choices[0];
        }
        let results = if self.pooled {
            self.pooled_results()
        } else {
            self.serial_results()
        };
        let steps: usize = results.iter().map(|r| r.steps).sum();
        debug_assert!(steps <= MAX_STEPS);
        #[cfg(test)]
        STEPS.set(STEPS.get() + steps);
        select(&self.choices, &results)
    }
}

/// Planning requests owned by a world. Derived work only: never saved, and a
/// forecast copy of the world carries none.
#[derive(Clone, Default)]
pub struct Plans {
    /// Requested when the previous tick completed, before anyone could tell
    /// whether the world would still be the same when the next tick starts.
    ahead: Option<Arc<Job>>,
    /// Confirmed against the world at the start of the tick being integrated.
    current: Option<Arc<Job>>,
}
impl std::fmt::Debug for Plans {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Plans")
            .field("ahead", &self.ahead.as_ref().map(|job| job.slot))
            .field("current", &self.current.as_ref().map(|job| job.slot))
            .finish()
    }
}

#[cfg(test)]
thread_local! {
    /// Requests reused from the previous tick, and requests made at tick start.
    static HEAD_STARTS: std::cell::Cell<[usize; 2]> = const { std::cell::Cell::new([0; 2]) };
}

/// The driver whose plan is due in the tick about to be integrated. This reads
/// only the world as it stands between ticks.
fn due(world: &World) -> Option<usize> {
    (0..world.cars.len()).find(|&slot| {
        super::planning_tick(world, slot)
            && world.skills[slot].is_some()
            && !world.waiting(slot)
            && world.cars[slot].state.raw[2] != 2
    })
}

/// Fix the world this tick's plan is made from: the one that exists before any
/// car moves. A request made when the previous tick completed is used only if
/// the world is still bit-identical to the one it read.
pub(super) fn begin_tick(world: &mut World, recorded: bool) {
    let Some(ai) = world.gr2_ai.as_mut() else {
        return;
    };
    let ahead = std::mem::take(&mut ai.plans).ahead;
    let current = (!recorded).then(|| due(world)).flatten().map(|slot| {
        let reused = ahead.filter(|job| job.serves(world, slot));
        #[cfg(feature = "ai-profile")]
        crate::ai_profile::plan_request(reused.is_some());
        #[cfg(test)]
        HEAD_STARTS.set({
            let [reused_count, launched] = HEAD_STARTS.get();
            [
                reused_count + usize::from(reused.is_some()),
                launched + usize::from(reused.is_none()),
            ]
        });
        reused.unwrap_or_else(|| Job::launch(world, slot))
    });
    world.gr2_ai.as_mut().unwrap().plans.current = current;
}

/// Start the next tick's forecasts on the workers now, so they run while the
/// caller presents this tick. Serial planning has nothing to gain from it.
pub(super) fn end_tick(world: &mut World, recorded: bool) {
    let Some(ai) = world.gr2_ai.as_mut() else {
        return;
    };
    ai.plans = Plans::default();
    if recorded || workers::pool().is_none() {
        return;
    }
    if let Some(slot) = due(world) {
        let job = Job::launch(world, slot);
        world.gr2_ai.as_mut().unwrap().plans.ahead = Some(job);
    }
}

/// The plan for a driver whose planning tick this is. A driver that was not
/// due when the tick began (released or reclassified during it) plans from the
/// world as it stands now.
pub(super) fn plan(world: &World, slot: usize) -> Policy {
    let current = world.gr2_ai.as_ref().unwrap().plans.current.as_ref();
    match current.filter(|job| job.slot == slot && job.world.tick == world.tick) {
        Some(job) => job.result(),
        None => choose(world, slot),
    }
}

#[cfg(all(target_arch = "wasm32", target_feature = "atomics"))]
#[path = "browser_workers.rs"]
pub mod workers;

#[cfg(not(all(target_arch = "wasm32", target_feature = "atomics")))]
mod workers {
    use super::*;
    use std::sync::{OnceLock, mpsc};

    pub(super) struct Pool {
        senders: Vec<mpsc::Sender<Arc<Job>>>,
    }
    impl Pool {
        fn new() -> Option<Self> {
            // One worker per candidate: a head start leaves the caller free.
            // On Android big.LITTLE SoCs, cap workers to stay on performance
            // cores rather than spilling stragglers onto efficiency cores.
            let cap = if cfg!(target_os = "android") {
                3
            } else {
                POLICIES.len()
            };
            let count = std::thread::available_parallelism()
                .ok()?
                .get()
                .saturating_sub(1)
                .min(cap);
            if count == 0 {
                return None;
            }
            let mut senders = Vec::new();
            for i in 0..count {
                let (send, receive) = mpsc::channel::<Arc<Job>>();
                std::thread::Builder::new()
                    .name(format!("gr2-forecast-{i}"))
                    .spawn(move || {
                        crate::types::register_frame_thread();
                        while let Ok(job) = receive.recv() {
                            job.work();
                        }
                    })
                    .ok()?;
                senders.push(send);
            }
            Some(Self { senders })
        }
        pub(super) fn submit(&self, job: &Arc<Job>) {
            for sender in &self.senders {
                sender
                    .send(job.clone())
                    .expect("GR2 forecast worker stopped");
            }
        }
    }
    pub(super) fn pool() -> Option<&'static Pool> {
        #[cfg(test)]
        if super::super::optimization_tests::serial() {
            return None;
        }
        static POOL: OnceLock<Option<Pool>> = OnceLock::new();
        POOL.get_or_init(Pool::new).as_ref()
    }
}

pub(super) fn prepare() {
    let _ = workers::pool();
}

fn choices(world: &World, slot: usize) -> [Policy; 5] {
    let guidance = (world.cars.len() > 1)
        .then(|| super::traffic::guide(&world.cars[slot], slot, world, true, true));
    let driver = &world.gr2_ai.as_ref().unwrap().drivers[slot];
    let mut candidates = if let Some(g) = guidance.as_ref().filter(|g| g.active) {
        let horizon = if world.gr2_ai.as_ref().unwrap().planning == super::Planning::Economy {
            ECONOMY_HORIZON
        } else {
            HORIZON
        };
        let holding = g.claiming
            && g.target.is_some()
            && driver.traffic_target == g.target
            && driver.passing_side == g.side;
        let claims = |lane| {
            g.claiming && super::traffic::passing_side(lane, g.opponent_lane, g.side) == g.side
        };
        let make = |pace, lane| Policy {
            horizon,
            pace,
            precise: false,
            lane: Some(lane),
            target: g.target,
            side: super::traffic::passing_side(lane, g.opponent_lane, g.side),
            attack: g.opponent_lane.is_some_and(|line| (lane - line).abs() > 1.),
            defending: g.defending && lane * g.lane > 0.5,
            traffic: true,
            escape: g.blocked,
            claim: claims(lane),
            abandon: holding && !claims(lane),
        };
        [
            make(1., g.lane),
            Policy {
                precise: true,
                // A small early lift can exit faster than overshooting the
                // corner; keep this distinct from the full-speed lane choices.
                ..make(0.95, g.lane)
            },
            make(1., g.alternatives[0]),
            Policy {
                horizon,
                pace: if driver.pace == 0. { 1. } else { driver.pace },
                precise: driver.precise,
                // A committed defence, yield or claim keeps its lane instead
                // of flickering back to the previous plan.
                lane: Some(if g.single_file || g.yielding || g.defending {
                    g.lane
                } else {
                    driver.traffic_lane
                }),
                target: g.target,
                side: if g.target.is_some() && !g.single_file {
                    driver.passing_side
                } else {
                    0.
                },
                attack: driver.traffic_attack && g.target.is_some() && !g.single_file,
                defending: (driver.defending || g.defending) && !g.single_file,
                traffic: true,
                escape: g.blocked,
                claim: holding,
                abandon: false,
            },
            Policy {
                // Always compare carrying speed back onto the reference.
                // Lane proposals may all collapse onto the same narrowing
                // corridor. Use precise steering so this candidate assesses
                // the return instead of losing speed to another wide arc.
                target: None,
                side: 0.,
                attack: false,
                defending: false,
                precise: true,
                claim: false,
                abandon: holding,
                // A leader leaving the inside to a claimant keeps that room;
                // otherwise compare the return, including from a defence.
                ..make(1., if g.yielding { g.lane } else { 0. })
            },
        ]
    } else {
        let mut policies = POLICIES;
        let route = world.gr2_ai.as_ref().unwrap().route_for(slot);
        let car = &world.cars[slot];
        let grip = super::grip::parameters(car);
        let side = world.surface_side();
        let slippery = |p: [f32; 2]| {
            let x = (p[0] / world.drawing.cell).clamp(0., (side - 1) as f32) as usize;
            let z = (p[1] / world.drawing.cell).clamp(0., (side - 1) as f32) as usize;
            let material = world.material[z * side + x];
            // Reserve selection uses observed global water; the native
            // rollouts sample the local racing line at bounded intervals.
            grip.ratio(material, world.tyres[slot].wet, world.wetness) < 0.8
        };
        let p = car.state.vec(0x58);
        let slippery_approach = route.samples.iter().any(|s| {
            let ahead = super::wrap_route_delta(s.distance - driver.progress, route.length);
            (s.crest > 0.1 && (ahead < route.limits[0] * 2. || route.length - ahead < 30.))
                || (ahead < 80. && slippery(s.position))
        });
        let reserve = slippery([p[0], p[2]]) || slippery_approach;
        // On grippy roads compare a modest lift with accurate steering instead
        // of a 40% slowdown using the same long arc that misses a chicane.
        // Ice and launch/landing approaches retain the stronger pace reserve.
        // Keep all five candidates, including the stronger off-road reserve.
        if !reserve {
            // Sustained pedals need an intermediate option between a slight
            // lift and the large reserve used for ice/jumps. All candidates
            // still pass the same native safety forecast.
            policies[2] = (0.9, false);
            policies[4] = (0.85, true);
        }
        // A clear gradual return already checks corner speeds on every native
        // tick and its forward body corridor and scenery at least every fourth
        // tick. Repeating that path construction for five full 1.2 s rollouts
        // causes sustained frame dips while displaced. Compare three planning
        // intervals instead, then refresh from the actual car. Keep the full
        // horizon for traffic, slippery/crest approaches and obstructed or
        // ordinary driving.
        // Being on the grass is an expected part of recovery, not an icy road
        // approach. Retain its cautious candidate without restoring long rolls.
        // An off-line launch can fall outside authored crest samples. Hold
        // the committed policy in the air instead of letting a short rollout
        // choose a new steering mode before seeing the landing. The live
        // controller still runs each tick, and planning resumes on tyre contact.
        let grounded = (0..4).any(|i| car.state.get(0xa4 + 4 * i) > 1e-5);
        let recovering = driver.consistency.cooling_down(world.tick);
        let hold = recovering && !grounded && !slippery_approach;
        // Keep holding even while the airborne car crosses the reference line;
        // that crossing does not restore tyre authority or end the landing.
        let clear_return = recovering
            && !hold
            && !slippery_approach
            && super::merge::proposal(car, slot, world).is_some();
        let horizon = if hold {
            0
        } else if clear_return {
            3 * super::planning_interval(world)
        } else {
            HORIZON
        };
        policies.map(|(pace, precise)| Policy {
            horizon,
            pace: if hold {
                if driver.pace == 0. { 1. } else { driver.pace }
            } else {
                pace
            },
            precise: if hold { driver.precise } else { precise },
            lane: guidance.as_ref().map(|g| g.lane),
            target: guidance.as_ref().and_then(|g| g.target),
            side: guidance.as_ref().map_or(0., |g| g.side),
            attack: false,
            defending: guidance.as_ref().is_some_and(|g| g.defending),
            traffic: false,
            escape: false,
            claim: false,
            abandon: false,
        })
    };
    if world.cars.len() > 1 && world.gr2_ai.as_ref().unwrap().planning == super::Planning::Economy {
        // Retain the fast, precise/committed and reserve/reference policies.
        // Solo sessions keep every Full candidate and its original horizon.
        for candidate in &mut candidates {
            candidate.horizon = candidate.horizon.min(ECONOMY_HORIZON);
        }
        candidates[1] = candidates[0];
        candidates[2] = candidates[0];
    }
    candidates
}

fn select(choices: &[Policy; 5], results: &[Evaluation; 5]) -> Policy {
    let mut selected = 0;
    for i in 1..choices.len() {
        if if choices[0].traffic {
            results[i].distance > results[selected].distance
        } else {
            results[i].score() > results[selected].score()
        } {
            selected = i;
        }
    }
    choices[selected]
}

/// Plan from the given world and wait for the answer.
pub(super) fn choose(world: &World, slot: usize) -> Policy {
    Job::launch(world, slot).result()
}

pub(super) fn inspect(world: &World, slot: usize) -> serde_json::Value {
    let choices = choices(world, slot);
    let forecast = choices
        .iter()
        .any(|p| p.traffic)
        .then(|| super::traffic::Field::new(world, slot));
    serde_json::json!({"tick":world.tick,"slot":slot,"guidance":format!("{:?}",super::traffic::guide(&world.cars[slot],slot,world,true,true)),"choices":choices.iter().map(|&p|{let r=evaluate(world.road_forecast_snapshot(),slot,p,0,None,forecast.as_ref());serde_json::json!({"pace":p.pace,"precise":p.precise,"lane":p.lane,"target":p.target,"traffic":p.traffic,"horizon_ticks":p.horizon,"steps":r.steps,"safe_ticks":r.safe_ticks,"score":r.distance})}).collect::<Vec<_>>()})
}

#[cfg(test)]
pub(super) fn assert_serial_equivalence(world: &World, slot: usize) {
    let choices = choices(world, slot);
    let forecast = choices
        .iter()
        .any(|p| p.traffic)
        .then(|| super::traffic::Field::new(world, slot));
    let mut best = 0;
    let mut results = [Evaluation {
        safe_ticks: 0,
        distance: f32::NEG_INFINITY,
        steps: 0,
    }; 5];
    for (i, &choice) in choices.iter().enumerate() {
        let full = evaluate(world.clone(), slot, choice, best, None, forecast.as_ref());
        let light = evaluate(
            world.road_forecast_snapshot(),
            slot,
            choice,
            best,
            None,
            forecast.as_ref(),
        );
        assert_eq!(full, light, "light snapshot changed the forecast");
        results[i] = full;
        best = best.max(full.safe_ticks);
    }
    assert_eq!(choose(world, slot), select(&choices, &results));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn add_leading_car(world: &mut World) {
        let ai = world.gr2_ai.as_ref().unwrap();
        let tangent = ai.route.samples[ai.drivers[0].segment].tangent;
        world.cars[1] = world.cars[0].clone();
        let mut p = world.cars[1].state.vec(0x58);
        p[0] += tangent[0] * 3.;
        p[2] += tangent[1] * 3.;
        world.cars[1].state.set_vec(0x58, p);
        world.start_grid = None;
    }

    /// Requests reused from the previous tick and requests made at tick start.
    fn head_starts(f: impl FnOnce()) -> [usize; 2] {
        let before = HEAD_STARTS.get();
        f();
        let after = HEAD_STARTS.get();
        [after[0] - before[0], after[1] - before[1]]
    }

    fn drop_plans(world: &mut World) {
        world.gr2_ai.as_mut().unwrap().plans = Plans::default();
    }

    #[test]
    fn head_start_plans_match_a_world_that_never_had_one() {
        use super::super::optimization_tests::{cadwell, capture};
        use crate::physics::{persistence, recovery, step};
        if workers::pool().is_none() {
            return;
        }
        let keys = vec![[false; 4]; 24];
        let mut live = cadwell();
        let mut restored = live.clone();
        let mut serial = live.clone();
        // Every driver plans at least once.
        let ticks = 30;
        let mut reused = [0; 2];
        let mut fresh = [0; 2];
        for tick in 0..ticks {
            // The session's stall monitor runs between ticks and moves on most
            // of them. It is not a driving input and must not cost the head start.
            recovery::stalled_ai(&mut live);
            recovery::stalled_ai(&mut restored);
            recovery::stalled_ai(&mut serial);
            let counts = head_starts(|| step::advance(&mut live, &keys).unwrap());
            reused = [reused[0] + counts[0], reused[1] + counts[1]];
            // A world restored from saved state has no request in progress;
            // dropping the request stands in for a restore between them.
            if tick % 8 == 0 {
                restored = persistence::restore_binary(&restored, restored.fields()).unwrap();
            }
            drop_plans(&mut restored);
            let counts = head_starts(|| step::advance(&mut restored, &keys).unwrap());
            fresh = [fresh[0] + counts[0], fresh[1] + counts[1]];
            capture(false, || step::advance(&mut serial, &keys).unwrap());
            crate::assert_same_fields!(live, restored, "tick {tick}");
            crate::assert_same_fields!(live, serial, "serial, tick {tick}");
        }
        // Every tick plans one of 24 drivers; only the first has no head start.
        assert_eq!(reused, [ticks - 1, 1]);
        assert_eq!(fresh, [0, ticks]);
    }

    #[test]
    fn a_world_changed_between_ticks_discards_its_head_start() {
        use super::super::optimization_tests::cadwell;
        use crate::physics::step;
        if workers::pool().is_none() {
            return;
        }
        let keys = vec![[false; 4]; 24];
        let mut world = cadwell();
        step::advance(&mut world, &keys).unwrap();
        let planning = due(&world).unwrap();
        assert_eq!(world.acceleration[0].to_bits(), 0);
        type Change = fn(&mut World, usize);
        let changes: [(&str, bool, Change); 7] = [
            ("nothing", true, |_, _| {}),
            ("stall monitor", true, |w, _| {
                w.recovery.cars[3].ai_stuck = Some(crate::physics::recovery::AiStuck {
                    position: [1., 2., 3.],
                    since: w.tick,
                });
            }),
            ("another car's position", false, |w, due| {
                let other = (due + 1) % 24;
                let mut p = w.cars[other].state.vec(0x58);
                p[0] += 0.25;
                w.cars[other].state.set_vec(0x58, p);
            }),
            ("driver state", false, |w, due| {
                w.gr2_ai.as_mut().unwrap().drivers[due].traffic_lane += 0.5;
            }),
            ("signed zero", false, |w, _| w.acceleration[0] = -0.),
            ("lap context", false, |w, _| w.leader_lap += 1),
            ("ground material", false, |w, _| {
                let cell = w.material.len() / 2;
                w.material[cell] = if w.material[cell] == 2 { 15 } else { 2 };
            }),
        ];
        for (name, keeps, change) in changes {
            let mut changed = world.clone();
            change(&mut changed, planning);
            let mut fresh = changed.clone();
            drop_plans(&mut fresh);
            let counts = head_starts(|| step::advance(&mut changed, &keys).unwrap());
            assert_eq!(counts, if keeps { [1, 0] } else { [0, 1] }, "{name}");
            step::advance(&mut fresh, &keys).unwrap();
            crate::assert_same_fields!(changed, fresh, "{name}");
        }
    }

    #[test]
    fn recorded_decisions_request_no_plans() {
        use super::super::optimization_tests::cadwell;
        use crate::physics::step;
        let keys = vec![[false; 4]; 24];
        let mut world = cadwell();
        let mut replay = world.clone();
        for _ in 0..3 {
            let events = step::advance_observed(&mut world, &keys, None).unwrap();
            let counts = head_starts(|| {
                step::advance_observed(&mut replay, &keys, Some(&events.decisions)).unwrap();
            });
            assert_eq!(counts, [0, 0]);
            let plans = &replay.gr2_ai.as_ref().unwrap().plans;
            assert!(plans.ahead.is_none() && plans.current.is_none());
            crate::assert_same_fields!(world, replay);
        }
    }

    #[test]
    fn economy_spreads_multicar_forecasts_across_fixed_ticks() {
        use crate::physics::gr2_ai::{Planning, planning_interval, planning_tick};
        // The schedule reads only the roster size, planning mode and tick.
        let solo = recovery_world(600, 1);
        for count in [1, 2, 9, 24] {
            let mut world = solo.clone();
            world.cars.resize(count, solo.cars[0].clone());
            for planning in [Planning::Full, Planning::Economy] {
                world.gr2_ai.as_mut().unwrap().planning = planning;
                let spread = planning == Planning::Economy && count > 1;
                let interval = planning_interval(&world);
                assert_eq!(interval, 12.max(count) * if spread { 2 } else { 1 });
                let mut calls = vec![0; count];
                let mut previous = 0;
                for tick in 0..interval * 4 {
                    world.tick = tick as u64;
                    let mut current = 0;
                    for (slot, calls) in calls.iter_mut().enumerate() {
                        if planning_tick(&world, slot) {
                            *calls += 1;
                            current += 1;
                        }
                    }
                    assert!(current <= 1);
                    if spread {
                        assert!(current + previous <= 1);
                    }
                    previous = current;
                }
                assert_eq!(calls, vec![4; count]);
            }
        }
    }

    #[test]
    fn economy_bounds_multicar_forecasts_and_preserves_solo_worlds() {
        use crate::physics::{gr2_ai::Planning, step};
        for count in [2, 8, 24] {
            let mut traffic = recovery_world(900, count);
            let ai = traffic.gr2_ai.as_mut().unwrap();
            ai.planning = Planning::Economy;
            add_leading_car(&mut traffic);
            assert!(
                choices(&traffic, 0)
                    .iter()
                    .all(|p| p.traffic && p.horizon == ECONOMY_HORIZON)
            );
            assert!(
                count_steps(|| {
                    choose(&traffic, 0);
                }) <= 2 * ECONOMY_HORIZON * 3
            );
            assert_serial_equivalence(&traffic, 0);
        }
        let mut clear = recovery_world(600, 2);
        clear.cars[1].state.set_vec(0x58, [10000., 20., 10000.]);
        clear.gr2_ai.as_mut().unwrap().planning = Planning::Economy;
        let candidates = choices(&clear, 0);
        assert!(
            candidates
                .iter()
                .all(|p| !p.traffic && p.horizon <= ECONOMY_HORIZON)
        );
        assert!(
            count_steps(|| {
                choose(&clear, 0);
            }) <= ECONOMY_HORIZON * 3
        );
        assert_serial_equivalence(&clear, 0);
        let mut full = recovery_world(600, 1);
        let mut economy = full.clone();
        economy.gr2_ai.as_mut().unwrap().planning = Planning::Economy;
        for i in 0..500 {
            assert_eq!(choices(&full, 0), choices(&economy, 0));
            step::advance(&mut full, &[[false; 4]]).unwrap();
            step::advance(&mut economy, &[[false; 4]]).unwrap();
            assert_eq!(full.cars, economy.cars);
            assert_eq!(
                full.gr2_ai.as_ref().unwrap().state_bytes(),
                economy.gr2_ai.as_ref().unwrap().state_bytes()
            );
            if i % 25 == 0 {
                let mut comparison = economy.clone();
                comparison.gr2_ai.as_mut().unwrap().planning = Planning::Full;
                crate::assert_same_fields!(full, comparison);
            }
        }
    }

    fn recovery_world(tick: u64, count: usize) -> World {
        use crate::{
            assets::{car, track::Track},
            physics::{ai_module, gr2_ai::Context, world::Participant},
        };
        let skill = 100;
        thread_local! {
            // This dry fixture uses the same track and car for every grid size.
            // Fit its route once, before advancing any drivers.
            static FITTED: std::cell::OnceCell<Context> = const { std::cell::OnceCell::new() };
            static SELECTED: std::cell::RefCell<std::collections::HashMap<(usize, u8), World>> =
                Default::default();
        }
        let selected = SELECTED.with_borrow(|cache| cache.get(&(count, skill)).cloned());
        let mut w = selected.unwrap_or_else(|| {
            let track = Track::decode(include_bytes!(
                "../../../../../assets/tracks/RR/Mandalika.track"
            ))
            .unwrap();
            let car = car::decode_pack(include_bytes!(
                "../../../../../assets/cars/RR/ReverseRally.car"
            ))
            .unwrap()
            .remove(1);
            let participants: Vec<_> = (0..count)
                .map(|i| Participant {
                    id: crate::physics::world::IDS[i].into(),
                    car: car.clone(),
                    skill: Some(skill),
                })
                .collect();
            let mut w = World::construct(
                &track,
                &participants,
                0,
                Default::default(),
                0,
                None,
                count > 6,
            )
            .unwrap();
            let mut ai = FITTED.with(|fitted| {
                fitted
                    .get_or_init(|| {
                        ai_module::select(&mut w, &track, ai_module::AiModule::Gr2).unwrap();
                        w.gr2_ai.take().unwrap()
                    })
                    .clone()
            });
            assert!(ai.pits.is_empty());
            ai.drivers.resize_with(count, Default::default);
            ai.other_routes.resize(count - 1, ai.route.clone());
            w.gr2_ai = Some(ai);
            SELECTED.with_borrow_mut(|cache| cache.insert((count, skill), w.clone()));
            w
        });
        w.tick = tick;
        w
    }

    #[test]
    fn all_traffic_prefers_progress_and_exit_speed_while_solo_keeps_road_priority() {
        let mut choices = [Policy {
            horizon: HORIZON,
            pace: 1.,
            precise: false,
            lane: Some(0.),
            target: Some(1),
            side: 1.,
            attack: true,
            defending: false,
            traffic: true,
            escape: false,
            claim: false,
            abandon: false,
        }; 5];
        choices[1].lane = Some(3.);
        let mut results = [Evaluation {
            safe_ticks: HORIZON,
            distance: 0.,
            steps: HORIZON,
        }; 5];
        results[1] = Evaluation {
            safe_ticks: 30,
            distance: 5.,
            steps: HORIZON,
        };
        assert_eq!(
            select(&choices, &results).lane,
            Some(3.),
            "Moving with a finite risk cost must beat waiting safely"
        );
        results[1].distance = -1.;
        assert_eq!(
            select(&choices, &results).lane,
            Some(0.),
            "Contact and excursions still count against an attempt"
        );
        results[1].distance = 5.;
        for p in &mut choices {
            p.traffic = false;
            p.escape = false;
        }
        assert_eq!(
            select(&choices, &results).lane,
            Some(0.),
            "Unobstructed solo driving keeps its established safety and pace policy"
        );
        results[1].safe_ticks = HORIZON;
        choices[1].pace = 0.95;
        assert_eq!(
            select(&choices, &results).lane,
            Some(3.),
            "Compare actual progress even when the first solo plan is safe; a lower nominal pace can exit the corner faster"
        );
    }
}
