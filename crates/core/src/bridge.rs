use anyhow::{Context, Result, ensure};
use reverserally_engine::assets::visual::Payload;
use reverserally_engine::session::{Launch, transport::InitialState};
use serde_json::Value;
#[cfg(test)]
use serde_json::json;
use std::{path::Path, sync::Arc, time::Instant};

#[cfg(feature = "graphics")]
pub use reverserally_engine::session::observation::Controls;
#[cfg(any(test, feature = "graphics"))]
pub use reverserally_engine::session::observation::{Consumables, State};
pub use reverserally_engine::session::observation::{Frame, InputFrame, MAX_PLAYERS};

pub use reverserally_engine::session::input_frame;

pub struct Bridge {
    // Keep full native worlds off the graphical launch/update call stack.
    session: Option<Box<reverserally_engine::session::Session>>,
    parked_world: Option<Box<reverserally_engine::physics::world::World>>,
    next_id: u64,
    initial: Option<Frame>,
    pub protocol: u64,
    pub tick: u64,
    pub generation: u64,
    pub ids: Vec<String>,
    pub ai: [bool; MAX_PLAYERS],
    pub input_slots: [usize; MAX_PLAYERS],
    pub bindings: [[String; 4]; MAX_PLAYERS],
    pub recovery_bindings: [Option<String>; MAX_PLAYERS],
    pub recovery_enabled: bool,
    pub events: Vec<reverserally_engine::session::transport::Applied>,
    pub excursions: Vec<Option<[bool; MAX_PLAYERS]>>,
    /// Post-step tyre grip of every car, for lap collection.
    pub grip: Vec<[reverserally_engine::physics::tyres::Grip; MAX_PLAYERS]>,
    pub latency_ms: Vec<f64>,
    pub terrain: Option<crate::terrain::Terrain>,
    pub particles: Option<crate::particles::Particles>,
    pub scene: Option<crate::collision_scene::Scene>,
    pub scene_previous: Option<crate::collision_scene::Scene>,
    pub recorded_sound: Option<reverserally_engine::recording::SoundFrame>,
    pub recorded_water: Option<reverserally_engine::local_water::LocalWater>,
    /// The launch's land and height maps, scenery and starting terrain.
    pub payload: Arc<Payload>,
}

/// Where a bridge's launch comes from.
enum Source<'a> {
    /// A fresh live session builds it from these options.
    Fresh(Value),
    /// A forked live session reuses the original launch.
    Cached(&'a Launch, Arc<Payload>),
    /// A stored launch, from a replay or a host, with the observations it
    /// starts from.
    Stored(Box<(Launch, Payload, InitialState)>),
}
impl Bridge {
    pub fn set_diagnostic_evidence(&mut self, enabled: bool) {
        if let Some(session) = &mut self.session {
            session.set_diagnostic_evidence(enabled);
        }
    }
    #[cfg(feature = "graphics")]
    pub fn local_water(&self) -> Option<&reverserally_engine::local_water::LocalWater> {
        if self.session.is_some() {
            self.world().ok().map(|w| &w.local_water)
        } else {
            self.recorded_water
                .as_ref()
                .or_else(|| self.world().ok().map(|w| &w.local_water))
        }
    }

    #[cfg(feature = "graphics")]
    pub fn sound_world(&self) -> Option<&reverserally_engine::physics::world::World> {
        self.session
            .as_ref()
            .map(|s| &s.world)
            .or(self.parked_world.as_deref())
    }

