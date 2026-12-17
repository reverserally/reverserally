//! Read-only presentation snapshots; physics remains entirely in the native session.
use anyhow::{Result, ensure};
#[cfg(test)]
use serde_json::Value;

pub use reverserally_engine::session::particles::Frame;
#[cfg(any(feature = "graphics", feature = "wasm-spike"))]
pub use reverserally_engine::session::particles::Particle;

pub struct Particles {
    pub frame: Frame,
}

impl Particles {
    #[cfg(test)]
    fn parse(value: &Value, generation: u64, tick: u64) -> Result<Frame> {
        Frame::parse(value, generation, tick)
    }

    pub fn apply_frame(&mut self, frame: Frame, tick: u64) -> Result<()> {
        ensure!(tick > self.frame.tick, "Discontinuous particle snapshot");
        frame.validate(self.frame.generation, tick)?;
        ensure!(frame.source == self.frame.source, "Changed particle source");
        self.frame = frame;
        Ok(())
    }
    #[cfg(test)]
    pub fn new(value: &Value) -> Result<Self> {
        Ok(Self {
            frame: Self::parse(value, 0, 0)?,
        })
    }

    #[cfg(test)]
    pub fn apply(&mut self, value: &Value, tick: u64) -> Result<()> {
        ensure!(tick > self.frame.tick, "Discontinuous particle snapshot");
        let next = Self::parse(value, self.frame.generation, tick)?;
        ensure!(next.source == self.frame.source, "Changed particle source");
        self.frame = next;
        Ok(())
    }

    #[cfg(any(feature = "graphics", test))]
    pub fn reset(&mut self, next: Frame, generation: u64) -> Result<()> {
        ensure!(
            generation == self.frame.generation + 1,
            "Discontinuous particle reset"
        );
        next.validate(generation, 0)?;
        ensure!(next.source == self.frame.source, "Changed particle source");
        self.frame = next;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn snapshots_replace_expired_slots_and_reject_stale_or_malformed_updates() {
        let initial = json!({"schema":"consumables-particles256-v1","generation":0,"tick":0,"source":"world","items":[]});
        let mut particles = Particles::new(&initial).unwrap();
        let mut next = initial.clone();
        next["tick"] = json!(3);
        let puff = json!({"slot":2,"kind":5,"remaining":80,"position":[10.,6.4,20.],"velocity":[2.,3.,4.]});
        next["items"] = json!([puff]);
        particles.apply(&next, 3).unwrap();
        let saved = particles.frame.clone();
        assert!(particles.apply(&next, 3).is_err());
        next["tick"] = json!(4);
        next["items"] = json!([puff, puff]);
        assert!(particles.apply(&next, 4).is_err());
        assert_eq!(particles.frame, saved);
        next["items"] = json!([]);
        next["source"] = json!("cosmetic");
        assert!(particles.apply(&next, 4).is_err());
        next["source"] = json!("world");
        particles.apply(&next, 4).unwrap();
        assert!(particles.frame.items.is_empty());
        let mut reset = initial;
        reset["schema"] = json!("smoke-dust256-v1");
        assert!(Particles::new(&reset).is_err());
        reset["schema"] = next["schema"].clone();
        reset["generation"] = json!(1);
        particles
            .reset(Particles::parse(&reset, 1, 0).unwrap(), 1)
            .unwrap();
        assert!(particles.apply(&next, 4).is_err());
    }

    #[test]
    fn shared_pool_accepts_splashes_and_crew_but_rejects_invalid_kinds() {
        let mut frame = json!({"schema":"consumables-particles256-v1","generation":0,"tick":0,
        "source":"world","items":[
            {"slot":1,"kind":1,"remaining":100,"position":[1.,2.,3.],"velocity":[0.,1.,0.]},
            {"slot":2,"kind":8,"remaining":40,"position":[4.,5.,6.],"velocity":[1.,0.,0.]}
        ]});
        assert!(Particles::new(&frame).is_ok());
        frame["items"][1]["kind"] = json!(9);
        assert!(Particles::new(&frame).is_err());
        frame["items"][1]["kind"] = json!(8);
        frame["items"][1]["slot"] = json!(1);
        assert!(Particles::new(&frame).is_err());
    }
}
