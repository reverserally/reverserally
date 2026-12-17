//! The same transactional session and race observer run on host and browser.
use anyhow::{Result, ensure};
use reverserally_game::assets::visual::Payload;
use reverserally_game::session::{
    Checkpoint, Launch, Session,
    observation::{Frame, InputFrame, MAX_PLAYERS},
    transport::StepRequest,
};
use serde::{Deserialize, Serialize};
use serde_json::json;

pub const PARITY_TICKS: u64 = 600;
/// The fixture's size bound, on host and browser.
pub const PACKAGE_LIMIT: usize = 96_000_000;
/// The browser fixture, in the recording's binary value encoding.
#[derive(Serialize, Deserialize)]
pub struct Package {
    pub model: String,
    pub checkpoint: Checkpoint,
    pub launch: Launch,
    pub payload: Payload,
    pub awards: reverserally_game::settings::Points,
    pub expected: Option<String>,
}
impl Package {
    #[cfg(target_arch = "wasm32")]
    pub fn run(&self) -> Result<Run> {
        Run::new(&self.checkpoint, &self.launch, &self.payload)
    }

    pub fn encode(&self) -> Result<Vec<u8>> {
        reverserally_game::recording::encode_typed_limited(self, PACKAGE_LIMIT)
    }
    #[cfg(target_arch = "wasm32")]
    pub fn decode(bytes: &[u8]) -> Result<Self> {
        reverserally_game::recording::decode_typed_limited(bytes, PACKAGE_LIMIT, 16_000_000)
    }
}

pub struct Run {
    #[cfg(target_arch = "wasm32")]
    pub laps: Option<crate::laps::Collector>,
    pub session: Session,
    pub race: crate::race::Session,
    pub frame: Frame,
    #[cfg(target_arch = "wasm32")]
    pub previous: Frame,
    request: u64,
    pub terrain_changes: Vec<[u64; 3]>,
    #[cfg(target_arch = "wasm32")]
    pub trails: Vec<crate::tyre_trails::History>,
    #[cfg(target_arch = "wasm32")]
    pub clouds: crate::particle_render::CloudHistory,
}
impl Run {
    pub fn new(checkpoint: &Checkpoint, launch: &Launch, payload: &Payload) -> Result<Self> {
        #[cfg(not(target_arch = "wasm32"))]
        let _ = payload;
        let session = Session::from_checkpoint(checkpoint.clone(), &json!({}))?;
        let frame = Frame::from_world(&session.world)?;
        let options = &session.metadata.launch_options;
        let track = &launch.track;
        let ids = session.world.ids.clone();
        let race = if let Some(minutes) = options.minutes {
            crate::race::Session::new_timed(track, minutes, &frame, ids)?
        } else if let Some(kilometers) = options.kilometers {
            crate::race::Session::new_kilometers(track, kilometers, &frame, ids)?
        } else {
            crate::race::Session::new(
                track,
                u32::from(
                    options
                        .laps
                        .ok_or_else(|| anyhow::anyhow!("Missing race lap count"))?,
                ),
                &frame,
                ids,
            )?
        };
        let private_room = options.network_controllers;
        ensure!(
            if private_room {
                (1..=4).contains(&session.world.skills.len())
                    && session.world.skills.iter().all(Option::is_none)
            } else {
                session.world.skills[0].is_none()
                    && session.world.skills[1..].iter().all(Option::is_some)
            },
            "Invalid human driver assignments for browser race"
        );
        #[cfg(target_arch = "wasm32")]
        let trails = {
            let water = crate::water_effects::Surface::from_track(&launch.track, &payload.heights);
            session
                .world
                .ids
                .iter()
                .map(|id| -> Result<_> {
                    let visual = launch.visual(id)?;
                    let mut trail = crate::tyre_trails::History::from_visual(
                        visual,
                        session.world.drawing.size,
                        &launch.metadata.hd_models,
                    );
                    trail.water.configure(water.clone(), visual);
                    Ok(trail)
                })
                .collect::<Result<_>>()?
        };
        #[cfg(target_arch = "wasm32")]
        let clouds = {
            let particles = reverserally_game::session::particles::Frame::from_records(
                &session.world.particles,
                session.generation,
                session.tick,
            );
            let mut history = crate::particle_render::CloudHistory::default();
            history.observe(particles.generation, particles.tick, &particles.items);
            history
        };
        Ok(Self {
            #[cfg(target_arch = "wasm32")]
            laps: None,
            #[cfg(target_arch = "wasm32")]
            trails,
            #[cfg(target_arch = "wasm32")]
            clouds,
            session,
            race,
            #[cfg(target_arch = "wasm32")]
            previous: frame,
            frame,
            request: 0,
            terrain_changes: Vec::new(),
        })
    }
    pub fn step(&mut self, human: [u8; 4]) -> Result<()> {
        let mut controls: InputFrame = [[0; 4]; MAX_PLAYERS];
        controls[0] = human;
        self.step_controls(controls, None)
    }

