//! Bounded speculative native world, isolated from presentation and publication.
use crate::{
    physics::{paged::Paged, rasters::Rasters},
    recording::Schema,
    session::{
        Session,
        observation::{Controls, Frame, MAX_PLAYERS},
        scene::Scene,
        transport::{StepBatch, StepRequest},
    },
};
use anyhow::{Result, ensure};
use std::collections::VecDeque;

/// At most half a second of unacknowledged input; no world image per input.
pub const MAX_PENDING: usize = 50;
/// Unknown host controls are held for 250 ms, then neutralized.
pub const REMOTE_HOLD_TICKS: u64 = 25;

#[derive(Clone, Copy)]
struct Pending {
    sequence: u64,
    tick: u64,
    keys: Controls,
}

pub struct Authority {
    pub tick: u64,
    pub acknowledged: u64,
    pub controls: Vec<Controls>,
    pub racing: bool,
    /// Lead estimated from the input echo, for startup and recovery after a hold.
    pub start_lead: usize,
}

/// The ordinary race manager supplies speculative lap/pit context. It never
/// publishes results, records or profile changes from this private branch.
pub trait PredictedRace: Send {
    fn context(&self, tick: u64) -> crate::session::transport::RaceContext;
    fn observe(&mut self, tick: u64, before: &Frame, after: &Frame);
}
pub type RaceFactory = fn(&[u8], &[String]) -> Result<Box<dyn PredictedRace>>;

pub struct Prediction {
    local: usize,
    race_factory: Option<RaceFactory>,
    race: Option<Box<dyn PredictedRace>>,
    session: Box<Session>,
    pending: VecDeque<Pending>,
    acknowledged: u64,
    last_sequence: u64,
    controls: Vec<Controls>,
    active: bool,
    recovering: bool,
    authoritative_tick: u64,
    current: Frame,
    previous: Frame,
    held_keys: Controls,
    held_from: u64,
    latest_keys: Controls,
    scene: Scene,
    previous_scene: Scene,
    particles: crate::session::particles::Frame,
}

impl Prediction {
    pub fn new(session: Session, local: usize) -> Result<Self> {
        Self::create(session, local, None, None)
    }
    pub fn with_race(
        session: Session,
        local: usize,
        race: &[u8],
        factory: RaceFactory,
    ) -> Result<Self> {
        let race = factory(race, &session.world.ids)?;
        Self::create(session, local, Some(factory), Some(race))
    }
    fn create(
        session: Session,
        local: usize,
        race_factory: Option<RaceFactory>,
        race: Option<Box<dyn PredictedRace>>,
    ) -> Result<Self> {
        ensure!(
            (2..=super::CAR_LIMIT).contains(&session.world.cars.len())
                && local < session.world.cars.len(),
            "Invalid prediction roster or assigned driver"
        );
        ensure!(
            session.world.skills[local].is_none()
                && (session.world.skills.iter().all(Option::is_none) || race.is_some()),
            "Prediction requires a human guest and race context for host AI"
        );
        let previous = Frame::from_world(&session.world)?;
        let scene = Scene::from_records(
            session.world.objects.iter(),
            &session.world.pits,
            session.generation,
            session.world.tick,
        );
        Ok(Self {
            local,
            race_factory,
            race,
            particles: crate::session::particles::Frame::from_records(
                &session.world.particles,
                session.generation,
                session.world.tick,
            ),
            controls: vec![[0; 4]; session.world.cars.len()],
            session: Box::new(session),
            pending: VecDeque::with_capacity(MAX_PENDING),
            acknowledged: 0,
            last_sequence: 0,
            active: false,
            recovering: false,
            authoritative_tick: previous.source_tick,
            current: previous,
            previous,
            held_keys: [0; 4],
            held_from: 0,
            latest_keys: [0; 4],
            previous_scene: scene.clone(),
            scene,
        })
    }