    pub fn start(data_directory: &Path, options: Value) -> Result<(Self, Launch)> {
        let session = reverserally_engine::session::Session::new(&options, data_directory)?;
        Self::from_session(session, options)
    }
    pub fn from_session(
        session: reverserally_engine::session::Session,
        options: Value,
    ) -> Result<(Self, Launch)> {
        Self::initialize(Some(Box::new(session)), Source::Fresh(options))
    }
    /// Recorded playback of a stored launch from the observations it starts at.
    pub fn recorded(
        launch: Launch,
        payload: Payload,
        initial: InitialState,
    ) -> Result<(Self, Launch)> {
        Self::initialize(None, Source::Stored(Box::new((launch, payload, initial))))
    }
    pub fn from_rewind_session(
        session: reverserally_engine::session::Session,
        launch: &Launch,
        payload: Arc<Payload>,
    ) -> Result<(Self, Launch)> {
        Self::initialize(Some(Box::new(session)), Source::Cached(launch, payload))
    }
    pub fn initial_frame(&self) -> Result<Frame> {
        self.initial.context("Missing initial observation")
    }
    pub fn replay_assets(&self) -> Result<Value> {
        Ok(self
            .session
            .as_ref()
            .context("No live replay assets")?
            .replay_assets())
    }
    pub fn unchanged_track_records(
        &self,
        bytes: &[u8],
        course_sha256: &str,
    ) -> Result<Option<reverserally_engine::track_records::Records>> {
        self.session.as_ref().map_or(Ok(None), |session| {
            session.unchanged_track_records(bytes, course_sha256)
        })
    }
    pub fn take_session(&mut self) -> Result<reverserally_engine::session::Session> {
        let session = *self.session.take().context("No live session")?;
        self.parked_world = Some(Box::new(session.world.clone()));
        Ok(session)
    }
    pub fn restore_session(&mut self, session: reverserally_engine::session::Session) {
        self.session = Some(Box::new(session));
        self.parked_world = None;
    }
    fn initialize(
        session: Option<Box<reverserally_engine::session::Session>>,
        source: Source<'_>,
    ) -> Result<(Self, Launch)> {
        let protocol = 4;
        let mut bridge = Self {
            session,
            parked_world: None,
            next_id: 0,
            initial: None,
            protocol,
            tick: 0,
            generation: 0,
            ids: Vec::new(),
            ai: [false; MAX_PLAYERS],
            input_slots: std::array::from_fn(|i| i),
            bindings: std::array::from_fn(|i| match i {
                1 => ["KeyW", "KeyS", "KeyA", "KeyD"].map(str::to_owned),
                2 => ["KeyI", "KeyK", "KeyJ", "KeyL"].map(str::to_owned),
                _ => reverserally_engine::profiles::default_bindings(),
            }),
            events: Vec::new(),
            excursions: Vec::new(),
            grip: Vec::new(),
            recovery_bindings: std::array::from_fn(|_| None),
            recovery_enabled: false,
            latency_ms: Vec::new(),
            terrain: None,
            particles: None,
            scene: None,
            scene_previous: None,
            recorded_sound: None,
            recorded_water: None,
            payload: Default::default(),
        };
        let (launch, native) = match source {
            Source::Fresh(options) => {
                let session = bridge.session.as_mut().context("Missing live session")?;
                bridge.next_id = 1;
                let (launch, payload, observations) = session.initialize(&options)?;
                bridge.payload = Arc::new(payload);
                (launch, observations)
            }
            Source::Cached(launch, payload) => {
                let session = bridge.session.as_mut().context("Missing live session")?;
                bridge.next_id = 1;
                let (launch, observations) = session.initialize_cached(launch)?;
                bridge.payload = payload;
                (launch, observations)
            }
            Source::Stored(stored) => {
                let (launch, payload, observations) = *stored;
                bridge.payload = Arc::new(payload);
                (launch, observations)
            }
        };
        bridge.ids = launch.metadata.participant_ids.clone();
        bridge.recovery_enabled = launch.metadata.launch_options.recovery;
        ensure!(
            (1..=MAX_PLAYERS).contains(&bridge.ids.len()),
            "One to twenty-four participants required"
        );
        let unique: std::collections::HashSet<_> = bridge.ids.iter().collect();
        ensure!(
            unique.len() == bridge.ids.len(),
            "Duplicate participant IDs"
        );
        for (i, player) in launch.metadata.roster.iter().enumerate() {
            ensure!(i < bridge.ids.len(), "Roster count mismatch");
            bridge.ai[i] = player.is_ai();
            if let Some(slot) = player.input_slot {
                ensure!(
                    usize::from(slot) < MAX_PLAYERS && !bridge.ai[i],
                    "Invalid human input slot"
                );
                bridge.input_slots[i] = usize::from(slot);
            }
            if let Some(bindings) = &player.bindings {
                reverserally_engine::profiles::validate_bindings(bindings)?;
                bridge.bindings[bridge.input_slots[i]] = bindings.clone();
            }
            if !bridge.ai[i] {
                let recovery = player.recovery_binding.clone();
                reverserally_engine::profiles::validate_profile_keys(
                    &bridge.bindings[bridge.input_slots[i]],
                    recovery.as_deref(),
                )?;
                bridge.recovery_bindings[i] = recovery;
            }
        }
        native.scene.validate(0, 0)?;
        native.particles.validate(0, 0)?;
        ensure!(
            native.frame.count == bridge.ids.len(),
            "Initial observation participant count differs"
        );
        bridge.scene_previous = Some(native.scene.previous_snapshot(native.scene_previous)?);
        bridge.scene = Some(native.scene);
        bridge.terrain = Some(crate::terrain::Terrain::from_cells(native.material, 0)?);
        bridge.particles = Some(crate::particles::Particles {
            frame: native.particles,
        });
        bridge.initial = Some(native.frame);
        Ok((bridge, launch))
    }

