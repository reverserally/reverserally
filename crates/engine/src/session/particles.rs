//! Typed, validated simulation particle observations.
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
use serde_json::Value;
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
pub struct Particle {
    pub slot: u16,
    pub kind: u8,
    pub remaining: u8,
    pub position: [f64; 3],
    pub velocity: [f64; 3],
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
pub struct Frame {
    pub schema: String,
    pub generation: u64,
    pub tick: u64,
    pub source: String,
    pub items: Vec<Particle>,
}

impl Frame {
    pub fn parse(value: &Value, generation: u64, tick: u64) -> Result<Frame> {
        let frame: Frame = serde_json::from_value(value.clone())?;
        frame.validate(generation, tick)?;
        Ok(frame)
    }
    pub fn validate(&self, generation: u64, tick: u64) -> Result<()> {
        let frame = self;
        ensure!(
            frame.schema == "consumables-particles256-v1",
            "Unknown particle schema"
        );
        ensure!(
            frame.generation == generation && frame.tick == tick,
            "Stale particle snapshot"
        );
        ensure!(frame.source == "world", "Unknown particle source");
        ensure!(frame.items.len() <= 256, "Oversized particle snapshot");
        let mut seen = [false; 256];
        for p in &frame.items {
            ensure!(
                p.slot < 256 && !seen[p.slot as usize],
                "Duplicate or invalid particle slot"
            );
            ensure!(
                p.kind <= 8 && p.remaining > 0,
                "Unsupported particle kind/lifetime"
            );
            ensure!(
                p.position.iter().chain(&p.velocity).all(|v| v.is_finite()),
                "Nonfinite particle"
            );
            seen[p.slot as usize] = true;
        }
        Ok(())
    }

    pub fn from_records(
        records: &[crate::physics::records::ParticleRecord],
        generation: u64,
        tick: u64,
    ) -> Self {
        Self {
            schema: "consumables-particles256-v1".into(),
            generation,
            tick,
            source: "world".into(),
            items: records
                .iter()
                .enumerate()
                .filter(|(_, p)| p.raw[1] != 0)
                .map(|(slot, p)| Particle {
                    slot: slot as u16,
                    kind: p.raw[0],
                    remaining: p.raw[1],
                    position: p.vec(4).map(f64::from),
                    velocity: p.vec(16).map(f64::from),
                })
                .collect(),
        }
    }
}