    pub fn frame(&self) -> Frame {
        self.current
    }
    pub fn world(&self) -> &crate::physics::world::World {
        &self.session.world
    }
    pub fn pending(&self) -> usize {
        self.session
            .world
            .tick
            .saturating_sub(self.authoritative_tick) as usize
    }
    pub fn previous_frame(&self) -> Frame {
        self.previous
    }
    pub fn scenes(&self) -> (&Scene, &Scene) {
        (&self.scene, &self.previous_scene)
    }
    pub fn particles(&self) -> &crate::session::particles::Frame {
        &self.particles
    }
    /// The existing terrain renderer displays exactly the native predicted
    /// material, including rubber and loose surfaces. No alternate mark brush.
    /// Its copy-on-write pages tell consumers which parts can have changed.
    pub fn surface(&self) -> &Paged<u8> {
        &self.session.world.material
    }
    pub fn interpolation_alpha(&self, fraction: f32) -> f32 {
        if self.pending() >= MAX_PENDING {
            // Input transmission keeps ticking during an outage. Do not cycle
            // over the last pair of frames when prediction is held at its bound.
            1.
        } else {
            fraction.clamp(0., 1.)
        }
    }
    pub fn active(&self) -> bool {
        self.active
    }

    /// Acknowledgement means applied or superseded by the host, never merely received.
    /// Every restore replaces the complete interacting world. Only pending inputs replay.
    /// `image` is an expanded network image whose rasters arrive as
    /// `rasters`; `None` restores a complete recording image instead.
    /// Host AI cars replay holding the controls the host last applied to
    /// them; the next restore corrects the drift instead of running their
    /// planners on every replayed tick. Temporary controllers of human cars
    /// record no applied controls, so they still plan.
    pub fn reconcile(
        &mut self,
        schema: &Schema,
        image: &[u8],
        rasters: Option<&Rasters>,
        authority: Authority,
    ) -> Result<usize> {
        let Authority {
            tick,
            acknowledged,
            controls,
            racing,
            start_lead,
        } = authority;
        ensure!(
            acknowledged >= self.acknowledged,
            "Prediction acknowledgement regressed"
        );
        ensure!(tick >= self.authoritative_tick, "Prediction tick regressed");
        ensure!(
            controls.len() == self.session.world.cars.len()
                && controls
                    .iter()
                    .flatten()
                    .copied()
                    .all(crate::physics::controls::valid),
            "Invalid predicted host input"
        );
        let (mut restored, race_value) = match rasters {
            Some(rasters) => self.session.fork_prediction_paged(schema, image, rasters)?,
            None => self.session.fork_prediction_with_race(schema, image)?,
        };
        restored.hold_ai(Some(restored.world.ai_applied.clone()))?;
        let mut race = self
            .race_factory
            .map(|factory| factory(race_value, &restored.world.ids))
            .transpose()?;
        ensure!(
            restored.world.tick == tick,
            "Prediction snapshot tick mismatch"
        );
        // Tick zero lacks the authoritative countdown hold context. Start at tick one.
        let active = racing && tick > 0;
        // Keep the local simulation time stable. The host can hold one command
        // for several ticks or supersede several commands in one tick: command
        // acknowledgement counts are not elapsed simulation time.
        let current_tick = self.session.world.tick;
        // Stale snapshots can advance the held world all the way to the
        // command clock. Only a new, uncapped echo tells us how much of
        // that advance to keep if the host discarded simulation time.
        let command_tick = self.pending.back().map_or(current_tick, |p| p.tick);
        let horizon = tick.saturating_add(MAX_PENDING as u64);
        let lead = tick.saturating_add(start_lead.min(MAX_PENDING) as u64);
        let fresh_echo = acknowledged > self.acknowledged && start_lead < MAX_PENDING;
        let clock = if !active {
            tick
        } else if !self.active {
            lead
        } else if self.recovering && fresh_echo {
            command_tick.clamp(tick, lead)
        } else if command_tick > current_tick && lead < horizon {
            current_tick.max(command_tick.min(lead)).max(tick)
        } else {
            command_tick.max(tick)
        };
        let target = clock.min(horizon);
        let shift = command_tick.saturating_sub(clock);
        let (mut held_from, mut keys) = if self.active && active {
            (self.held_from.saturating_sub(shift), self.held_keys)
        } else {
            (tick, self.latest_keys)
        };
        let mut remaining = VecDeque::with_capacity(MAX_PENDING);
        for mut input in self.pending.iter().copied() {
            input.tick = input.tick.saturating_sub(shift);
            if input.sequence <= acknowledged || input.tick <= tick {
                held_from = tick;
                keys = input.keys;
            } else if active {
                remaining.push_back(input);
            }
        }
        let held_keys = keys;
        let mut inputs = remaining.iter().peekable();
        let mut current = Frame::from_world(&restored.world)?;
        let mut previous = current;
        let mut scene = Scene::from_records(
            restored.world.objects.iter(),
            &restored.world.pits,
            restored.generation,
            restored.world.tick,
        );
        let mut previous_scene = scene.clone();
        while restored.world.tick < target {
            let next_tick = restored.world.tick + 1;
            while let Some(input) = inputs.peek().filter(|p| p.tick <= next_tick) {
                keys = input.keys;
                inputs.next();
            }
            previous = current;
            // Before the oldest known local control, use what the host
            // actually applied. A later tap must not fill this gap.
            let local = if next_tick < held_from {
                controls[self.local]
            } else {
                keys
            };
            let batch = Self::step(
                &mut restored,
                &mut race,
                &controls,
                self.local,
                local,
                &current,
            )?;
            current = batch.states[0];
            previous_scene = batch.scene_previous;
            scene = batch.scene;
        }
        *self.session = restored;
        self.race = race;
        self.pending = remaining;
        self.acknowledged = acknowledged;
        self.controls = controls;
        self.active = active;
        self.recovering &= active && !fresh_echo;
        self.authoritative_tick = tick;
        self.current = current;
        self.previous = previous;
        self.scene = scene;
        self.previous_scene = previous_scene;
        self.particles = crate::session::particles::Frame::from_records(
            &self.session.world.particles,
            self.session.generation,
            self.session.world.tick,
        );
        self.held_keys = held_keys;
        self.held_from = held_from;
        Ok((target - tick) as usize)
    }