    /// The next request's identity.
    fn next_request(&mut self) -> Result<reverserally_engine::session::transport::Request> {
        ensure!(
            self.session.is_some(),
            "Recorded playback cannot advance physics"
        );
        self.next_id += 1;
        Ok(reverserally_engine::session::transport::Request {
            id: self.next_id,
            tick: self.tick,
            generation: self.generation,
        })
    }

    #[cfg(feature = "graphics")]
    pub fn step(
        &mut self,
        controls: &[InputFrame],
        race_context: Option<Value>,
    ) -> Result<Vec<Frame>> {
        self.step_recovering(controls, race_context, &[])
    }

    #[cfg(feature = "graphics")]
    pub fn step_recovering(
        &mut self,
        controls: &[InputFrame],
        race_context: Option<Value>,
        recover: &[String],
    ) -> Result<Vec<Frame>> {
        let context = race_context
            .filter(|v| !v.is_null())
            .map(serde_json::from_value)
            .transpose()?;
        self.step_native(controls, context, recover)
    }

    pub fn step_native(
        &mut self,
        controls: &[InputFrame],
        race_context: Option<reverserally_engine::session::transport::RaceContext>,
        recover: &[String],
    ) -> Result<Vec<Frame>> {
        #[cfg(feature = "ai-profile")]
        let _profile = reverserally_engine::ai_profile::CpuScope::new("native_step");
        ensure!(
            !controls.is_empty() && controls.len() <= 1000,
            "Invalid batch size"
        );
        let start = Instant::now();
        let world = &self
            .session
            .as_ref()
            .context("Recorded playback cannot advance physics")?
            .world;
        let mut waiting: [bool; MAX_PLAYERS] = std::array::from_fn(|slot| world.waiting(slot));
        self.next_id += 1;
        let response = self
            .session
            .as_mut()
            .context("Recorded playback cannot advance physics")?
            .step_native(reverserally_engine::session::transport::StepRequest {
                id: self.next_id,
                tick: self.tick,
                generation: self.generation,
                controls,
                race_context: race_context.as_ref(),
                recover,
            })?;
        ensure!(
            response.id == self.next_id && response.protocol == self.protocol,
            "Native session response identity mismatch"
        );
        let states = response.states;
        ensure!(
            states.len() == controls.len(),
            "Invalid native session states"
        );
        self.events = response.events;
        self.excursions = response.excursions;
        self.grip = response.grip;
        ensure!(
            self.events.len() == controls.len(),
            "Applied decision count mismatch"
        );
        // A finish context can only step one tick. Within a multi-tick batch
        // the finish flag persists, so the final world describes every tick.
        let world = self.world()?;
        for (i, event) in self.events.iter().enumerate() {
            ensure!(
                event.tick == self.tick + i as u64 + 1,
                "Applied decision tick mismatch"
            );
            let decisions = &event.decisions;
            ensure!(
                decisions.len() == self.ids.len() && event.ids.as_ref() == self.ids.as_slice(),
                "Applied decision IDs mismatch"
            );
            for slot in 0..self.ids.len() {
                if (self.ai[slot]
                    || states[i].controllers[slot] != 0
                    || reverserally_engine::physics::takeover::cooling_down(world, slot))
                    && !waiting[slot]
                {
                    ensure!(
                        decisions[slot].as_ref().is_some_and(|d| matches!(
                            d.action,
                            -100 | 0 | 1 | 100
                        ) && matches!(
                            d.steering,
                            -1.0 | 0.0 | 1.0
                        )),
                        "Invalid AI controls"
                    );
                } else {
                    ensure!(
                        decisions[slot].is_none(),
                        "Inactive/human car received AI decision"
                    );
                }
                waiting[slot] = states[i].consumables[slot].waiting;
            }
        }
        self.latency_ms.push(start.elapsed().as_secs_f64() * 1000.0);
        ensure!(
            response.generation == self.generation,
            "Native session generation mismatch"
        );
        ensure!(
            response.tick == self.tick + controls.len() as u64,
            "Native session tick mismatch"
        );
        if let Some(terrain) = &mut self.terrain {
            terrain.apply_delta(&response.terrain, self.tick + controls.len() as u64)?;
        }
        self.tick += controls.len() as u64;
        if let Some(scene) = &mut self.scene {
            scene.apply_snapshot(response.scene, self.tick)?;
            self.scene_previous = Some(scene.previous_snapshot(response.scene_previous)?);
        }
        if let Some(particles) = &mut self.particles {
            particles.apply_frame(response.particles, self.tick)?;
        }
        Ok(states)
    }