    pub fn step_script(&mut self) -> Result<()> {
        for tick in 0..PARITY_TICKS {
            self.step(test_controls(tick))?;
        }
        Ok(())
    }

    #[cfg(target_arch = "wasm32")]
    pub fn room_tick(&mut self, command: u32) -> Result<()> {
        use reverserally_game::physics::takeover::{AI, HUMAN, PAUSED};
        let mut controls: InputFrame = [[0; 4]; MAX_PLAYERS];
        let modes = (0..self.session.world.ids.len())
            .map(|slot| {
                controls[slot] =
                    std::array::from_fn(|key| ((command >> (slot * 4 + key)) & 1) as u8);
                if command & (1 << (20 + slot)) != 0 {
                    AI
                } else if command & (1 << (16 + slot)) != 0 {
                    PAUSED
                } else {
                    HUMAN
                }
            })
            .collect();
        self.step_controls(controls, Some(modes))
    }

    fn step_controls(&mut self, controls: InputFrame, modes: Option<Vec<u8>>) -> Result<()> {
        self.request += 1;
        // A solo race uses the native human-only horizon up to the finish.
        let mut context = (modes.is_some()
            || self.session.world.skills.iter().any(Option::is_some)
            || self.race.racers.iter().any(crate::race::Race::complete))
        .then(|| self.race.ai_context_typed(self.session.tick));
        if let (Some(context), Some(modes)) = (&mut context, modes) {
            context.controllers = modes;
        }
        let batch = self.session.step_native(StepRequest {
            id: self.request,
            tick: self.session.tick,
            generation: self.session.generation,
            controls: &[controls],
            race_context: context.as_ref(),
            recover: &[],
        })?;
        self.terrain_changes.extend(batch.terrain.changes);
        let after = batch.states[0];
        self.race.observe(self.session.tick, &self.frame, &after);
        #[cfg(target_arch = "wasm32")]
        {
            if let Some(laps) = &mut self.laps {
                laps.observe(
                    self.session.tick,
                    &self.frame,
                    &after,
                    &self.race,
                    &batch.grip[0],
                    batch.excursions[0].as_ref(),
                );
            }
            self.previous = self.frame;
        }
        self.frame = after;
        #[cfg(target_arch = "wasm32")]
        {
            for (i, trail) in self.trails.iter_mut().enumerate() {
                trail.observe_surface(
                    self.session.tick,
                    &after.cars[i],
                    (
                        &self.session.world.material,
                        self.session.world.surface_side(),
                    ),
                    after.weather.wetness,
                    after.wheel_water[i],
                );
            }
            self.clouds.observe(
                batch.particles.generation,
                batch.particles.tick,
                &batch.particles.items,
            );
        }
        Ok(())
    }
    pub fn state_digest(&self) -> Result<String> {
        let world = reverserally_game::physics::persistence::fingerprint(&self.session.world)?;
        let bytes = reverserally_game::recording::encode_typed_limited(
            &(world, &self.race),
            PACKAGE_LIMIT,
        )?;
        Ok(reverserally_game::assets::sha256(&bytes))
    }
}

fn test_controls(tick: u64) -> [u8; 4] {
    // Countdown, acceleration, opposing steering taps, then brake. No wall clock.
    [
        u8::from(tick < 550),
        u8::from(tick >= 550),
        u8::from((360..390).contains(&tick)),
        u8::from((440..465).contains(&tick)),
    ]
}