    /// Each queued 100 Hz command has a tick even when the view is held.
    pub fn predict(&mut self, sequence: u64, keys: Controls) -> Result<bool> {
        ensure!(
            sequence > self.last_sequence,
            "Prediction input sequence regressed"
        );
        ensure!(
            keys.iter().copied().all(crate::physics::controls::valid),
            "Invalid prediction input"
        );
        self.last_sequence = sequence;
        self.latest_keys = keys;
        if !self.active {
            return Ok(false);
        }
        let tick = self
            .pending
            .back()
            .map_or(self.session.world.tick, |p| p.tick)
            + 1;
        if self.pending.len() == MAX_PENDING {
            let evicted = self.pending.pop_front().unwrap();
            self.held_keys = evicted.keys;
            self.held_from = evicted.tick;
        }
        self.pending.push_back(Pending {
            sequence,
            tick,
            keys,
        });
        if self.pending() == MAX_PENDING {
            self.recovering = true;
            return Ok(false);
        }
        let batch = Self::step(
            &mut self.session,
            &mut self.race,
            &self.controls,
            self.local,
            keys,
            &self.current,
        )?;
        self.previous = self.current;
        self.current = batch.states[0];
        self.scene = batch.scene;
        self.previous_scene = batch.scene_previous;
        self.particles = batch.particles;
        Ok(true)
    }

    fn step(
        session: &mut Session,
        race: &mut Option<Box<dyn PredictedRace>>,
        controls: &[Controls],
        local: usize,
        keys: Controls,
        before: &Frame,
    ) -> Result<StepBatch<Frame>> {
        let mut input = [[0; 4]; MAX_PLAYERS];
        if session.tick < REMOTE_HOLD_TICKS {
            input[..controls.len()].copy_from_slice(controls);
        }
        input[local] = keys;
        let mut context = race.as_ref().map(|r| r.context(session.tick));
        if let Some(context) = &mut context
            && session.metadata.launch_options.network_controllers
        {
            context.controllers = session.world.takeover.modes();
        }
        for (slot, driver) in session.world.takeover.0.iter().enumerate() {
            if driver.mode != 0 {
                input[slot] = [0; 4];
            }
        }
        let mut batch = session.step_native(StepRequest {
            id: session.tick + 1,
            tick: session.tick,
            generation: session.generation,
            controls: &[input],
            race_context: context.as_ref(),
            recover: &[],
        })?;
        if let Some(race) = race {
            let after = &batch.states[0];
            let before = before.recovery_before_native(after, &batch.events[0]);
            race.observe(session.world.tick, &before, after);
        }
        // Session request ticks restart on restore; presentation uses world time.
        batch.scene.tick = session.world.tick;
        batch.scene_previous.tick = session.world.tick.saturating_sub(1);
        batch.particles.tick = session.world.tick;
        Ok(batch)
    }
}