    #[cfg(feature = "graphics")]
    pub fn reset(&mut self) -> Result<Frame> {
        let request = self.next_request()?;
        let reset = self
            .session
            .as_mut()
            .context("Recorded playback cannot advance physics")?
            .reset(request)?;
        let generation = self.generation + 1;
        reset.scene.validate(generation, 0)?;
        reset.particles.validate(generation, 0)?;
        if let Some(terrain) = &mut self.terrain {
            terrain.reset(reset.material, generation)?;
        }
        if self.scene.is_some() {
            self.scene_previous = Some(reset.scene.previous_snapshot(reset.scene_previous)?);
            self.scene = Some(reset.scene);
        }
        if let Some(particles) = &mut self.particles {
            particles.reset(reset.particles, generation)?;
        }
        self.generation = generation;
        self.tick = 0;
        self.latency_ms.clear();
        Ok(reset.frame)
    }

    pub fn debug_edit(
        &mut self,
        player: usize,
        delta: [f32; 3],
        rotation: [f32; 2],
        speed: Option<f32>,
    ) -> Result<(Frame, bool)> {
        ensure!(player < self.ids.len(), "Unknown debug car");
        let request = self.next_request()?;
        self.session
            .as_mut()
            .context("Recorded playback cannot advance physics")?
            .debug_edit(request, player, delta, rotation, speed)
    }
    pub fn checkpoint(&self) -> Result<reverserally_engine::session::Checkpoint> {
        let session = self
            .session
            .as_ref()
            .context("Recorded playback has no checkpoint")?;
        ensure!(
            session.tick == self.tick && session.generation == self.generation,
            "Checkpoint counters changed"
        );
        session.checkpoint()
    }

    pub fn world(&self) -> Result<&reverserally_engine::physics::world::World> {
        self.session
            .as_ref()
            .map(|s| &s.world)
            .or(self.parked_world.as_deref())
            .context("No live simulation")
    }
    /// Change the live world directly, as only a test may.
    #[cfg(feature = "graphics")]
    pub fn world_mut(&mut self) -> &mut reverserally_engine::physics::world::World {
        &mut self.session.as_mut().expect("live simulation").world
    }
    pub fn prediction_checkpoint(&self) -> Result<reverserally_engine::session::Checkpoint> {
        self.session
            .as_ref()
            .context("No live simulation")?
            .checkpoint()
    }
    pub fn show_recorded<R>(
        &mut self,
        observation: reverserally_engine::recording::Observation<R>,
        tick: u64,
    ) -> Result<Frame> {
        let state = observation.frame;
        ensure!(
            state.count == self.ids.len(),
            "Recorded participant count differs"
        );
        self.recorded_sound = Some(observation.sound);
        self.recorded_water = Some(observation.local_water);
        if let Some(terrain) = &mut self.terrain {
            terrain.recorded(observation.material, tick)?;
        }
        observation.scene.validate(self.generation, tick)?;
        self.scene_previous = self.scene.take();
        self.scene = Some(observation.scene);
        observation.particles.validate(self.generation, tick)?;
        self.particles = Some(crate::particles::Particles {
            frame: observation.particles,
        });
        self.tick = tick;
        Ok(state)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frame_consumables_require_current_grid_and_pit_fields() {
        let current = serde_json::to_value(Consumables::default()).unwrap();
        let decoded: Consumables = serde_json::from_value(current.clone()).unwrap();
        assert_eq!(decoded, Consumables::default());
        for field in [
            "waiting",
            "ghost",
            "pit_ghost",
            "pit_crew",
            "pit_allocated_at_tick",
        ] {
            let mut invalid = current.clone();
            invalid.as_object_mut().unwrap().remove(field);
            assert!(
                serde_json::from_value::<Consumables>(invalid).is_err(),
                "accepted missing {field}"
            );
        }
    }

    #[test]
    fn state_protocols_are_explicit_and_pose_must_match_telemetry() {
        let legacy = json!(vec![0.; 10]);
        assert!(State::parse(&legacy, 1).is_err());
        assert!(State::parse(&legacy, 2).is_err());
        let mut values = [0.; 25];
        values[11] = -0.999;
        values[13] = 1.;
        values[15] = 0.999;
        let mut sample = json!({"pose":{"position":[0.,0.,0.],
            "basis":[[0.,0.,-0.999],[0.,1.,0.],[0.999,0.,0.]]},
            "telemetry":{"schema":"physical-array25-v1","values":values}});
        assert_eq!(State::parse(&sample, 4).unwrap().values(), values);
        assert!(State::parse(&sample, 1).is_err());
        sample["pose"]["position"][0] = json!(1.);
        assert!(State::parse(&sample, 4).is_err());
    }
}
