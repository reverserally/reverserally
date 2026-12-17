//! Brief, independently scheduled GR2 driving errors. Randomness belongs to the
//! driver, never the shared physics RNG or speculative planner worlds.
use super::{Driver, pit, track_position, wrap_route_delta};
use crate::physics::{
    records::Vehicle,
    state_bytes::{Reader, Writer},
    world::World,
};
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};

const MIN_COOLDOWN: u64 = 300;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Mistake {
    #[default]
    None,
    LateBraking,
    LateTurnIn,
    CornerSpeed,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct State {
    pub rating: u8,
    rng: u64,
    next_allowed: u64,
    retry_at: u64,
    corner: bool,
    throttle_ticks: u8,
    pending: Mistake,
    mistake: Mistake,
    until: u64,
    severity: f32,
}

impl Default for State {
    fn default() -> Self {
        Self {
            rating: 10,
            rng: 0,
            next_allowed: 0,
            retry_at: 0,
            corner: false,
            throttle_ticks: 0,
            pending: Mistake::None,
            mistake: Mistake::None,
            until: 0,
            severity: 0.,
        }
    }
}

impl State {
    pub fn new(rating: u8, seed: u64, slot: usize) -> Result<Self> {
        ensure!(rating <= 10, "AI consistency must be 0..10");
        if rating == 10 {
            return Ok(Self::default());
        }
        let mut state = Self {
            rating,
            rng: seed ^ 0xa0761d6478bd642f ^ (slot as u64).wrapping_mul(0xe7037ed1a0b428db),
            ..Self::default()
        };
        state.next_allowed = 200 + state.sample(401);
        Ok(state)
    }

    fn sample(&mut self, bound: u64) -> u64 {
        loop {
            self.rng = self.rng.wrapping_add(0x9e3779b97f4a7c15);
            let mut value = self.rng;
            value = (value ^ (value >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
            value = (value ^ (value >> 27)).wrapping_mul(0x94d049bb133111eb);
            value ^= value >> 31;
            if value >= bound.wrapping_neg() % bound {
                return value % bound;
            }
        }
    }

    pub fn active(&self, tick: u64) -> Mistake {
        if tick < self.until {
            self.mistake
        } else {
            Mistake::None
        }
    }

    pub(crate) fn interrupt(&mut self, tick: u64) {
        if self.rating == 10 {
            return;
        }
        self.throttle_ticks = 0;
        self.pending = Mistake::None;
        self.mistake = Mistake::None;
        self.until = 0;
        self.severity = 0.;
        self.next_allowed = self.next_allowed.max(tick.saturating_add(MIN_COOLDOWN));
    }

    /// No active or pending lapse while error scheduling is cooling down.
    /// Perfect-consistency drivers never enter this recovery planning mode.
    pub(super) fn cooling_down(&self, tick: u64) -> bool {
        self.rating < 10
            && tick < self.next_allowed
            && self.pending == Mistake::None
            && self.active(tick) == Mistake::None
    }

    fn update(&mut self, tick: u64, eligible: bool, corner: bool) {
        if self.rating == 10 {
            return;
        }
        if !eligible {
            self.interrupt(tick);
            self.corner = corner;
            return;
        }
        if self.active(tick) == Mistake::None {
            self.mistake = Mistake::None;
            self.until = 0;
            self.severity = 0.;
        }
        if tick >= self.next_allowed && self.pending == Mistake::None {
            self.pending = match self.sample(3) {
                0 => Mistake::LateBraking,
                1 => Mistake::LateTurnIn,
                _ => Mistake::CornerSpeed,
            };
        }
        let opportunity = corner && (!self.corner || tick >= self.retry_at);
        self.corner = corner;
        if !opportunity || tick < self.next_allowed || self.pending == Mistake::LateBraking {
            return;
        }
        // Lower consistency retries sooner, but never rolls every tick in a bend.
        self.retry_at = tick.saturating_add(250 + u64::from(self.rating) * 50);
        self.next_allowed = tick.saturating_add(100 + u64::from(self.rating) * 10);
        if self.sample(100) >= u64::from(10 - self.rating) * 8 {
            return;
        }
        self.start(tick, self.pending);
    }

    /// Observe ordinary controls, before the mistake override. Only the initial
    /// throttle release can start a delayed lift; never restart acceleration
    /// after the driver has already begun slowing down. Forecasts do not call this.
    pub(super) fn late_braking(&mut self, tick: u64, eligible: bool, demand: bool, action: i32) {
        if self.rating == 10 {
            return;
        }
        // Short throttle pulses while modulating an ongoing slowdown are not
        // a fresh approach. Require 0.30 seconds of continuous acceleration.
        let lifting = self.throttle_ticks >= 30 && action != 100;
        self.throttle_ticks = if eligible && action == 100 {
            self.throttle_ticks.saturating_add(1).min(30)
        } else {
            0
        };
        if !eligible
            || !demand
            || !lifting
            || tick < self.next_allowed
            || self.pending != Mistake::LateBraking
        {
            return;
        }
        self.next_allowed = tick.saturating_add(100 + u64::from(self.rating) * 10);
        if self.sample(100) < u64::from(10 - self.rating) * 8 {
            self.start(tick, Mistake::LateBraking);
        }
    }

    fn start(&mut self, tick: u64, mistake: Mistake) {
        self.pending = Mistake::None;
        self.mistake = mistake;
        // One continuous severity draw per committed event. The same quantile
        // becomes milder as consistency rises; rare large lapses remain possible.
        let quantile = (self.sample(10_000) + 1) as f32 / 10_000.;
        self.severity = quantile.powi(i32::from(self.rating) + 1).max(1e-6);
        let duration = self.duration_ticks();
        self.until = tick.saturating_add(duration);
        self.next_allowed = self
            .until
            .saturating_add(MIN_COOLDOWN + u64::from(self.rating) * 120 + self.sample(301));
    }

    fn duration_ticks(&self) -> u64 {
        match self.mistake {
            Mistake::LateBraking => 15 + (150. * self.severity.powi(2)) as u64,
            Mistake::LateTurnIn => 10 + (35. * self.severity) as u64,
            Mistake::CornerSpeed => 50 + (200. * self.severity) as u64,
            Mistake::None => 0,
        }
    }

    fn speed_excess(&self) -> f32 {
        0.05 + 0.60 * self.severity
    }

    pub(super) fn corner_speed2(&self, tick: u64, speed2: f32) -> f32 {
        if self.active(tick) == Mistake::CornerSpeed {
            speed2 * (1. + self.speed_excess()).powi(2)
        } else {
            speed2
        }
    }

    /// Slightly underestimate how far ahead to aim, without disabling steering
    /// or its yaw/lateral-error feedback. Blend back over the final 0.1 seconds
    /// rather than abruptly switching from a missed turn to a recovery command.
    pub(super) fn turn_in_lookahead(&self, tick: u64, speed: f32, lookahead: f32) -> f32 {
        if self.active(tick) != Mistake::LateTurnIn {
            return lookahead;
        }
        let delay = 0.02 + 0.08 * self.severity;
        let fade = ((self.until - tick) as f32 / 10.).min(1.);
        lookahead - (speed * delay).min(lookahead * (0.05 + 0.10 * self.severity)) * fade
    }

    pub(super) fn controls(&self, tick: u64, action: i32, steering: f32) -> (i32, f32) {
        match self.active(tick) {
            Mistake::LateBraking => (100, steering),
            _ => (action, steering),
        }
    }

    pub(super) fn validate(&self) -> Result<()> {
        ensure!(
            self.rating <= 10
                && self.throttle_ticks <= 30
                && (self.pending == Mistake::None || self.mistake == Mistake::None)
                && self.severity.is_finite()
                && (0. ..=1.).contains(&self.severity)
                && (self.mistake == Mistake::None) == (self.until == 0)
                && (self.mistake == Mistake::None) == (self.severity == 0.)
                && (self.until == 0
                    || self.next_allowed >= self.until.saturating_add(MIN_COOLDOWN))
                && (self.rating != 10 || *self == Self::default()),
            "Invalid GR2 consistency state"
        );
        Ok(())
    }

    pub(super) fn write(&self, w: &mut Writer) {
        w.0.push(self.rating);
        w.u64(self.rng);
        w.u64(self.next_allowed);
        w.u64(self.retry_at);
        w.bool(self.corner);
        w.0.push(self.throttle_ticks);
        w.usize(self.pending as usize);
        w.usize(self.mistake as usize);
        w.u64(self.until);
        w.f32(self.severity);
    }

    pub(super) fn read(r: &mut Reader<'_>) -> Result<Self> {
        let [rating] = r.bytes()?;
        let rng = r.u64()?;
        let next_allowed = r.u64()?;
        let retry_at = r.u64()?;
        let corner = r.bool()?;
        let [throttle_ticks] = r.bytes()?;
        let pending = match r.usize()? {
            0 => Mistake::None,
            1 => Mistake::LateBraking,
            2 => Mistake::LateTurnIn,
            3 => Mistake::CornerSpeed,
            _ => anyhow::bail!("Invalid pending GR2 mistake"),
        };
        let mistake = match r.usize()? {
            0 => Mistake::None,
            1 => Mistake::LateBraking,
            2 => Mistake::LateTurnIn,
            3 => Mistake::CornerSpeed,
            _ => anyhow::bail!("Invalid GR2 mistake"),
        };
        let state = Self {
            rating,
            rng,
            next_allowed,
            retry_at,
            corner,
            throttle_ticks,
            pending,
            mistake,
            until: r.u64()?,
            severity: r.f32()?,
        };
        state.validate()?;
        Ok(state)
    }
}

/// Demand must come from a corner still ahead of the car: at least 6 m/s
/// and 25% of the current speed to lose, with throttle release already due. A slow
/// technical bend, distant future corner, or apex correction does not qualify.
pub(super) fn slowdown_approach(
    speed: f32,
    distance: f32,
    corner_speed: impl FnOnce() -> f32,
) -> bool {
    distance > speed * 0.1
        && distance < speed * 1.5
        && speed - corner_speed() >= 6_f32.max(speed * 0.25)
}

/// The launch roster carries consistency for every driver, but only GR2 AI
/// drivers own error state. GR1 and human controls are entirely unaffected.
pub fn configure(world: &mut World, ratings: &[u8], seed: u64) -> Result<()> {
    ensure!(
        ratings.len() == world.cars.len() && ratings.iter().all(|r| *r <= 10),
        "Invalid AI consistency roster"
    );
    if let Some(ai) = &mut world.gr2_ai {
        for (slot, &rating) in ratings.iter().enumerate() {
            ai.drivers[slot].consistency = State::new(
                if world.skills[slot].is_some() {
                    rating
                } else {
                    10
                },
                seed,
                slot,
            )?;
        }
    }
    Ok(())
}

/// Called once by the live controller, before planning. Forecasts only read
/// the resulting event and its deadline; they never schedule new mistakes.
pub(super) fn prepare(v: &Vehicle, slot: usize, world: &mut World) -> bool {
    let ai = world.gr2_ai.as_ref().unwrap();
    if ai.drivers[slot].consistency.rating == 10 {
        return false;
    }
    let route = ai.route_for(slot);
    let mut position = Driver {
        initialized: ai.drivers[slot].initialized,
        segment: ai.drivers[slot].segment,
        progress: ai.drivers[slot].progress,
        ..Driver::default()
    };
    track_position(v, route, &mut position);
    let velocity = v.state.vec(0x64);
    let speed = velocity[0].hypot(velocity[2]);
    let forward = v.basis(2);
    let sample = &route.samples[position.segment];
    let recovery = &world.recovery.cars[slot];
    let eligible = speed > 6.
        && velocity[0] * forward[0] + velocity[2] * forward[2] > speed * 0.7
        // A committed lapse lasts through running wide; otherwise the onset
        // of its intended consequence cancels it before the body can leave.
        && (position.lateral_error.abs() < sample.clearance
            || ai.drivers[slot].consistency.active(world.tick) != Mistake::None)
        && !world.recovery.limited(slot, world.tick)
        && !recovery.ghost
        && recovery
            .ai_stuck
            .as_ref()
            .is_none_or(|monitor| world.tick.saturating_sub(monitor.since) < 100)
        && !world.waiting(slot)
        && v.state.raw[2] != 2
        && ai.drivers[slot].pit.phase == pit::Phase::Racing;
    let corner = route.samples.iter().any(|s| {
        wrap_route_delta(s.distance - position.progress, route.length) < (speed * 0.6).max(4.)
            && s.curvature.abs() > 0.015
            && s.crest < 0.1
    });
    world.gr2_ai.as_mut().unwrap().drivers[slot]
        .consistency
        .update(world.tick, eligible, corner);
    eligible
}

#[cfg(test)]
mod tests {
    use super::*;

    fn aragon() -> World {
        use crate::{
            assets::{car, track::Track},
            physics::{ai_module, world::Participant},
        };
        let track = Track::decode(include_bytes!(
            "../../../../../assets/tracks/RR/Aragon.track"
        ))
        .unwrap();
        let car = car::decode_pack(include_bytes!(
            "../../../../../assets/cars/RR/ReverseRally.car"
        ))
        .unwrap()
        .remove(1);
        let mut world = World::construct(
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
        ai_module::select(&mut world, &track, ai_module::AiModule::Gr2).unwrap();
        world
    }

    #[test]
    fn consistency_live_braking_onset_replays_and_reduces_deceleration() {
        let mut clean = aragon();
        let mut throttle_ticks = 0;
        for _ in 0..3_000 {
            let approach = clean.clone();
            let clean_event =
                crate::physics::step::advance_observed(&mut clean, &[[false; 4]], None).unwrap();
            let action = clean_event.decisions[0].as_ref().unwrap().action;
            let initial_lift = throttle_ticks >= 30 && action == 1;
            throttle_ticks = if action == 100 { throttle_ticks + 1 } else { 0 };
            if !initial_lift || approach.tick < 200 {
                continue;
            }
            // Isolate an eligible lift-off opportunity from unrelated random
            // errors/cooldowns. The clean branch supplied the actual preceding
            // throttle streak and the coast request; no control is invented.
            let mut before = approach;
            // Seed 73 accepts this isolated opportunity; seed 0's first
            // chance draw rejects it (the live scheduler also draws its type).
            configure(&mut before, &[0], 73).unwrap();
            let state = &mut before.gr2_ai.as_mut().unwrap().drivers[0].consistency;
            state.throttle_ticks = 30;
            state.next_allowed = 0;
            state.pending = Mistake::LateBraking;
            state.corner = true;
            state.retry_at = u64::MAX;
            let mut world = before.clone();
            let events =
                crate::physics::step::advance_observed(&mut world, &[[false; 4]], None).unwrap();
            if world.gr2_ai.as_ref().unwrap().drivers[0]
                .consistency
                .active(world.tick - 1)
                != Mistake::LateBraking
            {
                continue;
            }
            assert_eq!(events.decisions[0].as_ref().unwrap().action, 100);
            assert_eq!(clean_event.decisions[0].as_ref().unwrap().action, 1);
            let speed = |w: &World| {
                let v = w.cars[0].state.vec(0x64);
                v[0].hypot(v[2])
            };
            assert!(speed(&before) > 25., "A real fast approach must qualify");
            assert!(
                speed(&world) > speed(&clean) + 0.01,
                "The first error tick must actually delay braking"
            );
            let snapshot = before.fields();
            let mut replay =
                crate::physics::persistence::restore_binary(&before, snapshot).unwrap();
            crate::physics::step::advance_observed(
                &mut replay,
                &[[false; 4]],
                Some(&events.decisions),
            )
            .unwrap();
            crate::assert_same_fields!(world, replay);
            let mut resumed =
                crate::physics::persistence::restore_binary(&world, world.fields()).unwrap();
            super::super::assert_planner_isolated(&world, 0);
            for _ in 0..10 {
                crate::physics::step::advance(&mut world, &[[false; 4]]).unwrap();
                crate::physics::step::advance(&mut resumed, &[[false; 4]]).unwrap();
                crate::assert_same_fields!(world, resumed);
            }
            return;
        }
        panic!("No late-braking event on the real Aragon approach");
    }

    #[test]
    fn consistency_changes_gr2_controls_and_preserves_recovery_and_planner_state() {
        use crate::physics::recovery;
        let mut world = aragon();
        world.tick = 2_000;
        let route = world.gr2_ai.as_ref().unwrap().route.clone();
        let mut seen = [false; 3];
        let mut corner_world = None;
        for sample in route.samples.iter().step_by(8) {
            if sample.curvature.abs() < 0.015 {
                continue;
            }
            let mut w = world.clone();
            let mut v = w.cars[0].clone();
            let [x, z] = sample.position;
            let [tx, tz] = sample.tangent;
            let y = w.heightmap.height([x, 0., z], false) + v.param(0x14);
            v.state.set_vec(0x58, [x, y, z]);
            // Deliberately exceed the corner target, including pedal hysteresis,
            // so the late-braking override is tested against actual braking.
            v.state.set_vec(0x64, [tx * 30., 0., tz * 30.]);
            v.state.set_vec(0x7c, [tz, 0., -tx]);
            v.state.set_vec(0x88, [0., 1., 0.]);
            v.state.set_vec(0x94, [tx, 0., tz]);
            w.cars[0] = v.clone();
            let mut clean = w.clone();
            let controls =
                super::super::decide_racing(&mut v.clone(), 0, &mut clean, 1., false).unwrap();
            let speed = clean.gr2_ai.as_ref().unwrap().drivers[0].target_speed;
            for (index, kind) in [
                Mistake::LateBraking,
                Mistake::LateTurnIn,
                Mistake::CornerSpeed,
            ]
            .into_iter()
            .enumerate()
            {
                let mut faulty = w.clone();
                let state = &mut faulty.gr2_ai.as_mut().unwrap().drivers[0].consistency;
                *state = State::new(0, 99, 0).unwrap();
                state.mistake = kind;
                state.until = w.tick + 100;
                state.next_allowed = w.tick + 1_000;
                state.severity = 1.;
                let before = state.clone();
                let output =
                    super::super::decide_racing(&mut v.clone(), 0, &mut faulty, 1., false).unwrap();
                seen[index] |= match kind {
                    Mistake::LateBraking => controls.0 == 0 && output.0 == 100,
                    Mistake::LateTurnIn => {
                        faulty.gr2_ai.as_ref().unwrap().drivers[0].target
                            != clean.gr2_ai.as_ref().unwrap().drivers[0].target
                            && output.1 != 0.
                    }
                    Mistake::CornerSpeed => {
                        faulty.gr2_ai.as_ref().unwrap().drivers[0].target_speed > speed + 0.1
                    }
                    Mistake::None => unreachable!(),
                };
                assert_eq!(
                    faulty.gr2_ai.as_ref().unwrap().drivers[0].consistency,
                    before
                );
                assert_eq!(faulty.rng.cursor, w.rng.cursor);
            }
            corner_world = Some(w);
            if seen.iter().all(|s| *s) {
                break;
            }
        }
        assert_eq!(
            seen, [true; 3],
            "Each error must change actual GR2 controls, steering target or target speed"
        );
        let mut world = corner_world.unwrap();
        configure(&mut world, &[0], 99).unwrap();
        let mut triggered = false;
        for tick in 2_000..12_000 {
            world.tick = tick;
            // The stall detector continuously monitors healthy moving cars;
            // an expired recovery deadline must not disable errors forever.
            world.recovery.cars[0].until = Some(1_000);
            world.recovery.cars[0].ai_stuck = Some(recovery::AiStuck {
                position: world.cars[0].state.vec(0x58),
                since: tick,
            });
            prepare(&world.cars[0].clone(), 0, &mut world);
            if world.gr2_ai.as_ref().unwrap().drivers[0]
                .consistency
                .active(tick)
                != Mistake::None
            {
                triggered = true;
                break;
            }
        }
        assert!(triggered, "Live corner detection must schedule mistakes");
        super::super::assert_planner_isolated(&world, 0);
        let snapshot = world.fields();
        let restored =
            crate::physics::persistence::restore_binary(&world, snapshot.clone()).unwrap();
        assert_eq!(restored.fields(), snapshot);
        // Running wide must not cancel a committed lapse; an already wide
        // driver still cannot start a new one. Pit/recovery overrides remain below.
        let mut wide = restored.clone();
        let p = wide.cars[0].state.vec(0x58);
        let right = wide.cars[0].basis(0);
        wide.cars[0].state.set_vec(
            0x58,
            [p[0] + right[0] * 1000., p[1], p[2] + right[2] * 1000.],
        );
        let active = wide.gr2_ai.as_ref().unwrap().drivers[0]
            .consistency
            .active(wide.tick);
        prepare(&wide.cars[0].clone(), 0, &mut wide);
        assert_eq!(
            wide.gr2_ai.as_ref().unwrap().drivers[0]
                .consistency
                .active(wide.tick),
            active
        );
        wide.gr2_ai.as_mut().unwrap().drivers[0].consistency = State::new(0, 99, 0).unwrap();
        prepare(&wide.cars[0].clone(), 0, &mut wide);
        assert_eq!(
            wide.gr2_ai.as_ref().unwrap().drivers[0]
                .consistency
                .active(wide.tick),
            Mistake::None
        );
        let mut live = restored.clone();
        let mut replay = restored.clone();
        let mut resumed = restored.clone();
        for _ in 0..5 {
            let events =
                crate::physics::step::advance_observed(&mut live, &[[false; 4]], None).unwrap();
            crate::physics::step::advance_observed(
                &mut replay,
                &[[false; 4]],
                Some(&events.decisions),
            )
            .unwrap();
            crate::physics::step::advance(&mut resumed, &[[false; 4]]).unwrap();
            crate::assert_same_fields!(live, replay);
            crate::assert_same_fields!(live, resumed);
        }
        let original = world.gr2_ai.as_ref().unwrap().drivers[0]
            .consistency
            .clone();
        recovery::recover(&mut world, &[0]).unwrap();
        let state = &world.gr2_ai.as_ref().unwrap().drivers[0].consistency;
        assert_eq!(state.rating, original.rating);
        assert_eq!(state.rng, original.rng);
        assert_eq!(state.active(world.tick), Mistake::None);
        assert!(state.next_allowed >= world.tick + MIN_COOLDOWN);
        for reason in 0..6 {
            let mut blocked = restored.clone();
            match reason {
                0 => blocked.cars[0].state.raw[2] = 2,
                1 => blocked.gr2_ai.as_mut().unwrap().drivers[0].pit.phase = pit::Phase::Entry,
                2 => blocked.recovery.cars[0].until = Some(blocked.tick + 100),
                3 => blocked.cars[0].state.set_vec(0x64, [0.; 3]),
                4 => {
                    let v = blocked.cars[0].state.vec(0x64);
                    blocked.cars[0].state.set_vec(0x64, v.map(|n| -n));
                }
                _ => blocked.recovery.cars[0].ghost = true,
            }
            prepare(&blocked.cars[0].clone(), 0, &mut blocked);
            assert_eq!(
                blocked.gr2_ai.as_ref().unwrap().drivers[0]
                    .consistency
                    .active(blocked.tick),
                Mistake::None
            );
        }
    }

    #[test]
    fn consistency_frequency_cooldowns_and_independent_streams() {
        let counts = [0, 5, 8, 10].map(|rating| {
            let mut count = 0;
            for slot in 0..24 {
                let mut state = State::new(rating, 123, slot).unwrap();
                let mut previous_end = 0;
                for tick in 0..120_000 {
                    let old_end = state.until;
                    state.update(tick, true, tick % 400 >= 200);
                    state.late_braking(
                        tick,
                        true,
                        tick % 400 >= 200,
                        if tick % 400 < 200 { 100 } else { 1 },
                    );
                    if state.until > old_end {
                        assert!(
                            tick >= previous_end + MIN_COOLDOWN + u64::from(rating) * 120
                                || previous_end == 0
                        );
                        assert!((10..=250).contains(&(state.until - tick)));
                        if state.mistake == Mistake::LateTurnIn {
                            assert!(state.until - tick <= 45);
                        }
                        previous_end = state.until;
                        count += 1;
                    }
                    state.validate().unwrap();
                }
                if rating == 10 {
                    assert_eq!(state, State::default());
                }
            }
            count
        });
        assert!(counts[0] > counts[1] * 3 / 2, "{counts:?}");
        assert!(counts[1] > counts[2] * 3 / 2, "{counts:?}");
        assert!(counts[2] > 0);
        assert_eq!(counts[3], 0);
        let initial: std::collections::HashSet<_> = (0..24)
            .map(|slot| State::new(0, 123, slot).unwrap().next_allowed)
            .collect();
        assert!(initial.len() >= 20);
        let mut straight = State::new(0, 0, 0).unwrap();
        let initial = straight.clone();
        for tick in 0..100_000 {
            straight.update(tick, true, false);
        }
        assert_eq!(straight.active(100_000), Mistake::None);
        assert_eq!(straight.next_allowed, initial.next_allowed);
        assert!(State::new(11, 0, 0).is_err());
    }

    #[test]
    fn consistency_severity_varies_and_low_consistency_has_a_heavier_tail() {
        let mut states = [0, 5, 8].map(|rating| State::new(rating, 123, 0).unwrap());
        let mut severe = [0; 3];
        let mut durations = std::collections::HashSet::new();
        for tick in (0..10_000).map(|n| n * 1_000) {
            for (i, state) in states.iter_mut().enumerate() {
                state.start(tick, Mistake::LateBraking);
                state.validate().unwrap();
                severe[i] += usize::from(state.severity > 0.75);
            }
            assert!(states[0].severity >= states[1].severity);
            assert!(states[1].severity >= states[2].severity);
            durations.insert(states[0].until - tick);
        }
        assert!(
            durations.len() > 140,
            "The delay must cover a broad continuous range"
        );
        assert!((2_300..2_700).contains(&severe[0]), "{severe:?}");
        assert!((350..600).contains(&severe[1]), "{severe:?}");
        assert!((200..450).contains(&severe[2]), "{severe:?}");
        assert!(severe[0] > severe[1] * 4 && severe[1] > severe[2]);
    }

    #[test]
    fn consistency_severity_changes_each_error_and_survives_restore() {
        for mistake in [
            Mistake::LateBraking,
            Mistake::LateTurnIn,
            Mistake::CornerSpeed,
        ] {
            let mut mild = State::new(0, 7, 0).unwrap();
            mild.mistake = mistake;
            mild.severity = 0.1;
            mild.until = 1_000;
            mild.next_allowed = 2_000;
            let mut strong = mild.clone();
            strong.severity = 0.9;
            assert!(strong.duration_ticks() > mild.duration_ticks());
            match mistake {
                Mistake::LateBraking => {
                    assert!(mild.duration_ticks() < 30);
                    assert!(strong.duration_ticks() > 130);
                }
                Mistake::LateTurnIn => {
                    assert!(
                        strong.turn_in_lookahead(0, 30., 10.) < mild.turn_in_lookahead(0, 30., 10.)
                    );
                    assert!(strong.turn_in_lookahead(0, 30., 10.) >= 8.5);
                    assert_eq!(strong.controls(0, 100, -1.), (100, -1.));
                }
                Mistake::CornerSpeed => {
                    assert!(strong.corner_speed2(0, 100.) > mild.corner_speed2(0, 100.))
                }
                Mistake::None => unreachable!(),
            }
            for state in [mild, strong] {
                state.validate().unwrap();
                let mut bytes = Writer::default();
                state.write(&mut bytes);
                assert_eq!(State::read(&mut Reader::new(&bytes.0)).unwrap(), state);
                for bad in [f32::NAN, -0.1, 1.1] {
                    let mut invalid = state.clone();
                    invalid.severity = bad;
                    assert!(invalid.validate().is_err());
                }
            }
        }
    }

    #[test]
    fn consistency_late_braking_requires_a_meaningful_approach() {
        assert!(slowdown_approach(40., 16., || 20.));
        assert!(!slowdown_approach(12., 8., || 10.)); // slow technical bend
        assert!(!slowdown_approach(40., 16., || 36.)); // small speed trim
        assert!(!slowdown_approach(40., 60., || 20.)); // braking not due yet
        assert!(!slowdown_approach(40., 0., || 20.)); // already at the apex
        assert!(!slowdown_approach(40., 2., || 20.)); // too late for an approach error
        let mut slowing = State::new(0, 73, 0).unwrap();
        let unchanged = slowing.clone();
        for tick in 10_000..11_000 {
            slowing.late_braking(tick, true, true, 1);
            slowing.late_braking(tick, true, true, 0);
        }
        assert_eq!(
            slowing, unchanged,
            "Already slowing must not start a delayed lift"
        );
        for tick in 11_000..12_000 {
            slowing.late_braking(tick, true, true, if tick % 3 == 0 { 1 } else { 100 });
            assert_eq!(slowing.active(tick), Mistake::None);
        }
        for rating in [0, 5, 8, 10] {
            let mut state = State::new(rating, 73, 0).unwrap();
            if rating < 10 {
                state.pending = Mistake::LateBraking;
            }
            let initial = state.clone();
            for tick in 0..10_000 {
                state.late_braking(tick, true, false, 1);
                state.late_braking(tick, false, true, 1);
            }
            assert_eq!(state, initial, "No demand must consume no RNG or cooldown");
            for tick in 10_000..20_000 {
                for _ in 0..30 {
                    state.late_braking(tick, true, false, 100);
                }
                state.late_braking(tick, true, true, 1);
                if state.active(tick) == Mistake::LateBraking {
                    let committed = state.clone();
                    for later in tick + 1..state.next_allowed {
                        state.late_braking(later, true, true, 1);
                        assert_eq!(state, committed, "Active errors and cooldown cannot reroll");
                    }
                    break;
                }
            }
            if rating == 10 {
                assert_eq!(state, initial);
            } else {
                assert_eq!(state.mistake, Mistake::LateBraking);
                state.validate().unwrap();
            }
        }
    }

    #[test]
    fn consistency_turn_in_keeps_steering_and_limits_preview_error() {
        for rating in [0, 5, 8] {
            let mut state = State::new(rating, 73, 0).unwrap();
            state.mistake = Mistake::LateTurnIn;
            state.severity = 1.;
            state.until = 200;
            for speed in [0., 6., 20., 60.] {
                for lookahead in [2., 5., 20.] {
                    let shifted = state.turn_in_lookahead(180, speed, lookahead);
                    assert!(shifted >= lookahead * 0.85 && shifted <= lookahead);
                    let fading = state.turn_in_lookahead(195, speed, lookahead);
                    assert!((fading - (lookahead + shifted) * 0.5).abs() < 1e-5);
                    assert_eq!(state.turn_in_lookahead(200, speed, lookahead), lookahead);
                }
            }
            for steering in [-1., 0., 1.] {
                for action in [0, 1, 100] {
                    assert_eq!(state.controls(180, action, steering), (action, steering));
                }
            }
            for kind in [Mistake::None, Mistake::LateBraking, Mistake::CornerSpeed] {
                state.mistake = kind;
                assert_eq!(state.turn_in_lookahead(180, 20., 5.), 5.);
            }
        }
        assert_eq!(State::default().turn_in_lookahead(0, 20., 5.), 5.);
    }

    #[test]
    fn consistency_errors_end_restore_and_cancel_without_changing_rating() {
        for kind in [
            Mistake::LateBraking,
            Mistake::LateTurnIn,
            Mistake::CornerSpeed,
        ] {
            let mut state = State::new(5, 73, 0).unwrap();
            state.mistake = kind;
            state.until = 200;
            state.next_allowed = 1_500;
            state.severity = 0.5;
            state.validate().unwrap();
            let mut bytes = Writer::default();
            state.write(&mut bytes);
            let restored = State::read(&mut Reader::new(&bytes.0)).unwrap();
            assert_eq!(restored, state);
            assert_eq!(state.controls(200, 0, -1.), (0, -1.));
            assert_eq!(state.corner_speed2(200, 100.), 100.);
            match kind {
                Mistake::LateBraking => {
                    assert_eq!(state.controls(199, 0, -1.), (100, -1.));
                    assert_eq!(state.controls(199, 1, -1.), (100, -1.));
                }
                Mistake::LateTurnIn => assert_eq!(state.controls(199, 100, -1.), (100, -1.)),
                Mistake::CornerSpeed => assert!(state.corner_speed2(199, 100.) > 125.),
                Mistake::None => unreachable!(),
            }
            let rng = state.rng;
            state.update(100, false, true);
            assert_eq!(state.active(100), Mistake::None);
            assert_eq!(state.rating, 5);
            assert_eq!(state.rng, rng);
            for tick in 101..900 {
                state.update(tick, true, tick % 2 == 0);
            }
            assert_eq!(state.active(899), Mistake::None);
            state.validate().unwrap();
            let mut a = restored.clone();
            let mut b = State::read(&mut Reader::new(&bytes.0)).unwrap();
            for tick in 200..10_000 {
                a.update(tick, true, tick % 300 > 150);
                b.update(tick, true, tick % 300 > 150);
                assert_eq!(a, b);
            }
        }
    }
}
