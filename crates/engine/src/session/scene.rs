//! Versioned, read-only scene snapshots; all physics stays in the native session.
use crate::assets::track::MAX_OBJECTS;
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeSet;

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct Object {
    pub id: usize,
    pub kind: u8,
    pub position: [f64; 3],
    pub axis: [f64; 3],
}
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct Pit {
    pub id: usize,
    pub members: [[f64; 3]; 8],
}
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct Effect {
    pub id: usize,
    pub position: [f64; 3],
    pub lifetime: u8,
}
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct Scene {
    pub schema: String,
    pub generation: u64,
    pub tick: u64,
    pub objects: Vec<Object>,
    pub pits: Vec<Pit>,
    pub effects: Vec<Effect>,
}
impl Scene {
    pub fn previous(&self, value: &Value) -> Result<Self> {
        let previous = Self::parse(value, self.generation, self.tick.saturating_sub(1))?;
        self.check_identities(&previous)?;
        Ok(previous)
    }

    pub fn parse(value: &Value, generation: u64, tick: u64) -> Result<Self> {
        let scene: Self = serde_json::from_value(value.clone())?;
        scene.validate(generation, tick)?;
        Ok(scene)
    }
    pub fn validate(&self, generation: u64, tick: u64) -> Result<()> {
        let scene = self;
        ensure!(
            scene.schema == "collision-scene-v1",
            "Unknown collision scene schema"
        );
        ensure!(
            scene.generation == generation && scene.tick == tick,
            "Stale collision scene"
        );
        ensure!(
            scene.objects.len() <= MAX_OBJECTS - 6
                && scene.pits.len() <= 255
                && scene.effects.len() <= 256,
            "Collision scene budget exceeded"
        );
        let finite = |p: &[f64; 3]| p.iter().all(|v| v.is_finite() && v.abs() < 65536.);
        let mut ids = BTreeSet::new();
        for o in &scene.objects {
            ensure!(
                ids.insert(o.id) && (6..MAX_OBJECTS).contains(&o.id),
                "Invalid object identity"
            );
            ensure!(
                ((1..=36).contains(&o.kind) || matches!(o.kind, 174 | 178))
                    && o.kind != 33
                    && finite(&o.position)
                    && finite(&o.axis),
                "Invalid object state"
            );
        }
        ids.clear();
        for p in &scene.pits {
            ensure!(
                ids.insert(p.id) && p.id < 255 && p.members.iter().all(finite),
                "Invalid pit state"
            );
        }
        ids.clear();
        for e in &scene.effects {
            ensure!(
                ids.insert(e.id) && e.id < 256 && e.lifetime > 0 && finite(&e.position),
                "Invalid effect state"
            );
        }
        Ok(())
    }
    pub fn apply(&mut self, value: &Value, tick: u64) -> Result<()> {
        let next = Self::parse(value, self.generation, tick)?;
        self.check_identities(&next)?;
        *self = next;
        Ok(())
    }
    fn check_identities(&self, next: &Self) -> Result<()> {
        ensure!(
            self.objects
                .iter()
                .map(|o| (o.id, o.kind))
                .eq(next.objects.iter().map(|o| (o.id, o.kind)))
                && self
                    .pits
                    .iter()
                    .map(|p| p.id)
                    .eq(next.pits.iter().map(|p| p.id)),
            "Collision identities changed"
        );
        Ok(())
    }
}

impl Scene {
    pub fn from_objects(
        objects: &crate::physics::spatial::Objects,
        pits: &[crate::physics::records::PitRecord],
        generation: u64,
        tick: u64,
    ) -> Self {
        if let Some(ids) = objects.scene_indices() {
            return Self {
                schema: "collision-scene-v1".into(),
                generation,
                tick,
                objects: ids
                    .iter()
                    .map(|&id| {
                        let o = &objects[id];
                        Object {
                            id,
                            kind: o.raw[0],
                            position: o.vec(4).map(f64::from),
                            axis: if o.raw[0] == 178 {
                                [f64::from(o.get(32)), 0., f64::from(o.get(36))]
                            } else {
                                o.vec(16).map(f64::from)
                            },
                        }
                    })
                    .collect(),
                pits: pits
                    .iter()
                    .enumerate()
                    .map(|(id, p)| Pit {
                        id,
                        members: std::array::from_fn(|j| p.vec(0x4c + j * 12).map(f64::from)),
                    })
                    .collect(),
                effects: Vec::new(),
            };
        }
        Self::from_records(objects.iter(), pits, generation, tick)
    }

    pub fn from_records<'a>(
        objects: impl Iterator<Item = &'a crate::physics::records::ObjectRecord>,
        pits: &[crate::physics::records::PitRecord],
        generation: u64,
        tick: u64,
    ) -> Self {
        Self {
            schema: "collision-scene-v1".into(),
            generation,
            tick,
            objects: objects
                .enumerate()
                .filter(|(_, o)| matches!(o.raw[0], 36 | 174 | 178))
                .map(|(id, o)| Object {
                    id,
                    kind: o.raw[0],
                    position: o.vec(4).map(f64::from),
                    axis: if o.raw[0] == 178 {
                        // Horizontal root bend in radians; placement is fixed.
                        [f64::from(o.get(32)), 0., f64::from(o.get(36))]
                    } else {
                        o.vec(16).map(f64::from)
                    },
                })
                .collect(),
            pits: pits
                .iter()
                .enumerate()
                .map(|(id, p)| Pit {
                    id,
                    members: std::array::from_fn(|j| p.vec(0x4c + j * 12).map(f64::from)),
                })
                .collect(),
            effects: Vec::new(),
        }
    }
    pub fn previous_snapshot(&self, previous: Self) -> Result<Self> {
        previous.validate(self.generation, self.tick.saturating_sub(1))?;
        self.check_identities(&previous)?;
        Ok(previous)
    }
    pub fn apply_snapshot(&mut self, next: Self, tick: u64) -> Result<()> {
        next.validate(self.generation, tick)?;
        self.check_identities(&next)?;
        *self = next;
        Ok(())
    }
}
