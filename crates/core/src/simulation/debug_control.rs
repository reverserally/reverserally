//! A paused native draft, committed as a separate checkpoint continuation.
use super::*;

pub(super) struct Draft {
    parked: Bridge,
    previous: Frame,
    current: Frame,
    changed: bool,
}

impl Simulation {
    pub fn debug_control_active(&self) -> bool {
        self.debug_draft.is_some()
    }

    pub fn begin_debug_control(&mut self) -> Result<()> {
        ensure!(
            self.debug_draft.is_none()
                && self.playback.is_none()
                && self.script.is_none()
                && !self.rewinding()
                && !self.resume_waiting
                && !self.failed
                && !self.finished
                && !self.race.as_ref().is_some_and(|r| r.complete()),
            "Debug control requires live driving"
        );
        let session = reverserally_engine::session::Session::from_checkpoint(
            self.bridge.checkpoint()?,
            &json!({}),
        )?;
        let (bridge, _) = Bridge::from_session(session, json!({}))?;
        self.debug_draft = Some(Box::new(Draft {
            parked: std::mem::replace(&mut self.bridge, bridge),
            previous: self.previous,
            current: self.current,
            changed: false,
        }));
        self.previous = self.current;
        self.debug_error = None;
        self.clock.clear();
        Ok(())
    }

    pub fn edit_debug_car(
        &mut self,
        player: usize,
        delta: [f32; 3],
        rotation: [f32; 2],
        speed: Option<f32>,
    ) -> Result<()> {
        ensure!(self.debug_control_active(), "Debug control is not active");
        let (frame, changed) = self.bridge.debug_edit(player, delta, rotation, speed)?;
        self.debug_draft.as_mut().unwrap().changed |= changed;
        self.previous = frame;
        self.current = frame;
        Ok(())
    }

    pub fn debug_car_speed(&self, player: usize) -> Result<f32> {
        use reverserally_engine::physics::math::{sqrt, xyz};
        let car = self
            .bridge
            .world()?
            .cars
            .get(player)
            .context("Unknown debug car")?;
        let velocity = car.state.vec(0x64);
        Ok(sqrt(xyz(velocity, velocity)).copysign(xyz(velocity, car.basis(2))))
    }

    pub(super) fn cancel_debug_control(&mut self) {
        if let Some(draft) = self.debug_draft.take() {
            self.bridge = draft.parked;
            self.previous = draft.previous;
            self.current = draft.current;
            self.clock.clear();
        }
    }

    pub fn end_debug_control(&mut self) -> Result<()> {
        let changed = self
            .debug_draft
            .as_ref()
            .context("Debug control is not active")?
            .changed;
        if !changed {
            self.cancel_debug_control();
            return Ok(());
        }
        // Validate the edited full world before retiring the untouched source recording.
        let prepared = (|| -> Result<_> {
            let session = reverserally_engine::session::Session::from_checkpoint(
                self.bridge.checkpoint()?,
                &json!({}),
            )?;
            Bridge::from_session(session, json!({}))
        })();
        self.cancel_debug_control();
        let (bridge, ready) = prepared?;
        let config = self
            .rewind
            .as_ref()
            .and_then(|r| r.history.as_ref())
            .map(|h| h.config);
        let mut metadata = self.log.run()?;
        metadata["replay_directory"] = json!(self.replay_directory);
        metadata["debug_edited_from"] = json!({"path":self.log.path,"tick":self.bridge.tick});
        metadata["statistics_untracked"] = json!(true);
        metadata["profile_race_id"] = Value::Null;
        for field in [
            "race",
            "status",
            "ticks",
            "error",
            "final_vehicles_hex",
            "final_world_sha256",
            "final_material_sha256",
            "bridge_roundtrip_ms",
            "render_timing",
            "discarded_wall_seconds",
        ] {
            metadata.as_object_mut().unwrap().remove(field);
        }
        let path = if self.log.states.is_some() {
            self.root_output
                .join(format!("debug-{}", reverserally_engine::profiles::new_id()))
        } else if metadata["recording"] == "rrr" {
            Self::fresh_path(&self.replay_directory)?
        } else {
            self.replay_directory.join("autosave.rrr")
        };
        let race = self.race.clone();
        let start_hold = self.start_hold.clone();
        self.finish("debug-edited", None)?;
        let mut next = Self::initialize(
            bridge,
            ready,
            &path,
            metadata,
            None,
            rewind::RaceStart::Resume(race.map(Box::new), None),
        )?;
        next.start_hold = start_hold;
        if let Some(config) = config {
            next.enable_rewind(config)?;
        }
        *self = next;
        Ok(())
    }
}
